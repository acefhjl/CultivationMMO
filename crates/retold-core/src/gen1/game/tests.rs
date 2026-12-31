//! Isolated, invented rooms and marker strings. No game assets required.
use super::*;
use crate::gen1::world::Step;
use crate::rom::FarPtr as Ptr;
use Buttons as B;

const GAMES: [GameId; 3] = [GameId::Red, GameId::Blue, GameId::Yellow];

fn synthetic(id: GameId) -> Game {
    let yellow = id == GameId::Yellow;
    let lay = match id {
        GameId::Red => &layout::RED,
        GameId::Blue => &layout::BLUE,
        _ => &layout::YELLOW,
    };
    let intro = if yellow { &messages::Y } else { &messages::RB };
    let mut bytes = vec![0; 0x100000];
    let mut put = |p, value: &[u8]| {
        let start = Rom::file_offset(p);
        bytes[start..start + value.len()].copy_from_slice(value);
    };
    let message = |s: &str| {
        let mut data = vec![0];
        data.extend(text::encode(s));
        data.push(0x57);
        data
    };
    // Different coordinates, IDs and names from a real cartridge. Leave the
    // professor hidden and the decoy at the exit, as they are on first entry.
    let daisy = if yellow {
        Ptr::new(6, 0x5c5b)
    } else {
        Ptr::new(6, 0x5b5d)
    };
    let mut lab = vec![intro.entrance, intro.rival, intro.professor];
    lab.extend(intro.balls.iter().map(|b| b.0));
    for (i, (map, bank, actors)) in [
        (38u8, 0x17, vec![]),
        (37, 0x12, vec![intro.mom, intro.tv]),
        (39, 6, vec![daisy]),
        (0, 6, vec![intro.guide, Ptr::new(6, 0x7100)]),
        (40, 7, lab),
        (12, 7, vec![]),
        (1, 6, vec![intro.question, intro.question, intro.question, intro.question, intro.question, intro.question, intro.old_man_again, intro.old_man]),
        (42, 7, vec![intro.question]),
        (33, 7, vec![intro.question, intro.question]),
        (14, 7, vec![intro.question]),
        (34, 7, vec![intro.question]),
        (120, 7, vec![intro.question]),
    ]
    .into_iter()
    .enumerate()
    {
        let h = Ptr::new(bank, 0x6000 + i as u16 * 0x200);
        let ts = if map < 37 { 0 } else { 1 };
        put(lay.map_header_banks.offset(map as u16), &[bank]);
        put(
            lay.map_header_pointers.offset(2 * map as u16),
            &h.addr.to_le_bytes(),
        );
        put(h, &[ts, 5, 6]);
        for (field, delta) in [(3, 0x20), (5, 0x40), (10, 0x60)] {
            put(h.offset(field), &h.offset(delta).addr.to_le_bytes());
        }
        if map == 0 {
            put(h.offset(9), &[8, 12]); // north neighbor
            put(h.offset(21), &h.offset(0x60).addr.to_le_bytes());
        } else if map == 12 {
            put(h.offset(9), &[4, 0]); // south neighbor
            put(h.offset(21), &h.offset(0x60).addr.to_le_bytes());
        }
        if ts == 0 {
            put(h.offset(0x20), &[1; 6]);
        } // grass across top
        let mut objects = vec![2, 1, 9, 3, 0, 0, 0, actors.len() as u8];
        for (j, actor) in actors.into_iter().enumerate() {
            put(h.offset(0x40 + 2 * j as u16), &actor.addr.to_le_bytes());
            put(actor, &[0x08, 0xff]);
            let (x, y) = match (map, j) {
                (40, 0) => (3, 8),
                (40, 1) => (1, 2),
                (40, 2) => (3, 2),
                (40, _) => (j as u8 + 2, 3),
                (0, 0) => (8, 6),
                _ => (3 + 2 * j as u8, 4),
            };
            objects.extend_from_slice(&[2, y + 4, x + 4, 0xff, 0xd0, j as u8 + 1]);
        }
        put(h.offset(0x60), &objects);
        let table = lay.toggleable_object_map_pointers;
        let entry = Ptr::new(table.bank, 0x7200 + 8 * i as u16);
        put(table.offset(map as u16 * 2), &entry.addr.to_le_bytes());
        put(
            entry,
            match map {
                40 => &[40, 3, 0x11, 0xff],
                0 => &[0, 1, 0x11, 0xff],
                _ => &[0xff],
            },
        );
    }
    for ts in 0..=1 {
        let (bank, addr) = if yellow { (1, 0x7400) } else { (0, 0x3900) };
        let collision = Ptr::new(bank, addr);
        let tiles = lay.tilesets.offset(ts * 12);
        put(tiles, &[0x1b, 0, 0x50, 0, 0x60]);
        put(tiles.offset(5), &collision.addr.to_le_bytes());
        put(tiles.offset(7), &[9, 0xff, 0xff, 8, 0]);
        put(collision, &[7, 8, 0xff]);
    }
    put(Ptr::new(0x1b, 0x5000), &[7; 16]);
    put(Ptr::new(0x1b, 0x5010), &[8; 16]);
    put(Ptr::new(0x1b, 0x5020), &[9; 16]);
    put(lay.ledge_tiles, &[0xff]);
    put(lay.tile_pair_collisions_land, &[0xff]);
    put(lay.door_tile_id_pointers, &[0xff]);
    put(Ptr::new(6, 0x7100), &[0x17, 0, 0x71, 0x24, 0x50]);
    put(Ptr::new(0x24, 0x7100), &message("Plain"));
    put(
        if yellow {
            Ptr::new(0x2a, 0x440c)
        } else {
            Ptr::new(0x25, 0x4b07)
        },
        &[0, 0x52, 0x57],
    );
    put(
        if yellow {
            Ptr::new(0x2a, 0x456f)
        } else {
            Ptr::new(0x25, 0x4c3c)
        },
        &message("Here"),
    );
    for (ptr, value) in [
        (intro.rest, "Rest"),
        (intro.rested, "OK"),
        (intro.stop, "Stop"),
        (intro.warning, "Unsafe"),
        (intro.offer, "Offer"),
        (intro.choose, "Choose"),
        (intro.waiting, "Wait"),
        (intro.rival_ready, "Ready"),
        (intro.advice, "Advice"),
        (intro.look, "Look"),
        (intro.ask, "Ask"),
        (intro.yes, "Yes"),
        (intro.no, "No"),
    ] {
        put(ptr, &message(value));
    }
    for &page in intro.handoff {
        put(page, &message("Next"));
    }
    for (i, &(_, ptr, dex)) in intro.balls.iter().enumerate() {
        if !yellow {
            put(ptr, &message("Offer"));
        }
        put(intro.dex_order.offset(i as u16 + 15), &[dex]);
        put(intro.names.offset((i as u16 + 15) * 10), &[0x80 + i as u8, 0x50]);
    }
    put(intro.received, &[0, 0x8c, 0x50, 1, 0x6d, 0xcd, 0, 0xe7, 0x57]);
    put(intro.dex_order.offset(20), &[if yellow { 19 } else { 13 }]);
    put(intro.challenge, &message("Challenge"));
    put(intro.farewell, &message("Bye"));
    for (ptr, value) in [
        (intro.pokedex_got, "Pokedex"),
        (intro.raise, "Raise"),
        (intro.deliver, "Deliver"),
        (intro.thanks, "Thanks"),
        (intro.gramps, "Gramps"),
        (intro.rival_second, "Second"),
        (intro.request, "Request"),
        (intro.invention, "Invention"),
        (intro.got_pokedex, "GotDex"),
        (intro.dream, "Dream"),
        (intro.rival_leave, "Leave"),
        (intro.mart_hello, "MartHello"),
        (intro.mart_parcel, "MartParcel"),
        (intro.mart_bye, "MartBye"),
        (intro.r22_before, "Before"),
        (intro.r22_after, "After"),
        (intro.around, "Around"),
        (intro.poke_balls, "Balls"),
        (intro.balls_how, "BallsHow"),
        (intro.see_me, "SeeMe"),
        (intro.sleepy, "Sleepy"),
        (intro.coffee, "Coffee"),
        (intro.catch_how, "CatchHow"),
        (intro.time_money, "TimeMoney"),
        (intro.weaken, "Weaken"),
        (intro.want_again, "WantAgain"),
        (intro.watch_closely, "Watch"),
        (intro.not_good, "NotGood"),
        (intro.losing_touch, "Losing"),
        (intro.guard_deny, "Deny"),
        (intro.guard_ok, "BadgeOk"),
        (intro.champion_intro, "ChampIntro"),
        (intro.champion_after, "ChampAfter"),
    ] {
        put(ptr, &message(value));
    }
    // Species records so the chosen starter joins the party in this small world.
    for dex in [1u8, 4, 7, 25, 13, 19] {
        put(
            Ptr::new(14, 0x43de + (dex as u16 - 1) * 28),
            &[dex, 65, 74, 48, 70, 86, 3, 3, 170, 120],
        );
    }
    // A plain damaging move and three one-member rival teams for the lab.
    put(Ptr::new(14, 0x4000), &[0, 1, 40, 0, 255, 30]);
    let teams = if yellow { 0x5dd1 } else { 0x5d3b };
    put(Ptr::new(14, teams), &[0, 0x6f]);
    put(Ptr::new(14, teams).offset(2 * (225 - 201)), &[0, 0x6f]);
    put(Ptr::new(14, teams).offset(2 * (243 - 201)), &[0, 0x6f]);
    // An invented badge list and one gate row for the Route 23 check.
    put(intro.guard_rows, &[5, 0xff]);
    for (i, name) in ["FIRST", "SECOND", "THIRD", "FOURTH", "FIFTH", "SIXTH", "SEVENTH"].iter().enumerate() {
        let at = intro.badge_list.offset(0x20 + 16 * i as u16);
        let mut bytes = text::encode(&format!("{name}BADGE"));
        bytes.push(0x50);
        put(at, &bytes);
        put(intro.badge_list.offset(2 * i as u16), &at.addr.to_le_bytes());
    }
    put(
        Ptr::new(14, 0x6f00),
        &[255, 5, 16, 0, 255, 5, 16, 0, 255, 5, 16, 0, 255, 5, 16, 0, 255, 5, 16, 0, 255, 5, 16, 0],
    );
    // Route 3: one invented trainer at (6,4) facing right with a three-tile sight range.
    put(
        Ptr::new(7, 0x7260),
        &[2, 1, 9, 3, 0, 0, 0, 1, 2, 8, 10, 0xff, 0xd3, 0x41, 201, 1],
    );
    let tables = match id {
        GameId::Red => crate::gen1::trainers::RED,
        GameId::Blue => crate::gen1::trainers::BLUE,
        _ => crate::gen1::trainers::YELLOW,
    };
    if let Some(&(_, at)) = tables.iter().find(|&&(m, _)| m == 14) {
        put(at, &[1, 0x30, 0x00, 0xd8, 0x00, 0x60, 0x00, 0x60, 0x00, 0x60, 0x00, 0x60, 0xff]);
    }
    let mut g = Game::new(id, bytes).unwrap();
    g.options.text_speed = 0;
    g.options.walk_speed = 4;
    g.options.run_speed = 8;
    g
}

fn at(g: &mut Game, map: u8, x: i32, y: i32) {
    assert!(g.debug_goto(map));
    g.ow.player.x = x;
    g.ow.player.y = y;
    g.ow.player.facing = Dir::Up;
}

fn tap(g: &mut Game, keys: B) {
    g.step(keys);
    g.step(B::empty());
}

fn see(g: &Game, expected: &str) {
    let line = &g.textbox.as_ref().expect("missing text box").lines[0];
    assert!(
        line.starts_with(&text::encode(expected)),
        "{:?} {} expected {expected}, got {line:x?}",
        g.id,
        g.map_name()
    );
}

fn finish(g: &mut Game) {
    for _ in 0..30 {
        if g.textbox.is_none() {
            return;
        }
        tap(g, B::A);
    }
    panic!("stuck in dialogue");
}

#[test]
fn mom_daisy_counters_and_quick_taps_on_moving_people() {
    for id in GAMES {
        let mut g = synthetic(id);
        at(&mut g, 37, 3, 6);
        assert!(g.debug_text_has_words(1));
        g.step(B::UP);
        tap(&mut g, B::A); // on the way to the square next to Mom
        for _ in 0..6 {
            g.step(B::LEFT);
        }
        see(&g, "RED");
        assert_eq!(g.ow.npcs[0].facing, Dir::Down);
        assert_eq!((g.ow.player.x, g.ow.player.y), (3, 5));
        finish(&mut g);
        at(&mut g, 39, 3, 6);
        g.ow.map.blockset[0][14] = 9; // a counter
        tap(&mut g, B::A);
        see(&g, "Here");
        finish(&mut g);
        for (x, dir) in [(5, Dir::Right), (4, Dir::Right)] {
            at(&mut g, 0, 5, 5);
            g.ow.npcs[0].x = x;
            g.ow.npcs[0].step = Some(Step {
                dir,
                done: 5,
                total: 16,
                jump: false,
            });
            tap(&mut g, B::A);
            see(&g, "Plain");
            assert_eq!(g.ow.npcs[0].x, 5);
            finish(&mut g);
        }
        at(&mut g, 1, 3, 5);
        for (button, answer) in [(B::A, "Yes"), (B::B, "No")] {
            tap(&mut g, B::A);
            see(&g, "Ask");
            tap(&mut g, B::A);
            tap(&mut g, button);
            see(&g, answer);
            finish(&mut g);
        }
    }
}

#[test]
fn first_grass_stops_a_run_and_starter_unlocks_the_route_after_resume() {
    for id in GAMES {
        for (index, dex) in (if id == GameId::Yellow {
            vec![25]
        } else {
            vec![1, 4, 7]
        })
        .into_iter()
        .enumerate()
        {
            let mut g = synthetic(id);
            at(&mut g, 40, 5, 4);
            tap(&mut g, B::A);
            see(&g, "Look");
            finish(&mut g);
            assert_eq!(g.progress, Progress::Exploring);
            let col = 3 + (index as i32 % 2);
            at(&mut g, 0, col, 3);
            for _ in 0..18 {
                g.step(B::B | B::UP);
            }
            see(&g, "Stop");
            assert_eq!((g.map_id(), g.ow.player.y), (0, 2));
            assert!(g.ow.player.step.is_none());
            assert_eq!(g.ow.npcs.len(), 2);
            tap(&mut g, B::A);
            see(&g, "Unsafe");
            tap(&mut g, B::A);
            see(&g, "Offer");
            assert_eq!(g.map_name(), "OAKS_LAB");
            let lab = g.save();
            assert!(g.load(&lab));
            assert_eq!(g.progress, Progress::Choosing);
            assert!(!g.ow.npcs.iter().any(|n| n.text == 1));
            tap(&mut g, B::A);
            see(&g, "Choose");
            finish(&mut g);
            g.ow.player.x = 5 + index as i32;
            g.ow.player.y = 4;
            if id != GameId::Yellow {
                tap(&mut g, B::A);
                tap(&mut g, B::A);
                tap(&mut g, B::B);
                assert_eq!(g.progress, Progress::Choosing);
                assert!(g.textbox.is_none());
            }
            tap(&mut g, B::A);
            for _ in 0..10 {
                if g.progress.has_partner() {
                    break;
                }
                tap(&mut g, B::A);
            }
            assert_eq!(g.progress, Progress::Partner(dex));
            if id != GameId::Yellow {
                see(&g, "Next");
                tap(&mut g, B::A);
            }
            see(&g, &format!("M{}!", (b'A' + index as u8) as char));
            finish(&mut g);
            let chosen = g.save();
            let mut resumed = synthetic(id);
            assert!(resumed.load(&chosen));
            assert_eq!(resumed.progress, Progress::Partner(dex));
            assert!(!resumed.ow.npcs.iter().any(|n| n.text == 4 + index as u8));
            assert_eq!(
                resumed.ow.npcs.iter().filter(|n| n.text >= 4).count(),
                usize::from(id != GameId::Yellow)
            );
            at(&mut resumed, 37, 3, 5);
            tap(&mut resumed, B::A);
            see(&resumed, "Rest");
            tap(&mut resumed, B::B);
            see(&resumed, "OK");
            finish(&mut resumed);
            at(&mut resumed, 0, col, 2);
            for _ in 0..6 {
                resumed.step(B::UP | B::B);
            }
            resumed.step(B::B); // finish the last half-step at running speed
            assert_eq!(resumed.map_id(), 12);
            assert!(resumed.textbox.is_none());
        }
    }
}

#[test]
fn old_route_save_survives_and_can_reach_lab_without_resetting() {
    for id in GAMES {
        let mut g = synthetic(id);
        let old = [b'R', b'T', b'L', b'D', 1, id as u8, 12, 3, 0, 2, 0, 1, 0];
        assert!(g.load(&old));
        assert_eq!((g.map_id(), g.ow.player.x, g.ow.player.y), (12, 3, 2));
        tap(&mut g, B::UP);
        see(&g, "Stop");
        tap(&mut g, B::A);
        tap(&mut g, B::A);
        tap(&mut g, B::B);
        assert_eq!(g.map_id(), 12);
        assert_eq!(g.ow.player.y, 2);
        tap(&mut g, B::UP);
        finish(&mut g);
        assert_eq!(g.map_id(), 40);
        let mut truncated = g.save();
        truncated.pop();
        assert!(!g.load(&truncated));
        truncated.push(3);
        assert!(!g.load(&truncated));
        assert_eq!(g.progress, Progress::Choosing);
    }
}

#[test]
fn scripted_greetings_resolve_in_the_correct_cartridge_bank() {
    // Independent pairs from the three symbol files. Ensure an actual button
    // press opens just this person's text, not the adjacent person's script.
    for id in GAMES {
        let yellow = id == GameId::Yellow;
        let mut g = synthetic(id);
        let cases = if yellow {
            [
                (7, 0x4362, 0x28, 0x6bd1),    // Route 1, sample
                (7, 0x436e, 0x28, 0x6cb1),    // Yellow's extra script wrapper
                (7, 0x4c13, 0x2a, 0x52f3),    // lab scientist
                (6, 0x523f, 0x2d, 0x4629),    // closed gym
                (0x11, 0x426d, 0x2c, 0x7772), // nurse
                (0x18, 0x5174, 0x26, 0x436f), // trainer greeting
            ]
        } else {
            [
                (7, 0x4ab8, 0x23, 0x55bf),
                (7, 0x5336, 0x25, 0x526b),
                (7, 0x53fb, 0x25, 0x57eb),
                (6, 0x5107, 0x29, 0x4437),
                (0x11, 0x426b, 0x28, 0x686d),
                (0x18, 0x516c, 0x20, 0x4359),
            ]
        };
        at(&mut g, 37, 3, 5);
        for (index, (bank, script, body_bank, body)) in cases.into_iter().enumerate() {
            let mut bytes = vec![0xff; 0x100000];
            g.ow.map.header.bank = bank;
            let table = Rom::file_offset(g.ow.map.header.texts);
            bytes[table..table + 2].copy_from_slice(&u16::to_le_bytes(script));
            bytes[Rom::file_offset(Ptr::new(bank, script))] = if index == 4 { 0xff } else { 0x08 };
            let start = Rom::file_offset(Ptr::new(body_bank, body));
            bytes[start..start + 3].copy_from_slice(&[0, 0x80 + index as u8, 0x57]);
            g.rom = Rom::new(bytes);
            assert!(g.debug_text_has_words(1), "{id:?} entry {script:x}");
            tap(&mut g, B::A);
            see(&g, &((b'A' + index as u8) as char).to_string());
            finish(&mut g);
        }
    }
}

#[test]
fn held_buttons_do_not_dismiss_pages_or_accept_a_partner() {
    for id in GAMES {
        let mut g = synthetic(id);
        at(&mut g, 0, 4, 2);
        g.options.text_speed = 3;
        for _ in 0..42 {
            g.step(B::UP | B::B);
        }
        see(&g, "Stop");
        assert_eq!(g.map_id(), 0);
        for _ in 0..45 {
            g.step(B::A);
        }
        see(&g, "Unsafe");
        assert_eq!(g.map_id(), 0);
        g.options.text_speed = 0;
        g.step(B::empty());
        finish(&mut g);
        assert_eq!(g.map_id(), 40);
        // Reach the table using only the pad, without walking through a speaker.
        tap(&mut g, B::DOWN);
        for _ in 0..3 {
            g.step(B::empty());
        }
        for _ in 0..8 {
            g.step(B::RIGHT);
        }
        g.step(B::empty());
        assert_eq!((g.ow.player.x, g.ow.player.y), (5, 4));
        for _ in 0..10 {
            g.step(B::UP | B::A);
        }
        assert!(g.textbox.is_some());
        assert_eq!(g.progress, Progress::Choosing);
        g.step(B::empty());
        finish(&mut g);
        assert!(g.progress.has_partner());
    }
}

#[test]
fn grass_checks_cover_side_approach_old_boundaries_and_ordinary_floor() {
    for id in GAMES {
        let mut g = synthetic(id);
        at(&mut g, 0, 3, 2);
        g.ow.map.blocks[1] = 0; // standard floor on the approach, no grass marker
        tap(&mut g, B::UP);
        see(&g, "Stop");
        let mut old = g.save();
        old[4] = 1;
        old[9] = 0;
        assert!(g.load(&old[..13]));
        tap(&mut g, B::UP);
        see(&g, "Stop");
        assert_eq!(g.map_id(), 0);
        old[6] = 12;
        old[9] = 3;
        assert!(g.load(&old[..13]));
        g.ow.map.blocks[8] = 1; // adjacent patch on Route 1
        tap(&mut g, B::RIGHT);
        see(&g, "Stop");
        assert!(g.ow.player.step.is_none());
        assert!(g.load(&old[..13]));
        tap(&mut g, B::LEFT);
        assert!(g.textbox.is_none());
        assert!(g.ow.player.step.is_some());
    }
}

fn snapshot(g: &Game) -> serde_json::Value {
    serde_json::from_slice(&g.ui_json()).unwrap()
}
fn select(g: &mut Game, title: &str) {
    let panel = snapshot(g);
    let i = panel["rows"]
        .as_array()
        .unwrap()
        .iter()
        .position(|r| r["title"] == title)
        .unwrap_or_else(|| panic!("{title} missing in {panel}"));
    g.choose(i);
}
fn travel(g: &mut Game, b: B) {
    g.step(b);
    for _ in 0..16 {
        g.step(B::empty());
    }
}

#[test]
fn profile_save_and_storage_use_the_same_data_across_sessions() {
    for id in 1..=3 {
        let mut g = fixture::demo(id);
        g.show_title(false);
        assert!(!g.playing());
        select(&mut g, "New game");
        assert!(snapshot(&g)["body"].as_str().unwrap().contains("expedition"));
        select(&mut g, "Choose names");
        assert!(!g.profile("", "Test", 0));
        assert!(!g.profile("TOOLONG8", "Test", 0));
        assert!(g.profile("May", "Rin", 0));
        assert!(g.playing());
        assert!(g.journey.party.is_empty());
        tap(&mut g, B::START);
        select(&mut g, "PC");
        select(&mut g, "Withdraw item");
        select(&mut g, "Tonic");
        assert_eq!(g.journey.bag, [(20, 1)]);
        assert!(g.journey.stored.is_empty());
        g.back();
        tap(&mut g, B::A);
        assert!(snapshot(&g)["log"][0].as_str().unwrap().contains("Tonic"));
        g.choose(0);
        assert_eq!(g.journey.bag, [(20, 2)]);
        travel(&mut g, B::RIGHT);
        assert_eq!(g.ow.player.x, 4);
        tap(&mut g, B::A | B::RIGHT);
        select(&mut g, "Buy");
        select(&mut g, "Capsule");
        g.choose(0);
        assert_eq!(g.journey.cash, 2800);
        g.back();
        select(&mut g, "Sell");
        select(&mut g, "Tonic");
        g.choose(0);
        assert_eq!(g.journey.cash, 2900);
        g.back();
        g.back();
        tap(&mut g, B::START);
        select(&mut g, "Save");
        select(&mut g, "Confirm");
        assert_eq!(g.request(), 1);
        let data = g.save();
        g.io_result(1, true);
        g.choose(0);
        select(&mut g, "Save editor");
        assert!(g.profile("Foo", "Bar", 150));
        let mut h = fixture::demo(id);
        assert!(h.load(&data));
        assert_eq!(h.journey.cash, 2900);
        assert_eq!(&h.journey.player, "May");
        assert_eq!(&h.journey.rival, "Rin");
        assert_eq!(h.journey.bag, [(20, 1), (4, 1)]);
        assert_eq!(h.ow.player.x, 4);
        assert!(!h.ow.npcs.iter().any(|n| n.index == 1));
        assert_eq!(data, h.save());
        for i in 0..data.len() {
            let mut bad = data.clone();
            bad[i] ^= 0x20;
            assert!(!h.load(&bad), "unexpected byte accepted at {i}");
        }
        assert_eq!(data, h.save());
        assert!(!fixture::demo(id % 3 + 1).load(&data));
    }
}
#[test]
fn wild_battle_resume_catch_party_and_dex_are_connected() {
    for id in 1..=3 {
        let mut g = fixture::demo(id);
        g.options.encounter_rate = 200;
        for b in [B::DOWN, B::RIGHT, B::RIGHT, B::RIGHT] {
            travel(&mut g, b);
        }
        assert_eq!(g.ui.page, ui::Page::Battle);
        assert_eq!(snapshot(&g)["foe"]["title"], "MOSS");
        let state = g.save();
        let mut h = fixture::demo(id);
        assert!(h.load(&state));
        for game in [&mut g, &mut h] {
            select(game, "Fight");
            select(game, "Boost");
            game.choose(0);
            assert_eq!(game.journey.party[0].pp[1], 11);
        }
        assert_eq!(h.save(), g.save());
        select(&mut g, "Bag");
        g.choose(1);
        assert_eq!(g.ui.page, ui::Page::Field);
        assert_eq!(g.journey.party.len(), 2);
        assert_eq!(g.journey.bag, [(4, 3)]);
        g.choose(0);
        tap(&mut g, B::START);
        select(&mut g, "Pokédex");
        select(&mut g, "MOSS");
        assert!(snapshot(&g)["body"].as_str().unwrap().contains("Owned"));
        g.back();
        g.back();
        select(&mut g, "PC");
        select(&mut g, "Deposit member");
        select(&mut g, "MOSS");
        assert_eq!(g.journey.boxed.len(), 1);
        select(&mut g, "Withdraw member");
        select(&mut g, "MOSS");
        assert!(g.journey.boxed.is_empty());
    }
}
#[test]
fn trainer_team_and_defeat_flags_survive_resume() {
    let mut g = fixture::demo(1);
    g.ow.player.x = 5;
    g.ow.player.y = 8;
    g.ow.player.facing = Dir::Down;
    tap(&mut g, B::A);
    assert_eq!(g.journey.battle.as_ref().unwrap().foes.len(), 2);
    assert_eq!(snapshot(&g)["rows"].as_array().unwrap().len(), 3);
    g.journey.party[0].stats[1] = 200;
    g.journey.party[0].stats[3] = 200;
    for _ in 0..8 {
        if g.journey.battle.is_none() {
            break;
        }
        select(&mut g, "Fight");
        select(&mut g, "Pulse");
        g.choose(0);
    }
    assert!(g.journey.beaten.contains(&(38, 3)));
    let data = g.save();
    assert!(g.load(&data));
    tap(&mut g, B::A);
    assert!(g.journey.battle.is_none());
}
#[test]
fn companion_uses_previous_tile_without_blocking_and_camera_does_not_change_state() {
    let mut g = fixture::demo(3);
    travel(&mut g, B::LEFT);
    let buddy = g.companion().unwrap();
    assert_eq!((buddy.x, buddy.y), (3, 6));
    tap(&mut g, B::A | B::RIGHT);
    assert!(g.ui.log[0].contains("curious"));
    g.choose(0);
    g.journey.bond = 206;
    tap(&mut g, B::A);
    assert!(g.ui.log[0].contains("joy"));
    g.choose(0);
    travel(&mut g, B::RIGHT);
    assert_eq!(g.ow.player.x, 3);
    let state = g.save();
    let old = g.frame.pixels.clone();
    g.options.camera.voxel = true;
    g.options.camera.tilt = 50;
    g.render();
    assert_ne!(g.frame.pixels, old);
    assert_eq!(state, g.save());
    g.options.companion = false;
    assert!(g.companion().is_none());
}

#[test]
fn old_partner_save_migrates_without_losing_location_or_inventory() {
    for (id, dex) in [(1, 1), (2, 1), (3, 25)] {
        let mut g = fixture::demo(id);
        let old = [b'R', b'T', b'L', b'D', 2, id, 38, 4, 0, 6, 0, 1, 0, dex];
        assert!(g.load(&old));
        assert_eq!((g.map_id(), g.ow.player.x, g.ow.player.y), (38, 4, 6));
        assert_eq!(g.journey.party.len(), 1);
        assert_eq!(g.journey.party[0].level, 5);
        g.show_title(true);
        assert!(!g.playing());
        tap(&mut g, B::A);
        assert!(g.playing());
        let checkpoint = g.save();
        tap(&mut g, B::START);
        tap(&mut g, B::DOWN);
        tap(&mut g, B::A);
        assert_eq!(snapshot(&g)["title"], "Bag");
        assert_eq!(checkpoint, g.save());
        tap(&mut g, B::B);
        tap(&mut g, B::B);
        tap(&mut g, B::SELECT);
        assert_eq!(g.request(), 4);
        assert_eq!(g.request(), 0);
        g.io_result(4, false);
        assert!(snapshot(&g)["log"][0].as_str().unwrap().contains("Could not"));
        assert!(g.load(&checkpoint));
        assert_eq!(g.save(), checkpoint);
    }
}
#[test]
fn bag_and_healing_change_only_the_chosen_party_member() {
    let mut g = fixture::demo(1);
    let c = catalog::Book {
        rom: &g.rom,
        id: g.id,
    };
    let mut second = crate::battle::Member::new(&c, 2, 9);
    second.hp = 1;
    second.status = 8;
    g.journey.register(&c, second);
    g.journey.bag.push((20, 1));
    tap(&mut g, B::START);
    select(&mut g, "Bag");
    select(&mut g, "Tonic");
    select(&mut g, "EMBER");
    assert_eq!(g.journey.bag.last(), Some(&(20, 1)));
    g.choose(0);
    select(&mut g, "MOSS");
    assert_eq!(g.journey.party[1].hp, 21);
    assert_eq!(g.journey.bag.len(), 2);
    g.choose(0);
    g.back();
    g.back();
    g.ui.goto(ui::Page::Heal);
    select(&mut g, "Restore party");
    for m in &g.journey.party {
        assert_eq!(m.hp, m.stats[0]);
        assert_eq!(m.status, 0);
    }
}

#[test]
fn select_quick_save_cannot_write_the_manual_slot() {
    let mut g = fixture::demo(1);
    tap(&mut g, B::SELECT);
    assert_eq!(g.request(), 4);
    g.io_result(4, true);
    tap(&mut g, B::A);
    tap(&mut g, B::START);
    select(&mut g, "Load quick save");
    select(&mut g, "Confirm");
    assert_eq!(g.request(), 5);
    g.back();
    select(&mut g, "Load save");
    select(&mut g, "Confirm");
    assert_eq!(g.request(), 2);
    g.back();
    select(&mut g, "Save");
    select(&mut g, "Confirm");
    assert_eq!(g.request(), 1);
}

#[test]
fn experience_growth_uses_cartridge_curve_and_member_summary() {
    use crate::battle::Catalog;
    for id in 1..=3 {
        let mut g = fixture::demo(id);
        let c = g.book();
        let m = &g.journey.party[0];
        assert_eq!(m.xp, 254);
        assert_eq!(c.min_experience(1, 7), 396);
        assert_eq!(c.min_experience(1, 0), 0);
        tap(&mut g, B::START);
        select(&mut g, "Party");
        select(&mut g, "EMBER");
        assert!(snapshot(&g)["body"].as_str().unwrap().contains("142 to next"));
    }
}

fn win_practice_duel(g: &mut Game) {
    for dir in [B::DOWN, B::RIGHT, B::RIGHT, B::DOWN, B::DOWN] {
        travel(g, dir);
    }
    assert_eq!((g.ow.player.x, g.ow.player.y), (5, 8));
    tap(g, B::A);
    assert_eq!(snapshot(g)["title"], "Trainer battle");
    for _ in 0..10 {
        select(g, "Fight");
        select(g, "Pulse");
        let last = g.journey.battle.is_none();
        if last {
            assert!(g.ui.log.iter().any(|l| l.contains("Victory")), "{:?}", g.ui.log);
        }
        g.choose(0);
        if last {
            return;
        }
    }
    panic!("practice battle did not finish");
}

#[test]
fn learn_after_trainer_victory_relaunch_confirm_and_decline() {
    for id in 1..=3 {
        let mut g = fixture::demo(id);
        g.journey.party[0].boosts = [2, 1, 3, 1];
        win_practice_duel(&mut g);
        let m = &g.journey.party[0];
        assert_eq!(m.level, 7);
        assert_eq!(m.species, 3);
        assert_eq!(m.moves, [1, 2, 3, 4], "never silently forget a move");
        let spent = m.pp[0];
        assert!(spent < 30);
        assert_eq!(snapshot(&g)["title"], "Learn a move");
        let saved = g.save();
        let mut resumed = fixture::demo(id);
        assert!(resumed.load(&saved));
        resumed.show_title(true);
        select(&mut resumed, "Continue");
        assert_eq!(snapshot(&resumed)["title"], "Learn a move");
        assert!(snapshot(&resumed)["body"].as_str().unwrap().contains("Ripple"));
        select(&mut resumed, "Glide");
        assert_eq!(snapshot(&resumed)["title"], "Replace move?");
        resumed.back();
        assert_eq!(resumed.save(), saved);
        select(&mut resumed, "Glide");
        select(&mut resumed, "Replace Glide");
        let m = &resumed.journey.party[0];
        assert_eq!(m.moves, [1, 2, 5, 4]);
        assert_eq!(m.pp, [spent, 12, 15, 20]);
        assert_eq!(m.boosts, [2, 1, 0, 1]);
        assert!(resumed.ui.log[0].contains("Ripple"));
        resumed.choose(0);
        assert_eq!(resumed.ui.page, ui::Page::Field);
        let accepted = resumed.save();
        assert!(resumed.load(&accepted));
        assert_eq!(resumed.ui.page, ui::Page::Field);
        tap(&mut resumed, B::START);
        select(&mut resumed, "Party");
        select(&mut resumed, "RILL");
        assert!(snapshot(&resumed)["body"]
            .as_str()
            .unwrap()
            .contains("Ripple    15 PP"));
        tap(&mut g, B::B);
        assert_eq!(snapshot(&g)["title"], "Skip this move?");
        select(&mut g, "Go back");
        assert_eq!(g.save(), saved);
        select(&mut g, "Keep current moves");
        select(&mut g, "Skip Ripple");
        g.choose(0);
        assert_eq!(g.ui.page, ui::Page::Field);
        assert_eq!(g.journey.party[0].moves, [1, 2, 3, 4]);
        assert_eq!(g.journey.party[0].boosts, [2, 1, 3, 1]);
        assert!(g.journey.beaten.contains(&(g.map_id(), 3)));
    }
}

#[test]
fn imported_training_follows_switched_party_and_round_trips_through_pc() {
    use crate::battle::{Action, Member};
    for id in 1..=3 {
        let mut g = fixture::demo(id);
        let original = transfer::battery(id);
        assert!(g.import_battery(&original));
        let mut foe = Member::new(&g.book(), 2, 3);
        foe.hp = 1;
        // Both fighters are of the same species, with distinct original stats and names.
        let mut leads = g.journey.party.clone();
        for m in &mut leads {
            m.hp = m.stats[0];
        }
        g.journey.party = leads;
        g.engage(vec![foe], Some((38, 3)));
        select(&mut g, "Switch");
        select(&mut g, "PINE");
        let during = g.save();
        assert!(g.export_battery().is_none());
        let mut resumed = fixture::demo(id);
        assert!(resumed.load(&during));
        resumed.turn(Action::Move(0));
        assert!(resumed.journey.battle.is_none());
        assert_eq!(resumed.journey.party[0].nickname, "PINE");
        assert_eq!(resumed.journey.party[1].nickname, "BIRCH");
        let team = resumed.journey.party.clone();
        assert_eq!(team[0].xp, team[1].xp);
        for (i, m) in team.iter().enumerate() {
            let training = m.training.as_ref().unwrap();
            assert_eq!(training.genes, [0x3300, 0x3200][i]);
            assert_eq!(training.effort, [32, 37, 24, 35, 43]);
        }
        resumed.choose(0);
        tap(&mut resumed, B::START);
        select(&mut resumed, "PC");
        select(&mut resumed, "Deposit member");
        select(&mut resumed, "BIRCH");
        let copy = resumed.export_battery().unwrap();
        assert_eq!(original, transfer::battery(id));
        assert!(g.import_battery(&copy));
        assert_eq!(g.journey.party.len(), 1);
        assert_eq!(g.journey.party[0].training, team[0].training);
        assert_eq!(g.journey.party[0].xp, team[0].xp);
        let stored = g.journey.boxed.iter().find(|m| m.nickname == "BIRCH").unwrap();
        assert_eq!(stored.training, team[1].training);
        assert_eq!(stored.xp, team[1].xp);
        assert_eq!(g.export_battery().unwrap(), copy);
    }
}

#[test]
fn multi_offer_battle_checkpoint_rejects_invalid_queues_and_resumes_next_foe() {
    use crate::battle::Member;
    for id in 1..=3 {
        let mut g = fixture::demo(id);
        let mut foe = Member::new(&g.book(), 2, 5);
        foe.hp = 1;
        g.engage(vec![foe.clone(), foe], Some((38, 3)));
        select(&mut g, "Fight");
        select(&mut g, "Pulse");
        assert_eq!(g.journey.party[0].pending_moves, [5]);
        let good = g.save();
        let mut h = fixture::demo(id);
        for broken in [vec![0], vec![1], vec![5, 5], vec![14], vec![255]] {
            g.journey.party[0].pending_moves = broken;
            let before = h.save();
            assert!(!h.load(&g.save()));
            assert_eq!(h.save(), before);
        }
        assert!(h.load(&good));
        assert_eq!(h.ui.page, ui::Page::Learn);
        let next = h.journey.battle.clone().unwrap();
        assert_eq!(next.foes.len(), 1);
        tap(&mut h, B::DOWN);
        tap(&mut h, B::A);
        tap(&mut h, B::A);
        tap(&mut h, B::A);
        assert_eq!(h.ui.page, ui::Page::Battle);
        assert_eq!(h.journey.battle.as_ref(), Some(&next));
        select(&mut h, "Fight");
        select(&mut h, "Ripple");
        assert!(h.journey.battle.is_none());
        assert_eq!(h.journey.party[0].pp[1], 14);
    }
}

#[test]
fn healthy_partner_stays_in_view_across_map_seams_doors_and_resumes() {
    let mut g = synthetic(GameId::Yellow);
    let mut buddy = fixture::demo(3).journey.party.remove(0);
    buddy.species = 16;
    g.journey.party.push(buddy);
    assert_eq!(g.book().dex(16), 25);
    g.progress = Progress::Partner(25);
    g.options.encounter_rate = 0;
    at(&mut g, 0, 4, 1);
    travel(&mut g, B::UP);
    travel(&mut g, B::UP);
    assert_eq!(g.map_id(), 12);
    let pos = |g: &Game| g.companion().map(|n| (n.x, n.y));
    assert_eq!(pos(&g), Some((4, 10)), "one step into the visible connected area");
    let checkpoint = g.save();
    let mut resumed = synthetic(GameId::Yellow);
    assert!(resumed.load(&checkpoint));
    assert_eq!(pos(&resumed), pos(&g));
    travel(&mut resumed, B::LEFT);
    assert_eq!(pos(&resumed), Some((4, 9)));
    resumed.take_warp(37, 0);
    assert_eq!(resumed.map_id(), 37);
    let (x, y) = pos(&resumed).expect("partner visible on arrival");
    assert!(resumed.ow.map.inside(x, y));
    assert!(resumed.ow.map.passable(resumed.ow.map.step_tile(x, y)));
    assert!(!resumed.ow.npcs.iter().any(|n| (n.x, n.y) == (x, y)));
    let checkpoint = resumed.save();
    assert!(g.load(&checkpoint));
    assert_eq!(pos(&g), Some((x, y)));
    assert_eq!(checkpoint, g.save());
    g.journey.party[0].hp = 0;
    assert_eq!(pos(&g), None);
}

#[test]
fn sample_lantern_and_extended_palette_change_pixels_without_altering_progress() {
    for id in 1..=3 {
        let mut g = fixture::demo(id);
        travel(&mut g, B::LEFT);
        let snapshot = g.save();
        for voxel in [false, true] {
            g.options.camera.voxel = voxel;
            g.options.companion = true;
            g.options.color_plus = false;
            g.render();
            let standard = g.frame.pixels.clone();
            g.options.color_plus = true;
            g.render();
            let extra = g.frame.pixels.clone();
            assert_eq!(standard != extra, id == 3);
            g.options.companion = false;
            g.render();
            let changed = g
                .frame
                .pixels
                .iter()
                .zip(extra)
                .filter(|(a, b)| **a != *b)
                .count();
            if id == 3 {
                assert!(changed > 12, "missing test character: {changed} pixels");
            } else {
                assert_eq!(changed, 0);
            }
            assert_eq!(snapshot, g.save());
        }
    }
}

fn practice_match(id: u8, moves: [u8; 4]) -> Game {
    let mut g = fixture::demo(id);
    g.show_title(true);
    select(&mut g, "Continue");
    let mut target = crate::battle::Member::new(&g.book(), 2, 7);
    target.moves = [12, 0, 0, 0];
    target.heal(&g.book());
    let mut lead = g.journey.party.remove(0);
    lead.moves = moves;
    lead.stats[3] = 100;
    lead.heal(&g.book());
    g.journey.party.push(lead);
    g.engage(vec![target], None);
    g
}

#[test]
fn cartridge_effect_fields_apply_sleep_instead_of_an_instant_knockout() {
    for id in 1..=3 {
        let mut g = practice_match(id, [6, 7, 8, 9]);
        select(&mut g, "Fight");
        select(&mut g, "Hush");
        let b = g
            .journey
            .battle
            .as_ref()
            .expect("a sleep move must not end the encounter");
        assert_eq!(b.foes[0].hp, b.foes[0].stats[0]);
        assert!((1..=7).contains(&b.foes[0].status));
        assert_eq!(b.foes[0].pp[0], 10);
    }
}

#[test]
fn charging_move_can_be_quick_saved_and_released_once() {
    for id in 1..=3 {
        let mut g = practice_match(id, [1, 2, 3, 4]);
        let hp = g.journey.battle.as_ref().unwrap().foes[0].hp;
        select(&mut g, "Fight");
        select(&mut g, "Glide");
        assert_eq!(
            g.journey.battle.as_ref().unwrap().foes[0].hp,
            hp,
            "no damage on preparation"
        );
        assert_eq!(g.journey.party[0].pp[2], 9);
        g.choose(0);
        tap(&mut g, B::SELECT);
        assert_eq!(g.request(), 4);
        let saved = g.save();
        g.io_result(4, true);
        g.choose(0);
        let mut resumed = fixture::demo(id);
        assert!(resumed.load(&saved));
        for game in [&mut g, &mut resumed] {
            assert_eq!(snapshot(game)["rows"][0]["title"], "Release Glide");
            select(game, "Release Glide");
            assert_eq!(game.journey.party[0].pp[2], 9);
            assert!(game.journey.battle.as_ref().unwrap().foes[0].hp < hp);
            game.choose(0);
            assert_eq!(snapshot(game)["rows"][0]["title"], "Fight");
        }
        assert_eq!(g.save(), resumed.save());
    }
}

#[test]
fn two_turn_encounter_checkpoint_replay_capture_and_visit_a_care_desk() {
    for id in 1..=3 {
        let mut g = fixture::demo(id);
        g.show_title(true);
        select(&mut g, "Continue");
        g.options.encounter_rate = 200;
        for dir in [B::DOWN, B::RIGHT, B::RIGHT, B::RIGHT] {
            travel(&mut g, dir);
        }
        assert_eq!(snapshot(&g)["turn"], 0);
        select(&mut g, "Fight");
        select(&mut g, "Glide");
        g.choose(0);
        assert_eq!(snapshot(&g)["turn"], 1);
        assert!(snapshot(&g)["lead"]["conditions"][0]
            .as_str()
            .unwrap()
            .contains("Glide"));
        tap(&mut g, B::START);
        assert_eq!(snapshot(&g)["title"], "Battle saves");
        select(&mut g, "Quick save");
        assert_eq!(g.request(), 4);
        let save = g.save();
        g.io_result(4, true);
        g.choose(0);
        let mut result = None;
        for _ in 0..2 {
            select(&mut g, "Release Glide");
            assert_eq!(snapshot(&g)["turn"], 2);
            let outcome = (g.save(), g.ui.log.clone());
            if let Some(prev) = &result {
                assert_eq!(prev, &outcome);
            } else {
                result = Some(outcome);
            }
            g.choose(0);
            tap(&mut g, B::START);
            select(&mut g, "Rewind turn");
            select(&mut g, "Cancel");
            assert_eq!(g.ui.page, ui::Page::BattleSaves);
            select(&mut g, "Rewind turn");
            select(&mut g, "Confirm");
            assert_eq!(g.request(), 6);
            assert!(g.load(&save));
        }
        select(&mut g, "Release Glide");
        g.choose(0);
        select(&mut g, "Fight");
        select(&mut g, "Boost");
        g.choose(0);
        assert!(snapshot(&g)["lead"]["conditions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s == "Attack +1"));
        select(&mut g, "Bag");
        select(&mut g, "Supply");
        g.choose(0);
        assert_eq!(g.journey.party.len(), 2);
        assert!(g.journey.party[1].hp < g.journey.party[1].stats[0]);
        assert_eq!(g.journey.party[0].pp, [30, 11, 9, 20]);
        travel(&mut g, B::DOWN);
        for _ in 0..60 {
            g.step(B::empty());
        }
        assert!(g.map_name().ends_with("_POKECENTER"));
        tap(&mut g, B::A);
        assert_eq!(snapshot(&g)["title"], "Care center");
        assert_eq!(snapshot(&g)["care"][1]["title"], "MOSS");
        assert!(snapshot(&g)["care"][1]["health"].as_f64().unwrap() < 1.0);
        select(&mut g, "Restore party");
        assert!(g.ui.log[0].contains("fully restored"));
        let save = g.save();
        assert!(g.load(&save));
        assert_eq!(g.journey.party[0].pp, [30, 12, 10, 20]);
        assert!(g
            .journey
            .party
            .iter()
            .all(|m| m.hp == m.stats[0] && m.status == 0));
    }
}

#[test]
fn disabled_and_empty_move_slots_do_not_consume_a_turn() {
    let mut g = practice_match(1, [0, 1, 3, 4]);
    g.journey.party[0].pp[2] = 0;
    let side = &mut g.journey.battle.as_mut().unwrap().sides[0];
    side.disabled = 1;
    side.disable_turns = 2;
    let before = g.save();
    select(&mut g, "Fight");
    for (name, reason) in [("Pulse", "Disabled"), ("Glide", "Exhausted")] {
        assert!(snapshot(&g)["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["title"] == name && r["detail"].as_str().unwrap().contains(reason)));
        select(&mut g, name);
        assert!(!g.ui.log.is_empty());
        g.back();
        assert_eq!(g.ui.page, ui::Page::Skills);
        assert_eq!(g.save(), before);
    }
    select(&mut g, "Brace");
    assert_eq!(g.journey.party[0].pp[3], 19);
    g.choose(0);
    g.journey.party[0].pp = [0; 4];
    select(&mut g, "Fight");
    assert_eq!(snapshot(&g)["rows"].as_array().unwrap().len(), 1);
    select(&mut g, "Last resort");
    assert_eq!(g.journey.party[0].pp, [0; 4]);
    assert!(g.ui.log.iter().any(|line| line.contains("Recoil")));
}

#[test]
fn battle_options_never_leak_to_field_menus_or_consume_items() {
    let mut g = practice_match(1, [3, 4, 10, 12]);
    select(&mut g, "Fight");
    select(&mut g, "Glide");
    g.choose(0);
    let saved = g.save();
    g.use_item(1, 0);
    assert_eq!(g.save(), saved);
    g.choose(0);
    for (menu, kind) in [("Load quick save", 5), ("Rewind turn", 6)] {
        tap(&mut g, B::START);
        select(&mut g, menu);
        g.back();
        assert_eq!(g.ui.page, ui::Page::BattleSaves);
        select(&mut g, menu);
        select(&mut g, "Confirm");
        assert_eq!(g.request(), kind);
        g.io_result(kind, false);
        assert!(!g.ui.log.is_empty());
        g.choose(0);
        g.back();
        g.back();
        assert_eq!(g.ui.page, ui::Page::Battle);
        assert_eq!(g.save(), saved);
    }
    select(&mut g, "Release Glide");
    assert_eq!(g.journey.party[0].pp[0], 9);
}

#[test]
fn reject_corrupt_volatile_state_without_replacing_active_game_and_load_older_battle() {
    use crate::battle::{FollowUp, Loan};
    let mut g = practice_match(1, [3, 4, 10, 12]);
    let before = g.save();
    let mut bad = practice_match(1, [3, 4, 10, 12]);
    for field in 0..8 {
        let s = &mut bad.journey.battle.as_mut().unwrap().sides[0];
        *s = Default::default();
        match field {
            0 => s.follow_up = Some(FollowUp::Release { id: 3, hidden: false }),
            1 => {
                s.follow_up = Some(FollowUp::Store {
                    id: 1,
                    left: 0,
                    taken: 12,
                })
            }
            2 => s.follow_up = Some(FollowUp::Frenzy { id: 255, left: 2 }),
            3 => s.borrowed[0] = Some(Loan { id: 255, pp: 1 }),
            4 => s.stages[1] = 127,
            5 => s.toxic = 15,
            6 => s.decoy = u16::MAX,
            _ => {
                s.recharge = true;
                s.follow_up = Some(FollowUp::Release { id: 3, hidden: true });
            }
        }
        assert!(!g.load(&bad.save()));
        assert_eq!(g.save(), before);
    }
    let mut legacy: serde_json::Value = serde_json::from_slice(&before[14..before.len() - 4]).unwrap();
    let battle = legacy["battle"].as_object_mut().unwrap();
    battle.remove("turns");
    battle.remove("coins");
    for side in battle["sides"].as_array_mut().unwrap() {
        for key in ["borrowed", "kinds", "follow_up", "copied_stats", "toxic", "decoy"] {
            side.as_object_mut().unwrap().remove(key);
        }
    }
    let mut bytes = before[..14].to_vec();
    serde_json::to_writer(&mut bytes, &legacy).unwrap();
    bytes.extend(adler2::adler32_slice(&bytes).to_le_bytes());
    assert!(g.load(&bytes));
    assert_eq!(g.save(), before);
}

#[test]
fn runtime_effect_ids_do_not_share_the_wrong_status_or_stat_action() {
    for id in 1..=3 {
        for (move_id, name, expected) in [
            (6, "Hush", "Asleep"),
            (8, "Static", "Paralyzed"),
            (9, "Jam", "disabled"),
            (10, "Surge", "Attack +2"),
            (7, "Shell", "Decoy"),
            (13, "Bolt", "Recharging"),
        ] {
            let mut g = practice_match(id, [move_id, 0, 0, 0]);
            select(&mut g, "Fight");
            select(&mut g, name);
            let loaded = g.save();
            assert!(g.load(&loaded));
            let panel = snapshot(&g);
            let info = if matches!(move_id, 6 | 8 | 9) {
                &panel["foe"]
            } else {
                &panel["lead"]
            };
            assert!(
                info["conditions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v.as_str().unwrap().contains(expected)),
                "{name}: {panel}"
            );
        }
        let mut g = practice_match(id, [11, 0, 0, 0]);
        g.journey.party[0].hp = 2;
        select(&mut g, "Fight");
        select(&mut g, "Mend");
        assert_eq!(g.journey.party[0].hp, 14);
        assert_eq!(g.journey.party[0].status, 0);
    }
}

#[test]
fn gym_leader_defeat_awards_the_badge_and_lists_it_on_the_card() {
    for id in 1..=3 {
        let mut g = fixture::demo(id);
        assert!(g.debug_goto(54));
        assert_eq!(g.map_name(), "PEWTER_GYM");
        g.ow.player.x = 4;
        g.ow.player.y = 6;
        g.ow.player.facing = Dir::Up;
        tap(&mut g, B::A);
        assert!(g.journey.battle.is_some(), "{id}: no gym battle");
        assert_eq!(g.journey.badges, 0);
        g.journey.party[0].stats[1] = 200;
        g.journey.party[0].stats[3] = 200;
        for _ in 0..8 {
            if g.journey.battle.is_none() {
                break;
            }
            select(&mut g, "Fight");
            select(&mut g, "Pulse");
            if g.journey.battle.is_some() {
                g.choose(0);
            }
        }
        assert!(g.journey.battle.is_none());
        assert_eq!(g.journey.badges, 1);
        assert!(
            g.ui.log.iter().any(|l| l.contains("Boulder Badge earned")),
            "{:?}",
            g.ui.log
        );
        let state = g.save();
        let mut h = fixture::demo(id);
        assert!(h.load(&state));
        assert_eq!(h.journey.badges, 1);
        // Dismiss the log and finish the level-up choice.
        g.choose(0);
        assert_eq!(snapshot(&g)["title"], "Learn a move");
        select(&mut g, "Keep current moves");
        select(&mut g, "Skip Ripple");
        g.choose(0);
        assert_eq!(g.ui.page, ui::Page::Field);
        tap(&mut g, B::START);
        select(&mut g, "Trainer card");
        let card = snapshot(&g)["body"].as_str().unwrap().to_owned();
        assert!(
            card.contains("Badges    1 / 8") && card.contains("Boulder"),
            "{card}"
        );
    }
}

#[test]
fn cut_needs_the_cascade_badge_and_clears_the_tree_in_front() {
    for id in 1..=3 {
        let mut g = fixture::demo(id);
        let lead = &mut g.journey.party[0];
        lead.moves[1] = 15;
        lead.pp[1] = 30;
        // Face the tree block the meadow stores in its north-west corner.
        g.ow.player.x = 3;
        g.ow.player.y = 4;
        g.ow.player.facing = Dir::Up;
        assert_eq!(g.ow.map.block_at(1, 1), 0x3d);
        assert!(!g.ow.map.passable(g.ow.map.step_tile(3, 3)));
        // Without the Cascade Badge the move is offered but refused.
        tap(&mut g, B::START);
        select(&mut g, "Party");
        select(&mut g, "EMBER");
        select(&mut g, "Use Cut");
        assert!(
            g.ui.log.iter().any(|l| l.contains("Cascade Badge needed")),
            "{:?}",
            g.ui.log
        );
        assert_eq!(g.ow.map.block_at(1, 1), 0x3d);
        g.choose(0);
        // With the badge the tree in front disappears and the way opens.
        g.journey.badges |= 2;
        select(&mut g, "Use Cut");
        assert_eq!(g.ow.map.block_at(1, 1), 0x36);
        assert!(g.ow.map.passable(g.ow.map.step_tile(3, 3)));
        assert_eq!(g.ui.page, ui::Page::Field);
        assert!(g.ui.log.iter().any(|l| l.contains("Used Cut")), "{:?}", g.ui.log);
        // The tree returns when the area is loaded again.
        let state = g.save();
        let mut h = fixture::demo(id);
        assert!(h.load(&state));
        assert_eq!(h.ow.map.block_at(1, 1), 0x3d);
    }
}

#[test]
fn lab_rival_challenges_on_the_sixth_row_and_heals_after_the_battle() {
    for id in GAMES {
        for dex in if id == GameId::Yellow { vec![25] } else { vec![1, 4, 7] } {
            let mut g = synthetic(id);
            g.progress = Progress::Partner(dex);
            g.starter(dex);
            g.journey.party[0].moves[0] = 1;
            g.journey.party[0].pp[0] = 30;
            assert!(g.debug_goto(40));
            let key = g.lab_rival_key().expect("the lab rival");
            // Stepping down onto the sixth row starts the challenge.
            g.ow.player.x = 5;
            g.ow.player.y = 5;
            g.ow.player.facing = Dir::Down;
            travel(&mut g, B::DOWN);
            assert_eq!(g.ow.player.y, 6);
            see(&g, "Challenge");
            finish(&mut g);
            assert!(g.journey.battle.is_some(), "{id:?}: no rival battle");
            assert!(g.journey.battle.as_ref().unwrap().trainer);
            // One strong hit wins it; the rival then heals and leaves.
            g.journey.party[0].stats[1] = 200;
            g.journey.party[0].stats[3] = 200;
            g.journey.party[0].hp = 3;
            for _ in 0..20 {
                if g.journey.battle.is_none() {
                    break;
                }
                if !g.ui.log.is_empty() {
                    g.choose(0);
                }
                select(&mut g, "Fight");
                g.choose(0);
            }
            assert!(g.journey.battle.is_none());
            assert!(g.journey.beaten.contains(&key));
            assert!(g.ui.log.iter().any(|l| l.contains("Bye")), "{:?}", g.ui.log);
            assert_eq!(g.journey.party[0].hp, g.journey.party[0].stats[0]);
            assert!(g.ow.npcs.iter().all(|n| n.index != key.1));
            // Reloading the area does not bring the rival back.
            assert!(g.debug_goto(40));
            assert!(g.ow.npcs.iter().all(|n| n.index != key.1));
            let state = g.save();
            let mut h = synthetic(id);
            assert!(h.load(&state));
            assert!(h.ow.npcs.iter().all(|n| n.index != key.1));
        }
    }
}

#[test]
fn viridian_mart_parcel_and_oaks_pokedex_scene_follow_the_cartridge_texts() {
    for id in GAMES {
        for dex in if id == GameId::Yellow { vec![25] } else { vec![1, 4, 7] } {
            let mut g = synthetic(id);
            g.progress = Progress::Partner(dex);
            g.starter(dex);
            // The Viridian Mart clerk hands over the parcel once.
            at(&mut g, 42, 3, 5);
            tap(&mut g, B::A);
            see(&g, "MartHello");
            finish(&mut g);
            assert!(g.carrying_parcel(), "{id:?}: parcel not given");
            assert_eq!(g.journey.bag.iter().find(|&&(i, _)| i == 0x46).unwrap().1, 1);
            // Talking again before delivery only says hi to Oak.
            tap(&mut g, B::A);
            see(&g, "MartBye");
            finish(&mut g);
            assert_eq!(g.journey.bag.iter().find(|&&(i, _)| i == 0x46).unwrap().1, 1);
            // Oak takes the parcel and the Pokédex scene plays.
            at(&mut g, 40, 3, 3);
            tap(&mut g, B::A);
            see(&g, "Deliver");
            finish(&mut g);
            assert_ne!(g.journey.story & super::journey::STORY_POKEDEX, 0);
            assert!(!g.carrying_parcel());
            tap(&mut g, B::A);
            see(&g, "Around");
            finish(&mut g);
            // The parcel is not handed out again.
            at(&mut g, 42, 3, 5);
            tap(&mut g, B::A);
            assert!(!g.carrying_parcel());
        }
    }
}

#[test]
fn route22_rival_meets_you_on_the_way_north_and_leaves_when_beaten() {
    for id in GAMES {
        for dex in if id == GameId::Yellow { vec![25] } else { vec![1, 4, 7] } {
            let mut g = synthetic(id);
            g.progress = Progress::Partner(dex);
            g.starter(dex);
            // Before the Pokédex scene the rival is not waiting on Route 22.
            assert!(g.debug_goto(33));
            assert!(g.ow.npcs.iter().all(|n| n.index != 1));
            g.journey.story |= super::journey::STORY_R22_RIVAL;
            assert!(g.debug_goto(33));
            assert!(g.ow.npcs.iter().any(|n| n.index == 1), "{id:?}: rival missing");
            g.journey.party[0].moves[0] = 1;
            g.journey.party[0].pp[0] = 30;
            // Reaching the meeting row starts the battle.
            g.ow.player.x = 29;
            g.ow.player.y = 5;
            g.route22_rival();
            for _ in 0..3 {
                g.step(B::empty());
            }
            see(&g, "Before");
            finish(&mut g);
            assert!(g.journey.battle.is_some(), "{id:?}: no Route 22 battle");
            assert_eq!(g.journey.opponent, Some((33, 1)));
            g.journey.party[0].stats[1] = 200;
            g.journey.party[0].stats[3] = 200;
            for _ in 0..30 {
                if g.journey.battle.is_none() {
                    break;
                }
                if !g.ui.log.is_empty() {
                    g.choose(0);
                }
                select(&mut g, "Fight");
                g.choose(0);
            }
            assert!(g.journey.battle.is_none());
            assert!(g.journey.beaten.contains(&(33, 1)));
            assert!(g.ui.log.iter().any(|l| l.contains("After")), "{:?}", g.ui.log);
            assert!(g.ow.npcs.iter().all(|n| n.index != 1));
            assert!(g.debug_goto(33));
            assert!(g.ow.npcs.iter().all(|n| n.index != 1));
        }
    }
}

#[test]
fn oak_gives_five_poke_balls_after_the_route22_rival_battle() {
    for id in GAMES {
        let mut g = synthetic(id);
        let dex = if id == GameId::Yellow { 25 } else { 1 };
        g.progress = Progress::Partner(dex);
        g.starter(dex);
        g.journey.story |= super::journey::STORY_POKEDEX;
        // Before the Route 22 battle Oak only talks about the world of Pokémon.
        at(&mut g, 40, 3, 3);
        tap(&mut g, B::A);
        see(&g, "Around");
        finish(&mut g);
        g.journey.beaten.insert((33, 1));
        tap(&mut g, B::A);
        see(&g, "Balls");
        finish(&mut g);
        assert_eq!(g.journey.bag, [(4, 5)], "{id:?}: {:?}", g.journey.bag);
        assert_ne!(g.journey.story & super::journey::STORY_OAK_BALLS, 0);
        // Holding Poké Balls (or already given some) ends the gift.
        tap(&mut g, B::A);
        see(&g, "SeeMe");
        finish(&mut g);
        g.journey.bag.clear();
        tap(&mut g, B::A);
        see(&g, "SeeMe");
        finish(&mut g);
        // Two kinds recorded in the Pokédex switch Oak to his rating talk.
        g.journey.owned.insert(1);
        g.journey.owned.insert(4);
        tap(&mut g, B::A);
        see(&g, "Pokedex");
        finish(&mut g);
    }
}

#[test]
fn viridian_old_man_opens_the_route2_path_after_the_pokedex() {
    for id in GAMES {
        let dex = if id == GameId::Yellow { 25 } else { 1 };
        let mut g = synthetic(id);
        g.progress = Progress::Partner(dex);
        g.starter(dex);
        assert!(g.debug_goto(1));
        // Before the Pokédex the gap at (19,9) is blocked and pushes you back.
        g.ow.player.x = 19;
        g.ow.player.y = 9;
        g.viridian_block();
        for _ in 0..3 {
            g.step(B::empty());
        }
        see(&g, "Sleepy");
        finish(&mut g);
        assert_eq!((g.ow.player.x, g.ow.player.y), (19, 10));
        // After the Pokédex the sleeping old man is gone and the path is open.
        g.journey.story |= super::journey::STORY_POKEDEX;
        assert!(g.debug_goto(1));
        assert!(g.ow.npcs.iter().all(|n| n.index != 5));
        g.ow.player.x = 19;
        g.ow.player.y = 9;
        g.viridian_block();
        assert!(g.textbox.is_none());
        if id == GameId::Yellow {
            assert!(g.ow.npcs.iter().any(|n| n.index == 8));
            assert!(g.ow.npcs.iter().all(|n| n.index != 7));
        } else {
            assert!(g.ow.npcs.iter().any(|n| n.index == 7));
        }
        // Talking to the old man starts his demonstration battle.
        let old_man = g.ow.npcs.iter().find(|n| n.index == if id == GameId::Yellow { 8 } else { 7 }).unwrap().clone();
        g.ow.player.x = old_man.x;
        g.ow.player.y = old_man.y + 1;
        g.ow.player.facing = Dir::Up;
        tap(&mut g, B::A);
        see(&g, "Coffee");
        if id != GameId::Yellow {
            // The prompt page answers A: yes, B: no; A leads to the lesson.
            tap(&mut g, B::A);
            see(&g, "Show how");
            tap(&mut g, B::A);
            see(&g, "CatchHow");
        }
        finish(&mut g);
        assert!(g.journey.battle.is_some(), "{id:?}: no demonstration battle");
        assert!(!g.journey.battle.as_ref().unwrap().trainer);
        // Win it with one strong hit; the old man then adds his closing line.
        g.journey.party[0].moves[0] = 1;
        g.journey.party[0].pp[0] = 30;
        for _ in 0..20 {
            if g.journey.battle.is_none() {
                break;
            }
            g.journey.party[0].stats[0] = 200;
            g.journey.party[0].stats[1] = 500;
            g.journey.party[0].stats[3] = 500;
            g.journey.party[0].hp = 200;
            if !g.ui.log.is_empty() {
                g.choose(0);
            }
            select(&mut g, "Fight");
            g.choose(0);
        }
        assert!(g.journey.battle.is_none());
        if id == GameId::Yellow {
            assert!(g.ui.log.iter().any(|l| l.contains("Losing")), "{:?}", g.ui.log);
            assert_ne!(g.journey.story & super::journey::STORY_OLD_MAN, 0);
            // The old man now walks by the path instead of sitting in the gap.
            assert!(g.ow.npcs.iter().all(|n| n.index != 8));
            assert!(g.ow.npcs.iter().any(|n| n.index == 7));
        } else {
            assert!(g.ui.log.iter().any(|l| l.contains("Weaken")), "{:?}", g.ui.log);
        }
        // Saying no to the lesson gives the old man's other line.
        g.ui.log.clear();
        let old_man = g.ow.npcs.iter().find(|n| n.index == 7 || n.index == 8).unwrap().clone();
        g.ow.player.x = old_man.x;
        g.ow.player.y = old_man.y + 1;
        g.ow.player.facing = Dir::Up;
        tap(&mut g, B::A);
        see(&g, if id == GameId::Yellow { "WantAgain" } else { "Coffee" });
        tap(&mut g, B::A);
        see(&g, "Show how");
        tap(&mut g, B::B);
        see(&g, if id == GameId::Yellow { "NotGood" } else { "TimeMoney" });
        finish(&mut g);
        assert!(g.journey.battle.is_none());
    }
}

#[test]
fn trainers_see_the_player_along_the_line_they_face() {
    for id in GAMES {
        let dex = if id == GameId::Yellow { 25 } else { 1 };
        let mut g = synthetic(id);
        g.progress = Progress::Partner(dex);
        g.starter(dex);
        g.journey.party[0].moves[0] = 1;
        g.journey.party[0].pp[0] = 30;
        assert!(g.debug_goto(14));
        let npc = g.ow.npcs.iter().find(|n| n.index == 1).expect("trainer missing").clone();
        assert_eq!((npc.x, npc.y, npc.facing), (6, 4, Dir::Right));
        assert!(matches!(npc.kind, data::ObjectKind::Trainer { class: 201, .. }));
        // Behind the trainer, off the row, or past the three-tile range: nothing.
        for (x, y) in [(5, 4), (8, 5), (10, 4)] {
            g.ow.player.x = x;
            g.ow.player.y = y;
            g.sighted();
            assert!(g.journey.battle.is_none(), "{id:?}: saw the player at ({x},{y})");
        }
        // Two tiles in front: the battle starts.
        g.ow.player.x = 8;
        g.ow.player.y = 4;
        g.sighted();
        assert!(g.journey.battle.is_some(), "{id:?}: no sight battle");
        assert_eq!(g.journey.opponent, Some((14, 1)));
        for _ in 0..30 {
            if g.journey.battle.is_none() {
                break;
            }
            g.journey.party[0].stats[0] = 200;
            g.journey.party[0].stats[1] = 500;
            g.journey.party[0].stats[3] = 500;
            g.journey.party[0].hp = 200;
            if !g.ui.log.is_empty() {
                g.choose(0);
            }
            select(&mut g, "Fight");
            g.choose(0);
        }
        assert!(g.journey.battle.is_none());
        assert!(g.journey.beaten.contains(&(14, 1)));
        // Once beaten the same trainer no longer reacts.
        g.ow.player.x = 8;
        g.ow.player.y = 4;
        g.sighted();
        assert!(g.journey.battle.is_none());
    }
}

#[test]
fn route23_gates_ask_for_each_badge_once_and_push_back_without_it() {
    for id in GAMES {
        let dex = if id == GameId::Yellow { 25 } else { 1 };
        let mut g = synthetic(id);
        g.progress = Progress::Partner(dex);
        g.starter(dex);
        assert_eq!(g.badge_text(7), text::encode("SEVENTHBADGE"));
        assert!(g.debug_goto(34));
        g.ow.player.x = 4;
        g.ow.player.y = 5;
        g.route23_gate();
        for _ in 0..3 {
            g.step(B::empty());
        }
        see(&g, "Deny");
        finish(&mut g);
        assert_eq!(g.ow.player.y, 6);
        // With the badge the guard lets you through once.
        g.journey.badges = 1 << 7;
        g.ow.player.y = 5;
        g.route23_gate();
        for _ in 0..3 {
            g.step(B::empty());
        }
        see(&g, "BadgeOk");
        finish(&mut g);
        assert_ne!(g.journey.story & (1 << 14), 0);
        assert_eq!(g.ow.player.y, 5);
        // Crossing the same row again is silent.
        g.route23_gate();
        assert!(g.textbox.is_none());
    }
}

#[test]
fn champion_battle_starts_in_the_champions_room_and_ends_the_run() {
    for id in GAMES {
        let dex = if id == GameId::Yellow { 25 } else { 1 };
        let mut g = synthetic(id);
        g.progress = Progress::Partner(dex);
        g.starter(dex);
        g.journey.badges = 0xff;
        g.journey.party[0].moves[0] = 1;
        g.journey.party[0].pp[0] = 30;
        assert!(g.debug_goto(120));
        g.champion();
        for _ in 0..3 {
            g.step(B::empty());
        }
        see(&g, "ChampIntro");
        finish(&mut g);
        assert!(g.journey.battle.is_some(), "{id:?}: no champion battle");
        assert_eq!(g.journey.opponent, Some((120, 1)));
        for _ in 0..30 {
            if g.journey.battle.is_none() {
                break;
            }
            g.journey.party[0].stats[0] = 200;
            g.journey.party[0].stats[1] = 500;
            g.journey.party[0].stats[3] = 500;
            g.journey.party[0].hp = 200;
            if !g.ui.log.is_empty() {
                g.choose(0);
            }
            select(&mut g, "Fight");
            g.choose(0);
        }
        assert!(g.journey.battle.is_none());
        assert!(g.journey.beaten.contains(&(120, 1)));
        assert_ne!(g.journey.story & super::journey::STORY_CHAMPION, 0);
        assert!(g.ui.log.iter().any(|l| l.contains("ChampAfter")), "{:?}", g.ui.log);
        g.champion();
        assert!(g.textbox.is_none());
    }
}
