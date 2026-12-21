//! User-selected JSON data only. Loading a preset never opens a world, a pack,
//! or a program. MiEx coverage intentionally includes only compatible settings.
use crate::map::MapQuality;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::Path;

const PRESET_ID: &str = "geonexis-preset-v1";
mod usd;
const MAX_BYTES: u64 = 256 * 1024;
const MAX_ENTRIES: usize = 128;
const CHUNK_MIN: i32 = -1_875_000;
const CHUNK_MAX: i32 = 1_874_999;
const MAX_TILE_SIDE: u8 = 8;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Obj,
    #[default]
    Blend,
    Tiled,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Visual {
    Proxy,
    #[default]
    Textured,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScenePreset {
    Raw,
    #[default]
    Preview,
    Isometric,
}

impl ScenePreset {
    pub fn cli(self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Preview => "preview",
            Self::Isometric => "isometric",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Raw => "Terrain brut",
            Self::Preview => "Aperçu de jour",
            Self::Isometric => "Plan isométrique",
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filters: Option<crate::filters::Filters>,
    pub grid: Option<bool>,
    pub format: Option<Format>,
    pub visual: Option<Visual>,
    pub tile_side: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub foreground: Option<Vec<(i32, i32)>>,
    pub crop_y: Option<bool>,
    pub merge_faces: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compact: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instances: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dense: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entity_types: Vec<String>,
    #[serde(default, skip_serializing_if = "crate::motion::Motion::is_default")]
    pub motion: crate::motion::Motion,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ray_partition: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub appearance: Option<animatic_studio_engine::appearance::Appearance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face_fusion: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_fusion: Option<Vec<String>>,
    pub scene_preset: Option<ScenePreset>,
    pub map_quality: Option<MapQuality>,
    pub tile_workers: Option<u8>,
    pub y_bounds: Option<[i32; 2]>,
    /// Inclusive chunk indices, XZ order: min x/z, max x/z.
    pub bounds: Option<[i32; 4]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_bounds: Option<[i32; 4]>,
}

#[derive(Debug)]
pub struct LoadedPreset {
    pub preset: Preset,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub struct NamedPreset {
    pub name: String,
    pub loaded: LoadedPreset,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    schema: String,
    settings: Preset,
}

fn valid_y([lo, hi]: [i32; 2]) -> bool {
    (-2048..=2047).contains(&lo) && lo <= hi && hi <= 2047
}

fn valid_xz([lo_x, lo_z, hi_x, hi_z]: [i32; 4]) -> bool {
    (CHUNK_MIN..=CHUNK_MAX).contains(&lo_x)
        && (CHUNK_MIN..=CHUNK_MAX).contains(&lo_z)
        && lo_x <= hi_x
        && lo_z <= hi_z
        && hi_x <= CHUNK_MAX
        && hi_z <= CHUNK_MAX
}

fn valid_foreground(p: &Preset, cells: &[(i32, i32)]) -> bool {
    let (Some([lx, lz, hx, hz]), Some(side)) = (p.bounds, p.tile_side) else {
        return false;
    };
    if !valid_xz([lx, lz, hx, hz]) || !(1..=MAX_TILE_SIDE).contains(&side) || cells.len() > 128 {
        return false;
    }
    let side = i32::from(side);
    let mut seen = std::collections::BTreeSet::new();
    cells.iter().all(|&(x, z)| {
        (0..=(hx - lx) / side).contains(&x)
            && (0..=(hz - lz) / side).contains(&z)
            && seen.insert((x, z))
    })
}

fn miex_cell(v: &Value) -> Option<(i32, i32)> {
    let (x, z) = v.as_str()?.strip_prefix("chunk_")?.split_once('_')?;
    let index = |s: &str| s.parse::<i32>().ok()?.checked_sub(1);
    Some((index(x)?, index(z)?))
}

pub(crate) fn validate(preset: &Preset) -> Result<(), String> {
    preset.motion.validate(
        &preset.entity_types,
        preset.appearance.as_ref().unwrap_or(&Default::default()),
    )?;
    if !animatic_studio_engine::world::entities::valid_types(&preset.entity_types) {
        return Err("Types d’entités invalides ou dupliqués.".into());
    }
    if let Some(a) = &preset.appearance {
        a.validate()?;
    }
    if let Some(ids) = &preset.no_fusion
        && &fusion::exceptions(&ids.join(","))? != ids
    {
        return Err("Liste des exceptions de fusion invalide.".into());
    }
    if let Some(f) = &preset.filters {
        f.encode(preset.format != Some(Format::Obj) && preset.visual != Some(Visual::Proxy))?;
    }
    if preset
        .foreground
        .as_ref()
        .is_some_and(|cells| !valid_foreground(preset, cells))
    {
        return Err("Premier plan invalide, dupliqué ou hors du cadre.".into());
    }
    if preset.tile_workers.is_some_and(|n| !(1..=2).contains(&n)) {
        return Err("Le nombre de secteurs parallèles doit être 1 ou 2.".into());
    }
    if preset
        .tile_side
        .is_some_and(|s| !(1..=MAX_TILE_SIDE).contains(&s))
    {
        return Err("La taille d’un secteur doit être comprise entre 1 et 8 chunks.".into());
    }
    if preset.y_bounds.is_some_and(|r| !valid_y(r)) {
        return Err("Les bornes Y du préréglage sont invalides.".into());
    }
    if preset.bounds.is_some_and(|r| !valid_xz(r)) {
        return Err("Les bornes X/Z du préréglage sont invalides.".into());
    }
    if preset.block_bounds.is_some() {
        crate::compact::validate_crop(
            preset.block_bounds,
            preset.bounds.ok_or("Cadre de chunks manquant.")?,
        )?;
    }
    Ok(())
}

pub fn save(path: &Path, preset: &Preset) -> Result<(), String> {
    validate(preset)?;
    let document = Envelope {
        schema: PRESET_ID.into(),
        settings: preset.clone(),
    };
    let mut bytes = serde_json::to_vec_pretty(&document)
        .map_err(|e| format!("Écriture JSON impossible : {e}"))?;
    bytes.push(b'\n');
    publish(path, &bytes)
}

fn publish(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Le préréglage dépasse 256 Kio.".into());
    }
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| {
            if e.kind() == ErrorKind::AlreadyExists {
                "Le fichier existe déjà. Choisis un nouveau nom.".into()
            } else {
                format!("Impossible de créer le préréglage : {e}")
            }
        })?;
    out.write_all(bytes)
        .and_then(|_| out.sync_all())
        .map_err(|e| format!("Préréglage non enregistré : {e}"))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionFile {
    schema: String,
    regions: Vec<Preset>,
}
const REGIONS: &str = "geonexis-regions-v1";

pub fn save_regions(path: &Path, regions: &[Preset]) -> Result<(), String> {
    if !(1..=MAX_ENTRIES).contains(&regions.len()) {
        return Err("Choisis 1 à 128 régions.".into());
    }
    for p in regions {
        validate(p)?;
    }
    let document = RegionFile {
        schema: REGIONS.into(),
        regions: regions.to_vec(),
    };
    publish(
        path,
        &serde_json::to_vec_pretty(&document).map_err(|e| e.to_string())?,
    )
}

pub fn load_all(path: &Path) -> Result<Vec<NamedPreset>, String> {
    let metadata = path
        .metadata()
        .map_err(|e| format!("Préréglage inaccessible : {e}"))?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err("Choisis un fichier JSON de préréglages de 256 Kio au maximum.".into());
    }
    let file = File::open(path).map_err(|e| format!("Préréglage inaccessible : {e}"))?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Préréglage illisible : {e}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Le fichier de préréglages dépasse 256 Kio.".into());
    }
    parse(&bytes)
}

fn parse(bytes: &[u8]) -> Result<Vec<NamedPreset>, String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let value: Value = serde_json::from_slice(bytes).map_err(|e| format!("JSON invalide : {e}"))?;
    let root = value
        .as_object()
        .ok_or("Le préréglage doit être un objet JSON, pas un script.")?;
    if root.get("schema").and_then(Value::as_str) == Some("geonexis-usd-v1") {
        return usd::restore(root).map(|p| vec![p]);
    }
    if root.get("schema").and_then(Value::as_str) == Some(REGIONS) {
        let doc: RegionFile = serde_json::from_value(value).map_err(|e| e.to_string())?;
        if !(1..=MAX_ENTRIES).contains(&doc.regions.len()) {
            return Err("Nombre de régions invalide.".into());
        }
        return doc
            .regions
            .into_iter()
            .enumerate()
            .map(|(i, preset)| {
                validate(&preset)?;
                Ok(NamedPreset {
                    name: format!("Région {}", i + 1),
                    loaded: LoadedPreset {
                        preset,
                        warnings: vec![],
                    },
                })
            })
            .collect();
    }
    if root.get("schema").is_some_and(Value::is_string) {
        let envelope: Envelope = serde_json::from_value(value)
            .map_err(|e| format!("Préréglage Animatic Studio invalide : {e}"))?;
        if envelope.schema != PRESET_ID {
            return Err(
                "Cette version du format de préréglage Animatic Studio est inconnue.".into(),
            );
        }
        validate(&envelope.settings)?;
        return Ok(vec![NamedPreset {
            name: "Animatic Studio".into(),
            loaded: LoadedPreset {
                preset: envelope.settings,
                warnings: Vec::new(),
            },
        }]);
    }
    if root.contains_key("command") && root.get("command").is_some_and(Value::is_string) {
        return Err(
            "Ce JSON contient une commande MiEx, pas un préréglage. Exporte les réglages seuls."
                .into(),
        );
    }
    // CommandGetExportSettings wraps the settings. Never interpret a command
    // envelope or a path embedded in a preset.
    let root = root
        .get("settings")
        .and_then(Value::as_object)
        .filter(|m| m.contains_key("exportRegions") || is_miex_settings(m))
        .unwrap_or(root);
    if root.contains_key("command") {
        return Err("Commande MiEx refusée.".into());
    }
    if is_miex_settings(root) || root.contains_key("exportRegions") {
        return regions::choices(root);
    }
    if root.len() > MAX_ENTRIES {
        return Err("Ce fichier contient trop de préréglages (maximum : 128).".into());
    }
    let options: Vec<_> = root
        .iter()
        .filter_map(|(name, val)| {
            let candidate = val.as_object()?;
            is_miex_settings(candidate).then(|| NamedPreset {
                // Limit display size; do not treat names as path or as instructions.
                name: name.chars().filter(|c| !c.is_control()).take(120).collect(),
                loaded: read_miex(candidate),
            })
        })
        .collect();
    if options.is_empty() {
        return Err("Format inconnu : ouvre un préréglage Animatic Studio, miex_presets.json ou les réglages JSON MiEx.".into());
    }
    Ok(options)
}

mod appearance;
pub(crate) mod fusion;
mod regions;

fn is_miex_settings(map: &Map<String, Value>) -> bool {
    const KEYS: &[&str] = &[
        "chunkSize",
        "resourcePacks",
        "runRaytracingOptimiser",
        "runFaceOptimiser",
        "noFaceOptimisation",
        "runOptimisers",
        "runOptimiser",
        "removeCaves",
        "fillInCaves",
        "onlyIndividualBlocks",
    ];
    appearance::recognises(map)
        || KEYS
            .iter()
            .any(|key| map.get(*key).is_some_and(|v| !v.is_object()))
}

fn integer(map: &Map<String, Value>, key: &str) -> Option<i32> {
    i32::try_from(map.get(key)?.as_i64()?).ok()
}

fn meaningful(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_i64() != Some(0),
    }
}

// MiEx Preset.java / ExportData.java / ExportBounds.java at 631e9fc.
// chunkSize is an edge length in Minecraft chunks; min/max coordinates are
// inclusive blocks, not chunk indices except in the Animatic Studio native schema.
fn read_miex(root: &Map<String, Value>) -> LoadedPreset {
    let mut preset = Preset::default();
    let mut warnings = Vec::new();
    let region = match root.get("exportRegions") {
        None | Some(Value::Null) => None,
        Some(Value::Object(regions)) => {
            let only: Vec<_> = regions
                .values()
                .filter(|region| !region.is_null())
                .collect();
            match only.as_slice() {
                [] => None,
                [one] if one.is_object() => one.as_object(),
                _ => {
                    warnings.push(
                        "Les régions MiEx multiples ou invalides n’ont pas été importées.".into(),
                    );
                    None
                }
            }
        }
        Some(_) => {
            warnings.push("Le format des régions MiEx n’a pas été reconnu.".into());
            None
        }
    };
    if let Some(size) = region
        .and_then(|m| m.get("chunkSize"))
        .or_else(|| root.get("chunkSize"))
    {
        if let Some(side) = size
            .as_u64()
            .and_then(|s| u8::try_from(s).ok())
            .filter(|s| (1..=MAX_TILE_SIDE).contains(s))
        {
            preset.tile_side = Some(side);
        } else {
            warnings.push(
                "Taille des secteurs MiEx non importée : Animatic Studio accepte 1 à 8 chunks par côté."
                    .into(),
            );
        }
    }
    let mut f = crate::filters::Filters::default();
    let mut read_flag = |v: Option<&Value>, name: &str| {
        if let Some(v) = v
            && !v.is_null()
        {
            if let Some(value) = v.as_bool() {
                return value;
            }
            warnings.push(format!("Option MiEx {name} invalide, ignorée."));
        }
        false
    };
    f.hide = read_flag(root.get("removeCaves"), "removeCaves");
    f.fill = read_flag(root.get("fillInCaves"), "fillInCaves");
    f.individual = read_flag(
        region
            .and_then(|m| m.get("onlyIndividualBlocks"))
            .or_else(|| root.get("onlyIndividualBlocks")),
        "onlyIndividualBlocks",
    );
    if f.hide || f.fill {
        warnings.push("Grottes adaptées au masque Animatic Studio. La recherche par énergie est disponible en export compact.".into());
    }
    if f.individual {
        warnings.push(
            "Objets individuels en Blender texturé, 8 192 maximum par fichier source.".into(),
        );
    }
    if let Some(region) = region {
        if region.contains_key("minY") || region.contains_key("maxY") {
            match integer(region, "minY").zip(integer(region, "maxY")) {
                Some((lo, hi)) if valid_y([lo, hi]) => {
                    preset.crop_y = Some(true);
                    preset.y_bounds = Some([lo, hi]);
                }
                _ => warnings.push(
                    "Bornes Y MiEx incomplètes ou hors limites : aucune découpe Y appliquée."
                        .into(),
                ),
            }
        }
        if ["minX", "minZ", "maxX", "maxZ"]
            .iter()
            .any(|k| region.contains_key(*k))
        {
            let bounds = ["minX", "minZ", "maxX", "maxZ"].map(|k| integer(region, k));
            match bounds {
                [Some(lx), Some(lz), Some(hx), Some(hz)] if lx <= hx && lz <= hz => {
                    let chunks = [lx, lz, hx, hz].map(|v| v.div_euclid(16));
                    let aligned = lx.rem_euclid(16) == 0
                        && lz.rem_euclid(16) == 0
                        && hx.rem_euclid(16) == 15
                        && hz.rem_euclid(16) == 15;
                    let excluded = meaningful(region.get("excludeRegions"));
                    let volumes = region
                        .get("excludeRegions")
                        .and_then(Value::as_array)
                        .filter(|a| a.len() <= 16)
                        .and_then(|a| {
                            a.iter()
                                .map(|item| {
                                    let obj = item.as_object()?;
                                    Some([
                                        integer(obj, "minX")?,
                                        integer(obj, "minY")?,
                                        integer(obj, "minZ")?,
                                        integer(obj, "maxX")?,
                                        integer(obj, "maxY")?,
                                        integer(obj, "maxZ")?,
                                    ])
                                })
                                .collect::<Option<Vec<_>>>()
                        });
                    let mut candidate = f.clone();
                    if !aligned {
                        candidate.inside = true;
                        candidate.boxes.push([lx, -2048, lz, hx, 2047, hz]);
                    } else if excluded {
                        candidate.boxes = volumes.unwrap_or_default();
                        candidate.air = region
                            .get("excludeRegionsAsAir")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                    }
                    if valid_xz(chunks)
                        && !meaningful(region.get("disabledChunks"))
                        && (!excluded || aligned && !candidate.boxes.is_empty())
                        && candidate.encode(true).is_ok()
                    {
                        preset.bounds = Some(chunks);
                        f = candidate;
                        if !aligned {
                            warnings.push("Le contour s’affiche en chunks. Un volume intérieur conserve exactement les blocs demandés.".into());
                        }
                    } else {
                        warnings.push(
                            "Cadre ou exclusions incompatibles. Sélection X/Z non appliquée."
                                .into(),
                        );
                    }
                }
                _ => warnings.push("Sélection X/Z MiEx incomplète ou inversée, ignorée.".into()),
            }
        }
        if let Some(raw) = region.get("fgChunks") {
            let cells = raw
                .as_array()
                .filter(|a| a.len() <= 128)
                .and_then(|a| a.iter().map(miex_cell).collect::<Option<Vec<_>>>());
            if let Some(cells) = cells.filter(|c| valid_foreground(&preset, c)) {
                if !cells.is_empty() {
                    preset.format = Some(Format::Tiled);
                }
                preset.foreground = Some(cells);
            } else {
                warnings.push("Premier plan MiEx ignoré. Vérifie le cadre, la taille et les identifiants chunk_X_Z.".into());
            }
        }
        let offsets = ["offsetX", "offsetY", "offsetZ"].map(|k| integer(region, k));
        if let [Some(x), Some(y), Some(z)] = offsets {
            f.origin = Some([x, y, z]);
            if f.encode(true).is_err() {
                f.origin = None;
                warnings.push("Origine MiEx hors limites, ignorée.".into());
            } else {
                preset.format = Some(Format::Blend);
            }
        } else if offsets.iter().any(Option::is_some) {
            warnings.push("Origine MiEx incomplète, ignorée.".into());
        }
        if meaningful(region.get("enableLOD")) {
            warnings.push("LOD MiEx non transféré.".into());
        }
    }
    if f != Default::default() {
        preset.filters = Some(f);
    }
    if meaningful(root.get("resourcePacks")) {
        warnings.push(
            "Les packs MiEx sont référencés par UUID : ajoute-les manuellement dans Animatic Studio."
                .into(),
        );
    }
    if ["world", "dimension"]
        .iter()
        .any(|k| meaningful(root.get(*k)))
    {
        warnings.push("Monde et dimension MiEx ignorés : le monde ouvert reste inchangé.".into());
    }
    fusion::read(root, &mut preset, &mut warnings);
    if let Some(v) = region
        .and_then(|m| m.get("runRaytracingOptimiser"))
        .or_else(|| root.get("runRaytracingOptimiser"))
    {
        preset.ray_partition = v.as_bool();
        if preset.ray_partition.is_none() {
            warnings.push("Partitionnement MiEx invalide, ignoré.".into());
        }
    }
    if ["runOptimiser", "runOptimisers"]
        .iter()
        .any(|key| root.get(*key).and_then(Value::as_bool) == Some(false))
    {
        preset.ray_partition = Some(false);
    }
    preset.appearance = appearance::read(root, region, &mut warnings);
    if ["raytracingOptimiserUseMeshSubsets"]
        .iter()
        .any(|k| root.contains_key(*k))
        || root.keys().any(|k| k.starts_with("entity"))
    {
        warnings.push("Options avancées propres à MiEx non transférées (optimisation, animations ou entités).".into());
    }
    if preset == Preset::default() {
        warnings.push("Aucun réglage compatible n’a été trouvé : rien ne sera changé.".into());
    }
    LoadedPreset { preset, warnings }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn new_blender_exports_offer_textures_independent_of_lighting() {
        assert_eq!(Format::default(), Format::Blend);
        assert_eq!(Visual::default(), Visual::Textured);
        assert_eq!(ScenePreset::default(), ScenePreset::Preview);
    }

    #[test]
    fn native_round_trip_and_save_does_not_replace() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "geonexis-preset-{}-{nonce}.json",
            std::process::id()
        ));
        let wanted = Preset {
            filters: Some(Default::default()),
            format: Some(Format::Blend),
            visual: Some(Visual::Textured),
            grid: Some(false),
            tile_side: Some(2),
            foreground: Some(vec![(0, 0), (2, 3)]),
            crop_y: Some(true),
            merge_faces: Some(false),
            compact: Some(true),
            instances: Some(false),
            dense: Some(false),
            focus: Some(true),
            entity_types: vec!["painting".into(), "armor_stand".into()],
            motion: Default::default(),
            appearance: Some(Default::default()),
            ray_partition: Some(true),
            face_fusion: Some(true),
            no_fusion: Some(vec!["minecraft:block/stone".into()]),
            scene_preset: Some(ScenePreset::Isometric),
            map_quality: Some(MapQuality::Detail),
            tile_workers: Some(2),
            y_bounds: Some([-64, 319]),
            bounds: Some([-1, -2, 3, 4]),
            block_bounds: Some([-13, -31, 51, 65]),
        };
        save(&path, &wanted).unwrap();
        assert_eq!(
            load_all(&path).unwrap().pop().unwrap().loaded.preset,
            wanted
        );
        assert!(save(&path, &Preset::default()).is_err());
        assert_eq!(
            load_all(&path).unwrap().pop().unwrap().loaded.preset,
            wanted
        );
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn named_miex_presets_are_separate_and_not_auto_selected() {
        let file = br#"{"One":{"chunkSize":2,"resourcePacks":["uuid"],"removeCaves":true},"Two":{"chunkSize":128}}"#;
        let result = parse(file).unwrap();
        assert_eq!(&result[0].name, "One");
        assert_eq!(&result[1].name, "Two");
        assert_eq!(result[0].loaded.preset.tile_side, Some(2));
        assert_eq!(result[0].loaded.preset.format, None);
        assert_eq!(result[0].loaded.warnings.len(), 2);
        assert_eq!(result[1].loaded.preset.tile_side, None);
        assert_eq!(result[1].loaded.warnings.len(), 2);
    }
    #[test]
    fn miex_fg_is_one_based_and_includes_partial_edges() {
        let doc = serde_json::json!({"exportRegions":{"Plan":{"minX":-32,"minZ":-16,"maxX":15,"maxZ":31,"chunkSize":2,"fgChunks":["chunk_1_1","chunk_2_2"]}}});
        let p = read_miex(doc.as_object().unwrap());
        assert_eq!(p.preset.foreground, Some(vec![(0, 0), (1, 1)]));
        assert_eq!(p.preset.format, Some(Format::Tiled));
        for id in ["chunk_0_1", "chunk_2_3", "chunk_1_1", "bad"] {
            let mut bad = doc.clone();
            bad["exportRegions"]["Plan"]["fgChunks"][1] = Value::from(id);
            let result = read_miex(bad.as_object().unwrap());
            assert!(result.preset.foreground.is_none());
            assert!(!result.warnings.is_empty());
        }
    }
    #[test]
    fn exact_negative_bounds_only_and_y_inclusive() {
        let file = br#"{"chunkSize":3,"world":"/other/world","exportRegions":{"Plan":{"minX":-32,"minY":-64,"minZ":-16,"maxX":-1,"maxY":319,"maxZ":31,"chunkSize":2,"offsetY":64}}}"#;
        let result = parse(file).unwrap().pop().unwrap().loaded;
        assert_eq!(result.preset.bounds, Some([-2, -1, -1, 1]));
        assert_eq!(result.preset.y_bounds, Some([-64, 319]));
        assert_eq!(result.preset.crop_y, Some(true));
        assert_eq!(result.preset.tile_side, Some(2));
        assert_eq!(result.warnings.len(), 2);
    }
    #[test]
    fn imports_region_air_caves_and_origin() {
        let data = serde_json::json!({"removeCaves":true,"exportRegions":{"a":{"minX":0,"minZ":0,"maxX":15,"maxZ":31,
            "offsetX":8,"offsetY":64,"offsetZ":-3,"onlyIndividualBlocks":true,
            "excludeRegionsAsAir":true,"excludeRegions":[{"minX":4,"minY":1,"minZ":6,"maxX":7,"maxY":8,"maxZ":9}]}}});
        let p = read_miex(data.as_object().unwrap()).preset;
        let f = p.filters.unwrap();
        assert_eq!(f.origin, Some([8, 64, -3]));
        assert!(f.individual && f.air && f.hide);
        assert_eq!(f.boxes, vec![[4, 1, 6, 7, 8, 9]]);
    }
    #[test]
    fn exact_unaligned_and_invalid_exclusions() {
        let unaligned = br#"{"exportRegions":{"Plan":{"minX":-31,"minY":8,"minZ":-16,"maxX":-1,"maxY":8,"maxZ":31}}}"#;
        let left_out = br#"{"exportRegions":{"Plan":{"minX":-32,"minZ":-16,"maxX":-1,"maxZ":31,"excludeRegions":[{"minX":-5}]}}}"#;
        let result = parse(unaligned).unwrap().pop().unwrap().loaded;
        assert_eq!(result.preset.bounds, Some([-2, -1, -1, 1]));
        let filter = result.preset.filters.unwrap();
        assert!(filter.inside);
        assert_eq!(filter.boxes, vec![[-31, -2048, -16, -1, 2047, 31]]);
        assert_eq!(result.preset.y_bounds, Some([8, 8]));
        assert_eq!(parse(left_out).unwrap()[0].loaded.preset.bounds, None);
    }
    #[test]
    fn excludes_scripts_and_unknown_or_unsafe_native_settings() {
        assert!(parse(br#"{"command":"executeFile","path":"/tmp/shell"}"#).is_err());
        assert!(
            parse(br#"{"schema":"geonexis-preset-v1","settings":{"path":"/tmp/shell"}}"#).is_err()
        );
        assert!(parse(br#"{"schema":"geonexis-preset-v1","settings":{"tile_side":0}}"#).is_err());
        assert!(
            parse(br#"{"schema":"geonexis-preset-v1","settings":{"bounds":[2,0,1,1]}}"#).is_err()
        );
        assert!(
            parse(br#"{"schema":"geonexis-preset-v1","settings":{"y_bounds":[100,8]}}"#).is_err()
        );
        assert!(parse(br#"{"schema":"geonexis-preset-v999","settings":{}}"#).is_err());
    }
}
