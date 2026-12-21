use super::*;
use crate::{WARN, display_name, studio::theme};
use egui::{Button, RichText, Ui};
use rfd::FileDialog;

fn row(ui: &mut Ui, name: &str, text: &mut String) {
    ui.label(name);
    ui.add(
        egui::TextEdit::singleline(text)
            .desired_width(ui.available_width().min(190.))
            .char_limit(80),
    );
    ui.end_row();
}
impl Desk {
    pub(super) fn controls(&mut self, app: &mut Studio, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.busy(), Button::new("Ouvrir…"))
                .on_hover_text("Dossier d’un projet local de confiance")
                .clicked()
                && let Some(path) = FileDialog::new()
                    .set_title("Dossier du projet Animatic Studio")
                    .pick_folder()
            {
                self.load(app, path, false)
            }
            if ui
                .add_enabled(!self.busy() && app.world.is_some(), Button::new("Créer…"))
                .on_hover_text("Enregistrer ce monde, son client et ses packs dans un dossier vide")
                .clicked()
                && let Some(path) = FileDialog::new()
                    .set_title("Choisir un dossier vide hors du monde")
                    .pick_folder()
            {
                self.load(app, path, true)
            }
            if let Some(p) = &self.project {
                ui.add(
                    egui::Label::new(RichText::new(display_name(&p.root)).color(theme::accent(ui)))
                        .truncate(),
                )
                .on_hover_text(p.root.display().to_string());
            }
        });
        if self.worker.is_some() {
            ui.spinner();
        }
        if let Some(job) = &self.job {
            ui.label(job.progress.label());
            if ui.button("Annuler la prise").clicked()
                && let Err(e) = job.progress.cancel()
            {
                self.error(e)
            }
        }
        if !self.message.is_empty() {
            ui.colored_label(
                if self.failed { WARN } else { theme::accent(ui) },
                &self.message,
            );
        }
        if self.project.is_none() {
            ui.separator();
            ui.strong("Nouveau repérage");
            ui.label("1   Ouvre un monde Java fermé.");
            ui.label("2   Dans l’inspecteur, choisis le client et les packs.");
            ui.label("3   Crée un projet dans un dossier vide.");
            ui.small(
                "Le monde reste en lecture seule. Les prises sont enregistrées dans le projet.",
            );
            return;
        }
        self.geography_panel(app, ui);
        let ctx = ui.ctx().clone();
        let ready = !self.busy() && !app.world_loading;
        let conflict = self.state.revision != self.revision;
        if conflict {
            ui.colored_label(
                WARN,
                "Brouillon modifié ailleurs. Ta sélection reste locale.",
            );
        }
        if let Some(f) = self.state.draft.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.monospace(format!("Brouillon   r{:03}", self.state.revision)).on_hover_text("Les modifications valides sont synchronisées au relâchement du bouton ou à la sortie du champ.");
                let resume = ui.add_enabled(ready, Button::new("Reprendre")).clicked();
                if resume
                    && let Err(e) = self.apply(app, &ctx, &f).and_then(|_| {
                        self.revision = self.state.revision;
                        self.render(app, false)
                    })
                {
                    self.error(e)
                }
                if !conflict {
                    return;
                }
                let keep = ui.add_enabled(ready, Button::new("Garder ici"));
                if keep
                    .on_hover_text("Le prochain plan remplacera le brouillon.")
                    .clicked()
                {
                    self.revision = self.state.revision;
                }
            });
        }
        if let Some(q) = self.state.proposal.clone() {
            if q.revision == self.state.revision {
                let b = q.frame.bounds();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_label(
                            false,
                            RichText::new(format!("Proposition  {} / {}", b[0], b[1])).color(WARN),
                        )
                        .on_hover_text("Voir les deux cadres sur la carte")
                        .clicked()
                        && let Some(a) = app.selected
                    {
                        app.viewport.fit_bounds([
                            a[0].min(b[0]),
                            a[1].min(b[1]),
                            a[2].max(b[2]),
                            a[3].max(b[3]),
                        ]);
                    }
                    if ui
                        .add_enabled(ready && !conflict, Button::new("Adopter"))
                        .clicked()
                    {
                        self.iso = q.iso;
                        if let Err(e) = self.apply(app, &ctx, &q.frame) {
                            self.error(e)
                        }
                    }
                });
            } else {
                ui.small("Proposition périmée");
            }
        }
        ui.separator();
        let title = if self.slate.location.is_empty() {
            "Nommer la scène".to_string()
        } else {
            format!("{}  /  {}", self.slate.location, self.slate.shot)
        };
        egui::CollapsingHeader::new(title)
            .id_salt("scene_names")
            .default_open(self.slate.location.is_empty())
            .show(ui, |ui| {
                egui::Grid::new("slate")
                    .num_columns(2)
                    .spacing([8., 3.])
                    .show(ui, |ui| {
                        row(ui, "Série", &mut self.slate.series);
                        row(ui, "Épisode", &mut self.slate.episode);
                        row(ui, "Scène", &mut self.slate.scene);
                        row(ui, "Plan", &mut self.slate.shot);
                        row(ui, "Lieu", &mut self.slate.location);
                    });
            });
        theme::strip(ui, "CADRE   /   CHUNKS");
        if let Some(mut b) = app.selected {
            ui.horizontal(|ui| {
                ui.monospace(format!("{} × {} chunks", b[2] - b[0] + 1, b[3] - b[1] + 1));
                if ui.button("Cadrer").clicked() {
                    app.viewport.fit_selection(b);
                }
            });
            ui.collapsing("Coordonnées et origine", |ui| {
                let old = b;
                egui::Grid::new("frame").num_columns(3).show(ui, |ui| {
                    for (i, key) in [(0, "X"), (1, "Z")] {
                        ui.monospace(key);
                        for j in [i, i + 2] {
                            let range = if j < 2 {
                                crate::MIN_CHUNK..=b[i + 2]
                            } else {
                                b[i]..=crate::MAX_CHUNK
                            };
                            ui.add_sized(
                                [98., 19.],
                                egui::DragValue::new(&mut b[j])
                                    .range(range)
                                    .prefix(if j < 2 { "min  " } else { "max  " }),
                            );
                        }
                        ui.end_row();
                    }
                });
                if b != old {
                    app.set_selection(Some(b), None)
                }
                let mut o = app.filters.origin.unwrap_or([b[0] * 16, 0, b[1] * 16]);
                ui.horizontal(|ui| {
                    ui.label("Origine");
                    for (i, key) in ["X ", "Y ", "Z "].iter().enumerate() {
                        let range = if i == 1 {
                            -2048..=2047
                        } else {
                            -30_000_000..=29_999_999
                        };
                        if ui
                            .add(egui::DragValue::new(&mut o[i]).range(range).prefix(*key))
                            .changed()
                        {
                            app.cancel_center();
                            app.filters.origin = Some(o)
                        }
                    }
                });
            });
            ui.collapsing("Étendre vers un cadre voisin", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Recouvrement");
                    ui.add(
                        egui::DragValue::new(&mut self.overlap)
                            .range(0..=19)
                            .suffix(" ch."),
                    );
                });
                ui.horizontal(|ui| {
                    for (label, dir) in [
                        ("Ouest", "west"),
                        ("Nord", "north"),
                        ("Sud", "south"),
                        ("Est", "east"),
                    ] {
                        if ui.add_enabled(ready, Button::new(label)).clicked() {
                            match self
                                .frame(app)
                                .and_then(|f| f.extend(dir, self.overlap))
                                .and_then(|f| self.apply(app, &ctx, &f))
                            {
                                Ok(()) => self.note("Cadre voisin · origine conservée."),
                                Err(e) => self.error(e),
                            }
                        }
                    }
                });
            });
        } else {
            ui.label("Trace un cadre sur la carte.");
        }
        if app.selected.is_some() {
            self.search(app, ui, ready)
        }
        let local = self.frame(app);
        if let Err(e) = &local {
            ui.colored_label(WARN, e);
        }
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.iso, false, "Dessus");
            ui.selectable_value(&mut self.iso, true, "Isométrie");
            if ui
                .add_enabled(
                    ready && !conflict && local.is_ok(),
                    Button::new("Préparer le plan"),
                )
                .on_hover_text("Actualiser le brouillon partagé et vérifier les sources")
                .clicked()
                && let Err(e) = self.render(app, true)
            {
                self.error(e)
            }
        });
        if let Some(pre) = &self.preview {
            let r = &pre.data;
            let current = local.as_ref().ok() == Some(&r.local)
                && r.iso == self.iso
                && r.plan.revision == self.revision
                && !conflict;
            if current {
                let size = pre.texture.resolution_vec2();
                let scale = (ui.available_width() / size.x).min(149. / size.y);
                ui.vertical_centered(|ui| {
                    if ui
                        .add(
                            egui::Image::new(&pre.texture)
                                .fit_to_exact_size(size * scale)
                                .sense(egui::Sense::click()),
                        )
                        .clicked()
                    {
                        app.viewport.fit_selection(r.plan.frame.bounds())
                    }
                });
                let summary = &r.meta["summary"];
                let missing = summary["missing_chunks"].as_array().map_or(0, Vec::len);
                ui.monospace(format!(
                    "{} ch.  /  Eau {:.0}%  /  Y {}…{}",
                    summary["total_chunks"],
                    100. * summary["water_fraction"].as_f64().unwrap_or_default(),
                    summary["min_altitude"],
                    summary["max_altitude"]
                ));
                if missing > 0 {
                    ui.colored_label(WARN, format!("{missing} chunks absents"));
                }
                if r.changed {
                    ui.colored_label(WARN, "Terrain ou ressources modifiés depuis le repérage.");
                }
                let p = self.project.as_ref().unwrap();
                let estimate = p.estimate(&r.plan);
                if let Ok(e) = &estimate {
                    let summary = e["summary"].as_str().unwrap_or_default();
                    ui.small(summary.lines().take(2).collect::<Vec<_>>().join("\n"))
                        .on_hover_text(summary);
                } else {
                    ui.small("Pour exporter, active la scène compacte texturée.");
                }
                if p.binding.assets.is_none() {
                    ui.small("Client absent du projet. Crée un projet avec le JAR pour exporter.");
                }
                let export =
                    ready && estimate.is_ok() && p.binding.assets.is_some() && !app.exporting;
                ui.horizontal(|ui| {
                    let save = ui
                        .add_enabled(ready, Button::new("Enregistrer le lieu"))
                        .clicked();
                    let launch = ui
                        .add_enabled(
                            export,
                            Button::new("Exporter une prise Blender…")
                                .fill(ui.visuals().selection.bg_fill),
                        )
                        .clicked();
                    if (launch || save)
                        && let Err(e) = self.save(app, launch)
                    {
                        self.error(e)
                    }
                });
            } else {
                ui.small("Cadre modifié · recalcule le plan.");
            }
        }
        self.history(app, ui, ready);
    }
    fn history(&mut self, app: &mut Studio, ui: &mut Ui, ready: bool) {
        let mut restore = None;
        theme::strip(
            ui,
            &format!(
                "PRISES   {:02}    /    LIEUX   {:02}",
                self.state.history.len(),
                self.state.locations.len()
            ),
        );
        let mut places = std::collections::BTreeMap::new();
        for plan in self.state.locations.iter().rev() {
            let s = &plan.frame.slate;
            places
                .entry((&s.series, &s.location))
                .or_insert_with(|| (Vec::new(), Vec::new()))
                .0
                .push(plan);
        }
        for (i, take) in self.state.history.iter().enumerate().rev() {
            let s = &take.plan.frame.slate;
            places
                .entry((&s.series, &s.location))
                .or_insert_with(|| (Vec::new(), Vec::new()))
                .1
                .push((i, take));
        }
        let mut open = None;
        for ((series, location), (frames, takes)) in places {
            let label = format!("{series} · {location} ({})", takes.len());
            egui::CollapsingHeader::new(label).id_salt((series,location)).show(ui,|ui|{
                for p in frames{
                    let s=&p.frame.slate;
                    let response=ui.add_enabled(ready,Button::new(format!("Rappeler · {} / {}",s.scene,s.shot)).truncate());
                    if response.clicked(){restore=Some(p.frame.clone());}
                    response.context_menu(|ui|{
                        let bounds=format!("{:?}",p.frame.bounds());
                        ui.monospace(&bounds);
                        if ui.button("Copier les bornes").clicked(){ui.ctx().copy_text(bounds);ui.close();}
                    });
                }
                for (i,t) in takes{
                    let s=&t.plan.frame.slate;
                    ui.push_id(i,|ui|{
                        ui.separator();
                        if ui.add_enabled(ready,Button::new(format!("Prise {:02} · {} / {} / {}",i+1,s.episode,s.scene,s.shot)).truncate()).clicked(){
                            restore=Some(t.plan.frame.clone());
                        }
                        ui.small(format!("{} · {:?}",t.plan.frame.dimension,t.plan.frame.bounds()));
                        ui.horizontal_wrapped(|ui|{
                            if ui.add_enabled(ready, Button::new("Ouvrir dans Blender")).on_hover_text("Vérifier les sources et le fichier de cette prise avant ouverture").clicked(){
                                open=Some(t.clone());
                            }
                            if ui.small_button("Chemin").clicked() && t.plan.id.len()==64 && t.plan.id.bytes().all(|c|c.is_ascii_hexdigit()) && let Some(p)=&self.project {
                                ui.ctx().copy_text(p.root.join("takes").join(&t.plan.id).join("scene.blend").display().to_string());
                            }
                        });
                    });
                }
            });
        }
        if let Some(t) = open {
            self.open_take(t);
        }
        if let Some(f) = restore {
            match self.apply(app, ui.ctx(), &f) {
                Ok(()) => self.note("Lieu rappelé. Prépare le plan pour vérifier ses sources."),
                Err(e) => self.error(e),
            }
        }
    }
}

impl Desk {
    pub(super) fn open_take(&mut self, take: crate::project::Take) {
        if let Some(project) = self.project.clone()
            && !self.busy()
        {
            self.note("Vérification de la prise…");
            self.worker = Some(thread::spawn(move || {
                let current = project
                    .state()?
                    .history
                    .into_iter()
                    .find(|present| {
                        present.plan.id == take.plan.id && present.result == take.result
                    })
                    .ok_or("Prise modifiée. Prépare à nouveau le plan.")?;
                let path = crate::stage::checked_take(
                    &project,
                    &current,
                    &std::sync::atomic::AtomicBool::new(false),
                )?;
                project.tools.open_blender(&path)?;
                Ok(ResultData::Launched)
            }));
        }
    }
}
