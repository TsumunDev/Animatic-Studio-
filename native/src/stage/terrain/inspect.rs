//! Report the loaded preview, including its limitations, without reopening the save.
use super::{Change, Shape, Source, tile_name};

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

    pub fn inspect(&self, pos: [i32; 3], applied: &[Change]) -> String {
        if !self.contains(pos) {
            return "Hors du terrain chargé".into();
        }
        let (id, edited) = self.applied_id(pos, applied);
        let [x, y, z] = pos;
        let source = if edited { "Retouche" } else { "Monde Java" };
        let mut lines = vec![format!("{source} · X {x}  Y {y}  Z {z}")];
        if id == 0 {
            lines.push("Air ou bloc non représenté".into());
            return lines.join("\n");
        }
        let i = usize::from(id);
        let name = &self.palette.names[i];
        lines.push(name.clone());
        let info = &self.palette.descriptions[i];
        if !info.is_empty() {
            lines.push(info.clone());
        }
        if let Some(model) = super::slabs::lookup(&self.atlas, &self.palette, id) {
            lines.push(format!("Modèle Java · {}", model.model));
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
            Shape::Liquid => "liquide cubique",
            Shape::Glass => "verre cubique",
            Shape::Leaves => "feuillage cubique",
        };
        lines.push(format!("Aperçu simplifié · {shape}"));
        let [r, g, b] = mat.top;
        lines.push(format!("Teinte de base · #{r:02X}{g:02X}{b:02X}"));
        let mut tiles = Vec::new();
        for (face, axis) in [("Dessus", 1), ("X", 0), ("Z", 2)] {
            let tile = tile_name(name, axis, true, self.palette.axes[i]);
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
