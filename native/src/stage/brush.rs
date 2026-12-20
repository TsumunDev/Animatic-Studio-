//! Sparse project-local voxel edits. Mesh rebuilding never writes a Java region.
use super::{
    terrain::{Change, Source},
    *,
};
use std::collections::BTreeMap;

pub(super) const NAMES: [&str; 9] = [
    "Air", "Herbe", "Terre", "Pierre", "Sable", "Planches", "Bûche", "Pierres", "Mousse",
];
type Rebuild = JoinHandle<R<(terrain::Mesh, performance::Floor)>>;
pub struct Brush {
    pub source: Arc<Source>,
    applied: Vec<Change>,
    job: Option<(Vec<Change>, Rebuild)>,
    pub mode: usize,
    material: u8,
    radius: i32,
    pub compare: bool,
    reset: bool,
    sample: Option<[i32; 3]>,
}
impl Brush {
    pub(super) fn pivot(&self, view: View, uv: egui::Vec2) -> Option<[f64; 3]> {
        if self.busy() {
            return None;
        }
        let hit = self.source.pick(view, uv, &self.applied)?;
        Some(std::array::from_fn(|i| {
            (hit.corners[0][i] + hit.corners[2][i]) * 0.5
        }))
    }
    pub(super) fn inspected(&self) -> Option<([i32; 3], String)> {
        let p = self.sample?;
        (self.mode == 5 && !self.busy()).then(|| (p, self.source.inspect(p, &self.applied)))
    }
    pub(super) fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn new(source: Source, applied: Vec<Change>) -> Self {
        Self {
            source: Arc::new(source),
            applied,
            job: None,
            mode: 0,
            material: 1,
            radius: 0,
            compare: false,
            reset: false,
            sample: None,
        }
    }
}
pub fn validate(changes: &[Change]) -> bool {
    changes.len() <= 4096
        && changes.windows(2).all(|s| s[0].0 < s[1].0)
        && changes.iter().all(|&([x, y, z], i)| {
            (-30_000_000..30_000_000).contains(&x)
                && (-30_000_000..30_000_000).contains(&z)
                && (-2048..=2047).contains(&y)
                && usize::from(i) < NAMES.len()
        })
}
impl Live {
    pub(super) fn refresh_ground(&mut self, ui: &egui::Ui, state: Option<&RenderState>) {
        let brush = &mut self.brush;
        if brush.job.as_ref().is_some_and(|(_, h)| h.is_finished()) {
            let (patch, task) = brush.job.take().unwrap();
            let result = task
                .join()
                .unwrap_or_else(|_| Err("Reconstruction interrompue.".into()))
                .and_then(|(mesh, floor)| {
                    self.scene = gpu::Scene::upload(
                        state.ok_or("GPU absent")?.clone(),
                        &mesh,
                        self.floor.origin,
                    )?;
                    self.floor = floor;
                    self.quads = mesh.indices.len() / 6;
                    Ok(())
                });
            if let Err(message) = result {
                if self.board.doc.cut.cast.changes == patch {
                    self.board.edit(false, |cut, _| {
                        cut.cast.changes = brush.applied.clone();
                        Ok(())
                    });
                }
                brush.compare = false;
                self.board.error(message);
            } else {
                brush.applied = patch;
            }
        }
        let next = if brush.compare {
            &[][..]
        } else {
            &self.board.doc.cut.cast.changes
        };
        if brush.job.is_none() && brush.applied != next {
            let patch = next.to_vec();
            let src = brush.source.clone();
            let origin = self.floor.origin;
            let task = thread::spawn(move || {
                let mesh = src.mesh(&patch, &AtomicBool::new(false))?;
                let floor = performance::Floor::new(&mesh, origin);
                Ok((mesh, floor))
            });
            brush.job = Some((next.to_vec(), task));
        }
        if brush.job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
    }
    pub(super) fn terrain_panel(&mut self, ui: &mut egui::Ui) {
        let count = self.board.doc.cut.cast.changes.len();
        let b = &mut self.brush;
        ui.horizontal_wrapped(|ui| {
            for (i, label) in ["Lever", "Creuser", "Peindre", "Restaurer", "Inspecter"]
                .iter()
                .enumerate()
            {
                if ui.selectable_label(b.mode == i + 1, *label).clicked() {
                    b.mode = if b.mode == i + 1 { 0 } else { i + 1 };
                    self.editor.place = false;
                    b.compare = false;
                    self.solo = false;
                }
            }
        });
        if b.mode == 5 {
            ui.weak("Vise une face · plantes ignorées · Échap pour quitter");
            if let Some(pos) = b.sample {
                ui.label(b.source.inspect(pos, &b.applied));
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("voxel")
                .width(85.)
                .selected_text(NAMES[b.material as usize])
                .show_ui(ui, |ui| {
                    for (i, n) in NAMES.iter().enumerate().skip(1) {
                        ui.selectable_value(&mut b.material, i as u8, *n);
                    }
                });
            ui.add(
                egui::DragValue::new(&mut b.radius)
                    .range(0..=6)
                    .prefix("Rayon  ")
                    .suffix(" bl."),
            );
        });
        ui.horizontal_wrapped(|ui| {
            if ui.toggle_value(&mut b.compare, "Voir l’original").changed() {
                b.mode = 0;
            }
            if ui
                .add_enabled(
                    count > 0,
                    egui::Button::new(if b.reset {
                        "Confirmer"
                    } else {
                        "Tout restaurer…"
                    }),
                )
                .clicked()
            {
                if b.reset {
                    self.board.edit(false, |cut, _| {
                        cut.cast.changes.clear();
                        Ok(())
                    });
                }
                b.reset = !b.reset;
            }
            if b.reset && ui.button("Annuler").clicked() {
                b.reset = false;
            }
        });
        if b.job.is_some() {
            ui.spinner();
        }
        ui.weak(format!(
            "{count} / 4096 blocs · surface supérieure · Échap pour quitter"
        ));
        ui.weak(
            "Les retouches restent dans le projet. Restaurer rétablit toute la colonne de blocs.",
        );
    }
    pub(super) fn brush_overlay(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
    ) {
        let b = &mut self.brush;
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            b.mode = 0;
            return;
        }
        let Some(mouse) = response.hover_pos() else {
            return;
        };
        if b.job.is_some() {
            return;
        }
        let view = self.rig.free;
        if b.mode == 5 {
            let hit = b.source.pick(
                view,
                (mouse - rect.center()) * (2. / rect.height()),
                &b.applied,
            );
            if response.clicked() {
                b.sample = hit.as_ref().map(|h| h.cell);
            }
            if let Some(h) = hit {
                let pts = h.corners.map(|p| motion::project(view, p, rect));
                let painter = ui.painter_at(rect);
                for i in 0..4 {
                    if let (Some(a), Some(c)) = (pts[i], pts[(i + 1) % 4]) {
                        painter.line_segment([a, c], egui::Stroke::new(1.7, crate::WARN));
                    }
                }
            }
            return;
        }
        let Some([x, _, z]) = self
            .floor
            .hit(view, (mouse - rect.center()) * (2. / rect.height()))
        else {
            return;
        };
        let painter = ui.painter_at(rect);
        let mut cells = Vec::new();
        let radius = b.radius;
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                if dx * dx + dz * dz > b.radius * b.radius {
                    continue;
                }
                let (x, z) = (x.floor() as i32 + dx, z.floor() as i32 + dz);
                let Some(y) = self.floor.ground(x as f64, z as f64) else {
                    continue;
                };
                let pos = [x, y.ceil() as i32 - i32::from(b.mode != 1), z];
                if !b.source.contains(pos) {
                    continue;
                }
                cells.push(pos);
                let points = [[0., 0.], [1., 0.], [1., 1.], [0., 1.], [0., 0.]]
                    .map(|[a, c]| motion::project(view, [x as f64 + a, y, z as f64 + c], rect));
                for pair in points.windows(2) {
                    if let [Some(a), Some(c)] = pair {
                        painter.line_segment([*a, *c], egui::Stroke::new(1.5, crate::WARN));
                    }
                }
            }
        }
        if response.clicked() && !cells.is_empty() {
            self.board.edit(false, |cut, _| {
                let mut edits: BTreeMap<_, _> = cut.cast.changes.iter().copied().collect();
                for cell in cells {
                    if b.mode == 4 {
                        edits.retain(|p, _| p[0] != cell[0] || p[2] != cell[2]);
                    } else {
                        edits.insert(cell, if b.mode == 2 { 0 } else { b.material });
                    }
                }
                if edits.len() > 4096 {
                    return Err("Le décor accepte 4096 blocs retouchés.".into());
                }
                cut.cast.changes = edits.into_iter().collect();
                Ok(())
            });
        }
    }
}
