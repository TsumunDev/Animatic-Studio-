//! Camera offers. The desktop alone applies a view through Rig::save.
use super::*;
use inbox::{Entry, directory, enqueue, load, update};
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    session: String,
    scope: String,
    rig_revision: u64,
    camera_id: u64,
    view: View,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Offer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    share_id: Option<u64>,
    id: String,
    session: String,
    scope: String,
    project: Option<String>,
    rig_revision: u64,
    before: Camera,
    after: View,
}
impl Entry for Offer {
    const FILE: &str = "camera-inbox-v1.json";
    const LOCK: &str = "inbox.lock";
    fn id(&self) -> &str {
        &self.id
    }
    fn valid(&self) -> bool {
        self.before.view.validate().is_ok()
            && self.after.validate().is_ok()
            && self.before.name.len() <= 96
            && self.id.len() == 64
            && self.scope.len() == 64
            && self.session.len() <= 64
    }
}
pub(crate) fn submit(p: &Project, _st: &State, args: Value) -> R<Value> {
    let root = directory(p)?;
    let project = identity::load(&p.root)?;
    let (status, live) = windows(&root, &p.binding.world_id, project.as_deref());
    if status != "live" {
        return Err("Session inactive.".into());
    }
    queue(&root, project, live, args, None)
}
pub(super) fn queue(
    root: &Path,
    project: Option<String>,
    live: Value,
    mut args: Value,
    share_id: Option<u64>,
) -> R<Value> {
    if let Some(id) = share_id
        && (args.as_object_mut().and_then(|a| a.remove("share_id")) != Some(json!(id))
            || live["scene"]["actor_details"]["share_id"] != id)
    {
        return Err("Partage périmé.".into());
    }
    let r: Request = serde_json::from_value(args).map_err(|_| "Cadrage invalide.")?;
    r.view.validate()?;
    if live["session"] != r.session {
        return Err("Session inactive.".into());
    }
    let scene: Scene =
        serde_json::from_value(live["scene"].clone()).map_err(|_| "Scène absente.")?;
    let before = scene.selected_camera.ok_or("Sélectionne une caméra.")?;
    if scene.scope != r.scope
        || scene.rig_revision != r.rig_revision
        || scene.proposal_preview
        || scene.camera_pending
        || scene.view_pending
        || before.id != r.camera_id
        || before.locked
        || before.view == r.view
    {
        return Err("Sélection modifiée ou verrouillée.".into());
    }
    let id = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(&r, share_id)).map_err(|_| "Proposition invalide.")?)
    );
    let offer = Offer {
        share_id,
        id: id.clone(),
        session: r.session,
        scope: r.scope,
        rig_revision: r.rig_revision,
        project,
        before,
        after: r.view,
    };
    update::<Offer>(root, |offers| {
        if let Some(id) = share_id {
            if !gateway::owns_share(root, &offer.session, id, offer.project.as_deref()) {
                return Err("Partage périmé.".into());
            }
            offers.retain(|o| {
                o.share_id.is_none() || (o.share_id == share_id && o.session == offer.session)
            });
        }
        enqueue(offers, offer)
    })?;
    Ok(json!({"proposal_id":id,"status":"pending_desktop_review"}))
}
#[derive(Default)]
pub(in crate::stage) struct Review {
    offers: Vec<Offer>,
    index: usize,
    pub(in crate::stage) preview: Option<Camera>,
    undo: Option<(Camera, Camera)>,
    error: Option<String>,
    pub(super) pose: poses::Review,
    pub(super) shots: shots::Review,
}
impl Review {
    pub(super) fn poll(&mut self, p: &Project) {
        self.pose.poll(p);
        self.shots.poll(p);
        if let Ok(root) = directory(p) {
            match load(&root) {
                Ok(items) => {
                    if self.offers.get(self.index) != items.get(self.index) {
                        self.preview = None;
                    }
                    self.index = self.index.min(items.len().saturating_sub(1));
                    self.offers = items;
                }
                Err(e) => {
                    self.preview = None;
                    self.offers.clear();
                    self.error = Some(e);
                }
            }
        }
    }
}
impl Offer {
    fn applicable(&self, rig: &Rig, session: &str, scope: &str) -> bool {
        self.session == session
            && self.scope == scope
            && rig.revision() == self.rig_revision
            && rig.selected == Some(self.before.id)
            && !self.before.locked
            && !rig.moved()
            && rig.cameras.iter().any(|c| same_camera(c, &self.before))
    }
}
fn same_camera(a: &Camera, b: &Camera) -> bool {
    a.matches_snapshot(b)
}
fn apply(rig: &mut Rig, from: &Camera, to: View) -> R<()> {
    if rig.selected != Some(from.id)
        || !rig.cameras.iter().any(|c| same_camera(c, from))
        || from.locked
    {
        return Err("Caméra modifiée.".into());
    }
    let mut next = rig.clone();
    next.edit(from.id, from.name.clone(), to)?;
    next.save()?;
    *rig = next;
    Ok(())
}
impl Live {
    fn camera_share_active(&self, o: &Offer) -> bool {
        o.share_id.is_none_or(|id| {
            self.stream.as_ref().is_some_and(|s| {
                s.session == o.session && s.share.as_ref().is_some_and(|share| share.id() == id)
            })
        })
    }
    pub(in crate::stage) fn review_bar(&mut self, ui: &mut egui::Ui) {
        self.shot_review_bar(ui);
        self.pose_review_bar(ui);
        if self.review.offers.is_empty()
            && self.review.undo.is_none()
            && self.review.error.is_none()
        {
            return;
        }
        egui::Panel::top("camera-offers").show(ui, |ui| {
            if let Some(e) = &self.review.error {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(crate::WARN, e);
                });
                if ui.small_button("Fermer le message").clicked() {
                    self.review.error = None;
                }
            }
            if let Some((before, after)) = self.review.undo.clone() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Caméra modifiée · {}", after.name));
                    if ui
                        .add_enabled(
                            !self.dirty()
                                && self.rig.selected == Some(after.id)
                                && self.rig.cameras.contains(&after),
                            egui::Button::new("Annuler la proposition appliquée"),
                        )
                        .clicked()
                    {
                        match apply(&mut self.rig, &after, before.view) {
                            Ok(()) => {
                                self.review.undo = None;
                                self.sync();
                            }
                            Err(e) => self.review.error = Some(e),
                        }
                    }
                    if ui.small_button("Terminé").clicked() {
                        self.review.undo = None;
                    }
                });
            }
            let Some(o) = self.review.offers.get(self.review.index).cloned() else {
                return;
            };
            let active = self.camera_share_active(&o);
            let current = active
                && self
                    .stream
                    .as_ref()
                    .is_some_and(|s| o.applicable(&self.rig, &s.session, &self.board.doc.scope))
                && !self.dirty();
            let same = active && o.scope == self.board.doc.scope;
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!(
                    "MCP · {}/{} · {} r{}",
                    self.review.index + 1,
                    self.review.offers.len(),
                    o.before.name,
                    o.before.revision
                ));
                ui.weak(format!("Plans liés · {}", self.shot_count(o.before.id)));
                if !current {
                    ui.colored_label(crate::WARN, "Contexte modifié · comparaison seule");
                }
                if self.review.offers.len() > 1 && ui.button("Suivante").clicked() {
                    self.review.index = (self.review.index + 1) % self.review.offers.len();
                    self.review.preview = None;
                    return;
                }
                if ui
                    .add_enabled(
                        same,
                        egui::Button::selectable(self.review.preview.is_some(), "Voir au moniteur"),
                    )
                    .clicked()
                {
                    self.review.preview = if self.review.preview.is_some() {
                        None
                    } else {
                        self.monitor = true;
                        self.solo = false;
                        Some(Camera {
                            name: format!("Proposition · {}", o.before.name),
                            view: o.after,
                            ..o.before.clone()
                        })
                    };
                }
                let accept = ui
                    .add_enabled(current, egui::Button::new("Appliquer à la caméra"))
                    .on_hover_text("Les instantanés des plans restent inchangés.")
                    .clicked();
                if ui.button("Refuser").clicked() || accept {
                    let result = self.resolve_offer(&o, accept);
                    self.review.error = result.err();
                    self.review.poll(&self.project);
                }
            });
            let desc = |v: View| {
                format!(
                    "XYZ {:.1} {:.1} {:.1} · {:.1}° / {:.1}° · {}",
                    v.eye[0],
                    v.eye[1],
                    v.eye[2],
                    v.yaw,
                    v.pitch,
                    if v.ortho {
                        format!("ortho {:.1}", v.scale)
                    } else {
                        format!("champ {:.1}°", v.fov)
                    }
                )
            };
            ui.weak(format!(
                "Avant · {}     Après · {}",
                desc(o.before.view),
                desc(o.after)
            ));
        });
    }
    fn resolve_offer(&mut self, o: &Offer, accept: bool) -> R<()> {
        let root = directory(&self.project)?;
        update::<Offer>(&root, |offers| {
            let index = offers
                .iter()
                .position(|v| v == o)
                .ok_or("Proposition expirée.")?;
            if accept {
                let stream = self.stream.as_ref().ok_or("Session absente.")?;
                if !self.camera_share_active(o)
                    || o.share_id.is_some_and(|id| {
                        !gateway::owns_share(&root, &o.session, id, o.project.as_deref())
                    })
                    || !o.applicable(&self.rig, &stream.session, &self.board.doc.scope)
                    || self.dirty()
                    || identity::load(&self.project.root)? != o.project
                    || windows(&root, &self.project.binding.world_id, o.project.as_deref()).0
                        != "live"
                {
                    return Err("Contexte modifié ou plusieurs fenêtres ouvertes.".into());
                }
                apply(&mut self.rig, &o.before, o.after)?;
                self.sync();
                if let Some(after) = self.edit.clone() {
                    self.review.undo = Some((o.before.clone(), after));
                }
                self.board.detach();
                self.monitor = true;
            }
            self.review.preview = None;
            offers.remove(index);
            Ok(())
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "GX_CAST_DEMO disposable copy with a selected unlocked camera"]
    fn manual_move_stale_offer_undo_and_reopen() {
        let (p, f) = performance::tests::project();
        let open = || Rig::open(&p, &f, View::default()).unwrap();
        let mut rig = open();
        let mut peer = rig.clone();
        let selected = |rig: &Rig| {
            rig.cameras
                .iter()
                .find(|c| Some(c.id) == rig.selected)
                .unwrap()
                .clone()
        };
        let before = selected(&rig);
        let mut offer = Offer {
            share_id: None,
            id: "d".repeat(64),
            scope: "a".repeat(64),
            session: "live".into(),
            project: None,
            rig_revision: rig.revision(),
            before: before.clone(),
            after: View {
                yaw: 42.,
                ..before.view
            },
        };
        let mut inbox = vec![];
        enqueue(&mut inbox, offer.clone()).unwrap();
        enqueue(&mut inbox, offer.clone()).unwrap();
        assert_eq!(inbox.len(), 1);
        assert!(offer.applicable(&rig, "live", &offer.scope));
        assert!(!offer.applicable(&rig, "other", &offer.scope));
        assert!(!offer.applicable(&rig, "live", "other"));
        let manual = View {
            pitch: 23.,
            ..before.view
        };
        apply(&mut rig, &before, manual).unwrap();
        assert!(!offer.applicable(&rig, "live", &offer.scope));
        assert!(apply(&mut peer, &before, offer.after).is_err());
        assert_eq!(selected(&open()).view.pitch, 23.);
        offer.before = selected(&rig);
        offer.rig_revision = rig.revision();
        assert!(offer.applicable(&rig, "live", &offer.scope));
        apply(&mut rig, &offer.before, offer.after).unwrap();
        assert_eq!(selected(&open()).view.yaw, 42.);
        let after = selected(&rig);
        apply(&mut rig, &after, offer.before.view).unwrap();
        assert_eq!(selected(&open()).view.pitch, 23.);
        assert!(!offer.applicable(&rig, "live", &offer.scope));
        for n in 1..=4 {
            offer.id = format!("{n:064x}");
            assert_eq!(enqueue(&mut inbox, offer.clone()).is_ok(), n < 4);
        }
    }
}
