//! Map dialogue and the first trip to the lab. All story text, names and
//! actors come from the loaded cartridge; never execute a script as text.
use super::messages::{self, Intro};
use super::journey::{
    self, OAKS_PARCEL, POKE_BALL, STORY_CHAMPION, STORY_DEMO, STORY_OAK_BALLS, STORY_OLD_MAN,
    STORY_POKEDEX, STORY_R22_RIVAL, STORY_RIVAL_JOLTEON,
};
use super::{data, text, Dir, Game, GameId, Names, Rom, TextBox};
use crate::battle::Member;
use crate::gen1::{text::TextOp, world::Npc};
use crate::rom::FarPtr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Progress {
    Exploring,
    Choosing,
    // National number, not the version-specific index of the name table.
    Partner(u8),
}

impl Progress {
    pub(super) fn has_partner(self) -> bool {
        matches!(self, Self::Partner(_))
    }

    pub(super) fn save(self) -> u8 {
        match self {
            Self::Exploring => 0,
            Self::Choosing => 0xff,
            Self::Partner(dex) => dex,
        }
    }

    pub(super) fn load(id: GameId, byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Exploring),
            0xff => Some(Self::Choosing),
            25 if id == GameId::Yellow => Some(Self::Partner(byte)),
            1 | 4 | 7 if id != GameId::Yellow => Some(Self::Partner(byte)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) enum After {
    #[default]
    Close,
    VisitLab,
    Take(u8),
    Explain,
    Rival,
    Parcel,
    Pokedex,
    R22Rival,
    OakBalls,
    PushDown,
    OldManAsk,
    OldManAgain,
    OldManDemo,
    Champion,
}

#[derive(Default)]
struct Conversation {
    words: Vec<TextOp>,
    after: After,
}

impl Conversation {
    fn then(mut self, action: After) -> Self {
        self.after = action;
        self
    }

    fn append(&mut self, mut next: Vec<TextOp>) {
        if !next.iter().any(|op| matches!(op, TextOp::Char(_))) {
            return;
        }
        if !self.words.is_empty() {
            if matches!(
                self.words.last(),
                Some(
                    TextOp::Done
                        | TextOp::Prompt
                        | TextOp::PromptButton
                        | TextOp::WaitButton
                        | TextOp::Script(_)
                        | TextOp::Special(_)
                )
            ) {
                self.words.pop();
            }
            self.words.push(TextOp::Para);
        }
        self.words.append(&mut next);
    }

    fn choice(&mut self, title: &[u8]) {
        let mut prompt: Vec<_> = title.iter().copied().map(TextOp::Char).collect();
        prompt.push(TextOp::Line);
        prompt.extend(text::encode("A: Yes     B: No").into_iter().map(TextOp::Char));
        prompt.push(TextOp::Done);
        self.append(prompt);
    }
}

/// Many map entries start with a script, including simple greetings wrapped
/// in a far call in Yellow. Use only exact script addresses for this edition.
fn opening(id: GameId, script: FarPtr) -> Option<FarPtr> {
    let key = Rom::file_offset(script);
    let find = |table: &[(usize, usize)]| {
        table
            .binary_search_by_key(&key, |pair| pair.0)
            .ok()
            .map(|i| table[i].1)
    };
    let offset = match id {
        GameId::Red => find(messages::SHARED).or_else(|| find(messages::RED)),
        GameId::Blue => find(messages::SHARED).or_else(|| find(messages::BLUE)),
        GameId::Yellow => find(messages::YELLOW),
        _ => None,
    }?;
    Some(FarPtr::new(
        (offset >> 14) as u8,
        0x4000 | (offset as u16 & 0x3fff),
    ))
}

impl Game {
    pub(super) fn intro(&self) -> &'static Intro {
        if self.id == GameId::Yellow {
            &messages::Y
        } else {
            &messages::RB
        }
    }

    pub(super) fn names(&self) -> Names<'_> {
        Names {
            player: &self.player_name,
            rival: &self.rival_name,
        }
    }

    fn words_with(&self, pages: &[FarPtr], word: &[u8]) -> Conversation {
        let mut out = Conversation::default();
        for &page in pages {
            out.append(text::decode_with_word(&self.rom, page, &self.names(), word));
        }
        out
    }

    fn words(&self, pages: &[FarPtr]) -> Conversation {
        let mut conversation = Conversation::default();
        for &page in pages {
            conversation.append(text::decode(&self.rom, page, &self.names()));
        }
        conversation
    }

    fn species_name(&self, dex: u8) -> Vec<u8> {
        let m = self.intro();
        let Some(i) = (0..190).find(|&i| self.rom.byte(m.dex_order.offset(i)) == dex) else {
            return Vec::new();
        };
        self.rom.until(m.names.offset(i * 10), 0x50, 10)
    }

    fn conversation(&self, id: u8) -> Conversation {
        let Some(script) = data::text_pointer(&self.rom, &self.ow.map.header, id) else {
            return Conversation::default();
        };
        let m = self.intro();
        if script == m.mom {
            return if self.progress.has_partner() {
                self.words(&[m.rest, m.rested])
            } else {
                self.words(&[m.wake])
            };
        }
        if script == m.tv {
            return self.words(&[if self.ow.player.facing == Dir::Up {
                m.movie
            } else {
                m.wrong_side
            }]);
        }
        if script == m.rival {
            return self.words(&[match self.progress {
                Progress::Exploring => m.waiting,
                Progress::Choosing => m.rival_ready,
                Progress::Partner(_) => m.rival_after,
            }]);
        }
        if script == m.professor || script == m.entrance {
            if self.journey.story & STORY_POKEDEX != 0 {
                if self.journey.owned.len() >= 2 {
                    return self.words(&[m.pokedex_got]);
                }
                if self.journey.bag.iter().any(|&(id, n)| id == POKE_BALL && n > 0) {
                    return self.words(&[m.see_me]);
                }
                if self.journey.beaten.contains(&(33, 1)) {
                    if self.journey.story & STORY_OAK_BALLS == 0 {
                        return self.words(&[m.poke_balls, m.balls_how]).then(After::OakBalls);
                    }
                    return self.words(&[m.see_me]);
                }
                return self.words(&[m.around]);
            }
            if self.carrying_parcel() {
                return self
                    .words(&[
                        m.deliver,
                        m.thanks,
                        m.gramps,
                        m.rival_second,
                        m.request,
                        m.invention,
                        m.got_pokedex,
                        m.dream,
                        m.rival_leave,
                    ])
                    .then(After::Pokedex);
            }
            let met = self
                .lab_rival_key()
                .is_some_and(|key| self.journey.beaten.contains(&key));
            return self.words(&[if !self.progress.has_partner() {
                m.choose
            } else if met {
                m.raise
            } else {
                m.advice
            }]);
        }
        if script == m.old_man {
            if self.id == GameId::Yellow {
                return self.words(&[m.coffee]).then(After::OldManDemo);
            }
            let mut ask = self.words(&[m.coffee]);
            ask.choice(&text::encode("Show how to catch?"));
            return ask.then(After::OldManAsk);
        }
        if script == m.old_man_again {
            let mut ask = self.words(&[m.want_again]);
            ask.choice(&text::encode("Show how to catch?"));
            return ask.then(After::OldManAgain);
        }
        if let Some(&(_, ask, dex)) = m.balls.iter().find(|b| b.0 == script) {
            return match self.progress {
                Progress::Exploring => self.words(&[m.look]),
                Progress::Choosing if self.id == GameId::Yellow => {
                    self.words(m.handoff).then(After::Take(dex))
                }
                Progress::Choosing => {
                    let mut offer = self.words(&[ask]);
                    offer.choice(&self.species_name(dex));
                    offer.then(After::Take(dex))
                }
                Progress::Partner(_) => self.words(&[m.last_ball]),
            };
        }
        if script == m.cook {
            return self.words(&[m.meal, m.dish]);
        }
        if script == m.question {
            let mut ask = self.words(&[m.ask]);
            ask.choice(&text::encode("Learn more?"));
            return ask.then(After::Explain);
        }
        let direct = self.words(&[script]);
        if direct.words.is_empty() {
            if let Some(page) = opening(self.id, script) {
                return self.words(&[page]);
            }
        }
        direct
    }

    pub(super) fn carrying_parcel(&self) -> bool {
        self.journey.bag.iter().any(|&(id, _)| id == OAKS_PARCEL)
    }

    /// The Viridian Mart clerk before Oak has his parcel.
    pub(super) fn mart_parcel(&mut self) {
        let m = self.intro();
        self.show(self.words(&[m.mart_hello, m.mart_parcel]).then(After::Parcel));
    }

    pub(super) fn mart_wait(&mut self) {
        let bye = self.intro().mart_bye;
        self.show(self.words(&[bye]));
    }

    fn pokedex_delivered(&mut self) {
        if let Some(at) = self.journey.bag.iter().position(|&(id, _)| id == OAKS_PARCEL) {
            journey::take(&mut self.journey.bag, at);
        }
        self.journey.story |= STORY_POKEDEX | STORY_R22_RIVAL;
        self.ui.sound = 4;
    }

    /// Toggleable objects the Kanto story shows or hides on a map.
    pub(super) fn story_objects(&mut self, map: u8) {
        if self.map_name() == "ROUTE_22" {
            let waiting = self.journey.story & STORY_R22_RIVAL != 0
                && !self.journey.beaten.contains(&(map, 1));
            if waiting {
                self.show_object(1);
            } else {
                self.ow.npcs.retain(|n| n.index != 1);
            }
        }
        if self.map_name() == "VIRIDIAN_CITY" && self.journey.story & STORY_POKEDEX != 0 {
            self.ow.npcs.retain(|n| n.index != 5);
            if self.id == GameId::Yellow {
                if self.journey.story & STORY_OLD_MAN == 0 {
                    self.ow.npcs.retain(|n| n.index != 7);
                    self.show_object(8);
                } else {
                    self.ow.npcs.retain(|n| n.index != 8);
                    self.show_object(7);
                }
            } else {
                self.show_object(7);
            }
        }
    }

    fn show_object(&mut self, index: u8) {
        if self.ow.npcs.iter().any(|n| n.index == index) {
            return;
        }
        let Some(object) = self.ow.map.objects.objects.iter().find(|o| o.index == index) else {
            return;
        };
        self.ow.npcs.push(Npc::from_object(object));
    }

    /// Before the Pokédex the sleeping old man's gap in Viridian City pushes you back.
    pub(super) fn viridian_block(&mut self) {
        if self.map_name() != "VIRIDIAN_CITY"
            || self.journey.story & STORY_POKEDEX != 0
            || (self.ow.player.x, self.ow.player.y) != (19, 9)
        {
            return;
        }
        let sleepy = self.intro().sleepy;
        self.show(self.words(&[sleepy]).then(After::PushDown));
    }

    /// Starts the old man's demonstration battle: a Weedle in Red and Blue, Rattata in Yellow.
    fn old_man_demo(&mut self) {
        let dex = if self.id == GameId::Yellow { 19 } else { 13 };
        let foes = self
            .book()
            .index(dex)
            .map(|id| vec![Member::new(&self.book(), id, 5)])
            .unwrap_or_default();
        if foes.is_empty() || !foes.iter().all(Member::valid) {
            return;
        }
        self.journey.story |= STORY_DEMO;
        self.engage(foes, None);
    }

    /// A trainer whose row or column faces the player within their sight range
    /// starts their battle, the way the original map check does.
    pub(super) fn sighted(&mut self) {
        if self.journey.battle.is_some() || self.textbox.is_some() || !self.progress.has_partner() {
            return;
        }
        let map = self.map_id();
        let (px, py) = (self.ow.player.x, self.ow.player.y);
        for (index, range) in data::trainer_headers(&self.rom, self.id, map) {
            if self.journey.beaten.contains(&(map, index)) {
                continue;
            }
            let Some(npc) = self.ow.npcs.iter().find(|n| n.index == index) else {
                continue;
            };
            let data::ObjectKind::Trainer { class, number } = npc.kind else {
                continue;
            };
            let (dx, dy) = npc.facing.delta();
            let along = (px - npc.x) * dx + (py - npc.y) * dy;
            let across = (px - npc.x) * dy - (py - npc.y) * dx;
            if across != 0 || along < 1 || along > i32::from(range) {
                continue;
            }
            let foes = self.book().team(class, number);
            if foes.is_empty() || !foes.iter().all(Member::valid) {
                continue;
            }
            self.engage(foes, Some((map, index)));
            return;
        }
    }

    /// The badge name the Route 23 guards print, read from the cartridge list.
    pub(super) fn badge_text(&self, bit: usize) -> Vec<u8> {
        let table = self.intro().badge_list;
        if !(1..=7).contains(&bit) {
            return Vec::new();
        }
        let at = FarPtr::new(table.bank, self.rom.word(table.offset(bit as u16 * 2 - 2)));
        let mut name = Vec::new();
        for i in 0..16 {
            let c = self.rom.byte(at.offset(i));
            if c == 0x50 {
                break;
            }
            name.push(c);
        }
        name
    }

    /// Route 23's badge gates: each guard's row asks for one badge, once.
    pub(super) fn route23_gate(&mut self) {
        if self.map_name() != "ROUTE_23" {
            return;
        }
        let rows = self.intro().guard_rows;
        let y = self.ow.player.y;
        let mut gate = None;
        for i in 0..8u8 {
            let row = self.rom.byte(rows.offset(u16::from(i)));
            if row == 0xff {
                break;
            }
            if i32::from(row) == y {
                gate = Some(i as usize);
                break;
            }
        }
        let Some(i) = gate else {
            return;
        };
        // Past the last gate the check does not apply on the way into Victory Road.
        if i == 0 && self.ow.player.x >= 14 {
            return;
        }
        let bit = 7 - i;
        let passed = 1u16 << (7 + bit);
        if self.journey.story & passed != 0 {
            return;
        }
        let name = self.badge_text(bit);
        let m = self.intro();
        if self.journey.badges & (1 << bit) != 0 {
            self.journey.story |= passed;
            self.show(self.words_with(&[m.guard_ok], &name));
        } else {
            self.show(self.words_with(&[m.guard_deny], &name).then(After::PushDown));
        }
    }

    /// Entering the Champion's room starts the last rival battle.
    pub(super) fn champion(&mut self) {
        if self.map_name() != "CHAMPIONS_ROOM" {
            return;
        }
        let key = (self.map_id(), 1);
        if self.journey.beaten.contains(&key) || self.journey.story & STORY_CHAMPION != 0 {
            return;
        }
        let intro = self.intro().champion_intro;
        self.show(self.words(&[intro]).then(After::Champion));
    }

    fn champion_battle(&mut self) {
        let Progress::Partner(dex) = self.progress else {
            return;
        };
        let key = (self.map_id(), 1);
        if self.journey.beaten.contains(&key) {
            return;
        }
        let number = if self.id == GameId::Yellow {
            if self.journey.story & STORY_RIVAL_JOLTEON != 0 {
                1
            } else {
                2
            }
        } else {
            match dex {
                4 => 1,
                7 => 2,
                _ => 3,
            }
        };
        let foes = self.book().team(243, number);
        if foes.is_empty() || !foes.iter().all(Member::valid) {
            return;
        }
        self.engage(foes, Some(key));
    }

    /// After the Pokédex scene, reaching the meeting row on Route 22 starts the rival battle.
    pub(super) fn route22_rival(&mut self) {
        if self.map_name() != "ROUTE_22" || self.journey.story & STORY_R22_RIVAL == 0 {
            return;
        }
        let (x, y) = (self.ow.player.x, self.ow.player.y);
        if x != 29 || (y != 4 && y != 5) || self.journey.beaten.contains(&(self.map_id(), 1)) {
            return;
        }
        let before = self.intro().r22_before;
        self.show(self.words(&[before]).then(After::R22Rival));
    }

    fn route22_rival_battle(&mut self) {
        let Progress::Partner(dex) = self.progress else {
            return;
        };
        let key = (self.map_id(), 1);
        if self.journey.beaten.contains(&key) {
            return;
        }
        let number = if self.id == GameId::Yellow {
            2
        } else {
            match dex {
                4 => 4,
                7 => 5,
                _ => 6,
            }
        };
        let foes = self.book().team(225, number);
        if foes.is_empty() || !foes.iter().all(Member::valid) {
            return;
        }
        self.engage(foes, Some(key));
    }

    pub(super) fn open_text(&mut self, id: u8) {
        self.show(self.conversation(id));
    }

    pub fn debug_text_has_words(&self, id: u8) -> bool {
        !self.conversation(id).words.is_empty()
    }

    fn show(&mut self, conversation: Conversation) {
        if !conversation.words.is_empty() {
            self.textbox = Some(TextBox::new(conversation.words));
            self.after = conversation.after;
        }
    }

    // Locate actors by their map text pointer, not by their current position
    // in the (filtered) list of visible objects. Yellow has fewer lab objects.
    fn actor(&self, entry: FarPtr) -> Option<Npc> {
        let map = &self.ow.map;
        map.objects
            .objects
            .iter()
            .find(|obj| data::text_pointer(&self.rom, &map.header, obj.text) == Some(entry))
            .map(Npc::from_object)
    }

    fn free_floor(&self, x: i32, y: i32) -> bool {
        let map = &self.ow.map;
        map.inside(x, y)
            && map.passable(map.step_tile(x, y))
            && !self.ow.npcs.iter().any(|n| n.x == x && n.y == y)
    }

    pub(super) fn warn_at_grass(&mut self) {
        let m = self.intro();
        let mut warning = self.words(&[m.stop, m.warning]);
        if self.map_id() == self.lay.pallet_town {
            if let Some(mut guide) = self.actor(m.guide) {
                self.ow.npcs.retain(|n| n.index != guide.index);
                for dir in [Dir::Down, Dir::Left, Dir::Right, Dir::Up] {
                    let (dx, dy) = dir.delta();
                    let (x, y) = (self.ow.player.x + dx, self.ow.player.y + dy);
                    if self.free_floor(x, y) {
                        guide.x = x;
                        guide.y = y;
                        guide.facing = dir.opposite();
                        self.ow.player.facing = dir;
                        self.ow.npcs.push(guide);
                        break;
                    }
                }
            }
        } else {
            // Builds 1–4 let you save past the gate. Don't force such a save
            // back to town just because the next square is grass.
            warning.choice(&text::encode("Go to the lab?"));
        }
        self.show(warning.then(After::VisitLab));
    }

    /// The lab rival's object key, once it is known which person they are.
    pub(super) fn lab_rival_key(&self) -> Option<(u8, u8)> {
        if self.map_name() != "OAKS_LAB" {
            return None;
        }
        let rival = self.actor(self.intro().rival)?;
        Some((self.map_id(), rival.index))
    }

    /// After a starter is chosen, reaching the lab's sixth row starts the rival's challenge.
    pub(super) fn lab_rival(&mut self) {
        if self.ow.player.y != 6 || !matches!(self.progress, Progress::Partner(_)) {
            return;
        }
        let Some(key) = self.lab_rival_key() else {
            return;
        };
        if self.journey.beaten.contains(&key) {
            return;
        }
        let challenge = self.intro().challenge;
        self.show(self.words(&[challenge]).then(After::Rival));
    }

    fn rival_battle(&mut self) {
        let Progress::Partner(dex) = self.progress else {
            return;
        };
        let Some(key) = self.lab_rival_key() else {
            return;
        };
        if self.journey.beaten.contains(&key) {
            return;
        }
        let number = if self.id == GameId::Yellow {
            1
        } else {
            match dex {
                4 => 1,
                7 => 2,
                _ => 3,
            }
        };
        let foes = self.book().team(225, number);
        if foes.is_empty() || !foes.iter().all(Member::valid) {
            return;
        }
        self.engage(foes, Some(key));
    }

    pub(super) fn finished_text(&mut self, cancel: bool) {
        self.textbox = None;
        let m = self.intro();
        match std::mem::take(&mut self.after) {
            After::Close => {}
            After::VisitLab => {
                if !cancel || self.map_id() == self.lay.pallet_town {
                    self.visit_lab();
                }
            }
            After::Take(dex) => {
                if cancel && self.id != GameId::Yellow {
                    return;
                }
                if self.progress != Progress::Choosing {
                    return;
                }
                self.progress = Progress::Partner(dex);
                self.starter(dex);
                self.update_lab();
                let mut received = if self.id == GameId::Yellow {
                    Conversation::default()
                } else {
                    self.words(m.handoff)
                };
                let name = self.species_name(dex);
                received.append(text::decode_with_word(
                    &self.rom,
                    m.received,
                    &self.names(),
                    &name,
                ));
                self.show(received);
            }
            After::Explain => self.show(self.words(&[if cancel { m.no } else { m.yes }])),
            After::Rival => self.rival_battle(),
            After::Parcel => {
                if journey::add(&mut self.journey.bag, OAKS_PARCEL, 20) {
                    self.ui.sound = 4;
                }
            }
            After::Pokedex => self.pokedex_delivered(),
            After::R22Rival => self.route22_rival_battle(),
            After::PushDown => {
                let (x, y) = (self.ow.player.x, self.ow.player.y);
                if self.map_name() == "VIRIDIAN_CITY" && (x, y) == (19, 9) {
                    self.ow.player.y = 10;
                    self.ow.player.facing = Dir::Down;
                } else if self.ow.map.inside(x, y + 1) && self.ow.map.passable(self.ow.map.step_tile(x, y + 1)) {
                    self.ow.player.y = y + 1;
                    self.ow.player.facing = Dir::Down;
                }
            }
            After::OldManAsk => {
                self.show(self.words(&[if cancel { m.time_money } else { m.catch_how }]));
                if !cancel {
                    self.after = After::OldManDemo;
                }
            }
            After::OldManAgain => {
                self.show(self.words(&[if cancel { m.not_good } else { m.watch_closely }]));
                if !cancel {
                    self.after = After::OldManDemo;
                }
            }
            After::OldManDemo => self.old_man_demo(),
            After::Champion => self.champion_battle(),
            After::OakBalls => {
                let mut got = 0;
                while got < 5 && journey::add(&mut self.journey.bag, POKE_BALL, 20) {
                    got += 1;
                }
                if got == 5 {
                    self.journey.story |= STORY_OAK_BALLS;
                    self.ui.sound = 4;
                } else {
                    for _ in 0..got {
                        if let Some(at) = self.journey.bag.iter().position(|&(id, _)| id == POKE_BALL) {
                            journey::take(&mut self.journey.bag, at);
                        }
                    }
                }
            }
        }
    }

    fn visit_lab(&mut self) {
        let Some(lab) = self.lay.map_names.iter().position(|&name| name == "OAKS_LAB") else {
            return;
        };
        let Some(header) = data::map_header(&self.rom, self.lay, lab as u8) else {
            return;
        };
        let Some(door) = data::map_objects(&self.rom, &header).warps.first().copied() else {
            return;
        };
        if !self
            .ow
            .enter_map(&self.rom, self.lay, lab as u8, door.x.into(), door.y.into())
        {
            return;
        }
        self.ow.last_map = self.lay.pallet_town;
        self.journey.trail = None;
        self.ow.player.facing = Dir::Up;
        self.progress = Progress::Choosing;
        self.update_lab();
        let m = self.intro();
        if let Some(teacher) = self.actor(m.professor) {
            if self.free_floor(teacher.x, teacher.y + 1) {
                self.ow.player.x = teacher.x;
                self.ow.player.y = teacher.y + 1;
            }
        }
        self.load_sprites();
        self.show(self.words(&[m.offer]));
    }

    // Applied after a warp, after choosing and on resume. Never re-award the
    // starter or put the chosen ball (or the rival's) back on the table.
    pub(super) fn update_lab(&mut self) {
        if self.map_name() != "OAKS_LAB" || self.progress == Progress::Exploring {
            return;
        }
        let m = self.intro();
        for (ptr, visible) in [(m.entrance, false), (m.professor, true)] {
            if let Some(npc) = self.actor(ptr) {
                self.ow.npcs.retain(|n| n.index != npc.index);
                if visible {
                    self.ow.npcs.push(npc);
                }
            }
        }
        for &(ptr, _, dex) in m.balls {
            let Some(ball) = self.actor(ptr) else { continue };
            let taken = match self.progress {
                Progress::Partner(chosen) => {
                    dex == chosen || matches!((chosen, dex), (1, 4) | (4, 7) | (7, 1))
                }
                _ => false,
            };
            self.ow.npcs.retain(|n| n.index != ball.index);
            if !taken {
                self.ow.npcs.push(ball);
            }
        }
    }
}
