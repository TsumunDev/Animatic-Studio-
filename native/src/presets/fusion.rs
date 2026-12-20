//! Texture IDs are data, never paths. Keep the whole exception list atomic.
use super::{Map, Preset, Value};

pub(crate) fn exceptions(raw: &str) -> Result<Vec<String>, String> {
    let ids: Vec<_> = raw
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .collect();
    if raw.len() > 4096 || ids.len() > 64 {
        return Err("Maximum de 64 textures et 4 096 octets.".into());
    }
    ids.into_iter()
        .map(|id| {
            let valid = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c);
            if id.len() <= 192
                && let Some((ns, name)) = id.split_once(':')
                && !ns.is_empty()
                && ns.chars().all(valid)
                && name
                    .split('/')
                    .all(|part| !matches!(part, "" | "." | "..") && part.chars().all(valid))
            {
                Ok(id.to_owned())
            } else {
                Err("Texture invalide. Format attendu minecraft:block/stone".into())
            }
        })
        .collect()
}

pub(super) fn read(root: &Map<String, Value>, preset: &mut Preset, warnings: &mut Vec<String>) {
    let mut enabled = None;
    for name in ["runOptimiser", "runOptimisers", "runFaceOptimiser"] {
        if let Some(value) = root.get(name) {
            if let Some(v) = value.as_bool() {
                enabled = Some(enabled.unwrap_or(true) && v);
            } else {
                warnings.push(format!("Option {name} invalide, ignorée."));
            }
        }
    }
    preset.face_fusion = enabled;
    if root.contains_key("runOptimiser") || root.contains_key("runOptimisers") {
        warnings.push("Le commutateur global désactive aussi le partitionnement pour les rayons. Les instances restent indépendantes.".into());
    }
    if let Some(value) = root.get("noFaceOptimisation") {
        let parsed = value.as_array().filter(|a| a.len() <= 64).and_then(|a| {
            let list = a.iter().map(Value::as_str).collect::<Option<Vec<_>>>()?;
            let tokens = exceptions(&list.join(",")).ok()?;
            (tokens == list).then_some(tokens)
        });
        if let Some(ids) = parsed {
            preset.no_fusion = Some(ids);
        } else {
            warnings.push("Liste noFaceOptimisation invalide, aucune exception importée.".into());
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texture_filters_are_exact_and_bounded() {
        let items=super::super::parse(br#"{"settings":{"runOptimiser":false,"runFaceOptimiser":true,"noFaceOptimisation":["minecraft:block/grass_block_top"]}}"#).unwrap();
        let p = &items[0].loaded.preset;
        assert_eq!(p.face_fusion, Some(false));
        assert_eq!(p.ray_partition, Some(false));
        assert_eq!(
            p.no_fusion.as_ref().unwrap(),
            &["minecraft:block/grass_block_top"]
        );
        for id in ["a:../x", "a:/x", "a:", ":x", "x", "a:a;b", "a:a:b"] {
            assert!(exceptions(id).is_err());
        }
        assert!(exceptions(&"a:b,".repeat(65)).is_err());
        let bad = super::super::parse(br#"{"noFaceOptimisation":["a:b","a:b,a:c"]}"#).unwrap();
        assert!(bad[0].loaded.preset.no_fusion.is_none());
        assert!(!bad[0].loaded.warnings.is_empty());
    }
}
