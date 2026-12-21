//! Small editorial fields stay with the cut. Immutable drawing blobs survive undo and duplication.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(in crate::stage) struct Card {
    pub frame: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) beats: Vec<u32>,
    pub intent: String,
    pub line: String,
    pub gaze: String,
    pub continuity: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) reference: Option<super::renders::Source>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) candidate: Option<super::profiles::Take>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) accepted: Option<super::profiles::Take>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) pins: BTreeMap<u32, super::renders::Source>,
    pub drawings: [Option<[u8; 32]>; 2],
    approvals: [Option<[u8; 32]>; 2],
    flagged: bool,
}
impl Card {
    pub(super) fn split_at(&mut self, right: &mut Self, offset: u32) {
        right.beats.retain(|at| *at >= offset);
        for at in &mut right.beats {
            *at -= offset;
        }
        self.beats.retain(|at| *at < offset);
        for (before, after) in [
            (&mut self.candidate, &mut right.candidate),
            (&mut self.accepted, &mut right.accepted),
        ] {
            if let Some(take) = after
                && take.at >= offset
            {
                take.at -= offset;
                *before = None;
            } else {
                *after = None;
            }
        }
        if !self.pins.is_empty() {
            right.pins = self
                .pins
                .split_off(&offset)
                .into_iter()
                .map(|(at, v)| (at - offset, v))
                .collect();
            for side in [&mut *self, &mut *right] {
                if !side
                    .pins
                    .values()
                    .any(|v| Some(v) == side.reference.as_ref())
                {
                    side.reference = side.pins.values().next().cloned();
                }
            }
        }
        if self.frame >= offset {
            right.frame -= offset;
            self.frame = 0;
            self.drawings = [None; 2];
        } else {
            right.frame = 0;
            right.drawings = [None; 2];
        }
        self.revisit();
        right.revisit();
    }
    pub(super) fn new_translation(&mut self) {
        self.approvals = [None; 2];
        self.candidate = None;
        self.accepted = None;
        self.flagged = false;
    }
    pub(super) fn revisit(&mut self) {
        if self.approvals.iter().any(Option::is_some) {
            self.flagged = true;
        }
    }
    #[cfg(test)]
    pub(in crate::stage) fn has_reference(&self) -> bool {
        self.reference.is_some()
    }
    pub(in crate::stage) fn protects_performance(&self) -> bool {
        self.approvals.iter().any(Option::is_some) || self.accepted.is_some()
    }
    pub fn empty(&self) -> bool {
        self == &Self::default()
    }
    pub fn valid(&self) -> bool {
        self.reference
            .as_ref()
            .is_none_or(|s| s.validate().is_ok() && s.frames().is_none())
            && self
                .candidate
                .as_ref()
                .is_none_or(super::profiles::Take::valid)
            && self
                .accepted
                .as_ref()
                .is_none_or(super::profiles::Take::valid)
            && self.pins.len() <= 16
            && self
                .pins
                .iter()
                .all(|(at, src)| *at < MAX_LEN && src.validate().is_ok() && src.frames().is_none())
            && self.beats.len() <= 16
            && self.beats.iter().all(|&at| at < MAX_LEN)
            && self
                .beats
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == self.beats.len()
            && self.frame < MAX_LEN
            && [&self.intent, &self.line, &self.gaze, &self.continuity]
                .iter()
                .all(|v| v.len() <= 1024)
    }
}
impl Shot {
    pub fn poster(&self) -> u32 {
        self.card.frame.min(self.frames.saturating_sub(1))
    }
    fn slot(&self) -> usize {
        usize::from(self.camera.view.aspect < 1.)
    }
    pub fn drawing(&self) -> Option<[u8; 32]> {
        self.card.drawings[self.slot()]
    }
    fn stamp(&self, cast: &[u8; 32], start: u32) -> [u8; 32] {
        let visual = (
            self.id,
            self.poster(),
            start,
            cast,
            &self.camera,
            &self.end,
            &self.path,
            self.interpolation,
            self.tracking,
            self.composition,
            &self.source,
            self.trim,
            self.drawing(),
            self.arrow,
        );
        Sha256::digest(serde_json::to_vec(&visual).expect("validated shot")).into()
    }
    pub fn state(&self, cast: &[u8; 32], start: u32) -> &'static str {
        match self.card.approvals[self.slot()] {
            Some(id) if id == self.stamp(cast, start) && !self.card.flagged => "Validé",
            Some(_) => "À revoir",
            None if self.card.flagged => "À revoir",
            None => "Brouillon",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StrokeData {
    pub arrow: bool,
    pub points: Vec<[u16; 2]>,
}
type Drawing = Vec<StrokeData>;
fn blob(hash: [u8; 32]) -> String {
    format!(
        "dessin-{}.json",
        hash.iter().map(|b| format!("{b:02x}")).collect::<String>()
    )
}
pub(super) fn read(root: &Path, hash: [u8; 32]) -> R<Drawing> {
    let file = root.join(blob(hash));
    let err = "Dessin manquant ou modifié.";
    if !file
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= 128 * 1024)
        || crate::project::canonical(&file)? != file
    {
        return Err(err.into());
    }
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .map_err(|_| err)?
        .take(128 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| err)?;
    if bytes.len() > 128 * 1024 || Sha256::digest(&bytes)[..] != hash {
        return Err(err.into());
    }
    let strokes: Drawing = serde_json::from_slice(&bytes).map_err(|_| err)?;
    if strokes.len() > 128 || strokes.iter().any(|s| !(2..=512).contains(&s.points.len())) {
        return Err(err.into());
    }
    Ok(strokes)
}
fn save(root: &Path, ink: &Drawing) -> R<Option<[u8; 32]>> {
    if ink.is_empty() {
        return Ok(None);
    }
    let bytes = serde_json::to_vec(ink).map_err(|_| "Dessin invalide.")?;
    if bytes.len() > 128 * 1024 || ink.len() > 128 {
        return Err("Dessin trop chargé. Retire quelques traits.".into());
    }
    let hash: [u8; 32] = Sha256::digest(&bytes).into();
    let name = blob(hash);
    if !root
        .join(&name)
        .try_exists()
        .map_err(|_| "Dossier inaccessible.")?
    {
        crate::project::atomic(root, &name, &bytes)?;
    }
    read(root, hash)?;
    Ok(Some(hash))
}
#[derive(Default)]
pub(super) struct Desk {
    pub tool: usize,
    pub hide: bool,
    draft: Option<(u64, usize, StrokeData)>,
    cache: BTreeMap<[u8; 32], Option<Drawing>>,
    pub cast: Option<[u8; 32]>,
}
impl Desk {
    pub fn fingerprint(&mut self, cut: &Cut) -> [u8; 32] {
        *self.cast.get_or_insert_with(|| {
            Sha256::digest(serde_json::to_vec(&cut.cast).expect("validated cast")).into()
        })
    }
    pub fn paint(&mut self, root: &Path, p: &egui::Painter, r: Rect, s: &Shot) {
        if self.hide {
            return;
        }
        self.paint_committed(root, p, r, s);
        if let Some((id, slot, line)) = &self.draft
            && *id == s.id
            && *slot == s.slot()
        {
            paint_line(p, r, line)
        }
    }

    pub fn paint_committed(&mut self, root: &Path, p: &egui::Painter, r: Rect, s: &Shot) {
        if let Some(hash) = s.drawing() {
            if self.cache.len() >= 160 && !self.cache.contains_key(&hash) {
                self.cache.clear()
            }
            if let Some(paths) = self
                .cache
                .entry(hash)
                .or_insert_with(|| read(root, hash).ok())
            {
                for line in paths {
                    paint_line(p, r, line)
                }
            } else {
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    "Dessin indisponible",
                    FontId::monospace(13.),
                    WARN,
                );
            }
        }
    }
    pub fn fields(&mut self, ui: &mut Ui, s: &mut Shot, cut: &Cut, start: u32, local: u32) {
        board_view::beat_controls(ui, s, local);
        let key = self.fingerprint(cut);
        let slot = s.slot();
        ui.horizontal_wrapped(|ui| {
            ui.label(s.state(&key, start));
            if ui.small_button("Valider l’image").clicked() {
                s.card.flagged = false;
                s.card.approvals[slot] = Some(s.stamp(&key, start));
            }
            if ui.small_button("À revoir").clicked() {
                s.card.flagged = true;
            }
            if ui.small_button("Brouillon").clicked() {
                s.card.flagged = false;
                s.card.approvals[slot] = None;
            }
        });
        if ui
            .small_button(format!("Choisir l’image {local} pour la carte"))
            .clicked()
        {
            s.card.frame = local;
        }
        ui.collapsing("Intention et dialogue", |ui| {
            for (name, value) in [
                ("Intention", &mut s.card.intent),
                ("Dialogue", &mut s.card.line),
                ("Regard et direction", &mut s.card.gaze),
                ("Continuité", &mut s.card.continuity),
            ] {
                ui.label(name);
                ui.add(
                    egui::TextEdit::singleline(value)
                        .char_limit(240)
                        .desired_width(f32::INFINITY),
                );
            }
        });
    }
}
impl Board {
    pub fn sketch_tools(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Lecture libre", "Crayon", "Flèche", "Gomme"]
                .iter()
                .enumerate()
            {
                if ui.selectable_value(&mut self.desk.tool, i, *name).clicked() {
                    self.desk.draft = None;
                    if i != 0 {
                        self.pause();
                        self.desk.hide = false;
                    }
                }
            }
            ui.checkbox(&mut self.desk.hide, "Masquer les dessins");
        });
    }
    pub fn sketch(&mut self, ui: &Ui, r: Rect, response: &egui::Response, i: usize, root: &Path) {
        let s = &self.doc.cut.shots[i];
        self.desk.paint(root, &ui.painter_at(r), r, s);
        if self.playing.is_some()
            || self.desk.hide
            || self.desk.tool == 0
            || ui.input(|k| k.key_pressed(Key::Escape))
        {
            self.desk.draft = None;
            return;
        }
        let mut erase = None;
        if let Some(pt) = response.interact_pointer_pos().filter(|pt| r.contains(*pt)) {
            let unit = (pt - r.min) / r.size() * 65535.;
            let q = [unit.x as u16, unit.y as u16];
            if self.desk.tool == 3 {
                if response.clicked() {
                    erase = Some(pt)
                }
            } else if response.dragged() {
                let (_, _, d) = self.desk.draft.get_or_insert_with(|| {
                    (
                        s.id,
                        s.slot(),
                        StrokeData {
                            arrow: self.desk.tool == 2,
                            points: vec![],
                        },
                    )
                });
                if d.arrow && d.points.len() == 2 {
                    d.points[1] = q
                } else if d.points.len() < 512 && d.points.last() != Some(&q) {
                    d.points.push(q)
                }
                ui.ctx().request_repaint();
            }
        }
        if erase.is_none() && !response.drag_stopped() {
            return;
        }
        let draft = self.desk.draft.take();
        let mut ink = match s.drawing().map(|h| read(root, h)).transpose() {
            Ok(a) => a.unwrap_or_default(),
            Err(e) => {
                self.error(e);
                return;
            }
        };
        if let Some(pt) = erase {
            let at = |[x, y]: [u16; 2]| r.min + r.size() * vec2(x as f32, y as f32) / 65535.;
            let Some(j) = ink.iter().rposition(|d| {
                d.points.windows(2).any(|p| {
                    let a = at(p[0]);
                    let v = at(p[1]) - a;
                    (a + v * ((pt - a).dot(v) / v.length_sq().max(0.001)).clamp(0., 1.))
                        .distance(pt)
                        < 12.
                })
            }) else {
                return;
            };
            ink.remove(j);
        } else if let Some((id, slot, line)) = draft
            && s.id == id
            && s.slot() == slot
            && line.points.len() > 1
        {
            ink.push(line)
        } else {
            return;
        }
        let slot = s.slot();
        match save(root, &ink) {
            Ok(hash) => self.edit(false, |cut, _| {
                cut.shots[i].card.drawings[slot] = hash;
                Ok(())
            }),
            Err(e) => self.error(e),
        }
    }
}
pub(super) fn paint_line(p: &egui::Painter, r: Rect, line: &StrokeData) {
    let points = line
        .points
        .iter()
        .map(|[x, y]| r.min + r.size() * vec2(*x as f32, *y as f32) / 65535.)
        .collect::<Vec<_>>();
    if points.len() < 2 {
        return;
    }
    let pen = Stroke::new(2., GOLD);
    if line.arrow {
        p.arrow(points[0], points[points.len() - 1] - points[0], pen);
    } else {
        p.add(egui::Shape::line(points, pen));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approval_tracks_pixels_and_not_spelling() {
        let mut s = Shot::new(
            1,
            Camera {
                id: 1,
                name: "test".into(),
                view: View::default(),
                locked: false,
                revision: 1,
            },
        );
        s.card.approvals[0] = Some(s.stamp(&[0; 32], 0));
        s.action = "Correction".into();
        assert_eq!(s.state(&[0; 32], 0), "Validé");
        s.camera.view.fov += 1.;
        assert_eq!(s.state(&[0; 32], 0), "À revoir");
        s.camera.view.aspect = 9. / 16.;
        assert_eq!(s.state(&[0; 32], 0), "Brouillon");
    }
}
