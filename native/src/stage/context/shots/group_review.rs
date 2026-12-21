//! Synchronized, private playback for one group. No changes to the main transport.
use super::groups::Group;
use super::*;
use egui::{Button, Ui};
use story::{Cut, ShotEdit};

const LABELS: [&str; 4] = ["Original", "A", "B", "C"];

#[derive(Default)]
pub(super) struct Desk {
    offers: Vec<Group>,
    index: usize,
    trial: Option<Trial>,
    error: Option<String>,
    receipts: Vec<Group>,
}
struct Candidate {
    edits: Vec<ShotEdit>,
    cut: Cut,
}
struct Trial {
    group: Group,
    options: Vec<Candidate>,
    selected: usize,
    first: u32,
    last: u32,
    frame: u32,
    play: story::Audition,
    error: Option<String>,
}
impl Desk {
    pub fn open(&self) -> bool {
        self.trial.is_some()
    }
    pub fn poll(&mut self, project: &Project) {
        match directory(project).and_then(|root| load::<Group>(&root)) {
            Ok(offers) => {
                let project = identity::load(&project.root).ok().flatten();
                self.receipts = offers
                    .iter()
                    .rev()
                    .filter(|g| {
                        g.project == project
                            && g.batch.scene_draft.is_some()
                            && g.decision.is_some_and(|d| d > 0)
                    })
                    .cloned()
                    .collect();
                self.offers = offers
                    .into_iter()
                    .filter(|o| o.decision.is_none())
                    .collect();
                self.index = self.index.min(self.offers.len().saturating_sub(1));
            }
            Err(error) => {
                if !self.offers.is_empty() {
                    self.error = Some(error);
                }
                self.offers.clear();
                self.receipts.clear();
            }
        }
    }
}

impl Live {
    fn group_shared(&self, g: &Group) -> bool {
        self.stream.as_ref().is_some_and(|s| {
            s.share
                .as_ref()
                .is_some_and(|share| g.same_share(&s.session, share.id()))
        })
    }
    fn group_current(&self, g: &Group) -> bool {
        self.group_shared(g)
            && self.can_compare()
            && self.review.shots.groups.offers.contains(g)
            && self.board.doc.scope == g.batch.scope
            && self.board.doc.revision == g.batch.cut_revision
            && self.rig.revision() == g.batch.rig_revision
    }
    fn audition_group(&self, group: Group) -> R<Trial> {
        if !self.group_current(&group) {
            return Err(ERROR.into());
        }
        let b = &group.batch;
        let rows = reports::intervals(self);
        let mut options = vec![];
        for a in &b.alternatives {
            let edits = b.edits(a, &rows, &self.rig.cameras)?;
            let cut = self.board.preview_camera_group(&self.rig, &edits)?;
            options.push(Candidate { edits, cut });
        }
        let changes = &b.alternatives[0].shots;
        let i = rows
            .iter()
            .position(|row| row.id == changes[0].shot_id)
            .ok_or(ERROR)?;
        let first = rows[i].start;
        let last = rows[i + changes.len() - 1].end_exclusive - 1;
        let frame = b.line.unwrap_or(self.board.doc.pos.head.clamp(first, last));
        Ok(Trial {
            group,
            options,
            selected: 0,
            first,
            last,
            frame,
            play: Default::default(),
            error: None,
        })
    }
    fn resolve_group(&mut self, g: &Group, approval: Option<&Trial>) -> R<()> {
        let root = directory(&self.project)?;
        update::<Group>(&root, |offers| {
            let record = offers.iter_mut().find(|o| *o == g).ok_or(ERROR)?;
            let b = &g.batch;
            if !self.group_shared(g)
                || !gateway::owns_share(&root, &b.session, b.share_id, g.project.as_deref())
            {
                return Err(ERROR.into());
            }
            if let Some(trial) = approval {
                if &trial.group != g
                    || !self.group_current(g)
                    || trial.error.is_some()
                    || b.scene_draft
                        .as_ref()
                        .is_some_and(|draft| !draft.unresolved.is_empty())
                    || identity::load(&self.project.root)? != g.project
                {
                    return Err(ERROR.into());
                }
                let (status, live) =
                    windows(&root, &self.project.binding.world_id, g.project.as_deref());
                if status != "live" {
                    return Err(ERROR.into());
                }
                g.check(&live)?;
                let candidate = &trial.options[trial.selected];
                self.board.apply_camera_group(
                    &self.project,
                    &self.rig,
                    &candidate.edits,
                    &candidate.cut,
                )?;
                record.decision = Some(1 + trial.selected as u8);
            } else {
                record.decision = Some(0);
            }
            Ok(())
        })
    }
    fn decide_group(&mut self, g: &Group, approval: Option<&Trial>) {
        let result = self.resolve_group(g, approval);
        self.review.shots.groups.error = result.err();
        self.review.shots.groups.poll(&self.project);
    }
    pub(super) fn group_review_bar(&mut self, ui: &mut Ui) {
        if self.shot_compare_open() {
            return;
        }
        let desk = &self.review.shots.groups;
        let offer = desk
            .offers
            .get(desk.index)
            .filter(|g| self.group_shared(g))
            .cloned();
        let receipt = desk
            .receipts
            .iter()
            .find(|g| g.batch.scope == self.board.doc.scope)
            .cloned();
        if offer.is_none() && desk.error.is_none() && receipt.is_none() {
            return;
        }
        egui::Panel::top("shot-group-review").show(ui, |ui| {
            if let Some(error) = self.review.shots.groups.error.clone() {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(crate::WARN, error);
                    if ui.small_button("Fermer").clicked() {
                        self.review.shots.groups.error = None;
                    }
                });
            }
            let Some(g) = offer else {
                if let Some(record) = receipt
                    && let Some(draft) = record.batch.scene_draft
                {
                    ui.collapsing("Dernière décision Codex", |ui| {
                        ui.label(draft.title);
                        ui.weak(format!(
                            "Révision de départ r{} · choix {}",
                            record.batch.cut_revision,
                            record.decision.unwrap_or_default()
                        ));
                    });
                }
                return;
            };
            ui.horizontal_wrapped(|ui| {
                if let Some(draft) = &g.batch.scene_draft {
                    ui.strong(format!("Codex · {}", draft.title));
                    ui.weak(format!(
                        "Scène · {} plan(s) · r{}",
                        g.batch.alternatives[0].shots.len(),
                        g.batch.cut_revision
                    ));
                    if !draft.unresolved.is_empty() {
                        ui.colored_label(crate::WARN, "Ressources à compléter");
                    }
                } else {
                    ui.strong(format!(
                        "Codex · {} variante(s) · {} plan(s)",
                        g.batch.alternatives.len(),
                        g.batch.alternatives[0].shots.len()
                    ));
                }
                let desk = &mut self.review.shots.groups;
                if desk.offers.len() > 1 && ui.small_button("Groupe suivant").clicked() {
                    desk.index = (desk.index + 1) % desk.offers.len();
                    return;
                }
                let ready = self.group_current(&g);
                if !ready {
                    ui.colored_label(
                        crate::WARN,
                        if self.board.doc.revision != g.batch.cut_revision
                            || self.rig.revision() != g.batch.rig_revision
                        {
                            "Groupe périmé"
                        } else {
                            "Mets en pause et termine les modifications."
                        },
                    );
                }
                if ui
                    .add_enabled(ready, Button::new("Comparer les variantes"))
                    .clicked()
                {
                    match self.audition_group(g.clone()) {
                        Ok(trial) => self.review.shots.groups.trial = Some(trial),
                        Err(error) => self.review.shots.groups.error = Some(error),
                    }
                }
                if ui.button("Refuser le groupe").clicked() {
                    self.decide_group(&g, None);
                }
            });
        });
    }

    pub(super) fn group_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut t) = self.review.shots.groups.trial.take() else {
            return;
        };
        let current = self.group_current(&t.group);
        let (mut apply, mut reject, mut close) = (false, false, false);
        let modal=egui::Modal::new(egui::Id::unique("shot-group-comparison")).show(ctx,|ui|{
            let screen=ctx.content_rect().size();
            ui.set_width((screen.x-68.).clamp(210.,1200.));
            if !current{
                t.play.stop();
                ui.colored_label(crate::WARN,"Contexte modifié. Demande de nouvelles variantes.");
                close=ui.button("Fermer").clicked();
                return;
            }
            ui.horizontal_wrapped(|ui|{
                    let complete=t.group.batch.scene_draft.as_ref().is_none_or(|draft| draft.unresolved.is_empty());
                    apply=ui.add_enabled(t.error.is_none() && complete,Button::new(format!("Appliquer {}",LABELS[t.selected+1]))).on_hover_text("Un seul Ctrl+Z pour annuler tout le groupe.").clicked();
                    close=ui.button("Retour aux variantes").clicked();
                    reject=ui.button("Refuser le groupe").clicked();
                });
            egui::ScrollArea::vertical().max_height((screen.y-118.).max(130.)).show(ui,|ui|{
                if let Some(draft) = &t.group.batch.scene_draft {
                    ui.heading(&draft.title);
                    for resource in &draft.unresolved {
                        ui.colored_label(crate::WARN, format!("À compléter · {resource}"));
                    }
                } else {
                    ui.heading("Comparer les cadrages");
                }
                ui.weak("Simulation 3D · mix témoin commun · coupes, acteurs et décor conservés");
                t.transport(ui,&self.board,&self.project.root);
                ui.horizontal_wrapped(|ui|{
                    for id in &t.group.batch.actor_ids{
                        if let Some(item)=self.board.doc.cut.cast.items.iter().find(|a|a.id==*id){
                            ui.weak(format!("ACT {id:02} · {}",item.name));
                        }
                    }
                    for (c,edit) in t.group.batch.alternatives[t.selected].shots.iter().zip(&t.options[t.selected].edits){
                        let action=if c.keep==Some(true){"conservé"}else if c.remove_motion.is_some(){"trajet retiré"}else if c.motion.is_some(){"trajet"}else{"départ"};
                        ui.label(format!("P{:02} · CAM {:02} · {action}",c.shot_id,edit.camera.as_ref().map_or(c.camera_id,|cam|cam.id)));
                    }
                });
                self.adjust_candidate(ui,&mut t);
                let before=&self.board.doc.cut;
                before.cast.draw(&mut self.scene,self.floor.origin,t.frame);
                let height=((screen.y-407.)/2.).clamp(74.,300.);
                for row in 0..=(t.options.len()/2){
                    ui.columns(2,|cols|{
                        for (n,col) in cols.iter_mut().enumerate(){
                            let idx=2*row+n;
                            if idx>t.options.len(){break;}
                            let cut=if idx==0{before}else{&t.options[idx-1].cut};
                            let Some((at,local))=cut.locate(t.frame) else{continue};
                            let shot=&cut.shots[at];
                            let view=cut.shot_view(at,local);
                            let name=format!("{} · P{:02} · CAM {:02} · {:.0}° / {:.0}°",LABELS[idx],shot.id,shot.camera.id,view.yaw,view.pitch);
                            if idx==0{col.strong(name);}else if col.selectable_label(t.selected+1==idx,name).clicked(){t.selected=idx-1;t.error=None;}
                            let (area,_)=col.allocate_exact_size(egui::vec2(col.available_width(),height),egui::Sense::hover());
                            col.painter().rect_filled(area,0.,egui::Color32::BLACK);
                            let rect=motion::fit(area,view.aspect);
                            self.scene.paint(col,rect,view,idx+2);
                            let outside=cut.cast.items.iter().filter(|a|t.group.batch.actor_ids.contains(&a.id)
                                && !motion::project(view,a.tracking_point(t.frame,1.5),rect).is_some_and(|p|rect.contains(p)))
                                .map(|a|format!("ACT {}",a.id)).collect::<Vec<_>>();
                            if !outside.is_empty(){
                                col.colored_label(crate::WARN,format!("Hors cadre · {}",outside.join(", "))).on_hover_text("Point à 1,5 bloc, ajusté à l’échelle. Occlusion non évaluée.");
                            }
                        }
                    });
                }
                self.stage_frame();
                if let Some(error)=&t.error{ui.colored_label(crate::WARN,error);}
            });
        });
        if apply && current {
            self.decide_group(&t.group, Some(&t));
        } else if reject {
            self.decide_group(&t.group, None);
        } else if !close && !modal.should_close() {
            self.review.shots.groups.trial = Some(t);
        }
    }

    fn adjust_candidate(&self, ui: &mut Ui, t: &mut Trial) {
        ui.horizontal_wrapped(|ui| {
            for n in 0..t.options.len() {
                if ui
                    .selectable_label(t.selected == n, LABELS[n + 1])
                    .clicked()
                {
                    t.selected = n;
                    t.error = None;
                }
            }
            let alternative = &t.group.batch.alternatives[t.selected];
            ui.label(&alternative.motivation);
        });
        let candidate = &mut t.options[t.selected];
        let Some((at, _)) = candidate.cut.locate(t.frame) else {
            return;
        };
        let shot = &candidate.cut.shots[at];
        let Some(index) = candidate.edits.iter().position(|e| e.shot_id == shot.id) else {
            return;
        };
        let mut id = shot.camera.id;
        let changes = &t.group.batch.alternatives[t.selected].shots;
        if changes[index].keep == Some(true) {
            ui.weak(format!("P{:02} · cadrage conservé", shot.id));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("P{:02} · départ", shot.id));
            egui::ComboBox::from_id_salt("group-local-camera")
                .selected_text(format!("CAM {id:02}"))
                .show_ui(ui, |ui| {
                    for cam in &self.rig.cameras {
                        if !cam.locked
                            && cam.view.ortho == shot.camera.view.ortho
                            && (cam.view.aspect - shot.camera.view.aspect).abs() <= 0.0001
                        {
                            ui.selectable_value(
                                &mut id,
                                cam.id,
                                format!("CAM {:02} · {}", cam.id, cam.name),
                            );
                        }
                    }
                });
            if candidate
                .edits
                .iter()
                .zip(changes)
                .any(|(e, c)| e.camera.as_ref().is_some_and(|cam| cam.id != c.camera_id))
            {
                ui.strong("Ajustée localement");
            }
            if ui.small_button("Rétablir ce départ").clicked() {
                id = changes[index].camera_id;
                t.error = None;
            }
        });
        if id != shot.camera.id {
            let mut edits = candidate.edits.clone();
            edits[index].camera = self.rig.cameras.iter().find(|c| c.id == id).cloned();
            match self.board.preview_camera_group(&self.rig, &edits) {
                Ok(cut) => {
                    *candidate = Candidate { edits, cut };
                    t.error = None;
                }
                Err(error) => t.error = Some(error),
            }
        }
    }
}
impl Trial {
    fn transport(&mut self, ui: &mut Ui, board: &story::Board, root: &Path) {
        self.play
            .tick(board, root, &mut self.frame, self.last, ui.ctx());
        if let Some(message) = &self.play.message {
            ui.colored_label(crate::WARN, message);
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(if self.play.playing() {
                    "Pause"
                } else {
                    "Lire les variantes"
                })
                .clicked()
            {
                if self.play.playing() {
                    self.play.stop();
                } else {
                    if self.frame == self.last {
                        self.frame = self.first;
                    }
                    self.play.start(board, root, self.frame, self.last);
                    ui.ctx().request_repaint();
                }
            }
            for (name, step) in [("−1 i", -1), ("+1 i", 1)] {
                if ui.small_button(name).clicked() {
                    self.frame = self
                        .frame
                        .saturating_add_signed(step)
                        .clamp(self.first, self.last);
                    self.play.stop();
                }
            }
            let b = &self.group.batch;
            for (name, point) in [
                ("Début", Some(self.first)),
                ("Réplique", b.line),
                ("Contact", b.contact),
                ("Croisement", b.crossing),
                ("Fin", Some(self.last)),
            ] {
                if let Some(at) = point
                    && ui.small_button(format!("{name} · {at}")).clicked()
                {
                    self.frame = at;
                    self.play.stop();
                }
            }
            ui.monospace(story::tc(self.frame));
        });
        ui.spacing_mut().slider_width = (ui.available_width() - 100.).max(80.);
        if ui
            .add(egui::Slider::new(&mut self.frame, self.first..=self.last).suffix(" i"))
            .changed()
        {
            self.play.stop();
        }
    }
}
