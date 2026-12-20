//! MiEx export regions can be inspected one at a time. Never union them:
//! their origins, exclusion policies and levels of detail may differ.
use super::{MAX_ENTRIES, Map, NamedPreset, Value, read_miex};

pub(super) fn choices(root: &Map<String, Value>) -> Result<Vec<NamedPreset>, String> {
    let Some(regions) = root
        .get("exportRegions")
        .and_then(Value::as_object)
        .filter(|m| m.len() > 1)
    else {
        return Ok(vec![NamedPreset {
            name: "MiEx".into(),
            loaded: read_miex(root),
        }]);
    };
    if regions.len() > MAX_ENTRIES {
        return Err("Trop de régions MiEx (128 maximum).".into());
    }
    let mut settings: Map<_, _> = root
        .iter()
        .filter(|(k, _)| k.as_str() != "exportRegions")
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut choices = Vec::new();
    for (n, (name, region)) in regions.iter().enumerate() {
        if region.is_null() {
            continue;
        }
        if !region.is_object() || region.get("command").is_some() {
            return Err("Région MiEx invalide.".into());
        }
        settings.insert(
            "exportRegions".into(),
            Value::Object(Map::from_iter([(name.clone(), region.clone())])),
        );
        let mut loaded = read_miex(&settings);
        if loaded.preset.bounds.is_none() {
            return Err(format!(
                "Région MiEx {} sans cadre exploitable. Vérifie les bornes, exclusions et secteurs désactivés.",
                n + 1
            ));
        }
        loaded.warnings.insert(0,"Une seule région sera appliquée. Les exclusions entre régions et leur ordre ne sont pas transférés.".into());
        let title: String = name.chars().filter(|c| !c.is_control()).take(96).collect();
        choices.push(NamedPreset {
            name: format!("MiEx {} · {title}", n + 1),
            loaded,
        });
    }
    if choices.is_empty() {
        return Err("Aucune région MiEx.".into());
    }
    Ok(choices)
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    #[test]
    fn named_regions_are_independent_and_bounded() {
        let v = serde_json::json!({"settings":{"chunkSize":2,"exportRegions":{
            "Nord":{"minX":-128,"minZ":0,"maxX":-1,"maxZ":31,"chunkSize":8,"runRaytracingOptimiser":true},
            "Sud":{"minX":0,"minZ":0,"maxX":31,"maxZ":31,"fgChunks":["chunk_1_1"]}
        }}});
        let read = |v: &serde_json::Value| parse(v.to_string().as_bytes());
        let entries = read(&v).unwrap();
        assert_eq!(entries.len(), 2);
        let a = &entries[0].loaded.preset;
        assert_eq!(a.bounds, Some([-8, 0, -1, 1]));
        assert_eq!(a.tile_side, Some(8));
        assert!(a.foreground.is_none());
        assert_eq!(a.ray_partition, Some(true));
        assert_eq!(entries[1].loaded.preset.ray_partition, None);
        assert_eq!(entries[1].loaded.preset.foreground, Some(vec![(0, 0)]));
        let mut bad = v.clone();
        bad["settings"]["exportRegions"]["Nord"]["disabledChunks"] = serde_json::json!([{}]);
        assert!(read(&bad).is_err());
        bad = v;
        bad["settings"]["command"] = "executeFile".into();
        assert!(read(&bad).is_err());
    }
}
