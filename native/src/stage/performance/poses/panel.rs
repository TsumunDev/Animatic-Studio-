use super::*;
use crate::{WARN, stage::Mode, studio::theme};
use egui::{Button, Ui};

impl Live {
    pub(in crate::stage::performance) fn pose_library(&mut self, ui: &mut Ui) -> bool {
        let board = &self.board;
        let Some(actor) = board
            .doc
            .cut
            .cast
            .items
            .iter()
            .find(|i| Some(i.id) == self.editor.selected && i.imported())
        else {
            return false;
        };
        let enabled = board.playing.is_none()
            && !self.editor.delete
            && !self.gizmo_active()
            && self.pose_preview().is_none()
            && actor.can_move_root();
        let bone = self.editor.bone;
        let shelf = &mut self.editor.poses;
        let root = &self.project.root;
        let frame = board.doc.pos.head;
        contact::panel(ui, actor, frame, bone, &mut shelf.contact);
        ui.collapsing("Bibliothèque de poses",|ui|{
            ui.weak(format!("{} · image {frame} · rotations locales du clip et corrections. Les déplacements et l’échelle restent sur la scène.",actor.name));
            if !enabled {
                ui.colored_label(WARN,"Arrête la lecture et choisis un acteur visible, déverrouillé et sans aperçu.");
            }
            ui.add(egui::TextEdit::singleline(&mut shelf.name).hint_text("Nom de la pose").char_limit(48));
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(enabled && !shelf.name.trim().is_empty(),Button::new("Enregistrer la pose")).clicked() {
                    match Saved::capture(actor,frame,&shelf.name).and_then(|pose|storage::save(&self.project,&pose)) {
                        Ok(id)=>{
                            shelf.message=format!("Pose enregistrée · {}",&id[..8]);
                            shelf.rows=None;
                            shelf.name.clear();
                            shelf.query.clear();
                        }
                        Err(error)=>shelf.message=error,
                    }
                }
                if ui.small_button("Actualiser").clicked() {
                    shelf.rows=None;
                    shelf.message.clear();
                }
            });
            shelf.gesture.panel(ui,actor,frame,bone);
            if ui.add_enabled(enabled,Button::new("Effacer les corrections des os choisis")).on_hover_text("Retour au clip à cette image, sans miroir ni maintien.").clicked() {
                match shelf.gesture.reset(board,actor,frame) {
                    Ok(pending)=>{shelf.pending=Some(pending);shelf.message.clear();}
                    Err(e)=>shelf.message=e,
                }
            }
            if shelf.rows.is_none(){
                match storage::list(root) {
                    Ok((rows,skipped))=>{
                        shelf.rows=Some(rows);
                        if skipped>0 {shelf.message=format!("{skipped} fichiers invalides ignorés.");}
                    }
                    Err(e)=>{
                        shelf.rows=Some(Vec::new());
                        shelf.message=e;
                    }
                }
            }
            ui.add(egui::TextEdit::singleline(&mut shelf.query).hint_text("Rechercher par pose ou modèle").char_limit(64));
            let query=shelf.query.to_lowercase();
            let rig=signature(actor).ok();
            let mut selected=None;
            egui::ScrollArea::vertical().id_salt("saved-pose-rows").max_height(135.).show(ui,|ui|{
                let mut found=false;
                for row in shelf.rows.iter().flatten(){
                    if !row.name.to_lowercase().contains(&query) && !row.model.to_lowercase().contains(&query) {continue;}
                    found=true;
                    let compatible=Some(row.skeleton)==rig;
                    let label=format!("{} · {} · {}",row.name,row.model,&row.id[..8]);
                    if ui.add_enabled(enabled && compatible,Button::new(label).wrap()).on_hover_text("Comparer à la pose actuelle avant d’appliquer").on_disabled_hover_text(if compatible {"Termine la modification en cours."}else{INCOMPATIBLE}).clicked(){
                        selected=Some(row.id.clone());
                    }
                }
                if !found {ui.weak("Aucune pose correspondante.");}
            });
            if let Some(id)=selected {
                match storage::read(root,&id).and_then(|saved|Comparison::direct(&saved,board,actor.id,&shelf.gesture)){
                    Ok(pending)=>{
                        shelf.pending=Some(pending);
                        shelf.message.clear();
                    }
                    Err(e)=>shelf.message=e,
                }
            }
            if !shelf.message.is_empty(){ui.label(&shelf.message);}
        });
        if shelf.comparing() {
            self.editor.place = false;
            self.brush.mode = 0;
            self.brush.compare = false;
            ui.ctx().request_repaint();
            true
        } else {
            false
        }
    }

    pub(in crate::stage::performance) fn saved_pose_preview(&self) -> Option<RootPreview<'_>> {
        let proposal = self.editor.poses.pending.as_ref()?;
        (self.editor.open
            && !self.focus
            && self.board.mode() == Mode::Stage
            && proposal.after
            && proposal.current(&self.board, self.editor.selected))
        .then(|| proposal.preview())
    }

    pub(in crate::stage::performance) fn review_saved_pose(&mut self, ui: &mut Ui) -> bool {
        let Some(mut pending) = self.editor.poses.pending.take() else {
            return false;
        };
        let selected = self.editor.selected;
        if !pending.current(&self.board, selected)
            || self.pose_preview().is_some()
            || self.gizmo_active()
        {
            self.board.error(STALE.into());
            return false;
        }
        let actor = &pending.before;
        let frame = pending.at.frame;
        let key = actor.sample(frame);
        let model = actor.rig(0, 0.);
        theme::strip(ui, "COMPARER LA POSE");
        ui.heading(&pending.label);
        ui.label(format!("{} · n° {} · image {frame}", actor.name, actor.id));
        if let Some((id, offset, _)) = pending.at.shot {
            ui.label(format!("Plan {id:02} · image locale {offset}"));
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut pending.after, false, "Avant");
            ui.selectable_value(&mut pending.after, true, "Aperçu");
        });
        ui.weak("Corrections locales X Y Z (°) · avant → après");
        if let Some(end) = pending.held.last() {
            ui.colored_label(WARN,format!("Maintien jusqu’à l’image {} incluse. Une clé par image, y compris sur les clés existantes. L’aperçu montre le départ.",end.at));
        }
        egui::ScrollArea::vertical()
            .id_salt("pose-changes")
            .max_height(200.)
            .show(ui, |ui| {
                for (bone, [x, y, z]) in &pending.rotations {
                    let [a, b, c] = key.angle(*bone);
                    ui.label(format!(
                        "{} · {a:.1}  {b:.1}  {c:.1} → {x:.1}  {y:.1}  {z:.1}",
                        model.bones[*bone].name
                    ));
                }
            });
        let operation = if key.at == frame {
            "Remplace la clé"
        } else {
            "Ajoute une clé"
        };
        let first = actor
            .keys
            .iter()
            .rev()
            .find(|k| k.at < frame)
            .map_or(frame, |k| k.at + 1);
        let last = actor
            .keys
            .iter()
            .find(|k| k.at > pending.held.last().map_or(frame, |end| end.at))
            .map_or(pending.at.duration - 1, |k| k.at - 1)
            .min(pending.at.duration - 1);
        ui.label(format!("{operation} à l’image {frame}. L’interpolation peut changer les images {first} à {last}, y compris dans les plans voisins."));
        if !pending.props.is_empty() {
            ui.colored_label(
                WARN,
                format!(
                    "{} accessoires liés suivent la pose. Vérifie les contacts.",
                    pending.props.len()
                ),
            );
        }
        ui.weak(
            "Conserve la position, le lacet et la lecture du clip. Ctrl+Z annule la modification.",
        );
        let mut confirm = false;
        let mut cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
        ui.horizontal_wrapped(|ui| {
            cancel |= ui.button("Annuler").clicked();
            confirm = ui
                .add_enabled(
                    pending.after,
                    Button::new(if pending.held.is_empty() {
                        "Appliquer à cette image"
                    } else {
                        "Appliquer le maintien"
                    }),
                )
                .clicked();
        });
        if !cancel {
            if confirm {
                if let Err(e) = pending.commit(&mut self.board, selected) {
                    self.board.error(e);
                }
            } else {
                self.editor.poses.pending = Some(pending);
            }
        }
        true
    }
}
