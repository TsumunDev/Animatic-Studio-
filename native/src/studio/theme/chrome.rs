//! Shared top bar, profile appearance preferences, and the MCP activity label.
use super::{accent, install};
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

const FILE: &str = "interface-v1.json";
const MIN_HEIGHT: u16 = 35;
const MAX_HEIGHT: u16 = 150;
const SAVE_DELAY: Duration = Duration::from_millis(350);

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Preferences {
    pub(super) rgb: [u8; 3],
    pub(super) light: bool,
    height: u16,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            rgb: [crate::ACCENT.r(), crate::ACCENT.g(), crate::ACCENT.b()],
            light: false,
            height: MIN_HEIGHT,
        }
    }
}

impl Preferences {
    fn read(root: &Path) -> Option<Self> {
        let path = root.join(FILE);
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
    ctx.data_mut(|data| {
        data.insert_temp(
            state_id(),
            Chrome {
                prefs,
                profile,
                due: None,
                failed: false,
                status: None,
            },
        );
    });
}

fn settings(ui: &mut egui::Ui, prefs: &mut Preferences, failed: bool) {
    let config = egui::containers::menu::MenuConfig::new()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    egui::containers::menu::MenuButton::new(
        egui::RichText::new("Interface").color(accent(ui)).strong(),
    )
    .config(config)
    .ui(ui, |ui| {
        ui.set_min_width(235.);
        ui.horizontal(|ui| {
            ui.strong("Couleur d’accent");
            let [r, g, b] = prefs.rgb;
            ui.monospace(format!("#{r:02X}{g:02X}{b:02X}"));
        });
        ui.horizontal(|ui| {
            for (name, color) in [
                ("Bleu", Preferences::default().rgb),
                ("Turquoise", [45, 201, 181]),
                ("Vert", [119, 203, 102]),
                ("Ambre", [247, 174, 59]),
                ("Corail", [245, 107, 94]),
                ("Rose", [236, 98, 162]),
                ("Violet", [164, 127, 245]),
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
        ui.collapsing("Réglage RVB", |ui| {
            for (name, value) in ["Rouge", "Vert", "Bleu"].into_iter().zip(&mut prefs.rgb) {
                ui.add(egui::Slider::new(value, 0..=255).text(name));
            }
        });
        ui.separator();
        ui.add(
            egui::Slider::new(&mut prefs.height, MIN_HEIGHT..=MAX_HEIGHT).text("Hauteur de barre"),
        );
        ui.checkbox(&mut prefs.light, "Interface claire");
        if ui.button("Rétablir l’interface").clicked() {
            *prefs = Preferences::default();
        }
        if failed {
            ui.colored_label(crate::WARN, "Préférences non enregistrées.");
        }
    });
}

fn mcp(ui: &mut egui::Ui, root: Option<&Path>, chrome: &mut Chrome, now: Instant) {
    let Some(root) = root else { return };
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
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(9., 12.), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 3., color);
        ui.label(egui::RichText::new(label).strong())
            .on_hover_text("Connexion locale établie sur ce projet.");
    });
}

pub(crate) fn top(ui: &mut egui::Ui, project: Option<&Path>, body: impl FnOnce(&mut egui::Ui)) {
    let ctx = ui.ctx().clone();
    let mut chrome = ctx
        .data(|data| data.get_temp::<Chrome>(state_id()))
        .unwrap_or(Chrome {
            prefs: Preferences::default(),
            profile: None,
            due: None,
            failed: false,
            status: None,
        });
    let now = Instant::now();
    let old = chrome.prefs;
    let height = f32::from(old.height);
    let response = egui::Panel::top("geonexis-top")
        .exact_size(height)
        .show_separator_line(false)
        .frame(
            egui::Frame::NONE
                .fill(ui.visuals().panel_fill)
                .inner_margin(egui::Margin::symmetric(7, 4)),
        )
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .max_height((height - 10.).max(20.))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new("GEONEXIS")
                                .strong()
                                .monospace()
                                .color(accent(ui)),
                        );
                        mcp(ui, project, &mut chrome, now);
                        settings(ui, &mut chrome.prefs, chrome.failed);
                        ui.separator();
                        body(ui);
                    });
                });
        });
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
        if chrome.prefs.rgb != old.rgb || chrome.prefs.light != old.light {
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
        let custom = Preferences {
            rgb: [180, 51, 199],
            light: true,
            height: 94,
        };
        custom.save(&root).unwrap();
        let ctx = egui::Context::default();
        let loaded = Preferences::read(&root).unwrap();
        assert!(loaded == custom);
        install(&ctx, loaded);
        assert!(!ctx.global_style().visuals.dark_mode);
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
