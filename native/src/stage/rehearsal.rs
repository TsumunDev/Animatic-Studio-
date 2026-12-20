//! Run the full editor on a real GPU, without touching the desktop or a source project.
use super::*;
use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use gpu::test_support::{capture_frame, renderer};
use std::{env, fs};

struct Rehearsal {
    stage: Stage,
    ctx: Context,
    labels: Vec<(String, Pos2)>,
    profile: PathBuf,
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
        assert!(env::var_os("GX_STAGE_PNG").is_none());
        let profile = PathBuf::from(env::var_os("GEONEXIS_PROFILE").unwrap());
        let demo = PathBuf::from(env::var_os("GX_CAST_DEMO").unwrap());
        assert!(profile.is_absolute() && demo == profile.join("Cast"));
        // Exclusive creation prevents reuse of an installed profile or an existing project.
        fs::create_dir(&profile).unwrap();
        fs::create_dir(&demo).unwrap();
        fs::File::create_new(demo.join("studio.lock")).unwrap();
        let original =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/Studio-1.4.4/Vallee");
        for entry in fs::read_dir(original).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_file()
                && entry.path().extension().is_some_and(|ext| ext == "json")
            {
                fs::copy(entry.path(), demo.join(entry.file_name())).unwrap();
            }
        }
        let (p, f) = performance::tests::project();
        let mut stage = Stage::new(Some(renderer()), Some(Mode::Stage));
        stage.enter(&p, &f, MaterialColors::default()).unwrap();
        let pending = stage.pending.take().unwrap();
        stage.finish(pending).unwrap();
        let live = stage.live.as_mut().unwrap();
        assert_eq!(live.board.doc.pos.head, 184);
        live.monitor = false;
        live.light = gpu::Light::NewWorld;
        let mut test = Self {
            stage,
            ctx: Context::default(),
            labels: vec![],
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
        let ([w, h], pixels) = capture_frame(&mut live.scene, &ctx, live.rig.free);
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
        if shared {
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
