//! Original block-scale models for the direction stage.

mod bipeds;
mod motion;
mod props;
mod quadruped;

#[cfg(test)]
mod tests;

pub const NAMES: &[&str] = &[
    "Éclaireuse",
    "Voyageur",
    "Renard des mousses",
    "Caisse à lattes",
    "Arbre",
    "Lampadaire de repérage",
    "Estrade en bois",
];
pub const ACTORS: usize = 3;
pub const CLIPS: &[&str] = &["Neutre", "Repos", "Marche", "Course", "Salut", "Saut"];

#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    /// Absolute bind position in blocks.
    pub pivot: [f32; 3],
    /// Local XYZ rotation in degrees, before the ancestor transforms.
    pub rotation: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cube {
    pub bone: usize,
    pub center: [f32; 3],
    pub size: [f32; 3],
    pub color: [u8; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub bones: Vec<Bone>,
    pub cubes: Vec<Cube>,
    /// Upward translation of the entire model, in blocks.
    pub lift: f32,
}

/// Sample a pose at elapsed seconds. The caller can supply frame / 24 for a take.
/// Rest, walk and run repeat every 2.5, 1 and 0.5 seconds respectively.
/// Wave and jump play once, over 2 and 1 seconds, then return to neutral.
pub fn sample(model: usize, clip: usize, time: f32) -> Model {
    let time = if time.is_finite() { time.max(0.0) } else { 0.0 };
    match model {
        0 | 1 => bipeds::sample(model, clip, time),
        2 => quadruped::sample(clip, time),
        3..=6 => props::sample(model),
        _ => Model::new(),
    }
}

type Color = [u8; 3];

impl Model {
    fn new() -> Self {
        Self {
            bones: Vec::new(),
            cubes: Vec::new(),
            lift: 0.0,
        }
    }

    fn bone(&mut self, name: &'static str, parent: Option<usize>, pivot_px: [f32; 3]) {
        self.bones.push(Bone {
            name: name.into(),
            parent,
            pivot: pivot_px.map(|coordinate| coordinate / 16.0),
            rotation: [0.0; 3],
        });
    }

    /// Author cuboids in sixteenths of a block, using absolute bind-space corners.
    fn cuboid(&mut self, bone: usize, low: [f32; 3], high: [f32; 3], color: Color) {
        self.cubes.push(Cube {
            bone,
            center: std::array::from_fn(|axis| (high[axis] + low[axis]) / 32.0),
            size: std::array::from_fn(|axis| (high[axis] - low[axis]) / 16.0),
            color,
        });
    }

    fn rotate(&mut self, bone: usize, x: f32, y: f32, z: f32) {
        self.bones[bone].rotation = [x, y, z];
    }
}
