//! Explicit set snapshots shared by location. Changes stay private to the cut until accepted.
use super::*;
mod history;
mod places;
mod preview;
use crate::project::{Frame, Project, atomic, canonical, read};
use crate::stage::story::Board;
use history::Snapshot;
use preview::Preview;
use sha2::{Digest, Sha256};
#[derive(Default)]
pub(super) struct Library {
    places: places::Places,
    current: Option<Snapshot>,
    confirm: Option<Cast>,
    selected: Option<u64>,
    preview: Option<Preview>,
    message: String,
}
fn location(p: &Project, f: &Frame) -> String {
    let identity = (
        &p.binding.world_id,
        &f.dimension,
        &f.slate.series,
        &f.slate.location,
    );
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&identity).expect("strings"))
    )
}
fn load(p: &Project, id: &str) -> R<Option<Snapshot>> {
    history::load(&p.root, id)
}
pub(in crate::stage) fn revision(p: &Project, f: &Frame) -> R<Option<u64>> {
    Ok(load(p, &location(p, f))?.map(|s| s.revision))
}
fn save(
    p: &Project,
    f: &Frame,
    expected: Option<&Snapshot>,
    cast: &Cast,
    scene: (&str, u64),
) -> R<Snapshot> {
    if f.slate.location.trim().is_empty() {
        return Err("Nomme le lieu sur la carte avant de partager un décor.".into());
    }
    let id = location(p, f);
    let _lock = p.lock_for_edit()?;
    p.state()?;
    let current = load(p, &id)?;
    if current.as_ref() != expected {
        return Err("Décor modifié ailleurs. Relis le lieu.".into());
    }
    if Board::read_revision(p, scene.0)? != scene.1 {
        return Err("Scène modifiée ailleurs. Recharge avant de partager.".into());
    }
    Snapshot::next(id, current, cast)?.publish(&p.root)
}
fn replace(cast: &mut Cast, incoming: &Cast) -> R<()> {
    let local_shots = cast
        .layers
        .as_ref()
        .map(|l| l.shots.clone())
        .unwrap_or_default();
    cast.layers = incoming.layers.clone();
    cast.changes = incoming.changes.clone();
    if !local_shots.is_empty() {
        cast.layers_mut().shots = local_shots;
    }
    cast.items.retain(|i| i.actor() || i.link.is_some());
    let mut keys = Vec::new();
    for item in &incoming.items {
        let mut copy = item.clone();
        if let Some((_, key)) = incoming
            .layers
            .as_ref()
            .and_then(|l| l.prop_keys.iter().find(|(id, _)| *id == item.id))
        {
            keys.push((cast.next, key.clone()));
        }
        copy.id = cast.next;
        cast.next += 1;
        cast.items.push(copy);
    }
    if let Some(l) = &mut cast.layers {
        l.prop_keys = keys;
    }
    cast.validate()
}

fn check_source(p: &Project, frame: &Frame, s: &Snapshot) -> R<()> {
    if s.location == location(p, frame)
        && let Some(latest) = load(p, &s.location)?
        && latest == *s
    {
        Ok(())
    } else {
        Err("Décor modifié ou indisponible. Relis le lieu.".into())
    }
}
impl Live {
    pub(super) fn set_library(&mut self, ui: &mut egui::Ui) {
        let shelf = &mut self.editor.set;
        let rev = shelf.current.as_ref().map_or(0, |s| s.revision);
        ui.label(format!("{}    /    r{rev:02}", self.frame.slate.location));
        if ui.button("Relire le lieu").clicked() {
            *shelf = Library::default();
            match load(&self.project, &location(&self.project, &self.frame)) {
                Ok(Some(snapshot)) => {
                    shelf.current = Some(snapshot);
                }
                Ok(None) => shelf.message = "Aucun décor partagé.".into(),
                Err(e) => shelf.message = e,
            }
            return;
        }
        shelf.places.ui(
            ui,
            &self.project,
            &self.frame,
            &mut self.board,
            self.floor.origin,
        );
        ui.separator();
        ui.weak("Historique du décor partagé · sans les calques des plans");
        if let Some(head) = &shelf.current {
            let selected = shelf.selected.unwrap_or(head.revision);
            if shelf.preview.is_none() {
                if !head.previous.is_empty() {
                    egui::ComboBox::from_id_salt("set-revision")
                        .selected_text(format!("Révision {selected}"))
                        .show_ui(ui, |ui| {
                            for (revision, cast) in head.versions() {
                                let label = if revision == head.revision {
                                    " · actuelle"
                                } else {
                                    ""
                                };
                                if ui
                                    .selectable_label(
                                        revision == selected,
                                        format!(
                                            "r{revision} · {} objets · {} blocs{label}",
                                            cast.items.len(),
                                            cast.changes.len()
                                        ),
                                    )
                                    .clicked()
                                {
                                    shelf.selected = Some(revision);
                                    shelf.confirm = None;
                                    shelf.message.clear();
                                }
                            }
                        });
                }
                if shelf.selected.unwrap_or(head.revision) != selected {
                    return;
                }
            }
            let Some((_, incoming)) = head.versions().find(|(r, _)| *r == selected) else {
                return;
            };
            if shelf.preview.is_none()
                && ui
                    .button(format!("Comparer r{selected} à ma scène…"))
                    .clicked()
            {
                self.board.pause();
                shelf.preview = Some(Preview::new(&self.board.doc.cut.cast, incoming));
                shelf.confirm = None;
                shelf.message.clear();
            }
            if let Some(preview) = &mut shelf.preview {
                let cast = &self.board.doc.cut.cast;
                let free = cast
                    .items
                    .iter()
                    .filter(|i| !i.actor() && i.link.is_none())
                    .count();
                ui.colored_label(
                    crate::WARN,
                    format!(
                        "Scène → r{selected} · Objets libres {free} à {} · Blocs retouchés {} à {}",
                        incoming.items.len(),
                        cast.changes.len(),
                        incoming.changes.len()
                    ),
                );
                let changed = preview.show(ui);
                ui.weak("Seule cette scène changera. Acteurs et accessoires attachés conservés. Ctrl+Z pour annuler.");
                let fresh = preview.unchanged(cast);
                if !fresh {
                    ui.colored_label(crate::WARN, "Scène modifiée. Recommence la comparaison.");
                }
                if ui.button("Garder ma scène").clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::Escape))
                {
                    shelf.preview = None;
                    return;
                }
                if ui
                    .add_enabled(
                        fresh && changed,
                        egui::Button::new(format!("Reprendre r{selected} dans cette scène")),
                    )
                    .clicked()
                {
                    self.board.pause();
                    let p = &self.project;
                    let result = self.board.save(p).and_then(|_| {
                        self.board.edit_saved(p, |cut, _| {
                            check_source(p, &self.frame, head)?;
                            replace(&mut cut.cast, incoming)
                        })
                    });
                    shelf.message = match result {
                        Ok(()) => format!(
                            "Révision {selected} reprise. Le décor partagé reste en r{}.",
                            head.revision
                        ),
                        Err(error) => error,
                    };
                    shelf.preview = None;
                } else {
                    return;
                }
            }
        }
        if let Some(before) = &shelf.confirm {
            ui.weak("Publier le décor de cette scène sans ses acteurs ni leurs accessoires. Les autres scènes gardent leur copie.");
            if let Some(head) = &shelf.current
                && head.previous.len() == history::PREVIOUS
            {
                ui.colored_label(
                    crate::WARN,
                    format!(
                        "La plus ancienne révision (r{}) sortira de l’historique.",
                        head.previous[history::PREVIOUS - 1].revision
                    ),
                );
            }
            if *before != self.board.doc.cut.cast {
                shelf.message = "Scène modifiée. Recommence le partage.".into();
                shelf.confirm = None;
            } else if ui.button("Confirmer la nouvelle révision").clicked() {
                self.board.pause();
                let result = self.board.save(&self.project).and_then(|_| {
                    let doc = &self.board.doc;
                    save(
                        &self.project,
                        &self.frame,
                        shelf.current.as_ref(),
                        &doc.cut.cast,
                        (&doc.scope, doc.revision),
                    )
                });
                match result {
                    Ok(snapshot) => {
                        shelf.message =
                            format!("Décor r{} enregistré pour ce lieu.", snapshot.revision);
                        shelf.current = Some(snapshot);
                        shelf.selected = None;
                    }
                    Err(e) => shelf.message = e,
                }
                shelf.confirm = None;
            } else if ui.small_button("Annuler").clicked() {
                shelf.confirm = None;
            }
        } else if ui.button("Accepter cette scène pour le lieu…").clicked() {
            shelf.confirm = Some(self.board.doc.cut.cast.clone());
            shelf.message.clear();
        }
        if !shelf.message.is_empty() {
            ui.label(&shelf.message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacement_and_undo_preserve_attached_props_and_actors() {
        let mut board = crate::stage::story::Board::default();
        let before = super::super::tests::valley();
        board.doc.cut.cast = before.clone();
        let mut incoming = Cast::default();
        incoming.changes.push(([-1, 1, -2], 0));
        incoming.items.push(Item::new(1, 3, [0.; 3]));
        incoming.next = 2;
        board.edit(false, |cut, _| replace(&mut cut.cast, &incoming));
        let applied = &board.doc.cut.cast;
        assert_eq!(&applied.items[..4], &before.items[..4]);
        assert_eq!(applied.items.len(), 5);
        assert_eq!(applied.items[4].id, before.next);
        assert_eq!(applied.changes, incoming.changes);
        board.undo(false);
        assert_eq!(board.doc.cut.cast.items, before.items);
        assert_eq!(board.doc.cut.cast.changes, before.changes);
    }

    #[test]
    #[ignore = "GX_CAST_DEMO must be a disposable local copy with no accepted set"]
    fn accepted_set_is_location_scoped_and_excludes_cast() {
        let (p, f) = super::super::tests::project();
        let id = location(&p, &f);
        assert!(load(&p, &id).unwrap().is_none());
        let cast = super::super::tests::valley();
        let scope = "a".repeat(64);
        let scene = (scope.as_str(), 0);
        let accepted = save(&p, &f, None, &cast, scene).unwrap();
        assert_eq!(accepted.cast.items.len(), 4);
        assert!(save(&p, &f, None, &cast, scene).is_err());
        assert!(check_source(&p, &f, &accepted).is_ok());
        assert!(save(&p, &f, Some(&accepted), &cast, (&scope, 1)).is_err());
        let mut newer = cast.clone();
        newer.changes = vec![([1, 2, 3], 0)];
        let updated = save(&p, &f, Some(&accepted), &newer, scene).unwrap();
        assert_eq!(updated.previous[0].cast, accepted.cast);
        assert!(save(&p, &f, Some(&accepted), &cast, scene).is_err());
        assert!(check_source(&p, &f, &accepted).is_err());
        let mut next = f.clone();
        next.slate.scene = "Autre scène".into();
        let mut other = load(&p, &location(&p, &next)).unwrap().unwrap();
        assert_eq!(other.cast, updated.cast);
        assert!(check_source(&p, &next, &other).is_ok());
        let mut restored = newer.clone();
        replace(&mut restored, &other.previous[0].cast).unwrap();
        assert_eq!(restored.changes, accepted.cast.changes);
        assert_eq!(revision(&p, &next).unwrap(), Some(2));
        other.previous[0].cast.changes = vec![([3, 2, 1], 1)];
        assert!(check_source(&p, &next, &other).is_err());
        next.slate.location = "Autre lieu".into();
        assert!(load(&p, &location(&p, &next)).unwrap().is_none());
    }
}
