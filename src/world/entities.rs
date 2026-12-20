//! Read explicitly selected top-level anchors only. Never return free text,
//! UUIDs, player data, commands or raw item components to the Blender bridge.
use super::{bad, name, read_payload, region_dir, File, Nbt, Path, PublicResult, R};
use serde::Serialize;
use std::{ffi::OsString, io};
mod models;

pub const TYPES: [&str; 17] = [
    "item_frame",
    "glow_item_frame",
    "painting",
    "armor_stand",
    "block_display",
    "item_display",
    "text_display",
    "item",
    "cow",
    "pig",
    "sheep",
    "chicken",
    "zombie",
    "skeleton",
    "creeper",
    "spider",
    "enderman",
];
pub const MOB_TYPES: &[&str] = TYPES.split_at(8).1;
pub const LIMIT: usize = 4096;

pub fn valid_types(ids: &[String]) -> bool {
    ids.len() <= TYPES.len()
        && ids
            .iter()
            .enumerate()
            .all(|(i, k)| TYPES.contains(&k.as_str()) && !ids[..i].contains(k))
}

#[derive(Serialize)]
struct Anchor {
    id: String,
    pos: [f64; 3],
    rotation: [f64; 2],
    items: std::collections::BTreeMap<String, String>,
    pose: std::collections::BTreeMap<&'static str, [f64; 3]>,
    visual: Option<String>,
    frame_turns: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<models::Model>,
}

struct Scan {
    models: bool,
    bounds: [i32; 6],
    types: Vec<String>,
    anchors: Vec<Anchor>,
}

fn vector<const N: usize>(p: &mut Nbt<'_>) -> R<[f64; N]> {
    let (kind, n) = p.list()?;
    if n != N || !matches!(kind, 5 | 6) {
        return Err(bad("invalid entity vector"));
    }
    let mut v = [0.; N];
    for x in &mut v {
        *x = if kind == 6 {
            f64::from_be_bytes(p.take(8)?.try_into().unwrap())
        } else {
            f32::from_be_bytes(p.take(4)?.try_into().unwrap()) as f64
        };
        if !x.is_finite() {
            return Err(bad("non-finite entity vector"));
        }
    }
    Ok(v)
}

fn identifier(p: &mut Nbt<'_>) -> R<String> {
    let raw = p.string()?;
    if raw.len() > 160 {
        return Err(bad("oversized entity identifier"));
    }
    name(raw)
}

fn stack(p: &mut Nbt<'_>, slot: &str, a: &mut Anchor) -> R<()> {
    while let Some((t, k)) = p.next_field()? {
        if (t, k) == (8, b"id".as_slice()) {
            if a.items.insert(slot.to_owned(), identifier(p)?).is_some() {
                return Err(bad("duplicate item slot"));
            }
        } else if t == 10 && k == b"components" && a.model.is_some() {
            if let Some(model) = &mut a.model {
                model.components(p, slot)?;
            }
        } else {
            p.skip(t, 0)?;
        }
    }
    Ok(())
}

fn equipment(p: &mut Nbt<'_>, a: &mut Anchor) -> R<()> {
    while let Some((t, k)) = p.next_field()? {
        match (t, k) {
            (10, b"head" | b"chest" | b"legs" | b"feet" | b"mainhand" | b"offhand") => {
                stack(p, std::str::from_utf8(k).unwrap(), a)?;
            }
            _ => p.skip(t, 0)?,
        }
    }
    Ok(())
}

fn pose(p: &mut Nbt<'_>, a: &mut Anchor) -> R<()> {
    while let Some((t, key)) = p.next_field()? {
        let part = match key {
            b"Head" | b"head" => "head",
            b"Body" | b"body" => "body",
            b"LeftArm" | b"left_arm" => "left_arm",
            b"RightArm" | b"right_arm" => "right_arm",
            b"LeftLeg" | b"left_leg" => "left_leg",
            b"RightLeg" | b"right_leg" => "right_leg",
            _ => {
                p.skip(t, 0)?;
                continue;
            }
        };
        if t != 9 {
            return Err(bad("invalid pose vector"));
        }
        let angles = vector::<3>(p)?;
        if angles.iter().any(|v| v.abs() > 1e7) || a.pose.insert(part, angles).is_some() {
            return Err(bad("invalid or duplicate pose"));
        }
    }
    Ok(())
}

fn visual(p: &mut Nbt<'_>, a: &mut Anchor) -> R<()> {
    if a.visual.replace(identifier(p)?).is_some() {
        return Err(bad("duplicate visual identifier"));
    }
    Ok(())
}

impl Scan {
    fn entity(&mut self, p: &mut Nbt<'_>, chunk: [i32; 2]) -> R<()> {
        // Inspect the ID before interpreting any optional fields. Tag order
        // is arbitrary and unselected types may use unrelated mod schemas.
        let start = p.rest;
        let mut id = None;
        while let Some((t, k)) = p.next_field()? {
            match (t, k) {
                (8, b"id") if id.is_none() => id = Some(identifier(p)?),
                (_, b"id") => return Err(bad("invalid entity id")),
                _ => p.skip(t, 0)?,
            }
        }
        let Some(id) = id else {
            return Err(bad("missing entity id"));
        };
        if !id
            .strip_prefix("minecraft:")
            .is_some_and(|s| self.types.iter().any(|k| k == s))
        {
            return Ok(());
        }
        let mut fields = Nbt {
            rest: &start[..start.len() - p.rest.len()],
            budget: 100_000,
        };
        let mut a = Anchor {
            id,
            pos: [0.; 3],
            rotation: [0.; 2],
            items: Default::default(),
            pose: Default::default(),
            visual: None,
            frame_turns: None,
            model: self.models.then(models::Model::default),
        };
        let mut position = false;
        let mut rotation = false;
        while let Some((t, k)) = fields.next_field()? {
            match (t, k) {
                (9, b"Pos" | b"pos") if !position => {
                    a.pos = vector(&mut fields)?;
                    position = true;
                }
                (9, b"Rotation" | b"rotation") if !rotation => {
                    a.rotation = vector(&mut fields)?;
                    rotation = true;
                }
                (_, b"Pos" | b"pos" | b"Rotation" | b"rotation") => {
                    return Err(bad("invalid or duplicate entity vector"))
                }
                (10, b"Item" | b"item") => stack(&mut fields, "item", &mut a)?,
                (10, b"equipment") => equipment(&mut fields, &mut a)?,
                (10, b"Pose" | b"pose") if a.id == "minecraft:armor_stand" => {
                    pose(&mut fields, &mut a)?
                }
                (8, b"variant" | b"Motive") if a.id == "minecraft:painting" => {
                    visual(&mut fields, &mut a)?
                }
                (10, b"block_state") if a.id == "minecraft:block_display" => {
                    while let Some((tag, key)) = fields.next_field()? {
                        match (tag, key) {
                            (8, b"Name" | b"name") => visual(&mut fields, &mut a)?,
                            (10, b"Properties" | b"properties") if a.model.is_some() => {
                                if let Some(model) = &mut a.model {
                                    model.properties(&mut fields)?;
                                }
                            }
                            _ => fields.skip(tag, 0)?,
                        }
                    }
                }
                (1, b"ItemRotation" | b"item_rotation")
                    if matches!(
                        a.id.as_str(),
                        "minecraft:item_frame" | "minecraft:glow_item_frame"
                    ) =>
                {
                    let turns = fields.u8()?;
                    if turns > 7 || a.frame_turns.replace(turns).is_some() {
                        return Err(bad("invalid item frame rotation"));
                    }
                }
                (9, b"ArmorItems" | b"HandItems") => {
                    let slots: &[&str] = if k == b"ArmorItems" {
                        &["feet", "legs", "chest", "head"]
                    } else {
                        &["mainhand", "offhand"]
                    };
                    let (kind, n) = fields.list()?;
                    if n != 0 && (kind != 10 || n != slots.len()) {
                        return Err(bad("invalid equipment list"));
                    }
                    for slot in &slots[..n] {
                        stack(&mut fields, slot, &mut a)?;
                    }
                }
                _ => match &mut a.model {
                    Some(model) => model.read(&mut fields, t, k, &a.id)?,
                    None => fields.skip(t, 0)?,
                },
            }
        }
        if !position
            || a.rotation.iter().any(|x| x.abs() > 1e7)
            || [a.pos[0], a.pos[2]].map(|x| (x / 16.).floor()) != chunk.map(f64::from)
        {
            return Err(bad("entity position or rotation outside storage bounds"));
        }
        if (0..3)
            .all(|i| a.pos[i] >= self.bounds[i] as f64 && a.pos[i] < self.bounds[i + 3] as f64 + 1.)
        {
            if self.models && self.anchors.len() >= 1024 {
                return Err(bad("more than 1024 models, reduce the selection"));
            }
            if self.anchors.len() >= LIMIT {
                return Err(bad("more than 4096 anchors, reduce the selection"));
            }
            self.anchors.push(a);
        }
        Ok(())
    }

    fn decode(&mut self, bytes: &[u8], chunk: [i32; 2]) -> R<()> {
        let mut p = Nbt {
            rest: bytes,
            budget: 1_000_000,
        };
        if p.u8()? != 10 {
            return Err(bad("missing entity chunk root"));
        }
        p.string()?;
        let (mut position, mut list) = (false, false);
        while let Some((t, k)) = p.next_field()? {
            match (t, k) {
                (11, b"Position" | b"position") if !position => {
                    if p.length()? != 2 || [p.i32()?, p.i32()?] != chunk {
                        return Err(bad("wrong entity chunk"));
                    }
                    position = true;
                }
                (9, b"Entities" | b"entities") if !list => {
                    let (kind, n) = p.list()?;
                    if n > 16384 || (n > 0 && kind != 10) {
                        return Err(bad("invalid entity list"));
                    }
                    for _ in 0..n {
                        self.entity(&mut p, chunk)?;
                    }
                    list = true;
                }
                (_, b"Position" | b"position" | b"Entities" | b"entities") => {
                    return Err(bad("invalid entity chunk fields"))
                }
                _ => p.skip(t, 0)?,
            }
        }
        if !position || !list || !p.rest.is_empty() {
            return Err(bad("incomplete or trailing entity data"));
        }
        Ok(())
    }
}

pub fn run(args: &[OsString]) -> PublicResult<()> {
    let models = args.len() == 10 && args[9] == "--models";
    if args.len() != 9 && !models {
        return Err("expected world, six block bounds and entity types".into());
    }
    let mut bounds = [0i32; 6];
    for (x, arg) in bounds.iter_mut().zip(&args[2..8]) {
        *x = arg.to_str().ok_or("invalid bound")?.parse()?;
    }
    let types: Vec<_> = args[8]
        .to_str()
        .ok_or("invalid entity types")?
        .split(',')
        .map(String::from)
        .collect();
    if !valid_types(&types)
        || bounds
            .iter()
            .any(|x| !(-30_000_000..30_000_000).contains(x))
        || (0..3).any(|i| bounds[i] > bounds[i + 3])
    {
        return Err("invalid entity selection".into());
    }
    let [x0, _, z0, x1, _, z1] = bounds.map(|x| x.div_euclid(16));
    if (x1 - x0 + 1) as u64 * (z1 - z0 + 1) as u64 > crate::blocks::compact::MAX_CHUNKS {
        return Err("entity selection too large".into());
    }
    let region = region_dir(Path::new(&args[1]))?;
    if !region.ends_with("region") {
        return Err("expected a standard region folder for entity lookup".into());
    }
    let dir = region.with_file_name("entities");
    let mut scan = Scan {
        models,
        bounds,
        types,
        anchors: vec![],
    };
    for z in z0..=z1 {
        for x in x0..=x1 {
            let path = dir.join(format!("r.{}.{}.mca", x.div_euclid(32), z.div_euclid(32)));
            let mut f = match File::open(path) {
                Ok(f) => f,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            if let Some(bytes) = read_payload(&mut f, &dir, x, z)? {
                scan.decode(&bytes, [x, z])?;
            }
        }
    }
    serde_json::to_writer(io::stdout().lock(), &scan.anchors)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allow_list_is_explicit_and_nonrepeating() {
        assert!(valid_types(&[]));
        assert!(valid_types(&TYPES.map(String::from)));
        assert_eq!(MOB_TYPES.len(), 9);
        assert!(MOB_TYPES.iter().all(|id| TYPES.contains(id)));
        assert!(!valid_types(&["painting".into(), "painting".into()]));
        assert!(!valid_types(&["player".into()]));
        assert!(!valid_types(&["../item".into()]));
    }

    #[test]
    fn entity_tags_reach_visible_anchors_only() {
        // One selected cow at the origin with a legacy age and a variant
        // written before its entity ID, as in arbitrarily ordered compounds.
        let entity =
            b"\x03\0\x03Age\xff\xff\xff\xff\x08\0\x07variant\0\x04cold\x09\0\x03Pos\x06\0\0\0\x03";
        let mut bytes = entity.to_vec();
        bytes.extend([0; 24]);
        bytes.extend(b"\x08\0\x02id\0\x0dminecraft:cow\0");
        let read = |models| {
            let mut scan = Scan {
                models,
                bounds: [0; 6],
                types: vec!["cow".into()],
                anchors: vec![],
            };
            let mut p = Nbt {
                rest: &bytes,
                budget: 100,
            };
            scan.entity(&mut p, [0, 0]).unwrap();
            assert!(p.rest.is_empty());
            serde_json::to_value(&scan.anchors).unwrap()
        };
        assert_eq!(
            read(true)[0]["model"]["mob"],
            serde_json::json!({"baby": true, "variant":"minecraft:cold"})
        );
        assert!(read(false)[0].get("model").is_none());
    }

    #[test]
    fn invalid_vectors_and_chunk_identity_stop_the_scan() {
        for value in [f64::INFINITY, f64::NAN] {
            let mut raw = vec![6, 0, 0, 0, 1];
            raw.extend(value.to_be_bytes());
            assert!(vector::<1>(&mut Nbt {
                rest: &raw,
                budget: 32
            })
            .is_err());
        }
        let mut scan = Scan {
            models: false,
            bounds: [0; 6],
            types: vec!["item".into()],
            anchors: vec![],
        };
        let data =
            b"\x0a\0\0\x0b\0\x08Position\0\0\0\x02\0\0\0\0\0\0\0\0\x09\0\x08Entities\x0a\0\0\0\0\0";
        assert!(scan.decode(data, [0, 0]).is_ok());
        assert!(scan.decode(data, [1, 0]).is_err());
        for n in 0..data.len() {
            assert!(scan.decode(&data[..n], [0, 0]).is_err());
        }
    }
}
