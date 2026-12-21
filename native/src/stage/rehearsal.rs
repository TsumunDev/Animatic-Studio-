//! Run the full editor on a real GPU, without touching the desktop or a source project.
use super::*;
mod delivery;
mod river_groups;
mod river_review;
mod workshop;
use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use gpu::test_support::{capture_frame, renderer};
use std::{env, fs};

struct Rehearsal {
    stage: Stage,
    ctx: Context,
    labels: Vec<(String, Pos2)>,
    profile: PathBuf,
    dropped: Vec<egui::DroppedFileHandle>,
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

impl Rehearsal {
    fn open() -> Self {
        let test = Self::open_copy(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/Studio-1.4.4/Vallee"),
        );
        assert_eq!(test.live().board.doc.pos.head, 184);
        test
    }

    fn open_copy(original: &Path) -> Self {
        assert!(env::var_os("GX_STAGE_PNG").is_none());
        let profile = PathBuf::from(env::var_os("GEONEXIS_PROFILE").unwrap());
        let demo = PathBuf::from(env::var_os("GX_CAST_DEMO").unwrap());
        assert!(profile.is_absolute() && demo == profile.join("Cast"));
        // Exclusive creation prevents reuse of an installed profile or an existing project.
        fs::create_dir(&profile).unwrap();
        fs::create_dir(&demo).unwrap();
        fs::File::create_new(demo.join("studio.lock")).unwrap();
        for entry in fs::read_dir(original).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_file()
                && entry.path().extension().is_some_and(|ext| ext == "json")
            {
                fs::copy(entry.path(), demo.join(entry.file_name())).unwrap();
            }
        }
        for name in ["pas.wav", "repere.wav", "rive.wav", "coffre.wav"] {
            let from = original.join("audio").join(name);
            if from
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= 640 * 1024)
                && crate::project::canonical(&from).is_ok_and(|p| p == from)
            {
                fs::create_dir_all(demo.join("audio")).unwrap();
                fs::copy(from, demo.join("audio").join(name)).unwrap();
            }
        }
        let tools = crate::Tools::discover(
            None,
            None,
            None,
            env::var_os("GX_PIPELINE").map(PathBuf::from),
        )
        .unwrap();
        let p = Project::open(&demo, tools).unwrap();
        let f = p.state().unwrap().draft.unwrap();
        let mut stage = Stage::new(Some(renderer()), Some(Mode::Stage));
        stage.enter(&p, &f, MaterialColors::default()).unwrap();
        let pending = stage.pending.take().unwrap();
        stage.finish(pending).unwrap();
        let live = stage.live.as_mut().unwrap();
        live.monitor = false;
        live.light = gpu::Light::NewWorld;
        let mut test = Self {
            stage,
            ctx: Context::default(),
            labels: vec![],
            dropped: vec![],
            profile,
        };
        for _ in 0..4 {
            test.tick(vec![]);
        }
        test
    }

    fn live(&self) -> &Live {
        self.stage.live.as_ref().unwrap()
    }
    fn edit(&mut self) -> &mut Live {
        self.stage.live.as_mut().unwrap()
    }
    fn tick(&mut self, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1420., 850.))),
            events,
            focused: true,
            dropped_files: std::mem::take(&mut self.dropped),
            ..Default::default()
        };
        let output = self.ctx.run_ui(input, |ui| {
            assert!(!self.stage.show(ui));
        });
        self.labels = output
            .shapes
            .iter()
            .filter_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    Some((t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5))
                } else {
                    None
                }
            })
            .collect();
        output.drop_without_applying_deltas();
    }

    fn frame(&mut self, name: &str) -> Vec<u8> {
        let ctx = self.ctx.clone();
        let live = self.edit();
        let lens = live
            .eye_subject
            .and_then(|id| {
                live.board
                    .doc
                    .cut
                    .cast
                    .actor_eye(id, live.board.doc.pos.head, live.rig.free)
            })
            .unwrap_or(live.rig.free);
        let ([w, h], pixels) = capture_frame(&mut live.scene, &ctx, lens);
        let file = fs::File::create_new(self.profile.join(format!("{name}.png"))).unwrap();
        let mut encoder = png::Encoder::new(file, w, h);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&pixels).unwrap();
        writer.finish().unwrap();
        pixels
    }

    fn actor(&self) -> context::Subject {
        self.live().board.doc.cut.cast.items[0].context(184)
    }

    fn drag(&mut self, a: Pos2, b: Pos2, name: &str, original: &[u8]) {
        let view = self.live().rig.free;
        let cut = self.live().board.doc.cut.clone();
        self.tick(vec![Event::PointerMoved(a)]);
        self.tick(vec![button(a, true)]);
        assert!(self.live().gizmo_active(), "Missed {name} at {a:?}");
        self.tick(vec![Event::PointerMoved(a.lerp(b, 0.5))]);
        self.tick(vec![Event::PointerMoved(b)]);
        assert!(self.live().gizmo_active());
        assert!(cut == self.live().board.doc.cut);
        let preview = self.frame(&format!("{name}-preview"));
        assert!(preview != original, "No live {name} preview");
        self.tick(vec![button(b, false)]);
        assert!(!self.live().gizmo_active());
        assert_eq!(self.live().rig.free, view);
        assert!(cut != self.live().board.doc.cut, "No {name} key");
        assert!(
            self.frame(name) == preview,
            "{name} preview differs from the accepted result"
        );
        let actor = self.actor();
        eprintln!("{name}: {:?} yaw {}", actor.position, actor.yaw);
        if name == "scale" {
            let item = &self.live().board.doc.cut.cast.items[0];
            assert_eq!(item.keys, cut.cast.items[0].keys);
            assert!(
                (serde_json::to_value(item).unwrap()["scale"]
                    .as_f64()
                    .unwrap()
                    - 1.25)
                    .abs()
                    < 0.0001
            );
        }
        if name == "local-ground" {
            let [x, y, z] = actor.position;
            assert_eq!(Some(y), self.live().floor.ground(x, z));
            let initial = cut.cast.items[0].context(184).position;
            assert!((x - initial[0]).abs() > 0.1 && (z - initial[2]).abs() > 0.1);
            let travel = (x - initial[0]).hypot(z - initial[2]);
            assert!((travel - travel.round()).abs() < 1e-5);
        }
        self.edit().board.undo(false);
        self.tick(vec![]);
        assert!(
            cut == self.live().board.doc.cut,
            "{name} did not undo as one edit"
        );
        assert!(self.frame(&format!("{name}-undo")) == original);
    }
}

#[test]
#[ignore = "GPU, fresh GEONEXIS_PROFILE and GX_CAST_DEMO=<profile>/Cast, engine and pipeline"]
fn rehearse_plateau() {
    let mut test = Rehearsal::open();
    let free = test.live().rig.free;
    test.click("Voir caméra");
    assert!(test.live().solo);
    test.click("Vue libre");
    assert_eq!(test.live().rig.free, free);
    assert!(!test.live().solo);
    test.click("Paramètres");
    test.click("Touches");
    test.click("Connecteurs");
    test.click("Fermer");
    assert!(!crate::studio::theme::settings_open(&test.ctx));
    let before = test.frame("original");
    test.edit().cast_shadow = 0;
    test.tick(vec![]);
    let off = test.frame("without-cast");
    let changed = before
        .as_chunks::<4>()
        .0
        .iter()
        .zip(off.as_chunks::<4>().0)
        .filter(|(l, r)| l != r)
        .count();
    eprintln!("Cast shadow pixels: {changed}");
    assert!(changed > 0);
    test.edit().cast_shadow = 100;
    test.tick(vec![]);
    assert!(test.frame("restored") == before);
    let live = test.live();
    let rect = live.smoke.inner.unwrap();
    let root = test.actor().position;
    let pivot = motion::project(live.rig.free, root, rect).unwrap();
    let [x, y, z] = root;
    let up = (motion::project(live.rig.free, [x, y + 0.5, z], rect).unwrap() - pivot).normalized();
    eprintln!("Free viewport {rect:?}, pivot {pivot:?}");
    test.drag(pivot + up * 36., pivot + up * 110., "lift", &before);
    test.drag(pivot + vec2(76., 0.), pivot - vec2(0., 76.), "yaw", &before);
    test.drag(
        pivot,
        pivot - vec2(0., 110. * 1.25_f32.log2()),
        "scale",
        &before,
    );
    test.click("Locaux");
    let view = test.live().rig.free;
    let yaw = f64::from(test.actor().yaw).to_radians();
    let axis = [yaw.cos(), 0., -yaw.sin()];
    let point = std::array::from_fn(|i| root[i] + 0.25 * axis[i]);
    let right = (motion::project(view, point, rect).unwrap() - pivot).normalized();
    let mods = Modifiers {
        ctrl: true,
        command: true,
        shift: true,
        ..Default::default()
    };
    test.tick(vec![Event::ModifiersChanged(mods)]);
    test.drag(
        pivot + right * 35.,
        pivot + right * 156.,
        "local-ground",
        &before,
    );
    test.tick(vec![Event::ModifiersChanged(Modifiers::NONE)]);
    let cut = test.live().board.doc.cut.clone();
    let height = test.live().layout.timeline;
    let grip = Pos2::new(710., 851. - f32::from(height));
    let end = grip - vec2(0., 84.);
    test.tick(vec![Event::PointerMoved(grip)]);
    test.tick(vec![button(grip, true)]);
    test.tick(vec![Event::PointerMoved(grip.lerp(end, 0.5))]);
    test.tick(vec![Event::PointerMoved(end)]);
    test.tick(vec![button(end, false)]);
    test.tick(vec![]);
    let resized = test.live().layout.timeline;
    eprintln!("Timeline grip {grip:?}, height {height} to {resized}");
    assert!(resized > height + 60);
    assert_eq!(layout::Layout::load().unwrap().timeline, resized);
    test.click("Cadrer");
    assert_ne!(test.live().rig.free, free);
    let framed = test.live().rig.free;
    test.click("Voir caméra");
    test.click("Vue libre");
    assert_eq!(test.live().rig.free, framed);
    let selected = test.live().rig.selected;
    for id in [9, 10] {
        test.press(egui::Key::Num0);
        assert!(test.live().solo);
        assert_eq!(test.live().active_camera().unwrap().id, id);
    }
    test.press(egui::Key::V);
    assert!(!test.live().solo);
    assert_eq!(test.live().rig.selected, selected);
    assert_eq!(test.live().rig.free, framed);
    assert!(test.live().board.doc.cut == cut);
}

impl Rehearsal {
    fn press(&mut self, key: egui::Key) {
        for pressed in [true, false] {
            self.tick(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
    }
}

#[test]
#[ignore = "GPU, disposable profile, local GEONEXIS_BBMODEL_DIR containing Lye.bbmodel"]
fn rehearse_model_drop() {
    #[derive(Debug)]
    struct Model(PathBuf);
    impl egui::DroppedFile for Model {
        fn path(&self) -> &Path {
            &self.0
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            panic!("native import uses validated paths")
        }
    }
    let mut test = Rehearsal::open();
    let cut = test.live().board.doc.cut.clone();
    let path = PathBuf::from(env::var_os("GEONEXIS_BBMODEL_DIR").unwrap()).join("Lye.bbmodel");
    let point = motion::project(
        test.live().rig.free,
        test.actor().position,
        test.live().smoke.inner.unwrap(),
    )
    .unwrap();
    test.dropped.push(std::sync::Arc::new(Model(path)));
    test.tick(vec![]);
    assert!(test.live().editor.awaiting_drop());
    test.tick(vec![Event::PointerMoved(point)]);
    test.tick(vec![button(point, true)]);
    test.tick(vec![button(point, false)]);
    test.click("Neutre · sans animation");
    assert!(test.live().board.doc.cut == cut);
    test.click("Placer ce modèle");
    assert_eq!(
        test.live().board.doc.cut.cast.items.len(),
        cut.cast.items.len() + 1
    );
    let mut expected = cut;
    // IDs remain reserved after undo, so references cannot silently point to a later actor.
    expected.cast.next += 1;
    test.edit().board.undo(false);
    assert!(test.live().board.doc.cut == expected);
}

#[test]
#[ignore = "GPU, disposable profile and GX_RECOVERY_DEMO with cropped draft, Lye and a two-actor reference"]
fn rehearse_lost_actor() {
    let source = PathBuf::from(env::var_os("GX_RECOVERY_DEMO").unwrap());
    let mut test = Rehearsal::open_copy(&source);
    let initial = test.live().board.doc.cut.clone();
    assert_eq!(initial.cast.items.len(), 1);
    let lye = &initial.cast.items[0];
    assert_eq!(lye.name, "Lye");
    let original = test.live().frame.bounds();
    let original_view = test.live().rig.free;
    let original_distance = test.live().distance;
    let draft = test.profile.join("Cast/locations.json");
    let saved = fs::read(&draft).unwrap();
    test.edit().editor.selected = Some(lye.id);
    test.press(egui::Key::F);
    test.click("Charger autour de Lye");
    let start = Instant::now();
    while test.live().frame.bounds() == original {
        test.tick(vec![]);
        assert!(start.elapsed().as_secs() < 60, "Terrain inaccessible");
        thread::sleep(Duration::from_millis(32));
    }
    let [x, z, r, b] = test.live().frame.bounds();
    assert_eq!([r - x, b - z], [4, 4]);
    test.tick(vec![]);
    let rect = test.live().smoke.inner.unwrap();
    let point = lye.context(test.live().board.doc.pos.head).position;
    assert!(rect.contains(motion::project(test.live().rig.free, point, rect).unwrap()));
    test.frame("lye");
    test.click("Scène");
    test.click("Récupérer les absents…");
    test.click("Récupérer");
    let restored = &test.live().board.doc.cut;
    assert_eq!(restored.cast.items.len(), 2);
    assert!(restored.cast.items.contains(lye));
    assert!(restored.shots == initial.shots);
    assert_eq!(saved, fs::read(&draft).unwrap());
    test.edit().board.undo(false);
    assert!(test.live().board.doc.cut == initial);
    test.edit().flush();
    let live = test.live();
    let reopened = Rig::open(&live.project, &live.frame, View::default()).unwrap();
    assert_eq!(reopened.free, original_view);
    test.click("Retour au brouillon");
    let start = Instant::now();
    while test.live().frame.bounds() != original {
        test.tick(vec![]);
        assert!(start.elapsed().as_secs() < 60);
        thread::sleep(Duration::from_millis(32));
    }
    assert_eq!(original_view, test.live().rig.free);
    assert_eq!(original_distance, test.live().distance);
    assert_eq!(saved, fs::read(&draft).unwrap());
}

impl Rehearsal {
    fn locate(&mut self, label: &str) -> Pos2 {
        let start = Instant::now();
        loop {
            self.tick(vec![]);
            if let Some((_, point)) = self.labels.iter().find(|(text, _)| text == label) {
                return *point;
            }
            assert!(
                start.elapsed().as_secs() < 5,
                "Missing {label}: {:?}",
                self.labels.iter().take(35).collect::<Vec<_>>()
            );
            thread::sleep(Duration::from_millis(32));
        }
    }

    fn click(&mut self, label: &str) {
        let point = self.locate(label);
        self.tick(vec![Event::PointerMoved(point)]);
        self.tick(vec![button(point, true)]);
        self.tick(vec![button(point, false)]);
        self.tick(vec![]);
    }

    fn host(&mut self, shared: bool) {
        self.run_host(shared, false);
    }
    fn run_host(&mut self, shared: bool, shot: bool) {
        self.run_client(shared, shot, None);
    }
    fn run_client(&mut self, shared: bool, shot: bool, group: Option<&str>) {
        let mut cmd = std::process::Command::new("py");
        cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap())
            .args(["-B", "benchmarks/check_codex_host.py"])
            .arg(env::var_os("GX_CODEX_CLI").unwrap())
            .arg("--profile")
            .arg(&self.profile)
            .env("PYTHONUTF8", "1");
        if let Some(candidate) = env::var_os("GX_MCP_CANDIDATE") {
            cmd.arg("--candidate").arg(candidate);
        }
        if let Some(phase) = group {
            cmd.args(["--group", phase]);
        } else if shot {
            cmd.args(["--shot", "--pair"]);
        } else if shared {
            cmd.args(["--articulation", "--combined", "--pair", "--frame"])
                .arg(self.profile.join("received.png"));
        } else {
            cmd.arg("--no-frame");
        }
        let mut host = cmd.spawn().unwrap();
        let start = Instant::now();
        loop {
            if let Some(code) = host.try_wait().unwrap() {
                assert!(code.success());
                break;
            }
            if start.elapsed().as_secs() > 100 {
                let _ = host.kill();
                let _ = host.wait();
                panic!("Codex check timed out");
            }
            self.tick(vec![]);
            thread::sleep(Duration::from_millis(42));
        }
    }
}

#[test]
#[ignore = "Fresh GEONEXIS_PROFILE, GX_CAST_DEMO=<profile>/Cast, GPU, engine, pipeline, py and GX_CODEX_CLI"]
fn rehearse_action_move() {
    let source = PathBuf::from(env::var_os("GX_SHOT_DEMO").unwrap());
    let mut test = Rehearsal::open_copy(&source);
    let initial = test.live().board.doc.cut.clone();
    test.click("Storyboard");
    test.click("Déplacer avec le jeu…");
    thread::sleep(Duration::from_millis(350));
    for _ in 0..6 {
        test.tick(vec![]);
    }
    test.click("Plans et jeu");
    let cut = &test.live().board.doc.cut;
    assert_eq!(cut.shots[0], initial.shots[1]);
    assert_eq!(cut.shots[1], initial.shots[0]);
    for i in 0..2 {
        for t in 0..cut.shots[i].frames {
            let v = cut.shot_view(i, t);
            let old = initial.shot_view(1 - i, t);
            assert!((v.yaw - old.yaw).abs() < 0.0001 && (v.pitch - old.pitch).abs() < 0.0001);
            for j in 0..3 {
                assert!((v.eye[j] - old.eye[j]).abs() < 0.00001);
            }
        }
    }
    let live = test.edit();
    assert!(live.board.flush(&live.project));
    let proof = live.project.root.join("reordered");
    fs::create_dir(&proof).unwrap();
    for entry in fs::read_dir(&live.project.root).unwrap() {
        let src = entry.unwrap();
        if src.file_type().unwrap().is_file()
            && src.path().extension().is_some_and(|ext| ext == "json")
        {
            fs::copy(src.path(), proof.join(src.file_name())).unwrap();
        }
    }
    let stored = story::Board::open(&live.project, &live.rig, None).unwrap();
    assert_eq!(stored.doc.cut.shots, live.board.doc.cut.shots);
    live.board.undo(false);
    assert_eq!(live.board.doc.cut, initial);
}

#[test]
#[ignore = "Fresh GEONEXIS_PROFILE, GX_CAST_DEMO=<profile>/Cast, GPU, engine, pipeline, py and GX_CODEX_CLI"]
fn rehearse_exchanges() {
    let source = PathBuf::from(env::var_os("GX_SHOT_DEMO").unwrap());
    let mut test = Rehearsal::open_copy(&source);
    let initial = test.live().board.doc.cut.clone();
    let head = test.live().board.doc.pos.head;
    test.click("Storyboard");
    test.click("Revue");
    test.click("Animatique MP4");
    test.click("Annuler le transfert");
    test.tick(vec![]);
    assert_eq!(test.live().board.doc.pos.head, head);
    for (n, title) in [
        "FilmCraft · montage animé",
        "SoundCraft · repères",
        "EffectCraft · plan courant",
        "Animatique MP4",
        "MP4 avec sons témoins",
        "SoundCraft · pistes WAV",
    ]
    .iter()
    .enumerate()
    {
        if n == 4 && initial.total() != 432 {
            test.edit().board.edit(false, |cut, _| {
                for (track, locked, at) in [(0, true, 31), (1, false, 0), (2, false, 0)] {
                    cut.shots[1].cues.push(story::TestCue {
                        track,
                        label: "Contact".into(),
                        file: String::new(),
                        at,
                        locked,
                    });
                }
                Ok(())
            });
        }
        if n == 5 && initial.total() != 432 {
            test.edit().board.mute_for_test(2);
        }
        let expected = test.live().board.doc.cut.clone();
        if n < 4 {
            assert_eq!(initial, expected);
        }
        test.click("Revue");
        test.click(title);
        let start = Instant::now();
        loop {
            test.tick(vec![]);
            let completed: Vec<_> = fs::read_dir(test.profile.join("Cast"))
                .unwrap()
                .flatten()
                .filter(|e| e.path().join("plans.json").is_file())
                .flat_map(|e| fs::read_dir(e.path()).unwrap().flatten())
                .filter(|e| e.path().join("livraison.json").is_file())
                .collect();
            if completed.len() == n + 1 && !test.live().exchange_busy() {
                println!("GX_DELIVERY {title} {:?}", start.elapsed());
                break;
            }
            assert!(
                start.elapsed().as_secs() < 240
                    && (test.live().exchange_busy() || start.elapsed().as_millis() < 900),
                "Transfer {title} failed: {:?}",
                test.labels.iter().take(35).collect::<Vec<_>>()
            );
            thread::sleep(Duration::from_millis(12));
        }
        assert_eq!(test.live().board.doc.pos.head, head);
        assert_eq!(test.live().board.doc.cut, expected);
    }
    println!("GX_EXCHANGES {}", test.profile.display());
}

#[test]
#[ignore = "Fresh GEONEXIS_PROFILE, GPU and GX_SHOT_DEMO"]
fn rehearse_story_sheet() {
    check_sheet(Rehearsal::open());
}
fn check_sheet(mut test: Rehearsal) {
    let cut = test.live().board.doc.cut.clone();
    test.click("Storyboard");
    test.click("Revue");
    test.click("Planche contact · dessins et dialogue");
    let start = Instant::now();
    loop {
        test.tick(vec![]);
        if let Some(path) = fs::read_dir(test.profile.join("Cast"))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "html"))
        {
            let text = fs::read_to_string(&path).unwrap();
            assert_eq!(text.matches("<article>").count(), cut.shots.len());
            assert_eq!(
                text.matches("data:image/png;base64,").count(),
                cut.shots.len()
            );
            assert!(text.contains("432 images"));
            let mut last = 0;
            for shot in &cut.shots {
                let next = text.find(&format!("<strong>P{:02} ·", shot.id)).unwrap();
                assert!(next > last);
                last = next;
            }
            assert_eq!(test.live().board.doc.cut, cut);
            println!("GX_SHEET {}", path.display());
            break;
        }
        assert!(start.elapsed().as_secs() < 40);
        thread::sleep(Duration::from_millis(12));
    }
}
#[test]
#[ignore = "Fresh GEONEXIS_PROFILE, GPU and GX_SHOT_DEMO"]
fn rehearse_stage_plates() {
    let source = PathBuf::from(env::var_os("GX_SHOT_DEMO").unwrap());
    let mut test = Rehearsal::open_copy(&source);
    let initial = test.live().board.doc.cut.clone();
    let head = test.live().board.doc.pos.head;
    test.click("Storyboard");
    test.click("Revue");
    test.click("Créer avec les images du plateau");
    let start = Instant::now();
    loop {
        test.tick(vec![]);
        if let Some(dir) = fs::read_dir(test.profile.join("Cast"))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|d| d.join("plans.json").is_file())
        {
            let json: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.join("plans.json")).unwrap()).unwrap();
            let shots = json["shots"].as_array().unwrap();
            assert_eq!(shots.len(), 2);
            for (i, s) in shots.iter().enumerate() {
                let plate = &s["stage_still"];
                assert_eq!(plate["frame"], initial.start(i));
                assert_eq!(plate["shot_id"], initial.shots[i].id);
                assert_eq!(plate["camera_id"], initial.shots[i].camera.id);
                let png = fs::read(dir.join(plate["file"].as_str().unwrap())).unwrap();
                assert!(png.starts_with(b"\x89PNG"));
            }
            assert_ne!(
                shots[0]["stage_still"]["sha256"],
                shots[1]["stage_still"]["sha256"]
            );
            println!("GX_REVIEW {}", dir.display());
            break;
        }
        assert!(
            start.elapsed().as_secs() < 15,
            "Missing review {:?}",
            test.labels.iter().take(17).collect::<Vec<_>>()
        );
        thread::sleep(Duration::from_millis(16));
    }
    assert_eq!(test.live().board.doc.pos.head, head);
    assert_eq!(test.live().board.doc.cut, initial);
}

#[test]
#[ignore = "Fresh GEONEXIS_PROFILE, GX_CAST_DEMO=<profile>/Cast, GPU, engine, pipeline, py"]
fn rehearse_local_shots() {
    let source = PathBuf::from(env::var_os("GX_SHOT_DEMO").unwrap());
    let mut test = Rehearsal::open_copy(&source);
    let initial = test.live().board.doc.cut.clone();
    let head = test.live().board.doc.pos.head;
    for button in ["Abandonner l’essai", "Appliquer au plan"] {
        test.click("Scène");
        test.click("Essayer un raccord…");
        test.click("Retarder de 1 i");
        test.click("Ancienne coupe");
        test.click("Nouvelle coupe");
        assert_eq!(test.live().board.doc.cut, initial);
        assert_eq!(test.live().board.doc.pos.head, head);
        test.click(button);
        assert!(!test.live().shot_compare_open());
        if button == "Abandonner l’essai" {
            assert_eq!(test.live().board.doc.cut, initial);
        }
    }
    let live = test.live();
    assert_eq!(live.board.doc.pos.head, head);
    assert_eq!(live.board.doc.cut.start(1), 33);
    assert_eq!(live.board.doc.cut.total(), 58);
    assert_eq!(live.board.doc.cut.cast, initial.cast);
}

#[test]
#[ignore = "Fresh GEONEXIS_PROFILE, GX_CAST_DEMO=<profile>/Cast, GPU, engine, pipeline, py and GX_CODEX_CLI"]
fn rehearse_shared_groups() {
    let source = PathBuf::from(env::var_os("GX_SHOT_DEMO").unwrap());
    let mut test = Rehearsal::open_copy(&source);
    let initial = test.live().board.doc.cut.clone();
    let camera = test.live().rig.free;
    let head = test.live().board.doc.pos.head;
    let settle = |test: &mut Rehearsal| {
        let start = Instant::now();
        while start.elapsed().as_millis() < 1100 {
            test.tick(vec![]);
            thread::sleep(Duration::from_millis(32));
        }
    };
    test.click("Partager avec Codex");
    settle(&mut test);
    test.run_client(false, false, Some("stale"));
    test.click("Comparer les variantes");
    test.click("Croisement · 31");
    test.click("Contact · 33");
    test.click("Retour aux variantes");
    assert_eq!(initial, test.live().board.doc.cut);
    let live = test.edit();
    live.board
        .edit_saved(&live.project, |cut, _| {
            let actor = &mut cut.cast.items[0];
            let pose = actor.context(head);
            let mut position = pose.position;
            position[0] += 0.125;
            actor.set_root_pose_at(head, position, pose.yaw)
        })
        .unwrap();
    let before = live.board.doc.cut.clone();
    let revision = live.board.doc.revision;
    assert_ne!(before.cast, initial.cast);
    test.locate("Groupe périmé");
    test.click("Comparer les variantes");
    assert!(!test.live().shot_compare_open());
    test.click("Refuser le groupe");
    settle(&mut test);
    test.run_client(false, false, Some("fresh"));
    test.run_client(false, false, Some("fresh"));
    test.click("Comparer les variantes");
    test.click("C");
    test.click("Réplique · 32");
    test.click("Appliquer C");
    let live = test.live();
    assert_eq!(live.board.doc.revision, revision + 1);
    assert_eq!(live.board.doc.cut.shots[0].camera.id, 10);
    assert_eq!(live.board.doc.cut.shots[1].camera.id, 9);
    assert_eq!(live.board.doc.cut.start(1), 32);
    assert_eq!(live.board.doc.cut.total(), 58);
    assert_eq!(live.board.doc.cut.cast, before.cast);
    assert_eq!(live.board.doc.pos.head, head);
    assert_eq!(live.rig.free, camera);
    assert_eq!(
        story::Board::open(&live.project, &live.rig, None)
            .unwrap()
            .doc
            .cut,
        live.board.doc.cut
    );
    settle(&mut test);
    test.run_client(false, false, Some("retry"));
    assert_eq!(test.live().board.doc.revision, revision + 1);
    let live = test.edit();
    live.board.undo(false);
    assert_eq!(live.board.doc.cut, before);
    assert!(live.board.flush(&live.project));
    test.click("Arrêter le partage");
    test.host(false);
    test.click("Partager avec Codex");
    settle(&mut test);
    test.run_client(false, false, Some("reconnect"));
    test.click("Refuser le groupe");
    test.click("Arrêter le partage");
    assert_eq!(test.live().board.doc.cut, before);
}

#[test]
#[ignore = "Fresh GEONEXIS_PROFILE, GX_CAST_DEMO=<profile>/Cast, GPU, engine, pipeline, py and GX_CODEX_CLI"]
fn rehearse_shared_shots() {
    let source = PathBuf::from(env::var_os("GX_SHOT_DEMO").unwrap());
    let mut test = Rehearsal::open_copy(&source);
    let initial = test.live().board.doc.cut.clone();
    let head = test.live().board.doc.pos.head;
    let camera = test.live().rig.free;
    let revision = test.live().board.doc.revision;
    assert_eq!(initial.shots.len(), 2);
    assert_eq!(initial.total(), 58);
    test.click("Partager avec Codex");
    let start = Instant::now();
    while start.elapsed().as_millis() < 1100 {
        test.tick(vec![]);
        thread::sleep(Duration::from_millis(32));
    }
    test.run_host(false, true);
    test.click("Comparer le plan");
    test.click("Ancienne coupe");
    test.click("Nouvelle coupe");
    test.click("Étape suivante");
    test.click("Fin du mouvement");
    assert_eq!(test.live().board.doc.pos.head, head);
    assert_eq!(test.live().board.doc.cut, initial);
    test.click("Retour aux propositions");
    test.click("Autre proposition");
    test.click("Comparer le plan");
    test.click("Retour aux propositions");
    test.click("Autre proposition");
    test.click("Comparer le plan");
    test.click("Appliquer au plan");
    let live = test.live();
    assert_eq!(
        live.board.doc.revision,
        revision + 1,
        "{:?}",
        test.labels.iter().take(32).collect::<Vec<_>>()
    );
    assert_eq!(live.board.doc.pos.head, head);
    assert_eq!(live.rig.free, camera);
    let changed = &live.board.doc.cut.shots[0];
    assert_eq!(changed.composition, initial.shots[0].composition);
    assert_eq!(changed.camera.id, 10);
    assert_eq!(changed.tracking.unwrap().actor, 1);
    assert_eq!(changed.tracking.unwrap().mode, story::Follow::Travel);
    assert_eq!(changed.end.as_ref().unwrap().id, 9);
    assert_eq!(changed.path.len(), 2);
    assert_eq!(changed.view(20), changed.path[1].camera.view);
    assert_eq!(changed.interpolation, story::Interpolation::EaseOut);
    assert_eq!(live.board.doc.cut.start(1), 40);
    assert_eq!(live.board.doc.cut.total(), 58);
    assert_eq!(live.board.doc.cut.cast, initial.cast);
    let once = story::Board::open(&live.project, &live.rig, None).unwrap();
    assert_eq!(once.doc.cut, live.board.doc.cut);
    test.locate("Révision dépassée");
    test.click("Comparer le plan");
    assert!(!test.live().shot_compare_open());
    test.click("Refuser le plan");
    test.tick(vec![
        Event::ModifiersChanged(Modifiers::COMMAND),
        Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        },
        Event::ModifiersChanged(Modifiers::NONE),
    ]);
    test.tick(vec![]);
    assert_eq!(test.live().board.doc.cut, initial);
    test.click("Arrêter le partage");
    test.host(false);
    let live = test.edit();
    assert!(live.board.flush(&live.project));
    let reopened = story::Board::open(&live.project, &live.rig, None).unwrap();
    assert_eq!(reopened.doc.cut, initial);
}

#[test]
#[ignore = "Fresh GEONEXIS_PROFILE, GX_CAST_DEMO=<profile>/Cast, GPU, engine, pipeline, py and GX_CODEX_CLI"]
fn rehearse_shared_pose() {
    let mut test = Rehearsal::open();
    let original = test.frame("before");
    let camera = test.live().rig.free;
    let cut = test.live().board.doc.cut.clone();
    let rev = test.live().board.doc.revision;
    test.click("Partager avec Codex");
    test.click("Vue libre");
    let start = Instant::now();
    while start.elapsed().as_millis() < 1200 {
        test.tick(vec![]);
        thread::sleep(Duration::from_millis(42));
    }
    test.host(true);
    let point = test.locate("Survoler pour comparer");
    test.tick(vec![Event::PointerMoved(point)]);
    assert!(test.live().pose_preview().is_some());
    let preview = test.frame("proposal");
    assert!(preview != original);
    assert!(test.live().board.doc.cut == cut);
    assert_eq!(test.live().board.doc.revision, rev);
    test.click("Appliquer la pose");
    assert_eq!(
        test.actor().yaw,
        27.,
        "Approval failed: {:?}",
        test.labels.iter().take(35).collect::<Vec<_>>()
    );
    assert_eq!(
        test.live().board.doc.cut.cast.items[0]
            .articulations(184)
            .last()
            .unwrap()
            .rotation,
        [25., 0., 0.]
    );
    assert_eq!(test.live().board.doc.revision, rev + 1);
    assert!(test.frame("accepted") == preview);
    test.locate("Contexte modifié · comparaison seule");
    test.click("Appliquer la pose");
    assert_eq!(test.live().board.doc.revision, rev + 1);
    test.click("Refuser");
    test.tick(vec![
        Event::ModifiersChanged(Modifiers::COMMAND),
        Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        },
        Event::ModifiersChanged(Modifiers::NONE),
    ]);
    test.tick(vec![]);
    assert_eq!(test.live().rig.free, camera);
    assert!(test.live().board.doc.cut == cut);
    assert!(test.frame("undo") == original);
    test.click("Arrêter le partage");
    test.locate("Partager avec Codex");
    test.host(false);
    assert!(!test.profile.join("shared-frame-v1.png").exists());
    let live = test.edit();
    assert!(live.board.flush(&live.project));
    let reopened = story::Board::open(&live.project, &live.rig, None).unwrap();
    assert!(reopened.doc.cut == cut);
}
