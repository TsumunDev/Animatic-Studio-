//! Camera targeting uses absolute actor time and shot-local camera time.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::stage) enum Follow {
    Aim,
    Travel,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Tracking {
    pub actor: u64,
    pub mode: Follow,
    pub height: f32,
    pub lead: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Composition {
    pub second: Option<u64>,
    pub weight: [f32; 2],
    pub radii: [f32; 2],
    pub offset: [f32; 3],
    pub transition: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world: Option<[f64; 3]>,
}

impl Default for Composition {
    fn default() -> Self {
        Self {
            second: None,
            weight: [1., 1.],
            radii: [0.35; 2],
            offset: [0.; 3],
            transition: None,
            world: None,
        }
    }
}
impl Composition {
    pub(in crate::stage) fn validate(self, s: &Shot) -> R<()> {
        if self.world.is_some() == s.tracking.is_some()
            || self.world.is_some_and(|eye| {
                View {
                    eye,
                    ..View::default()
                }
                .validate()
                .is_err()
            })
            || self
                .second
                .is_some_and(|id| id == 0 || s.tracking.is_none_or(|t| t.actor == id))
        {
            return Err("Choisis deux acteurs distincts ou une cible fixe.".into());
        }
        if self.weight.iter().any(|w| !(0.0..=100.0).contains(w))
            || self.radii.iter().any(|r| !(0.0..=8.0).contains(r))
            || self.offset.iter().any(|v| !(-64.0..=64.0).contains(v))
            || (self.weight[0] == 0. && (self.second.is_none() || self.weight[1] == 0.))
        {
            return Err("Poids nul ou rayon invalide. Réinitialise la composition.".into());
        }
        if let Some([a, b]) = self.transition
            && (a >= b || b >= s.frames || self.second.is_none() || self.weight.contains(&0.))
        {
            return Err(
                "Le relais exige deux poids positifs et deux images distinctes dans le plan."
                    .into(),
            );
        }
        Ok(())
    }
    pub(in crate::stage) fn fraction(self, local: u32) -> f64 {
        if self.second.is_none() {
            return 0.;
        }
        let u = self.transition.map_or(0.5, |[a, b]| {
            f64::from(local.saturating_sub(a).min(b.saturating_sub(a)))
                / f64::from(b.saturating_sub(a).max(1))
        });
        let [a, b] = self.weight.map(f64::from);
        let sum = a * (1. - u) + b * u;
        if sum > 0. { b * u / sum } else { 0. }
    }
}

impl Tracking {
    pub(super) fn validate(self, cut: &Cut) -> R<()> {
        if !(0.0..=8.0).contains(&self.height) || self.lead > 24 {
            return Err("Hauteur ou anticipation de suivi invalide.".into());
        }
        if !cut
            .cast
            .items
            .iter()
            .any(|a| a.id == self.actor && a.actor())
        {
            return Err(
                "Acteur suivi par une caméra. Retire le suivi du plan avant de supprimer l’acteur."
                    .into(),
            );
        }
        Ok(())
    }
}

fn aim(mut v: View, p: [f64; 3]) -> View {
    let [x, y, z]: [f64; 3] = std::array::from_fn(|i| p[i] - v.eye[i]);
    let flat = x.hypot(z);
    if flat.hypot(y) < 0.001 {
        return v;
    }
    if flat > 1e-8 {
        v.yaw = (-x).atan2(z).to_degrees() as f32;
    }
    v.pitch = (-y).atan2(flat).to_degrees() as f32;
    v
}

impl Shot {
    pub(in crate::stage) fn moving(&self) -> bool {
        self.end.is_some() || self.tracking.is_some() || self.composition.is_some()
    }
    pub(in crate::stage) fn anchor(
        &self,
        cast: &crate::stage::performance::Cast,
        start: u32,
        local: u32,
    ) -> Option<[f64; 3]> {
        let c = self.composition.unwrap_or_default();
        let base = if let Some(world) = c.world {
            world
        } else {
            let t = self.tracking?;
            let (lead, height) = if t.mode == Follow::Aim {
                (u32::from(t.lead), t.height)
            } else {
                (0, 0.)
            };
            let frame = start + (local + lead).min(self.frames - 1);
            let point = |id| {
                cast.items
                    .iter()
                    .find(|a| a.id == id && a.actor())
                    .map(|a| a.tracking_point(frame, height))
            };
            let a = point(t.actor)?;
            if let Some(second) = c.second {
                let b = point(second)?;
                let f = c.fraction(local);
                std::array::from_fn(|i| a[i] + (b[i] - a[i]) * f)
            } else {
                a
            }
        };
        Some(std::array::from_fn(|i| base[i] + f64::from(c.offset[i])))
    }
    pub(in crate::stage) fn directed(
        &self,
        cast: &crate::stage::performance::Cast,
        start: u32,
        local: u32,
    ) -> View {
        let v = self.view(local);
        let Some(now) = self.anchor(cast, start, local) else {
            return v;
        };
        if self.tracking.is_some_and(|t| t.mode == Follow::Travel) {
            let origin = self.anchor(cast, start, 0).unwrap_or(now);
            View {
                eye: std::array::from_fn(|i| v.eye[i] + (now[i] - origin[i])),
                ..v
            }
        } else {
            aim(v, now)
        }
    }
}

impl Cut {
    pub(in crate::stage) fn shot_view(&self, index: usize, local: u32) -> View {
        self.shots[index].directed(&self.cast, self.start(index), local)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn java_coordinates_and_singularities() {
        let v = View {
            eye: [-1040.25, 74., -950.],
            yaw: 33.,
            ..View::default()
        };
        assert_eq!(aim(v, v.eye), v);
        let high = aim(v, [-1040.25, 75., -950.]);
        assert_eq!((high.yaw, high.pitch), (33., -90.));
        let toward = aim(v, [-1037.25, 71., -950.]);
        assert_eq!((toward.yaw, toward.pitch), (-90., 45.));
        assert_eq!(aim(v, [-1040.25, 74., -945.]).yaw, 0.);
    }
}
