//! Preview ground routes and timed look cues before committing performance keys.
use super::{route, *};
use crate::studio::theme::label;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pick {
    Destination,
    Guide,
}

pub(super) struct Acting {
    actor: u64,
    first: u32,
    base: Vec<Keyframe>,
    model: (usize, Option<[u8; 32]>),
    clip: usize,
    speed: f32,
    target: Option<Point>,
    guides: Vec<Point>,
    points: Vec<Point>,
    arrival: Option<u32>,
    pick: Option<Pick>,
    status: Option<String>,
}

impl Acting {
    fn new(actor: &Item, first: u32) -> Self {
        let clip = actor
            .clips()
            .iter()
            .position(|name| {
                let name = name.to_lowercase();
                ["marche", "walk", "course", "run"]
                    .iter()
                    .any(|needle| name.contains(needle))
            })
            .unwrap_or(0);
        Self {
            actor: actor.id,
            first,
            base: actor.keys.clone(),
            model: actor.key_source(),
            clip,
            speed: 2.2,
            target: None,
            guides: Vec::new(),
            points: Vec::new(),
            arrival: None,
            pick: Some(Pick::Destination),
            status: None,
        }
    }

    fn actor<'a>(&self, cast: &'a Cast) -> R<&'a Item> {
        cast.items
            .iter()
            .find(|actor| {
                actor.id == self.actor
                    && actor.keys == self.base
                    && actor.key_source() == self.model
                    && actor.visible
                    && !actor.locked
                    && actor.link.is_none()
            })
            .ok_or_else(|| {
                "Le jeu ou le modèle de l’acteur a changé. Repars de l’image courante.".into()
            })
    }

    fn proposal(
        &self,
        cast: &Cast,
        floor: &Floor,
        duration: u32,
    ) -> R<(Vec<Point>, Vec<Keyframe>)> {
        let actor = self.actor(cast)?;
        let dest = self.target.ok_or("Choisis un point d’arrivée au sol.")?;
        let source = actor.sample(self.first).pos;
        let points = route::solve(source, dest, &self.guides, |x, z| floor.ground(x, z))?;
        let keys = route::build_keys(actor, self.first, duration, self.clip, self.speed, &points)?;
        Ok((points, keys))
    }

    fn recalculate(&mut self, cast: &Cast, floor: &Floor, duration: u32) {
        self.points.clear();
        self.arrival = None;
        self.status = match self.proposal(cast, floor, duration) {
            Ok((points, keys)) => {
                self.points = points;
                self.arrival = keys.last().map(|k| k.at);
                None
            }
            Err(error) => Some(error),
        };
    }
}

pub(super) fn protected(cut: &crate::stage::story::Cut) -> R<()> {
    if cut
        .shots
        .iter()
        .any(|shot| shot.card.protects_performance() || shot.has_source())
    {
        Err(
            "Ce montage contient une image validée ou un rendu lié. Travaille dans une variante."
                .into(),
        )
    } else {
        Ok(())
    }
}

impl Live {
    pub(in crate::stage) fn picking_route(&self) -> bool {
        self.editor
            .acting
            .as_ref()
            .is_some_and(|route| route.pick.is_some())
    }

    pub(super) fn acting_panel(&mut self, ui: &mut egui::Ui, actor: &Item, t: u32) {
        if !actor.actor() || !actor.visible || actor.locked || actor.link.is_some() {
            return;
        }
        let stage = self.board.mode() == crate::stage::Mode::Stage;
        ui.collapsing(label(ui.ctx(), "Jeu · trajet et regard", "Acting · route and gaze"), |ui| {
            if ui.add_enabled(stage, egui::Button::new(label(ui.ctx(), "Choisir une destination", "Choose a destination"))).clicked() {
                self.board.pause();
                self.editor.place = false;
                self.brush.mode = 0;
                self.solo = false;
                self.eye_subject = None;
                self.editor.acting = Some(Acting::new(actor, t));
            }
            let mut accept = false;
            let mut cancel = false;
            if let Some(draft) = &mut self.editor.acting
                && draft.actor == actor.id
            {
                let clips = actor.clips();
                let mut changed = false;
                let active = clips.get(draft.clip).copied().unwrap_or(clips[0]);
                egui::ComboBox::from_label(label(ui.ctx(), "Clip du trajet", "Route clip"))
                    .selected_text(active).show_ui(ui, |ui| {
                    for (i, clip) in clips.iter().enumerate().skip(1) {
                        changed |= ui.selectable_value(&mut draft.clip, i, *clip).changed();
                    }
                });
                changed |= ui.add(egui::DragValue::new(&mut draft.speed).range(0.5..=4.).speed(0.05).suffix(" blocs/s")).changed();
                if draft.clip == 0 {
                    ui.weak("Choisis un clip de locomotion compatible ou prépare-le dans Blockbench.");
                }
                if draft.target.is_some() {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(label(ui.ctx(), "Déplacer l’arrivée", "Move destination")).clicked() {
                            draft.pick = Some(Pick::Destination);
                        }
                        if ui.add_enabled(draft.guides.len() < 6, egui::Button::new(label(ui.ctx(), "Ajouter un détour", "Add waypoint"))).clicked() {
                            draft.pick = Some(Pick::Guide);
                        }
                        if !draft.guides.is_empty() && ui.button(label(ui.ctx(), "Retirer le dernier détour", "Remove last waypoint")).clicked() {
                            draft.guides.pop();
                            changed = true;
                        }
                    });
                }
                if changed && draft.target.is_some() {
                    draft.recalculate(&self.board.doc.cut.cast, &self.floor, self.board.doc.cut.duration());
                }
                if let Some(arrival) = draft.arrival {
                    ui.label(format!("i{} → i{arrival} · {} segments", draft.first, draft.points.len().saturating_sub(1)));
                }
                if let Some(message) = &draft.status {
                    ui.colored_label(crate::WARN, message);
                }
                accept = ui.add_enabled(draft.arrival.is_some(), egui::Button::new(label(ui.ctx(), "Appliquer le trajet", "Apply route"))).clicked();
                cancel = ui.button(label(ui.ctx(), "Annuler le trajet", "Cancel route")).clicked();
            }
            if accept {
                self.apply_route();
            } else if cancel {
                self.editor.acting = None;
            }
            self.look_panel(ui, actor, t);
        });
    }

    fn apply_route(&mut self) {
        let Some(mut draft) = self.editor.acting.take() else {
            return;
        };
        let duration = self.board.doc.cut.duration();
        let data = protected(&self.board.doc.cut)
            .and_then(|_| draft.proposal(&self.board.doc.cut.cast, &self.floor, duration));
        match data {
            Ok((_, route)) => self.board.edit(false, |cut, _| {
                let id = draft.actor(&cut.cast)?.id;
                let actor = cut
                    .cast
                    .items
                    .iter_mut()
                    .find(|item| item.id == id)
                    .ok_or("Acteur absent.")?;
                if let Some(before) = draft.first.checked_sub(1)
                    && actor.keys.iter().all(|key| key.at != before)
                {
                    actor.insert(actor.sample(before), before);
                }
                for key in route {
                    let at = key.at;
                    actor.insert(key, at);
                }
                Ok(())
            }),
            Err(error) => {
                draft.status = Some(error);
                self.editor.acting = Some(draft);
            }
        }
    }

    pub(super) fn acting_overlay(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
    ) -> bool {
        let Some(draft) = &mut self.editor.acting else {
            return false;
        };
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.editor.acting = None;
            return true;
        }
        let view = self.rig.free;
        let painter = ui.painter_at(rect);
        for pair in draft.points.windows(2) {
            if let (Some(a), Some(b)) = (
                motion::project(view, pair[0], rect),
                motion::project(view, pair[1], rect),
            ) {
                painter.arrow(a, b - a, egui::Stroke::new(2.4, crate::WARN));
            }
        }
        for point in draft.guides.iter().chain(draft.target.iter()) {
            if let Some(p) = motion::project(view, *point, rect) {
                painter.circle_stroke(p, 6., egui::Stroke::new(2., crate::WARN));
            }
        }
        let Some(pick) = draft.pick else { return false };
        painter.text(
            rect.center_top() + egui::vec2(0., 12.),
            egui::Align2::CENTER_TOP,
            match pick {
                Pick::Guide => "Clique un point de détour",
                Pick::Destination => "Clique la destination au sol",
            },
            egui::FontId::proportional(14.),
            crate::WARN,
        );
        let point = response
            .interact_pointer_pos()
            .filter(|p| response.clicked() && rect.contains(*p));
        if let Some(p) = point {
            if let Some(target) = self
                .floor
                .hit(view, (p - rect.center()) * (2. / rect.height()))
            {
                match pick {
                    Pick::Destination => draft.target = Some(target),
                    Pick::Guide => draft.guides.push(target),
                }
                draft.pick = None;
                draft.recalculate(
                    &self.board.doc.cut.cast,
                    &self.floor,
                    self.board.doc.cut.duration(),
                );
            } else {
                draft.status = Some("Vise un point au sol dans le décor chargé.".into());
            }
        }
        true
    }

    fn look_panel(&mut self, ui: &mut egui::Ui, actor: &Item, t: u32) {
        let cast = &self.board.doc.cut.cast;
        self.editor.look_panel.target = self.editor.look_panel.target.filter(|id| {
            cast.items
                .iter()
                .any(|i| i.id == *id && i.id != actor.id && i.visible)
        });
        let settings = &mut self.editor.look_panel;
        let name = settings
            .target
            .and_then(|id| cast.items.iter().find(|i| i.id == id))
            .map_or("Cible", |i| i.name.as_str());
        egui::ComboBox::from_label(label(ui.ctx(), "Regard", "Gaze"))
            .selected_text(name)
            .show_ui(ui, |ui| {
                for target in cast
                    .items
                    .iter()
                    .filter(|i| i.id != actor.id && i.visible && i.link.is_none())
                {
                    ui.selectable_value(&mut settings.target, Some(target.id), &target.name);
                }
            });
        if let Some(id) = settings.target {
            ui.horizontal_wrapped(|ui| {
                ui.label(label(
                    ui.ctx(),
                    "Latence / transition",
                    "Delay / transition",
                ));
                ui.add(
                    egui::DragValue::new(&mut settings.delay)
                        .range(0..=96)
                        .suffix(" i"),
                );
                ui.add(
                    egui::DragValue::new(&mut settings.fade)
                        .range(1..=48)
                        .suffix(" i"),
                );
            });
            ui.add(
                egui::Slider::new(&mut settings.strength, 0.1..=1.).text(label(
                    ui.ctx(),
                    "Intensité",
                    "Strength",
                )),
            );
            ui.checkbox(
                &mut settings.body,
                label(ui.ctx(), "Le corps suit ensuite", "Body follows"),
            );
            if ui
                .button(label(
                    ui.ctx(),
                    "Ajouter la réaction de regard",
                    "Add gaze reaction",
                ))
                .clicked()
            {
                let effect = *settings;
                self.board.pause();
                self.board.edit(false, |cut, _| {
                    protected(cut)?;
                    let end = t.saturating_add(effect.delay).saturating_add(effect.fade);
                    let duration = cut.duration();
                    let target = cut
                        .cast
                        .items
                        .iter()
                        .find(|i| i.id == id)
                        .ok_or("Cible indisponible.")?
                        .tracking_point(end, 0.8);
                    let actor = cut
                        .cast
                        .items
                        .iter_mut()
                        .find(|i| i.id == actor.id)
                        .ok_or("Acteur indisponible.")?;
                    gaze(actor, t, target, duration, effect)
                });
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Look {
    target: Option<u64>,
    delay: u32,
    fade: u32,
    strength: f32,
    body: bool,
}
impl Default for Look {
    fn default() -> Self {
        Self {
            target: None,
            delay: 6,
            fade: 11,
            strength: 1.,
            body: false,
        }
    }
}

fn gaze(actor: &mut Item, t: u32, target: Point, duration: u32, effect: Look) -> R<()> {
    let first = t + effect.delay;
    let end = first + effect.fade;
    let body = end + 19;
    if end >= duration || effect.body && body >= duration || actor.locked || actor.keys.len() > 252
    {
        return Err("La réaction dépasse la séquence ou les limites de clés.".into());
    }
    let base = actor.sample(first);
    let mut look = actor.sample(end);
    let model = actor.rig(look.clip, 0.);
    let bone = model
        .bones
        .iter()
        .position(|b| {
            let name = b.name.to_lowercase();
            name == "tête" || name.ends_with("head")
        })
        .ok_or("Ce modèle n’a pas d’os de tête reconnu. Utilise la pose manuelle.")?;
    let heading = route::heading(look.pos, target);
    let delta =
        ((heading - look.yaw + 180.).rem_euclid(360.) - 180.).clamp(-70., 70.) * effect.strength;
    let mut angle = look.angle(bone);
    angle[1] = pose::bounded_angle(angle[1] + delta);
    look.set_angle(bone, angle);
    let mut turn = effect.body.then(|| actor.sample(body));
    if actor.keys.iter().any(|key| {
        (first < key.at && key.at <= end) || effect.body && (end < key.at && key.at <= body)
    }) {
        return Err("Une clé manuelle existe déjà sur la réaction. Ajuste sa plage.".into());
    }
    actor.insert(base, first);
    actor.insert(look, end);
    if let Some(turn) = &mut turn {
        turn.yaw = route::heading(turn.pos, target);
        actor.insert(turn.clone(), body);
    }
    Ok(())
}

#[cfg(test)]
impl Live {
    pub(in crate::stage) fn seed_test_route(&mut self, destination: Point) -> R<u32> {
        let route = self
            .editor
            .acting
            .as_mut()
            .ok_or("Contrôle de trajet fermé.")?;
        route.target = Some(destination);
        route.pick = None;
        route.recalculate(
            &self.board.doc.cut.cast,
            &self.floor,
            self.board.doc.cut.duration(),
        );
        route.arrival.ok_or_else(|| {
            route
                .status
                .clone()
                .unwrap_or_else(|| "Pas d’arrivée.".into())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reaction_keeps_scene_frames_and_separates_head_and_body() {
        let mut actor = Item::new(1, 0, [0., 0., 0.]);
        let before = actor.clone();
        let effect = Look {
            body: true,
            ..Default::default()
        };
        gaze(&mut actor, 48, [2., 1., -2.], 120, effect).unwrap();
        let times = actor.keys.iter().map(|k| k.at).collect::<Vec<_>>();
        assert_eq!(times, [0, 54, 65, 84]);
        assert_eq!(actor.sample(65).yaw, before.sample(65).yaw);
        assert!(!actor.sample(65).angles.is_empty());
        assert_ne!(actor.sample(84).yaw, before.sample(84).yaw);
        assert!(gaze(&mut actor, 52, [2., 1., -2.], 120, effect).is_err());
    }
}
