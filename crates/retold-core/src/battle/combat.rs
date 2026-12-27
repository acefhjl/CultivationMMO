//! The same strike pipeline runs for both combatants. The roster holds HP,
//! lasting ailments and original move PP; Side holds only battle-local changes.
use super::{effect as fx, Battle, Catalog, FollowUp, Loan, Member, Side, Skill};

const POISON: u8 = 8;
const BURN: u8 = 16;
const FREEZE: u8 = 32;
const PARALYSIS: u8 = 64;
const STATS: [&str; 6] = ["Attack", "Defense", "Speed", "Special", "Accuracy", "Evasion"];

fn scaled(value: u32, stage: i8) -> u32 {
    let s = i32::from(stage.clamp(-6, 6));
    value * (2 + s.max(0)) as u32 / (2 - s.min(0)) as u32
}

impl Side {
    pub(crate) fn choices(&self, m: &Member) -> Vec<usize> {
        self.loadout(m)
            .into_iter()
            .enumerate()
            .filter_map(|(i, (id, pp))| (id != 0 && pp != 0 && !self.disabled_move(id)).then_some(i))
            .collect()
    }

    fn stat(&self, member: &Member, index: usize) -> u32 {
        let base = self.copied_stats.map_or(member.stats[index + 1], |v| v[index]);
        let mut value = scaled(u32::from(base), self.stages[index]);
        if index == 0 && member.status == BURN {
            value /= 2;
        }
        if index == 2 && member.status == PARALYSIS {
            value /= 4;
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
        slot: Option<usize>,
        counter: &mut u16,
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
            counter,
            coins: &mut self.coins,
        };
        turn.perform(slot, self.trainer)
    }
    pub(super) fn residual(&mut self, c: &impl Catalog, player: &mut Member, log: &mut Vec<String>) {
        let foe = &mut self.foes[0];
        for i in 0..2 {
            let (m, opponent) = if i == 0 {
                (&mut *player, &mut *foe)
            } else {
                (&mut *foe, &mut *player)
            };
            let side = &mut self.sides[i];
            let tick = (m.stats[0] / 16).max(1);
            if m.status != POISON {
                side.toxic = 0;
            }
            if matches!(m.status, POISON | BURN) {
                let cause = if m.status == POISON { "Poison" } else { "Burn" };
                let lost = m.take(tick.saturating_mul(u16::from(side.toxic.max(1))));
                if side.toxic > 0 {
                    side.toxic = side.toxic.saturating_add(1).min(15);
                }
                log.push(format!("{cause}: {} -{lost}.", m.display_name(c)));
            }
            if m.hp > 0 && side.seeded {
                let lost = m.take(tick);
                opponent.restore(lost);
                log.push(format!("Drained {lost} HP."));
            }
        }
    }
}

struct Strike<'a, C> {
    c: &'a C,
    user: &'a mut Member,
    target: &'a mut Member,
    own: &'a mut Side,
    other: &'a mut Side,
    log: &'a mut Vec<String>,
    seed: &'a mut u32,
    counter: &'a mut u16,
    coins: &'a mut u32,
}

impl<C: Catalog> Strike<'_, C> {
    fn roll(&mut self, limit: u32) -> u32 {
        super::sample(self.seed, limit)
    }

    fn ready(&mut self) -> bool {
        let name = self.user.display_name(self.c);
        let reason = if self.own.trapped > 0 {
            "is trapped"
        } else if self.own.flinched {
            "flinched"
        } else if self.own.recharge {
            self.own.recharge = false;
            "is recharging"
        } else {
            let status = self.user.status;
            match status {
                1..=7 => {
                    self.user.status -= 1;
                    if self.user.status == 0 {
                        "woke up"
                    } else {
                        "is asleep"
                    }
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
    fn perform(&mut self, command: Option<usize>, trainer: bool) -> bool {
        let slot = command.unwrap_or(0);
        let (selected, pp) = self.own.loadout(self.user)[slot];
        let blocked = self.own.disabled_move(selected) || selected == 0 || pp == 0;
        self.own.disable_turns = self.own.disable_turns.saturating_sub(1);
        if self.own.disable_turns == 0 {
            self.own.disabled = 0;
        }
        if !self.ready() {
            // Interrupted preparations never leave a combatant unhittable.
            if self.own.trapped == 0 {
                // The target has already committed to waiting. Do not make it
                // attack with slot zero if the binder is interrupted first.
                if matches!(self.own.follow_up, Some(FollowUp::Bind { .. })) {
                    self.other.trapped = 1;
                }
                self.own.follow_up = None;
            }
            return false;
        }
        let follow = self.own.follow_up.take();
        let fallback = follow.is_none() && command.is_none();
        let Some((id, skill)) = self.choose_skill(slot, selected, follow, fallback, blocked) else {
            return false;
        };
        if self.advance(id, skill.effect, follow) {
            return false;
        }
        self.resolve(id, skill, slot, fallback, trainer)
    }

    fn choose_skill(
        &mut self,
        slot: usize,
        selected: u8,
        follow: Option<FollowUp>,
        fallback: bool,
        blocked: bool,
    ) -> Option<(u8, Skill)> {
        let mut id;
        let mut skill;
        if let Some(next) = follow {
            id = next.id();
            skill = self.c.skill(id);
        } else if fallback {
            id = 0;
            self.log.push("Desperate strike!".into());
            skill = Skill {
                power: 40,
                effect: fx::RECOIL,
                accuracy: 255,
                ..Skill::default()
            };
        } else {
            if blocked {
                self.log.push("Skill disabled.".into());
                return None;
            }
            if let Some(loan) = &mut self.own.borrowed[slot] {
                loan.pp -= 1;
            } else {
                self.user.pp[slot] -= 1;
            }
            id = selected;
            skill = self.c.skill(id);
            self.own.last_skill = id;
            self.log.push(format!(
                "{} used {}.",
                self.user.display_name(self.c),
                self.c.skill_name(id)
            ));
            if matches!(skill.effect, fx::ECHO | fx::RANDOM) {
                let source = if skill.effect == fx::ECHO {
                    self.other.last_skill
                } else {
                    // Choose only from actual, usable records. Never recurse into
                    // another random or echo command, even for a sparse catalog.
                    let options: Vec<u8> = (1..=165)
                        .filter(|&n| {
                            let s = self.c.skill(n);
                            s.pp > 0 && !matches!(s.effect, fx::RANDOM | fx::ECHO)
                        })
                        .collect();
                    if options.is_empty() {
                        0
                    } else {
                        options[self.roll(options.len() as u32) as usize]
                    }
                };
                let found = self.c.skill(source);
                if source == 0 || found.pp == 0 || matches!(found.effect, fx::ECHO | fx::RANDOM) {
                    self.log.push("No move to call.".into());
                    return None;
                }
                id = source;
                skill = found;
                self.log.push(format!("Called {}.", self.c.skill_name(id)));
            }
        }
        Some((id, skill))
    }

    // True when preparation, waiting or a stored hit used this turn.
    fn advance(&mut self, id: u8, effect: u8, follow: Option<FollowUp>) -> bool {
        let name = self.user.display_name(self.c);
        match follow {
            Some(FollowUp::Store { left, taken, .. }) => {
                if left > 1 {
                    self.own.follow_up = Some(FollowUp::Store {
                        id,
                        left: left - 1,
                        taken,
                    });
                    self.log.push(format!("{name} is storing energy."));
                } else if taken == 0 {
                    self.log.push("No energy stored.".into());
                } else {
                    self.log.push(format!("{name} released stored energy!"));
                    self.direct(taken.saturating_mul(2));
                }
                return true;
            }
            Some(FollowUp::Bind { left, damage, .. }) => {
                if left > 1 {
                    self.own.follow_up = Some(FollowUp::Bind {
                        id,
                        left: left - 1,
                        damage,
                    });
                    self.other.trapped = left - 1;
                }
                self.log.push(format!("{name} held on!"));
                self.direct(damage);
                return true;
            }
            Some(FollowUp::Frenzy { left, .. }) => {
                if left > 1 {
                    self.own.follow_up = Some(FollowUp::Frenzy { id, left: left - 1 });
                } else {
                    self.own.confused = 2 + self.roll(3) as u8;
                    self.log.push(format!("{name} became confused."));
                }
            }
            Some(FollowUp::Release { .. }) => self
                .log
                .push(format!("{name} released {}!", self.c.skill_name(id))),
            Some(FollowUp::Rage { .. }) => self.own.follow_up = follow,
            None => match effect {
                fx::CHARGE | fx::VANISH => {
                    let hidden = effect == fx::VANISH;
                    self.own.follow_up = Some(FollowUp::Release { id, hidden });
                    self.log.push(if hidden {
                        format!("{name} moved out of reach.")
                    } else {
                        format!("{name} is charging.")
                    });
                    return true;
                }
                fx::STORE => {
                    self.own.follow_up = Some(FollowUp::Store {
                        id,
                        left: 2 + self.roll(2) as u8,
                        taken: 0,
                    });
                    self.log.push(format!("{name} is storing energy."));
                    return true;
                }
                fx::FRENZY => {
                    self.own.follow_up = Some(FollowUp::Frenzy {
                        id,
                        left: 2 + self.roll(2) as u8,
                    })
                }
                fx::RAGE => self.own.follow_up = Some(FollowUp::Rage { id }),
                _ => {}
            },
        }
        false
    }

    fn resolve(&mut self, id: u8, skill: Skill, slot: usize, fallback: bool, trainer: bool) -> bool {
        let effect = skill.effect;
        let self_only = matches!(effect,
            fx::UP..=15 | fx::COPY_TYPE | fx::CLEAR | fx::ESCAPE | fx::REST | fx::MIST | fx::FOCUS |
            fx::UP_TWO..=49 | fx::HEAL | fx::DECOY | fx::TRANSFORM | fx::BARRIER | fx::SHIELD | fx::IDLE
        );
        let stage = self.own.stages[4].saturating_sub(self.other.stages[5]);
        let accuracy = scaled(u32::from(skill.accuracy), stage);
        let unreachable = matches!(self.other.follow_up, Some(FollowUp::Release { hidden: true, .. }));
        if !self_only
            && effect != fx::SURE_HIT
            && (unreachable || (accuracy < 255 && self.roll(255) >= accuracy))
        {
            if effect == fx::RAGE {
                self.own.follow_up = None;
            }
            self.log.push("Missed!".into());
            if effect == fx::CRASH {
                self.recoil(self.user.stats[0] / 8);
            }
            if effect == fx::BURST {
                self.user.hp = 0;
            }
            return false;
        }
        if effect == fx::SLEEP_DRAIN && !(1..=7).contains(&self.target.status) {
            self.log.push("Not asleep.".into());
            return false;
        }
        if effect == fx::KNOCKOUT && self.own.speed(self.user) < self.other.speed(self.target) {
            self.log.push("Too fast!".into());
            return false;
        }
        if effect == fx::COUNTER {
            if *self.counter == 0 {
                self.log.push("No hit to counter.".into());
            } else {
                self.direct(self.counter.saturating_mul(2));
            }
            return false;
        }
        let protected = self.other.decoy > 0;
        let mut damage = 0;
        if !self_only && (skill.power > 0 || is_fixed(effect)) {
            damage = self.damage(skill, fallback);
            if effect == fx::BURST {
                self.user.hp = 0;
            }
            if damage == 0 {
                if effect == fx::RAGE {
                    self.own.follow_up = None;
                }
                return false;
            }
            if !protected && self.c.counterable(skill.kind) {
                *self.counter = damage;
            }
        }
        if protected && !self_only && damage == 0 {
            self.log.push("Blocked by the decoy.".into());
            return false;
        }
        match effect {
            fx::DRAIN | fx::SLEEP_DRAIN if damage > 0 && !protected => {
                self.user.restore((damage / 2).max(1));
                self.log.push("Drained HP.".into());
            }
            fx::RECOIL if damage > 0 => self.recoil(damage / 4),
            fx::COINS if damage > 0 => {
                *self.coins = self
                    .coins
                    .saturating_add(u32::from(self.user.level) * 2)
                    .min(999999);
                self.log.push("Coins scattered!".into());
            }
            fx::RECHARGE if self.target.hp > 0 => self.own.recharge = true,
            fx::BIND if self.target.hp > 0 && !protected && damage > 0 => {
                let left = self.hit_count() - 1;
                self.other.trapped = left;
                self.own.follow_up = Some(FollowUp::Bind { id, left, damage });
                self.log.push("Trapped!".into());
            }
            fx::ESCAPE if !trainer => {
                self.log.push("Escaped!".into());
                return true;
            }
            _ if self.target.hp > 0 && (!protected || self_only) => self.effect(effect, damage, slot),
            _ => {}
        }
        false
    }

    fn recoil(&mut self, amount: u16) {
        let lost = self.user.take(amount.max(1));
        self.log.push(format!("Recoil: -{lost} HP."));
    }
    fn hit_count(&mut self) -> u8 {
        match self.roll(8) {
            0..=2 => 2,
            3..=5 => 3,
            6 => 4,
            _ => 5,
        }
    }
    fn direct(&mut self, amount: u16) -> u16 {
        if self.other.decoy > 0 {
            let dealt = self.other.decoy.min(amount);
            self.other.decoy -= dealt;
            let message = if self.other.decoy == 0 {
                "The decoy broke!"
            } else {
                "The decoy took the hit."
            };
            self.log.push(message.into());
            return dealt;
        }
        let dealt = self.target.take(amount);
        if let Some(FollowUp::Store { taken, .. }) = &mut self.other.follow_up {
            *taken = taken.saturating_add(dealt);
        }
        if dealt > 0 && self.target.hp > 0 && matches!(self.other.follow_up, Some(FollowUp::Rage { .. })) {
            let stage = &mut self.other.stages[0];
            *stage = stage.saturating_add(1).min(6);
            self.log.push("Attack rose in response!".into());
        }
        self.log
            .push(format!("{} lost {dealt} HP.", self.target.display_name(self.c)));
        dealt
    }
    fn damage(&mut self, skill: Skill, fallback: bool) -> u16 {
        let kind = skill.kind;
        let [a, b] = self.other.types(self.c, self.target);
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
        if !fallback && self.own.types(self.c, self.user).contains(&kind) {
            hit = hit * 3 / 2;
        }
        if (special && self.other.barrier) || (!special && self.other.shield) {
            hit /= 2;
        }
        if !is_fixed(skill.effect) {
            let odds = if skill.effect == fx::HIGH_CRIT {
                2
            } else if self.own.focused {
                4
            } else {
                16
            };
            if self.roll(odds) == 0 {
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
            fx::MULTI => self.hit_count(),
            fx::DOUBLE | fx::STING_TWICE => 2,
            _ => 1,
        };
        let mut total = 0u16;
        let mut hits = 0;
        let decoy = self.other.decoy > 0;
        for _ in 0..count {
            let amount = match skill.effect {
                fx::KNOCKOUT => self.target.hp,
                fx::HALF => (self.target.hp / 2).max(1),
                fx::LEVEL => u16::from(self.user.level),
                fx::FIXED_20 => 20,
                fx::FIXED_40 => 40,
                fx::VARIABLE => 1 + self.roll(u32::from(self.user.level) * 3 / 2) as u16,
                _ => (hit
                    .saturating_mul(efficacy)
                    .saturating_mul(u64::from(86 + self.roll(15)))
                    / 10000)
                    .clamp(1, u16::MAX as u64) as u16,
            };
            total = total.saturating_add(self.direct(amount));
            hits += 1;
            if self.target.hp == 0 || (decoy && self.other.decoy == 0) {
                break;
            }
        }
        if hits > 1 {
            self.log.push(format!("{hits} hits!"));
        }
        total
    }

    fn inflict(&mut self, status: u8, chance: u32, label: &str) -> bool {
        let types = self.other.types(self.c, self.target);
        if self.target.status != 0 || self.c.immune_to_status(types, status) {
            if chance == 100 {
                self.log.push("No effect.".into());
            }
            return false;
        }
        if chance < 100 && self.roll(100) >= chance {
            return false;
        }
        self.target.status = status;
        self.log
            .push(format!("{} {label}!", self.target.display_name(self.c)));
        true
    }
    fn stage(&mut self, index: u8, delta: i8) {
        let i = index as usize;
        let side = if delta > 0 { &mut self.own } else { &mut self.other };
        let old = side.stages[i];
        let val = old.saturating_add(delta).clamp(-6, 6);
        if old == val || (delta < 0 && side.mist) {
            self.log.push("No change.".into());
            return;
        }
        side.stages[i] = val;
        self.log
            .push(format!("{} {}!", STATS[i], if delta > 0 { "up" } else { "down" }));
    }
    fn effect(&mut self, effect: u8, damage: u16, slot: usize) {
        match effect {
            fx::SLEEP => {
                let sleep = 2 + self.roll(3) as u8;
                self.inflict(sleep, 100, "asleep");
            }
            fx::VENOM_HIT | fx::STING_TWICE | fx::STRONG_VENOM_HIT => {
                self.inflict(
                    POISON,
                    if effect == fx::STRONG_VENOM_HIT { 40 } else { 20 },
                    "poisoned",
                );
            }
            fx::BURN_HIT | fx::HOT_HIT => {
                self.inflict(BURN, if effect == fx::HOT_HIT { 30 } else { 10 }, "burned");
            }
            fx::FREEZE_HIT | fx::COLD_HIT => {
                self.inflict(FREEZE, if effect == fx::COLD_HIT { 30 } else { 10 }, "frozen");
            }
            fx::SHOCK_HIT | fx::STATIC_HIT => {
                self.inflict(
                    PARALYSIS,
                    if effect == fx::STATIC_HIT { 30 } else { 10 },
                    "paralyzed",
                );
            }
            fx::UP..=15 => self.stage(effect - fx::UP, 1),
            fx::DOWN..=23 => self.stage(effect - fx::DOWN, -1),
            fx::COPY_TYPE => {
                self.own.kinds = Some(self.other.types(self.c, self.target));
                self.log.push("Matched the opponent's type.".into());
            }
            fx::CLEAR => {
                // Do not erase move loans, decoys, or outstanding prepaid commands.
                self.own.clear_modifiers();
                self.other.clear_modifiers();
                self.log.push("Field cleared.".into());
            }
            fx::FLINCH | fx::STRONG_FLINCH => {
                if self.roll(100) < if effect == fx::FLINCH { 10 } else { 30 } {
                    self.other.flinched = true;
                }
            }
            fx::REST if self.user.hp < self.user.stats[0] => {
                self.user.hp = self.user.stats[0];
                self.user.status = 2;
                self.own.toxic = 0;
                self.log.push("Slept to heal.".into());
            }
            fx::MIST => {
                self.own.mist = true;
                self.log.push("Stats guarded.".into());
            }
            fx::FOCUS => {
                self.own.focused = true;
                self.log.push("Focused!".into());
            }
            fx::CONFUSE | fx::CONFUSE_HIT if effect == fx::CONFUSE || self.roll(100) < 25 => {
                self.other.confused = 2 + self.roll(3) as u8;
                self.log.push("Confused!".into());
            }
            fx::UP_TWO..=49 => self.stage(effect - fx::UP_TWO, 2),
            fx::HEAL if self.user.hp < self.user.stats[0] => {
                self.user.restore((self.user.stats[0] / 2).max(1));
                self.log.push("Recovered HP.".into());
            }
            fx::DOWN_TWO..=57 => self.stage(effect - fx::DOWN_TWO, -2),
            fx::BARRIER => {
                self.own.barrier = true;
                self.log.push("Barrier up!".into());
            }
            fx::SHIELD => {
                self.own.shield = true;
                self.log.push("Shield up!".into());
            }
            fx::POISON | fx::TOXIC => {
                let toxic = effect == fx::TOXIC;
                if self.inflict(POISON, 100, if toxic { "badly poisoned" } else { "poisoned" }) && toxic {
                    self.other.toxic = 1;
                }
            }
            fx::PARALYZE => {
                self.inflict(PARALYSIS, 100, "paralyzed");
            }
            fx::DROP_HIT..=67 if self.roll(100) < 30 => self.stage(effect - fx::DROP_HIT, -1),
            fx::DECOY => {
                let cost = (self.user.stats[0] / 4).max(1);
                if self.own.decoy != 0 || self.user.hp <= cost {
                    self.log.push("Cannot make a decoy.".into());
                    return;
                }
                self.user.take(cost);
                self.own.decoy = cost + 1;
                self.log.push(format!("Created a decoy for {cost} HP."));
            }
            fx::TRANSFORM if self.other.copied_stats.is_none() => {
                self.own.kinds = Some(self.other.types(self.c, self.target));
                self.own.stages = self.other.stages;
                self.own.copied_stats = Some(std::array::from_fn(|i| self.target.stats[i + 1]));
                self.own.borrowed = self.other.loadout(self.target).map(|(id, _)| {
                    Some(Loan {
                        id,
                        pp: if id == 0 { 0 } else { 5 },
                    })
                });
                self.log.push("Copied stats and moves for this battle.".into());
            }
            fx::BORROW => {
                let moves = self.other.loadout(self.target);
                let options: Vec<u8> = moves
                    .into_iter()
                    .map(|(id, _)| id)
                    .filter(|&id| id != 0 && self.c.skill(id).effect != fx::BORROW)
                    .collect();
                if options.is_empty() {
                    self.log.push("No move to copy.".into());
                    return;
                }
                let id = options[self.roll(options.len() as u32) as usize];
                let pp = self.own.loadout(self.user)[slot].1;
                self.own.borrowed[slot] = Some(Loan { id, pp });
                self.log.push(format!("Borrowed {}.", self.c.skill_name(id)));
            }
            fx::SEED if !self.other.seeded && !self.c.resists_seed(self.other.types(self.c, self.target)) => {
                self.other.seeded = true;
                self.log.push("Seed planted.".into());
            }
            fx::DISABLE if self.other.disable_turns == 0 => {
                let choices = self.other.choices(self.target);
                if choices.is_empty() {
                    self.log.push("No effect.".into());
                    return;
                }
                let slot = choices[self.roll(choices.len() as u32) as usize];
                let id = self.other.loadout(self.target)[slot].0;
                self.other.disabled = id;
                self.other.disable_turns = 2 + self.roll(3) as u8;
                self.log.push(format!("{} disabled.", self.c.skill_name(id)));
            }
            _ if damage == 0 => self.log.push("No effect.".into()),
            _ => {}
        }
    }
}

fn is_fixed(effect: u8) -> bool {
    matches!(
        effect,
        fx::KNOCKOUT | fx::HALF | fx::LEVEL | fx::FIXED_20 | fx::FIXED_40 | fx::VARIABLE
    )
}
