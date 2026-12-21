//! Logical cells include all subdivided pieces. The source lot stays read-only.
use crate::{JobResult, Notice, Studio, backend::Tools};
use eframe::egui;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::PathBuf,
};

#[derive(Deserialize)]
struct Manifest {
    format: String,
    world_origin_xz: [i32; 2],
    tiles: Vec<Tile>,
}
#[derive(Deserialize)]
struct Tile {
    grid: [u32; 2],
    status: String,
    #[serde(default)]
    quads: u64,
    #[serde(default)]
    bytes: u64,
    #[serde(default)]
    missing_faces: Option<u64>,
    foreground: Option<bool>,
}
#[derive(Default, Clone, Copy)]
struct Cost {
    files: u32,
    faces: u64,
    bytes: u64,
    fallback: u64,
}
impl Cost {
    fn fits(self) -> bool {
        self.files > 0
            && self.files <= 128
            && self.faces <= 12_000_000
            && self.bytes <= 1536 * 1024 * 1024
    }
    fn add(&mut self, c: Self) {
        self.files += c.files;
        self.faces += c.faces;
        self.bytes += c.bytes;
        self.fallback += c.fallback;
    }
}
type Cell = [u32; 2];
pub struct Lot {
    pub root: PathBuf,
    cells: BTreeMap<Cell, Cost>,
    selected: BTreeSet<Cell>,
    foreground: BTreeSet<Cell>,
    pub origin: [i32; 3],
    default_origin: [i32; 3],
}
impl Lot {
    pub fn load(root: PathBuf) -> Result<Self, String> {
        let mut buf = Vec::new();
        let file = fs::File::open(root.join("manifest.json"))
            .map_err(|_| "Choisis un dossier contenant manifest.json.")?;
        file.take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut buf)
            .map_err(|e| e.to_string())?;
        if buf.len() > 32 * 1024 * 1024 {
            return Err("Manifeste trop volumineux".into());
        }
        let m: Manifest =
            serde_json::from_slice(&buf).map_err(|e| format!("Manifeste illisible · {e}"))?;
        Self::from_manifest(root, m)
    }
    fn from_manifest(root: PathBuf, m: Manifest) -> Result<Self, String> {
        if !matches!(
            m.format.as_str(),
            "geonexis-tiled-blend/1" | "geonexis-tiled-blend/2"
        ) || m.tiles.len() > 16384
        {
            return Err("Format ou taille du lot non pris en charge".into());
        }
        let [x, z] = m.world_origin_xz;
        let mut cells = BTreeMap::<Cell, Cost>::new();
        let mut foreground = BTreeSet::new();
        for t in m.tiles {
            match t.status.as_str() {
                "empty_geometry" | "no_stored_chunks" => continue,
                "written"
                    if t.quads > 0
                        && t.quads <= u32::MAX as u64
                        && t.bytes > 0
                        && t.bytes <= u32::MAX as u64
                        && t.missing_faces.unwrap_or(0) <= t.quads => {}
                _ => return Err("Compteurs ou état de secteur invalides".into()),
            }
            cells.entry(t.grid).or_default().add(Cost {
                files: 1,
                faces: t.quads,
                bytes: t.bytes,
                fallback: t.missing_faces.unwrap_or(0),
            });
            if t.foreground.unwrap_or(true) {
                foreground.insert(t.grid);
            }
        }
        if cells.is_empty() {
            return Err("Aucun secteur écrit".into());
        }
        Ok(Self {
            root,
            selected: cells.keys().copied().collect(),
            cells,
            foreground,
            origin: [x, 0, z],
            default_origin: [x, 0, z],
        })
    }
    fn cost(&self) -> Cost {
        let mut total = Cost::default();
        for key in &self.selected {
            total.add(self.cells[key]);
        }
        total
    }
    pub fn grids(&self) -> impl Iterator<Item = &Cell> {
        self.selected.iter()
    }
    pub fn fits(&self) -> bool {
        self.cost().fits()
    }
    pub fn faces(&self) -> u64 {
        self.cost().faces
    }
    fn select_center(&mut self) {
        let middle = [0, 1].map(|i| {
            let lo = self.cells.keys().map(|g| g[i]).min().unwrap();
            let hi = self.cells.keys().map(|g| g[i]).max().unwrap();
            lo + (hi - lo) / 2
        });
        self.selected = self
            .cells
            .keys()
            .copied()
            .filter(|[x, z]| x.abs_diff(middle[0]) <= 1 && z.abs_diff(middle[1]) <= 1)
            .collect();
    }
    fn panel(&mut self, ui: &mut egui::Ui) -> bool {
        ui.label(self.root.display().to_string());
        ui.horizontal(|ui| {
            if ui.button("Tous").clicked() {
                self.selected = self.cells.keys().copied().collect();
            }
            if ui.button("Aucun").clicked() {
                self.selected.clear();
            }
            if ui.button("Centre 3 × 3").clicked() {
                self.select_center();
            }
            if ui.button("Premier plan").clicked() {
                self.selected.clone_from(&self.foreground);
            }
        });
        egui::ScrollArea::both().max_height(280.).show(ui, |ui| {
            let mut ordered: Vec<_> = self.cells.iter().collect();
            ordered.sort_by_key(|([x, z], _)| (*z, *x));
            egui::Grid::new("sector-grid").show(ui, |ui| {
                let mut row = None;
                for (&cell, c) in ordered {
                    if row.is_some_and(|r| r != cell[1]) {
                        ui.end_row();
                    }
                    row = Some(cell[1]);
                    let [x, z] = cell;
                    let mut checked = self.selected.contains(&cell);
                    if ui
                        .checkbox(&mut checked, format!("{x},{z}"))
                        .on_hover_text(format!("{} faces · {} fichier(s)", c.faces, c.files))
                        .changed()
                    {
                        if checked {
                            self.selected.insert(cell);
                        } else {
                            self.selected.remove(&cell);
                        }
                    }
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label("Origine Minecraft");
            for (axis, v) in ["X", "Y", "Z"].into_iter().zip(&mut self.origin) {
                ui.add(
                    egui::DragValue::new(v)
                        .prefix(axis)
                        .range(-30_000_000..=30_000_000),
                );
            }
            if ui.button("Origine du lot").clicked() {
                self.origin = self.default_origin;
            }
        });
        let c = self.cost();
        ui.label(format!(
            "{} secteurs · {} fichiers · {} faces dont {} de secours · {} Mio source",
            self.selected.len(),
            c.files,
            c.faces,
            c.fallback,
            c.bytes / 1048576
        ));
        ui.small(
            "Détail et hauteur du lot conservés. Une grande scène peut ralentir la navigation.",
        );
        if !c.fits() {
            ui.label("Choisis 1 à 128 fichiers, au maximum 12 M de faces et 1 536 Mio.");
        }
        ui.add_enabled(c.fits(), egui::Button::new("Créer le .blend…"))
            .clicked()
    }
}
impl Studio {
    pub fn select_lot(&mut self, root: PathBuf) {
        self.lot = None;
        self.last_blend = None;
        match Lot::load(root) {
            Ok(lot) => {
                self.lot = Some(lot);
                self.notice = Notice::new("Sélectionne les secteurs à réunir.".to_string());
            }
            Err(e) => self.notice = Notice::error(e),
        }
    }
    pub fn sector_window(&mut self, ctx: &egui::Context) {
        let Some(lot) = &mut self.lot else { return };
        let mut open = true;
        let mut create = false;
        egui::Window::new("Secteurs Blender")
            .open(&mut open)
            .default_width(510.)
            .show(ctx, |ui| {
                create = lot.panel(ui);
                ui.checkbox(&mut self.open_when_ready, "Ouvrir Blender après création");
            });
        if !open {
            self.lot = None;
            return;
        }
        if !create || self.exporting {
            return;
        }
        let Some(tools) = self.tools.clone() else {
            self.notice = Notice::error("Vérifie les outils.");
            return;
        };
        let Some(mut out) = rfd::FileDialog::new()
            .add_filter("Blender", &["blend"])
            .set_file_name("Animatic Studio.blend")
            .save_file()
        else {
            return;
        };
        if out.extension().is_none() {
            out.set_extension("blend");
        }
        let lot = self.lot.take().unwrap();
        self.assemble(ctx, tools, lot, out);
    }
    fn assemble(&mut self, ctx: &egui::Context, tools: Tools, lot: Lot, out: PathBuf) {
        self.exporting = true;
        self.notice = Notice::new(format!("Assemblage de {} faces…", lot.faces()));
        let tx = self.tx.clone();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let result = tools.assemble(&lot, &out);
            let _ = tx.send(JobResult::Blend(result));
            repaint.request_repaint();
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn subdivision_keeps_origin_and_full_detail() {
        let m = serde_json::from_str(
            r#"{"format":"geonexis-tiled-blend/2","world_origin_xz":[2160,-528],"tiles":[
        {"grid":[1,2],"status":"written","bytes":42,"quads":9000000},
        {"grid":[1,2],"status":"written","bytes":52,"quads":433862},
        {"grid":[2,2],"status":"written","bytes":52,"quads":3000000,"foreground":false}]}"#,
        )
        .unwrap();
        let mut lot = Lot::from_manifest(PathBuf::new(), m).unwrap();
        assert!(!lot.cost().fits());
        lot.selected.clone_from(&lot.foreground);
        assert!(lot.cost().fits());
        assert_eq!(
            (lot.cost().files, lot.faces(), lot.origin),
            (2, 9433862, [2160, 0, -528])
        );
        lot.select_center();
        assert_eq!(lot.selected.len(), 2);
        lot.selected.clear();
        assert!(!lot.cost().fits());
    }

    #[test]
    #[ignore = "Requires a trusted tiled fixture, Blender and an empty destination"]
    fn real_bridge() {
        let mut lot = Lot::load(std::env::var_os("GX_LOT").unwrap().into()).unwrap();
        let tools = Tools::discover(None, None, None, None).unwrap();
        let out = PathBuf::from(std::env::var_os("GX_DEST").unwrap());
        lot.select_center();
        lot.origin[1] = 64;
        assert!(
            tools
                .assemble(&lot, &lot.root.join("forbidden.blend"))
                .is_err()
        );
        let result = tools.assemble(&lot, &out).unwrap();
        assert_eq!(result.quads, lot.faces());
        assert!(tools.assemble(&lot, &out).is_err());
    }
}
