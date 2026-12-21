//! A scene-local, reversible reference for the cast, its keys, and set edits.
use super::*;
use crate::project::{atomic, canonical, read};
use performance::Cast;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Initial {
    version: u8,
    scope: String,
    revision: u64,
    cast: Cast,
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Record,
    Restore,
    Missing,
}

pub(super) struct Review {
    action: Action,
    reference: Option<Initial>,
    revision: u64,
}

fn load(project: &Project, scope: &str) -> R<Option<Initial>> {
    let path = project.root.join(format!("situation-{scope}.json"));
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && m.len() <= 4 * 1024 * 1024 && canonical(&path)? == path => {}
        _ => return Err("Situation initiale inaccessible ou trop grande.".into()),
    }
    let initial: Initial = read(&path)?;
    if initial.version != 1 || initial.scope != scope || initial.revision == 0 {
        return Err("Situation initiale incompatible avec cette scène.".into());
    }
    initial.cast.validate()?;
    Ok(Some(initial))
}

fn record(project: &Project, board: &story::Board, previous: u64) -> R<()> {
    let scope = &board.doc.scope;
    let _lock = project.lock_for_edit()?;
    project.state()?;
    let disk = crate::stage::story::Board::read_revision(project, scope)?;
    if board.pending
        || disk != board.doc.revision
        || load(project, scope)?.as_ref().map_or(0, |i| i.revision) != previous
    {
        return Err(
            "Cette scène a changé. Recharge avant de remplacer la situation initiale.".into(),
        );
    }
    let cast = &board.doc.cut.cast;
    cast.validate()?;
    let data = Initial {
        version: 1,
        scope: scope.clone(),
        revision: previous.checked_add(1).ok_or("Trop de révisions.")?,
        cast: cast.clone(),
    };
    let bytes = serde_json::to_vec(&data).map_err(|_| "Situation invalide.")?;
    if bytes.len() > 4 * 1024 * 1024 {
        return Err("La situation dépasse 4 Mio.".into());
    }
    atomic(&project.root, &format!("situation-{scope}.json"), &bytes)
}

fn restored(current: &Cast, initial: &Cast, missing: bool) -> R<Cast> {
    let mut next = if missing {
        let mut next = current.clone();
        for item in &initial.items {
            if !current.items.iter().any(|i| i.id == item.id) {
                next.items.push(item.clone());
            }
        }
        next
    } else {
        for item in &current.items {
            if item.context(0).locked && !initial.items.contains(item) {
                return Err(format!(
                    "Déverrouille « {} » avant de rétablir sa piste.",
                    item.name
                ));
            }
        }
        initial.clone()
    };
    next.next = next.next.max(initial.next).max(current.next);
    next.validate()?;
    Ok(next)
}

impl Live {
    fn begin_situation(&mut self, action: Action) -> R<()> {
        self.board.pause();
        if !self.board.flush(&self.project) {
            return Ok(());
        }
        let reference = load(&self.project, &self.board.doc.scope)?;
        if reference.is_none() && action != Action::Record {
            return Err("Enregistre d’abord une situation initiale pour cette scène.".into());
        }
        self.situation = Some(Review {
            action,
            reference,
            revision: self.board.doc.revision,
        });
        Ok(())
    }
    pub(super) fn situation_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Scène", |ui| {
            ui.set_min_width(230.);
            let idle = !self.dirty()
                && !self.brush.busy()
                && !self.brush.compare
                && self.transfer.is_none()
                && !self.gizmo_active()
                && self.situation.is_none();
            if ui
                .add_enabled(
                    idle && !self.board.doc.cut.shots.is_empty(),
                    egui::Button::new("Essayer un raccord…"),
                )
                .on_hover_text(
                    "Comparer deux cadrages et déplacer la coupe sans modifier le montage.",
                )
                .clicked()
            {
                ui.close();
                self.try_cut();
            }
            ui.separator();
            for (name, action) in [
                ("Définir la situation initiale…", Action::Record),
                ("Récupérer les absents…", Action::Missing),
                ("Rétablir la situation initiale…", Action::Restore),
            ] {
                if ui
                    .add_enabled(idle, egui::Button::new(name))
                    .on_disabled_hover_text("Termine la modification en cours.")
                    .clicked()
                {
                    ui.close();
                    if let Err(e) = self.begin_situation(action) {
                        self.board.error(e);
                    }
                }
            }
        });
    }
    fn apply_situation(&mut self, review: Review) -> R<()> {
        if review.revision != self.board.doc.revision
            || self.board.pending
            || self.dirty()
            || self.brush.busy()
            || self.gizmo_active()
            || self.transfer.is_some()
        {
            return Err("Scène modifiée. Vérifie à nouveau la situation.".into());
        }
        if review.action == Action::Record {
            return record(
                &self.project,
                &self.board,
                review.reference.map_or(0, |r| r.revision),
            );
        }
        let source = review.reference.ok_or("Situation absente.")?;
        let missing = review.action == Action::Missing;
        let next = restored(&self.board.doc.cut.cast, &source.cast, missing)?;
        if next == self.board.doc.cut.cast {
            return Err("La situation correspond déjà.".into());
        }
        let first = next
            .items
            .iter()
            .find(|i| !self.board.doc.cut.cast.items.iter().any(|a| a.id == i.id))
            .map(|i| i.id);
        self.board.edit_saved(&self.project, |cut, pos| {
            cut.cast = next;
            if !missing {
                pos.head = 0;
            }
            Ok(())
        })?;
        let mut editor = performance::Editor::open(&self.board.doc.cut.cast);
        if let Some(id) = first {
            editor.select(id);
        }
        editor.link_terrain = self.editor.link_terrain;
        editor.resume = self.editor.resume.take();
        self.editor = editor;
        self.brush.mode = 0;
        self.solo = false;
        self.end_audition();
        Ok(())
    }
    pub(super) fn situation_dialog(&mut self, ctx: &egui::Context) {
        let Some(review) = &self.situation else {
            return;
        };
        let current = &self.board.doc.cut.cast;
        let initial = review.reference.as_ref().map(|r| &r.cast);
        let mut confirm = false;
        let mut cancel = false;
        let dialog=egui::Modal::new(egui::Id::unique("starting-situation")).show(ctx,|ui|{
            ui.set_width((ctx.content_rect().width()-60.).clamp(200.,450.));
            ui.heading(match review.action{
                Action::Record if initial.is_some()=>"Remplacer la situation initiale ?",
                Action::Record=>"Définir la situation initiale ?",
                Action::Missing=>"Récupérer les éléments absents ?",
                Action::Restore=>"Rétablir la situation initiale ?"
            });
            ui.separator();
            let missing=review.action==Action::Missing;
            let source=if review.action==Action::Record {current}else{initial.unwrap_or(current)};
            let target=if review.action==Action::Record {initial}else{Some(current)};
            let affected=source.items.iter().filter(|i|target.is_none_or(|t|!t.items.iter().any(|a|if missing{a.id==i.id}else{a==*i}))).collect::<Vec<_>>();
            let dropped=target.map_or(vec![],|t|t.items.iter().filter(|i|!source.items.iter().any(|a|a.id==i.id)).collect());
            ui.label(if missing{"Récupère uniquement les éléments absents avec leurs clés. Conserve les autres pistes et le terrain."}else if review.action==Action::Record{"Enregistre une référence des acteurs, de leurs clés, des accessoires et des retouches de blocs. La scène de travail reste intacte."}else{"Remplace les pistes des acteurs, les accessoires et les retouches de blocs. Retour à l’image 0. Annulable avec Ctrl+Z."});
            egui::ScrollArea::vertical().max_height(155.).show(ui,|ui|{
                for i in &affected{ui.label(format!("{} · {} clés",i.name,i.keys.len()));}
                if !missing{
                    for i in dropped{ui.colored_label(crate::WARN,format!("Retiré de la cible · {}",i.name));}
                    ui.label(format!("Retouches de blocs · {} → {}",target.map_or(0,|t|t.changes.len()),source.changes.len()));
                }
            });
            if missing && affected.is_empty(){ui.label("Aucun élément absent.");}
            ui.weak("Plans, caméras, sons et cadrage du terrain conservés.");
            ui.separator();
            ui.horizontal_wrapped(|ui|{
                cancel=ui.button("Annuler").clicked();
                confirm=ui.add_enabled(!missing || !affected.is_empty(),egui::Button::new(match review.action{Action::Record=>"Enregistrer la référence",Action::Missing=>"Récupérer",Action::Restore=>"Rétablir la scène"})).clicked();
            });
        });
        if cancel || dialog.should_close() {
            self.situation = None;
        } else if confirm
            && let Some(review) = self.situation.take()
            && let Err(e) = self.apply_situation(review)
        {
            self.board.error(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_keeps_current_tracks_and_never_recycles_ids() {
        let mut reference = Cast::default();
        reference.next = 5;
        let mut current = Cast::default();
        current.next = 12;
        let restored = restored(&current, &reference, true).unwrap();
        assert_eq!(restored, current);
    }

    #[test]
    #[ignore = "GX_CAST_DEMO disposable Atelier project, GEONEXIS_BIN and GX_PIPELINE"]
    fn situation_survives_removal_reopen_and_undo() {
        let (p, f) = performance::tests::project();
        let rig = Rig::open(&p, &f, View::default()).unwrap();
        let mut b = story::Board::open(&p, &rig, None).unwrap();
        assert_eq!(b.doc.cut.cast.items.len(), 2);
        if load(&p, &b.doc.scope).unwrap().is_none() {
            record(&p, &b, 0).unwrap();
        }
        assert!(record(&p, &b, 0).is_err());
        let starting = load(&p, &b.doc.scope).unwrap().unwrap().cast;
        let shots = b.doc.cut.shots.clone();
        b.edit_saved(&p, |cut, _| {
            cut.cast.items.remove(0);
            cut.cast.items[0].name = "Lye · après essai".into();
            Ok(())
        })
        .unwrap();
        let mut b = story::Board::open(&p, &rig, None).unwrap();
        let modified = b.doc.cut.cast.clone();
        let next = restored(&modified, &starting, true).unwrap();
        assert_eq!(next.items[0], modified.items[0]);
        assert_eq!(next.items[1], starting.items[0]);
        b.edit_saved(&p, |cut, _| {
            cut.cast = next;
            Ok(())
        })
        .unwrap();
        assert_eq!(b.doc.cut.shots, shots);
        b.undo(false);
        assert!(b.flush(&p));
        let disk = story::Board::open(&p, &rig, None).unwrap();
        assert_eq!(disk.doc.cut.cast, modified);
        assert_eq!(disk.doc.cut.shots, shots);
    }
}
