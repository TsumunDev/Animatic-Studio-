//! Additional bounded model data for visible exports. Never resolve paths here.
use super::{bad, vector, Nbt, R};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Default, Serialize)]
pub(super) struct Model {
    state: BTreeMap<String, String>,
    flags: BTreeMap<&'static str, bool>,
    dyes: BTreeMap<String, u32>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    trims: BTreeMap<String, [String; 2]>,
    transform: Option<Transform>,
    #[serde(skip_serializing_if = "Mob::is_empty")]
    mob: Mob,
}

#[derive(Default, Serialize)]
struct Mob {
    #[serde(skip_serializing_if = "Option::is_none")]
    baby: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variant: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sheared: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<u8>,
}

impl Mob {
    fn is_empty(&self) -> bool {
        self.baby.is_none()
            && self.variant.is_none()
            && self.sheared.is_none()
            && self.color.is_none()
    }

    fn read(&mut self, p: &mut Nbt<'_>, t: u8, k: &[u8], id: &str) -> R<bool> {
        let animal = matches!(
            id,
            "minecraft:cow" | "minecraft:pig" | "minecraft:chicken" | "minecraft:sheep"
        );
        match k {
            b"Age" | b"age" if animal => {
                if t != 3 || self.baby.replace(p.i32()? < 0).is_some() {
                    return Err(bad("invalid or duplicate mob age"));
                }
            }
            b"IsBaby" | b"is_baby" if id == "minecraft:zombie" => {
                if self.baby.replace(read_flag(p, t)?).is_some() {
                    return Err(bad("duplicate baby flag"));
                }
            }
            b"variant" | b"Variant" if animal && id != "minecraft:sheep" => {
                if t != 8 {
                    return Err(bad("expected mob variant resource identifier"));
                }
                let variant = super::identifier(p)?;
                let path = variant.split_once(':').unwrap().1;
                if path.split('/').any(|s| matches!(s, "" | "." | ".."))
                    || self.variant.replace(variant).is_some()
                {
                    return Err(bad("invalid or duplicate mob variant"));
                }
            }
            b"Sheared" | b"sheared" if id == "minecraft:sheep" => {
                if self.sheared.replace(read_flag(p, t)?).is_some() {
                    return Err(bad("duplicate sheared flag"));
                }
            }
            b"Color" | b"color" if id == "minecraft:sheep" => {
                // The Java save uses the legacy dye index. NBT tools can store
                // the same numeric value as an Int.
                let color = match t {
                    1 => i32::from(p.u8()?),
                    3 => p.i32()?,
                    _ => return Err(bad("invalid sheep color tag")),
                };
                if !(0..=15).contains(&color) || self.color.replace(color as u8).is_some() {
                    return Err(bad("invalid or duplicate sheep color"));
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

fn read_flag(p: &mut Nbt<'_>, t: u8) -> R<bool> {
    if t != 1 {
        return Err(bad("expected entity flag byte"));
    }
    match p.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(bad("invalid entity flag")),
    }
}

#[derive(Default, Serialize)]
struct Transform {
    translation: Option<[f64; 3]>,
    scale: Option<[f64; 3]>,
    left_rotation: Option<[f64; 4]>,
    right_rotation: Option<[f64; 4]>,
    matrix: Option<[f64; 16]>,
}

fn checked<const N: usize>(p: &mut Nbt<'_>, dst: &mut Option<[f64; N]>, max: f64) -> R<()> {
    let v = vector::<N>(p)?;
    if v.iter().any(|a| a.abs() > max) || dst.replace(v).is_some() {
        return Err(bad("invalid display transformation"));
    }
    Ok(())
}

fn transform(p: &mut Nbt<'_>, t: u8) -> R<Transform> {
    let mut result = Transform::default();
    match t {
        9 => checked(p, &mut result.matrix, 4096.)?,
        10 => {
            while let Some((kind, field)) = p.next_field()? {
                match (kind, field) {
                    (9, b"translation") => checked(p, &mut result.translation, 4096.)?,
                    (9, b"scale") => checked(p, &mut result.scale, 256.)?,
                    (9, b"left_rotation") => checked(p, &mut result.left_rotation, 2.)?,
                    (9, b"right_rotation") => checked(p, &mut result.right_rotation, 2.)?,
                    (_, b"translation" | b"scale" | b"left_rotation" | b"right_rotation") => {
                        return Err(bad("unsupported display component"))
                    }
                    _ => p.skip(kind, 0)?,
                }
            }
        }
        _ => return Err(bad("invalid display transform tag")),
    }
    Ok(result)
}

fn token(s: &[u8]) -> R<String> {
    if s.is_empty()
        || s.len() > 48
        || !s
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
    {
        return Err(bad("invalid display block property"));
    }
    Ok(String::from_utf8(s.to_vec()).unwrap())
}

impl Model {
    pub(super) fn components(&mut self, p: &mut Nbt<'_>, slot: &str) -> R<()> {
        let mut dye = |rgb: i32| -> R<()> {
            if self
                .dyes
                .insert(slot.to_owned(), rgb as u32 & 0x00ff_ffff)
                .is_some()
            {
                return Err(bad("duplicate equipment color"));
            }
            Ok(())
        };
        while let Some((kind, field)) = p.next_field()? {
            match (kind, field) {
                (10, b"minecraft:trim" | b"trim")
                    if matches!(slot, "head" | "chest" | "legs" | "feet") =>
                {
                    let mut pattern = None;
                    let mut material = None;
                    while let Some((t, k)) = p.next_field()? {
                        match (t, k) {
                            (8, b"pattern") if pattern.is_none() => {
                                pattern = Some(super::identifier(p)?)
                            }
                            (8, b"material") if material.is_none() => {
                                material = Some(super::identifier(p)?)
                            }
                            (8, b"pattern" | b"material") => {
                                return Err(bad("duplicate trim field"))
                            }
                            _ => p.skip(t, 0)?,
                        }
                    }
                    if let (Some(pattern), Some(material)) = (pattern, material) {
                        if self
                            .trims
                            .insert(slot.to_owned(), [pattern, material])
                            .is_some()
                        {
                            return Err(bad("duplicate equipment trim"));
                        }
                    }
                }
                (3, b"minecraft:dyed_color" | b"dyed_color") => dye(p.i32()?)?,
                (10, b"minecraft:dyed_color" | b"dyed_color") => {
                    while let Some((t, k)) = p.next_field()? {
                        match (t, k) {
                            (3, b"rgb") => dye(p.i32()?)?,
                            _ => p.skip(t, 0)?,
                        }
                    }
                }
                _ => p.skip(kind, 0)?,
            }
        }
        Ok(())
    }

    pub(super) fn properties(&mut self, p: &mut Nbt<'_>) -> R<()> {
        while let Some((kind, field)) = p.next_field()? {
            if kind != 8
                || self.state.len() >= 16
                || self
                    .state
                    .insert(token(field)?, token(p.string()?)?)
                    .is_some()
            {
                return Err(bad("duplicate or oversized display properties"));
            }
        }
        Ok(())
    }

    pub(super) fn read(&mut self, p: &mut Nbt<'_>, t: u8, k: &[u8], id: &str) -> R<()> {
        let flag = match k {
            b"Small" | b"small" => "small",
            b"Invisible" | b"invisible" => "invisible",
            b"ShowArms" | b"show_arms" => "show_arms",
            b"NoBasePlate" | b"no_base_plate" => "no_base_plate",
            b"Marker" | b"marker" => "marker",
            b"transformation" if id.ends_with("_display") => {
                if self.transform.replace(transform(p, t)?).is_some() {
                    return Err(bad("duplicate display transform"));
                }
                return Ok(());
            }
            _ if self.mob.read(p, t, k, id)? => return Ok(()),
            _ => return p.skip(t, 0),
        };
        if self.flags.insert(flag, read_flag(p, t)?).is_some() {
            return Err(bad("duplicate entity flag"));
        }
        Ok(())
    }
}

#[test]
fn limits_and_duplicate_flags() {
    let mut m = Model::default();
    let mut p = Nbt {
        rest: &[1, 0, 2],
        budget: 100,
    };
    m.read(&mut p, 1, b"Small", "minecraft:armor_stand")
        .unwrap();
    assert!(m
        .read(&mut p, 1, b"small", "minecraft:armor_stand")
        .is_err());
    assert!(m
        .read(&mut p, 1, b"Invisible", "minecraft:armor_stand")
        .is_err());
    assert!(token(b"../bad").is_err());
    assert!(token(&[b'a'; 49]).is_err());
    let mut v = vec![5, 0, 0, 0, 3];
    v.extend(257f32.to_be_bytes());
    v.extend([0; 8]);
    let mut input = Nbt {
        rest: &v,
        budget: 100,
    };
    assert!(checked::<3>(&mut input, &mut None, 256.).is_err());
}

#[test]
fn mob_appearance_is_optional_bounded_and_species_specific() {
    let mut model = Model::default();
    assert!(serde_json::to_value(&model).unwrap().get("mob").is_none());
    let mut fields = Nbt {
        rest: b"\xff\xff\xff\xff\0\x04cold",
        budget: 100,
    };
    model.read(&mut fields, 3, b"Age", "minecraft:cow").unwrap();
    model
        .read(&mut fields, 8, b"variant", "minecraft:cow")
        .unwrap();
    assert_eq!(
        serde_json::to_value(&model).unwrap()["mob"],
        serde_json::json!({"baby": true, "variant": "minecraft:cold"})
    );
    let mut fields = Nbt {
        rest: &[15, 1, 0],
        budget: 100,
    };
    let mut sheep = Model::default();
    sheep
        .read(&mut fields, 1, b"Color", "minecraft:sheep")
        .unwrap();
    sheep
        .read(&mut fields, 1, b"Sheared", "minecraft:sheep")
        .unwrap();
    assert_eq!(
        serde_json::to_value(&sheep).unwrap()["mob"],
        serde_json::json!({"color":15,"sheared":true})
    );
    assert!(sheep
        .read(&mut fields, 1, b"color", "minecraft:sheep")
        .is_err());

    let mut fields = Nbt {
        rest: &[1, 16, 2, 0],
        budget: 100,
    };
    let mut zombie = Model::default();
    zombie
        .read(&mut fields, 1, b"IsBaby", "minecraft:zombie")
        .unwrap();
    zombie
        .read(&mut fields, 1, b"Color", "minecraft:zombie")
        .unwrap();
    assert_eq!(
        serde_json::to_value(&zombie).unwrap()["mob"],
        serde_json::json!({"baby":true})
    );
    assert!(Model::default()
        .read(
            &mut Nbt {
                rest: &[16],
                budget: 32
            },
            1,
            b"color",
            "minecraft:sheep"
        )
        .is_err());
    assert!(Model::default()
        .read(&mut fields, 1, b"Sheared", "minecraft:sheep")
        .is_err());
    assert!(Model::default()
        .read(&mut fields, 1, b"Age", "minecraft:pig")
        .is_err());
    assert!(Model::default()
        .read(
            &mut Nbt {
                rest: b"\0\x07a:../x/",
                budget: 32
            },
            8,
            b"variant",
            "minecraft:chicken"
        )
        .is_err());
}
