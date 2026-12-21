//! Dry door halves and trapdoors share the resolved Java skin.
use super::slabs::{Face, Model, lookup};
use super::{Mesh, Palette, Volume};
use crate::stage::textures::Atlas;
use animatic_studio_engine::mesh::Block;

pub(super) fn key(id: &str, props: &[(String, String)]) -> Option<String> {
    let door = id.ends_with("_door");
    if !id.starts_with("minecraft:") || id.len() > 90 || !(door || id.ends_with("_trapdoor")) {
        return None;
    }
    let (mut facing, mut half, mut open, mut hinge, mut power) = (None, None, None, None, None);
    let mut dry = false;
    for (k, v) in props {
        match (k.as_str(), v.as_str()) {
            ("facing", d @ ("north" | "east" | "south" | "west")) if facing.is_none() => {
                facing = Some(d);
            }
            ("half", h @ ("lower" | "upper")) if door && half.is_none() => half = Some(h),
            ("half", h @ ("bottom" | "top")) if !door && half.is_none() => half = Some(h),
            ("open", b @ ("false" | "true")) if open.is_none() => open = Some(b),
            ("hinge", h @ ("left" | "right")) if door && hinge.is_none() => hinge = Some(h),
            ("powered", b @ ("false" | "true")) if power.is_none() => power = Some(b),
            ("waterlogged", "false") if !door && !dry => dry = true,
            _ => return None,
        }
    }
    let key = format!(
        "{id}/{}/{}/{}/{}",
        facing?,
        half?,
        open?,
        power.unwrap_or("false")
    );
    if door {
        Some(format!("{key}/{}", hinge?))
    } else {
        Some(key)
    }
}

fn expected(key: &str) -> Option<([[f32; 2]; 3], Option<usize>)> {
    let mut parts = key.split('/');
    let (name, facing, half, open, powered) = (
        parts.next()?,
        parts.next()?,
        parts.next()?,
        parts.next()?,
        parts.next()?,
    );
    let facing = match facing {
        "north" => 0,
        "east" => 1,
        "south" => 2,
        "west" => 3,
        _ => return None,
    };
    if !matches!(powered, "true" | "false") {
        return None;
    }
    let mut bounds = [[0., 1.]; 3];
    let mut seam = None;
    let (axis, high) = if name.ends_with("_door") {
        seam = Some(match half {
            "lower" => 3,
            "upper" => 2,
            _ => return None,
        });
        let hinge = match parts.next()? {
            "left" => 1,
            "right" => 3,
            _ => return None,
        };
        edge(match open {
            "false" => facing,
            "true" => (facing + hinge) % 4,
            _ => return None,
        })
    } else if name.ends_with("_trapdoor") {
        let top = match half {
            "bottom" => false,
            "top" => true,
            _ => return None,
        };
        match open {
            "false" => (1, top),
            "true" => edge(facing),
            _ => return None,
        }
    } else {
        return None;
    };
    if parts.next().is_some() {
        return None;
    }
    bounds[axis] = if high {
        [13. / 16., 1.]
    } else {
        [0., 3. / 16.]
    };
    Some((bounds, seam))
}

fn edge(facing: usize) -> (usize, bool) {
    [(2, true), (0, false), (2, false), (0, true)][facing]
}

impl Model {
    pub(super) fn valid_panel(&self, key: &str) -> bool {
        let Some((bounds, seam)) = expected(key) else {
            return false;
        };
        if self.mask != 0 || !matches!(self.faces.len(), 5 | 6) {
            return false;
        }
        let mut sides = 0u8;
        for f in &self.faces {
            let side = f.side;
            if side >= 6 || sides & (1 << side) != 0 || !f.valid(side, bounds) {
                return false;
            }
            let axis = side / 2;
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let [a, b, _, d] = f.verts;
            let normal = (b[u] - a[u]) * (d[v] - a[v]) - (b[v] - a[v]) * (d[u] - a[u]);
            if (normal > 0.) != (side % 2 == 1) || f.cull && a[axis] != (side % 2) as f32 {
                return false;
            }
            sides |= 1 << side;
        }
        sides == 63 || seam.is_some_and(|side| sides == 63 ^ (1 << side))
    }
}

pub(super) fn visible(
    face: &Face,
    cell: [i32; 3],
    atlas: &Atlas,
    palette: &Palette,
    at: impl Fn([i32; 3]) -> u16,
) -> bool {
    if !face.cull {
        return true;
    }
    let mut neighbor = cell;
    neighbor[face.side / 2] += if face.side.is_multiple_of(2) { -1 } else { 1 };
    let id = at(neighbor);
    if let Some(model) = lookup(atlas, palette, id) {
        let name = &palette.names[usize::from(id)];
        // Different panes have distinct edge textures, including at a change of colour.
        if (super::fences::pane(name) || name == "minecraft:iron_bars")
            && palette.names[usize::from(at(cell))] != *name
        {
            return true;
        }
        return !super::fences::connected(name)
            || !model
                .faces
                .iter()
                .any(|other| super::fences::touching(face, other));
    }
    !matches!(palette.block(id), Block::Opaque(_))
}

impl Mesh {
    pub(super) fn panel(
        &mut self,
        cell: [i32; 3],
        origin: [i32; 3],
        model: &Model,
        volume: &Volume,
        palette: &Palette,
    ) {
        let start = self.vertices.len();
        for f in &model.faces {
            if visible(f, cell, &self.atlas, palette, |pos| volume.get(pos)) {
                self.patch(cell, origin, f.side, f, f.verts, f.uv);
            }
        }
        let i = usize::from(volume.get(cell));
        let class = match palette.names[i].as_str() {
            n if n.ends_with("_stained_glass_pane") => super::slabs::STAINED_PANE,
            "minecraft:redstone_lamp"
                if palette.model_keys[i].as_deref() == Some("minecraft:redstone_lamp/true") =>
            {
                super::slabs::LIT_LAMP
            }
            "minecraft:torch" | "minecraft:soul_torch" => super::slabs::LIT_TORCH,
            _ => return,
        };
        for vertex in &mut self.vertices[start..] {
            vertex.color[3] = class;
        }
    }
}
