//! Orthographic software rasterizer. A movement square is a 16×16 column, either
//! flush with the ground or eight pixels tall. With pitch but no yaw, only its
//! top and south face can face the camera, and both project to rectangles.

use super::{object_color, sprite_frame, Art, Dir, Frame, Overworld, Palette, SpriteFrame};
use crate::gen1::world::LoadedMap;
use crate::gfx::BLANK_TILE;

const HEIGHT: i32 = 8;

struct Projection {
    x0: i32,
    y0: i32,
    scale: f32,
    depth: f32,
    lift: f32,
}

impl Projection {
    // Snap the world grid *before* translating it. Thus adjacent cells share
    // edges, and fractional zoom never makes a texture breathe as we scroll.
    fn x(&self, x: i32) -> i32 {
        self.x0 + (x as f32 * self.scale).round() as i32
    }

    fn y(&self, y: i32, z: i32) -> i32 {
        self.y0 + (y as f32 * self.depth).round() as i32 - (z as f32 * self.lift).round() as i32
    }
}

// Pixel-centre nearest neighbour, also used on partially visible faces.
fn texel(offset: i32, span: i32) -> usize {
    ((2 * offset + 1) * 8 / span) as usize
}

fn shade(c: u32, percent: u32) -> u32 {
    let [r, g, b, a] = c.to_le_bytes();
    let channel = |v: u8| ((v as u32 * percent + 50) / 100).min(255) as u8;
    u32::from_le_bytes([channel(r), channel(g), channel(b), a])
}

#[derive(Clone, Copy, PartialEq)]
enum Surface {
    Floor,
    Grass,
    Solid,
}

fn solids(map: &LoadedMap) -> [bool; 256] {
    let mut solid = [true; 256];
    for &id in map.passable.iter().chain(&map.doors).chain(&map.warp_tiles) {
        solid[id as usize] = false;
    }
    solid[map.tileset.grass as usize] = false;
    if map.tileset.anim != 0 {
        // The animated water tile updated by LoadedMap::animate isn't a wall.
        solid[0x14] = false;
    }
    solid
}

fn terrain(frame: &mut Frame, map: &LoadedMap, pal: &Palette, proj: &Projection) -> Vec<Surface> {
    let (w, h) = (frame.width as i32, frame.height as i32);
    let mut surface = vec![Surface::Floor; frame.pixels.len()];
    let solid = solids(map);
    let raised = |x, y| proj.lift > 0.0 && solid[map.step_tile(x, y) as usize];
    let lit = pal.map(|c| shade(c, 112));
    let shade_edge = pal.map(|c| shade(c, 84));
    let wall = [80, 76, 72, 68, 64, 60, 56, 49].map(|light| pal.map(|c| shade(c, light)));
    let rise = proj.y(0, 0) - proj.y(0, HEIGHT);
    let rim = proj.scale.round() as i32;
    let shadow = (rise + 2) / 3;

    // Invert the ground projection, allowing for elevated tops entering at
    // the bottom and half a pixel of rounding. tile_at includes neighbours
    // and the repeating border, even outside the current map's bounds.
    let left = ((-proj.x0 - 1) as f32 / (16.0 * proj.scale)).floor() as i32;
    let right = ((w - proj.x0 + 1) as f32 / (16.0 * proj.scale)).ceil() as i32;
    let far = ((-proj.y0 - 1) as f32 / (16.0 * proj.depth)).floor() as i32;
    let near = ((h - proj.y0 + rise + 1) as f32 / (16.0 * proj.depth)).ceil() as i32;

    // Painter's order: a nearer column can cover a farther one but never
    // vice versa. No triangles, depth buffer or stretched screen image needed.
    for y in far..near {
        for x in left..right {
            let x0 = proj.x(x * 16);
            let x1 = proj.x(x * 16 + 16);
            let high = raised(x, y);
            let z = if high { HEIGHT } else { 0 };
            let top = proj.y(y * 16, z);
            let seam = proj.y(y * 16 + 16, z);
            // A shared wall is internal. Otherwise extrude the south edge
            // all the way down to the neighbouring floor.
            let base = if high && !raised(x, y + 1) {
                proj.y(y * 16 + 16, 0)
            } else {
                seam
            };
            if base <= 0 || top >= h || x1 <= 0 || x0 >= w {
                continue;
            }
            let west = raised(x - 1, y);
            let north = raised(x, y - 1);
            let east = raised(x + 1, y);
            let ids =
                [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(u, v)| map.tile_at(x * 2 + u, y * 2 + v));
            let tiles = ids.map(|id| map.tiles.get(id as usize).unwrap_or(&BLANK_TILE));
            // Wrap the artwork across the cap and its exposed face. Partition
            // the 16 source rows by projected length so a detail crossing the
            // lip remains legible, without duplicating it on the wall.
            for sy in top.max(0)..base.min(h) {
                let v = texel(sy - top, base - top);
                let front = sy >= seam;
                let row = if front {
                    &wall[texel(sy - seam, base - seam) / 2]
                } else if high && base > seam && seam - sy <= rim {
                    &lit
                } else if !high && north && sy - top < shadow {
                    &shade_edge
                } else {
                    pal
                };
                for sx in x0.max(0)..x1.min(w) {
                    let u = texel(sx - x0, x1 - x0);
                    let quad = (v / 8) * 2 + u / 8;
                    let index = tiles[quad][(v % 8) * 8 + u % 8] as usize;
                    let colors = if !front && high && !west && sx - x0 < rim {
                        &lit
                    } else if (!front && high && !east && x1 - sx <= rim)
                        || (!high && west && sx - x0 < shadow)
                    {
                        &shade_edge
                    } else {
                        row
                    };
                    let i = (sy * w + sx) as usize;
                    frame.pixels[i] = colors[index];
                    surface[i] = if high {
                        Surface::Solid
                    } else if ids[quad] == map.tileset.grass && index != 0 {
                        Surface::Grass
                    } else {
                        Surface::Floor
                    };
                }
            }
        }
    }
    surface
}

struct Billboard<'a> {
    image: &'a SpriteFrame,
    flip: bool,
    x: i32,
    feet: i32,
    hop: i32,
}

impl Billboard<'_> {
    fn shadow(&self, frame: &mut Frame, surface: &[Surface], size: i32) {
        let (rx, ry) = (size * 3 / 8, size / 8);
        for dy in -ry..=ry {
            let y = self.feet + dy;
            if y < 0 || y >= frame.height as i32 {
                continue;
            }
            for dx in -rx..rx {
                let x = self.x + dx;
                if x < 0 || x >= frame.width as i32 {
                    continue;
                }
                let i = y as usize * frame.width + x as usize;
                if surface[i] == Surface::Floor
                    && dx * dx * ry * ry + dy * dy * rx * rx <= rx * rx * ry * ry
                {
                    frame.pixels[i] = shade(frame.pixels[i], 79);
                }
            }
        }
    }

    fn paint(
        &self,
        frame: &mut Frame,
        surface: &[Surface],
        pal: &Palette,
        size: i32,
        grass_height: i32,
    ) {
        let left = self.x - size / 2;
        let top = self.feet - size - self.hop;
        for y in top.max(0)..(top + size).min(frame.height as i32) {
            let v = texel(y - top, size);
            for x in left.max(0)..(left + size).min(frame.width as i32) {
                let i = y as usize * frame.width + x as usize;
                // Only the patch under the feet may cover them, not grass a
                // square farther back that happens to project behind the body.
                if y >= self.feet - grass_height && surface[i] == Surface::Grass {
                    continue;
                }
                let u = texel(x - left, size);
                let u = if self.flip { 15 - u } else { u };
                let quad = &self.image[(v / 8) * 2 + u / 8];
                if let Some(c) = object_color(pal, quad[(v % 8) * 8 + u % 8]) {
                    frame.pixels[i] = c;
                }
            }
        }
    }
}

pub(super) fn draw(
    frame: &mut Frame,
    ow: &Overworld,
    art: &Art,
    pal: &Palette,
    (ptx, pty): (i32, i32),
    tilt: u8,
    zoom: u16,
) {
    let scale = zoom as f32 / 100.0;
    let size = (16.0 * scale).round() as i32;
    let (sin, cos) = (tilt as f32).to_radians().sin_cos();
    let mut proj = Projection {
        x0: 0,
        y0: 0,
        scale,
        depth: scale * cos,
        lift: scale * sin,
    };
    let p = &ow.player;
    let (ox, oy) = p.pixel_offset();
    let px = p.x * 16 + ox + 8;
    let py = p.y * 16 + oy + 12;
    // Follow the moving feet, not the jump arc. Keep the same sprite centre
    // as draw_overworld at every zoom; pitch only affects the ground plane.
    proj.x0 = ptx * 8 + 8 - proj.x(px);
    proj.y0 = pty * 8 + 4 + size / 2 - proj.y(py, 0);
    let surface = terrain(frame, &ow.map, pal, &proj);

    let mut people = Vec::with_capacity(ow.npcs.len() + 1);
    let mut add = |id, facing: Dir, anim, x, y, hop: i32| {
        let x = proj.x(x);
        let feet = proj.y(y, 0);
        let hop = (hop as f32 * scale).round() as i32;
        if x + size <= 0
            || x - size >= frame.width as i32
            || feet - hop <= 0
            || feet - hop - size >= frame.height as i32
        {
            return;
        }
        if let Some((image, flip)) = (art.sprite)(id).and_then(|f| sprite_frame(f, facing, anim)) {
            people.push(Billboard {
                image,
                flip,
                x,
                feet,
                hop,
            });
        }
    };
    for n in &ow.npcs {
        let (ox, oy) = n.pixel_offset();
        add(
            n.sprite,
            n.facing,
            n.anim_frame(),
            n.x * 16 + ox + 8,
            n.y * 16 + oy + 12,
            0,
        );
    }
    let anim = if p.step.is_some_and(|s| s.jump) {
        0
    } else {
        p.anim_frame()
    };
    add(1, p.facing, anim, px, py, p.hop());
    if tilt != 0 {
        people.sort_by_key(|b| b.feet);
        for person in &people {
            person.shadow(frame, &surface, size);
        }
    }
    // Keep billboards square and legible even next to a tall foreground wall.
    let grass_height = (8.0 * proj.depth).round() as i32;
    for person in &people {
        person.paint(frame, &surface, pal, size, grass_height);
    }
}
