use super::{Frame, Project, R, atomic, canonical, read};
use crate::connector::presence;
use serde::{Deserialize, Serialize};
use std::io;

const NAME: &str = "episode-geography-v1.json";
const MAX: u64 = 512 * 1024;
const MAX_SCENES: usize = 96;
const MAX_ROUTES: usize = 24;
const MAX_POINTS: usize = 64;
const EDGE: i32 = 30_000_008;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Point {
    pub id: u64,
    pub block: [i32; 2],
    pub note: String,
    pub scene: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scene {
    pub id: u64,
    pub frame: Frame,
    pub take: Option<String>,
    #[serde(default)]
    pub review: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Route {
    pub id: u64,
    pub character: String,
    pub dimension: String,
    pub series: String,
    pub episode: String,
    pub points: Vec<Point>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Book {
    pub world: String,
    pub revision: u64,
    next: u64,
    pub spawn: Option<(String, Point)>,
    pub scenes: Vec<Scene>,
    pub routes: Vec<Route>,
}

fn text(s: &str, max: usize, empty: bool) -> bool {
    (empty || !s.trim().is_empty()) && s.len() <= max && !s.chars().any(char::is_control)
}
fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

impl Book {
    pub(crate) fn new(project: &Project) -> Self {
        Self {
            world: project.binding.world_id.clone(),
            revision: 0,
            next: 1,
            spawn: None,
            scenes: Vec::new(),
            routes: Vec::new(),
        }
    }

    pub(crate) fn allocate(&mut self) -> u64 {
        let id = self.next;
        self.next += 1;
        id
    }

    pub(crate) fn scope(
        &self,
        dimension: &str,
        series: &str,
        episode: &str,
    ) -> impl Iterator<Item = &Scene> {
        self.scenes.iter().filter(move |s| {
            s.frame.dimension == dimension
                && s.frame.slate.series == series
                && s.frame.slate.episode == episode
        })
    }

    fn validate(&self, project: &Project) -> R<()> {
        let mut ids = std::collections::BTreeSet::new();
        let mut add = |id| id > 0 && id < self.next && ids.insert(id);
        let dimension = |value: &str| project.dimensions.iter().any(|d| d.id == value);
        let point = |p: &Point| {
            p.block.iter().all(|b| (-EDGE..=EDGE).contains(b))
                && text(&p.note, 240, true)
                && p.scene
                    .is_none_or(|id| self.scenes.iter().any(|s| s.id == id))
        };
        if self.world != project.binding.world_id
            || !(1..=1_000_000_000).contains(&self.next)
            || self.scenes.len() > MAX_SCENES
            || self.routes.len() > MAX_ROUTES
            || self
                .spawn
                .as_ref()
                .is_some_and(|(d, p)| !dimension(d) || !point(p) || !add(p.id))
        {
            return Err("Géographie invalide ou associée à un autre monde.".into());
        }
        for scene in &self.scenes {
            let frame = &scene.frame;
            if !add(scene.id)
                || !dimension(&frame.dimension)
                || frame.clone().normalize().is_err()
                || scene.take.as_ref().is_some_and(|id| !digest(id))
            {
                return Err("Empreinte de scène invalide.".into());
            }
        }
        for route in &self.routes {
            if !add(route.id)
                || !dimension(&route.dimension)
                || !text(&route.character, 120, false)
                || !text(&route.series, 120, false)
                || !text(&route.episode, 120, false)
                || route.points.len() > MAX_POINTS
                || route.points.iter().any(|p| {
                    !point(p)
                        || !add(p.id)
                        || p.scene.is_some_and(|id| {
                            !self
                                .scope(&route.dimension, &route.series, &route.episode)
                                .any(|s| s.id == id)
                        })
                })
            {
                return Err("Itinéraire invalide.".into());
            }
        }
        Ok(())
    }

    pub(crate) fn read(project: &Project) -> R<Self> {
        let file = project.root.join(NAME);
        match file.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::new(project)),
            Ok(m) if m.is_file() && m.len() <= MAX && canonical(&file).as_ref() == Ok(&file) => {
                let book: Self = read(&file)?;
                book.validate(project)?;
                Ok(book)
            }
            _ => Err("Registre de géographie indisponible.".into()),
        }
    }

    pub(crate) fn replace(mut self, project: &Project, expected: u64) -> R<Self> {
        let file = presence::file(&project.root.join("episode-geography-v1.lock"), true)
            .map_err(|_| "Verrou de géographie indisponible.")?;
        file.try_lock()
            .map_err(|_| "La géographie est en cours de modification.")?;
        let current = Self::read(project)?;
        if current.revision != expected {
            return Err("Géographie modifiée ailleurs. Actualise avant de réessayer.".into());
        }
        self.revision = current
            .revision
            .checked_add(1)
            .ok_or("Révision de géographie hors limite.")?;
        self.next = self.next.max(current.next);
        self.validate(project)?;
        let bytes = serde_json::to_vec(&self).map_err(|_| "Registre non sérialisable.")?;
        if bytes.len() as u64 > MAX {
            return Err("Registre de géographie trop volumineux.".into());
        }
        atomic(&project.root, NAME, &bytes)?;
        Ok(self)
    }
}
