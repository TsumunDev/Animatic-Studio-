use super::*;
mod inspector;

impl Live {
    pub(in crate::stage) fn workspaces(&mut self, ui: &mut Ui) {
        let mode = self.board.mode();
        for (m, name) in [
            (Mode::Stage, "Plateau 3D"),
            (Mode::Board, "Planche"),
            (Mode::Film, "Animatique"),
        ] {
            if ui
                .add_enabled(!self.dirty(), Button::selectable(mode == m, name))
                .clicked()
            {
                self.board.switch(m);
                self.solo = false;
                self.monitor = true;
            }
        }
        if mode == Mode::Stage {
            if ui
                .add_enabled(!self.dirty() && self.edit.is_some(), Button::new("+ Plan"))
                .on_hover_text("Ajouter la caméra enregistrée au storyboard")
                .clicked()
                && let Some(c) = self.edit.clone()
            {
                self.board.append(c);
            }
        } else {
            ui.separator();
            if ui
                .add_enabled(!self.board.undo.is_empty(), Button::new("Annuler"))
                .on_hover_text("Ctrl+Z")
                .clicked()
            {
                self.board.undo(false)
            }
            if ui
                .add_enabled(!self.board.redo.is_empty(), Button::new("Rétablir"))
                .on_hover_text("Ctrl+Y")
                .clicked()
            {
                self.board.undo(true)
            }
            if ui.button("Enregistrer").clicked() {
                self.board.flush(&self.project);
            }
            self.review_menu(ui);
            ui.weak(if self.board.pending {
                "Modifié".to_owned()
            } else {
                format!("r{:02}", self.board.doc.revision)
            });
        }
    }
    pub(in crate::stage) fn story_message(&mut self, ui: &mut Ui) {
        if self.board.notice.is_empty() && self.board.audio_error.is_empty() {
            return;
        }
        egui::Panel::top("story-error").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    WARN,
                    format!("{} {}", self.board.notice, self.board.audio_error),
                );
                if self.board.conflict {
                    if ui.button("Réessayer").clicked() {
                        self.board.flush(&self.project);
                    }
                    if ui.button("Abandonner ici et recharger").clicked() {
                        match Board::open(&self.project, &self.rig, Some(self.board.mode())) {
                            Ok(b) => self.board = b,
                            Err(e) => self.board.error(e),
                        }
                    }
                } else if ui.button("Fermer").clicked() {
                    self.board.notice.clear();
                    self.board.audio_error.clear();
                }
            });
        });
    }
    pub(in crate::stage) fn story_page(&mut self, ui: &mut Ui) {
        self.board.timeline(ui, &self.project.root);
        egui::Panel::right("edit-inspector")
            .default_size(296.)
            .min_size(250.)
            .resizable(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("edit-fields")
                    .show(ui, |ui| self.inspector(ui));
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .inner_margin(8)
                    .fill(C::from_rgb(15, 18, 23)),
            )
            .show(ui, |ui| {
                if self.board.doc.cut.shots.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(ui.available_height() * 0.32);
                        ui.label(RichText::new("Premier plan").size(21.).strong());
                        ui.label("Choisis une caméra à droite ou crée-la sur le plateau avec C.");
                        if ui.button("Ouvrir le plateau").clicked() {
                            self.board.switch(Mode::Stage)
                        }
                    });
                    return;
                }
                if self.board.mode() == Mode::Film {
                    self.player(ui)
                } else {
                    self.grid(ui)
                }
            });
    }
    fn player(&mut self, ui: &mut Ui) {
        let Some((i, t)) = self.board.current() else {
            return;
        };
        self.stage_frame();
        let shot = &self.board.doc.cut.shots[i];
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("P{:02}", shot.id))
                    .monospace()
                    .strong()
                    .color(GOLD),
            );
            ui.label(&shot.action);
            ui.separator();
            ui.monospace(format!(
                "CAM {:02}   /   {}   ·   {} / {} i",
                shot.camera.id,
                shot.camera.name,
                t + 1,
                shot.frames
            ));
            if shot.end.is_some() {
                ui.colored_label(theme::accent(ui), "Mouvement");
            }
        });
        let (r, response) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click());
        ui.painter().rect_filled(r, 0., C::BLACK);
        if let Some(src) = &shot.source {
            match self
                .board
                .renders
                .paint(ui, r, &self.project.root, src, t + shot.trim)
            {
                Ok(true) => {}
                Ok(false) => {
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        "Décodage…",
                        FontId::monospace(13.),
                        theme::accent(ui),
                    );
                }
                Err(e) => {
                    ui.painter().text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        e,
                        FontId::monospace(12.),
                        WARN,
                    );
                }
            }
        } else {
            let view = shot.view(t);
            self.scene.paint(ui, motion::fit(r, view.aspect), view, 0);
        }
        if response.double_clicked() {
            self.board.toggle(&self.project.root)
        }
    }
    fn grid(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("STORYBOARD   /   {}", self.frame.slate.scene))
                    .monospace()
                    .color(theme::accent(ui)),
            );
            ui.separator();
            ui.weak("Glisser pour déplacer   ·   Double-clic pour lire le plan");
        });
        ui.separator();
        let selected = self.board.current().map(|(i, _)| i);
        let mut choose = None;
        let mut move_to = None;
        egui::ScrollArea::vertical()
            .id_salt("shot-grid")
            .show(ui, |ui| {
                let available = ui.available_width();
                let columns = ((available + 10.) / 260.).floor().clamp(1., 5.) as usize;
                let width = ((available - 10. * (columns - 1) as f32) / columns as f32).floor();
                let mut index = 0;
                for row in self.board.doc.cut.shots.chunks(columns) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.;
                        for s in row {
                            let i = index;
                            index += 1;
                            let (rect, response) = ui.allocate_exact_size(
                                vec2(width, width * 0.52 + 75.),
                                egui::Sense::click_and_drag(),
                            );
                            if response.clicked() || response.double_clicked() {
                                choose = Some((i, response.double_clicked()))
                            }
                            response.context_menu(|ui| {
                                ui.strong(format!("P{:02} · {} images", s.id, s.frames));
                                if ui.button("Aller au début du plan").clicked() {
                                    choose = Some((i, false));
                                    ui.close();
                                }
                                if ui.button("Lire à partir du plan").clicked() {
                                    choose = Some((i, true));
                                    ui.close();
                                }
                                if ui.button("Copier le repère").clicked() {
                                    ui.ctx().copy_text(format!(
                                        "P{:02} · {} · {}",
                                        s.id,
                                        tc(self.board.doc.cut.start(i)),
                                        s.camera.name
                                    ));
                                    ui.close();
                                }
                            });
                            if response.drag_started() {
                                response.dnd_set_drag_payload(i);
                            }
                            if let Some(src) = response.dnd_release_payload::<usize>()
                                && *src != i
                            {
                                move_to = Some((*src, i))
                            }
                            if !ui.is_rect_visible(rect) {
                                continue;
                            }
                            let p = ui.painter_at(rect);
                            let active = selected == Some(i);
                            let hover = response.hovered()
                                || response.dnd_hover_payload::<usize>().is_some();
                            let accent = if active {
                                GOLD
                            } else if hover {
                                theme::accent(ui)
                            } else {
                                C::from_rgb(60, 73, 89)
                            };
                            let header = Rect::from_min_size(rect.min, vec2(width, 23.));
                            p.rect_filled(rect, 1., C::from_rgb(32, 38, 47));
                            p.rect_filled(
                                header,
                                0.,
                                if active {
                                    theme::accent_over_image(ui)
                                        .lerp_to_gamma(C::from_rgb(16, 20, 27), 0.60)
                                } else {
                                    theme::accent_over_image(ui)
                                        .lerp_to_gamma(C::from_rgb(30, 34, 41), 0.86)
                                },
                            );
                            let ink = C::from_rgb(225, 234, 244);
                            p.text(
                                header.left_center() + vec2(7., 0.),
                                Align2::LEFT_CENTER,
                                format!("P{:02}   /   CAM {:02}", s.id, s.camera.id),
                                FontId::monospace(12.),
                                ink,
                            );
                            p.text(
                                header.right_center() - vec2(7., 0.),
                                Align2::RIGHT_CENTER,
                                format!("{} i", s.frames),
                                FontId::monospace(12.),
                                ink,
                            );
                            let frame = Rect::from_min_max(
                                header.left_bottom(),
                                rect.right_bottom() - vec2(0., 52.),
                            );
                            p.rect_filled(frame, 0., C::BLACK);
                            let v = s.view(0);
                            let inner = motion::fit(frame, v.aspect);
                            if let Some(src) = s.source.as_ref().filter(|_| active) {
                                if let Err(e) = self.board.renders.paint(
                                    ui,
                                    frame,
                                    &self.project.root,
                                    src,
                                    s.trim,
                                ) {
                                    p.text(
                                        frame.center(),
                                        Align2::CENTER_CENTER,
                                        e,
                                        FontId::proportional(11.),
                                        WARN,
                                    );
                                }
                            } else {
                                let cut = &self.board.doc.cut;
                                cut.cast
                                    .draw(&mut self.scene, self.floor.origin, cut.start(i));
                                if !self.scene.still(ui, inner, v, &self.project.root) {
                                    p.text(
                                        frame.center(),
                                        Align2::CENTER_CENTER,
                                        "Préparation…",
                                        FontId::monospace(11.),
                                        theme::accent(ui),
                                    );
                                }
                            }
                            if s.arrow > 0 {
                                let angle = (s.arrow - 1) as f32 * std::f32::consts::FRAC_PI_4;
                                let d =
                                    vec2(angle.cos(), angle.sin()) * inner.size().min_elem() * 0.43;
                                p.arrow(inner.center() - d * 0.5, d, Stroke::new(2.4, GOLD));
                            }
                            let point = frame.left_bottom() + vec2(7., 6.);
                            p.text(
                                point,
                                Align2::LEFT_TOP,
                                &s.action,
                                FontId::proportional(14.),
                                ink,
                            );
                            let stale = std::iter::once(&s.camera).chain(&s.end).any(|saved| {
                                self.rig.cameras.iter().all(|c| {
                                    c.id != saved.id
                                        || c.revision != saved.revision
                                        || c.view != saved.view
                                })
                            });
                            let detail = format!(
                                "{}   ·   {}{}{}",
                                s.framing,
                                s.camera.name,
                                if s.end.is_some() { "   /   MVT" } else { "" },
                                if stale { "   *" } else { "" }
                            );
                            p.text(
                                point + vec2(0., 22.),
                                Align2::LEFT_TOP,
                                detail,
                                FontId::proportional(12.),
                                if stale {
                                    WARN
                                } else {
                                    C::from_rgb(163, 186, 210)
                                },
                            );
                            p.rect_stroke(
                                rect,
                                0.,
                                Stroke::new(if active { 2. } else { 1. }, accent),
                                egui::StrokeKind::Inside,
                            );
                        }
                    });
                    ui.add_space(6.);
                }
            });
        if let Some((i, play)) = choose {
            self.board.cut = None;
            self.board.seek(self.board.doc.cut.start(i));
            if play {
                if self.board.doc.pos.repeat {
                    let [a, b] = self.board.doc.pos.bounds(self.board.doc.cut.total());
                    if !(a..b).contains(&self.board.doc.pos.head) {
                        self.board.doc.pos.repeat = false;
                    }
                }
                self.board.toggle(&self.project.root);
            }
        }
        if let Some((i, j)) = move_to {
            self.board.reorder(i, j);
        }
    }
}
