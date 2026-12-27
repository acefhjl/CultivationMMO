//! Declarative local mods only: no scripts, URLs, executable payloads or
//! edits to the underlying cartridge or save. Values are checked as a unit.
use super::Game;
use crate::{
    gfx::{rgb, Palette},
    options::Options,
};
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Pack {
    version: u8,
    name: String,
    palette: Option<[String; 4]>,
    skin: Option<u8>,
    walk: Option<u8>,
    run: Option<u8>,
    encounters: Option<u16>,
    keep_funds: Option<bool>,
    voxel: Option<bool>,
    tilt: Option<u8>,
    zoom: Option<u16>,
}
fn decode(bytes: &[u8], mut o: Options) -> Option<(Options, String)> {
    if bytes.len() > 8192 {
        return None;
    }
    let p: Pack = serde_json::from_slice(bytes).ok()?;
    if p.version != 1
        || p.name.trim().is_empty()
        || p.name.len() > 48
        || p.name.chars().any(char::is_control)
    {
        return None;
    }
    if let Some(colors) = p.palette {
        let mut pal: Palette = [0; 4];
        for (i, color) in colors.iter().enumerate() {
            let hex = color.strip_prefix('#')?;
            if hex.len() != 6 || !hex.bytes().all(|v| v.is_ascii_hexdigit()) {
                return None;
            }
            let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
            pal[i] = rgb(r, g, b);
        }
        let light = |c: u32| {
            let [r, g, b, _] = c.to_le_bytes();
            i32::from(r) * 3 + i32::from(g) * 6 + i32::from(b)
        };
        if (light(pal[0]) - light(pal[3])).abs() < 700 {
            return None;
        }
        o.custom = Some(pal);
    }
    if let Some(id) = p.skin {
        o.skin = id;
    }
    if let Some(s) = p.walk {
        o.walk_speed = s;
    }
    if let Some(s) = p.run {
        o.run_speed = s;
    }
    if let Some(v) = p.encounters {
        o.encounter_rate = v;
    }
    if let Some(v) = p.keep_funds {
        o.modern = v;
    }
    if let Some(v) = p.voxel {
        o.camera.voxel = v;
    }
    if let Some(v) = p.tilt {
        o.camera.tilt = v;
    }
    if let Some(v) = p.zoom {
        o.camera.zoom = v;
    }
    if !(1..=8).contains(&o.walk_speed)
        || !(1..=8).contains(&o.run_speed)
        || o.skin > 60
        || o.encounter_rate > 200
        || o.camera.tilt > 60
        || !(75..=200).contains(&o.camera.zoom)
    {
        return None;
    }
    Some((o, p.name))
}
impl Game {
    pub fn apply_pack(&mut self, bytes: &[u8]) -> bool {
        if bytes.is_empty() {
            self.options.custom = None;
            self.render();
            return true;
        }
        let Some((value, _)) = decode(bytes, self.options) else {
            return false;
        };
        self.options = value;
        self.render();
        true
    }
}
pub fn valid_pack(bytes: &[u8]) -> bool {
    decode(bytes, Options::default()).is_some()
}
#[cfg(test)]
mod tests {
    #[test]
    fn color_and_rule_mod_is_atomic_and_does_not_touch_resume() {
        let mut game = super::super::fixture::demo(1);
        let saved = game.save();
        let old = game.frame.pixels.clone();
        assert!(game.apply_pack(br##"{"version":1,"name":"Lake","palette":["#effeed","#83eacc","#327cab","#052849"],"voxel":true,"zoom":125,"walk":4,"encounters":0}"##));
        assert!(game.options.camera.voxel);
        assert_eq!(game.options.walk_speed, 4);
        assert_eq!(game.options.encounter_rate, 0);
        assert_ne!(old, game.frame.pixels);
        for invalid in [
            r#"{"version":1,"name":"bad","walk":5,"zoom":0}"#,
            r#"{"version":1,"name":"bad","script":true}"#,
            r#"{"version":2,"name":"bad"}"#,
        ] {
            assert!(!game.apply_pack(invalid.as_bytes()));
            assert_eq!(game.options.walk_speed, 4);
        }
        assert_eq!(game.save(), saved);
    }
}
