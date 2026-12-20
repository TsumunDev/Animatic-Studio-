//! egui panels and view interaction. Rendering state is owned by Studio.
use crate::map::MapQuality;
use crate::{
    ACCENT, Format, MAX_PACKS, MUTED, Notice, Preset, ScenePreset, Studio, Visual, WARN,
    count_chunks, display_name, parse_block_center, parse_bounds, parse_y_bounds, presets,
};
use eframe::egui;
use rfd::FileDialog;
use std::{
    io::Write,
    time::{Duration, Instant},
};

impl Studio {
    fn goto(&mut self) {
        match parse_block_center(&self.goto_input) {
            Ok([x, z]) => self.viewport.go_to_block([x, z]),
            Err(err) => self.notice = Notice::error(err),
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("GEONEXIS").strong().color(ACCENT));
            ui.separator();
            if ui
                .button("Monde…")
                .on_hover_text("Ouvrir un monde Java ou un dossier region")
                .clicked()
                && let Some(path) = FileDialog::new()
                    .set_title("Ouvrir un monde Java ou un dossier region")
                    .pick_folder()
            {
                self.use_world(path, &ctx);
            }
            if let Some(path) = &self.world_root {
                ui.add(egui::Label::new(display_name(path)).truncate())
                    .on_hover_text(path.display().to_string());
            }
            ui.separator();
            if !self.dimensions.is_empty() {
                let mut index = self.active_dimension;
                egui::ComboBox::from_id_salt("dimension")
                    .selected_text(&self.dimensions[index].id)
                    .show_ui(ui, |ui| {
                        for (i, d) in self.dimensions.iter().enumerate() {
                            ui.selectable_value(&mut index, i, &d.id);
                        }
                    });
                if index != self.active_dimension {
                    self.set_dimension(index, &ctx);
                }
                if ui
                    .button("Vue monde")
                    .on_hover_text("Cadrer toute la dimension générée")
                    .clicked()
                {
                    self.viewport.fit_world();
                }
                if ui
                    .button("Tout sélectionner")
                    .on_hover_text("Sélectionner l’enveloppe des chunks générés")
                    .clicked()
                {
                    self.selected = self.dimensions[self.active_dimension].chunk_bounds;
                }
                if ui.selectable_label(self.biome_view,"Biomes").on_hover_text("Colorer la carte avec les biomes enregistrés à la surface.").clicked() {
                    self.biome_view = !self.biome_view;
                    self.viewport.set_biome_view(self.biome_view);
                }
                if ui.selectable_label(self.viewport.elevation(),"Altitude").on_hover_text("Bleu en bas, vert vers Y 72, ocre en montagne et crème vers Y 320. Courbes tous les 16 blocs.").clicked(){
                    self.biome_view=false;
                    self.viewport.set_biome_view(false);
                    self.viewport.set_elevation(!self.viewport.elevation());
                }
                ui.menu_button("Vue", |ui| {
                    if ui.add_enabled(self.selected.is_some(),egui::Button::new("Cadrer la sélection")).clicked() && let Some(bounds)=self.selected{
                        self.viewport.fit_bounds(bounds); ui.close();
                    }
                    if ui.button("1 pixel par bloc").clicked(){self.viewport.pixel_zoom(ctx.pixels_per_point());ui.close();}
                    ui.separator();
                    if ui
                        .checkbox(&mut self.show_grid, "Grille des chunks")
                        .changed()
                    {
                        self.viewport.set_grid(self.show_grid);
                    }
                });
            }
            if ui.button("TP").on_hover_text("Téléporter la vue aux coordonnées X/Z").clicked() {
                self.tp_open = true;
            }
            ui.label("X Z");
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.goto_input)
                    .desired_width(100.0)
                    .hint_text("X Z blocs"),
            );
            if ui.button("Aller").clicked()
                || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
            {
                self.goto();
            }
            ui.separator();
            if ui.button("−").on_hover_text("Zoom arrière").clicked() {
                self.viewport.zoom_by(-1.0);
            }
            if ui.button("+").on_hover_text("Zoom avant").clicked() {
                self.viewport.zoom_by(1.0);
            }
            ui.separator();
            if ui.button("Bornes…").clicked() {
                self.bounds_input = self
                    .selected
                    .unwrap_or_else(|| self.viewport.visible_bounds())
                    .map(|n| n.to_string());
                self.bounds_error = None;
                self.bounds_edit = true;
            }
            egui::ComboBox::from_id_salt("format")
                .selected_text(match self.format {
                    Format::Blend => "Blender (.blend)",
                    Format::Obj => "OBJ",
                    Format::Tiled => "Blender par secteurs",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.format, Format::Blend, "Blender (.blend)");
                    ui.selectable_value(&mut self.format, Format::Tiled, "Blender par secteurs");
                    ui.selectable_value(&mut self.format, Format::Obj, "OBJ");
                });
            if self.format == Format::Tiled {
                ui.add(
                    egui::DragValue::new(&mut self.tile_side)
                        .range(1..=8)
                        .suffix(" chunks/côté"),
                )
                .on_hover_text(
                    "Taille de chaque secteur Blender. Diminue-la pour réduire la mémoire requise.",
                );
            }
            let export = self.world.is_some()
                && self.selected.is_some()
                && self.tools.is_some()
                && !self.exporting;
            if ui
                .add_enabled(
                    export,
                    egui::Button::new(if self.exporting {
                        "Export…"
                    } else {
                        "Exporter…"
                    }),
                )
                .clicked()
            {
                self.begin_export(&ctx);
            }
            if ui.add_enabled(self.selected.is_some(), egui::Button::selectable(self.editing_fg, "Éditer FG"))
                .on_hover_text("Premier plan des exports par secteurs. Clique les secteurs dans le cadre. Sans marquage, tous sont au premier plan.")
                .clicked() {
                self.editing_fg = !self.editing_fg;
                if self.editing_fg && self.format==Format::Obj { self.format = Format::Blend; }
            }
            if ui.button(if self.filters==Default::default() {"Réglages avancés…"} else {"Réglages • filtres actifs"}).clicked() { self.advanced_open = true; }
            ui.menu_button("Outils", |ui| {
                let mut changed = false;
                for (name, destination) in [
                    ("Binaire Geonexis…", &mut self.args.geonexis),
                    ("Blender…", &mut self.args.blender),
                    ("Python…", &mut self.args.python),
                    ("Pont Blender pipeline.py…", &mut self.args.pipeline),
                ] {
                    if ui.button(name).clicked() {
                        if let Some(file) = FileDialog::new().set_title(name).pick_file() {
                            *destination = Some(file);
                            changed = true;
                        }
                        ui.close();
                    }
                }
                if changed || ui.button("Actualiser les chemins").clicked() {
                    self.discover(&ctx);
                    ui.close();
                }
                if let Some(t) = &self.tools {
                    ui.label(format!("Moteur : {}", t.geonexis.display()));
                }
            });
        });
    }

    fn side(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            if ui.add_enabled(!self.exporting, egui::Button::new("Ouvrir des secteurs…")).clicked()
                && let Some(root) = FileDialog::new().set_title("Dossier contenant manifest.json").pick_folder() {
                self.select_lot(root);
            }
            if ui.add_enabled(!self.exporting, egui::Button::new("Ouvrir un .blend…")).clicked()
                && let Some(path) = FileDialog::new().add_filter("Blender", &["blend"]).pick_file() {
                self.notice = match self.tools.as_ref().ok_or_else(||"Vérifie les outils.".to_string()).and_then(|tools|tools.open_blender(&path)) {
                    Ok(()) => Notice::new(format!("Blender lancé pour {}",path.display())),
                    Err(e) => Notice::error(e)
                };
            }
            if ui.add_enabled(!self.exporting, egui::Button::new("Ouvrir toute la carte par zones…"))
                .on_hover_text("Pour un .blend Geonexis avec premier plan. Charge progressivement le fond entier. Échap interrompt le chargement.").clicked()
                && let Some(path)=FileDialog::new().add_filter("Blender", &["blend"]).pick_file(){
                self.notice=match self.tools.as_ref().ok_or_else(||"Vérifie les outils.".to_string()).and_then(|tools|tools.launch_blender(&path,true)){
                    Ok(())=>Notice::new("Ouverture progressive · Échap dans Blender pour arrêter l’ajout de zones."),
                    Err(e)=>Notice::error(e)
                };
            }
            if ui.add_enabled(!self.exporting,egui::Button::new("Explorer de près…"))
                .on_hover_text("Carte compacte avec premier plan · masque les secteurs hors champ pendant la navigation. Échap avant de modifier ou d’enregistrer.")
                .clicked() && let Some(path)=FileDialog::new().add_filter("Blender",&["blend"]).pick_file(){
                self.notice=match self.tools.as_ref().ok_or_else(||"Vérifie les outils.".to_string()).and_then(|tools|tools.open_navigation(&path,true,true)){
                    Ok(())=>Notice::new("Exploration · Échap rétablit le premier plan dans Blender."),
                    Err(e)=>Notice::error(e)
                };
            }
            if ui.button("Préréglages…").clicked() { self.preset_open = true; }
            ui.separator();
            self.available_scene_presets(ui);
            ui.separator();
            ui.heading("Sélection");
            if let Some(bounds) = self.selected {
                let [x1, z1, x2, z2] = bounds;
                let width = i64::from(x2 - x1 + 1) * 16;
                let depth = i64::from(z2 - z1 + 1) * 16;
                ui.label(egui::RichText::new(format!("{} chunks · {width} × {depth} blocs", count_chunks(bounds)))
                    .color(ACCENT));
                ui.monospace(format!("Blocs X : {} … {}", x1*16, x2*16+15));
                ui.monospace(format!("Blocs Z : {} … {}", z1*16, z2*16+15));

                ui.small(format!("Origine de l’export : X {} · Z {}", x1*16, z1*16));
                if ui.small_button("Effacer le cadre").clicked() { self.selected = None; }
            } else {
                ui.label("Glisse sur la carte pour tracer une zone ou saisis ses bornes.");
            }
            ui.checkbox(&mut self.crop_y, "Découper la hauteur Y");
            if self.crop_y {
                ui.horizontal(|ui| {
                    ui.label("Y min");
                    ui.add(egui::TextEdit::singleline(&mut self.min_y).desired_width(45.0));
                    ui.label("Y max");
                    ui.add(egui::TextEdit::singleline(&mut self.max_y).desired_width(45.0));
                });
                ui.small("Hauteurs en blocs, bornes inclusives.");
            }
            ui.separator();
            ui.heading("Scène Blender");
            let row = ui.horizontal(|ui| {
                ui.selectable_value(&mut self.visual, Visual::Proxy, "Sans textures (proxy)");
                ui.selectable_value(&mut self.visual, Visual::Textured, "Textures Minecraft");
            });
            row.response.on_hover_text("N’affecte pas les exports OBJ");
            match self.visual {
                Visual::Proxy => { ui.small("Fusion de cubes, sans ressources. Recommandé pour une zone étendue."); }
                Visual::Textured if self.format == Format::Blend => {
                    ui.checkbox(&mut self.compact,"Scène compacte · gestion des surfaces");
                    if self.compact {
                        self.navigation_controls(ui);
                        self.appearance_controls(ui);
                        ui.collapsing("Régions indépendantes",|ui|self.region_controls(ui));
                        ui.checkbox(&mut self.ray_partition,"Partitionner pour le lancer de rayons").on_hover_text("Découpe spatiale des secteurs jusqu’à quatre lots. Plus d’objets, fusion limitée aux lots. À comparer au rendu.");
                        ui.collapsing("Fusion par texture", |ui| {
                            ui.checkbox(&mut self.face_fusion,"Fusionner les surfaces compatibles");
                            ui.label("Textures à garder séparées, une par ligne ou séparées par une virgule");
                            ui.add(egui::TextEdit::multiline(&mut self.no_fusion).desired_rows(2).char_limit(4096).hint_text("minecraft:block/stone"));
                            if let Err(message)=presets::fusion::exceptions(&self.no_fusion){ui.colored_label(WARN,message);}
                        });
                        if !self.face_fusion || !self.no_fusion.is_empty(){
                            ui.colored_label(WARN,"Fusion limitée. Coût potentiellement supérieur à la prévision.");
                        }
                        ui.collapsing("Reprise et dossier de travail", |ui| {
                            ui.small("Choisis un disque local avec liens physiques. Relance le même export après interruption pour réutiliser les maillages Rust terminés. Blender reconstruit la scène.");
                            if ui.button("Choisir un dossier de travail…").clicked()
                                && let Some(p)=FileDialog::new().pick_folder() {
                                self.work_dir=Some(p);
                            }
                            if let Some(folder)=&self.work_dir {
                                ui.label(folder.display().to_string());
                                if ui.button("Désactiver la reprise").clicked(){self.work_dir=None;}
                            }
                        });
                        ui.checkbox(&mut self.instances, "Instancier les modèles répétés");
                        ui.add_enabled(self.instances,egui::Checkbox::new(&mut self.dense,"Partager les faces isolées"));
                        ui.checkbox(&mut self.focus, "N’afficher que le premier plan à l’ouverture");
                        if self.focus {
                            ui.small("Marque les secteurs avec Éditer FG. Le reste est inclus au rendu. Dans Blender, déplie Geonexis Background et active l’écran de la zone voulue.");
                        }
                        self.opening_controls(ui);
                        if let Some(cost) = self.compact_estimate() {
                            ui.group(|ui| {
                                ui.strong("Estimation avant export");
                                ui.small(cost.summary());
                                if let Some(message) = cost.warning() {
                                    ui.colored_label(WARN, message);
                                }
                            });
                        }
                        ui.small(if self.instances {
                            "Fichier autonome plus léger grâce aux modèles partagés. Aucun LOD automatique."
                        } else {
                            "Maillages directs par secteur. Fichier plus volumineux, navigation parfois plus fluide."
                        });
                    } else {
                        ui.small("Mode classique. Les grandes zones conservent les secteurs intermédiaires.");
                    }
                }
                Visual::Textured => {ui.small("Les secteurs sont indépendants. Choisis Blender (.blend) pour la fusion avec instances.");}
            }
            ui.checkbox(&mut self.open_when_ready, "Ouvrir Blender après l’export");
            if ui.add_enabled(self.last_blend.is_some(), egui::Button::new("Ouvrir dans Blender")).clicked() {
                self.open_blend();
            }
            if let Some(scene) = &self.last_blend {
                ui.small(format!("Dernière scène : {} mesh(s) · {} sommets · Blender {}",
                                 scene.meshes, scene.vertices, scene.blender_version));
                ui.small(format!("Ancrage X/Z : {} / {}", scene.origin_xz[0], scene.origin_xz[1]));
                if let Some(stored)=scene.stored {
                    ui.small(format!("{} faces stockées · {} après instanciation",stored,scene.quads));
                    ui.small(format!("{} faces économisées par fusion · {} instances de {} modèles",scene.merged.unwrap_or(0),scene.instances.unwrap_or(0),scene.prototypes.unwrap_or(0)));
                }
                if let Some(n)=scene.resumed {ui.small(format!("Reprise · géométrie de {n} secteurs réutilisée"));}
                if scene.checkpoint_retained {ui.colored_label(WARN,"Scène publiée. Fichiers de reprise encore présents.");}
                if scene.vanilla_cull == Some(true) {
                    ui.small("Optimisation cubes vanilla vérifiés");
                }
                if scene.open_requested && !scene.open_launched {
                    ui.colored_label(WARN, "La scène est prête mais ne s’est pas ouverte automatiquement.");
                }
                if !scene.asset_issues.is_empty() {
                    ui.collapsing("Alertes de ressources", |ui| {
                        for warning in &scene.asset_issues { ui.small(warning); }
                    });
                }
            }
            ui.separator();
            ui.heading("Packs de ressources");
            if let Some(version) = &self.world_version {
                ui.small(format!("Version du monde : {version}"));
            }
            if !self.palette_colors.is_empty() {
                ui.small(format!("Carte : {} teintes issues des textures des packs.",self.palette_colors.len()));
            }
            if let Some(issue) = &self.palette_error { ui.small(issue); }

            ui.small("En haut = priorité maximale. La base reste en dessous de tous les packs.");
            ui.horizontal_wrapped(|ui| {
                if ui.button("JAR client…").clicked()
                    && let Some(path) = FileDialog::new().add_filter("JAR Minecraft", &["jar"]).pick_file() {
                    self.assets = Some(path);
                    self.assets_pinned = true;
                }
                if ui.button("Dossier d’assets…").clicked()
                    && let Some(path) = FileDialog::new().pick_folder() {
                    self.assets = Some(path);
                    self.assets_pinned = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (version, path) in &self.detected_clients {
                    if ui.small_button(format!("Java {version} détecté")).on_hover_text(
                        "Choisit le JAR installé ; l’optimisation contrôle ensuite son empreinte."
                    ).clicked() {
                        self.assets = Some(path.clone());
                        self.assets_pinned = true;
                    }
                }
            });
            if let Some(path) = &self.assets {
                ui.add(egui::Label::new(format!("Base : {}", display_name(path))).truncate())
                    .on_hover_text(path.display().to_string());
            } else {
                if self.visual == Visual::Textured {
                    ui.colored_label(WARN, "Textures : sélectionne le JAR client Minecraft de la bonne version.");
                } else {
                    ui.small("Aucune base sélectionnée.");
                }
            }
            let mut up = None;
            let mut down = None;
            let mut remove = None;
            for (i, path) in self.first_wins_packs.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.add_enabled(i > 0, egui::Button::new("↑").small()).clicked() { up = Some(i); }
                    if ui.add_enabled(i + 1 < self.first_wins_packs.len(), egui::Button::new("↓").small()).clicked() { down = Some(i); }
                    if ui.small_button("×").on_hover_text("Retirer le pack").clicked() { remove = Some(i); }
                    ui.add(egui::Label::new(display_name(path)).truncate()).on_hover_text(path.display().to_string());
                });
            }
            if let Some(i) = up { self.first_wins_packs.swap(i, i-1); }
            if let Some(i) = down { self.first_wins_packs.swap(i, i+1); }
            if let Some(i) = remove { self.first_wins_packs.remove(i); }
            ui.horizontal_wrapped(|ui| {
                let can_add = self.first_wins_packs.len() < MAX_PACKS;
                if ui.add_enabled(can_add, egui::Button::new("+ ZIP")).clicked()
                    && let Some(path) = FileDialog::new().add_filter("Pack ZIP", &["zip"]).pick_file() {
                    self.first_wins_packs.insert(0, path);
                }
                if ui.add_enabled(can_add, egui::Button::new("+ Dossier")).clicked()
                    && let Some(path) = FileDialog::new().pick_folder() {
                    self.first_wins_packs.insert(0, path);
                }
            });
        });
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let ready = self.world.is_some()
                && self.selected.is_some()
                && self.tools.is_some()
                && !self.exporting;
            if ui
                .add_enabled(ready, egui::Button::new("Exporter…"))
                .clicked()
            {
                self.begin_export(&ctx);
            }
            ui.separator();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if self.exporting || self.preview_running {
                    ui.spinner();
                }
                if let Some(p) = &self.compact_progress {
                    ui.label(p.label());
                    if ui
                        .add_enabled(!p.cancelled(), egui::Button::new("Annuler"))
                        .clicked()
                        && let Err(e) = p.cancel()
                    {
                        self.notice = Notice::error(e);
                    }
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                    return;
                }
                if let Some([x, z]) = self.viewport.hovered_block() {
                    ui.monospace(format!("X {x}   Z {z}"))
                        .on_hover_text(format!(
                            "Chunk {} / {}",
                            x.div_euclid(16),
                            z.div_euclid(16)
                        ));
                    if let Some((y, step)) = self.viewport.hovered_height() {
                        ui.monospace(if step == 1 {
                            format!("Y {y}")
                        } else {
                            format!("≈Y {y} · pas {step}")
                        });
                    }
                    if let Some(biome) = self.viewport.hovered_biome() {
                        ui.monospace(biome);
                    }
                    if !self.biome_view
                        && let Some(id) = self.viewport.hovered_block_id()
                    {
                        ui.monospace(id);
                    }
                    ui.separator();
                }
                let (message, warn) = if self.exporting || self.notice.warn {
                    (&self.notice.message, self.notice.warn)
                } else if let Some(err) = &self.preview_warning {
                    (err, true)
                } else {
                    (&self.notice.message, false)
                };
                ui.add(
                    egui::Label::new(egui::RichText::new(message).color(if warn {
                        WARN
                    } else {
                        MUTED
                    }))
                    .truncate(),
                )
                .on_hover_text(message);
            });
        });
    }

    fn available_scene_presets(&mut self, ui: &mut egui::Ui) {
        ui.heading("Préréglages de scène");
        ui.add(
            egui::TextEdit::singleline(&mut self.scene_search)
                .hint_text("Rechercher…")
                .desired_width(f32::INFINITY),
        );
        let query = self.scene_search.trim().to_lowercase();
        ui.weak("Disponibles");
        ui.add_enabled_ui(self.format != Format::Obj, |ui| {
            let mut found = false;
            for mode in [
                ScenePreset::Preview,
                ScenePreset::Isometric,
                ScenePreset::Raw,
            ] {
                let name = if mode == ScenePreset::Raw {
                    mode.label().to_owned()
                } else {
                    format!("Blender Eevee · {}", mode.label())
                };
                if !name.to_lowercase().contains(&query) {
                    continue;
                }
                found = true;
                if ui
                    .selectable_label(self.scene_preset == mode, name)
                    .clicked()
                {
                    self.scene_preset = mode;
                }
            }
            if !found {
                ui.weak("Aucun profil de scène ne correspond.");
            }
        });
        ui.separator();
        ui.label(format!(
            "Actif : {}",
            if self.format == Format::Obj {
                "aucun en OBJ"
            } else {
                self.scene_preset.label()
            }
        ));
        if self.format == Format::Tiled {
            ui.small("Le profil s’applique à l’assemblage, pas à chaque secteur.");
        }
    }

    fn scene_preset_control(&mut self, ui: &mut egui::Ui, id: &str) {
        ui.add_enabled_ui(self.format != Format::Obj, |ui| {
            ui.label("Scène Blender");
            egui::ComboBox::from_id_salt(id)
                .selected_text(self.scene_preset.label())
                .show_ui(ui, |ui| {
                    for mode in [ScenePreset::Raw,ScenePreset::Preview,ScenePreset::Isometric] {
                        ui.selectable_value(&mut self.scene_preset,mode,mode.label());
                    }
                });
            ui.small(match self.format {
                Format::Tiled => "Caméra et lumière à l’assemblage, pas dans chaque secteur.",
                _ => "Caméra et éclairage modifiables dans Blender. Aucun rendu n’est lancé à l’export.",
            });
        });
    }

    pub(super) fn make_preset(&self) -> Preset {
        Preset {
            filters: Some(self.filters.clone()),
            grid: Some(self.show_grid),
            format: Some(self.format),
            visual: Some(self.visual),
            tile_side: Some(self.tile_side),
            foreground: self
                .selected
                .filter(|b| self.foreground_selection == Some((*b, self.tile_side)))
                .map(|_| self.foreground.iter().copied().collect()),
            crop_y: Some(self.crop_y),
            merge_faces: Some(self.merge_faces),
            compact: Some(self.compact),
            instances: Some(self.instances),
            dense: Some(self.dense),
            focus: Some(self.focus),
            appearance: Some(self.appearance.clone()),
            ray_partition: Some(self.ray_partition),
            face_fusion: Some(self.face_fusion),
            no_fusion: Some(presets::fusion::exceptions(&self.no_fusion).unwrap_or_default()),
            scene_preset: Some(self.scene_preset),
            map_quality: Some(self.map_quality),
            tile_workers: Some(self.tile_workers),
            y_bounds: parse_y_bounds(&self.min_y, &self.max_y).ok(),
            bounds: self.selected,
        }
    }

    pub(super) fn apply_preset(&mut self, p: Preset) {
        self.progressive = false;
        self.filters = p.filters.unwrap_or_default();
        if let Some(grid) = p.grid {
            self.show_grid = grid;
            self.viewport.set_grid(grid);
        }
        if let Some(format) = p.format {
            self.format = format;
        }
        if let Some(visual) = p.visual {
            self.visual = visual;
        }
        if let Some(side) = p.tile_side {
            self.tile_side = side;
        }
        if let Some(quality) = p.map_quality {
            self.map_quality = quality;
            self.viewport.set_map_quality(quality);
        }
        if let Some(workers) = p.tile_workers {
            self.tile_workers = workers;
        }
        if let Some(scene) = p.scene_preset {
            self.scene_preset = scene;
        }
        if let Some(i) = p.instances {
            self.instances = i;
        }
        if let Some(value) = p.dense {
            self.dense = value;
        }
        if let Some(v) = p.appearance.clone() {
            self.appearance = v;
        }
        if let Some(v) = p.ray_partition {
            self.ray_partition = v;
        }
        if let Some(value) = p.face_fusion {
            self.face_fusion = value;
        }
        if let Some(ids) = p.no_fusion {
            self.no_fusion = ids.join(",");
        }
        if let Some(value) = p.focus {
            self.focus = value;
        }
        if let Some(c) = p.compact {
            self.compact = c;
        }
        if let Some(merge) = p.merge_faces {
            self.merge_faces = merge;
        }
        if let Some(crop) = p.crop_y {
            self.crop_y = crop;
        }
        if let Some([min, max]) = p.y_bounds {
            self.min_y = min.to_string();
            self.max_y = max.to_string();
        }
        if self.world.is_some()
            && let Some(bounds) = p.bounds
        {
            self.selected = Some(bounds);
            if let Some(cells) = p.foreground {
                self.foreground_selection = Some((bounds, self.tile_side));
                self.foreground = cells.into_iter().collect();
            }
        }
    }

    fn preset_dialog(&mut self, ctx: &egui::Context) {
        let mut open = self.preset_open;
        let mut apply = None;
        egui::Window::new("Préréglages Geonexis et MiEx").open(&mut open)
            .default_width(430.).show(ctx, |ui| {
                ui.label("Sauvegarde tes réglages ou importe les options compatibles d’un fichier JSON MiEx.");
                ui.horizontal(|ui| {
                    if ui.button("Importer un JSON…").clicked()
                        && let Some(p) = FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                        match presets::load_all(&p) {
                            Ok(entries) => { self.preset_items = entries; self.preset_index = 0; }
                            Err(e) => { self.preset_items.clear(); self.notice = Notice::error(e); }
                        }
                    }
                    if ui.button("Enregistrer mes réglages…").clicked()
                        && let Some(p) = FileDialog::new().add_filter("JSON", &["json"])
                            .set_file_name("Geonexis-preset.json").save_file() {
                        let p = if p.extension().is_none() { p.with_extension("json") } else { p };
                        let in_world = self.world_root.as_ref().and_then(|w| w.canonicalize().ok())
                            .zip(p.parent().and_then(|w| w.canonicalize().ok()))
                            .is_some_and(|(world,parent)| parent.starts_with(world));
                        self.notice = if in_world {
                            Notice::error("Enregistre le préréglage hors de la sauvegarde Minecraft.")
                        } else if let Err(e)=presets::fusion::exceptions(&self.no_fusion) {
                            Notice::error(e)
                        } else if self.crop_y && parse_y_bounds(&self.min_y, &self.max_y).is_err() {
                            Notice::error("Corrige les bornes Y avant d’enregistrer le préréglage.")
                        } else {
                            match presets::save(&p,&self.make_preset()) {
                                Ok(()) => Notice::new(format!("Préréglage enregistré : {}", p.display())),
                                Err(e) => Notice::error(e),
                            }
                        };
                    }
                });
                if let Some(item) = self.preset_items.get(self.preset_index) {
                    egui::ComboBox::from_id_salt("preset-choice")
                        .selected_text(&item.name).show_ui(ui, |ui| {
                            for (i,p) in self.preset_items.iter().enumerate() {
                                ui.selectable_value(&mut self.preset_index,i,&p.name);
                            }
                        });
                }
                if let Some(item) = self.preset_items.get(self.preset_index) {
                    if let Some([x,z,end_x,end_z])=item.loaded.preset.bounds {
                        ui.label(format!("Chunks X {x}…{end_x} · Z {z}…{end_z}"));
                    }
                    if let Some(active)=item.loaded.preset.ray_partition {
                        ui.label(if active {"Partitionnement des rayons activé"} else {"Partitionnement des rayons désactivé"});
                    }
                    if let Some(active)=item.loaded.preset.face_fusion {ui.label(if active {"Fusion compacte activée"} else {"Fusion compacte désactivée"});}
                    if let Some(ids)=&item.loaded.preset.no_fusion {ui.label(format!("Exceptions de fusion · {}",ids.len()));}
                    if let Some(cells)=&item.loaded.preset.foreground {
                        if cells.is_empty() {ui.label("Premier plan · tous les secteurs");}
                        else {ui.label(format!("Premier plan · {} secteurs marqués",cells.len()));}
                    }
                    if item.loaded.preset.bounds.is_some() && self.world.is_none() {
                        ui.label("Ouvre un monde pour appliquer le cadre et le premier plan.");
                    }
                    for note in &item.loaded.warnings { ui.small(note); }
                    if item.loaded.preset.bounds.is_some() && self.regions.len()<128 && !self.exporting
                        && ui.button("Ajouter cette région au lot compact").on_hover_text("Reprend les valeurs compatibles. Les champs absents utilisent les réglages compacts par défaut.").clicked(){
                        let mut region=item.loaded.preset.clone();
                        region.format=Some(Format::Blend);
                        region.visual=Some(Visual::Textured);
                        region.compact=Some(true);
                        region.tile_side.get_or_insert(8);
                        region.instances.get_or_insert(true);
                        region.dense.get_or_insert(true);
                        region.focus.get_or_insert(region.foreground.as_ref().is_some_and(|v|!v.is_empty()));
                        self.regions.push(region);
                        self.notice=Notice::new("Région ajoutée. Retrouve le lot sous Scène compacte → Régions indépendantes.");
                    }
                    if ui.add_enabled(item.loaded.preset != Preset::default(),
                        egui::Button::new("Appliquer les options compatibles")).clicked() {
                        apply = Some((item.name.clone(), item.loaded.preset.clone()));
                    }
                }
            });
        if let Some((name, preset)) = apply {
            self.apply_preset(preset);
            self.notice = Notice::new(format!("Préréglage appliqué : {name}"));
        }
        self.preset_open = open;
    }

    fn extra_dialogs(&mut self, ctx: &egui::Context) {
        let mut open = self.tp_open;
        let mut go = false;
        egui::Window::new("TP · rejoindre des coordonnées")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Coordonnées X Z en blocs, valeurs négatives acceptées.");
                let input = ui.text_edit_singleline(&mut self.goto_input);
                go = ui.button("Rejoindre").clicked()
                    || (input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            });
        if go {
            self.goto();
            open = false;
        }
        self.tp_open = open;
        let mut advanced = self.advanced_open;
        egui::Window::new("Réglages avancés").open(&mut advanced).default_width(495.0).default_height(610.).vscroll(true)
            .show(ctx, |ui| {
                ui.heading("Carte");
                if ui.checkbox(&mut self.light_controls, "Commandes claires, style MiEx").changed() {
                    let mut visuals = if self.light_controls { egui::Visuals::light() } else { egui::Visuals::dark() };
                    if !self.light_controls {
                        visuals.panel_fill = egui::Color32::from_rgb(25, 32, 38);
                        visuals.window_fill = egui::Color32::from_rgb(28, 37, 42);
                        visuals.extreme_bg_color = egui::Color32::from_rgb(16, 23, 28);
                    }
                    ctx.set_visuals(visuals);
                }
                if ui.checkbox(&mut self.show_grid, "Grille adaptative (chunks et régions)").changed() {
                    self.viewport.set_grid(self.show_grid);
                }
                let previous = self.map_quality;
                egui::ComboBox::from_id_salt("map-quality")
                    .selected_text(match self.map_quality { MapQuality::Eco => "Éco", MapQuality::Balanced => "Équilibré", MapQuality::Detail => "Détail" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.map_quality,MapQuality::Eco,"Éco");
                        ui.selectable_value(&mut self.map_quality,MapQuality::Balanced,"Équilibré");
                        ui.selectable_value(&mut self.map_quality,MapQuality::Detail,"Détail");
                    });
                if previous != self.map_quality { self.viewport.set_map_quality(self.map_quality); }
                ui.small("Le profil de carte ne change pas la qualité de l’export.");
                if ui.checkbox(&mut self.world_detail, "Carte haute définition au dézoom").changed() {
                    self.viewport.set_world_detail(self.world_detail);
                }
                ui.separator();
                ui.heading("Export Blender");
                self.scene_preset_control(ui, "scene-preset-settings");
                ui.radio_value(&mut self.visual, Visual::Proxy, "Géométrie simple");
                ui.radio_value(&mut self.visual, Visual::Textured, "Textures et formes de blocs");
                ui.horizontal(|ui| {
                    ui.label("Secteur");
                    ui.add(egui::DragValue::new(&mut self.tile_side).range(1..=8).suffix(" chunks/côté"));
                });
                if crate::compact::enabled(self.format, self.visual == Visual::Textured, self.compact) {
                    ui.small("Scène compacte · une session Blender pour tous les secteurs.");
                } else if self.format != Format::Obj {
                    ui.horizontal(|ui| {
                        ui.label("Secteurs traités en parallèle");
                        ui.add(egui::DragValue::new(&mut self.tile_workers).range(1..=2))
                            .on_hover_text("Deux secteurs peuvent accélérer l’export mais sollicitent plus la mémoire. La géométrie et les textures ne changent pas.");
                    });
                }
                ui.add_enabled(self.format == Format::Obj || self.visual == Visual::Proxy,
                    egui::Checkbox::new(&mut self.merge_faces, "Fusionner les faces coplanaires (OBJ et proxy)"))
                    .on_hover_text("Diminue le nombre de faces sans changer la silhouette. Désactive pour garder une face par bloc visible.");
                let y = if self.crop_y {parse_y_bounds(&self.min_y,&self.max_y).ok()}else{None};
                self.filters.show(ui,self.selected,y, self.format!=Format::Obj && self.visual==Visual::Textured);
                ui.checkbox(&mut self.crop_y, "Découpe verticale (Y)");
                ui.add_enabled_ui(self.crop_y, |ui| ui.horizontal(|ui| {
                    ui.label("Min");
                    ui.add(egui::TextEdit::singleline(&mut self.min_y).desired_width(68.));
                    ui.label("Max");
                    ui.add(egui::TextEdit::singleline(&mut self.max_y).desired_width(68.));
                }));
                ui.checkbox(&mut self.open_when_ready, "Ouvrir la scène Blender une fois prête");
                ui.small("Ces réglages s'appliquent aux nouveaux exports. La carte montre le terrain depuis le dessus.");
            });
        self.advanced_open = advanced;
    }

    fn bounds_dialog(&mut self, ctx: &egui::Context) {
        if !self.bounds_edit {
            return;
        }
        let mut window_open = true;
        egui::Window::new("Bornes de l’export")
            .open(&mut window_open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label("Quatre coordonnées de chunks. Le maximum est inclus.");
                egui::Grid::new("bounds_fields").show(ui, |ui| {
                    for (n, field) in ["X min", "Z min", "X max", "Z max"].iter().enumerate() {
                        ui.label(*field);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.bounds_input[n])
                                .desired_width(120.0),
                        );
                        ui.end_row();
                    }
                });
                if let Some(e) = &self.bounds_error {
                    ui.colored_label(WARN, e);
                }
                ui.horizontal(|ui| {
                    if ui.button("Appliquer").clicked() {
                        match parse_bounds(&self.bounds_input) {
                            Ok(bounds) => {
                                self.selected = Some(bounds);
                                self.bounds_edit = false;
                            }
                            Err(e) => self.bounds_error = Some(e),
                        }
                    }
                    if ui.button("Annuler").clicked() {
                        self.bounds_edit = false;
                    }
                });
            });
        self.bounds_edit &= window_open;
    }
}

impl eframe::App for Studio {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.pump(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.sector_window(&ctx);
        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("footer").show(ui, |ui| self.footer(ui));
        egui::Panel::right("packs")
            .default_size(292.0)
            .min_size(254.0)
            .resizable(true)
            .show(ui, |ui| self.side(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Vue de dessus");
                ui.small("Nord ↑ · clic gauche pour sélectionner · droit pour déplacer · Ctrl+clic pour exclure un secteur");
                if self.show_grid && self.world.is_some() {
                    let step = self.viewport.grid_step();
                    ui.small(format!("Grille : {} chunk(s)", step));
                }
            });
            if self.world.is_some() {
                if let Some(issue) = &self.tile_issue {
                    ui.colored_label(WARN, issue);
                }
                let fg_frame = self.selected.map(|bounds| (bounds, self.tile_side));
                if self.foreground_selection != fg_frame {
                    self.foreground_selection = fg_frame;
                    self.foreground.clear();
                }
                self.viewport.set_volumes(&self.filters.boxes,self.filters.inside);
                self.viewport.set_foreground_overlay(
                    self.tile_side,
                    self.editing_fg,
                    &self.foreground,
                );
                if let Some([x, z]) = self.viewport.show(ui, &mut self.selected)
                    && let Some(bounds @ [min_x, min_z, _, _]) = self.selected
                {
                    let side = i32::from(self.tile_side);
                    let key = ((x - min_x).div_euclid(side), (z - min_z).div_euclid(side));
                    if ui.input(|i|i.modifiers.ctrl) {
                        if let Err(e)=self.filters.toggle_sector(bounds,side,key){ self.notice=Notice::error(e); }
                    } else if self.editing_fg && !self.foreground.remove(&key) {
                        if self.foreground.len() < 128 {
                            self.foreground.insert(key);
                        } else {
                            self.notice =
                                Notice::error("Maximum : 128 secteurs marqués comme premier plan.");
                        }
                    }
                    ctx.request_repaint();
                }
                if self.foreground_selection != self.selected.map(|bounds| (bounds, self.tile_side))
                {
                    self.foreground.clear();
                    self.foreground_selection =
                        self.selected.map(|bounds| (bounds, self.tile_side));
                }
            } else {
                let text = if self.world_loading {
                    "Index des régions en cours…"
                } else {
                    "Ouvre un monde Java pour charger sa carte."
                };
                ui.centered_and_justified(|ui| ui.label(text));
            }
        });
        self.bounds_dialog(&ctx);
        self.extra_dialogs(&ctx);
        self.preset_dialog(&ctx);
        self.schedule_preview(&ctx);
        self.kick_terrain(&ctx);
        self.kick_map_palette(&ctx);
        if let Some(smoke) = &mut self.smoke {
            ctx.request_repaint_after(Duration::from_millis(250));
            let (tiles_drawn, populated_texels) = self.viewport.terrain_stats();
            let (hd_drawn, hd_texels) = self.viewport.terrain_hd_stats();
            if smoke.terrain_mode
                && tiles_drawn > 0
                && populated_texels > 0
                && ((!smoke.terrain_hd
                    && self.tile_running.is_empty()
                    && self.viewport.terrain_requests().is_empty())
                    || (smoke.terrain_hd && hd_drawn > 0))
                && let Some(dim) = self.dimensions.get(self.active_dimension)
            {
                smoke.overview = Some(serde_json::json!({
                    "dimension": dim.id,
                    "dimensions": self.dimensions.len(),
                    "chunk_count": dim.chunk_count,
                    "chunk_bounds": dim.chunk_bounds,
                    "view_bounds": self.viewport.visible_bounds(),
                    "detail_mode": self.viewport.detailed(),
                }));
                smoke.preview = Some(
                    serde_json::json!({ "tiles_drawn": tiles_drawn, "populated_texels": populated_texels, "tiles_cached": self.viewport.terrain_tiles_loaded(), "high_detail_tiles_drawn": hd_drawn, "high_detail_populated_texels": hd_texels }),
                );
            }
            if let Some(dim) = self.dimensions.get(self.active_dimension)
                && let Some(chunk) = smoke.jump.take()
            {
                smoke.overview = Some(serde_json::json!({
                    "dimension": dim.id,
                    "dimensions": self.dimensions.len(),
                    "chunk_count": dim.chunk_count,
                    "chunk_bounds": dim.chunk_bounds,
                    "view_bounds": self.viewport.visible_bounds(),
                    "detail_mode": self.viewport.detailed(),
                }));
                self.viewport.go_to_block(chunk);
                if std::env::var_os("GEONEXIS_NATIVE_SMOKE_BLOCK_DETAIL").is_some() {
                    self.viewport.zoom_by(8.0);
                }
                ctx.request_repaint();
                return;
            }
            let texture_evidence = smoke
                .expected_texture_block
                .as_ref()
                .and_then(|id| self.palette_colors.get(id).map(|rgb| (id, rgb)));
            if smoke.expected_texture_block.is_some()
                && texture_evidence.is_none()
                && Instant::now() < smoke.deadline
            {
                return;
            }
            if smoke.preview.is_some()
                && let Some(times) = &mut smoke.motion
                && times.len() <= 180
            {
                if !times.is_empty() && self.viewport.resolution_at_center() == Some(1) {
                    smoke.measured_centers += 1;
                }
                times.push(Instant::now());
                self.viewport.motion_step(times.len() - 1);
                ctx.request_repaint();
                return;
            }
            if smoke.preview.is_some() && !smoke.preview_frame_rendered {
                smoke.preview_frame_rendered = true;
                ctx.request_repaint();
                return;
            }
            let result = smoke
                .preview
                .take()
                .map(|preview| {
                    serde_json::json!({
                        "preview": if smoke.terrain_mode { None } else { Some(preview.clone()) },
                        "measured_centers":smoke.measured_centers,
                        "frame_us": smoke.motion.as_ref().map(|ts|ts.windows(2).map(|p|(p[1]-p[0]).as_micros() as u64).collect::<Vec<_>>()),
                        "atlas":self.atlas.as_ref().map(|a|a.stats()),
                        "texture_evidence": texture_evidence,
                        "world_version": self.world_version,
                        "terrain": smoke.terrain_mode.then_some(preview),
                        "overview": smoke.overview, "backend": "eframe-glow", "window_frame_drawn": true,
                    })
                })
                .or_else(|| {
                    (Instant::now() >= smoke.deadline).then(|| {
                        serde_json::json!({
                            "error": self.preview_warning.as_ref().unwrap_or(&self.notice.message)
                        })
                    })
                });
            if let Some(result) = result {
                if let Err(e) = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&smoke.report)
                    .and_then(|mut file| writeln!(file, "{result}"))
                {
                    eprintln!("Impossible d’écrire le rapport Studio : {e}");
                }
                self.smoke = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
        }
    }
}
