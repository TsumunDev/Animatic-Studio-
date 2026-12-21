//! Constant work per marked sector. No disk reads or Blender on the UI thread.
use crate::{Preset, Studio, count_chunks};

pub(crate) struct Estimate {
    total: u64,
    visible: u64,
    disk: f64,
    seconds: f64,
    resident: f64,
    gpu: f64,
    all: f64,
    limit: Option<&'static str>,
    atypical: bool,
}

impl Studio {
    pub(crate) fn compact_estimate(&self) -> Option<Estimate> {
        let bounds = self.selected?;
        let marked = self.focus && self.foreground_selection == Some((bounds, self.tile_side));
        if self.focus && (!marked || self.foreground.is_empty()) {
            return None;
        }
        let atypical = self.crop_y
            || self.viewport.block_bounds().is_some()
            || self.appearance != Default::default()
            || self.ray_partition
            || !self.face_fusion
            || !self.no_fusion.is_empty()
            || !self.first_wins_packs.is_empty()
            || self.filters.changes_geometry();
        Some(Estimate::for_selection(
            bounds,
            self.tile_side,
            self.focus.then(|| self.foreground.iter().copied()),
            self.instances,
            self.dense,
            atypical,
        ))
    }
}

pub(crate) fn for_preset(preset: &Preset, bounds: [i32; 4], side: u8) -> Estimate {
    let atypical = preset.crop_y == Some(true)
        || preset.block_bounds.is_some()
        || preset
            .appearance
            .as_ref()
            .is_some_and(|a| a != &Default::default())
        || preset.ray_partition == Some(true)
        || preset.face_fusion == Some(false)
        || preset.no_fusion.as_ref().is_some_and(|ids| !ids.is_empty())
        || preset
            .filters
            .as_ref()
            .is_some_and(|f| f.changes_geometry());
    Estimate::for_selection(
        bounds,
        side,
        (preset.focus == Some(true)).then(|| {
            preset
                .foreground
                .as_deref()
                .unwrap_or_default()
                .iter()
                .copied()
        }),
        preset.instances.unwrap_or(true),
        preset.dense.unwrap_or(false),
        atypical,
    )
}

fn tile_area([x, z, end_x, end_z]: [i32; 4], side: u8, (tx, tz): (i32, i32)) -> u64 {
    let side = i64::from(side);
    let extent = |a: i32, b: i32, i: i32| {
        if i < 0 {
            0
        } else {
            (i64::from(b) - i64::from(a) + 1 - i64::from(i) * side).clamp(0, side) as u64
        }
    };
    extent(x, end_x, tx) * extent(z, end_z, tz)
}

impl Estimate {
    fn for_selection(
        bounds: [i32; 4],
        side: u8,
        foreground: Option<impl Iterator<Item = (i32, i32)>>,
        instances: bool,
        dense: bool,
        atypical: bool,
    ) -> Self {
        let total = count_chunks(bounds);
        let visible = foreground.map_or(total, |cells| {
            cells.map(|tile| tile_area(bounds, side, tile)).sum()
        });
        let mut cost = Self::new(total, visible, instances, dense, atypical);
        if side == 8 && instances && dense {
            cost.seconds = 6. + total as f64 / 1024. * 11.;
        }
        cost
    }

    pub(crate) fn data(&self) -> serde_json::Value {
        serde_json::json!({
            "chunks": self.total,
            "visible_chunks": self.visible,
            "blend_mib": [self.disk * 0.5, self.disk * 1.5],
            "export_seconds": [self.seconds * 0.5, self.seconds * 1.5],
            "initial_ram_gib": self.resident,
            "initial_gpu_gib": self.gpu,
            "full_ram_gib": self.all,
            "summary": self.summary(),
            "warning": self.warning()
        })
    }

    fn new(total: u64, visible: u64, instances: bool, dense: bool, atypical: bool) -> Self {
        // Per 1024 chunks of the full-height Java reference. The stored
        // geometry remains resident even if only one zone is displayed.
        let (file, base, active, rate, limit) = match (instances, dense) {
            (false, _) => (
                170.,
                1.05,
                0.9,
                26.,
                (total * 6700 > 10_000_000)
                    .then_some("Risque de dépasser 10 M de faces stockées. Essaie les instances."),
            ),
            (true, false) => (
                125.,
                0.65,
                1.35,
                23.,
                (total * 3700 > 10_000_000).then_some(
                    "Risque de dépasser 10 M de faces stockées. Essaie le partage des faces.",
                ),
            ),
            (true, true) => (
                30.,
                0.17,
                2.05,
                14.,
                (total * 4000 > 24_000_000).then_some("Risque de dépasser 24 M de positions."),
            ),
        };
        let n = total as f64 / 1024.;
        let v = visible as f64 / 1024.;
        Self {
            total,
            visible,
            disk: 1. + file * n,
            seconds: 5. + rate * n,
            resident: 0.95 + base * n + active * v,
            gpu: 0.25 + (if instances && dense { 1.8 } else { 1.4 }) * v,
            all: 0.95 + (base + active) * n,
            limit,
            atypical,
        }
    }

    pub(crate) fn summary(&self) -> String {
        let caveat = if self.atypical {
            "Coupe, filtres, fusion personnalisée ou packs non modélisés."
        } else {
            "Densité et matériel variables."
        };
        format!(
            "{} chunks · .blend ≈ {:.0}–{:.0} Mio\nExport ≈ {:.0}–{:.0} s sur le PC de référence\nVue initiale ({}) ≈ {:.1} Gio RAM · {:.1} Gio GPU\nVue entière ≈ {:.1} Gio RAM\nRepère Java 26.3 pleine hauteur, ±50 % ou plus. {}",
            self.total,
            self.disk * 0.5,
            self.disk * 1.5,
            self.seconds * 0.5,
            self.seconds * 1.5,
            self.visible,
            self.resident,
            self.gpu,
            self.all,
            caveat
        )
    }

    pub(crate) fn warning(&self) -> Option<&'static str> {
        if self.total > animatic_studio_engine::blocks::compact::MAX_CHUNKS {
            Some("Limite de 6 144 chunks dépassée. Réduis le cadre ou utilise les secteurs.")
        } else if self.limit.is_some() {
            self.limit
        } else if self.gpu >= 3.5 || self.resident >= 6. {
            Some(
                "Vue lourde. Marque moins de secteurs avec Éditer FG et active le premier plan à l’ouverture.",
            )
        } else if self.all >= 6. {
            Some("Le rendu reste actif sur toute la carte. Ouvre les zones progressivement.")
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipped_and_negative() {
        let b = [-5, -3, -1, -1];
        assert_eq!(tile_area(b, 2, (0, 0)), 4);
        assert_eq!(tile_area(b, 2, (2, 1)), 1);
        assert_eq!(tile_area(b, 2, (3, 1)), 0);
        assert_eq!(tile_area(b, 2, (-1, 0)), 0);
    }
    #[test]
    fn focus_only_changes_view() {
        let a = Estimate::new(4096, 4096, true, true, false);
        let b = Estimate::new(4096, 256, true, true, false);
        assert_eq!((a.disk, a.all), (b.disk, b.all));
        assert!(a.resident > b.resident && a.gpu > b.gpu);
        assert!(b.warning().is_some());
        assert!(
            Estimate::new(4096, 256, false, false, false)
                .limit
                .is_some()
        );
        assert!(Estimate::new(4096, 256, true, false, false).limit.is_some());
        assert!(
            Estimate::new(1024, 1024, true, true, false)
                .warning()
                .is_none()
        );
    }
}
