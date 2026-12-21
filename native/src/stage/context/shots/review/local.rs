//! Local A/B uses the same preview and publication as a shared proposal, without a lease or inbox.
use super::*;

impl Live {
    pub(in crate::stage) fn try_cut(&mut self) {
        self.board.pause();
        if !self.board.flush(&self.project) {
            return;
        }
        if !self.can_compare() || self.shot_compare_open() {
            self.board
                .error("Termine la modification en cours sur le plateau.".into());
            return;
        }
        let doc = &self.board.doc;
        let frame = doc.pos.head;
        let Some((index, _)) = doc.cut.locate(frame) else {
            self.board
                .error("Place la tête de lecture dans un plan.".into());
            return;
        };
        let shot = &doc.cut.shots[index];
        self.review.shots.comparison = Some(Comparison {
            offer: None,
            index,
            frame,
            revision: doc.revision,
            rig_revision: self.rig.revision(),
            edit: ShotEdit {
                shot_id: shot.id,
                camera: None,
                movement: None,
                tracking: None,
                roll: 0,
            },
            after: doc.cut.clone(),
        });
        self.review.shots.error = None;
    }

    pub(super) fn local_controls(&mut self, ui: &mut Ui, trial: &mut Comparison) {
        let cut = &self.board.doc.cut;
        let shot = &cut.shots[trial.index];
        let mut edit = trial.edit.clone();
        let next = cut.shots.get(trial.index + 1);
        ui.horizontal_wrapped(|ui| {
            if shot.end.is_none() && !shot.has_source() {
                let name = edit.camera.as_ref().map_or_else(
                    || "Cadrage actuel".to_owned(),
                    |c| format!("CAM {:02}", c.id),
                );
                egui::ComboBox::from_id_salt("trial-camera")
                    .selected_text(name)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut edit.camera, None, "Cadrage actuel");
                        for c in &self.rig.cameras {
                            if c.id != shot.camera.id || c.revision != shot.camera.revision {
                                ui.selectable_value(
                                    &mut edit.camera,
                                    Some(c.clone()),
                                    format!("CAM {:02} · {}", c.id, c.name),
                                );
                            }
                        }
                    });
            } else {
                ui.weak("Cadrage lié au mouvement ou au rendu.");
            }
            if !shot.has_source() && cut.cast.items.iter().any(|a| a.actor() && a.visible) {
                ui.menu_button("Essayer un suivi", |ui| {
                    for a in cut.cast.items.iter().filter(|a| a.actor() && a.visible) {
                        for (mode, label) in [
                            (story::Follow::Aim, "Viser"),
                            (story::Follow::Travel, "Accompagner"),
                        ] {
                            let t = story::Tracking {
                                actor: a.id,
                                mode,
                                height: 1.55,
                                lead: 0,
                            };
                            if ui
                                .selectable_label(
                                    edit.tracking == Some(t),
                                    format!("{label} {}", a.name),
                                )
                                .clicked()
                            {
                                edit.tracking = if shot.tracking == Some(t) {
                                    None
                                } else {
                                    Some(t)
                                };
                                ui.close();
                            }
                        }
                    }
                });
            }
            if let Some(right) = next {
                let min = 1 - shot.frames as i32;
                let max = right.frames as i32 - 1;
                ui.label("Coupe");
                if ui
                    .add_enabled(edit.roll > min, Button::new("Avancer de 1 i"))
                    .clicked()
                {
                    edit.roll -= 1;
                }
                ui.add(
                    egui::DragValue::new(&mut edit.roll)
                        .range(min..=max)
                        .speed(0.1)
                        .suffix(" i"),
                );
                if ui
                    .add_enabled(edit.roll < max, Button::new("Retarder de 1 i"))
                    .clicked()
                {
                    edit.roll += 1;
                }
            } else {
                ui.weak("Dernier plan");
            }
            if ui.button("Réinitialiser l’essai").clicked() {
                edit.roll = 0;
                edit.camera = None;
                edit.tracking = None;
            }
        });
        if trial.edit != edit {
            let proposed = if edit.camera.is_none() && edit.tracking.is_none() && edit.roll == 0 {
                Ok(cut.clone())
            } else {
                self.board.preview_shot_edit(&self.rig, &edit)
            };
            match proposed {
                Ok(after) => {
                    if edit.roll != trial.edit.roll {
                        trial.frame = cut.start(trial.index + 1).min(after.start(trial.index + 1));
                    }
                    trial.after = after;
                    trial.edit = edit;
                    self.review.shots.error = None;
                }
                Err(message) => self.review.shots.error = Some(message),
            }
        }
        if let Some(message) = &self.review.shots.error {
            ui.colored_label(crate::WARN, message);
        }
    }
}
