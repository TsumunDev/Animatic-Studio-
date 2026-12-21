//! egui panels and view interaction. Rendering state is owned by Studio.
use crate::map::MapQuality;
use crate::{
    Format, MAX_PACKS, MUTED, Notice, Preset, ScenePreset, Studio, Visual, WARN, display_name,
    parse_block_center, parse_y_bounds, presets,
};
use eframe::egui;
use rfd::FileDialog;
mod conflicts;
mod inspector;
mod map_tools;
pub(crate) use conflicts::PackScan;
#[cfg(test)]
pub(crate) use conflicts::inspect_for_test;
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

    fn available_scene_presets(&mut self, ui: &mut egui::Ui) {
        super::theme::strip(ui, "PRÉRÉGLAGES DE SCÈNE");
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
            entity_types: self.entity_types.clone(),
            motion: self.motion.clone(),
            appearance: Some(self.appearance.clone()),
            ray_partition: Some(self.ray_partition),
            face_fusion: Some(self.face_fusion),
            no_fusion: Some(presets::fusion::exceptions(&self.no_fusion).unwrap_or_default()),
            scene_preset: Some(self.scene_preset),
            map_quality: Some(self.map_quality),
            tile_workers: Some(self.tile_workers),
            y_bounds: parse_y_bounds(&self.min_y, &self.max_y).ok(),
            bounds: self.selected,
            block_bounds: self.viewport.block_bounds(),
        }
    }

    pub(super) fn apply_preset(&mut self, p: Preset) {
        self.cancel_center();
        self.progressive = false;
        self.filters = p.filters.unwrap_or_default();
        self.entity_types = p.entity_types;
        self.motion = p.motion;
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
            self.block_mode = p.block_bounds.is_some();
            self.set_selection(Some(bounds), p.block_bounds);
            if let Some(cells) = p.foreground {
                self.foreground_selection = Some((bounds, self.tile_side));
                self.foreground = cells.into_iter().collect();
            }
        }
    }

    fn preset_dialog(&mut self, ctx: &egui::Context) {
        let mut open = self.preset_open;
        let mut apply = None;
        egui::Window::new("Préréglages Animatic Studio et MiEx").open(&mut open)
            .default_width(430.).show(ctx, |ui| {
                ui.label("Sauvegarde tes réglages ou importe un JSON Animatic Studio, MiEx ou settings.json d’un export USD.");
                ui.horizontal(|ui| {
                    if ui.button("Importer un JSON…").clicked()
                        && let Some(p) = FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                        match presets::load_all(&p) {
                            Ok(entries) => { self.preset_items = entries; self.preset_index = 0; }
                            Err(e) => { self.preset_items.clear(); self.notice = Notice::error(e); }
                        }
                    }
                    if ui.add_enabled(self.pending_center.is_none(), egui::Button::new("Enregistrer mes réglages…")).clicked()
                        && let Some(p) = FileDialog::new().add_filter("JSON", &["json"])
                            .set_file_name("Animatic Studio - Préréglage.json").save_file() {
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
                    if let Some([x,z,ex,ez])=item.loaded.preset.block_bounds {
                        ui.label(format!("Blocs X {x}…{ex} · Z {z}…{ez}"));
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
        let mut target = None;
        egui::Window::new("TP · rejoindre des coordonnées")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label("Coordonnées X Z en blocs, valeurs négatives acceptées.");
                let input = ui.text_edit_singleline(&mut self.goto_input);
                go = ui.button("Rejoindre").clicked()
                    || (input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                for (label, point) in [
                    ("Apparition du monde", &self.level_map.spawn),
                    ("Joueur local", &self.level_map.player),
                ] {
                    let Some(point) = point else { continue };
                    let index = self.dimensions.iter().position(|d| d.id == point.dimension);
                    let [x, z] = point.xz;
                    let title = format!("{label} · {} · {x}, {z}", point.dimension);
                    if ui
                        .add_enabled(index.is_some(), egui::Button::new(title))
                        .on_disabled_hover_text("Dimension absente de la sauvegarde ouverte.")
                        .on_hover_text(
                            "Déplace la carte. Changer de dimension efface le cadre et l’origine.",
                        )
                        .clicked()
                    {
                        target = index.map(|i| (i, x, z));
                    }
                }
            });
        if let Some((index, x, z)) = target {
            if index != self.active_dimension {
                self.set_dimension(index, ctx);
            }
            self.goto_input = format!("{x} {z}");
            go = true;
        }
        if go {
            self.goto();
            open = false;
        }
        self.tp_open = open;
        let mut advanced = self.advanced_open;
        egui::Window::new("Réglages avancés").open(&mut advanced).default_width(495.0).default_height(610.).vscroll(true)
            .show(ctx, |ui| {
                ui.heading("Carte");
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
                self.filters.show(ui,self.selected_blocks(),y, self.format!=Format::Obj && self.visual==Visual::Textured);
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
                ui.label(if self.block_mode {
                    "Quatre coordonnées de blocs. Le maximum est inclus."
                } else {
                    "Quatre coordonnées de chunks. Le maximum est inclus."
                });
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
                        match self.apply_bounds_input() {
                            Ok(()) => self.bounds_edit = false,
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

#[cfg(test)]
mod recovery_test;

impl eframe::App for Studio {
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.pump(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.workspace_ui(ui);
    }
}
impl Studio {
    pub(in crate::studio) fn workspace_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let project = if self.at_home {
            None
        } else {
            self.session
                .folder
                .as_deref()
                .or_else(|| self.desk.project.as_ref().map(|p| p.root.as_path()))
        };
        self.session.explorer.project(project, &ctx);
        self.session.explorer.standalone = self.session.folder.is_some();
        self.session_bar(ui);
        if !self.at_home && ctx.input(|i| i.viewport().close_requested()) {
            self.persist_scout();
        }
        if let Some(mut screening) = self.projection.take()
            && !self.at_home
            && self.session.folder.is_none()
            && self
                .desk
                .project
                .as_ref()
                .is_some_and(|p| screening.belongs_to(&p.root))
        {
            if !screening.show(ui, self.stage.render_state()) {
                self.projection = Some(screening);
            } else {
                ui.ctx().request_repaint();
            }
            return;
        }
        if self.at_home {
            self.landing(ui);
            return;
        }
        if self.session.folder.is_some() {
            self.session.explorer.panel(ui);
            if self.session.explorer.showing_file() {
                self.session.explorer.view(ui, false);
            } else {
                egui::CentralPanel::default().show(ui, |_| {});
            }
            return;
        }
        if self.stage.active() || self.session.explorer.showing_file() {
            if self.session.explorer.visible() || self.session.explorer.showing_file() {
                self.session.explorer.panel(ui);
            }
            if self.session.explorer.showing_file() {
                self.stage.pause_for_file();
                if let Some(model) = self.session.explorer.view(ui, self.stage.active()) {
                    self.stage.import_resource(model);
                }
                return;
            }
            self.at_home = self.stage.show(ui);
            return;
        }
        self.sector_window(&ctx);
        let project_root = self.desk.project.as_ref().map(|p| p.root.clone());
        super::theme::top(ui, project_root.as_deref(), |ui| self.toolbar(ui));
        egui::Panel::bottom("footer").show(ui, |ui| self.footer(ui));
        self.director(ui);
        self.session.explorer.panel(ui);
        if self.session.explorer.visible() && ui.ctx().content_rect().width() < 920. {
            self.desk.inspector = false;
        }
        if self.desk.inspector {
            egui::Panel::right("packs")
                .default_size(292.0)
                .min_size(254.0)
                .resizable(true)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong("Réglages d’export");
                        if super::theme::panel_close(ui) {
                            self.desk.inspector = false;
                        }
                    });
                    self.side(ui);
                });
        } else if self.world.is_some() && self.map_rail(ui, true) {
            self.desk.inspector = true;
            if ui.ctx().content_rect().width() < 920. {
                self.desk.open = false;
                if self.session.explorer.visible() {
                    self.session.explorer.toggle();
                }
            }
        }
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("CARTE   /   XZ")
                        .monospace()
                        .strong()
                        .color(super::theme::accent(ui)),
                )
                .on_hover_text("Gauche · Sélectionner\nDroit · Déplacer\nCtrl + clic · Exclure");
                if self.map_paused && ui.button("Reprendre le chargement").clicked() {
                    self.set_map_paused(false, &ctx);
                }
                if self.show_grid && self.world.is_some() {
                    let step = self.viewport.grid_step();
                    ui.small(format!("Grille : {} chunk(s)", step));
                }
            });
            if self.world.is_some() {
                let project = self
                    .desk
                    .project
                    .as_ref()
                    .filter(|p| self.world_root.as_ref() == Some(&p.binding.world));
                let dim = self
                    .dimensions
                    .get(self.active_dimension)
                    .map(|d| d.id.as_str());
                let bounds = self.selected_blocks();
                if self.desk.relief.controls(ui, project, dim, bounds) {
                    self.desk.welt_open = true;
                }
                if let Some(issue) = &self.tile_issue {
                    ui.colored_label(WARN, issue);
                }
                let fg_frame = self.selected.map(|bounds| (bounds, self.tile_side));
                if self.foreground_selection != fg_frame {
                    self.foreground_selection = fg_frame;
                    self.foreground.clear();
                }
                self.viewport
                    .set_volumes(&self.filters.boxes, self.filters.inside);
                self.viewport.set_foreground_overlay(
                    self.tile_side,
                    self.editing_fg,
                    &self.foreground,
                );
                let before = self.selected_blocks();
                if let Some([x, z]) = self.viewport.show(ui, &mut self.selected)
                    && let Some(bounds @ [min_x, min_z, _, _]) = self.selected
                {
                    let side = i32::from(self.tile_side);
                    let key = ((x - min_x).div_euclid(side), (z - min_z).div_euclid(side));
                    if ui.input(|i| i.modifiers.ctrl) {
                        if let Err(e) = self.filters.toggle_sector(bounds, side, key) {
                            self.notice = Notice::error(e);
                        }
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
                if let Some(action) = self.viewport.take_geography()
                    && let Some(dim) = self.dimensions.get(self.active_dimension)
                {
                    let bounds = self.selected_blocks();
                    self.desk.edit_geography(&dim.id, bounds, action);
                }
                if before != self.selected_blocks() {
                    self.cancel_center();
                }
                if self.foreground_selection != self.selected.map(|bounds| (bounds, self.tile_side))
                {
                    self.foreground.clear();
                    self.foreground_selection =
                        self.selected.map(|bounds| (bounds, self.tile_side));
                }
            } else {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.38).max(0.));
                    ui.label(
                        egui::RichText::new("Animatic Studio")
                            .monospace()
                            .size(22.)
                            .color(super::theme::accent(ui)),
                    );
                    if self.world_loading {
                        ui.spinner();
                        ui.label("Index des régions en cours…");
                        return;
                    }
                    ui.add_space(8.);
                    if ui
                        .add_sized([220., 28.], egui::Button::new("Ouvrir un monde Java…"))
                        .clicked()
                        && let Some(path) = FileDialog::new()
                            .set_title("Monde Java ou dossier region")
                            .pick_folder()
                    {
                        self.open_map(path, &ctx)
                    }
                    if ui
                        .add_sized([220., 28.], egui::Button::new("Reprendre un projet…"))
                        .clicked()
                        && let Some(path) = FileDialog::new()
                            .set_title("Projet Animatic Studio de confiance")
                            .pick_folder()
                    {
                        self.args.project = Some(path)
                    }
                    if ui.button("Bibliothèque de mondes").clicked() {
                        self.library.open();
                    }
                });
            }
        });
        if let Some(path) = self.library.show(&ctx) {
            self.open_map(path, &ctx);
        }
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
                .and_then(|id| self.palette_colors.blocks.get(id).map(|rgb| (id, rgb)));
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
                        "overview": smoke.overview, "backend": "eframe-wgpu", "window_frame_drawn": true,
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
