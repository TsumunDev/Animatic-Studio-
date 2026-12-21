//! Only the local client and registered overlays supply Minecraft images.
mod animation;
use super::{
    Project, R,
    terrain::{
        JavaState,
        java_models::{self, Groups},
        slabs::Model,
    },
};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
pub type Rect = [u16; 4];
pub const SKINS: [&str; 9] = [
    "ari", "efe", "kai", "makena", "noor", "sunny", "zuri", "alex", "steve",
];
pub fn skin(i: usize) -> String {
    format!("entity/player/wide/{}", SKINS[i])
}
pub const FOX: &str = "entity/fox/fox";
#[derive(Default)]
pub struct Atlas {
    pub cycles: BTreeMap<String, animation::Cycle>,
    pub images: BTreeMap<String, Tile>,
    pub fallback: usize,
    pub models: BTreeMap<String, Model>,
    pub java: BTreeMap<u16, Groups>,
    pub solid: BTreeMap<u16, bool>,
}
pub struct Tile {
    pub rank: u8,
    pub rect: Rect,
    pub rgba: Vec<u8>,
}
impl Atlas {
    pub fn rect(&self, name: &str) -> Rect {
        self.images.get(name).map_or([0; 4], |t| t.rect)
    }
    pub fn read(p: &Project, names: &[String]) -> R<Self> {
        Self::terrain(p, names, &[], &[])
    }
    pub fn terrain(
        p: &Project,
        names: &[String],
        states: &[Option<String>],
        geometry: &[JavaState],
    ) -> R<Self> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Response {
            version: u8,
            #[serde(default)]
            animations: BTreeMap<String, serde_json::Value>,
            tiles: BTreeMap<String, (u8, String)>,
            models: BTreeMap<String, Model>,
            #[serde(default)]
            geometry: BTreeMap<u16, Groups>,
        }
        let slabs = states
            .iter()
            .flatten()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .take(64)
            .collect::<Vec<_>>();
        let client = p.binding.assets.as_ref().ok_or("Client absent")?;
        let mut requested = (0..SKINS.len()).map(skin).collect::<Vec<_>>();
        requested.push(FOX.into());
        let mut seen = BTreeSet::new();
        let mut budget = 7000;
        for name in [
            "grass_block_top",
            "grass_block_side",
            "grass_block_side_overlay",
            "dirt",
            "oak_log",
            "oak_planks",
            "oak_leaves",
            "stone",
            "polished_deepslate",
            "gold_block",
            "water_still",
            "water_flow",
            "sand",
            "cobblestone",
            "moss_block",
        ]
        .into_iter()
        .chain(names.iter().filter_map(|s| s.strip_prefix("minecraft:")))
        {
            if !name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                || name.len() > 80
            {
                continue;
            }
            for n in [
                Some(name.to_string()),
                (name.ends_with("_log") || matches!(name, "tall_grass" | "large_fern"))
                    .then(|| format!("{name}_top")),
                match name {
                    "grass" => Some("short_grass".into()),
                    "tall_grass" | "large_fern" => Some(format!("{name}_bottom")),
                    "lava" | "flowing_lava" => Some("lava_still".into()),
                    _ => None,
                },
            ]
            .into_iter()
            .flatten()
            {
                if !seen.insert(n.clone()) || requested.len() >= 320 || budget < n.len() + 10 {
                    continue;
                }
                budget -= n.len() + 10;
                requested.push(format!("block/{n}"));
            }
        }
        let mut cmd =
            crate::backend::quiet_command(p.tools.python.as_deref().ok_or("Python absent")?);
        cmd.args(["-B", "-X", "utf8"])
            .arg(p.tools.pipeline.with_file_name("stage_textures.py"))
            .arg(
                serde_json::json!({"version":1,"tiles":requested,"slabs":slabs,"states":geometry})
                    .to_string(),
            )
            .arg(client)
            // The project lists the winner first. AssetPack searches from the end.
            .args(p.binding.packs.iter().rev());
        let raw = crate::backend::run_inner(cmd, "Textures du plateau", 23 << 20, None)?;
        let response: Response = serde_json::from_slice(&raw).map_err(|_| "Textures invalides")?;
        if response.version != 1
            || response.tiles.len() > 512
            || response.models.len() > 64
            || response.geometry.len() > 192
        {
            return Err("Réponse du lecteur de modèles invalide.".into());
        }
        let mut data = response.tiles;
        let mut budget = 16usize << 20;
        let mut atlas = Self::default();
        for (key, model) in response.models {
            if slabs.contains(&&key) && model.valid(&key) {
                for f in &model.faces {
                    if !requested.contains(&f.tile) {
                        requested.push(f.tile.clone());
                    }
                }
                atlas.models.insert(key, model);
            }
        }
        for (i, groups) in response.geometry {
            if geometry.iter().any(|(id, _, _)| *id == i) && java_models::valid(&groups) {
                for name in groups
                    .iter()
                    .flatten()
                    .flat_map(|v| v.faces.iter().map(|f| &f.tile))
                {
                    if !requested.contains(name) {
                        requested.push(name.clone());
                    }
                }
                atlas.java.insert(i, groups);
            }
        }
        let (mut x, mut y, mut h) = (0, 0, 0);
        for name in requested {
            let Some((rank, encoded)) = data.remove(&name) else {
                continue;
            };
            if usize::from(rank) > p.binding.packs.len() {
                return Err("Rang de texture invalide.".into());
            }
            let Ok(bytes) = STANDARD.decode(encoded) else {
                continue;
            };
            let Some((w, height, mut rgba)) = decode(&bytes) else {
                continue;
            };
            let (w, height, cycle) = if let Some(value) = response.animations.get(&name) {
                let Ok(meta) = serde_json::from_value::<animation::Meta>(value.clone()) else {
                    continue;
                };
                if rgba.len() > budget {
                    continue;
                }
                let Some((fw, fh, cycle)) = meta.split(w, height, &rgba) else {
                    continue;
                };
                budget -= rgba.len();
                rgba = cycle.sample(0).into_owned();
                (fw, fh, Some(cycle))
            } else {
                (w, height, None)
            };
            if height > 2048 {
                continue;
            }
            if x + w > 4096 {
                x = 0;
                y += h;
                h = 0
            }
            if y + height > 2048 {
                continue;
            }
            let rect = [x, y, w, height];
            x += w;
            h = h.max(height);
            if let Some(cycle) = cycle {
                atlas.cycles.insert(name.clone(), cycle);
            }
            atlas.images.insert(name, Tile { rect, rgba, rank });
        }
        atlas.models.retain(|_, model| {
            model
                .faces
                .iter()
                .all(|f| atlas.images.contains_key(&f.tile))
        });
        atlas.java.retain(|_, g| {
            g.iter()
                .flatten()
                .all(|v| v.faces.iter().all(|f| atlas.images.contains_key(&f.tile)))
        });
        atlas.solid = atlas
            .java
            .iter()
            .map(|(i, g)| (*i, java_models::solid(g, &atlas)))
            .collect();
        Ok(atlas)
    }
}
fn decode(bytes: &[u8]) -> Option<(u16, u16, Vec<u8>)> {
    let mut png = png::Decoder::new(Cursor::new(bytes));
    png.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = png.read_info().ok()?;
    let n = reader.output_buffer_size()?;
    if n > 1 << 20 {
        return None;
    }
    let mut buf = vec![0; n];
    let meta = reader.next_frame(&mut buf).ok()?;
    use png::ColorType::*;
    if meta.width > 512 || meta.height > 4096 || meta.width * meta.height > 512 * 512 {
        return None;
    }
    let mut out = Vec::new();
    for p in buf[..meta.buffer_size()].chunks_exact(meta.color_type.samples()) {
        out.extend(match meta.color_type {
            Rgba => [p[0], p[1], p[2], p[3]],
            Rgb => [p[0], p[1], p[2], 255],
            Grayscale => [p[0], p[0], p[0], 255],
            GrayscaleAlpha => [p[0], p[0], p[0], p[1]],
            Indexed => return None,
        });
    }
    Some((meta.width as u16, meta.height as u16, out))
}
