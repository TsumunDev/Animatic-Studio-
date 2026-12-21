use super::*;
use crate::{Dimension, Tools, Visual};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

fn studio() -> (Studio, egui::Context) {
    let ctx = egui::Context::default();
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    let mut app = Studio::new(&cc, Default::default());
    app.format = Format::Blend;
    app.block_mode = true;
    app.dimensions = ["minecraft:overworld", "example:abyss"]
        .map(|id| Dimension {
            id: id.into(),
            region_dir: "unused/region".into(),
            chunk_bounds: Some([-32, -32, 31, 31]),
            chunk_count: 4096,
            regions: Vec::new(),
        })
        .into();
    app.set_dimension(0, &ctx);
    (app, ctx)
}

fn select(app: &mut Studio, coords: [&str; 4]) {
    app.bounds_input = coords.map(str::to_owned);
    app.apply_bounds_input().unwrap();
}

#[test]
fn exact_crop_survives_presets_and_refuses_silent_expansion() {
    let (mut app, _) = studio();
    select(&mut app, ["−2", "-1", "1", "2"]);
    let chunks = [-1, -1, 0, 0];
    assert_eq!(app.selected, Some(chunks));
    assert!(app.export_crop(chunks, false).is_err());
    assert!(app.export_crop([0; 4], true).is_err());
    let saved = app.make_preset();
    crate::presets::validate(&saved).unwrap();
    select(&mut app, ["-16", "-16", "15", "15"]);
    assert_eq!(app.export_crop(chunks, false), Ok(None));
    app.apply_preset(saved);
    assert_eq!(app.export_crop(chunks, true), Ok(Some([-2, -1, 1, 2])));
    for bad in [
        ["-1", "0", "-2", "0"],
        ["0", "0", "30000000", "0"],
        ["0", "?", "0", "0"],
    ] {
        app.bounds_input = bad.map(str::to_owned);
        assert!(app.apply_bounds_input().is_err());
        assert_eq!(app.selected_blocks(), Some([-2, -1, 1, 2]));
    }
}

#[test]
fn stale_center_cannot_overwrite_a_new_selection_or_manual_origin() {
    let (mut app, _) = studio();
    let a = ["-2", "-1", "1", "2"];
    select(&mut app, a);
    let start = |app: &mut Studio| {
        app.pending_center = Some(CenterRequest {
            read: app.atlas.as_ref().unwrap().request(),
            prior: app.filters.origin,
            bounds: app.selected_blocks().unwrap(),
        });
        assert!(app.export_crop(app.selected.unwrap(), true).is_err());
    };
    start(&mut app);
    select(&mut app, ["-3", "-2", "2", "3"]);
    select(&mut app, a);
    app.finish_center(Ok(44));
    assert_eq!(app.filters.origin, None);
    start(&mut app);
    app.filters.origin = Some([9, 6, 3]);
    app.finish_center(Ok(44));
    assert_eq!(app.filters.origin, Some([9, 6, 3]));
    start(&mut app);
    app.finish_center(Ok(-112));
    assert_eq!(app.filters.origin, Some([-1, -112, 0]));
}

#[test]
fn pan_pause_and_dimension_switch_release_old_jobs_without_warnings() {
    let (mut app, ctx) = studio();
    let atlas = app.atlas.clone().unwrap();
    app.viewport.go_to_block([1, 1]);
    app.schedule_preview(&ctx);
    let job = app.desired.clone().unwrap();
    let preview = atlas.request();
    app.preview_running = Some((job.clone(), preview.clone()));
    app.viewport.go_to_block([-4000, 4000]);
    app.schedule_preview(&ctx);
    assert!(preview.cancelled());
    let key = (app.revision, (0, 0, 0, 16));
    let tile = atlas.request();
    app.tile_running.insert(key, tile.clone());
    app.set_map_paused(true, &ctx);
    assert!(tile.cancelled());
    assert!(app.desired.is_none());
    assert!(!atlas.cancelled());
    app.tx
        .send(JobResult::Preview(job, Err("stale".into())))
        .unwrap();
    app.tx
        .send(JobResult::Terrain(key.0, key.1, Err("stale".into())))
        .unwrap();
    app.palette_running = true;
    app.tx
        .send(JobResult::MapColors(
            app.palette_revision,
            Err("stale".into()),
        ))
        .unwrap();
    app.first_wins_packs.push("changed-pack".into());
    app.kick_map_palette(&ctx);
    app.pump(&ctx);
    assert!(app.preview_running.is_none() && app.tile_running.is_empty());
    assert!(
        app.preview_warning.is_none() && app.tile_issue.is_none() && app.palette_error.is_none()
    );
    app.set_map_paused(false, &ctx);
    assert_eq!(
        app.desired.as_ref().unwrap().bounds,
        app.viewport.detail_bounds().unwrap()
    );
    select(&mut app, ["-2", "-1", "1", "2"]);
    app.bounds_edit = true;
    app.foreground.insert((0, 0));
    app.filters.origin = Some([2, 400, 3]);
    app.set_dimension(1, &ctx);
    assert!(!app.bounds_edit && app.selected.is_none() && app.selected_blocks().is_none());
    assert!(app.foreground.is_empty() && app.filters.origin.is_none());
    assert!(app.desired.is_none());
}

#[test]
#[ignore = "requires generate_gallery.py, client, Blender and a new output directory"]
fn animated_gallery_usd() {
    animated_fixture_usd("gallery", 8, 2, 3);
}

#[test]
#[ignore = "requires generate_mobs.py, Blender, bridge, engine and client JAR"]
fn animated_mobs_usd() {
    animated_fixture_usd("mobs", 22, 22, 0);
}

fn animated_fixture_usd(name: &str, models: usize, moving: usize, plants: usize) {
    let (mut app, ctx) = studio();
    let path = |key| PathBuf::from(std::env::var_os(key).unwrap());
    let dest = path("GX_GALLERY");
    std::fs::create_dir(&dest).unwrap();
    app.tools = Some(
        Tools::discover(
            Some(path("GEONEXIS_BIN")),
            Some(path("BLENDER_BIN")),
            None,
            Some(path("GX_PIPELINE")),
        )
        .unwrap(),
    );
    app.assets = Some(path("GX_ASSETS"));
    app.assets_pinned = true;
    app.open_when_ready = false;
    let wait = |app: &mut Studio| {
        let deadline = Instant::now() + Duration::from_secs(120);
        while app.exporting || app.world_loading {
            app.pump(&ctx);
            assert!(Instant::now() < deadline, "{}", app.notice.message);
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    app.use_world(path("GX_WORLD"), &ctx);
    wait(&mut app);
    let manifest =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../fixtures/{name}.json"));
    let load = |file: &std::path::Path| {
        crate::presets::load_all(file)
            .unwrap()
            .remove(0)
            .loaded
            .preset
    };
    let preset = load(&manifest);
    app.apply_preset(preset.clone());
    let source = dest.join("Gallery.blend");
    app.export_with_destination(&ctx, |_| Some(source.clone()));
    assert!(app.exporting, "{}", app.notice.message);
    app.entity_types.clear();
    app.motion = Default::default();
    wait(&mut app);
    let stats = &app
        .last_blend
        .as_ref()
        .expect(&app.notice.message)
        .resources;
    assert_eq!(stats.entity_models, Some(models));
    assert_eq!(stats.moving_entities, Some(moving));
    assert_eq!(stats.moving_blocks.unwrap_or(0), plants);
    app.usd_animation = true;
    app.usd_materialx = true;
    app.begin_usd(&ctx, source.clone(), dest.clone());
    wait(&mut app);
    assert!(!app.notice.warn, "{}", app.notice.message);
    let settings = dest.join("Gallery-usd-animation/settings.json");
    let restored = load(&settings);
    assert_eq!(restored.motion, preset.motion);
    assert_eq!(restored.entity_types, preset.entity_types);
    assert_eq!(restored.filters, preset.filters);
    assert_eq!(restored.block_bounds, preset.block_bounds);
    app.apply_preset(restored);
    assert_eq!(app.motion, preset.motion);
    assert_eq!(app.selected_blocks(), preset.block_bounds);
    let before = std::fs::read(&settings).unwrap();
    app.begin_usd(&ctx, source, dest);
    wait(&mut app);
    assert!(app.notice.warn);
    assert_eq!(std::fs::read(settings).unwrap(), before);
}

#[test]
#[ignore = "requires a closed Java 26.3 save with Data.spawn"]
fn saved_map_spawn() {
    let path = std::env::var_os("GX_SAVE").unwrap();
    let level =
        animatic_studio_engine::world::probe_level_map(std::path::Path::new(&path)).unwrap();
    assert!(level.data_version.is_some());
    assert_eq!(level.spawn.unwrap().dimension, "minecraft:overworld");
}

#[test]
#[ignore = "requires generate_demo.py --map-dimensions, Blender, bridge, engine and client JAR"]
fn real_block_selection() {
    let (mut app, ctx) = studio();
    let path = |key| PathBuf::from(std::env::var_os(key).unwrap());
    let dest = path("GX_DEST");
    assert!(!dest.exists());
    app.tools = Some(
        Tools::discover(
            Some(path("GEONEXIS_BIN")),
            Some(path("BLENDER_BIN")),
            None,
            Some(path("GX_PIPELINE")),
        )
        .unwrap(),
    );
    app.assets = Some(path("GX_ASSETS"));
    app.assets_pinned = true;
    app.visual = Visual::Textured;
    app.open_when_ready = false;
    app.crop_y = true;
    app.min_y = "1".into();
    app.max_y = "1".into();
    let wait = |app: &mut Studio, busy: fn(&Studio) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(90);
        while busy(app) {
            app.pump(&ctx);
            assert!(Instant::now() < deadline, "{}", app.notice.message);
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    app.use_world(path("GX_WORLD"), &ctx);
    wait(&mut app, |s| s.world_loading);
    assert!(app.world.is_some(), "{}", app.notice.message);
    for (id, y) in [("geonexis:abyss", -119), ("geonexis:sky", 393)] {
        let index = app.dimensions.iter().position(|d| d.id == id).unwrap();
        app.set_dimension(index, &ctx);
        assert!(app.filters.origin.is_none() && app.selected.is_none());
        select(&mut app, ["-2", "-1", "1", "2"]);
        app.request_center(app.selected_blocks().unwrap(), &ctx);
        wait(&mut app, |s| s.pending_center.is_some());
        assert_eq!(
            app.filters.origin,
            Some([-1, y, 0]),
            "{}",
            app.notice.message
        );
    }
    let overworld = app
        .dimensions
        .iter()
        .position(|d| d.id == "minecraft:overworld")
        .unwrap();
    app.set_dimension(overworld, &ctx);
    select(&mut app, ["-4", "-5", "3", "7"]);
    select(&mut app, ["-2", "-1", "1", "2"]);
    app.request_center(app.selected_blocks().unwrap(), &ctx);
    wait(&mut app, |s| s.pending_center.is_some());
    assert_eq!(
        app.filters.origin,
        Some([-1, 9, 0]),
        "{}",
        app.notice.message
    );
    let packs = std::env::var_os("GX_STONE_PACKS")
        .map(|raw| std::env::split_paths(&raw).collect::<Vec<_>>());
    if let Some(paths) = &packs {
        assert_eq!(paths.len(), 2);
        app.first_wins_packs = paths.clone();
        let report = crate::studio::ui::inspect_for_test(app.tools.as_ref().unwrap(), paths);
        assert_eq!(report, vec![("minecraft:block/stone".into(), vec![1, 2])]);
    }
    let entities = std::env::var_os("GX_TEST_ANCHORS").is_some();
    if entities {
        app.entity_types = vec!["armor_stand".into(), "item_frame".into()];
    }
    app.export_with_destination(&ctx, |_| Some(dest.clone()));
    app.entity_types.clear();
    assert!(app.exporting, "{}", app.notice.message);
    app.first_wins_packs.reverse();
    select(&mut app, ["-3", "-2", "1", "2"]);
    wait(&mut app, |s| s.exporting);
    let scene = app.last_blend.as_ref().expect(&app.notice.message);
    assert_eq!(
        scene.blend.canonicalize().unwrap(),
        dest.canonicalize().unwrap()
    );
    assert_eq!(scene.bounds_blocks_xz, Some([-2, -1, 1, 2]));
    assert_eq!(scene.origin_xz, [-1, 0]);
    assert_eq!(scene.resources.entity_anchors, entities.then_some(2));
    assert!(!scene.open_launched);
    if let Some(paths) = packs {
        assert_eq!(scene.resources.texture_conflicts, 1);
        let conflict = &scene.resources.texture_examples[0];
        assert_eq!(conflict.texture, "minecraft:block/stone");
        assert_eq!(conflict.winner, 1);
        assert_eq!(conflict.shadowed, [2]);
        assert_eq!(
            scene.resources.pack_names[0],
            paths[0].file_name().unwrap().to_string_lossy()
        );
    }
}
