use super::*;

pub(super) fn controls(ui: &mut Ui, cut: &Cut, shot: &mut Shot, start: u32, local: u32) {
    let actors = &cut.cast.items;
    if ui
        .small_button("Viser un point fixe")
        .on_hover_text("Ancre la visée sur l’axe actuel, à huit blocs.")
        .clicked()
    {
        let view = shot.directed(&cut.cast, start, local);
        let forward = motion::basis(view)[2];
        shot.tracking = None;
        shot.composition = Some(model::Composition {
            world: Some(std::array::from_fn(|i| {
                view.eye[i] + 8. * f64::from(forward[i])
            })),
            ..Default::default()
        });
    }
    if let Some(point) = shot.composition.as_mut().and_then(|c| c.world.as_mut()) {
        ui.horizontal_wrapped(|ui| {
            for (p, label) in point.iter_mut().zip(["X ", "Y ", "Z "]) {
                ui.add(egui::DragValue::new(p).prefix(label).speed(0.05));
            }
        });
        if ui.small_button("Libérer la visée").clicked() {
            shot.composition = None;
        }
    } else {
        follow(ui, cut, shot);
    }
    if let Some(t) = shot.tracking {
        ui.collapsing("Composition et relais", |ui| {
            let mut c = shot.composition.unwrap_or_default();
            if t.mode == Follow::Aim {
                ui.horizontal_wrapped(|ui| {
                    for (n, title) in c.offset.iter_mut().zip(["X ", "Y ", "Z "]) {
                        ui.add(
                            egui::DragValue::new(n)
                                .prefix(title)
                                .range(-64.0..=64.)
                                .speed(0.02),
                        );
                    }
                })
                .response
                .on_hover_text("Décalage de la visée dans le monde, en blocs.");
            }
            egui::ComboBox::from_id_salt("second-target")
                .width(ui.available_width() - 2.)
                .selected_text(
                    actors
                        .iter()
                        .find(|a| Some(a.id) == c.second)
                        .map_or("Deuxième acteur…", |a| a.name.as_str()),
                )
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(c.second.is_none(), "Un seul acteur")
                        .clicked()
                    {
                        c.second = None;
                        c.transition = None;
                        c.weight = [1.; 2];
                    }
                    for actor in actors.iter().filter(|a| a.actor() && a.id != t.actor) {
                        ui.selectable_value(&mut c.second, Some(actor.id), actor.name.as_str());
                    }
                });
            for (i, id) in [Some(t.actor), c.second].into_iter().enumerate() {
                let Some(id) = id else { continue };
                ui.horizontal_wrapped(|ui| {
                    ui.weak(format!("ACT {id:02}"));
                    if c.second.is_some() {
                        ui.add(
                            egui::DragValue::new(&mut c.weight[i])
                                .speed(0.05)
                                .range(0.0..=100.)
                                .prefix("Poids "),
                        );
                    }
                    ui.add(
                        egui::DragValue::new(&mut c.radii[i])
                            .speed(0.01)
                            .range(0.0..=8.)
                            .prefix("Rayon "),
                    )
                    .on_hover_text(
                        "En blocs, pour le contrôle des bords du cadre. La focale reste fixe.",
                    );
                });
            }
            if c.second.is_some() {
                if actors.iter().any(|a| Some(a.id) == c.second && !a.visible) {
                    ui.colored_label(WARN, "Deuxième acteur masqué · suivi conservé");
                }
                let mut relay = c.transition.is_some();
                if ui
                    .add_enabled(
                        shot.frames >= 2,
                        egui::Checkbox::new(&mut relay, "Relais du premier au second"),
                    )
                    .changed()
                {
                    c.transition = relay.then_some([0, shot.frames - 1]);
                }
                if let Some([a, b]) = &mut c.transition {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::DragValue::new(a)
                                .prefix("De ")
                                .range(0..=b.saturating_sub(1)),
                        );
                        ui.add(
                            egui::DragValue::new(b)
                                .prefix("à ")
                                .range((*a + 1)..=shot.frames - 1),
                        );
                    });
                }
                ui.weak(format!("Second acteur · {:.0} %", 100. * c.fraction(local)));
            }
            if c.validate(shot).is_err() {
                ui.colored_label(
                    WARN,
                    "Poids invalides · conserve un poids positif pour chaque cible du relais.",
                );
            }
            if ui.small_button("Réinitialiser la composition").clicked() {
                c = Default::default();
            }
            shot.composition = (c != Default::default()).then_some(c);
        });
    }
    if let Some(p) = shot.anchor(&cut.cast, start, local) {
        let v = shot.directed(&cut.cast, start, local);
        let d = (0..3)
            .map(|i| (p[i] - v.eye[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        ui.weak(format!("Distance à la cible · {d:.2} blocs"))
            .on_hover_text("Distance géométrique. Aucun flou de profondeur ajouté.");
    }
}

fn follow(ui: &mut Ui, cut: &Cut, shot: &mut Shot) {
    let actors = &cut.cast.items;
    if shot.tracking.is_none() && !actors.iter().any(|a| a.actor()) {
        return;
    }
    let selected = shot
        .tracking
        .and_then(|t| actors.iter().find(|a| a.id == t.actor));
    egui::ComboBox::from_id_salt("follow-actor")
        .width(ui.available_width() - 2.)
        .selected_text(selected.map_or_else(
            || "Suivre un acteur…".to_string(),
            |a| format!("Suivi · {}", a.name),
        ))
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(shot.tracking.is_none(), "Sans suivi")
                .clicked()
            {
                shot.tracking = None;
                shot.composition = None;
            }
            for a in actors.iter().filter(|a| a.actor()) {
                let active = shot.tracking.is_some_and(|t| t.actor == a.id);
                if ui
                    .selectable_label(active, format!("ACT {:02} · {}", a.id, a.name))
                    .clicked()
                {
                    let t = shot.tracking.get_or_insert(Tracking {
                        actor: a.id,
                        mode: Follow::Aim,
                        height: 1.55,
                        lead: 0,
                    });
                    t.actor = a.id;
                    if shot.composition.is_some_and(|c| c.second == Some(a.id)) {
                        shot.composition = None;
                    }
                }
            }
        });
    let linked = shot.has_source();
    let Some(t) = &mut shot.tracking else { return };
    ui.horizontal_wrapped(|ui|{
        ui.selectable_value(&mut t.mode,Follow::Aim,"Viser")
            .on_hover_text("Oriente l’objectif vers l’acteur sans décaler la trajectoire.");
        ui.selectable_value(&mut t.mode,Follow::Travel,"Accompagner")
            .on_hover_text("Ajoute le déplacement de l’acteur depuis le début du plan, sans modifier la rotation.");
    });
    if t.mode == Follow::Aim {
        ui.horizontal_wrapped(|ui|{
            ui.add(egui::DragValue::new(&mut t.height).speed(0.01).range(0.0..=8.0).fixed_decimals(2).prefix("Hauteur "))
                .on_hover_text("Blocs au-dessus des pieds, avant mise à l’échelle. Le regard reste stable pendant les pas.");
            ui.add(egui::DragValue::new(&mut t.lead).speed(0.1).range(0..=24).prefix("Avance ").suffix(" i"))
                .on_hover_text("Anticipe la position de l’acteur jusqu’à la dernière image du plan.");
        });
    }
    if actors.iter().any(|a| a.id == t.actor && !a.visible) {
        ui.colored_label(WARN, "Acteur masqué · suivi conservé");
    }
    if linked {
        ui.weak("Le retour PNG masque le suivi dans le lecteur.");
    }
    if ui.small_button("Retirer le suivi").clicked() {
        shot.tracking = None;
        shot.composition = None;
    }
}
