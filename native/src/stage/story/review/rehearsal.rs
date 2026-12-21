//! The director can revisit a marked frame without invoking an export or a connector.
use super::*;

impl Live {
    pub(super) fn rehearsal_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Répétition générale", |ui| {
            let head = self.board.doc.pos.head;
            let cut = &self.board.doc.cut;
            let Some((i, local)) = cut.locate(head) else {
                ui.weak("Ajoute un plan pour commencer.");
                return;
            };
            let shot = &cut.shots[i];
            ui.strong(format!(
                "P{:02} · i{} / {} · CAM {:02}",
                shot.id, local, shot.frames, shot.camera.id
            ));
            ui.monospace(format!(
                "Scène {head}  /  Blender {}  /  r{}",
                head + 1,
                self.board.doc.revision
            ));
            let focus = self
                .editor
                .selected
                .and_then(|id| cut.cast.items.iter().find(|a| a.id == id));
            let id = focus.map(|a| a.id);
            if let Some(item) = focus {
                ui.label(format!("Sélection · {}", item.name));
            }
            let save = ui
                .button("Mémoriser cette reprise")
                .on_hover_text(
                    "Enregistrer le montage, la tête et la sélection pour la réouverture.",
                )
                .clicked();
            let mut seek = None;
            ui.separator();
            egui::ScrollArea::vertical()
                .max_height(285.)
                .show(ui, |ui| {
                    for mark in &cut.marks {
                        if ui.button(format!("i{} · {}", mark.at, mark.name)).clicked() {
                            seek = Some(mark.at);
                        }
                    }
                    for (j, s) in cut.shots.iter().enumerate() {
                        let start = cut.start(j);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .small_button(format!("P{:02} · {}", s.id, s.action))
                                .clicked()
                            {
                                seek = Some(start);
                            }
                            if j > 0 && ui.small_button("Avant coupe").clicked() {
                                seek = Some(start - 1);
                            }
                            if ui.small_button("Fin").clicked() {
                                seek = Some(start + s.frames - 1);
                            }
                        });
                        for cue in &s.cues {
                            let time = cue.absolute(start);
                            if ui
                                .small_button(format!(
                                    "{} i{time} · {}",
                                    if cue.locked { "Fixe" } else { "Plan" },
                                    cue.label
                                ))
                                .clicked()
                            {
                                seek = Some(time);
                            }
                        }
                    }
                });
            if save {
                self.board.pause();
                self.board.doc.pos.focus = id;
                self.board.touch();
                if self.board.flush(&self.project) {
                    self.board.notice = format!("Reprise enregistrée · i{head}");
                    ui.close();
                }
            } else if let Some(t) = seek {
                self.board.seek(t);
                ui.close();
            }
        });
    }
}
