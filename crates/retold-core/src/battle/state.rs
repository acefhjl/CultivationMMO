//! Volatile battle state. A pre-paid action remembers the resolved move
//! (which can differ from the command when echoing or rolling a random move).
use super::{effect as fx, Battle, Catalog, Member, Side};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum FollowUp {
    Release { id: u8, hidden: bool },
    Store { id: u8, left: u8, taken: u16 },
    Frenzy { id: u8, left: u8 },
    Bind { id: u8, left: u8, damage: u16 },
    Rage { id: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Loan {
    pub id: u8,
    pub pp: u8,
}

impl FollowUp {
    pub(super) fn id(self) -> u8 {
        match self {
            Self::Release { id, .. }
            | Self::Store { id, .. }
            | Self::Frenzy { id, .. }
            | Self::Bind { id, .. }
            | Self::Rage { id } => id,
        }
    }
    fn valid(self, c: &impl Catalog) -> bool {
        let id = self.id();
        if !(1..=165).contains(&id) || c.skill(id).pp == 0 {
            return false;
        }
        let effect = c.skill(id).effect;
        match self {
            Self::Release { hidden, .. } => effect == if hidden { fx::VANISH } else { fx::CHARGE },
            Self::Store { left, .. } => effect == fx::STORE && (1..=3).contains(&left),
            Self::Frenzy { left, .. } => effect == fx::FRENZY && (1..=3).contains(&left),
            Self::Bind { left, damage, .. } => effect == fx::BIND && (1..=4).contains(&left) && damage > 0,
            Self::Rage { .. } => effect == fx::RAGE,
        }
    }
}

impl Side {
    pub fn committed(&self) -> bool {
        self.recharge || self.follow_up.is_some() || self.trapped != 0
    }
    pub fn next_command(&self, c: &impl Catalog) -> Option<String> {
        if self.trapped > 0 {
            return Some("Wait out trap".into());
        }
        if self.recharge {
            return Some("Recharge".into());
        }
        let next = self.follow_up?;
        let verb = match next {
            FollowUp::Release { .. } | FollowUp::Store { left: 1, .. } => "Release",
            _ => "Continue",
        };
        Some(format!("{verb} {}", c.skill_name(next.id())))
    }
    pub fn loadout(&self, m: &Member) -> [(u8, u8); 4] {
        std::array::from_fn(|i| self.borrowed[i].map_or((m.moves[i], m.pp[i]), |loan| (loan.id, loan.pp)))
    }
    pub fn disabled_move(&self, id: u8) -> bool {
        self.disable_turns > 0 && self.disabled == id
    }
    pub(super) fn priority(&self, c: &impl Catalog, m: &Member, slot: usize) -> i8 {
        if self.committed() || !self.choices(m).contains(&slot) {
            return 0;
        }
        match c.skill(self.loadout(m)[slot].0).effect {
            fx::PRIORITY => 1,
            fx::COUNTER => -1,
            _ => 0,
        }
    }
    pub(super) fn types(&self, c: &impl Catalog, m: &Member) -> [u8; 2] {
        self.kinds.unwrap_or_else(|| c.species(m.species).kinds)
    }
    pub(super) fn clear_link(&mut self) {
        self.trapped = 0;
        if matches!(self.follow_up, Some(FollowUp::Bind { .. })) {
            self.follow_up = None;
        }
    }
    pub(super) fn clear_modifiers(&mut self) {
        self.stages = [0; 6];
        self.focused = false;
        self.mist = false;
        self.barrier = false;
        self.shield = false;
        self.seeded = false;
        self.confused = 0;
        self.disabled = 0;
        self.disable_turns = 0;
        self.toxic = 0;
    }
    pub fn conditions(&self, c: &impl Catalog) -> Vec<String> {
        let mut tags = vec![];
        if let Some(next) = self.follow_up {
            let name = c.skill_name(next.id());
            tags.push(match next {
                FollowUp::Release { hidden: true, .. } => format!("Out of reach · {name}"),
                FollowUp::Release { .. } => format!("Charging · {name}"),
                FollowUp::Store { taken, .. } => format!("Stored {taken} HP"),
                FollowUp::Frenzy { .. } | FollowUp::Bind { .. } | FollowUp::Rage { .. } => {
                    format!("Locked · {name}")
                }
            });
        }
        if self.decoy > 0 {
            tags.push(format!("Decoy {} HP", self.decoy));
        }
        if self.disable_turns > 0 {
            tags.push(format!("{} disabled", c.skill_name(self.disabled)));
        }
        for (yes, name) in [
            (self.recharge, "Recharging"),
            (self.trapped > 0, "Trapped"),
            (self.confused > 0, "Confused"),
            (self.seeded, "Seeded"),
            (self.mist, "Mist"),
            (self.focused, "Focused"),
            (self.shield, "Shield"),
            (self.barrier, "Barrier"),
            (self.copied_stats.is_some(), "Transformed"),
            (
                self.kinds.is_some() && self.copied_stats.is_none(),
                "Type changed",
            ),
        ] {
            if yes {
                tags.push(name.into());
            }
        }
        for (stat, delta) in ["Attack", "Defense", "Speed", "Special", "Aim", "Evasion"]
            .into_iter()
            .zip(self.stages)
        {
            if delta != 0 {
                tags.push(format!("{stat} {delta:+}"));
            }
        }
        tags
    }
}

impl Battle {
    /// Check temporary data before replacing a session. Older saves may have
    /// a standalone trap counter with no matching sequence; it expires normally.
    pub fn valid_state(&self, c: &impl Catalog, lead: &Member) -> bool {
        let Some(foe) = self.foes.first() else {
            return false;
        };
        self.coins <= 999999 && self.sides.iter().zip([lead, foe]).enumerate().all(|(i, (s, m))| {
            s.stages.iter().all(|n| (-6..=6).contains(n))
                && s.last_skill <= 165
                && s.disabled <= 165
                && s.disable_turns <= 8
                && s.confused <= 8
                && s.trapped <= 5
                && s.toxic <= 15
                && (s.toxic == 0 || m.status == 8)
                && s.decoy <= m.stats[0]
                && !(s.recharge && s.follow_up.is_some())
                && !(s.trapped != 0 && matches!(s.follow_up, Some(FollowUp::Bind { .. })))
                && s.follow_up.is_none_or(|next| next.valid(c))
                && !matches!(s.follow_up, Some(FollowUp::Bind{ left,.. }) if self.sides[1-i].trapped != left)
                && s.copied_stats
                    .is_none_or(|v| v.iter().all(|n| (1..=999).contains(n)))
                && s.borrowed.iter().flatten().all(|b| {
                    (b.id == 0 && b.pp == 0)
                        || ((1..=165).contains(&b.id) && b.pp <= 63 && c.skill(b.id).pp > 0)
                })
        })
    }
}
