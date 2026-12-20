use super::*;
const LANE: f32 = 20.;
impl Board {
    pub(in crate::stage) fn timeline(&mut self, ui: &mut Ui, root: &Path) {
        let total = self.doc.cut.duration();
        let count = self.doc.cut.cast.items.iter().filter(|s| s.actor()).count();
        let lanes = count.min(3);
        if total == 0 {
            return;
        }
        egui::Panel::bottom("edit-track").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                self.transport_controls(ui, root, total);
            });
            let height = if self.tracks { 128. } else { 68. } + lanes as f32 * LANE;
            ui.horizontal(|ui| {
                let width = ui.available_width() - 96.;
                ui.allocate_ui_with_layout(
                    vec2(86., height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        ui.add_sized(
                            vec2(86., 22.),
                            egui::Label::new(
                                RichText::new("TEMPS").monospace().color(theme::accent(ui)),
                            ),
                        );
                        ui.add_sized(
                            vec2(86., 46.),
                            egui::Label::new(format!("{} plans", self.doc.cut.shots.len())),
                        );
                        self.lane = self.lane.min(count.saturating_sub(1) / 3 * 3);
                        for (i, s) in self
                            .doc
                            .cut
                            .cast
                            .items
                            .iter()
                            .filter(|s| s.actor())
                            .skip(self.lane)
                            .take(lanes)
                            .enumerate()
                        {
                            if ui
                                .add_sized(
                                    vec2(86., LANE),
                                    Button::new(RichText::new(&s.name).color(theme::accent(ui)))
                                        .truncate(),
                                )
                                .on_hover_text("Sélectionner sur le plateau")
                                .clicked()
                            {
                                self.pick_actor = Some(s.id);
                            }
                            if i + 1 == count - self.lane && i + 1 < lanes {
                                ui.add_space(LANE * (lanes - i - 1) as f32);
                            }
                        }
                        if self.tracks {
                            for (i, label) in TRACKS.iter().enumerate() {
                                if ui
                                    .add_sized(
                                        vec2(86., LANE),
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
                if self.playing.is_some() && self.zoom > 0 {
                    scroll = scroll.horizontal_scroll_offset(
                        (w * self.doc.pos.head as f32 / total as f32 - width * 0.42)
                            .clamp(0., w - width),
                    );
                }
                scroll.show(ui, |ui| {
                    self.track_strip(ui, total, w, height);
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
                Button::new(if running { "Pause" } else { "Lecture" })
                    .fill(ui.visuals().selection.bg_fill),
            )
            .on_hover_text("Espace")
            .clicked()
        {
            self.toggle(root);
        }
        if ui.button(">").on_hover_text("Image suivante").clicked() {
            self.seek(head + 1);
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
            .small_button("I")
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
            .small_button("O")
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
        ui.toggle_value(&mut self.tracks, "Pistes");
        let actors = self.doc.cut.cast.items.iter().filter(|s| s.actor()).count();
        if actors > 3
            && ui
                .small_button(format!(
                    "Acteurs {}/{}",
                    self.lane / 3 + 1,
                    actors.div_ceil(3)
                ))
                .on_hover_text("Pistes suivantes")
                .clicked()
        {
            self.lane = if self.lane + 3 >= actors {
                0
            } else {
                self.lane + 3
            };
        }
        if ui.small_button("−").clicked() {
            self.zoom = self.zoom.saturating_sub(1);
        }
        if ui.small_button("+").clicked() {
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
    fn track_strip(&mut self, ui: &mut Ui, total: u32, w: f32, height: f32) {
        let (r, response) = ui.allocate_exact_size(vec2(w, height), egui::Sense::click_and_drag());
        let p = ui.painter_at(r);
        let lanes = self
            .doc
            .cut
            .cast
            .items
            .iter()
            .filter(|s| s.actor())
            .count()
            .min(3);
        let x = |t: u32| r.left() + w * t as f32 / total as f32;
        let y = r.top();
        let white = C::from_rgb(223, 232, 242);
        p.rect_filled(r, 0., C::from_rgb(15, 18, 23));
        let time =
            |pt: egui::Pos2| (((pt.x - r.left()) / w * total as f32).floor() as u32).min(total - 1);
        if let Some(pt) = response.interact_pointer_pos()
            && (response.clicked() || response.dragged())
        {
            let mut at = time(pt);
            if response.clicked() && pt.y >= y + 68. && pt.y < y + 68. + lanes as f32 * LANE {
                let idx = ((pt.y - y - 68.) / LANE) as usize;
                if let Some(s) = self
                    .doc
                    .cut
                    .cast
                    .items
                    .iter()
                    .filter(|s| s.actor())
                    .nth(self.lane + idx)
                {
                    self.pick_actor = Some(s.id);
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
                    format!("CAM {:02}   {} i", s.camera.id, s.frames),
                    FontId::monospace(11.),
                    white,
                );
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
                    let cy = y + 68. + lanes as f32 * LANE + c.track as f32 * LANE;
                    let col = if self.muted[c.track as usize] {
                        C::GRAY
                    } else if c.locked {
                        GOLD
                    } else {
                        theme::accent_over_image(ui)
                    };
                    p.vline(cx, cy..=cy + LANE - 1., Stroke::new(2., col));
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
        for (row, item) in self
            .doc
            .cut
            .cast
            .items
            .iter()
            .filter(|s| s.actor())
            .skip(self.lane)
            .take(lanes)
            .enumerate()
        {
            let cy = y + 78. + row as f32 * LANE;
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
        if let Some(pt) = response.hover_pos() {
            response.on_hover_text(format!(
                "{}   ·   glisser pour parcourir, cliquer sur une coupe pour le raccord",
                tc(time(pt))
            ));
        }
    }
}
