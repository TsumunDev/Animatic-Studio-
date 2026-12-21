use super::chrome;
use eframe::egui::{self, Key};
use serde::{Deserialize, Serialize};

const ACTIONS: [(Key, &str); 23] = [
    (Key::F, "Cadrer la sélection"),
    (Key::V, "Caméra du plan / vue libre"),
    (Key::C, "Ajouter une caméra"),
    (Key::G, "Placer le pivot"),
    (Key::Tab, "Immersion"),
    (Key::Space, "Lecture / pause"),
    (Key::Home, "Début de la séquence"),
    (Key::End, "Fin de la séquence"),
    (Key::F6, "Lieux et prises"),
    (Key::F7, "Inspecteur d’export"),
    (Key::Num0, "Caméra principale / suivante"),
    (Key::Num1, "Caméra favorite 1"),
    (Key::Num2, "Caméra favorite 2"),
    (Key::Num3, "Caméra favorite 3"),
    (Key::Num4, "Caméra favorite 4"),
    (Key::Num5, "Caméra favorite 5"),
    (Key::Num6, "Caméra favorite 6"),
    (Key::Num7, "Caméra favorite 7"),
    (Key::Num8, "Caméra favorite 8"),
    (Key::Num9, "Caméra favorite 9"),
    (Key::M, "Afficher le moniteur"),
    (Key::H, "Vue générale"),
    (Key::T, "Grille des tiers"),
];

// The first ten slots are the original assignments. Do not reorder saved indices.
const KEYS: &[Key] = &[
    Key::F,
    Key::V,
    Key::C,
    Key::G,
    Key::Tab,
    Key::Space,
    Key::Home,
    Key::End,
    Key::F6,
    Key::F7,
    Key::B,
    Key::H,
    Key::I,
    Key::J,
    Key::K,
    Key::L,
    Key::M,
    Key::N,
    Key::O,
    Key::P,
    Key::T,
    Key::U,
    Key::X,
    Key::Y,
    Key::F1,
    Key::F2,
    Key::F3,
    Key::F4,
    Key::F5,
    Key::F8,
    Key::F9,
    Key::F10,
    Key::F11,
    Key::F12,
    Key::Num0,
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
];

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
pub(super) struct Bindings([u8; ACTIONS.len()]);

impl Default for Bindings {
    fn default() -> Self {
        Self(ACTIONS.map(|(key, _)| {
            KEYS.iter()
                .position(|k| *k == key)
                .expect("available action key") as u8
        }))
    }
}

impl<'de> Deserialize<'de> for Bindings {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let saved = Vec::<u8>::deserialize(d)?;
        let mut b = Self::default();
        if saved.len() != 10 && saved.len() != ACTIONS.len() {
            return Err(serde::de::Error::custom("incompatible key bindings"));
        }
        b.0[..saved.len()].copy_from_slice(&saved);
        if saved.len() == 10 {
            for i in 10..b.0.len() {
                if b.0[..i].contains(&b.0[i]) {
                    b.0[i] = (0..KEYS.len() as u8)
                        .find(|n| !b.0.contains(n))
                        .expect("spare binding");
                }
            }
        }
        b.validate();
        Ok(b)
    }
}

fn label(k: Key) -> &'static str {
    match k {
        Key::Space => "Espace",
        Key::Home => "Début",
        Key::End => "Fin",
        _ => k.name(),
    }
}

impl Bindings {
    pub(super) fn validate(&mut self) {
        if self
            .0
            .iter()
            .enumerate()
            .any(|(i, k)| *k as usize >= KEYS.len() || self.0[..i].contains(k))
        {
            *self = Self::default();
        }
    }

    fn resolve(self, default: Key) -> Key {
        ACTIONS
            .iter()
            .position(|(k, _)| *k == default)
            .map_or(default, |i| KEYS[self.0[i] as usize])
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        let id = ui.scope_id().with("filter-actions");
        let mut query = ui
            .ctx()
            .data(|d| d.get_temp::<String>(id))
            .unwrap_or_default();
        ui.add(
            egui::TextEdit::singleline(&mut query)
                .hint_text("Rechercher une action")
                .char_limit(64),
        );
        let filter = query.trim().to_lowercase();
        ui.ctx().data_mut(|d| d.insert_temp(id, query));
        ui.weak("Les touches de déplacement restent réservées. Une touche par action.");
        egui::Grid::new("keys")
            .striped(true)
            .spacing([25., 5.])
            .show(ui, |ui| {
                for (i, (_, name)) in ACTIONS.iter().enumerate() {
                    if !name.to_lowercase().contains(&filter) {
                        continue;
                    }
                    ui.label(*name);
                    egui::ComboBox::from_id_salt(i)
                        .width(108.)
                        .selected_text(label(KEYS[self.0[i] as usize]))
                        .show_ui(ui, |ui| {
                            for (slot, &k) in KEYS.iter().enumerate() {
                                let other = self
                                    .0
                                    .iter()
                                    .position(|v| usize::from(*v) == slot)
                                    .filter(|&j| j != i);
                                if let Some(j) = other {
                                    ui.add_enabled(false, egui::Button::new(label(k)))
                                        .on_disabled_hover_text(ACTIONS[j].1);
                                } else {
                                    ui.selectable_value(&mut self.0[i], slot as u8, label(k));
                                }
                            }
                        });
                    ui.end_row();
                }
            });
        if ui.button("Rétablir les touches").clicked() {
            *self = Self::default();
        }
    }
}

pub(crate) fn key(ctx: &egui::Context, default: Key) -> Key {
    chrome::bindings(ctx).resolve(default)
}

pub(crate) fn key_label(ctx: &egui::Context, default: Key) -> &'static str {
    label(key(ctx, default))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_bindings_take_priority_over_new_defaults() {
        let b: Bindings = serde_json::from_str("[16,1,2,3,4,5,6,7,8,9]").unwrap();
        assert_eq!(b.resolve(Key::F), Key::M);
        assert_ne!(b.resolve(Key::M), Key::M);
        assert_eq!(b.resolve(Key::Num0), Key::Num0);
        let copy: Bindings = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
        assert!(copy == b);
    }
    #[test]
    fn reserved_and_duplicate_keys_never_override_navigation() {
        let mut b = Bindings::default();
        for (k, _) in ACTIONS {
            assert_eq!(b.resolve(k), k);
        }
        b.0[0] = 10;
        b.validate();
        assert_eq!(b.resolve(Key::F), Key::B);
        for bad in [1, 255] {
            b.0[0] = bad;
            b.validate();
            assert!(b == Bindings::default());
        }
        assert!(!KEYS.contains(&Key::Z));
    }
}
