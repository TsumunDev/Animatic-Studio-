use super::*;
use crate::{WARN, studio::theme};
use egui::{Align2, Button, Color32 as C, FontId, Key, Rect, RichText, Stroke, Ui, vec2};
mod framing;
use framing::{framing, properties, tag};
impl Live {
    pub(super) fn ui(&mut self, ui: &mut Ui) -> Option<Destination> {
        let ctx = ui.ctx().clone();
        if self.transfer.as_ref().is_some_and(|w| w.is_finished()) {
            let r = self
                .transfer
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Copie interrompue.".into()));
            match r {
                Ok(path) => {
                    self.failed = false;
                    self.notice = format!("Copie vérifiée · {}", path.display());
                    self.last_copy = Some(path);
                }
                Err(e) => self.message(Err(e)),
            }
        }
        let mut leave = None;
        if !self.gizmo_active() {
            self.board.keys(&ctx, &self.project.root, !self.dirty());
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            self.cancel_gizmo();
        }
        self.board.finish_frame(&ctx, &self.project);
        if ctx.input(|i| i.viewport().close_requested()) && !self.board.flush(&self.project) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.focus = false;
        }
        if ctx.input(|i| i.viewport().close_requested())
            && (self.dirty() || self.transfer.is_some())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.focus = false;
            self.notice = if self.dirty() {
                "Applique ou annule les réglages avant de fermer.".into()
            } else {
                "Attends la fin de la copie Blender.".into()
            };
        }
        let previous = self.rig.free;
        let keyboard = !self.gizmo_active() && !ctx.egui_wants_keyboard_input();
        if keyboard && self.board.mode() == Mode::Stage {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Tab)) {
                self.focus = !self.focus;
            }
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.solo = false;
                self.focus = false;
                self.delete = false;
                self.editor.cancel_delete();
                self.review.preview = None;
            }
            if !self.solo
                && !self.dirty()
                && ctx.input(|i| {
                    i.modifiers.is_none()
                        && i.events.iter().any(|e| {
                            matches!(
                                e,
                                egui::Event::Key {
                                    key: Key::C,
                                    pressed: true,
                                    repeat: false,
                                    ..
                                }
                            )
                        })
                })
            {
                self.add();
            }
            if ctx.input(|i| i.key_pressed(Key::F) && i.modifiers.is_none()) {
                self.reset();
            }
        }
        if !self.focus {
            let project_root = self
                .sharing_key()
                .unwrap_or_else(|| self.project.root.clone());
            theme::top(ui, Some(&project_root), |ui| {
                let can_leave = self.transfer.is_none() && !self.dirty();
                if ui.add_enabled(can_leave, Button::new("Projets")).clicked() {
                    leave = Some(Destination::Projects);
                }
                if ui.add_enabled(can_leave, Button::new("Carte")).clicked() {
                    leave = Some(Destination::Map);
                }
                self.workspaces(ui);
                self.share_button(ui);
                if self.board.mode() != Mode::Stage {
                    return;
                }
                ui.separator();
                if ui.button("Recadrer   F").clicked() {
                    self.reset()
                }
                if ui
                    .add_enabled(
                        !self.solo && !self.dirty(),
                        Button::new("+  Caméra   C").fill(ui.visuals().selection.bg_fill),
                    )
                    .clicked()
                {
                    self.add()
                }
                ui.toggle_value(&mut self.monitor, "Moniteur");
                ui.toggle_value(&mut self.guides, "Tiers");
                ui.toggle_value(&mut self.markers, "Repères");
                framing::lighting(ui, &mut self.light, &mut self.cast_shadow);
                self.layout_menu(ui);
                if self.layout.pin {
                    ui.add(
                        egui::DragValue::new(&mut self.speed)
                            .range(0.5..=120.)
                            .speed(0.1)
                            .suffix(" blocs/s"),
                    );
                }
                if ui.button("Immersion   Tab").clicked() {
                    self.focus = true;
                }
                if ui.available_width() > 95. {
                    let label = format!("{} / {}", self.frame.slate.series, self.frame.slate.scene);
                    ui.add(egui::Label::new(&label).truncate())
                        .on_hover_text(label);
                }
            });
            if leave.is_some() {
                self.cancel_gizmo();
                if self.last_input.is_some() {
                    self.flush();
                }
                self.board.pause();
                if self.board.flush(&self.project) {
                    return leave;
                }
                leave = None;
            }
            self.scene.set_light(if self.board.mode() == Mode::Stage {
                self.light
            } else {
                gpu::Light::Day
            });
            self.scene.set_cast_shadow(self.cast_shadow);
            self.frame_bar(ui);
            self.story_message(ui);
            if self.board.mode() != Mode::Stage {
                self.cancel_gizmo();
                self.story_page(ui);
                self.smoke.tick(&ctx);
                return None;
            }
            self.recovery_bar(ui);
            self.review_bar(ui);
            self.board.timeline(ui, &self.project.root);
            if let Some(id) = self.board.pick_actor.take()
                && !self.dirty()
            {
                self.editor.open = true;
                self.editor.select(id);
            }
            egui::Panel::bottom("stage-foot").show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(theme::accent(ui), format!("{} faces", self.quads));
                    if self.missing > 0 {ui.colored_label(WARN, format!("{} chunks absents", self.missing));}
                    ui.separator();
                    ui.label(format!("Aperçu voxel   /   {} éléments",self.board.doc.cut.cast.items.len()));
                    ui.small(self.scene.material_status());
                    ui.separator();
                    let [x,y,z]=self.rig.free.eye;
                    ui.monospace(format!("X {x:.1}   Y {y:.1}   Z {z:.1}"));
                    ui.separator();
                    ui.weak("Gauche  Orbite     Droit  Regard     Molette  Zoom     Milieu glissé  Panoramique     G / clic milieu  Pivot");
                });
            });
            let side = egui::Panel::right("stage-right")
                .default_size(f32::from(self.layout.panel))
                .max_size((ui.available_width() * 0.55).max(272.))
                .min_size(272.)
                .resizable(true)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("camera-controls")
                        .show(ui, |ui| self.side(ui));
                });
            self.layout.panel = side.response.rect.width().round() as u16;
        }
        self.scene.set_light(self.light);
        self.scene.set_cast_shadow(self.cast_shadow);
        let mut monitor_area = ctx.content_rect();
        monitor_area.min.y = ui
            .available_rect_before_wrap()
            .top()
            .min(monitor_area.bottom() - 100.);
        let monitored = self
            .review
            .preview
            .clone()
            .or_else(|| self.board.monitor())
            .or_else(|| self.edit.clone());
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(C::from_rgb(10, 13, 17)))
            .show(ui, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
                let shot = monitored.as_ref().filter(|_| self.solo);
                let captured = if self.smoke.fixed_view() {
                    true
                } else if shot.is_none() && !self.focus {
                    self.gizmo_input(motion::fit(rect, self.rig.free.aspect), &response)
                } else {
                    self.cancel_gizmo();
                    false
                };
                if shot.is_none() && !captured {
                    motion::navigate(
                        &response,
                        &mut self.rig.free,
                        &mut self.distance,
                        self.speed,
                    );
                }
                let v = shot.map_or(self.rig.free, |c| c.view);
                let inner = motion::fit(rect, v.aspect);
                #[cfg(test)]
                {
                    self.smoke.inner = Some(inner);
                }
                if shot.is_none()
                    && !captured
                    && inner.height() > 1.
                    && !response.clicked()
                    && (response.middle_clicked()
                        || (keyboard
                            && response.hovered()
                            && ctx.input(|i| i.modifiers.is_none() && i.key_pressed(Key::G))))
                    && let Some(p) = response.hover_pos().filter(|p| inner.contains(*p))
                    && let Some(point) = self
                        .brush
                        .pivot(v, (p - inner.center()) * (2. / inner.height()))
                    && motion::pivot(&mut self.rig.free, &mut self.distance, point)
                {
                    ctx.request_repaint();
                }
                self.stage_gizmo_frame();
                self.scene.paint(ui, inner, v, 0);
                if let Some(c) = shot {
                    framing(ui.painter(), inner, self.guides, self.safe);
                    if response.double_clicked() {
                        self.solo = false;
                    }
                    if !self.focus {
                        tag(
                            ui,
                            rect,
                            &format!("{}    /    double-clic pour revenir", c.name),
                            WARN,
                        );
                    }
                } else if !self.focus {
                    if self.pose_preview().is_some() {
                        tag(ui, inner, "APERÇU DE POSE", WARN);
                    } else if self.editor.open {
                        if !captured {
                            self.stage_overlay(ui, inner, &response);
                        }
                        self.gizmo_paint(ui, inner, &response);
                    }
                    if self.markers && !self.editor.open {
                        self.draw_cameras(ui, inner);
                        if !captured
                            && !self.dirty()
                            && response.clicked()
                            && let Some(p) = response
                                .interact_pointer_pos()
                                .filter(|p| inner.contains(*p))
                            && let Some(id) = self.rig.cameras.iter().find_map(|c| {
                                let point = motion::project(self.rig.free, c.view.eye, inner)?;
                                (p.distance(point) <= 10.).then_some(c.id)
                            })
                            && self.change(|r| {
                                r.selected = Some(id);
                                Ok(())
                            })
                        {
                            self.board.detach();
                            self.monitor = true;
                        }
                    }
                    if self.pose_preview().is_none() {
                        tag(ui, rect, "VUE LIBRE", theme::accent(ui));
                    }
                }
                if self.focus
                    && ui
                        .put(
                            Rect::from_min_size(rect.left_top() + vec2(9., 8.), vec2(92., 22.)),
                            Button::new("Quitter   Tab"),
                        )
                        .clicked()
                {
                    self.focus = false;
                }
            });
        if self.monitor
            && !self.solo
            && let Some(c) = monitored
        {
            let title = format!("Moniteur  /  {}", c.name);
            let mut solo = false;
            let monitor = egui::Window::new(title)
                .id(egui::Id::unique("stage-monitor"))
                .open(&mut self.monitor)
                .constrain_to(monitor_area)
                .default_pos(self.layout.position(monitor_area))
                .min_width(156.)
                .default_width(f32::from(self.layout.monitor).min(ctx.content_rect().width() * 0.8))
                .resizable([true, false])
                .collapsible(true)
                .show(&ctx, |ui| {
                    let w = ui.available_width();
                    let (outer, resp) = ui.allocate_exact_size(
                        vec2(w, (w / c.view.aspect).min(350.)),
                        egui::Sense::click(),
                    );
                    let inner = motion::fit(outer, c.view.aspect);
                    ui.painter().rect_filled(outer, 0., C::BLACK);
                    self.scene.paint(ui, inner, c.view, 1);
                    framing(ui.painter(), inner, self.guides, self.safe);
                    solo = resp.double_clicked();
                    if self.safe {
                        let lens = if c.view.ortho {
                            format!("H {:.1} blocs", c.view.scale)
                        } else {
                            format!("FOV V {:.1}°", c.view.fov)
                        };
                        ui.monospace(format!(
                            "{}  ·  {}",
                            story::tc(self.board.doc.pos.head),
                            lens
                        ));
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.monospace(format!("CAM {:02}   r{:02}", c.id, c.revision));
                        if c.locked {
                            ui.colored_label(WARN, "Verrouillée");
                        }
                        if ui.small_button("Agrandir").clicked() {
                            solo = true;
                        }
                    });
                });
            if let Some(window) = monitor
                && window.inner.is_some()
            {
                self.layout.track(window.response.rect);
            }
            if solo {
                self.cancel_gizmo();
                self.solo = true;
            }
        }
        if previous != self.rig.free {
            self.last_input = Some(Instant::now());
        }
        if let Some(time) = self.last_input {
            if time.elapsed() >= Duration::from_millis(450) {
                self.flush()
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        if self.transfer.is_some() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        self.smoke.tick(&ctx);
        leave
    }
    fn reset(&mut self) {
        self.rig.free = self.home;
        self.distance = self.home_distance;
        self.solo = false;
    }
    fn draw_cameras(&self, ui: &Ui, rect: Rect) {
        let p = ui.painter_at(rect);
        for camera in &self.rig.cameras {
            let Some(at) = motion::project(self.rig.free, camera.view.eye, rect) else {
                continue;
            };
            if !rect.contains(at) {
                continue;
            }
            let color = if self.rig.selected == Some(camera.id) {
                WARN
            } else {
                theme::accent(ui)
            };
            p.circle_filled(at, 5., C::from_black_alpha(195));
            p.circle_stroke(at, 4., Stroke::new(1.7, color));
            let axis = motion::basis(camera.view)[2];
            let end = std::array::from_fn(|i| camera.view.eye[i] + axis[i] as f64 * 3.);
            if let Some(b) = motion::project(self.rig.free, end, rect)
                && b.distance(at) > 1.
            {
                p.arrow(at, (b - at).normalized() * 24., Stroke::new(1.7, color));
            }
            p.text(
                at + vec2(7., -4.),
                Align2::LEFT_BOTTOM,
                format!("{:02}", camera.id),
                FontId::monospace(12.),
                color,
            );
        }
    }

    pub(super) fn shot_count(&self, id: u64) -> usize {
        self.board
            .doc
            .cut
            .shots
            .iter()
            .filter(|s| s.camera.id == id || s.end.as_ref().is_some_and(|c| c.id == id))
            .count()
    }
    fn side(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.selectable_label(!self.editor.open, "Caméras").clicked() {
                self.editor.open = false;
            }
            if ui
                .add_enabled(
                    !self.dirty(),
                    Button::selectable(self.editor.open, "Décor et acteurs"),
                )
                .clicked()
            {
                self.editor.open = true;
            }
        });
        if self.editor.open {
            self.cast_panel(ui);
            return;
        }
        theme::strip(ui, "NAVIGATION");
        ui.add(
            egui::Slider::new(&mut self.speed, 0.5..=120.)
                .logarithmic(true)
                .text("Blocs/s"),
        );
        ui.weak("ZQSD / WASD ou flèches  ·  Maj ×4\nE  Monter     R  Descendre");
        ui.weak("G ou clic milieu · centrer sur une face du terrain");
        ui.collapsing("Vue libre", |ui| properties(ui, &mut self.rig.free));
        ui.add_space(6.);
        theme::strip(
            ui,
            &format!("CAMÉRAS    /    {:02}", self.rig.cameras.len()),
        );
        if self.board.follows() {
            ui.weak("Le moniteur suit le montage.");
            if ui.button("Modifier la caméra du plateau").clicked() {
                self.board.detach();
            }
        }
        let dirty = self.dirty();
        let mut select = None;
        for c in &self.rig.cameras {
            let selected = Some(c.id) == self.rig.selected;
            let suffix = if c.locked {
                "   [V]"
            } else if selected && dirty {
                "   *"
            } else {
                ""
            };
            let button = ui.add_enabled(
                !dirty,
                Button::selectable(selected, format!("{:02}    {}{}", c.id, c.name, suffix))
                    .min_size(vec2(ui.available_width(), 21.))
                    .truncate(),
            );
            if button.clicked() {
                select = Some(c.id);
            }
            let linked = self.shot_count(c.id);
            button.context_menu(|ui| {
                ui.strong(&c.name);
                ui.weak(format!("Révision {} · {} plans liés", c.revision, linked));
                if ui.button("Sélectionner et afficher").clicked() {
                    select = Some(c.id);
                    self.monitor = true;
                    ui.close();
                }
                if ui.button("Copier le cadrage").clicked() {
                    if let Ok(data) = serde_json::to_string(&c.view) {
                        ui.ctx().copy_text(data);
                    }
                    ui.close();
                }
            });
        }
        if let Some(id) = select {
            self.board.detach();
            self.change(|r| {
                r.selected = Some(id);
                Ok(())
            });
        }
        if let Some(mut c) = self.edit.clone() {
            let id = c.id;
            ui.horizontal_wrapped(|ui| {
                ui.toggle_value(&mut self.solo, "Plein cadre");
                if ui.button("Reprendre la vue").clicked() {
                    self.rig.free = c.view;
                    self.solo = false;
                }
            });
            ui.add_space(5.);
            theme::strip(
                ui,
                &format!("CAM {:02}    /    RÉVISION {:02}", id, c.revision),
            );
            ui.add_enabled_ui(!c.locked, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut c.name)
                        .char_limit(64)
                        .desired_width(f32::INFINITY),
                );
                properties(ui, &mut c.view);
                if ui.button("Depuis la vue libre").clicked() {
                    c.view = self.rig.free;
                    self.monitor = true;
                }
            });
            if self.edit.as_ref() != Some(&c) {
                self.board.detach();
            }
            self.edit = Some(c.clone());
            let dirty = self.dirty();
            ui.horizontal_wrapped(|ui| {
                if !c.locked {
                    if ui
                        .add_enabled(
                            dirty,
                            Button::new("Appliquer").fill(ui.visuals().selection.bg_fill),
                        )
                        .clicked()
                    {
                        self.change(|r| r.edit(id, c.name.clone(), c.view));
                    }
                    if ui.add_enabled(dirty, Button::new("Annuler")).clicked() {
                        self.sync();
                    }
                }
                if ui
                    .add_enabled(
                        !dirty,
                        Button::new(if c.locked {
                            "Déverrouiller"
                        } else {
                            "Verrouiller"
                        }),
                    )
                    .clicked()
                {
                    self.change(|r| r.lock(id, !c.locked));
                }
            });
            if dirty {
                ui.colored_label(WARN, "* Aperçu non enregistré");
            } else if !c.locked {
                if self.delete {
                    ui.label(format!(
                        "Retirer « {} » ? {} plans conservent leur instantané.",
                        c.name,
                        self.shot_count(id)
                    ));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Confirmer la suppression").clicked() {
                            self.change(|r| r.remove(id));
                        }
                        if ui.button("Garder").clicked() {
                            self.delete = false;
                        }
                    });
                } else if ui.small_button("Supprimer…").clicked() {
                    self.delete = true;
                }
            }
        } else {
            ui.label("Place la vue libre puis appuie sur C pour mémoriser le cadrage.");
        }
        self.blender_transfer(ui);
        if !self.notice.is_empty() {
            ui.add(
                egui::Label::new(RichText::new(&self.notice).color(if self.failed {
                    WARN
                } else {
                    theme::accent(ui)
                }))
                .wrap()
                .selectable(true),
            );
            if let Some(path) = &self.last_copy
                && ui.button("Copier le chemin").clicked()
            {
                ui.ctx().copy_text(path.display().to_string());
            }
            if self.failed && ui.button("Recharger les caméras du disque").clicked() {
                match Rig::open(&self.project, &self.frame, self.home) {
                    Ok(r) => {
                        self.rig = r;
                        self.last_input = None;
                        self.sync();
                        self.message(Ok(()));
                    }
                    Err(e) => self.message(Err(e)),
                }
            }
        }
    }
    fn blender_transfer(&mut self, ui: &mut Ui) {
        ui.add_space(6.);
        theme::strip(ui, "BLENDER");
        self.blender_options(ui);
        let resume = self.editor.resume.is_some();
        let executable =
            (resume || !self.rig.cameras.is_empty()) && !self.dirty() && self.transfer.is_none();
        let label = if resume {
            "Créer une copie de continuité"
        } else {
            "Copie Blender + scène"
        };
        if ui
            .add_enabled(executable, Button::new(label))
            .on_disabled_hover_text(
                "Enregistre une caméra ou sélectionne un décor Blender à reprendre.",
            )
            .on_hover_text("Duplique la dernière prise compatible dans un nouveau dossier.")
            .clicked()
        {
            let (p, f, r) = (self.project.clone(), self.frame.clone(), self.rig.clone());
            self.notice.clear();
            self.board.pause();
            if self.board.flush(&self.project) {
                let mut bake = performance::Bake::snapshot(&self.board, self.floor.origin);
                bake.link_terrain = self.editor.link_terrain;
                bake.resume = self.editor.resume.clone();
                bake.terrain = Some(self.brush.source.clone());
                self.transfer = Some(thread::spawn(move || transfer::export(p, f, r, bake)));
            }
        }
        if self.transfer.is_some() {
            ui.spinner();
            ui.label("Vérification de la copie…");
        }
    }

    pub(super) fn dirty(&self) -> bool {
        self.edit.as_ref()
            != self
                .rig
                .cameras
                .iter()
                .find(|c| Some(c.id) == self.rig.selected)
    }
}
