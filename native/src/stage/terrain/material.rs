use crate::map::{MaterialColors, stage_swatch};
use animatic_studio_engine::mesh::Block;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Shape {
    Cube,
    Grass,
    Leaves,
    Liquid,
    Glass,
    Plant,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Material {
    pub shape: Shape,
    pub top: [u8; 3],
    pub side: [u8; 3],
}

pub(in crate::stage) type JavaState = (u16, String, BTreeMap<String, String>);
type StateKey = (String, Option<String>, Vec<(String, String)>);
pub(super) struct Palette {
    pub names: Vec<String>,
    colors: MaterialColors,
    ids: HashMap<StateKey, u16>,
    pub descriptions: Vec<String>,
    pub axes: Vec<usize>,
    pub java: Vec<u16>,
    biome: Vec<Option<String>>,
    java_ids: HashMap<(String, Vec<(String, String)>), u16>,
    pub model_keys: Vec<Option<String>>,
    pub water: Vec<Option<u8>>,
    pub upper: Vec<bool>,
    geometry: Vec<u16>,
    shapes: HashMap<(String, Material, usize), u16>,
    retained: usize,
    materials: Vec<Material>,
}

impl Palette {
    pub fn new(colors: &MaterialColors) -> Self {
        Self {
            colors: colors.clone(),
            names: vec![String::new()],
            ids: HashMap::new(),
            descriptions: vec![String::new()],
            axes: vec![1],
            model_keys: vec![None],
            java: vec![0],
            biome: vec![None],
            java_ids: HashMap::new(),
            water: vec![None],
            upper: vec![false],
            geometry: vec![0],
            shapes: HashMap::new(),
            retained: 0,
            // Zero represents air throughout the volume.
            materials: vec![Material {
                shape: Shape::Cube,
                top: [0; 3],
                side: [0; 3],
            }],
        }
    }

    pub fn index(&mut self, id: &str, biome: Option<&str>) -> Result<u16, String> {
        self.state(id, biome, &[])
    }
    pub fn state(
        &mut self,
        id: &str,
        biome: Option<&str>,
        properties: &[(String, String)],
    ) -> Result<u16, String> {
        let Some(mat) = resolve(&self.colors, id, biome) else {
            return Ok(0);
        };
        let bytes = id.len()
            + biome.map_or(0, str::len)
            + properties
                .iter()
                .map(|(k, v)| k.len() + v.len() + 48)
                .sum::<usize>();
        if bytes > 16384 {
            return Err("État de bloc trop volumineux.".into());
        }
        let key = (id.to_owned(), biome.map(str::to_owned), properties.to_vec());
        if let Some(&known) = self.ids.get(&key) {
            return Ok(known);
        }
        let index = u16::try_from(self.materials.len())
            .map_err(|_| "Trop de matériaux dans la scène 3D.")?;
        self.retained += bytes;
        if self.retained > 8 << 20 {
            return Err("Palette d’états trop volumineuse. Réduis le cadre.".into());
        }
        let axis = if id.ends_with("_log") {
            match properties
                .iter()
                .find(|(k, _)| k == "axis")
                .map(|(_, v)| v.as_str())
            {
                Some("x") => 0,
                Some("z") => 2,
                _ => 1,
            }
        } else {
            1
        };
        // Different states can still share a transparent interface and greedy faces.
        self.geometry
            .push(*self.shapes.entry((id.into(), mat, axis)).or_insert(index));
        self.axes.push(axis);
        let model = if id.starts_with("minecraft:")
            && id.ends_with("_slab")
            && id.len() <= 90
            && properties
                .iter()
                .all(|(k, v)| (k == "waterlogged" && v == "false") || k == "type")
        {
            properties
                .iter()
                .find(|(k, v)| k == "type" && matches!(v.as_str(), "bottom" | "top" | "double"))
                .map(|(_, v)| format!("{id}/{v}"))
        } else {
            super::steps::key(id, properties)
                .or_else(|| super::panels::key(id, properties))
                .or_else(|| super::fences::key(id, properties))
                .or_else(|| super::detail::key(id, properties))
        };
        let level = match (id, properties) {
            ("minecraft:water" | "minecraft:flowing_water", [(key, v)]) if key == "level" => v
                .parse::<u8>()
                .ok()
                .filter(|n| *n < 16 && n.to_string() == *v),
            ("minecraft:water" | "minecraft:bubble_column", []) => Some(0),
            _ if id.ends_with("_stairs")
                && model.is_some()
                && properties
                    .iter()
                    .any(|(k, v)| k == "waterlogged" && v == "true") =>
            {
                Some(0)
            }
            _ => None,
        };
        self.water.push(level);
        self.upper.push(
            matches!(id, "minecraft:tall_grass" | "minecraft:large_fern")
                && properties.iter().any(|(k, v)| k == "half" && v == "upper"),
        );
        let variation = *self
            .java_ids
            .entry((id.to_owned(), properties.to_vec()))
            .or_insert(index);
        self.java.push(variation);
        self.biome.push(biome.map(str::to_owned));
        self.model_keys.push(model);
        let mut info = properties
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>();
        if let Some(b) = biome {
            info.push(format!("Biome · {b}"));
        }
        self.descriptions.push(info.join(" · "));
        self.ids.insert(key, index);
        self.names.push(id.into());
        self.materials.push(mat);
        Ok(index)
    }

    pub(super) fn screening_keys(&self) -> (Vec<String>, Vec<String>) {
        use std::collections::BTreeSet;
        let blocks = self
            .names
            .iter()
            .filter(|name| crate::map::valid_block_name(name))
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let biomes = self
            .biome
            .iter()
            .flatten()
            .filter(|name| crate::map::valid_block_name(name))
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        (blocks, biomes)
    }

    pub(super) fn set_screening_colors(&mut self, colors: MaterialColors) {
        self.colors = colors;
        self.shapes.clear();
        for index in 1..self.materials.len() {
            let name = &self.names[index];
            if let Some(material) = resolve(&self.colors, name, self.biome[index].as_deref()) {
                self.materials[index] = material;
                self.geometry[index] = *self
                    .shapes
                    .entry((name.clone(), material, self.axes[index]))
                    .or_insert(index as u16);
            }
        }
    }

    pub fn stage_states(&self) -> Vec<JavaState> {
        // Spend available payload on geometries the cube renderer cannot express.
        let mut states = self
            .java_ids
            .iter()
            .filter(|((name, _), i)| {
                let i = usize::from(**i);
                self.water[i].is_none()
                    && self.model_keys[i].is_none()
                    && name.len() <= 180
                    && (self.materials[i].shape != Shape::Liquid)
            })
            .map(|((name, props), id)| {
                let rank = match name.as_str() {
                    "minecraft:bamboo"
                    | "minecraft:bamboo_sapling"
                    | "minecraft:calcite"
                    | "minecraft:cocoa"
                    | "minecraft:sugar_cane"
                    | "minecraft:grass_block" => 0,
                    n if n.ends_with("_leaves") || n.ends_with("_log") || n.ends_with("_wood") => 1,
                    n if !super::visibility::simple_block(n) => 2,
                    _ => 3,
                };
                (rank, *id, name, props)
            })
            .collect::<Vec<_>>();
        states.sort_unstable_by(|a, b| (a.0, a.2, a.3).cmp(&(b.0, b.2, b.3)));
        let mut bytes = 0;
        states
            .into_iter()
            .filter_map(|(_, id, name, props)| {
                let value = (
                    id,
                    name.clone(),
                    props.iter().cloned().collect::<BTreeMap<_, _>>(),
                );
                bytes += serde_json::to_string(&value).ok()?.len() + 1;
                (bytes < 12500).then_some(value)
            })
            .take(192)
            .collect()
    }
    pub fn tint(&self, id: u16) -> [u8; 3] {
        let i = usize::from(id);
        let name = &self.names[i];
        match name.as_str() {
            "minecraft:spruce_leaves" => [97, 153, 97],
            "minecraft:birch_leaves" => [128, 167, 85],
            _ => stage_swatch(
                if self.get(id).shape == Shape::Leaves {
                    "leaves"
                } else {
                    "grass"
                },
                Some(name),
                self.biome[i].as_deref(),
            ),
        }
    }

    pub fn tile(&self, i: usize, axis: usize, front: bool) -> String {
        if self.upper[i] {
            return format!(
                "block/{}_top",
                self.names[i].trim_start_matches("minecraft:")
            );
        }
        super::tile_name(&self.names[i], axis, front, self.axes[i])
    }
    pub fn get(&self, id: u16) -> &Material {
        &self.materials[usize::from(id)]
    }

    pub fn plant(&self, id: u16) -> Option<&Material> {
        let material = self.get(id);
        (material.shape == Shape::Plant).then_some(material)
    }

    pub fn block(&self, id: u16) -> Block {
        let id = self.geometry[usize::from(id)];
        let material = self.get(id);
        match material.shape {
            _ if id == 0 => Block::Air,
            Shape::Plant => Block::Air,
            Shape::Leaves | Shape::Liquid | Shape::Glass => Block::Transparent(u32::from(id)),
            _ => Block::Opaque(u32::from(id)),
        }
    }
}

fn resolve(colors: &MaterialColors, id: &str, biome: Option<&str>) -> Option<Material> {
    let path = id.split_once(':').map_or(id, |(_, path)| path);
    let sample = colors.blocks.get(id).copied();
    let mut is_neutral = false;
    let (shape, kind) = match path {
        "air" | "cave_air" | "void_air" | "structure_void" | "light" | "barrier"
        | "structure_air" => return None,
        "grass_block" => {
            is_neutral = true;
            (Shape::Grass, "grass")
        }
        "water" | "flowing_water" | "bubble_column" | "kelp" | "kelp_plant" | "seagrass"
        | "tall_seagrass" => (Shape::Liquid, "water"),
        "lava" | "flowing_lava" => (Shape::Liquid, "lava"),
        "short_grass" | "grass" | "tall_grass" | "fern" | "large_fern" | "vine"
        | "sweet_berry_bush" => {
            is_neutral = true;
            (Shape::Plant, "grass")
        }
        "blue_orchid" | "cornflower" | "poppy" | "dandelion" | "allium" | "azure_bluet"
        | "lily_of_the_valley" | "oxeye_daisy" | "white_tulip" | "pink_tulip" | "orange_tulip"
        | "red_tulip" | "crops" | "wheat" | "potatoes" | "carrots" | "beetroots" | "torch"
        | "redstone_torch" | "soul_torch" | "dead_bush" => (Shape::Plant, "grass"),
        p if p.ends_with("_sapling") || p.ends_with("_mushroom") => (Shape::Plant, "grass"),
        p if p.ends_with("_leaves") => {
            is_neutral = p != "cherry_leaves";
            (Shape::Leaves, "leaves")
        }
        p if p == "glass" || p.ends_with("_glass") || p.ends_with("glass_pane") => {
            (Shape::Glass, "glass")
        }
        p if p.contains("snow") || p.ends_with("ice") => (Shape::Cube, "snow"),
        p if p.contains("sand") || p == "gravel" => (Shape::Cube, "sand"),
        p if p.contains("dirt") || p.ends_with("mud") || p == "farmland" => (Shape::Cube, "dirt"),
        p if ["_log", "_wood", "_planks", "_stem", "_hyphae", "_fence"]
            .into_iter()
            .any(|s| p.ends_with(s)) =>
        {
            (Shape::Cube, "wood")
        }
        "moss_block" | "moss_carpet" | "podzol" | "mycelium" => (Shape::Cube, "grass"),
        _ => (Shape::Cube, "stone"),
    };
    let fallback = specialization(path).unwrap_or_else(|| stage_swatch(kind, Some(id), biome));
    let top = if kind == "water" {
        biome
            .and_then(|b| colors.water.get(b))
            .copied()
            .or(sample)
            .unwrap_or(fallback)
    } else if is_neutral {
        sample.map_or(fallback, |rgb| colorize(rgb, fallback))
    } else {
        sample.unwrap_or(fallback)
    };
    let side = match shape {
        Shape::Grass => colors
            .blocks
            .get("minecraft:dirt")
            .copied()
            .unwrap_or([121, 93, 65]),
        Shape::Plant => top.map(|v| (v as f32 * 0.80).round() as u8),
        _ => top,
    };
    Some(Material { shape, top, side })
}

fn colorize(rgb: [u8; 3], tint: [u8; 3]) -> [u8; 3] {
    let brightness =
        (f32::from(rgb[0]) * 0.22 + f32::from(rgb[1]) * 0.68 + f32::from(rgb[2]) * 0.10) / 140.;
    tint.map(|v| (f32::from(v) * brightness.clamp(0.65, 1.35)).round() as u8)
}

fn specialization(path: &str) -> Option<[u8; 3]> {
    Some(match path {
        "poppy" | "red_tulip" => [222, 71, 61],
        "dandelion" => [240, 199, 61],
        "cornflower" | "blue_orchid" => [94, 139, 229],
        "allium" | "pink_tulip" | "pink_petals" => [215, 136, 194],
        "white_tulip" | "oxeye_daisy" | "azure_bluet" | "lily_of_the_valley" => [219, 218, 183],
        "orange_tulip" | "torch" | "redstone_torch" => [243, 163, 76],
        "soul_torch" => [94, 213, 230],
        "spruce_log" | "dark_oak_log" => [97, 72, 50],
        "oak_log" => [123, 105, 78],
        "birch_log" => [206, 194, 161],
        "jungle_log" => [120, 97, 64],
        "oxidized_copper" | "oxidized_cut_copper" => [78, 156, 129],
        "clay" => [161, 168, 177],
        "granite" => [170, 127, 110],
        "tuff" => [112, 121, 108],
        "calcite" | "diorite" => [197, 197, 187],
        "bedrock" => [72, 73, 72],
        _ => return None,
    })
}
