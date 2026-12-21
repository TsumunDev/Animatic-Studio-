//! One palette reference per rendered quad, independent of the Blender vertex ABI.
use super::{Source, Vertex};

#[derive(Default, Clone)]
pub(in crate::stage) struct Faces {
    labels: Vec<(String, Option<&'static str>)>,
    quads: Vec<(u16, bool)>,
}
impl Faces {
    pub(super) fn new(source: &Source) -> Self {
        let labels = source
            .palette
            .names
            .iter()
            .enumerate()
            .map(|(i, name)| (name.clone(), source.resource_issue(i as u16)))
            .collect();
        Self {
            labels,
            quads: vec![],
        }
    }

    pub(super) fn record(&mut self, id: u16, vertices: &[Vertex]) {
        self.quads.extend(
            vertices
                .as_chunks::<4>()
                .0
                .iter()
                .map(|v| (id, v[0].rect[2] == 0)),
        );
    }

    pub(in crate::stage) fn check(&self, quad: usize) -> Result<(), String> {
        let &(id, missing) = self
            .quads
            .get(quad)
            .ok_or("Face de terrain non identifiée")?;
        let (name, reason) = self
            .labels
            .get(usize::from(id))
            .ok_or("Ressource inconnue")?;
        if missing {
            return Err(format!("{name} · PNG absent, teinte de secours"));
        }
        if let Some(reason) = reason {
            return Err(format!("{name} · {reason}"));
        }
        Ok(())
    }
}
