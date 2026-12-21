//! Read and validate the model hierarchy and its referenced embedded content.
use super::*;
use animatic_studio_engine::inventory::real_dir;
use serde::de::IgnoredAny;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File, Metadata},
    io::Read,
    path::Component,
};

pub(super) const MAX_FILE: u64 = 24 * 1024 * 1024;
const LOCAL: &str = "Choisis un fichier .bbmodel local de 24 Mio maximum, sans lien.";
const UNSUPPORTED: &str = "Élément Blockbench non pris en charge dans ce modèle.";
const PALETTE: [[u8; 3]; 8] = [
    [164, 165, 173],
    [193, 91, 85],
    [225, 160, 83],
    [213, 192, 106],
    [109, 162, 108],
    [90, 163, 164],
    [99, 132, 186],
    [154, 119, 170],
];

#[derive(Deserialize)]
struct Source {
    meta: Meta,
    #[serde(default)]
    resolution: Resolution,
    #[serde(default)]
    textures: Vec<Value>,
    elements: Vec<Value>,
    outliner: Vec<Value>,
    #[serde(default)]
    groups: Vec<Value>,
    #[serde(default)]
    animation_controllers: Vec<IgnoredAny>,
}

#[derive(Deserialize)]
struct Meta {
    format_version: String,
    #[serde(default)]
    box_uv: bool,
}

pub(super) fn read(path: &Path) -> Result<(&str, Vec<u8>), String> {
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|name| valid_name(name))
        .ok_or(LOCAL)?;
    let suffix = path.extension().and_then(|s| s.to_str());
    if !local_path(path)
        || !suffix.is_some_and(|suffix| suffix.eq_ignore_ascii_case("bbmodel"))
        || !path.ancestors().skip(1).all(real_dir)
        || !fs::symlink_metadata(path).is_ok_and(|meta| regular(&meta))
    {
        return Err(LOCAL.into());
    }
    crate::project::canonical(path).map_err(|_| LOCAL)?;
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path).map_err(|_| LOCAL)?;
    let before = file.metadata().map_err(|_| LOCAL)?;
    if !regular(&before) {
        return Err(LOCAL.into());
    }
    let mut bytes = Vec::new();
    (&file)
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| LOCAL)?;
    let after = file.metadata().map_err(|_| LOCAL)?;
    let current = fs::symlink_metadata(path).map_err(|_| LOCAL)?;
    let modified = before.modified().map_err(|_| LOCAL)?;
    if bytes.len() as u64 != before.len()
        || [after, current]
            .iter()
            .any(|m| !regular(m) || m.len() != before.len() || m.modified().ok() != Some(modified))
    {
        return Err(
            "Le fichier a changé pendant la lecture. Attends la fin de l’enregistrement.".into(),
        );
    }
    Ok((name, bytes))
}

pub(crate) fn local_path(path: &Path) -> bool {
    if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
        return false;
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
            && path.components().all(|part| match part {
                Component::Normal(name) => name.to_str().is_some_and(|name| !name.contains(':')),
                _ => true,
            })
    }
    #[cfg(not(windows))]
    true
}

pub(super) fn regular(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    meta.is_file() && (1..=MAX_FILE).contains(&meta.len())
}

#[cfg(test)]
pub(super) fn parse(name: &str, bytes: &[u8]) -> Result<Asset, String> {
    Catalog::from_bytes(name, bytes.to_vec())?.import(None)
}

pub(super) fn normalize(name: &str, bytes: &[u8], selected: &[Value]) -> Result<Asset, String> {
    let model: Source = serde_json::from_slice(bytes)
        .map_err(|err| format!("Structure .bbmodel illisible à la ligne {}.", err.line()))?;
    let legacy = match model.meta.format_version.split('.').next() {
        Some("4") => true,
        Some("5") => false,
        _ => {
            return Err(
                "Version .bbmodel non prise en charge : formats 4.x et 5.x attendus.".into(),
            );
        }
    };
    if model.elements.len() > MAX_CUBES
        || model.groups.len() > MAX_BONES
        || selected.len() > MAX_CLIPS
        || !(1..=4096).contains(&model.resolution.width)
        || !(1..=4096).contains(&model.resolution.height)
        || !model.animation_controllers.is_empty()
        || (legacy && !model.groups.is_empty())
    {
        return Err(INVALID.into());
    }
    let elements = by_id(&model.elements)?;
    let mut tree = Tree {
        element_ids: elements.keys().copied().collect(),
        elements,
        groups: by_id(&model.groups)?,
        indices: BTreeMap::new(),
        bones: Vec::new(),
        cubes: Vec::new(),
        quads: Vec::new(),
        images: images::Images::new(&model.textures)?,
        resolution: model.resolution,
        box_uv: model.meta.box_uv,
        legacy,
    };
    if tree.elements.keys().any(|id| tree.groups.contains_key(id)) {
        return Err(INVALID.into());
    }
    let loose = model.outliner.iter().any(Value::is_string).then(|| {
        tree.bones.push(Joint {
            name: String::new(),
            uuid: None,
            parent: None,
            pivot: [0.; 3],
            rotation: [0.; 3],
        });
        0
    });
    tree.walk(&model.outliner, None, loose, true)?;
    if !tree.elements.is_empty() || !tree.groups.is_empty() {
        return Err(INVALID.into());
    }
    if let Some(loose) = loose {
        tree.bones[loose].name = (0..=MAX_BONES)
            .map(|index| format!("Racine {index}"))
            .find(|name| tree.bones.iter().all(|bone| bone.name != *name))
            .ok_or(INVALID)?;
    }
    let mut remaining = MAX_KEYS;
    let animations = selected
        .iter()
        .map(|value| {
            Clip::parse(value, &tree.indices, legacy, &mut remaining)
                .map_err(|e| format!("Clip « {} » · {e}", value["name"].as_str().unwrap_or("?")))
        })
        .collect::<Result<_, _>>()?;
    if tree.quads.is_empty() {
        return Err("Le modèle Blockbench ne contient aucune face visible.".into());
    }
    let asset = Asset {
        name: name.into(),
        digest: Sha256::digest(bytes).into(),
        bones: tree.bones,
        cubes: tree.cubes,
        animations,
        quads: tree.quads,
        images: tree.images.resolved,
    };
    asset.validate()?;
    Ok(asset)
}

fn by_id(objects: &[Value]) -> Result<BTreeMap<&str, &Value>, String> {
    let mut index = BTreeMap::new();
    for object in objects {
        if index.insert(id(object)?, object).is_some() {
            return Err(INVALID.into());
        }
    }
    Ok(index)
}

fn id(value: &Value) -> Result<&str, String> {
    value["uuid"]
        .as_str()
        .filter(|id| valid_name(id))
        .ok_or_else(|| INVALID.into())
}

struct Tree<'a> {
    element_ids: BTreeSet<&'a str>,
    elements: BTreeMap<&'a str, &'a Value>,
    groups: BTreeMap<&'a str, &'a Value>,
    indices: BTreeMap<&'a str, usize>,
    bones: Vec<Joint>,
    cubes: Vec<Cuboid>,
    quads: Vec<Quad>,
    images: images::Images<'a>,
    resolution: Resolution,
    box_uv: bool,
    legacy: bool,
}

impl<'a> Tree<'a> {
    fn walk(
        &mut self,
        nodes: &'a [Value],
        parent: Option<usize>,
        loose: Option<usize>,
        visible: bool,
    ) -> Result<(), String> {
        for node in nodes {
            if let Some(uuid) = node.as_str() {
                self.cube(uuid, parent.or(loose).ok_or(INVALID)?, visible)
                    .map_err(|e| format!("Élément {uuid} · {e}"))?;
                continue;
            }
            let uuid = id(node)?;
            let index = self.bones.len();
            if index >= MAX_BONES
                || self.indices.insert(uuid, index).is_some()
                || self.element_ids.contains(uuid)
            {
                return Err(INVALID.into());
            }
            let group = if self.legacy {
                node
            } else {
                self.groups.remove(uuid).ok_or(INVALID)?
            };
            let children = node["children"].as_array().ok_or(INVALID)?;
            let name = group["name"]
                .as_str()
                .filter(|n| valid_name(n))
                .ok_or(INVALID)?;
            if self.bones.iter().any(|b| b.name == name) {
                return Err(format!(
                    "Nom d’os en double · {name}. Renomme-le dans Blockbench."
                ));
            }
            let scale = vector(group, "scale", [1.; 3])?;
            if scale != [1.; 3] {
                return Err(format!(
                    "Os {name} · échelle de groupe non prise en charge."
                ));
            }
            self.bones.push(Joint {
                name: name.into(),
                uuid: Some(uuid.into()),
                parent,
                pivot: vector(group, "origin", [0.; 3])?.map(|n| n / 16.),
                rotation: vector(group, "rotation", [0.; 3])?,
            });
            self.walk(
                children,
                Some(index),
                loose,
                visible && group["visibility"] != false,
            )?;
        }
        Ok(())
    }

    fn cube(&mut self, id: &str, bone: usize, visible: bool) -> Result<(), String> {
        let value = self.elements.remove(id).ok_or(INVALID)?;
        if !visible || value["visibility"] == false {
            return Ok(());
        }
        if value["type"] == "mesh" {
            let color = value["color"].as_u64().unwrap_or(0) % PALETTE.len() as u64;
            self.cubes.push(mesh::Mesh::read(
                value,
                bone,
                PALETTE[color as usize],
                self.resolution,
                &mut self.images,
                &mut self.quads,
            )?);
            return Ok(());
        }
        if self.quads.len() > surfaces::MAX_FACES - 6 {
            return Err(INVALID.into());
        }
        let element = surfaces::Element::deserialize(value).map_err(|_| UNSUPPORTED)?;
        if element.kind.as_deref().is_some_and(|kind| kind != "cube") {
            return Err(UNSUPPORTED.into());
        }
        let color = PALETTE[element.color % PALETTE.len()];
        let cuboid = element.geometry(
            bone,
            color,
            self.box_uv,
            self.resolution,
            &mut self.images,
            &mut self.quads,
        )?;
        self.cubes.push(cuboid);
        Ok(())
    }
}

fn vector(value: &Value, field: &str, default: [f32; 3]) -> Result<[f32; 3], String> {
    value.get(field).map_or(Ok(default), |field| {
        <[f32; 3]>::deserialize(field).map_err(|_| INVALID.into())
    })
}
