//! One running Red, Blue or Yellow: the overworld, the text box, fades between maps,
//! options and resuming where you left off.

mod catalog;
mod dialogue;
#[cfg(any(feature = "simulator-fixture", test))]
pub mod fixture;
mod journey;
mod messages;
pub mod mods;
mod play;
#[cfg(test)]
mod tests;
mod ui;
mod transfer;

use dialogue::{After, Progress};
use std::collections::HashMap;

use super::data::{self, Dir, SpriteFrame};
use super::layout::{self, Layout};
use super::render::{self, Art};
use super::text::{self, Names};
use super::textbox::{TextBox, TextInput};
use super::world::{Event, Input, Motion, Overworld};
use crate::gfx::{decode_2bpp, rgb, Frame, Palette, Tile};
use crate::input::Buttons;
use crate::options::{ColorMode, Options};
use crate::rom::{GameId, Rom};

const FADE_FRAMES: u8 = 10;

struct Fade {
    frame: u8,
    warp: (u8, u8),
}

pub struct Game {
    pub id: GameId,
    rom: Rom,
    lay: &'static Layout,
    pub ow: Overworld,
    textbox: Option<TextBox>,
    after: After,
    progress: Progress,
    sprites: HashMap<u8, Vec<SpriteFrame>>,
    font: Vec<Tile>,
    box_tiles: Vec<Tile>,
    flowers: [Tile; 3],
    shown_flower: u8,
    pub frame: Frame,
    view: (usize, usize),
    pub options: Options,
    journey: journey::Journey,
    battery: Option<Vec<u8>>,
    ui: ui::Ui,
    prev: Buttons,
    fade: Option<Fade>,
    player_name: Vec<u8>,
    rival_name: Vec<u8>,
}

impl Game {
    pub fn new(id: GameId, data: Vec<u8>) -> Result<Game, String> {
        let lay: &'static Layout = match id {
            GameId::Red => &layout::RED,
            GameId::Blue => &layout::BLUE,
            GameId::Yellow => &layout::YELLOW,
            _ => return Err(format!("{} isn't playable in Retold yet", id.name())),
        };
        let rom = Rom::new(data);
        let ow = Overworld::new(&rom, lay, lay.reds_house_2f, 3, 6, Dir::Up, lay.pallet_town)
            .ok_or("couldn't read the first map")?;
        let flower = |p| decode_2bpp(&rom.bytes(p, 16));
        let flowers = [
            flower(lay.flower_tile1),
            flower(lay.flower_tile2),
            flower(lay.flower_tile3),
        ];
        let mut g = Game {
            id,
            font: data::font_tiles(&rom, lay),
            box_tiles: data::textbox_tiles(&rom, lay),
            flowers,
            shown_flower: 0,
            rom,
            lay,
            ow,
            textbox: None,
            after: After::Close,
            progress: Progress::Exploring,
            sprites: HashMap::new(),
            frame: Frame::new(160, 144),
            view: (20, 18),
            options: Options::default(),
            journey: Default::default(),
            battery: None,
            ui: Default::default(),
            prev: Buttons::empty(),
            fade: None,
            player_name: text::encode("RED"),
            rival_name: text::encode("BLUE"),
        };
        g.load_sprites();
        g.render();
        Ok(g)
    }

    /// Sets how many 8x8 tiles the view shows. The original is 20x18; wider fills the phone.
    pub fn set_view(&mut self, tiles_w: usize, tiles_h: usize) {
        let w = (tiles_w.clamp(20, 64) / 2) * 2;
        let h = (tiles_h.clamp(18, 40) / 2) * 2;
        self.view = (w, h);
        self.frame.resize(w * 8, h * 8);
        self.render();
    }

    pub fn map_id(&self) -> u8 {
        self.ow.map.header.id
    }

    pub fn map_name(&self) -> &'static str {
        self.lay
            .map_names
            .get(self.map_id() as usize)
            .copied()
            .unwrap_or("?")
    }

    fn load_sprites(&mut self) {
        let mut ids: Vec<u8> = self.ow.npcs.iter().map(|n| n.sprite).collect();
        ids.push(1);
        if self.id == GameId::Yellow && !self.sprites.contains_key(&255) {
            let base = crate::rom::FarPtr::new(0x3f, 0x67ef);
            let frames = (0..6)
                .map(|i| {
                    std::array::from_fn(|j| {
                        decode_2bpp(&self.rom.bytes(base.offset(i * 64 + j as u16 * 16), 16))
                    })
                })
                .collect();
            self.sprites.insert(255, frames);
        }
        for id in ids {
            if !self.sprites.contains_key(&id) {
                let frames = data::sprite_frames(&self.rom, self.lay, id);
                self.sprites.insert(id, frames);
            }
        }
    }

    fn palette(&self) -> Palette {
        if let Some(custom) = self.options.custom { return custom; }
        match self.options.colors {
            ColorMode::SuperGameBoy => {
                let h = &self.ow.map.header;
                let id = data::overworld_palette_id(self.lay, h.id, h.tileset, self.ow.last_map);
                if self.id == GameId::Yellow && self.options.color_plus {
                    let at = crate::rom::FarPtr::new(0x1c, 0x6af9 + u16::from(id) * 8);
                    std::array::from_fn(|n| crate::gfx::rgb555(self.rom.word(at.offset(n as u16 * 2))))
                } else {
                    data::sgb_palette(&self.rom, self.lay, id)
                }
            }
            ColorMode::Classic => [
                rgb(0x9b, 0xbc, 0x0f),
                rgb(0x8b, 0xac, 0x0f),
                rgb(0x30, 0x62, 0x30),
                rgb(0x0f, 0x38, 0x0f),
            ],
            ColorMode::Gray => [
                rgb(255, 255, 255),
                rgb(0xaa, 0xaa, 0xaa),
                rgb(0x55, 0x55, 0x55),
                rgb(0, 0, 0),
            ],
        }
    }

    /// Advances one 1/60 s frame with the buttons currently held, and redraws.
    pub fn step(&mut self, held: Buttons) {
        let pressed = held & !self.prev;
        self.prev = held;
        if self.ui_input(pressed) {
            return;
        }
        self.journey.ticks = self.journey.ticks.saturating_add(1);

        if let Some(f) = &mut self.fade {
            f.frame += 1;
            let (frame, (map, warp)) = (f.frame, f.warp);
            if frame == FADE_FRAMES {
                self.take_warp(map, warp);
            }
            if frame >= FADE_FRAMES * 2 {
                self.fade = None;
            }
            self.render();
            return;
        }

        let talking = self.textbox.is_some();
        let input = Input {
            held_dir: if talking || self.ui.pending_start {
                None
            } else {
                held.direction()
            },
            a_pressed: !talking && pressed.contains(Buttons::A),
            b_held: held.contains(Buttons::B),
        };
        let motion = Motion {
            walk_speed: self.options.walk_speed,
            run_speed: self.options.run_speed,
            run_enabled: self.options.run_with_b,
            npcs_wander: true,
            has_partner: self.progress.has_partner(),
        };
        let before = (self.map_id(), self.ow.player.x, self.ow.player.y);
        // The player can start a second step on the frame a seam is crossed.
        // Remember the direction of the step that is actually finishing.
        let arrival = self.ow.player.step.map(|s| s.dir);
        let ev = self.ow.frame(&self.rom, self.lay, &input, &motion, talking);

        if let Some(tb) = &mut self.textbox {
            tb.frame(&TextInput {
                pressed: pressed.intersects(Buttons::A | Buttons::B),
                held: held.intersects(Buttons::A | Buttons::B) && self.options.hold_to_speed_text,
                speed: self.options.text_speed,
            });
            if tb.closed {
                self.finished_text(pressed.contains(Buttons::B));
            }
        }

        if before.0 != self.map_id() {
            self.apply_objects();
        }
        if !talking && before != (self.map_id(), self.ow.player.x, self.ow.player.y) {
            self.stepped(before, arrival, matches!(ev, Event::None));
            if self.journey.battle.is_none() && self.textbox.is_none() {
                self.lab_rival();
                self.route22_rival();
                self.viridian_block();
                self.sighted();
                self.route23_gate();
                self.champion();
            }
        }
        match ev {
            Event::Talk { text, npc } => self.interaction(text, npc),
            Event::NeedPartner => self.warn_at_grass(),
            Event::Warp { map, warp } => {
                self.ui.sound = 2;
                if self.options.fades {
                    self.fade = Some(Fade {
                        frame: 0,
                        warp: (map, warp),
                    });
                } else {
                    self.take_warp(map, warp);
                }
            }
            _ => {}
        }
        if self.ow.flower_frame != self.shown_flower && self.ow.map.tileset.anim == 2 {
            self.shown_flower = self.ow.flower_frame;
            self.ow.map.tiles[3] = self.flowers[self.shown_flower as usize];
        }
        // People who walked into view on a new map need their pictures.
        if self.ow.npcs.iter().any(|n| !self.sprites.contains_key(&n.sprite)) {
            self.load_sprites();
        }
        self.render();
    }

    fn take_warp(&mut self, map: u8, warp: u8) {
        if self.ow.take_warp(&self.rom, self.lay, map, warp) {
            self.apply_objects();
            self.journey.trail = None;
            self.load_sprites();
        }
    }

    pub fn render(&mut self) {
        let skin = self.options.skin;
        if skin != 0 && !self.sprites.contains_key(&skin) {
            self.sprites
                .insert(skin, data::sprite_frames(&self.rom, self.lay, skin));
        }
        let pal = self.palette();
        let (w, h) = self.view;
        self.frame.resize(w * 8, h * 8);
        let sprites = &self.sprites;
        let lookup = |id: u8| {
            sprites
                .get(
                    &if id == 1 && skin != 0 && sprites.get(&skin).is_some_and(|v| v.len() >= 6) {
                        skin
                    } else {
                        id
                    },
                )
                .map(|v| v.as_slice())
        };
        let art = Art {
            sprite: &lookup,
            font: &self.font,
            box_tiles: &self.box_tiles,
        };
        let companion = self.companion();
        let visible = companion.is_some();
        if let Some(follower) = companion {
            self.ow.npcs.push(follower);
        }
        render::draw_scene(&mut self.frame, &self.ow, &art, &pal, w, h, self.options.camera);
        if visible {
            self.ow.npcs.pop();
        }
        if let Some(tb) = &self.textbox {
            render::draw_textbox(&mut self.frame, tb, &art, &pal, w, h);
        }
        if let Some(f) = &self.fade {
            let t = if f.frame < FADE_FRAMES {
                f.frame
            } else {
                FADE_FRAMES * 2 - f.frame
            };
            let amount = (t as u32 * 255 / FADE_FRAMES as u32).min(255) as u8;
            self.frame.fade_toward(pal[0], amount);
        }
    }

    /// The first bytes of a map text, for working out why it shows nothing (desk tool).
    pub fn debug_text_start(&self, text_id: u8) -> String {
        match data::text_pointer(&self.rom, &self.ow.map.header, text_id) {
            Some(p) => format!("{:02x}:{:04x} {:02x?}", p.bank, p.addr, self.rom.bytes(p, 8)),
            None => "no pointer".into(),
        }
    }

    /// Jumps straight to a map's first door (for Kiro's desk tool).
    pub fn debug_goto(&mut self, map: u8) -> bool {
        let Some(h) = data::map_header(&self.rom, self.lay, map) else {
            return false;
        };
        let objs = data::map_objects(&self.rom, &h);
        let (x, y) = objs
            .warps
            .first()
            .map(|w| (w.x as i32, w.y as i32))
            .unwrap_or((h.width as i32, h.height as i32));
        if !self.ow.enter_map(&self.rom, self.lay, map, x, y) {
            return false;
        }
        self.apply_objects();
        self.journey.trail = None;
        self.load_sprites();
        self.render();
        true
    }
}
