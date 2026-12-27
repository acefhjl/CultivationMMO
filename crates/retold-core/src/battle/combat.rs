//! Numeric effect convention for runtime catalogs. Unknown values still do the
//! skill's normal damage. No skill/species IDs are special-cased.
//!
//!  0 normal; 1 sleep; 2 poison chance; 3 drain; 4/5/6 burn/freeze/paralyze chance;
//!  7 self-destruct; 8 drain sleeper; 9 echo last skill; 10..15 raise user stage;
//!  17 never miss; 18..23 lower target stage; 25 clear field; 28 escape (wild);
//!  29 multi-hit; 30 flinch chance; 31 recover by sleeping; 32 knockout;
//!  34 halve HP; 35 level damage; 36 trap; 38 double hit; 39 crash on miss;
//!  40 protect stages; 41 focus; 42 recoil; 43 confuse; 44..49 raise two stages;
//!  50 recover; 52..57 lower two stages; 58/59 special/physical protection;
//!  60 poison; 61 paralyze; 62..67 chance to lower stage; 70 confusion chance;
//!  71 double hit with poison chance; 72/73 burn/freeze chance; 74 paralyze chance;
//!  75 recharge; 76 raise attack; 79 seed; 80 idle; 81 disable.
//! Stage groups are in the order documented on `Side`.

use super::{Battle, Catalog, Member, Side, Skill};

const POISON: u8 = 8;
const BURN: u8 = 16;
const FREEZE: u8 = 32;
const PARALYSIS: u8 = 64;
const STATS: [&str; 6] = [
    "Attack", "Defense", "Speed", "Special", "Accuracy", "Evasion",
];

fn scaled(value: u32, stage: i8) -> u32 {
    let s = i32::from(stage.clamp(-6, 6));
    value * (2 + s.max(0)) as u32 / (2 - s.min(0)) as u32
}

impl Side {
    pub(super) fn choices(&self, m: &Member) -> Vec<usize> {
        (0..4)
            .filter(|&i| {
                m.moves[i] != 0
                    && m.pp[i] != 0
                    && (self.disable_turns == 0 || self.disabled != m.moves[i])
            })
            .collect()
    }

    fn stat(&self, member: &Member, index: usize) -> u32 {
        let mut value = scaled(u32::from(member.stats[index + 1]), self.stages[index]);
        if index == 0 && member.status == BURN {
            value /= 2;
        }
        if index == 2 && member.status == PARALYSIS {
            value /= 2;
        }
        value.max(1)
    }

    pub(super) fn speed(&self, member: &Member) -> u32 {
        self.stat(member, 2)
    }
}

impl Member {
    fn take(&mut self, damage: u16) -> u16 {
        let dealt = self.hp.min(damage);
        self.hp -= dealt;
        dealt
    }

    fn restore(&mut self, amount: u16) {
        if self.hp > 0 {
            self.hp = self.hp.saturating_add(amount).min(self.stats[0]);
        }
    }
}

impl Battle {
    pub(super) fn attack(
        &mut self,
        c: &impl Catalog,
        player: &mut Member,
        side: usize,
        slot: usize,
        log: &mut Vec<String>,
    ) -> bool {
        let [a, b] = &mut self.sides;
        let foe = &mut self.foes[0];
        let (user, target, own, other) = if side == 0 {
            (player, foe, a, b)
        } else {
            (foe, player, b, a)
        };
        let mut turn = Strike {
            c,
            user,
            target,
            own,
            other,
            log,
            seed: &mut self.seed,
        };
        turn.perform(slot, self.trainer)
    }

    pub(super) fn residual(
        &mut self,
        c: &impl Catalog,
        player: &mut Member,
        log: &mut Vec<String>,
    ) {
        let foe = &mut self.foes[0];
        for i in 0..2 {
            let (m, opponent) = if i == 0 {
                (&mut *player, &mut *foe)
            } else {
                (&mut *foe, &mut *player)
            };
            let side = &mut self.sides[i];
            let tick = (m.stats[0] / 12).max(1);
            if matches!(m.status, POISON | BURN) {
                let cause = if m.status == POISON { "Poison" } else { "Burn" };
                let lost = m.take(tick);
                log.push(format!("{cause}: {} -{lost}.", m.display_name(c)));
            }
            if m.hp > 0 && side.seeded {
                let lost = m.take(tick);
                opponent.restore(lost);
                log.push(format!("Drained {lost} HP."));
            }
            if m.hp > 0 && side.trapped > 0 {
                side.trapped -= 1;
                let lost = m.take(tick);
                log.push(format!("Trap: -{lost} HP."));
            }
        }
    }
}

/// The same resolution path for both sides, with distinct mutable references.
struct Strike<'a, C> {
    c: &'a C,
    user: &'a mut Member,
    target: &'a mut Member,
    own: &'a mut Side,
    other: &'a mut Side,
    log: &'a mut Vec<String>,
    seed: &'a mut u32,
}

impl<C: Catalog> Strike<'_, C> {
    fn roll(&mut self, limit: u32) -> u32 {
        super::sample(self.seed, limit)
    }

    fn ready(&mut self) -> bool {
        let name = self.user.display_name(self.c);
        let reason = if self.own.flinched {
            "flinched"
        } else if self.own.recharge {
            self.own.recharge = false;
            "is resting"
        } else {
            let status = self.user.status;
            match status {
                1..=7 => {
                    self.user.status -= 1;
                    "is asleep"
                }
                FREEZE if self.roll(5) != 0 => "is frozen",
                FREEZE => {
                    self.user.status = 0;
                    self.log.push(format!("{name} thawed."));
                    ""
                }
                PARALYSIS if self.roll(4) == 0 => "can't move",
                _ => "",
            }
        };
        if !reason.is_empty() {
            self.log.push(format!("{name} {reason}."));
            return false;
        }
        if self.own.confused > 0 {
            self.own.confused -= 1;
            if self.roll(3) == 0 {
                let damage = self.user.take((self.user.stats[0] / 8).max(1));
                self.log.push(format!("Confused! -{damage} HP."));
                return false;
            }
        }
        true
    }

    // Returns true only if a wild encounter ended through a skill.
    fn perform(&mut self, slot: usize, trainer: bool) -> bool {
        let choices = self.own.choices(self.user);
        let disabled = self.own.disabled;
        let blocked = self.own.disable_turns > 0 && self.user.moves[slot] == disabled;
        self.own.disable_turns = self.own.disable_turns.saturating_sub(1);
        if self.own.disable_turns == 0 {
            self.own.disabled = 0;
        }
        if !self.ready() {
            return false;
        }
        let fallback = choices.is_empty();
        let mut skill = if fallback {
            self.log.push("Desperate strike!".into());
            Skill {
                power: 40,
                effect: 42,
                accuracy: 255,
                ..Skill::default()
            }
        } else {
            if blocked || !choices.contains(&slot) {
                self.log.push("Skill disabled.".into());
                return false;
            }
            self.user.pp[slot] -= 1;
            let id = self.user.moves[slot];
            self.own.last_skill = id;
            self.log.push(format!(
                "{} used {}.",
                self.user.display_name(self.c),
                self.c.skill_name(id)
            ));
            self.c.skill(id)
        };
        if skill.effect == 9 {
            let id = self.other.last_skill;
            if id == 0 || self.c.skill(id).effect == 9 {
                self.log.push("Nothing to echo.".into());
                return false;
            }
            skill = self.c.skill(id);
            self.log.push(format!("Echo: {}.", self.c.skill_name(id)));
        }
        let effect = skill.effect;
        let self_only = skill.power == 0
            && matches!(effect, 10..=15 | 25 | 28 | 31 | 40..=41 | 44..=50 | 58..=59 | 80);
        let stage = self.own.stages[4].saturating_sub(self.other.stages[5]);
        let accuracy = scaled(u32::from(skill.accuracy), stage);
        if !self_only && effect != 17 && accuracy < 255 && self.roll(255) >= accuracy {
            self.log.push("Missed!".into());
            if effect == 39 {
                self.recoil(self.user.stats[0] / 8);
            }
            if effect == 7 {
                self.user.hp = 0;
            }
            return false;
        }
        if effect == 8 && !(1..=7).contains(&self.target.status) {
            self.log.push("Not asleep.".into());
            return false;
        }
        if effect == 32 && self.user.level < self.target.level {
            self.log.push("Too strong!".into());
            return false;
        }
        let mut damage = 0;
        if skill.power > 0 || matches!(effect, 32 | 34 | 35) {
            damage = self.damage(skill, fallback);
            if effect == 7 {
                self.user.hp = 0;
            }
            if damage == 0 {
                return false;
            }
        }
        match effect {
            3 | 8 if damage > 0 => {
                self.user.restore((damage / 2).max(1));
                self.log.push("Drained HP.".into());
            }
            42 if damage > 0 => self.recoil(damage / 4),
            75 => self.own.recharge = true,
            28 if !trainer => {
                self.log.push("Escaped!".into());
                return true;
            }
            _ if self.target.hp > 0 => self.effect(effect, damage),
            _ => {}
        }
        false
    }

    fn recoil(&mut self, amount: u16) {
        let lost = self.user.take(amount.max(1));
        self.log.push(format!("Recoil: -{lost} HP."));
    }

    fn damage(&mut self, skill: Skill, fallback: bool) -> u16 {
        let kind = skill.kind;
        let [a, b] = self.c.species(self.target.species).kinds;
        let efficacy = if fallback {
            100
        } else {
            let first = u64::from(self.c.efficacy(kind, a));
            let second = if a == b {
                100
            } else {
                u64::from(self.c.efficacy(kind, b))
            };
            first * second / 100
        };
        if efficacy == 0 {
            self.log.push("Immune!".into());
            return 0;
        }
        let special = kind >= 20;
        let attack = u64::from(self.own.stat(self.user, if special { 3 } else { 0 }));
        let defense = u64::from(self.other.stat(self.target, if special { 3 } else { 1 }));
        let power = u64::from(skill.power);
        let mut hit = 2 + (u64::from(self.user.level) + 8) * power * attack / (110 * defense);
        if !fallback && self.c.species(self.user.species).kinds.contains(&kind) {
            hit = hit * 3 / 2;
        }
        if (special && self.other.barrier) || (!special && self.other.shield) {
            hit /= 2;
        }
        let fixed = matches!(skill.effect, 32 | 34 | 35);
        if !fixed {
            if self.roll(if self.own.focused { 4 } else { 16 }) == 0 {
                self.log.push("Critical hit!".into());
                hit = hit * 3 / 2;
            }
            if efficacy > 100 {
                self.log.push("Strong hit!".into());
            }
            if efficacy < 100 {
                self.log.push("Weak hit.".into());
            }
        }
        let count = match skill.effect {
            29 => 2 + self.roll(4),
            38 | 71 => 2,
            _ => 1,
        };
        let before = self.target.hp;
        let mut hits = 0;
        for _ in 0..count {
            let amount = match skill.effect {
                32 => self.target.hp,
                34 => (self.target.hp / 2).max(1),
                35 => u16::from(self.user.level),
                _ => (hit * efficacy * u64::from(86 + self.roll(15)) / 10000)
                    .clamp(1, u16::MAX as u64) as u16,
            };
            self.target.take(amount);
            hits += 1;
            if self.target.hp == 0 {
                break;
            }
        }
        let dealt = before - self.target.hp;
        if hits > 1 {
            self.log.push(format!("{hits} hits!"));
        }
        self.log.push(format!("-{dealt} HP."));
        dealt
    }

    fn inflict(&mut self, status: u8, chance: u32, label: &str) {
        if self.target.status != 0 {
            if chance == 100 {
                self.log.push("No effect.".into());
            }
        } else if chance == 100 || self.roll(100) < chance {
            self.target.status = status;
            self.log
                .push(format!("{} {label}!", self.target.display_name(self.c)));
        }
    }

    fn stage(&mut self, index: u8, delta: i8) {
        let i = index as usize;
        let side = if delta > 0 {
            &mut self.own
        } else {
            &mut self.other
        };
        let old = side.stages[i];
        let val = old.saturating_add(delta).clamp(-6, 6);
        if old == val || (delta < 0 && side.mist) {
            self.log.push("No change.".into());
            return;
        }
        side.stages[i] = val;
        self.log.push(format!(
            "{} {}!",
            STATS[i],
            if delta > 0 { "up" } else { "down" }
        ));
    }

    fn effect(&mut self, effect: u8, damage: u16) {
        match effect {
            1 => {
                let sleep = 2 + self.roll(3) as u8;
                self.inflict(sleep, 100, "asleep");
            }
            2 | 71 => self.inflict(POISON, 20, "poisoned"),
            4 | 72 => self.inflict(BURN, if effect == 4 { 10 } else { 30 }, "burned"),
            5 | 73 => self.inflict(FREEZE, if effect == 5 { 10 } else { 30 }, "frozen"),
            6 | 74 => self.inflict(PARALYSIS, if effect == 6 { 10 } else { 30 }, "paralyzed"),
            10..=15 => self.stage(effect - 10, 1),
            18..=23 => self.stage(effect - 18, -1),
            25 => {
                *self.own = Side::default();
                *self.other = Side::default();
                self.log.push("Field cleared.".into());
            }
            30 if self.roll(100) < 25 => self.other.flinched = true,
            31 => {
                self.user.hp = self.user.stats[0];
                self.user.status = 2;
                self.log.push("Slept to heal.".into());
            }
            36 => {
                self.other.trapped = 2 + self.roll(3) as u8;
                self.log.push("Trapped!".into());
            }
            40 => {
                self.own.mist = true;
                self.log.push("Stats guarded.".into());
            }
            41 => {
                self.own.focused = true;
                self.log.push("Focused!".into());
            }
            43 | 70 if effect == 43 || self.roll(100) < 25 => {
                self.other.confused = 2 + self.roll(3) as u8;
                self.log.push("Confused!".into());
            }
            44..=49 => self.stage(effect - 44, 2),
            50 => {
                self.user.restore((self.user.stats[0] / 2).max(1));
                self.log.push("Recovered HP.".into());
            }
            52..=57 => self.stage(effect - 52, -2),
            58 => {
                self.own.barrier = true;
                self.log.push("Barrier up!".into());
            }
            59 => {
                self.own.shield = true;
                self.log.push("Shield up!".into());
            }
            60 => self.inflict(POISON, 100, "poisoned"),
            61 => self.inflict(PARALYSIS, 100, "paralyzed"),
            62..=67 if self.roll(100) < 30 => self.stage(effect - 62, -1),
            76 => self.stage(0, 1),
            79 => {
                self.other.seeded = true;
                self.log.push("Seed planted.".into());
            }
            81 => {
                let choices = self.other.choices(self.target);
                if choices.is_empty() {
                    self.log.push("No effect.".into());
                    return;
                }
                let slot = choices[self.roll(choices.len() as u32) as usize];
                let id = self.target.moves[slot];
                self.other.disabled = id;
                self.other.disable_turns = 2 + self.roll(3) as u8;
                self.log
                    .push(format!("{} disabled.", self.c.skill_name(id)));
            }
            _ if damage == 0 => self.log.push("No effect.".into()),
            _ => {}
        }
    }
}
