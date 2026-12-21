//! A mask always describes destinations. A mirror reflects rest-relative rotations across X.
use super::*;
use egui::Ui;

pub(super) struct Gesture {
    owner: Option<(u64, [u8; 32])>,
    pub(super) selected: [bool; MAX_JOINTS],
    pub(super) mirror: bool,
    pub(super) blend: u8,
    pub(super) frames: u32,
}

impl Default for Gesture {
    fn default() -> Self {
        Self {
            owner: None,
            selected: [true; MAX_JOINTS],
            mirror: false,
            blend: 100,
            frames: 1,
        }
    }
}

fn partner(rig: &models::Model, index: usize) -> Option<usize> {
    let name = rig.bones[index].name.as_str();
    let other = match name {
        "AileD" => "AileG",
        "AileG" => "AileD",
        "RemigesD" => "RemigesG",
        "RemigesG" => "RemigesD",
        "right_arm" => "left_arm",
        "left_arm" => "right_arm",
        "right_leg" => "left_leg",
        "left_leg" => "right_leg",
        "right_hand" => "left_hand",
        "left_hand" => "right_hand",
        "right_forearm" => "left_forearm",
        "left_forearm" => "right_forearm",
        "right_foot" => "left_foot",
        "left_foot" => "right_foot",
        _ => return None,
    };
    rig.bones.iter().position(|v| v.name == other)
}

fn delta(to: f32, from: f32) -> f32 {
    (to - from + 180.).rem_euclid(360.) - 180.
}

pub(super) fn corrections(
    key: &Keyframe,
    current: &[V],
    targets: &[(usize, V)],
) -> Vec<(usize, V)> {
    targets
        .iter()
        .filter_map(|&(i, to)| {
            let angles = key.angle(i);
            let corrected = std::array::from_fn(|axis| {
                let difference = delta(to[axis], current[i][axis]);
                if difference.abs() < 0.0001 {
                    angles[axis]
                } else {
                    pose::bounded_angle(angles[axis] + difference)
                }
            });
            (corrected != angles).then_some((i, corrected))
        })
        .collect()
}

impl Gesture {
    pub(super) fn reset(&self, board: &Board, item: &Item, frame: u32) -> R<Comparison> {
        let mut saved = Saved::capture(item, frame, "Retour au clip")?;
        let key = item.sample(frame);
        for (i, v) in saved.rotations.iter_mut().enumerate() {
            let correction = key.angle(i);
            *v = std::array::from_fn(|j| v[j] - correction[j]);
        }
        let settings = Self {
            selected: self.selected,
            ..Self::default()
        };
        let mut comparison = Comparison::direct(&saved, board, item.id, &settings)?;
        comparison.rotations = (0..saved.rotations.len())
            .filter(|&i| self.selected[i] && key.angle(i) != [0.; 3])
            .map(|i| (i, [0.; 3]))
            .collect();
        Ok(comparison)
    }
    pub(super) fn targets(&self, item: &Item, current: &[V], saved: &Saved) -> R<Vec<(usize, V)>> {
        if !(1..=100).contains(&self.blend) {
            return Err(INVALID.into());
        }
        let rig = item.rig(0, 0.);
        let mut targets = Vec::new();
        for (i, bone) in rig.bones.iter().enumerate() {
            if !self.selected[i] {
                continue;
            }
            let desired = if self.mirror {
                let Some(other) = partner(&rig, i) else {
                    continue;
                };
                std::array::from_fn(|j| {
                    bone.rotation[j]
                        + [1., -1., -1.][j]
                            * (saved.rotations[other][j] - rig.bones[other].rotation[j])
                })
            } else {
                saved.rotations[i]
            };
            targets.push((
                i,
                std::array::from_fn(|j| {
                    current[i][j] + delta(desired[j], current[i][j]) * f32::from(self.blend) / 100.
                }),
            ));
        }
        if targets.is_empty() {
            return Err("Choisis au moins un os cible compatible avec ce geste.".into());
        }
        Ok(targets)
    }

    pub(super) fn hold(
        &self,
        item: &Item,
        at: &Context,
        targets: &[(usize, V)],
    ) -> R<Vec<Keyframe>> {
        if !(1..=48).contains(&self.frames) || at.frame + self.frames > at.duration {
            return Err("Le maintien dépasse le montage ou 48 images.".into());
        }
        let mut held = Vec::new();
        for frame in at.frame + 1..at.frame + self.frames {
            let mut k = item.sample(frame);
            for (bone, angles) in corrections(&k, &visible_angles(item, frame), targets) {
                k.set_angle(bone, angles);
            }
            k.at = frame;
            held.push(k);
        }
        Ok(held)
    }

    pub(super) fn panel(&mut self, ui: &mut Ui, actor: &Item, frame: u32, selected: usize) {
        let owner = signature(actor).ok().map(|id| (actor.id, id));
        if owner != self.owner {
            *self = Self {
                owner,
                ..Self::default()
            };
        }
        let rig = actor.rig(0, 0.);
        let key = actor.sample(frame);
        ui.collapsing("Os cibles et maintien", |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Tous").clicked() {
                    self.selected.fill(true);
                }
                if ui.small_button("Aucun").clicked() {
                    self.selected.fill(false);
                }
                if ui.small_button("Os actif seul").clicked() {
                    self.selected.fill(false);
                    self.selected[selected.min(rig.bones.len() - 1)] = true;
                }
            });
            egui::ScrollArea::vertical()
                .id_salt("gesture-mask")
                .max_height(122.)
                .show(ui, |ui| {
                    for (i, bone) in rig.bones.iter().enumerate() {
                        let suffix = if self.mirror {
                            partner(&rig, i).map_or_else(
                                || " · sans paire, ignoré".to_owned(),
                                |j| format!(" ← {}", rig.bones[j].name),
                            )
                        } else {
                            String::new()
                        };
                        ui.checkbox(&mut self.selected[i], format!("{}{suffix}", bone.name));
                    }
                });
            ui.weak(format!("Clip · {} · image {frame}", actor.label(&key)));
        });
        ui.checkbox(&mut self.mirror, "Miroir gauche / droite · paires connues");
        let count = (0..rig.bones.len())
            .filter(|&i| self.selected[i] && (!self.mirror || partner(&rig, i).is_some()))
            .count();
        ui.label(format!("{count} os cibles · ajustement local"));
        ui.add(
            egui::Slider::new(&mut self.blend, 1..=100)
                .suffix(" %")
                .text("Mélange"),
        );
        ui.add(
            egui::Slider::new(&mut self.frames, 1..=48)
                .suffix(" i")
                .text("Maintien"),
        );
    }
}
