use super::*;
#[path = "action_move.rs"]
mod action_move;
#[path = "camera_path.rs"]
mod camera_path;
#[path = "tracking.rs"]
mod tracking;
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
        ui.collapsing("Ressources du projet", |ui| self.story_resources(ui));
        self.board.film_selector(ui);
        self.render_preparation(ui);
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
        self.board.blender_return_panel(ui, &self.project, i, local);
        if self.directing_panel(ui, i) {
            return;
        }
        let count = self.board.doc.cut.shots.len();
        let start = self.board.doc.cut.start(i);
        let original = self.board.doc.cut.shots[i].clone();
        let mut s = original.clone();
        ui.push_id(s.id, |ui| {
            self.board
                .desk
                .fields(ui, &mut s, &self.board.doc.cut, start, local)
        });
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
                self.board
                    .shot_action(original.id, actions::Action::Duplicate, &self.project.root);
            }
        });
        if self.board.doc.cut.shots.get(i) != Some(&original) {
            return;
        }
        if count > 1 {
            if action_move::panel(ui, &mut self.board, i) {
                return;
            }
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
        if let Some(j) = self.board.cut.filter(|&j| j > 0 && j < count) {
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
            let mut duration = self
                .board
                .duration_draft
                .filter(|(id, _)| *id == s.id)
                .map_or(s.frames, |(_, n)| n);
            ui.horizontal_wrapped(|ui| {
                ui.label("Durée");
                ui.add(
                    egui::DragValue::new(&mut duration)
                        .range(1..=MAX_LEN)
                        .speed(0.35)
                        .suffix(" i"),
                );
                ui.monospace(format!("{:.2} s", duration as f32 / FPS as f32));
            });
            if duration != s.frames {
                if self.board.duration_draft != Some((s.id, duration)) {
                    self.board.pause();
                }
                self.board.duration_draft = Some((s.id, duration));
                let cut = &self.board.doc.cut;
                let end = cut.total() - s.frames + duration;
                ui.weak(format!("Fin de séquence · {}", tc(end)));
                cut.show_impact(ui, start + duration.min(s.frames), end);
                let blocked = s.cues.iter().any(|c| !c.locked && c.at >= duration)
                    || cut.marks.iter().any(|m| m.at >= end)
                    || cut
                        .shots
                        .iter()
                        .flat_map(|shot| &shot.cues)
                        .any(|c| c.locked && c.at >= end);
                if blocked {
                    ui.colored_label(
                        WARN,
                        "Un son ou un repère sortirait du plan ou de la séquence.",
                    );
                }
                if ui.button("Durée et jeu…").on_hover_text("Voir les médias, les clés hors lecture et choisir les gestes à décaler.").clicked(){
                    self.board.begin_retime(retime::Change::Duration{shot:s.id,frames:duration});
                }
                let mut candidate = s.clone();
                candidate.frames = duration;
                let valid = candidate.validate();
                if !blocked && let Err(reason) = &valid {
                    ui.colored_label(WARN, reason);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!blocked && valid.is_ok(), Button::new("Appliquer la durée"))
                        .clicked()
                    {
                        s.frames = duration;
                    }
                    if ui.button("Annuler").clicked() {
                        self.board.duration_draft = None;
                    }
                });
            } else {
                self.board.duration_draft = None;
            }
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
                    self.rig.free = self.board.doc.cut.shot_view(i,local);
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
            ui.add_enabled_ui(self.board.playing.is_none(), |ui| {
                tracking::controls(ui,&self.board.doc.cut,&mut s,start,local);
            });
            if s == original {
                self.cinematography(ui,i,local,&mut s);
                self.coverage_panel(ui, i);
            }
            let jump = ui.add_enabled_ui(self.board.playing.is_none(), |ui| {
                camera_path::path_controls(ui, &self.rig, &mut s, local)
            }).inner;
            if let Some(frame) = jump {
                self.board.seek(start + frame);
                self.board.switch(Mode::Film);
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
            if original.source.is_some() {
                ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
                match self.board.renders.status(&self.project.root,&self.board.doc,i) {
                    Ok(label) => { ui.label(label); }
                    Err(error) => { ui.colored_label(WARN,format!("{error} · cadrage natif affiché.")); }
                }
            }
            if !s.card.pins.is_empty(){
                ui.horizontal_wrapped(|ui|{
                    ui.label("Images épinglées");
                    for (&at,src) in &s.card.pins{
                        if ui.add_enabled(at<s.frames,Button::selectable(s.card.reference.as_ref()==Some(src),format!("i{at}"))).on_hover_text(src.label()).clicked(){
                            self.board.seek(start+at);
                            s.card.reference=Some(src.clone());
                        }
                    }
                });
            }
            if let Some(src)=&s.card.reference{
                ui.label(format!("Référence · {}",src.label()));
                let (rect,_)=ui.allocate_exact_size(vec2(ui.available_width(),105.),egui::Sense::hover());
                if let Err(e)=self.board.renders.paint_reference(ui,rect,&self.project.root,src){ui.colored_label(WARN,e);}
                if ui.small_button("Retirer la référence").clicked(){
                    s.card.pins.retain(|_,v|v!=src);
                    s.card.reference=None;
                }
            }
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
                        if s == original {
                            ui.horizontal_wrapped(|ui| {
                                let ready = !self.board.pending && !self.board.conflict && self.board.playing.is_none()
                                    && !self.board.renders.sequence_busy();
                                if ui.add_enabled(ready, Button::new("Mémoriser la séquence"))
                                    .on_hover_text("Contrôle tous les PNG de la séquence et mémorise ce montage. Aucun pixel modifié.")
                                    .on_disabled_hover_text("Arrête la lecture et enregistre le plan. Attends la fin du contrôle en cours.")
                                    .clicked() && let Err(e)=self.board.remember_sequence(&self.project,i) {
                                    self.board.error(e);
                                }
                                if ui.button("Revérifier").clicked(){self.board.renders.recheck();}
                            });
                        }
                        ui.add(
                            egui::DragValue::new(&mut s.trim)
                                .range(0..=n.saturating_sub(s.frames))
                                .prefix("Entrée + "),
                        );
                    } else if s == original {
                        ui.weak("Image fixe sur toute la durée du plan. Enregistre le montage, puis mémorise uniquement un PNG correspondant à ce cadrage et à cette animation.");
                        ui.horizontal_wrapped(|ui|{
                            if ui.add_enabled(!self.board.pending && !self.board.conflict && self.board.playing.is_none(),Button::new("Mémoriser ce retour")).on_hover_text("Remplace l’empreinte locale du PNG pour ce plan, hors historique du montage. Aucun pixel modifié.").on_disabled_hover_text("Arrête la lecture et enregistre le plan.").clicked()
                                && let Err(e)=self.board.remember_still(&self.project,i){
                                self.board.error(e);
                            }
                            if ui.button("Revérifier").clicked(){self.board.renders.recheck();}
                        });
                    }
                    if ui.button("Revenir à la caméra").clicked() {
                        s.source = None;
                        s.trim = 0;
                    }
                }
            });
            self.sound_fields(ui, &mut s, start, local);
            s.sync_voice(start);
            if ui.small_button("Retirer le plan…").clicked() {
                self.board
                    .shot_action(s.id, actions::Action::Remove, &self.project.root);
            }
        });
        if s != original {
            let grouping = s.frames == original.frames
                && (ui.ctx().egui_wants_keyboard_input() || ui.input(|i| i.pointer.any_down()));
            self.board.edit(grouping, |cut, pos| {
                if cut.shots.get(i).is_some_and(|v| v.id == s.id) {
                    pos.head = start + pos.head.saturating_sub(start).min(s.frames - 1);
                    cut.shots[i] = s;
                }
                Ok(())
            })
        }
        self.mark_fields(ui);
    }
    fn sound_fields(&mut self, ui: &mut Ui, s: &mut Shot, start: u32, local: u32) {
        let heading = if s.card.candidate.is_some() {
            "Voix à examiner".to_string()
        } else {
            format!("Sons témoins   /   {}", s.cues.len())
        };
        egui::CollapsingHeader::new(heading)
            .id_salt("sounds")
            .show(ui, |ui| {
                ui.weak(
                    "Fichier WAV dans audio/ ou clic témoin. [V] fixe le son à son image absolue.",
                );
                s.voice_panel(ui, &self.project.root, &self.board.doc.cut, start, local);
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
        let preview = self.board.preview_roll(i);
        let at = preview.as_ref().unwrap_or(&self.board.doc.cut).start(i);
        theme::strip(ui, &format!("RACCORD   /   {}", tc(at)));
        let w = (ui.available_width() - 6.) / 2.;
        ui.horizontal(|ui| {
            for frame in [at - 1, at] {
                let (r, response) =
                    ui.allocate_exact_size(vec2(w, w * 0.63 + 19.), egui::Sense::click());
                let rect = Rect::from_min_size(r.min, vec2(w, w * 0.63));
                let cut = preview.as_ref().unwrap_or(&self.board.doc.cut);
                let (j, t) = cut.locate(frame).unwrap();
                let v = cut.shot_view(j, t);
                ui.painter().rect_filled(rect, 0., C::BLACK);
                if preview.is_some()
                    || !self
                        .board
                        .renders
                        .paint_plan(ui, rect, &self.project.root, &self.board.doc, j, t)
                        .unwrap_or(false)
                {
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
        ui.weak("Glisser la coupe · Alt + ← / → pour une image");
        if preview.is_some() {
            return;
        }
        ui.collapsing("Décalage précis", |ui| {
            let cut = &self.board.doc.cut;
            let left = &cut.shots[i - 1];
            let right = &cut.shots[i];
            let id = ui.make_persistent_id(("roll-frames", left.id, right.id, at));
            let mut step = ui.ctx().data(|d| d.get_temp::<i32>(id)).unwrap_or(0);
            let low = 1 - left.frames as i32;
            let high = right.frames as i32 - 1;
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::DragValue::new(&mut step)
                        .range(low..=high)
                        .suffix(" i"),
                );
                ui.monospace(tc(at.saturating_add_signed(step)));
            });
            if step != 0 {
                match cut.rolled_pair(i, step) {
                    Ok((a, b)) => {
                        ui.label(format!(
                            "P{:02} · {} i    P{:02} · {} i",
                            a.id, a.frames, b.id, b.frames
                        ));
                        let new = at.saturating_add_signed(step);
                        let keys = cut
                            .cast
                            .items
                            .iter()
                            .filter(|item| item.actor())
                            .flat_map(|item| &item.keys)
                            .filter(|k| (at.min(new)..at.max(new)).contains(&k.at))
                            .count();
                        if keys > 0 {
                            ui.colored_label(
                                WARN,
                                format!("Clés passant dans le plan voisin · {keys}"),
                            );
                        }
                        let right_id=right.id;
                        if ui.button("Coupe et jeu…").on_hover_text("Recaler les gestes sélectionnés avec le raccord. Les sons verrouillés restent fixes.").clicked(){
                            self.board.begin_retime(retime::Change::Roll{right:right_id,delta:step});
                        }
                        if ui.button("Déplacer la coupe").clicked() {
                            self.board.roll(i, step);
                            step = 0;
                        }
                    }
                    Err(reason) => {
                        ui.colored_label(WARN, reason);
                    }
                }
            }
            ui.data_mut(|d| d.insert_temp(id, step));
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
