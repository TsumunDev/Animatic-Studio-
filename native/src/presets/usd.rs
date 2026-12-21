//! Read data only. No path in a USD manifest is a launch or load request.
use super::{Format, LoadedPreset, Map, NamedPreset, Preset, Value, Visual, validate};

pub(super) fn restore(root: &Map<String, Value>) -> Result<NamedPreset, String> {
    let scene = root
        .get("scene")
        .and_then(Value::as_object)
        .ok_or("Scène USD absente.")?;
    let replay = scene
        .get("geonexis_replay")
        .and_then(Value::as_str)
        .filter(|s| s.len() <= 8192)
        .ok_or(
            "Cette scène ne contient pas les options de reprise. Réexporte avec Animatic Studio 0.9.2.",
        )?;
    let mut preset: Preset =
        serde_json::from_str(replay).map_err(|_| "Réglages de reprise USD illisibles.")?;
    let origin: [i32; 3] = serde_json::from_value(
        scene
            .get("geonexis_world_origin_xyz")
            .ok_or("Origine absente.")?
            .clone(),
    )
    .map_err(|_| "Origine USD invalide.")?;
    if preset.format != Some(Format::Blend)
        || preset.visual != Some(Visual::Textured)
        || preset.compact != Some(true)
        || preset.bounds.is_none()
        || preset.tile_side.is_none()
        || preset.foreground.is_none()
        || preset.focus == Some(true) && preset.foreground.as_ref().is_none_or(Vec::is_empty)
        || preset.crop_y != Some(preset.y_bounds.is_some())
        || scene.get("geonexis_bounds_chunks") != Some(&serde_json::json!(preset.bounds))
        || scene
            .get("geonexis_bounds_blocks_xz")
            .unwrap_or(&Value::Null)
            != &serde_json::json!(preset.block_bounds)
        || scene.get("geonexis_y_range").unwrap_or(&Value::Null)
            != &serde_json::json!(preset.y_bounds)
        || scene.get("geonexis_sector_chunks") != Some(&serde_json::json!(preset.tile_side))
    {
        return Err("Le cadre de reprise diffère de la scène USD.".into());
    }
    let rules = scene
        .get("geonexis_rules")
        .map(|v| v.as_str().ok_or("Règles USD invalides."))
        .transpose()?;
    preset.filters = Some(crate::filters::Filters::restore(origin, rules)?);
    preset.appearance = Some(match scene.get("geonexis_appearance") {
        None => Default::default(),
        Some(v) => serde_json::from_str(v.as_str().ok_or("Apparence USD invalide.")?)
            .map_err(|_| "Apparence USD inconnue.")?,
    });
    validate(&preset)?;
    Ok(NamedPreset{name:"Animatic Studio · reprise USD".into(),loaded:LoadedPreset{
        preset,warnings:vec!["Vérifie le monde, le JAR et l’ordre des packs. Aucun chemin externe n’est importé.".into()]
    }})
}

#[test]
fn rejects_mismatched_cuts_and_invalid_rules() {
    let mut p = super::parse(include_bytes!("../../../fixtures/gallery.json"))
        .unwrap()
        .remove(0)
        .loaded
        .preset;
    p.foreground = Some(vec![]);
    let mut manifest = serde_json::json!({"schema":"geonexis-usd-v1","scene":{
        "geonexis_replay":serde_json::to_string(&p).unwrap(),
        "geonexis_world_origin_xyz":[0,1,0],"geonexis_bounds_chunks":p.bounds,
        "geonexis_bounds_blocks_xz":p.block_bounds,"geonexis_y_range":p.y_bounds,
        "geonexis_sector_chunks":1,"geonexis_rules":"groups:leaves;except:oak_leaves;split:fern,poppy;box:-1,0,-1,1,5,1;air"
    }});
    let read = |v: &Value| super::parse(v.to_string().as_bytes());
    let preset = read(&manifest).unwrap().remove(0).loaded.preset;
    assert_eq!(
        preset.filters.unwrap().encode(true).unwrap().unwrap(),
        manifest["scene"]["geonexis_rules"]
    );
    manifest["scene"]["geonexis_bounds_chunks"][0] = Value::from(-3);
    assert!(read(&manifest).is_err());
    manifest["scene"]["geonexis_bounds_chunks"][0] = Value::from(-1);
    manifest["scene"]["geonexis_rules"] = Value::from("unknown:xyz");
    assert!(read(&manifest).is_err());
}
