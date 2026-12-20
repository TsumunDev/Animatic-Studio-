//! An explicit per-profile layout. Clamp saved positions to the current viewport.
use super::*;
use crate::project::{atomic, canonical};
use serde::{Deserialize, Serialize};
use std::io::Read;

const NAME: &str = "stage-layout-v1.json";
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Layout {
    pub panel: u16,
    pub monitor: u16,
    xy: [i32; 2],
    pub guides: bool,
    pub markers: bool,
    pub show: bool,
    pub pin: bool,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            panel: 308,
            monitor: 340,
            xy: [16, 62],
            guides: true,
            markers: true,
            show: true,
            pin: false,
        }
    }
}
impl Layout {
    pub fn load() -> Option<Self> {
        let path = home::profile()?.join(NAME);
        if canonical(&path).ok()? != path || !path.symlink_metadata().ok()?.is_file() {
            return None;
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .ok()?
            .take(1025)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() > 1024 {
            return None;
        }
        let mut v: Self = serde_json::from_slice(&bytes).ok()?;
        v.panel = v.panel.clamp(272, 720);
        v.monitor = v.monitor.clamp(156, 1200);
        Some(v)
    }
    pub fn position(&self, rect: egui::Rect) -> egui::Pos2 {
        egui::pos2(
            (self.xy[0] as f32).clamp(
                rect.left(),
                (rect.right() - self.monitor as f32 - 18.).max(rect.left()),
            ),
            (self.xy[1] as f32).clamp(rect.top(), (rect.bottom() - 160.).max(rect.top())),
        )
    }
    pub fn track(&mut self, rect: egui::Rect) {
        self.xy = [rect.left().round() as i32, rect.top().round() as i32];
        self.monitor = (rect.width() - 16.).round().clamp(156., 1200.) as u16;
    }
    fn save(self) -> R<()> {
        let root = home::profile().ok_or("Profil absent.")?;
        if canonical(&root)? != root {
            return Err("Profil inaccessible.".into());
        }
        atomic(
            &root,
            NAME,
            &serde_json::to_vec(&self).map_err(|_| "Disposition invalide.")?,
        )
    }
}
impl Live {
    pub(super) fn layout_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Disposition", |ui| {
            ui.checkbox(&mut self.safe,"Marges du moniteur · 90 % et 80 %")
                .on_hover_text("Cadre blanc pour l’action, ambre pour les titres. Affiche le temps et la focale dans le moniteur. Temporaire.");
            ui.checkbox(&mut self.layout.pin, "Épingler la vitesse");
            ui.weak("Panneau, moniteur, tiers et repères · ce profil");
            if ui.button("Mémoriser la disposition").clicked() {
                self.layout.guides = self.guides;
                self.layout.markers = self.markers;
                self.layout.show = self.monitor;
                self.layout_note = match self.layout.save() {
                    Ok(()) => "Disposition enregistrée.".into(),
                    Err(e) => e,
                };
            }
            if !self.layout_note.is_empty() {
                ui.label(&self.layout_note);
            }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_monitor_can_be_reached_on_a_small_display() {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(820., 550.));
        let layout = Layout {
            xy: [-3800, 2900],
            ..Default::default()
        };
        let p = layout.position(screen);
        assert!(screen.contains(p) && screen.contains(p + egui::vec2(150., 100.)));
    }
}
