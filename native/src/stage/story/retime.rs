//! Preview explicit actor links on a private copy. Scene clocks are the default.
use super::*;
use std::collections::BTreeSet;

#[path = "retime_panel.rs"]
mod panel;
#[cfg(test)]
#[path = "retime_tests.rs"]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Roll { right: u64, delta: i32 },
    Duration { shot: u64, frames: u32 },
    Move { shot: u64, to: u64 },
    Keys,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Plan {
    change: Change,
    actors: BTreeSet<u64>,
    // Always a scene interval, inclusive start and exclusive end.
    span: [u32; 2],
    offset: i32,
}

pub(super) struct Review {
    plan: Plan,
    original: Cut,
    position: Position,
    cached: Option<(Plan, R<(Cut, Position)>)>,
}

pub(super) fn check_links(cut: &Cut, actors: &BTreeSet<u64>) -> R<()> {
    for id in actors {
        let actor = cut
            .cast
            .items
            .iter()
            .find(|a| a.id == *id && a.actor())
            .ok_or("Acteur absent.")?;
        if actor.context(0).locked {
            return Err(format!("{} est verrouillé.", actor.name));
        }
    }
    for item in cut.cast.items.iter().filter(|a| !a.actor()) {
        if item.has_handoffs() && actors.iter().any(|id| item.ever_held_by(*id)) {
            return Err(
                "Cet acteur intervient dans un contact d’accessoire. Déplace la coupe seule."
                    .into(),
            );
        }
        let info = item.context(0);
        if info.locked && info.parent.is_some_and(|id| actors.contains(&id)) {
            return Err(format!("Accessoire lié verrouillé · {}", info.name));
        }
    }
    Ok(())
}

impl Plan {
    fn new(cut: &Cut, pos: &Position, change: Change) -> R<Self> {
        let total = cut.duration();
        if total == 0 {
            return Err("Séquence vide.".into());
        }
        let (span, offset) = match change {
            Change::Roll { right, delta } => {
                let i = cut.shot_index(right)?;
                cut.rolled_pair(i, delta)?;
                let at = cut.start(i);
                ([at, at + 1], delta)
            }
            Change::Duration { shot, frames } => {
                let i = cut.shot_index(shot)?;
                let old = cut.shots[i].frames;
                if !(1..=MAX_LEN).contains(&frames) || frames == old {
                    return Err("Durée invalide ou inchangée.".into());
                }
                let at = cut.start(i) + old.min(frames);
                ([at.min(total - 1), total], frames as i32 - old as i32)
            }
            Change::Move { shot, to } => {
                let i = cut.shot_index(shot)?;
                let j = cut.shot_index(to)?;
                if i == j {
                    return Err("Même destination.".into());
                }
                ([cut.start(i.min(j)), cut.start(i.max(j) + 1)], 0)
            }
            Change::Keys => {
                let head = pos.head.min(total - 1);
                (
                    pos.range
                        .filter(|[a, b]| (*a..*b).contains(&head))
                        .unwrap_or([head, head + 1]),
                    0,
                )
            }
        };
        Ok(Self {
            change,
            actors: BTreeSet::new(),
            span,
            offset,
        })
    }
    fn shift(&self, cut: &mut Cut) -> R<()> {
        let total = cut.duration();
        let [a, b] = self.span;
        if self.actors.is_empty() {
            return if self.change == Change::Keys {
                Err("Choisis un acteur.".into())
            } else {
                Ok(())
            };
        }
        if self.offset == 0 || a >= b {
            return Err("Choisis une plage et un décalage non nul.".into());
        }
        for item in cut
            .cast
            .items
            .iter_mut()
            .filter(|a| self.actors.contains(&a.id))
        {
            let keys = item
                .keys
                .iter()
                .filter(|k| k.at != 0 && (a..b).contains(&k.at))
                .cloned()
                .collect::<Vec<_>>();
            if keys.is_empty() {
                return Err(format!(
                    "{} · aucune clé mobile dans cette plage.",
                    item.name
                ));
            }
            item.move_keys(&keys, self.offset, false, total)
                .map_err(|why| format!("{} · {why}", item.name))?;
        }
        Ok(())
    }

    // Only called by Board::prepare_edit on a detached cut and position.
    fn stage(&self, cut: &mut Cut, pos: &mut Position) -> R<()> {
        check_links(cut, &self.actors)?;
        if self.span[1] > cut.duration() {
            return Err("Plage périmée.".into());
        }
        match self.change {
            Change::Roll { right, delta } => {
                let i = cut.shot_index(right)?;
                cut.roll(i, delta)?;
                pos.head = cut.start(i);
            }
            Change::Duration { shot, frames } => {
                let i = cut.shot_index(shot)?;
                cut.shots[i].frames = frames;
                cut.shots[i].validate()?;
                let start = cut.start(i);
                pos.head = start + pos.head.saturating_sub(start).min(frames - 1);
            }
            Change::Move { shot, to } => {
                let i = cut.shot_index(shot)?;
                let j = cut.shot_index(to)?;
                if !self.actors.is_empty() {
                    let first = cut.start(i.min(j));
                    let split = cut.start(if i < j { i + 1 } else { i });
                    let end = cut.start(i.max(j) + 1);
                    // Reuse the sampled transposition, keeping unselected tracks byte-identical.
                    let mut subset = crate::stage::performance::Cast::default();
                    subset.items = cut
                        .cast
                        .items
                        .iter()
                        .filter(|a| self.actors.contains(&a.id))
                        .cloned()
                        .collect();
                    subset.move_performance(first, split, end, cut.total())?;
                    for actor in subset.items {
                        let dst = cut
                            .cast
                            .items
                            .iter_mut()
                            .find(|a| a.id == actor.id)
                            .ok_or("Acteur absent.")?;
                        dst.keys = actor.keys;
                    }
                }
                let local = pos
                    .head
                    .saturating_sub(cut.start(i))
                    .min(cut.shots[i].frames - 1);
                let moved = cut.shots.remove(i);
                cut.shots.insert(j, moved);
                pos.head = cut.start(j) + local;
                return Ok(());
            }
            Change::Keys => {}
        }
        self.shift(cut)?;
        if self.change == Change::Keys {
            pos.head = self.span[0].saturating_add_signed(self.offset);
        }
        Ok(())
    }
}

impl Board {
    pub(super) fn begin_retime(&mut self, change: Change) {
        if self.shot_dialog_open() {
            return;
        }
        self.pause();
        match Plan::new(&self.doc.cut, &self.doc.pos, change) {
            Ok(plan) => {
                self.retiming = Some(Box::new(Review {
                    plan,
                    original: self.doc.cut.clone(),
                    position: self.doc.pos.clone(),
                    cached: None,
                }))
            }
            Err(e) => self.error(e),
        }
    }

    fn timing_preview(&self, plan: &Plan) -> R<(Cut, Position)> {
        if self.conflict || self.playing.is_some() {
            return Err("Arrête la lecture et résous le conflit de sauvegarde.".into());
        }
        self.prepare_edit(|cut, pos| plan.stage(cut, pos))?
            .ok_or_else(|| "Aucun changement.".into())
    }

    fn apply_timing(&mut self, plan: &Plan, expected: &(Cut, Position)) -> R<()> {
        let next = self.timing_preview(plan)?;
        if &next != expected {
            return Err("Le montage a changé. Relance la comparaison.".into());
        }
        self.cut = match plan.change {
            Change::Roll { right, .. } => Some(next.0.shot_index(right)?),
            _ => None,
        };
        self.accept_edit(false, next.0, next.1);
        self.recenter = true;
        self.touch();
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::stage) fn rehearse_timing(
        &mut self,
        right_id: u64,
        delta: i32,
        actor: u64,
    ) -> Result<(), String> {
        let mut plan = Plan::new(
            &self.doc.cut,
            &self.doc.pos,
            Change::Roll {
                right: right_id,
                delta,
            },
        )?;
        plan.actors.insert(actor);
        let preview = self.timing_preview(&plan)?;
        self.apply_timing(&plan, &preview)
    }
}
