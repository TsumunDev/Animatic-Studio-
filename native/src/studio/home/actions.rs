//! Profile actions and explicit production identification. A card never owns the world, assets or project directory.
use super::{Action, CardAction, Entry, Home, egui};

pub(super) struct Pending {
    entry: Entry,
    name: Option<String>,
    focus: bool,
}

impl Home {
    pub(super) fn handle(
        &mut self,
        ctx: &egui::Context,
        entry: &Entry,
        choice: CardAction,
    ) -> Option<Action> {
        match choice {
            CardAction::Archive => self.change(entry, |book| {
                let mut next = entry.clone();
                next.archived = !next.archived;
                book.upsert(next)
            }),
            CardAction::Recovery => {
                self.duplicate = Some(super::duplicate::Dialog::recovery(entry))
            }
            CardAction::Duplicate => self.duplicate = Some(super::duplicate::Dialog::new(entry)),
            CardAction::Details => self.details = Some(super::details::Details::new(entry)),
            CardAction::Identify => {
                if entry.available() {
                    let mut current = entry.clone();
                    match crate::project::identity::load(&entry.root) {
                        Ok(id) => current.project_id = id,
                        Err(err) => {
                            self.notice = Some(err);
                            return None;
                        }
                    }
                    self.identity = Some((current, None));
                } else {
                    self.notice = Some("Localise d’abord le dossier du projet.".into());
                }
            }
            CardAction::Open => return self.open(entry),
            CardAction::Pin => self.change(entry, |book| {
                let mut next = entry.clone();
                next.pinned = !entry.pinned;
                book.upsert(next);
            }),
            CardAction::Rename | CardAction::Forget => {
                self.pending = Some(Pending {
                    entry: entry.clone(),
                    focus: true,
                    name: matches!(choice, CardAction::Rename).then(|| entry.title.clone()),
                });
            }
            CardAction::Copy => ctx.copy_text(entry.root.display().to_string()),
            CardAction::None => (),
        }
        None
    }

    pub(super) fn identity_dialog(&mut self, ctx: &egui::Context) -> Option<Action> {
        let (entry, source) = self.identity.take()?;
        let mut assign = false;
        let mut relocate = false;
        let mut close = false;
        let dialog = egui::Modal::new(egui::Id::unique("production-id")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width()-42.).clamp(160.,410.));
            ui.heading(if source.is_some() {
                "Projet déplacé ou copié ?"
            } else {
                "Identité du projet"
            });
            ui.strong(&entry.title);
            ui.weak(entry.root.display().to_string());
            if let Some(id) = &entry.project_id {
                ui.monospace(id);
                if ui.small_button("Copier l’identifiant").clicked() {
                    ctx.copy_text(id.clone());
                }
            }
            ui.separator();
            if let Some(old) = &source {
                ui.label(format!("Même identité que « {} »", old.title));
                ui.weak(old.root.display().to_string());
                if matches!(old.root.try_exists(), Ok(false)) {
                    relocate = ui.button("Projet déplacé · conserver la carte").clicked();
                } else {
                    ui.colored_label(
                        super::WARN,
                        "Ancien dossier présent ou inaccessible. Relocalisation bloquée.",
                    );
                }
                ui.label("Une nouvelle identité sera attribuée à cette copie. Ses références externes resteront liées.");
                assign = ui.button("Nouvelle identité pour cette copie").clicked();
            } else if entry.project_id.is_none() {
                ui.label("Créer identity-v1.json dans ce dossier pour reconnaître ce projet après un déplacement.");
                ui.weak("Aucun fichier existant ne change.");
                assign = ui.button("Créer l’identité du projet").clicked();
            }
            let label = if source.is_none() && entry.project_id.is_some() {
                "Fermer"
            } else {
                "Annuler"
            };
            close = ui.button(label).clicked();
        });
        if close || dialog.should_close() {
            return None;
        }
        if relocate && let Some(old) = source {
            self.relocate = Some((old, entry.root.clone()));
            return Some(Action::Open(entry.root));
        }
        if !assign {
            self.identity = Some((entry, source));
            return None;
        }
        let Some(profile) = &self.profile else {
            self.notice = Some("Profil absent.".into());
            return None;
        };
        let mut assigned = Err("Carte modifiée. Vérifie la bibliothèque et réessaie.".to_owned());
        let result = super::Catalog::edit(profile, |book| {
            let at_path = book.entries.iter().find(|e| e.root == entry.root);
            if let Some(old) = &source {
                if !book.entries.contains(old) || at_path.is_some() || !old.matches_move(&entry) {
                    return;
                }
            } else if at_path != self.book.entries.iter().find(|e| e.root == entry.root)
                || at_path.is_some_and(|e| e != &entry)
                || entry.project_id.is_some()
            {
                return;
            }
            assigned = crate::project::identity::assign(
                &entry.root,
                &entry.world_id,
                entry.project_id.as_deref(),
            );
            if let Ok(id) = &assigned {
                let mut next = entry.clone();
                next.project_id = Some(id.clone());
                book.upsert(next);
            }
        });
        self.next_check = None;
        match result {
            Ok(book) => {
                self.book = book;
                match assigned {
                    Ok(_) => {
                        self.notice = Some("Identité enregistrée.".into());
                        if source.is_some() {
                            return Some(Action::Open(entry.root));
                        }
                    }
                    Err(e) => self.notice = Some(e),
                }
            }
            Err(e) => self.notice = Some(format!("Vérifie l’identité puis rouvre le projet · {e}")),
        }
        None
    }

    fn change(&mut self, entry: &Entry, apply: impl Fn(&mut super::Catalog)) {
        let expected = self
            .book
            .entries
            .iter()
            .find(|e| e.root == entry.root)
            .cloned();
        let hidden = self.book.hidden_demos.contains(&entry.root);
        let mut stale = false;
        let result = self
            .profile
            .as_deref()
            .ok_or_else(|| std::io::Error::other("Profil absent."))
            .and_then(|profile| {
                super::Catalog::edit(profile, |book| {
                    let current = book.entries.iter().find(|e| e.root == entry.root);
                    stale = current != expected.as_ref()
                        || current.is_some_and(|e| e != entry)
                        || hidden != book.hidden_demos.contains(&entry.root);
                    if !stale {
                        apply(book);
                    }
                })
            });
        match result {
            Ok(book) => {
                self.book = book;
                self.notice = stale
                    .then(|| "La bibliothèque a changé. Vérifie la carte puis réessaie.".into());
                self.next_check = None;
            }
            Err(error) => self.notice = Some(format!("Modification non enregistrée · {error}")),
        }
    }

    pub(super) fn dialog(&mut self, ctx: &egui::Context) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        let mut confirm = false;
        let mut cancel = false;
        let response = egui::Modal::new(egui::Id::unique("manage-project")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width()-42.).clamp(160.,390.));
            ui.heading(if pending.name.is_some() { "Renommer dans la bibliothèque" } else { "Retirer de la bibliothèque ?" });
            ui.strong(&pending.entry.title);
            ui.weak(pending.entry.root.display().to_string());
            ui.separator();
            let valid = if let Some(name) = &mut pending.name {
                ui.label("Seul le nom affiché sur ce profil change.");
                let field = ui.add(egui::TextEdit::singleline(name).char_limit(90).desired_width(f32::INFINITY));
                if pending.focus {
                    field.request_focus();
                    pending.focus = false;
                }
                let valid = valid_name(name);
                if !valid {
                    ui.colored_label(super::WARN, "Choisis un nom de 1 à 90 caractères.");
                }
                confirm = valid && field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                valid
            } else {
                ui.label("Le projet, le monde Minecraft et les fichiers Blender restent sur le disque. Tu pourras rouvrir le dossier.");
                true
            };
            ui.horizontal(|ui| {
                cancel = ui.button("Annuler").clicked();
                let action = if pending.name.is_some() {
                    ui.add_enabled(valid, egui::Button::new("Renommer"))
                } else {
                    crate::studio::theme::destructive(ui, egui::Button::new("Retirer"))
                };
                confirm |= action.clicked();
            });
        });
        if cancel || response.should_close() {
            return;
        }
        if !confirm {
            self.pending = Some(pending);
            return;
        }
        let entry = pending.entry;
        let demo = self.demos.iter().any(|e| e.root == entry.root);
        self.change(&entry, |book| {
            if let Some(name) = &pending.name {
                let mut next = entry.clone();
                next.title = name.trim().into();
                book.upsert(next);
            } else {
                book.forget(&entry, demo);
            }
        });
    }
}

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 90 && !name.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::home::{Catalog, catalog};
    #[test]
    fn managed_card_uses_profile_only_and_detects_a_second_window() {
        let path = std::env::temp_dir().join(format!(
            "gx-card-{}-{}",
            std::process::id(),
            catalog::clock()
        ));
        std::fs::create_dir(&path).unwrap();
        let root = crate::project::canonical(&path).unwrap();
        let demo = Entry {
            root: root.join("missing"),
            world_id: "0".repeat(64),
            project_id: None,
            title: "Vallée".into(),
            subtitle: String::new(),
            image: None,
            opened: 0,
            pinned: false,
            archived: false,
        };
        let mut home = Home {
            profile: Some(root.clone()),
            demos: vec![demo.clone()],
            loaded: true,
            ..Default::default()
        };
        let ctx = egui::Context::default();
        home.handle(&ctx, &demo, CardAction::Pin);
        let pinned = home.entries().pop().unwrap();
        assert!(pinned.pinned);
        let mut renamed = pinned.clone();
        renamed.title = "Décor".into();
        Catalog::edit(&root, |book| book.upsert(renamed.clone())).unwrap();
        home.change(&pinned, |book| book.forget(&pinned, true));
        assert!(home.notice.is_some());
        assert_eq!(home.entries(), [renamed.clone()]);
        home.change(&renamed, |book| book.forget(&renamed, true));
        home.book = Catalog::read(&root).unwrap();
        assert!(home.entries().is_empty());
        assert!(!demo.root.exists());
        home.edit(|book| book.upsert(demo.clone()));
        assert_eq!(home.entries(), [demo]);
        assert!(!valid_name("  ") && !valid_name("A\nB") && !valid_name(&"X".repeat(91)));
        assert!(valid_name("Vallée · étude 1"));
        for name in ["projects-v2.json", "projects-v1.lock"] {
            std::fs::remove_file(root.join(name)).unwrap();
        }
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn keyboard_scale_modal_and_focus() {
        for scale in [1., 1.25, 1.5, 2.] {
            for dark in [true, false] {
                let ctx = egui::Context::default();
                ctx.set_visuals(if dark {
                    egui::Visuals::dark()
                } else {
                    egui::Visuals::light()
                });
                let entry = Entry {
                    root: std::env::temp_dir().join("gx-offline-stage"),
                    title: "É".repeat(90),
                    subtitle: "Long".repeat(46),
                    world_id: "0".repeat(64),
                    project_id: None,
                    image: None,
                    pinned: false,
                    archived: false,
                    opened: 1,
                };
                let mut home = Home {
                    loaded: true,
                    demos: vec![entry.clone()],
                    ..Default::default()
                };
                let draw = |home: &mut Home, key: Option<egui::Key>| {
                    let mut raw = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1024., 720.) / scale,
                        )),
                        ..Default::default()
                    };
                    raw.viewports
                        .get_mut(&egui::ViewportId::ROOT)
                        .unwrap()
                        .native_pixels_per_point = Some(scale);
                    if let Some(key) = key {
                        raw.events.push(egui::Event::Key {
                            key,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: Default::default(),
                        });
                    }
                    ctx.run_ui(raw, |ui| {
                        assert!(home.show(ui).is_none());
                    })
                    .drop_without_applying_deltas();
                };
                draw(&mut home, None);
                draw(&mut home, Some(egui::Key::ArrowDown));
                assert_eq!(home.cursor.as_ref(), Some(&entry.root));
                draw(&mut home, Some(egui::Key::F2));
                assert!(home.pending.is_some());
                draw(&mut home, None);
                assert!(ctx.egui_wants_keyboard_input());
                draw(&mut home, Some(egui::Key::Escape));
                assert!(home.pending.is_none());
                assert_eq!(home.entries()[0].title, entry.title);
            }
        }
    }
    #[test]
    fn right_click_on_thumbnail_or_feature_opens_management_menu() {
        for feature in [false, true] {
            let ctx = egui::Context::default();
            let entry = Entry {
                root: std::env::temp_dir(),
                world_id: "f".repeat(64),
                project_id: None,
                title: "Test".into(),
                subtitle: String::new(),
                opened: 0,
                image: None,
                pinned: false,
                archived: false,
            };
            let mut home = Home::default();
            let mut draw = |events| {
                let mut picked = CardAction::None;
                let output = ctx.run_ui(
                    egui::RawInput {
                        events,
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1024., 720.),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        picked = if feature {
                            home.feature(ui, &entry)
                        } else {
                            home.card(ui, &entry, 280., false)
                        };
                    },
                );
                let pos = output.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == "Retirer de la liste…" => {
                        Some(t.visual_bounding_rect().center())
                    }
                    _ => None,
                });
                output.drop_without_applying_deltas();
                (picked, pos)
            };
            let click = |pos, button, pressed| {
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button,
                        pressed,
                        modifiers: Default::default(),
                    },
                ]
            };
            draw(vec![]);
            for pressed in [true, false] {
                assert!(matches!(
                    draw(click(
                        egui::pos2(84., if feature { 36. } else { 55. }),
                        egui::PointerButton::Secondary,
                        pressed
                    ))
                    .0,
                    CardAction::None
                ));
            }
            draw(vec![]);
            let pos = draw(vec![]).1.expect("management menu");
            draw(click(pos, egui::PointerButton::Primary, true));
            assert!(matches!(
                draw(click(pos, egui::PointerButton::Primary, false)).0,
                CardAction::Forget
            ));
        }
    }
}
