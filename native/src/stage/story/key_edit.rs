use super::*;
use crate::stage::performance::Keyframe;
#[derive(Default)]
pub(super) struct Selection {
    pub(super) actor: Option<u64>,
    clip: Option<(u64, Vec<Keyframe>)>,
    drag: Option<(u64, u32, Vec<Keyframe>)>,
    offset: i32,
}
impl Board {
    fn batch_keys(&self, id: u64, at: u32) -> Vec<Keyframe> {
        let [a, b] = self
            .doc
            .pos
            .range
            .filter(|[l, r]| (*l..*r).contains(&at))
            .unwrap_or([at, at + 1]);
        self.doc
            .cut
            .cast
            .items
            .iter()
            .filter(|s| s.id == id)
            .flat_map(|s| &s.keys)
            .filter(|k| k.at > 0 && (a..b).contains(&k.at))
            .cloned()
            .collect()
    }
    fn shift_batch(&mut self, id: u64, keys: Vec<Keyframe>, delta: i32, copy: bool) {
        self.edit(false, |cut, pos| {
            let total = cut.duration();
            retime::check_links(cut, &std::collections::BTreeSet::from([id]))?;
            let item = cut
                .cast
                .items
                .iter_mut()
                .find(|s| s.id == id)
                .ok_or("Acteur introuvable.")?;
            item.move_keys(&keys, delta, copy, total)?;
            pos.head = keys[0]
                .at
                .checked_add_signed(delta)
                .ok_or("Image hors montage.")?;
            Ok(())
        });
        self.recenter = true;
    }
    pub fn key_panel(&mut self, ui: &mut Ui, total: u32) {
        let t = self.doc.pos.head;
        ui.menu_button("Clés", |ui| {
            if ui.button("Recaler plusieurs acteurs…").clicked() {
                self.begin_retime(retime::Change::Keys);
                ui.close();
                return;
            }
            let mut stops = std::collections::BTreeSet::from([0, total - 1]);
            for (i, s) in self.doc.cut.shots.iter().enumerate() {
                let a = self.doc.cut.start(i);
                stops.insert(a);
                stops.extend(s.cues.iter().map(|c| c.absolute(a)).filter(|n| *n < total));
            }
            stops.extend(
                self.doc
                    .cut
                    .marks
                    .iter()
                    .map(|m| m.at)
                    .filter(|n| *n < total),
            );
            if let Some((i, local)) = self.current() {
                ui.monospace(format!(
                    "Scène {t} · Plan {} · i{local}",
                    self.doc.cut.shots[i].id
                ));
            }
            for item in self.doc.cut.cast.items.iter().filter(|s| s.actor()) {
                ui.selectable_value(&mut self.key_edit.actor, Some(item.id), &item.name);
            }
            let mut chosen = None;
            if let Some(id) = self.key_edit.actor
                && let Some(item) = self.doc.cut.cast.items.iter().find(|s| s.id == id)
            {
                stops.extend(item.keys.iter().map(|k| k.at).filter(|k| *k < total));
                if let Some(k) = item.keys.iter().rev().find(|k| k.at <= t) {
                    ui.monospace(format!("Clip · i{} avant vitesse", k.phase(t)));
                }
                let keys = self.batch_keys(id, t);
                ui.label(format!(
                    "{} clés · Entrée / Sortie ou image courante",
                    keys.len()
                ));
                ui.weak("Maj + glisser sur la piste · Alt sans aimantation · Échap annule");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut self.key_edit.offset)
                            .range(-14400..=14400)
                            .suffix(" i"),
                    );
                    if ui
                        .add_enabled(!keys.is_empty(), Button::new("Décaler"))
                        .clicked()
                    {
                        chosen = Some((id, keys.clone(), self.key_edit.offset, false));
                    }
                    if ui
                        .add_enabled(!keys.is_empty(), Button::new("Copier"))
                        .clicked()
                    {
                        self.key_edit.clip = Some((id, keys));
                    }
                });
                if let Some((owner, copied)) = &self.key_edit.clip
                    && *owner == id
                    && ui.button("Coller à la tête").clicked()
                {
                    chosen = Some((id, copied.clone(), t as i32 - copied[0].at as i32, true));
                }
            }
            ui.horizontal(|ui| {
                for (name, target) in [
                    ("← Clé / contact", stops.range(..t).next_back()),
                    ("Clé / contact →", stops.range(t + 1..).next()),
                ] {
                    if let Some(v) = target
                        && ui.button(name).clicked()
                    {
                        self.seek(*v);
                        self.recenter = true;
                    }
                }
            });
            if let Some((id, k, d, c)) = chosen {
                self.shift_batch(id, k, d, c);
                ui.close();
            }
        });
    }
    pub fn key_drag(
        &mut self,
        ui: &Ui,
        r: &egui::Response,
        y: f32,
        time: &impl Fn(egui::Pos2) -> u32,
    ) -> bool {
        if r.drag_started()
            && ui.input(|i| i.modifiers.shift)
            && let Some(p) = ui.input(|i| i.pointer.press_origin())
            && p.y >= y + 68.
        {
            let row = ((p.y - y - 68.) / super::timeline::LANE) as usize;
            if let Some(item) = self
                .doc
                .cut
                .cast
                .items
                .iter()
                .filter(|s| s.actor())
                .nth(row)
            {
                let total = self.doc.cut.duration();
                let cursor = time(p);
                let at = item
                    .keys
                    .iter()
                    .filter(|k| {
                        k.at > 0
                            && k.at < total
                            && (r.rect.left() + r.rect.width() * k.at as f32 / total as f32 - p.x)
                                .abs()
                                <= 6.
                    })
                    .min_by_key(|k| k.at.abs_diff(cursor))
                    .map_or(cursor, |k| k.at);
                let keys = self.batch_keys(item.id, at);
                self.key_edit.actor = Some(item.id);
                self.key_edit.drag = Some((item.id, at, keys));
            }
        }
        let Some((id, at, keys)) = &self.key_edit.drag else {
            return false;
        };
        if ui.input(|k| k.key_pressed(Key::Escape)) || (!r.dragged() && !r.drag_stopped()) {
            self.key_edit.drag = None;
            return true;
        }
        let Some(p) = r.interact_pointer_pos() else {
            self.key_edit.drag = None;
            return true;
        };
        let mut t = time(p);
        if !ui.input(|i| i.modifiers.alt)
            && let Some(v) = self
                .doc
                .cut
                .marks
                .iter()
                .map(|m| m.at)
                .chain(self.doc.cut.shots.iter().enumerate().flat_map(|(i, s)| {
                    let a = self.doc.cut.start(i);
                    std::iter::once(a).chain(s.cues.iter().map(move |c| c.absolute(a)))
                }))
                .min_by_key(|v| v.abs_diff(t))
                .filter(|v| v.abs_diff(t) <= 2)
        {
            t = v
        }
        let delta = t as i32 - *at as i32;
        let cut = &self.doc.cut;
        let problem = (|| -> R<()> {
            retime::check_links(cut, &std::collections::BTreeSet::from([*id]))?;
            let item = cut
                .cast
                .items
                .iter()
                .find(|a| a.id == *id)
                .ok_or("Acteur absent.")?;
            if keys.is_empty() {
                return Err("Choisis une clé après l’image zéro.".into());
            }
            let total = cut.duration();
            for key in keys {
                let target = key
                    .at
                    .checked_add_signed(delta)
                    .filter(|v| *v < total)
                    .ok_or("Clé hors montage.")?;
                if item.keys.binary_search_by_key(&target, |k| k.at).is_ok()
                    && keys.binary_search_by_key(&target, |k| k.at).is_err()
                {
                    return Err(format!("Clé déjà présente à l’image {target}."));
                }
            }
            Ok(())
        })()
        .err();
        let mut details = format!("i{t} · {delta:+} · {} clé(s)", keys.len());
        if let Some((i, local)) = cut.locate(t) {
            let shot = &cut.shots[i];
            if local == 0 && i > 0 {
                details.push_str(&format!(" · P{:02} → P{:02}", cut.shots[i - 1].id, shot.id));
            } else {
                details.push_str(&format!(" · P{:02} +{local}", shot.id));
            }
        }
        let mut sounds = 0;
        let mut start = 0;
        for shot in &cut.shots {
            sounds += shot
                .cues
                .iter()
                .filter(|c| c.absolute(start) == t && self.audible(c.track as usize))
                .count();
            start += shot.frames;
        }
        if sounds != 0 {
            details.push_str(&format!(" · {sounds} son(s)"));
        }
        if cut.marks.iter().any(|m| m.at == t) {
            details.push_str(" · repère");
        }
        if let Some(error) = &problem {
            details.push_str(&format!("\n{error}"));
        }
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            r.id.with("key-drag"),
        ));
        let color = if problem.is_some() { WARN } else { GOLD };
        let screen = ui.ctx().content_rect().shrink(6.);
        let galley = painter.layout(
            details,
            FontId::monospace(13.),
            color,
            screen.width().clamp(50., 460.),
        );
        let size = galley.size();
        let pos = pos2(
            (p.x - size.x * 0.5).clamp(screen.left(), (screen.right() - size.x).max(screen.left())),
            (p.y - size.y - 20.).max(screen.top()),
        );
        painter.rect_filled(
            Rect::from_min_size(pos, size).expand(4.),
            3.,
            C::from_rgb(18, 23, 31),
        );
        painter.galley(pos, galley, color);
        if r.drag_stopped()
            && let Some((id, _, keys)) = self.key_edit.drag.take()
        {
            if let Some(error) = problem {
                self.error(error);
            } else if delta != 0 {
                self.shift_batch(id, keys, delta, false);
            }
        }
        true
    }
}
#[test]
fn shift_contact_or_delay_only_the_actor() {
    let mut cast = crate::stage::performance::tests::valley();
    let item = &mut cast.items[0];
    let mut k = item.keys[0].clone();
    k.at = 168;
    item.keys = vec![item.keys[0].clone(), k.clone()];
    let initial = item.keys.clone();
    assert!(
        item.move_keys(&[k.clone(), k.clone()], 4, false, 432)
            .is_err()
    );
    assert_eq!(item.keys, initial);
    item.move_keys(&[k], 4, false, 432).unwrap();
    assert_eq!(item.keys[1].at, 172);
}
