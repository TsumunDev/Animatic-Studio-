use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Tab {
    Interface,
    Workshop,
    Keys,
    Connectors,
}

fn interface(ui: &mut egui::Ui, prefs: &mut Preferences) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Interface");
        ui.selectable_value(&mut prefs.workshop.english, false, "Français");
        ui.selectable_value(&mut prefs.workshop.english, true, "English");
    });
    ui.strong(if prefs.workshop.english {
        "Interface size"
    } else {
        "Taille de l’interface"
    });
    ui.horizontal_wrapped(|ui| {
        // Changing the scale while dragging moves the track under the pointer.
        // Keep the draft in widget state until release, including a release outside.
        let id = ui.scope_id().with("zoom-draft");
        let mut zoom = ui
            .ctx()
            .data(|d| d.get_temp::<u16>(id))
            .unwrap_or(prefs.zoom);
        ui.spacing_mut().slider_width = (ui.available_width() - 115.).clamp(125., 300.);
        let slider = ui.add(
            egui::Slider::new(&mut zoom, 80..=150)
                .step_by(1.)
                .drag_value_speed(0.2)
                .suffix(" %"),
        );
        if slider.is_pointer_button_down_on() || slider.dragged() {
            ui.ctx().data_mut(|d| d.insert_temp(id, zoom));
        } else {
            prefs.zoom = zoom;
            ui.ctx().data_mut(|d| d.remove::<u16>(id));
        }
        if ui.button("100 %").clicked() {
            prefs.zoom = 100;
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Espacement");
        ui.selectable_value(&mut prefs.roomy, false, "Compact");
        ui.selectable_value(&mut prefs.roomy, true, "Aéré");
    });
    ui.add(
        egui::Slider::new(&mut prefs.height, MIN_HEIGHT..=MAX_HEIGHT)
            .text("Hauteur minimale du bandeau"),
    );
    ui.separator();
    ui.horizontal(|ui| {
        ui.selectable_value(&mut prefs.light, false, "Sombre");
        ui.selectable_value(&mut prefs.light, true, "Clair");
    });
    colors(ui, prefs);
    ui.add_space(8.);
    if ui.button("Rétablir l’apparence").clicked() {
        *prefs = Preferences {
            bindings: prefs.bindings,
            workshop: prefs.workshop,
            ..Preferences::default()
        };
    }
}

fn connectors(ui: &mut egui::Ui, chrome: &Chrome, sharing: Option<bool>) -> bool {
    let mut toggle = false;
    ui.strong("Connexion locale · MCP");
    let client = chrome.status.as_ref().and_then(|s| s.client);
    ui.label(match client {
        Some(Client::Codex) => "Codex connecté à ce contexte",
        Some(Client::Other) => "Client MCP connecté à ce contexte",
        None => "Aucun client détecté sur ce contexte",
    });
    if let Some(active) = sharing {
        ui.label("Le partage donne accès à la scène et aux propositions. Tu gardes la validation des modifications.");
        toggle = ui
            .button(if active {
                "Arrêter le partage"
            } else {
                "Partager ce plateau avec Codex"
            })
            .clicked();
    } else {
        ui.weak("Ouvre un plateau pour le partager avec Codex.");
    }
    ui.separator();
    ui.strong("Outils détectés au démarrage");
    egui::Grid::new("tools")
        .striped(true)
        .spacing([28., 6.])
        .show(ui, |ui| {
            for (name, found) in [
                "Moteur Animatic Studio",
                "Blender",
                "Python",
                "Pont Blender",
            ]
            .into_iter()
            .zip(chrome.tools)
            {
                ui.label(name);
                if found {
                    ui.label("Détecté");
                } else {
                    ui.colored_label(crate::WARN, "Introuvable");
                }
                ui.end_row();
            }
        });
    toggle
}

pub(super) fn show(ctx: &egui::Context, chrome: &mut Chrome, sharing: Option<bool>) -> bool {
    let Some(mut tab) = chrome.tab else {
        return false;
    };
    let en = chrome.prefs.workshop.english;
    let mut toggle = false;
    let rect = ctx.content_rect();
    let result = egui::Modal::new(egui::Id::unique("gx-settings")).show(ctx, |ui| {
        ui.set_width((rect.width() - 45.).clamp(280., 475.));
        ui.horizontal(|ui| {
            ui.heading(if en { "Settings" } else { "Paramètres" });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(if en { "Close" } else { "Fermer" }).clicked() {
                    ui.close_kind(egui::UiKind::Modal);
                }
            });
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut tab, Tab::Interface, "Interface");
            ui.selectable_value(
                &mut tab,
                Tab::Workshop,
                if en { "Workspace" } else { "Atelier" },
            );
            ui.selectable_value(
                &mut tab,
                Tab::Keys,
                if en { "Shortcuts" } else { "Touches" },
            );
            ui.selectable_value(
                &mut tab,
                Tab::Connectors,
                if en { "Connectors" } else { "Connecteurs" },
            );
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt(tab as u8)
            .max_height((rect.height() - 140.).clamp(110., 440.))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                match tab {
                    Tab::Interface => interface(ui, &mut chrome.prefs),
                    Tab::Workshop => {
                        let w = &mut chrome.prefs.workshop;
                        let tr = |fr, en_text| if en { en_text } else { fr };
                        ui.strong(tr("Chronologie et gestes", "Timeline and gestures"));
                        ui.add(
                            egui::Slider::new(&mut w.track, 22..=52)
                                .text(tr("Hauteur des pistes", "Track height")),
                        );
                        ui.checkbox(
                            &mut w.still,
                            tr(
                                "Réduire les animations de l’interface",
                                "Reduce interface motion",
                            ),
                        );
                        ui.checkbox(
                            &mut w.precision,
                            tr("Confirmer après le dépôt", "Confirm after dropping"),
                        );
                        ui.checkbox(
                            &mut w.snap,
                            tr("Centrer sur le bloc", "Snap to block centre"),
                        );
                        ui.add(
                            egui::Slider::new(&mut w.yaw, -180..=180)
                                .suffix("°")
                                .text(tr("Orientation au dépôt", "Drop orientation")),
                        );
                        ui.separator();
                        ui.strong(tr("Vue libre", "Free view"));
                        ui.checkbox(
                            &mut w.details,
                            tr("Détails techniques", "Technical details"),
                        );
                        ui.checkbox(&mut w.facing, tr("Orientation", "Facing"));
                        ui.checkbox(&mut w.travel, tr("Déplacement", "Travel"));
                        ui.checkbox(&mut w.path, tr("Trajectoire", "Path"));
                        if ui
                            .button(tr("Réinitialiser l’atelier", "Reset workspace controls"))
                            .clicked()
                        {
                            *w = Workshop {
                                english: en,
                                ..Default::default()
                            };
                        }
                    }
                    Tab::Keys => chrome.prefs.bindings.show(ui),
                    Tab::Connectors => toggle = connectors(ui, chrome, sharing),
                }
            });
        if chrome.failed {
            ui.colored_label(crate::WARN, "Préférences non enregistrées.");
        }
    });
    chrome.tab = (!result.should_close() && !toggle).then_some(tab);
    toggle
}
