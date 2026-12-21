use super::{acting::protected, pose::Joint, *};
use crate::studio::theme::label;

const MAX_EVENTS: usize = 8;
const REACH: f64 = 1.15;
const SUPPORT_GAP: f64 = 0.26;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Grip {
    at: u32,
    socket: Option<(u64, usize)>,
    // Relative to the new holder's bone, or a world-space frame on release.
    anchor: Joint,
}

impl Item {
    pub(super) fn grip(&self, frame: u32) -> Option<&Grip> {
        self.handoffs.iter().rev().find(|event| event.at <= frame)
    }

    pub(super) fn holder(&self, frame: u32) -> Option<u64> {
        self.grip(frame).map_or_else(
            || self.link.as_ref().map(|l| l.target),
            |event| event.socket.map(|(actor, _)| actor),
        )
    }

    pub(in crate::stage) fn ever_held_by(&self, actor: u64) -> bool {
        self.link.as_ref().is_some_and(|link| link.target == actor)
            || self
                .handoffs
                .iter()
                .any(|e| e.socket.is_some_and(|(id, _)| id == actor))
    }

    pub(super) fn valid_handoffs(&self, cast: &Cast) -> bool {
        self.handoffs.is_empty()
            || (!self.actor()
                && self.link.is_some()
                && self.handoffs.len() <= MAX_EVENTS
                && self.handoffs.windows(2).all(|p| p[0].at < p[1].at)
                && self.handoffs.iter().all(|e| {
                    let socket = e.socket.is_none_or(|(id, bone)| {
                        cast.items.iter().any(|actor| {
                            actor.id == id && actor.actor() && bone < actor.rig(0, 0.).bones.len()
                        }) && e.anchor.p.iter().all(|x| x.is_finite() && x.abs() <= 32.)
                    });
                    e.at > 0
                        && e.at < MAX_TIME
                        && socket
                        && validate_root_pose(e.anchor.p, 0.).is_ok()
                        && e.anchor
                            .axes
                            .iter()
                            .flatten()
                            .all(|v| v.is_finite() && v.abs() <= 100.)
                        && f64::from(determinant(e.anchor.axes)).is_finite()
                        && determinant(e.anchor.axes) > 1e-8
                }))
    }

    pub(in crate::stage) fn has_handoffs(&self) -> bool {
        !self.handoffs.is_empty()
    }
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn determinant([a, b, c]: [V; 3]) -> f32 {
    dot(a, cross(b, c))
}

fn relative(frame: Joint, world: Joint) -> R<Joint> {
    let [a, b, c] = frame.axes;
    let det = determinant(frame.axes);
    if !det.is_finite() || det < 1e-8 {
        return Err("L’os récepteur n’a pas un repère exploitable.".into());
    }
    let inverse = [cross(b, c), cross(c, a), cross(a, b)];
    let convert = |d: V| inverse.map(|axis| dot(d, axis) / det);
    let offset = std::array::from_fn(|i| (world.p[i] - frame.p[i]) as f32);
    Ok(Joint {
        p: convert(offset).map(f64::from),
        axes: world.axes.map(convert),
    })
}

impl Grip {
    pub(super) fn world(&self, cast: &Cast, frame: u32, preview: Option<RootPreview<'_>>) -> Joint {
        self.socket.map_or(self.anchor, |(id, bone)| {
            let item = cast
                .items
                .iter()
                .find(|i| i.id == id)
                .expect("validated holder");
            let hand = cast.evaluate_preview(item, frame, preview).1[bone];
            Joint {
                p: hand.point(self.anchor.p.map(|x| x as f32)),
                axes: self.anchor.axes.map(|axis| hand.dir(axis)),
            }
        })
    }
}

fn sockets(actor: &Item) -> Vec<(usize, String)> {
    actor
        .rig(0, 0.)
        .bones
        .into_iter()
        .enumerate()
        .filter_map(|(id, bone)| {
            let name = bone.name.to_lowercase();
            ["hand", "wrist", "arm", "grip", "main", "bras"]
                .iter()
                .any(|needle| name.contains(needle))
                .then_some((id, bone.name))
        })
        .collect()
}

fn contact(
    cast: &Cast,
    prop: u64,
    at: u32,
    socket: Option<(u64, usize)>,
    ground: &Floor,
) -> R<(Grip, f64)> {
    let item = cast
        .items
        .iter()
        .find(|i| i.id == prop && !i.actor() && i.visible && !i.locked)
        .ok_or("Accessoire indisponible.")?;
    let owner = item
        .holder(at.saturating_sub(1))
        .ok_or("L’accessoire doit déjà être tenu avant le contact.")?;
    if at == 0
        || item.handoffs.len() >= MAX_EVENTS
        || item.handoffs.last().is_some_and(|event| event.at >= at)
        || socket.is_some_and(|(receiver, _)| receiver == owner)
    {
        return Err("Choisis un contact ultérieur et un autre porteur.".into());
    }
    let key = item.sample(at);
    let world = cast.prop_root(item, &key, item.scale, at, None);
    let (anchor, gap) = if let Some((id, bone)) = socket {
        let actor = cast
            .items
            .iter()
            .find(|i| i.id == id && i.actor() && i.visible && !i.locked)
            .ok_or("Acteur récepteur absent, masqué ou verrouillé.")?;
        if !sockets(actor).iter().any(|(i, _)| *i == bone) {
            return Err("Choisis une main ou un bras disponible sur l’acteur récepteur.".into());
        }
        let hand = cast.evaluate(actor, at).1[bone];
        let gap = world
            .p
            .iter()
            .zip(hand.p)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
            .sqrt();
        (relative(hand, world)?, gap)
    } else {
        let (model, joints) = cast.evaluate(item, at);
        let y = pose::lowest(&model, &joints);
        let support = ground
            .ground(world.p[0], world.p[2])
            .ok_or("Aucun support chargé sous l’accessoire.")?;
        (world, (y - support).abs())
    };
    Ok((Grip { at, socket, anchor }, gap))
}

#[derive(Default)]
pub(super) struct Handoff {
    prop: u64,
    time: u32,
    receiver: Option<u64>,
    socket: Option<usize>,
    preview: Option<(Grip, f64)>,
    error: Option<String>,
}

impl Live {
    pub(super) fn handoff_panel(&mut self, ui: &mut egui::Ui, prop: &Item, frame: u32) {
        if prop.actor() || prop.link.is_none() || prop.locked {
            return;
        }
        ui.collapsing(
            label(ui.ctx(), "Passage ou dépôt", "Handoff or release"),
            |ui| {
                let desk = &mut self.editor.handoff;
                if desk.prop != prop.id {
                    *desk = Handoff {
                        prop: prop.id,
                        time: frame.max(1),
                        ..Default::default()
                    };
                }
                let cast = &self.board.doc.cut.cast;
                let duration = self.board.doc.cut.duration();
                let current = prop.holder(desk.time.saturating_sub(1));
                let receiver = cast
                    .items
                    .iter()
                    .find(|i| Some(i.id) == desk.receiver && i.visible);
                let name = receiver.map_or(
                    label(ui.ctx(), "Déposer sur le support", "Release on surface"),
                    |i| i.name.as_str(),
                );
                let mut changed = ui
                    .add(
                        egui::DragValue::new(&mut desk.time)
                            .range(1..=duration.saturating_sub(1).max(1))
                            .prefix("Contact i"),
                    )
                    .changed();
                egui::ComboBox::from_label(label(ui.ctx(), "Récepteur", "Receiver"))
                    .selected_text(name)
                    .show_ui(ui, |ui| {
                        changed |= ui
                            .selectable_value(
                                &mut desk.receiver,
                                None,
                                label(ui.ctx(), "Déposer sur le support", "Release on surface"),
                            )
                            .changed();
                        for actor in cast.items.iter().filter(|a| {
                            a.actor() && a.visible && !a.locked && Some(a.id) != current
                        }) {
                            changed |= ui
                                .selectable_value(&mut desk.receiver, Some(actor.id), &actor.name)
                                .changed();
                        }
                    });
                if let Some(actor) = cast.items.iter().find(|i| Some(i.id) == desk.receiver) {
                    let hands = sockets(actor);
                    if changed {
                        desk.socket = hands.first().map(|(id, _)| *id);
                    }
                    let name = hands
                        .iter()
                        .find(|(id, _)| Some(*id) == desk.socket)
                        .map_or("Aucun", |(_, label)| label.as_str());
                    egui::ComboBox::from_label(label(ui.ctx(), "Main ou bras", "Hand or arm"))
                        .selected_text(name)
                        .show_ui(ui, |ui| {
                            for (id, name) in hands {
                                changed |= ui
                                    .selectable_value(&mut desk.socket, Some(id), name)
                                    .changed();
                            }
                        });
                }
                if changed {
                    desk.preview = None;
                }
                let receiver = desk.receiver.zip(desk.socket);
                let can_pick = desk.receiver.is_none() || receiver.is_some();
                if ui
                    .add_enabled(
                        can_pick && desk.time < duration,
                        egui::Button::new(label(ui.ctx(), "Vérifier le contact", "Check contact")),
                    )
                    .clicked()
                {
                    self.board.pause();
                    self.board.seek(desk.time);
                    match contact(
                        &self.board.doc.cut.cast,
                        prop.id,
                        desk.time,
                        receiver,
                        &self.floor,
                    ) {
                        Ok(preview) => {
                            desk.preview = Some(preview);
                            desk.error = None;
                        }
                        Err(error) => {
                            desk.preview = None;
                            desk.error = Some(error);
                        }
                    }
                }
                if let Some((_, gap)) = &desk.preview {
                    let limit = if receiver.is_some() {
                        REACH
                    } else {
                        SUPPORT_GAP
                    };
                    ui.label(format!("i{} · écart {:.2} bloc(s)", desk.time, gap));
                    if *gap > limit {
                        ui.colored_label(
                            crate::WARN,
                            "Rapproche la main ou le support avant d’appliquer.",
                        );
                    }
                }
                if let Some(error) = &desk.error {
                    ui.colored_label(crate::WARN, error);
                }
                let limit = if receiver.is_some() {
                    REACH
                } else {
                    SUPPORT_GAP
                };
                let Some((expected, gap)) = desk.preview.as_ref() else {
                    return;
                };
                if ui
                    .add_enabled(
                        *gap <= limit,
                        egui::Button::new(label(
                            ui.ctx(),
                            "Appliquer au contact",
                            "Apply at contact",
                        )),
                    )
                    .clicked()
                {
                    let accepted = expected.clone();
                    let result = protected(&self.board.doc.cut).and_then(|_| {
                        contact(
                            &self.board.doc.cut.cast,
                            prop.id,
                            desk.time,
                            receiver,
                            &self.floor,
                        )
                    });
                    match result {
                        Ok((event, gap)) if event == accepted && gap <= limit => {
                            self.board.edit(false, |cut, _| {
                                let prop = cut
                                    .cast
                                    .items
                                    .iter_mut()
                                    .find(|i| i.id == prop.id)
                                    .ok_or("Accessoire absent.")?;
                                prop.handoffs.push(event);
                                Ok(())
                            });
                            desk.preview = None;
                            desk.error = None;
                        }
                        Ok(_) => {
                            desk.preview = None;
                            desk.error = Some("Le contact a changé. Vérifie-le à nouveau.".into());
                        }
                        Err(error) => {
                            desk.error = Some(error);
                        }
                    }
                }
            },
        );
    }
}

impl Live {
    pub(super) fn handoff_overlay(&self, ui: &egui::Ui, rect: egui::Rect) {
        let Some((event, gap)) = &self.editor.handoff.preview else {
            return;
        };
        let frame = self.board.doc.pos.head;
        if frame != event.at {
            return;
        }
        let cast = &self.board.doc.cut.cast;
        let Some(prop) = cast.items.iter().find(|i| i.id == self.editor.handoff.prop) else {
            return;
        };
        let object = cast
            .prop_root(prop, &prop.sample(frame), prop.scale, frame, None)
            .p;
        let contact = if let Some((target, bone)) = event.socket {
            cast.items
                .iter()
                .find(|i| i.id == target)
                .and_then(|actor| cast.evaluate(actor, frame).1.get(bone).map(|p| p.p))
        } else {
            self.floor
                .ground(object[0], object[2])
                .map(|height| [object[0], height, object[2]])
        };
        let Some(origin) = motion::project(self.rig.free, object, rect) else {
            return;
        };
        let Some(contact) = contact.and_then(|point| motion::project(self.rig.free, point, rect))
        else {
            return;
        };
        let limit = if event.socket.is_some() {
            REACH
        } else {
            SUPPORT_GAP
        };
        let color = if *gap <= limit {
            crate::studio::theme::accent_over_image(ui)
        } else {
            crate::WARN
        };
        let painter = ui.painter_at(rect);
        painter.line_segment([origin, contact], egui::Stroke::new(2., color));
        painter.circle_stroke(contact, 6., egui::Stroke::new(2., color));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handoff_and_release_preserve_world_pose_on_the_contact_frame() {
        let mut cast = crate::stage::performance::tests::valley();
        let prop = 3;
        let hand = sockets(&cast.items[0])[0].0;
        let at = 216;
        let root = |cast: &Cast, time| {
            let item = &cast.items[prop];
            cast.prop_root(item, &item.sample(time), item.scale, time, None)
        };
        let before = root(&cast, at);
        let frame = cast.evaluate(&cast.items[0], at).1[hand];
        let anchor = relative(frame, before).unwrap();
        cast.items[prop].handoffs.push(Grip {
            at,
            socket: Some((1, hand)),
            anchor,
        });
        let after = root(&cast, at);
        let near = |a: Joint, b: Joint| {
            assert!(a.p.iter().zip(b.p).all(|(x, y)| (x - y).abs() < 1e-4));
            assert!(
                a.axes
                    .iter()
                    .flatten()
                    .zip(b.axes.iter().flatten())
                    .all(|(x, y)| (x - y).abs() < 1e-4)
            );
        };
        near(before, after);
        assert_eq!(cast.items[prop].holder(at - 1), Some(2));
        assert_eq!(cast.items[prop].holder(at), Some(1));
        let released = root(&cast, 250);
        cast.items[prop].handoffs.push(Grip {
            at: 250,
            socket: None,
            anchor: released,
        });
        assert_eq!(cast.items[prop].holder(250), None);
        near(root(&cast, 251), released);
        cast.validate().unwrap();
        let read: Cast = serde_json::from_slice(&serde_json::to_vec(&cast).unwrap()).unwrap();
        read.validate().unwrap();
        near(root(&read, 251), released);
        let mut broken = read;
        broken.items[prop].handoffs[0].socket = Some((500, hand));
        assert!(broken.validate().is_err());
    }
}
