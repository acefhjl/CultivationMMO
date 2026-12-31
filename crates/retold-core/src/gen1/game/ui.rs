//! One menu state machine for the phone, keyboard, controller and CLI. The
//! phone only displays the current snapshot and forwards a selected row.
use super::play::BADGES;
use super::{catalog::readable, journey, text, Buttons as B, Game};
use crate::battle::{effect as fx, Action, Catalog, Member as Creature, Side};
use crate::gen1::text::TextOp;
use serde::Serialize;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(super) enum Page {
    #[default]
    Field,
    Title,
    Intro,
    Name,
    Start,
    Card,
    Party,
    Member(usize),
    Index,
    Record(u8),
    Bag,
    Target(usize),
    Storage,
    Deposit,
    Withdraw,
    Store,
    Retrieve,
    Shop,
    Buy,
    Sell,
    Heal,
    Battle,
    BattleSaves,
    Skills,
    Learn,
    ConfirmMove(Option<usize>),
    Swap,
    Save,
    Load,
    Rewind,
    QuickLoad,
    Editor,
}
#[derive(Default)]
pub(super) struct Ui {
    pub page: Page,
    pub stock: Vec<u8>,
    pub log: Vec<String>,
    pub sound: u8,
    pub cursor: usize,
    pub rev: u32,
    pub request: u8,
    pub playing: bool,
    pub loaded: bool,
    pub pending_start: bool,
}
impl Ui {
    pub fn changed(&mut self) {
        self.rev = self.rev.wrapping_add(1);
    }
    pub fn goto(&mut self, page: Page) {
        self.page = page;
        self.cursor = 0;
        self.log.clear();
        self.changed();
    }
    pub fn notice(&mut self, message: &str) {
        self.log = vec![message.into()];
        self.changed();
    }
    pub fn resume_play(&mut self, j: &journey::Journey) {
        self.goto(if j.learning().is_some() {
            Learn
        } else if j.battle.is_some() {
            Battle
        } else {
            Field
        });
    }
    pub fn reset(&mut self, j: &journey::Journey) {
        self.resume_play(j);
        self.playing = true;
        self.request = 0;
        self.pending_start = false;
    }
}
#[derive(Serialize, Default)]
struct Row {
    title: String,
    detail: String,
    icon: String,
    health: Option<f32>,
    conditions: Vec<String>,
}
#[derive(Serialize, Default)]
struct Panel {
    mode: String,
    title: String,
    subtitle: String,
    body: String,
    rows: Vec<Row>,
    care: Vec<Row>,
    cursor: usize,
    log: Vec<String>,
    foe: Option<Row>,
    lead: Option<Row>,
    turn: Option<u32>,
    player: String,
    rival: String,
    cash: u32,
    resume: bool,
}
impl Panel {
    fn row(&mut self, title: impl Into<String>, detail: impl Into<String>, icon: &str) {
        self.rows.push(Row {
            title: title.into(),
            detail: detail.into(),
            icon: icon.into(),
            health: None,
            conditions: vec![],
        });
    }
    fn member(c: &impl Catalog, m: &Creature) -> Row {
        let status = match m.status {
            _ if m.hp == 0 => "Fainted",
            1..=7 => "Sleep",
            8 => "Poison",
            16 => "Burn",
            32 => "Frozen",
            64 => "Paralysis",
            _ => "",
        };
        Row {
            title: m.display_name(c),
            detail: format!("Lv. {}    {} / {} HP  {}", m.level, m.hp, m.stats[0], status),
            health: Some(f32::from(m.hp) / f32::from(m.stats[0].max(1))),
            icon: "bolt.heart.fill".into(),
            conditions: vec![],
        }
    }
    fn battler(c: &impl Catalog, m: &Creature, side: &Side) -> Row {
        let mut row = Self::member(c, m);
        row.detail = format!("Lv. {}    {} / {} HP", m.level, m.hp, m.stats[0]);
        let status = match m.status {
            1..=7 => Some("Asleep"),
            8 if side.toxic > 0 => Some("Badly poisoned"),
            8 => Some("Poisoned"),
            16 => Some("Burned"),
            32 => Some("Frozen"),
            64 => Some("Paralyzed"),
            _ => None,
        };
        if let Some(status) = status {
            row.conditions.push(status.into());
        }
        row.conditions.extend(side.conditions(c));
        row
    }
}
pub(super) fn speech(input: Vec<TextOp>) -> String {
    let mut chars = vec![];
    let mut text = String::new();
    for token in input.into_iter().chain([TextOp::Done]) {
        match token {
            TextOp::Char(c) => chars.push(c),
            TextOp::Pause => {}
            other => {
                text.push_str(&readable(&chars));
                chars.clear();
                if matches!(other, TextOp::Para) {
                    text.push_str("\n\n");
                } else if text.ends_with('-') {
                    text.pop();
                } else {
                    text.push(' ');
                }
            }
        }
    }
    text.trim().to_owned()
}
use Page::*;
impl Game {
    pub fn show_title(&mut self, loaded: bool) {
        self.ui.loaded = loaded;
        self.ui.playing = false;
        self.ui.goto(Title);
    }
    pub fn playing(&self) -> bool {
        self.ui.playing
    }
    pub fn ui_revision(&self) -> u32 {
        self.ui.rev
    }
    pub fn ui_json(&self) -> Vec<u8> {
        serde_json::to_vec(&self.panel()).unwrap_or_default()
    }
    pub fn request(&mut self) -> u8 {
        std::mem::take(&mut self.ui.request)
    }
    pub fn sound(&mut self) -> u8 {
        std::mem::take(&mut self.ui.sound)
    }
    pub fn io_result(&mut self, kind: u8, success: bool) {
        if !success {
            self.ui.notice(match kind {
                1 => "Could not write the save.",
                2 => "No compatible manual save.",
                3 => "No earlier checkpoint yet.",
                4 => "Could not write the quick save.",
                6 => "No earlier turn in this battle yet.",
                _ => "No compatible quick save.",
            });
            return;
        }
        if kind == 4 {
            if self.ui.page == BattleSaves {
                self.ui.goto(Battle);
            }
            self.ui.notice("Quick save made.");
        } else if kind == 1 {
            self.ui.goto(Start);
            self.ui.notice("Progress saved.");
        }
    }
    pub fn profile(&mut self, player: &str, rival: &str, cash: u32) -> bool {
        if !matches!(self.ui.page, Name | Editor)
            || !journey::clean_name(player)
            || !journey::clean_name(rival)
            || cash > 999999
        {
            return false;
        }
        let starting = self.ui.page == Name;
        if starting {
            let Some(ow) = super::Overworld::new(
                &self.rom,
                self.lay,
                self.lay.reds_house_2f,
                3,
                6,
                super::Dir::Up,
                self.lay.pallet_town,
            ) else {
                return false;
            };
            self.ow = ow;
            self.journey = Default::default();
            self.battery = None;
            self.progress = super::Progress::Exploring;
            self.after = super::After::Close;
            self.textbox = None;
            self.fade = None;
            self.load_sprites();
        } else {
            self.journey.cash = cash;
        }
        self.journey.player = player.into();
        self.journey.rival = rival.into();
        self.player_name = text::encode(player);
        self.rival_name = text::encode(rival);
        self.ui.reset(&self.journey);
        self.ui.sound = 4;
        if starting {
            let page = self.book().speech()[5];
            let ops = text::decode(&self.rom, page, &self.names());
            let tb = super::TextBox::new(ops);
            if tb.has_words() {
                self.textbox = Some(tb);
            }
        }
        self.render();
        true
    }
    fn panel(&self) -> Panel {
        let u = &self.ui;
        let j = &self.journey;
        let c = self.book();
        let mut p = Panel {
            mode: format!("{:?}", u.page),
            cursor: u.cursor,
            log: u.log.clone(),
            player: j.player.clone(),
            rival: j.rival.clone(),
            cash: j.cash,
            resume: u.loaded,
            ..Default::default()
        };
        if u.page == Field {
            return p;
        }
        let place = self.map_name().replace('_', " ");
        let money = format!("Funds  {}", j.cash);
        let time = format!("{}h {:02}m", j.ticks / 216000, (j.ticks / 3600) % 60);
        if let Some(b) = j
            .battle
            .as_ref()
            .filter(|_| !matches!(u.page, Title | Intro | Name | Learn | ConfirmMove(_)))
        {
            p.foe = b.foes.first().map(|m| Panel::battler(&c, m, &b.sides[1]));
            p.lead = j.party.first().map(|m| Panel::battler(&c, m, &b.sides[0]));
        }
        if u.playing {
            p.turn = j.battle.as_ref().map(|b| b.turns);
        }
        let title = match u.page {
            Field => unreachable!(),
            Title => {
                p.subtitle = self.id.name().into();
                if u.loaded {
                    p.row("Continue", format!("{}  ·  {time}", j.player), "play.fill");
                }
                p.row(
                    "New game",
                    if u.loaded {
                        "Confirm before replacing resume"
                    } else {
                        "Begin your journey"
                    },
                    "sparkles",
                );
                "Retold"
            }
            Intro => {
                p.subtitle = "NEW GAME".into();
                p.body = c.speech()[..5]
                    .iter()
                    .map(|&x| speech(text::decode(&self.rom, x, &self.names())))
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n\n");
                p.row("Choose names", "", "arrow.right");
                "Introduction"
            }
            Name => {
                p.subtitle = if u.loaded {
                    "Replaces auto-resume only"
                } else {
                    "Up to 7 characters each"
                }
                .into();
                "Choose names"
            }
            Editor => {
                p.subtitle = "Edit this session".into();
                "Save editor"
            }
            Start => {
                p.subtitle = place;
                for (s, t, i) in [
                    ("Party", format!("{} / 6", j.party.len()), "person.2.fill"),
                    ("Bag", format!("{} / 20", j.bag.len()), "bag.fill"),
                    ("Pokédex", format!("{} seen", j.seen.len()), "book.closed.fill"),
                    ("Trainer card", j.player.clone(), "person.text.rectangle.fill"),
                    ("Save", time, "square.and.arrow.down"),
                    ("Load save", String::new(), "arrow.clockwise"),
                    ("Rewind", String::new(), "gobackward.5"),
                    ("Save editor", String::new(), "slider.horizontal.3"),
                ] {
                    p.row(s, t, i);
                }
                if self.has_terminal() {
                    p.row("PC", "Storage", "desktopcomputer");
                }
                p.row("Load quick save", "Field or battle", "clock.arrow.circlepath");
                p.row("Return to game", "", "arrow.uturn.left");
                "Menu"
            }
            Card => {
                p.subtitle = j.player.clone();
                let mut badges = format!("Badges    {} / 8", j.badges.count_ones());
                for (bit, name) in BADGES.iter().enumerate() {
                    if j.badges & (1 << bit) != 0 {
                        badges.push_str(&format!("\n  {name}"));
                    }
                }
                p.body = format!(
                    "Rival      {}\n\n{money}\n\n{badges}\n\nSteps      {}\n\nPlayed    {time}\n\n{place}",
                    j.rival, j.steps
                );
                "Trainer card"
            }
            Party | Deposit | Withdraw | Swap | Target(_) => {
                let members = if u.page == Withdraw { &j.boxed } else { &j.party };
                p.rows = members.iter().map(|m| Panel::member(&c, m)).collect();
                if members.is_empty() {
                    p.body = if u.page == Withdraw {
                        "No one in storage yet."
                    } else {
                        "Your party is empty."
                    }
                    .into();
                }
                match u.page {
                    Deposit => "Deposit",
                    Withdraw => "Withdraw",
                    Swap => "Switch lead",
                    Target(_) => "Use on",
                    _ => "Party",
                }
            }
            Member(i) => {
                if let Some(m) = j.party.get(i) {
                    let [hp, atk, def, speed, special] = m.stats;
                    p.subtitle = m.display_name(&c);
                    p.body=format!("Level {}    HP {} / {hp}\nAttack {atk}    Defense {def}\nSpeed {speed}    Special {special}\n{} XP",m.level,m.hp,m.xp);
                    if m.level < 100 {
                        let needed = c.min_experience(m.species, m.level + 1).saturating_sub(m.xp);
                        p.body.push_str(&format!("  ·  {needed} to next"));
                    }
                    for (id, pp) in m.moves.into_iter().zip(m.pp) {
                        if id != 0 {
                            p.body.push_str(&format!("\n{}    {pp} PP", c.skill_name(id)));
                        }
                    }
                    if m.moves.contains(&15) {
                        p.row(
                            "Use Cut",
                            if j.badges & 2 != 0 {
                                "Cut the tree ahead"
                            } else {
                                "Cascade Badge needed"
                            },
                            "scissors",
                        );
                    }
                    if i > 0 && m.hp > 0 {
                        p.row("Make lead", "", "arrow.up.circle");
                    }
                }
                "Summary"
            }
            Index => {
                p.subtitle = format!("{} seen  ·  {} owned", j.seen.len(), j.owned.len());
                for &d in &j.seen {
                    if let Some(idx) = c.index(d) {
                        p.row(
                            c.name(idx),
                            format!("No. {d:03}"),
                            if j.owned.contains(&d) {
                                "checkmark.circle.fill"
                            } else {
                                "eye"
                            },
                        );
                    }
                }
                if p.rows.is_empty() {
                    p.body = "Meet a creature to add an entry.".into();
                }
                "Pokédex"
            }
            Record(d) => {
                if let Some(idx) = c.index(d) {
                    p.subtitle = format!("No. {d:03}  ·  {}", c.name(idx));
                    p.body = if j.owned.contains(&d) {
                        let [h, a, b, s, t] = c.species(idx).stats;
                        format!("Owned\n\nBase HP  {h}\nAttack  {a}\nDefense  {b}\nSpeed  {s}\nSpecial  {t}")
                    } else {
                        "Seen, not caught yet.".into()
                    };
                }
                "Pokédex"
            }
            Bag | Store | Retrieve | Sell => {
                p.subtitle = money;
                let items = if u.page == Retrieve { &j.stored } else { &j.bag };
                for &(item, n) in items {
                    p.row(
                        c.item(item),
                        if u.page == Sell {
                            format!("{n}  ·  {} each", c.price(item) / 2)
                        } else {
                            format!("× {n}")
                        },
                        "cube.fill",
                    );
                }
                if items.is_empty() {
                    p.body = "Nothing here yet.".into();
                }
                match u.page {
                    Sell => "Sell one",
                    Store => "Store item",
                    Retrieve => "Get item",
                    _ => "Bag",
                }
            }
            Storage => {
                p.row(
                    "Withdraw item",
                    format!("{} stored", j.stored.len()),
                    "tray.and.arrow.down",
                );
                p.row(
                    "Deposit item",
                    format!("{} in bag", j.bag.len()),
                    "tray.and.arrow.up",
                );
                p.row(
                    "Withdraw member",
                    format!("{} stored", j.boxed.len()),
                    "person.badge.plus",
                );
                p.row(
                    "Deposit member",
                    format!("{} in party", j.party.len()),
                    "person.badge.minus",
                );
                "PC storage"
            }
            Shop => {
                p.subtitle = money;
                p.row("Buy", "", "basket.fill");
                p.row("Sell", "", "tag.fill");
                "Mart"
            }
            Buy => {
                p.subtitle = money;
                for &item in &u.stock {
                    p.row(c.item(item), format!("{} each", c.price(item)), "basket.fill");
                }
                "Buy one"
            }
            Heal => {
                p.subtitle = format!("Party  ·  {} / 6", j.party.len());
                p.care = j.party.iter().map(|m| Panel::member(&c, m)).collect();
                p.row("Restore party", "HP, status and PP", "cross.case.fill");
                "Care center"
            }
            Battle => {
                if let Some(command) = j.battle.as_ref().and_then(|b| b.sides[0].next_command(&c)) {
                    p.row(command, "Advance one turn", "forward.end.fill");
                } else {
                    p.row("Fight", "", "bolt.fill");
                    p.row("Bag", "", "bag.fill");
                    p.row("Switch", "", "arrow.left.arrow.right");
                    if j.opponent.is_none() {
                        p.row("Run", "", "figure.run");
                    }
                }
                if j.opponent.is_none() {
                    "Wild encounter"
                } else {
                    "Trainer battle"
                }
            }
            BattleSaves => {
                p.row("Quick save", "Save this turn in the quick slot", "bookmark.fill");
                p.row(
                    "Load quick save",
                    "Go to the last quick save",
                    "clock.arrow.circlepath",
                );
                p.row(
                    "Rewind turn",
                    "Undo your last battle action",
                    "arrow.uturn.backward",
                );
                "Battle saves"
            }
            Learn | ConfirmMove(_) => {
                let (index, id) = j.learning().expect("a move is waiting");
                let m = &j.party[index];
                let name = c.skill_name(id);
                p.subtitle = format!("{}  ·  Lv. {}", m.display_name(&c), m.level);
                if let ConfirmMove(slot) = u.page {
                    if let Some(slot) = slot {
                        let old = c.skill_name(m.moves[slot]);
                        p.body = format!("Forget {old} and learn {name} instead?");
                        p.row(
                            format!("Replace {old}"),
                            format!("Learn {name}"),
                            "arrow.triangle.2.circlepath",
                        );
                    } else {
                        p.body = format!("Keep all four moves and skip {name}?");
                        p.row(format!("Skip {name}"), "Keep current moves", "checkmark");
                    }
                    p.row("Go back", "Review moves", "arrow.uturn.left");
                    if slot.is_some() {
                        "Replace move?"
                    } else {
                        "Skip this move?"
                    }
                } else {
                    let skill = c.skill(id);
                    let power = if skill.power > 0 {
                        format!("{} power", skill.power)
                    } else {
                        "Status".into()
                    };
                    p.body = format!(
                        "{name}  ·  {power}  ·  {} PP\n\nChoose a move to replace.",
                        skill.pp
                    );
                    for (old, pp) in m.moves.into_iter().zip(m.pp) {
                        p.row(c.skill_name(old), format!("{pp} PP left"), "bolt.fill");
                    }
                    p.row("Keep current moves", format!("Skip {name}"), "arrow.uturn.left");
                    "Learn a move"
                }
            }
            Skills => {
                if let (Some(m), Some(b)) = (j.party.first(), &j.battle) {
                    let side = &b.sides[0];
                    if !side.choices(m).is_empty() {
                        for (id, pp) in side.loadout(m) {
                            if id == 0 {
                                continue;
                            }
                            let skill = c.skill(id);
                            let note = if side.disabled_move(id) {
                                "Disabled"
                            } else if pp == 0 {
                                "Exhausted"
                            } else {
                                match skill.effect {
                                    fx::VANISH | fx::CHARGE => "Two turns",
                                    fx::FRENZY | fx::BIND | fx::RAGE => "Locks in",
                                    fx::STORE => "Stores damage",
                                    fx::RECHARGE => "Needs rest",
                                    fx::PRIORITY => "Fast",
                                    fx::RECOIL => "Recoil",
                                    _ if skill.power == 0 => "Status",
                                    _ => "Attack",
                                }
                            };
                            p.row(c.skill_name(id), format!("{pp} PP  ·  {note}"), "bolt.fill");
                        }
                    }
                }
                if p.rows.is_empty() {
                    p.row("Last resort", "No usable moves  ·  Recoil", "bolt");
                }
                "Fight"
            }
            Save | Load | Rewind | QuickLoad => {
                p.body = match u.page {
                    Save => "Replace your manual save? Auto-resume stays separate.",
                    Load => "Replace this session with your manual save?",
                    QuickLoad => "Replace this session with your last quick save?",
                    Rewind if j.battle.is_some() => "Undo the last turn? Your quick save stays intact.",
                    _ => "Go back about five seconds?",
                }
                .into();
                p.row("Confirm", "", "checkmark");
                p.row("Cancel", "", "xmark");
                match u.page {
                    Save => "Save game",
                    Load => "Load save",
                    QuickLoad => "Load quick save",
                    Rewind if j.battle.is_some() => "Rewind turn",
                    _ => "Rewind",
                }
            }
        };
        p.title = title.into();
        p
    }
    fn has_terminal(&self) -> bool {
        self.map_id() == self.lay.reds_house_2f
            || self.map_name().ends_with("_POKECENTER")
            || self.map_name() == "INDIGO_PLATEAU_LOBBY"
    }
    pub(super) fn ui_input(&mut self, pressed: B) -> bool {
        if self.ui.page == Field && self.ui.log.is_empty() {
            if self.textbox.is_some() || self.fade.is_some() {
                return false;
            }
            self.ui.pending_start |= pressed.contains(B::START);
            if self.ow.player.step.is_none() {
                if std::mem::take(&mut self.ui.pending_start) {
                    self.ui.goto(Start);
                    self.ui.sound = 1;
                    return true;
                }
                if pressed.contains(B::SELECT) {
                    self.ui.request = 4;
                    return true;
                }
                if pressed.contains(B::A)
                    && self.field_action(pressed.direction().unwrap_or(self.ow.player.facing))
                {
                    return true;
                }
            }
            return false;
        }
        if pressed == B::empty() {
            return true;
        }
        if !self.ui.log.is_empty() {
            if pressed.intersects(B::A | B::B) {
                self.choose(0);
            }
            return true;
        }
        if self.ui.page == Battle && pressed.contains(B::START) {
            self.ui.goto(BattleSaves);
            self.ui.sound = 1;
        } else if self.ui.playing
            && pressed.contains(B::SELECT)
            && !matches!(self.ui.page, Name | Editor | Save | Load | QuickLoad | Rewind)
        {
            self.ui.request = 4;
        } else if pressed.contains(B::B)
            || pressed.contains(B::START) && matches!(self.ui.page, Start | BattleSaves)
        {
            self.back();
        } else if pressed.intersects(B::A | B::START) {
            self.choose(self.ui.cursor);
        } else if let Some(d) = pressed.direction() {
            let n = self.panel().rows.len();
            if n > 0 {
                self.ui.cursor = (self.ui.cursor
                    + if matches!(d, super::Dir::Up | super::Dir::Left) {
                        n - 1
                    } else {
                        1
                    })
                    % n;
                self.ui.changed();
                self.ui.sound = 1;
            }
        }
        true
    }
    pub fn back(&mut self) {
        let page = self.ui.page;
        let u = &mut self.ui;
        if !u.log.is_empty() {
            u.log.clear();
            u.changed();
            return;
        }
        let next = match page {
            Field | Title | Battle => return,
            Intro => Title,
            Name => Intro,
            Start | Heal | Storage | Shop => Field,
            Skills | Swap | BattleSaves => Battle,
            QuickLoad | Rewind if self.journey.battle.is_some() => BattleSaves,
            Learn => ConfirmMove(None),
            ConfirmMove(_) => Learn,
            Member(_) => Party,
            Record(_) => Index,
            Target(_) => Bag,
            Buy | Sell => Shop,
            Deposit | Withdraw | Store | Retrieve => Storage,
            Bag if self.journey.battle.is_some() => Battle,
            _ => Start,
        };
        u.goto(next);
        u.sound = 1;
    }
    pub fn choose(&mut self, i: usize) {
        if !self.ui.log.is_empty() {
            self.ui.log.clear();
            self.ui.changed();
            return;
        }
        if i >= self.panel().rows.len() {
            return;
        }
        let has_pc = self.has_terminal();
        let c = super::catalog::Book {
            rom: &self.rom,
            id: self.id,
        };
        let u = &mut self.ui;
        let j = &mut self.journey;
        u.sound = 1;
        u.changed();
        match u.page {
            Title if u.loaded && i == 0 => {
                u.reset(j);
            }
            Title => u.goto(Intro),
            Intro => u.goto(Name),
            Start => u.goto(
                [
                    Party,
                    Bag,
                    Index,
                    Card,
                    Save,
                    Load,
                    Rewind,
                    Editor,
                    if has_pc { Storage } else { QuickLoad },
                    if has_pc { QuickLoad } else { Field },
                    Field,
                ][i],
            ),
            Party => u.goto(Member(i)),
            Member(n) => {
                let cut = j.party.get(n).is_some_and(|m| m.moves.contains(&15));
                if cut && i == 0 {
                    if j.badges & 2 == 0 {
                        u.notice("Cascade Badge needed.");
                    } else {
                        self.use_cut();
                    }
                } else if j.party.get(n).is_some_and(|m| m.hp > 0) && i == usize::from(cut) {
                    j.party.swap(0, n);
                    u.goto(Party);
                }
            }
            Index => {
                if let Some(&d) = j.seen.iter().nth(i) {
                    u.goto(Record(d));
                }
            }
            Bag => {
                if j.bag[i].0 <= 4 {
                    self.use_item(i, 0);
                } else {
                    u.goto(Target(i));
                }
            }
            Target(slot) => self.use_item(slot, i),
            Storage => u.goto([Retrieve, Store, Withdraw, Deposit][i]),
            Store => {
                if journey::add(&mut j.stored, j.bag[i].0, 50) {
                    journey::take(&mut j.bag, i);
                    u.goto(Storage);
                } else {
                    u.notice("Storage is full.");
                }
            }
            Retrieve => {
                if journey::add(&mut j.bag, j.stored[i].0, 20) {
                    journey::take(&mut j.stored, i);
                    u.goto(Storage);
                } else {
                    u.notice("The bag is full.");
                }
            }
            Deposit => {
                if !j.party.iter().enumerate().any(|(n, m)| n != i && m.hp > 0) {
                    u.notice("Keep a healthy member with you.");
                } else if j.boxed.len() >= 240 {
                    u.notice("Storage is full.");
                } else {
                    j.boxed.push(j.party.remove(i));
                    u.goto(Storage);
                }
            }
            Withdraw => {
                if j.party.len() >= 6 {
                    u.notice("Your party is full.");
                } else {
                    j.party.push(j.boxed.remove(i));
                    u.goto(Storage);
                }
            }
            Shop => u.goto(if i == 0 { Buy } else { Sell }),
            Buy => {
                let id = u.stock[i];
                let cost = c.price(id);
                if cost == 0 || cost > j.cash {
                    u.notice("Not enough funds.");
                } else if journey::add(&mut j.bag, id, 20) {
                    j.cash -= cost;
                    u.sound = 4;
                    u.notice(&format!("Bought {}.", c.item(id)));
                } else {
                    u.notice("Your bag is full.");
                }
            }
            Sell => {
                let price = c.price(j.bag[i].0) / 2;
                if price == 0 || j.cash + price > 999999 {
                    u.notice("Cannot sell this.");
                } else {
                    journey::take(&mut j.bag, i);
                    j.cash += price;
                    u.cursor = 0;
                    u.notice(&format!("Sold for {price}."));
                }
            }
            Heal => {
                j.heal(&c);
                u.goto(Field);
                u.sound = 4;
                u.notice("Party fully restored.");
            }
            BattleSaves => match i {
                0 => u.request = 4,
                1 => u.goto(QuickLoad),
                _ => u.goto(Rewind),
            },
            Battle if j.battle.as_ref().is_some_and(|b| b.sides[0].committed()) => self.turn(Action::Advance),
            Battle => match i {
                0 => u.goto(Skills),
                1 => u.goto(Bag),
                2 => u.goto(Swap),
                _ => self.turn(Action::Run),
            },
            Learn => u.goto(ConfirmMove((i < 4).then_some(i))),
            ConfirmMove(_) if i != 0 => u.goto(Learn),
            ConfirmMove(slot) => {
                let Some((index, id)) = j.learning() else {
                    return;
                };
                let member = &mut j.party[index];
                if member.resolve_move(&c, id, slot) {
                    let verb = if slot.is_some() { "learned" } else { "skipped" };
                    let message = format!("{} {verb} {}.", member.display_name(&c), c.skill_name(id));
                    u.resume_play(j);
                    u.notice(&message);
                    if slot.is_some() {
                        u.sound = 4;
                    }
                }
            }
            Swap => self.turn(Action::Switch(i)),
            Skills => {
                let Some(b) = &j.battle else {
                    return;
                };
                let side = &b.sides[0];
                let moves = side.loadout(&j.party[0]);
                let slot = moves
                    .iter()
                    .enumerate()
                    .filter(|(_, (id, _))| *id != 0)
                    .nth(i)
                    .map_or(0, |(n, _)| n);
                if !side.choices(&j.party[0]).is_empty() {
                    let (id, pp) = moves[slot];
                    if side.disabled_move(id) || pp == 0 {
                        u.notice(if pp == 0 {
                            "No PP left. Choose another move."
                        } else {
                            "That move is disabled. Choose another move."
                        });
                        return;
                    }
                }
                self.turn(Action::Move(slot));
            }
            Save | Load | Rewind | QuickLoad => {
                if i == 0 {
                    u.request = match u.page {
                        Save => 1,
                        Load => 2,
                        QuickLoad => 5,
                        Rewind if j.battle.is_some() => 6,
                        _ => 3,
                    }
                } else {
                    u.goto(if j.battle.is_some() { BattleSaves } else { Start })
                }
            }
            _ => {}
        }
    }
}
