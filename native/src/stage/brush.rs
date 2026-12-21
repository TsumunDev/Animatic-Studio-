//! Sparse project-local voxel edits. Mesh rebuilding never writes a Java region.
use super::{
    terrain::{Change, Source},
    *,
};
use std::collections::BTreeMap;
#[path = "matter.rs"]
mod matter;
#[path = "reconcile.rs"]
mod reconcile;

pub(super) const NAMES: [&str; terrain::BLOCKS.len()] = [
    "Air",
    "Herbe",
    "Terre",
    "Pierre",
    "Sable",
    "Planches",
    "Bûche",
    "Pierres",
    "Mousse",
    "Dalle chêne · bas",
    "Dalle chêne · haut",
    "Eau · source",
    "Porte chêne · fermée",
    "Porte fermée · haut",
    "Porte chêne · ouverte",
    "Porte ouverte · haut",
    "Verre",
    "Lampe · allumée",
    "Lampe · éteinte",
];
type Rebuild = JoinHandle<R<(terrain::Mesh, performance::Floor)>>;
pub struct Brush {
    pub source: Arc<Source>,
    pub(super) applied: Vec<Change>,
    job: Option<(Vec<Change>, Rebuild)>,
    pub mode: usize,
    material: u8,
    radius: i32,
    pub compare: bool,
    reset: bool,
    sample: Option<terrain::Hit>,
    target: u8,
    slice: bool,
    ceiling: i32,
    failed: Option<Vec<Change>>,
    conflict: Option<reconcile::Conflict>,
    matter: matter::Comparison,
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
        (self.mode == 5 && !self.busy())
            .then(|| (p.cell, self.source.inspect_hit(p, &self.applied)))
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
            target: 1,
            slice: false,
            ceiling: 64,
            failed: None,
            conflict: None,
            matter: Default::default(),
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
        let shot = self
            .board
            .doc
            .cut
            .locate(self.board.doc.pos.head)
            .map(|(i, _)| self.board.doc.cut.shots[i].id);
        let brush = &mut self.brush;
        let next = if brush.compare {
            std::borrow::Cow::Borrowed(&[][..])
        } else {
            self.board.doc.cut.cast.patch(shot)
        };
        if brush.failed.as_deref() != Some(next.as_ref()) {
            brush.failed = None;
        }
        if brush.job.as_ref().is_some_and(|(_, h)| h.is_finished()) {
            let (patch, task) = brush.job.take().unwrap();
            if patch != next.as_ref() {
                ui.ctx().request_repaint();
                return;
            }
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
                brush.failed = Some(patch);
                brush.compare = false;
                self.board.error(message);
                return;
            } else {
                brush.sample = None;
                brush.matter = Default::default();
                brush.applied = patch;
            }
        }
        if brush.job.is_none() && brush.failed.is_none() && brush.applied != next.as_ref() {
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
        self.comparison(ui);
        self.terrain_layers(ui);
        self.reconcile_layer(ui);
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
            ui.weak("Vise une face · plantes croisées ignorées · Échap pour quitter");
            if let Some(pos) = b.sample {
                ui.label(b.source.inspect_hit(pos, &b.applied));
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("voxel")
                .width(85.)
                .selected_text(NAMES[b.material as usize])
                .show_ui(ui, |ui| {
                    for (i, n) in NAMES.iter().enumerate().skip(1) {
                        if matches!(i, 13 | 15) {
                            continue;
                        }
                        let available = b.source.material_ready(i as u8)
                            && (!matches!(i, 12 | 14) || b.source.material_ready((i + 1) as u8));
                        ui.add_enabled_ui(available, |ui| {
                            ui.selectable_value(&mut b.material, i as u8, *n);
                        })
                        .response
                        .on_disabled_hover_text("Modèle Java absent de cette sélection.");
                    }
                });
            ui.add(
                egui::DragValue::new(&mut b.radius)
                    .range(0..=6)
                    .prefix("Rayon  ")
                    .suffix(" bl."),
            );
        });
        if matches!(b.material, 12 | 14) && matches!(b.mode, 1 | 3) {
            ui.weak("Porte vers le nord · charnière gauche · remplace deux blocs en hauteur.");
        }
        ui.horizontal_wrapped(|ui| {
            if ui.toggle_value(&mut b.compare, "Voir l’original").changed() {
                b.mode = 0;
            }
            if ui
                .add_enabled(
                    !b.busy(),
                    egui::Button::new(if b.reset {
                        "Confirmer"
                    } else {
                        "Effacer ce calque…"
                    }),
                )
                .clicked()
            {
                if b.reset {
                    self.board.edit(false, |cut, pos| {
                        let shot = cut.locate(pos.head).map(|(i, _)| cut.shots[i].id);
                        cut.cast.change_layer(b.target, shot, |l| {
                            if l.locked || l.muted {
                                return Err("Calque verrouillé ou masqué.".into());
                            }
                            l.cells.clear();
                            l.source.clear();
                            Ok(())
                        })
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
            "{count} blocs dans la scène · face visée · Échap pour quitter"
        ));
        ui.weak(
            "Creuser impose de l’air. Restaurer efface la retouche du calque. Peindre remplace la forme par le matériau choisi.",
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
            let hit = b.source.pick_slice(
                view,
                (mouse - rect.center()) * (2. / rect.height()),
                &b.applied,
                b.slice.then_some(b.ceiling),
            );
            if response.clicked() {
                b.sample = hit;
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
        if b.failed.is_some() || !rect.contains(mouse) {
            return;
        }
        let Some(hit) = b.source.pick_slice(
            view,
            (mouse - rect.center()) * (2. / rect.height()),
            &b.applied,
            b.slice.then_some(b.ceiling),
        ) else {
            return;
        };
        let mut center = hit.cell;
        if b.mode == 1 {
            center[hit.side / 2] += if hit.side.is_multiple_of(2) { -1 } else { 1 };
        }
        let door = matches!(b.material, 12 | 14) && matches!(b.mode, 1 | 3);
        let mut cells = Vec::new();
        let mut valid = true;
        let painter = ui.painter_at(rect);
        for dx in -b.radius..=b.radius {
            for dz in -b.radius..=b.radius {
                if dx * dx + dz * dz > b.radius * b.radius {
                    continue;
                }
                let [x, y, z] = center;
                let cell = [x + dx, y, z + dz];
                valid &= b.source.writable(cell);
                cells.push((cell, b.material));
                if door {
                    let upper = [cell[0], cell[1] + 1, cell[2]];
                    valid &= b.source.writable(upper);
                    cells.push((upper, b.material + 1));
                }
                let mut corners = hit.corners;
                for p in &mut corners {
                    p[0] += f64::from(dx);
                    p[2] += f64::from(dz);
                }
                let pts = corners.map(|p| motion::project(view, p, rect));
                for j in 0..4 {
                    if let (Some(a), Some(c)) = (pts[j], pts[(j + 1) % 4]) {
                        painter.line_segment([a, c], egui::Stroke::new(1.7, crate::WARN));
                    }
                }
            }
        }
        let text = if valid {
            format!("Y {} · {} blocs", center[1], cells.len())
        } else {
            "Hors cadre ou chunk absent".into()
        };
        painter.text(
            mouse + egui::vec2(12., 10.),
            egui::Align2::LEFT_TOP,
            text,
            egui::FontId::proportional(13.),
            crate::WARN,
        );
        if response.clicked() {
            self.board.edit(false, |cut, pos| {
                if !valid {
                    return Err("Zone incomplète. Aucun bloc modifié.".into());
                }
                let shot = cut.locate(pos.head).map(|(i, _)| cut.shots[i].id);
                cut.cast.change_layer(b.target, shot, |l| {
                    if l.locked || l.muted {
                        return Err("Calque verrouillé ou masqué.".into());
                    }
                    let mut edits: BTreeMap<_, _> = l.cells.iter().copied().collect();
                    let mut source: BTreeMap<_, _> = l.source.iter().cloned().collect();
                    for (cell, material) in cells {
                        if b.mode == 4 {
                            edits.remove(&cell);
                            source.remove(&cell);
                        } else {
                            let stamp = b.source.original_cell(cell).ok_or("Chunk absent.")?.0;
                            if source.get(&cell).is_some_and(|s| *s != stamp) {
                                return Err(
                                    "Source modifiée. Compare le calque au terrain Java.".into()
                                );
                            }
                            source.insert(cell, stamp);
                            edits.insert(cell, if b.mode == 2 { 0 } else { material });
                        }
                    }
                    l.cells = edits.into_iter().collect();
                    l.source = source.into_iter().collect();
                    Ok(())
                })
            });
        }
    }

    fn terrain_layers(&mut self, ui: &mut egui::Ui) {
        let cut = &self.board.doc.cut;
        let shot = cut
            .locate(self.board.doc.pos.head)
            .map(|(i, _)| cut.shots[i].id);
        let b = &mut self.brush;
        if b.failed.is_some() {
            ui.colored_label(
                crate::WARN,
                "Dernier terrain valide affiché. Annule ou réduis les retouches.",
            );
            if ui.button("Réessayer").clicked() {
                b.failed = None;
            }
        }
        let layers = cut.cast.layers.as_ref();
        ui.weak("Calque cible · source Java en lecture seule");
        if let Some(revision) = b.source.relief_revision {
            ui.label(format!("Relief de Carte · r{revision}"));
        }
        let mut action = None;
        let mut erase = None;
        for i in 0..3 {
            let layer = layers.and_then(|l| match i {
                0 => Some(&l.base),
                1 => Some(&l.event),
                _ => shot.and_then(|id| l.shots.get(&id)),
            });
            let count = layer.map_or_else(
                || {
                    if i == 1 && layers.is_none() {
                        cut.cast.changes.len()
                    } else {
                        0
                    }
                },
                |l| l.cells.len(),
            );
            if b.target == i
                && let Some(l) = layer
                && !l.cells.is_empty()
            {
                ui.collapsing("Retouches du calque…", |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("layer-cell-list")
                        .max_height(115.)
                        .show_rows(ui, 20., l.cells.len(), |ui, range| {
                            for row in range {
                                let (pos, id) = l.cells[row];
                                ui.horizontal(|ui| {
                                    if ui
                                        .add_enabled(
                                            !l.locked && !l.muted,
                                            egui::Button::new("Retirer"),
                                        )
                                        .clicked()
                                    {
                                        erase = Some(pos);
                                    }
                                    ui.label(format!("{pos:?} · {}", NAMES[usize::from(id)]));
                                });
                            }
                        });
                });
            }
            let name = match i {
                0 => "Lieu".to_owned(),
                1 => "État".to_owned(),
                _ => shot.map_or("Plan".into(), |id| format!("P{id:02}")),
            };
            let mut mute = layer.is_some_and(|l| l.muted);
            let mut lock = layer.is_some_and(|l| l.locked);
            ui.add_enabled_ui(i != 2 || shot.is_some(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_value(&mut b.target, i, format!("{name} · {count}"))
                        .changed()
                    {
                        b.reset = false;
                    }
                    if ui.checkbox(&mut mute, "Masquer").changed()
                        || ui.checkbox(&mut lock, "Verrou").changed()
                    {
                        action = Some((i, mute, lock));
                    }
                });
            });
        }
        if let Some(p) = erase {
            self.board.edit(false, |cut, _| {
                cut.cast.change_layer(b.target, shot, |l| {
                    if l.locked || l.muted {
                        return Err("Calque verrouillé ou masqué.".into());
                    }
                    l.cells.retain(|v| v.0 != p);
                    l.source.retain(|v| v.0 != p);
                    Ok(())
                })
            });
        }
        if b.target == 2 {
            ui.weak(
                "Plan courant uniquement. Les plans différents demandent des transferts séparés.",
            );
        }
        if let Some((index, mute, lock)) = action {
            self.board.edit(false, |cut, _| {
                cut.cast.change_layer(index, shot, |l| {
                    l.muted = mute;
                    l.locked = lock;
                    Ok(())
                })
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut b.slice, "Viser sous Y").on_hover_text(
                "Ignore les blocs plus hauts pour la visée, sans modifier le décor.",
            );
            if b.slice {
                ui.add(egui::DragValue::new(&mut b.ceiling).range(-2048..=2047));
            }
        });
    }
}
