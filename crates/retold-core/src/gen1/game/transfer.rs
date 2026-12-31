//! Import a player's 32 KiB battery save. For the reverse direction only patch
//! a copy of an existing save: the unimplemented world script state, map
//! pointers, original trainer data, nicknames and box membership must survive.
use super::catalog::Book;
use super::{
    catalog::readable,
    journey::{clean_name, Journey},
    text, Game, GameId, Progress,
};
use crate::battle::{Catalog, Member, Training};
const NAME: usize = 0x2598;
const END: usize = 0x3523;
const TEAM: usize = 0x2f2c;
fn sum(s: &[u8]) -> u8 {
    checksum(&s[NAME..END])
}
fn good(s: &[u8]) -> bool {
    s.len() == 32768 && s[END] == sum(s)
}
fn stack(s: &[u8], at: usize, capacity: usize) -> Option<Vec<(u8, u8)>> {
    let n = usize::from(s[at]);
    if n > capacity || s[at + 1 + n * 2] != 255 {
        return None;
    }
    Some(
        s[at + 1..at + 1 + 2 * n]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| (p[0], p[1]))
            .collect(),
    )
}
fn parse_cash(s: &[u8]) -> Option<u32> {
    s.iter().try_fold(0u32, |v, &b| {
        ((b >> 4) < 10 && b & 15 < 10).then_some(v * 100 + u32::from(b >> 4) * 10 + u32::from(b & 15))
    })
}
fn put_cash(s: &mut [u8], mut cash: u32) {
    for b in s.iter_mut().rev() {
        *b = (((cash / 10) % 10) * 16 + cash % 10) as u8;
        cash /= 100;
    }
}
fn write_stack(s: &mut [u8], at: usize, rows: &[(u8, u8)]) {
    s[at] = rows.len() as u8;
    for (n, &(id, count)) in rows.iter().enumerate() {
        s[at + 1 + n * 2] = id;
        s[at + 2 + n * 2] = count;
    }
    s[at + 1 + rows.len() * 2] = 255;
}
fn put_name(s: &mut [u8], at: usize, name: &str) {
    let bytes = text::encode(name);
    s[at..at + bytes.len()].copy_from_slice(&bytes);
    s[at + bytes.len()] = 0x50;
}
// The active box in the main save is newer than its mirror. The other
// eleven are meaningful only after the cartridge initialized box switching.
const ACTIVE: usize = 0x30c0;
const BOX_ID: usize = 0x284c;
const BOX_SIZE: usize = 0x462;
const BOXES: usize = 12;
const SLOTS: usize = 20;
const BANK: usize = 0x2000;
const GROUP: usize = BOXES / 2;
const GROUP_SUM: usize = GROUP * BOX_SIZE;
const NAMES: usize = 11;

fn checksum(bytes: &[u8]) -> u8 {
    !bytes.iter().fold(0u8, |a, b| a.wrapping_add(*b))
}

fn box_bank(index: usize) -> usize {
    (2 + index / GROUP) * BANK
}
fn mirror(index: usize) -> usize {
    box_bank(index) + index % GROUP * BOX_SIZE
}
fn bank_valid(s: &[u8], base: usize) -> bool {
    let end = base + GROUP_SUM;
    s[end] == checksum(&s[base..end])
        && (0..GROUP).all(|k| {
            let at = base + k * BOX_SIZE;
            s[end + 1 + k] == checksum(&s[at..at + BOX_SIZE])
        })
}
fn seal_bank(s: &mut [u8], base: usize) {
    let end = base + GROUP_SUM;
    s[end] = checksum(&s[base..end]);
    for k in 0..GROUP {
        let at = base + k * BOX_SIZE;
        s[end + 1 + k] = checksum(&s[at..at + BOX_SIZE]);
    }
}

/// A roster stores the species list, then packed records, then two name
/// arrays. The cartridge slot is the identity, not the species or nickname.
#[derive(Clone, Copy)]
struct Roster {
    at: usize,
    capacity: usize,
    width: usize,
    first: usize,
}
const PARTY: Roster = Roster {
    at: TEAM,
    capacity: 6,
    width: 44,
    first: 0,
};
impl Roster {
    fn storage(index: usize, active: usize) -> Self {
        Self {
            at: if index == active { ACTIVE } else { mirror(index) },
            capacity: SLOTS,
            width: 33,
            first: 6 + index * SLOTS,
        }
    }
    fn record(self, i: usize) -> usize {
        self.at + self.capacity + 2 + i * self.width
    }
    fn owner(self, i: usize) -> usize {
        self.record(self.capacity) + i * NAMES
    }
    fn nickname(self, i: usize) -> usize {
        self.owner(self.capacity) + i * NAMES
    }
    fn read(self, src: &[u8], c: &Book) -> Option<Vec<Member>> {
        let count = usize::from(src[self.at]);
        if count > self.capacity
            || (src[self.at + count + 1] != 255 && !(count == 0 && src[self.at + 1] == 0))
        {
            return None;
        }
        let mut members = Vec::with_capacity(count);
        for i in 0..count {
            let a = &src[self.record(i)..self.record(i + 1)];
            let word = |at: usize| u16::from_be_bytes([a[at], a[at + 1]]);
            let species = a[0];
            if species != src[self.at + 1 + i] || c.dex(species) == 0 {
                return None;
            }
            let level = if self.width == 44 { a[33] } else { a[3] };
            let training = Training {
                genes: word(27),
                effort: std::array::from_fn(|n| word(17 + n * 2)),
            };
            let stats = if self.width == 44 {
                std::array::from_fn(|n| word(34 + 2 * n))
            } else {
                training.stats(c.species(species).stats, level)
            };
            let name = readable(&src[self.nickname(i)..self.nickname(i) + NAMES]);
            let member = Member {
                species,
                level,
                status: a[4],
                hp: word(1),
                stats,
                moves: a[8..12].try_into().ok()?,
                pp: std::array::from_fn(|n| a[29 + n] & 63),
                boosts: std::array::from_fn(|n| a[29 + n] >> 6),
                xp: u32::from_be_bytes([0, a[14], a[15], a[16]]),
                origin_slot: Some((self.first + i) as u8),
                nickname: if name == c.name(species) {
                    String::new()
                } else {
                    name
                },
                training: Some(training),
                pending_moves: vec![],
            };
            if !member.valid() {
                return None;
            }
            members.push(member);
        }
        Some(members)
    }
    fn write(
        self,
        out: &mut [u8],
        source: &[u8],
        c: &Book,
        members: &[&Member],
        active: usize,
        player: &str,
    ) -> Option<()> {
        if members.len() > self.capacity {
            return None;
        }
        let old_count = usize::from(source[self.at]);
        if members.is_empty() && old_count == 0 {
            return Some(());
        }
        out[self.at] = members.len() as u8;
        out[self.at + 1 + members.len()] = 255;
        for (i, &m) in members.iter().enumerate() {
            let (a, ot, nick) = (self.record(i), self.owner(i), self.nickname(i));
            let mut was_party = false;
            let mut old_species = None;
            if let Some(slot) = m.origin_slot {
                let slot = usize::from(slot);
                let from = if slot < 6 {
                    PARTY
                } else {
                    Self::storage((slot - 6) / SLOTS, active)
                };
                let j = slot - from.first;
                if j >= usize::from(source[from.at]) {
                    return None;
                }
                let b = from.record(j);
                was_party = from.width == 44;
                old_species = Some(source[b]);
                // Read the untouched source, not the output. Swaps and cycles
                // must never take a record that was already overwritten.
                out[a..a + 33].copy_from_slice(&source[b..b + 33]);
                out[ot..ot + NAMES].copy_from_slice(&source[from.owner(j)..from.owner(j) + NAMES]);
                out[nick..nick + NAMES].copy_from_slice(&source[from.nickname(j)..from.nickname(j) + NAMES]);
            } else {
                out[a..a + 33].fill(0);
                out[a + 12..a + 14].copy_from_slice(&source[0x2605..0x2607]);
                out[a + 27..a + 29].copy_from_slice(&Training::default().genes.to_be_bytes());
                out[ot..ot + NAMES].fill(0x50);
                put_name(out, ot, player);
            }
            if old_species != Some(m.species) {
                let info = c.species(m.species);
                out[a + 5..a + 7].copy_from_slice(&info.kinds);
                if old_species.is_none() {
                    out[a + 7] = info.capture;
                }
                if m.nickname.is_empty() || old_species.is_none() {
                    out[nick..nick + NAMES].fill(0x50);
                    let name = c.raw_name(m.species);
                    out[nick..nick + name.len()].copy_from_slice(&name);
                }
            }
            out[self.at + 1 + i] = m.species;
            out[a] = m.species;
            out[a + 1..a + 3].copy_from_slice(&m.hp.to_be_bytes());
            if self.width == 33 || !was_party {
                out[a + 3] = m.level;
            }
            out[a + 4] = m.status;
            out[a + 8..a + 12].copy_from_slice(&m.moves);
            out[a + 14..a + 17].copy_from_slice(&m.xp.to_be_bytes()[1..]);
            if let Some(training) = &m.training {
                for (n, effort) in training.effort.iter().enumerate() {
                    out[a + 17 + n * 2..a + 19 + n * 2].copy_from_slice(&effort.to_be_bytes());
                }
                out[a + 27..a + 29].copy_from_slice(&training.genes.to_be_bytes());
            }
            for n in 0..4 {
                out[a + 29 + n] = (m.boosts[n] << 6) | m.pp[n];
            }
            if self.width == 44 {
                out[a + 33] = m.level;
                for (n, v) in m.stats.iter().enumerate() {
                    out[a + 34 + 2 * n..a + 36 + 2 * n].copy_from_slice(&v.to_be_bytes());
                }
            }
        }
        Some(())
    }
}

fn storage(s: &[u8], c: &Book) -> Option<Vec<Member>> {
    let active = usize::from(s[BOX_ID] & 127);
    let initialized = s[BOX_ID] & 128 != 0;
    if active >= BOXES || (!initialized && active != 0) {
        return None;
    }
    if initialized && ![2 * BANK, 3 * BANK].into_iter().all(|base| bank_valid(s, base)) {
        return None;
    }
    let mut all = Vec::new();
    for k in 0..BOXES {
        if initialized || k == active {
            all.extend(Roster::storage(k, active).read(s, c)?);
        }
    }
    Some(all)
}

pub(super) fn matches(s: &[u8], j: &Journey, c: &Book) -> bool {
    good(s) && j.origin == Some(adler2::adler32_slice(s)) && check_rosters(s, j, c).is_some()
}
fn check_rosters(s: &[u8], j: &Journey, c: &Book) -> Option<()> {
    let mut originals = PARTY.read(s, c)?;
    originals.extend(storage(s, c)?);
    let mut ids = std::collections::BTreeSet::new();
    for slot in j.party.iter().chain(&j.boxed).filter_map(|m| m.origin_slot) {
        if !ids.insert(slot) {
            return None;
        }
    }
    // A pre-box Retold backup must not silently delete anything on export.
    if ids.len() != originals.len() || !originals.iter().all(|m| ids.contains(&m.origin_slot.unwrap())) {
        return None;
    }
    Some(())
}
fn write_rosters(out: &mut [u8], s: &[u8], j: &Journey, c: &Book) -> Option<()> {
    let active = usize::from(s[BOX_ID] & 127);
    let previously_initialized = s[BOX_ID] & 128 != 0;
    let initialize = !previously_initialized && j.boxed.len() > SLOTS;
    let initialized = previously_initialized || initialize;
    check_rosters(s, j, c)?;
    if initialize {
        // First use of an additional box. Only the copy is initialized.
        out[BOX_ID] |= 128;
        for k in 0..BOXES {
            out[mirror(k)] = 0;
            out[mirror(k) + 1] = 255;
        }
    }
    PARTY.write(out, s, c, &j.party.iter().collect::<Vec<_>>(), active, &j.player)?;
    let mut boxes: [Vec<&Member>; BOXES] = Default::default();
    let mut extra = Vec::new();
    for m in &j.boxed {
        match m.origin_slot {
            Some(n) if n >= 6 => boxes[(n as usize - 6) / SLOTS].push(m),
            _ => extra.push(m),
        }
    }
    for m in extra {
        let k = (0..BOXES)
            .map(|i| (i + active) % BOXES)
            .find(|&k| boxes[k].len() < SLOTS)?;
        boxes[k].push(m);
    }
    for (k, members) in boxes.iter().enumerate() {
        if !initialized && k != active {
            continue;
        }
        let group = Roster::storage(k, active);
        if !initialize || !members.is_empty() || k == active {
            group.write(out, s, c, members, active, &j.player)?;
        }
        if initialized
            && k == active
            && (initialize || out[ACTIVE..ACTIVE + BOX_SIZE] != s[ACTIVE..ACTIVE + BOX_SIZE])
        {
            out.copy_within(ACTIVE..ACTIVE + BOX_SIZE, mirror(k));
        }
    }
    if initialized {
        for base in [2 * BANK, 3 * BANK] {
            seal_bank(out, base);
        }
    }
    Some(())
}

impl Game {
    pub fn import_battery(&mut self, s: &[u8]) -> bool {
        if !good(s) {
            return false;
        }
        let (Some(bag), Some(stored), Some(cash), Some(party), Some(boxed)) = (
            stack(s, 0x25c9, 20),
            stack(s, 0x27e6, 50),
            parse_cash(&s[0x25f3..0x25f6]),
            PARTY.read(s, &self.book()),
            storage(s, &self.book()),
        ) else {
            return false;
        };
        let names = |at: usize| readable(&s[at..at + 11]);
        let flags = |at: usize| {
            (0..151u8)
                .filter(|&n| s[at + usize::from(n / 8)] & (1 << (n % 8)) != 0)
                .map(|n| n + 1)
                .collect()
        };
        let mut j = Journey {
            origin: Some(adler2::adler32_slice(s)),
            player: names(NAME),
            rival: names(0x25f6),
            cash,
            bag,
            stored,
            party,
            boxed,
            badges: s[0x2602],
            owned: flags(0x25a3),
            seen: flags(0x25b6),
            ticks: ((u64::from(s[0x2ced]) * 60 + u64::from(s[0x2cef])) * 60 + u64::from(s[0x2cf0])) * 60,
            ..Default::default()
        };
        if self.id == GameId::Yellow {
            j.bond = s[0x271c];
        }
        let c = self.book();
        let progress = if j.party.is_empty() { 0 } else { c.dex(s[0x29c3]) };
        if !clean_name(&j.player)
            || !clean_name(&j.rival)
            || Progress::load(self.id, progress).is_none()
            || (!j.party.is_empty() && progress == 0)
        {
            return false;
        }
        for m in j.party.iter().chain(&j.boxed) {
            j.seen.insert(c.dex(m.species));
            j.owned.insert(c.dex(m.species));
        }
        let mut resume = b"RTLD".to_vec();
        resume.extend([
            4,
            self.id as u8,
            s[0x260a],
            s[0x260e],
            0,
            s[0x260d],
            0,
            (s[0x2d35] >> 2) & 3,
            s[0x2611],
            progress,
        ]);
        if serde_json::to_writer(&mut resume, &j).is_err() {
            return false;
        }
        resume.extend_from_slice(s);
        resume.extend(adler2::adler32_slice(&resume).to_le_bytes());
        self.load(&resume)
    }
    pub fn export_battery(&self) -> Option<Vec<u8>> {
        self.patch_battery(self.battery.as_deref()?)
    }
    /// Export to a copy of the matching source; leave the original location
    /// and story flags untouched.
    pub fn patch_battery(&self, source: &[u8]) -> Option<Vec<u8>> {
        if !good(source)
            || self.journey.battle.is_some()
            || self.journey.learning().is_some()
            || self.journey.origin != Some(adler2::adler32_slice(source))
        {
            return None;
        }
        let j = &self.journey;
        let mut s = source.to_vec();
        for (at, name) in [(NAME, &j.player), (0x25f6, &j.rival)] {
            if readable(&source[at..at + 11]) != *name {
                put_name(&mut s, at, name);
            }
        }
        put_cash(&mut s[0x25f3..0x25f6], j.cash);
        write_stack(&mut s, 0x25c9, &j.bag);
        write_stack(&mut s, 0x27e6, &j.stored);
        write_rosters(&mut s, source, j, &self.book())?;
        for (at, dex) in [(0x25a3, &j.owned), (0x25b6, &j.seen)] {
            for &d in dex {
                let index = usize::from(d - 1);
                s[at + index / 8] |= 1 << (index % 8);
            }
        }
        if self.id == GameId::Yellow {
            s[0x271c] = j.bond;
        }
        s[END] = sum(&s);
        Some(s)
    }
}
// Artificial source image used by the Rust and iPhone tests only. Includes
// two same-species records, a stale box mirror and independent checksums.
#[cfg(any(test, feature = "simulator-fixture"))]
pub(super) fn battery(id: u8) -> Vec<u8> {
    let mut s = vec![0; 32768];
    put_name(&mut s, NAME, "June");
    put_name(&mut s, 0x25f6, "Vega");
    write_stack(&mut s, 0x25c9, &[(4, 2)]);
    write_stack(&mut s, 0x27e6, &[]);
    s[0x2602] = 3; // sample: Boulder and Cascade badges on the trainer card
    s[0x260a] = 38;
    s[0x260e] = 3;
    s[0x260d] = 6;
    s[0x29c3] = 1;
    s[0x25a3] = 7;
    s[0x25b6] = 7;
    if id == 3 {
        s[0x25a3 + 3] = 1;
        s[0x25b6 + 3] = 1;
    }
    s[0x284c] = 0x80 | 7; // current box 8, in the second bank
    s[TEAM..TEAM + 4].copy_from_slice(&[2, 1, 1, 255]);
    for i in 0..2 {
        let a = TEAM + 8 + 44 * i;
        s[a] = 1;
        s[a + 2] = 11;
        s[a + 3] = 9;
        s[a + 8] = 1;
        s[a + 29] = 0x84;
        s[a + 12] = 0x60 + i as u8;
        s[a + 27] = 0x32 + i as u8;
        s[a + 33] = 9;
        for stat in 0..5 {
            s[a + 35 + stat * 2] = 28;
        }
        put_name(&mut s, TEAM + 272 + i * 11, if i == 0 { "JAN" } else { "SAM" });
        put_name(&mut s, TEAM + 338 + i * 11, if i == 0 { "BIRCH" } else { "PINE" });
    }
    let mut fill = |at: usize, n: u8, name: &str| {
        s[at..at + 3].copy_from_slice(&[1, n, 255]);
        let a = at + 22;
        s[a] = n;
        s[a + 2] = 10;
        s[a + 3] = 8;
        s[a + 8] = 2;
        s[a + 12] = 0x9d;
        s[a + 17] = 0x41;
        s[a + 27] = 0x76;
        s[a + 29] = 0x47;
        put_name(&mut s, at + 682, "FAR");
        put_name(&mut s, at + 902, name);
    };
    fill(0x30c0, 2, "SKY");
    fill(0x4000, 3, "DAWN");
    fill(0x6000 + 0x462, 1, "STALE");
    fill(0x6000 + 5 * 0x462, 2, "DUSK");
    for base in [0x4000, 0x6000] {
        for k in 0..6 {
            let a = base + 0x462 * k;
            if s[a] == 0 {
                s[a + 1] = 255;
            }
            s[base + 0x1a4d + k] =
                255u8.wrapping_sub(s[a..a + 0x462].iter().map(|&v| u32::from(v)).sum::<u32>() as u8);
        }
        s[base + 0x1a4c] =
            255u8.wrapping_sub(s[base..base + 0x1a4c].iter().map(|&v| u32::from(v)).sum::<u32>() as u8);
    }
    s[END] = sum(&s);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn save_copy_preserves_unknown_bytes_and_refuses_bad_data() {
        for id in 1..=3 {
            let mut g = super::super::fixture::demo(id);
            let mut s = vec![0; 32768];
            s[0x2536] = 75;
            s[0x310c] = 98;
            s[0x7456] = 27;
            put_name(&mut s, NAME, "Cato");
            put_name(&mut s, 0x25f6, "Mina");
            write_stack(&mut s, 0x25c9, &[(20, 4)]);
            write_stack(&mut s, 0x27e6, &[]);
            put_cash(&mut s[0x25f3..0x25f6], 12345);
            s[0x260a] = 38;
            s[0x260d] = 6;
            s[0x260e] = 4;
            s[0x29c3] = 1;
            for at in [0x25a3, 0x25b6] {
                s[at + if id == 3 { 3 } else { 0 }] = 1;
            }
            s[TEAM..TEAM + 3].copy_from_slice(&[1, 1, 255]);
            let a = TEAM + 8;
            s[a] = 1;
            s[a + 2] = 12;
            s[a + 33] = 9;
            s[a + 8] = 1;
            s[a + 29] = 0xc5;
            for n in 0..5 {
                s[a + 35 + 2 * n] = 20;
            }
            s[END] = sum(&s);
            assert!(g.import_battery(&s));
            assert_eq!(g.journey.player, "Cato");
            assert_eq!(g.journey.party[0].hp, 12);
            assert_eq!(g.journey.cash, 12345);
            assert_eq!(g.ow.player.x, 4);
            let before = g.save();
            let mut bad = s.clone();
            bad[0x2697] ^= 1;
            assert!(!g.import_battery(&bad));
            assert!(!g.import_battery(&bad[..900]));
            assert_eq!(g.save(), before);
            g.journey.cash = 654321;
            let mut other = s.clone();
            other[0x4000] ^= 1; // unrelated cartridge with the same active party
            assert!(g.patch_battery(&other).is_none());
            let patch = g.patch_battery(&s).unwrap();
            assert!(good(&patch));
            assert!(patch
                .iter()
                .zip(s.iter())
                .enumerate()
                .all(|(i, (a, b))| a == b || (0x25f3..0x25f6).contains(&i) || i == END));
            assert!(g.import_battery(&patch));
            assert_eq!(g.journey.cash, 654321);
        }
    }
    #[test]
    fn both_box_banks_and_current_box_round_trip_without_stale_duplicates() {
        for id in 1..=3 {
            let s = battery(id);
            let mut g = super::super::fixture::demo(id);
            assert!(g.import_battery(&s));
            assert_eq!(g.journey.boxed.len(), 3, "lost boxed members in version {id}");
            assert_eq!(g.patch_battery(&s).unwrap(), s);
            let checkpoint = g.save();
            let mut g = super::super::fixture::demo(id);
            assert!(g.load(&checkpoint));
            assert_eq!(g.export_battery().as_deref(), Some(s.as_slice()));
            g.journey.party.swap(0, 1);
            let reordered = g.patch_battery(&s).unwrap();
            assert_eq!(readable(&reordered[TEAM + 338..TEAM + 349]), "PINE");
            assert_eq!(readable(&reordered[TEAM + 272..TEAM + 283]), "SAM");
            assert_eq!(reordered[TEAM + 8 + 12], 0x61);
            assert_eq!(reordered[TEAM + 8 + 27], 0x33);
            let which = g.journey.boxed.iter().position(|m| m.species == 3).unwrap();
            g.journey.party.push(g.journey.boxed.remove(which));
            g.journey.boxed.push(g.journey.party.remove(1));
            let swapped = g.patch_battery(&s).expect("party and storage exchange");
            assert_eq!(readable(&swapped[TEAM + 349..TEAM + 360]), "DAWN");
            assert_eq!(swapped[TEAM + 8 + 44 + 17], 0x41);
            assert_eq!(swapped[TEAM + 8 + 44 + 29], 0x47);
            assert!(good(&swapped));
            assert_eq!(swapped[0x4000], 0);
            assert_eq!(swapped[0x30c0], 2);
            assert_eq!(readable(&swapped[0x30c0 + 913..0x30c0 + 924]), "BIRCH");
            assert!(g.import_battery(&swapped));
            assert_eq!(g.journey.boxed.len(), 3);
            assert_eq!(g.patch_battery(&swapped).unwrap(), swapped);
        }
    }
    #[test]
    fn invalid_box_is_rejected_before_replacing_the_current_session() {
        let mut g = super::super::fixture::demo(1);
        let before = g.save();
        for offset in [0x30c0, 0x4000 + 22, 0x6000 + 5 * 0x462 + 22, 0x284c] {
            let mut s = battery(1);
            s[offset] = 255;
            s[END] = sum(&s);
            assert!(!g.import_battery(&s), "invalid field at {offset:x}");
            assert_eq!(g.save(), before);
        }
    }

    #[test]
    fn unrelated_import_and_new_game_cannot_borrow_a_previous_base() {
        let mut g = super::super::fixture::demo(1);
        let first = battery(1);
        let mut other = first.clone();
        other[0x7ff1] = 93;
        assert!(g.import_battery(&first));
        let saved = g.save();
        assert!(g.import_battery(&other));
        assert_eq!(g.export_battery().unwrap()[0x7ff1], 93);
        assert!(g.load(&saved));
        assert_eq!(g.export_battery().unwrap()[0x7ff1], 0);
        let mut broken = saved.clone();
        let last = broken.len() - 4;
        broken[last - 100] ^= 1;
        let check = adler2::adler32_slice(&broken[..last]);
        broken[last..].copy_from_slice(&check.to_le_bytes());
        assert!(!g.load(&broken));
        assert_eq!(g.save(), saved);
        g.show_title(true);
        g.choose(1);
        g.choose(0);
        assert!(g.profile("Jay", "Sky", 0));
        assert!(g.export_battery().is_none());
        assert_eq!(g.save()[4], 3);
    }
    #[test]
    fn full_pc_and_a_newly_initialized_bank_export_and_reimport() {
        let mut g = super::super::fixture::demo(1);
        let mut s = battery(1);
        s[BOX_ID] = 0;
        s[0x4000..0x8000].fill(0xff);
        s[END] = sum(&s);
        assert!(g.import_battery(&s));
        assert_eq!(g.journey.boxed.len(), 1);
        let new_member = Member::new(&g.book(), 3, 9);
        for _ in 1..240 {
            g.journey.boxed.push(new_member.clone());
        }
        let bytes = g.save();
        assert!(bytes.len() < 524288);
        assert!(g.load(&bytes));
        let image = g.export_battery().unwrap();
        assert_eq!(image[BOX_ID], 128);
        assert!(bank_valid(&image, 0x4000) && bank_valid(&image, 0x6000));
        for k in 0..12 {
            assert_eq!(image[mirror(k)], 20);
        }
        assert!(g.import_battery(&image));
        assert_eq!(g.journey.boxed.len(), 240);
        assert_eq!(g.journey.boxed[239].level, 9);
        assert_eq!(g.export_battery().unwrap(), image);
    }
}
