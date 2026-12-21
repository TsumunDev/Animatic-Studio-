//! Intermediate camera snapshots live on the shot clock, in whole frames.
use super::*;

pub(in crate::stage) const MAX_KEYS: usize = 16;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct CameraKey {
    pub at: u32,
    pub camera: Camera,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::stage) enum Interpolation {
    #[default]
    Smooth,
    Linear,
    EaseIn,
    EaseOut,
}
impl Interpolation {
    pub(in crate::stage) const ALL: [Self; 4] =
        [Self::Smooth, Self::Linear, Self::EaseIn, Self::EaseOut];
    pub(in crate::stage) fn label(self) -> &'static str {
        match self {
            Self::Smooth => "Départ et arrivée en douceur",
            Self::Linear => "Vitesse constante",
            Self::EaseIn => "Accélération",
            Self::EaseOut => "Décélération",
        }
    }
    pub(super) fn is_default(&self) -> bool {
        *self == Self::Smooth
    }
    fn weight(self, t: f32) -> f32 {
        match self {
            Self::Smooth => t * t * (3. - 2. * t),
            Self::Linear => t,
            Self::EaseIn => t * t,
            Self::EaseOut => t * (2. - t),
        }
    }
}

impl Shot {
    pub(in crate::stage) fn cameras(&self) -> impl Iterator<Item = &Camera> {
        std::iter::once(&self.camera)
            .chain(self.path.iter().map(|k| &k.camera))
            .chain(&self.end)
    }
    pub(in crate::stage) fn legacy_motion(&self) -> bool {
        self.path.is_empty() && self.interpolation.is_default()
    }
    pub(in crate::stage) fn clear_motion(&mut self) {
        self.end = None;
        self.path.clear();
        self.interpolation = Interpolation::default();
    }
    pub(super) fn validate_motion(&self) -> R<()> {
        if self.end.is_none() && !self.legacy_motion() {
            return Err("Choisis une caméra finale pour la trajectoire.".into());
        }
        if self.end.is_some() && self.frames < 2 {
            return Err("Un mouvement nécessite deux images.".into());
        }
        if self.path.len() > MAX_KEYS {
            return Err(format!("Limite de {MAX_KEYS} étapes par plan."));
        }
        let mut previous = 0;
        for key in &self.path {
            if key.at <= previous || key.at >= self.frames.saturating_sub(1) {
                return Err("Les étapes doivent rester ordonnées entre le départ et l’arrivée. Déplace la clé avant de raccourcir le plan.".into());
            }
            previous = key.at;
        }
        Ok(())
    }
    pub(in crate::stage) fn set_camera_key(&mut self, at: u32, camera: Camera) -> R<()> {
        let mut next = self.clone();
        match next.path.binary_search_by_key(&at, |k| k.at) {
            Ok(i) => next.path[i].camera = camera,
            Err(i) => next.path.insert(i, CameraKey { at, camera }),
        }
        next.validate()?;
        self.path = next.path;
        Ok(())
    }
    pub(in crate::stage) fn view(&self, local: u32) -> View {
        let Some(end) = &self.end else {
            return self.camera.view;
        };
        if self.frames <= 1 || local == 0 {
            return self.camera.view;
        }
        if local >= self.frames - 1 {
            return end.view;
        }
        let idx = self.path.partition_point(|k| k.at < local);
        let (left, a) = if idx == 0 {
            (0, self.camera.view)
        } else {
            let k = &self.path[idx - 1];
            (k.at, k.camera.view)
        };
        let (right, b) = self
            .path
            .get(idx)
            .map_or((self.frames - 1, end.view), |k| (k.at, k.camera.view));
        if local == right {
            return b;
        }
        let t = self
            .interpolation
            .weight((local - left) as f32 / (right - left) as f32);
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage::story::model::Cut;
    fn cam(id: u64, x: f64) -> Camera {
        Camera {
            id,
            name: format!("CAM {id}"),
            revision: 1,
            locked: false,
            view: View {
                eye: [x, 0., 0.],
                ..Default::default()
            },
        }
    }
    fn moving() -> Shot {
        let mut shot = Shot::new(1, cam(1, 0.));
        shot.end = Some(cam(2, 20.));
        shot.frames = 21;
        shot
    }
    #[test]
    fn old_motion_round_trips_without_extension_and_retains_smoothstep() {
        let mut shot = moving();
        let data = serde_json::to_value(&shot).unwrap();
        assert!(data.get("path").is_none() && data.get("interpolation").is_none());
        let decoded: Shot = serde_json::from_value(data).unwrap();
        assert_eq!(decoded.view(5).eye[0], 3.125);
        assert!(decoded.legacy_motion());
        shot.interpolation = Interpolation::Linear;
        shot.clear_motion();
        assert!(shot.legacy_motion());
        assert_eq!(shot.view(20), shot.camera.view);
    }
    #[test]
    fn camera_path_reaches_each_key_and_samples_easing_per_segment() {
        let mut shot = moving();
        shot.set_camera_key(16, cam(4, 4.)).unwrap();
        shot.set_camera_key(8, cam(3, 8.)).unwrap();
        assert_eq!(
            shot.cameras().map(|c| c.id).collect::<Vec<_>>(),
            [1, 3, 4, 2]
        );
        for (mode, quarter) in [
            (Interpolation::Linear, 2.),
            (Interpolation::Smooth, 1.25),
            (Interpolation::EaseIn, 0.5),
            (Interpolation::EaseOut, 3.5),
        ] {
            shot.interpolation = mode;
            let stored: Shot = serde_json::from_slice(&serde_json::to_vec(&shot).unwrap()).unwrap();
            assert_eq!(stored, shot);
            assert_eq!(shot.view(2).eye[0], quarter);
            for (at, x) in [(0, 0.), (8, 8.), (16, 4.), (20, 20.)] {
                assert_eq!(shot.view(at).eye[0], x);
            }
        }
        let mut sharp = cam(7, 12.);
        sharp.view.yaw = -179.;
        shot.camera.view.yaw = 179.;
        shot.interpolation = Interpolation::Linear;
        shot.set_camera_key(8, sharp).unwrap();
        assert_eq!(shot.path.len(), 2);
        assert_eq!(shot.view(4).yaw.abs(), 180.);
    }
    #[test]
    fn camera_path_rejects_bad_keys_and_colliding_rolls_atomically() {
        let mut shot = moving();
        for at in [0, 20, u32::MAX] {
            assert!(shot.set_camera_key(at, cam(7, 1.)).is_err());
        }
        let mut incompatible = cam(7, 1.);
        incompatible.view.aspect = 9. / 16.;
        assert!(shot.set_camera_key(4, incompatible).is_err());
        assert!(shot.set_camera_key(4, cam(0, 0.)).is_err());
        for at in 1..=16 {
            shot.set_camera_key(at, cam(3, 1.)).unwrap();
        }
        assert!(shot.set_camera_key(17, cam(3, 1.)).is_err());
        let mut bad = shot.clone();
        bad.path.swap(1, 2);
        assert!(bad.validate().is_err());
        bad = shot.clone();
        bad.end = None;
        assert!(bad.validate().is_err());
        let mut cut = Cut::default();
        cut.push(cam(1, 0.));
        cut.push(cam(2, 5.));
        cut.shots[0] = shot;
        let before = cut.clone();
        assert!(cut.roll(1, -4).is_err());
        assert_eq!(cut, before);
        cut.roll(1, -3).unwrap();
        assert_eq!(cut.shots[0].view(16).eye[0], 1.);
        assert_eq!(cut.shots[0].view(17).eye[0], 20.);
    }
}
