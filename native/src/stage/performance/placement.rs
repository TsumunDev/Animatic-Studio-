//! Both the OS and the local browser use the same validated import path.
use super::*;
use std::path::{Path, PathBuf};

const DROP_HINT: &str = "Dépose un seul .bbmodel sur le sol en vue libre ou utilise « + Blockbench… » puis « Placer au clic ».";

fn external(files: &[egui::DroppedFileHandle]) -> R<Option<PathBuf>> {
    match files {
        [] => Ok(None),
        [file]
            if file.path().is_absolute()
                && file
                    .path()
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("bbmodel")) =>
        {
            Ok(Some(file.path().to_path_buf()))
        }
        _ => Err(DROP_HINT.into()),
    }
}

fn ground_target(
    floor: &Floor,
    view: View,
    rect: egui::Rect,
    point: Option<egui::Pos2>,
) -> Option<Point> {
    let point = point.filter(|p| rect.contains(*p) && rect.height() > 1. && rect.width() > 1.)?;
    let uv = (point - rect.center()) * (2. / rect.height());
    let (eye, _) = motion::ray(view, uv);
    // The top-surface index cannot identify lower decks. Never lift a drop above the ray origin.
    floor.hit(view, uv).filter(|p| p[1] <= eye[1])
}

// OLE drops may omit cursor coordinates. Never reuse the previous frame's pointer.
fn fresh_pointer(events: &[egui::Event]) -> Option<egui::Pos2> {
    for event in events.iter().rev() {
        match event {
            egui::Event::PointerMoved(pos) => return Some(*pos),
            egui::Event::PointerGone => return None,
            _ => {}
        }
    }
    None
}

impl Editor {
    pub(in crate::stage) fn awaiting_drop(&self) -> bool {
        self.deferred_drop.is_some()
    }
}

impl Live {
    pub(in crate::stage) fn blockbench_drop(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
        free: bool,
    ) -> bool {
        let files = ui.input_mut(|input| std::mem::take(&mut input.raw.dropped_files));
        let hover = response.dnd_hover_payload::<blockbench::LocalModel>();
        let released = response.dnd_release_payload::<blockbench::LocalModel>();
        if let Some(file) = released.as_ref().or(hover.as_ref()) {
            let cursor = ui.input(|i| i.pointer.hover_pos());
            let prefs = crate::studio::theme::workshop(ui.ctx());
            let pos = ground_target(&self.floor, self.rig.free, rect, cursor).map(|mut p| {
                if prefs.snap {
                    p[0] = p[0].floor() + 0.5;
                    p[2] = p[2].floor() + 0.5;
                }
                p
            });
            let valid = free
                && !self.dirty()
                && !self.gizmo_active()
                && self.pose_preview().is_none()
                && !self.editor.delete
                && self.editor.pending_model.is_none()
                && self.editor.replacement.is_none()
                && !self.editor.poses.comparing()
                && !crate::studio::theme::settings_open(ui.ctx())
                && !ui.input(|i| i.key_pressed(egui::Key::Escape));
            if let Some(p) = pos.filter(|_| valid && file.clip.is_none()) {
                if !self
                    .editor
                    .drag_preview
                    .as_ref()
                    .is_some_and(|(id, _)| id == &file.digest)
                {
                    match file.open().and_then(|c| c.import(None)) {
                        Ok(asset) => {
                            let mut model = blockbench::Turntable::new(asset);
                            model.item.keys[0].clip = 0;
                            model.item.keys[0].yaw = f32::from(prefs.yaw);
                            self.editor.drag_preview = Some((file.digest, model));
                        }
                        Err(e) => {
                            self.board.error(e);
                            return true;
                        }
                    }
                }
                if let Some((_, model)) = &self.editor.drag_preview {
                    model.ghost(ui, rect, self.rig.free, p);
                    if let Some(point) = motion::project(self.rig.free, p, rect) {
                        ui.painter_at(rect).circle_stroke(
                            point,
                            6.,
                            egui::Stroke::new(2., crate::WARN),
                        );
                    }
                }
                if released.is_some() {
                    self.editor.drag_preview = None;
                    match file.open() {
                        Ok(mut c) => match c.import(None) {
                            Ok(asset) if prefs.precision => {
                                let mut model = blockbench::Turntable::new(asset);
                                model.item.keys[0].clip = 0;
                                model.item.keys[0].yaw = f32::from(prefs.yaw);
                                c.preview = Some(model);
                                self.editor.as_prop = file.prop;
                                self.editor.pending_model = Some((c, Some(p)));
                                self.editor.browser = false;
                            }
                            Ok(asset) => self.add_stage_model(
                                if file.prop { ACTORS } else { 0 },
                                Some(asset),
                                Some(p),
                                (f32::from(prefs.yaw), 0),
                            ),
                            Err(e) => self.board.error(e),
                        },
                        Err(e) => self.board.error(e),
                    }
                }
            } else {
                ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
                if released.is_some() {
                    self.board.error("Dépôt impossible. Vise le sol en vue libre ou la piste de l’acteur pour une animation.".into());
                }
            }
            return true;
        }
        self.editor.drag_preview = None;
        if files.is_empty() && !self.editor.awaiting_drop() {
            if free
                && let Some((catalog, target)) = &mut self.editor.pending_model
                && let Some(model) = &catalog.preview
            {
                let cursor = ground_target(&self.floor, self.rig.free, rect, response.hover_pos());
                if response.clicked() {
                    *target = cursor;
                }
                if let Some(p) = cursor.or(*target) {
                    model.ghost(ui, rect, self.rig.free, p);
                }
                return true;
            }
            return false;
        }
        if !free
            || self.dirty()
            || self.gizmo_active()
            || self.pose_preview().is_some()
            || self.editor.delete
            || self.editor.replacement.is_some()
            || self.editor.poses.comparing()
            || crate::studio::theme::settings_open(ui.ctx())
        {
            self.editor.deferred_drop = None;
            self.board.error(DROP_HINT.into());
            return true;
        }
        let waiting = self.editor.deferred_drop.take();
        let (path, point) = match external(&files) {
            Ok(Some(path)) => (path, ui.input(|i| fresh_pointer(&i.events))),
            Ok(None) => {
                if let Some(path) = waiting {
                    if ui.input(|i| {
                        i.key_pressed(egui::Key::Escape)
                            || (i.pointer.any_pressed() && !response.contains_pointer())
                    }) {
                        return true;
                    }
                    (
                        path,
                        response
                            .interact_pointer_pos()
                            .filter(|_| response.clicked()),
                    )
                } else {
                    return false;
                }
            }
            Err(error) => {
                self.board.error(error);
                return true;
            }
        };
        if point.is_none() {
            self.editor.deferred_drop = Some(path);
            ui.ctx()
                .layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::unique("confirm-model-drop"),
                ))
                .with_clip_rect(rect)
                .text(
                    rect.center_top() + egui::vec2(0., 36.),
                    egui::Align2::CENTER_TOP,
                    "Blockbench · Clique sur le sol pour placer le modèle · Échap pour annuler",
                    egui::FontId::proportional(15.),
                    crate::WARN,
                );
            return true;
        }
        if response.contains_pointer()
            && let Some(position) = ground_target(&self.floor, self.rig.free, rect, point)
        {
            self.begin_model_import(&path, Some(position));
        } else {
            self.board.error(DROP_HINT.into());
        }
        ui.ctx().request_repaint();
        true
    }

    pub(super) fn begin_model_import(&mut self, path: &Path, target: Option<Point>) {
        match blockbench::Catalog::open(path) {
            Ok(catalog) => {
                self.editor.open = true;
                self.editor.as_prop = false;
                self.editor.pending_model = Some((catalog, target));
            }
            Err(e) => self.board.error(e),
        }
    }

    pub(super) fn add_stage_model(
        &mut self,
        model: usize,
        imported: Option<blockbench::Asset>,
        target: Option<Point>,
        pose: (f32, usize),
    ) {
        let view = self.rig.free;
        let position = if let Some(position) = target {
            if self.floor.ground(position[0], position[2]) != Some(position[1]) {
                self.board
                    .error("Le sol a changé. Dépose à nouveau le modèle.".into());
                return;
            }
            position
        } else {
            self.floor.hit(view, egui::Vec2::ZERO).unwrap_or_else(|| {
                let f = motion::basis(view)[2];
                std::array::from_fn(|i| view.eye[i] + f[i] as f64 * 5.)
            })
        };
        let id = self.board.doc.cut.cast.next;
        self.board.edit(false, |cut, pos| {
            pos.focus = Some(id);
            let mut item = Item::new(id, model, position);
            if let Some(asset) = imported {
                item.name = asset.name().chars().take(32).collect();
                (item.keys[0].yaw, item.keys[0].clip) = pose;
                item.skin = 0;
                item.asset = Some(asset);
            }
            cut.cast.items.push(item);
            cut.cast.next += 1;
            Ok(())
        });
        if self.board.doc.cut.cast.items.iter().any(|s| s.id == id) {
            self.brush.mode = 0;
            self.brush.compare = false;
            self.editor.open = true;
            self.editor.select(id);
            self.editor.browser = false;
            self.editor.place = target.is_none();
            self.solo = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn external_drop_requires_a_current_pointer_or_an_explicit_click() {
        let point = egui::pos2(10., 15.);
        assert_eq!(fresh_pointer(&[]), None);
        assert_eq!(
            fresh_pointer(&[egui::Event::PointerMoved(point)]),
            Some(point)
        );
        assert_eq!(
            fresh_pointer(&[egui::Event::PointerMoved(point), egui::Event::PointerGone]),
            None
        );
    }
    #[test]
    fn only_a_single_native_path_is_accepted() {
        #[derive(Debug)]
        struct NativePath(PathBuf);
        impl egui::DroppedFile for NativePath {
            fn path(&self) -> &Path {
                &self.0
            }
            fn bytes(&self) -> Result<Vec<u8>, String> {
                panic!("validate the path before reading")
            }
        }
        let path = std::env::temp_dir().join("example.bbmodel");
        let file: egui::DroppedFileHandle = std::sync::Arc::new(NativePath(path.clone()));
        assert_eq!(external(std::slice::from_ref(&file)).unwrap(), Some(path));
        assert!(external(&[file.clone(), file]).is_err());
        assert!(external(&[std::sync::Arc::new(NativePath("bad.txt".into()))]).is_err());
        assert_eq!(external(&[]).unwrap(), None);
    }

    #[test]
    fn drop_uses_the_inner_viewport_and_never_falls_back_to_the_center() {
        let mut mesh = Mesh {
            quality: Default::default(),
            atlas: Default::default(),
            vertices: vec![],
            indices: vec![],
            min: [0.; 3],
            max: [0.; 3],
            missing: 0,
        };
        for position in [[0., 1., 0.], [0., 1., 10.], [10., 1., 10.], [10., 1., 0.]] {
            mesh.vertices.push(Vertex {
                position,
                color: [0, 0, 0, 255],
                uv: [0.; 2],
                rect: [0; 4],
            });
        }
        let floor = Floor::new(&mesh, [-20, 51, 100]);
        let view = View {
            eye: [-15.5, 56., 100.5],
            pitch: 45.,
            ortho: true,
            scale: 8.,
            ..Default::default()
        };
        let rect = egui::Rect::from_min_size(egui::pos2(45., 72.), egui::vec2(640., 360.));
        let center = ground_target(&floor, view, rect, Some(rect.center())).unwrap();
        let other = ground_target(
            &floor,
            view,
            rect,
            Some(rect.center() + egui::vec2(90., 0.)),
        )
        .unwrap();
        assert_ne!(other[0], center[0]);
        assert_eq!(other[1], 52.);
        assert!(
            ground_target(
                &floor,
                View {
                    eye: [-15.5, 51.5, 100.5],
                    ..view
                },
                rect,
                Some(rect.center())
            )
            .is_none()
        );
        assert!(ground_target(&floor, view, rect, None).is_none());
        assert!(ground_target(&floor, view, rect, Some(egui::Pos2::ZERO)).is_none());
        assert!(
            ground_target(
                &floor,
                View {
                    eye: [300.; 3],
                    ..view
                },
                rect,
                Some(rect.center())
            )
            .is_none()
        );
    }
}
