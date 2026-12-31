//! A tiny original test field. Only compiled for simulator checks or tests.
//! No files, game assets, script downloads or changes to the import whitelist.
use super::*;
use crate::{battle::Member, rom::FarPtr as P};

pub fn demo(id: u8) -> Game {
    let (game, l) = match id {
        3 => (GameId::Yellow, &layout::YELLOW),
        2 => (GameId::Blue, &layout::BLUE),
        _ => (GameId::Red, &layout::RED),
    };
    let yellow = game == GameId::Yellow;
    let mut data = vec![0u8; 0x100000];
    let mut put = |p, bytes: &[u8]| {
        let i = Rom::file_offset(p);
        data[i..i + bytes.len()].copy_from_slice(bytes);
    };
    let m = u16::from(l.reds_house_2f);
    // One step south of the test meadow, an original rest stop. Travel
    // through a real map warp and interact with the desk, not a menu shortcut.
    let clinic = l
        .map_names
        .iter()
        .position(|name| *name == "VIRIDIAN_POKECENTER")
        .unwrap() as u16;
    put(l.map_header_banks.offset(clinic), &[23]);
    put(l.map_header_pointers.offset(clinic * 2), &[0, 0x46]);
    put(P::new(23, 0x4600), &[0, 5, 5, 0, 0x47, 0, 0x49, 0, 0, 0, 0, 0x48]);
    put(
        P::new(23, 0x4700),
        &[
            1, 1, 1, 1, 1, 1, 0, 0, 0, 1, 1, 0, 0, 0, 1, 1, 0, 3, 0, 1, 1, 1, 1, 1, 1,
        ],
    );
    put(
        P::new(23, 0x4800),
        &[1, 1, 6, 4, 0, m as u8, 0, 1, 3, 11, 8, 255, 209, 1],
    );
    put(P::new(23, 0x4900), &[0, 0x4a]);
    put(P::new(23, 0x4a00), &[0xff]);
    // A league room of our own, on the map named for Pewter Gym. One invented
    // leader (trainer class 234) waits inside with a single level 6 member.
    let gym = l.map_names.iter().position(|name| *name == "PEWTER_GYM").unwrap() as u16;
    put(l.map_header_banks.offset(gym), &[23]);
    put(l.map_header_pointers.offset(gym * 2), &[0, 0x4b]);
    put(P::new(23, 0x4b00), &[0, 5, 5, 0, 0x4c, 0, 0x4e, 0, 0, 0, 0, 0x4d]);
    put(
        P::new(23, 0x4c00),
        &[
            1, 1, 1, 1, 1, 1, 0, 0, 0, 1, 1, 0, 0, 0, 1, 1, 0, 3, 0, 1, 1, 1, 1, 1, 1,
        ],
    );
    put(
        P::new(23, 0x4d00),
        &[1, 1, 6, 4, 0, m as u8, 0, 1, 4, 9, 8, 255, 0, 0x41, 234, 1],
    );
    put(P::new(23, 0x4e00), &[0, 0x4f]);
    put(P::new(23, 0x4f00), &[0xff]);
    put(
        P::new(14, if yellow { 0x5dd1 } else { 0x5d3b }).offset(2 * (234 - 201)),
        &[0, 0x6e],
    );
    put(P::new(14, 0x6e00), &[255, 6, 2, 0]);
    // Cut-table entries for the invented tileset: a tree block becomes plain floor.
    put(l.cut_tree_block_swaps, &[0x3d, 0x36, 0xff]);
    put(P::new(27, 0x5000 + 0x3d * 16), &[9; 16]);
    put(P::new(27, 0x5000 + 0x36 * 16), &[8; 16]);
    put(l.warp_tile_id_pointers, &[0, 0x79]);
    put(P::new(3, 0x7900), &[10, 255]);
    put(l.map_header_banks.offset(m), &[23]);
    put(l.map_header_pointers.offset(m * 2), &[0, 0x41]);
    put(P::new(23, 0x4100), &[0, 8, 8, 0, 0x42, 0, 0x45, 0, 0, 0, 0, 0x43]);
    let mut field = [0; 64];
    for x in 0..8 {
        for y in 0..8 {
            field[y * 8 + x] = match (x, y) {
                (0, _) | (_, 0) | (7, _) | (_, 7) => 1,
                (3, 4) => 3,
                (3, _) => 2,
                (4, 2) | (4, 3) | (2, 5) => 1,
                (1, 1) => 0x3d, // a cuttable tree in the meadow's north-west
                _ => 0,
            };
        }
    }
    put(P::new(23, 0x4200), &field);
    // Items, mart counter and a trainer. Independent of all game maps.
    let mut objects = vec![1, 1, 8, 6, 0, clinic as u8, 0, 3];
    objects.extend([2, 9, 7, 255, 208, 129, 20]);
    objects.extend([3, 10, 9, 255, 210, 2]);
    objects.extend([4, 13, 9, 255, 209, 67, 201, 1]);
    put(P::new(23, 0x4300), &objects);
    put(P::new(23, 0x4500), &[0, 0, 0, 0x24, 0, 0]);
    put(P::new(0, 0x2400), &[0xfe, 2, 4, 20, 255]);
    put(l.tilesets, &[27, 0, 0x50, 0, 0x60, 0, 0x39, 255, 255, 255, 8, 0]);
    put(P::new(0, 0x3900), &[7, 8, 10, 255]);
    put(
        P::new(27, 0x5030),
        &[10, 10, 7, 7, 10, 10, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7],
    );
    for (i, id) in [7, 9, 8].into_iter().enumerate() {
        put(P::new(27, 0x5000 + i as u16 * 16), &[id; 16]);
    }
    for (i, rows) in [
        (7, [0, 0, 4, 0, 0, 0, 0, 32]),
        (8, [0, 66, 36, 0, 0, 8, 4, 0]),
        (9, [255, 129, 129, 129, 129, 129, 129, 255]),
        (10, [255, 129, 153, 189, 189, 153, 129, 255]),
    ] {
        let bytes: Vec<u8> = rows
            .into_iter()
            .flat_map(|v| [v, if i == 9 { 255 } else { 0 }])
            .collect();
        put(P::new(27, 0x6000 + i * 16), &bytes);
    }
    for i in 0..4u16 {
        put(
            l.sprite_sheet_pointer_table.offset(i * 4),
            &[0, 0x40 + i as u8, 0x40, 30],
        );
        for q in 0..4 {
            let mut bytes = vec![];
            for y in 0..8i32 {
                let mut a = 0;
                let mut b = 0;
                for x in 0..8i32 {
                    let dx = (x + 8 * (q % 2)) * 2 - 15;
                    let dy = (y + 8 * (q / 2)) * 2 - 15;
                    let radius = dx * dx + dy * dy;
                    let ink = if radius > 175 {
                        0
                    } else if radius > 105 || (dy == -3 && dx.abs() == 5) {
                        3
                    } else {
                        if i > 0 {
                            2
                        } else {
                            1
                        }
                    };
                    a = (a << 1) | (ink & 1);
                    b = (b << 1) | (ink >> 1);
                }
                bytes.extend([a, b]);
            }
            put(P::new(30, 0x4000 + i * 256 + q as u16 * 16), &bytes);
        }
    }
    for i in 0..40 {
        put(
            l.super_palettes.offset(i * 8),
            &[0xdb, 0x6f, 0x36, 0x4f, 0xb0, 0x39, 0x87, 0x24],
        );
    }
    if yellow {
        // A little diamond-shaped lantern with a floating wick. These test
        // frames and the second palette are entirely original to this room.
        for frame in 0..6 {
            let mut bytes = vec![];
            for q in 0..4 {
                for row in 0..8 {
                    let (mut lo, mut hi) = (0u8, 0u8);
                    for col in 0..8 {
                        let x = ((q % 2 * 8 + col) * 2i32 - 15).abs();
                        let y = (q / 2 * 8 + row) * 2i32 - 17 + if frame < 3 { 0 } else { 2 };
                        let ink = match (x, y, x + y.abs()) {
                            (1, -15, _) => 3,
                            (_, _, 12) => 3,
                            (1, _, 0..=10) => 1,
                            (_, _, 0..=10) => 2,
                            _ => 0,
                        };
                        lo = (lo << 1) | (ink & 1);
                        hi = (hi << 1) | (ink >> 1);
                    }
                    bytes.extend([lo, hi]);
                }
            }
            put(P::new(0x3f, 0x67ef + frame * 64), &bytes);
        }
        let palette = data::overworld_palette_id(l, m as u8, 0, l.pallet_town);
        put(
            P::new(0x1c, 0x6af9 + 8 * u16::from(palette)),
            &[0xff, 0x77, 0x5f, 0x2f, 0x2b, 0x3a, 0x83, 0x20],
        );
    }
    put(l.ledge_tiles, &[255]);
    put(l.door_tile_id_pointers, &[255]);
    put(l.tile_pair_collisions_land, &[255]);
    let intro = if yellow { &messages::Y } else { &messages::RB };
    for (i, name) in ["EMBER", "MOSS", "RILL"].into_iter().enumerate() {
        let mut b = text::encode(name);
        b.push(0x50);
        put(intro.names.offset(i as u16 * 10), &b);
        let dex = if yellow && i == 0 { 25 } else { i as u8 + 1 };
        put(intro.dex_order.offset(i as u16), &[dex]);
        put(
            P::new(14, 0x43de + (dex as u16 - 1) * 28),
            &[dex, 65, 74, 48, 70, 86, 3, 3, 170, 120, 0, 0, 0, 0, 0, 1, 2],
        );
    }
    // Example growth curve for this invented roster, not game data.
    put(
        P::new(0x16, if yellow { 0x4e73 } else { 0x501d }),
        &[0x54, 0x82, 10, 4],
    );
    put(P::new(14, 0x4000), &[1, 0, 48, 3, 255, 30, 2, 10, 0, 3, 255, 12]);
    // This practice duel takes Ember from level 6 to 7. The learner already
    // has four moves, so the player must choose whether to keep Ripple.
    put(
        P::new(14, 0x400c),
        &[
            3, 0x2b, 20, 3, 255, 10, 4, 11, 0, 3, 255, 20, 5, 0, 66, 3, 255, 15,
        ],
    );
    // More invented moves for checking effect interpretation in real turns.
    put(
        P::new(14, 0x401e),
        &[
            6, 0x20, 0, 0, 255, 10, 7, 0x4f, 0, 0, 255, 10, 8, 0x43, 0, 0, 255, 10, 9, 0x56, 0, 0, 255, 10,
            10, 0x32, 0, 0, 255, 10, 11, 0x38, 0, 0, 255, 10, 12, 0x55, 0, 0, 255, 10, 13, 0x50, 10, 3, 255,
            10,
        ],
    );
    put(P::new(14, if yellow { 0x71e5 } else { 0x705c }), &[0, 0x7a]);
    put(P::new(14, 0x7a00), &[1, 7, 3, 0, 4, 3, 6, 4, 7, 5, 0]);
    let mut names = Vec::new();
    for label in [
        "Pulse", "Boost", "Glide", "Brace", "Ripple", "Hush", "Shell", "Static", "Jam", "Surge", "Mend",
        "Drift", "Bolt",
    ] {
        names.extend(text::encode(label));
        names.push(0x50);
    }
    put(P::new(if yellow { 47 } else { 44 }, 0x4000), &names);
    let mut items = vec![];
    for i in 1..=20 {
        items.extend(text::encode(match i {
            4 => "Capsule",
            20 => "Tonic",
            _ => "Supply",
        }));
        items.push(0x50);
    }
    put(P::new(1, if yellow { 0x45b7 } else { 0x472b }), &items);
    for id in [4, 20] {
        put(
            P::new(1, if yellow { 0x4494 } else { 0x4608 }).offset((id - 1) * 3),
            &[0, 2, 0],
        );
    }
    put(
        P::new(3, if yellow { 0x4b95 } else { 0x4eeb }).offset(2 * m),
        &[0, 0x78],
    );
    put(
        P::new(3, 0x7800),
        &[255, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2],
    );
    put(P::new(14, if yellow { 0x5dd1 } else { 0x5d3b }), &[0, 0x6d]);
    put(P::new(14, 0x6d00), &[255, 3, 2, 4, 3, 0]);
    // Only the first introduction page contains sample text. Terminate the
    // others explicitly instead of decoding the unused area as commands.
    let pages = if yellow {
        [0x4814, 0x4848, 0x48ae, 0x48c9, 0x492c]
    } else {
        [0x647f, 0x64b3, 0x6519, 0x6534, 0x6597]
    };
    for addr in pages {
        put(P::new(if yellow { 0x28 } else { 0x22 }, addr), &[0x50]);
    }
    let mut hello = vec![0];
    hello.extend(text::encode(
        "Every expedition starts with a name. Pick yours and a name for your rival.",
    ));
    hello.push(0x57);
    put(
        P::new(
            if yellow { 0x28 } else { 0x22 },
            if yellow { 0x47ba } else { 0x6425 },
        ),
        &hello,
    );
    let mut g = Game::new(game, data).unwrap();
    g.progress = Progress::Partner(if yellow { 25 } else { 1 });
    let c = catalog::Book {
        rom: &g.rom,
        id: g.id,
    };
    g.journey.register(&c, Member::new(&c, 1, 6));
    g.journey.bag.push((4, 3));
    g.journey.bag.push((1, 1));
    g.journey.player = "Ari".into();
    g.player_name = text::encode("Ari");
    g
}

/// A complete synthetic save for selecting through the real Files UI.
pub fn sample_save() -> Vec<u8> {
    super::transfer::battery(1)
}
