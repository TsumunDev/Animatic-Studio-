use super::*;
use egui::{Color32, Stroke, Ui, vec2};
use std::collections::BTreeMap;

const PLUS: Color32 = Color32::from_rgb(78, 210, 156);
const MINUS: Color32 = Color32::from_rgb(255, 118, 112);
const CHANGE: Color32 = Color32::from_rgb(255, 192, 83);

struct Delta {
    at: [f64; 3],
    color: Color32,
    label: String,
}

pub(super) struct Preview {
    before: Cast,
    rows: Vec<Delta>,
    selected: usize,
}

fn free(item: &Item) -> bool {
    !item.actor() && item.link.is_none()
}

// A shared snapshot has its own ID space. Match each identical prop only once.
fn matching(items: &[Item], item: &Item, used: &[bool]) -> Option<usize> {
    let mut probe = item.clone();
    items.iter().enumerate().position(|(i, other)| {
        probe.id = other.id;
        !used[i] && probe == *other
    })
}

fn prop(item: &Item, add: bool) -> Delta {
    let key = &item.keys[0];
    let sign = if add { "+" } else { "−" };
    let hidden = if item.visible { "" } else { " · masqué" };
    let lock = if item.locked { " · verrouillé" } else { "" };
    Delta {
        at: key.pos,
        color: if add { PLUS } else { MINUS },
        label: format!(
            "{sign} {} · {} · {}° ×{}{}{}",
            item.name,
            item.title(),
            key.yaw,
            item.scale,
            hidden,
            lock
        ),
    }
}

impl Preview {
    pub(super) fn new(before: &Cast, after: &Cast) -> Self {
        let mut rows = vec![];
        let mut used = vec![false; after.items.len()];
        let mut unmatched = Vec::new();
        for item in before.items.iter().filter(|i| free(i)) {
            if let Some(i) = matching(&after.items, item, &used) {
                used[i] = true;
            } else {
                unmatched.push(item);
            }
        }
        // Match exact duplicates first, then explain a Java texture toggle in place.
        for item in unmatched {
            let mut probe = item.clone();
            probe.skin = u8::from(item.skin == 0);
            if !item.imported()
                && let Some(i) = matching(&after.items, &probe, &used)
            {
                used[i] = true;
                rows.push(Delta {
                    at: item.keys[0].pos,
                    color: CHANGE,
                    label: format!(
                        "{} · textures Java {}",
                        item.name,
                        if probe.skin == 0 {
                            "désactivées"
                        } else {
                            "activées"
                        }
                    ),
                });
            } else {
                rows.push(prop(item, false));
            }
        }
        for (i, item) in after.items.iter().enumerate() {
            if !used[i] {
                rows.push(prop(item, true));
            }
        }
        let mut cells = BTreeMap::new();
        for &(at, m) in &before.changes {
            cells.insert(at, (Some(m), None));
        }
        for &(at, m) in &after.changes {
            cells.entry(at).or_default().1 = Some(m);
        }
        // None means no override. In particular air (0) is an explicit edit.
        let name =
            |m: Option<u8>| m.map_or("Original", |i| crate::stage::brush::NAMES[usize::from(i)]);
        for (at, (a, b)) in cells {
            if a != b {
                rows.push(Delta {
                    at: at.map(f64::from),
                    color: if a.is_none() {
                        PLUS
                    } else if b.is_none() {
                        MINUS
                    } else {
                        CHANGE
                    },
                    label: format!("{} vers {}", name(a), name(b)),
                });
            }
        }
        Self {
            before: before.clone(),
            rows,
            selected: 0,
        }
    }

    pub(super) fn unchanged(&self, cast: &Cast) -> bool {
        self.before == *cast
    }

    pub(super) fn show(&mut self, ui: &mut Ui) -> bool {
        if self.rows.is_empty() {
            ui.label("Aucune différence.");
            return false;
        }
        ui.weak("Vue du dessus · X à droite · Z vers le bas");
        let (rect, hit) = ui.allocate_exact_size(
            vec2(ui.available_width().max(40.), 114.),
            egui::Sense::click(),
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4., Color32::from_rgb(22, 27, 35));
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for row in &self.rows {
            for j in [0, 2] {
                lo[j] = lo[j].min(row.at[j]);
                hi[j] = hi[j].max(row.at[j]);
            }
        }
        let scale = ((rect.width() - 20.) as f64 / (hi[0] - lo[0]).max(1.))
            .min((rect.height() - 20.) as f64 / (hi[2] - lo[2]).max(1.));
        let project = |r: &Delta| {
            let axis = |j: usize| ((r.at[j] - (lo[j] + hi[j]) / 2.) * scale) as f32;
            rect.center() + vec2(axis(0), axis(2))
        };
        if hit.clicked()
            && let Some(p) = hit.interact_pointer_pos()
        {
            self.selected = (0..self.rows.len())
                .min_by(|&a, &b| {
                    let d = |i: usize| project(&self.rows[i]).distance_sq(p);
                    d(a).total_cmp(&d(b))
                })
                .unwrap_or(0);
        }
        for row in &self.rows {
            painter.circle_filled(project(row), 2.8, row.color);
        }
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(PLUS, "+ Ajout");
            ui.colored_label(MINUS, "− Retrait");
            ui.colored_label(CHANGE, "Modification");
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("‹").clicked() {
                self.selected = (self.selected + self.rows.len() - 1) % self.rows.len();
            }
            let mut n = self.selected + 1;
            ui.add(egui::DragValue::new(&mut n).range(1..=self.rows.len()));
            self.selected = n - 1;
            ui.label(format!("/ {}", self.rows.len()));
            if ui.button("›").clicked() {
                self.selected = (self.selected + 1) % self.rows.len();
            }
        });
        let row = &self.rows[self.selected];
        let p = project(row);
        painter.circle_stroke(p, 6., Stroke::new(1.5, Color32::WHITE));
        ui.label(&row.label);
        let [x, y, z] = row.at;
        ui.monospace(format!("X {x:.2}  Y {y:.2}  Z {z:.2}"));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delta_handles_reassigned_ids_duplicates_air_and_stale_target() {
        let mut a = super::super::super::tests::valley();
        a.changes = vec![([-1, 1, -2], 0), ([-1, 2, -2], 3)];
        let mut b = a.clone();
        b.items.retain(free);
        b.items[0].id = 92;
        assert!(Preview::new(&a, &b).rows.is_empty());
        b.items.push(b.items[0].clone());
        b.changes = vec![([-1, 2, -2], 0), ([-1, 3, -2], 1)];
        let d = Preview::new(&a, &b);
        assert_eq!(d.rows.len(), 4);
        assert_eq!(d.rows[1].label, "Air vers Original");
        assert_eq!(d.rows[2].label, "Pierre vers Air");
        assert_eq!(d.rows[3].label, "Original vers Herbe");
        assert!(d.unchanged(&a));
        a.items[0].locked = true;
        assert!(!d.unchanged(&a));
    }
    #[test]
    fn java_texture_change_keeps_one_marker_per_prop() {
        let a = super::super::super::tests::valley();
        let mut b = a.clone();
        b.items.retain(free);
        b.items[0].skin = u8::from(b.items[0].skin == 0);
        let d = Preview::new(&a, &b);
        assert_eq!(d.rows.len(), 1);
        assert_eq!(d.rows[0].color, CHANGE);
        assert!(d.rows[0].label.contains("textures Java"));
    }
    #[test]
    fn click_on_the_eastern_marker_selects_the_second_change() {
        let ctx = egui::Context::default();
        let mut after = Cast::default();
        after.changes.extend([([-10, 4, -2], 0), ([10, 7, -2], 1)]);
        let mut preview = Preview::new(&Cast::default(), &after);
        let pos = egui::pos2(211., 60.);
        for pressed in [None, Some(true), Some(false)] {
            let mut events = vec![egui::Event::PointerMoved(pos)];
            if let Some(pressed) = pressed {
                events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                });
            }
            ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(240., 360.),
                    )),
                    ..Default::default()
                },
                |ui| {
                    assert!(preview.show(ui));
                },
            )
            .drop_without_applying_deltas();
        }
        assert_eq!(preview.selected, 1);
    }
}
