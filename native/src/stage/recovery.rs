//! Session-only terrain comparison. The map draft and camera registry remain authoritative.
use super::*;
use crate::project::{Bounds, canonical};
use std::io::Read;

mod coverage;
mod extension;
type Preview = (Frame, terrain::Source, terrain::Mesh, Vec<terrain::Change>);
pub(super) struct Recovery {
    original: Frame,
    extension: extension::Extension,
    colors: MaterialColors,
    pending: Option<JoinHandle<R<Preview>>>,
    cancel: Arc<AtomicBool>,
    dismissed: bool,
    coverage: coverage::Coverage,
    after: Option<Option<u64>>,
}
impl Drop for Recovery {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
impl Recovery {
    pub(super) fn new(frame: &Frame, colors: MaterialColors) -> Self {
        Self {
            original: frame.clone(),
            extension: Default::default(),
            colors,
            pending: None,
            cancel: Arc::new(AtomicBool::new(false)),
            dismissed: false,
            coverage: coverage::Coverage::default(),
            after: None,
        }
    }
}

// Linear root motion can cross the set even if neither key lies inside it.
fn crosses([x, z, a, b]: Bounds, start: [f64; 3], end: [f64; 3]) -> bool {
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for (axis, min, max) in [(0, x, a), (2, z, b)] {
        let v = start[axis];
        let d = end[axis] - v;
        let (l, r) = (f64::from(min), f64::from(max) + 1.);
        if d == 0. {
            if v < l || v >= r {
                return false;
            }
        } else {
            let (s, t) = ((l - v) / d, (r - v) / d);
            lo = lo.max(s.min(t));
            hi = hi.min(s.max(t));
        }
    }
    lo <= hi
        && [(0, x, a), (2, z, b)].into_iter().all(|(i, l, r)| {
            let v = start[i] + (end[i] - start[i]) * ((lo + hi) * 0.5);
            (f64::from(l)..f64::from(r) + 1.).contains(&v)
        })
}
fn missed(cast: &performance::Cast, area: Bounds) -> Option<Bounds> {
    let mut bounds = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    for item in cast.items.iter().filter(|i| i.actor() && i.visible) {
        let mut last = item.keys.first()?.pos;
        for key in &item.keys {
            if crosses(area, last, key.pos) {
                return None;
            }
            last = key.pos;
            for (i, p) in [last[0], last[2]].into_iter().enumerate() {
                let c = (p.floor() as i32).div_euclid(16);
                bounds[i] = bounds[i].min(c);
                bounds[i + 2] = bounds[i + 2].max(c);
            }
        }
    }
    if bounds[0] == i32::MAX {
        return None;
    }
    for i in 0..2 {
        if bounds[i + 2] - bounds[i] <= 17 {
            bounds[i] = (bounds[i] - 1).max(-1_875_000);
            bounds[i + 2] = (bounds[i + 2] + 1).min(1_874_999);
        }
    }
    Some(bounds)
}
fn area(frame: &Frame) -> Bounds {
    let [x, z, r, b] = frame.bounds();
    frame
        .preset
        .block_bounds
        .unwrap_or([x * 16, z * 16, r * 16 + 15, b * 16 + 15])
}
fn verified(p: &Project, original: &Frame, cancel: &AtomicBool) -> R<Frame> {
    let take = p
        .state()?
        .history
        .into_iter()
        .rev()
        .find(|t| {
            let f = &t.plan.frame;
            let s = &original.slate;
            f.dimension == original.dimension
                && f.slate.series == s.series
                && f.slate.episode == s.episode
                && f.slate.scene == s.scene
                && f.slate.location == s.location
        })
        .ok_or("Aucune prise de cette scène.")?;
    checked_take(p, &take, cancel)?;
    Ok(take.plan.frame)
}
pub(crate) fn checked_take(
    p: &Project,
    take: &crate::project::Take,
    cancel: &AtomicBool,
) -> R<PathBuf> {
    let id = &take.plan.id;
    if id.len() != 64
        || !id.bytes().all(|b| b.is_ascii_hexdigit())
        || take.result["plan_id"] != *id
        || p.inputs_changed(&take.plan)?
    {
        return Err("La prise ne correspond plus aux sources actuelles.".into());
    }
    let path = p.root.join("takes").join(id).join("scene.blend");
    if canonical(&path)? != path || !path.is_file() {
        return Err("Prise introuvable.".into());
    }
    let mut file = std::fs::File::open(&path).map_err(|_| "Prise inaccessible.")?;
    let mut buf = vec![0; 128 * 1024];
    let mut bytes = 0u64;
    let mut hash = Sha256::new();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Comparaison annulée.".into());
        }
        let n = file
            .read(&mut buf)
            .map_err(|_| "Lecture de la prise impossible.")?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        if bytes > 8u64 << 30 {
            return Err("Prise trop lourde.".into());
        }
        hash.update(&buf[..n]);
    }
    if bytes == 0
        || take.result["bytes"] != bytes
        || take.result["sha256"] != format!("{:x}", hash.finalize())
    {
        return Err("Prise modifiée. Le plateau reste inchangé.".into());
    }
    Ok(path)
}
enum Target {
    Extend(Bounds),
    Actors(Bounds),
    Take,
    Original,
}
impl Live {
    fn outside_selection(&self) -> Option<(String, Bounds)> {
        let item = self
            .board
            .doc
            .cut
            .cast
            .items
            .iter()
            .find(|i| Some(i.id) == self.editor.selected && i.actor() && i.visible)?;
        let p = item.context(self.board.doc.pos.head).position;
        let preset = &self.frame.preset;
        let clipped = preset.crop_y == Some(true)
            && preset
                .y_bounds
                .is_some_and(|[lo, hi]| p[1] < f64::from(lo) || p[1] > f64::from(hi) + 1.);
        if !clipped && crosses(area(&self.frame), p, p) {
            return None;
        }
        let x = (p[0].floor() as i32)
            .div_euclid(16)
            .clamp(-1_874_998, 1_874_997);
        let z = (p[2].floor() as i32)
            .div_euclid(16)
            .clamp(-1_874_998, 1_874_997);
        Some((item.name.clone(), [x - 2, z - 2, x + 2, z + 2]))
    }

    pub(super) fn frame_if_loaded(&mut self) -> bool {
        if self.outside_selection().is_some() {
            self.recovery.dismissed = false;
            self.board.pause();
            return true;
        }
        self.frame_selection()
    }
    pub(super) fn recovery_bar(&mut self, ui: &mut egui::Ui) {
        let original = &self.recovery.original;
        let preview = self.frame != *original;
        let outside = missed(&self.board.doc.cut.cast, area(original));
        let missed_selection = self.outside_selection();
        if !preview
            && self.recovery.pending.is_none()
            && ((outside.is_none() && missed_selection.is_none()) || self.recovery.dismissed)
        {
            return;
        }
        let original_bounds = original.bounds();
        let mut target = None;
        egui::Panel::top("set-recovery").show(ui,|ui|{
            ui.horizontal_wrapped(|ui|{
                if self.recovery.pending.is_some(){
                    ui.spinner();
                    ui.label("Vérification et lecture du terrain…");
                    if ui.button("Annuler").clicked(){self.recovery.cancel.store(true,Ordering::Relaxed);}
                    return;
                }
                if preview {
                    ui.strong("Terrain temporaire · carte inchangée");
                }
                if let Some((name,_))=&missed_selection {
                    ui.colored_label(crate::WARN,format!("{name} est hors du terrain chargé."));
                } else if !preview && outside.is_some(){
                    ui.colored_label(crate::WARN,"Acteurs hors du terrain chargé.");
                }
                ui.add_enabled_ui(!self.brush.busy() && !self.brush.compare && self.transfer.is_none() && !self.dirty(),|ui|{
                    if let Some((name,b))=&missed_selection && ui.button(format!("Charger autour de {name}")).on_hover_text("Afficher temporairement 5 × 5 chunks du même monde. Les acteurs ne sont pas déplacés.").clicked(){target=Some(Target::Actors(*b));}
                    if missed_selection.is_none() && let Some(b)=outside && (b!=self.frame.bounds() || self.frame.preset.block_bounds.is_some()) && ui.button("Cadrer les acteurs").on_hover_text(format!("Trajectoires · {b:?} en chunks")).clicked(){target=Some(Target::Actors(b));}
                    if ui.button("Comparer la prise vérifiée").on_hover_text("Recharger les bornes de la dernière prise de cette scène avec le terrain Java actuel. Aucun changement de brouillon.").clicked(){target=Some(Target::Take);}
                    if preview && ui.button("Retour au brouillon").on_hover_text(format!("Retrouver ma vue et les chunks {original_bounds:?}")).clicked(){target=Some(Target::Original);}
                });
                if !preview && ui.small_button("Ignorer").clicked(){self.recovery.dismissed=true;}
            });
        });
        if let Some(t) = target {
            self.request_terrain(t);
        }
    }
    fn request_terrain(&mut self, target: Target) {
        self.board.pause();
        if !matches!(target, Target::Extend(_)) {
            self.recovery.extension.proposal = None;
        }
        self.recovery.after = Some(if matches!(target, Target::Original) {
            None
        } else {
            self.editor.selected
        });
        let mut frame = self.recovery.original.clone();
        let p = self.project.clone();
        let colors = self.recovery.colors.clone();
        let cut = &self.board.doc.cut;
        let shot = cut
            .locate(self.board.doc.pos.head)
            .map(|(i, _)| cut.shots[i].id);
        let changes = cut.cast.patch(shot).into_owned();
        self.recovery.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.recovery.cancel.clone();
        self.recovery.pending = Some(thread::spawn(move || {
            match target {
                Target::Extend(b) => {
                    frame.preset.bounds = Some(b);
                    frame.preset.block_bounds = None;
                    frame.normalize()?;
                }
                Target::Actors(b) => {
                    frame.preset.bounds = Some(b);
                    frame.preset.block_bounds = None;
                    frame.preset.crop_y = Some(false);
                    frame.normalize()?;
                }
                Target::Take => frame = verified(&p, &frame, &cancel)?,
                Target::Original => {}
            }
            let origin = frame
                .preset
                .filters
                .as_ref()
                .and_then(|f| f.origin)
                .ok_or("Origine absente.")?;
            let y = frame
                .preset
                .y_bounds
                .filter(|_| frame.preset.crop_y == Some(true));
            let mut source = terrain::read(
                p.region(&frame.dimension)?,
                frame.bounds(),
                frame.preset.block_bounds,
                y,
                origin,
                &colors,
                &cancel,
            )?;
            source.load(&p);
            let mesh = source.mesh(&changes, &cancel)?;
            Ok((frame, source, mesh, changes))
        }));
    }
    pub(super) fn poll_recovery(&mut self, ui: &egui::Ui, state: Option<&RenderState>) {
        let Some(job) = self.recovery.pending.as_ref() else {
            return;
        };
        if !job.is_finished() {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
            return;
        }
        let result = self
            .recovery
            .pending
            .take()
            .unwrap()
            .join()
            .unwrap_or_else(|_| Err("Lecture interrompue.".into()));
        if self.recovery.cancel.load(Ordering::Relaxed) {
            return;
        }
        let result = result.and_then(|(frame, source, mesh, changes)| {
            let cut = &self.board.doc.cut;
            let shot = cut
                .locate(self.board.doc.pos.head)
                .map(|(i, _)| cut.shots[i].id);
            if self.brush.busy()
                || self.brush.compare
                || changes != cut.cast.patch(shot).as_ref()
                || self.transfer.is_some()
            {
                return Err("Terrain en cours de modification. Réessaie.".into());
            }
            let origin = frame
                .preset
                .filters
                .as_ref()
                .and_then(|f| f.origin)
                .ok_or("Origine absente.")?;
            self.scene = gpu::Scene::upload(state.ok_or("GPU absent.")?.clone(), &mesh, origin)?;
            self.floor = performance::Floor::new(&mesh, origin);
            (self.home, self.home_distance) = motion::overview(&mesh, origin);
            self.brush = brush::Brush::new(source, changes);
            self.frame = frame;
            self.quads = mesh.indices.len() / 6;
            self.missing = mesh.missing;
            Ok(())
        });
        if let Err(e) = result {
            self.board.error(e);
        } else if let Some(id) = self.recovery.after.take() {
            self.solo = false;
            if self.frame == self.recovery.original {
                if let Some((view, distance)) = self.rig.draft_view.take() {
                    self.rig.free = view;
                    self.distance = distance;
                    self.last_input = Some(Instant::now());
                    return;
                }
            } else {
                self.rig
                    .draft_view
                    .get_or_insert((self.rig.free, self.distance));
            }
            if id.is_none()
                || id != self.editor.selected
                || self.outside_selection().is_some()
                || !self.frame_selection()
            {
                self.rig.free = self.home;
                self.distance = self.home_distance;
            }
            self.last_input = Some(Instant::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "GX_RECOVERY_DEMO requires a disposable copy of the Studio 1.4.1 Vallée draft"]
    fn compare_valley_draft_with_take() {
        let dir = PathBuf::from(std::env::var_os("GX_RECOVERY_DEMO").unwrap());
        let tools = crate::Tools::discover(
            None,
            None,
            None,
            std::env::var_os("GX_PIPELINE").map(PathBuf::from),
        )
        .unwrap();
        let p = Project::open(&dir, tools).unwrap();
        let draft = p.state().unwrap().draft.unwrap();
        assert_eq!(draft.bounds(), [155, -57, 155, -57]);
        let rig = Rig::open(&p, &draft, View::default()).unwrap();
        let before = std::fs::read(rig.record_path()).unwrap();
        let board = story::Board::open(&p, &rig, None).unwrap();
        let cast = &board.doc.cut.cast;
        let actors = missed(cast, area(&draft)).expect("actors outside draft");
        let mut framed = draft.clone();
        framed.preset.bounds = Some(actors);
        framed.preset.block_bounds = None;
        framed.normalize().unwrap();
        assert!(missed(cast, area(&framed)).is_none());
        let token = AtomicBool::new(false);
        let take = verified(&p, &draft, &token).unwrap();
        assert_eq!(take.bounds(), [175, -64, 187, -54]);
        assert!(rig.matches(&p, &take));
        assert!(missed(cast, area(&take)).is_none());
        for frame in [&framed, &take, &draft] {
            let origin = frame.preset.filters.as_ref().unwrap().origin.unwrap();
            let source = terrain::read(
                p.region(&frame.dimension).unwrap(),
                frame.bounds(),
                frame.preset.block_bounds,
                None,
                origin,
                &MaterialColors::default(),
                &token,
            )
            .unwrap();
            assert!(
                !source
                    .mesh(&cast.changes, &token)
                    .unwrap()
                    .indices
                    .is_empty()
            );
        }
        let mut other = draft.clone();
        other.slate.scene.push('!');
        assert!(verified(&p, &other, &token).is_err());
        other = draft.clone();
        other.slate.location.push('!');
        assert!(verified(&p, &other, &token).is_err());
        assert_eq!(std::fs::read(rig.record_path()).unwrap(), before);
        assert_eq!(p.state().unwrap().draft.unwrap(), draft);
    }
    #[test]
    fn valley_and_late_entrances() {
        let mut cast = performance::Cast::default();
        assert_eq!(missed(&cast, [0, 0, 15, 15]), None);
        cast=serde_json::from_str(r#"{"edition":1,"next":2,"items":[{"id":1,"name":"A","model":0,"keys":[{"at":0,"start":0,"pos":[2958.9,120,-980.8],"yaw":0,"clip":1,"speed":1}],"scale":1,"visible":true,"locked":true,"link":null}]}"#).unwrap();
        cast.validate().unwrap();
        assert_eq!(
            missed(&cast, [2480, -912, 2495, -897]),
            Some([183, -63, 185, -61])
        );
        assert_eq!(missed(&cast, [2800, -1024, 3007, -849]), None);
        let mut next = cast.items[0].keys[0].clone();
        next.at = 168;
        next.pos = [2450., 120., -905.];
        cast.items[0].keys[0].pos = [2510., 120., -905.];
        cast.items[0].keys.push(next);
        assert_eq!(missed(&cast, [2480, -912, 2495, -897]), None);
        cast.items[0].visible = false;
        assert_eq!(missed(&cast, [0, 0, 15, 15]), None);
    }
}
