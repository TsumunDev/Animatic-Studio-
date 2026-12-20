use super::*;
fn cameras(ui: &mut Ui, rig: &Rig, label: &str, current: Option<&Camera>) -> Option<Camera> {
    let mut picked = None;
    egui::ComboBox::from_id_salt(label)
        .width(ui.available_width() - 2.)
        .selected_text(current.map_or_else(
            || label.to_owned(),
            |c| format!("{:02}   {}   r{}", c.id, c.name, c.revision),
        ))
        .show_ui(ui, |ui| {
            for c in &rig.cameras {
                if ui
                    .selectable_label(
                        current.is_some_and(|s| s.id == c.id),
                        format!("{:02}   {}   r{}", c.id, c.name, c.revision),
                    )
                    .clicked()
                {
                    picked = Some(c.clone());
                }
            }
        });
    picked
}
impl Live {
    pub(super) fn inspector(&mut self, ui: &mut Ui) {
        theme::strip(ui, "SÉQUENCE   /   24 i/s");
        if let Some(c) = cameras(ui, &self.rig, "+ Ajouter depuis une caméra", None) {
            self.board.append(c);
        }
        if self.rig.cameras.is_empty() {
            ui.weak("Crée une caméra sur le plateau avec C.");
        }
        let Some((i, local)) = self.board.current() else {
            return;
        };
        let count = self.board.doc.cut.shots.len();
        let start = self.board.doc.cut.start(i);
        let original = self.board.doc.cut.shots[i].clone();
        let mut s = original.clone();
        ui.horizontal_wrapped(|ui| {
            ui.monospace(format!("{:02} / {:02}", i + 1, count));
            if ui.add_enabled(i > 0, Button::new("Avant")).clicked() {
                self.board.reorder(i, i - 1)
            }
            if ui
                .add_enabled(i + 1 < count, Button::new("Après"))
                .clicked()
            {
                self.board.reorder(i, i + 1)
            }
            if ui
                .add_enabled(count < MAX_SHOTS, Button::new("Dupliquer"))
                .clicked()
            {
                self.board.edit(false, |cut, pos| {
                    let mut dupe = cut.shots[i].clone();
                    dupe.id = cut.next;
                    cut.next += 1;
                    dupe.cues.retain(|c| !c.locked);
                    cut.shots.insert(i + 1, dupe);
                    pos.head = cut.start(i + 1);
                    Ok(())
                })
            }
        });
        if self.board.doc.cut.shots.get(i) != Some(&original) {
            return;
        }
        if count > 1 {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(i > 0, Button::new("Raccord précédent"))
                    .clicked()
                {
                    self.board.inspect(i);
                }
                if ui
                    .add_enabled(i + 1 < count, Button::new("Suivant"))
                    .clicked()
                {
                    self.board.inspect(i + 1);
                }
            });
        }
        if let Some(j) = self.board.cut {
            self.cut_inspector(ui, j);
        }
        if self.board.doc.cut.shots.get(i) != Some(&original) {
            return;
        }
        ui.add_space(5.);
        theme::strip(ui, &format!("PLAN {:02}    /    {}", s.id, tc(start)));
        ui.push_id(s.id, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut s.action)
                    .desired_width(f32::INFINITY)
                    .hint_text("Action")
                    .char_limit(118),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label("Durée");
                ui.add(
                    egui::DragValue::new(&mut s.frames)
                        .range(1..=MAX_LEN)
                        .speed(0.35)
                        .suffix(" i"),
                );
                ui.monospace(format!("{:.2} s", s.frames as f32 / FPS as f32));
            });
            ui.add(
                egui::TextEdit::singleline(&mut s.framing)
                    .hint_text("Cadrage")
                    .char_limit(48)
                    .desired_width(f32::INFINITY),
            );
            ui.label("Caméra de départ");
            if let Some(c) = cameras(ui, &self.rig, "camera", Some(&s.camera)) {
                s.camera = c;
            }
            let live = self
                .rig
                .cameras
                .iter()
                .find(|c| c.id == s.camera.id)
                .cloned();
            let changed = live
                .as_ref()
                .is_none_or(|c| c.revision != s.camera.revision || c.view != s.camera.view);
            if changed {
                ui.colored_label(
                    WARN,
                    if live.is_some() {
                        "Nouvelle révision disponible"
                    } else {
                        "Caméra retirée · cadrage conservé"
                    },
                );
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Voir sur le plateau").clicked() {
                    if let Some(c) = &live {
                        self.change(|r| {
                            r.selected = Some(c.id);
                            Ok(())
                        });
                    }
                    self.board.pause();
                    self.board.switch(Mode::Stage);
                    self.board.doc.pos.follow = false;
                    self.rig.free = original.view(local);
                    self.last_input = Some(Instant::now());
                    self.monitor = true;
                    self.solo = false;
                }
                if ui
                    .add_enabled(live.is_some(), Button::new("Actualiser"))
                    .on_hover_text("Reprendre la révision actuelle et sa vignette")
                    .clicked()
                    && let Some(c) = live
                {
                    s.camera = c;
                }
            });
            if let Some(c) = cameras(ui, &self.rig, "+ Mouvement vers…", s.end.as_ref()) {
                s.end = Some(c);
            }
            if let Some(end) = &s.end {
                match self.rig.cameras.iter().find(|c| c.id == end.id) {
                    None => {
                        ui.colored_label(WARN, "Caméra finale retirée · cadrage conservé");
                    }
                    Some(c)
                        if (c.revision != end.revision || c.view != end.view)
                            && ui.button("Actualiser la caméra finale").clicked() =>
                    {
                        s.end = Some(c.clone());
                    }
                    _ => {}
                }
            }
            if s.end.is_some() && ui.small_button("Retirer le mouvement").clicked() {
                s.end = None;
            }
            ui.add(
                egui::TextEdit::multiline(&mut s.notes)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .hint_text("Notes de mise en scène")
                    .char_limit(1024),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label("Flèche");
                ui.spacing_mut().item_spacing.x = 2.;
                if ui
                    .selectable_label(s.arrow == 0, "–")
                    .on_hover_text("Sans flèche")
                    .clicked()
                {
                    s.arrow = 0;
                }
                for n in 1..=8 {
                    let button = ui.add_sized(vec2(20., 20.), Button::selectable(s.arrow == n, ""));
                    let angle = (n - 1) as f32 * std::f32::consts::FRAC_PI_4;
                    let delta = egui::Vec2::angled(angle) * 13.;
                    ui.painter().arrow(
                        button.rect.center() - delta * 0.5,
                        delta,
                        Stroke::new(
                            1.5,
                            if s.arrow == n {
                                GOLD
                            } else {
                                ui.visuals().text_color()
                            },
                        ),
                    );
                    if button.clicked() {
                        s.arrow = n;
                    }
                }
            });
            ui.collapsing("Rendu Blender   /   PNG", |ui| {
                ui.weak("Choisir un fichier sous le dossier du projet.");
                ui.horizontal_wrapped(|ui| {
                    for (sequence, label) in [(false, "Image fixe…"), (true, "Séquence…")] {
                        if ui.button(label).clicked() {
                            match self.board.renders.choose(&self.project.root, sequence) {
                                Ok(Some(src)) => {
                                    s.source = Some(src);
                                    s.trim = 0;
                                }
                                Ok(None) => {}
                                Err(e) => self.board.error(e),
                            }
                        }
                    }
                });
                if let Some(src) = &s.source {
                    ui.label(src.label());
                    if let Some(n) = src.frames() {
                        ui.add(
                            egui::DragValue::new(&mut s.trim)
                                .range(0..=n.saturating_sub(s.frames))
                                .prefix("Entrée + "),
                        );
                    }
                    if ui.button("Revenir à la caméra").clicked() {
                        s.source = None;
                        s.trim = 0;
                    }
                }
            });
            self.sound_fields(ui, &mut s, start, local);
            if self.board.confirm == Some(s.id) && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.board.confirm = None;
            }
            if self.board.confirm == Some(s.id) {
                ui.label(format!(
                    "P{:02} · {} images · {} sons",
                    s.id,
                    s.frames,
                    s.cues.len()
                ));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Confirmer le retrait").clicked() {
                        self.board.cut = None;
                        self.board.edit(false, |cut, pos| {
                            if cut.shots[i].cues.iter().any(|c| c.locked) {
                                return Err(
                                    "Déverrouille les sons de ce plan avant de le retirer.".into(),
                                );
                            }
                            cut.shots.remove(i);
                            pos.head = start;
                            Ok(())
                        });
                    }
                    if ui.button("Garder").clicked() {
                        self.board.confirm = None
                    }
                });
            } else if ui.small_button("Retirer le plan…").clicked() {
                self.board.confirm = Some(s.id);
            }
        });
        if s != original {
            let grouping =
                ui.ctx().egui_wants_keyboard_input() || ui.input(|i| i.pointer.any_down());
            self.board.edit(grouping, |cut, pos| {
                if cut.shots.get(i).is_some_and(|v| v.id == s.id) {
                    pos.head = start + local.min(s.frames - 1);
                    cut.shots[i] = s;
                }
                Ok(())
            })
        }
        self.mark_fields(ui);
    }
    fn sound_fields(&mut self, ui: &mut Ui, s: &mut Shot, start: u32, local: u32) {
        egui::CollapsingHeader::new(format!("Sons témoins   /   {}", s.cues.len()))
            .id_salt("sounds")
            .show(ui, |ui| {
                ui.weak(
                    "Fichier WAV dans audio/ ou clic témoin. [V] fixe le son à son image absolue.",
                );
                let mut remove = None;
                for (n, c) in s.cues.iter_mut().enumerate() {
                    ui.push_id(n, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(TRACKS[c.track as usize]);
                            let at = c.absolute(start);
                            if ui.selectable_label(c.locked, "[V]").clicked() {
                                if !c.locked {
                                    c.at = at;
                                    c.locked = true;
                                } else {
                                    c.at = at.saturating_sub(start).min(s.frames - 1);
                                    c.locked = false;
                                }
                            }
                            let end = if c.locked {
                                self.board.doc.cut.total()
                            } else {
                                s.frames
                            };
                            ui.add(
                                egui::DragValue::new(&mut c.at)
                                    .range(0..=end - 1)
                                    .suffix(" i"),
                            );
                            if ui.small_button("×").clicked() {
                                remove = Some(n)
                            }
                        });
                        ui.add(
                            egui::TextEdit::singleline(&mut c.label)
                                .hint_text("Repère sonore")
                                .char_limit(60),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut c.file)
                                .hint_text("exemple.wav")
                                .char_limit(100),
                        );
                        ui.monospace(tc(c.absolute(start)));
                    });
                }
                if let Some(n) = remove {
                    s.cues.remove(n);
                }
                ui.horizontal_wrapped(|ui| {
                    for (i, t) in TRACKS.iter().enumerate() {
                        if ui.small_button(format!("+ {t}")).clicked() {
                            s.cues.push(Cue {
                                track: i as u8,
                                label: t.to_string(),
                                file: String::new(),
                                at: local,
                                locked: false,
                            });
                            self.board.tracks = true;
                        }
                    }
                });
            });
    }
    fn mark_fields(&mut self, ui: &mut Ui) {
        if self.board.doc.cut.marks.is_empty() {
            return;
        }
        theme::strip(ui, "REPÈRES");
        let mut marks = self.board.doc.cut.marks.clone();
        let mut remove = None;
        for (i, m) in marks.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                if ui.small_button(tc(m.at)).clicked() {
                    self.board.seek(m.at);
                }
                ui.add(
                    egui::TextEdit::singleline(&mut m.name)
                        .desired_width((ui.available_width() - 28.).max(60.))
                        .char_limit(60),
                );
                if ui.small_button("×").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            marks.remove(i);
        }
        if marks != self.board.doc.cut.marks {
            self.board.edit(true, |cut, _| {
                cut.marks = marks;
                Ok(())
            })
        }
    }
    fn cut_inspector(&mut self, ui: &mut Ui, i: usize) {
        let at = self.board.doc.cut.start(i);
        theme::strip(ui, &format!("RACCORD   /   {}", tc(at)));
        let w = (ui.available_width() - 6.) / 2.;
        ui.horizontal(|ui| {
            for frame in [at - 1, at] {
                let (r, response) =
                    ui.allocate_exact_size(vec2(w, w * 0.63 + 19.), egui::Sense::click());
                let rect = Rect::from_min_size(r.min, vec2(w, w * 0.63));
                let (j, t) = self.board.doc.cut.locate(frame).unwrap();
                let s = &self.board.doc.cut.shots[j];
                let v = s.view(t);
                ui.painter().rect_filled(rect, 0., C::BLACK);
                if let Some(src) = &s.source {
                    if let Err(e) =
                        self.board
                            .renders
                            .paint(ui, rect, &self.project.root, src, t + s.trim)
                    {
                        self.board.error(e);
                    }
                } else {
                    self.board
                        .doc
                        .cut
                        .cast
                        .draw(&mut self.scene, self.floor.origin, frame);
                    self.scene
                        .still(ui, motion::fit(rect, v.aspect), v, &self.project.root);
                }
                ui.painter().text(
                    r.center_bottom(),
                    Align2::CENTER_BOTTOM,
                    tc(frame),
                    FontId::monospace(11.),
                    if frame == at { GOLD } else { theme::accent(ui) },
                );
                if response.clicked() {
                    self.board.seek(frame);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for step in [-5, -1, 1, 5] {
                if ui.small_button(format!("{step:+} i")).clicked() {
                    self.board.roll(i, step);
                }
            }
            if ui.small_button("Boucler").clicked() {
                self.board.loop_cut(i, &self.project.root);
            }
            if ui.small_button("×").clicked() {
                self.board.cut = None;
            }
        });
    }
}
