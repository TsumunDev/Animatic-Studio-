use super::*;
pub(super) mod cinema;
mod inspector;

impl Live {
    pub(in crate::stage) fn workspaces(&mut self, ui: &mut Ui) {
        let mode = self.board.mode();
        for (m, name) in [
            (
                Mode::Stage,
                crate::studio::theme::label(ui.ctx(), "Plateau 3D", "3D stage"),
            ),
            (Mode::Board, "Storyboard"),
            (
                Mode::Film,
                crate::studio::theme::label(ui.ctx(), "Animatique", "Animatic"),
            ),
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
                .add_enabled(
                    !self.dirty() && self.camera_for_plan().is_some(),
                    Button::new(crate::studio::theme::label(ui.ctx(), "+ Plan", "+ Shot")),
                )
                .on_hover_text("Ajouter la caméra enregistrée au storyboard")
                .clicked()
                && let Some(c) = self.camera_for_plan().cloned()
            {
                self.board.append(c);
            }
        } else {
            ui.separator();
            if ui
                .add_enabled(
                    !self.board.undo.is_empty(),
                    Button::new(crate::studio::theme::label(ui.ctx(), "Annuler", "Undo")),
                )
                .on_hover_text("Ctrl+Z")
                .clicked()
            {
                self.board.undo(false)
            }
            if ui
                .add_enabled(
                    !self.board.redo.is_empty(),
                    Button::new(crate::studio::theme::label(ui.ctx(), "Rétablir", "Redo")),
                )
                .on_hover_text("Ctrl+Y")
                .clicked()
            {
                self.board.undo(true)
            }
            if ui
                .button(crate::studio::theme::label(ui.ctx(), "Enregistrer", "Save"))
                .clicked()
            {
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
        self.board.shot_dialog(ui.ctx());
        if let Some((frame, reason)) = self.board.delivery_issue.clone() {
            egui::Panel::top("visible-issue").show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(WARN, reason);
                    if ui.button("Voir l’image").clicked() {
                        self.board.seek(frame)
                    }
                    if ui.button("Fermer").clicked() {
                        self.board.delivery_issue = None
                    }
                });
            });
        }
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
        self.timeline(ui);
        let side = egui::Panel::right(layout::widget(ui.ctx(), "edit-inspector"))
            .default_size(f32::from(self.layout.panel))
            .min_size(272.)
            .max_size((ui.available_width() * 0.55).clamp(272., 720.))
            .resizable(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("edit-fields")
                    .show(ui, |ui| self.inspector(ui));
            });
        self.remember_size(ui, side.response.rect.width(), false);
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
        if self.compare_player(ui, i, t) {
            return;
        }
        self.board.sketch_tools(ui);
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
            if shot.moving() {
                ui.colored_label(theme::accent(ui), "Mouvement");
            }
        });
        let (r, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        ui.painter().rect_filled(r, 0., C::BLACK);
        let returned =
            self.board
                .renders
                .paint_plan(ui, r, &self.project.root, &self.board.doc, i, t);
        if !matches!(returned, Ok(true)) {
            let view = self.board.doc.cut.shot_view(i, t);
            self.scene.paint(ui, motion::fit(r, view.aspect), view, 0);
            if let Err(error) = returned {
                ui.painter().text(
                    r.center_top() + vec2(0., 8.),
                    Align2::CENTER_TOP,
                    format!("Caméra native · {error}"),
                    FontId::proportional(12.),
                    WARN,
                );
            }
        }
        let frame = motion::fit(r, shot.camera.view.aspect);
        self.board
            .sketch(ui, frame, &response, i, &self.project.root);
        if response.double_clicked() && self.board.desk.tool == 0 {
            self.board.toggle(&self.project.root)
        }
    }
    fn grid(&mut self, ui: &mut Ui) {
        let grid = board_view::Grid::from_width(ui.available_width());
        self.board.image_board.grid = grid;
        ui.horizontal_wrapped(|ui| {
            grid.header(ui, &self.frame.slate.scene, self.board.doc.revision);
            ui.separator();
            if ui.button("Exporter l’image…").clicked() {
                self.open_image_board();
            }
            ui.checkbox(&mut self.board.image_board.notes, "Annotations");
        });
        ui.separator();
        let selected = self.board.current().map(|(i, _)| i);
        if let Some(i) = selected
            && !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|k| k.key_pressed(Key::Enter))
        {
            self.board
                .seek(self.board.doc.cut.start(i) + self.board.doc.cut.shots[i].poster());
            self.board.switch(Mode::Film);
        }
        let fingerprint = self.board.desk.fingerprint(&self.board.doc.cut);
        let mut choose = None;
        let mut action = None;
        let mut move_to = None;
        let mut reference = None;
        let notes = self.board.image_board.notes;
        let cut = &self.board.doc.cut;
        let items = board_view::panels(cut);
        self.board.renders.storyboard_thumbnails(true);
        egui::ScrollArea::vertical().id_salt("shot-grid").show(ui, |ui| {
            for row in items.chunks(grid.columns) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = board_view::GAP;
                    for &panel in row {
                        let i = panel.shot;
                        let s = &cut.shots[i];
                            let state = board_view::status(s, &fingerprint, cut.start(i), &self.rig.cameras);
                        let caption = board_view::Caption::new(ui, grid.width, s, panel, &state, notes);
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(grid.width, 23. + grid.width * 0.52 + caption.height),
                            if panel.primary { egui::Sense::click_and_drag() } else { egui::Sense::click() },
                        );
                        if response.clicked() || response.double_clicked() {
                            choose = Some((panel, response.double_clicked()))
                        }
                        if panel.primary {
                            response.context_menu(|ui| {
                                action = actions::menu(ui, cut, i, self.board.doc.pos.head).map(|op| (s.id, op));
                            });
                            if response.drag_started_by(egui::PointerButton::Primary) {
                                response.dnd_set_drag_payload(i);
                            }
                            if let Some(src) = response.dnd_release_payload::<usize>() && *src != i {
                                move_to = Some((*src, i));
                            }
                        }
                        if !ui.is_rect_visible(rect) { continue; }
                        let active = selected == Some(i) && (panel.primary || cut.start(i) + panel.local == self.board.doc.pos.head);
                        let p = ui.painter_at(rect);
                        let image = response.dnd_hover_payload::<performance::Resource>().is_some_and(|v|
                            matches!(v.as_ref(), performance::Resource::Media(path) if path.starts_with(&self.project.root)
                                && path.extension().is_some_and(|s| s.eq_ignore_ascii_case("png"))));
                        if image && let Some(src) = response.dnd_release_payload::<performance::Resource>()
                            && let performance::Resource::Media(path) = src.as_ref()
                        {
                            reference = Some((panel, path.clone()));
                        }
                        let frame = board_view::card(ui, rect, s, &caption, active);
                        let v = cut.shot_view(i, panel.local);
                        let inner = motion::fit(frame, v.aspect);
                        let linked = board_view::reference(s, panel);
                            let returned = if let Some(src) = linked {
                            self.board.renders.paint_reference(ui, inner, &self.project.root, src)
                        } else {
                            self.board.renders.paint_plan(ui, inner, &self.project.root, &self.board.doc, i, panel.local)
                        };
                        if !matches!(returned, Ok(true)) {
                            let pending = matches!(returned, Ok(false)) && (linked.is_some() || s.source.is_some());
                            let p = ui.painter_at(frame);
                            if pending {
                                p.text(frame.center(), Align2::CENTER_CENTER, "Image en préparation…",
                                    FontId::monospace(11.), theme::accent(ui));
                            } else {
                                cut.cast.draw(&mut self.scene, self.floor.origin, cut.start(i) + panel.local);
                                if !self.scene.still(ui, inner, v, &self.project.root) {
                                    p.text(frame.center(), Align2::CENTER_CENTER, "Préparation…",
                                        FontId::monospace(11.), theme::accent(ui));
                                }
                                if let Err(error) = returned {
                                    let label = p.layout(error, FontId::monospace(11.), WARN, (frame.width() - 12.).max(40.));
                                    let area = Rect::from_min_size(frame.left_top(),vec2(frame.width(),label.size().y + 8.));
                                    p.rect_filled(area, 0., C::from_black_alpha(225));
                                    p.galley(area.min + vec2(6.,4.),label,WARN);
                                }
                            }
                        }
                        if notes {
                            if panel.primary {
                                self.board.desk.paint_committed(&self.project.root, &p, inner, s);
                            }
                            board_view::ink(&p, inner, s, &[]);
                        }
                        if let Some(src) = response.dnd_hover_payload::<usize>() && *src != i && panel.primary {
                            let x = if *src < i { rect.right() - 2. } else { rect.left() + 2. };
                            p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(4., GOLD));
                        }
                        let accent = if active || image { GOLD } else if response.hovered() {
                            theme::accent(ui)
                        } else { C::from_rgb(60, 73, 89) };
                        board_view::border(ui, rect, Stroke::new(if image { 3. } else if active { 2. } else { 1. }, accent));
                    }
                });
                ui.add_space(6.);
            }
        });
        self.board.renders.storyboard_thumbnails(false);
        if let Some((panel, path)) = reference {
            self.board
                .seek(self.board.doc.cut.start(panel.shot) + panel.local);
            self.board.attach_image(
                &self.project.root,
                &path,
                self.board.doc.cut.shots[panel.shot].id,
            );
            return;
        }
        if let Some((id, op)) = action {
            self.board.shot_action(id, op, &self.project.root);
            return;
        }
        if let Some((panel, play)) = choose {
            if panel.primary {
                self.board.go_to_shot(panel.shot, play, &self.project.root);
            } else {
                self.board
                    .seek(self.board.doc.cut.start(panel.shot) + panel.local);
                if play {
                    self.board.switch(Mode::Film);
                }
            }
        }
        if let Some((i, j)) = move_to {
            self.board.reorder(i, j);
        }
    }
}
