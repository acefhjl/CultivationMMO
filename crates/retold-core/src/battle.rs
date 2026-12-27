//! A deterministic two-side battle. Save `Battle` and the party together. Slots
//! are zero-based; ID zero is empty (not a skill or species). Kind zero is valid:
//! repeat a kind for a single-kind species. Catalogs should return defaults for
//! unknown IDs. No names, species or skill tables are built into this module.

use serde::{Deserialize, Serialize};

mod combat;
pub mod effect;
mod state;
pub use state::{FollowUp, Loan};
#[cfg(test)]
mod tests;

pub trait Catalog {
    fn species(&self, id: u8) -> Species;
    fn skill(&self, id: u8) -> Skill;
    /// Percent, applied once per distinct defending kind.
    fn efficacy(&self, kind: u8, against: u8) -> u16;
    fn immune_to_status(&self, _types: [u8; 2], _status: u8) -> bool {
        false
    }
    fn resists_seed(&self, _types: [u8; 2]) -> bool {
        false
    }
    fn counterable(&self, kind: u8) -> bool {
        kind <= 1
    }
    fn min_experience(&self, _id: u8, level: u8) -> u32 {
        threshold(level)
    }
    fn name(&self, id: u8) -> String {
        format!("Creature {id}")
    }
    fn skill_name(&self, id: u8) -> String {
        format!("Skill {id}")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Species {
    /// HP, attack, defense, speed, special.
    pub stats: [u8; 5],
    pub kinds: [u8; 2],
    pub capture: u8,
    pub reward: u8,
    /// (level, skill), including initial skills at level 0 or 1.
    pub moves: Vec<(u8, u8)>,
    /// (minimum level, new species).
    pub evolution: Option<(u8, u8)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Skill {
    pub power: u8,
    /// Kinds below 20 use attack/defense; the others use special.
    pub kind: u8,
    pub accuracy: u8,
    pub pp: u8,
    /// See battle::effect. Catalogs translate their native effect bytes.
    pub effect: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub species: u8,
    pub level: u8,
    pub hp: u16,
    pub stats: [u16; 5],
    pub moves: [u8; 4],
    pub pp: [u8; 4],
    pub xp: u32,
    /// 0 clear, 1..=7 sleep turns, 8 poison, 16 burn, 32 frozen, 64 paralysis.
    pub status: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_slot: Option<u8>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub nickname: String,
    #[serde(default)]
    pub boosts: [u8; 4],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub training: Option<Training>,
    /// In level order, attached to this member even if the active slot changes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_moves: Vec<u8>,
}

/// Boxed members have no cached combat stats. Use their own training and
/// four packed values both when withdrawing and at the next level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Training {
    pub genes: u16,
    pub effort: [u16; 5],
}
impl Default for Training {
    fn default() -> Self {
        Self {
            genes: 0x9888,
            effort: [0; 5],
        }
    }
}
impl Training {
    pub fn stats(&self, base: [u8; 5], level: u8) -> [u16; 5] {
        let g = self.genes;
        let d = [g >> 12, (g >> 8) & 15, (g >> 4) & 15, g & 15];
        let health = d.iter().fold(0, |acc, n| acc * 2 + (n & 1));
        std::array::from_fn(|i| {
            let value = if i == 0 { health } else { d[i - 1] };
            let e = u32::from(self.effort[i]);
            let effort = (if e == 0 { 0 } else { (e - 1).isqrt() + 1 }).min(255) / 4;
            let stat = (2 * (u32::from(base[i]) + u32::from(value)) + effort) * u32::from(level) / 100;
            stat as u16 + if i == 0 { u16::from(level) + 10 } else { 5 }
        })
    }
}

const LEVEL_CAP: u8 = 100;
fn threshold(level: u8) -> u32 {
    u32::from(level).pow(3)
}

fn stats(base: [u8; 5], level: u8) -> [u16; 5] {
    // HP is derived from the low bits of the other four values. A single
    // odd high nibble yields 8 HP points, including after a box round trip.
    Training::default().stats(base, level)
}

impl Member {
    pub fn display_name(&self, c: &impl Catalog) -> String {
        if self.nickname.is_empty() {
            c.name(self.species)
        } else {
            self.nickname.clone()
        }
    }
    pub fn new(c: &impl Catalog, species: u8, level: u8) -> Self {
        if species == 0 {
            return Self::default();
        }
        let level = level.clamp(1, LEVEL_CAP);
        let mut info = c.species(species);
        if info.stats == [0; 5] {
            return Self::default();
        }
        let stats = stats(info.stats, level);
        let mut member = Self {
            species,
            level,
            hp: stats[0],
            stats,
            xp: c.min_experience(species, level),
            ..Self::default()
        };
        info.moves.sort_by_key(|&(at, _)| at);
        for (at, id) in info.moves {
            if at <= level {
                // Only a newly generated roster starts with the last four
                // applicable moves. An existing member always gets a choice.
                if member.can_learn(c, id) {
                    let slot = member.moves.iter().position(|&m| m == 0).unwrap_or_else(|| {
                        member.moves.rotate_left(1);
                        member.pp.rotate_left(1);
                        3
                    });
                    member.install(c, slot, id);
                }
            }
        }
        member
    }

    pub fn heal(&mut self, c: &impl Catalog) {
        self.hp = self.stats[0];
        self.status = 0;
        self.pp = std::array::from_fn(|i| {
            let id = self.moves[i];
            if id == 0 {
                return 0;
            }
            let base = c.skill(id).pp;
            base.saturating_add((base / 5).min(7) * self.boosts[i].min(3))
                .min(63)
        });
    }

    /// Structural check; fainted members and empty skill sets are legal.
    pub fn valid(&self) -> bool {
        self.species != 0
            && (1..=LEVEL_CAP).contains(&self.level)
            && self.hp <= self.stats[0]
            && self.origin_slot.is_none_or(|v| v < 246)
            && self.nickname.len() <= 40
            && !self.nickname.chars().any(char::is_control)
            && self.boosts.iter().all(|&v| v <= 3)
            && !self.stats.contains(&0)
            && matches!(self.status, 0..=8 | 16 | 32 | 64)
    }

    fn can_learn(&self, c: &impl Catalog, id: u8) -> bool {
        id != 0
            && !self.moves.contains(&id)
            && !self.pending_moves.contains(&id)
            && (1..=63).contains(&c.skill(id).pp)
    }

    fn install(&mut self, c: &impl Catalog, slot: usize, id: u8) {
        self.moves[slot] = id;
        self.pp[slot] = c.skill(id).pp;
        self.boosts[slot] = 0;
    }

    /// Accept into one slot, or decline with None. A stale or invalid choice
    /// must leave both the current move set and any other offers untouched.
    pub fn resolve_move(&mut self, c: &impl Catalog, id: u8, slot: Option<usize>) -> bool {
        if self.pending_moves.first() != Some(&id) {
            return false;
        }
        if let Some(slot) = slot {
            if slot >= self.moves.len() || self.moves.contains(&id) || !(1..=63).contains(&c.skill(id).pp) {
                return false;
            }
            self.install(c, slot, id);
        }
        self.pending_moves.remove(0);
        true
    }

    fn reward(&mut self, c: &impl Catalog, foe: &Self, trainer: bool, shares: u32, log: &mut Vec<String>) {
        let info = c.species(foe.species);
        // Effort accumulates independently of the XP cap. The next stat
        // calculation keeps the member's genes, including on imported teams.
        let training = self.training.get_or_insert_with(Training::default);
        for (effort, base) in training.effort.iter_mut().zip(info.stats) {
            *effort = effort.saturating_add((u32::from(base) / shares) as u16);
        }
        let training = training.clone();
        if self.level >= LEVEL_CAP {
            return;
        }
        let raw = u32::from(foe.level) * u32::from(info.reward);
        let gain = (raw * if trainer { 3 } else { 2 } / (12 * shares)).max(1);
        self.xp = self
            .xp
            .max(c.min_experience(self.species, self.level))
            .saturating_add(gain)
            .min(c.min_experience(self.species, LEVEL_CAP));
        log.push(format!("{} gained {gain} XP.", self.display_name(c)));
        while self.level < LEVEL_CAP && self.xp >= c.min_experience(self.species, self.level + 1) {
            self.level += 1;
            log.push(format!("Level {}!", self.level));
            let mut info = c.species(self.species);
            self.learn_at_level(c, &info, log);
            // At most one evolution per level, even for cyclic catalog entries.
            if let Some((at, id)) = info.evolution {
                if at != 0 && self.level >= at && id != 0 && id != self.species {
                    let next = c.species(id);
                    if next.stats != [0; 5] {
                        self.species = id;
                        info = next;
                        log.push(format!("Evolved into {}!", c.name(id)));
                        self.learn_at_level(c, &info, log);
                    }
                }
            }
            let old_max = self.stats[0];
            self.stats = training.stats(info.stats, self.level);
            if self.hp > 0 {
                let missing = old_max.saturating_sub(self.hp);
                self.hp = self.stats[0].saturating_sub(missing).max(1);
            }
        }
    }

    fn learn_at_level(&mut self, c: &impl Catalog, info: &Species, log: &mut Vec<String>) {
        for &(at, id) in &info.moves {
            if at != self.level || !self.can_learn(c, id) {
                continue;
            }
            if let Some(slot) = self.moves.iter().position(|&m| m == 0) {
                self.install(c, slot, id);
                log.push(format!("Learned {}!", c.skill_name(id)));
            } else {
                self.pending_moves.push(id);
                log.push(format!("Can learn {}.", c.skill_name(id)));
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Action {
    Move(usize),
    Switch(usize),
    /// Wild only. Bonus: 1, 2, 3 or 255 (guaranteed).
    Capture(u8),
    Run,
    /// A committed second or subsequent turn. Does not spend PP again.
    Advance,
    /// The caller has already applied the item.
    Item,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Outcome {
    Continue,
    Won,
    Lost,
    Fled,
    Caught(Member),
    Invalid,
}

/// Temporary state follows the active slot only and resets on replacement.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Side {
    /// Attack, defense, speed, special, accuracy, evasion.
    pub stages: [i8; 6],
    pub last_skill: u8,
    pub disabled: u8,
    pub disable_turns: u8,
    pub confused: u8,
    pub trapped: u8,
    pub seeded: bool,
    pub focused: bool,
    pub flinched: bool,
    pub recharge: bool,
    pub mist: bool,
    pub shield: bool,
    pub barrier: bool,
    /// All of these disappear on switch; none change the permanent roster.
    pub follow_up: Option<FollowUp>,
    pub decoy: u16,
    pub toxic: u8,
    pub kinds: Option<[u8; 2]>,
    pub copied_stats: Option<[u16; 4]>,
    pub borrowed: [Option<Loan>; 4],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Battle {
    pub foes: Vec<Member>,
    pub trainer: bool,
    pub seed: u32,
    /// Player, opponent.
    pub sides: [Side; 2],
    pub escapes: u8,
    pub ended: bool,
    /// Bits for teammates who have taken the field against this foe. The
    /// lead always participates, including in saves made before this field.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub participants: u8,
    #[serde(default)]
    pub turns: u32,
    #[serde(default)]
    pub coins: u32,
}

fn is_zero(value: &u8) -> bool {
    *value == 0
}

type ResultLog = (Outcome, Vec<String>);

fn invalid(message: &str) -> ResultLog {
    (Outcome::Invalid, vec![message.to_owned()])
}

fn sample(seed: &mut u32, limit: u32) -> u32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    ((u64::from(*seed) * u64::from(limit)) >> 32) as u32
}

impl Battle {
    pub fn new(foes: Vec<Member>, trainer: bool, seed: u32) -> Self {
        Self {
            foes,
            trainer,
            seed,
            sides: Default::default(),
            escapes: 0,
            ended: false,
            participants: 0,
            turns: 0,
            coins: 0,
        }
    }

    // The RNG state, including seed 0, resumes exactly after deserialization.
    fn roll(&mut self, limit: u32) -> u32 {
        sample(&mut self.seed, limit)
    }

    fn finish(&mut self, outcome: Outcome, log: Vec<String>) -> ResultLog {
        self.ended = true;
        for side in &mut self.sides {
            side.clear_link();
        }
        (outcome, log)
    }

    /// Invalid commands don't consume a turn, PP or randomness. When all skills
    /// are exhausted, any in-range move slot requests a recoil fallback attack.
    pub fn turn(&mut self, c: &impl Catalog, party: &mut [Member], action: Action) -> ResultLog {
        if self.ended
            || self.foes.is_empty()
            || party.is_empty()
            || party.len() > 6
            || self.participants >> party.len() != 0
            || !party.iter().chain(&self.foes).all(Member::valid)
        {
            return invalid("No battle.");
        }
        if party.iter().any(|m| !m.pending_moves.is_empty()) {
            return invalid("Choose a move first.");
        }
        let mut log = vec![];
        if party[0].hp == 0 || self.foes[0].hp == 0 {
            // Also tolerate starting a battle with a fainted lead.
            return self.replace(c, party, log);
        }
        if self.sides[0].committed() != matches!(action, Action::Advance) {
            return invalid("Choose the current turn's action.");
        }
        let mut strike = None;
        match action {
            Action::Advance => strike = Some(0),
            Action::Move(slot) => {
                if slot >= 4 {
                    return invalid("No such skill.");
                }
                let choices = self.sides[0].choices(&party[0]);
                if !choices.is_empty() && !choices.contains(&slot) {
                    return invalid("Can't use that.");
                }
                strike = Some(slot);
            }
            Action::Switch(slot) => {
                if slot == 0 || !party.get(slot).is_some_and(|m| m.hp > 0) {
                    return invalid("Can't switch.");
                }
                // The outgoing lead is now in this slot. The incoming one is
                // counted automatically; switching back never counts twice.
                party.swap(0, slot);
                self.participants |= 1 << slot;
                self.sides[0] = Side::default();
                self.sides[1].clear_link();
                log.push(format!("Go, {}!", party[0].display_name(c)));
            }
            Action::Capture(bonus) => {
                if self.trainer || !matches!(bonus, 1..=3 | 255) {
                    return invalid("Can't capture.");
                }
                let foe = &self.foes[0];
                let max = u32::from(foe.stats[0]);
                let vitality = 3 * max - 2 * u32::from(foe.hp);
                let status = match foe.status {
                    0 => 2,
                    1..=7 | 32 => 4,
                    _ => 3,
                };
                let rate = u32::from(c.species(foe.species).capture);
                let chance = u64::from(rate * vitality * status) * u64::from(bonus) / u64::from(6 * max);
                if bonus == 255 || u64::from(self.roll(255)) < chance {
                    let caught = self.foes.remove(0);
                    log.push(format!("Caught {}!", caught.display_name(c)));
                    return self.finish(Outcome::Caught(caught), log);
                }
                log.push("Broke free!".into());
            }
            Action::Run => {
                if self.trainer {
                    return invalid("Can't leave.");
                }
                let lead = self.sides[0].speed(&party[0]);
                let rival = self.sides[1].speed(&self.foes[0]);
                let chance = 30 + 60 * lead / rival + 25 * u32::from(self.escapes);
                if lead >= rival || self.roll(100) < chance {
                    log.push("Escaped!".into());
                    return self.finish(Outcome::Fled, log);
                }
                self.escapes = self.escapes.saturating_add(1);
                log.push("Couldn't flee.".into());
            }
            Action::Item => {}
        }

        self.turns = self.turns.saturating_add(1);
        let foe_slot = if self.sides[1].committed() {
            0
        } else {
            let choices = self.sides[1].choices(&self.foes[0]);
            choices
                .get(self.roll(choices.len() as u32) as usize)
                .copied()
                .unwrap_or(0)
        };
        // Priority takes precedence over speed; items and switches already
        // happened and cannot trigger an extra move. Damage isn't carried
        // into the next turn for a counterattack.
        let first = if let Some(slot) = strike {
            let key = |s: &Side, m: &Member, slot| (s.priority(c, m, slot), s.speed(m));
            let lead = key(&self.sides[0], &party[0], slot);
            let rival = key(&self.sides[1], &self.foes[0], foe_slot);
            usize::from(lead < rival || (lead == rival && self.roll(2) != 0))
        } else {
            1
        };
        // Lock both selections before the faster action can disable a move.
        // None means an intentional fallback, never a newly disabled slot.
        let commands = [
            strike.filter(|_| !self.sides[0].choices(&party[0]).is_empty()),
            Some(foe_slot).filter(|_| !self.sides[1].choices(&self.foes[0]).is_empty()),
        ];
        let mut counter = 0;
        for side in [first, 1 - first] {
            if party[0].hp == 0 || self.foes[0].hp == 0 {
                break;
            }
            if side == 0 && strike.is_none() {
                continue;
            }
            if self.attack(c, &mut party[0], side, commands[side], &mut counter, &mut log) {
                return self.finish(Outcome::Fled, log);
            }
        }
        if party[0].hp > 0 && self.foes[0].hp > 0 {
            self.residual(c, &mut party[0], &mut log);
        }
        for i in 0..2 {
            // A trap includes the final strike. Only release the target after
            // both sides have acted, independent of speed order.
            if !matches!(self.sides[1 - i].follow_up, Some(FollowUp::Bind { .. })) {
                self.sides[i].trapped = self.sides[i].trapped.saturating_sub(1);
            }
            self.sides[i].flinched = false;
        }
        if self.foes[0].hp == 0 {
            log.push(format!("{} fell.", self.foes[0].display_name(c)));
            let mut eligible = self.participants | 1;
            for (slot, m) in party.iter().enumerate() {
                if m.hp == 0 {
                    eligible &= !(1 << slot);
                }
            }
            let shares = eligible.count_ones();
            for (slot, m) in party.iter_mut().enumerate() {
                if eligible & (1 << slot) != 0 {
                    m.reward(c, &self.foes[0], self.trainer, shares, &mut log);
                }
            }
        }
        self.replace(c, party, log)
    }

    fn replace(&mut self, c: &impl Catalog, party: &mut [Member], mut log: Vec<String>) -> ResultLog {
        let new_opponent = self.foes[0].hp == 0;
        if new_opponent {
            self.participants = 0;
            self.foes.retain(|foe| foe.hp > 0);
            if let Some(foe) = self.foes.first() {
                log.push(format!("Next: {}!", foe.display_name(c)));
            }
            self.sides[1] = Side::default();
            self.sides[0].clear_link();
        }
        if party[0].hp == 0 {
            log.push(format!("{} fell.", party[0].display_name(c)));
            let Some(slot) = party.iter().position(|m| m.hp > 0) else {
                log.push("Defeated.".into());
                return self.finish(Outcome::Lost, log);
            };
            party.swap(0, slot);
            if !new_opponent {
                self.participants |= 1 << slot;
            }
            self.sides[0] = Side::default();
            self.sides[1].clear_link();
            log.push(format!("Go, {}!", party[0].display_name(c)));
        }
        if self.foes.is_empty() {
            log.push("Victory!".into());
            return self.finish(Outcome::Won, log);
        }
        (Outcome::Continue, log)
    }
}
