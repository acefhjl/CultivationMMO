//! Invented maps and coloured squares only. No external graphics or files.
use super::*;
use crate::gen1::{
    data::{Connection, ObjectEvent, ObjectKind, STAY},
    layout,
    world::{Neighbor, Npc, Step},
};
use crate::gfx::rgb;
use crate::rom::Rom;

const PAL: Palette = [
    rgb(199, 227, 186),
    rgb(100, 164, 154),
    rgb(213, 119, 101),
    rgb(27, 59, 84),
];
const EMPTY: Art = Art {
    sprite: &|_| None,
    font: &[],
    box_tiles: &[],
};
const PLAYER: [SpriteFrame; 1] = [[[3; 64]; 4]];
const MARKER: u8 = 214;

fn room() -> Overworld {
    let lay = &layout::RED;
    let mut bytes = vec![0; 0x10000];
    let at = Rom::file_offset(lay.map_header_pointers);
    bytes[at..at + 2].copy_from_slice(&0x800u16.to_le_bytes());
    bytes[0x800..0x803].copy_from_slice(&[1, 6, 6]);
    let mut ow = Overworld::new(&Rom::new(bytes), lay, 0, 4, 4, Dir::Down, 0).unwrap();
    ow.map.passable = vec![0];
    ow.map.warp_tiles.clear();
    ow.map.tileset.grass = 3;
    ow.map.tiles = vec![[0; 64], [1; 64], [2; 64], [3; 64]];
    ow
}

fn marker(x: u8, y: u8) -> Npc {
    Npc::from_object(&ObjectEvent {
        index: 1,
        sprite: MARKER,
        x,
        y,
        range: 0xd3,
        movement: STAY,
        text: 0,
        kind: ObjectKind::Person,
    })
}

fn voxel(tilt: u8, zoom: u16) -> Camera {
    Camera {
        voxel: true,
        tilt,
        zoom,
    }
}

fn scene(ow: &Overworld, art: &Art, camera: Camera) -> Frame {
    let mut frame = Frame::new(160, 144);
    frame.fill(0);
    draw_scene(&mut frame, ow, art, &PAL, 20, 18, camera);
    frame
}

fn pixel(frame: &Frame, x: usize, y: usize) -> u32 {
    frame.pixels[y * frame.width + x]
}

#[test]
fn flat_matches_the_original_and_double_zoom_is_its_nearest_neighbour_crop() {
    let mut ow = room();
    ow.map.blockset[0] = [0, 1, 2, 3, 2, 2, 1, 2, 3, 0, 1, 3, 1, 0, 2, 3];
    ow.map.tiles[1] = std::array::from_fn(|i| (i % 3) as u8);
    ow.player.step = Some(Step {
        dir: Dir::Left,
        done: 5,
        total: 16,
        jump: false,
    });
    ow.npcs.push(marker(5, 4));
    let art = Art {
        sprite: &|_| Some(&PLAYER),
        ..EMPTY
    };
    let mut old = Frame::new(160, 144);
    draw_overworld(&mut old, &ow, &art, &PAL, 20, 18);
    for camera in [Camera::default(), voxel(0, 100)] {
        assert_eq!(old.pixels, scene(&ow, &art, camera).pixels);
    }
    let zoom = scene(
        &ow,
        &art,
        Camera {
            voxel: false,
            tilt: 60,
            zoom: 200,
        },
    );
    for y in 0..144 {
        for x in 0..160 {
            assert_eq!(pixel(&zoom, x, y), pixel(&old, 36 + x / 2, 34 + y / 2));
        }
    }
}

#[test]
fn solid_has_a_lit_top_and_textured_front_down_to_the_floor() {
    let mut ow = room();
    // One blocked step immediately north of the player. Two colours across both faces.
    ow.map.blocks[8] = 1;
    ow.map.blockset[1][8..14].copy_from_slice(&[1, 2, 0, 0, 1, 2]);
    for (angle, top, seam, base) in [(30, 48, 61, 65), (60, 55, 63, 70)] {
        let f = scene(&ow, &EMPTY, voxel(angle, 100));
        assert_eq!(pixel(&f, 68, top - 1), PAL[0]);
        assert_eq!(pixel(&f, 68, top), PAL[1]);
        assert_eq!(pixel(&f, 77, top), PAL[2]);
        assert!(pixel(&f, 68, seam - 1) > PAL[1]);
        assert!(pixel(&f, 68, seam) < PAL[1]);
        assert_ne!(pixel(&f, 68, seam), pixel(&f, 77, seam));
        assert!(pixel(&f, 68, base - 1) < pixel(&f, 68, seam));
        assert_eq!(pixel(&f, 68, base + 3), PAL[0]);
    }
    // Collision on the bottom-left quarter, not the decoration on the other three.
    ow.map.passable.push(1);
    let f = scene(&ow, &EMPTY, voxel(60, 100));
    assert_eq!(pixel(&f, 68, 61), PAL[0]);
    assert_eq!(pixel(&f, 68, 69), PAL[1]);
    assert_eq!(pixel(&f, 77, 69), PAL[2]);
}

#[test]
fn wide_view_fills_every_pixel_with_connected_map_or_border_even_mid_step() {
    let mut ow = room();
    ow.player.x = 0;
    ow.player.y = 0;
    ow.player.step = Some(Step {
        dir: Dir::Left,
        done: 11,
        total: 16,
        jump: false,
    });
    ow.map.objects.border = 1;
    ow.map.blockset[1] = [1; 16];
    ow.map.blockset[2] = [2; 16];
    ow.map.passable.extend([1, 2]);
    ow.map.neighbors.push(Neighbor {
        conn: Connection {
            dir: Dir::Left,
            map: 1,
            offset: 0,
        },
        header: ow.map.header.clone(),
        blocks: vec![2; 36],
    });
    let mut f = Frame::new(512, 320);
    for camera in [voxel(60, 75), voxel(37, 123), voxel(15, 200), voxel(0, 75)] {
        f.fill(0);
        draw_scene(&mut f, &ow, &EMPTY, &PAL, 64, 40, camera);
        assert!(f.pixels.iter().all(|p| PAL.contains(p)));
        assert_eq!(pixel(&f, 0, 0), PAL[1]);
        assert_eq!(pixel(&f, 240, 164), PAL[2]);
        assert_eq!(pixel(&f, 280, 164), PAL[0]);
    }
    assert_eq!(
        scene(&ow, &EMPTY, voxel(255, 0)).pixels,
        scene(&ow, &EMPTY, voxel(60, 75)).pixels
    );
}

#[test]
fn square_billboards_stay_anchored_and_honour_custom_walking_frames_and_hops() {
    let mut ow = room();
    let step = Step {
        dir: Dir::Right,
        done: 7,
        total: 16,
        jump: false,
    };
    ow.player.step = Some(step);
    let mut npc = marker(6, 4);
    npc.step = Some(step);
    npc.walked = 4;
    ow.npcs.push(npc);
    let mut frames = [[[0; 64]; 4]; 6];
    frames[5] = [[2; 64], [0; 64], [2; 64], [0; 64]];
    let art = Art {
        sprite: &|id| match id {
            1 => Some(&PLAYER),
            MARKER => Some(&frames),
            _ => None,
        },
        ..EMPTY
    };
    for (zoom, size) in [(75, 12), (100, 16), (200, 32)] {
        let f = scene(&ow, &art, voxel(60, zoom));
        assert_eq!(
            f.pixels.iter().filter(|&&p| p == PAL[3]).count(),
            size * size
        );
        assert_eq!(pixel(&f, 72 - size / 2, 68 - size / 2), PAL[3]);
        assert_eq!(pixel(&f, 71 + size / 2, 67 + size / 2), PAL[3]);
        let centre = 72 + 2 * size;
        assert_eq!(pixel(&f, centre - 1, 68), PAL[0]);
        assert_eq!(pixel(&f, centre, 68), PAL[1]); // mirrored right-facing frame
    }
    ow.player.step = Some(Step {
        dir: Dir::Down,
        done: 16,
        total: 32,
        jump: true,
    });
    let f = scene(&ow, &art, voxel(60, 100));
    assert_eq!(pixel(&f, 72, 60 - ow.player.hop() as usize), PAL[3]);
    assert_ne!(pixel(&f, 72, 75), PAL[3]);
}

#[test]
fn contiguous_tops_have_no_internal_wall_and_scroll_as_one_piece() {
    let mut ow = room();
    ow.map.blockset[0].fill(1);
    ow.map.tiles[1] = std::array::from_fn(|i| (i % 2 + 1) as u8);
    let a = scene(&ow, &EMPTY, voxel(37, 123));
    assert!(a.pixels.iter().all(|&p| p == PAL[1] || p == PAL[2]));
    ow.player.step = Some(Step {
        dir: Dir::Right,
        done: 7,
        total: 16,
        jump: false,
    });
    let b = scene(&ow, &EMPTY, voxel(37, 123));
    // Snapped world-space movement: round((72+7)*1.23) - round(72*1.23).
    for y in 0..144 {
        for x in 0..152 {
            assert_eq!(pixel(&b, x, y), pixel(&a, x + 8, y));
        }
    }
}

#[test]
fn only_nearby_grass_covers_feet_at_steep_angles() {
    let mut ow = room();
    ow.map.blockset[0].fill(3);
    ow.map.tiles[3] = [2; 64];
    let art = Art {
        sprite: &|_| Some(&PLAYER),
        ..EMPTY
    };
    let f = scene(&ow, &art, voxel(60, 100));
    assert_eq!(pixel(&f, 72, 71), PAL[3]);
    assert_eq!(pixel(&f, 72, 72), PAL[2]);
    ow.map.tiles[3].fill(0);
    let f = scene(&ow, &art, voxel(60, 100));
    assert_eq!(pixel(&f, 72, 75), PAL[3]);
}
