//! Explicit set snapshots shared by location. Changes stay private to the cut until accepted.
use super::*;
mod preview;
use crate::project::{Frame, Project, atomic, canonical, read};
use preview::Preview;
use sha2::{Digest, Sha256};
#[derive(Default)]
pub(super) struct Library {
    current: Option<Snapshot>,
    confirm: bool,
    preview: Option<Preview>,
    message: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    revision: u64,
    location: String,
    cast: Cast,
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
    let path = p.root.join(format!("decor-{id}.json"));
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() && m.len() <= 1024 * 1024 && canonical(&path)? == path => {}
        _ => return Err("Décor inaccessible.".into()),
    }
    let snapshot: Snapshot = read(&path)?;
    snapshot.cast.validate()?;
    if snapshot.location != id
        || snapshot.revision == 0
        || snapshot
            .cast
            .items
            .iter()
            .any(|i| i.actor() || i.link.is_some())
    {
        return Err("Décor incompatible.".into());
    }
    Ok(Some(snapshot))
}
pub(in crate::stage) fn revision(p: &Project, f: &Frame) -> R<Option<u64>> {
    Ok(load(p, &location(p, f))?.map(|s| s.revision))
}
fn save(p: &Project, f: &Frame, expected: u64, cast: &Cast) -> R<Snapshot> {
    if f.slate.location.trim().is_empty() {
        return Err("Nomme le lieu sur la carte avant de partager un décor.".into());
    }
    let id = location(p, f);
    let _lock = p.lock_for_edit()?;
    p.state()?;
    if load(p, &id)?.map_or(0, |s| s.revision) != expected {
        return Err("Décor modifié ailleurs. Relis le lieu.".into());
    }
    let mut cast = cast.clone();
    cast.items.retain(|i| !i.actor() && i.link.is_none());
    cast.validate()?;
    let snapshot = Snapshot {
        revision: expected.checked_add(1).ok_or("Limite de révisions.")?,
        location: id.clone(),
        cast,
    };
    let bytes = serde_json::to_vec(&snapshot).map_err(|_| "Décor invalide.")?;
    atomic(&p.root, &format!("decor-{id}.json"), &bytes)?;
    Ok(snapshot)
}
fn replace(cast: &mut Cast, incoming: &Cast) -> R<()> {
    cast.changes = incoming.changes.clone();
    cast.items.retain(|i| i.actor() || i.link.is_some());
    for item in &incoming.items {
        let mut copy = item.clone();
        copy.id = cast.next;
        cast.next += 1;
        cast.items.push(copy);
    }
    cast.validate()
}

fn check_source(p: &Project, frame: &Frame, s: &Snapshot) -> R<()> {
    if s.location == location(p, frame)
        && let Some(latest) = load(p, &s.location)?
        && latest.revision == s.revision
        && latest.cast == s.cast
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
        ui.weak("Le décor du lieu exclut les acteurs et leurs accessoires. Les autres scènes gardent leur copie.");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Relire le lieu").clicked() {
                match load(&self.project, &location(&self.project, &self.frame)) {
                    Ok(snapshot) => {
                        shelf.current = snapshot;
                        shelf.message = if shelf.current.is_some() {
                            "Décor disponible.".into()
                        } else {
                            "Aucun décor partagé.".into()
                        };
                    }
                    Err(e) => shelf.message = e,
                }
                shelf.confirm = false;
                shelf.preview = None;
            }
            if shelf.preview.is_none()
                && let Some(s) = &shelf.current
                && ui
                    .button("Reprendre le décor…")
                    .on_hover_text("Comparer les objets libres et les retouches du terrain")
                    .clicked()
            {
                self.board.pause();
                shelf.preview = Some(Preview::new(&self.board.doc.cut.cast, &s.cast));
                shelf.confirm = false;
                shelf.message.clear();
            }
        });
        if let Some(preview) = &mut shelf.preview
            && let Some(s) = &shelf.current
        {
            let cast = &self.board.doc.cut.cast;
            let free = cast
                .items
                .iter()
                .filter(|i| !i.actor() && i.link.is_none())
                .count();
            ui.colored_label(
                crate::WARN,
                format!(
                    "Objets libres {free} à {} · Blocs retouchés {} à {}",
                    s.cast.items.len(),
                    cast.changes.len(),
                    s.cast.changes.len()
                ),
            );
            let changed = preview.show(ui);
            ui.weak("Acteurs et accessoires attachés conservés. Ctrl+Z pour annuler.");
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
                    egui::Button::new("Confirmer le remplacement"),
                )
                .clicked()
            {
                let mut apply = || -> R<()> {
                    let _lock = self.project.lock_for_edit()?;
                    self.project.state()?;
                    check_source(&self.project, &self.frame, s)?;
                    let disk = crate::stage::story::Board::open(&self.project, &self.rig, None)?;
                    if disk.doc.revision != self.board.doc.revision
                        || disk.doc.scope != self.board.doc.scope
                    {
                        return Err("Scène modifiée ailleurs. Recharge avant de comparer.".into());
                    }
                    self.board
                        .edit(false, |cut, _| replace(&mut cut.cast, &s.cast));
                    Ok(())
                };
                shelf.message = apply().err().unwrap_or_default();
                shelf.preview = None;
            } else {
                return;
            }
        }
        if ui
            .button(if shelf.confirm {
                "Confirmer la nouvelle révision"
            } else {
                "Accepter pour ce lieu…"
            })
            .clicked()
        {
            if shelf.confirm {
                self.board.pause();
                if self.board.flush(&self.project) {
                    match save(&self.project, &self.frame, rev, &self.board.doc.cut.cast) {
                        Ok(snapshot) => {
                            shelf.current = Some(snapshot);
                            shelf.message = "Décor enregistré pour ce lieu.".into();
                        }
                        Err(e) => shelf.message = e,
                    }
                }
            }
            shelf.confirm = !shelf.confirm;
        }
        if shelf.confirm && ui.small_button("Annuler").clicked() {
            shelf.confirm = false;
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
        let accepted = save(&p, &f, 0, &cast).unwrap();
        assert_eq!(accepted.cast.items.len(), 4);
        assert!(save(&p, &f, 0, &cast).is_err());
        assert!(check_source(&p, &f, &accepted).is_ok());
        save(&p, &f, 1, &cast).unwrap();
        assert!(check_source(&p, &f, &accepted).is_err());
        let mut next = f.clone();
        next.slate.scene = "Autre scène".into();
        assert_eq!(
            load(&p, &location(&p, &next)).unwrap().unwrap().cast,
            accepted.cast
        );
        next.slate.location = "Autre lieu".into();
        assert!(load(&p, &location(&p, &next)).unwrap().is_none());
    }
}
