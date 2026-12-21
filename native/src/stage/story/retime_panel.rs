//! Selection and impact report for one atomic timing decision.
use super::*;

impl Board {
    pub(in crate::stage::story) fn timing_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut review) = self.retiming.take() else {
            return;
        };
        let stale =
            self.doc.cut != review.original || self.doc.pos != review.position || self.conflict;
        let mut close = false;
        let mut apply = false;
        let result = egui::Modal::new(egui::Id::unique("selective-timing")).show(ctx, |ui| {
            let room = ctx.content_rect().size();
            ui.set_width((room.x - 64.).clamp(215., 690.));
            if stale {
                ui.colored_label(WARN, "Montage modifié. Relance le recalage.");
                close = ui.button("Fermer").clicked();
                return;
            }
            ui.heading(match review.plan.change {
                Change::Roll { .. } => "Coupe et jeu",
                Change::Duration { .. } => "Durée et jeu",
                Change::Move { .. } => "Ordre des plans et jeu",
                Change::Keys => "Recaler les clés",
            });
            egui::ScrollArea::vertical()
                .id_salt("timing-impacts")
                .max_height((room.y - 205.).max(95.))
                .show(ui, |ui| {
                    review.settings(ui);
                    if review
                        .cached
                        .as_ref()
                        .is_none_or(|(p, _)| p != &review.plan)
                    {
                        review.cached =
                            Some((review.plan.clone(), self.timing_preview(&review.plan)));
                    }
                    if let Some((_, Ok((next, pos)))) = &review.cached {
                        self.timing_report(ui, &review.plan, next, pos);
                    }
                });
            ui.separator();
            let ready = matches!(review.cached, Some((_, Ok(_))));
            if let Some((_, Err(message))) = &review.cached {
                ui.colored_label(WARN, message);
            }
            ui.horizontal_wrapped(|ui| {
                let title = if review.plan.actors.is_empty() {
                    "Garder les clés à leur image"
                } else {
                    "Appliquer le recalage"
                };
                apply = ui
                    .add_enabled(ready, Button::new(title))
                    .on_hover_text("Un seul Ctrl+Z restaure les plans et toutes les clés.")
                    .clicked();
                close = ui.button("Annuler").clicked();
            });
        });
        if apply && !stale {
            if let Some((plan, Ok(expected))) = review.cached
                && let Err(error) = self.apply_timing(&plan, &expected)
            {
                self.error(error);
            }
        } else if !close && !result.should_close() {
            self.retiming = Some(review);
        }
    }

    fn timing_report(&self, ui: &mut Ui, plan: &Plan, next: &Cut, pos: &Position) {
        let old = &self.doc.cut;
        let end = next.duration();
        ui.separator();
        ui.strong(format!("Scène · {} → {end} images", old.duration()));
        if self.doc.pos.range.is_some() && pos.range.is_none() {
            ui.colored_label(
                WARN,
                "La plage de lecture dépasse la nouvelle fin. Elle sera retirée.",
            );
        }
        let mut rows = Vec::new();
        let mut media = Vec::new();
        let mut fixed = Vec::new();
        let mut clipped = Vec::new();
        let mut unknown = 0;
        let mut start = 0;
        for s in &old.shots {
            let Ok(j) = next.shot_index(s.id) else {
                continue;
            };
            let new = next.start(j);
            let shot = &next.shots[j];
            if start != new || s.frames != shot.frames {
                rows.push(format!(
                    "P{:02} · [{}–{}[ → [{}–{}[",
                    s.id,
                    start,
                    start + s.frames,
                    new,
                    new + shot.frames
                ));
                if s.poster() != shot.poster() {
                    rows.push(format!(
                        "Carte P{:02} · image locale {} → {}",
                        s.id,
                        s.poster(),
                        shot.poster()
                    ));
                }
            }
            if s.has_source()
                && (start != new || s.frames != shot.frames || !plan.actors.is_empty())
            {
                media.push(
                    if s.source
                        .as_ref()
                        .and_then(renders::Source::frames)
                        .is_some()
                    {
                        format!(
                            "P{:02} · PNG [{}–{}[ → [{}–{}[",
                            s.id,
                            s.trim,
                            s.trim + s.frames,
                            shot.trim,
                            shot.trim + shot.frames
                        )
                    } else {
                        format!("P{:02} · image tenue", s.id)
                    },
                );
            }
            for cue in &s.cues {
                let a = cue.absolute(start);
                let b = cue.absolute(new);
                if cue.locked {
                    fixed.push(format!("{} · i{b}", cue.label));
                } else if a != b {
                    media.push(format!("{} · i{a} → i{b}", cue.label));
                }
                if !cue.file.is_empty() {
                    match self.mix.peaks.get(&cue.file) {
                        Some(Some(peaks)) if b.saturating_add(peaks.len() as u32) > end => {
                            clipped.push(format!("{} · fin du WAV après i{}", cue.label, end - 1))
                        }
                        Some(None) => {
                            clipped.push(format!("{} · WAV absent ou invalide", cue.label))
                        }
                        None => unknown += 1,
                        _ => {}
                    }
                }
            }
            start += s.frames;
        }
        for row in rows {
            ui.monospace(row);
        }
        if !fixed.is_empty() {
            ui.collapsing(format!("Sons fixes · {}", fixed.len()), |ui| {
                for row in fixed {
                    ui.label(row);
                }
            });
        }
        if !media.is_empty() {
            ui.collapsing(format!("Médias à relire · {}", media.len()), |ui| {
                for row in media {
                    ui.label(row);
                }
                ui.weak("Les fichiers restent inchangés. Vérifie les rendus liés.");
            });
        }
        if unknown > 0 {
            ui.weak(format!("{unknown} durée(s) WAV non vérifiée(s). Actualise les formes d’onde dans Mix témoin."));
        }
        for row in clipped {
            ui.colored_label(WARN, row);
        }
        for (before, after) in old
            .cast
            .items
            .iter()
            .zip(&next.cast.items)
            .filter(|(a, _)| a.actor())
        {
            if plan.actors.contains(&before.id) {
                let added = after.keys.len().saturating_sub(before.keys.len());
                if added != 0 {
                    ui.label(format!(
                        "{} · {added} clé(s) de raccord ajoutée(s)",
                        after.name
                    ));
                }
            }
            let outside = after
                .keys
                .iter()
                .filter(|k| k.at >= end && k.at < old.duration())
                .map(|k| k.at.to_string())
                .collect::<Vec<_>>();
            if !outside.is_empty() {
                ui.colored_label(
                    WARN,
                    format!(
                        "{} · clés conservées hors lecture · {}",
                        after.name,
                        outside.join(", ")
                    ),
                );
            }
        }
    }
}

impl Review {
    fn settings(&mut self, ui: &mut Ui) {
        let cut = &self.original;
        let plan = &mut self.plan;
        let total = cut.duration();
        let exchange = matches!(plan.change, Change::Move { .. });
        match plan.change {
            Change::Roll { right, delta } => {
                if let Ok(i) = cut.shot_index(right) {
                    let at = cut.start(i);
                    ui.strong(format!(
                        "P{:02} / P{right:02} · coupe {at} → {} ({delta:+} i)",
                        cut.shots[i - 1].id,
                        at.saturating_add_signed(delta)
                    ));
                }
            }
            Change::Duration { shot, frames } => {
                if let Ok(i) = cut.shot_index(shot) {
                    let old = cut.shots[i].frames;
                    let end = total - old + frames;
                    ui.label(format!(
                        "P{shot:02} · {old} → {frames} images · fin de scène {end} exclue"
                    ));
                    for cue in &cut.shots[i].cues {
                        if !cue.locked && cue.at >= frames {
                            ui.colored_label(
                                WARN,
                                format!("Hors plan · {} à +{} i", cue.label, cue.at),
                            );
                        }
                    }
                    for cue in cut
                        .shots
                        .iter()
                        .flat_map(|s| &s.cues)
                        .filter(|c| c.locked && c.at >= end)
                    {
                        ui.colored_label(
                            WARN,
                            format!("Hors scène · {} à i{} (fixe)", cue.label, cue.at),
                        );
                    }
                    for mark in cut.marks.iter().filter(|m| m.at >= end) {
                        ui.colored_label(
                            WARN,
                            format!("Hors scène · {} à i{}", mark.name, mark.at),
                        );
                    }
                    if end < total && ui.small_button("Seulement les clés hors lecture").clicked()
                    {
                        plan.span = [end, total];
                    }
                }
            }
            Change::Move { shot, to } => {
                ui.label(format!("P{shot:02} prend la position de P{to:02}. Les acteurs cochés suivent leurs plans."));
                ui.weak("Les clés de raccord préservent les poses et la phase des gestes.");
            }
            Change::Keys => {}
        }
        if !exchange {
            ui.horizontal_wrapped(|ui| {
                ui.label("Scène · de");
                ui.add(egui::DragValue::new(&mut plan.span[0]).range(0..=total - 1));
                ui.label("à");
                let mut last = (plan.span[1] - 1).max(plan.span[0]);
                ui.add(
                    egui::DragValue::new(&mut last)
                        .range(plan.span[0]..=total - 1)
                        .suffix(" inclus"),
                );
                plan.span[1] = last + 1;
                ui.label("Décalage");
                ui.add(
                    egui::DragValue::new(&mut plan.offset)
                        .range(-(total as i32)..=MAX_LEN.max(total) as i32)
                        .suffix(" i"),
                );
            });
            ui.horizontal_wrapped(|ui| {
                if let Some(range) = self.position.range
                    && ui.small_button("Entrée / sortie").clicked()
                {
                    plan.span = range;
                }
                if ui.small_button("Image courante").clicked() {
                    plan.span = [self.position.head, self.position.head + 1];
                }
                if ui.small_button("Valeurs initiales").clicked()
                    && let Ok(reset) = Plan::new(cut, &self.position, plan.change)
                {
                    plan.span = reset.span;
                    plan.offset = reset.offset;
                }
            });
            ui.weak("La clé initiale reste fixe. Chaque clé déplacée conserve la phase du clip avant vitesse.");
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong("Acteurs à recaler");
            if ui.small_button("Aucun").clicked() {
                plan.actors.clear();
            }
        });
        let [a, b] = plan.span;
        for actor in cut.cast.items.iter().filter(|item| item.actor()) {
            let info = actor.context(a);
            let keys = actor
                .keys
                .iter()
                .filter(|k| (exchange || k.at > 0) && (a..b).contains(&k.at))
                .collect::<Vec<_>>();
            let mut selected = plan.actors.contains(&actor.id);
            let mobile = exchange || !keys.is_empty();
            let state = if info.locked { " · verrouillé" } else { "" };
            if ui
                .add_enabled(
                    selected || (mobile && !info.locked),
                    egui::Checkbox::new(
                        &mut selected,
                        format!("{} · {} clé(s){state}", actor.name, keys.len()),
                    ),
                )
                .changed()
            {
                if selected {
                    plan.actors.insert(actor.id);
                } else {
                    plan.actors.remove(&actor.id);
                }
            }
            if !selected {
                continue;
            }
            ui.indent(("timing-deps", actor.id), |ui| {
                for dep in cut
                    .cast
                    .items
                    .iter()
                    .filter(|i| !i.actor() && i.context(0).parent == Some(actor.id))
                {
                    ui.label(format!("Accessoire lié · {}", dep.name));
                }
                let targets = cut
                    .shots
                    .iter()
                    .filter(|s| {
                        s.tracking.is_some_and(|t| t.actor == actor.id)
                            || s.composition.is_some_and(|c| c.second == Some(actor.id))
                    })
                    .map(|s| format!("P{:02}", s.id))
                    .collect::<Vec<_>>();
                if !targets.is_empty() {
                    ui.label(format!("Caméra en suivi · {}", targets.join(", ")));
                }
                for key in keys {
                    let at = key.at;
                    let dest = if let Change::Move { shot, to } = plan.change {
                        let i = cut.shot_index(shot).unwrap();
                        let j = cut.shot_index(to).unwrap();
                        let split = cut.start(if i < j { i + 1 } else { i });
                        if at < split {
                            at + (b - split)
                        } else {
                            at - (split - a)
                        }
                    } else {
                        at.saturating_add_signed(plan.offset)
                    };
                    ui.monospace(format!(
                        "i{at} → i{dest} · {} · clip i{}",
                        actor.label(key),
                        key.phase(at)
                    ));
                }
            });
        }
        if plan.actors.is_empty() {
            ui.weak("Sans sélection, toutes les clés restent à leur image de scène.");
        }
    }
}
