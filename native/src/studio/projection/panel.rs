use super::*;
use crate::project::projection::NoteFrame;

impl Desk {
    pub(super) fn versions(&mut self, ui: &mut egui::Ui) {
        ui.strong("Versions de l’épisode");
        if self.task.is_some() {
            ui.spinner();
        }
        let mut target = None;
        if let Some(book) = &self.book {
            for entry in &book.entries {
                let active = self.version.as_ref().is_some_and(|v| v.id == entry.id);
                let caption = if book.approved.as_deref() == Some(&entry.id) {
                    format!("{} · Retenue", entry.title)
                } else {
                    entry.title.clone()
                };
                ui.push_id(&entry.id, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                self.task.is_none(),
                                egui::Button::selectable(active, caption),
                            )
                            .clicked()
                            && !active
                        {
                            target = Some((entry.id.clone(), false));
                        }
                        if !active
                            && self.version.is_some()
                            && ui
                                .add_enabled(self.task.is_none(), egui::Button::new("Comparer"))
                                .clicked()
                        {
                            target = Some((entry.id.clone(), true));
                        }
                    });
                });
            }
        }
        if self.alternate.is_some() && ui.button("Fermer la comparaison").clicked() {
            self.alternate = None;
            self.comparison = Monitor::default();
        }
        ui.separator();
        if self.pass.is_empty() {
            ui.weak("Aucun passage Orchestre complet.");
        } else {
            egui::ComboBox::from_id_salt("screening-passes")
                .selected_text(format!(
                    "Passage · {}",
                    &self.pass[self.selected_pass].id[..8]
                ))
                .show_ui(ui, |ui| {
                    for (i, pass) in self.pass.iter().enumerate() {
                        ui.selectable_value(
                            &mut self.selected_pass,
                            i,
                            format!("{} · {} scènes", &pass.id[..8], pass.scenes().len()),
                        );
                    }
                });
            ui.add(
                egui::TextEdit::singleline(&mut self.new_title)
                    .hint_text("Nom de la version")
                    .char_limit(90),
            );
            ui.add(
                egui::TextEdit::multiline(&mut self.intent)
                    .hint_text("Intention ou différence à comparer")
                    .desired_rows(2)
                    .char_limit(400),
            );
            if ui
                .add_enabled(
                    self.task.is_none(),
                    egui::Button::new("Préparer la projection"),
                )
                .clicked()
            {
                self.add();
            }
        }
        if let Some((id, compare)) = target {
            self.load(id, compare);
        }
    }

    pub(super) fn screen(monitor: &mut Monitor, ui: &mut egui::Ui, v: &Version, at: u32) {
        let Some((scene, local)) = v.locate(at) else {
            return;
        };
        let Some(shot) = scene.image.shot(local) else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            ui.strong(&v.title);
            ui.label(format!(
                "{} · {} · image {local} / {}",
                scene.frame.slate.scene,
                scene.image.language,
                scene.image.duration() - 1
            ));
        });
        if !v.intent.is_empty() {
            ui.weak(&v.intent);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(&shot.title);
            ui.weak(format!(
                "Plan {} · montage r{} · format {:.2}",
                shot.id, scene.image.revision, shot.aspect
            ));
        });
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), ui.available_height().max(85.)),
            egui::Sense::hover(),
        );
        ui.painter().rect_filled(rect, 0., egui::Color32::BLACK);
        if let Some(error) = monitor.error() {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Image indisponible",
                egui::TextStyle::Body.resolve(ui.style()),
                egui::Color32::WHITE,
            );
            ui.colored_label(WARN, error);
        } else if monitor.ready() {
            monitor.paint(ui, rect, scene, local);
        } else {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Chargement de la scène…",
                egui::TextStyle::Body.resolve(ui.style()),
                egui::Color32::WHITE,
            );
        }
    }

    pub(super) fn timeline(&mut self, ui: &mut egui::Ui, v: &Version) {
        egui::Panel::bottom("screening-controls").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(if self.playing {
                        "Pause"
                    } else {
                        "Lire l’épisode"
                    })
                    .clicked()
                {
                    self.toggle();
                }
                if ui
                    .add_enabled(self.head > 0, egui::Button::new("‹ image"))
                    .clicked()
                {
                    self.seek(self.head - 1);
                }
                if ui
                    .add_enabled(self.head + 1 < v.duration(), egui::Button::new("image ›"))
                    .clicked()
                {
                    self.seek(self.head + 1);
                }
                ui.label(format!(
                    "Image {} / {} · {} i/s",
                    self.head,
                    v.duration() - 1,
                    RATE
                ));
                ui.checkbox(&mut self.review_notes, "Revue des notes");
            });
            let mut value = self.head;
            if ui
                .add(
                    egui::Slider::new(&mut value, 0..=v.duration() - 1)
                        .show_value(false)
                        .trailing_fill(true),
                )
                .changed()
            {
                self.seek(value);
            }
            ui.horizontal_wrapped(|ui| {
                let mut seek = None;
                let mut offset = 0;
                for scene in &v.scenes {
                    if ui
                        .selectable_label(
                            (offset..offset + scene.image.duration()).contains(&self.head),
                            &scene.frame.slate.scene,
                        )
                        .clicked()
                    {
                        seek = Some(offset);
                    }
                    offset += scene.image.duration();
                }
                if let Some(frame) = seek {
                    self.seek(frame);
                }
            });
            let current = v.locate(self.head);
            let held = current.and_then(|(scene, frame)| {
                let shot = scene.image.shot(frame)?;
                self.book
                    .as_ref()?
                    .holds
                    .iter()
                    .find(|hold| hold.scene == scene.id && hold.shot == shot.id)
                    .map(|hold| (scene.id, shot.id, v.holds_for(hold)))
            });
            ui.horizontal_wrapped(|ui| {
                if let Some((scene, shot, status)) = &held {
                    match status {
                        Ok(()) => {
                            ui.strong("Cadrage gardé");
                        }
                        Err(e) => {
                            ui.colored_label(WARN, e);
                        }
                    }
                    ui.menu_button("Décision", |ui| {
                        if ui.button("Retirer la décision de cadrage").clicked() {
                            self.change(|book| {
                                book.holds.retain(|h| h.scene != *scene || h.shot != *shot);
                                Ok(())
                            });
                            ui.close();
                        }
                    });
                }
                if ui
                    .add_enabled(
                        self.monitor.ready() && !self.playing && held.is_none(),
                        egui::Button::new("Garder ce cadrage"),
                    )
                    .clicked()
                {
                    let head = self.head;
                    self.change(|b| b.keep(v, head));
                }
                let already = self.book.as_ref().and_then(|b| b.approved.as_deref()) == Some(&v.id);
                let conflicts = self
                    .book
                    .as_ref()
                    .is_some_and(|b| b.holds.iter().any(|h| v.holds_for(h).is_err()));
                if already {
                    ui.strong("Version retenue");
                } else if ui
                    .add_enabled(
                        self.monitor.ready() && !self.playing && !conflicts,
                        egui::Button::new("Garder cette version de l’épisode"),
                    )
                    .on_disabled_hover_text(if conflicts {
                        "Un cadrage gardé demande une nouvelle revue."
                    } else {
                        "Attends l’image et mets la projection en pause."
                    })
                    .clicked()
                {
                    self.change(|b| b.approve(v));
                }
            });
        });
        egui::Panel::right("screening-notes")
            .resizable(true)
            .default_size(272.)
            .show(ui, |ui| {
                ui.strong("Notes de projection");
                if self.note_focus == Some(self.head) {
                    ui.label(format!("Pause au repère · image {}", self.head));
                }
                let event = v.locate(self.head).and_then(|(scene, local)| {
                    let events = scene.image.events();
                    let (name, _) = events.iter().find(|(_, at)| *at == local)?;
                    (events
                        .iter()
                        .filter(|(candidate, _)| candidate == name)
                        .count()
                        == 1)
                        .then(|| name.clone())
                });
                if let Some(event) = &event {
                    ui.checkbox(
                        &mut self.note_event,
                        format!("Ancrer au repère « {event} »"),
                    );
                } else {
                    self.note_event = false;
                }
                ui.add(
                    egui::TextEdit::multiline(&mut self.note_text)
                        .hint_text("Note à l’image courante")
                        .desired_rows(2)
                        .char_limit(400),
                );
                if ui
                    .add_enabled(
                        !self.playing && !self.note_text.trim().is_empty(),
                        egui::Button::new("Ajouter la note"),
                    )
                    .clicked()
                {
                    let at = self.head;
                    let text = self.note_text.clone();
                    let anchor = event.filter(|_| self.note_event);
                    self.change(|book| book.note(v, at, anchor, &text));
                    if self.message.is_none() {
                        self.note_text.clear();
                    }
                }
                ui.separator();
                let notes = self
                    .book
                    .as_ref()
                    .map(|b| b.notes.clone())
                    .unwrap_or_default();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for note in notes {
                        let resolved = v.resolve(&note);
                        ui.push_id(note.id, |ui| {
                            ui.label(&note.text);
                            ui.horizontal_wrapped(|ui| {
                                match resolved {
                                    NoteFrame::Current(at) | NoteFrame::Moved(at) => {
                                        let label = if matches!(resolved, NoteFrame::Moved(_)) {
                                            format!("Repère déplacé · image {at}")
                                        } else {
                                            format!("Image {at}")
                                        };
                                        if ui.small_button(label).clicked() {
                                            self.seek(at);
                                        }
                                    }
                                    NoteFrame::Stale => {
                                        ui.colored_label(WARN, "Ancre à revoir");
                                    }
                                }
                                if ui
                                    .small_button(if note.resolved {
                                        "Rouvrir"
                                    } else {
                                        "Résoudre"
                                    })
                                    .clicked()
                                {
                                    self.change(|book| {
                                        let current = book
                                            .notes
                                            .iter_mut()
                                            .find(|n| n.id == note.id)
                                            .ok_or("Note absente.")?;
                                        current.resolved = !current.resolved;
                                        Ok(())
                                    });
                                }
                            });
                            ui.separator();
                        });
                    }
                });
            });
    }
}
