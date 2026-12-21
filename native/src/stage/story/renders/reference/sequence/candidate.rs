//! A verified return remains separate from the active edit until adoption.
use super::*;
use eframe::egui::Button;

const TARGET_CHANGED: &str = "Retour périmé · le cadrage, le montage ou le jeu a changé.";
const CONFLICT: &str = "Un autre retour est enregistré pour ce plan. Recharge la comparaison.";

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    source: Source,
    scene: String,
    language: String,
    shot: u64,
    camera: u64,
    camera_revision: u64,
    cut_revision: u64,
    aspect: f32,
    fps: u32,
    manifest: Manifest,
}

impl Receipt {
    fn new(board: &mut Board, src: Source, index: usize) -> ResultOf<Self> {
        let doc = &board.doc;
        let s = &doc.cut.shots[index];
        let count = src.frames.ok_or(OUTSIDE_SEQUENCE)?;
        let first = numbered(&src.path)?.first;
        let start = doc.cut.start(index);
        let trim = (start + 1)
            .checked_sub(first)
            .filter(|&trim| trim + s.frames <= count)
            .ok_or("La numérotation Blender ne couvre pas toute la plage du plan.")?;
        let key = binding(doc, s, &src)?;
        let record = Self {
            source: src,
            scene: doc.scope.clone(),
            language: doc.cut.language().to_owned(),
            shot: s.id,
            camera: s.camera.id,
            camera_revision: s.camera.revision,
            cut_revision: doc.revision,
            aspect: s.camera.view.aspect,
            fps: crate::stage::story::FPS,
            manifest: Manifest {
                stamp: Stamp {
                    version: 1,
                    binding: key,
                    camera: camera(s)?,
                    animation: board.renders.checks.animation(&doc.cut.cast)?,
                    start,
                    frames: s.frames,
                    png: [0; 32],
                    media: None,
                },
                count,
                trim,
            },
        };
        record.matches(doc, &mut board.renders.checks)?;
        Ok(record)
    }

    fn matches(&self, doc: &Document, checks: &mut Checks) -> ResultOf<usize> {
        if self.scene != doc.scope
            || self.language != doc.cut.language()
            || self.fps != 24
            || self.cut_revision == 0
        {
            return Err(TARGET_CHANGED.into());
        }
        let index = doc
            .cut
            .shots
            .iter()
            .position(|s| s.id == self.shot)
            .ok_or(TARGET_CHANGED)?;
        let s = &doc.cut.shots[index];
        self.source.validate()?;
        let start = doc.cut.start(index);
        if self.manifest.stamp.version != 1
            || self.source.frames != Some(self.manifest.count)
            || self
                .manifest
                .trim
                .checked_add(s.frames)
                .is_none_or(|end| end > self.manifest.count)
            || numbered(&self.source.path)?
                .first
                .checked_add(self.manifest.trim)
                != Some(start + 1)
            || self.manifest.stamp.binding != binding(doc, s, &self.source)?
            || self.camera != s.camera.id
            || self.camera_revision != s.camera.revision
            || self.aspect != s.camera.view.aspect
        {
            return Err(TARGET_CHANGED.into());
        }
        checks.matches(&self.manifest.stamp, doc, index)?;
        Ok(index)
    }
}

fn name(doc: &Document, index: usize) -> ResultOf<String> {
    let shot = &doc.cut.shots[index];
    let key = hash(&(
        &doc.scope,
        doc.cut.language(),
        shot.id,
        shot.camera.view.aspect.to_bits(),
    ))?;
    Ok(format!("retour-a-revoir-{:x}.json", Sha256::digest(key)))
}

fn load_receipt(root: &Path, name: &str) -> ResultOf<Option<Receipt>> {
    let path = root.join(name);
    match path.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Ok(m) if ordinary_file(&m) && m.len() <= 8192 && canonical(&path)? == path => {
            crate::project::read(&path).map(Some)
        }
        _ => Err("Reçu du retour Blender indisponible.".into()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Prepare,
    Verify,
    Adopt,
}

struct Outcome {
    action: Action,
    name: String,
    receipt: Receipt,
    prior: Option<Receipt>,
    proofs: Arc<[Proof]>,
}

struct Job {
    cancel: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<ResultOf<Outcome>>>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub(in crate::stage::story) struct ReturnDesk {
    slot: Option<String>,
    receipt: Option<Receipt>,
    proofs: Option<Arc<[Proof]>>,
    job: Option<Job>,
    message: String,
}

impl Board {
    fn refresh_return(&mut self, p: &Project, index: usize) -> ResultOf<()> {
        let slot = name(&self.doc, index)?;
        if self.blender_return.slot.as_ref() == Some(&slot) {
            return Ok(());
        }
        let saved = load_receipt(&p.root, &slot)?;
        self.blender_return.slot = Some(slot);
        self.blender_return.proofs = None;
        self.blender_return.message.clear();
        self.blender_return.receipt = saved;
        Ok(())
    }

    fn check_return(
        &mut self,
        p: &Project,
        index: usize,
        receipt: Receipt,
        action: Action,
    ) -> ResultOf<()> {
        if self.blender_return.job.is_some()
            || self.playing.is_some()
            || self.pending
            || self.conflict
        {
            return Err("Arrête la lecture et enregistre le plan avant le contrôle.".into());
        }
        let slot = name(&self.doc, index)?;
        if receipt.matches(&self.doc, &mut self.renders.checks)? != index {
            return Err(TARGET_CHANGED.into());
        }
        if action == Action::Prepare
            && let Some(src) = &self.doc.cut.shots[index].source
            && src.path == receipt.source.path
        {
            return Err("Choisis un dossier de rendu distinct de la référence retenue.".into());
        }
        let prior = load_receipt(&p.root, &slot)?;
        if action != Action::Prepare && prior.as_ref() != Some(&receipt) {
            return Err(CONFLICT.into());
        }
        let root = p.root.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let worker = std::thread::Builder::new()
            .name("blender-preview-return".into())
            .spawn(move || {
                let verified = scan(
                    &root,
                    &receipt.source,
                    receipt.manifest.clone(),
                    (action == Action::Prepare).then_some(receipt.aspect),
                    &flag,
                )?;
                Ok(Outcome {
                    action,
                    name: slot,
                    receipt: Receipt {
                        manifest: verified.manifest,
                        ..receipt
                    },
                    prior,
                    proofs: verified.proofs,
                })
            })
            .map_err(|_| "Contrôle du retour indisponible.")?;
        self.blender_return.job = Some(Job {
            cancel,
            worker: Some(worker),
        });
        self.blender_return.message.clear();
        Ok(())
    }

    pub(in crate::stage) fn poll_blender_return(&mut self, p: &Project, ctx: &egui::Context) {
        let Some(job) = &self.blender_return.job else {
            return;
        };
        if job
            .worker
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
        {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let mut job = self.blender_return.job.take().unwrap();
        let result = if job.cancel.load(Ordering::Relaxed) {
            Err(INTERRUPTED.into())
        } else {
            job.worker
                .take()
                .ok_or_else(|| INTERRUPTED.to_string())
                .and_then(|worker| worker.join().unwrap_or_else(|_| Err(INTERRUPTED.into())))
                .and_then(|outcome| self.finish_return(p, outcome))
        };
        if let Err(e) = result {
            self.blender_return.message = e;
        }
        ctx.request_repaint();
    }

    fn finish_return(&mut self, p: &Project, outcome: Outcome) -> ResultOf<()> {
        let Outcome {
            action,
            name,
            receipt,
            prior,
            proofs,
        } = outcome;
        let index = receipt.matches(&self.doc, &mut self.renders.checks)?;
        let scope = self.doc.scope.clone();
        let check = || -> ResultOf<()> {
            let saved = Document::load(&p.root, &scope)?;
            receipt.matches(&saved, &mut Checks::default())?;
            if load_receipt(&p.root, &name)? != prior {
                return Err(CONFLICT.into());
            }
            Ok(())
        };
        match action {
            Action::Prepare => {
                let _lock = p.lock_for_edit()?;
                p.state()?;
                check()?;
                atomic(
                    &p.root,
                    &name,
                    &serde_json::to_vec(&receipt).map_err(|_| INVALID)?,
                )?;
            }
            Action::Verify => check()?,
            Action::Adopt => {
                self.edit_saved(p, |cut, _| {
                    check()?;
                    let shot = &mut cut.shots[index];
                    if shot.source.as_ref() == Some(&receipt.source) && shot.trim == receipt.manifest.trim {
                        return Err("Ce retour est déjà retenu.".into());
                    }
                    let slot = filename(receipt.manifest.stamp.binding);
                    let existing = load_manifest(&p.root, receipt.manifest.stamp.binding)?;
                    if existing.as_ref().is_some_and(|v| v != &receipt.manifest) {
                        return Err("Ce fichier identifie une autre version retenue. Garde des dossiers séparés.".into());
                    }
                    if existing.is_none() {
                        atomic(&p.root, &slot, &serde_json::to_vec(&receipt.manifest).map_err(|_| INVALID)?)?;
                    }
                    shot.source = Some(receipt.source.clone());
                    shot.trim = receipt.manifest.trim;
                    Ok(())
                })?;
                let target = Target::new(&p.root, &self.doc, index)?;
                self.renders.sequences.record(
                    target,
                    Ok(Some(Verified {
                        manifest: receipt.manifest.clone(),
                        proofs: proofs.clone(),
                    })),
                );
                self.renders.clear();
            }
        }
        self.blender_return.slot = Some(name);
        self.blender_return.receipt = Some(receipt);
        self.blender_return.proofs = Some(proofs);
        self.blender_return.message = if action == Action::Adopt {
            "Retour retenu · Ctrl+Z pour annuler.".into()
        } else {
            String::new()
        };
        Ok(())
    }

    pub(in crate::stage::story) fn blender_return_panel(
        &mut self,
        ui: &mut egui::Ui,
        p: &Project,
        index: usize,
        local: u32,
    ) {
        ui.collapsing("Retour de production", |ui| {
            if let Err(e) = self.refresh_return(p, index) {
                ui.colored_label(crate::WARN, e);
                return;
            }
            let ready = self.playing.is_none() && !self.pending && !self.conflict;
            if let Some(job) = &self.blender_return.job {
                ui.spinner();
                if ui.button("Annuler le contrôle").clicked() {
                    job.cancel.store(true, Ordering::Relaxed);
                }
                return;
            }
            if ui
                .add_enabled(ready, Button::new("Comparer une séquence Blender…"))
                .clicked()
            {
                let result = self.renders.choose(&p.root, true).and_then(|src| {
                    if let Some(src) = src {
                        let record = Receipt::new(self, src, index)?;
                        self.check_return(p, index, record, Action::Prepare)?;
                    }
                    Ok(())
                });
                if let Err(e) = result {
                    self.blender_return.message = e;
                }
            }
            if ui.small_button("Actualiser les retours").clicked() {
                self.blender_return.slot = None;
                self.blender_return.receipt = None;
                self.blender_return.proofs = None;
            }
            if let Some(record) = self.blender_return.receipt.clone() {
                self.return_comparison(ui, p, index, local, record, ready);
            }
            if !self.blender_return.message.is_empty() {
                ui.label(&self.blender_return.message);
            }
        });
    }

    fn return_comparison(
        &mut self,
        ui: &mut egui::Ui,
        p: &Project,
        index: usize,
        local: u32,
        receipt: Receipt,
        ready: bool,
    ) {
        if receipt.matches(&self.doc, &mut self.renders.checks).ok() != Some(index) {
            ui.colored_label(crate::WARN, TARGET_CHANGED);
            return;
        }
        let shot = &self.doc.cut.shots[index];
        let accepted =
            shot.source.as_ref() == Some(&receipt.source) && shot.trim == receipt.manifest.trim;
        ui.strong(if accepted { "Retenu" } else { "À revoir" });
        let start = receipt.manifest.stamp.start;
        ui.label(format!(
            "P{:02} · CAM {:02} r{} · format {:.3}",
            receipt.shot, receipt.camera, receipt.camera_revision, receipt.aspect
        ));
        ui.label(format!(
            "Blender i{}–{} · 24 i/s · montage r{}",
            start + 1,
            start + receipt.manifest.stamp.frames,
            receipt.cut_revision
        ));
        ui.weak(receipt.source.label());
        if let Some(proofs) = &self.blender_return.proofs {
            let offset = receipt.manifest.trim + local;
            let proof = proofs.get(offset as usize).copied();
            let rect = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 128.), egui::Sense::hover())
                .0;
            if let Err(e) =
                self.renders
                    .paint(ui, rect, &p.root, &receipt.source, offset, [proof, None])
            {
                ui.colored_label(crate::WARN, e);
            }
        }
        if !accepted && shot.source.is_some() {
            ui.weak("Référence retenue");
            let rect = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 96.), egui::Sense::hover())
                .0;
            if let Err(e) = self
                .renders
                .paint_plan(ui, rect, &p.root, &self.doc, index, local)
            {
                ui.colored_label(crate::WARN, e);
            }
        }
        if ui
            .add_enabled(ready, Button::new("Revérifier le candidat"))
            .clicked()
            && let Err(e) = self.check_return(p, index, receipt.clone(), Action::Verify)
        {
            self.blender_return.message = e;
        }
        if !accepted
            && ui
                .add_enabled(
                    ready && self.blender_return.proofs.is_some(),
                    Button::new("Retenir le retour vérifié"),
                )
                .clicked()
            && let Err(e) = self.check_return(p, index, receipt, Action::Adopt)
        {
            self.blender_return.message = e;
        }
    }
}

#[cfg(test)]
impl crate::stage::Stage {
    pub(crate) fn prepare_return_rehearsal(&mut self, head: u32) {
        let live = self.live.as_mut().unwrap();
        live.board.seek(head);
        live.board.switch(crate::stage::Mode::Board);
        assert!(live.board.flush(&live.project));
    }

    pub(crate) fn compare_return_rehearsal(&mut self, path: &Path) -> ResultOf<()> {
        let live = self.live.as_mut().unwrap();
        let board = &mut live.board;
        let (index, _) = board.current().unwrap();
        let src = discover(&live.project.root, path, true)?;
        let record = Receipt::new(board, src, index)?;
        board.check_return(&live.project, index, record, Action::Prepare)
    }

    pub(crate) fn return_rehearsal_state(&mut self) -> (Option<String>, bool, bool) {
        let live = self.live.as_mut().unwrap();
        let board = &mut live.board;
        board.poll_blender_return(&live.project, &egui::Context::default());
        let Some((index, _)) = board.current() else {
            return (None, false, false);
        };
        board.refresh_return(&live.project, index).unwrap();
        (
            board.doc.cut.shots[index]
                .source
                .as_ref()
                .map(Source::label),
            board.blender_return.receipt.is_some(),
            board.blender_return.job.is_some(),
        )
    }

    pub(crate) fn adopt_return_rehearsal(&mut self) -> ResultOf<()> {
        let live = self.live.as_mut().unwrap();
        let board = &mut live.board;
        let (index, _) = board.current().unwrap();
        let receipt = board
            .blender_return
            .receipt
            .clone()
            .ok_or("Return absent")?;
        board.check_return(&live.project, index, receipt, Action::Adopt)
    }
}
