//! Shared compact-export contract. Defaults preserve the static Orbit scene.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub fluids: bool,
    pub biomes: bool,
    pub smooth: bool,
    pub offset_xz: String,
    pub offset_y: String,
    pub radius: u8,
    pub cave_search: bool,
    pub search_radius: u8,
    pub energy: u8,
    pub surface_radius: u8,
    pub air_cost: u8,
    pub block_cost: u8,
    pub prevent_z_fighting: bool,
    pub max_name: u8,
    pub gamma: u16,
    pub double_sided: bool,
    pub alpha_cutoff: u8,
    pub emission: u16,
    pub animate: bool,
    pub interpolate: bool,
    pub fps: u8,
    pub first: i32,
    pub last: i32,
    pub speed: u16,
    pub phase: u16,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            fluids: false,
            biomes: false,
            smooth: true,
            offset_xz: String::new(),
            offset_y: String::new(),
            radius: 8,
            cave_search: false,
            search_radius: 4,
            energy: 5,
            surface_radius: 16,
            air_cost: 1,
            block_cost: 5,
            prevent_z_fighting: true,
            max_name: 0,
            gamma: 100,
            double_sided: true,
            alpha_cutoff: 0,
            emission: 0,
            animate: false,
            interpolate: true,
            fps: 24,
            first: 0,
            last: 24000,
            speed: 100,
            phase: 0,
        }
    }
}
impl Appearance {
    pub fn validate(&self) -> Result<(), String> {
        for list in [&self.offset_xz, &self.offset_y] {
            if list.len() > 1400 {
                return Err("Liste de décalages trop longue.".into());
            }
            if !list.is_empty() {
                crate::rules::ids(list)?;
            }
        }
        if (self.max_name != 0 && !(16..=63).contains(&self.max_name))
            || self.radius > 16
            || self.search_radius > 16
            || self.surface_radius > 16
            || !(1..=64).contains(&self.energy)
            || !(1..=64).contains(&self.air_cost)
            || !(1..=64).contains(&self.block_cost)
            || !(10..=400).contains(&self.gamma)
            || self.alpha_cutoff > 100
            || self.emission > 1000
            || !(1..=120).contains(&self.fps)
            || !(0..=1_000_000).contains(&self.first)
            || !(self.first..=1_000_000).contains(&self.last)
            || !(1..=1000).contains(&self.speed)
            || self.phase > 24000
        {
            return Err("Réglages de scène hors limites. Vérifie les rayons, les coûts et la plage d’animation.".into());
        }
        Ok(())
    }
}
#[test]
fn bound_inputs() {
    let mut p = Appearance::default();
    assert!(p.validate().is_ok());
    p.first = p.last + 1;
    assert!(p.validate().is_err());
    p.first = 0;
    p.block_cost = 0;
    assert!(p.validate().is_err());
}
