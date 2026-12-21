//! Region snapshots store data only. Rebind the current world and packs
//! explicitly at launch, never open paths supplied by a preset.
mod layout;
use crate::{
    ExportRequest, Format, JobResult, Notice, Preset, Studio, Visual,
    compact::{Options, Progress},
    count_chunks, presets,
};
use eframe::egui;
use rfd::FileDialog;
use std::path::{Path, PathBuf};

pub(crate) struct Job {
    pub(crate) request: ExportRequest,
    pub(crate) side: u8,
    pub(crate) foreground: Vec<(i32, i32)>,
    pub(crate) options: Options,
}

pub(crate) fn compact_settings(preset: &Preset) -> Result<([i32; 4], u8), String> {
    presets::validate(preset)?;
    if preset.format != Some(Format::Blend)
        || preset.visual != Some(Visual::Textured)
        || preset.compact != Some(true)
    {
        return Err("Applique le préréglage puis ajoute-le comme scène compacte texturée.".into());
    }
    let bounds = preset.bounds.ok_or("Cadre de région absent.")?;
    let side = preset.tile_side.ok_or("Taille de secteur absente.")?;
    if count_chunks(bounds) > animatic_studio_engine::blocks::compact::MAX_CHUNKS {
        return Err("Limite de 6 144 chunks dépassée. Réduis le cadre.".into());
    }
    if preset.focus == Some(true) && preset.foreground.as_ref().is_none_or(Vec::is_empty) {
        return Err("Marque un premier plan avec Éditer FG.".into());
    }
    if preset.crop_y == Some(true) && preset.y_bounds.is_none() {
        return Err("Coupe Y invalide.".into());
    }
    Ok((bounds, side))
}

pub(crate) fn plan_one(
    p: &Preset,
    world: &Path,
    assets: &Path,
    packs: &[PathBuf],
    out: PathBuf,
    shared_origin: Option<[i32; 3]>,
) -> Result<Job, String> {
    let (bounds, side) = compact_settings(p)?;
    let filters = p.filters.clone().unwrap_or_default();
    let instances = p.instances.unwrap_or(true);
    Ok(Job {
        request: ExportRequest {
            world: world.into(),
            assets: Some(assets.into()),
            out,
            packs: packs.iter().rev().cloned().collect(),
            bounds,
            y_bounds: p.y_bounds.filter(|_| p.crop_y == Some(true)),
            merge_faces: p.merge_faces.unwrap_or(true),
            rules: filters.encode(true)?,
            origin: shared_origin.or(filters.origin),
            scene_preset: p.scene_preset.unwrap_or_default(),
        },
        side,
        foreground: p.foreground.clone().unwrap_or_default(),
        options: Options {
            block_bounds: p.block_bounds,
            instances,
            focus: p.focus.unwrap_or(false),
            entity_types: p.entity_types.clone(),
            motion: p.motion.clone(),
            dense: instances && p.dense.unwrap_or(false),
            appearance: p.appearance.clone().unwrap_or_default(),
            ray_partition: p.ray_partition.unwrap_or(false),
            disable_fusion: p.face_fusion == Some(false),
            exceptions: p.no_fusion.clone().unwrap_or_default(),
        },
    })
}

fn plan(
    list: &[Preset],
    world: &Path,
    assets: &Path,
    packs: &[PathBuf],
    folder: &Path,
    shared_origin: Option<[i32; 3]>,
) -> Result<Vec<Job>, String> {
    if !(1..=128).contains(&list.len()) {
        return Err("Choisis 1 à 128 régions.".into());
    }
    list.iter()
        .enumerate()
        .map(|(i, p)| {
            let out = folder.join(format!("Animatic Studio - {:03}.blend", i + 1));
            let job = plan_one(p, world, assets, packs, out.clone(), shared_origin)
                .map_err(|e| format!("Région {} · {e}", i + 1))?;
            if out.try_exists().map_err(|e| e.to_string())? {
                return Err(format!(
                    "{} existe déjà. Choisis un dossier neuf.",
                    out.display()
                ));
            }
            Ok(job)
        })
        .collect()
}

impl Studio {
    pub(super) fn region_controls(&mut self, ui: &mut egui::Ui) {
        ui.small("Un .blend par cadre, dans l’ordre de la liste. Chevauchements conservés. Monde, JAR et packs courants communs. Vérifie-les avant le lancement.");
        ui.add_enabled_ui(!self.exporting, |ui| self.region_list(ui));
    }

    fn region_list(&mut self, ui: &mut egui::Ui) {
        let add = egui::Button::new("Ajouter la sélection et ses réglages");
        if ui
            .add_enabled(
                self.regions.len() < 128 && self.pending_center.is_none(),
                add,
            )
            .clicked()
        {
            let snapshot = self.make_preset();
            let result = presets::fusion::exceptions(&self.no_fusion)
                .and_then(|_| presets::validate(&snapshot));
            if let Err(e) = result {
                self.notice = Notice::error(e);
            } else if snapshot.bounds.is_none()
                || snapshot.crop_y == Some(true) && snapshot.y_bounds.is_none()
            {
                self.notice = Notice::error("Vérifie le cadre et la coupe Y.");
            } else if snapshot.focus == Some(true)
                && snapshot.foreground.as_ref().is_none_or(Vec::is_empty)
            {
                self.notice = Notice::error("Marque le premier plan de cette région.");
            } else {
                self.regions.push(snapshot);
            }
        }
        let mut action = None;
        egui::ScrollArea::vertical()
            .id_salt("regions")
            .max_height(155.)
            .show(ui, |ui| {
                for (i, p) in self.regions.iter().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        if ui.small_button("Revoir").clicked() {
                            action = Some((i, false));
                        }
                        if ui.small_button("Retirer").clicked() {
                            action = Some((i, true));
                        }
                        if let Some([x, z, a, b]) = p.block_bounds {
                            ui.label(format!("{} · blocs {x},{z} → {a},{b}", i + 1));
                        } else if let Some([x, z, a, b]) = p.bounds {
                            ui.label(format!("{} · {x},{z} → {a},{b}", i + 1));
                        }
                        if !p.entity_types.is_empty() {
                            let mode = if p.motion.visible {
                                "Modèles"
                            } else {
                                "Repères"
                            };
                            ui.small(format!("{mode} · {} types", p.entity_types.len()))
                                .on_hover_text(p.entity_types.join(", "));
                        }
                    });
                }
            });
        if let Some((i, remove)) = action {
            if remove {
                self.regions.remove(i);
            } else {
                self.apply_preset(self.regions[i].clone());
            }
        }
        if ui.button("Ajouter un lot JSON…").clicked()
            && let Some(file) = FileDialog::new().add_filter("JSON", &["json"]).pick_file()
        {
            match presets::load_all(&file) {
                Ok(items)
                    if items.len() + self.regions.len() <= 128
                        && items.iter().all(|v| {
                            v.loaded.warnings.is_empty()
                                && v.loaded.preset.compact == Some(true)
                                && v.loaded.preset.bounds.is_some()
                        }) =>
                {
                    self.regions
                        .extend(items.into_iter().map(|item| item.loaded.preset));
                }
                Ok(_) => {
                    self.notice = Notice::error(
                        "Lot incompatible ou trop grand. Pour MiEx, applique chaque région via Préréglages puis ajoute-la ici.",
                    )
                }
                Err(e) => self.notice = Notice::error(e),
            }
        }
        if self.regions.is_empty() {
            return;
        }
        if ui.button("Enregistrer le lot…").clicked()
            && let Some(path) = FileDialog::new().set_file_name("Regions.json").save_file()
        {
            let checked = path
                .parent()
                .and_then(|p| p.canonicalize().ok())
                .filter(|dir| !dir.ancestors().any(|p| p.join("level.dat").exists()))
                .filter(|dir| {
                    !self
                        .world_root
                        .as_ref()
                        .and_then(|p| p.canonicalize().ok())
                        .is_some_and(|root| dir.starts_with(root))
                });
            self.notice = match checked
                .ok_or_else(|| "Enregistre le lot hors de la sauvegarde.".to_string())
                .and_then(|_| presets::save_regions(&path, &self.regions))
            {
                Ok(()) => Notice::new("Régions enregistrées."),
                Err(e) => Notice::error(e),
            };
        }
        let total: u64 = self
            .regions
            .iter()
            .filter_map(|p| p.bounds)
            .map(count_chunks)
            .sum();
        let Some(review) = layout::review(&self.regions) else {
            ui.colored_label(
                crate::WARN,
                "Cadre ou coupe Y manquante. Revois les régions du lot.",
            );
            return;
        };
        if review.pairs > 0 {
            ui.collapsing(format!("Chevauchements · {} paires", review.pairs), |ui| {
                ui.small("Colonnes X/Z communes avant filtrage, avec hauteurs compatibles. Chaque fichier conserve sa partie commune.");
                for (left, right, columns) in review.details {
                    ui.small(format!("Régions {left} et {right} · {columns} colonnes"));
                }
                if review.pairs > 8 {
                    ui.small("Affichage limité aux huit premières paires.");
                }
            });
        }
        let mut launch = None;
        if let Some([x, y, z]) = review.shared_origin {
            ui.small(format!(
                "Origines différentes. Région 1 · X {x} · Y {y} · Z {z}"
            ));
            if ui.button("Exporter avec l’origine de la région 1…")
                .on_hover_text("Aligne les repères XYZ pour ce lot uniquement. Les cadres et les préréglages sont conservés.")
                .clicked() {
                launch = Some(review.shared_origin);
            }
        }
        if ui
            .button(format!(
                "Exporter {} régions · {total} chunks…",
                self.regions.len()
            ))
            .clicked()
        {
            launch = Some(None);
        }
        if let Some(origin) = launch
            && let Some(folder) = FileDialog::new()
                .set_title("Dossier de sortie des régions")
                .pick_folder()
            && let Err(e) = self.start_regions(ui.ctx(), folder, origin)
        {
            self.notice = Notice::error(e);
        }
    }

    fn start_regions(
        &mut self,
        ctx: &egui::Context,
        folder: PathBuf,
        origin: Option<[i32; 3]>,
    ) -> Result<(), String> {
        let tools = self.tools.clone().ok_or("Vérifie les outils.")?;
        let jobs = plan(
            &self.regions,
            self.world.as_deref().ok_or("Choisis un monde.")?,
            self.assets.as_deref().ok_or("Choisis le JAR.")?,
            &self.first_wins_packs,
            &folder,
            origin,
        )?;
        let progress = Progress::in_folder(self.work_dir.clone(), false)?;
        self.compact_progress = Some(progress.clone());
        self.exporting = true;
        self.notice =
            Notice::new("Export des régions en série · progression de la région courante");
        let (tx, repaint) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let result = run(&tools, &jobs, &progress).map(|()| (jobs.len(), folder));
            let _ = tx.send(JobResult::Regions(result));
            repaint.request_repaint();
        });
        Ok(())
    }
}

#[test]
fn independent_overlapping_regions_round_trip() {
    let a = Preset {
        format: Some(Format::Blend),
        visual: Some(Visual::Textured),
        compact: Some(true),
        tile_side: Some(8),
        bounds: Some([-2, -2, 1, 1]),
        block_bounds: Some([-25, -31, 18, 19]),
        entity_types: vec!["painting".into()],
        ..Default::default()
    };
    let b = Preset {
        tile_side: Some(2),
        crop_y: Some(true),
        y_bounds: Some([-64, 100]),
        entity_types: vec!["armor_stand".into(), "item_frame".into()],
        ray_partition: Some(true),
        ..a.clone()
    };
    let dir = std::env::temp_dir().join(format!(
        "gx-plan-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("regions.json");
    presets::save_regions(&file, &[a, b]).unwrap();
    let list: Vec<_> = presets::load_all(&file)
        .unwrap()
        .into_iter()
        .map(|v| v.loaded.preset)
        .collect();
    let run = || plan(&list, &dir, &dir, &[], &dir, None);
    let jobs = run().unwrap();
    assert_eq!((jobs[0].side, jobs[1].side), (8, 2));
    assert_eq!(jobs[1].options.block_bounds, Some([-25, -31, 18, 19]));
    assert_eq!(jobs[0].options.entity_types, ["painting"]);
    assert_eq!(jobs[1].options.entity_types, ["armor_stand", "item_frame"]);
    assert_ne!(jobs[0].request.out, jobs[1].request.out);
    assert_eq!(jobs[0].request.y_bounds, None);
    assert_eq!(jobs[1].request.y_bounds, Some([-64, 100]));
    assert!(jobs[1].options.ray_partition);
    std::fs::write(&jobs[1].request.out, b"old").unwrap();
    assert!(run().is_err());
    std::fs::remove_file(&jobs[1].request.out).unwrap();
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

fn run(tools: &crate::Tools, jobs: &[Job], progress: &Progress) -> Result<(), String> {
    for (i, j) in jobs.iter().enumerate() {
        if progress.cancelled() {
            return Err(format!("Lot arrêté après {i} régions."));
        }
        progress.begin_region();
        tools
            .export_compact(
                &j.request,
                j.side,
                &j.foreground,
                j.options.clone(),
                progress,
            )
            .map_err(|e| {
                format!(
                    "Région {} · {e} · {i} fichiers déjà créés conservés.",
                    i + 1
                )
            })?;
    }
    Ok(())
}

#[test]
#[ignore = "requires generate_entities.py, a fresh output directory, client and Blender"]
fn saved_entity_regions() {
    let path = |k: &str| PathBuf::from(std::env::var_os(k).unwrap());
    let tools = crate::Tools::discover(
        Some(path("GEONEXIS_BIN")),
        Some(path("BLENDER_BIN")),
        None,
        Some(path("GX_PIPELINE")),
    )
    .unwrap();
    let folder = path("GX_REGIONS");
    std::fs::create_dir(&folder).unwrap();
    let file =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/entity-regions.json");
    let list: Vec<_> = presets::load_all(&file)
        .unwrap()
        .into_iter()
        .map(|v| v.loaded.preset)
        .collect();
    let jobs = plan(
        &list,
        &path("GX_WORLD"),
        &path("GX_ASSETS"),
        &[],
        &folder,
        None,
    )
    .unwrap();
    assert_eq!(jobs.len(), 2);
    assert_eq!(layout::review(&list).unwrap().details, [(1, 2, 16)]);
    run(&tools, &jobs, &Progress::new().unwrap()).unwrap();
    assert!(
        plan(
            &list,
            &path("GX_WORLD"),
            &path("GX_ASSETS"),
            &[],
            &folder,
            None
        )
        .is_err()
    );
}

#[test]
#[ignore = "requires the closed Java 26.3 shore, client, Blender and a new folder"]
fn real_aligned_regions() {
    let path = |k: &str| PathBuf::from(std::env::var_os(k).unwrap());
    let tools = crate::Tools::discover(
        Some(path("GEONEXIS_BIN")),
        Some(path("BLENDER_BIN")),
        None,
        Some(path("GX_PIPELINE")),
    )
    .unwrap();
    let folder = path("GX_REGIONS");
    std::fs::create_dir(&folder).unwrap();
    let mut filters = crate::filters::Filters::default();
    filters.origin = Some([2191, 100, -512]);
    let a = Preset {
        format: Some(Format::Blend),
        visual: Some(Visual::Textured),
        compact: Some(true),
        tile_side: Some(2),
        bounds: Some([135, -34, 137, -32]),
        block_bounds: Some([2160, -544, 2193, -510]),
        filters: Some(filters),
        crop_y: Some(true),
        y_bounds: Some([-64, 319]),
        ..Default::default()
    };
    let b = Preset {
        tile_side: Some(1),
        bounds: Some([136, -33, 138, -31]),
        block_bounds: Some([2188, -515, 2223, -481]),
        filters: None,
        y_bounds: Some([-32, 240]),
        ..a.clone()
    };
    let file = folder.join("regions.json");
    presets::save_regions(&file, &[a, b]).unwrap();
    let list: Vec<_> = presets::load_all(&file)
        .unwrap()
        .into_iter()
        .map(|v| v.loaded.preset)
        .collect();
    let review = layout::review(&list).unwrap();
    assert_eq!(review.details, [(1, 2, 36)]);
    assert_eq!(review.shared_origin, Some([2191, 100, -512]));
    let jobs = |origin| {
        plan(
            &list,
            &path("GX_WORLD"),
            &path("GX_ASSETS"),
            &[],
            &folder,
            origin,
        )
        .unwrap()
    };
    let aligned = jobs(review.shared_origin);
    assert_eq!(aligned[1].request.origin, review.shared_origin);
    assert_eq!(jobs(None)[1].request.origin, None);
    run(&tools, &aligned, &Progress::new().unwrap()).unwrap();
}

#[test]
#[ignore = "uses the local 26.3 reference, a new output directory and Blender"]
fn real_regions() {
    let path = |k: &str| PathBuf::from(std::env::var_os(k).unwrap());
    let tools = crate::Tools::discover(
        Some(path("GEONEXIS_BIN")),
        Some(path("BLENDER_BIN")),
        None,
        Some(path("GX_PIPELINE")),
    )
    .unwrap();
    let folder = path("GX_REGIONS");
    std::fs::create_dir(&folder).unwrap();
    let mut filters = crate::filters::Filters::default();
    filters.origin = Some([2303, 185, -512]);
    let a = Preset {
        format: Some(Format::Blend),
        visual: Some(Visual::Textured),
        compact: Some(true),
        tile_side: Some(8),
        bounds: Some([128, -48, 143, -33]),
        dense: Some(true),
        filters: Some(filters),
        ..Default::default()
    };
    let b = Preset {
        ray_partition: Some(true),
        ..a.clone()
    };
    let jobs = plan(
        &[a, b],
        &path("GX_WORLD"),
        &path("GX_ASSETS"),
        &[],
        &folder,
        None,
    )
    .unwrap();
    run(&tools, &jobs, &Progress::new().unwrap()).unwrap();
    assert!(jobs.iter().all(|j| j.request.out.is_file()));
}
