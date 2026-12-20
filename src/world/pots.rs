//! Retain only the four Java decoration identifiers, never arbitrary item data.
use super::{bad, Nbt, Section, R};
use std::collections::BTreeMap;

pub(super) type Pots = BTreeMap<[i32; 3], [String; 4]>;

pub(super) fn read(p: &mut Nbt<'_>, cx: i32, cz: i32, pots: &mut Pots) -> R<()> {
    let (kind, n) = p.list()?;
    p.charge(n)?;
    for _ in 0..n {
        if kind != 10 {
            p.skip(kind, 1)?;
            continue;
        }
        let mut xyz = [None; 3];
        let mut pot = false;
        let mut patterns = None;
        while let Some((tag, key)) = p.next_field()? {
            match (key, tag) {
                (b"id", 8) => pot = p.string()? == b"minecraft:decorated_pot",
                (b"x", 3) => xyz[0] = Some(p.i32()?),
                (b"y", 3) => xyz[1] = Some(p.i32()?),
                (b"z", 3) => xyz[2] = Some(p.i32()?),
                (b"sherds" | b"shards", 9) => {
                    let (t, len) = p.list()?;
                    p.charge(len)?;
                    if t != 8 || len != 4 {
                        for _ in 0..len {
                            p.skip(t, 2)?;
                        }
                        continue;
                    }
                    let mut sides = <[String; 4]>::default();
                    for side in &mut sides {
                        let raw = p.string()?;
                        if raw.len() <= 96 {
                            if let Ok(name) = std::str::from_utf8(raw) {
                                *side = name.to_owned();
                            }
                        }
                    }
                    patterns = Some(sides);
                }
                _ => p.skip(tag, 2)?,
            }
        }
        if let (true, [Some(x), Some(y), Some(z)], Some(sides)) = (pot, xyz, patterns) {
            if x.div_euclid(16) == cx
                && z.div_euclid(16) == cz
                && (-2048..2048).contains(&y)
                && (pots.len() >= 4096 || pots.insert([x, y, z], sides).is_some())
            {
                return Err(bad("too many or duplicate decorated pots"));
            }
        }
    }
    Ok(())
}

pub(super) fn apply(sections: &mut BTreeMap<i32, Section>, pots: Pots) -> R<()> {
    let mut budget = 4 * 1024 * 1024usize;
    for ([x, y, z], sides) in pots {
        let Some(section) = sections.get_mut(&y.div_euclid(16)) else {
            continue;
        };
        let index = ((y & 15) * 256 + (z & 15) * 16 + (x & 15)) as usize;
        let block = &section.palette[section.indices.get(index).copied().unwrap_or(0) as usize];
        if block.id != "minecraft:decorated_pot" {
            continue;
        }
        budget = budget
            .checked_sub(block.retained_bytes() + 1024)
            .ok_or_else(|| bad("pot state budget exceeded"))?;
        let mut state = block.clone();
        state
            .properties
            .retain(|(key, _)| !key.starts_with("gx_sherd_"));
        for (i, id) in sides.into_iter().enumerate() {
            state.properties.push((format!("gx_sherd_{i}"), id));
        }
        if section.indices.is_empty() {
            section.indices = vec![0; 4096];
        }
        section.indices[index] = section.palette.len() as u16;
        section.palette.push(state);
    }
    Ok(())
}

#[test]
fn negative_positions_and_single_palette() {
    use super::BlockState;
    let mut map = BTreeMap::from([(
        -1,
        Section {
            palette: vec![BlockState {
                id: "minecraft:decorated_pot".into(),
                properties: vec![],
            }],
            indices: vec![],
        },
    )]);
    apply(
        &mut map,
        BTreeMap::from([([-1, -1, -1], ["a", "b", "c", "d"].map(String::from))]),
    )
    .unwrap();
    assert_eq!(map[&-1].indices[4095], 1);
    assert_eq!(map[&-1].indices[4094], 0);
    assert_eq!(map[&-1].palette[1].properties[3].1, "d");
}
