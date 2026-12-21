//! Opt-in pointer rehearsal. Requires a disposable copied world and an unused profile.
use crate::{Studio, stage};
use eframe::egui;
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

struct Window {
    app: Studio,
    ctx: egui::Context,
    width: f32,
}
fn path(name: &str) -> PathBuf {
    std::env::var_os(name).unwrap().into()
}
impl Window {
    fn new() -> Self {
        let ctx = egui::Context::default();
        let mut app = Studio::new(
            &eframe::CreationContext::_new_kittest(ctx.clone()),
            Default::default(),
        );
        app.tools = Some(
            crate::Tools::discover(
                Some(path("GEONEXIS_BIN")),
                None,
                None,
                Some(path("GX_PIPELINE")),
            )
            .unwrap(),
        );
        app.stage = stage::test_stage();
        Self {
            app,
            ctx,
            width: 1280.,
        }
    }
    fn draw(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
        self.app.pump(&self.ctx);
        let output = self.ctx.run_ui(
            egui::RawInput {
                focused: true,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(self.width, 800.),
                )),
                events,
                ..Default::default()
            },
            |ui| self.app.workspace_ui(ui),
        );
        let labels = output
            .shapes
            .iter()
            .filter_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    let pos = t.visual_bounding_rect().center();
                    if s.clip_rect.contains(pos) {
                        return Some((t.galley.text().to_owned(), pos));
                    }
                }
                None
            })
            .collect();
        output.drop_without_applying_deltas();
        labels
    }
    fn labels(&mut self) -> Vec<(String, egui::Pos2)> {
        for _ in 0..3 {
            self.draw(vec![]);
        }
        self.draw(vec![])
    }
    fn click(&mut self, label: &str) {
        let labels = self.labels();
        let pos = labels
            .iter()
            .find(|(t, _)| t == label)
            .or_else(|| labels.iter().find(|(t, _)| t.starts_with(label)))
            .unwrap_or_else(|| panic!("Missing {label}: {labels:?}"))
            .1;
        println!("Click {label}");
        // Settle pointer hit testing before pressing on the following frame.
        self.draw(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.draw(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: Default::default(),
                },
            ]);
        }
    }
    fn wait(&mut self, done: impl Fn(&Studio) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let labels = self.draw(vec![]);
            if done(&self.app) {
                return;
            }
            assert!(Instant::now() < deadline, "timeout: {labels:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    fn stage(&mut self) {
        self.wait(|a| a.stage.tab_mode() == Some(stage::Mode::Stage));
        assert_eq!(self.app.selected, Some([180, -59, 181, -58]));
        self.labels();
    }
}
#[test]
#[ignore = "uses a copied Java region, real engine and headless GPU"]
fn new_world_to_session() {
    let profile = path("GEONEXIS_PROFILE");
    let world = path("GX_WORLD");
    assert!(profile.is_absolute() && world.is_absolute() && !profile.starts_with(&world));
    fs::create_dir(&profile).unwrap();
    let root = profile.join(crate::display_name(&world));
    let mut w = Window::new();
    w.width = 740.;
    let home = w.labels();
    for label in ["Projets", "Mondes", "Premiers pas"] {
        assert!(home.iter().any(|(t, _)| t == label), "{home:?}");
    }
    w.app.at_home = false;
    w.app.open_map(world.clone(), &w.ctx);
    w.wait(|a| !a.world_loading && a.world.is_some());
    w.click("Plateau 3D");
    assert!(w.app.notice.message.contains("rectangle"));
    w.app.set_selection(Some([180, -59, 181, -58]), None);
    w.click("Plateau 3D");
    w.click("Annuler");
    assert!(!root.exists());
    fs::create_dir(&root).unwrap();
    w.click("Plateau 3D");
    w.click("Créer et ouvrir");
    w.wait(|a| !a.desk.busy());
    assert!(w.app.desk.project.is_none());
    fs::remove_dir(&root).unwrap();
    let gpu = std::mem::replace(&mut w.app.stage, stage::Stage::new(None, None));
    w.click("Créer et ouvrir");
    w.wait(|a| a.stage.failed_for_test());
    let identity = crate::project::identity::load(&root).unwrap().unwrap();
    w.click("Retour à la carte");
    assert_eq!(w.app.selected, Some([180, -59, 181, -58]));
    w.app.stage = gpu;
    w.click("Plateau 3D");
    w.stage();
    assert_eq!(
        crate::project::identity::load(&root).unwrap().unwrap(),
        identity
    );
    let state = w.app.desk.project.as_ref().unwrap().state().unwrap();
    assert!(state.history.is_empty() && !w.app.exporting);
    let frame = state.draft.unwrap();
    println!(
        "Stage {:?} origin {:?}",
        frame.bounds(),
        frame.preset.filters.as_ref().unwrap().origin
    );
    w.click("Carte");
    w.click("Retour");
    w.stage();
    drop(w);
    let mut w = Window::new();
    w.click("Reprendre la session");
    w.stage();
    w.click("Carte · ");
    w.wait(|a| !a.world_loading && a.world.is_some() && a.desk.project.is_none());
    assert_eq!(w.app.selected, Some(frame.bounds()));
    w.click("Projets");
    let labels = w.labels();
    let row = labels
        .iter()
        .find(|(t, _)| t == "Dernière carte")
        .unwrap()
        .1;
    assert!(labels.iter().any(|(t, p)| t == &crate::display_name(&world)
        && p.y > row.y + 12.
        && p.y < row.y + 40.
        && (p.x - row.x).abs() < 110.));
    w.click("Reprendre mon plan");
    w.stage();
    assert_eq!(w.app.desk.project.as_ref().unwrap().root, root);
    w.click("+");
    assert!(w.app.at_home);
    w.click("+");
    assert_eq!(
        w.labels()
            .iter()
            .filter(|(t, _)| t == "Projet · Baie")
            .count(),
        1
    );
    w.click("Dernière carte");
    w.wait(|a| !a.world_loading && a.world.is_some() && a.desk.project.is_none());
    assert_eq!(w.app.selected, Some(frame.bounds()));
    let other = profile.join("Digue");
    let mut second = frame.clone();
    second.slate.shot = "P02".into();
    let p = crate::project::Project::register(
        &other,
        &world,
        w.app.assets.as_deref(),
        &[],
        w.app.tools.clone().unwrap(),
        Some(second),
    )
    .unwrap();
    w.app.home.remember(&p, &p.state().unwrap(), true);
    w.click("+");
    assert!(w.app.at_home);
    w.click("Rechercher un projet");
    w.draw(vec![egui::Event::Text("Digue".into())]);
    w.click("Ouvrir · Carte");
    w.wait(|a| {
        !a.world_loading
            && !a.desk.busy()
            && a.world.is_some()
            && a.selected == Some(frame.bounds())
            && a.desk.project.as_ref().is_some_and(|p| p.root == other)
    });
    w.click("Plateau 3D");
    w.stage();
    w.click("Storyboard");
    w.wait(|a| a.stage.tab_mode() == Some(stage::Mode::Board));
    w.labels();
    w.click("+");
    assert!(w.app.at_home);
    w.click("Projet · Baie");
    w.stage();
    w.click("Projet · Digue");
    w.wait(|a| a.stage.tab_mode() == Some(stage::Mode::Board));
    w.click("Retour");
    w.stage();
    w.click("Projets");
    w.app.home.compact = true;
    w.app.home.alphabetical = true;
    w.labels();
    drop(w);
    let absent = profile.join("offline");
    fs::rename(&other, &absent).unwrap();
    let mut w = Window::new();
    w.click("Reprendre la session");
    w.wait(|a| a.world.is_some() && !a.world_loading);
    assert!(w.app.home.compact && w.app.home.alphabetical);
    w.click("Projet · Digue");
    assert!(w.labels().iter().any(|(t, _)| t.contains("indisponible")));
    w.click("Projet · Baie");
    w.stage();
    fs::rename(&absent, &other).unwrap();
    w.click("Projet · Digue");
    w.stage();
    assert_eq!(w.app.desk.project.as_ref().unwrap().root, other);
    w.click("Projets");
    w.click("Rechercher un projet");
    w.draw(vec![egui::Event::Text("Baie".into())]);
    w.click("Rechercher un monde");
    w.draw(vec![egui::Event::Text("aucun".into())]);
    let labels = w.labels();
    assert!(
        labels
            .iter()
            .any(|(t, _)| t == "Aucun monde correspondant.")
    );
    assert!(labels.iter().any(|(t, _)| t == "Baie"));
    drop(w);
    let mut w = Window::new();
    w.click("Reprendre mon plan");
    w.stage();
    assert_eq!(w.app.desk.project.as_ref().unwrap().root, other);
    assert!(!w.labels().iter().any(|(t, _)| t == "Projet · Baie"));
    w.click("×");
    w.click("Fermer le projet");
    assert!(w.app.at_home && other.join("locations.json").exists());
    w.click("Rechercher un projet");
    w.draw(vec![egui::Event::Text("Digue".into())]);
    w.click("Reprendre · Plateau");
    w.stage();
    assert_eq!(w.app.desk.project.as_ref().unwrap().root, other);
}

#[test]
#[ignore = "uses a disposable project and the native GPU"]
fn project_explorer_returns_to_the_same_stage() {
    let source = path("GX_SHOT_DEMO");
    let profile = path("GEONEXIS_PROFILE");
    let root = profile.join("Explorer");
    fs::create_dir_all(&root).unwrap();
    // Only copy the studio documents. Referenced Java sources are already disposable.
    for entry in fs::read_dir(source).unwrap().map(Result::unwrap) {
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "json") && path.is_file() {
            fs::copy(&path, root.join(entry.file_name())).unwrap();
        }
    }
    let nested = root.join("Ressources/Fichiers");
    fs::create_dir_all(&nested).unwrap();
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    fs::copy(
        repo.join("benchmarks/fixtures/Chouette.bbmodel"),
        nested.join("Chouette.bbmodel"),
    )
    .unwrap();
    fs::copy(
        repo.join("docs/architecture/storyboard/Storyboard.png"),
        nested.join("Référence.png"),
    )
    .unwrap();
    fs::write(nested.join("Notes.txt"), b"Rehearsal").unwrap();
    let mut wave = b"RIFF".to_vec();
    wave.extend(38u32.to_le_bytes());
    wave.extend(b"WAVEfmt ");
    wave.extend(16u32.to_le_bytes());
    let format = [1u16, 1, 8000, 0, 8000, 0, 1, 8];
    wave.extend(format.into_iter().flat_map(u16::to_le_bytes));
    wave.extend(b"data");
    wave.extend(2u32.to_le_bytes());
    wave.extend([128, 128]);
    fs::write(nested.join("Témoin.wav"), wave).unwrap();

    let mut window = Window::new();
    window.app.open_tab_project(root.clone(), true);
    window.wait(|app| app.stage.tab_mode().is_some() && app.desk.project.is_some());
    let before = window.app.stage.shot_caption();
    window.click("Fichiers");
    window.await_label("▸ Ressources");
    window.click("▸ Ressources");
    window.await_label("▸ Fichiers");
    window.click("▸ Fichiers");
    window.await_label("  Référence.png");
    window.click("  Référence.png");
    window.await_label("Ouvrir dans un onglet");
    window.click("Ouvrir dans un onglet");
    window.click("  Témoin.wav");
    window.await_label("WAV ·");
    window.click("  Chouette.bbmodel");
    window.await_label("Préparer l’import au plateau");
    window.click("Référence.png");
    window.await_label("Afficher dans l’Explorateur");
    window.click("Projet · Explorer");
    assert_eq!(window.app.stage.shot_caption(), before);
    assert!(window.labels().iter().any(|(t, _)| t == "Référence.png"));
    assert!(
        window
            .labels()
            .iter()
            .any(|(t, _)| t == "Aperçu · Chouette.bbmodel")
    );
    std::thread::sleep(Duration::from_millis(475));
    window.labels();
    drop(window);

    fs::remove_file(nested.join("Référence.png")).unwrap();
    let mut restarted = Window::new();
    restarted.click("Reprendre la session");
    restarted.wait(|app| app.stage.tab_mode().is_some());
    restarted.await_label("Référence.png");
    assert!(
        !restarted
            .labels()
            .iter()
            .any(|(t, _)| t.starts_with("Aperçu ·"))
    );
    restarted.click("Référence.png");
    restarted.await_label("Fichier absent");
    restarted.click("Projet · Explorer");
    assert_eq!(restarted.app.stage.shot_caption(), before);
    assert!(nested.join("Témoin.wav").is_file() && root.join("locations.json").is_file());
}

impl Window {
    fn await_label(&mut self, label: &str) {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let labels = self.labels();
            if labels.iter().any(|(text, _)| text.starts_with(label)) {
                return;
            }
            assert!(Instant::now() < deadline, "Missing {label}: {labels:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[test]
#[ignore = "uses a disposed project and its copied Java world"]
fn world_route_links_scene_crops_and_survives_reopen() {
    let source = path("GX_SHOT_DEMO");
    let profile = path("GEONEXIS_PROFILE");
    let root = profile.join("Itinéraire");
    fs::create_dir_all(&root).unwrap();
    fs::File::create_new(root.join("studio.lock")).unwrap();
    for entry in fs::read_dir(source).unwrap().map(Result::unwrap) {
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "json") && path.is_file() {
            fs::copy(&path, root.join(entry.file_name())).unwrap();
        }
    }
    let mut w = Window::new();
    w.app.open_tab_project(root.clone(), false);
    w.wait(|app| app.world.is_some() && !app.world_loading && app.desk.project.is_some());
    w.click("Lieux et prises");
    // Toggling F6 leaves it open when the map viewport switches alongside the export dock.
    if !w
        .labels()
        .iter()
        .any(|(title, _)| title == "Itinéraire et scènes")
    {
        w.click("Lieux et prises");
    }
    w.click("Itinéraire et scènes");
    let project = w.app.desk.project.clone().unwrap();
    let mut frames = Vec::new();
    for (name, bounds) in [
        ("Départ", [180, -59, 181, -58]),
        ("Forêt", [181, -59, 182, -58]),
        ("Arrivée", [183, -58, 184, -57]),
    ] {
        w.app.desk.test_scene_name(name);
        w.app.set_selection(Some(bounds), None);
        w.labels();
        w.wait(|app| !app.desk.switching_blocked());
        w.click("Enregistrer le cadre de cette scène");
        frames.push(bounds);
    }
    let read = || crate::project::geography::Book::read(&project).unwrap();
    assert_eq!(
        read()
            .scenes
            .iter()
            .map(|s| s.frame.bounds())
            .collect::<Vec<_>>(),
        frames
    );
    w.click("Personnage / groupe");
    w.draw(vec![egui::Event::Text("Lye".into())]);
    w.click("Nouveau trajet");
    let first = egui::pos2(490., 330.);
    let second = egui::pos2(620., 360.);
    w.click("Placer le point de départ sur la carte");
    w.click_at(first);
    w.click("Insérer un point sur la carte");
    w.click_at(first);
    w.click("Insérer un point sur la carte");
    w.click_at(second);
    let at = read();
    assert!(at.spawn.is_some());
    assert_eq!(at.routes[0].points.len(), 2);
    assert_ne!(at.routes[0].points[0].block, at.routes[0].points[1].block);
    assert!(at.routes[0].points[1].scene.is_none());
    w.click("Note du point");
    w.draw(vec![egui::Event::Text("Arrivée avant l’aube".into())]);
    w.click("Enregistrer la note");
    let initial = read();
    assert_eq!(initial.routes[0].points[1].note, "Arrivée avant l’aube");
    let moved = second + egui::vec2(48., 24.);
    w.draw(vec![
        egui::Event::PointerMoved(second),
        button_at(second, true),
    ]);
    w.draw(vec![egui::Event::PointerMoved(moved)]);
    w.draw(vec![button_at(moved, false)]);
    w.labels();
    let after = read();
    assert_ne!(
        after.routes[0].points[1].block,
        initial.routes[0].points[1].block
    );
    assert_eq!(
        after.routes[0].points[1].note,
        initial.routes[0].points[1].note
    );
    w.click("Annuler la dernière modification");
    assert_eq!(read().routes, initial.routes);
    w.click("2 · Forêt");
    w.wait(|a| a.selected == Some(frames[1]));
    drop(w);
    let mut reopened = Window::new();
    reopened.click("Reprendre la session");
    reopened.wait(|app| app.world.is_some() && !app.world_loading && app.desk.project.is_some());
    assert_eq!(read().scenes, initial.scenes);
    assert_eq!(read().routes, initial.routes);
    assert!(project.state().unwrap().history.is_empty());
    drop(reopened);

    let Some(verified) = std::env::var_os("GX_DECOR_VERIFIED_COPY") else {
        return;
    };
    let mut w = Window::new();
    w.app.open_tab_project(verified.into(), false);
    w.wait(|app| app.world.is_some() && !app.world_loading && app.desk.project.is_some());
    if !w
        .labels()
        .iter()
        .any(|(title, _)| title == "Itinéraire et scènes")
    {
        w.click("Lieux et prises");
    }
    w.click("Itinéraire et scènes");
    let project = w.app.desk.project.clone().unwrap();
    let take = project.state().unwrap().history.pop().unwrap();
    let frame = &take.plan.frame;
    let bounds = frame.bounds();
    let [x, z, end_x, end_z] = frame.footprint();
    let smaller = [x + 2, z + 2, end_x - 2, end_z - 2];
    w.app.desk.test_scene_name(&frame.slate.scene);
    w.app.set_selection(Some(bounds), frame.preset.block_bounds);
    w.labels();
    w.wait(|app| !app.desk.switching_blocked());
    w.click("Enregistrer le cadre de cette scène");
    w.app.block_mode = true;
    w.app.set_selection(Some(bounds), Some(smaller));
    w.labels();
    w.wait(|app| !app.desk.switching_blocked());
    w.click("Enregistrer le cadre de cette scène");
    let book = crate::project::geography::Book::read(&project).unwrap();
    assert_eq!(book.scenes[0].frame.bounds(), bounds);
    assert_eq!(book.scenes[0].frame.footprint(), smaller);
    assert_eq!(book.scenes[0].take.as_deref(), Some(take.plan.id.as_str()));
    assert_eq!(w.app.viewport.block_bounds(), Some(smaller));
    w.click("Cadre de la prise");
    w.wait(|app| app.viewport.block_bounds() == frame.preset.block_bounds);
    assert_eq!(take.plan.frame.footprint(), [x, z, end_x, end_z]);
}

fn button_at(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        pressed,
        button: egui::PointerButton::Primary,
        modifiers: Default::default(),
    }
}

impl Window {
    fn click_at(&mut self, point: egui::Pos2) {
        self.draw(vec![
            egui::Event::PointerMoved(point),
            button_at(point, true),
        ]);
        self.draw(vec![button_at(point, false)]);
        self.labels();
    }
}

#[test]
#[ignore = "uses a disposed Java stage and headless GPU"]
fn board_png_matches_preview_and_keeps_shot_timing() {
    let source = path("GX_SHOT_DEMO");
    let profile = path("GEONEXIS_PROFILE");
    let root = profile.join("Planches");
    fs::create_dir_all(&root).unwrap();
    fs::File::create_new(root.join("studio.lock")).unwrap();
    for entry in fs::read_dir(source).unwrap().map(Result::unwrap) {
        if entry.path().extension().is_some_and(|ext| ext == "json")
            && entry.file_type().unwrap().is_file()
        {
            fs::copy(entry.path(), root.join(entry.file_name())).unwrap();
        }
    }
    let frames = path("GX_BOARD_FRAMES");
    for frame in fs::read_dir(frames).unwrap().map(Result::unwrap) {
        if frame.file_type().unwrap().is_file()
            && frame.file_name().to_string_lossy().starts_with("frame-")
        {
            fs::copy(frame.path(), root.join(frame.file_name())).unwrap();
        }
    }
    let mut w = Window::new();
    w.width = 812.;
    w.app.open_tab_project(root.clone(), true);
    w.wait(|app| app.stage.tab_mode().is_some());
    let lengths = w.app.stage.prepare_board_rehearsal(
        "Lye hésite au moment de tendre la main. Le souffle et le silence rythment l’arrivée sur la rive. L’accent du dialogue rappelle l’épisode précédent.", &root,
    );
    let baked = |file: &std::path::Path, state: ([u32; 2], std::sync::Arc<[u8]>)| {
        let file = std::io::BufReader::new(fs::File::open(file).unwrap());
        let mut reader = png::Decoder::new(file).read_info().unwrap();
        let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut bytes).unwrap();
        assert_eq!([frame.width, frame.height], state.0);
        assert_eq!(bytes.as_slice(), state.1.as_ref());
        assert!(
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[0] > 170 && p[1] > 170 && p[2] > 170)
        );
        let right = ((32 * frame.width + frame.width - 12) * 4) as usize;
        assert!(
            bytes[right..right + 3].iter().any(|&v| v > 10),
            "right side of the board was clipped"
        );
        assert!(frame.width > 400 && frame.height > 680);
    };

    let clean = root.join("Planche propre.png");
    w.await_label("Exporter l’image…");
    w.click("Exporter l’image…");
    w.click("Préparer l’aperçu");
    w.await_label("Enregistrer le PNG…");
    let preview = w.app.stage.exported_board_test_pixels();
    w.app.stage.board_test_destination(clean.clone());
    w.save_board_test_png();
    w.await_label("Image enregistrée");
    baked(&clean, preview.clone());
    w.app.stage.board_test_destination(clean.clone());
    w.save_board_test_png();
    w.await_label("PNG existant conservé.");
    baked(&clean, preview.clone());
    if std::env::var_os("GX_BOARD_POINTER").is_some() {
        w.click("Modifier la sélection");
    } else {
        w.board_test_key(egui::Key::Escape, egui::Modifiers::NONE);
    }
    w.click("Afficher les annotations");
    w.click("Préparer l’aperçu");
    w.await_label("Enregistrer le PNG…");
    let annotated = root.join("Planche annotée.png");
    let revised = w.app.stage.exported_board_test_pixels();
    assert!(revised.0[1] > preview.0[1] && revised.1 != preview.1);
    w.app.stage.board_test_destination(annotated.clone());
    w.save_board_test_png();
    w.await_label("Image enregistrée");
    baked(&annotated, revised);
    w.board_test_key(egui::Key::Escape, egui::Modifiers::NONE);
    if w.labels()
        .iter()
        .any(|(t, _)| t == "Exporter l’image du storyboard")
    {
        w.board_test_key(egui::Key::Escape, egui::Modifiers::NONE);
    }
    assert_eq!(
        w.app.stage.board_test_timing(),
        (lengths.clone(), vec![lengths[0] / 2, lengths[0] - 1])
    );

    fs::remove_file(root.join(format!("frame-{:04}.png", lengths[0] / 2 + 1))).unwrap();
    w.click("Exporter l’image…");
    w.click("Préparer l’aperçu");
    w.await_label("P01 · i");
    baked(&clean, preview);
    w.board_test_key(egui::Key::Escape, egui::Modifiers::NONE);
    if w.labels()
        .iter()
        .any(|(t, _)| t == "Exporter l’image du storyboard")
    {
        w.board_test_key(egui::Key::Escape, egui::Modifiers::NONE);
    }
    drop(w);
    let mut reopened = Window::new();
    reopened.click("Reprendre la session");
    reopened.wait(|app| app.stage.tab_mode().is_some());
    assert_eq!(
        reopened.app.stage.board_test_timing(),
        (lengths.clone(), vec![lengths[0] / 2, lengths[0] - 1])
    );
}

impl Window {
    fn save_board_test_png(&mut self) {
        if std::env::var_os("GX_BOARD_POINTER").is_some() {
            self.click("Enregistrer le PNG…");
        } else {
            self.board_test_key(egui::Key::S, egui::Modifiers::COMMAND);
        }
    }

    fn board_test_key(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
        self.draw(vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]);
        self.draw(vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers,
        }]);
    }
}

#[test]
#[ignore = "uses a disposed Java stage, real rendered Blender sequence and GPU"]
fn production_return_survives_reopen_before_adoption() {
    let source = path("GX_SHOT_DEMO");
    let profile = path("GEONEXIS_PROFILE");
    let rendered = path("GX_RETURN_DIR");
    let root = profile.join("Passerelles");
    fs::create_dir_all(&root).unwrap();
    fs::File::create_new(root.join("studio.lock")).unwrap();
    for entry in fs::read_dir(source).unwrap().map(Result::unwrap) {
        if entry.path().extension().is_some_and(|ext| ext == "json")
            && entry.file_type().unwrap().is_file()
        {
            fs::copy(entry.path(), root.join(entry.file_name())).unwrap();
        }
    }
    let complete = root.join("Rendu P03");
    let incomplete = root.join("Rendu interrompu");
    fs::create_dir(&complete).unwrap();
    fs::create_dir(&incomplete).unwrap();
    for frame in 167..217 {
        let name = format!("P03_{frame:04}.png");
        fs::copy(rendered.join(&name), complete.join(&name)).unwrap();
        if frame != 185 {
            fs::copy(rendered.join(&name), incomplete.join(&name)).unwrap();
        }
    }
    let mut w = Window::new();
    w.app.open_tab_project(root.clone(), true);
    w.wait(|app| app.stage.tab_mode().is_some());
    w.app.stage.prepare_return_rehearsal(184);
    assert_eq!(w.app.stage.return_rehearsal_state(), (None, false, false));
    assert!(
        w.app
            .stage
            .compare_return_rehearsal(&incomplete.join("P03_0167.png"))
            .is_err()
    );
    w.app
        .stage
        .compare_return_rehearsal(&complete.join("P03_0167.png"))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        w.labels();
        if !w.app.stage.return_rehearsal_state().2 {
            break;
        }
        assert!(Instant::now() < deadline);
    }
    assert_eq!(w.app.stage.return_rehearsal_state(), (None, true, false));
    w.click("Retour de production");
    w.await_label("À revoir");
    drop(w);
    let mut w = Window::new();
    w.click("Reprendre la session");
    w.wait(|app| app.stage.tab_mode().is_some());
    assert_eq!(w.app.stage.return_rehearsal_state(), (None, true, false));
    w.app.stage.adopt_return_rehearsal().unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        w.labels();
        if !w.app.stage.return_rehearsal_state().2 {
            break;
        }
        assert!(Instant::now() < deadline);
    }
    assert!(
        w.app
            .stage
            .return_rehearsal_state()
            .0
            .unwrap()
            .contains("P03_0167.png")
    );
    let scope = fs::read_dir(&root)
        .unwrap()
        .map(Result::unwrap)
        .find(|e| e.file_name().to_string_lossy().starts_with("storyboard-"))
        .unwrap()
        .path();
    let content: serde_json::Value = serde_json::from_slice(&fs::read(scope).unwrap()).unwrap();
    let shot = &content["cut"]["shots"][2];
    assert_eq!(shot["frames"], 48);
    assert_eq!(shot["trim"], 2);
    assert_eq!(shot["source"]["frames"], 50);
    assert_eq!(content["pos"]["head"], 184);
}

#[test]
#[ignore = "uses a disposed Java world and GPU for the map-to-stage relief rehearsal"]
fn welt_map_relief_reopens_and_rolls_back() {
    use crate::project::relief::Terrain;
    let source = path("GX_SHOT_DEMO");
    let profile = path("GEONEXIS_PROFILE");
    let root = profile.join("Relief");
    fs::create_dir_all(&root).unwrap();
    fs::File::create_new(root.join("studio.lock")).unwrap();
    for entry in fs::read_dir(source).unwrap().map(Result::unwrap) {
        if entry.path().extension().is_some_and(|ext| ext == "json")
            && entry.file_type().unwrap().is_file()
        {
            fs::copy(entry.path(), root.join(entry.file_name())).unwrap();
        }
    }
    let mut w = Window::new();
    w.app.open_tab_project(root.clone(), false);
    w.wait(|a| a.world.is_some() && a.selected.is_some() && !a.desk.switching_blocked());
    let bounds = w.app.selected;
    let p = w.app.desk.project.clone().unwrap();
    let dim = p.state().unwrap().draft.unwrap().dimension;
    let b = bounds.unwrap();
    let region = p.region(&dim).unwrap().join(format!(
        "r.{}.{}.mca",
        b[0].div_euclid(32),
        b[1].div_euclid(32)
    ));
    let before = fs::read(&region).unwrap();
    w.click("Édition");
    w.await_label("Relief r0");
    w.click("Monter");
    for point in [
        [630., 427.],
        [589., 390.],
        [553., 360.],
        [678., 440.],
        [744., 452.],
    ] {
        w.click_at(egui::pos2(point[0], point[1]));
        let ready = Instant::now() + Duration::from_secs(2);
        while Instant::now() < ready && !w.app.desk.relief.has_stroke() {
            w.draw(vec![]);
            std::thread::sleep(Duration::from_millis(16));
        }
        if w.app.desk.relief.has_stroke() {
            break;
        }
    }
    assert!(w.app.desk.relief.has_stroke(), "{:?}", w.labels());
    assert_eq!(w.app.selected, bounds);
    assert_eq!(Terrain::read(&p, &dim).unwrap().accepted.id, 0);
    w.click("Appliquer le relief");
    w.wait(|_| Terrain::read(&p, &dim).unwrap().accepted.id == 1);
    let revision = Terrain::read(&p, &dim).unwrap().accepted;
    let cell = revision.cells.iter().find(|c| c.before == 0).unwrap();
    w.click("Plateau 3D");
    w.wait(|a| a.stage.tab_mode().is_some());
    assert_eq!(
        w.app.stage.relief_test_at(cell.position),
        Some((1, cell.after))
    );
    assert_eq!(fs::read(&region).unwrap(), before);
    w.click("Carte");
    w.wait(|a| !a.stage.active());
    w.click("Édition");
    w.await_label("Rétablir le relief précédent");
    w.click("Rétablir le relief précédent");
    w.wait(|_| Terrain::read(&p, &dim).unwrap().accepted.id == 2);
    assert!(Terrain::read(&p, &dim).unwrap().accepted.cells.is_empty());
    assert_eq!(fs::read(&region).unwrap(), before);
    assert_eq!(w.app.selected, bounds);
}

#[test]
#[ignore = "opens a copied episode with two scenes prepared by the packaged worker"]
fn episode_panel_reopens_a_real_pass() {
    let source = path("GX_EPISODE_FIXTURE");
    let profile = path("GEONEXIS_PROFILE");
    let root = profile.join("Orchestre");
    let registry = root.join("episode-work-v1");
    fs::create_dir_all(&registry).unwrap();
    fs::File::create_new(root.join("studio.lock")).unwrap();
    for (from, to) in [
        (&source, &root),
        (&source.join("episode-work-v1"), &registry),
    ] {
        for entry in fs::read_dir(from).unwrap().map(Result::unwrap) {
            if entry.path().extension().is_some_and(|ext| ext == "json")
                && entry.file_type().unwrap().is_file()
            {
                fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
            }
        }
    }

    let mut w = Window::new();
    w.app.open_tab_project(root, false);
    w.wait(|a| a.world.is_some() && a.selected.is_some() && !a.desk.switching_blocked());
    w.click("Agents · Épisode");
    w.await_label("1 · La vallée · À revoir");
    w.await_label("2 · Après la rive · À revoir");
    w.click("Lire les fiches de l’épisode");
    w.await_label("Arrêter la lecture");
    w.click("Arrêter la lecture");
    w.click("2 · Après la rive · À revoir");
    w.await_label("Chemin voisin · X181–182 / Z-59–-58");
    w.click("Ouvrir la scène sur la carte");
    assert_eq!(w.app.selected, Some([181, -59, 182, -58]));
}

#[test]
#[ignore = "opens a copied Git folder and a real H.264/AAC video through FFmpeg"]
fn file_workspace_reads_markdown_and_plays_video() {
    let source = path("GX_FILE_WORKSPACE");
    let media = [
        "Notes/Scénario.md",
        "Notes/Photo.jpg",
        "Notes/Apercu.mp4",
        "Notes/Binaire.dat",
        "Notes/Autre page.md",
    ];
    let before = media.map(|name| fs::read(source.join(name)).unwrap());
    let mut w = Window::new();
    w.app.open_tab_folder(source.clone());
    w.await_label("GitHub · TestStudio/Essai  /  revue");
    w.click("▸ Notes");
    w.await_label("  Scénario.md");
    w.click("  Scénario.md");
    w.await_label("Scénario de la vallée");
    w.await_label("Cue à 168");
    w.click("Texte source");
    w.await_label("# Scénario de la vallée");
    w.click("Prévisualiser");
    w.await_label("Cue à 168");
    w.click("…");
    w.click("Actualiser");
    w.await_label("Cue à 168");
    w.click("Ouvrir dans un onglet");
    w.await_label("Voir le guide");
    w.click("Voir le guide");
    w.await_label("Sous le repère");
    assert!(!w.labels().iter().any(|(t, _)| t == "Début du guide"));
    w.click("←");
    w.await_label("Voir le guide");
    w.click("→");
    w.await_label("Sous le repère");
    w.click("  Photo.jpg");
    w.await_label("640 × 360 px");
    w.click("  Apercu.mp4");
    w.await_label("0.0 / 5.0 s");
    w.click("Lire");
    w.wait(|app| app.session.explorer.video_advancing());
    w.click("Pause");
    assert!(!w.app.session.explorer.video_advancing());
    let slider = w
        .ctx
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("files-video-seek")))
        .unwrap();
    w.click_at(egui::pos2(slider.right() - 3., slider.center().y));
    let timeline = w
        .labels()
        .into_iter()
        .find(|(t, _)| t.ends_with(" / 5.0 s"))
        .unwrap()
        .0;
    assert!(
        !timeline.starts_with("0."),
        "Seek did not move the playhead: {timeline}"
    );
    w.click("←");
    assert!(!w.app.session.explorer.showing_file());
    w.click("→");
    w.await_label("0.0 / 5.0 s");
    w.click("  Binaire.dat");
    w.await_label("Aperçu hexadécimal");
    w.click("+");
    w.await_label("GitHub · TestStudio/Essai  /  revue");
    w.click("Dossier · Fichiers-fixture");
    w.await_label("Scénario.md");
    std::thread::sleep(Duration::from_millis(475));
    w.labels();
    drop(w);
    let mut restarted = Window::new();
    restarted.click("Reprendre la session");
    restarted.await_label("Scénario.md");
    restarted.click("Scénario.md");
    restarted.await_label("Cue à 168");
    assert_eq!(
        before,
        media.map(|name| fs::read(source.join(name)).unwrap())
    );
}

#[test]
fn narrow_home_keeps_help_and_display_in_separate_controls() {
    let ctx = egui::Context::default();
    let mut app = Studio::new(
        &eframe::CreationContext::_new_kittest(ctx.clone()),
        Default::default(),
    );
    for width in [530., 650., 780., 1024., 1280.] {
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 630.),
                )),
                ..Default::default()
            },
            |ui| app.workspace_ui(ui),
        );
        let rect = |name| {
            output
                .shapes
                .iter()
                .find_map(|s| {
                    if let egui::Shape::Text(t) = &s.shape
                        && t.galley.text() == name
                    {
                        Some(t.visual_bounding_rect())
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| panic!("Missing {name} at {width}"))
        };
        let display = rect("Affichage");
        let help = rect("Premiers pas");
        assert!(
            !display.expand(1.).intersects(help.expand(1.)),
            "Overlapping controls at {width}"
        );
        assert!(help.right() <= width, "Clipped help at {width}");
        output.drop_without_applying_deltas();
    }
}

#[test]
#[ignore = "uses a disposable two-scene Orchestre project and native GPU"]
fn projection_screens_compares_and_restores_a_recut() {
    let source = path("GX_PROJECTION_FIXTURE");
    let parsed: serde_json::Value = serde_json::from_slice(&fs::read(&source).unwrap()).unwrap();
    let base = PathBuf::from(parsed["base"].as_str().unwrap());
    let recut = PathBuf::from(parsed["recut"].as_str().unwrap());
    let changed = parsed["cut_file"].as_str().unwrap();
    let extra = parsed["extra"].as_str().unwrap();
    let profile = path("GEONEXIS_PROFILE");
    let root = profile.join("Vallée à projeter");
    fs::create_dir_all(&root).unwrap();
    let copy_entries = |from: &std::path::Path, to: &std::path::Path| {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().map(Result::unwrap) {
            if entry.file_type().unwrap().is_file() {
                fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
            }
        }
    };
    copy_entries(&base, &root);
    copy_entries(&base.join("audio"), &root.join("audio"));
    copy_entries(&base.join("episode-work-v1"), &root.join("episode-work-v1"));
    let geography = fs::read(root.join("episode-geography-v1.json")).unwrap();
    let mut w = Window::new();
    w.app.open_tab_project(root.clone(), false);
    w.wait(|a| a.world.is_some() && a.selected.is_some() && !a.desk.switching_blocked());
    w.click("Projection");
    w.await_label("Préparer la projection");
    w.click("Préparer la projection");
    w.wait(|a| a.projection.as_ref().is_some_and(|p| p.ready_for_review()));
    w.click("Garder ce cadrage");
    w.click("Garder cette version de l’épisode");
    w.await_label("Version retenue");
    assert!(w.app.projection.as_ref().unwrap().approved());
    let before = w
        .app
        .projection
        .as_mut()
        .unwrap()
        .witness(&w.ctx, false)
        .unwrap();
    fs::write(profile.join("projection-base.png"), &before).unwrap();

    w.app.projection.as_mut().unwrap().cue_test_position(504);
    w.wait(|a| a.projection.as_ref().is_some_and(|p| p.ready_for_review()));
    w.click("Ancrer au repère");
    let proj = w.app.projection.as_mut().unwrap();
    proj.test_note("Sur l’ouverture");
    w.click("Ajouter la note");
    w.await_label("Sur l’ouverture");
    w.click("Ancrer au repère");
    w.app
        .projection
        .as_mut()
        .unwrap()
        .test_note("À cette image");
    w.click("Ajouter la note");
    w.await_label("À cette image");
    w.app.projection.as_mut().unwrap().cue_test_position(427);
    w.click("Revue des notes");
    w.click("Lire l’épisode");
    w.wait(|a| a.projection.as_ref().is_some_and(|p| p.reviewing_at(504)));
    w.await_label("Pause au repère · image 504");

    fs::copy(recut.join(changed), root.join(changed)).unwrap();
    let record = format!("{extra}.json");
    fs::copy(
        recut.join("episode-work-v1").join(&record),
        root.join("episode-work-v1").join(&record),
    )
    .unwrap();
    let authored = fs::read(root.join(changed)).unwrap();
    w.click("Actualiser");
    w.wait(|a| a.projection.as_ref().is_some_and(|p| !p.working()));
    w.click("Préparer la projection");
    w.await_label("Version 2");
    w.wait(|a| a.projection.as_ref().is_some_and(|p| p.ready_for_review()));
    w.await_label("Repère déplacé · image 516");
    w.await_label("Ancre à revoir");
    w.click("Comparer");
    w.app.projection.as_mut().unwrap().cue_test_position(0);
    w.wait(|a| {
        a.projection
            .as_ref()
            .is_some_and(|p| p.ready_for_review() && p.compare_ready())
    });
    let review = w.app.projection.as_mut().unwrap();
    let current = review.witness(&w.ctx, false).unwrap();
    let alternate = review.witness(&w.ctx, true).unwrap();
    assert!(
        current == alternate,
        "A/B rendering differed on the same saved scene"
    );
    assert!(
        current == before,
        "The unchanged scene rendered differently after the recut"
    );
    fs::write(profile.join("projection-recoupe.png"), &current).unwrap();
    w.app.projection.as_mut().unwrap().cue_test_position(444);
    w.wait(|a| {
        a.projection
            .as_ref()
            .is_some_and(|p| p.ready_for_review() && p.compare_ready())
    });
    let review = w.app.projection.as_mut().unwrap();
    let version = review.witness(&w.ctx, false).unwrap();
    let reference = review.witness(&w.ctx, true).unwrap();
    assert!(
        version != reference,
        "The revised shot should differ from its reference"
    );
    fs::write(profile.join("projection-variation.png"), &version).unwrap();
    fs::write(profile.join("projection-reference.png"), &reference).unwrap();
    w.click("Garder cette version de l’épisode");
    w.await_label("Version retenue");
    assert_eq!(fs::read(root.join(changed)).unwrap(), authored);
    assert_eq!(
        fs::read(root.join("episode-geography-v1.json")).unwrap(),
        geography
    );
    drop(w);
    let mut reopened = Window::new();
    reopened.app.open_tab_project(root, false);
    reopened.wait(|a| a.world.is_some() && a.selected.is_some() && !a.desk.switching_blocked());
    reopened.click("Projection");
    reopened.await_label("Version 2 · Retenue");
    reopened.await_label("Repère déplacé · image 516");
}
