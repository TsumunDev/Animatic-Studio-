//! Background world, terrain, and pack jobs; results are guarded by world revision.
use crate::{
    Duration, Instant, JobResult, Notice, PathBuf, PreviewJob, Studio, Tools, byte_size, far_future,
};
use eframe::egui;

impl Studio {
    fn cancel_reads(&self) {
        self.cancel_center();
        if let Some((_, request)) = &self.preview_running {
            request.cancel();
        }
        for request in self.tile_running.values() {
            request.cancel();
        }
    }

    pub(super) fn set_map_paused(&mut self, paused: bool, ctx: &egui::Context) {
        self.map_paused = paused;
        if paused {
            self.cancel_reads();
            self.desired = None;
        } else {
            self.schedule_preview(ctx);
        }
        ctx.request_repaint();
    }

    pub(super) fn refresh_colors(&mut self) {
        self.palette_revision = self.palette_revision.wrapping_add(1);
        self.palette_checked.clear();
        self.checked_biomes.clear();
        self.palette_colors = Default::default();
        self.palette_error = None;
        self.viewport.set_material_colors(Default::default());
    }

    fn reset_map_input(&mut self) {
        self.cancel_reads();
        self.selected = None;
        self.bounds_edit = false;
        self.viewport.set_block_selection(self.block_mode, None);
        self.foreground_selection = None;
        self.palette_blocks.clear();
        self.map_biomes.clear();
        self.refresh_colors();
    }

    pub(super) fn discover(&mut self, ctx: &egui::Context) {
        match Tools::discover(
            self.args.engine.clone(),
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
            self.notice = Notice::error("Choisis le moteur Animatic Studio dans Outils.");
            return;
        };
        self.revision = self.revision.wrapping_add(1);
        let revision = self.revision;
        self.world = None;
        self.atlas = None;
        self.world_root = Some(path.clone());
        self.last_blend = None;
        self.world_version = None;
        self.level_map = Default::default();
        self.reset_map_input();
        self.dimensions.clear();
        self.active_dimension = 0;
        self.viewport.set_overview(None, Vec::new());
        self.viewport.clear_preview();
        self.preview_cache.clear();
        self.tile_failed.clear();
        self.tile_issue = None;
        self.desired = None;
        self.preview_warning = None;
        self.foreground.clear();
        self.editing_fg = false;
        self.goto_input = "0 0".into();
        self.notice = Notice::new(format!("Index des régions : {}", path.display()));
        self.world_loading = true;
        let tx = self.tx.clone();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let result = tools.world_info(&path).map(|mut info| {
                info.stamp = super::home::resume::stamp(&path);
                info
            });
            let _ = tx.send(JobResult::World(revision, result));
            repaint.request_repaint();
        });
    }

    pub(super) fn set_dimension(&mut self, index: usize, ctx: &egui::Context) {
        if index >= self.dimensions.len() {
            return;
        }
        self.reset_map_input();
        let dim = &self.dimensions[index];
        self.revision = self.revision.wrapping_add(1);
        self.active_dimension = index;
        self.filters.clear_regions();
        self.filters.origin = None;
        self.world = Some(dim.region_dir.clone());
        self.atlas = Some(std::sync::Arc::new(
            animatic_studio_engine::terrain::Atlas::new(dim.region_dir.clone()),
        ));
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
        if self.map_paused {
            return;
        }
        self.update_target(ctx);
        if let Some((job, request)) = &self.preview_running
            && self.desired.as_ref() != Some(job)
            && !self.useful_during_pan(job)
        {
            request.cancel();
        }
    }

    // Let an overlapping view finish during a continuous drag, without
    // replacing a cache hit, crossing dimensions or changing resolution.
    fn useful_during_pan(&self, job: &PreviewJob) -> bool {
        self.desired
            .as_ref()
            .is_some_and(|next| next.revision == job.revision && next.step == job.step)
            && self.viewport.overlaps(job.bounds)
            && self.preview_at <= Instant::now() + Duration::from_secs(1)
    }

    fn update_target(&mut self, ctx: &egui::Context) {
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
        if self.world_loading || self.map_paused {
            return;
        }
        let Some(atlas) = self.atlas.clone() else {
            return;
        };
        let revision = self.revision;
        let wanted = self.viewport.terrain_requests();
        for ((rev, key), read) in &self.tile_running {
            if *rev != revision || !wanted.contains(key) {
                read.cancel();
            }
        }
        for key in wanted {
            if self.tile_running.len() >= WORKERS {
                break;
            }
            if self.tile_failed.contains(&key) || self.tile_running.contains_key(&(revision, key)) {
                continue;
            }
            let tx = self.tx.clone();
            let repaint = ctx.clone();
            let atlas = atlas.request();
            self.tile_running.insert((revision, key), atlas.clone());
            std::thread::spawn(move || {
                let r = crate::map::Prepared::read(&atlas, key);
                let _ = tx.send(JobResult::Terrain(revision, key, r));
                repaint.request_repaint();
            });
        }
    }

    fn gather_ids(&mut self, palette: &[String], biomes: &[String]) {
        for name in biomes {
            if self.map_biomes.len() >= 1024 {
                break;
            }
            if crate::map::valid_block_name(name) {
                self.map_biomes.insert(name.clone());
            }
        }
        for name in palette {
            if self.palette_blocks.len() >= 8192 {
                break;
            }
            if crate::map::valid_block_name(name) {
                self.palette_blocks.insert(name.clone());
            }
        }
    }

    pub(super) fn kick_map_palette(&mut self, ctx: &egui::Context) {
        let sources = (
            self.assets.clone(),
            self.first_wins_packs.iter().rev().cloned().collect(),
        );
        if self.palette_source != sources {
            self.palette_source = sources;
            self.refresh_colors();
        }
        if self.map_paused
            || self.palette_running
            || self.palette_error.is_some()
            || self.biome_view
        {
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
        let biomes: Vec<_> = self
            .map_biomes
            .difference(&self.checked_biomes)
            .take(32)
            .cloned()
            .collect();
        if names.is_empty() && biomes.is_empty() {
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
        self.checked_biomes.extend(biomes.iter().cloned());
        let packs = self.palette_source.1.clone();
        let revision = self.palette_revision;
        let tx = self.tx.clone();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let r = tools.map_palette(&assets, &packs, &names, &biomes);
            let _ = tx.send(JobResult::MapColors(revision, r));
            repaint.request_repaint();
        });
    }

    pub(super) fn pump(&mut self, ctx: &egui::Context) {
        while let Ok(message) = self.rx.try_recv() {
            match message {
                JobResult::CenterHeight(result) => self.finish_center(result),
                JobResult::World(revision, result) => {
                    if self.revision != revision {
                        continue;
                    }
                    self.world_loading = false;
                    match result {
                        Err(e) => {
                            self.world = None;
                            self.atlas = None;
                            if self.desk.project.is_none()
                                && let Some(root) = self.world_root.as_deref()
                            {
                                self.home.failed_world(root);
                                self.home.create_from = None;
                            }
                            self.notice = Notice::error(e);
                        }
                        Ok(info) => {
                            let stamp = info.stamp;
                            self.world_version = info.version_name;
                            self.level_map = info.level_map;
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
                            if self.desk.project.is_none()
                                && self.create_at.is_none()
                                && let Some(root) = self.world_root.as_deref()
                                && let Some(dim) = self.dimensions.get(index)
                                && dim.chunk_count > 0
                                && let Err(error) = self.home.remember_world(
                                    root,
                                    self.world_version.as_deref(),
                                    dim.chunk_count,
                                )
                            {
                                self.notice = Notice::error(format!(
                                    "Monde ouvert · historique non enregistré · {error}"
                                ));
                            }
                            if self.desk.project.is_none() && self.create_at.is_none() {
                                self.restore_scout(stamp, ctx);
                            }
                        }
                    }
                }
                JobResult::Preview(job, result) => {
                    let Some((_, request)) = self.preview_running.take() else {
                        continue;
                    };
                    if request.cancelled() {
                        // The user can pan from A to B and back to A before
                        // the original worker acknowledges cancellation.
                        if self.desired.as_ref() == Some(&job) {
                            self.preview_at = Instant::now();
                        }
                        continue;
                    }
                    if Some(&job) == self.desired.as_ref() {
                        match result {
                            Ok(raster) => {
                                let preview = &raster.preview;
                                self.gather_ids(&preview.block_palette, &preview.biome_palette);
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
                        if self.useful_during_pan(&job)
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
                    let Some(read) = self.tile_running.remove(&(revision, key)) else {
                        continue;
                    };
                    if self.revision != revision || read.cancelled() {
                        continue;
                    }
                    match result {
                        Ok(tile) => {
                            self.gather_ids(&tile.block_palette, &tile.biome_palette);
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
                            self.palette_colors.blocks.extend(colors.blocks);
                            self.palette_colors.water.extend(colors.water);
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
                JobResult::Usd(result) => {
                    self.exporting = false;
                    self.notice = match result {
                        Ok(note) => Notice::new(note),
                        Err(e) => Notice::error(e),
                    };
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
                            if let Some(n) = stats.resources.entity_models {
                                note.push_str(&format!(
                                    " · {n} entités · {} animées",
                                    stats.resources.moving_entities.unwrap_or(0)
                                ));
                            } else if let Some(n) = stats.resources.entity_anchors {
                                note.push_str(&format!(" · {n} repères d’entités"));
                            }
                            if let Some(n) = stats.resources.moving_blocks {
                                note.push_str(&format!(" · {n} végétaux animés"));
                            }
                            if stats.resources.texture_conflicts > 0 {
                                note.push_str(&format!(
                                    " · {} textures en conflit",
                                    stats.resources.texture_conflicts
                                ));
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
        if self.map_paused || self.preview_running.is_some() {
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
        let atlas = atlas.request();
        self.preview_running = Some((job.clone(), atlas.clone()));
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
