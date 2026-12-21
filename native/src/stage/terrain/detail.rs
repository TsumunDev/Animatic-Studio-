//! Conservative signatures for the axis-aligned Java 26.3 variants.
use super::fences::ExpectedFaces;

fn crop(id: &str, age: &str) -> bool {
    matches!(
        (id, age.as_bytes()),
        (
            "minecraft:wheat" | "minecraft:carrots" | "minecraft:potatoes",
            [b'0'..=b'7']
        ) | ("minecraft:beetroots", [b'0'..=b'3'])
    )
}

pub(super) fn key(id: &str, props: &[(String, String)]) -> Option<String> {
    match props {
        [] if matches!(id, "minecraft:torch" | "minecraft:soul_torch") => {
            return Some(format!("{id}/standing"));
        }
        [(k, v)]
            if (k == "age" && crop(id, v))
                || (id == "minecraft:redstone_lamp"
                    && k == "lit"
                    && matches!(v.as_str(), "true" | "false")) =>
        {
            return Some(format!("{id}/{v}"));
        }
        _ => {}
    }
    if !id.starts_with("minecraft:") || !id.ends_with("_fence_gate") || id.len() > 90 {
        return None;
    }
    let (mut direction, mut embedded, mut open, mut powered) = (None, None, None, false);
    for (k, v) in props {
        match (k.as_str(), v.as_str()) {
            ("facing", d @ ("north" | "east" | "south" | "west")) if direction.is_none() => {
                direction = Some(d)
            }
            ("in_wall", b @ ("true" | "false")) if embedded.is_none() => embedded = Some(b),
            ("open", b @ ("true" | "false")) if open.is_none() => open = Some(b),
            ("powered", "true" | "false") if !powered => powered = true,
            _ => return None,
        }
    }
    Some(format!("{id}/{}/{}/{}", direction?, embedded?, open?))
}

pub(super) fn geometry(key: &str) -> Option<(usize, ExpectedFaces)> {
    let (id, variant) = key.split_once('/')?;
    let mut faces = Vec::new();
    let mut cuboid = |bounds: [[i16; 2]; 3], axes: u8| {
        let bounds = bounds.map(|pair| pair.map(|v| f32::from(v) / 16.));
        for side in 0..6 {
            if axes & (1 << (side / 2)) != 0 {
                faces.push((side, bounds));
            }
        }
    };
    if crop(id, variant) {
        for p in [4, 12] {
            cuboid([[p, p], [-1, 15], [0, 16]], 1);
            cuboid([[0, 16], [-1, 15], [p, p]], 4);
        }
    } else if matches!(id, "minecraft:torch" | "minecraft:soul_torch") && variant == "standing" {
        cuboid([[7, 9], [0, 10], [7, 9]], 7);
    } else if id == "minecraft:redstone_lamp" && matches!(variant, "true" | "false") {
        cuboid([[0, 16]; 3], 7);
    } else if id.ends_with("_fence_gate") {
        let mut components = variant.split('/');
        let facing = components.next()?;
        let lower = match components.next()? {
            "true" => 3,
            "false" => 0,
            _ => return None,
        };
        let open = components.next()?.parse::<bool>().ok()?;
        if components.next().is_some() || !matches!(facing, "south" | "north" | "west" | "east") {
            return None;
        }
        let swap = matches!(facing, "east" | "west");
        let mut add = |x, y: [i16; 2], mut z: [i16; 2], rail: bool| {
            let y = y.map(|v| v - lower);
            if matches!(facing, "north" | "west") {
                z = [16 - z[1], 16 - z[0]];
            }
            let bounds = if swap { [z, y, x] } else { [x, y, z] };
            cuboid(
                bounds,
                if !rail {
                    7
                } else if open != swap {
                    3
                } else {
                    6
                },
            );
        };
        for x in [[0, 2], [14, 16]] {
            add(x, [5, 16], [7, 9], false);
            if open {
                add(x, [6, 15], [13, 15], false);
                for y in [[6, 9], [12, 15]] {
                    add(x, y, [9, 13], true);
                }
            }
        }
        if !open {
            for x in [[6, 8], [8, 10]] {
                add(x, [6, 15], [7, 9], false);
            }
            for x in [[2, 6], [10, 14]] {
                for y in [[6, 9], [12, 15]] {
                    add(x, y, [7, 9], true);
                }
            }
        }
        // The bamboo template omits both interior faces where the leaves meet.
        if id == "minecraft:bamboo_fence_gate" && !open {
            let axis = if swap { 2 } else { 0 };
            faces.retain(|(side, bounds)| *side / 2 != axis || bounds[axis][*side % 2] != 0.5);
        }
    } else {
        return None;
    }
    Some((1, faces))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gates_preserve_the_opening_in_all_rotations() {
        for facing in ["east", "west", "north", "south"] {
            for wall in ["true", "false"] {
                for open in ["true", "false"] {
                    let props = [
                        ("facing", facing),
                        ("open", open),
                        ("in_wall", wall),
                        ("powered", "false"),
                    ]
                    .map(|(k, v)| (k.into(), v.into()));
                    let id = key("minecraft:oak_fence_gate", &props).unwrap();
                    let (_, faces) = geometry(&id).unwrap();
                    assert_eq!(faces.len(), 40);
                    let axis = if matches!(facing, "east" | "west") {
                        2
                    } else {
                        0
                    };
                    assert_eq!(
                        faces
                            .iter()
                            .any(|(_, b)| b[axis][0] <= 0.5 && b[axis][1] >= 0.5),
                        open == "false"
                    );
                    assert!(key("minecraft:oak_fence_gate", &props[..2]).is_none());
                }
            }
        }
        assert!(geometry("minecraft:wheat/8").is_none());
        assert!(geometry("minecraft:beetroots/4").is_none());
    }
}
