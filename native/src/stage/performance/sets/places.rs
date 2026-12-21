//! Independent, immutable state candidates. Pins are not part of the six-entry rolling history.
use super::*;
#[path = "merging.rs"]
mod merging;
use merging::{Merge, reconcile};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
struct State {
    id: u64,
    name: String,
    event: String,
    scene: String,
    revision: u64,
    parent: Option<u64>,
    origin: [i32; 3],
    pinned: bool,
    cast: Cast,
}
#[derive(Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
struct Catalog {
    location: String,
    version: u8,
    entries: Vec<State>,
}

fn text(s: &str) -> bool {
    s.len() <= 160 && !s.chars().any(char::is_control)
}

impl Catalog {
    fn load(p: &Project, id: &str) -> R<Self> {
        Self::read_book(p, id, false)
    }
    fn read_book(p: &Project, id: &str, backup: bool) -> R<Self> {
        let suffix = if backup { "states.backup" } else { "states" };
        let file = p.root.join(format!("decor-{id}.{suffix}.json"));
        match file.symlink_metadata() {
            Err(e) if !backup && e.kind() == std::io::ErrorKind::NotFound => {
                if !matches!(p.root.join(format!("decor-{id}.states.backup.json")).symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
                {
                    return Err("Registre absent. Une copie de secours existe.".into());
                }
                return Ok(Self {
                    version: 1,
                    location: id.into(),
                    entries: vec![],
                });
            }
            Ok(meta) if meta.is_file() && meta.len() <= 8 << 20 && canonical(&file)? == file => {}
            _ => return Err("Registre des états inaccessible.".into()),
        }
        let book: Self = read(&file)?;
        book.check(id)?;
        Ok(book)
    }

    fn check(&self, id: &str) -> R<()> {
        if self.version != 1 || self.location != id || self.entries.len() > 64 {
            return Err("Registre incompatible ou limite de 64 états atteinte.".into());
        }
        for (i, s) in self.entries.iter().enumerate() {
            if s.id != i as u64 + 1
                || s.parent.is_some_and(|r| r == 0 || r >= s.id)
                || s.name.trim().is_empty()
                || ![&s.name, &s.event, &s.scene].iter().all(|v| text(v))
                || s.cast.items.iter().any(|v| v.actor() || v.link.is_some())
                || s.cast
                    .layers
                    .as_ref()
                    .is_some_and(|l| l.anchor.is_some() || !l.shots.is_empty())
            {
                return Err("État de lieu invalide.".into());
            }
            s.cast.validate()?;
        }
        Ok(())
    }
    fn check_current(&self, p: &Project, f: &Frame) -> R<()> {
        if location(p, f) != self.location || Self::load(p, &self.location)? != *self {
            return Err("Lieu modifié ailleurs. Relis le lieu.".into());
        }
        Ok(())
    }

    fn publish(
        &mut self,
        p: &Project,
        f: &Frame,
        board: &Board,
        edit: impl FnOnce(&mut Self),
    ) -> R<()> {
        let _lock = p.lock_for_edit()?;
        p.state()?;
        self.check_current(p, f)?;
        if Board::read_revision(p, &board.doc.scope)? != board.doc.revision {
            return Err("Scène modifiée ailleurs.".into());
        }
        let mut next = self.clone();
        edit(&mut next);
        next.check(&self.location)?;
        let bytes = serde_json::to_vec(&next).map_err(|_| "État illisible.")?;
        if bytes.len() > 8 << 20 {
            return Err("Les états de ce lieu dépassent 8 Mio.".into());
        }
        atomic(
            &p.root,
            &format!("decor-{}.states.json", self.location),
            &bytes,
        )?;
        *self = next;
        // Only mirror a committed head, never a candidate that failed publication.
        atomic(
            &p.root,
            &format!("decor-{}.states.backup.json", self.location),
            &bytes,
        )
        .map_err(|_| "État enregistré. Échec de la copie de secours, relis le lieu.")?;
        Ok(())
    }
}

fn free(cast: &Cast) -> Cast {
    let mut result = cast.clone();
    result.items.retain(|i| !i.actor() && i.link.is_none());
    if let Some(l) = &mut result.layers {
        l.shots.clear();
        l.prop_keys
            .retain(|(id, _)| result.items.iter().any(|item| item.id == *id));
        l.anchor = None;
    }
    result
}

fn imported(incoming: &Cast, local: &Cast, anchor: (String, u64), merge: Option<Merge>) -> Cast {
    let mut next = merging::keyed(incoming, "legacy");
    if let Some(m) = merge {
        m.apply(&mut next);
    }
    let layers = next.layers_mut();
    layers.anchor = Some(anchor);
    if let Some(l) = &local.layers {
        layers.shots = l.shots.clone();
    }
    next
}
struct Review {
    index: usize,
    preview: Preview,
    merge: Option<Merge>,
}
#[derive(Default)]
pub(super) struct Places {
    book: Option<Catalog>,
    name: String,
    event: String,
    selected: Option<usize>,
    message: String,
    review: Option<Review>,
    overview: String,
    recovering: bool,
}

impl Places {
    pub(super) fn reload(&mut self, p: &Project, f: &Frame) {
        self.review = None;
        self.selected = None;
        self.book = None;
        self.message.clear();
        self.recovering = false;
        let id = location(p, f);
        let result = Catalog::load(p, &id)
            .or_else(|e| {
                let backup = Catalog::read_book(p, &id, true).map_err(|_| e)?;
                self.recovering = true;
                Ok::<_, String>(backup)
            })
            .and_then(|book| {
                let state = p.state()?;
                let uses = state
                    .locations
                    .iter()
                    .chain(state.history.iter().map(|t| &t.plan))
                    .filter(|plan| location(p, &plan.frame) == id)
                    .map(|p| format!("{} · {}", p.frame.slate.episode, p.frame.slate.scene))
                    .collect::<BTreeSet<_>>();
                let last =
                    state.history.iter().rev().find(|t| {
                        location(p, &t.plan.frame) == id && t.result["plan_id"] == t.plan.id
                    });
                self.overview = format!(
                    "{} · {} · origine {:?}\n{} scènes référencées · dernière prise enregistrée {}",
                    f.dimension,
                    &id[..10],
                    f.preset
                        .filters
                        .as_ref()
                        .and_then(|v| v.origin)
                        .unwrap_or_default(),
                    uses.len(),
                    last.map_or("aucune".into(), |t| t
                        .plan
                        .id
                        .chars()
                        .take(12)
                        .collect::<String>())
                );
                self.book = Some(book);
                Ok(())
            });
        if let Err(e) = result {
            self.message = e;
        }
    }

    pub(super) fn ui(
        &mut self,
        ui: &mut egui::Ui,
        p: &Project,
        f: &Frame,
        board: &mut Board,
        origin: [i32; 3],
    ) {
        if self.book.is_none() && self.message.is_empty() {
            self.reload(p, f);
        }
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
        let Some(book) = &mut self.book else {
            return;
        };
        ui.weak(&self.overview);
        if self.recovering {
            ui.colored_label(crate::WARN,"Registre inaccessible. Copie de secours en lecture seule. La reprise reste privée dans cette scène.");
        }
        let anchor = board
            .doc
            .cut
            .cast
            .layers
            .as_ref()
            .and_then(|l| l.anchor.as_ref())
            .filter(|(id, _)| id == &book.location)
            .map(|(_, n)| *n);
        let base = book.entries.iter().position(|s| Some(s.id) == anchor);
        ui.strong(base.map_or("État privé de cette scène".into(), |i| {
            format!("Base · {} n°{}", book.entries[i].name, book.entries[i].id)
        }));
        if let Some(r) = &mut self.review {
            let state = &book.entries[r.index];
            let local = &board.doc.cut.cast;
            ui.label(format!(
                "{} · {} objets libres · {} cellules · {} plans concernés",
                state.name,
                state.cast.items.len(),
                state.cast.changes.len(),
                board.doc.cut.shots.len()
            ));
            r.preview.show(ui);
            let fresh = r.preview.unchanged(local);
            if !fresh {
                ui.colored_label(crate::WARN, "Scène modifiée. Recommence la comparaison.");
            }
            let mut ready = fresh;
            if let Some(merge) = &mut r.merge {
                ready &= merge.show(ui);
            }
            if ui.button("Annuler").clicked() {
                self.review = None;
                return;
            }
            if ui
                .add_enabled(ready, egui::Button::new("Appliquer à cette scène"))
                .clicked()
            {
                let mut incoming = imported(
                    &state.cast,
                    local,
                    (book.location.clone(), state.id),
                    r.merge.take(),
                );
                board.pause();
                let result = board.save(p).and_then(|_| {
                    board.edit_saved(p, |cut, _| {
                        if self.recovering {
                            if location(p, f) != book.location
                                || Catalog::load(p, &book.location).is_ok()
                                || Catalog::read_book(p, &book.location, true)? != *book
                            {
                                return Err("Copie ou registre modifié. Relis le lieu.".into());
                            }
                            incoming.layers_mut().anchor = None;
                        } else {
                            book.check_current(p, f)?;
                        }
                        replace(&mut cut.cast, &incoming)
                    })
                });
                self.message = result.err().unwrap_or_else(|| {
                    "État repris dans cette scène · Ctrl+Z pour annuler.".into()
                });
                self.review = None;
            }
            return;
        }

        if !self.recovering {
            ui.collapsing("Créer un état à partir de cette scène…",|ui|{
            ui.add(egui::TextEdit::singleline(&mut self.name).hint_text("Nom de l’état").char_limit(64));
            ui.add(egui::TextEdit::singleline(&mut self.event).hint_text("Événement facultatif").char_limit(64));
            ui.weak("Copie les calques Lieu et État et les objets libres. Les acteurs, accessoires attachés et plans restent privés.");
            if ui.add_enabled(!self.name.trim().is_empty(),egui::Button::new("Enregistrer un candidat")).clicked(){
                board.pause();
                let id=book.entries.len() as u64+1;
                let result=board.save(p).and_then(|_|book.publish(p,f,board,|next|next.entries.push(State{
                    id,name:self.name.trim().into(),event:self.event.trim().into(),scene:f.slate.scene.clone(),revision:board.doc.revision,
                    origin,cast:merging::keyed(&board.doc.cut.cast,&board.doc.scope),parent:anchor,pinned:false,
                })));
                match result{
                    Ok(())=>{self.selected=Some(id as usize-1);self.name.clear();self.event.clear();self.message="Candidat enregistré. Compare-le pour le reprendre.".into();}
                    Err(e)=>self.message=e
                }
            }
        });
        }
        if book.entries.is_empty() {
            return;
        }
        egui::ComboBox::from_id_salt("named-locations")
            .selected_text(self.selected.map_or("Choisir un état…".into(), |i| {
                format!("{} · {}", i + 1, book.entries[i].name)
            }))
            .show_ui(ui, |ui| {
                for (i, s) in book.entries.iter().enumerate().rev() {
                    ui.selectable_value(
                        &mut self.selected,
                        Some(i),
                        format!(
                            "{} · {} {}",
                            s.id,
                            s.name,
                            if s.pinned { "· épinglé" } else { "" }
                        ),
                    );
                }
            });
        let Some(index) = self.selected else {
            return;
        };
        let s = &book.entries[index];
        ui.label(format!(
            "{} · r{} · {}\nOrigine {:?} · {} objets · {} blocs",
            s.scene,
            s.revision,
            s.event,
            s.origin,
            s.cast.items.len(),
            s.cast.changes.len()
        ));
        if ui.button("Comparer et reprendre…").clicked() {
            board.pause();
            let local = &board.doc.cut.cast;
            self.review = Some(Review {
                index,
                preview: Preview::new(local, &s.cast),
                merge: None,
            });
        }
        if !self.recovering
            && let Some(base) = base
            && ui.button("Fusionner avec mes retouches…").clicked()
        {
            board.pause();
            let local = &board.doc.cut.cast;
            self.review = Some(Review {
                index,
                preview: Preview::new(local, &s.cast),
                merge: Some(reconcile(
                    &book.entries[base].cast,
                    &merging::keyed(local, &board.doc.scope),
                    &s.cast,
                )),
            });
        }
        if !self.recovering && !s.pinned && ui.button("Épingler cette version").clicked() {
            board.pause();
            self.message = board
                .save(p)
                .and_then(|_| book.publish(p, f, board, |next| next.entries[index].pinned = true))
                .err()
                .unwrap_or_else(|| "Version épinglée hors de l’historique tournant.".into());
        }
    }
}
fn choice(ui: &mut egui::Ui) -> Option<bool> {
    if ui.button("Conserver ici").clicked() {
        Some(true)
    } else if ui.button("Prendre la nouvelle version").clicked() {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinct_props_survive_reallocation_and_delete_edit_conflicts() {
        let base = merging::keyed(
            &Cast {
                next: 3,
                items: vec![Item::new(1, ACTORS, [0.; 3]), Item::new(2, ACTORS, [1.; 3])],
                ..Default::default()
            },
            "scene",
        );
        let mut local = Cast {
            next: 12,
            ..Default::default()
        };
        replace(&mut local, &base).unwrap();
        local.items[0].name = "Local".into();
        let mut incoming = base.clone();
        incoming.items[1].name = "Distant".into();
        let merged = reconcile(&base, &local, &incoming);
        let mut output = incoming.clone();
        merged.apply(&mut output);
        output.validate().unwrap();
        assert_eq!(output.items.len(), 2);
        for n in ["Local", "Distant"] {
            assert!(output.items.iter().any(|v| v.name == n));
        }
        incoming.items.remove(0);
        let mut merged = reconcile(&base, &local, &incoming);
        assert!(merged.has_prop_conflicts());
        merged.keep_local_prop();
        merged.apply(&mut output);
        assert_eq!(output.items.len(), 2);
    }
    #[test]
    fn merge_distinguishes_air_from_a_removed_override() {
        let base = Cast {
            changes: vec![([-1, 1, 1], 2), ([0, 1, 1], 1)],
            ..Default::default()
        };
        let mut local = base.clone();
        local.changes = vec![([-1, 1, 1], 0), ([0, 1, 1], 2)];
        let mut incoming = base.clone();
        incoming.changes = vec![([0, 1, 1], 1), ([1, 1, 1], 4)];
        let merged = reconcile(&base, &local, &incoming);
        assert_eq!(merged.cells[1].conflicts.len(), 1);
        assert_eq!(merged.cells[1].values[&[0, 1, 1]].0, 2);
        assert_eq!(merged.cells[1].values[&[1, 1, 1]].0, 4);
    }
}
