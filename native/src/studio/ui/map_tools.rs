//! Map tools grouped by the action they change.
use super::{FileDialog, Format, Studio, egui};
use crate::display_name;

impl Studio {
    pub(in crate::studio) fn return_to_home(&mut self) {
        if self.desk.project.is_none()
            && self.create_at.is_none()
            && let Some(path) = self.world_root.as_deref()
            && let Some(dim) = self.dimensions.get(self.active_dimension)
            && dim.chunk_count > 0
        {
            self.home
                .return_from_world(path, self.world_version.as_deref(), dim.chunk_count);
            self.persist_scout();
        }
        self.at_home = true;
    }

    pub(in crate::studio) fn toolbar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let idle = !self.world_loading && !self.desk.busy() && !self.exporting;
        if ui
            .add_enabled(
                idle,
                egui::Button::new(crate::studio::theme::label(ui.ctx(), "Projets", "Projects")),
            )
            .clicked()
        {
            self.return_to_home();
        }
        let ready = idle && self.world.is_some();
        if ui
            .add_enabled(
                ready,
                egui::Button::new(crate::studio::theme::label(
                    ui.ctx(),
                    "Plateau 3D",
                    "3D stage",
                ))
                .fill(ui.visuals().selection.bg_fill),
            )
            .on_disabled_hover_text("Ouvre un monde Java et attends la fin de la lecture.")
            .clicked()
        {
            self.request_stage();
        }
        let keys = !ctx.egui_wants_keyboard_input()
            && ctx.memory(|m| m.top_modal_layer().is_none())
            && !egui::Popup::is_any_open(&ctx);
        let places_key = crate::studio::theme::key(&ctx, egui::Key::F6);
        let export_key = crate::studio::theme::key(&ctx, egui::Key::F7);
        let narrow = ctx.content_rect().width() < 920.;
        if ui
            .selectable_label(
                self.desk.open
                    && !self.session.explorer.visible()
                    && !(narrow && self.desk.inspector),
                if narrow {
                    crate::studio::theme::label(ui.ctx(), "Lieux", "Places")
                } else {
                    crate::studio::theme::label(ui.ctx(), "Lieux et prises", "Places and takes")
                },
            )
            .on_hover_text(format!(
                "Afficher ou masquer le repérage · {}",
                crate::studio::theme::key_label(&ctx, egui::Key::F6)
            ))
            .clicked()
            || keys && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, places_key))
        {
            if self.session.explorer.visible() {
                self.session.explorer.toggle();
                self.desk.open = true;
            } else {
                self.desk.open = !self.desk.open || narrow && self.desk.inspector;
            }
            if narrow {
                self.desk.inspector = false;
            }
        }
        if ui
            .selectable_label(
                self.desk.inspector,
                if narrow {
                    "Réglages"
                } else {
                    "Réglages d’export"
                },
            )
            .on_hover_text(format!(
                "Afficher ou masquer les réglages · {}",
                crate::studio::theme::key_label(&ctx, egui::Key::F7)
            ))
            .clicked()
            || keys && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, export_key))
        {
            self.desk.inspector = !self.desk.inspector;
            if narrow && self.desk.inspector && self.session.explorer.visible() {
                self.session.explorer.toggle();
            }
        }
        ui.separator();
        ui.menu_button("Monde", |ui| self.world_menu(ui, &ctx));
        ui.add_enabled_ui(self.world.is_some(), |ui| {
            ui.menu_button("Vue", |ui| self.map_view_menu(ui, &ctx));
            ui.menu_button("Sélection", |ui| self.map_selection_menu(ui));
        });
        ui.menu_button("Export", |ui| self.export_menu(ui));
        ui.menu_button("Outils", |ui| self.tools_menu(ui, &ctx));
        if let Some(path) = &self.world_root {
            ui.add(egui::Label::new(display_name(path)).truncate())
                .on_hover_text(path.display().to_string());
        }
    }

    fn world_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui.button("Ouvrir un monde Java…").clicked() {
            ui.close();
            if let Some(path) = FileDialog::new()
                .set_title("Ouvrir un monde Java ou un dossier region")
                .pick_folder()
            {
                self.open_map(path, ctx);
            }
        }
        if ui.button("Bibliothèque des mondes…").clicked() {
            self.library.open();
            ui.close();
        }
        if !self.dimensions.is_empty() {
            ui.separator();
            ui.label("Dimension");
            let mut index = self.active_dimension;
            for (i, d) in self.dimensions.iter().enumerate() {
                ui.selectable_value(&mut index, i, &d.id);
            }
            if index != self.active_dimension {
                self.set_dimension(index, ctx);
                ui.close();
            }
        }
    }

    fn map_view_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui.button("Aller à des coordonnées…").clicked() {
            self.tp_open = true;
            ui.close();
        }
        if ui.button("Cadrer toute la dimension").clicked() {
            self.viewport.fit_world();
            ui.close();
        }
        if let Some(bounds) = self.selected
            && ui.button("Cadrer la sélection").clicked()
        {
            self.viewport.fit_selection(bounds);
            ui.close();
        }
        ui.horizontal(|ui| {
            if ui.button("−").on_hover_text("Zoom arrière").clicked() {
                self.viewport.zoom_by(-1.0);
            }
            if ui.button("+").on_hover_text("Zoom avant").clicked() {
                self.viewport.zoom_by(1.0);
            }
            if ui.button("1 pixel par bloc").clicked() {
                self.viewport.pixel_zoom(ctx.pixels_per_point());
            }
        });
        ui.separator();
        let old_mode = if self.biome_view {
            1
        } else if self.viewport.elevation() {
            2
        } else {
            0
        };
        let mut mode = old_mode;
        for (i, label) in ["Terrain", "Biomes", "Altitude"].into_iter().enumerate() {
            ui.selectable_value(&mut mode, i, label);
        }
        if mode != old_mode {
            self.biome_view = mode == 1;
            self.viewport.set_biome_view(self.biome_view);
            self.viewport.set_elevation(mode == 2);
            ui.close();
        }
        if ui
            .checkbox(&mut self.show_grid, "Grille des chunks")
            .changed()
        {
            self.viewport.set_grid(self.show_grid);
        }
        let label = if self.map_paused {
            "Reprendre le chargement"
        } else {
            "Suspendre le chargement"
        };
        if ui.button(label).clicked() {
            self.set_map_paused(!self.map_paused, ctx);
            ui.close();
        }
    }

    fn map_selection_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button("Bornes précises…").clicked() {
            let visible = self.viewport.visible_bounds();
            let bounds = if self.block_mode {
                self.selected_blocks()
                    .unwrap_or_else(|| crate::studio::selection::whole_chunks(visible))
            } else {
                self.selected.unwrap_or(visible)
            };
            self.bounds_input = bounds.map(|n| n.to_string());
            self.bounds_error = None;
            self.bounds_edit = true;
            ui.close();
        }
        if let Some(dim) = self.dimensions.get(self.active_dimension)
            && ui.button("Sélectionner toute la dimension").clicked()
        {
            self.set_selection(dim.chunk_bounds, None);
            ui.close();
        }
        if ui
            .add_enabled(self.selected.is_some(), egui::Button::selectable(self.editing_fg, "Marquer le premier plan"))
            .on_hover_text("Clique sur les secteurs du cadre pour les marquer. Sans marquage, tous sont au premier plan.")
            .clicked()
        {
            self.editing_fg = !self.editing_fg;
            if self.editing_fg && self.format == Format::Obj {
                self.format = Format::Blend;
            }
            ui.close();
        }
    }

    fn export_menu(&mut self, ui: &mut egui::Ui) {
        self.export_button(ui);
        if let Some(reason) = self.export_blocker() {
            ui.colored_label(super::WARN, reason);
        }
        ui.separator();
        ui.label("Format");
        for (format, label) in [
            (Format::Blend, "Blender (.blend)"),
            (Format::Obj, "OBJ"),
            (Format::Tiled, "Blender par secteurs"),
        ] {
            ui.selectable_value(&mut self.format, format, label);
        }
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
        ui.separator();
        if ui
            .checkbox(&mut self.desk.inspector, "Afficher l’inspecteur d’export")
            .changed()
        {
            ui.close();
        }
        let filters = if self.filters == Default::default() {
            "Réglages avancés…"
        } else {
            "Réglages · filtres actifs"
        };
        if ui.button(filters).clicked() {
            self.advanced_open = true;
            ui.close();
        }
    }

    fn tools_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.checkbox(&mut self.desk.welt_open, "Panneau Welt");
        ui.separator();
        let mut changed = false;
        for (name, destination) in [
            ("Moteur Animatic Studio…", &mut self.args.engine),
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
            self.discover(ctx);
            ui.close();
        }
        if let Some(t) = &self.tools {
            ui.label(format!("Moteur · {}", display_name(&t.engine)))
                .on_hover_text(t.engine.display().to_string());
        }
    }
}
