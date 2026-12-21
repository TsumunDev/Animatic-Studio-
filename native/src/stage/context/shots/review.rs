use super::*;
use egui::{Button, Ui};
use story::{Cut, ShotEdit};

mod local;
struct Comparison {
    offer: Option<Offer>,
    index: usize,
    revision: u64,
    rig_revision: u64,
    edit: ShotEdit,
    after: Cut,
    frame: u32,
}

#[derive(Default)]
pub(in crate::stage::context) struct Review {
    pub(super) groups: super::group_review::Desk,
    offers: Vec<Offer>,
    index: usize,
    error: Option<String>,
    comparison: Option<Comparison>,
}

impl Review {
    pub(in crate::stage::context) fn poll(&mut self, p: &Project) {
        self.groups.poll(p);
        match directory(p).and_then(|root| load(&root)) {
            Ok(items) => {
                self.offers = items;
                self.index = self.index.min(self.offers.len().saturating_sub(1));
            }
            Err(error) => {
                if !self.offers.is_empty() {
                    self.error = Some(error);
                }
                self.offers.clear();
            }
        }
    }
}

impl Live {
    pub(in crate::stage) fn shot_compare_open(&self) -> bool {
        self.review.shots.comparison.is_some() || self.review.shots.groups.open()
    }

    fn shares_offer(&self, offer: &Offer) -> bool {
        self.stream.as_ref().is_some_and(|s| {
            s.share
                .as_ref()
                .is_some_and(|share| offer.same_share(&s.session, share.id()))
        })
    }

    fn shot_current(&self, offer: &Offer) -> bool {
        let r = &offer.request;
        let doc = &self.board.doc;
        self.shares_offer(offer)
            && self.can_compare()
            && doc.scope == r.scope
            && doc.revision == r.cut_revision
            && self.rig.revision() == r.rig_revision
            && self.review.shots.offers.contains(offer)
    }

    pub(super) fn can_compare(&self) -> bool {
        self.board.mode() == Mode::Stage
            && !self.board.pending
            && self.board.playing.is_none()
            && !self.dirty()
            && !self.gizmo_active()
            && self.review.preview.is_none()
            && self.pose_preview().is_none()
            && !self.board.shot_dialog_open()
            && self.situation.is_none()
            && self.transfer.is_none()
            && !self.brush.busy()
            && !self.brush.compare
    }

    fn compare_shot(&self, offer: Offer) -> R<Comparison> {
        if !self.shot_current(&offer) {
            return Err(ERROR.into());
        }
        let r = &offer.request;
        let d = &offer.delta;
        if describe(r, &reports::intervals(self), &self.rig.cameras)? != *d {
            return Err(ERROR.into());
        }
        let edit = ShotEdit {
            shot_id: r.shot_id,
            tracking: r.tracking,
            movement: r.resolve_motion(&self.rig.cameras, d.after(r)? - d.first)?,
            roll: r.roll.unwrap_or(0),
            camera: r
                .camera_id
                .and_then(|id| self.rig.cameras.iter().find(|c| c.id == id).cloned()),
        };
        let after = self.board.preview_shot_edit(&self.rig, &edit)?;
        let frame = if r.camera_id.is_some() || r.tracking.is_some() {
            self.board
                .doc
                .pos
                .head
                .clamp(d.first, d.cut.min(d.after(r)?) - 1)
        } else {
            d.cut.min(d.after(r)?)
        };
        let (index, _) = self.board.doc.cut.locate(d.first).ok_or(ERROR)?;
        Ok(Comparison {
            offer: Some(offer),
            index,
            revision: self.board.doc.revision,
            rig_revision: self.rig.revision(),
            edit,
            after,
            frame,
        })
    }

    fn resolve_shot(&mut self, offer: &Offer, approval: Option<&Comparison>) -> R<()> {
        let root = directory(&self.project)?;
        let r = &offer.request;
        update::<Offer>(&root, |offers| {
            let index = offers
                .iter()
                .position(|o| o == offer)
                .ok_or("Proposition expirée.")?;
            if !self.shares_offer(offer) {
                return Err(ERROR.into());
            }
            if let Some(review) = approval {
                let project = identity::load(&self.project.root)?;
                if review.offer.as_ref() != Some(offer)
                    || project != offer.project
                    || !self.shot_current(offer)
                    || !gateway::owns_share(&root, &r.session, r.share_id, project.as_deref())
                {
                    return Err(ERROR.into());
                }
                let (status, live) =
                    windows(&root, &self.project.binding.world_id, project.as_deref());
                if status != "live" || prepare(&live, r.share_id, project, r.clone())? != *offer {
                    return Err(ERROR.into());
                }
                self.board.apply_shot_edit(
                    &self.project,
                    &self.rig,
                    &review.edit,
                    &review.after,
                )?;
            }
            offers.remove(index);
            Ok(())
        })
    }

    fn decide_shot(&mut self, offer: &Offer, approval: Option<&Comparison>) {
        let result = self.resolve_shot(offer, approval);
        self.review.shots.error = result.err();
        self.review.shots.poll(&self.project);
    }

    pub(in crate::stage::context) fn shot_review_bar(&mut self, ui: &mut Ui) {
        self.group_review_bar(ui);
        let review = &self.review.shots;
        let offer = review
            .offers
            .get(review.index)
            .filter(|o| self.shares_offer(o))
            .cloned();
        if self.shot_compare_open() || (offer.is_none() && review.error.is_none()) {
            return;
        }
        egui::Panel::top("shot-offers").show(ui, |ui| {
            if let Some(error) = self.review.shots.error.clone() {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(crate::WARN, error);
                    if ui.small_button("Fermer").clicked() {
                        self.review.shots.error = None;
                    }
                });
            }
            let Some(o) = offer else {
                return;
            };
            ui.horizontal_wrapped(|ui| {
                let review = &self.review.shots;
                let count = review.offers.len();
                ui.strong(format!("Plan Codex · {}/{}", review.index + 1, count));
                ui.label(summary(&o));
                if let Some(c) = self
                    .board
                    .doc
                    .cut
                    .shots
                    .iter()
                    .find(|s| s.id == o.request.shot_id)
                    .and_then(|s| s.composition)
                {
                    if let Some(id) = c.second {
                        ui.weak(format!("Duo · ACT {id:02} et composition conservés"));
                    } else {
                        ui.weak("Composition conservée");
                    }
                }
                if count > 1 && ui.small_button("Autre proposition").clicked() {
                    self.review.shots.index = (self.review.shots.index + 1) % count;
                    return;
                }
                let current = self.shot_current(&o);
                if !current {
                    ui.colored_label(
                        crate::WARN,
                        if self.board.doc.revision != o.request.cut_revision
                            || self.rig.revision() != o.request.rig_revision
                        {
                            "Révision dépassée"
                        } else {
                            "Mets en pause et termine les modifications."
                        },
                    );
                }
                if ui
                    .add_enabled(current, Button::new("Comparer le plan"))
                    .clicked()
                {
                    match self.compare_shot(o.clone()) {
                        Ok(comparison) => self.review.shots.comparison = Some(comparison),
                        Err(error) => self.review.shots.error = Some(error),
                    }
                }
                if ui.button("Refuser le plan").clicked() {
                    self.decide_shot(&o, None);
                }
            });
        });
    }

    pub(in crate::stage) fn shot_compare_dialog(&mut self, ctx: &egui::Context) {
        if self.review.shots.groups.open() {
            self.group_dialog(ctx);
            return;
        }
        let Some(mut review) = self.review.shots.comparison.take() else {
            return;
        };
        let current = self.can_compare()
            && self.board.doc.revision == review.revision
            && self.rig.revision() == review.rig_revision
            && self
                .board
                .doc
                .cut
                .shots
                .get(review.index)
                .is_some_and(|s| s.id == review.edit.shot_id)
            && review.offer.as_ref().is_none_or(|o| self.shot_current(o));
        let mut accept = false;
        let mut reject = false;
        let mut back = false;
        let dialog=egui::Modal::new(egui::Id::unique("shot-comparison")).show(ctx,|ui|{
            let screen=ctx.content_rect().size();
            ui.set_width((screen.x-62.).clamp(210.,1060.));
            ui.heading(review.offer.as_ref().map(summary).unwrap_or_else(||format!("Essai local · P{:02}",review.edit.shot_id)));
            if !current{
                ui.colored_label(crate::WARN,"Le contexte a changé. Ferme la comparaison et demande une nouvelle proposition.");
                back=ui.button("Fermer").clicked();
                return;
            }
            let i=review.index;
            if review.offer.is_none(){self.local_controls(ui,&mut review);}
            let before=&self.board.doc.cut;
            let after=&review.after;
            let first=before.start(i);
            let cut=before.start(i+1);
            let next=after.start(i+1);
            let end=before.start(i+2);
            let old=&before.shots[i];
            let change=&after.shots[i];
            ui.horizontal_wrapped(|ui|{
                ui.strong(&old.action);
                ui.label(format!("{} → {} images",old.frames,change.frames));
                if let Some(right)=before.shots.get(i+1) && cut!=next{
                    ui.label(format!("P{:02} · {} → {} images",right.id,end-cut,end-next));
                }
                ui.weak(format!("Durée totale conservée · {}",story::tc(before.total())));
            });
            if let Some(t)=after.shots[i].tracking && let Some(a)=after.cast.items.iter().find(|a|a.id==t.actor) {
                match t.mode {
                    story::Follow::Aim => {ui.label(format!("Viser {} · hauteur {:.2} · avance {} i",a.name,t.height,t.lead));}
                    story::Follow::Travel => {ui.label(format!("Accompagner {} depuis le début du plan",a.name));}
                }
            }
            if let Some(m)=&review.edit.movement{
                ui.horizontal_wrapped(|ui|{
                    ui.strong(if old.end.is_some(){"Remplace la trajectoire"}else{"Nouvelle trajectoire"});
                    ui.label(m.curve.label());
                    if !m.via.is_empty() && ui.small_button("Étape suivante").clicked(){
                        let key=m.via.iter().find(|k|first+k.at>review.frame).unwrap_or(&m.via[0]);
                        review.frame=first+key.at;
                    }
                    if ui.small_button("Fin du mouvement").clicked(){review.frame=next-1;}
                });
            }
            let delta=cues(before,after,i);
            if delta>0{ui.colored_label(crate::WARN,format!("{delta} son(s) se déplacent avec leur plan."));}
            if old.has_source() || (cut!=next && before.shots.get(i+1).is_some_and(|s|s.has_source())){
                ui.weak("Simulation du plateau 3D · rendus externes non affichés.");
            }
            let last=if cut==next {cut}else{end};
            review.frame=review.frame.clamp(first,last-1);

            ui.horizontal_wrapped(|ui|{
                if ui.small_button("Début du plan").clicked(){review.frame=first;}
                if cut!=next {
                    if ui.small_button("Ancienne coupe").clicked(){review.frame=cut;}
                    if ui.small_button("Nouvelle coupe").clicked(){review.frame=next;}
                }
                if ui.small_button("−1 i").clicked(){review.frame=review.frame.saturating_sub(1).max(first);}
                if ui.small_button("+1 i").clicked(){review.frame=(review.frame+1).min(last-1);}
                ui.monospace(story::tc(review.frame));
            });
            ui.spacing_mut().slider_width=(ui.available_width()-85.).max(80.);
            ui.add(egui::Slider::new(&mut review.frame,first..=last-1).suffix(" i"));
            let height=(screen.y-365.).clamp(64.,342.);
            let scene=&mut self.scene;
            before.cast.draw(scene,self.floor.origin,review.frame);
            ui.columns(2,|cols|{
                for (idx,(cut,title)) in [(before,"Actuel"),(after,"Proposition")].into_iter().enumerate(){
                    let col=&mut cols[idx];
                    if let Some((at,local))=cut.locate(review.frame){
                        let shot=&cut.shots[at];
                        let view=cut.shot_view(at,local);
                        col.label(format!("{title} · P{:02} · CAM {:02}",shot.id,shot.camera.id));
                        let (rect,_)=col.allocate_exact_size(egui::vec2(col.available_width(),height),egui::Sense::hover());
                        col.painter().rect_filled(rect,0.,egui::Color32::BLACK);
                        scene.paint(col,motion::fit(rect,view.aspect),view,idx+2);
                    }
                }
            });
            self.stage_frame();
            ui.horizontal_wrapped(|ui|{
                accept=ui.add_enabled((review.edit.camera.is_some() || review.edit.tracking.is_some() || review.edit.roll!=0) && (review.offer.is_some() || self.review.shots.error.is_none()),Button::new("Appliquer au plan")).on_hover_text("Un seul Ctrl+Z pour annuler.").clicked();
                if review.offer.is_some() {
                    back=ui.button("Retour aux propositions").clicked();
                    reject=ui.button("Refuser le plan").clicked();
                } else {
                    back=ui.button("Abandonner l’essai").clicked();
                }
            });
        });
        if accept && current {
            if let Some(offer) = &review.offer {
                self.decide_shot(offer, Some(&review));
            } else if let Err(e) =
                self.board
                    .apply_shot_edit(&self.project, &self.rig, &review.edit, &review.after)
            {
                self.board.error(e);
            }
        } else if reject && let Some(offer) = &review.offer {
            self.decide_shot(offer, None);
        } else if !back && !dialog.should_close() {
            self.review.shots.comparison = Some(review);
        }
    }
}

fn summary(o: &Offer) -> String {
    let r = &o.request;
    let mut label = format!("P{:02}", r.shot_id);
    if let Some(id) = r.camera_id {
        label.push_str(&format!(" · CAM {:02} → {id:02}", o.delta.original_camera));
    }
    if let Some(t) = r.tracking {
        let mode = if t.mode == story::Follow::Aim {
            "Viser"
        } else {
            "Accompagner"
        };
        label.push_str(&format!(" · {mode} ACT {:02}", t.actor));
    }
    if let Some(m) = &r.motion {
        label.push_str(&format!(
            " → CAM {:02} · {} étape(s)",
            m.end_camera_id,
            m.keys.len()
        ));
    }
    if let Some(n) = r.roll {
        label.push_str(&format!(" · coupe {n:+} i"));
    }
    label
}

fn cues(before: &Cut, after: &Cut, i: usize) -> usize {
    let mut moved = 0;
    for index in i..=(i + 1).min(before.shots.len() - 1) {
        let (a, b) = (before.start(index), after.start(index));
        moved += before.shots[index]
            .cues
            .iter()
            .filter(|cue| cue.absolute(a) != cue.absolute(b))
            .count();
    }
    moved
}
