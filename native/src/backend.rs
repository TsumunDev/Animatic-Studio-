//! Sidecar bridge for the native Rust desktop UI. No shell is involved.
use crate::presets::ScenePreset;
mod usd;
use serde::Deserialize;
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
};

pub const CHUNK_MIN: i32 = -1_875_000;
pub const CHUNK_MAX: i32 = 1_874_999;
const MAX_CAPTURE_BYTES: u64 = 512 * 1024;
#[cfg(test)]
const MAX_PREVIEW_BYTES: u64 = 1024 * 1024;
#[cfg(test)]
const MAX_PREVIEW_SAMPLES: usize = 32768;
use crate::MAX_PACKS;

#[derive(Clone, Debug)]
pub struct Tools {
    pub engine: PathBuf,
    pub blender: Option<PathBuf>,
    pub python: Option<PathBuf>,
    pub pipeline: PathBuf,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WorldInfo {
    #[serde(skip)]
    pub stamp: Option<String>,
    #[serde(skip)]
    pub level_map: animatic_studio_engine::world::LevelMap,
    #[serde(default)]
    pub version_name: Option<String>,
    pub dimensions: Vec<Dimension>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Dimension {
    pub id: String,
    pub region_dir: PathBuf,
    pub chunk_bounds: Option<[i32; 4]>,
    pub chunk_count: u64,
    #[serde(default)]
    pub regions: Vec<[i32; 2]>,
}

fn base_tile_detail() -> u8 {
    16
}

#[derive(Clone, Debug, Deserialize)]
pub struct TerrainTile {
    pub tile_x: i32,
    pub tile_z: i32,
    pub level: u8,
    #[serde(default = "base_tile_detail")]
    pub detail_blocks: u8,
    pub step_chunks: u32,
    pub min_cx: i32,
    pub min_cz: i32,
    pub cells: Vec<Vec<animatic_studio_engine::terrain::Cell>>,
    #[serde(skip)]
    pub water: Vec<u8>,
    #[serde(default)]
    pub unreadable_chunks: u32,
    #[serde(default)]
    pub invalid_regions: u32,
    #[serde(default)]
    pub sampling_limited_cells: u32,
    #[serde(default)]
    pub biome_palette: Vec<String>,
    #[serde(default)]
    pub biome_cells: Vec<Vec<Option<u16>>>,
    #[serde(default)]
    pub block_palette: Vec<String>,
    #[serde(default)]
    pub block_cells: Vec<Vec<Option<u16>>>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Preview {
    #[serde(skip)]
    pub biome_palette: Vec<String>,
    #[serde(skip)]
    pub biome_cells: Vec<Vec<Option<u16>>>,
    pub min_cx: i32,
    pub min_cz: i32,
    pub max_cx: i32,
    pub max_cz: i32,
    pub step: u32,
    pub cells: Vec<Vec<animatic_studio_engine::terrain::Cell>>,
    #[serde(skip)]
    pub water: Vec<u8>,
    #[serde(default)]
    pub block_palette: Vec<String>,
    #[serde(default)]
    pub block_cells: Vec<Vec<Option<u16>>>,
}

#[derive(Clone, Debug)]
pub struct ExportRequest {
    pub world: PathBuf,
    pub out: PathBuf,
    pub bounds: [i32; 4],
    pub y_bounds: Option<[i32; 2]>,
    pub merge_faces: bool,
    pub rules: Option<String>,
    pub origin: Option<[i32; 3]>,
    pub scene_preset: ScenePreset,
    pub assets: Option<PathBuf>,
    pub packs: Vec<PathBuf>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TextureConflict {
    pub texture: String,
    pub winner: usize,
    pub shadowed: Vec<usize>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ExportResult {
    pub bounds_blocks_xz: Option<[i32; 4]>,
    pub blend: PathBuf,
    pub meshes: u64,
    pub quads: u64,
    pub merged: Option<u64>,
    pub stored: Option<u64>,
    pub instances: Option<u64>,
    pub prototypes: Option<u64>,
    pub resumed: Option<u64>,
    #[serde(default)]
    pub checkpoint_retained: bool,
    pub vertices: u64,
    pub blender_version: String,
    pub origin_xz: [i32; 2],
    pub open_requested: bool,
    pub open_launched: bool,
    pub mode: Option<String>,
    pub textures: Option<u64>,
    pub missing_faces: Option<u64>,
    pub missing_textures: Option<u64>,
    pub vanilla_cull: Option<bool>,
    #[serde(flatten)]
    pub resources: Box<ResourceReport>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ResourceReport {
    pub entity_anchors: Option<usize>,
    pub entity_models: Option<usize>,
    pub entity_fallbacks: Option<usize>,
    pub moving_entities: Option<usize>,
    pub moving_blocks: Option<usize>,
    #[serde(default)]
    pub texture_conflicts: usize,
    #[serde(default)]
    pub texture_examples: Vec<TextureConflict>,
    #[serde(skip)]
    pub pack_names: Vec<String>,
    #[serde(default)]
    pub asset_issues: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TiledResult {
    pub package: PathBuf,
    pub manifest: PathBuf,
    pub tiles_written: u64,
    pub tiles_skipped: u64,
    pub quads: u64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ObjResult {
    pub chunks: u64,
    pub quads: u64,
    pub vertices: Option<u64>,
    pub bytes: u64,
}

impl Tools {
    /// Explicit arguments take precedence; installed or bundled paths are otherwise discovered.
    pub fn discover(
        engine: Option<PathBuf>,
        blender: Option<PathBuf>,
        python: Option<PathBuf>,
        pipeline: Option<PathBuf>,
    ) -> Result<Self, String> {
        let own = env::current_exe().map_err(|e| format!("Chemin de Studio introuvable : {e}"))?;
        let own_dir = own.parent().ok_or("Dossier Studio introuvable.")?;
        let mut roots: Vec<PathBuf> = own_dir.ancestors().take(4).map(Path::to_path_buf).collect();
        if let Ok(cwd) = env::current_dir() {
            roots.push(cwd);
        }

        let cli_names = if cfg!(windows) {
            [
                "animatic-studio-engine.exe",
                "geonexis-studio.exe",
                "geonexis.exe",
            ]
        } else {
            ["animatic-studio-engine", "geonexis-studio", "geonexis"]
        };
        let cli_dirs = roots
            .iter()
            .flat_map(|d| [d.clone(), d.join("bin"), d.join("target").join("release")]);
        let cli_candidates = cli_dirs
            .flat_map(|dir| cli_names.map(|name| dir.join(name)))
            .chain(path_candidates(&cli_names));
        let engine = choose(
            engine,
            &["ANIMATIC_STUDIO_ENGINE", "GEONEXIS_BIN"],
            cli_candidates,
        )?
        .ok_or("Moteur Animatic Studio introuvable. Indique son chemin avec --engine.")?;
        if normalize(&own).ok().is_some_and(|p| same_path(&p, &engine)) {
            return Err("Le binaire moteur ne peut pas être le lanceur Studio lui-même.".into());
        }

        let blender_name = if cfg!(windows) {
            "blender.exe"
        } else {
            "blender"
        };
        let mut blender_candidates = path_candidates(&[blender_name]);
        if cfg!(windows) {
            for root in ["ProgramFiles", "ProgramW6432"]
                .into_iter()
                .filter_map(env::var_os)
            {
                blender_candidates.extend(version_children(
                    &PathBuf::from(root).join("Blender Foundation"),
                    "Blender ",
                    &[blender_name],
                ));
            }
        } else if cfg!(target_os = "macos") {
            blender_candidates.push(PathBuf::from(
                "/Applications/Blender.app/Contents/MacOS/Blender",
            ));
        }
        let blender = choose(blender, &["BLENDER_BIN"], blender_candidates)?;

        let py_names: &[&str] = if cfg!(windows) {
            &["python.exe", "python3.exe"]
        } else {
            &["python3", "python"]
        };
        let mut py_candidates = path_candidates(py_names);
        if cfg!(windows) {
            // The Windows Store app alias is not an installed interpreter.
            py_candidates.retain(|p| {
                !p.components()
                    .any(|c| c.as_os_str().eq_ignore_ascii_case("WindowsApps"))
            });
            if let Some(home) = env::var_os("LOCALAPPDATA") {
                py_candidates.extend(version_children(
                    &PathBuf::from(home).join("Programs").join("Python"),
                    "Python",
                    &["python.exe"],
                ));
            }
        }
        if let Some(parent) = blender.as_ref().and_then(|b| b.parent()) {
            let suffix: &[&str] = if cfg!(windows) {
                &["python", "bin", "python.exe"]
            } else {
                &["python", "bin", "python3"]
            };
            py_candidates.extend(version_children(parent, "", suffix));
        }
        let python = choose(
            python,
            &["ANIMATIC_STUDIO_PYTHON", "GEONEXIS_PYTHON"],
            py_candidates,
        )?;

        let pipeline = choose(
            pipeline,
            &["ANIMATIC_STUDIO_PIPELINE", "GEONEXIS_PIPELINE"],
            roots.iter().flat_map(|dir| {
                [
                    dir.join("studio").join("pipeline.py"),
                    dir.join("pipeline.py"),
                ]
            }),
        )?
        .unwrap_or_else(|| own_dir.join("studio").join("pipeline.py"));
        Ok(Self {
            engine,
            blender,
            python,
            pipeline,
        })
    }

    pub fn world_info(&self, world: &Path) -> Result<WorldInfo, String> {
        let world = directory(world)?;
        let mut cmd = quiet_command(&file(&self.engine)?);
        cmd.arg("world-info").arg(&world);
        let raw = run_bounded(cmd, "Index Minecraft Java", 8 * 1024 * 1024)?;
        let mut info: WorldInfo =
            serde_json::from_slice(&raw).map_err(|e| format!("Index de monde illisible : {e}"))?;
        if info.dimensions.is_empty() {
            return Err("Aucune dimension Java Anvil reconnue.".into());
        }
        for d in &info.dimensions {
            if let Some(bounds) = d.chunk_bounds {
                check_bounds(bounds)?;
            }
        }
        info.level_map = animatic_studio_engine::world::probe_level_map(&world).unwrap_or_default();
        Ok(info)
    }

    #[cfg(test)]
    pub fn map_tile(&self, world: &Path, key: (i32, i32, u8, u8)) -> Result<TerrainTile, String> {
        let (x, z, level, detail) = key;
        if level > 18 || !matches!(detail, 16 | 4 | 2) || (detail != 16 && level != 0) {
            return Err("Niveau de carte invalide.".into());
        }
        let world = directory(world)?;
        let mut cmd = quiet_command(&file(&self.engine)?);
        cmd.arg("map-tile")
            .arg(world)
            .args([x.to_string(), z.to_string(), level.to_string()]);
        if detail != 16 {
            cmd.arg(format!("--detail={detail}"));
        }
        cmd.args(["--biomes", "--blocks"]);
        let raw = run_bounded(cmd, "Tuile de relief", MAX_PREVIEW_BYTES)?;
        let tile: TerrainTile = serde_json::from_slice(&raw)
            .map_err(|e| format!("Rapport de tuile illisible : {e}"))?;
        let step = 1u32 << level;
        let width = i64::from(step) * 16;
        let axis = 256 / usize::from(detail);
        if (tile.tile_x, tile.tile_z, tile.level, tile.detail_blocks) != key
            || tile.step_chunks != step
            || i64::from(tile.min_cx) != i64::from(x) * width
            || i64::from(tile.min_cz) != i64::from(z) * width
            || tile.cells.len() != axis
            || tile.cells.iter().any(|row| row.len() != axis)
        {
            return Err("Tuile de relief incohérente avec la vue demandée.".into());
        }
        if tile.biome_palette.len() > 1024
            || (!tile.biome_cells.is_empty()
                && (tile.biome_cells.len() != axis
                    || tile.biome_cells.iter().any(|row| row.len() != axis)
                    || tile
                        .biome_cells
                        .iter()
                        .flatten()
                        .flatten()
                        .any(|&i| usize::from(i) >= tile.biome_palette.len())))
        {
            return Err("Données de biomes incohérentes avec la tuile.".into());
        }
        check_layer(&tile.block_palette, &tile.block_cells, [axis, axis])?;
        Ok(tile)
    }

    /// Calls the bounded Rust terrain raster sidecar. This does not start Python or Blender.
    #[cfg(test)]
    pub fn preview(&self, world: &Path, bounds: [i32; 4], step: u32) -> Result<Preview, String> {
        preview_dims(bounds, step)?;
        let world = directory(world)?;
        let mut cmd = quiet_command(&file(&self.engine)?);
        cmd.arg("preview")
            .arg(world)
            .args(bounds.map(|x| x.to_string()))
            .arg(format!("--step={step}"))
            .arg("--blocks");
        let raw = run_bounded(cmd, "Aperçu Animatic Studio", MAX_PREVIEW_BYTES)?;
        parse_preview(&raw, bounds, step)
    }

    pub fn map_palette(
        &self,
        assets: &Path,
        packs: &[PathBuf],
        names: &[String],
        biomes: &[String],
    ) -> Result<crate::map::MaterialColors, String> {
        if !(1..=256).contains(&(names.len() + biomes.len())) || packs.len() > MAX_PACKS {
            return Err("Lot de teintes de textures hors limite.".into());
        }
        let python = file(
            self.python
                .as_deref()
                .ok_or("Python est requis pour lire les PNG des packs.")?,
        )?;
        let script = file(&self.pipeline.with_file_name("map_palette.py"))?;
        let temp = env::temp_dir();
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let info = temp.join(format!(
            "geonexis-colors-{}-{}.json",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&info)
            .map_err(|e| e.to_string())?;
        struct Clean(PathBuf);
        impl Drop for Clean {
            fn drop(&mut self) {
                let _ = fs::remove_file(&self.0);
            }
        }
        let _cleanup = Clean(info.clone());
        serde_json::to_writer(
            &mut f,
            &serde_json::json!({"blocks": names, "biomes": biomes}),
        )
        .map_err(|e| e.to_string())?;
        f.flush().map_err(|e| e.to_string())?;
        drop(f);
        let mut cmd = quiet_command(&python);
        cmd.env("PYTHONDONTWRITEBYTECODE", "1")
            .args(["-X", "utf8"])
            .arg(script)
            .arg(resource(assets, &info, &["jar", "zip"])?);
        for pack in packs {
            cmd.arg("--pack").arg(resource(pack, &info, &["zip"])?);
        }
        cmd.arg("--surface").arg("--names-file").arg(info);
        let raw = run(cmd, "Couleurs des textures de la carte")?;
        let colors: crate::map::MaterialColors = parse_json(&raw, "des teintes")?;
        if colors.blocks.keys().any(|id| !names.contains(id))
            || colors.water.keys().any(|id| !biomes.contains(id))
        {
            return Err("Palette de textures inattendue.".into());
        }
        Ok(colors)
    }

    /// Creates a fresh, centered .obj via the Rust sidecar. No Python or Blender.
    pub fn export_obj(&self, request: &ExportRequest) -> Result<ObjResult, String> {
        check_bounds(request.bounds)?;
        let (world, out) = output_paths(&request.world, &request.out, "obj")?;
        let mut cmd = quiet_command(&file(&self.engine)?);
        cmd.arg("export")
            .arg(world)
            .arg(&out)
            .args(request.bounds.map(|x| x.to_string()))
            .args([
                if request.merge_faces {
                    "--greedy"
                } else {
                    "--cull"
                },
                "--local-origin",
            ]);
        if let Some(raw) = &request.rules {
            cmd.arg(format!("--rules={raw}"));
        }
        if let Some(flag) = y_flag(request.y_bounds)? {
            cmd.arg(flag);
        }
        let raw = run(cmd, "Export OBJ Animatic Studio")?;
        let result: ObjResult = parse_json(&raw, "OBJ")?;
        let bytes = fs::symlink_metadata(&out)
            .map_err(|e| format!("Le fichier OBJ annoncé est introuvable : {e}"))?;
        if !bytes.file_type().is_file()
            || bytes.len() < 1
            || bytes.len() != result.bytes
            || result.chunks < 1
        {
            return Err("Le rapport OBJ ne correspond pas au fichier généré.".into());
        }
        Ok(result)
    }

    pub fn export_compact(
        &self,
        request: &ExportRequest,
        side: u8,
        foreground: &[(i32, i32)],
        options: crate::compact::Options,
        progress: &crate::compact::Progress,
    ) -> Result<ExportResult, String> {
        check_bounds(request.bounds)?;
        crate::compact::validate_crop(options.block_bounds, request.bounds)?;
        let (world, out) = output_paths(&request.world, &request.out, "blend")?;
        let blender = file(
            self.blender
                .as_deref()
                .ok_or("Choisis Blender dans Outils.")?,
        )?;
        let script = file(&self.pipeline.with_file_name("blender_compact.py"))?;
        let engine = file(&self.engine)?;
        let assets = resource(
            request
                .assets
                .as_deref()
                .ok_or("Ressources Minecraft requises.")?,
            &out,
            &["jar", "zip"],
        )?;
        if request.packs.len() > MAX_PACKS || !(1..=8).contains(&side) || foreground.len() > 128 {
            return Err(
                "Limites de la scène compacte dépassées (15 packs, 128 secteurs marqués).".into(),
            );
        }
        let mut cmd = quiet_command(&blender);
        cmd.args([
            "-b",
            "--factory-startup",
            "--disable-autoexec",
            "--offline-mode",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(script)
        .arg("--")
        .arg(world)
        .arg(&out)
        .args(request.bounds.map(|x| x.to_string()))
        .arg("--geonexis")
        .arg(engine)
        .arg("--assets")
        .arg(assets)
        .arg("--side")
        .arg(side.to_string())
        .arg("--scene-preset")
        .arg(request.scene_preset.cli());
        if let Some(blocks) = options.block_bounds {
            cmd.arg("--xz-range").args(blocks.map(|v| v.to_string()));
        }
        for pack in &request.packs {
            cmd.arg("--pack").arg(resource(pack, &out, &["zip"])?);
        }
        if let Some(flag) = y_flag(request.y_bounds)? {
            cmd.arg(flag);
        }
        if let Some(raw) = &request.rules {
            cmd.arg(format!("--rules={raw}"));
        }
        if let Some(o) = request.origin {
            cmd.arg("--origin").args(o.map(|x| x.to_string()));
        }
        for &(x, z) in foreground {
            cmd.arg("--foreground")
                .arg(x.to_string())
                .arg(z.to_string());
        }
        options.appearance.validate()?;
        options
            .motion
            .validate(&options.entity_types, &options.appearance)?;
        cmd.args(options.motion.args(&options.appearance));
        if !animatic_studio_engine::world::entities::valid_types(&options.entity_types) {
            return Err("Types d’entités invalides ou dupliqués.".into());
        }
        if !options.entity_types.is_empty() {
            cmd.arg("--entity-types")
                .arg(options.entity_types.join(","));
        }
        if options.appearance != Default::default() {
            cmd.arg("--appearance")
                .arg(serde_json::to_string(&options.appearance).map_err(|e| e.to_string())?);
        }
        if options.ray_partition {
            cmd.arg("--ray-partition");
        }
        if options.disable_fusion {
            cmd.arg("--no-fusion");
        }
        for id in &options.exceptions {
            cmd.arg("--no-fusion-texture").arg(id);
        }
        if !options.instances {
            cmd.arg("--no-instances");
        } else if options.dense {
            cmd.arg("--dense");
        }
        if options.focus {
            if foreground.is_empty() {
                return Err("Marque un premier plan avec Éditer FG.".into());
            }
            cmd.arg("--focus");
        }
        if let Some(dir) = &progress.work {
            let folder = directory(dir)?;
            if under(&folder, world_root(&directory(&request.world)?))
                || folder.ancestors().any(|d| d.join("level.dat").exists())
            {
                return Err("Choisis un dossier de travail hors de la sauvegarde.".into());
            }
            cmd.arg("--work").arg(folder);
        }
        cmd.arg("--watch").arg(progress.path());
        let raw =
            run_inner(cmd, "Blender compact", MAX_CAPTURE_BYTES, Some(progress)).map_err(|e| {
                if progress.cancelled() && !out.exists() {
                    progress.cancellation_notice()
                } else {
                    e
                }
            })?;
        let line = raw
            .split(|&v| v == b'\n')
            .find_map(|l| l.strip_prefix(b"GEONEXIS_COMPACT "))
            .ok_or("Rapport Blender compact absent.")?;
        let mut result: ExportResult = parse_json(line, "Blender compact")?;
        let report = &mut result.resources;
        if report.entity_models.is_some() != options.motion.visible
            || report.entity_models.is_some_and(|n| {
                Some(n) != report.entity_anchors
                    || n > 1024
                    || report.entity_fallbacks.is_none_or(|v| v > n)
                    || report.moving_entities.is_none_or(|v| v > n)
            })
            || report.moving_blocks.is_some() != options.motion.plants
            || report.moving_blocks.is_some_and(|n| n > 1024)
        {
            return Err("Rapport des modèles ou des mouvements incohérent.".into());
        }
        if report.entity_anchors.is_some() == options.entity_types.is_empty()
            || report
                .entity_anchors
                .is_some_and(|n| n > animatic_studio_engine::world::entities::LIMIT)
        {
            return Err("Rapport des repères d’entités invalide.".into());
        }
        if report.texture_conflicts > 2048
            || report.texture_examples.len() != report.texture_conflicts.min(16)
            || report
                .texture_examples
                .iter()
                .any(|entry| !entry.valid(request.packs.len()))
        {
            return Err("Diagnostic des packs incohérent.".into());
        }
        // Freeze the export order, even if the user reorders packs before completion.
        report.pack_names = request
            .packs
            .iter()
            .rev()
            .map(|p| {
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        if result.bounds_blocks_xz != options.block_bounds {
            return Err("Le rapport Blender ne confirme pas la coupe en blocs demandée.".into());
        }
        verify_scene(&out, request, &result)?;
        Ok(result)
    }

    /// Uses the local Blender API bridge to create a fresh .blend, without opening a GUI.
    pub fn export(&self, request: &ExportRequest) -> Result<ExportResult, String> {
        check_bounds(request.bounds)?;
        let (world, out) = output_paths(&request.world, &request.out, "blend")?;
        if request.packs.len() > MAX_PACKS {
            return Err(format!("Le maximum est de {MAX_PACKS} packs."));
        }
        if request.assets.is_none() && !request.packs.is_empty() {
            return Err("Les packs nécessitent un JAR ou un dossier de ressources de base.".into());
        }
        let python = file(self.python.as_deref().ok_or(
            "Python 3 est nécessaire uniquement pour le pont Blender ; l’aperçu et le fichier OBJ restent disponibles.",
        )?)?;
        let blender = file(
            self.blender
                .as_deref()
                .ok_or("Choisis l’exécutable Blender.")?,
        )?;
        let pipeline = file(&self.pipeline)?;
        let mut cmd = quiet_command(&python);
        cmd.env("PYTHONDONTWRITEBYTECODE", "1")
            .args(["-X", "utf8"])
            .arg(pipeline)
            .arg(world)
            .arg(&out)
            .args(request.bounds.map(|x| x.to_string()))
            .arg("--geonexis")
            .arg(file(&self.engine)?)
            .arg("--blender")
            .arg(blender);
        if let Some(raw) = &request.rules {
            cmd.arg(format!("--rules={raw}"));
        }
        if let Some(flag) = y_flag(request.y_bounds)? {
            cmd.arg(flag);
        }
        if let Some(assets) = &request.assets {
            cmd.arg("--assets")
                .arg(resource(assets, &out, &["jar", "zip"])?);
        }
        if request.assets.is_none() && !request.merge_faces {
            cmd.arg("--no-merge-faces");
        }
        // Keep the user's order; the last entry has highest priority.
        for pack in &request.packs {
            cmd.arg("--pack").arg(resource(pack, &out, &["zip"])?);
        }
        cmd.arg("--scene-preset").arg(request.scene_preset.cli());
        let raw = run(cmd, "Export Blender Animatic Studio")?;
        let result: ExportResult = parse_json(&raw, "Blender")?;
        verify_scene(&out, request, &result)?;
        Ok(result)
    }

    pub fn export_tiled(
        &self,
        request: &ExportRequest,
        side: u8,
        workers: u8,
        foreground: &[(i32, i32)],
    ) -> Result<TiledResult, String> {
        check_bounds(request.bounds)?;
        if !(1..=8).contains(&side) || !(1..=2).contains(&workers) {
            return Err("Taille de secteur invalide.".into());
        }
        let world = directory(&request.world)?;
        let name = request
            .out
            .file_name()
            .ok_or("Nom du dossier d’export manquant.")?;
        #[cfg(windows)]
        if name.to_string_lossy().contains(':') {
            return Err("Nom de dossier de sortie invalide sous Windows.".into());
        }
        let out = directory(
            request
                .out
                .parent()
                .ok_or("Dossier parent de l’export manquant.")?,
        )?
        .join(name);
        if under(&out, world_root(&world)) || fs::symlink_metadata(&out).is_ok() {
            return Err("Choisis un nouveau dossier hors de la sauvegarde.".into());
        }
        let python = file(
            self.python
                .as_deref()
                .ok_or("Python est requis pour le pont Blender.")?,
        )?;
        let blender = file(
            self.blender
                .as_deref()
                .ok_or("Choisis Blender dans Outils.")?,
        )?;
        let bridge = file(&self.pipeline.with_file_name("tiled_export.py"))?;
        let mut cmd = quiet_command(&python);
        cmd.env("PYTHONDONTWRITEBYTECODE", "1")
            .args(["-X", "utf8"])
            .arg(bridge)
            .arg(world)
            .arg(&out)
            .args(request.bounds.map(|x| x.to_string()))
            .args([
                "--tile-chunks",
                &side.to_string(),
                "--tile-workers",
                &workers.to_string(),
            ])
            .arg("--geonexis")
            .arg(file(&self.engine)?)
            .arg("--blender")
            .arg(blender);
        if let Some(raw) = &request.rules {
            cmd.arg(format!("--rules={raw}"));
        }
        if let Some(flag) = y_flag(request.y_bounds)? {
            cmd.arg(flag);
        }
        if let Some(assets) = &request.assets {
            cmd.arg("--assets")
                .arg(resource(assets, &out, &["jar", "zip"])?);
        }
        for pack in &request.packs {
            cmd.arg("--pack").arg(resource(pack, &out, &["zip"])?);
        }
        if request.assets.is_none() && !request.merge_faces {
            cmd.arg("--no-merge-faces");
        }
        for &(x, z) in foreground {
            cmd.arg("--foreground").arg(format!("{x},{z}"));
        }
        cmd.arg("--scene-preset").arg(request.scene_preset.cli());
        let raw = run(cmd, "Export Blender par secteurs")?;
        let result: TiledResult = parse_json(&raw, "des secteurs")?;
        if !same_path(
            &normalize(&result.package).map_err(|e| e.to_string())?,
            &normalize(&out).map_err(|e| e.to_string())?,
        ) || !result.manifest.is_file()
            || result.tiles_written == 0
        {
            return Err("Le dossier des secteurs n’a pas pu être vérifié.".into());
        }
        Ok(result)
    }

    pub fn export_single_tiled(
        &self,
        request: &ExportRequest,
        side: u8,
        workers: u8,
        foreground: &[(i32, i32)],
    ) -> crate::JobResult {
        use crate::JobResult;
        let (_, out) = match output_paths(&request.world, &request.out, "blend") {
            Ok(paths) => paths,
            Err(e) => return JobResult::Blend(Err(e)),
        };
        let mut tiles = request.clone();
        tiles.out = out.with_extension("secteurs");
        let result = match self.export_tiled(&tiles, side, workers, foreground) {
            Ok(r) => r,
            Err(e) => return JobResult::Blend(Err(e)),
        };
        let mut lot = match crate::sectors::Lot::load(result.package.clone()) {
            Ok(l) => l,
            Err(e) => return JobResult::Blend(Err(e)),
        };
        if let Some(origin) = request.origin {
            lot.origin = origin;
        }
        if !lot.fits() {
            return JobResult::SelectPackage(
                result.package,
                format!(
                    "{} fichiers et {} faces. Assemblage complet hors limites. Choisis les secteurs à ouvrir sans perte de détail.",
                    result.tiles_written, result.quads
                ),
            );
        }
        match self.assemble_impl(&lot, &out, true) {
            Ok(r) => JobResult::Blend(Ok(r)),
            Err(e) => JobResult::SelectPackage(
                result.package,
                format!("Assemblage interrompu. Les secteurs restent disponibles. {e}"),
            ),
        }
    }

    pub fn assemble(&self, lot: &crate::sectors::Lot, out: &Path) -> Result<ExportResult, String> {
        self.assemble_impl(lot, out, false)
    }

    fn assemble_impl(
        &self,
        lot: &crate::sectors::Lot,
        out: &Path,
        fresh: bool,
    ) -> Result<ExportResult, String> {
        let root = directory(&lot.root)?;
        let parent = directory(out.parent().ok_or("Destination invalide")?)?;
        let out = parent.join(out.file_name().ok_or("Nom absent")?);
        if under(&out, &root)
            || fs::symlink_metadata(&out).is_ok()
            || !out
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("blend"))
            || parent
                .ancestors()
                .any(|dir| dir.join("level.dat").exists() || dir.join("region").is_dir())
        {
            return Err("Choisis un nouveau .blend hors du lot et de toute sauvegarde.".into());
        }
        let blender = file(
            self.blender
                .as_deref()
                .ok_or("Indique Blender dans Outils.")?,
        )?;
        let bridge = file(&self.pipeline.with_file_name("assemble_tiles.py"))?;
        let mut cmd = quiet_command(&blender);
        cmd.args([
            "-b",
            "--factory-startup",
            "--disable-autoexec",
            "--offline-mode",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(bridge)
        .arg("--")
        .arg(&out)
        .arg("--package")
        .arg(root)
        .arg("--origin")
        .args(lot.origin.map(|v| v.to_string()));
        if fresh {
            cmd.arg("--shared-materials");
        }
        for &[x, z] in lot.grids() {
            cmd.arg("--tile").arg(x.to_string()).arg(z.to_string());
        }
        let raw = run(cmd, "Assemblage Blender")?;
        let line = raw
            .split(|&v| v == b'\n')
            .find_map(|line| line.strip_prefix(b"GEONEXIS_ASSEMBLED "))
            .ok_or("Rapport d’assemblage absent")?;
        let result: ExportResult = parse_json(line, "d’assemblage")?;
        if !same_path(&file(&result.blend)?, &file(&out)?)
            || result.quads != lot.faces()
            || result.origin_xz != [lot.origin[0], lot.origin[2]]
            || result.meshes == 0
            || result.vertices == 0
        {
            return Err("La scène diffère de la sélection demandée.".into());
        }
        blender_magic(&out)?;
        Ok(result)
    }

    /// Must be called only after an explicit UI action requesting Blender visibility.
    pub fn open_blender(&self, scene: &Path) -> Result<(), String> {
        self.launch_blender(scene, false)
    }
    pub fn launch_blender(&self, scene: &Path, progressive: bool) -> Result<(), String> {
        self.open_navigation(scene, progressive, false)
    }
    pub fn open_navigation(
        &self,
        scene: &Path,
        progressive: bool,
        follow: bool,
    ) -> Result<(), String> {
        let script = progressive.then_some(if follow {
            concat!(
                "GX_FOLLOW = True\n",
                include_str!("../../studio/blender_navigation.py")
            )
        } else {
            include_str!("../../studio/blender_navigation.py")
        });
        self.open_with_view(scene, script)
    }

    pub fn open_relief(&self, scene: &Path) -> Result<(), String> {
        self.open_with_view(scene, Some(include_str!("../../studio/blender_relief.py")))
    }

    fn open_with_view(&self, scene: &Path, script: Option<&'static str>) -> Result<(), String> {
        let blender = file(
            self.blender
                .as_deref()
                .ok_or("Choisis l’exécutable Blender.")?,
        )?;
        let scene = file(scene)?;
        blender_magic(&scene)?;
        let mut command = Command::new(blender);
        command.arg("--disable-autoexec").arg(scene);
        if let Some(script) = script {
            // Fixed program compiled into the native launcher. No code read
            // from the scene, its parent directory or an imported preset.
            command.arg("--python-expr").arg(script);
        }
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("La scène est prête, mais Blender n’a pas pu être lancé : {e}"))?;
        thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

fn choose(
    explicit: Option<PathBuf>,
    env_keys: &[&str],
    candidates: impl IntoIterator<Item = PathBuf>,
) -> Result<Option<PathBuf>, String> {
    if let Some(path) = explicit {
        return file(&path).map(Some);
    }
    if let Some(path) = env_keys
        .iter()
        .filter_map(env::var_os)
        .find(|v| !v.is_empty())
    {
        return file(&PathBuf::from(path)).map(Some);
    }
    Ok(candidates.into_iter().find_map(|p| file(&p).ok()))
}

fn path_candidates(names: &[&str]) -> Vec<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    env::split_paths(&path)
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .collect()
}

fn version_children(root: &Path, prefix: &str, suffix: &[&str]) -> Vec<PathBuf> {
    let Ok(read) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut matching: Vec<_> = read
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            let lower_name = name.to_string_lossy();
            let version = lower_name.strip_prefix(prefix)?;
            let numbers = version
                .split(|c: char| !c.is_ascii_digit())
                .filter_map(|c| c.parse::<u32>().ok())
                .collect::<Vec<_>>();
            if numbers.is_empty() {
                return None;
            }
            let mut child = entry.path();
            for part in suffix {
                child.push(part);
            }
            Some((numbers, child))
        })
        .collect();
    matching.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    matching.into_iter().map(|(_, p)| p).collect()
}

fn normalize(p: &Path) -> io::Result<PathBuf> {
    let absolute = fs::canonicalize(p)?;
    #[cfg(windows)]
    {
        use std::{
            ffi::OsString,
            path::{Component, Prefix},
        };
        let mut components = absolute.components();
        if let Some(Component::Prefix(prefix)) = components.next() {
            let base = match prefix.kind() {
                Prefix::VerbatimDisk(drive) => {
                    Some(OsString::from(format!("{}:\\", drive as char)))
                }
                Prefix::VerbatimUNC(server, share) => {
                    let mut unc = OsString::from("\\\\");
                    unc.push(server);
                    unc.push("\\");
                    unc.push(share);
                    unc.push("\\");
                    Some(unc)
                }
                _ => None,
            };
            if let Some(base) = base {
                let mut out = PathBuf::from(base);
                out.extend(components.filter(|part| *part != Component::RootDir));
                return Ok(out);
            }
        }
    }
    Ok(absolute)
}

fn file(path: &Path) -> Result<PathBuf, String> {
    let p =
        normalize(path).map_err(|e| format!("Fichier introuvable : {} ({e})", path.display()))?;
    if !p.is_file() {
        return Err(format!("Ce chemin n’est pas un fichier : {}", p.display()));
    }
    Ok(p)
}

fn directory(path: &Path) -> Result<PathBuf, String> {
    let p =
        normalize(path).map_err(|e| format!("Dossier introuvable : {} ({e})", path.display()))?;
    if !p.is_dir() {
        return Err(format!("Ce chemin n’est pas un dossier : {}", p.display()));
    }
    Ok(p)
}

fn same_path(left: &Path, right: &Path) -> bool {
    if cfg!(windows) {
        left.to_string_lossy().to_lowercase() == right.to_string_lossy().to_lowercase()
    } else {
        left == right
    }
}

fn under(path: &Path, base: &Path) -> bool {
    path.ancestors().any(|part| same_path(part, base))
}

fn world_root(input: &Path) -> &Path {
    let parent = input.parent().unwrap_or(input);
    if !input
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("region"))
    {
        return input;
    }
    if let Some(root) = input
        .ancestors()
        .skip(1)
        .find(|p| p.join("level.dat").is_file())
    {
        return root;
    }
    if let Some(dimensions) = input.ancestors().skip(3).find(|p| {
        p.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("dimensions"))
    }) {
        return dimensions.parent().unwrap_or(parent);
    }
    if parent
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("DIM1") || n.eq_ignore_ascii_case("DIM-1"))
    {
        return parent.parent().unwrap_or(parent);
    }
    parent
}

fn has_extension(path: &Path, wanted: &str) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(wanted))
}

fn output_paths(input: &Path, selected: &Path, ext: &str) -> Result<(PathBuf, PathBuf), String> {
    let world = directory(input)?;
    if !has_extension(selected, ext) {
        return Err(format!("La sortie doit avoir l’extension .{ext}."));
    }
    let name = selected
        .file_name()
        .ok_or("Nom de fichier de sortie absent.")?;
    #[cfg(windows)]
    if name.to_string_lossy().contains(':') {
        return Err("Nom de fichier de sortie invalide sous Windows.".into());
    }
    let parent = selected
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let out = directory(parent)?.join(name);
    if under(&out, world_root(&world)) {
        return Err("Choisis un dossier de sortie hors de la sauvegarde Minecraft.".into());
    }
    match fs::symlink_metadata(&out) {
        Ok(_) => {
            return Err(format!(
                "Le fichier existe déjà et ne sera pas écrasé : {}",
                out.display()
            ));
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(format!("Impossible de vérifier le fichier de sortie : {e}")),
    }
    Ok((world, out))
}

fn resource(input: &Path, out: &Path, extensions: &[&str]) -> Result<PathBuf, String> {
    let p = normalize(input)
        .map_err(|e| format!("Ressources introuvables : {} ({e})", input.display()))?;
    if p.is_dir() {
        if under(out, &p) {
            return Err("Choisis un fichier hors des dossiers de ressources.".into());
        }
    } else if !p.is_file() || !extensions.iter().any(|ext| has_extension(&p, ext)) {
        return Err(format!(
            "Archive de ressources non reconnue : {}",
            p.display()
        ));
    }
    Ok(p)
}

fn check_bounds([x1, z1, x2, z2]: [i32; 4]) -> Result<[usize; 2], String> {
    if [x1, z1, x2, z2]
        .iter()
        .any(|x| !(CHUNK_MIN..=CHUNK_MAX).contains(x))
    {
        return Err("Coordonnées de chunks hors des limites Java.".into());
    }
    if x1 > x2 || z1 > z2 {
        return Err("La sélection a des bornes inversées.".into());
    }
    Ok([(x2 - x1 + 1) as usize, (z2 - z1 + 1) as usize])
}

fn y_flag(bounds: Option<[i32; 2]>) -> Result<Option<String>, String> {
    let Some([min, max]) = bounds else {
        return Ok(None);
    };
    if min > max || !(-2048..=2047).contains(&min) || !(-2048..=2047).contains(&max) {
        return Err("La plage Y doit être ordonnée et comprise entre -2048 et 2047 blocs.".into());
    }
    Ok(Some(format!("--y-range={min},{max}")))
}

pub(crate) fn quiet_command(executable: &Path) -> Command {
    let mut command = Command::new(executable);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.stdin(Stdio::null());
    command
}

fn drain(mut reader: impl Read, cap: u64) -> io::Result<(Vec<u8>, bool)> {
    let mut bytes = Vec::new();
    reader.by_ref().take(cap).read_to_end(&mut bytes)?;
    let extra = io::copy(&mut reader, &mut io::sink())?;
    Ok((bytes, extra > 0))
}

fn run(command: Command, label: &str) -> Result<Vec<u8>, String> {
    run_bounded(command, label, MAX_CAPTURE_BYTES)
}

fn run_bounded(command: Command, label: &str, cap: u64) -> Result<Vec<u8>, String> {
    run_inner(command, label, cap, None)
}

fn watch_output(
    mut reader: impl Read,
    cap: u64,
    progress: &crate::compact::Progress,
) -> io::Result<(Vec<u8>, bool)> {
    let mut buffer = [0; 8192];
    let mut bytes = Vec::new();
    let mut start = 0;
    loop {
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            return Ok((bytes, false));
        }
        if bytes.len() + n > cap as usize {
            io::copy(&mut reader, &mut io::sink())?;
            return Ok((bytes, true));
        }
        let base = bytes.len();
        bytes.extend_from_slice(&buffer[..n]);
        for (i, &ch) in buffer[..n].iter().enumerate() {
            if ch == b'\n' {
                progress.line(&bytes[start..base + i]);
                start = base + i + 1;
            }
        }
    }
}
pub(crate) fn run_inner(
    mut command: Command,
    label: &str,
    cap: u64,
    watch: Option<&crate::compact::Progress>,
) -> Result<Vec<u8>, String> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{label} n’a pas pu démarrer : {e}"))?;
    let stderr = child.stderr.take().ok_or("Flux d’erreur indisponible.")?;
    let errors = thread::spawn(move || drain(stderr, MAX_CAPTURE_BYTES));
    let pipe = child.stdout.take().ok_or("Sortie indisponible.")?;
    let stdout = match watch {
        Some(progress) => watch_output(pipe, cap, progress),
        None => drain(pipe, cap),
    };
    let status = child
        .wait()
        .map_err(|e| format!("{label} interrompu : {e}"))?;
    let (errors, _) = errors
        .join()
        .map_err(|_| "Lecture du journal interrompue.")?
        .map_err(|e| format!("Journal {label} illisible : {e}"))?;
    let (stdout, truncated) = stdout.map_err(|e| format!("Réponse {label} illisible : {e}"))?;
    if !status.success() {
        if let Some(progress) = watch
            && let Some(message) = progress.storage_failure(&stdout)
        {
            return Err(message);
        }
        let raw = if errors.is_empty() { &stdout } else { &errors };
        let decoded = String::from_utf8_lossy(raw);
        let mut tail: Vec<_> = decoded
            .lines()
            .filter(|line| !line.trim().is_empty())
            .rev()
            .take(14)
            .collect();
        tail.reverse();
        let details: String = tail.join("\n").chars().take(3500).collect();
        return Err(format!("{label} a échoué ({status}).\n{details}"));
    }
    if truncated {
        return Err(format!("{label} a produit un rapport hors limite."));
    }
    Ok(stdout)
}

fn parse_json<T: serde::de::DeserializeOwned>(data: &[u8], label: &str) -> Result<T, String> {
    if data.len() as u64 > MAX_CAPTURE_BYTES {
        return Err(format!("Réponse {label} hors limite."));
    }
    serde_json::from_slice(data).map_err(|e| format!("Rapport {label} illisible : {e}"))
}

#[cfg(test)]
fn preview_dims(bounds: [i32; 4], step: u32) -> Result<[usize; 2], String> {
    let [w, h] = check_bounds(bounds)?;
    if !matches!(step, 1 | 2 | 4) || w > 20 || h > 20 {
        return Err("Résolution ou dimensions d’aperçu invalides.".into());
    }
    let per = 16 / step as usize;
    let [w, h] = [w * per, h * per];
    if w * h > MAX_PREVIEW_SAMPLES {
        return Err("Fenêtre d’aperçu trop grande pour ce niveau de détail.".into());
    }
    Ok([w, h])
}

#[cfg(test)]
fn parse_preview(data: &[u8], bounds: [i32; 4], step: u32) -> Result<Preview, String> {
    let [w, h] = preview_dims(bounds, step)?;
    if data.len() as u64 > MAX_PREVIEW_BYTES {
        return Err("Réponse de carte hors limite.".into());
    }
    let preview: Preview =
        serde_json::from_slice(data).map_err(|e| format!("Rapport de carte illisible : {e}"))?;
    if [
        preview.min_cx,
        preview.min_cz,
        preview.max_cx,
        preview.max_cz,
    ] != bounds
        || preview.step != step
        || preview.cells.len() != h
        || preview.cells.iter().any(|row| row.len() != w)
    {
        return Err("La grille retournée ne correspond pas à la zone demandée.".into());
    }
    check_layer(&preview.block_palette, &preview.block_cells, [w, h])?;
    Ok(preview)
}

#[cfg(test)]
fn check_layer(
    palette: &[String],
    cells: &[Vec<Option<u16>>],
    [w, h]: [usize; 2],
) -> Result<(), String> {
    if palette.len() > 1024
        || (!cells.is_empty()
            && (cells.len() != h
                || cells.iter().any(|row| row.len() != w)
                || cells
                    .iter()
                    .flatten()
                    .flatten()
                    .any(|&i| usize::from(i) >= palette.len())))
    {
        return Err("Couche de blocs de taille ou d’indices invalides.".into());
    }
    Ok(())
}

fn blender_magic(path: &Path) -> Result<(), String> {
    let mut header = [0; 7];
    File::open(path)
        .and_then(|mut f| f.read_exact(&mut header))
        .map_err(|e| format!("Impossible de vérifier le fichier Blender : {e}"))?;
    // Blender 5 writes Zstandard frames with compression. The bridge checks
    // the staged library contents before publishing a compressed scene.
    if &header != b"BLENDER" && !header.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        return Err("Le fichier publié ne contient pas une scène Blender valide.".into());
    }
    Ok(())
}

impl TextureConflict {
    fn valid(&self, count: usize) -> bool {
        !self.texture.is_empty()
            && self.texture.len() <= 266
            && self
                .texture
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-/:".contains(&b))
            && self.winner > 0
            && !self.shadowed.is_empty()
            && self.shadowed.len() < count
            && self.shadowed[0] > self.winner
            && self.shadowed.windows(2).all(|p| p[0] < p[1])
            && self.shadowed.last().is_some_and(|rank| *rank <= count)
    }
}

#[test]
fn validate_texture_conflict_order() {
    let mut entry = TextureConflict {
        texture: "minecraft:block/stone".into(),
        winner: 1,
        shadowed: vec![2, 3],
    };
    assert!(entry.valid(3));
    for ranks in [vec![], vec![1], vec![2, 2], vec![4], vec![3, 2]] {
        entry.shadowed = ranks;
        assert!(!entry.valid(3));
    }
}

fn verify_scene(out: &Path, request: &ExportRequest, result: &ExportResult) -> Result<(), String> {
    let from_report = file(&result.blend)?;
    let actual = file(out)?;
    if !same_path(&actual, &from_report)
        || result.meshes < 1
        || result.quads < 1
        || result.vertices < 4
        || result.blender_version.trim().is_empty()
        || result.open_requested
        || result.open_launched
        || result.origin_xz
            != request
                .origin
                .map_or([request.bounds[0] * 16, request.bounds[1] * 16], |o| {
                    [o[0], o[2]]
                })
        || (result.mode.as_deref() == Some("textured")) != request.assets.is_some()
    {
        return Err("Le rapport Blender ne correspond pas à la scène demandée.".into());
    }
    blender_magic(out)
}

impl Preview {
    pub fn read(
        atlas: &animatic_studio_engine::terrain::Atlas,
        bounds: [i32; 4],
        step: u32,
    ) -> Result<Self, String> {
        let grid = atlas.preview(bounds, step).map_err(|e| e.to_string())?;
        let [min_cx, min_cz, max_cx, max_cz] = bounds;
        Ok(Self {
            min_cx,
            min_cz,
            max_cx,
            max_cz,
            step,
            biome_palette: grid.biomes.palette,
            biome_cells: grid.biomes.cells,
            cells: grid.cells,
            water: grid.water,
            block_palette: grid.blocks.palette,
            block_cells: grid.blocks.cells,
        })
    }
}
impl TerrainTile {
    pub fn read(
        atlas: &animatic_studio_engine::terrain::Atlas,
        key: crate::TerrainKey,
    ) -> Result<Self, String> {
        let grid = atlas.tile(key).map_err(|e| e.to_string())?;
        let (tile_x, tile_z, level, detail_blocks) = key;
        let step_chunks = 1u32 << level;
        let side = 16 * step_chunks as i32;
        Ok(Self {
            tile_x,
            tile_z,
            level,
            detail_blocks,
            step_chunks,
            min_cx: tile_x * side,
            min_cz: tile_z * side,
            cells: grid.cells,
            water: grid.water,
            block_palette: grid.blocks.palette,
            block_cells: grid.blocks.cells,
            biome_palette: grid.biomes.palette,
            biome_cells: grid.biomes.cells,
            unreadable_chunks: grid.unreadable,
            invalid_regions: grid.invalid,
            sampling_limited_cells: grid.limited,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::atomic::{AtomicU64, Ordering},
        time::{SystemTime, UNIX_EPOCH},
    };

    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let dir = env::temp_dir().join(format!(
                "geonexis-native-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed),
            ));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn raster_tuples_nulls_and_ragged_rows() {
        let row = serde_json::json!([[4, "grass"], null, [2, "stone"], [0, "water"]]);
        let raw = serde_json::json!({
            "min_cx": -2, "min_cz": 3, "max_cx": -2, "max_cz": 3, "step":4,
            "cells": vec![row; 4],
        });
        let b = [-2, 3, -2, 3];
        let good = parse_preview(&serde_json::to_vec(&raw).unwrap(), b, 4).unwrap();
        assert_eq!(good.cells[0][0], Some((4, "grass".into())));
        assert_eq!(good.cells[3][1], None);
        let mut wrong = raw;
        wrong["cells"][2].as_array_mut().unwrap().pop();
        assert!(parse_preview(&serde_json::to_vec(&wrong).unwrap(), b, 4).is_err());
    }

    #[test]
    fn raster_supports_block_detail_with_a_bounded_sample_budget() {
        assert_eq!(preview_dims([0, 0, 9, 9], 1), Ok([160, 160]));
        assert_eq!(preview_dims([0, 0, 19, 19], 2), Ok([160, 160]));
        assert!(preview_dims([0, 0, 19, 19], 1).is_err());
        assert!(preview_dims([-1, -1, 0, 0], 3).is_err());
    }

    #[test]
    fn bounds_validate_before_subtraction_and_process_spawn() {
        assert_eq!(check_bounds([-2, 1, 0, 3]), Ok([3, 3]));
        assert!(check_bounds([i32::MIN, 0, i32::MAX, 0]).is_err());
        assert!(check_bounds([3, 0, 2, 0]).is_err());
        assert_eq!(y_flag(None), Ok(None));
        assert_eq!(y_flag(Some([-64, 80])), Ok(Some("--y-range=-64,80".into())));
        assert!(y_flag(Some([0, 2048])).is_err());
    }

    #[test]
    fn output_never_points_into_world_or_at_existing_file() {
        let temp = Scratch::new();
        let world = temp.0.join("Monde Java");
        let region = world.join("dimensions/minecraft/overworld/region");
        fs::create_dir_all(&region).unwrap();
        let dest = temp.0.join("Ma scène.blend");
        assert!(output_paths(&region, &world.join("no.blend"), "blend").is_err());
        assert!(output_paths(&region, &dest, "blend").is_ok());
        fs::write(&dest, b"preserve").unwrap();
        assert!(output_paths(&region, &dest, "blend").is_err());
        assert_eq!(fs::read(dest).unwrap(), b"preserve");
    }

    #[test]
    #[ignore = "Requires Blender and a closed Java 26.3 fixture"]
    fn real_single_tiled() {
        let path = |key: &str| PathBuf::from(env::var_os(key).unwrap());
        let tools = Tools::discover(
            Some(path("GEONEXIS_BIN")),
            Some(path("BLENDER_BIN")),
            Some(path("GX_PY")),
            Some(path("GX_PIPELINE")),
        )
        .unwrap();
        let request = ExportRequest {
            world: path("GX_WORLD"),
            out: path("GX_DEST"),
            bounds: [145, -42, 153, -42],
            y_bounds: None,
            merge_faces: true,
            origin: None,
            rules: Some("box:2335,5,-672,2336,6,-671;inside;individual".into()),
            scene_preset: ScenePreset::Raw,
            assets: Some(path("GX_ASSETS")),
            packs: Vec::new(),
        };
        match tools.export_single_tiled(&request, 1, 1, &[(0, 0)]) {
            crate::JobResult::Blend(Ok(scene)) => {
                assert_eq!(
                    (scene.quads, scene.meshes, scene.vertices, scene.origin_xz),
                    (48, 8, 64, [2320, -672])
                );
                assert_eq!(scene.missing_faces, Some(0));
            }
            crate::JobResult::Blend(Err(e)) | crate::JobResult::SelectPackage(_, e) => {
                panic!("{e}")
            }
            _ => panic!("expected a single blend"),
        }
        assert!(matches!(
            tools.export_single_tiled(&request, 1, 1, &[]),
            crate::JobResult::Blend(Err(_))
        ));
    }

    #[test]
    fn blend_report_must_match_expected_anchor_and_file_contents() {
        let temp = Scratch::new();
        let filename = temp.0.join("nouveau.blend");
        let request = ExportRequest {
            world: temp.0.clone(),
            out: filename.clone(),
            bounds: [-1, 1, 0, 1],
            y_bounds: None,
            merge_faces: true,
            origin: None,
            rules: None,
            scene_preset: ScenePreset::Raw,
            assets: None,
            packs: Vec::new(),
        };
        let mut report: ExportResult = serde_json::from_value(serde_json::json!({
            "blend":filename, "meshes":1, "quads":2, "vertices":6, "blender_version":"4.3.2",
            "origin_xz":[-16,16], "open_requested":false, "open_launched":false,
        }))
        .unwrap();
        fs::write(&filename, b"NOTBLEND").unwrap();
        assert!(verify_scene(&filename, &request, &report).is_err());
        fs::write(&filename, b"BLENDER fixture").unwrap();
        assert!(verify_scene(&filename, &request, &report).is_ok());
        report.open_launched = true;
        assert!(verify_scene(&filename, &request, &report).is_err());
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires a closed Java world and the original CLI"]
fn map_route() {
    use std::time::Instant;
    let world = PathBuf::from(env::var_os("MAP_WORLD").unwrap());
    let tools = Tools {
        engine: env::var_os("MAP_ENGINE").unwrap().into(),
        blender: None,
        python: None,
        pipeline: PathBuf::new(),
    };
    let atlas = animatic_studio_engine::terrain::Atlas::new(
        animatic_studio_engine::world::region_dir(&world).unwrap(),
    );
    let mut measurements = [Vec::new(), Vec::new(), Vec::new()];
    let mut samples = 0;
    for key in [(4, -2, 1, 16), (9, -3, 0, 16), (9, -3, 0, 4), (9, -3, 0, 2)] {
        let now = Instant::now();
        let old = tools.map_tile(&world, key).unwrap();
        measurements[0].push(now.elapsed().as_micros());
        for series in &mut measurements[1..] {
            let now = Instant::now();
            let tile = TerrainTile::read(&atlas, key).unwrap();
            series.push(now.elapsed().as_micros());
            assert_eq!(tile.cells, old.cells);
            assert_eq!(tile.block_cells, old.block_cells);
            assert_eq!(tile.block_palette, old.block_palette);
            assert_eq!(tile.biome_cells, old.biome_cells);
            assert_eq!(tile.biome_palette, old.biome_palette);
            assert_eq!(tile.unreadable_chunks, 0);
        }
        samples += old.cells.iter().map(Vec::len).sum::<usize>();
    }
    for dx in 0..24 {
        let bounds = [145 + dx, -42, 152 + dx, -35];
        let now = Instant::now();
        let old = tools.preview(&world, bounds, 1).unwrap();
        measurements[0].push(now.elapsed().as_micros());
        for series in &mut measurements[1..] {
            let now = Instant::now();
            let local = Preview::read(&atlas, bounds, 1).unwrap();
            series.push(now.elapsed().as_micros());
            assert_eq!(local.cells, old.cells);
            assert_eq!(local.block_palette, old.block_palette);
            assert_eq!(local.block_cells, old.block_cells);
        }
        samples += old.cells.iter().map(Vec::len).sum::<usize>();
    }
    for (name, times) in ["cli", "atlas", "repeat"].iter().zip(&mut measurements) {
        let total = times.iter().sum::<u128>();
        let pans = &mut times[4..];
        pans.sort_unstable();
        println!(
            "{name}: total {total} us, pan p50 {} p95 {} us",
            pans[11], pans[22]
        );
    }
    println!("{samples} samples, (hits,misses,bytes) {:?}", atlas.stats());
}
