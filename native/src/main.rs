#![forbid(unsafe_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod backend;
mod compact;
mod connector;
mod estimate;
mod filters;
mod map;
mod motion;
mod navigation;
mod presets;
mod project;
mod scout;
mod sectors;
mod stage;
mod studio;
mod takes;
mod welt;

use backend::{Dimension, ExportRequest, ExportResult, ObjResult, TiledResult, Tools, WorldInfo};
use eframe::egui;
use map::{MapQuality, MapViewport};
use presets::{Format, NamedPreset, Preset, ScenePreset, Visual};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

const ACCENT: egui::Color32 = egui::Color32::from_rgb(106, 184, 255);
const WARN: egui::Color32 = egui::Color32::from_rgb(233, 178, 107);
const MUTED: egui::Color32 = egui::Color32::from_rgb(148, 166, 173);
const MAX_CHUNK: i32 = 1_874_999;
const MIN_CHUNK: i32 = -1_875_000;
const TEXTURED_SINGLE_TARGET: u64 = 8;
const MAX_PACKS: usize = 15; // The sixteenth source is the client.

#[derive(Default, Debug)]
struct Args {
    stage: bool,
    workspace: Option<stage::Mode>,
    project: Option<PathBuf>,
    client: Option<PathBuf>,
    packs: Vec<PathBuf>,
    register: bool,
    mcp: bool,
    studio: bool,
    edit: bool,
    allow_export: bool,
    background: Option<PathBuf>,
    episode_work: Option<PathBuf>,
    scene: Option<PathBuf>,
    sectors: Option<PathBuf>,
    world: Option<PathBuf>,
    engine: Option<PathBuf>,
    blender: Option<PathBuf>,
    python: Option<PathBuf>,
    pipeline: Option<PathBuf>,
}

fn parse_args(args: impl IntoIterator<Item = std::ffi::OsString>) -> Result<Option<Args>, String> {
    let mut args = args.into_iter();
    let mut opts = Args::default();
    while let Some(k) = args.next() {
        let dst = match k.to_str() {
            Some("--register") => {
                opts.register = true;
                continue;
            }
            Some(space @ ("--stage" | "--storyboard" | "--animatic")) if !opts.stage => {
                opts.workspace = Some(match space {
                    "--storyboard" => stage::Mode::Board,
                    "--animatic" => stage::Mode::Film,
                    _ => stage::Mode::Stage,
                });
                opts.stage = true;
                continue;
            }
            Some("--studio") => {
                opts.studio = true;
                continue;
            }
            Some("--mcp") => {
                opts.mcp = true;
                continue;
            }
            Some("--edit") => {
                opts.edit = true;
                continue;
            }
            Some("--allow-export") => {
                opts.allow_export = true;
                continue;
            }
            Some("--background-check") => &mut opts.background,
            Some("--episode-work") => &mut opts.episode_work,
            Some("--project") => &mut opts.project,
            Some("--client") => &mut opts.client,
            Some("--pack") => {
                opts.packs.push(args.next().ok_or("Pack absent.")?.into());
                continue;
            }
            Some("--scene") => &mut opts.scene,
            Some("--sectors") => &mut opts.sectors,
            Some("--world") => &mut opts.world,
            Some("--engine" | "--geonexis") => &mut opts.engine,
            Some("--blender") => &mut opts.blender,
            Some("--python") => &mut opts.python,
            Some("--pipeline") => &mut opts.pipeline,
            Some("--help" | "-h") => return Ok(None),
            _ => return Err(format!("option inconnue : {}", k.to_string_lossy())),
        };
        if dst.is_some() {
            return Err(format!("option répétée : {}", k.to_string_lossy()));
        }
        let value = args
            .next()
            .ok_or_else(|| format!("chemin requis pour {}", k.to_string_lossy()))?;
        *dst = Some(PathBuf::from(value));
    }
    if opts.background.is_some() && opts.episode_work.is_some()
        || (opts.background.is_some() || opts.episode_work.is_some())
            && (opts.project.is_none()
                || opts.stage
                || opts.mcp
                || opts.register
                || opts.world.is_some()
                || opts.scene.is_some()
                || opts.sectors.is_some())
        || (opts.stage && (opts.project.is_none() || opts.mcp || opts.register))
        || (opts.mcp && opts.register)
        || (opts.register || opts.mcp) && opts.project.is_none() && !opts.studio
        || opts.studio
            && (!opts.mcp
                || opts.project.is_some()
                || opts.edit
                || opts.allow_export
                || opts.engine.is_some()
                || opts.blender.is_some()
                || opts.python.is_some()
                || opts.pipeline.is_some())
        || !opts.mcp && (opts.edit || opts.allow_export)
        || !opts.register && (opts.client.is_some() || !opts.packs.is_empty())
        || opts.mcp && (opts.world.is_some() || opts.scene.is_some() || opts.sectors.is_some())
    {
        return Err("Arguments de projet incompatibles.".into());
    }
    Ok(Some(opts))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PreviewJob {
    world: PathBuf,
    revision: u64,
    bounds: [i32; 4],
    step: u32,
}

type TerrainKey = (i32, i32, u8, u8);
type MapRead = std::sync::Arc<animatic_studio_engine::terrain::Atlas>;

enum JobResult {
    Usd(Result<String, String>),
    CenterHeight(Result<i32, String>),
    World(u64, Result<WorldInfo, String>),
    Preview(PreviewJob, Result<std::sync::Arc<map::MapRaster>, String>),
    Terrain(u64, TerrainKey, Result<Box<map::Prepared>, String>),
    MapColors(u64, Result<map::MaterialColors, String>),
    Obj(Result<ObjResult, String>, PathBuf),
    Blend(Result<ExportResult, String>),
    Regions(Result<(usize, PathBuf), String>),
    SelectPackage(PathBuf, String),
    Tiled(Result<TiledResult, String>),
}

struct Notice {
    message: String,
    warn: bool,
}

impl Notice {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            warn: false,
        }
    }
    fn error(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            warn: true,
        }
    }
}

struct SmokeWindow {
    report: PathBuf,
    deadline: Instant,
    preview: Option<serde_json::Value>,
    preview_frame_rendered: bool,
    motion: Option<Vec<Instant>>,
    measured_centers: usize,
    terrain_mode: bool,
    terrain_hd: bool,
    expected_texture_block: Option<String>,
    jump: Option<[i32; 2]>,
    overview: Option<serde_json::Value>,
}

fn clients_in(appdata: &Path) -> Vec<(String, PathBuf)> {
    let launcher = appdata.join("ModrinthApp").join("meta").join("versions");
    let mut found = Vec::new();
    for version in ["26.3", "26.4"] {
        let jar_name = format!("{version}.jar");
        let vanilla = appdata
            .join(".minecraft")
            .join("versions")
            .join(version)
            .join(&jar_name);
        let mut candidates = vec![vanilla];
        if let Ok(entries) = std::fs::read_dir(&launcher) {
            let prefix = format!("{version}-");
            let mut modrinth: Vec<_> = entries
                .flatten()
                .filter_map(|entry| {
                    let name = entry.file_name().into_string().ok()?;
                    let loader = name.strip_prefix(&prefix)?;
                    if loader.is_empty() || !loader.bytes().all(|x| x.is_ascii_digit() || x == b'.')
                    {
                        return None;
                    }
                    Some(entry.path().join(format!("{name}.jar")))
                })
                .collect();
            modrinth.sort();
            candidates.extend(modrinth);
        }
        if let Some(path) = candidates.into_iter().find(|p| p.is_file()) {
            found.push((version.to_owned(), path));
        }
    }
    found
}

struct Studio {
    home: studio::home::Home,
    at_home: bool,
    session: studio::Session,
    projection: Option<studio::projection::Desk>,
    stage: stage::Stage,
    create_at: Option<(PathBuf, PathBuf)>,
    desk: studio::Desk,
    tx: Sender<JobResult>,
    rx: Receiver<JobResult>,
    atlas: Option<std::sync::Arc<animatic_studio_engine::terrain::Atlas>>,
    tools: Option<Tools>,
    args: Args,
    viewport: MapViewport,
    world: Option<PathBuf>,
    world_root: Option<PathBuf>,
    library: studio::Library,
    world_version: Option<String>,
    level_map: animatic_studio_engine::world::LevelMap,
    dimensions: Vec<Dimension>,
    active_dimension: usize,
    revision: u64,
    show_grid: bool,
    world_detail: bool,
    map_quality: MapQuality,
    biome_view: bool,
    world_loading: bool,
    smoke: Option<SmokeWindow>,
    desired: Option<PreviewJob>,
    preview_at: Instant,
    map_paused: bool,
    preview_running: Option<(PreviewJob, MapRead)>,
    preview_cache: map::Frames,
    tile_running: BTreeMap<(u64, TerrainKey), MapRead>,
    tile_failed: VecDeque<TerrainKey>,
    tile_issue: Option<String>,
    palette_source: (Option<PathBuf>, Vec<PathBuf>),
    palette_revision: u64,
    palette_running: bool,
    palette_blocks: BTreeSet<String>,
    palette_checked: BTreeSet<String>,
    map_biomes: BTreeSet<String>,
    checked_biomes: BTreeSet<String>,
    palette_colors: map::MaterialColors,
    palette_at: Instant,
    palette_error: Option<String>,
    advanced_open: bool,
    tp_open: bool,
    editing_fg: bool,
    foreground: BTreeSet<(i32, i32)>,
    foreground_selection: Option<([i32; 4], u8)>,
    preset_open: bool,
    preset_items: Vec<NamedPreset>,
    regions: Vec<Preset>,
    preset_index: usize,
    scene_search: String,
    exporting: bool,
    usd_animation: bool,
    usd_materialx: bool,
    work_dir: Option<PathBuf>,
    compact_progress: Option<std::sync::Arc<compact::Progress>>,
    notice: Notice,
    preview_warning: Option<String>,
    selected: Option<[i32; 4]>,
    block_mode: bool,
    pending_center: Option<studio::CenterRequest>,
    bounds_input: [String; 4],
    bounds_edit: bool,
    bounds_error: Option<String>,
    goto_input: String,
    format: Format,
    tile_side: u8,
    tile_workers: u8,
    merge_faces: bool,
    compact: bool,
    instances: bool,
    dense: bool,
    focus: bool,
    entity_types: Vec<String>,
    motion: motion::Motion,
    filters: filters::Filters,
    scene_preset: ScenePreset,
    visual: Visual,
    assets: Option<PathBuf>,
    assets_pinned: bool,
    detected_clients: Vec<(String, PathBuf)>,
    open_when_ready: bool,
    progressive: bool,
    appearance: animatic_studio_engine::appearance::Appearance,
    ray_partition: bool,
    face_fusion: bool,
    no_fusion: String,
    first_wins_packs: Vec<PathBuf>,
    lot: Option<sectors::Lot>,
    pack_scan: studio::PackScan,
    last_blend: Option<ExportResult>,
    crop_y: bool,
    min_y: String,
    max_y: String,
}

impl Studio {
    fn new(cc: &eframe::CreationContext<'_>, mut args: Args) -> Self {
        studio::theme::init(&cc.egui_ctx);
        let (tx, rx) = mpsc::channel();
        let smoke = match (
            std::env::var_os("GEONEXIS_NATIVE_SMOKE_WORLD"),
            std::env::var_os("GEONEXIS_NATIVE_SMOKE_REPORT"),
        ) {
            (Some(world), Some(report)) => {
                args.world = Some(world.into());
                Some(SmokeWindow {
                    report: report.into(),
                    deadline: Instant::now() + Duration::from_secs(30),
                    preview: None,
                    preview_frame_rendered: false,
                    measured_centers: 0,
                    motion: std::env::var_os("GEONEXIS_NATIVE_SMOKE_MOTION").map(|_| Vec::new()),
                    terrain_mode: std::env::var_os("GEONEXIS_NATIVE_SMOKE_TERRAIN").is_some(),
                    terrain_hd: std::env::var_os("GEONEXIS_NATIVE_SMOKE_TERRAIN_HD").is_some(),
                    expected_texture_block: std::env::var("GEONEXIS_NATIVE_SMOKE_TEXTURE_BLOCK")
                        .ok(),
                    jump: std::env::var("GEONEXIS_NATIVE_SMOKE_BLOCK_XZ")
                        .ok()
                        .and_then(|value| parse_block_center(&value).ok()),
                    overview: None,
                })
            }
            _ => None,
        };
        let tools = Tools::discover(
            args.engine.clone(),
            args.blender.clone(),
            args.python.clone(),
            args.pipeline.clone(),
        );
        studio::theme::tool_status(&cc.egui_ctx, tools.as_ref().ok());
        let notice = match &tools {
            Ok(_) => Notice::new("Choisis un dossier de monde Java ou un dossier region."),
            Err(e) => Notice::error(format!("{e} · Indique le moteur dans le menu Outils.")),
        };
        let mut app = Self {
            home: Default::default(),
            session: Default::default(),
            projection: None,
            at_home: args.project.is_none()
                && args.scene.is_none()
                && args.sectors.is_none()
                && args.world.is_none(),
            stage: stage::Stage::new(cc.wgpu_render_state.clone(), args.workspace),
            create_at: None,
            desk: studio::Desk::start(),
            tx,
            rx,
            tools: tools.ok(),
            world: None,
            world_root: None,
            library: Default::default(),
            world_version: None,
            level_map: Default::default(),
            dimensions: Vec::new(),
            active_dimension: 0,
            revision: 0,
            show_grid: true,
            world_detail: true,
            map_quality: MapQuality::Balanced,
            biome_view: false,
            world_loading: false,
            smoke,
            args,
            viewport: MapViewport::default(),
            desired: None,
            atlas: None,
            preview_at: Instant::now(),
            map_paused: false,
            preview_running: None,
            preview_cache: Default::default(),
            tile_running: BTreeMap::new(),
            tile_failed: VecDeque::new(),
            tile_issue: None,
            palette_source: Default::default(),
            palette_revision: 0,
            palette_running: false,
            palette_blocks: BTreeSet::new(),
            palette_checked: BTreeSet::new(),
            map_biomes: BTreeSet::new(),
            checked_biomes: BTreeSet::new(),
            palette_colors: Default::default(),
            palette_at: Instant::now(),
            palette_error: None,
            advanced_open: false,
            tp_open: false,
            editing_fg: false,
            foreground: BTreeSet::new(),
            foreground_selection: None,
            preset_open: false,
            preset_items: Vec::new(),
            regions: Vec::new(),
            preset_index: 0,
            scene_search: String::new(),
            exporting: false,
            usd_animation: false,
            usd_materialx: false,
            work_dir: None,
            compact_progress: None,
            notice,
            preview_warning: None,
            selected: None,
            block_mode: false,
            pending_center: None,
            bounds_input: Default::default(),
            bounds_edit: false,
            bounds_error: None,
            goto_input: "0 0".into(),
            format: Format::default(),
            tile_side: 2,
            tile_workers: 1,
            merge_faces: true,
            compact: true,
            instances: true,
            dense: true,
            focus: false,
            entity_types: Vec::new(),
            motion: Default::default(),
            filters: Default::default(),
            scene_preset: ScenePreset::default(),
            visual: Visual::default(),
            assets: None,
            assets_pinned: false,
            detected_clients: std::env::var_os("APPDATA")
                .map_or_else(Vec::new, |p| clients_in(Path::new(&p))),
            open_when_ready: true,
            progressive: false,
            appearance: Default::default(),
            ray_partition: false,
            face_fusion: true,
            no_fusion: String::new(),
            first_wins_packs: Vec::new(),
            lot: None,
            pack_scan: Default::default(),
            last_blend: None,
            crop_y: false,
            min_y: "-64".into(),
            max_y: "319".into(),
        };
        if app.smoke.is_some() && std::env::var_os("GEONEXIS_NATIVE_SMOKE_BIOMES").is_some() {
            app.biome_view = true;
            app.viewport.set_biome_view(true);
        }
        if app.smoke.is_some()
            && !app.biome_view
            && std::env::var_os("GEONEXIS_NATIVE_SMOKE_ELEVATION").is_some()
        {
            app.viewport.set_elevation(true);
        }
        if let Some(path) = app.args.world.clone() {
            app.use_world(path, &cc.egui_ctx);
        }
        if let Some(path) = app.args.sectors.take() {
            app.select_lot(path);
        }
        if let (Some(path), Some(tools)) = (app.args.scene.take(), app.tools.as_ref()) {
            app.notice = match tools.open_blender(&path) {
                Ok(()) => Notice::new(format!("Blender lancé pour {}", path.display())),
                Err(e) => Notice::error(e),
            };
        }
        app
    }
}

const STUDIO_VERSION: &str = "2.5.1-beta";
fn display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn parse_block_center(text: &str) -> Result<[i32; 2], String> {
    let text = text.replace(['−', '–'], "-").replace(',', " ");
    let mut nums = text.split_whitespace();
    let mut result = [0; 2];
    for n in &mut result {
        *n = nums
            .next()
            .and_then(|n| n.parse::<i32>().ok())
            .filter(|&b| (MIN_CHUNK..=MAX_CHUNK).contains(&b.div_euclid(16)))
            .ok_or("Deux coordonnées en blocs sont attendues : X Z.")?;
    }
    if nums.next().is_some() {
        return Err("Indique uniquement X et Z.".into());
    }
    Ok(result)
}

fn parse_bounds(fields: &[String; 4]) -> Result<[i32; 4], String> {
    let mut bounds = [0; 4];
    for (n, e) in bounds.iter_mut().zip(fields) {
        *n = e
            .trim()
            .replace('−', "-")
            .parse::<i32>()
            .ok()
            .filter(|x| (MIN_CHUNK..=MAX_CHUNK).contains(x))
            .ok_or("Les quatre bornes doivent être des chunks Java.")?;
    }
    if bounds[0] > bounds[2] || bounds[1] > bounds[3] {
        return Err("Les bornes minimum et maximum sont inversées.".into());
    }
    Ok(bounds)
}

fn parse_y_bounds(min: &str, max: &str) -> Result<[i32; 2], String> {
    let parse = |s: &str| {
        s.trim()
            .replace('−', "-")
            .parse::<i32>()
            .ok()
            .filter(|n| (-2048..=2047).contains(n))
    };
    let lo = parse(min).ok_or("Y min doit être un entier entre -2048 et 2047.")?;
    let hi = parse(max).ok_or("Y max doit être un entier entre -2048 et 2047.")?;
    if lo > hi {
        return Err("Y min doit être inférieur ou égal à Y max.".into());
    }
    Ok([lo, hi])
}

fn count_chunks([x1, z1, x2, z2]: [i32; 4]) -> u64 {
    let width = i64::from(x2) - i64::from(x1) + 1;
    let depth = i64::from(z2) - i64::from(z1) + 1;
    (width.max(0) * depth.max(0)) as u64
}

fn byte_size(n: u64) -> String {
    if n < 1024 {
        format!("{n} o")
    } else {
        format!("{:.1} Mio", n as f64 / (1024.0 * 1024.0))
    }
}

fn far_future() -> Instant {
    Instant::now() + Duration::from_secs(31_536_000)
}

fn main() -> eframe::Result<()> {
    let args = match parse_args(std::env::args_os().skip(1)) {
        Ok(Some(args)) => args,
        Ok(None) => {
            println!(
                "Usage : animatic-studio-native [--project <dossier> [--stage | --storyboard | --animatic]] [--mcp --studio | --mcp [--edit] [--allow-export] | --register --world <monde> [--client <jar>] [--pack <pack>]] [--scene <fichier.blend>] [--sectors <lot>] [--world <dossier>] [--engine <exe>] [--blender <exe>] [--python <exe>] [--pipeline <script>]"
            );
            return Ok(());
        }
        Err(e) => {
            eprintln!("animatic-studio-native : {e}");
            std::process::exit(2);
        }
    };
    if let Some(job) = args.background.as_ref().or(args.episode_work.as_ref()) {
        let run = || -> project::R<()> {
            let root = args.project.as_deref().ok_or("Projet requis.")?;
            let id = job.to_str().ok_or("Tâche invalide.")?;
            let tools = Tools::discover(args.engine, args.blender, args.python, args.pipeline)?;
            let project = project::Project::open(root, tools)?;
            if args.episode_work.is_some() {
                project::episode::run(&project, id)
            } else {
                project::background::run(&project, id)
            }
        };
        if let Err(error) = run() {
            eprintln!("Animatic Studio · {error}");
            std::process::exit(2);
        }
        return Ok(());
    }
    if args.mcp || args.register {
        if let Err(e) = connector::run(&args) {
            eprintln!("Animatic Studio · {e}");
            std::process::exit(2)
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1420.0, 850.0])
            .with_min_inner_size([820.0, 550.0])
            .with_app_id("Animatic Studio")
            .with_title(format!(
                "Animatic Studio   /   {STUDIO_VERSION}   /   Accueil"
            )),
        ..Default::default()
    };
    eframe::run_native(
        "Animatic Studio",
        options,
        Box::new(move |cc| Ok(Box::new(Studio::new(cc, args)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discovers_only_exact_game_prefixes() {
        let base = std::env::temp_dir().join(format!(
            "geonexis-client-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let folder = base.join("ModrinthApp").join("meta").join("versions");
        for name in ["126.4-0.20.1", "26.4-experimental", "26.3-0.20.1"] {
            std::fs::create_dir_all(folder.join(name)).unwrap();
            std::fs::write(folder.join(name).join(format!("{name}.jar")), []).unwrap();
        }
        let paths = clients_in(&base);
        for name in ["126.4-0.20.1", "26.4-experimental", "26.3-0.20.1"] {
            std::fs::remove_file(folder.join(name).join(format!("{name}.jar"))).unwrap();
            std::fs::remove_dir(folder.join(name)).unwrap();
        }
        for directory in [
            folder.clone(),
            folder.parent().unwrap().into(),
            folder.parent().unwrap().parent().unwrap().into(),
            base,
        ] {
            std::fs::remove_dir(directory).unwrap();
        }
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].0, "26.3");
        assert!(paths[0].1.ends_with("26.3-0.20.1.jar"));
    }
    #[test]
    fn block_center_floors_at_negative_coords() {
        assert_eq!(parse_block_center("−1, -17"), Ok([-1, -17]));
        assert!(parse_block_center("0 1 2").is_err());
        assert!(parse_block_center("30000000 0").is_err());
    }
    #[test]
    fn export_area_is_inclusive_and_never_uses_i32_product() {
        assert_eq!(count_chunks([-1, -2, 0, 0]), 6);
        assert_eq!(
            count_chunks([MIN_CHUNK, MIN_CHUNK, MAX_CHUNK, MAX_CHUNK]),
            14_062_500_000_000
        );
        assert!(parse_bounds(&["2".into(), "0".into(), "1".into(), "0".into()]).is_err());
    }
    #[test]
    fn vertical_crop_is_inclusive_and_rejects_bad_endpoints() {
        assert_eq!(parse_y_bounds("−64", "319"), Ok([-64, 319]));
        assert_eq!(parse_y_bounds("20", "20"), Ok([20, 20]));
        assert!(parse_y_bounds("20", "19").is_err());
        assert!(parse_y_bounds("0", "2048").is_err());
    }
    #[test]
    fn parse_options_requires_paths_and_refuses_duplicate_keys() {
        assert!(parse_args(["--world".into()]).is_err());
        assert!(parse_args(["--world".into(), "a".into(), "--world".into(), "b".into()]).is_err());
        assert!(parse_args(["--help".into()]).unwrap().is_none());
    }
}
