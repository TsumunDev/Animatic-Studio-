//! A trusted project binds one closed world. Remote requests carry IDs only.
pub(crate) mod background;
pub(crate) mod episode;
pub(crate) mod geography;
pub(crate) mod identity;
mod jobs;
pub(crate) mod projection;
pub(crate) mod relief;
mod revision;
use crate::{Preset, Tools, presets, scout, takes};
pub(crate) use jobs::Job;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

pub type R<T> = Result<T, String>;
pub type Bounds = [i32; 4];
const VERSION: u32 = 1;
const LIMIT: u64 = 8 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Slate {
    pub series: String,
    pub episode: String,
    pub scene: String,
    pub shot: String,
    pub location: String,
}
impl Default for Slate {
    fn default() -> Self {
        Self {
            series: "Série 01".into(),
            episode: "E01".into(),
            scene: "Scène 01".into(),
            shot: "P01".into(),
            location: "Lieu 01".into(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub slate: Slate,
    pub dimension: String,
    pub preset: Preset,
}
impl Frame {
    pub fn bounds(&self) -> Bounds {
        self.preset.bounds.expect("validated frame")
    }
    pub(crate) fn footprint(&self) -> Bounds {
        self.preset.block_bounds.unwrap_or_else(|| {
            let [x, z, end_x, end_z] = self.bounds();
            [x * 16, z * 16, end_x * 16 + 15, end_z * 16 + 15]
        })
    }

    pub fn normalize(&mut self) -> R<()> {
        let s = &self.slate;
        for name in [&s.series, &s.episode, &s.scene, &s.shot, &s.location] {
            if name.trim().is_empty() || name.len() > 160 || name.chars().any(char::is_control) {
                return Err("Libellé de prise invalide.".into());
            }
        }
        presets::validate(&self.preset)?;
        let [x, z, r, s] = self.preset.bounds.ok_or("Cadre absent.")?;
        if r - x >= 20 || s - z >= 20 {
            return Err("Limite du repérage · 20 × 20 chunks.".into());
        }
        self.preset
            .filters
            .get_or_insert_default()
            .origin
            .get_or_insert([x * 16, 0, z * 16]);
        Ok(())
    }
    pub fn extend(&self, dir: &str, overlap: u32) -> R<Self> {
        let mut copy = self.clone();
        let b = self.bounds();
        let next = scout::adjacent(b, dir, overlap)?;
        copy.preset.bounds = Some(next);
        if let Some([x, z, a, c]) = self.preset.block_bounds {
            let dx = (next[0] - b[0]) * 16;
            let dz = (next[1] - b[1]) * 16;
            copy.preset.block_bounds = Some([x + dx, z + dz, a + dx, c + dz]);
        }
        copy.normalize()?;
        Ok(copy)
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    version: u32,
    pub world: PathBuf,
    pub world_id: String,
    pub assets: Option<PathBuf>,
    pub packs: Vec<PathBuf>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Plan {
    pub id: String,
    pub revision: u64,
    pub frame: Frame,
    pub world_id: String,
    pub source: String,
    pub client: Option<String>,
    pub packs: Vec<String>,
    pub scale: u8,
    pub thumbnail: String,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Take {
    pub plan: Plan,
    pub result: Value,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Proposal {
    pub revision: u64,
    pub frame: Frame,
    pub iso: bool,
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct State {
    pub revision: u64,
    pub draft: Option<Frame>,
    pub proposal: Option<Proposal>,
    pub locations: Vec<Plan>,
    pub history: Vec<Take>,
}
#[derive(Clone)]
pub struct Project {
    pub root: PathBuf,
    pub binding: Binding,
    pub tools: Tools,
    pub dimensions: Vec<crate::Dimension>,
}

fn io(_: std::io::Error) -> String {
    "Fichier de projet indisponible.".into()
}
pub(crate) fn read<T: serde::de::DeserializeOwned>(p: &Path) -> R<T> {
    if !p.symlink_metadata().map_err(io)?.is_file() {
        return Err("Fichier local ordinaire requis.".into());
    }
    let mut data = Vec::new();
    File::open(p)
        .map_err(io)?
        .take(LIMIT + 1)
        .read_to_end(&mut data)
        .map_err(io)?;
    if data.len() as u64 > LIMIT {
        return Err("Projet trop volumineux.".into());
    }
    serde_json::from_slice(&data).map_err(|_| "Données de projet invalides.".into())
}
fn encode(v: &impl Serialize) -> R<Vec<u8>> {
    let bytes = serde_json::to_vec(v).map_err(|_| "Champ non sérialisable.")?;
    if bytes.len() as u64 > LIMIT {
        return Err("Limite de 8 Mio par registre atteinte.".into());
    }
    Ok(bytes)
}
pub(crate) fn atomic(root: &Path, name: &str, data: &[u8]) -> R<()> {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|_| "Horloge invalide.")?;
    let tmp = root.join(format!(".gx-{}-{}.tmp", std::process::id(), now.as_nanos()));
    let mut f = File::create_new(&tmp).map_err(io)?;
    let result = f.write_all(data).and_then(|_| f.sync_all()).and_then(|_| {
        drop(f);
        fs::rename(&tmp, root.join(name))
    });
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result.map_err(io)
}
pub fn canonical(p: &Path) -> R<PathBuf> {
    let p = p.canonicalize().map_err(io)?;
    #[cfg(windows)]
    let p = {
        let text = p.to_str().ok_or("Chemin non Unicode.")?;
        let local = text.strip_prefix(r"\\?\").unwrap_or(text);
        if local.as_bytes().get(1) != Some(&b':') {
            return Err("Utilise un disque local.".into());
        }
        PathBuf::from(local)
    };
    Ok(p)
}
pub(crate) fn outside(root: &Path, b: &Binding) -> R<()> {
    if !root.is_dir() {
        return Err("Dossier de projet introuvable.".into());
    }
    check_destination(root, b)
}
fn check_destination(root: &Path, b: &Binding) -> R<()> {
    if root.ancestors().any(|d| {
        d.join("level.dat").exists()
            || d.join("region").is_dir()
            || d.file_name().is_some_and(|s| {
                ["region", "entities", "dimensions", "poi"]
                    .iter()
                    .any(|k| s.eq_ignore_ascii_case(k))
            })
    }) {
        return Err("Choisis un dossier de projet hors sauvegarde.".into());
    }
    for input in std::iter::once(&b.world).chain(&b.assets).chain(&b.packs) {
        if canonical(input)? != *input || root.starts_with(input) || input.starts_with(root) {
            return Err("Sépare le projet, le monde et les ressources.".into());
        }
    }
    if b.version != VERSION
        || b.packs.len() > crate::MAX_PACKS
        || b.world_id != revision::hash(&encode(&b.world)?)
    {
        return Err("Inscription invalide.".into());
    }
    Ok(())
}
impl Project {
    pub(crate) fn projection_inputs(
        &self,
        frame: &Frame,
    ) -> R<(String, Option<String>, Vec<String>)> {
        revision::inputs(self, frame)
    }

    pub fn create(
        root: &Path,
        world: &Path,
        assets: Option<&Path>,
        packs: &[PathBuf],
        tools: Tools,
    ) -> R<Self> {
        Self::register(root, world, assets, packs, tools, None)
    }
    pub(crate) fn register(
        root: &Path,
        world: &Path,
        assets: Option<&Path>,
        packs: &[PathBuf],
        tools: Tools,
        mut initial: Option<Frame>,
    ) -> R<Self> {
        let world = canonical(world)?;
        let binding = Binding {
            version: VERSION,
            world_id: revision::hash(&encode(&world)?),
            world,
            assets: assets.map(canonical).transpose()?,
            packs: packs.iter().map(|p| canonical(p)).collect::<R<_>>()?,
        };
        // Claim a fresh folder exclusively. Never reuse a previous interrupted attempt.
        if let Some(frame) = &mut initial {
            frame.normalize()?;
            let parent = canonical(root.parent().ok_or("Destination absente.")?)?;
            if parent.join(root.file_name().ok_or("Nom absent.")?) != root {
                return Err("Destination redirigée.".into());
            }
            check_destination(root, &binding)?;
            fs::create_dir(root).map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    "Dossier déjà présent. Ouvre le projet existant ou change de nom."
                } else {
                    "Création impossible. Vérifie le dossier et les droits d’écriture."
                }
            })?;
            if canonical(root)? != root {
                return Err("Destination redirigée.".into());
            }
        }
        let root = canonical(root)?;
        outside(&root, &binding)?;
        if fs::read_dir(&root).map_err(io)?.next().is_some() {
            return Err("Le dossier de projet doit être vide.".into());
        }
        let p = Self::bind(root, binding, tools)?;
        if let Some(frame) = &initial {
            p.region(&frame.dimension)?;
        }
        let state = State {
            revision: u64::from(initial.is_some()),
            draft: initial,
            ..State::default()
        };
        File::create_new(p.root.join("studio.lock")).map_err(io)?;
        atomic(&p.root, "locations.json", &encode(&state)?)?;
        atomic(&p.root, "geonexis.json", &encode(&p.binding)?)?;
        identity::assign(&p.root, &p.binding.world_id, None)?;
        Ok(p)
    }
    pub fn open(root: &Path, tools: Tools) -> R<Self> {
        let root = canonical(root)?;
        let b = read(&root.join("geonexis.json"))?;
        outside(&root, &b)?;
        let project = Self::bind(root, b, tools)?;
        project.state()?;
        Ok(project)
    }
    fn bind(root: PathBuf, binding: Binding, tools: Tools) -> R<Self> {
        let mut dimensions = tools.world_info(&binding.world)?.dimensions;
        for d in &mut dimensions {
            d.region_dir = canonical(&d.region_dir)?;
            if !d.region_dir.starts_with(&binding.world) || !d.region_dir.ends_with("region") {
                return Err("Dimension hors inscription.".into());
            }
        }
        Ok(Self {
            root,
            binding,
            tools,
            dimensions,
        })
    }
    pub fn info(&self) -> Value {
        json!({"world_id":self.binding.world_id,"dimensions":self.dimensions.iter().map(|d|json!({"id":d.id,"bounds":d.chunk_bounds,"chunks":d.chunk_count})).collect::<Vec<_>>(),"units":"inclusive chunks XZ","scale":1,"packs":self.binding.packs.len()})
    }
    pub fn region(&self, dim: &str) -> R<&Path> {
        let p = &self
            .dimensions
            .iter()
            .find(|d| d.id == dim)
            .ok_or("Dimension inconnue.")?
            .region_dir;
        if canonical(p)? != *p || canonical(&self.root)? != self.root {
            return Err("Chemin redirigé.".into());
        }
        Ok(p)
    }
    pub fn state(&self) -> R<State> {
        if canonical(&self.root)? != self.root
            || read::<Binding>(&self.root.join("geonexis.json"))? != self.binding
        {
            return Err("Inscription modifiée. Rouvre le projet.".into());
        }
        let st: State = read(&self.root.join("locations.json"))?;
        if st.locations.len() > 256 || st.history.len() > 512 {
            return Err("Registre trop long.".into());
        }
        for frame in st
            .draft
            .iter()
            .chain(st.proposal.iter().map(|p| &p.frame))
            .chain(st.locations.iter().map(|p| &p.frame))
            .chain(st.history.iter().map(|p| &p.plan.frame))
        {
            if !self.dimensions.iter().any(|d| d.id == frame.dimension) {
                return Err("Dimension inconnue.".into());
            }
            let mut copy = frame.clone();
            copy.normalize()?;
            if &copy != frame {
                return Err("Origine absente.".into());
            }
        }
        Ok(st)
    }
    pub(crate) fn lock_for_edit(&self) -> R<File> {
        let path = self.root.join("studio.lock");
        if canonical(&path)? != path {
            return Err("Verrou redirigé.".into());
        }
        let lock = File::options()
            .read(true)
            .write(true)
            .open(path)
            .map_err(io)?;
        lock.try_lock().map_err(|_| "Projet occupé. Réessaie.")?;
        Ok(lock)
    }
    fn change(&self, edit: impl FnOnce(&mut State) -> R<()>) -> R<State> {
        let _lock = self.lock_for_edit()?;
        let mut st = self.state()?;
        edit(&mut st)?;
        atomic(&self.root, "locations.json", &encode(&st)?)?;
        Ok(st)
    }
    pub fn draft(&self, rev: u64, mut frame: Frame) -> R<State> {
        frame.normalize()?;
        self.region(&frame.dimension)?;
        self.change(|s| {
            if s.revision != rev {
                return Err("Sélection plus récente. Recharge le projet.".into());
            }
            if s.draft.as_ref() != Some(&frame) {
                s.revision = s.revision.checked_add(1).ok_or("Trop de révisions.")?;
                s.draft = Some(frame);
            }
            Ok(())
        })
    }
    pub fn propose(&self, rev: u64, mut frame: Frame, iso: bool) -> R<State> {
        frame.normalize()?;
        self.region(&frame.dimension)?;
        self.change(|s| {
            if rev != s.revision {
                return Err("Proposition périmée.".into());
            }
            s.proposal = Some(Proposal {
                revision: rev,
                frame,
                iso,
            });
            Ok(())
        })
    }
    pub fn overlays(&self, st: &State, frame: &Frame) -> Vec<Bounds> {
        st.history
            .iter()
            .rev()
            .map(|t| &t.plan)
            .chain(st.locations.iter().rev())
            .filter(|p| {
                p.frame.dimension == frame.dimension && p.frame.slate.series == frame.slate.series
            })
            .map(|p| p.frame.bounds())
            .take(6)
            .chain([frame.bounds()])
            .collect()
    }
    pub fn preview(&self, frame: &Frame, iso: bool) -> R<(Vec<u8>, Value)> {
        let region = self.region(&frame.dimension)?;
        revision::safe_chunks(region, frame.bounds())?;
        scout::render(
            region,
            frame.bounds(),
            &self.overlays(&self.state()?, frame),
            iso,
        )
    }
    pub fn inputs_changed(&self, plan: &Plan) -> R<bool> {
        let (source, client, packs) = revision::inputs(self, &plan.frame)?;
        Ok(plan.world_id != self.binding.world_id
            || source != plan.source
            || client != plan.client
            || packs != plan.packs)
    }
    pub fn plan(&self, rev: u64, frame: Frame) -> R<Plan> {
        let state = self.state()?;
        if state.revision != rev || state.draft.as_ref() != Some(&frame) {
            return Err("Le cadre a changé.".into());
        }
        let (source, client, packs) = revision::inputs(self, &frame)?;
        let world_id = self.binding.world_id.clone();
        let id = revision::hash(&encode(&(
            VERSION, &world_id, &source, &client, &packs, &frame, rev,
        ))?);
        let thumbnail = format!("{id}.png");
        Ok(Plan {
            id,
            revision: rev,
            frame,
            world_id,
            source,
            client,
            packs,
            scale: 1,
            thumbnail,
        })
    }
    pub fn save(&self, plan: &Plan, image: &[u8]) -> R<State> {
        self.change(|s| {
            if s.revision != plan.revision || s.draft.as_ref() != Some(&plan.frame) {
                return Err("Aperçu périmé.".into());
            }
            if !s.locations.iter().any(|p| p.id == plan.id) {
                if s.locations.len() >= 256 {
                    return Err("Limite de 256 repérages.".into());
                }
                atomic(&self.root, &plan.thumbnail, image)?;
                s.locations.push(plan.clone());
            }
            Ok(())
        })
    }
    pub fn estimate(&self, plan: &Plan) -> R<Value> {
        takes::estimate(&plan.frame.preset)
    }
}
