//! Read-only adapters: only table locations and record formats live in the
//! executable. Names, teams, stats, shops and encounter rates come from the
//! current file. All lists are bounded and missing records are skipped.
use crate::battle::{effect as fx, Catalog, Member, Skill, Species};
use crate::rom::{FarPtr as P, GameId, Rom};

#[derive(Clone, Copy)]
pub(super) struct Book<'a> {
    pub rom: &'a Rom,
    pub id: GameId,
}

pub(super) fn readable(bytes: &[u8]) -> String {
    let mut out = String::new();
    for &b in bytes {
        let ch = match b {
            0x50 => break,
            0x80..=0x99 => (b - 0x80 + b'A') as char,
            0xa0..=0xb9 => (b - 0xa0 + b'a') as char,
            0xf6..=0xff => (b - 0xf6 + b'0') as char,
            0x7f => ' ',
            0x9c => ':',
            0xe0 => '\'',
            0xe3 => '-',
            0xe6 => '?',
            0xe7 => '!',
            0xe8 => '.',
            0xf3 => '/',
            0xf4 => ',',
            0xba => 'é',
            0xbb => {
                out.push_str("'d");
                continue;
            }
            0xbc => {
                out.push_str("'l");
                continue;
            }
            0xbd => {
                out.push_str("'s");
                continue;
            }
            0xbe => {
                out.push_str("'t");
                continue;
            }
            0xbf => {
                out.push_str("'v");
                continue;
            }
            0xef => 'M',
            0xf5 => 'F',
            0x54 => {
                out.push_str("Poke");
                continue;
            }
            _ => continue,
        };
        out.push(ch);
    }
    out.trim().to_string()
}
impl Book<'_> {
    fn yellow(self) -> bool {
        self.id == GameId::Yellow
    }
    fn addr(self, bank: u8, rb: u16, y: u16) -> P {
        P::new(bank, if self.yellow() { y } else { rb })
    }
    fn base(self, dex: u8) -> P {
        if dex == 151 && !self.yellow() {
            P::new(1, 0x425b)
        } else {
            P::new(14, 0x43de + 28 * u16::from(dex - 1))
        }
    }
    pub fn raw_name(self, id: u8) -> Vec<u8> {
        let p = if self.yellow() {
            P::new(0x3a, 0x4000)
        } else {
            P::new(7, 0x421e)
        };
        self.rom
            .until(p.offset(u16::from(id.saturating_sub(1)) * 10), 0x50, 10)
    }
    pub fn index(self, dex: u8) -> Option<u8> {
        let p = self.addr(0x10, 0x5024, 0x50b1);
        (1..=190u8).find(|&i| self.rom.byte(p.offset(i as u16 - 1)) == dex && dex > 0)
    }
    pub fn dex(self, id: u8) -> u8 {
        if !(1..=190).contains(&id) {
            return 0;
        }
        let dex = self
            .rom
            .byte(self.addr(0x10, 0x5024, 0x50b1).offset(id as u16 - 1));
        if dex <= 151 {
            dex
        } else {
            0
        }
    }
    fn label(self, mut p: P, id: u8) -> String {
        for i in 1..=id {
            let bytes = self.rom.until(p, 0x50, 28);
            if i == id {
                return readable(&bytes);
            }
            p = p.offset(bytes.len() as u16 + 1);
        }
        String::new()
    }
    pub fn item(self, id: u8) -> String {
        if id >= 201 {
            return format!("TM{:02}", id - 200);
        }
        if id >= 196 {
            return format!("HM{:02}", id - 195);
        }
        let name = self.label(self.addr(1, 0x472b, 0x45b7), id);
        if name.is_empty() {
            format!("Item {id}")
        } else {
            name
        }
    }
    pub fn price(self, id: u8) -> u32 {
        if !(1..=96).contains(&id) {
            return 0;
        }
        let p = self.addr(1, 0x4608, 0x4494).offset(3 * (id as u16 - 1));
        let mut cost = 0;
        for b in self.rom.bytes(p, 3) {
            if b >> 4 > 9 || b & 15 > 9 {
                return 0;
            }
            cost = cost * 100 + 10 * u32::from(b >> 4) + u32::from(b & 15);
        }
        cost
    }
    pub fn stock(self, p: P) -> Vec<u8> {
        let mut ids = Vec::new();
        // The store lists start with a command and a counted list, then FF.
        let range = if self.yellow() {
            0x233b..0x23e5
        } else {
            0x2442..0x24ea
        };
        if p.addr < 0x4000 && (self.rom.byte(p) == 0xfe || range.contains(&p.addr)) {
            for i in 0..self.rom.byte(p.offset(1)).min(32) {
                let item = self.rom.byte(p.offset(2 + i as u16));
                if item == 255 {
                    break;
                }
                if self.price(item) > 0 {
                    ids.push(item);
                }
            }
        }
        ids
    }
    pub fn wild(self, map: u8, roll: u8, choice: u8, rate: u16) -> Option<Member> {
        let at = self.addr(3, 0x4eeb, 0x4b95).offset(u16::from(map) * 2);
        let p = self.rom.ptr(at, at.bank);
        if !(0x4000..0x7fec).contains(&p.addr)
            || u32::from(roll) * 100 >= u32::from(self.rom.byte(p)) * u32::from(rate)
        {
            return None;
        }
        let index = [20, 40, 55, 70, 80, 90, 95, 98, 99, 100]
            .iter()
            .position(|&n| choice % 100 < n)?;
        let row = p.offset(index as u16 * 2 + 1);
        let (level, id) = (self.rom.byte(row), self.rom.byte(row.offset(1)));
        let m = Member::new(&self, id, level);
        (m.valid() && (1..=100).contains(&level)).then_some(m)
    }
    pub fn team(self, class: u8, number: u8) -> Vec<Member> {
        if !(201..=252).contains(&class) || !(1..=90).contains(&number) {
            return vec![];
        }
        let at = self.addr(14, 0x5d3b, 0x5dd1).offset(2 * u16::from(class - 201));
        let mut p = self.rom.ptr(at, 14);
        if !(0x4000..0x7a00).contains(&p.addr) {
            return vec![];
        }
        for _ in 1..number {
            let row = self.rom.until(p, 0, 14);
            if row.len() >= 14 || row.is_empty() {
                return vec![];
            }
            p = p.offset(row.len() as u16 + 1);
        }
        let fixed = self.rom.byte(p);
        p = p.offset(1);
        let mut result = vec![];
        for _ in 0..6 {
            if self.rom.byte(p) == 0 {
                break;
            }
            let lvl = if fixed == 255 {
                let v = self.rom.byte(p);
                p = p.offset(1);
                v
            } else {
                fixed
            };
            let m = Member::new(&self, self.rom.byte(p), lvl);
            if !(1..=100).contains(&lvl) || !m.valid() {
                return vec![];
            }
            result.push(m);
            p = p.offset(1);
        }
        result
    }
    pub fn speech(self) -> [P; 6] {
        if self.yellow() {
            [0x47ba, 0x4814, 0x4848, 0x48ae, 0x48c9, 0x492c].map(|a| P::new(0x28, a))
        } else {
            [0x6425, 0x647f, 0x64b3, 0x6519, 0x6534, 0x6597].map(|a| P::new(0x22, a))
        }
    }
    pub fn is_pc(self, room: &str, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 {
            return false;
        }
        let (bank, base) = if self.yellow() {
            (0x3c, 0x696a)
        } else {
            (0x11, 0x6b5a)
        };
        let addr = match room {
            "REDS_HOUSE_2F" => base,
            "INDIGO_PLATEAU_LOBBY" => {
                if self.yellow() {
                    0x692f
                } else {
                    0x7001
                }
            }
            s if s.ends_with("_POKECENTER") => {
                if self.yellow() {
                    0x69aa
                } else {
                    0x6b93
                }
            }
            _ => return false,
        };
        let p = P::new(bank, addr);
        for i in 0..4 {
            let row = p.offset(i * 6);
            let b = self.rom.byte(row);
            if b == 0xff {
                break;
            }
            if i32::from(b) == y && i32::from(self.rom.byte(row.offset(1))) == x {
                let call = self.rom.word(row.offset(4));
                return matches!(
                    call,
                    0x5b86
                        | 0x5bbb
                        | 0x5b8e
                        | 0x5bc3
                        | 0x6516
                        | 0x66ee
                        | 0x6529
                        | 0x6701
                        | 0x3f26
                        | 0x3f6b
                        | 0x3f5e
                        | 0x3fa7
                );
            }
        }
        false
    }
}
impl Catalog for Book<'_> {
    fn species(&self, id: u8) -> Species {
        let dex = self.dex(id);
        if dex == 0 {
            return Species::default();
        }
        let p = self.base(dex);
        let data = self.rom.bytes(p, 28);
        let mut out = Species {
            stats: data[1..6].try_into().unwrap(),
            kinds: [data[6], data[7]],
            capture: data[8],
            reward: data[9],
            ..Default::default()
        };
        for &m in &data[15..19] {
            if (1..=165).contains(&m) {
                out.moves.push((1, m));
            }
        }
        let ptr = self.addr(14, 0x705c, 0x71e5).offset(u16::from(id - 1) * 2);
        let mut q = self.rom.ptr(ptr, 14);
        if !(0x4000..0x7ff0).contains(&q.addr) {
            return out;
        }
        for _ in 0..8 {
            match self.rom.byte(q) {
                0 => {
                    q = q.offset(1);
                    break;
                }
                1 => {
                    let dest = self.rom.byte(q.offset(2));
                    if self.dex(dest) != 0 {
                        out.evolution = Some((self.rom.byte(q.offset(1)), dest));
                    }
                    q = q.offset(3);
                }
                2 => q = q.offset(4),
                3 => q = q.offset(3),
                _ => return out,
            }
        }
        for _ in 0..40 {
            let lvl = self.rom.byte(q);
            let mov = self.rom.byte(q.offset(1));
            if !(1..=100).contains(&lvl) || !(1..=165).contains(&mov) {
                break;
            }
            out.moves.push((lvl, mov));
            q = q.offset(2);
        }
        out
    }
    // The cartridge stores four coefficients per growth curve: a fractional
    // cubic term, sign/magnitude quadratic, linear and negative constant.
    fn min_experience(&self, id: u8, level: u8) -> u32 {
        let l = i64::from(level.min(100));
        let fallback = l.pow(3) as u32;
        let dex = self.dex(id);
        if dex == 0 {
            return fallback;
        }
        let curve = self.rom.byte(self.base(dex).offset(19));
        if curve >= 6 {
            return fallback;
        }
        let p = self.addr(0x16, 0x501d, 0x4e73).offset(u16::from(curve) * 4);
        let fraction = self.rom.byte(p);
        let num = i64::from(fraction >> 4);
        let den = i64::from(fraction & 15);
        if den == 0 || num == 0 {
            return fallback;
        }
        let sign = self.rom.byte(p.offset(1));
        let quadratic = i64::from(sign & 127) * if sign & 128 != 0 { -1 } else { 1 };
        let linear = i64::from(self.rom.byte(p.offset(2)));
        let constant = i64::from(self.rom.byte(p.offset(3)));
        (num * l.pow(3) / den + quadratic * l * l + linear * l - constant).clamp(0, 0xffffff) as u32
    }
    fn immune_to_status(&self, types: [u8; 2], status: u8) -> bool {
        match status {
            8 => types.contains(&3),
            16 => types.contains(&20),
            32 => types.contains(&25),
            _ => false,
        }
    }
    fn resists_seed(&self, types: [u8; 2]) -> bool {
        types.contains(&22)
    }
    fn skill(&self, id: u8) -> Skill {
        if !(1..=165).contains(&id) {
            return Skill::default();
        }
        let b = self.rom.bytes(P::new(14, 0x4000 + 6 * u16::from(id - 1)), 6);
        Skill {
            effect: move_effect(id, b[1]),
            power: b[2],
            kind: b[3],
            accuracy: b[4],
            pp: b[5],
        }
    }
    fn efficacy(&self, kind: u8, against: u8) -> u16 {
        let p = self.addr(15, 0x6474, 0x65fa);
        for i in 0..128 {
            let row = p.offset(3 * i);
            let k = self.rom.byte(row);
            if k == 255 {
                break;
            }
            if k == kind && self.rom.byte(row.offset(1)) == against {
                return 10 * u16::from(self.rom.byte(row.offset(2)));
            }
        }
        100
    }
    fn name(&self, id: u8) -> String {
        let label = readable(&self.raw_name(id));
        if label.is_empty() {
            format!("No. {}", self.dex(id))
        } else {
            label
        }
    }
    fn skill_name(&self, id: u8) -> String {
        let label = self.label(P::new(if self.yellow() { 0x2f } else { 0x2c }, 0x4000), id);
        if label.is_empty() {
            format!("Move {id}")
        } else {
            label
        }
    }
}

// Record field 1 is not an engine tag. The format includes gaps and several
// shared slots whose behavior also depends on the record number. Do not look
// up effects by localized names or animation numbers.
fn move_effect(id: u8, byte: u8) -> u8 {
    match byte {
        0x00 => match id {
            0x02 | 0x4b | 0x98 | 0xa3 => fx::HIGH_CRIT,
            0x44 => fx::COUNTER,
            0x62 => fx::PRIORITY,
            _ => fx::NORMAL,
        },
        0x02..=0x1d => byte,
        0x1f => fx::FLINCH,
        0x20 => fx::SLEEP,
        0x21 => fx::STRONG_VENOM_HIT,
        0x22 => fx::HOT_HIT,
        0x23 => fx::COLD_HIT,
        0x24 => fx::STATIC_HIT,
        0x25 => fx::STRONG_FLINCH,
        0x26 => fx::KNOCKOUT,
        0x27 if id == 0x5b => fx::VANISH,
        0x27 => fx::CHARGE,
        0x28 => fx::HALF,
        0x29 => match id {
            0x31 => fx::FIXED_20,
            0x52 => fx::FIXED_40,
            0x95 => fx::VARIABLE,
            _ => fx::LEVEL,
        },
        0x2a => fx::BIND,
        0x2b => fx::VANISH,
        0x2c => fx::DOUBLE,
        0x2d => fx::CRASH,
        0x2e => fx::MIST,
        0x2f => fx::FOCUS,
        0x30 => fx::RECOIL,
        0x31 => fx::CONFUSE,
        0x32..=0x37 => fx::UP_TWO + byte - 0x32,
        0x38 if id == 0x9c => fx::REST,
        0x38 => fx::HEAL,
        0x39 => fx::TRANSFORM,
        0x3a..=0x3f => fx::DOWN_TWO + byte - 0x3a,
        0x40 => fx::BARRIER,
        0x41 => fx::SHIELD,
        0x42 if id == 0x5c => fx::TOXIC,
        0x42 => fx::POISON,
        0x43 => fx::PARALYZE,
        0x44..=0x47 => fx::DROP_HIT + byte - 0x44,
        0x4c => fx::CONFUSE_HIT,
        0x4d => fx::STING_TWICE,
        0x4f => fx::DECOY,
        0x50 => fx::RECHARGE,
        0x51 => fx::RAGE,
        0x52 => fx::BORROW,
        0x53 => fx::RANDOM,
        0x54 => fx::SEED,
        0x55 => fx::IDLE,
        0x56 => fx::DISABLE,
        _ => fx::NORMAL,
    }
}
