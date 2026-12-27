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
        (1, 6, vec![intro.question]),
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
