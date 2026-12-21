use super::*;

impl Live {
    pub(in crate::stage) fn timeline(&mut self, ui: &mut Ui) {
        if self.board.doc.cut.duration() == 0 {
            egui::Panel::bottom("empty-stage-time").show(ui, |ui| {
                ui.add_space(5.);
                ui.horizontal_wrapped(|ui| {
                    ui.strong(theme::label(ui.ctx(), "Chronologie", "Timeline"));
                    ui.separator();
                    ui.monospace("00:00:00");
                    ui.weak(theme::label(
                        ui.ctx(),
                        "Les pistes apparaîtront ici avec le premier personnage ou plan.",
                        "Add a character or shot to see its tracks here.",
                    ));
                });
                ui.add_space(5.);
            });
            return;
        }
        let panel = self
            .board
            .timeline_panel(ui, &self.project.root, self.layout.timeline);
        self.remember_size(ui, panel.height(), true);
    }
}
impl Board {
    pub(super) fn timeline_panel(&mut self, ui: &mut Ui, root: &Path, height: u16) -> Rect {
        let max = (ui.available_height() - 175.).max(96.);
        let panel = egui::Panel::bottom(layout::widget(ui.ctx(), "edit-track"))
            .resizable(true)
            .default_size(f32::from(height))
            .min_size(96.)
            .max_size(max)
            .show(ui, |ui| {
                self.timeline_content(ui, root);
            });
        let rect = panel.response.rect;
        let edge = rect.center_top() + vec2(0., 1.5);
        ui.painter().hline(
            (edge.x - 26.)..=(edge.x + 26.),
            edge.y,
            egui::Stroke::new(2., theme::accent(ui)),
        );
        rect
    }
    fn timeline_content(&mut self, ui: &mut Ui, root: &Path) {
        let lane = f32::from(theme::workshop(ui.ctx()).track);
        let total = self.doc.cut.duration();
        let lanes = self.doc.cut.cast.items.iter().filter(|s| s.actor()).count();
        ui.horizontal_wrapped(|ui| {
            self.transport_controls(ui, root, total);
        });
        let height = 68. + (lanes + if self.tracks { TRACKS.len() } else { 0 }) as f32 * lane;
        egui::ScrollArea::vertical()
            .id_salt("timeline-lanes")
            .min_scrolled_height(0.)
            .auto_shrink([false, false])
            .scroll_source(
                egui::scroll_area::ScrollSource::SCROLL_BAR
                    | egui::scroll_area::ScrollSource::MOUSE_WHEEL,
            )
            .show(ui, |ui| {
                ui.spacing_mut().interact_size.y = 20.;
                ui.horizontal_top(|ui| {
                    let width = (ui.available_width() - 108.).max(1.);
                    ui.allocate_ui_with_layout(
                        vec2(86., height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 0.;
                            ui.add_sized(
                                vec2(86., 22.),
                                egui::Label::new(
                                    RichText::new(crate::studio::theme::label(
                                        ui.ctx(),
                                        "TEMPS",
                                        "TIME",
                                    ))
                                    .monospace()
                                    .color(theme::accent(ui)),
                                ),
                            );
                            ui.add_sized(
                                vec2(86., 46.),
                                egui::Label::new(match self.doc.cut.shots.len() {
                                    1 => crate::studio::theme::label(ui.ctx(), "1 plan", "1 shot")
                                        .into(),
                                    n => format!("{n} plans"),
                                }),
                            );
                            for (i, s) in self
                                .doc
                                .cut
                                .cast
                                .items
                                .iter()
                                .filter(|s| s.actor())
                                .take(lanes)
                                .enumerate()
                            {
                                let button = ui
                                    .add_sized(
                                        vec2(86., lane),
                                        Button::new(
                                            RichText::new(&s.name).color(theme::accent(ui)),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&s.name);
                                if self.reveal_lane == Some(i) {
                                    button.scroll_to_me(Some(egui::Align::Center));
                                }
                                if button.clicked() {
                                    self.pick_actor = Some(s.id);
                                    self.key_edit.actor = Some(s.id);
                                }
                            }
                            self.reveal_lane = None;
                            if self.tracks {
                                for (i, label) in TRACKS.iter().enumerate() {
                                    if ui
                                        .add_sized(
                                            vec2(86., lane),
                                            Button::selectable(!self.muted[i], *label),
                                        )
                                        .on_hover_text("Activer ou couper cette piste témoin")
                                        .clicked()
                                    {
                                        self.muted[i] = !self.muted[i];
                                        self.audio.stop();
                                    }
                                }
                            }
                        },
                    );
                    let w = width.max(100.) * (1u32 << self.zoom) as f32;
                    let mut scroll = egui::ScrollArea::horizontal()
                        .id_salt("timeline-scroll")
                        .max_width(width)
                        .scroll_source(
                            egui::scroll_area::ScrollSource::SCROLL_BAR
                                | egui::scroll_area::ScrollSource::MOUSE_WHEEL,
                        );
                    if (self.playing.is_some() || std::mem::take(&mut self.recenter))
                        && self.zoom > 0
                    {
                        scroll = scroll.horizontal_scroll_offset(
                            (w * self.doc.pos.head as f32 / total as f32 - width * 0.42)
                                .clamp(0., w - width),
                        );
                    }
                    scroll.show(ui, |ui| {
                        self.track_strip(ui, root, total, w, height);
                    });
                });
            });
    }

    fn transport_controls(&mut self, ui: &mut Ui, root: &Path, total: u32) {
        let head = self.doc.pos.head;
        if ui.button("|<").on_hover_text("Début").clicked() {
            self.seek(0);
        }
        if ui.button("<").on_hover_text("Image précédente").clicked() {
            self.seek(head.saturating_sub(1));
        }
        let running = self.playing.is_some();
        if ui
            .add(
                Button::new(if running {
                    "Pause"
                } else if !self.doc.pos.repeat && head == total - 1 {
                    crate::studio::theme::label(ui.ctx(), "Rejouer", "Replay")
                } else {
                    crate::studio::theme::label(ui.ctx(), "Lecture", "Play")
                })
                .fill(ui.visuals().selection.bg_fill),
            )
            .on_hover_text(theme::key_label(ui.ctx(), Key::Space))
            .clicked()
        {
            self.toggle(root);
        }
        if ui.button(">").on_hover_text("Image suivante").clicked() {
            self.seek(head + 1);
        }
        if ui.button(">|").on_hover_text("Dernière image").clicked() {
            self.seek(total - 1);
        }
        ui.label(
            RichText::new(tc(self.doc.pos.head))
                .monospace()
                .strong()
                .color(GOLD),
        );
        ui.monospace(format!("/ {}   24 i/s", tc(total)));
        ui.separator();
        if ui
            .toggle_value(&mut self.doc.pos.repeat, "Boucle")
            .clicked()
        {
            self.pause();
            self.touch();
        }
        if ui
            .small_button("Entrée")
            .on_hover_text("Début de boucle")
            .clicked()
        {
            self.pause();
            self.doc.pos.range = Some([
                head,
                self.doc.pos.range.map_or(total, |r| r[1]).max(head + 1),
            ]);
            self.doc.pos.repeat = true;
            self.touch();
        }
        if ui
            .small_button("Sortie")
            .on_hover_text("Dernière image de boucle")
            .clicked()
        {
            self.pause();
            self.doc.pos.range = Some([self.doc.pos.range.map_or(0, |r| r[0]).min(head), head + 1]);
            self.doc.pos.repeat = true;
            self.touch();
        }
        if self.doc.pos.range.is_some() && ui.small_button("Tout").clicked() {
            self.pause();
            self.doc.pos.range = None;
            self.touch();
        }
        if ui.button("+ Repère").clicked() {
            self.edit(false, |cut, pos| {
                cut.marks.push(Mark {
                    at: pos.head,
                    name: "À revoir".into(),
                });
                Ok(())
            });
        }
        ui.toggle_value(
            &mut self.tracks,
            crate::studio::theme::label(ui.ctx(), "Pistes", "Tracks"),
        );
        self.mix_panel(ui, root);
        self.key_panel(ui, total);
        if ui
            .small_button("−")
            .on_hover_text("Réduire la timeline")
            .clicked()
        {
            self.recenter = true;
            self.zoom = self.zoom.saturating_sub(1);
        }
        if ui
            .small_button("+")
            .on_hover_text("Agrandir la timeline")
            .clicked()
        {
            self.recenter = true;
            self.zoom = (self.zoom + 1).min(5);
        }
        if self.mode() == Mode::Stage
            && ui
                .toggle_value(&mut self.doc.pos.follow, "Suivre les plans")
                .changed()
        {
            self.pause();
            self.touch();
        }
    }
    pub(super) fn track_strip(
        &mut self,
        ui: &mut Ui,
        root: &Path,
        total: u32,
        w: f32,
        height: f32,
    ) {
        let lane = f32::from(theme::workshop(ui.ctx()).track);
        let (r, response) = ui.allocate_exact_size(vec2(w, height), egui::Sense::click_and_drag());
        let p = ui.painter_at(r);
        let lanes = self.doc.cut.cast.items.iter().filter(|s| s.actor()).count();
        let x = |t: u32| r.left() + w * t as f32 / total as f32;
        let y = r.top();
        let white = C::from_rgb(223, 232, 242);
        p.rect_filled(r, 0., C::from_rgb(15, 18, 23));
        let time =
            |pt: egui::Pos2| (((pt.x - r.left()) / w * total as f32).floor() as u32).min(total - 1);
        if response.secondary_clicked() {
            self.timeline_target = response
                .interact_pointer_pos()
                .filter(|pt| (y + 22. ..y + 68.).contains(&pt.y))
                .and_then(|pt| {
                    let frame = time(pt);
                    let (i, _) = self.doc.cut.locate(frame)?;
                    Some((self.doc.cut.shots[i].id, frame))
                });
        }
        if let Some((id, frame)) = self.timeline_target
            && let Some(i) = self.doc.cut.shots.iter().position(|s| s.id == id)
        {
            let mut action = None;
            response.context_menu(|ui| {
                action = actions::menu(ui, &self.doc.cut, i, frame);
            });
            if let Some(action) = action {
                self.shot_action(id, action, root);
                ui.ctx().request_repaint();
                return;
            }
        }
        let editing = self.roll_drag(ui, &response, &x) || self.key_drag(ui, &response, y, &time);
        if !editing
            && let Some(pt) = response.interact_pointer_pos()
            && (response.clicked() || response.dragged_by(egui::PointerButton::Primary))
        {
            let mut at = time(pt);
            if response.clicked() && pt.y >= y + 68. && pt.y < y + 68. + lanes as f32 * lane {
                let idx = ((pt.y - y - 68.) / lane) as usize;
                if let Some(s) = self
                    .doc
                    .cut
                    .cast
                    .items
                    .iter()
                    .filter(|s| s.actor())
                    .nth(idx)
                {
                    self.pick_actor = Some(s.id);
                    self.key_edit.actor = Some(s.id);
                    if let Some(k) = s
                        .keys
                        .iter()
                        .filter(|k| k.at < total && (pt.x - x(k.at)).abs() < 6.)
                        .min_by_key(|k| k.at.abs_diff(at))
                    {
                        at = k.at;
                    }
                }
            }
            let mut boundary = None;
            if response.clicked() && pt.y >= y + 22. && pt.y < y + 67. {
                let mut t = 0;
                for (i, s) in self.doc.cut.shots.iter().enumerate() {
                    if i > 0 && (pt.x - x(t)).abs() <= 5. {
                        boundary = Some(i);
                        break;
                    }
                    t += s.frames;
                }
            }
            if let Some(i) = boundary {
                self.inspect(i)
            } else {
                self.seek(at);
                if !self.doc.pos.repeat {
                    self.cut = None;
                }
            }
        }
        let step = [
            1, 2, 6, 12, 24, 48, 120, 240, 720, 1440, 7200, 14400, 86400, 360000,
        ]
        .into_iter()
        .find(|&n| n as f32 * w / total as f32 > 68.)
        .unwrap_or(360000);
        for frame in (0..total).step_by(step as usize) {
            let xx = x(frame);
            p.vline(xx, r.y_range(), Stroke::new(1., C::from_gray(49)));
            let text = if frame % FPS == 0 {
                format!("{:02}:{:02}", frame / FPS / 60, frame / FPS % 60)
            } else {
                format!("+{:02}i", frame % FPS)
            };
            p.text(
                pos2(xx + 4., y + 10.),
                Align2::LEFT_CENTER,
                text,
                FontId::monospace(11.),
                C::from_gray(170),
            );
        }
        if let Some([a, b]) = self.doc.pos.range {
            p.hline(
                x(a)..=x(b),
                y + 19.,
                Stroke::new(
                    3.,
                    if self.doc.pos.repeat {
                        theme::accent_over_image(ui)
                    } else {
                        C::GRAY
                    },
                ),
            );
        }
        let mut start = 0;
        for (idx, s) in self.doc.cut.shots.iter().enumerate() {
            let end = start + s.frames;
            let selected = (start..end).contains(&self.doc.pos.head);
            let block = Rect::from_min_max(pos2(x(start), y + 23.), pos2(x(end), y + 65.));
            let paint = p.with_clip_rect(p.clip_rect().intersect(block));
            paint.rect_filled(block.shrink(0.7), 1., PALETTE[(s.camera.id % 5) as usize]);
            if block.width() > 26. {
                paint.text(
                    block.left_top() + vec2(6., 4.),
                    Align2::LEFT_TOP,
                    format!("P{:02}   {}", s.id, s.action),
                    FontId::proportional(12.),
                    white,
                );
                paint.text(
                    block.left_bottom() + vec2(6., -4.),
                    Align2::LEFT_BOTTOM,
                    if let Some(track) = s.tracking {
                        format!(
                            "CAM {:02} · ACT {:02}   {} i",
                            s.camera.id, track.actor, s.frames
                        )
                    } else if let Some(end) = &s.end {
                        format!("CAM {:02} → {:02}   {} i", s.camera.id, end.id, s.frames)
                    } else {
                        format!("CAM {:02}   {} i", s.camera.id, s.frames)
                    },
                    FontId::monospace(11.),
                    white,
                );
            }
            if s.moving() {
                let base = block.bottom() - 3.5;
                paint.hline(
                    block.x_range(),
                    base,
                    Stroke::new(1., white.gamma_multiply(0.55)),
                );
                for key in &s.path {
                    paint.circle_filled(pos2(x(start + key.at), base), 2.5, white);
                }
            }
            if selected {
                p.rect_stroke(block, 1., Stroke::new(1.7, GOLD), egui::StrokeKind::Inside);
            }
            if self.cut == Some(idx) {
                p.vline(x(start), y + 22. ..=y + 65., Stroke::new(3., GOLD));
            }
            if self.tracks {
                for c in &s.cues {
                    let cx = x(c.absolute(start));
                    let cy = y + 68. + lanes as f32 * lane + c.track as f32 * lane;
                    let col = if !self.audible(c.track as usize) {
                        C::GRAY
                    } else if c.locked {
                        GOLD
                    } else {
                        theme::accent_over_image(ui)
                    };
                    if let Some(peaks) = self.mix.peaks.get(&c.file) {
                        if let Some(heights) = peaks {
                            for (n, h) in heights.iter().enumerate() {
                                let t = c.absolute(start) + n as u32;
                                if t >= total {
                                    break;
                                }
                                let h = (h * 8.).max(0.5);
                                p.rect_filled(
                                    Rect::from_min_max(
                                        pos2(x(t), cy + 10. - h),
                                        pos2(x(t + 1), cy + 10. + h),
                                    ),
                                    0.,
                                    col.gamma_multiply(0.5),
                                );
                            }
                        } else {
                            p.text(
                                pos2(cx + 4., cy + 1.),
                                Align2::LEFT_TOP,
                                "WAV absent",
                                FontId::monospace(11.),
                                WARN,
                            );
                        }
                    }
                    p.vline(cx, cy..=cy + lane - 1., Stroke::new(2., col));
                    p.text(
                        pos2(cx + 4., cy + 9.),
                        Align2::LEFT_CENTER,
                        format!("{}{}", if c.locked { "[V] " } else { "" }, c.label),
                        FontId::monospace(11.),
                        col,
                    );
                }
            }
            start = end;
        }
        let mut clip_hint = None;
        for (row, item) in self
            .doc
            .cut
            .cast
            .items
            .iter()
            .filter(|s| s.actor())
            .take(lanes)
            .enumerate()
        {
            let cy = y + 68. + (row as f32 + 0.5) * lane;
            if cy + lane * 0.5 < p.clip_rect().top() || cy - lane * 0.5 > p.clip_rect().bottom() {
                continue;
            }
            p.rect_filled(
                Rect::from_min_max(pos2(r.left(), cy - 9.), pos2(r.right(), cy + 9.)),
                0.,
                C::from_rgb(25, 39, 50),
            );
            for (i, k) in item.keys.iter().enumerate() {
                if k.at >= total {
                    break;
                }
                let cx = x(k.at);
                let end = item
                    .keys
                    .get(i + 1)
                    .map_or(total, |next| next.at.min(total));
                let stop = x(end);
                let active = (k.at..end).contains(&self.doc.pos.head);
                let col = if active {
                    GOLD
                } else {
                    theme::accent_over_image(ui)
                };
                if active {
                    p.rect_filled(
                        Rect::from_min_max(pos2(cx, cy - 9.), pos2(stop, cy + 9.)),
                        0.,
                        theme::accent_over_image(ui).lerp_to_gamma(C::from_rgb(17, 24, 31), 0.75),
                    );
                }
                if let Some([begin, finish]) = item.once_span(k) {
                    let boundary = x(finish.clamp(k.at, end));
                    if boundary > cx {
                        p.hline(cx..=boundary, cy + 8., Stroke::new(2., col));
                    }
                    if finish < end {
                        p.rect_filled(
                            Rect::from_min_max(pos2(boundary, cy - 9.), pos2(stop, cy + 9.)),
                            0.,
                            C::from_black_alpha(95),
                        );
                        if finish >= k.at {
                            p.vline(boundary, cy - 9. ..=cy + 9., Stroke::new(1.5, col));
                        }
                    }
                    if let Some(pt) = response.hover_pos()
                        && (pt.y - cy).abs() < lane * 0.5
                        && (cx..stop).contains(&pt.x)
                    {
                        let state = if time(pt) >= finish {
                            "Retour au neutre"
                        } else {
                            "Lecture unique"
                        };
                        clip_hint = Some(format!(
                            "{} · {}\n{state} · {} images à cette vitesse\nFin du geste · {} · retour au neutre",
                            item.name,
                            item.label(k),
                            finish.saturating_sub(begin),
                            tc(finish)
                        ));
                    }
                }
                let diamond = cx.max(r.left() + 5.);
                p.add(egui::Shape::convex_polygon(
                    vec![
                        pos2(diamond, cy - 5.),
                        pos2(diamond + 5., cy),
                        pos2(diamond, cy + 5.),
                        pos2(diamond - 5., cy),
                    ],
                    col,
                    Stroke::NONE,
                ));
                if stop - cx > 36. {
                    let area = Rect::from_min_max(pos2(cx, cy - 9.), pos2(stop - 5., cy + 9.));
                    p.with_clip_rect(p.clip_rect().intersect(area)).text(
                        pos2(diamond + 8., cy),
                        Align2::LEFT_CENTER,
                        item.label(k),
                        FontId::proportional(11.),
                        white,
                    );
                }
            }
        }
        for m in &self.doc.cut.marks {
            let pt = pos2(x(m.at), y + 17.);
            p.add(egui::Shape::convex_polygon(
                vec![pt, pt + vec2(-5., -8.), pt + vec2(5., -8.)],
                C::from_rgb(255, 118, 92),
                Stroke::NONE,
            ));
        }
        let cx = x(self.doc.pos.head);
        p.vline(cx, r.y_range(), Stroke::new(1.5, GOLD));
        p.rect_filled(
            Rect::from_center_size(pos2(cx, y + 3.), vec2(9., 6.)),
            0.,
            GOLD,
        );
        if let Some(pointer) = ui.input(|i| i.pointer.hover_pos())
            && response.contains_pointer()
            && self.resource_drop(
                ui,
                root,
                &response,
                time(pointer),
                ((pointer.y - y - 68.) / lane).floor() as i32,
                lanes,
            )
        {
            return;
        }
        if let Some(pt) = response.hover_pos() {
            let text = clip_hint.unwrap_or_else(|| {
                if (y + 22. ..y + 68.).contains(&pt.y)
                    && let Some((i, _)) = self.doc.cut.locate(time(pt))
                {
                    let shot = &self.doc.cut.shots[i];
                    let movement = if let Some(end) = &shot.end {
                        let mut route = format!("\nCAM {:02}", shot.camera.id);
                        for (index, key) in shot.path.iter().enumerate() {
                            if index % 4 == 3 {
                                route.push('\n');
                            }
                            route.push_str(&format!(" → {:02} ({} i)", key.camera.id, key.at));
                        }
                        format!("{route} → {:02}\n{}", end.id, shot.interpolation.label())
                    } else {
                        String::new()
                    };
                    format!(
                        "P{:02} · {}\n{} · {} images{movement}\nGlisser le bord · régler la coupe\nClic droit · actions du plan",
                        shot.id,
                        shot.action,
                        tc(time(pt)),
                        shot.frames
                    )
                } else {
                    format!("{} · glisser pour parcourir", tc(time(pt)))
                }
            });
            response.on_hover_text(text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn secondary_click_targets_shot_under_pointer_without_seeking() {
        let mut board = Board::default();
        for id in 1..=2 {
            board.doc.cut.push(Camera {
                id,
                revision: 1,
                name: format!("Caméra {id}"),
                locked: false,
                view: View::default(),
            });
        }
        let ctx = egui::Context::default();
        let pos = pos2(450., 45.);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(pos), button(true)],
            vec![button(false)],
        ] {
            ctx.run_ui(
                egui::RawInput {
                    events,
                    focused: true,
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(800., 540.))),
                    ..Default::default()
                },
                |ui| {
                    board.track_strip(ui, Path::new("."), 144, 600., 68.);
                },
            )
            .drop_without_applying_deltas();
        }
        assert!(matches!(board.timeline_target, Some((2, 72..=143))));
        assert_eq!(board.doc.pos.head, 0);
        assert!(board.undo.is_empty());
    }
}
