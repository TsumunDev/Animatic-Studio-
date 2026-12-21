//! Export dialog, routing, and Blender launch; no terrain work runs on the UI thread.
use crate::{
    ExportRequest, Format, JobResult, Notice, Studio, TEXTURED_SINGLE_TARGET, Visual, count_chunks,
    parse_y_bounds,
};
use eframe::egui;
use rfd::FileDialog;

struct DirectExport {
    bounds: [i32; 4],
    textured: bool,
    compact: bool,
    y_bounds: Option<[i32; 2]>,
    block_bounds: Option<[i32; 4]>,
}

impl Studio {
    pub(super) fn usd_controls(&mut self, ui: &mut egui::Ui) {
        ui.collapsing("Échanges USD",|ui|{
            ui.small("Convertir un .blend compact autonome. Ouvre scene.usdc ou les variantes de composition dans shot.usda. Garde les textures et settings.json pour Préréglages.");
            ui.add_enabled_ui(!self.exporting,|ui|{
                ui.checkbox(&mut self.usd_animation,"Exporter l’animation · 600 images maximum");
                ui.checkbox(&mut self.usd_materialx,"Ajouter les matériaux MaterialX");
                if ui.button("Convertir un .blend en USD…").clicked()
                    && let Some(source)=FileDialog::new().add_filter("Blender",&["blend"]).pick_file()
                    && let Some(parent)=FileDialog::new().set_title("Dossier parent de la nouvelle scène USD").pick_folder(){
                    self.begin_usd(ui.ctx(),source,parent);
                }
            });
        });
    }
    pub(super) fn begin_usd(
        &mut self,
        ctx: &egui::Context,
        source: std::path::PathBuf,
        parent: std::path::PathBuf,
    ) {
        if self.exporting {
            return;
        }
        let Some(tools) = self.tools.clone() else {
            self.notice = Notice::error("Vérifie les outils.");
            return;
        };
        let world = self.world_root.clone();
        let (tx, repaint, animated) = (self.tx.clone(), ctx.clone(), self.usd_animation);
        let materialx = self.usd_materialx;
        self.exporting = true;
        self.notice = Notice::new("Conversion USD et contrôle des textures en cours…");
        std::thread::spawn(move || {
            let result = tools.export_usd(&source, &parent, world.as_deref(), animated, materialx);
            let _ = tx.send(JobResult::Usd(result));
            repaint.request_repaint();
        });
    }

    pub(super) fn export_blocker(&self) -> Option<String> {
        self.direct_export_plan().err()
    }

    fn direct_export_plan(&self) -> Result<DirectExport, String> {
        if self.exporting {
            return Err("Export en cours.".into());
        }
        if self.world_loading {
            return Err("Indexation du monde en cours…".into());
        }
        let tools = self
            .tools
            .as_ref()
            .ok_or("Vérifie le moteur dans Outils.")?;
        if self.world.is_none() {
            return Err("Ouvre un monde Java.".into());
        }
        let bounds = self
            .selected
            .ok_or("Trace un cadre avec le bouton gauche.")?;
        let textured = self.format != Format::Obj && self.visual == Visual::Textured;
        let compact = crate::compact::enabled(self.format, textured, self.compact);
        let y_bounds = self
            .crop_y
            .then(|| parse_y_bounds(&self.min_y, &self.max_y))
            .transpose()?;
        if self.filters.origin.is_some() && self.format != Format::Blend {
            return Err("Choisis .blend ou rétablis l’origine du chunk dans Sélection.".into());
        }
        let block_bounds = self.export_crop(bounds, compact)?;
        if compact && count_chunks(bounds) > animatic_studio_engine::blocks::compact::MAX_CHUNKS {
            return Err("Au-delà de 6 144 chunks, réduis le cadre ou choisis Secteurs.".into());
        }
        if compact
            && self.focus
            && (self.foreground.is_empty()
                || self.foreground_selection != Some((bounds, self.tile_side)))
        {
            return Err("Sélection → Marquer le premier plan, puis clique sur un secteur. Sinon, désactive le premier plan dans Scène Blender.".into());
        }
        if textured && self.assets.is_none() {
            return Err(match &self.world_version {
                Some(version) => format!("Dans Client et packs, choisis le JAR client {version} ou un dossier d’assets."),
                None => "Version inconnue. Dans Client et packs, choisis le JAR client du monde ou un dossier d’assets.".into(),
            });
        }
        if self.format != Format::Obj {
            if tools.blender.is_none() {
                return Err("Indique Blender dans Outils.".into());
            }
            if !compact && tools.python.is_none() {
                return Err("Indique Python dans Outils pour ce mode Blender.".into());
            }
        }
        Ok(DirectExport {
            bounds,
            textured,
            compact,
            y_bounds,
            block_bounds,
        })
    }

    pub(super) fn begin_export(&mut self, ctx: &egui::Context) {
        self.export_with_destination(ctx, |dialog| dialog.save_file());
    }

    pub(super) fn export_with_destination(
        &mut self,
        ctx: &egui::Context,
        choose: impl FnOnce(FileDialog) -> Option<std::path::PathBuf>,
    ) {
        let DirectExport {
            bounds,
            textured,
            compact,
            y_bounds,
            block_bounds,
        } = match self.direct_export_plan() {
            Ok(plan) => plan,
            Err(error) => {
                self.notice = Notice::error(error);
                return;
            }
        };
        let (Some(world), Some(tools)) = (self.world.clone(), self.tools.clone()) else {
            return;
        };
        if compact && let Err(e) = self.motion.validate(&self.entity_types, &self.appearance) {
            self.notice = Notice::error(e);
            return;
        }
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
        let estimate = compact.then(|| self.compact_estimate()).flatten();
        if (count_chunks(bounds) > 1024 || estimate.as_ref().is_some_and(|e| e.warning().is_some()))
            && rfd::MessageDialog::new()
                .set_title("Export étendu")
                .set_description(format!("{} chunks sélectionnés. L’export peut durer longtemps et produire un fichier volumineux. Continuer ?", count_chunks(bounds)))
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
            Format::Blend => ("blend", "Animatic Studio.blend"),
            Format::Obj => ("obj", "Animatic Studio.obj"),
            Format::Tiled => ("secteurs Blender", "Animatic Studio - Secteurs"),
        };
        let dialog = FileDialog::new().set_file_name(file);
        let dialog = if self.format == Format::Tiled {
            dialog.set_title("Saisir le nom d’un nouveau dossier d’export")
        } else {
            dialog
                .set_title("Enregistrer un nouvel export")
                .add_filter(ext, &[ext])
        };
        let Some(out) = choose(dialog) else {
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
            block_bounds,
            instances: self.instances,
            dense: self.dense && self.instances,
            focus: self.focus,
            entity_types: self.entity_types.clone(),
            motion: self.motion.clone(),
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
