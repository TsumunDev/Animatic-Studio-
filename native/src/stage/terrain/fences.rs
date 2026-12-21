//! Dry multipart fences, walls, iron bars and panes. Models and faces can arrive in any order.
use super::slabs::{Face, Model};

const DIRECTIONS: [&str; 4] = ["north", "east", "south", "west"];

pub(super) fn pane(id: &str) -> bool {
    id == "minecraft:glass_pane"
        || matches!(
            id.strip_prefix("minecraft:")
                .and_then(|n| n.strip_suffix("_stained_glass_pane")),
            Some(
                "white"
                    | "orange"
                    | "magenta"
                    | "light_blue"
                    | "yellow"
                    | "lime"
                    | "pink"
                    | "gray"
                    | "light_gray"
                    | "cyan"
                    | "purple"
                    | "blue"
                    | "brown"
                    | "green"
                    | "red"
                    | "black"
            )
        )
}

pub(super) fn connected(id: &str) -> bool {
    id.ends_with("_wall") || id.ends_with("_fence") || pane(id) || id == "minecraft:iron_bars"
}

pub(super) fn key(id: &str, props: &[(String, String)]) -> Option<String> {
    let wall = id.ends_with("_wall");
    if !id.starts_with("minecraft:") || !connected(id) || id.len() > 90 {
        return None;
    }
    let mut bits = [None; 4];
    let mut dry = false;
    let mut post = None;
    for (name, value) in props {
        if name == "waterlogged" && value == "false" && !dry {
            dry = true;
            continue;
        }
        if wall && name == "up" && post.is_none() {
            post = Some(match value.as_str() {
                "true" => '1',
                "false" => '0',
                _ => return None,
            });
            continue;
        }
        let index = DIRECTIONS.iter().position(|&d| d == name)?;
        let bit = match (wall, value.as_str()) {
            (false, "true") | (true, "low") => '1',
            (false, "false") | (true, "none") => '0',
            (true, "tall") => '2',
            _ => return None,
        };
        if bits[index].replace(bit).is_some() {
            return None;
        }
    }
    let mut mask = bits.into_iter().collect::<Option<String>>()?;
    if wall {
        mask.push(post?);
        if mask == "00000" {
            return None;
        }
    }
    Some(format!("{id}/{mask}"))
}

const SIDES: [usize; 4] = [4, 1, 5, 0];
pub(super) type ExpectedFaces = Vec<(usize, [[f32; 2]; 3])>;

fn geometry(key: &str) -> Option<(usize, ExpectedFaces)> {
    let (name, mask) = key.split_once('/')?;
    if !connected(name) {
        return None;
    }
    let wall = name.ends_with("_wall");
    let pane = pane(name);
    let (directions, post) = if wall {
        let post = match mask.as_bytes() {
            [_, _, _, _, b'0'] => false,
            [_, _, _, _, b'1'] => true,
            _ => return None,
        };
        (mask.get(..4)?, post)
    } else {
        (mask, true)
    };
    if directions.len() != 4
        || !directions
            .bytes()
            .all(|c| matches!(c, b'0' | b'1') || wall && c == b'2')
    {
        return None;
    }
    if name == "minecraft:iron_bars" {
        return Some(bars(directions));
    }
    let mut expected = Vec::new();
    let mut cuboid = |bounds: [[u8; 2]; 3], missing: u8| {
        let bounds = bounds.map(|pair| pair.map(|x| f32::from(x) / 16.));
        for side in 0..6 {
            if missing & (1 << side) == 0 {
                expected.push((side, bounds));
            }
        }
    };
    if pane {
        // The post supplies top and bottom. Each 'noside' closes one free edge.
        let connected = directions
            .bytes()
            .zip(SIDES)
            .fold(0u8, |bits, (bit, side)| {
                bits | (u8::from(bit == b'1') << side)
            });
        cuboid([[7, 9], [0, 16], [7, 9]], connected);
    } else if post {
        let span = if wall { [4, 12] } else { [6, 10] };
        cuboid([span, [0, 16], span], 0);
    }
    let mut parts = usize::from(post);
    for (bit, side) in directions.bytes().zip(SIDES) {
        if bit == b'0' {
            continue;
        }
        parts += 1;
        let mut extend = |span: [u8; 2], height: [u8; 2], end: u8| {
            let mut bounds = [span, height, span];
            bounds[side / 2] = if side.is_multiple_of(2) {
                [0, end]
            } else {
                [16 - end, 16]
            };
            cuboid(bounds, 1 << (side ^ 1));
        };
        if wall {
            extend([5, 11], [0, if bit == b'1' { 14 } else { 16 }], 8);
        } else if pane {
            extend([7, 9], [0, 16], 7);
        } else {
            // Both rails extend into the post and omit the buried end.
            extend([7, 9], [6, 9], 9);
            extend([7, 9], [12, 15], 9);
        }
    }
    (parts > 0).then_some((if pane { 5 } else { parts }, expected))
}

// Unlike fences these are sheets, not solid prisms. The alternate side
// models have extra outer planes at y=0 and y=16 in addition to the inset pair.
fn bars(mask: &str) -> (usize, ExpectedFaces) {
    type Box16 = [[f32; 2]; 3];
    fn sheet(out: &mut ExpectedFaces, axis: usize, bounds: Box16) {
        let bounds = bounds.map(|pair| pair.map(|v| v / 16.));
        for side in [2 * axis, 2 * axis + 1] {
            out.push((side, bounds));
        }
    }
    fn ends(out: &mut ExpectedFaces, mut bounds: Box16) {
        for y in [0.001, 15.999] {
            bounds[1] = [y, y];
            sheet(out, 1, bounds);
        }
    }
    let mut out = Vec::new();
    let post = [[7., 9.], [0., 16.], [7., 9.]];
    ends(&mut out, post);
    let count = mask.matches('1').count();
    if count == 0 {
        for axis in [0, 2] {
            let mut plane = post;
            plane[axis] = [8.; 2];
            sheet(&mut out, axis, plane);
        }
    }
    for (bit, side) in mask.bytes().zip(SIDES) {
        if bit != b'1' {
            continue;
        }
        let axis = side / 2;
        let cross = 2 - axis;
        let high = side % 2 == 1;
        let mut center = post;
        center[cross] = [8.; 2];
        if count == 1 {
            center[axis] = if high { [7., 8.] } else { [8., 9.] };
            sheet(&mut out, cross, center);
            let mut cap = post;
            cap[axis] = [if high { 7. } else { 9. }; 2];
            sheet(&mut out, axis, cap);
        }
        center[axis] = if high { [8., 16.] } else { [0., 8.] };
        sheet(&mut out, cross, center);
        let mut arm = post;
        arm[axis] = if high { [9., 16.] } else { [0., 7.] };
        let bounds = arm.map(|pair| pair.map(|v| v / 16.));
        out.push((side, bounds));
        if matches!(side, 0 | 5) {
            out.push((2, bounds));
            out.push((3, bounds));
        }
        ends(&mut out, arm);
    }
    (1 + count + usize::from(count < 2), out)
}

impl Model {
    pub(super) fn valid_connected(&self, key: &str) -> bool {
        let Some((parts, mut expected)) = geometry(key).or_else(|| super::detail::geometry(key))
        else {
            return false;
        };
        if self.mask != 0 || self.parts.len() + 1 != parts || self.faces.len() != expected.len() {
            return false;
        }
        for f in &self.faces {
            let Some(i) = expected
                .iter()
                .position(|&(side, bounds)| side == f.side && f.valid(side, bounds))
            else {
                return false;
            };
            expected.swap_remove(i);
            let axis = f.side / 2;
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let [a, b, _, d] = f.verts;
            let normal = (b[u] - a[u]) * (d[v] - a[v]) - (b[v] - a[v]) * (d[u] - a[u]);
            if (normal > 0.) != (f.side % 2 == 1) || f.cull && a[axis] != (f.side % 2) as f32 {
                return false;
            }
        }
        expected.is_empty()
    }
}

// Only suppress caps that coincide exactly. No half-block occupancy
// approximation is safe for the slit between the two rails.
pub(super) fn touching(a: &Face, b: &Face) -> bool {
    if !a.cull || !b.cull || (a.side ^ 1) != b.side {
        return false;
    }
    (0..3).filter(|&axis| axis != a.side / 2).all(|axis| {
        let extent = |face: &Face| {
            let (x, y) = (face.verts[0][axis], face.verts[2][axis]);
            [x.min(y), x.max(y)]
        };
        extent(a) == extent(b)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wall_keys_keep_independent_post_and_heights() {
        let id = "minecraft:cobblestone_wall";
        let mut props = [
            ("north", "low"),
            ("west", "none"),
            ("south", "tall"),
            ("east", "none"),
            ("waterlogged", "false"),
            ("up", "true"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()));
        assert_eq!(
            key(id, &props).as_deref(),
            Some("minecraft:cobblestone_wall/10201")
        );
        assert!(key(id, &props[..5]).is_none());
        props[5].1 = "false".into();
        assert_eq!(
            key(id, &props).as_deref(),
            Some("minecraft:cobblestone_wall/10200")
        );
        props[4].1 = "true".into();
        assert!(key(id, &props).is_none());
        assert!(geometry("minecraft:cobblestone_wall/00000").is_none());
        assert!(geometry("minecraft:cobblestone_wall/00002").is_none());
        assert!(geometry("minecraft:glass_pane/0102").is_none());
        let (parts, faces) = geometry("minecraft:cobblestone_wall/10200").unwrap();
        assert_eq!((parts, faces.len()), (2, 10));
        assert!(
            faces
                .iter()
                .any(|(side, bounds)| *side == 4 && bounds[1] == [0., 14. / 16.])
        );
        assert!(
            faces
                .iter()
                .any(|(side, bounds)| *side == 5 && bounds[1] == [0., 1.])
        );
    }
    #[test]
    fn only_dry_vanilla_panes_and_iron_bars_match_their_masks() {
        for (mask, parts, faces) in [
            ("0000", 2, 8),
            ("1000", 3, 15),
            ("0001", 3, 17),
            ("1111", 5, 36),
        ] {
            let (n, sheets) = geometry(&format!("minecraft:iron_bars/{mask}")).unwrap();
            assert_eq!((n, sheets.len()), (parts, faces));
        }
        assert!(geometry("minecraft:unlisted_stained_glass_pane/1111").is_none());
        assert!(geometry("minecraft:iron_bars/2222").is_none());
        for name in [
            "minecraft:light_blue_stained_glass_pane",
            "minecraft:iron_bars",
        ] {
            let mut props = DIRECTIONS.map(|k| (k.into(), "false".into())).to_vec();
            assert_eq!(key(name, &props), Some(format!("{name}/0000")));
            props.push(("waterlogged".into(), "true".into()));
            assert!(key(name, &props).is_none());
        }
    }

    #[test]
    fn panes_replace_post_sides_with_connected_arms() {
        let (parts, faces) = geometry("minecraft:glass_pane/0101").unwrap();
        assert_eq!((parts, faces.len()), (5, 14));
        assert_eq!(faces.iter().filter(|(s, _)| *s <= 1).count(), 2);
        assert!(
            faces
                .iter()
                .any(|(side, bounds)| *side == 1 && bounds[0] == [9. / 16., 1.])
        );
        assert!(
            faces
                .iter()
                .any(|(side, bounds)| *side == 0 && bounds[0] == [0., 7. / 16.])
        );
    }

    #[test]
    fn only_coincident_opposite_caps_are_hidden() {
        let cap = |side: usize, y: f32| {
            let x = (side % 2) as f32;
            Face {
                side,
                cull: true,
                tile: "block/oak_planks".into(),
                uv: [[0.; 2]; 4],
                verts: [
                    [x, y, 7. / 16.],
                    [x, y, 9. / 16.],
                    [x, y + 3. / 16., 9. / 16.],
                    [x, y + 3. / 16., 7. / 16.],
                ],
            }
        };
        let a = cap(0, 6. / 16.);
        assert!(touching(&a, &cap(1, 6. / 16.)));
        assert!(!touching(&a, &cap(0, 6. / 16.)));
        assert!(!touching(&a, &cap(1, 12. / 16.)));
        let mut b = cap(1, 6. / 16.);
        b.cull = false;
        assert!(!touching(&a, &b));
    }

    #[test]
    fn fence_connections_are_explicit_and_order_independent() {
        for mask in 0..16 {
            let mut props = DIRECTIONS
                .iter()
                .enumerate()
                .map(|(i, d)| (d.to_string(), (mask & (8 >> i) != 0).to_string()))
                .collect::<Vec<_>>();
            props.reverse();
            let id = "minecraft:oak_fence";
            assert_eq!(key(id, &props), Some(format!("{id}/{mask:04b}")));
            assert_eq!(key(id, &props[1..]), None);
            props.push(("waterlogged".into(), "true".into()));
            assert_eq!(key(id, &props), None);
            props.pop();
            props.push(props[0].clone());
            assert_eq!(key(id, &props), None);
        }
    }
}
