use retold_core::gen1::{data::Dir, game::Game, layout};
use retold_core::input::Buttons;
use retold_core::rom::{FarPtr, Rom};
use retold_core::GameId;

#[test]
fn bedroom_floor_allows_a_step_but_furniture_blocks_it() {
    // Synthetic room, not cartridge data. Red/Blue use fixed addresses for
    // collisions; Yellow uses bank 1, not the bank holding the graphics.
    for (id, lay, collision) in [
        (GameId::Red, &layout::RED, FarPtr::new(0, 0x1749)),
        (GameId::Blue, &layout::BLUE, FarPtr::new(0, 0x1749)),
        (GameId::Yellow, &layout::YELLOW, FarPtr::new(1, 0x4ad6)),
    ] {
        let mut bytes = vec![0; 0x100000];
        let mut put = |at, data: &[u8]| {
            let start = Rom::file_offset(at);
            bytes[start..start + data.len()].copy_from_slice(data);
        };
        let map = lay.reds_house_2f as u16;
        put(lay.map_header_banks.offset(map), &[0x17]);
        put(
            lay.map_header_pointers.offset(2 * map),
            &0x4100u16.to_le_bytes(),
        );
        put(FarPtr::new(0x17, 0x4100), &[4, 4, 4, 0, 0x42]);
        let tileset = lay.tilesets.offset(4 * 12);
        put(tileset, &[0x19, 0, 0x50, 0, 0x60]);
        put(tileset.offset(5), &collision.addr.to_le_bytes());
        put(collision, &[7, 0xff]);
        let mut block = [7; 16];
        block[14] = 8; // solid square immediately above the starting position
        put(FarPtr::new(0x19, 0x5000), &block);
        put(lay.ledge_tiles, &[0xff]);
        put(lay.tile_pair_collisions_land, &[0xff]);

        let mut game = Game::new(id, bytes).unwrap();
        game.step(Buttons::UP);
        assert!(
            game.ow.player.step.is_none(),
            "{id:?} walked through furniture"
        );
        let save = game.save();
        for resume in [false, true] {
            if resume {
                assert!(game.load(&save));
            }
            game.step(Buttons::RIGHT);
            for _ in 0..16 {
                game.step(Buttons::empty());
            }
            let p = &game.ow.player;
            assert_eq!(p.facing, Dir::Right);
            assert_eq!((p.x, p.y), (4, 6), "{id:?}, resumed={resume}");
        }
    }
}
