//! Shared top bar, profile appearance preferences, and the MCP activity label.
use super::{accent, install, shortcuts::Bindings};
mod dialog;
use crate::{
    connector::presence::{self, Client},
    project::{atomic, canonical},
    studio::home::profile,
};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Workshop {
    pub track: u16,
    pub still: bool,
    pub precision: bool,
    pub snap: bool,
    pub yaw: i16,
    pub details: bool,
    pub facing: bool,
    pub travel: bool,
    pub path: bool,
    pub english: bool,
}
impl Default for Workshop {
    fn default() -> Self {
        Self {
            track: 24,
            still: false,
            precision: false,
            snap: false,
            yaw: 0,
            details: false,
            facing: true,
            travel: true,
            path: true,
            english: false,
        }
    }
}
pub(crate) fn workshop(ctx: &egui::Context) -> Workshop {
    ctx.data(|d| d.get_temp::<Chrome>(state_id()))
        .map(|s| s.prefs.workshop)
        .unwrap_or_default()
}
pub(crate) fn label(ctx: &egui::Context, fr: &'static str, en: &'static str) -> &'static str {
    if workshop(ctx).english { en } else { fr }
}
pub(crate) fn details(ui: &mut egui::Ui) {
    let mut prefs = workshop(ui.ctx());
    if ui
        .checkbox(
            &mut prefs.details,
            label(ui.ctx(), "Détails techniques", "Technical details"),
        )
        .changed()
    {
        ui.ctx().data_mut(|d| {
            if let Some(mut chrome) = d.get_temp::<Chrome>(state_id()) {
                chrome.prefs.workshop.details = prefs.details;
                chrome.due = Some(Instant::now() + SAVE_DELAY);
                d.insert_temp(state_id(), chrome);
            }
        });
        ui.ctx().request_repaint();
    }
}
const FILE: &str = "interface-v4.json";
const MIN_HEIGHT: u16 = 35;
const MAX_HEIGHT: u16 = 150;
const SAVE_DELAY: Duration = Duration::from_millis(350);

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Preferences {
    pub(super) rgb: [u8; 3],
    pub(super) light: bool,
    height: u16,
    zoom: u16,
    pub(super) roomy: bool,
    bindings: Bindings,
    pub(super) workshop: Workshop,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            rgb: [crate::ACCENT.r(), crate::ACCENT.g(), crate::ACCENT.b()],
            light: false,
            height: MIN_HEIGHT,
            zoom: 100,
            roomy: false,
            bindings: Bindings::default(),
            workshop: Workshop::default(),
        }
    }
}

impl Preferences {
    fn read(root: &Path) -> Option<Self> {
        let mut path = root.join(FILE);
        for legacy in [
            "interface-v3.json",
            "interface-v2.json",
            "interface-v1.json",
        ] {
            if path.try_exists().ok()? {
                break;
            }
            path = root.join(legacy);
        }
        if !path.symlink_metadata().ok()?.is_file() || canonical(&path).ok()? != path {
            return None;
        }
        let mut bytes = Vec::new();
        File::open(path)
            .ok()?
            .take(4097)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() > 4096 {
            return None;
        }
        let mut prefs: Self = serde_json::from_slice(&bytes).ok()?;
        prefs.height = prefs.height.clamp(MIN_HEIGHT, MAX_HEIGHT);
        prefs.zoom = prefs.zoom.clamp(80, 150);
        prefs.workshop.track = prefs.workshop.track.clamp(22, 52);
        prefs.workshop.yaw = prefs.workshop.yaw.clamp(-180, 180);
        prefs.bindings.validate();
        Some(prefs)
    }

    fn save(self, root: &Path) -> Option<()> {
        fs::create_dir_all(root).ok()?;
        if canonical(root).ok()? != root {
            return None;
        }
        atomic(root, FILE, &serde_json::to_vec(&self).ok()?).ok()
    }
}

#[derive(Clone)]
struct Status {
    root: PathBuf,
    client: Option<Client>,
    next: Instant,
}

#[derive(Clone)]
struct Chrome {
    prefs: Preferences,
    profile: Option<PathBuf>,
    due: Option<Instant>,
    failed: bool,
    status: Option<Status>,
    tab: Option<dialog::Tab>,
    tools: [bool; 4],
}

fn state_id() -> egui::Id {
    egui::Id::unique("geonexis-interface-preferences")
}

pub(super) fn restore(ctx: &egui::Context) {
    let profile = profile();
    let prefs = profile
        .as_deref()
        .and_then(Preferences::read)
        .unwrap_or_default();
    install(ctx, prefs);
    ctx.set_zoom_factor(f32::from(prefs.zoom) / 100.);
    ctx.data_mut(|data| {
        data.insert_temp(
            state_id(),
            Chrome {
                prefs,
                profile,
                due: None,
                failed: false,
                status: None,
                tab: None,
                tools: [false; 4],
            },
        );
    });
}

pub(crate) fn tool_status(ctx: &egui::Context, tools: Option<&crate::Tools>) {
    if let Some(t) = tools {
        let detected = [
            t.geonexis.is_file(),
            t.blender.as_ref().is_some_and(|p| p.is_file()),
            t.python.as_ref().is_some_and(|p| p.is_file()),
            t.pipeline.is_file(),
        ];
        ctx.data_mut(|d| {
            if let Some(mut chrome) = d.get_temp::<Chrome>(state_id()) {
                chrome.tools = detected;
                d.insert_temp(state_id(), chrome);
            }
        });
    }
}
pub(crate) fn bindings(ctx: &egui::Context) -> Bindings {
    ctx.data(|d| {
        d.get_temp::<Chrome>(state_id())
            .map(|c| c.prefs.bindings)
            .unwrap_or_default()
    })
}
pub(crate) fn settings_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<Chrome>(state_id())
            .is_some_and(|c| c.tab.is_some())
    })
}

fn colors(ui: &mut egui::Ui, prefs: &mut Preferences) {
    ui.horizontal(|ui| {
        ui.strong("Couleur d’accent");
        let [r, g, b] = prefs.rgb;
        ui.monospace(format!("#{r:02X}{g:02X}{b:02X}"));
    });
    ui.horizontal_wrapped(|ui| {
        for (name, color) in [
            ("Bleu", Preferences::default().rgb),
            ("Turquoise", [45, 201, 181]),
            ("Vert", [119, 203, 102]),
            ("Ambre", [247, 174, 59]),
            ("Corail", [245, 107, 94]),
            ("Rose", [236, 98, 162]),
            ("Violet", [164, 127, 245]),
            ("GitHub", [35, 134, 54]),
            ("Claude", [217, 119, 87]),
            ("Codex", [66, 153, 255]),
            ("Indigo", [95, 98, 215]),
            ("Menthe", [84, 220, 159]),
            ("Framboise", [202, 47, 105]),
        ] {
            let [r, g, b] = color;
            let stroke = ui.visuals().text_color();
            let mut chip = egui::Button::new("").fill(egui::Color32::from_rgb(r, g, b));
            if prefs.rgb == color {
                chip = chip.stroke(egui::Stroke::new(2., stroke));
            }
            if ui.add_sized([27., 22.], chip).on_hover_text(name).clicked() {
                prefs.rgb = color;
            }
        }
    });
    let rgb = ui.collapsing("Réglage RVB", |ui| {
        for (name, value) in ["Rouge", "Vert", "Bleu"].into_iter().zip(&mut prefs.rgb) {
            ui.add(egui::Slider::new(value, 0..=255).text(name));
        }
    });
    let id = rgb.header_response.id.with("scroll-on-open");
    let was_open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    if rgb.fully_open() && !was_open && rgb.body_response.is_some() {
        ui.scroll_to_cursor(Some(egui::Align::Max));
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, rgb.fully_open()));
}

fn mcp(ui: &mut egui::Ui, root: Option<&Path>, chrome: &mut Chrome, now: Instant) {
    let Some(root) = root else {
        chrome.status = None;
        return;
    };
    let period = Duration::from_secs(1);
    if chrome
        .status
        .as_ref()
        .is_none_or(|s| s.root != root || now >= s.next)
    {
        chrome.status = Some(Status {
            root: root.into(),
            client: presence::active(root),
            next: now + period,
        });
    }
    let status = chrome.status.as_ref().unwrap();
    ui.ctx()
        .request_repaint_after(status.next.saturating_duration_since(now));
    let label = match status.client {
        Some(Client::Codex) => "Codex actif",
        Some(Client::Other) => "MCP actif",
        None => return,
    };
    let color = egui::Color32::from_rgb(103, 191, 131);
    ui.label(
        egui::RichText::new(format!("● {label}"))
            .color(color)
            .strong(),
    )
    .on_hover_text("Connexion locale établie sur ce projet.");
}

pub(crate) fn top(ui: &mut egui::Ui, project: Option<&Path>, body: impl FnOnce(&mut egui::Ui)) {
    stage_top(ui, project, None, body);
}

pub(crate) fn stage_top(
    ui: &mut egui::Ui,
    project: Option<&Path>,
    sharing: Option<bool>,
    body: impl FnOnce(&mut egui::Ui),
) -> bool {
    let ctx = ui.ctx().clone();
    let mut chrome = ctx
        .data(|data| data.get_temp::<Chrome>(state_id()))
        .unwrap_or(Chrome {
            prefs: Preferences::default(),
            profile: None,
            due: None,
            failed: false,
            status: None,
            tab: None,
            tools: [false; 4],
        });
    let now = Instant::now();
    let old = chrome.prefs;
    let height = f32::from(old.height);
    let response = egui::Frame::NONE
        .fill(ui.visuals().panel_fill)
        .inner_margin(egui::Margin::symmetric(7, 4))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.set_min_height(height - 8.);
            // Wrap complete controls, not individual words. The requested height
            // sets the row budget, but a narrow viewport can always grow taller.
            let width = ui.available_width();
            let pitch = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
            let rows = ((height - 8. + ui.spacing().item_spacing.y) / pitch)
                .floor()
                .clamp(1., 4.);
            let row_width = (width / rows).max(400.).min(width);
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(row_width);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                if ui
                    .button(if chrome.prefs.workshop.english {
                        "Settings"
                    } else {
                        "Paramètres"
                    })
                    .clicked()
                {
                    chrome.tab = Some(dialog::Tab::Interface);
                }
                ui.separator();
                body(ui);
                mcp(ui, project, &mut chrome, now);
            });
        });
    let toggle_share = dialog::show(&ctx, &mut chrome, sharing);
    let rect = response.response.rect;
    let edge = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.bottom() - 3.),
        egui::pos2(rect.right(), rect.bottom() + 2.),
    );
    let grip = ui
        .interact(
            edge,
            egui::Id::unique("geonexis-top-resize"),
            egui::Sense::click_and_drag(),
        )
        .on_hover_cursor(egui::CursorIcon::ResizeVertical)
        .on_hover_text(
            "Glisse pour régler la hauteur. Double-clique pour revenir à la hauteur initiale.",
        );
    let x = edge.center().x;
    let y = edge.center().y;
    ui.painter().hline(
        (x - 18.)..=(x + 18.),
        y,
        egui::Stroke::new(
            1.5,
            if grip.hovered() || grip.dragged() {
                accent(ui)
            } else {
                ui.visuals().widgets.noninteractive.bg_stroke.color
            },
        ),
    );
    if grip.double_clicked() {
        chrome.prefs.height = MIN_HEIGHT;
    } else if (grip.dragged() || grip.drag_stopped())
        && let Some(pos) = grip.interact_pointer_pos()
    {
        let height = (pos.y - rect.top())
            .round()
            .clamp(f32::from(MIN_HEIGHT), f32::from(MAX_HEIGHT));
        chrome.prefs.height = height as u16;
    }
    if chrome.prefs != old {
        if chrome.prefs.zoom != old.zoom {
            ctx.set_zoom_factor(f32::from(chrome.prefs.zoom) / 100.);
        }
        if chrome.prefs.rgb != old.rgb
            || chrome.prefs.light != old.light
            || chrome.prefs.roomy != old.roomy
            || chrome.prefs.workshop.still != old.workshop.still
        {
            install(&ctx, chrome.prefs);
        }
        chrome.due = Some(now + SAVE_DELAY);
        ctx.request_repaint();
    }
    if let Some(due) = chrome.due {
        if now >= due || ctx.input(|i| i.viewport().close_requested()) {
            chrome.failed = chrome
                .profile
                .as_deref()
                .and_then(|root| chrome.prefs.save(root))
                .is_none();
            chrome.due = None;
        } else {
            ctx.request_repaint_after(due - now);
        }
    }
    ctx.data_mut(|data| data.insert_temp(state_id(), chrome));
    toggle_share
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drag_handle_resizes_shared_top_bar() {
        let ctx = egui::Context::default();
        let pointer = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let frame = |events| {
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(900., 650.),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    top(ui, None, |ui| {
                        ui.label("Carte");
                    })
                },
            )
            .drop_without_applying_deltas();
        };
        let handle = egui::pos2(450., f32::from(MIN_HEIGHT) - 0.5);
        let target = handle + egui::vec2(0., 40.);
        frame(vec![]);
        frame(vec![egui::Event::PointerMoved(handle)]);
        frame(vec![pointer(handle, true)]);
        frame(vec![egui::Event::PointerMoved(target)]);
        frame(vec![pointer(target, false)]);
        let height = ctx.data(|data| data.get_temp::<Chrome>(state_id()).unwrap().prefs.height);
        assert!(height > 70, "La poignée est à {height} points.");
    }

    #[test]
    fn extra_height_reflows_whole_buttons() {
        let ctx = egui::Context::default();
        let draw = || {
            let mut buttons = Vec::new();
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1050., 490.),
                    )),
                    ..Default::default()
                },
                |ui| {
                    top(ui, None, |ui| {
                        for label in [
                            "Créer un projet…",
                            "Ouvrir un projet…",
                            "Ouvrir un monde…",
                            "Bibliothèque de mondes",
                            "Retour au projet en cours",
                        ] {
                            let rect = ui.button(label).rect;
                            assert!(ui.clip_rect().contains_rect(rect));
                            assert!(buttons.iter().all(|other| !rect.intersects(*other)));
                            buttons.push(rect);
                        }
                    });
                },
            )
            .drop_without_applying_deltas();
            buttons.last().unwrap().bottom()
        };
        let single = draw();
        ctx.data_mut(|d| {
            let mut chrome = d.get_temp::<Chrome>(state_id()).unwrap();
            chrome.prefs.height = 105;
            d.insert_temp(state_id(), chrome);
        });
        assert!(draw() > single);
    }

    #[test]
    fn settings_cover_three_pages_and_keep_the_toolbar_reachable() {
        let ctx = egui::Context::default();
        for width in [590., 820., 1420.] {
            for tab in [
                dialog::Tab::Interface,
                dialog::Tab::Keys,
                dialog::Tab::Connectors,
            ] {
                for _ in 0..2 {
                    ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(egui::Rect::from_min_size(
                                egui::Pos2::ZERO,
                                egui::vec2(width, 490.),
                            )),
                            ..Default::default()
                        },
                        |ui| {
                            top(ui, None, |ui| {
                                for label in [
                                    "Projets",
                                    "Carte",
                                    "Plateau 3D",
                                    "Storyboard",
                                    "Animatique",
                                    "Blender",
                                    "Partager avec Codex",
                                    "Cadrer",
                                    "Voir caméra",
                                    "+ Caméra",
                                    "Vue",
                                ] {
                                    let rect = ui.button(label).rect;
                                    assert!(
                                        ui.clip_rect().contains(rect.center()),
                                        "{label} {rect:?}"
                                    );
                                }
                            });
                            ctx.data_mut(|d| {
                                let mut c = d.get_temp::<Chrome>(state_id()).unwrap();
                                c.tab = Some(tab);
                                d.insert_temp(state_id(), c);
                            });
                        },
                    )
                    .drop_without_applying_deltas();
                    assert!(settings_open(&ctx));
                }
            }
        }
    }

    #[test]
    fn appearance_round_trip_and_height_bound() {
        let path = std::env::temp_dir().join(format!(
            "gx-interface-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        let root = canonical(&path).unwrap();
        assert!(Preferences::read(&root).is_none());
        let legacy = root.join("interface-v1.json");
        let bytes = br#"{"height":42,"light":false,"rgb":[25,27,34]}"#;
        fs::write(&legacy, bytes).unwrap();
        let migrated = Preferences::read(&root).unwrap();
        assert_eq!(migrated.height, 42);
        assert_eq!(migrated.zoom, 100);
        let v2 = root.join("interface-v2.json");
        let previous = br#"{"height":54,"zoom":110,"bindings":[1,0,2,3,4,5,6,7,8,9]}"#;
        fs::write(&v2, previous).unwrap();
        let upgraded = Preferences::read(&root).unwrap();
        assert_eq!(upgraded.zoom, 110);
        assert_eq!(serde_json::to_value(upgraded.bindings).unwrap()[0], 1);
        let custom = Preferences {
            rgb: [180, 51, 199],
            light: true,
            height: 94,
            roomy: true,
            zoom: 125,
            workshop: Workshop {
                track: 39,
                english: true,
                still: true,
                snap: true,
                yaw: 90,
                details: true,
                ..Workshop::default()
            },
            ..Preferences::default()
        };
        custom.save(&root).unwrap();
        let ctx = egui::Context::default();
        let loaded = Preferences::read(&root).unwrap();
        assert!(loaded == custom);
        assert_eq!(fs::read(legacy).unwrap(), bytes);
        assert_eq!(fs::read(v2).unwrap(), previous);
        install(&ctx, loaded);
        assert!(!ctx.global_style().visuals.dark_mode);
        assert_eq!(ctx.global_style().animation_time, 0.);
        Preferences {
            height: 900,
            ..custom
        }
        .save(&root)
        .unwrap();
        assert_eq!(Preferences::read(&root).unwrap().height, MAX_HEIGHT);
        fs::remove_dir_all(&root).unwrap();
    }
}
