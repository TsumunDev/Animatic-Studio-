//! Shared commands for the board, inspector and timeline. Targets use stable shot IDs.
use super::*;

pub(super) enum Action {
    Go(bool),
    Shift(bool),
    Poster(u32),
    Duplicate,
    Split(u32),
    Remove,
}

pub(super) fn menu(ui: &mut Ui, cut: &Cut, index: usize, frame: u32) -> Option<Action> {
    let shot = &cut.shots[index];
    let start = cut.start(index);
    let mut result = None;
    ui.strong(format!("P{:02}  ·  {} images", shot.id, shot.frames));
    ui.monospace(tc(start));
    ui.separator();
    if ui.button("Aller au plan").clicked() {
        result = Some(Action::Go(false));
    }
    if ui.button("Lire à partir du plan").clicked() {
        result = Some(Action::Go(true));
    }
    if ui.button("Copier le repère").clicked() {
        ui.ctx().copy_text(format!(
            "P{:02} · {} · {}",
            shot.id,
            tc(start),
            shot.camera.name
        ));
        ui.close();
    }
    ui.separator();
    if (start..start + shot.frames).contains(&frame) && ui.button("Image de la carte ici").clicked()
    {
        result = Some(Action::Poster(frame - start));
    }
    if ui
        .add_enabled(index > 0, Button::new("Déplacer avant"))
        .clicked()
    {
        result = Some(Action::Shift(false));
    }
    if ui
        .add_enabled(index + 1 < cut.shots.len(), Button::new("Déplacer après"))
        .clicked()
    {
        result = Some(Action::Shift(true));
    }
    let room = cut.shots.len() < MAX_SHOTS;
    if ui.add_enabled(room,Button::new("Dupliquer"))
        .on_hover_text("Copie la caméra et les sons relatifs. Les clés des acteurs et les sons verrouillés restent à leur image.")
        .clicked()
    {
        result=Some(Action::Duplicate);
    }
    let inside = frame > start && frame < start + shot.frames;
    let reason = if !room {
        "Nombre maximal de plans atteint."
    } else if shot.moving() {
        "Le mouvement de caméra doit rester entier."
    } else {
        "Choisis une image à l’intérieur du plan."
    };
    if ui
        .add_enabled(room && inside && !shot.moving(), Button::new("Scinder ici"))
        .on_hover_text(format!("Début du second plan · {}", tc(frame)))
        .on_disabled_hover_text(reason)
        .clicked()
    {
        result = Some(Action::Split(frame));
    }
    ui.separator();
    if ui.button("Retirer le plan…").clicked() {
        result = Some(Action::Remove);
    }
    if result.is_some() {
        ui.close();
    }
    result
}

impl Cut {
    pub(super) fn shot_index(&self, id: u64) -> R<usize> {
        self.shots
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| "Plan introuvable.".into())
    }
    pub(super) fn split_shot(&mut self, id: u64, frame: u32) -> R<()> {
        let i = self.shot_index(id)?;
        let start = self.start(i);
        let left = &mut self.shots[i];
        if left.moving() || frame <= start || frame >= start + left.frames {
            return Err("Choisis une image intérieure à un plan sans mouvement de caméra.".into());
        }
        let offset = frame - start;
        let mut right = left.clone();
        right.id = self.next;
        self.next += 1;
        right.frames -= offset;
        left.frames = offset;
        if right
            .source
            .as_ref()
            .and_then(renders::Source::frames)
            .is_some()
        {
            right.trim += offset;
        }
        left.card.split_at(&mut right.card, offset);
        left.cues.retain(|c| c.absolute(start) < frame);
        right.cues.retain_mut(|cue| {
            if cue.absolute(start) < frame {
                return false;
            }
            if !cue.locked {
                cue.at -= offset;
            }
            true
        });
        self.shots.insert(i + 1, right);
        Ok(())
    }
    fn check_removal(&self, i: usize) -> R<()> {
        if self.shots[i].cues.iter().any(|c| c.locked) {
            return Err("Déverrouille les sons de ce plan avant de le retirer.".into());
        }
        let duration = self.after_removal(i);
        if self.marks.iter().any(|m| m.at >= duration)
            || self
                .shots
                .iter()
                .flat_map(|s| &s.cues)
                .any(|c| c.locked && c.at >= duration)
        {
            return Err("Un repère ou un son verrouillé dépasserait la nouvelle fin.".into());
        }
        Ok(())
    }
    fn after_removal(&self, i: usize) -> u32 {
        if self.shots.len() == 1 && !self.cast.items.is_empty() {
            model::REHEARSAL_FRAMES
        } else {
            self.total() - self.shots[i].frames
        }
    }
    pub(super) fn timing_impact(&self, first: u32, new_end: u32) -> (usize, usize) {
        let total = self.total();
        let mut affected = 0;
        let mut outside = 0;
        for key in self
            .cast
            .items
            .iter()
            .filter(|item| item.actor())
            .flat_map(|item| &item.keys)
        {
            if key.at >= first && key.at < total {
                affected += 1;
                if key.at >= new_end {
                    outside += 1;
                }
            }
        }
        (affected, outside)
    }
    pub(super) fn show_impact(&self, ui: &mut Ui, first: u32, new_end: u32) {
        let (affected, outside) = self.timing_impact(first, new_end);
        if affected > 0 {
            ui.label(format!(
                "Clés d’acteurs à partir de {} · {affected}. Elles restent à leur image.",
                tc(first)
            ));
        }
        if outside > 0 {
            ui.colored_label(
                WARN,
                format!("Clés conservées au-delà de la nouvelle fin · {outside}"),
            );
        }
    }
}

impl Board {
    pub(in crate::stage) fn shot_dialog_open(&self) -> bool {
        self.confirm.is_some() || self.retiming.is_some()
    }
    pub(super) fn go_to_shot(&mut self, i: usize, play: bool, root: &Path) {
        self.cut = None;
        self.seek(self.doc.cut.start(i));
        if play {
            let [a, b] = self.doc.pos.bounds(self.doc.cut.total());
            if !(a..b).contains(&self.doc.pos.head) {
                self.doc.pos.repeat = false;
            }
            self.start_playback(root, false);
        }
    }
    pub(super) fn shot_action(&mut self, id: u64, action: Action, root: &Path) {
        let Ok(i) = self.doc.cut.shot_index(id) else {
            return;
        };
        match action {
            Action::Shift(right) => {
                self.reorder(i, if right { i + 1 } else { i.saturating_sub(1) })
            }
            Action::Poster(at) => self.edit(false, |cut, _| {
                cut.shots[i].card.frame = at;
                Ok(())
            }),
            Action::Go(play) => self.go_to_shot(i, play, root),
            Action::Remove => {
                self.pause();
                self.confirm = Some(id);
            }
            Action::Duplicate => {
                self.cut = None;
                self.edit(false, |cut, pos| {
                    let mut dupe = cut.shots[i].clone();
                    dupe.id = cut.next;
                    cut.next += 1;
                    dupe.cues.retain(|c| !c.locked);
                    cut.shots.insert(i + 1, dupe);
                    pos.head = cut.start(i + 1);
                    Ok(())
                });
            }
            Action::Split(frame) => {
                self.cut = None;
                self.edit(false, |cut, pos| {
                    cut.split_shot(id, frame)?;
                    pos.head = frame;
                    Ok(())
                });
            }
        }
    }
    pub(super) fn finish_removal(&mut self, apply: bool) {
        let Some(id) = self.confirm.take() else {
            return;
        };
        if !apply {
            return;
        }
        self.cut = None;
        self.edit(false, |cut, pos| {
            let i = cut.shot_index(id)?;
            cut.check_removal(i)?;
            pos.head = cut.start(i);
            cut.shots.remove(i);
            Ok(())
        });
    }
    pub(super) fn shot_dialog(&mut self, ctx: &egui::Context) {
        if self.retiming.is_some() {
            self.timing_dialog(ctx);
            return;
        }
        let Some(id) = self.confirm else {
            return;
        };
        let cut = &self.doc.cut;
        let Ok(i) = cut.shot_index(id) else {
            self.confirm = None;
            return;
        };
        let shot = &cut.shots[i];
        let mut apply = false;
        let mut cancel = false;
        let dialog = egui::Modal::new(egui::Id::unique("remove-story-shot")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 44.).clamp(170., 380.));
            ui.heading(format!("Retirer le plan P{id:02} ?"));
            ui.add(egui::Label::new(&shot.action).truncate())
                .on_hover_text(&shot.action);
            ui.monospace(format!("{}  ·  {} images", tc(cut.start(i)), shot.frames));
            ui.separator();
            ui.label(format!(
                "Sons retirés avec le plan · {}. Les fichiers sources restent sur le disque.",
                shot.cues.len()
            ));
            cut.show_impact(ui, cut.start(i), cut.after_removal(i));
            if cut.shots.len() == 1 && !cut.cast.items.is_empty() {
                ui.label(format!(
                    "Le plateau retrouve ses {} images de répétition.",
                    model::REHEARSAL_FRAMES
                ));
            }
            let valid = cut.check_removal(i);
            if let Err(reason) = &valid {
                ui.colored_label(WARN, reason);
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                cancel = ui.button("Annuler").clicked();
                apply = ui
                    .add_enabled(valid.is_ok(), Button::new("Retirer le plan"))
                    .clicked();
            });
        });
        if cancel || dialog.should_close() {
            self.finish_removal(false);
        } else if apply {
            self.finish_removal(true);
        }
    }
}
