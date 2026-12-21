//! An explicit per-profile layout. Clamp saved positions to the current viewport.
use super::*;
use crate::project::{atomic, canonical};
use serde::{Deserialize, Serialize};
use std::io::Read;

const NAME: &str = "stage-layout-v2.json";
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Layout {
    pub panel: u16,
    #[serde(default = "default_timeline")]
    pub timeline: u16,
    pub monitor: u16,
    xy: [i32; 2],
    pub guides: bool,
    pub markers: bool,
    pub show: bool,
    pub pin: bool,
}
fn default_timeline() -> u16 {
    206
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            panel: 308,
            timeline: default_timeline(),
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
        Self::read(NAME)
    }
    fn read(name: &str) -> Option<Self> {
        let mut path = home::profile()?.join(name);
        if name == NAME && !path.try_exists().ok()? {
            path = home::profile()?.join("stage-layout-v1.json");
        }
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
        v.timeline = v.timeline.max(96);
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
        self.store(NAME)
    }
    fn store(self, name: &str) -> R<()> {
        let root = home::profile().ok_or("Profil absent.")?;
        if canonical(&root)? != root {
            return Err("Profil inaccessible.".into());
        }
        atomic(
            &root,
            name,
            &serde_json::to_vec(&self).map_err(|_| "Disposition invalide.")?,
        )
    }
}
const SLOTS: [(&str, &str); 3] = [
    ("Repérage", "stage-scout.json"),
    ("Mise en scène", "stage-direct.json"),
    ("Relecture", "stage-review.json"),
];
fn preset(i: usize) -> Layout {
    match i {
        0 => Layout {
            panel: 276,
            timeline: 100,
            show: false,
            markers: false,
            ..Default::default()
        },
        1 => Layout {
            panel: 384,
            monitor: 408,
            ..Default::default()
        },
        _ => Layout {
            timeline: 298,
            monitor: 482,
            markers: false,
            guides: false,
            ..Default::default()
        },
    }
}
pub(super) fn widget(ctx: &egui::Context, name: &str) -> egui::Id {
    let n = ctx
        .data(|v| v.get_temp::<u64>(egui::Id::unique("layout-generation")))
        .unwrap_or_default();
    egui::Id::unique((name, n))
}
impl Live {
    pub(super) fn restore_layout(&mut self, ctx: &egui::Context, v: Layout) {
        let key = egui::Id::unique("layout-generation");
        ctx.data_mut(|d| {
            let n = d.get_temp::<u64>(key).unwrap_or_default();
            d.insert_temp(key, n.wrapping_add(1))
        });
        self.layout = v;
        self.detached = false;
        self.guides = v.guides;
        self.markers = v.markers;
        self.monitor = v.show;
        self.focus = false;
        self.solo = false;
        self.layout_note = "Disposition appliquée.".into();
        ctx.request_repaint();
    }
    fn snapshot_layout(&self) -> Layout {
        Layout {
            guides: self.guides,
            markers: self.markers,
            show: self.monitor,
            ..self.layout
        }
    }
    // Only persist the resized dimension. Monitor and overlay settings remain opt-in.
    pub(super) fn remember_size(&mut self, ui: &egui::Ui, size: f32, timeline: bool) {
        let size = size.round() as u16;
        let current = if timeline {
            &mut self.layout.timeline
        } else {
            &mut self.layout.panel
        };
        let id = egui::Id::unique(("stage-sizing", timeline));
        let (down, released) =
            ui.input(|i| (i.pointer.primary_down(), i.pointer.primary_released()));
        if *current != size && (down || released) {
            ui.data_mut(|d| d.insert_temp(id, true));
        }
        *current = size;
        if released
            && ui
                .data_mut(|d| d.remove_temp::<bool>(id))
                .unwrap_or_default()
        {
            let mut profile = match Layout::load() {
                Some(profile) => profile,
                None if home::profile()
                    .is_some_and(|root| root.join(NAME).try_exists().unwrap_or(true)) =>
                {
                    self.layout_note =
                        "Disposition illisible, taille conservée pour cette session.".into();
                    return;
                }
                None => Layout::default(),
            };
            if timeline {
                profile.timeline = size;
            } else {
                profile.panel = size;
            }
            if let Err(e) = profile.save() {
                self.layout_note = e;
            }
        }
    }
    pub(super) fn layout_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Disposition", |ui| {
            for (i,(label,file)) in SLOTS.iter().copied().enumerate(){
                ui.horizontal(|ui|{
                    if ui.add_sized([142.,24.],egui::Button::new(label)).clicked(){
                        self.restore_layout(ui.ctx(),Layout::read(file).unwrap_or_else(||preset(i)));
                        ui.close();
                    }
                    if ui.small_button("Enregistrer").on_hover_text(format!("Remplacer la disposition {label}")).clicked(){
                        self.layout_note=match self.snapshot_layout().store(file){Ok(())=>format!("{label} mémorisé."),Err(e)=>e};
                    }
                });
            }
            if ui.button("Réinitialiser les panneaux · Ctrl+Maj+F12").clicked(){
                self.restore_layout(ui.ctx(),Layout::default());ui.close();
            }
            ui.separator();
            ui.checkbox(&mut self.safe,"Marges du moniteur · 90 % et 80 %")
                .on_hover_text("Cadre blanc pour l’action, ambre pour les titres. Affiche le temps et la focale dans le moniteur. Temporaire.");
            ui.checkbox(&mut self.layout.pin, "Épingler la vitesse");
            ui.weak("Taille des panneaux mémorisée au relâchement");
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
    fn timeline_size_migrates_existing_profiles() {
        let mut value = serde_json::to_value(Layout::default()).unwrap();
        value.as_object_mut().unwrap().remove("timeline");
        let mut old: Layout = serde_json::from_value(value).unwrap();
        assert_eq!(old.timeline, default_timeline());
        old.timeline = 341;
        let loaded: Layout = serde_json::from_slice(&serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(loaded.timeline, 341);
    }
    #[test]
    fn named_layouts_are_independent_and_resettable() {
        assert!(!preset(0).show);
        assert!(preset(1).panel > preset(0).panel);
        assert!(preset(2).timeline > preset(1).timeline);
        for i in 0..3 {
            let v = preset(i);
            let copy: Layout = serde_json::from_slice(&serde_json::to_vec(&v).unwrap()).unwrap();
            assert_eq!(copy.timeline, v.timeline);
            assert_eq!(copy.xy, v.xy);
        }
    }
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
