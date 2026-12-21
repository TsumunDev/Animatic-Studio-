//! Direct map exports do not require a registered project.
use super::*;
impl Studio {
    pub(super) fn export_button(&mut self, ui: &mut egui::Ui) {
        let reason = self.export_blocker();
        if ui
            .add_enabled(
                reason.is_none(),
                egui::Button::new(match self.format {
                    Format::Blend => "Exporter .blend…",
                    Format::Obj => "Exporter OBJ…",
                    Format::Tiled => "Exporter par secteurs…",
                })
                .fill(ui.visuals().selection.bg_fill),
            )
            .on_disabled_hover_text(reason.unwrap_or_default())
            .on_hover_text("Exporter la sélection dans un nouveau fichier ou dossier.")
            .clicked()
        {
            self.begin_export(ui.ctx())
        }
    }
    fn format_buttons(&mut self, ui: &mut egui::Ui) {
        for (f, l) in [
            (Format::Blend, ".blend"),
            (Format::Obj, "OBJ"),
            (Format::Tiled, "Secteurs"),
        ] {
            ui.selectable_value(&mut self.format, f, l);
        }
    }
    fn pack_controls(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Client et packs").default_open(true).show(ui, |ui| {
            if let Some(p) = &self.desk.project
                && (self.assets != p.binding.assets || self.first_wins_packs != p.binding.packs) {
                    ui.colored_label(WARN, "Ressources modifiées pour l’export direct. Le plateau conserve celles du projet.");
                    if ui.button("Rétablir les ressources du projet")
                        .on_hover_text("Reprendre le client et l’ordre des packs enregistrés, sans toucher au cadre.")
                        .clicked() {
                        self.assets = p.binding.assets.clone();
                        self.assets_pinned = true;
                        self.first_wins_packs = p.binding.packs.clone();
                        self.refresh_colors();
                    }
            }
            if let Some(version) = &self.world_version {
                ui.small(format!("Version du monde : {version}"));
            }
            if let Some(version) = self.level_map.data_version {
                ui.small(format!("DataVersion de la sauvegarde · {version}"));
            }

            if let Some(issue) = &self.palette_error { ui.small(issue); }

            ui.small("Priorité maximale en haut. Jusqu’à 15 packs au-dessus de la base.");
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
                if ui.small_button("Actualiser les couleurs").on_hover_text("Relire les ressources après une modification sur disque.").clicked() {
                    self.refresh_colors();
                }
            }
            let mut up = None;
            let mut down = None;
            let mut remove = None;
            for (i, path) in self.first_wins_packs.iter().enumerate() {
                ui.add(egui::Label::new(format!("n°{}   {}",i+1,display_name(path))).truncate())
                    .on_hover_text(path.display().to_string());
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(i > 0, egui::Button::new("Monter").small()).clicked() { up = Some(i); }
                    if ui.add_enabled(i + 1 < self.first_wins_packs.len(), egui::Button::new("Descendre").small()).clicked() { down = Some(i); }
                    if ui.small_button("Retirer").on_hover_text("Enlever de cette liste, sans supprimer le fichier.").clicked() { remove = Some(i); }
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
    pub(super) fn side(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            self.export_button(ui);
            self.format_buttons(ui);
        });
        if let Some(reason) = self.export_blocker() {
            ui.colored_label(WARN, reason);
        }
        if ui
            .small_button("Copier le diagnostic sans chemins")
            .clicked()
        {
            let dim = self.dimensions.get(self.active_dimension);
            let stage = if self.world_loading {
                "index"
            } else if self.exporting {
                "export"
            } else if self.world.is_none() {
                "source"
            } else if self.selected.is_none() {
                "cadre"
            } else if self.export_blocker().is_some() {
                "préparation bloquée"
            } else {
                "prêt"
            };
            let dimension = dim
                .map(|d| d.id.as_str())
                .filter(|s| {
                    s.len() <= 128
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b":_-.".contains(&b))
                })
                .unwrap_or("—");
            ui.ctx().copy_text(format!(
                "Animatic Studio {} · {stage} · {dimension} · {} chunks · {} packs · sélection {} chunks",
                crate::STUDIO_VERSION,
                dim.map_or(0, |d| d.chunk_count),
                self.first_wins_packs.len(),
                self.selected.map_or(0, crate::count_chunks)
            ));
        }
        egui::ScrollArea::vertical().id_salt("gx-export-content").show(ui, |ui| {
            if self.format != Format::Obj {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.visual, Visual::Textured, "Textures Minecraft");
                    ui.selectable_value(&mut self.visual, Visual::Proxy, "Sans textures (proxy)")
                        .on_hover_text("Exporte des cubes sans les ressources du client.");
                });
            }
            self.pack_controls(ui);
            self.pack_report(ui);
            ui.separator();
            crate::studio::theme::strip(ui,"SÉLECTION");
            self.selection_controls(ui);
            ui.collapsing("Ouvrir dans Blender",|ui| {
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
                .on_hover_text("Pour un .blend Animatic Studio avec premier plan. Charge progressivement le fond entier. Échap interrompt le chargement.").clicked()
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
            if ui.add_enabled(!self.exporting,egui::Button::new("Relief allégé…"))
                .on_hover_text("Scène compacte avec premier plan · affiche le fond en relief simplifié dans la vue solide. Échap pour quitter. Rendu complet conservé.")
                .clicked() && let Some(path)=FileDialog::new().add_filter("Blender",&["blend"]).pick_file(){
                self.notice=match self.tools.as_ref().ok_or_else(||"Vérifie les outils.".to_string()).and_then(|tools|tools.open_relief(&path)){
                    Ok(())=>Notice::new("Relief du fond · vue solide uniquement · Échap pour quitter dans Blender."),
                    Err(e)=>Notice::error(e)
                };
            }
            });
            self.usd_controls(ui);
            if ui.button("Préréglages…").clicked() { self.preset_open = true; }
            ui.separator();
            ui.collapsing("Préréglages de scène",|ui|self.available_scene_presets(ui));
            ui.separator();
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
            egui::CollapsingHeader::new("Scène Blender").default_open(true).show(ui, |ui| {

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
                            ui.colored_label(WARN,"Fusion limitée. Le fichier peut être plus volumineux.");
                        }
                        ui.collapsing("Reprise et dossier de travail", |ui| {
                            ui.small("Choisis un disque local avec liens physiques. Relance le même export après interruption pour réutiliser les maillages Rust terminés. Blender reconstruit la scène.");
                            ui.small("La reprise vérifie le terrain et les packs. Un changement de pack, d’origine ou de réglages peut imposer un nouveau calcul.");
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
                            ui.small("Sélection → Marquer le premier plan. Le reste est inclus au rendu.");
                        }
                        self.motion_controls(ui);
                        self.opening_controls(ui);
                    }
                }
                Visual::Textured => {}
            }
            ui.checkbox(&mut self.open_when_ready, "Ouvrir Blender après l’export");
            if ui.add_enabled(self.last_blend.is_some(), egui::Button::new("Ouvrir dans Blender")).clicked() {
                self.open_blend();
            }
            if let Some(scene) = &self.last_blend {
                let scope = if scene.resources.entity_models.is_some() {"Terrain"} else {"Dernière scène"};
                ui.small(format!("{scope} · {} maillages · {} sommets · Blender {}",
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
                let resources = &scene.resources;
                if let Some(n) = resources.entity_models {
                    ui.small(format!("{n} entités · {} animées · {} avec substitution",resources.moving_entities.unwrap_or(0),resources.entity_fallbacks.unwrap_or(0)));
                } else if let Some(n) = resources.entity_anchors {
                    ui.small(format!("Repères d’entités · {n} dans la sélection"));
                }
                if let Some(n) = resources.moving_blocks {
                    ui.small(format!("Végétaux animés · {n}"));
                }
                if resources.texture_conflicts > 0 {
                    ui.collapsing(format!("Textures en conflit · {}",resources.texture_conflicts), |ui| {
                        ui.small("Ordre au moment de l’export, de haut en bas. La base est exclue du décompte.");
                        for (i,name) in resources.pack_names.iter().enumerate() {
                            ui.small(format!("{} · {name}", i+1));
                        }
                        for entry in &resources.texture_examples {
                            let lower = entry.shadowed.iter().map(usize::to_string).collect::<Vec<_>>().join(", ");
                            ui.label(&entry.texture);
                            ui.small(format!("Pack retenu · {}   Priorités écartées · {lower}",entry.winner));
                        }
                        if resources.texture_conflicts > resources.texture_examples.len() {
                            ui.small("16 premiers résultats. Le détail complet est enregistré sur les images dans Blender.");
                        }
                    });
                }
                if !resources.asset_issues.is_empty() {
                    ui.collapsing("Alertes de ressources", |ui| {
                        for warning in &resources.asset_issues { ui.small(warning); }
                    });
                }
            }
            });
            ui.separator();

        });
    }

    pub(super) fn footer(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            self.export_button(ui);
            ui.separator();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if self.exporting || self.preview_running.is_some() || self.pending_center.is_some()
                {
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
                if !self.notice.warn
                    && !self.exporting
                    && let Some([x, z]) = self.viewport.hovered_block()
                {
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
                    if ui.available_width() > 320.
                        && let Some(biome) = self.viewport.hovered_biome()
                    {
                        ui.monospace(biome);
                    }
                    if ui.available_width() > 320.
                        && !self.biome_view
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
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_export_checks_match_the_button_before_choosing_a_path() {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = Studio::new(&cc, Default::default());
        app.tools = Some(crate::Tools {
            engine: "gx".into(),
            blender: None,
            python: None,
            pipeline: "bridge".into(),
        });
        app.world = Some("fixture/region".into());
        app.set_selection(Some([0; 4]), None);
        app.format = Format::Blend;
        app.visual = Visual::Textured;
        app.compact = true;
        app.assets = None;
        app.world_version = Some("26.4".into());
        let reason = app.export_blocker().unwrap();
        assert!(reason.contains("26.4"));
        app.export_with_destination(&ctx, |_| panic!("unexpected destination dialog"));
        assert_eq!(app.notice.message, reason);
        app.assets = Some("client.jar".into());
        assert!(app.export_blocker().unwrap().contains("Blender"));
        app.tools.as_mut().unwrap().blender = Some("blender".into());
        assert!(app.export_blocker().is_none());
        app.focus = true;
        assert!(
            app.export_blocker()
                .unwrap()
                .contains("Marquer le premier plan")
        );
        app.foreground.insert((0, 0));
        assert!(app.export_blocker().is_none());
        app.set_selection(Some([0, 0, 96, 63]), None);
        assert!(app.export_blocker().unwrap().contains("6 144"));
        app.format = Format::Tiled;
        assert!(app.export_blocker().unwrap().contains("Python"));
        app.format = Format::Obj;
        app.filters.origin = Some([1, 2, 3]);
        assert!(app.export_blocker().unwrap().contains("origine"));
        app.filters.origin = None;
        assert!(app.export_blocker().is_none());
    }

    #[test]
    fn fresh_map_opens_both_docks_and_explains_direct_exports() {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = Studio::new(&cc, Default::default());
        assert!(app.desk.open && app.desk.inspector);
        app.world = Some("test/region".into());
        app.tools = Some(crate::Tools {
            engine: "gx".into(),
            blender: None,
            python: None,
            pipeline: "bridge".into(),
        });
        assert!(app.export_blocker().unwrap().contains("cadre"));
        app.selected = Some([0; 4]);
        app.format = Format::Blend;
        app.visual = Visual::Textured;
        app.assets = None;
        assert!(app.export_blocker().unwrap().contains("client"));
        app.format = Format::Obj;
        assert!(app.export_blocker().is_none());
        app.exporting = true;
        assert!(app.export_blocker().is_some());
        let draw = |app: &mut Studio, key| {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(780., 520.),
                )),
                events: vec![egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: true,
                    repeat: false,
                    modifiers: Default::default(),
                }],
                ..Default::default()
            };
            ctx.run_ui(raw, |ui| app.toolbar(ui))
                .drop_without_applying_deltas();
        };
        ctx.set_zoom_factor(1.0);
        draw(&mut app, crate::studio::theme::key(&ctx, egui::Key::F6));
        assert!(app.desk.open && !app.desk.inspector);
        draw(&mut app, crate::studio::theme::key(&ctx, egui::Key::F7));
        assert!(app.desk.inspector);
    }
}
