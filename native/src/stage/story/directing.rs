//! Propose a frameable subject and an optional reveal cut using saved cameras.
use super::terrain::visibility::Sight;
use super::*;

#[derive(Default)]
pub(super) struct Desk {
    shot: u64,
    actor: Option<u64>,
    text: String,
    reveal: bool,
    at: u32,
    preview: Option<Box<Proposal>>,
    note: String,
    portrait: bool,
}

struct Proposal {
    base: Cut,
    next: Cut,
    frame: u32,
    shots: [usize; 2],
    terrain: Vec<terrain::Change>,
    registry: Vec<Camera>,
}

fn in_frame(view: View, point: [f64; 3], margin: f32) -> bool {
    let rect = Rect::from_center_size(egui::Pos2::ZERO, vec2(view.aspect * 2., 2.));
    motion::project(view, point, rect).is_some_and(|p| rect.shrink(margin).contains(p))
}

fn subject_points(actor: &performance::Item, frame: u32) -> [[f64; 3]; 5] {
    let point = actor.tracking_point(frame, 0.9);
    [
        point,
        [point[0], point[1] + 0.62, point[2]],
        [point[0], point[1] - 0.64, point[2]],
        [point[0] + 0.36, point[1], point[2]],
        [point[0] - 0.36, point[1], point[2]],
    ]
}

#[derive(Clone, Copy)]
struct Brief<'a> {
    shot: u64,
    actor: u64,
    at: u32,
    reveal: bool,
    text: &'a str,
}

fn arrange(
    cut: &Cut,
    cameras: &[Camera],
    brief: Brief<'_>,
    sight: impl Fn(View, [f64; 3]) -> Sight,
) -> R<(Cut, [usize; 2])> {
    let i = cut.shot_index(brief.shot)?;
    let start = cut.start(i);
    let s = &cut.shots[i];
    let end = start + s.frames;
    if !(start..end).contains(&brief.at) || s.frames > 360 || (brief.reveal && brief.at == start) {
        return Err(
            "Choisis un plan de 15 secondes maximum et vise une image dans le plan.".into(),
        );
    }
    let cast_hash: [u8; 32] =
        Sha256::digest(serde_json::to_vec(&cut.cast).map_err(|_| "Distribution invalide.")?).into();
    if s.moving()
        || s.has_source()
        || s.camera.locked
        || s.state(&cast_hash, start) != "Brouillon"
        || cameras.iter().any(|c| c.id == s.camera.id && c.locked)
    {
        return Err("Ce plan possède un cadrage ou une validation à préserver. Prépare une variante depuis un plan brouillon fixe.".into());
    }
    let actor = cut
        .cast
        .items
        .iter()
        .find(|a| a.id == brief.actor && a.actor() && a.visible)
        .ok_or("Choisis un acteur visible.")?;
    let eligible = |c: &&Camera| {
        !c.locked
            && c.view.ortho == s.camera.view.ortho
            && (c.view.aspect - s.camera.view.aspect).abs() < 0.0001
    };
    let onset = if brief.reveal { brief.at } else { start };
    let hidden = |c: &Camera| {
        (start..onset).all(|frame| {
            subject_points(actor, frame)
                .into_iter()
                .all(|p| !in_frame(c.view, p, -0.06) || sight(c.view, p) == Sight::Blocked)
        })
    };
    let tracked = |camera: &Camera| {
        let mut candidate = Shot::new(1, camera.clone());
        candidate.frames = end - onset;
        candidate.tracking = Some(Tracking {
            actor: brief.actor,
            mode: Follow::Aim,
            height: 0.9,
            lead: 0,
        });
        candidate
    };
    let mut ranked = cameras
        .iter()
        .filter(eligible)
        .filter_map(|c| {
            let trial = tracked(c);
            let lens = trial.directed(&cut.cast, onset, 0);
            let points = subject_points(actor, onset);
            if points
                .iter()
                .any(|p| !in_frame(lens, *p, 0.03) || sight(lens, *p) != Sight::Clear)
            {
                return None;
            }
            let dist: f64 = points[0]
                .iter()
                .zip(lens.eye)
                .map(|(a, b)| (a - b).powi(2))
                .sum();
            Some((dist, c, trial))
        })
        .collect::<Vec<_>>();
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)));
    let (_,camera,trial)=ranked.into_iter().find(|(_,_,trial)|{
        (onset..end).all(|frame|{
            let lens=trial.directed(&cut.cast,onset,frame-onset);
            let points=subject_points(actor,frame);
            points.iter().all(|p|in_frame(lens,*p,0.015)) && sight(lens,points[0])==Sight::Clear
        })
    }).ok_or("Aucune caméra compatible ne garde le sujet visible sur cette plage. Vérifie le décor chargé et essaie un cadrage plus large.")?;
    let mut next = cut.clone();
    let right = if brief.reveal {
        let holding=(!s.camera.locked && hidden(&s.camera)).then_some(&s.camera)
            .or_else(||cameras.iter().filter(eligible).find(|c|hidden(c)))
            .ok_or("La révélation ne peut pas être tenue avec ces caméras. Garde le sujet hors cadre avant la coupe.")?;
        next.split_shot(brief.shot, brief.at)?;
        next.shots[i].camera = holding.clone();
        i + 1
    } else {
        i
    };
    next.shots[right].camera = camera.clone();
    next.shots[right].tracking = trial.tracking;
    next.shots[right].card.intent = brief.text.trim().to_owned();
    next.shots[right].occlusion = None;
    next.validate()?;
    Ok((next, [i, right]))
}

impl Live {
    pub(super) fn directing_panel(&mut self, ui: &mut Ui, i: usize) -> bool {
        let cut = &self.board.doc.cut;
        let s = &cut.shots[i];
        let start = cut.start(i);
        let id = s.id;
        let desk = &mut self.board.directing;
        if desk.shot != id && desk.preview.is_none() {
            *desk = Desk {
                shot: id,
                actor: self.editor.selected,
                at: self.board.doc.pos.head,
                text: s.card.intent.clone(),
                portrait: s.camera.view.aspect < 1.,
                ..Default::default()
            };
        }
        let mut action = None;
        let mut applied = false;
        ui.collapsing("Réalisation", |ui| {
            if desk.preview.is_some() && ui.button("Écarter la proposition").clicked() {
                desk.preview = None;
            }
            if desk.preview.is_none() {
                ui.add(
                    egui::TextEdit::multiline(&mut desk.text)
                        .desired_rows(2)
                        .char_limit(240)
                        .hint_text("Intention du plan"),
                );
                egui::ComboBox::from_id_salt("director-actor")
                    .selected_text(
                        cut.cast
                            .items
                            .iter()
                            .find(|a| Some(a.id) == desk.actor)
                            .map_or("Choisir le sujet", |a| &a.name),
                    )
                    .show_ui(ui, |ui| {
                        for a in cut.cast.items.iter().filter(|a| a.actor() && a.visible) {
                            ui.selectable_value(&mut desk.actor, Some(a.id), &a.name);
                        }
                    });
                ui.checkbox(&mut desk.reveal, "Révéler le sujet à la coupe");
                if desk.reveal {
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut desk.at)
                                .range(start + 1..=(start + s.frames - 1).max(start + 1))
                                .prefix("Image "),
                        );
                        if ui.small_button("Prendre la tête de lecture").clicked() {
                            desk.at = self.board.doc.pos.head;
                        }
                    });
                } else {
                    desk.at = self.board.doc.pos.head;
                }
                if ui
                    .add_enabled(
                        desk.actor.is_some()
                            && self.board.playing.is_none()
                            && !self.brush.busy()
                            && !self.brush.compare,
                        Button::new("Proposer un cadrage"),
                    )
                    .clicked()
                {
                    let brief = Brief {
                        shot: id,
                        actor: desk.actor.unwrap(),
                        at: desk.at,
                        reveal: desk.reveal,
                        text: &desk.text,
                    };
                    let changes = cut.cast.patch(Some(id));
                    if changes.as_ref() != self.brush.applied || self.missing != 0 {
                        desk.note =
                            "Recharge le décor de ce plan avant de proposer un cadrage.".into();
                    } else {
                        match arrange(cut, &self.rig.cameras, brief, |v, p| {
                            self.brush.source.line_of_sight(v, p, &changes)
                        }) {
                            Ok((next, shots)) => {
                                desk.preview = Some(Box::new(Proposal {
                                    base: cut.clone(),
                                    next,
                                    frame: desk.at,
                                    shots,
                                    terrain: changes.to_vec(),
                                    registry: self.rig.cameras.clone(),
                                }));
                                desk.note.clear();
                            }
                            Err(e) => desk.note = e,
                        }
                    }
                }
            }
            if let Some(preview) = &desk.preview {
                let [left, right] = preview.shots;
                let at = preview.frame;
                let indices = if right != left {
                    [(left, at - 1), (right, at)]
                } else {
                    [(left, at), (right, at)]
                };
                if right != left {
                    ui.label(format!("Révélation proposée · image {at}"));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut desk.portrait, false, "Paysage");
                    ui.selectable_value(&mut desk.portrait, true, "Portrait");
                });
                let aspect = if desk.portrait { 9. / 16. } else { 16. / 9. };
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - 8.) * 0.5;
                    for (n, (index, frame)) in indices.into_iter().enumerate() {
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(width, width * 0.8), egui::Sense::hover());
                        let camera_cut = if left == right && n == 0 {
                            &preview.base
                        } else {
                            &preview.next
                        };
                        let mut view = camera_cut.shot_view(index, frame - camera_cut.start(index));
                        view.aspect = aspect;
                        preview
                            .next
                            .cast
                            .draw(&mut self.scene, self.floor.origin, frame);
                        self.scene.still(
                            ui,
                            motion::fit(rect, view.aspect),
                            view,
                            &self.project.root,
                        );
                    }
                });
                ui.weak("Comparaison de cadrage · le format enregistré du plan reste actif.");
                let current = self.board.doc.cut == preview.base
                    && self.rig.cameras == preview.registry
                    && self.board.playing.is_none()
                    && self.brush.applied == preview.terrain
                    && !self.brush.busy()
                    && !self.brush.compare;
                if !current {
                    ui.colored_label(
                        WARN,
                        "La scène ou ses caméras ont changé. Relance la proposition.",
                    );
                }
                if ui
                    .add_enabled(current, Button::new("Appliquer au brouillon"))
                    .clicked()
                {
                    action = Some((preview.next.clone(), at));
                }
            }
            if !desk.note.is_empty() {
                ui.colored_label(WARN, &desk.note);
            }
        });
        if let Some((next, frame)) = action {
            self.board.edit(false, |cut, pos| {
                *cut = next;
                pos.head = frame;
                Ok(())
            });
            self.board.directing.preview = None;
            applied = true;
        }
        applied
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn held_reveal_preserves_locked_contact_and_performance() {
        let mut cut = Cut {
            cast: performance::tests::valley(),
            ..Default::default()
        };
        let [x, y, z] = cut.cast.items[0].keys[0].pos;
        let view = View {
            eye: [x, y + 1., z - 6.],
            yaw: 0.,
            pitch: 0.,
            ..View::default()
        };
        let front = Camera {
            id: 1,
            revision: 1,
            locked: false,
            view,
            name: "Sujet".into(),
        };
        let away = Camera {
            id: 2,
            revision: 1,
            locked: false,
            view: View { yaw: 180., ..view },
            name: "Attente".into(),
        };
        cut.push(away.clone());
        cut.shots[0].cues.push(Cue {
            track: 1,
            label: "Pied".into(),
            file: String::new(),
            at: 36,
            locked: true,
        });
        let brief = Brief {
            shot: 1,
            actor: 1,
            at: 36,
            reveal: true,
            text: "Tourner pour révéler Maëlle",
        };
        let (next, [a, b]) = arrange(&cut, &[front.clone(), away.clone()], brief, |_, _| {
            Sight::Clear
        })
        .unwrap();
        assert_eq!((a, b), (0, 1));
        assert_eq!(next.start(b), 36);
        assert_eq!(next.shots[1].cues[0].at, 36);
        assert_eq!(next.shots[1].card.intent, brief.text);
        assert_eq!(next.shots[0].camera, away);
        assert_eq!(next.shots[1].camera, front);
        assert_eq!(next.total(), cut.total());
        assert_eq!(next.cast, cut.cast);
        assert!(
            arrange(&cut, &[front.clone(), away.clone()], brief, |_, _| {
                Sight::Unknown
            })
            .is_err()
        );
        cut.shots[0].camera.locked = true;
        assert!(arrange(&cut, &[front, away], brief, |_, _| Sight::Clear).is_err());
    }
}
