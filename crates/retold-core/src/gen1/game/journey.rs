//! The player's transferable state. Disk resumes, manual slots and rewind
//! use one format, with validation *before* the current session is changed.
use super::{catalog::Book, data, text, After, Buttons, Dir, Game, Overworld, Progress};
use crate::battle::{Battle, Catalog, Member};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(super) struct Journey {
    pub player: String,
    pub rival: String,
    pub cash: u32,
    pub steps: u64,
    pub ticks: u64,
    pub bag: Vec<(u8, u8)>,
    pub stored: Vec<(u8, u8)>,
    pub party: Vec<Member>,
    pub boxed: Vec<Member>,
    pub seen: BTreeSet<u8>,
    pub owned: BTreeSet<u8>,
    pub picked: BTreeSet<(u8, u8)>,
    pub beaten: BTreeSet<(u8, u8)>,
    pub badges: u8,
    /// Story events that are not carried by the party, bag or badge bits.
    #[serde(default)]
    pub story: u16,
    pub bond: u8,
    /// The tile last vacated by the player, in current map coordinates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trail: Option<(i16, i16)>,
    pub seed: u32,
    pub battle: Option<Battle>,
    pub opponent: Option<(u8, u8)>,
    // Identifies the exact imported base. It is never safe to overlay a
    // different game's progress just because its party happens to match.
    #[serde(default)]
    pub origin: Option<u32>,
}
impl Default for Journey {
    fn default() -> Self {
        Self {
            player: "RED".into(),
            rival: "BLUE".into(),
            cash: 3000,
            steps: 0,
            ticks: 0,
            bag: vec![],
            stored: vec![(20, 1)],
            party: vec![],
            boxed: vec![],
            seen: BTreeSet::new(),
            owned: BTreeSet::new(),
            picked: BTreeSet::new(),
            beaten: BTreeSet::new(),
            badges: 0,
            story: 0,
            bond: 90,
            trail: None,
            seed: 0x8704681c,
            battle: None,
            opponent: None,
            origin: None,
        }
    }
}
/// Oak's parcel, the item the Viridian Mart clerk hands over for him.
pub(super) const OAKS_PARCEL: u8 = 0x46;
/// Bits in `Journey::story`. Bit 7 and up record a badge shown at a checkpoint.
pub(super) const STORY_POKEDEX: u16 = 1;
/// The rival waits on Route 22 for the first meeting there.
pub(super) const STORY_R22_RIVAL: u16 = 2;
/// Oak handed over five Poké Balls after that battle.
pub(super) const STORY_OAK_BALLS: u16 = 4;
/// POKé BALL item number.
pub(super) const POKE_BALL: u8 = 4;
/// Yellow's old man has finished his catching demonstration.
pub(super) const STORY_OLD_MAN: u16 = 8;
/// The old man's demonstration battle is in progress.
pub(super) const STORY_DEMO: u16 = 16;
/// Yellow's rival raised a Jolteon after the Route 22 battle.
pub(super) const STORY_RIVAL_JOLTEON: u16 = 32;
/// The Champion has been beaten.
pub(super) const STORY_CHAMPION: u16 = 64;


pub(super) fn clean_name(name: &str) -> bool {
    (1..=7).contains(&name.len())
        && name.trim() == name
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b" -.'".contains(&c))
}
pub(super) fn add(stack: &mut Vec<(u8, u8)>, id: u8, max: usize) -> bool {
    if id == 0 || id == 255 {
        return false;
    }
    if let Some((_, n)) = stack.iter_mut().find(|p| p.0 == id) {
        if *n >= 99 {
            return false;
        }
        *n += 1;
    } else if stack.len() < max {
        stack.push((id, 1));
    } else {
        return false;
    }
    true
}
pub(super) fn take(stack: &mut Vec<(u8, u8)>, index: usize) {
    if stack[index].1 == 1 {
        stack.remove(index);
    } else {
        stack[index].1 -= 1;
    }
}
impl Journey {
    pub fn random(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.seed
    }
    pub fn heal(&mut self, c: &Book) {
        for m in &mut self.party {
            m.heal(c);
        }
        self.bond = self.bond.saturating_add(4);
    }
    pub fn register(&mut self, c: &Book, m: Member) {
        if !m.valid() {
            return;
        }
        let dex = c.dex(m.species);
        self.seen.insert(dex);
        self.owned.insert(dex);
        if self.party.len() < 6 {
            self.party.push(m);
        } else if self.boxed.len() < 240 {
            self.boxed.push(m);
        }
    }
    pub(super) fn learning(&self) -> Option<(usize, u8)> {
        self.party
            .iter()
            .enumerate()
            .find_map(|(n, m)| m.pending_moves.first().map(|&id| (n, id)))
    }
    fn valid(&self, c: &Book) -> bool {
        let member = |m: &Member| {
            m.valid()
                && c.dex(m.species) != 0
                && m.pp.iter().all(|&n| n < 64)
                && m.xp <= 0xffffff
                && m.moves.iter().all(|&v| v <= 165)
                && m.stats.iter().all(|&x| x <= 999)
        };
        let stack = |v: &[(u8, u8)]| {
            v.iter().all(|&(i, n)| i > 0 && i < 255 && (1..=99).contains(&n))
                && v.iter().map(|p| p.0).collect::<BTreeSet<_>>().len() == v.len()
        };
        clean_name(&self.player)
            && clean_name(&self.rival)
            && self.cash <= 999999
            && self.party.len() <= 6
            && self.boxed.len() <= 240
            && self.bag.len() <= 20
            && self.stored.len() <= 50
            && stack(&self.bag)
            && stack(&self.stored)
            && self.seen.iter().all(|d| (1..=151).contains(d))
            && self.owned.is_subset(&self.seen)
            && self.party.iter().chain(&self.boxed).all(member)
            && self.boxed.iter().all(|m| m.pending_moves.is_empty())
            && self.party.iter().all(|m| {
                m.pending_moves.is_empty()
                    || (!m.moves.contains(&0)
                        && m.pending_moves.len() <= 165
                        && m.pending_moves.iter().enumerate().all(|(i, &id)| {
                            (1..=165).contains(&id)
                                && (1..=63).contains(&c.skill(id).pp)
                                && !m.moves.contains(&id)
                                && !m.pending_moves[..i].contains(&id)
                        }))
            })
            && self.battle.as_ref().map_or(self.opponent.is_none(), |b| {
                !b.ended
                    && !b.foes.is_empty()
                    && b.foes.len() <= 6
                    && b.participants >> self.party.len() == 0
                    && b.foes.iter().all(|m| member(m) && m.pending_moves.is_empty())
                    && self
                        .party
                        .first()
                        .is_some_and(|m| m.hp > 0 && b.valid_state(c, m))
                    && b.trainer == self.opponent.is_some()
                    && b.foes[0].hp > 0
            })
    }
}
impl Game {
    pub(super) fn book(&self) -> Book<'_> {
        Book {
            rom: &self.rom,
            id: self.id,
        }
    }
    pub(super) fn apply_objects(&mut self) {
        self.update_lab();
        let map = self.map_id();
        if let Some(key) = self.lab_rival_key() {
            if self.journey.beaten.contains(&key) {
                self.ow.npcs.retain(|n| n.index != key.1);
            }
        }
        self.story_objects(map);
        self.ow.npcs.retain(|n| {
            !matches!(n.kind, data::ObjectKind::Item(_)) || !self.journey.picked.contains(&(map, n.index))
        });
    }
    pub(super) fn starter(&mut self, dex: u8) {
        let c = Book {
            rom: &self.rom,
            id: self.id,
        };
        if let Some(id) = c.index(dex) {
            self.journey.register(&c, Member::new(&c, id, 5));
        }
    }
    pub fn save(&self) -> Vec<u8> {
        let p = &self.ow.player;
        let mut out = b"RTLD".to_vec();
        // Keep a cartridge import and its matching source together. Version 4
        // appends the fixed-size source image before the checksum. Normal
        // Retold saves continue using v3, with no extra bytes.
        out.extend([
            if self.battery.is_some() { 4 } else { 3 },
            self.id as u8,
            self.map_id(),
        ]);
        out.extend((p.x as i16).to_le_bytes());
        out.extend((p.y as i16).to_le_bytes());
        out.extend([p.facing as u8, self.ow.last_map, self.progress.save()]);
        if serde_json::to_writer(&mut out, &self.journey).is_err() {
            return vec![];
        }
        if let Some(battery) = &self.battery {
            out.extend_from_slice(battery);
        }
        let check = adler2::adler32_slice(&out);
        out.extend(check.to_le_bytes());
        out
    }
    pub fn load(&mut self, data: &[u8]) -> bool {
        if !(12..=524288).contains(&data.len())
            || &data[..4] != b"RTLD"
            || data[5] != self.id as u8
            || data[11] > 3
        {
            return false;
        }
        let mut battery = None;
        let (progress, journey) = match data[4] {
            1 if data.len() <= 13 => (Progress::Exploring, Journey::default()),
            2 if data.len() == 14 => {
                let Some(progress) = Progress::load(self.id, data[13]) else {
                    return false;
                };
                let mut j = Journey::default();
                let c = self.book();
                if let Progress::Partner(dex) = progress {
                    if let Some(species) = c.index(dex) {
                        j.register(&c, Member::new(&c, species, 5));
                    }
                }
                (progress, j)
            }
            3 | 4 if data.len() > 18 => {
                let end = data.len() - 4;
                if adler2::adler32_slice(&data[..end]).to_le_bytes() != data[end..] {
                    return false;
                }
                let Some(progress) = Progress::load(self.id, data[13]) else {
                    return false;
                };
                let end = if data[4] == 4 {
                    if end <= 14 + 32768 {
                        return false;
                    }
                    battery = Some(&data[end - 32768..end]);
                    end - 32768
                } else {
                    end
                };
                let Ok(j) = serde_json::from_slice::<Journey>(&data[14..end]) else {
                    return false;
                };
                if !j.valid(&self.book())
                    || battery.is_some_and(|s| !super::transfer::matches(s, &j, &self.book()))
                {
                    return false;
                }
                (progress, j)
            }
            _ => return false,
        };
        let x = i16::from_le_bytes([data[7], data[8]]) as i32;
        let y = i16::from_le_bytes([data[9], data[10]]) as i32;
        let last = *data.get(12).unwrap_or(&self.lay.pallet_town);
        let Some(ow) = Overworld::new(&self.rom, self.lay, data[6], x, y, Dir::from_u8(data[11]), last)
        else {
            return false;
        };
        if !ow.map.inside(x, y) {
            return false;
        }
        self.ow = ow;
        self.progress = progress;
        self.player_name = text::encode(&journey.player);
        self.rival_name = text::encode(&journey.rival);
        self.journey = journey;
        self.battery = battery.map(<[u8]>::to_vec);
        self.apply_objects();
        self.prev = Buttons::empty();
        self.after = After::Close;
        self.textbox = None;
        self.fade = None;
        self.ui.reset(&self.journey);
        self.load_sprites();
        self.render();
        true
    }
}
