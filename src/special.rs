//! Static block entities with an empty vanilla Java block model.
//! Emit cuboids in model units (sixteenths) and UVs in the same 0..16 convention.
//! The asset reader uses these only when the resource stack provides no elements.
mod pot;
use crate::world::BlockState;
use std::io::{self, Write};

struct BoxModel<'a> {
    texture: &'a str,
    height: f32,
    turn: f32,
    chest: bool,
}

impl BoxModel<'_> {
    fn element(
        &self,
        out: &mut impl Write,
        lo: [i32; 3],
        hi: [i32; 3],
        offset: [i32; 2],
    ) -> io::Result<()> {
        let dims = [0, 1, 2].map(|i| hi[i] - lo[i]);
        write!(
            out,
            r#"{{"from":{lo:?},"to":{hi:?},"rotation":{{"axis":"y","origin":[8,8,8],"angle":{}}},"faces":{{"#,
            self.turn
        )?;
        self.faces(out, offset, dims)
    }
    fn faces(&self, out: &mut impl Write, [u, v]: [i32; 2], [w, h, d]: [i32; 3]) -> io::Result<()> {
        let y = v + d;
        let bottom = y + h;
        let left = u + d;
        let right = left + w;
        let back = right + d;
        // The chest atlas is laid out with positive local Y pointing down the lid.
        let faces = if self.chest {
            [
                ("north", [right, bottom, left, y]),
                ("south", [back + w, bottom, back, y]),
                ("west", [back, bottom, right, y]),
                ("east", [left, bottom, u, y]),
                ("up", [right + w, v, right, y]),
                ("down", [right, y, left, v]),
            ]
        } else {
            [
                ("north", [left, y, right, bottom]),
                ("south", [back, y, back + w, bottom]),
                ("west", [right, y, back, bottom]),
                ("east", [u, y, left, bottom]),
                ("up", [left, v, right, y]),
                ("down", [right, y, right + w, v]),
            ]
        };
        for (i, (direction, [a, b, c, e])) in faces.into_iter().enumerate() {
            let uv = [
                a as f32 / 4.,
                b as f32 * 16. / self.height,
                c as f32 / 4.,
                e as f32 * 16. / self.height,
            ];
            if i > 0 {
                out.write_all(b",")?;
            }
            write!(
                out,
                r#""{direction}":{{"uv":{uv:?},"texture":"minecraft:entity/{}"}}"#,
                self.texture
            )?;
        }
        out.write_all(b"}}")
    }
}

// Local, static seated pose. Dimensions in model units and offsets on the
// client’s 64x64 atlas. Pitch around each joint before block orientation.
fn seated(out: &mut impl Write, suffix: &str, turn: f32) -> io::Result<()> {
    let texture = format!("copper_golem/copper_golem{suffix}");
    let model = BoxModel {
        texture: &texture,
        height: 64.,
        turn,
        chest: false,
    };
    let yaw = -(turn as i32);
    let center = [8., 0., 8.];
    type Part = ([f32; 3], [i32; 3], [i32; 2], f32, [f32; 3]);
    let parts: [Part; 11] = [
        ([4., 0., 6.8], [8, 6, 6], [0, 15], 0., center),
        ([5., 6., 5.8], [6, 1, 6], [3, 19], 0., center),
        ([4., 1., 3.8], [8, 6, 3], [3, 18], 0., center),
        ([4., 7., 2.8], [8, 5, 10], [0, 0], 0., center),
        ([7., 6., 1.8], [2, 3, 2], [56, 0], 0., center),
        ([7., 12., 6.825], [2, 4, 2], [37, 8], 0., center),
        ([6., 16., 5.825], [4, 4, 4], [37, 0], 0., center),
        (
            [0.925, -0.5, 6.675],
            [3, 10, 4],
            [36, 16],
            35.,
            [4., 8.53, 8.67],
        ),
        (
            [12.075, -0.35, 6.65],
            [3, 10, 4],
            [50, 16],
            35.,
            [12., 8.63, 8.55],
        ),
        ([3.95, -1.975, 7.], [4, 5, 4], [0, 27], 90., [5.95, 4., 7.]),
        (
            [8.05, -1.975, 7.],
            [4, 5, 4],
            [16, 27],
            90.,
            [10.05, 4., 7.],
        ),
    ];
    out.write_all(br#","builtin":["#)?;
    for (index, (lo, dims, uv, pitch, pivot)) in parts.into_iter().enumerate() {
        if index > 0 {
            out.write_all(b",")?;
        }
        let hi = [0, 1, 2].map(|i| lo[i] + dims[i] as f32);
        write!(
            out,
            r#"{{"from":{lo:?},"to":{hi:?},"yaw":{yaw},"rotation":{{"axis":"x","origin":{pivot:?},"angle":{pitch}}},"faces":{{"#
        )?;
        model.faces(out, uv, dims)?;
    }
    out.write_all(b"]")
}

pub fn append(out: &mut impl Write, state: &BlockState) -> io::Result<()> {
    let id = state.id.as_str();
    let statue = id.strip_prefix("minecraft:").and_then(|name| {
        match name.strip_prefix("waxed_").unwrap_or(name) {
            "copper_golem_statue" => Some(""),
            "exposed_copper_golem_statue" => Some("_exposed"),
            "weathered_copper_golem_statue" => Some("_weathered"),
            "oxidized_copper_golem_statue" => Some("_oxidized"),
            _ => None,
        }
    });
    if statue.is_none()
        && !matches!(
            id,
            "minecraft:decorated_pot"
                | "minecraft:chest"
                | "minecraft:trapped_chest"
                | "minecraft:ender_chest"
                | "minecraft:skeleton_skull"
                | "minecraft:skeleton_wall_skull"
                | "minecraft:wither_skeleton_skull"
                | "minecraft:wither_skeleton_wall_skull"
        )
    {
        return Ok(());
    }
    let prop = |key: &str| {
        state
            .properties
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    let turn = match prop("facing").unwrap_or("north") {
        "north" => 0.,
        "east" => -90.,
        "south" => 180.,
        "west" => 90.,
        _ => return Ok(()),
    };
    if id == "minecraft:decorated_pot" {
        return pot::append(out, state, turn);
    }
    if let Some(suffix) = statue {
        return if prop("copper_golem_pose") == Some("sitting") {
            seated(out, suffix, turn)
        } else {
            Ok(())
        };
    }
    if id.ends_with("skull") {
        let texture = if id.starts_with("minecraft:wither_") {
            "skeleton/wither_skeleton"
        } else {
            "skeleton/skeleton"
        };
        let wall = id.ends_with("wall_skull");
        let (lo, hi, turn) = if wall {
            ([4, 4, 8], [12, 12, 16], turn)
        } else {
            let Some(rotation) = prop("rotation")
                .unwrap_or("0")
                .parse::<u8>()
                .ok()
                .filter(|v| *v < 16)
            else {
                return Ok(());
            };
            ([4, 0, 4], [12, 8, 12], 180. - f32::from(rotation) * 22.5)
        };
        out.write_all(br#","builtin":["#)?;
        BoxModel {
            texture,
            height: 32.,
            turn,
            chest: false,
        }
        .element(out, lo, hi, [0, 0])?;
    } else {
        let kind = match id {
            "minecraft:trapped_chest" => "trapped",
            "minecraft:ender_chest" => "ender",
            _ => "normal",
        };
        let (x0, x1, latch0, latch1, suffix) = match prop("type").unwrap_or("single") {
            "single" => (1, 15, 7, 9, ""),
            "left" if kind != "ender" => (1, 16, 15, 16, "_left"),
            "right" if kind != "ender" => (0, 15, 0, 1, "_right"),
            _ => return Ok(()),
        };
        let texture = format!("chest/{kind}{suffix}");
        let model = BoxModel {
            texture: &texture,
            height: 64.,
            turn,
            chest: true,
        };
        out.write_all(br#","builtin":["#)?;
        model.element(out, [x0, 0, 1], [x1, 10, 15], [0, 19])?;
        out.write_all(b",")?;
        model.element(out, [x0, 9, 1], [x1, 14, 15], [0, 0])?;
        out.write_all(b",")?;
        model.element(out, [latch0, 7, 0], [latch1, 11, 1], [0, 0])?;
    }
    out.write_all(b"]")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constrained_models_and_turns() {
        for (id, key, value, expected, count) in [
            ("chest", "type", "left", "chest/normal_left", 18),
            ("trapped_chest", "facing", "east", "trapped", 18),
            ("skeleton_skull", "rotation", "6", "skeleton/skeleton", 6),
            ("skeleton_skull", "rotation", "20", "", 0),
            ("chest", "type", "../bad", "", 0),
            (
                "waxed_oxidized_copper_golem_statue",
                "copper_golem_pose",
                "sitting",
                "copper_golem_oxidized",
                66,
            ),
            ("copper_golem_statue", "copper_golem_pose", "running", "", 0),
            ("stone", "type", "left", "", 0),
        ] {
            let state = BlockState {
                id: format!("minecraft:{id}"),
                properties: vec![(key.into(), value.into())],
            };
            let mut out = Vec::new();
            append(&mut out, &state).unwrap();
            let text = String::from_utf8(out).unwrap();
            assert!(text.contains(expected));
            assert_eq!(text.matches("minecraft:entity/").count(), count);
        }
    }
}
