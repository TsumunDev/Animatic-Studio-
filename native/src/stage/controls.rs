use super::*;
use crate::{WARN, studio::theme};
use egui::{Align2, Button, Color32 as C, FontId, Key, Rect, RichText, Stroke, Ui, vec2};
mod framing;
use framing::{framing, properties, tag};
impl Live {
    pub(super) fn ui(&mut self, ui: &mut Ui) -> Option<Destination> {
        if self.editor.last_selection != self.editor.selected {
            self.board.remember_actor(self.editor.selected);
            self.editor.last_selection = self.editor.selected;
        }
        self.board.poll_sequence(&self.project, ui.ctx());
        self.board.poll_blender_return(&self.project, ui.ctx());
        if self.exchange_progress(ui) || self.review_progress(ui) || self.image_board_dialog(ui) {
            return None;
        }
        let ctx = ui.ctx().clone();
        if self.transfer.as_ref().is_some_and(|w| w.is_finished()) {
            let r = self
                .transfer
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Copie interrompue.".into()));
            match r {
                Ok(at_shot::Done::Copy(path, receipt)) => {
                    self.receipt = receipt;
                    self.failed = false;
                    self.notice = format!("Copie vérifiée · {}", path.display());
                    self.last_copy = Some(path);
                }
                Ok(at_shot::Done::Checked(head, result)) => self.finish_open_at_shot(head, result),
                Ok(at_shot::Done::Production(report)) => self.production_result(*report),
                Err(e) => self.message(Err(e)),
            }
        }
        let mut leave = None;
        let modal = self.shot_compare_open()
            || self.board.shot_dialog_open()
            || self.situation.is_some()
            || ctx.memory(|m| m.top_modal_layer().is_some())
            || theme::settings_open(&ctx);
        if !modal && !self.gizmo_active() {
            self.board.keys(&ctx, &self.project.root, !self.dirty());
        }
        if self.audition().is_none() {
            self.end_audition();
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
        let pivot_key = theme::key(&ctx, Key::G);
        let keyboard = !modal && !self.gizmo_active() && !ctx.egui_wants_keyboard_input();
        if keyboard
            && ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::F12)
            })
        {
            self.restore_layout(&ctx, layout::Layout::default());
        }
        if self.board.mode() != Mode::Stage {
            self.eye_subject = None;
        }
        let mut eye = self.eye_subject.and_then(|id| {
            self.board
                .doc
                .cut
                .cast
                .actor_eye(id, self.board.doc.pos.head, self.rig.free)
        });
        if eye.is_none() {
            self.eye_subject = None
        }
        if keyboard && self.board.mode() == Mode::Stage {
            let tab = theme::key(&ctx, Key::Tab);
            let pressed = |key| {
                let bound = theme::key(&ctx, key);
                ctx.input(|i|i.modifiers.is_none()&&i.events.iter().any(|e|matches!(e,egui::Event::Key{key,pressed:true,repeat:false,..} if *key==bound)))
            };
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, tab)) {
                self.focus = !self.focus;
            }
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                if eye.take().is_some() {
                    self.eye_subject = None;
                } else {
                    self.solo = false;
                    self.focus = false;
                    self.delete = false;
                    self.editor.cancel_delete();
                    self.review.preview = None;
                }
            }
            if eye.is_none() && !self.solo && !self.dirty() && pressed(Key::C) {
                self.add();
            }
            if eye.is_none() && pressed(Key::F) {
                self.frame_or_reset();
            }
            if eye.is_none() && pressed(Key::H) {
                self.reset();
            }
            if eye.is_none() {
                self.camera_shortcuts(pressed);
            }
            if eye.is_some() && pressed(Key::V) {
                self.eye_subject = None;
                eye = None;
            } else if pressed(Key::V) {
                self.toggle_camera();
            }
        }
        if !self.focus {
            let project_root = self
                .sharing_key()
                .unwrap_or_else(|| self.project.root.clone());
            let sharing = self.stream.as_ref().map(|_| self.sharing_key().is_some());
            let toggle_share = theme::stage_top(ui, Some(&project_root), sharing, |ui| {
                self.background.button(ui);
                let can_leave = self.transfer.is_none() && !self.dirty();
                if ui
                    .add_enabled(
                        can_leave,
                        Button::new(crate::studio::theme::label(ui.ctx(), "Projets", "Projects")),
                    )
                    .clicked()
                {
                    leave = Some(Destination::Projects);
                }
                if ui
                    .add_enabled(
                        can_leave,
                        Button::new(crate::studio::theme::label(ui.ctx(), "Carte", "Map")),
                    )
                    .clicked()
                {
                    leave = Some(Destination::Map);
                }
                self.workspaces(ui);
                if self.board.mode() == Mode::Stage {
                    self.situation_menu(ui);
                }
                ui.menu_button("Blender", |ui| {
                    ui.set_width(265.);
                    if self.board.mode() == Mode::Stage {
                        self.render_preparation(ui);
                    }
                    self.blender_transfer(ui);
                    if !self.notice.is_empty() {
                        ui.add(egui::Label::new(&self.notice).wrap().selectable(true));
                    }
                });
                self.share_button(ui);
                if self.board.mode() != Mode::Stage {
                    return;
                }
                ui.separator();

                if eye.is_some()
                    && ui
                        .button("Quitter le regard")
                        .on_hover_text("Échap ou V · retrouver la vue précédente")
                        .clicked()
                {
                    self.eye_subject = None;
                    eye = None;
                }
                if ui
                    .add_enabled(
                        eye.is_none(),
                        Button::new(crate::studio::theme::label(
                            ui.ctx(),
                            "Cadrer",
                            "Frame selection",
                        )),
                    )
                    .on_hover_text(format!(
                        "Sélection ou vue générale · {}",
                        theme::key_label(&ctx, Key::F)
                    ))
                    .clicked()
                {
                    self.frame_or_reset();
                }
                let active = self.active_camera();
                if ui
                    .add_enabled(
                        eye.is_none() && (self.solo || active.is_some()),
                        Button::new(if self.solo {
                            "Vue libre"
                        } else {
                            crate::studio::theme::label(ui.ctx(), "Voir caméra", "Camera view")
                        }),
                    )
                    .on_hover_text(format!(
                        "{} · {}",
                        active.as_ref().map_or("", |c| c.name.as_str()),
                        theme::key_label(&ctx, Key::V)
                    ))
                    .on_disabled_hover_text("Choisis une caméra ou un plan.")
                    .clicked()
                {
                    self.toggle_camera();
                }
                if ui
                    .add_enabled(
                        eye.is_none() && !self.solo && !self.dirty(),
                        Button::new(crate::studio::theme::label(
                            ui.ctx(),
                            "+ Caméra",
                            "+ Camera",
                        )),
                    )
                    .on_hover_text(format!(
                        "Enregistrer la vue libre · {}",
                        theme::key_label(&ctx, Key::C)
                    ))
                    .clicked()
                {
                    self.add();
                }
                ui.menu_button(crate::studio::theme::label(ui.ctx(), "Vue", "View"), |ui| {
                    let chosen = self.editor.selected.and_then(|id| {
                        self.board
                            .doc
                            .cut
                            .cast
                            .actor_eye(id, self.board.doc.pos.head, self.rig.free)
                            .map(|view| (id, view))
                    });
                    if ui
                        .add_enabled(
                            eye.is_none() && !self.dirty() && chosen.is_some(),
                            Button::new("Regard de l’acteur"),
                        )
                        .on_disabled_hover_text(
                            "Sélectionne un acteur visible avec un repère de tête ou d’yeux.",
                        )
                        .clicked()
                        && let Some((id, view)) = chosen
                    {
                        self.cancel_gizmo();
                        self.eye_subject = Some(id);
                        eye = Some(view);
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            eye.is_none(),
                            Button::new(crate::studio::theme::label(
                                ui.ctx(),
                                "Vue générale",
                                "Overview",
                            )),
                        )
                        .on_hover_text(theme::key_label(&ctx, Key::H))
                        .clicked()
                    {
                        self.reset();
                        ui.close();
                    }
                    ui.checkbox(
                        &mut self.monitor,
                        crate::studio::theme::label(ui.ctx(), "Moniteur", "Monitor"),
                    )
                    .on_hover_text(theme::key_label(&ctx, Key::M));
                    if ui
                        .checkbox(
                            &mut self.detached,
                            theme::label(&ctx, "Détacher le moniteur", "Detach monitor"),
                        )
                        .changed()
                    {
                        self.monitor = true;
                    }
                    ui.checkbox(
                        &mut self.guides,
                        crate::studio::theme::label(ui.ctx(), "Tiers", "Thirds"),
                    )
                    .on_hover_text(theme::key_label(&ctx, Key::T));
                    ui.checkbox(
                        &mut self.markers,
                        crate::studio::theme::label(ui.ctx(), "Repères", "Guides"),
                    );
                    framing::lighting(ui, &mut self.light, &mut self.cast_shadow);
                    self.layout_menu(ui);
                    if ui
                        .button("Immersion")
                        .on_hover_text(theme::key_label(&ctx, Key::Tab))
                        .clicked()
                    {
                        self.focus = true;
                        ui.close();
                    }
                });
                if self.layout.pin && ui.available_width() > 110. {
                    ui.add(
                        egui::DragValue::new(&mut self.speed)
                            .range(0.5..=120.)
                            .speed(0.1)
                            .suffix(" blocs/s"),
                    );
                }
                if ui.available_width() > 280. {
                    let label = format!("{} / {}", self.frame.slate.series, self.frame.slate.scene);
                    ui.add(egui::Label::new(&label).truncate())
                        .on_hover_text(label);
                }
            });
            if toggle_share {
                self.toggle_share();
            }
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
            self.background.show(
                &ctx,
                &self.project,
                (&self.board.doc.scope, self.board.doc.revision),
            );
            self.situation_dialog(&ctx);
            if self.board.mode() != Mode::Stage {
                self.cancel_gizmo();
                self.story_page(ui);
                self.smoke.tick(&ctx);
                return None;
            }
            self.recovery_bar(ui);
            self.review_bar(ui);
            self.timeline(ui);
            if let Some(id) = self.board.pick_actor.take()
                && !self.dirty()
            {
                self.editor.open = true;
                self.editor.select(id);
            }
            egui::Panel::bottom("stage-foot").show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if self.transfer.is_some() {
                        ui.spinner();
                        ui.label("Copie Blender en cours");
                    } else if self.failed && !self.notice.is_empty() {
                        ui.colored_label(WARN,"Vérifier la scène").on_hover_text(&self.notice);
                    } else if self.last_copy.is_some() {
                        ui.label("Copie prête · Blender");
                    }
                    if self.missing > 0 {ui.colored_label(WARN, format!("{} chunks absents", self.missing));}
                    ui.label(match self.board.doc.cut.cast.items.len(){1=>"1 élément".into(),n=>format!("{n} éléments")})
                        .on_hover_text(format!("{} faces · {}", self.quads, self.scene.material_status()));
                    ui.separator();
                    let [x,y,z]=self.rig.free.eye;
                    ui.monospace(format!("X {x:.1}   Y {y:.1}   Z {z:.1}"));
                    ui.separator();
                    ui.label("Navigation").on_hover_text(format!("Gauche · orbite\nDroit · regard\nMolette · zoom\nMilieu glissé · panoramique\n{} ou clic milieu · pivot",theme::key_label(&ctx,Key::G)));
                });
            });
            let side = egui::Panel::left(layout::widget(&ctx, "stage-left"))
                .default_size(f32::from(self.layout.panel))
                .max_size((ui.available_width() * 0.55).clamp(272., 720.))
                .min_size(272.)
                .resizable(true)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("camera-controls")
                        .show(ui, |ui| self.side(ui));
                });
            self.remember_size(ui, side.response.rect.width(), false);
        }
        self.scene.set_light(self.light);
        self.scene.set_cast_shadow(self.cast_shadow);
        // Floating playback must leave the cast browser and timeline reachable.
        let monitor_area = ui.available_rect_before_wrap();
        let monitored = self.active_camera();
        if monitored.is_none() {
            self.solo = false;
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(C::from_rgb(10, 13, 17)))
            .show(ui, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
                let shot = monitored.as_ref().filter(|_| self.solo);
                let captured = if eye.is_some()
                    || self.smoke.fixed_view()
                    || modal
                    || self.board.shot_dialog_open()
                    || self.situation.is_some()
                {
                    true
                } else if shot.is_none()
                    && !self.focus
                    && !self.editor.awaiting_drop()
                    && !self.picking_route()
                {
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
                let v = eye.unwrap_or_else(|| shot.map_or(self.rig.free, |c| c.view));
                let inner = motion::fit(rect, v.aspect);
                let captured = self.blockbench_drop(
                    ui,
                    inner,
                    &response,
                    shot.is_none() && !captured && !self.focus,
                ) || captured;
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
                            && ctx.input(|i| i.modifiers.is_none() && i.key_pressed(pivot_key))))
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
                if eye.is_some() {
                    tag(ui, inner, "REGARD DE L’ACTEUR · ÉCHAP POUR REVENIR", WARN);
                } else if let Some(c) = shot {
                    framing(ui.painter(), inner, self.guides, self.safe);
                    if response.double_clicked() {
                        self.solo = false;
                    }
                    if !self.focus {
                        tag(
                            ui,
                            rect,
                            &format!(
                                "CAM {:02}    {}    /    {} suivante    ·    {} vue libre",
                                c.id,
                                c.name,
                                theme::key_label(&ctx, Key::Num0),
                                theme::key_label(&ctx, Key::V)
                            ),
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
                            Button::new(format!("Quitter  {}", theme::key_label(&ctx, Key::Tab))),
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
            if self.detached && !ctx.embed_viewports() {
                let close = ctx.show_viewport_immediate(
                    egui::ViewportId::from_hash_of("studio-camera"),
                    egui::ViewportBuilder::default()
                        .with_title(format!("Animatic Studio · {}", c.name))
                        .with_inner_size([720., 405.])
                        .with_min_inner_size([180., 120.]),
                    |ui, _| {
                        let outer = ui.available_rect_before_wrap();
                        ui.painter().rect_filled(outer, 0., C::BLACK);
                        self.scene
                            .paint(ui, motion::fit(outer, c.view.aspect), c.view, 1);
                        ui.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape))
                    },
                );
                if close {
                    self.detached = false;
                    ctx.request_repaint();
                }
            } else {
                let title = format!("Moniteur  /  {}", c.name);
                let mut solo = false;
                let monitor = egui::Window::new(title)
                    .id(layout::widget(&ctx, "stage-monitor"))
                    .open(&mut self.monitor)
                    .constrain_to(monitor_area)
                    .default_pos(self.layout.position(monitor_area))
                    .min_width(156.)
                    .default_width(f32::from(self.layout.monitor).min(monitor_area.width() * 0.8))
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
        }
        self.shot_compare_dialog(&ctx);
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
    pub(super) fn active_camera(&self) -> Option<Camera> {
        self.review
            .preview
            .clone()
            .or_else(|| self.audition().cloned())
            .or_else(|| self.board.monitor())
            .or_else(|| self.edit.clone())
    }
    fn toggle_camera(&mut self) {
        if self.solo {
            self.solo = false;
        } else if self.active_camera().is_some() {
            self.cancel_gizmo();
            self.solo = true;
        }
    }
    fn frame_or_reset(&mut self) {
        if self.editor.selected.is_some() && self.frame_if_loaded() {
            return;
        }
        self.reset();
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
            .filter(|s| s.cameras().any(|c| c.id == id))
            .count()
    }
    fn side(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui
                .selectable_label(
                    !self.editor.open,
                    theme::label(ui.ctx(), "Caméras", "Cameras"),
                )
                .clicked()
            {
                self.editor.open = false;
            }
            if ui
                .add_enabled(
                    !self.dirty(),
                    Button::selectable(
                        self.editor.open,
                        theme::label(ui.ctx(), "Décor et acteurs", "Cast and props"),
                    ),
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
        ui.label("Aide à la navigation").on_hover_text(format!("ZQSD / WASD ou flèches · Maj ×4\nE pour monter, R pour descendre\n{} ou clic milieu pour le pivot",theme::key_label(ui.ctx(), Key::G)));
        ui.collapsing("Vue libre", |ui| properties(ui, &mut self.rig.free));
        ui.add_space(6.);
        theme::strip(
            ui,
            &format!("CAMÉRAS    /    {:02}", self.rig.cameras.len()),
        );
        let mut key_error = None;
        if ui
            .button(format!(
                "{}    Principale / suivante",
                theme::key_label(ui.ctx(), Key::Num0)
            ))
            .on_hover_text("Clic droit sur une caméra pour attribuer une touche.")
            .clicked()
        {
            self.camera_shortcuts(|k| k == Key::Num0);
        }
        if self.board.follows() {
            ui.weak("Le moniteur suit le montage.");
            if ui.button("Modifier la caméra du plateau").clicked() {
                self.board.detach();
            }
        }
        let dirty = self.dirty();
        let mut select = None;
        for c in &self.rig.cameras {
            let selected = Some(c.id)
                == self
                    .audition()
                    .map(|camera| camera.id)
                    .or(self.rig.selected);
            let suffix = if c.locked {
                "   [V]"
            } else if selected && dirty {
                "   *"
            } else {
                ""
            };
            let button = ui.add_enabled(
                !dirty,
                Button::selectable(
                    selected,
                    format!(
                        "{:02}    {}{}{}",
                        c.id,
                        c.name,
                        suffix,
                        self.camera_keys.suffix(c.id, ui.ctx())
                    ),
                )
                .min_size(vec2(ui.available_width(), 21.))
                .truncate(),
            );
            if button.clicked() {
                select = Some(c.id);
            }
            let linked = self.shot_count(c.id);
            button.context_menu(|ui| {
                ui.strong(&c.name);
                if let Err(e) = self.camera_keys.menu(ui, c, &self.rig.cameras) {
                    key_error = Some(e);
                }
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
        if let Some(e) = key_error {
            self.board.error(e);
        }
        if let Some(id) = select {
            self.board.detach();
            self.change(|r| {
                r.selected = Some(id);
                Ok(())
            });
        }
        self.camera_variant_button(ui);
        self.camera_dependencies(ui);
        if let Some(mut c) = self.edit.clone() {
            let id = c.id;
            ui.horizontal_wrapped(|ui| {
                if ui.button("Voir cette caméra").clicked() {
                    self.board.detach();
                    self.review.preview = None;
                    self.end_audition();
                    self.solo = true;
                }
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
            ui.label(format!(
                "Mémoriser la vue libre · {}",
                theme::key_label(ui.ctx(), Key::C)
            ));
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
                    Ok(mut r) => {
                        if let Some((_, distance)) = self.rig.draft_view {
                            r.draft_view = Some((r.free, distance));
                            r.free = self.rig.free;
                        }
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
        self.production_panel(ui);
        self.blender_options(ui);
        let resume = self.editor.resume.is_some();
        let executable =
            (resume || !self.rig.cameras.is_empty()) && !self.dirty() && self.transfer.is_none();
        let label = if resume {
            "Créer une copie de continuité"
        } else {
            "Nouvelle copie · Blender + scène"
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
                let receipt = (bake.resume.is_none() && !self.board.doc.cut.shots.is_empty())
                    .then(|| at_shot::Receipt::new(&self.board, &r, self.floor.origin));
                self.transfer = Some(thread::spawn(move || {
                    let path = transfer::export(p, f, r, bake)?;
                    let receipt = receipt.and_then(|r| r.seal(&path).ok());
                    Ok(at_shot::Done::Copy(path, receipt))
                }));
            }
        }
        if self.transfer.is_none()
            && let Some(path) = self.last_copy.as_ref()
            && ui
                .button("Ouvrir la dernière copie dans Blender")
                .on_hover_text(path.display().to_string())
                .clicked()
        {
            if crate::project::canonical(path).as_deref() != Ok(path.as_path())
                || !path.starts_with(&self.project.root)
            {
                self.message(Err(
                    "La copie a été déplacée. Vérifie le dossier du projet.".into(),
                ));
            } else if let Err(e) = self.project.tools.open_blender(path) {
                self.message(Err(e));
            }
        }
        self.open_at_shot_button(ui);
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
