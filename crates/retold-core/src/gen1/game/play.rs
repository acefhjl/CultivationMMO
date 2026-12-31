//! Field actions and turn-based encounters. The scene and party always share
//! one state, including when a checkpoint is taken in the middle of a fight.
use super::journey::{
    STORY_CHAMPION, STORY_DEMO, STORY_OLD_MAN, STORY_POKEDEX, STORY_R22_RIVAL, STORY_RIVAL_JOLTEON,
};
use super::{catalog::Book, data, journey, text, ui::Page, Dir, Game, GameId};
use crate::battle::{Action, Battle, Member, Outcome};
use crate::gen1::world::{Npc, Step};

/// The eight badges, in the order of their bits in a cartridge save.
pub(super) const BADGES: [&str; 8] = [
    "Boulder", "Cascade", "Thunder", "Rainbow", "Soul", "Marsh", "Volcano", "Earth",
];

/// The badge a gym leader hands over: their gym's map and their trainer class.
fn gym_badge(map: &str, class: u8) -> Option<usize> {
    Some(match (map, class) {
        ("PEWTER_GYM", 234) => 0,
        ("CERULEAN_GYM", 235) => 1,
        ("VERMILION_GYM", 236) => 2,
        ("CELADON_GYM", 237) => 3,
        ("FUCHSIA_GYM", 238) => 4,
        ("SAFFRON_GYM", 240) => 5,
        ("CINNABAR_GYM", 239) => 6,
        ("VIRIDIAN_GYM", 229) => 7,
        _ => return None,
    })
}

impl Game {
    pub(super) fn companion(&self) -> Option<Npc> {
        if self.id != GameId::Yellow
            || !self.options.companion
            || !self.progress.has_partner()
            || !self
                .journey
                .party
                .iter()
                .any(|m| self.book().dex(m.species) == 25 && m.hp > 0)
        {
            return None;
        }
        let p = &self.ow.player;
        let map = &self.ow.map;
        let available = |x, y| !self.ow.npcs.iter().any(|n| n.occupies(x, y));
        let previous = self
            .journey
            .trail
            .map(|(x, y)| (i32::from(x), i32::from(y)))
            .filter(|&(x, y)| {
                let (dx, dy) = (p.x - x, p.y - y);
                let distance = dx.abs() + dy.abs();
                if !(1..=2).contains(&distance) || (dx != 0 && dy != 0) || !available(x, y) {
                    return false;
                }
                // The previous tile can lie just outside the current map only
                // when that edge actually draws the connected map.
                let linked = map.neighbors.iter().any(|n| {
                    let offset = 2 * n.conn.offset;
                    let w = i32::from(n.header.width) * 2;
                    let h = i32::from(n.header.height) * 2;
                    match n.conn.dir {
                        Dir::Down => y == map.height_steps() && (0..w).contains(&(x - offset)),
                        Dir::Up => y == -1 && (0..w).contains(&(x - offset)),
                        Dir::Right => x == map.width_steps() && (0..h).contains(&(y - offset)),
                        Dir::Left => x == -1 && (0..h).contains(&(y - offset)),
                    }
                });
                (map.inside(x, y) || linked) && map.passable(map.step_tile(x, y))
            });
        // A doorway, a first load or a wandering NPC can leave no previous
        // tile. Choose a free adjacent floor without moving the player.
        let (x, y) = previous.or_else(|| {
            [p.facing.opposite(), Dir::Left, Dir::Right, Dir::Up, Dir::Down]
                .into_iter()
                .filter(|&dir| dir != p.facing)
                .map(|dir| {
                    let (dx, dy) = dir.delta();
                    (p.x + dx, p.y + dy)
                })
                .find(|&(x, y)| map.inside(x, y) && map.passable(map.step_tile(x, y)) && available(x, y))
        })?;
        let (dx, dy) = (p.x - x, p.y - y);
        let distance = dx.abs() + dy.abs();
        let mut buddy = Npc::from_object(&data::ObjectEvent {
            index: 0,
            x: 0,
            y: 0,
            sprite: 255,
            movement: data::STAY,
            range: 0,
            text: 0,
            kind: data::ObjectKind::Person,
        });
        buddy.x = x;
        buddy.y = y;
        buddy.facing = if dx < 0 {
            Dir::Left
        } else if dx > 0 {
            Dir::Right
        } else if dy > 0 {
            Dir::Down
        } else {
            Dir::Up
        };
        if let Some(s) = p.step {
            let total = 16 * distance as u16;
            buddy.step = Some(Step {
                dir: buddy.facing,
                done: s.done * total / s.total,
                total,
                jump: false,
            });
            buddy.walked = p.walked / 2;
        }
        Some(buddy)
    }
    pub(super) fn field_action(&mut self, dir: Dir) -> bool {
        let (dx, dy) = dir.delta();
        let pos = (self.ow.player.x + dx, self.ow.player.y + dy);
        if self.book().is_pc(self.map_name(), pos.0, pos.1) {
            self.ui.goto(Page::Storage);
            return true;
        }
        if self.companion().is_some_and(|n| (n.x, n.y) == pos) {
            self.ow.player.facing = dir;
            self.ui.sound = 4;
            self.ui.notice(match self.journey.bond {
                0..=60 => "Your partner looks tired. Try a rest.",
                61..=140 => "Your partner is curious about the path ahead.",
                141..=199 => "Your partner bounds over to greet you!",
                _ => "Your partner is beaming with joy!",
            });
            return true;
        }
        false
    }
    /// Cuts the tree on the step the player faces. Trees return when the map is left.
    pub(super) fn cut_tree(&mut self) -> bool {
        let (dx, dy) = self.ow.player.facing.delta();
        let (x, y) = (self.ow.player.x + dx, self.ow.player.y + dy);
        if !self.ow.map.inside(x, y) {
            return false;
        }
        let ts = self.ow.map.tileset.id;
        if ts != self.lay.overworld && ts != self.lay.gym {
            return false;
        }
        let swaps = data::cut_tree_swaps(&self.rom, self.lay);
        let map = &mut self.ow.map;
        let w = map.header.width as i32;
        let at = ((y >> 1) * w + (x >> 1)) as usize;
        let block = map.blocks[at];
        let Some(&(_, after)) = swaps.iter().find(|(tree, _)| *tree == block) else {
            return false;
        };
        map.blocks[at] = after;
        true
    }

    /// Uses Cut from a party member's page: back to the field on success.
    pub(super) fn use_cut(&mut self) {
        if self.cut_tree() {
            self.ui.goto(Page::Field);
            self.ui.sound = 4;
            self.ui.notice("Used Cut!");
        } else {
            self.ui.notice("Nothing to cut here.");
        }
    }

    pub(super) fn stepped(&mut self, before: (u8, i32, i32), arrival: Option<Dir>, can_encounter: bool) {
        self.journey.steps = self.journey.steps.saturating_add(1);
        if self.journey.steps.is_multiple_of(128) {
            self.journey.bond = self.journey.bond.saturating_add(1);
        }
        let p = &self.ow.player;
        if self.id == GameId::Yellow && self.progress.has_partner() {
            self.journey.trail = if before.0 == self.map_id() {
                Some((before.1 as i16, before.2 as i16))
            } else {
                arrival.map(|dir| {
                    let (dx, dy) = dir.delta();
                    ((p.x - dx) as i16, (p.y - dy) as i16)
                })
            };
        }
        if !can_encounter || self.journey.party.is_empty() {
            return;
        }
        let tile = self.ow.map.step_tile(p.x, p.y);
        let ts = self.ow.map.header.tileset;
        let grass = self.ow.map.tileset.grass;
        if !(ts == self.lay.cavern || ts == self.lay.cemetery || (grass != 255 && tile == grass)) {
            return;
        }
        let r = self.journey.random();
        if let Some(m) = self.book().wild(
            self.map_id(),
            (r >> 24) as u8,
            (r >> 16) as u8,
            self.options.encounter_rate,
        ) {
            self.engage(vec![m], None);
        }
    }
    pub(super) fn interaction(&mut self, text: u8, npc: Option<usize>) {
        let c = Book {
            rom: &self.rom,
            id: self.id,
        };
        let map = self.map_id();
        self.ui.sound = 1;
        if let Some(i) = npc {
            let n = &self.ow.npcs[i];
            let key = (map, n.index);
            match n.kind {
                data::ObjectKind::Item(item) => {
                    if journey::add(&mut self.journey.bag, item, 20) {
                        self.journey.picked.insert(key);
                        self.ow.npcs.remove(i);
                        self.ui.sound = 4;
                        self.ui.notice(&format!("Picked up {}.", c.item(item)));
                    } else {
                        self.ui.notice("Make room in your bag first.");
                    }
                    return;
                }
                data::ObjectKind::Trainer { class, number }
                    if self.progress.has_partner()
                        && !self.journey.beaten.contains(&key)
                        && !(self.map_name() == "OAKS_LAB" && class == 225) =>
                {
                    let foes = if class > 200 {
                        c.team(class, number)
                    } else {
                        vec![Member::new(&c, class, number)]
                    };
                    if !foes.is_empty() && foes.iter().all(Member::valid) && !self.journey.party.is_empty() {
                        self.engage(foes, (class > 200).then_some(key));
                        return;
                    }
                }
                _ => {}
            }
            if let Some(p) = data::text_pointer(&self.rom, &self.ow.map.header, text) {
                // Before Oak has his parcel the clerk hands it over instead of selling.
                if self.map_name() == "VIRIDIAN_MART"
                    && n.index == 1
                    && self.journey.story & STORY_POKEDEX == 0
                {
                    if self.carrying_parcel() {
                        self.mart_wait();
                    } else {
                        self.mart_parcel();
                    }
                    return;
                }
                let mut stock = c.stock(p);
                // The first shop can point to a quest dialogue rather than its
                // inventory even after the initial visit. The list is separate.
                if stock.is_empty() && self.map_name() == "VIRIDIAN_MART" && n.index == 1 {
                    let clerk = if self.id == GameId::Yellow { 0x233b } else { 0x2442 };
                    stock = c.stock(crate::rom::FarPtr::new(0, clerk));
                }
                if !stock.is_empty() {
                    self.ui.stock = stock;
                    self.ui.goto(Page::Shop);
                    return;
                }
                let clinic =
                    self.map_name().ends_with("_POKECENTER") || self.map_name() == "INDIGO_PLATEAU_LOBBY";
                if clinic && (n.index == 1 || self.rom.byte(p) == 0xff) && !self.journey.party.is_empty() {
                    self.ui.goto(Page::Heal);
                    return;
                }
                if p == self.intro().mom && !self.journey.party.is_empty() {
                    self.journey.heal(&c);
                }
            }
        }
        self.open_text(text);
    }
    pub(super) fn engage(&mut self, foes: Vec<Member>, trainer: Option<(u8, u8)>) {
        if foes.is_empty() {
            return;
        }
        let Some(lead) = self.journey.party.iter().position(|m| m.hp > 0) else {
            return;
        };
        self.journey.party.swap(0, lead);
        self.ow.player.step = None;
        let seed = self.journey.random();
        let dex = self.book().dex(foes[0].species);
        self.journey.seen.insert(dex);
        self.journey.battle = Some(Battle::new(foes, trainer.is_some(), seed));
        self.journey.opponent = trainer;
        self.ui.goto(Page::Battle);
        self.ui.sound = 3;
    }
    fn leader_badge(&self, key: (u8, u8)) -> Option<usize> {
        if key.0 != self.map_id() {
            return None;
        }
        let class = self
            .ow
            .map
            .objects
            .objects
            .iter()
            .find(|o| o.index == key.1)
            .and_then(|o| match o.kind {
                data::ObjectKind::Trainer { class, .. } => Some(class),
                _ => None,
            })?;
        gym_badge(self.map_name(), class)
    }

    pub(super) fn turn(&mut self, action: Action) {
        let c = Book {
            rom: &self.rom,
            id: self.id,
        };
        // Read the leader and rival from the map before the battle state is borrowed.
        let badge = self.journey.opponent.and_then(|key| self.leader_badge(key));
        let rival = self.lab_rival_key();
        let farewell = rival
            .map(|_| super::ui::speech(text::decode(&self.rom, self.intro().farewell, &self.names())));
        let route22 = (self.map_name() == "ROUTE_22").then(|| (self.map_id(), 1));
        let route22_line =
            route22.map(|_| super::ui::speech(text::decode(&self.rom, self.intro().r22_after, &self.names())));
        let champion = (self.map_name() == "CHAMPIONS_ROOM").then(|| (self.map_id(), 1));
        let champion_line =
            champion.map(|_| super::ui::speech(text::decode(&self.rom, self.intro().champion_after, &self.names())));
        let demo_text = if self.id == GameId::Yellow {
            &self.intro().losing_touch
        } else {
            &self.intro().weaken
        };
        let demo_line = super::ui::speech(text::decode(&self.rom, *demo_text, &self.names()));
        let j = &mut self.journey;
        let Some(b) = j.battle.as_mut() else {
            return;
        };
        let (out, mut log) = b.turn(&c, &mut j.party, action);
        let coins = b.coins;
        if let Some(m) = b.foes.first() {
            j.seen.insert(c.dex(m.species));
        }
        for m in &j.party {
            let d = c.dex(m.species);
            j.seen.insert(d);
            j.owned.insert(d);
        }
        self.ui.sound = 3;
        let mut old_man_done = false;
        let mut home = false;
        if !matches!(out, Outcome::Continue | Outcome::Invalid) {
            let opponent = j.opponent.take();
            j.battle = None;
            let demo_won = matches!(out, Outcome::Won | Outcome::Caught(_));
            match out {
                Outcome::Won => {
                    if coins > 0 {
                        let found = coins.min(999999 - j.cash);
                        j.cash += found;
                        log.push(format!("Picked up {found} in coins."));
                    }
                    j.bond = j.bond.saturating_add(3);
                    self.ui.sound = 4;
                    if let Some(key) = opponent {
                        j.beaten.insert(key);
                        let reward = 25 * u32::from(j.party[0].level);
                        j.cash = (j.cash + reward).min(999999);
                        log.push(format!("Earned {reward}."));
                        if Some(key) == rival {
                            // Like the original, the rival heals the team and leaves the lab.
                            j.heal(&c);
                            self.ow.npcs.retain(|n| n.index != key.1);
                            if let Some(line) = &farewell {
                                log.push(line.clone());
                            }
                        }
                        if Some(key) == route22 {
                            self.ow.npcs.retain(|n| n.index != key.1);
                            if let Some(line) = &route22_line {
                                log.push(line.clone());
                            }
                            if self.id == GameId::Yellow {
                                j.story |= STORY_RIVAL_JOLTEON;
                            }
                        }
                        if Some(key) == champion {
                            j.story |= STORY_CHAMPION;
                            if let Some(line) = &champion_line {
                                log.push(line.clone());
                            }
                        }
                    }
                    if let Some(bit) = badge {
                        if j.badges & (1 << bit) == 0 {
                            j.badges |= 1 << bit;
                            log.push(format!("{} Badge earned!", BADGES[bit]));
                        }
                        if bit == 0 {
                            // Brock's badge clears the first Route 22 meeting.
                            j.story &= !STORY_R22_RIVAL;
                        }
                    }
                }
                Outcome::Caught(m) => {
                    if j.party.len() == 6 {
                        log.push("Sent to storage.".into());
                    }
                    j.register(&c, m);
                    self.ui.sound = 4;
                }
                Outcome::Lost => {
                    j.bond = j.bond.saturating_sub(15);
                    j.heal(&c);
                    if !self.options.modern {
                        j.cash /= 2;
                    }
                    if self
                        .ow
                        .enter_map(&self.rom, self.lay, self.lay.reds_house_2f, 3, 6)
                    {
                        self.ow.last_map = self.lay.pallet_town;
                        j.trail = None;
                        home = true;
                    }
                    log.push("Recovered at home.".into());
                }
                _ => {}
            }
            if j.story & STORY_DEMO != 0 {
                j.story &= !STORY_DEMO;
                if demo_won {
                    log.push(demo_line.clone());
                    if self.id == GameId::Yellow {
                        j.story |= STORY_OLD_MAN;
                        old_man_done = true;
                    }
                }
            }
        }
        self.ui.resume_play(&self.journey);
        self.ui.log = log;
        if home {
            self.load_sprites();
        }
        if old_man_done {
            self.story_objects(self.map_id());
        }
    }
    pub(super) fn use_item(&mut self, slot: usize, target: usize) {
        let j = &mut self.journey;
        let Some(&(id, _)) = j.bag.get(slot) else {
            return;
        };
        if j.battle.as_ref().is_some_and(|b| b.sides[0].committed()) {
            self.ui.notice("Finish this move first.");
            return;
        }
        if (1..=4).contains(&id) {
            if !j.battle.as_ref().is_some_and(|b| !b.trainer) {
                self.ui.notice("Only for wild encounters.");
                return;
            }
            if j.party.len() == 6 && j.boxed.len() >= 240 {
                self.ui.notice("Storage is full.");
                return;
            }
            journey::take(&mut j.bag, slot);
            self.turn(Action::Capture([0, 255, 3, 2, 1][id as usize]));
            return;
        }
        let Some(m) = j.party.get_mut(target) else {
            self.ui.notice("Your party is empty.");
            return;
        };
        let old = (m.hp, m.status);
        let heal = match id {
            20 => 20,
            19 => 50,
            18 => 200,
            16 | 17 => 999,
            0x3c => 50,
            0x3d => 60,
            0x3e => 80,
            _ => 0,
        };
        if m.hp > 0 {
            m.hp = m.hp.saturating_add(heal).min(m.stats[0]);
            if matches!(
                (id, m.status),
                (11, 8) | (12, 16) | (13, 32) | (14, 1..=7) | (15, 64) | (16 | 52, _)
            ) {
                m.status = 0;
            }
        } else if matches!(id, 53 | 54) {
            m.hp = if id == 53 {
                (m.stats[0] / 2).max(1)
            } else {
                m.stats[0]
            };
            m.status = 0;
        }
        if old == (m.hp, m.status) {
            self.ui.notice("No effect. Item kept.");
            return;
        }
        if target == 0 && m.status != 8 {
            if let Some(b) = &mut j.battle {
                b.sides[0].toxic = 0;
            }
        }
        journey::take(&mut j.bag, slot);
        if j.battle.is_some() {
            self.turn(Action::Item);
        } else {
            self.ui.goto(Page::Bag);
            self.ui.notice("Item used.");
        }
    }
}
