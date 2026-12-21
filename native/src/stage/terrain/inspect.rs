//! Report the loaded preview, including its limitations, without reopening the save.
use super::{Change, Hit, Shape, Source};

impl Source {
    pub(super) fn applied_id(&self, pos: [i32; 3], applied: &[Change]) -> (u16, bool) {
        let edit = applied
            .binary_search_by_key(&pos, |c| c.0)
            .ok()
            .and_then(|i| self.brush.get(usize::from(applied[i].1)))
            .copied();
        let id = edit.unwrap_or_else(|| self.volume.get(pos));
        (id, edit.is_some())
    }

    pub(in crate::stage) fn issue(&self, hit: Hit, applied: &[Change]) -> Option<&'static str> {
        let id = self.applied_id(hit.cell, applied).0;
        let i = usize::from(id);
        if !self.atlas.java.contains_key(&self.palette.java[i])
            && super::slabs::lookup(&self.atlas, &self.palette, id).is_none()
            && self
                .atlas
                .rect(&self.palette.tile(i, hit.side / 2, hit.side % 2 == 1))[2]
                == 0
        {
            return Some("PNG absent · teinte de secours");
        }
        self.resource_issue(id)
    }
    pub(super) fn resource_issue(&self, id: u16) -> Option<&'static str> {
        let i = usize::from(id);
        let name = &self.palette.names[i];
        if self.palette.water[i].is_some() {
            return Some("Eau · niveaux plans et trame");
        }
        if name.ends_with("_stained_glass_pane") {
            return Some("Vitre · transparence tramée ou simplifiée");
        }
        if name.ends_with("torch") || name.ends_with("lamp") {
            return Some("Lumière · sans propagation");
        }
        if let Some(g) = self.atlas.java.get(&self.palette.java[i]) {
            if self.palette.descriptions[i].contains("waterlogged=true") {
                return Some("Bloc immergé · eau du modèle non représentée");
            }
            if g.iter()
                .flatten()
                .any(|v| v.faces.iter().any(|f| f.has_tint()))
            {
                return Some("Teinte · sans interpolation des biomes voisins");
            }
            return None;
        }
        if super::slabs::lookup(&self.atlas, &self.palette, id).is_some() {
            return None;
        }
        if self.palette.model_keys[i].is_some()
            || [
                "_door",
                "_trapdoor",
                "_fence_gate",
                "_stairs",
                "_slab",
                "_wall",
                "_fence",
                "glass_pane",
                "iron_bars",
            ]
            .iter()
            .any(|k| name.ends_with(k))
        {
            return Some("Forme Java simplifiée");
        }
        match self.palette.get(id).shape {
            Shape::Leaves => Some("Feuillage · sans lissage de biome"),
            Shape::Glass => Some("Verre · découpe alpha"),
            Shape::Liquid => Some("Liquide simplifié"),
            Shape::Plant => Some("Plante · géométrie croisée simplifiée"),
            _ if !super::visibility::simple_block(name) => Some("Modèle Java non vérifié"),
            _ => None,
        }
    }

    pub(in crate::stage) fn inspect_hit(&self, hit: Hit, applied: &[Change]) -> String {
        let id = self.applied_id(hit.cell, applied).0;
        let side = hit.side;
        let label = ["Ouest", "Est", "Dessous", "Dessus", "Nord", "Sud"][side];
        let mut result = format!("Face visée · {label}");
        if let Some(model) = super::slabs::lookup(&self.atlas, &self.palette, id)
            && let Some(face) = model
                .faces
                .iter()
                .enumerate()
                .find(|(j, f)| {
                    let face_side = if model.panel || model.mask != 0 {
                        f.side
                    } else {
                        *j
                    };
                    face_side == side
                        && (!model.panel
                            || f.verts.iter().zip(hit.corners).all(|(p, q)| {
                                (0..3).all(|a| f64::from(p[a]) + f64::from(hit.cell[a]) == q[a])
                            }))
                })
                .map(|(_, f)| f)
        {
            let rank = self.atlas.images[&face.tile].rank;
            let origin = if rank == 0 {
                "client".to_owned()
            } else {
                format!("pack n°{rank}")
            };
            result.push_str(&format!(" · {}.png · {origin}", face.tile));
            let [a, b, ..] = face.uv;
            let angle = (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees().round();
            result.push_str(&format!("\nDirection UV du premier bord · {angle:.0}°"));
        }
        if let Some(reason) = self.issue(hit, applied) {
            result.push_str(&format!("\n{reason}"));
        }
        format!("{result}\n{}", self.inspect(hit.cell, applied))
    }

    pub fn inspect(&self, pos: [i32; 3], applied: &[Change]) -> String {
        if !self.contains(pos) {
            return "Hors du terrain chargé".into();
        }
        let (id, edited) = self.applied_id(pos, applied);
        let [x, y, z] = pos;
        let source = if edited { "Retouche" } else { "Monde Java" };
        let mut lines = vec![format!("{source} · X {x}  Y {y}  Z {z}")];
        if self.volume.missing_at(pos) {
            lines.push("Chunk Java absent · contenu inconnu".into());
            return lines.join("\n");
        }
        if id == 0 {
            lines.push("Air ou bloc non représenté".into());
            return lines.join("\n");
        }
        let i = usize::from(id);
        let name = &self.palette.names[i];
        lines.push(name.clone());
        if let Some(g) = self.atlas.java.get(&self.palette.java[i]) {
            for variant in super::java_models::variants(g, pos) {
                lines.push(format!("Modèle Java · {}", variant.name));
                let tiles = variant
                    .faces
                    .iter()
                    .map(|f| f.tile.as_str())
                    .collect::<std::collections::BTreeSet<_>>();
                for tile in tiles {
                    let rank = self.atlas.images[tile].rank;
                    lines.push(format!(
                        "{tile}.png · {}",
                        if rank == 0 {
                            "client".into()
                        } else {
                            format!("pack n°{rank}")
                        }
                    ));
                }
            }
        }
        let info = &self.palette.descriptions[i];
        if !info.is_empty() {
            lines.push(info.clone());
        }
        if let Some(model) = super::slabs::lookup(&self.atlas, &self.palette, id) {
            lines.push(format!("Modèle Java · {}", model.model));
            if let Some(key) = &self.palette.model_keys[i] {
                lines.push(format!("Variante · {key}"));
            }
            lines.push("Teinte · PNG sans coloration de biome".into());
            if self.palette.water[i].is_some() {
                lines.push("Escalier immergé · eau limitée aux demi-cellules libres".into());
            }
            if name.ends_with("torch") || name.ends_with("lamp") {
                lines.push("Émission locale · sans diffusion sur les voisins".into());
            }
            if name.ends_with("_stained_glass_pane") {
                lines.push("Vitre teintée · transparence tramée".into());
            } else if name == "minecraft:iron_bars" {
                lines.push("Barreaux de fer · faces doubles, découpe alpha".into());
            } else if name == "minecraft:glass_pane" {
                lines.push("Vitre · transparence par découpe alpha".into());
            }
            for part in std::collections::BTreeSet::from_iter(&model.parts) {
                lines.push(format!("Élément · {part}"));
            }
            let mut shown = Vec::new();
            for (index, face) in model.faces.iter().enumerate() {
                let side = if model.mask == 0 && !model.panel {
                    index
                } else {
                    face.side
                };
                let tile = &face.tile;
                if shown.contains(&tile) {
                    continue;
                }
                let rank = self.atlas.images[tile].rank;
                let origin = if rank == 0 {
                    "client".to_owned()
                } else {
                    format!("pack n°{rank}")
                };
                let label = ["Ouest", "Est", "Dessous", "Dessus", "Nord", "Sud"][side];
                lines.push(format!("{label} · {tile} · {origin}"));
                shown.push(tile);
            }
            return lines.join("\n");
        }
        if name.ends_with("_fence_gate") {
            lines.push("Portillon simplifié · ouverture non garantie".into());
        }
        if name == "minecraft:iron_bars" {
            lines.push("Barreaux simplifiés · état, modèle ou PNG indisponible".into());
        }
        if name.ends_with("_wall") {
            lines.push("Muret simplifié · état, modèle ou PNG indisponible".into());
        }
        if name.ends_with("glass_pane") {
            lines.push(
                "Vitre simplifiée · état, transparence, modèle ou PNG non pris en charge".into(),
            );
        }
        if name.ends_with("_fence") {
            lines.push("Clôture simplifiée · état, modèle ou PNG indisponible".into());
        }
        if name.ends_with("_stairs") {
            lines.push("Escalier simplifié · état, modèle ou PNG indisponible".into());
        }
        if name.ends_with("_slab") {
            lines.push(
                "Dalle simplifiée · état non pris en charge, modèle ou PNG indisponible".into(),
            );
        }
        if name.ends_with("_door") || name.ends_with("_trapdoor") {
            lines.push("Porte ou trappe simplifiée · état, modèle ou PNG indisponible".into());
        }
        let mat = self.palette.get(id);
        let shape = match mat.shape {
            Shape::Cube => "cube",
            Shape::Grass => "cube herbeux",
            Shape::Plant => "plante croisée",
            Shape::Liquid if self.palette.water[i].is_some() => {
                let level = self.palette.water[i].unwrap();
                let above = self.applied_id([x, y + 1, z], applied).0;
                let height =
                    super::water::height(level, self.palette.water[usize::from(above)].is_some());
                lines.push(format!(
                    "Niveau {level} · hauteur {height:.3} bloc · surface plane, trame"
                ));
                if let Some(tile) = self.atlas.images.get("block/water_flow") {
                    lines.push(format!(
                        "Flux · block/water_flow.png · {}",
                        if tile.rank == 0 {
                            "client".into()
                        } else {
                            format!("pack n°{}", tile.rank)
                        }
                    ));
                }
                "eau par niveau"
            }
            Shape::Liquid => "liquide cubique",
            Shape::Glass => "verre cubique",
            Shape::Leaves => "feuillage cubique",
        };
        lines.push(format!("Aperçu simplifié · {shape}"));
        let [r, g, b] = mat.top;
        lines.push(format!("Teinte de base · #{r:02X}{g:02X}{b:02X}"));
        let mut tiles = Vec::new();
        for (face, axis) in [("Dessus", 1), ("X", 0), ("Z", 2)] {
            let tile = self.palette.tile(i, axis, true);
            if tiles.contains(&tile) {
                continue;
            }
            let origin = match self.atlas.images.get(&tile) {
                Some(t) if t.rank == 0 => "client".to_owned(),
                Some(t) => format!("pack n°{}", t.rank),
                None => "PNG indisponible · teinte de secours".to_owned(),
            };
            lines.push(format!("{face} · {tile} · {origin}"));
            tiles.push(tile);
        }
        lines.join("\n")
    }
}
