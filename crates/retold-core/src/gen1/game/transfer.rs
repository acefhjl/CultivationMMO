//! Import a player's 32 KiB battery save. For the reverse direction only patch
//! a copy of an existing save: the unimplemented world script state, map
//! pointers, original trainer data, nicknames and inactive boxes must survive.
use super::{
    catalog::readable,
    journey::{clean_name, Journey},
    text, Game, GameId, Progress,
};
use crate::battle::Member;
const NAME: usize = 0x2598;
const END: usize = 0x3523;
const TEAM: usize = 0x2f2c;
fn sum(s: &[u8]) -> u8 {
    !s[NAME..END].iter().fold(0u8, |a, b| a.wrapping_add(*b))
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
            .chunks_exact(2)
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
fn read_party(s: &[u8]) -> Option<Vec<Member>> {
    let n = usize::from(s[TEAM]);
    if n > 6 || s[TEAM + 1 + n] != 255 {
        return None;
    }
    let mut out = vec![];
    for i in 0..n {
        let at = TEAM + 8 + i * 44;
        let a = &s[at..at + 44];
        let word = |i: usize| u16::from_be_bytes([a[i], a[i + 1]]);
        if a[0] != s[TEAM + 1 + i] {
            return None;
        }
        let m = Member {
            species: a[0],
            level: a[33],
            status: a[4],
            hp: word(1),
            moves: a[8..12].try_into().ok()?,
            pp: std::array::from_fn(|n| a[29 + n] & 63),
            xp: u32::from_be_bytes([0, a[14], a[15], a[16]]),
            stats: std::array::from_fn(|n| word(34 + n * 2)),
        };
        if !m.valid() {
            return None;
        }
        out.push(m);
    }
    Some(out)
}
impl Game {
    pub fn import_battery(&mut self, s: &[u8]) -> bool {
        if !good(s) {
            return false;
        }
        let (Some(bag), Some(stored), Some(cash), Some(party)) = (
            stack(s, 0x25c9, 20),
            stack(s, 0x27e6, 50),
            parse_cash(&s[0x25f3..0x25f6]),
            read_party(s),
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
        for m in &j.party {
            j.seen.insert(c.dex(m.species));
            j.owned.insert(c.dex(m.species));
        }
        let mut resume = b"RTLD".to_vec();
        resume.extend([
            3,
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
        resume.extend(adler2::adler32_slice(&resume).to_le_bytes());
        self.load(&resume)
    }
    /// Export supported profile changes into the source, not a fabricated
    /// snapshot of map scripts. Party changes requiring identity reconstruction
    /// are refused rather than applying another creature's original metadata.
    pub fn patch_battery(&self, source: &[u8]) -> Option<Vec<u8>> {
        if !good(source)
            || self.journey.battle.is_some()
            || self.journey.origin != Some(adler2::adler32_slice(source))
        {
            return None;
        }
        let j = &self.journey;
        let old = read_party(source)?;
        if old.len() != j.party.len()
            || !j.boxed.is_empty()
            || old.iter().zip(&j.party).any(|(a, b)| a.species != b.species)
        {
            return None;
        }
        let mut s = source.to_vec();
        put_name(&mut s, NAME, &j.player);
        put_name(&mut s, 0x25f6, &j.rival);
        put_cash(&mut s[0x25f3..0x25f6], j.cash);
        write_stack(&mut s, 0x25c9, &j.bag);
        write_stack(&mut s, 0x27e6, &j.stored);
        for (i, m) in j.party.iter().enumerate() {
            let a = TEAM + 8 + i * 44;
            s[a + 1..a + 3].copy_from_slice(&m.hp.to_be_bytes());
            s[a + 4] = m.status;
            s[a + 8..a + 12].copy_from_slice(&m.moves);
            s[a + 14..a + 17].copy_from_slice(&m.xp.to_be_bytes()[1..]);
            for (n, &v) in m.pp.iter().enumerate() {
                s[a + 29 + n] = (s[a + 29 + n] & 192) | (v & 63);
            }
            s[a + 33] = m.level;
            for (n, v) in m.stats.iter().enumerate() {
                s[a + 34 + n * 2..a + 36 + n * 2].copy_from_slice(&v.to_be_bytes());
            }
        }
        if self.id == GameId::Yellow {
            s[0x271c] = j.bond;
        }
        s[END] = sum(&s);
        Some(s)
    }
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
}
