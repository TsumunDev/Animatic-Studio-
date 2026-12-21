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
