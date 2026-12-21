//! Path controls edit a shot copy, never the source camera registry.
use super::*;
use crate::stage::story::model::{Interpolation, MAX_KEYS};

fn select_camera(ui: &mut Ui, rig: &Rig, shot: &mut Shot, local: u32) {
    let current = shot.path.iter().find(|k| k.at == local);
    let room = current.is_some() || shot.path.len() < MAX_KEYS;
    let interior = local > 0 && local < shot.frames.saturating_sub(1);
    let hint = if !room {
        "Limite de 16 étapes atteinte."
    } else {
        "Place la tête entre le départ et l’arrivée."
    };
    let label = if current.is_some() {
        "Remplacer la clé"
    } else {
        "+ Clé caméra"
    };
    let mut pick = None;
    ui.add_enabled_ui(room && interior, |ui| {
        ui.menu_button(format!("{label} · {local} i"), |ui| {
            ui.set_max_width(254.);
            egui::ScrollArea::vertical()
                .max_height(240.)
                .show(ui, |ui| {
                    if rig.cameras.is_empty() {
                        ui.label("Aucune caméra enregistrée.");
                    }
                    for c in &rig.cameras {
                        let ok = c.view.ortho == shot.camera.view.ortho
                            && (c.view.aspect - shot.camera.view.aspect).abs() <= 0.0001;
                        if ui
                            .add_enabled(
                                ok,
                                Button::selectable(
                                    current.is_some_and(|k| k.camera == *c),
                                    format!("{:02} · {}", c.id, c.name),
                                )
                                .truncate(),
                            )
                            .on_disabled_hover_text("Même projection et même format requis.")
                            .clicked()
                        {
                            pick = Some(c.clone());
                            ui.close();
                        }
                    }
                });
        });
    })
    .response
    .on_disabled_hover_text(hint);
    if let Some(camera) = pick
        && let Err(reason) = shot.set_camera_key(local, camera)
    {
        ui.colored_label(WARN, reason);
    }
}

pub(super) fn path_controls(ui: &mut Ui, rig: &Rig, shot: &mut Shot, local: u32) -> Option<u32> {
    shot.end.as_ref()?;
    let mut jump = None;
    if shot.has_source() {
        ui.weak("Un retour PNG actif masque le mouvement dans le lecteur.");
    }
    ui.horizontal_wrapped(|ui| {
        ui.strong("Trajectoire");
        ui.weak(format!("{} / {} i", local, shot.frames - 1));
    });
    egui::ComboBox::from_id_salt("interpolation")
        .width(ui.available_width() - 2.)
        .selected_text(shot.interpolation.label())
        .show_ui(ui, |ui| {
            for mode in Interpolation::ALL {
                ui.selectable_value(&mut shot.interpolation, mode, mode.label());
            }
        })
        .response
        .on_hover_text("Règle la progression entre chaque paire de clés.");
    ui.horizontal_wrapped(|ui| {
        if ui
            .small_button("Départ")
            .on_hover_text("Voir le départ dans l’animatique")
            .clicked()
        {
            jump = Some(0);
        }
        if ui
            .small_button("Arrivée")
            .on_hover_text("Voir l’arrivée dans l’animatique")
            .clicked()
        {
            jump = Some(shot.frames - 1);
        }
        select_camera(ui, rig, shot, local);
    });
    let mut remove = None;
    for i in 0..shot.path.len() {
        let low = if i == 0 { 1 } else { shot.path[i - 1].at + 1 };
        let high = shot.path.get(i + 1).map_or(shot.frames - 1, |k| k.at) - 1;
        let key = &mut shot.path[i];
        ui.push_id(i, |ui| {
            let live = rig.cameras.iter().find(|c| c.id == key.camera.id);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_label(local == key.at, format!("CAM {:02}", key.camera.id))
                    .on_hover_text(format!("Voir « {} » dans l’animatique", key.camera.name))
                    .clicked()
                {
                    jump = Some(key.at);
                }
                ui.add(
                    egui::DragValue::new(&mut key.at)
                        .range(low..=high)
                        .suffix(" i"),
                )
                .on_hover_text("Image dans le plan, à partir de zéro");
                if ui
                    .small_button("×")
                    .on_hover_text("Retirer cette clé")
                    .clicked()
                {
                    remove = Some(i);
                }
            });
            match live {
                None => {
                    ui.colored_label(WARN, "Caméra retirée · clé conservée");
                }
                Some(c)
                    if (c.revision != key.camera.revision || c.view != key.camera.view)
                        && ui
                            .small_button("Actualiser la clé")
                            .on_hover_text("Reprendre le cadrage enregistré")
                            .clicked() =>
                {
                    key.camera = c.clone();
                }
                _ => {}
            }
        });
    }
    if let Some(i) = remove {
        shot.path.remove(i);
    }
    if ui
        .small_button("Retirer le mouvement")
        .on_hover_text("Conserver uniquement le cadrage de départ. Ctrl+Z pour annuler.")
        .clicked()
    {
        shot.clear_motion();
    }
    jump
}
