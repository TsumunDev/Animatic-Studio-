//! Camera auditions are temporary. Format variants create separate registry entries.
use super::*;
use crate::{
    project::{atomic, canonical},
    studio::theme,
};
use egui::{Key, Ui};
use serde::{Deserialize, Serialize};

const DIGITS: [Key; 9] = [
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

#[derive(Default, Copy, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pins {
    main: Option<u64>,
    slots: [Option<u64>; 9],
}

#[derive(Default)]
pub(super) struct CameraKeys {
    pins: Pins,
    file: String,
    audition: Option<(u64, u32)>,
}
impl CameraKeys {
    fn read(file: &str) -> R<Pins> {
        let root = home::profile().ok_or("Profil introuvable.")?;
        let path = root.join(file);
        match path.symlink_metadata() {
            Ok(meta) if meta.is_file() && meta.len() <= 1024 && canonical(&path)? == path => {
                crate::project::read(&path)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Pins::default()),
            _ => Err("Favoris caméra inaccessibles.".into()),
        }
    }
    pub(super) fn load(rig: &Rig) -> Self {
        let hash = Sha256::digest(rig.record_path().as_os_str().as_encoded_bytes());
        let file = format!("camera-keys-{hash:x}.json");
        let pins = Self::read(&file).unwrap_or_default();
        Self {
            file,
            pins,
            audition: None,
        }
    }
    fn save(&mut self, next: Pins) -> R<()> {
        let root = home::profile().ok_or("Profil introuvable.")?;
        if canonical(&root)? != root {
            return Err("Profil inaccessible.".into());
        }
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(root.join("camera-keys.lock"))
            .map_err(|_| "Profil inaccessible.")?;
        lock.try_lock()
            .map_err(|_| "Favoris en cours de modification.")?;
        let current = Self::read(&self.file)?;
        if self.pins != current {
            self.pins = current;
            return Err("Favoris actualisés depuis une autre fenêtre. Réessaie.".into());
        }
        atomic(
            &root,
            &self.file,
            &serde_json::to_vec(&next).map_err(|_| "Favoris invalides.")?,
        )?;
        self.pins = next;
        Ok(())
    }
    fn next(&self, cameras: &[Camera], current: Option<u64>) -> Option<u64> {
        if let Some((id, _)) = self.audition
            && let Some(i) = cameras.iter().position(|c| c.id == id)
        {
            return Some(cameras[(i + 1) % cameras.len()].id);
        }
        [self.pins.main, current]
            .into_iter()
            .flatten()
            .find(|&id| cameras.iter().any(|c| c.id == id))
            .or_else(|| cameras.first().map(|c| c.id))
    }
    pub(super) fn suffix(&self, id: u64, ctx: &egui::Context) -> String {
        let mut s = if self.pins.main == Some(id) {
            "   · principale".into()
        } else {
            String::new()
        };
        if let Some(i) = self.pins.slots.iter().position(|v| *v == Some(id)) {
            s.push_str(&format!("   [{}]", theme::key_label(ctx, DIGITS[i])));
        }
        s
    }
    pub(super) fn menu(&mut self, ui: &mut Ui, c: &Camera, cameras: &[Camera]) -> R<()> {
        let mut pins = self.pins;
        let main = pins.main == Some(c.id);
        if ui
            .button(if main {
                "Retirer comme principale"
            } else {
                "Définir comme principale"
            })
            .clicked()
        {
            pins.main = (!main).then_some(c.id);
        }
        ui.menu_button("Accès direct", |ui| {
            for (i, key) in DIGITS.into_iter().enumerate() {
                let old = pins.slots[i];
                let label = match cameras.iter().find(|c| Some(c.id) == old) {
                    Some(other) if other.id == c.id => "Libérer".into(),
                    Some(other) => format!("Remplacer · {}", other.name),
                    None => "Attribuer".into(),
                };
                if ui
                    .button(format!("{}    {label}", theme::key_label(ui.ctx(), key)))
                    .clicked()
                {
                    for value in &mut pins.slots {
                        if *value == Some(c.id) {
                            *value = None;
                        }
                    }
                    pins.slots[i] = (old != Some(c.id)).then_some(c.id);
                    ui.close();
                }
            }
        });
        if pins != self.pins {
            ui.close();
            self.save(pins)?;
        }
        Ok(())
    }
}

/// Preserve the complete vertical projection. Only the horizontal extent changes.
fn target_format(source: View) -> (&'static str, f32) {
    if source.aspect >= 1. {
        ("9:16", 9. / 16.)
    } else {
        ("16:9", 16. / 9.)
    }
}

fn variant_spec(source: &Camera) -> R<(String, View)> {
    if source.locked {
        return Err("Déverrouille d’abord la caméra source.".into());
    }
    source.view.validate()?;
    let (label, aspect) = target_format(source.view);
    let suffix = format!(" · {label}");
    let base = source
        .name
        .strip_suffix(" · 9:16")
        .or_else(|| source.name.strip_suffix(" · 16:9"))
        .unwrap_or(&source.name);
    // Keep both the registry byte limit and the inspector's character limit.
    let mut name = String::new();
    for c in base.trim().chars().take(64 - suffix.chars().count()) {
        if name.len() + c.len_utf8() + suffix.len() > 96 {
            break;
        }
        name.push(c);
    }
    name.truncate(name.trim_end().len());
    name.push_str(&suffix);
    Ok((
        name,
        View {
            aspect,
            ..source.view
        },
    ))
}

// Live::change owns the temporary rig and only installs it after a successful save.
fn add_variant(rig: &mut Rig, source: &Camera) -> R<()> {
    if rig.selected != Some(source.id) {
        return Err("Choisis la caméra à décliner.".into());
    }
    let (name, view) = variant_spec(source)?;
    rig.check_saved_camera(source)?;
    let id = rig.add(view)?;
    rig.edit(id, name, view)
}

impl Live {
    pub(super) fn camera_variant_button(&mut self, ui: &mut Ui) {
        let Some(source) = self.edit.as_ref() else {
            return;
        };
        let blocked = if source.locked {
            Some("Déverrouille d’abord la caméra source.")
        } else if self.dirty() {
            Some("Applique ou annule les réglages de caméra.")
        } else if self.board.playing.is_some() {
            Some("Mets la lecture en pause.")
        } else if self.review.preview.is_some() || self.delete || self.transfer.is_some() {
            Some("Termine l’opération en cours.")
        } else {
            None
        };
        let (label, aspect) = target_format(source.view);
        let side = if aspect < source.view.aspect {
            "Les côtés sont recadrés."
        } else {
            "Le cadre s’élargit sur les côtés."
        };
        let button =
            egui::Button::new(format!("+ Variante {label}  ·  CAM {:02}", source.id)).truncate();
        let hint = format!(
            "Créer une caméra indépendante depuis « {} ».\nMême position, même axe et même champ vertical. {side}\nLes plans et la caméra source restent inchangés.",
            source.name
        );
        let action = ui
            .add_enabled(blocked.is_none(), button)
            .on_hover_text(hint)
            .on_disabled_hover_text(blocked.unwrap_or_default());
        if action.clicked() {
            let source = source.clone();
            if self.change(|rig| add_variant(rig, &source))
                && let Some(id) = self.rig.selected
            {
                self.cancel_gizmo();
                self.camera_keys.audition = Some((id, self.board.doc.pos.head));
                self.solo = true;
            }
        }
    }
    pub(super) fn camera_for_plan(&self) -> Option<&Camera> {
        self.audition().or(self.edit.as_ref())
    }
    pub(super) fn audition(&self) -> Option<&Camera> {
        let (id, head) = self.camera_keys.audition?;
        (self.solo
            && self.board.playing.is_none()
            && self.board.mode() == Mode::Stage
            && head == self.board.doc.pos.head)
            .then(|| self.rig.cameras.iter().find(|c| c.id == id))
            .flatten()
    }
    pub(super) fn end_audition(&mut self) {
        self.camera_keys.audition = None;
    }
    pub(super) fn camera_shortcuts(&mut self, pressed: impl Fn(Key) -> bool) {
        if pressed(Key::M) {
            self.monitor = !self.monitor;
        }
        if pressed(Key::T) {
            self.guides = !self.guides;
        }
        let cycle = pressed(Key::Num0);
        let slot = DIGITS.into_iter().position(pressed);
        if !cycle && slot.is_none() {
            return;
        }
        if self.dirty() {
            self.board
                .error("Applique ou annule les réglages de caméra.".into());
            return;
        }
        let id = if let Some(i) = slot {
            self.camera_keys.pins.slots[i].filter(|id| self.rig.cameras.iter().any(|c| c.id == *id))
        } else {
            self.camera_keys.next(
                &self.rig.cameras,
                self.board.monitor().map(|c| c.id).or(self.rig.selected),
            )
        };
        let Some(id) = id else {
            self.board.error(
                if cycle {
                    "Enregistre une caméra sur le plateau."
                } else {
                    "Caméras → clic droit sur une caméra → Accès direct."
                }
                .into(),
            );
            return;
        };
        self.cancel_gizmo();
        self.review.preview = None;
        self.board.pause();
        self.camera_keys.audition = Some((id, self.board.doc.pos.head));
        self.solo = true;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn variants_preserve_vertical_projection_and_never_mutate_source() {
        for ortho in [false, true] {
            let original = Camera {
                id: 7,
                name: "Rivière".into(),
                locked: false,
                revision: 9,
                view: View {
                    eye: [123., -4., 81.],
                    yaw: 119.,
                    pitch: 25.,
                    fov: 41.,
                    scale: 15.,
                    ortho,
                    ..Default::default()
                },
            };
            let before = original.clone();
            let (name, view) = variant_spec(&original).unwrap();
            assert_eq!(
                view,
                View {
                    aspect: 9. / 16.,
                    ..original.view
                }
            );
            let mut portrait = Camera {
                id: 8,
                name,
                view,
                ..original.clone()
            };
            let (name, landscape) = variant_spec(&portrait).unwrap();
            assert_eq!(landscape, original.view);
            assert_eq!(name, "Rivière · 16:9");
            portrait.view.eye[0] += 10.;
            assert_eq!(original, before);
            portrait.locked = true;
            assert!(variant_spec(&portrait).is_err());
        }
    }

    #[test]
    fn long_variant_names_fit_registry_and_editor() {
        for base in ["é".repeat(48), "人".repeat(32), "A".repeat(96)] {
            let camera = Camera {
                id: 1,
                name: base,
                locked: false,
                revision: 1,
                view: View::default(),
            };
            let (name, _) = variant_spec(&camera).unwrap();
            assert!(name.len() <= 96 && name.chars().count() <= 64 && name.ends_with(" · 9:16"));
        }
    }

    #[test]
    #[ignore = "GX_CAST_DEMO, GEONEXIS_BIN and GX_PIPELINE on a disposable Vallée copy"]
    fn saved_variant_can_move_without_changing_original_or_storyboard() {
        let (p, frame) = performance::tests::project();
        let mut rig = Rig::open(&p, &frame, View::default()).unwrap();
        let before = story::Board::open(&p, &rig, None).unwrap();
        let original_id = rig.add(View::default()).unwrap();
        rig.save().unwrap();
        let source = rig.cameras.last().unwrap().clone();
        add_variant(&mut rig, &source).unwrap();
        rig.save().unwrap();
        let mut rig = Rig::open(&p, &frame, View::default()).unwrap();
        let id = rig.selected.unwrap();
        assert_ne!(id, original_id);
        let mut portrait = rig.cameras.iter().find(|c| c.id == id).unwrap().view;
        assert_eq!(portrait.aspect, 9. / 16.);
        portrait.eye[0] += 3.;
        rig.edit(id, "Portrait".into(), portrait).unwrap();
        rig.lock(original_id, true).unwrap();
        rig.selected = Some(original_id);
        rig.save().unwrap();
        let mut rig = Rig::open(&p, &frame, View::default()).unwrap();
        let original = rig
            .cameras
            .iter()
            .find(|c| c.id == original_id)
            .unwrap()
            .clone();
        assert_eq!(original.view, source.view);
        assert!(add_variant(&mut rig, &original).is_err());
        assert_eq!(
            rig.cameras.iter().find(|c| c.id == id).unwrap().view,
            portrait
        );
        let after = story::Board::open(&p, &rig, None).unwrap();
        assert_eq!(after.doc.revision, before.doc.revision);
        assert_eq!(after.doc.cut, before.doc.cut);
    }

    #[test]
    fn cycle_wraps_and_ignores_removed_camera() {
        let mut keys = CameraKeys::default();
        let cams = [4, 12, 16].map(|id| Camera {
            id,
            name: id.to_string(),
            locked: false,
            revision: 1,
            view: View::default(),
        });
        assert_eq!(keys.next(&[], None), None);
        keys.pins.main = Some(16);
        assert_eq!(keys.next(&cams, Some(12)), Some(16));
        keys.audition = Some((16, 0));
        assert_eq!(keys.next(&cams, None), Some(4));
        assert_eq!(keys.next(&cams[..2], Some(12)), Some(12));
    }
}
