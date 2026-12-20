//! Export dialog, routing, and Blender launch; no terrain work runs on the UI thread.
use crate::{
    ExportRequest, Format, JobResult, Notice, Studio, TEXTURED_SINGLE_TARGET, Visual, count_chunks,
    parse_y_bounds,
};
use eframe::egui;
use rfd::FileDialog;

impl Studio {
    pub(super) fn begin_export(&mut self, ctx: &egui::Context) {
        if self.exporting {
            return;
        }
        let (Some(world), Some(bounds), Some(tools)) =
            (self.world.clone(), self.selected, self.tools.clone())
        else {
            return;
        };
        let y_bounds = if self.crop_y {
            match parse_y_bounds(&self.min_y, &self.max_y) {
                Ok(y) => Some(y),
                Err(err) => {
                    self.notice = Notice::error(err);
                    return;
                }
            }
        } else {
            None
        };
        let textured = self.format != Format::Obj && self.visual == Visual::Textured;
        if self.filters.origin.is_some() && self.format != Format::Blend {
            self.notice = Notice::error(
                "L’origine personnalisée exige la sortie Blender (.blend). Désactive-la pour les autres formats.",
            );
            return;
        }
        let compact = crate::compact::enabled(self.format, textured, self.compact);
        let exceptions = if compact {
            match crate::presets::fusion::exceptions(&self.no_fusion) {
                Ok(list) => list,
                Err(message) => {
                    self.notice = Notice::error(message);
                    return;
                }
            }
        } else {
            Vec::new()
        };
        if compact
            && self.focus
            && (self.foreground.is_empty()
                || self.foreground_selection != Some((bounds, self.tile_side)))
        {
            self.notice = Notice::error("Marque au moins un secteur avec Éditer FG.");
            return;
        }
        if compact && count_chunks(bounds) > geonexis::blocks::compact::MAX_CHUNKS {
            self.notice = Notice::error(
                "Maximum de 6 144 chunks par scène compacte. Choisis Blender par secteurs ou un cadre plus petit.",
            );
            return;
        }
        let format = if !compact
            && self.format == Format::Blend
            && (self.filters.origin.is_some()
                || (textured && count_chunks(bounds) > TEXTURED_SINGLE_TARGET)
                || (!self.foreground.is_empty()
                    && self.foreground_selection == Some((bounds, self.tile_side))))
        {
            Format::Tiled
        } else {
            self.format
        };
        let auto_tiled = format == Format::Tiled && self.format != Format::Tiled;
        if textured && self.assets.is_none() {
            self.notice = Notice::error(
                "Pour les textures Minecraft, choisis le JAR client de ta version dans Packs de ressources. Geonexis n’exporte pas en proxy à la place.",
            );
            return;
        }
        if self.format != Format::Obj
            && (tools.blender.is_none() || (!compact && tools.python.is_none()))
        {
            self.notice = Notice::error(if compact {
                "Pour la scène compacte, indique Blender dans Outils."
            } else {
                "Pour le .blend classique, indique Blender et Python dans Outils."
            });
            return;
        }
        let estimate = compact.then(|| self.compact_estimate()).flatten();
        if (count_chunks(bounds) > 1024 || estimate.as_ref().is_some_and(|e| e.warning().is_some()))
            && rfd::MessageDialog::new()
                .set_title("Export étendu")
                .set_description(estimate.map_or_else(
                    || format!("{} chunks sélectionnés. L’export peut durer longtemps et produire un fichier volumineux.", count_chunks(bounds)),
                    |e| format!("{}\n{}", e.summary(), e.warning().unwrap_or_default())))
                .set_level(rfd::MessageLevel::Warning)
                .set_buttons(rfd::MessageButtons::OkCancel)
                .show() != rfd::MessageDialogResult::Ok {
            return;
        }
        let rules = match self.filters.encode(textured) {
            Ok(raw) => raw,
            Err(e) => {
                self.notice = Notice::error(e);
                self.advanced_open = true;
                return;
            }
        };
        let (ext, file) = match self.format {
            Format::Blend => ("blend", "Geonexis.blend"),
            Format::Obj => ("obj", "Geonexis.obj"),
            Format::Tiled => ("secteurs Blender", "Geonexis-Secteurs"),
        };
        let dialog = FileDialog::new().set_file_name(file);
        let dialog = if self.format == Format::Tiled {
            dialog.set_title("Saisir le nom d’un nouveau dossier d’export")
        } else {
            dialog
                .set_title("Enregistrer un nouvel export")
                .add_filter(ext, &[ext])
        };
        let Some(out) = dialog.save_file() else {
            return;
        };
        let out = if self.format != Format::Tiled && out.extension().is_none() {
            out.with_extension(ext)
        } else {
            out
        };
        let foreground: Vec<_> = if self.foreground_selection == Some((bounds, self.tile_side)) {
            self.foreground.iter().copied().collect()
        } else {
            Vec::new()
        };
        let request = ExportRequest {
            world,
            out,
            bounds,
            y_bounds,
            merge_faces: self.merge_faces,
            rules,
            origin: self.filters.origin,
            scene_preset: self.scene_preset,
            assets: if textured { self.assets.clone() } else { None },
            packs: if textured {
                self.first_wins_packs.iter().rev().cloned().collect()
            } else {
                Vec::new()
            },
        };
        let options = crate::compact::Options {
            instances: self.instances,
            dense: self.dense && self.instances,
            focus: self.focus,
            appearance: self.appearance.clone(),
            ray_partition: self.ray_partition,
            disable_fusion: !self.face_fusion,
            exceptions,
        };
        let progress = if compact {
            match crate::compact::Progress::in_folder(
                self.work_dir.clone(),
                self.tile_side == 8 && self.focus && self.progressive,
            ) {
                Ok(p) => Some(p),
                Err(e) => {
                    self.notice = Notice::error(e);
                    return;
                }
            }
        } else {
            None
        };
        self.compact_progress = progress.clone();
        self.exporting = true;
        self.notice = Notice::new(if compact {
            "Scène compacte en cours · calcul Rust et création du .blend".into()
        } else if auto_tiled {
            "Préparation des secteurs et assemblage du .blend en cours".into()
        } else {
            format!("Export {ext} en cours · navigation disponible")
        });
        let tx = self.tx.clone();
        let repaint = ctx.clone();
        let tile_side = self.tile_side;
        let tile_workers = self.tile_workers;
        std::thread::spawn(move || {
            let result = match format {
                Format::Obj => JobResult::Obj(tools.export_obj(&request), request.out),
                Format::Blend if compact => JobResult::Blend(tools.export_compact(
                    &request,
                    tile_side,
                    &foreground,
                    options,
                    progress.as_deref().expect("compact export progress"),
                )),
                Format::Blend => JobResult::Blend(tools.export(&request)),
                Format::Tiled if auto_tiled => {
                    tools.export_single_tiled(&request, tile_side, tile_workers, &foreground)
                }
                Format::Tiled => JobResult::Tiled(tools.export_tiled(
                    &request,
                    tile_side,
                    tile_workers,
                    &foreground,
                )),
            };
            let _ = tx.send(result);
            repaint.request_repaint();
        });
    }

    pub(super) fn open_blend(&mut self) {
        if let (Some(tools), Some(scene)) = (&self.tools, &self.last_blend) {
            let path = &scene.blend;
            self.notice = match tools.open_blender(path) {
                Ok(()) => Notice::new(format!("Blender lancé pour ouvrir {}", path.display())),
                Err(err) => Notice::error(err),
            };
        }
    }
}
