use super::{Map, Value};
use animatic_studio_engine::appearance::Appearance;
const KEYS: &[(&str, &str)] = &[
    ("forceDoubleSidedOnEverything", "double_sided"),
    ("preventZFighting", "prevent_z_fighting"),
    ("maxMaterialNameLength", "max_name"),
    ("biomeBlendRadius", "radius"),
    ("smoothBiomeColors", "smooth"),
    ("randomOffset", "offset_xz"),
    ("randomYOffset", "offset_y"),
    ("removeCavesSearchRadius", "search_radius"),
    ("removeCavesSearchEnergy", "energy"),
    ("removeCavesSurfaceRadius", "surface_radius"),
    ("removeCavesAirCost", "air_cost"),
    ("removeCavesCaveBlockCost", "block_cost"),
    ("vertexColorGamma", "gamma"),
    ("animatedTexturesFrameTimeMultiplier", "speed"),
    ("animationFrameRate", "fps"),
    ("animationStartFrame", "first"),
    ("animationEndFrame", "last"),
    ("exportBlockAnimations", "animate"),
    ("allowBlockAnimations", "animate"),
];
pub(super) fn recognises(m: &Map<String, Value>) -> bool {
    KEYS.iter().any(|(k, _)| m.contains_key(*k))
}
pub(super) fn read(
    root: &Map<String, Value>,
    region: Option<&Map<String, Value>>,
    warnings: &mut Vec<String>,
) -> Option<Appearance> {
    let mut record = Map::new();
    for &(key, dest) in KEYS {
        let Some(v) = region.and_then(|m| m.get(key)).or_else(|| root.get(key)) else {
            continue;
        };
        let value = if dest.starts_with("offset_") {
            let ids = v
                .as_array()
                .and_then(|values| values.iter().map(Value::as_str).collect::<Option<Vec<_>>>());
            match ids {
                Some(ids)
                    if ids.iter().all(|id| !id.contains([',', '#']))
                        && ids.join(",").len() <= 1400 =>
                {
                    Value::String(ids.join(","))
                }
                _ => {
                    warnings.push(format!("Liste {key} non prise en charge."));
                    continue;
                }
            }
        } else if dest == "max_name" && v.as_i64() == Some(-1) {
            Value::from(0)
        } else if matches!(dest, "gamma" | "speed") {
            v.as_f64()
                .filter(|n| n.is_finite() && *n > 0.0)
                .map(|n| Value::from((n * 100.).round() as u64))
                .unwrap_or(Value::Null)
        } else if matches!(dest, "first" | "last" | "fps") {
            v.as_f64()
                .filter(|n| n.fract() == 0. && *n >= 0.)
                .map(|n| Value::from(n as u64))
                .unwrap_or(Value::Null)
        } else {
            v.clone()
        };
        if dest == "animate" && record.get(dest) == Some(&Value::Bool(false)) {
            continue;
        }
        record.insert(dest.into(), value);
        if key.starts_with("removeCaves") {
            record.insert("cave_search".into(), true.into());
        }
        if key.contains("Biome") || key.starts_with("biome") {
            record.insert("biomes".into(), true.into());
        }
    }
    if record.is_empty() {
        return None;
    }
    if record.contains_key("animate") {
        if root.get("allowBlockAnimations") == Some(&Value::Bool(false)) {
            record.insert("animate".into(), false.into());
        }
        warnings.push("Animation adaptée aux textures Java .mcmeta. Les transformations de blocs MiEx ne sont pas importées.".into());
    }
    match serde_json::from_value::<Appearance>(Value::Object(record)) {
        Ok(a) if a.validate().is_ok() => Some(a),
        _ => {
            warnings.push("Groupe de réglages visuels MiEx invalide, ignoré.".into());
            None
        }
    }
}
#[test]
fn import_limits_and_pack_veto() {
    let p=super::parse(br#"{"randomOffset":["short_grass","fern"],"smoothBiomeColors":false,"biomeBlendRadius":6,"removeCavesAirCost":2,"vertexColorGamma":1.5,"allowBlockAnimations":false,"exportBlockAnimations":true,"animationFrameRate":30.0}"#).unwrap();
    let a = p[0].loaded.preset.appearance.as_ref().unwrap();
    assert_eq!(a.offset_xz, "short_grass,fern");
    assert!(a.biomes && !a.smooth && a.cave_search && !a.animate);
    assert_eq!((a.radius, a.air_cost, a.gamma, a.fps), (6, 2, 150, 30));
    assert!(
        super::parse(br#"{"biomeBlendRadius":1000}"#).unwrap()[0]
            .loaded
            .preset
            .appearance
            .is_none()
    );
}
