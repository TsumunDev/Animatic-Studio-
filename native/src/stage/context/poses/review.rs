use super::*;
use inbox::{directory, load};

#[derive(Default)]
pub(in crate::stage::context) struct Review {
    preview: bool,
    offers: Vec<Offer>,
    index: usize,
    error: Option<String>,
}

impl Review {
    pub(in crate::stage::context) fn poll(&mut self, p: &Project) {
        match directory(p).and_then(|root| load(&root)) {
            Ok(items) => {
                self.index = self.index.min(items.len().saturating_sub(1));
                self.offers = items;
            }
            Err(error) if !self.offers.is_empty() => {
                self.offers.clear();
                self.error = Some(error);
            }
            Err(_) => {}
        }
    }
}

impl Live {
    pub(super) fn pose_ready(&self) -> bool {
        self.board.mode() == Mode::Stage
            && !self.board.pending
            && self.board.playing.is_none()
            && !self.gizmo_active()
    }

    fn pose_current(&self, offer: &Offer) -> bool {
        let r = &offer.request;
        let d = &self.board.doc;
        self.pose_ready()
            && self.stream.as_ref().is_some_and(|s| {
                s.session == r.session
                    && s.share
                        .as_ref()
                        .is_some_and(|share| share.id() == r.share_id)
            })
            && d.scope == r.scope
            && d.revision == r.cut_revision
            && d.pos.head == r.head
            && self.editor.selected == Some(r.actor_id)
            && d.cut.cast.items.iter().any(|item| {
                item.id == r.actor_id && item.actor() && {
                    let current = item.context(r.head);
                    current.visible
                        && !current.locked
                        && current.parent.is_none()
                        && offer.before.same(Pose::from_subject(&current))
                        && r.articulation.as_ref().is_none_or(|edit| {
                            joints::Rig::from_item(item, r.head)
                                .and_then(|rig| rig.changes(edit).ok())
                                .is_some_and(|changes| changes == offer.joint_changes)
                        })
                }
            })
    }

    fn resolve_pose(&mut self, offer: &Offer, accept: bool) -> R<()> {
        let root = directory(&self.project)?;
        update::<Offer>(&root, |offers| {
            let index = offers
                .iter()
                .position(|o| o == offer)
                .ok_or("Proposition expirée.")?;
            if accept {
                let r = &offer.request;
                let (status, live) = windows(
                    &root,
                    &self.project.binding.world_id,
                    offer.project.as_deref(),
                );
                if !gateway::owns_share(&root, &r.session, r.share_id, offer.project.as_deref())
                    || live["scene"]["actor_details"]["share_id"] != r.share_id
                    || !self.pose_current(offer)
                    || identity::load(&self.project.root)? != offer.project
                    || status != "live"
                    || live["session"] != r.session
                {
                    return Err("Contexte modifié ou plusieurs fenêtres ouvertes.".into());
                }
                self.board.edit_saved(&self.project, |cut, _| {
                    let item = cut
                        .cast
                        .items
                        .iter_mut()
                        .find(|i| i.id == r.actor_id)
                        .ok_or("Acteur absent.")?;
                    if let Some(edit) = &r.articulation {
                        item.set_articulated_pose_at(
                            r.head,
                            r.pose.map(|pose| (pose.position, pose.yaw)),
                            &edit.rotations,
                        )
                    } else {
                        let pose = r.pose.ok_or("Pose absente.")?;
                        item.set_root_pose_at(r.head, pose.position, pose.yaw)
                    }
                })?;
            }
            offers.remove(index);
            Ok(())
        })
    }

    pub(in crate::stage) fn pose_preview(&self) -> Option<performance::RootPreview<'_>> {
        let review = &self.review.pose;
        if !review.preview || self.focus {
            return None;
        }
        let offer = review.offers.get(review.index)?;
        let r = &offer.request;
        let pose = offer.after();
        self.pose_current(offer)
            .then_some(performance::RootPreview {
                id: r.actor_id,
                pos: pose.position,
                yaw: pose.yaw,
                scale: None,
                rotations: r.articulation.as_ref().map_or(&[], |edit| &edit.rotations),
            })
    }

    pub(in crate::stage::context) fn pose_review_bar(&mut self, ui: &mut egui::Ui) {
        self.review.pose.preview = false;
        let review = &self.review.pose;
        if review.offers.is_empty() && review.error.is_none() {
            return;
        }
        egui::Panel::top("shared-pose-offers").show(ui, |ui| {
            let review = &mut self.review.pose;
            if let Some(error) = review.error.clone() {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(crate::WARN, error);
                    if ui.small_button("Fermer").clicked() {
                        review.error = None;
                    }
                });
            }
            let Some(offer) = review.offers.get(review.index).cloned() else {
                return;
            };
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!(
                    "Pose Codex · {}/{} · {} · image {}",
                    review.index + 1,
                    review.offers.len(),
                    offer.actor_name,
                    offer.request.head
                ));
                if review.offers.len() > 1 && ui.small_button("Suivante").clicked() {
                    review.index = (review.index + 1) % review.offers.len();
                }
            });
            if let Some(pose) = offer.request.pose {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Avant · {}", offer.before.label()));
                    ui.label(format!("Après · {}", pose.label()));
                });
            }
            if !offer.joint_changes.is_empty() {
                ui.weak("Os · corrections locales X Y Z (°) · avant → après");
                egui::ScrollArea::vertical().max_height(90.).show(ui, |ui| {
                    for joint in &offer.joint_changes {
                        let [x, y, z] = joint.before;
                        let [a, b, c] = joint.after;
                        ui.label(format!(
                            "{} · {x:.1}  {y:.1}  {z:.1} → {a:.1}  {b:.1}  {c:.1}",
                            joint.name
                        ));
                    }
                });
            }
            let current = self.pose_current(&offer);
            ui.horizontal_wrapped(|ui| {
                let key = if offer.key_span.at_cursor {
                    "Clé remplacée"
                } else {
                    "Clé ajoutée"
                };
                ui.weak(format!(
                    "{key} · {} accessoire(s) lié(s)",
                    offer.attached_items.len()
                ));
                if !current {
                    ui.colored_label(crate::WARN, "Contexte modifié · comparaison seule");
                }
                let compare = ui.add_enabled(current, egui::Button::new("Survoler pour comparer"));
                self.review.pose.preview = compare.hovered() && current;
                let accept = ui
                    .add_enabled(current, egui::Button::new("Appliquer la pose"))
                    .on_hover_text("Ctrl+Z pour annuler dans le montage.")
                    .clicked();
                if ui.button("Refuser").clicked() || accept {
                    self.review.pose.error = self.resolve_pose(&offer, accept).err();
                    self.review.pose.poll(&self.project);
                }
            });
        });
    }
}
