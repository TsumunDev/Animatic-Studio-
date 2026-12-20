//! Integer-frame edit decisions. Every interval includes its start and excludes its end.
use super::{Camera, R, View, renders::Source};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(in crate::stage) const FPS: u32 = 24;
pub(in crate::stage) const MAX_LEN: u32 = 24 * 60 * 10;
pub(in crate::stage) const MAX_SHOTS: usize = 160;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Cue {
    pub track: u8,
    pub label: String,
    pub file: String,
    // Unlocked cues are shot-relative. A lock pins the absolute sequence frame.
    pub at: u32,
    pub locked: bool,
}
impl Cue {
    pub fn absolute(&self, start: u32) -> u32 {
        if self.locked {
            self.at
        } else {
            start + self.at
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Shot {
    pub id: u64,
    pub frames: u32,
    pub camera: Camera,
    pub end: Option<Camera>,
    pub action: String,
    pub framing: String,
    pub notes: String,
    pub arrow: u8,
    pub cues: Vec<Cue>,
    pub(in crate::stage::story) source: Option<Source>,
    pub trim: u32,
}
impl Shot {
    pub fn new(id: u64, camera: Camera) -> Self {
        Self {
            id,
            frames: 72,
            camera,
            end: None,
            action: format!("Plan {id:02}"),
            framing: "Ensemble".into(),
            notes: String::new(),
            arrow: 0,
            cues: vec![],
            source: None,
            trim: 0,
        }
    }
    pub fn view(&self, local: u32) -> View {
        let a = self.camera.view;
        let Some(end) = &self.end else { return a };
        let b = end.view;
        if local == 0 || self.frames <= 1 {
            return a;
        }
        if local >= self.frames - 1 {
            return b;
        }
        let t = local as f32 / (self.frames - 1) as f32;
        let t = t * t * (3. - 2. * t);
        let blend = |a: f32, b: f32| a + (b - a) * t;
        let angle = (b.yaw - a.yaw + 180.).rem_euclid(360.) - 180.;
        View {
            eye: std::array::from_fn(|i| a.eye[i] + (b.eye[i] - a.eye[i]) * f64::from(t)),
            yaw: (a.yaw + angle * t + 180.).rem_euclid(360.) - 180.,
            pitch: blend(a.pitch, b.pitch),
            fov: blend(a.fov, b.fov),
            scale: blend(a.scale, b.scale),
            ..a
        }
    }
    pub fn validate(&self) -> R<()> {
        if !(1..=MAX_LEN).contains(&self.frames)
            || self.arrow > 8
            || self.action.len() > 480
            || self.notes.len() > 4096
            || self.framing.len() > 192
            || self.cues.len() > 12
        {
            return Err("Durée ou annotations hors limites.".into());
        }
        for c in std::iter::once(&self.camera).chain(&self.end) {
            c.view.validate()?;
            if c.id == 0
                || c.revision == 0
                || c.name.trim().is_empty()
                || c.name.len() > 96
                || c.name.chars().any(char::is_control)
            {
                return Err("Caméra de plan invalide.".into());
            }
            if c.view.ortho != self.camera.view.ortho
                || (c.view.aspect - self.camera.view.aspect).abs() > 0.0001
            {
                return Err("Le mouvement exige la même projection et le même format.".into());
            }
        }
        if self.end.is_some() && self.frames < 2 {
            return Err("Un mouvement nécessite deux images.".into());
        }
        if let Some(src) = &self.source {
            src.validate()?;
        }
        match self.source.as_ref().and_then(Source::frames) {
            Some(n) if self.trim > n || self.frames > n - self.trim => {
                return Err("Images source insuffisantes pour cette durée.".into());
            }
            None if self.trim != 0 => return Err("Décalage source invalide.".into()),
            _ => {}
        }
        for c in &self.cues {
            if c.track > 2
                || c.label.len() > 240
                || c.file.len() > 256
                || (!c.locked && c.at >= self.frames)
            {
                return Err("Un son dépasserait la fin de son plan.".into());
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Mode {
    #[default]
    Stage,
    Board,
    Film,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Mark {
    pub at: u32,
    pub name: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Cut {
    #[serde(
        default,
        skip_serializing_if = "crate::stage::performance::Cast::pristine"
    )]
    pub cast: crate::stage::performance::Cast,
    pub next: u64,
    pub shots: Vec<Shot>,
    pub marks: Vec<Mark>,
}
impl Default for Cut {
    fn default() -> Self {
        Self {
            cast: Default::default(),
            next: 1,
            shots: Vec::new(),
            marks: Vec::new(),
        }
    }
}
impl Cut {
    pub fn duration(&self) -> u32 {
        if self.shots.is_empty() && !self.cast.items.is_empty() {
            240
        } else {
            self.total()
        }
    }
    pub fn total(&self) -> u32 {
        self.shots.iter().map(|s| s.frames).sum()
    }
    pub fn start(&self, i: usize) -> u32 {
        self.shots.iter().take(i).map(|s| s.frames).sum()
    }
    pub fn locate(&self, frame: u32) -> Option<(usize, u32)> {
        let mut offset = frame;
        for (i, s) in self.shots.iter().enumerate() {
            if offset < s.frames {
                return Some((i, offset));
            }
            offset -= s.frames;
        }
        None
    }
    pub fn validate(&self) -> R<()> {
        self.cast.validate()?;
        let mut ids = BTreeSet::new();
        if self.next == 0
            || self.next > 1_000_000_000
            || self.shots.len() > MAX_SHOTS
            || self.marks.len() > 256
        {
            return Err("Limite de la séquence atteinte.".into());
        }
        for s in &self.shots {
            if s.id == 0 || s.id >= self.next || !ids.insert(s.id) {
                return Err("Identifiant de plan invalide.".into());
            }
            s.validate()?;
        }
        let total = self.duration();
        if self
            .shots
            .iter()
            .flat_map(|s| &s.cues)
            .any(|c| c.locked && c.at >= total)
            || self
                .marks
                .iter()
                .any(|m| m.at >= total || m.name.len() > 240)
        {
            return Err("Un son verrouillé ou un repère sortirait de la séquence.".into());
        }
        Ok(())
    }
    pub fn push(&mut self, c: Camera) {
        self.shots.push(Shot::new(self.next, c));
        self.next += 1;
    }
    pub fn roll(&mut self, i: usize, step: i32) -> R<()> {
        if i == 0 || i >= self.shots.len() || !matches!(step, -5 | -1 | 1 | 5) {
            return Err("Raccord invalide.".into());
        }
        let mut left = self.shots[i - 1].clone();
        let mut right = self.shots[i].clone();
        left.frames = left
            .frames
            .checked_add_signed(step)
            .ok_or("Plan sortant trop court.")?;
        right.frames = right
            .frames
            .checked_add_signed(-step)
            .ok_or("Plan entrant trop court.")?;
        if right.source.as_ref().and_then(Source::frames).is_some() {
            right.trim = right
                .trim
                .checked_add_signed(step)
                .ok_or("Début de la source atteint.")?;
        }
        left.validate()?;
        right.validate()?;
        self.shots[i - 1] = left;
        self.shots[i] = right;
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Position {
    pub head: u32,
    pub mode: Mode,
    pub repeat: bool,
    pub range: Option<[u32; 2]>,
    pub follow: bool,
}
impl Position {
    pub fn bounds(&self, total: u32) -> [u32; 2] {
        if self.repeat
            && let Some(r) = self.range
        {
            r
        } else {
            [0, total]
        }
    }
    pub fn clamp(&mut self, total: u32) {
        self.head = self.head.min(total.saturating_sub(1));
        if self.range.is_some_and(|[a, b]| a >= b || b > total) {
            self.range = None;
        }
    }
}
pub(in crate::stage) fn tc(f: u32) -> String {
    format!(
        "{:02}:{:02}:{:02}:{:02}",
        f / FPS / 3600,
        f / FPS / 60 % 60,
        f / FPS % 60,
        f % FPS
    )
}
