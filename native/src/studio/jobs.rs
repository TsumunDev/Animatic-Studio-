//! Background world, terrain, and pack jobs; results are guarded by world revision.
use crate::{
    Duration, Instant, JobResult, Notice, PathBuf, PreviewJob, Studio, Tools, byte_size, far_future,
};
use eframe::egui;
use std::collections::BTreeMap;

impl Studio {
    pub(super) fn discover(&mut self, ctx: &egui::Context) {
        match Tools::discover(
            self.args.geonexis.clone(),
            self.args.blender.clone(),
            self.args.python.clone(),
            self.args.pipeline.clone(),
        ) {
            Ok(t) => {
                self.tools = Some(t);
                self.notice = Notice::new("Outils mis à jour.");
                self.desired = None;
                self.schedule_preview(ctx);
            }
            Err(e) => self.notice = Notice::error(e),
        }
    }

    pub(crate) fn use_world(&mut self, path: PathBuf, ctx: &egui::Context) {
        let Some(tools) = self.tools.clone() else {
            self.notice = Notice::error("Choisis le moteur Geonexis dans Outils.");
            return;
        };
        self.revision = self.revision.wrapping_add(1);
        let revision = self.revision;
        self.world = None;
        self.atlas = None;
        self.world_root = Some(path.clone());
        self.world_version = None;
        self.palette_blocks.clear();
        self.dimensions.clear();
        self.active_dimension = 0;
        self.viewport.set_overview(None, Vec::new());
        self.viewport.clear_preview();
        self.preview_cache.clear();
        self.tile_failed.clear();
        self.tile_issue = None;
        self.desired = None;
        self.preview_warning = None;
        self.selected = None;
        self.foreground.clear();
        self.editing_fg = false;
        self.goto_input = "0 0".into();
        self.notice = Notice::new(format!("Index des régions : {}", path.display()));
        self.world_loading = true;
        let tx = self.tx.clone();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let result = tools.world_info(&path);
            let _ = tx.send(JobResult::World(revision, result));
            repaint.request_repaint();
        });
    }

    pub(super) fn set_dimension(&mut self, index: usize, ctx: &egui::Context) {
        let Some(dim) = self.dimensions.get(index) else {
            return;
        };
        self.revision = self.revision.wrapping_add(1);
        self.active_dimension = index;
        self.filters.clear_regions();
        self.filters.origin = None;
        self.world = Some(dim.region_dir.clone());
        self.atlas = Some(std::sync::Arc::new(geonexis::terrain::Atlas::new(
            dim.region_dir.clone(),
        )));
        self.selected = None;
        self.foreground.clear();
        self.editing_fg = false;
        self.desired = None;
        self.preview_warning = None;
        self.viewport.clear_preview();
        self.preview_cache.clear();
        self.tile_failed.clear();
        self.tile_issue = None;
        self.viewport.go_to_chunk(0, 0);
        self.viewport
            .set_overview(dim.chunk_bounds, dim.regions.clone());
        self.viewport.fit_world();
        if let Some([x, z, ex, ez]) = dim.chunk_bounds {
            self.goto_input = format!("{} {}", (x + (ex - x) / 2) * 16, (z + (ez - z) / 2) * 16);
        } else {
            self.goto_input = "0 0".into();
        }
        self.notice = Notice::new(format!("{} · {} chunks indexés", dim.id, dim.chunk_count));
        self.schedule_preview(ctx);
    }

    pub(super) fn schedule_preview(&mut self, ctx: &egui::Context) {
        let Some(world) = &self.world else {
            return;
        };
        if self.world_loading {
            return;
        }
        let Some(bounds) = self.viewport.detail_bounds().filter(|_| !self.biome_view) else {
            self.desired = None;
            self.preview_warning = None;
            return;
        };
        let job = PreviewJob {
            world: world.clone(),
            revision: self.revision,
            bounds,
            step: self.viewport.detail_step(),
        };
        // Keep the current image until its padded edge actually enters the view.
        if self
            .desired
            .as_ref()
            .is_some_and(|prior| prior.step == job.step && self.viewport.covered(prior.bounds))
            && self.preview_warning.is_none()
        {
            return;
        }
        if self.desired.as_ref() != Some(&job) {
            if let Some((prior, raster)) =
                self.preview_cache.get(&job, self.viewport.visible_bounds())
            {
                self.viewport.display(raster);
                self.desired = Some(prior);
                self.preview_at = far_future();
                self.preview_warning = None;
                return;
            }
            self.desired = Some(job);
            self.preview_warning = None;
            let now = Instant::now();
            self.preview_at = self.preview_at.min(now + Duration::from_millis(16));
            ctx.request_repaint_after(self.preview_at.saturating_duration_since(now));
        }
    }

    pub(super) fn kick_terrain(&mut self, ctx: &egui::Context) {
        const WORKERS: usize = 2;
        if self.world_loading
            || (self.viewport.detailed() && !self.biome_view)
            || self.tile_running.len() >= WORKERS
        {
            return;
        }
        let Some(atlas) = self.atlas.clone() else {
            return;
        };
        let revision = self.revision;
        for key in self.viewport.terrain_requests() {
            if self.tile_running.len() >= WORKERS {
                break;
            }
            if self.tile_failed.contains(&key) || !self.tile_running.insert((revision, key)) {
                continue;
            }
            let tx = self.tx.clone();
            let repaint = ctx.clone();
            let atlas = atlas.clone();
            std::thread::spawn(move || {
                let r = crate::map::Prepared::read(&atlas, key);
                let _ = tx.send(JobResult::Terrain(revision, key, r));
                repaint.request_repaint();
            });
        }
    }

    fn gather_block_ids(&mut self, palette: &[String]) {
        for name in palette {
            if self.palette_blocks.len() >= 8192 {
                break;
            }
            self.palette_blocks.insert(name.clone());
        }
    }

    pub(super) fn kick_map_palette(&mut self, ctx: &egui::Context) {
        let sources = (
            self.assets.clone(),
            self.first_wins_packs.iter().rev().cloned().collect(),
        );
        if self.palette_source != sources {
            self.palette_source = sources;
            self.palette_revision = self.palette_revision.wrapping_add(1);
            self.palette_checked.clear();
            self.palette_colors.clear();
            self.palette_error = None;
            self.viewport.set_material_colors(BTreeMap::new());
        }
        if self.palette_running || self.palette_error.is_some() || self.biome_view {
            return;
        }
        let (Some(assets), Some(tools)) = (self.palette_source.0.clone(), self.tools.clone())
        else {
            return;
        };
        let names: Vec<_> = self
            .palette_blocks
            .difference(&self.palette_checked)
            .take(224)
            .cloned()
            .collect();
        if names.is_empty() {
            return;
        }
        let now = Instant::now();
        if now < self.palette_at {
            ctx.request_repaint_after(self.palette_at - now);
            return;
        }
        self.palette_running = true;
        self.palette_at = now + Duration::from_millis(100);
        self.palette_checked.extend(names.iter().cloned());
        let packs = self.palette_source.1.clone();
        let revision = self.palette_revision;
        let tx = self.tx.clone();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let r = tools.map_palette(&assets, &packs, &names);
            let _ = tx.send(JobResult::MapColors(revision, r));
            repaint.request_repaint();
        });
    }

    pub(super) fn pump(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                JobResult::World(revision, result) => {
                    if self.revision != revision {
                        continue;
                    }
                    self.world_loading = false;
                    match result {
                        Err(e) => {
                            self.world = None;
                            self.atlas = None;
                            self.notice = Notice::error(e);
                        }
                        Ok(info) => {
                            self.world_version = info.version_name;
                            if !self.assets_pinned {
                                self.assets = self
                                    .world_version
                                    .as_ref()
                                    .and_then(|v| {
                                        self.detected_clients
                                            .iter()
                                            .find(|(version, _)| version == v)
                                    })
                                    .map(|(_, path)| path.clone());
                            }
                            self.dimensions = info.dimensions;
                            let index = self
                                .dimensions
                                .iter()
                                .position(|d| d.id == "minecraft:overworld" && d.chunk_count > 0)
                                .or_else(|| self.dimensions.iter().position(|d| d.chunk_count > 0))
                                .unwrap_or(0);
                            self.set_dimension(index, ctx);
                        }
                    }
                }
                JobResult::Preview(job, result) => {
                    self.preview_running = false;
                    if Some(&job) == self.desired.as_ref() {
                        match result {
                            Ok(raster) => {
                                let preview = &raster.preview;
                                self.gather_block_ids(&preview.block_palette);
                                if let Some(smoke) = &mut self.smoke {
                                    smoke.preview = Some(serde_json::json!({
                                        "bounds": job.bounds,
                                        "step": preview.step,
                                        "populated_samples": preview.cells.iter().flatten()
                                            .filter(|cell| cell.is_some()).count(),
                                    }));
                                }
                                self.preview_cache.insert(job.clone(), raster.clone());
                                self.viewport.display(raster);
                            }
                            Err(err) => self.preview_warning = Some(err),
                        }
                    } else {
                        // An overlapping frame can follow a continuous drag, without
                        // replacing a newer cache hit or crossing a world revision.
                        if job.revision == self.revision
                            && self.desired.is_some()
                            && self.preview_at <= Instant::now() + Duration::from_secs(1)
                            && self.viewport.overlaps(job.bounds)
                            && let Ok(raster) = result
                        {
                            self.viewport.display(raster);
                        }
                        // Start the queued latest view even if the pointer has stopped.
                        self.preview_at = Instant::now();
                        continue;
                    }
                    // This view is handled; only new bounds or a retry should enqueue it.
                    self.preview_at = far_future();
                }
                JobResult::Terrain(revision, key, result) => {
                    self.tile_running.remove(&(revision, key));
                    if self.revision != revision {
                        continue;
                    }
                    match result {
                        Ok(tile) => {
                            self.gather_block_ids(&tile.block_palette);
                            if tile.unreadable_chunks > 0 || tile.invalid_regions > 0 {
                                self.tile_issue = Some("Certains chunks n’ont pas pu être décodés : format ancien, compression inconnue ou fichier incomplet.".into());
                            } else if tile.sampling_limited_cells > 0 && self.tile_issue.is_none() {
                                self.tile_issue = Some("Aperçu très éloigné : des détails clairsemés apparaîtront en zoomant.".into());
                            }
                            self.viewport.insert_prepared(key, *tile);
                        }
                        Err(e) => {
                            if self.tile_failed.len() == 128 {
                                self.tile_failed.pop_front();
                            }
                            self.tile_failed.push_back(key);
                            self.tile_issue = Some(e.lines().next().unwrap_or(&e).into());
                        }
                    }
                }
                JobResult::MapColors(revision, result) => {
                    self.palette_running = false;
                    if revision != self.palette_revision {
                        continue;
                    }
                    match result {
                        Ok(colors) => {
                            let old_len = self.palette_colors.len();
                            self.palette_colors.extend(colors);
                            if self.palette_colors.len() != old_len {
                                self.viewport
                                    .set_material_colors(self.palette_colors.clone());
                            }
                        }
                        Err(e) => {
                            self.palette_error = Some(e.lines().next().unwrap_or(&e).into());
                        }
                    }
                }
                JobResult::Obj(result, out) => {
                    self.exporting = false;
                    self.notice = match result {
                        Ok(stats) => {
                            let vertices = stats
                                .vertices
                                .map_or(String::new(), |n| format!(" · {n} sommets"));
                            Notice::new(format!(
                                "OBJ créé · {} quads{vertices} · {} — {}",
                                stats.quads,
                                byte_size(stats.bytes),
                                out.display()
                            ))
                        }
                        Err(err) => Notice::error(err),
                    };
                }
                JobResult::SelectPackage(root, reason) => {
                    self.exporting = false;
                    self.select_lot(root);
                    if self.lot.is_some() {
                        self.notice = Notice::error(reason);
                    }
                }
                JobResult::Tiled(result) => {
                    self.exporting = false;
                    match result {
                        Ok(r) => {
                            self.select_lot(r.package);
                            if self.lot.is_some() {
                                self.notice = Notice::new(format!(
                                    "{} secteurs · {} vides · {} faces. Choisis la scène à créer.",
                                    r.tiles_written, r.tiles_skipped, r.quads
                                ));
                            }
                        }
                        Err(err) => self.notice = Notice::error(err),
                    }
                }
                JobResult::Regions(result) => {
                    self.exporting = false;
                    self.compact_progress = None;
                    self.notice = match result {
                        Ok((n, folder)) => {
                            Notice::new(format!("{n} régions exportées dans {}", folder.display()))
                        }
                        Err(e) => Notice::error(e),
                    };
                }
                JobResult::Blend(result) => {
                    let progressive = self.compact_progress.take().is_some_and(|p| p.progressive);
                    self.exporting = false;
                    self.notice = match result {
                        Ok(mut stats) => {
                            let mut launch_error = None;
                            if self.open_when_ready
                                && let Some(tools) = &self.tools
                            {
                                stats.open_requested = true;
                                launch_error =
                                    tools.launch_blender(&stats.blend, progressive).err();
                                stats.open_launched = launch_error.is_none();
                            }
                            self.last_blend = Some(stats.clone());
                            let missing = stats.missing_textures.unwrap_or(0);
                            let faces = stats.missing_faces.unwrap_or(0);
                            let mut note = if stats.mode.as_deref() == Some("textured") {
                                format!(
                                    " · {} textures · {missing} absentes · {faces} faces de secours",
                                    stats.textures.unwrap_or(0)
                                )
                            } else {
                                String::new()
                            };
                            if let Some(n) = stats.resumed {
                                note.push_str(&format!(" · {n} secteurs de géométrie repris"));
                            }
                            if let Some(reason) = &launch_error {
                                note.push_str(&format!(" · Ouverture impossible · {reason}"));
                            }
                            Notice {
                                message: format!(
                                    ".blend créé · {} quads{note} — {}",
                                    stats.quads,
                                    stats.blend.display()
                                ),
                                warn: missing > 0 || faces > 0 || launch_error.is_some(),
                            }
                        }
                        Err(err) => Notice::error(err),
                    };
                }
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.exporting {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.notice =
                Notice::new("Export en cours. Attends sa fin avant de fermer cette fenêtre.");
        }
        if self.preview_running {
            return;
        }
        let now = Instant::now();
        if now < self.preview_at {
            if self.preview_at - now < Duration::from_millis(200) {
                ctx.request_repaint_after(self.preview_at - now);
            }
            return;
        }
        let (Some(job), Some(atlas)) = (self.desired.clone(), self.atlas.clone()) else {
            return;
        };
        self.preview_running = true;
        self.preview_at = far_future();
        let tx = self.tx.clone();
        let repaint = ctx.clone();
        let colors = self.viewport.palette_snapshot();
        std::thread::spawn(move || {
            let result = crate::map::MapRaster::read(&atlas, job.bounds, job.step, colors);
            let _ = tx.send(JobResult::Preview(job, result));
            repaint.request_repaint();
        });
    }
}
