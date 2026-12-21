//! Independent native view for a pinned edit. It never opens a live editor.
pub(crate) use super::story::projection::{Snapshot, Sound};
use super::{gpu, terrain};
use crate::{
    map::MaterialColors,
    project::{Project, R, projection::Scene},
};
use eframe::{egui, egui_wgpu::RenderState};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
pub(crate) const RATE: u32 = super::story::FPS;
use super::terrain::Change;

type Key = (String, u64);
type Loaded = (terrain::Mesh, [i32; 3]);

#[derive(Default)]
pub(crate) struct Monitor {
    key: Option<Key>,
    patch: Vec<Change>,
    loading: Option<Load>,
    scene: Option<gpu::Scene>,
    origin: [i32; 3],
    message: Option<String>,
    last_frame: Option<u32>,
}
struct Load {
    cancel: Arc<AtomicBool>,
    work: Option<JoinHandle<R<Loaded>>>,
}
impl Drop for Load {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Monitor {
    pub(crate) fn belongs_to(&self, version: &str, scene: u64) -> bool {
        self.key
            .as_ref()
            .is_some_and(|(id, active)| id == version && *active == scene)
    }

    pub(crate) fn ready(&self) -> bool {
        self.scene.is_some() && self.message.is_none()
    }
    pub(crate) fn error(&self) -> Option<&str> {
        self.message.as_deref()
    }

    pub(crate) fn prepare(
        &mut self,
        ctx: &egui::Context,
        p: &Project,
        target: (&str, &Scene, u32),
        render: Option<RenderState>,
    ) {
        let (version, scene, local) = target;
        let Some((i, _)) = scene.image.cut.locate(local) else {
            return;
        };
        let patch = scene
            .image
            .cut
            .cast
            .patch(Some(scene.image.cut.shots[i].id))
            .into_owned();
        let key = (version.to_owned(), scene.id);
        if self.key.as_ref() != Some(&key) || patch != self.patch {
            self.last_frame = None;
            self.scene = None;
            self.message = None;
            self.key = Some(key);
            self.patch.clone_from(&patch);
            let cancel = Arc::new(AtomicBool::new(false));
            let token = Arc::clone(&cancel);
            let p = p.clone();
            let frame = scene.frame.clone();
            let relief = scene.image.relief.clone();
            let inputs = scene.image.inputs.clone();
            self.loading = Some(Load {
                cancel,
                work: Some(thread::spawn(move || {
                    if p.projection_inputs(&frame)? != inputs {
                        return Err(
                            "Terrain Java ou ressources modifiés depuis la projection.".into()
                        );
                    }
                    let path = p.region(&frame.dimension)?;
                    let preset = &frame.preset;
                    let origin = preset
                        .filters
                        .as_ref()
                        .and_then(|f| f.origin)
                        .ok_or("Origine du cadre absente.")?;
                    let y = preset.y_bounds.filter(|_| preset.crop_y == Some(true));
                    let mut source = terrain::read(
                        path,
                        frame.bounds(),
                        preset.block_bounds,
                        y,
                        origin,
                        &MaterialColors::default(),
                        &token,
                    )?;
                    source.screening_colors(&p, &token)?;
                    source.load(&p);
                    source.apply_relief(&relief)?;
                    let mesh = source.mesh(&patch, &token)?;
                    if mesh.missing != 0 {
                        return Err("Chunks Java manquants dans le cadre de projection.".into());
                    }
                    if token.load(Ordering::Relaxed) || p.projection_inputs(&frame)? != inputs {
                        return Err("Source de projection modifiée pendant le chargement.".into());
                    }
                    Ok((mesh, origin))
                })),
            });
        }
        let Some(load) = self.loading.as_ref() else {
            return;
        };
        if !load.work.as_ref().is_some_and(|job| job.is_finished()) {
            ctx.request_repaint_after(Duration::from_millis(32));
            return;
        }
        let mut load = self.loading.take().unwrap();
        // Completion consumes the handle while the cancellation guard remains scoped.
        let worker = load.work.take().unwrap();
        let result = worker
            .join()
            .unwrap_or_else(|_| Err("Chargement de projection interrompu.".into()))
            .and_then(|(mesh, origin)| {
                let state = render.ok_or("Rendu GPU indisponible.")?;
                self.origin = origin;
                self.scene = Some(gpu::Scene::upload(state, &mesh, origin)?);
                Ok(())
            });
        self.message = result.err();
    }

    pub(crate) fn paint(&mut self, ui: &mut egui::Ui, rect: egui::Rect, shot: &Scene, frame: u32) {
        let Some(native) = &mut self.scene else {
            return;
        };
        let Some((i, offset)) = shot.image.cut.locate(frame) else {
            return;
        };
        let view = shot.image.cut.shot_view(i, offset);
        let width = rect.width().min(rect.height() * view.aspect);
        let size = egui::vec2(width, width / view.aspect);
        let image = egui::Rect::from_center_size(rect.center(), size);
        if self.last_frame != Some(frame) {
            shot.image.cut.cast.draw(native, self.origin, frame);
            self.last_frame = Some(frame);
        }
        native.paint(ui, image, view, 0);
    }
}

#[cfg(test)]
impl Monitor {
    pub(crate) fn witness(&mut self, ctx: &egui::Context, scene: &Scene, at: u32) -> R<Vec<u8>> {
        let native = self.scene.as_mut().ok_or("Projection indisponible.")?;
        let (index, local) = scene.image.cut.locate(at).ok_or("Image absente.")?;
        scene.image.cut.cast.draw(native, self.origin, at);
        let capture = native.capture(ctx, scene.image.cut.shot_view(index, local))?;
        loop {
            if let Some(bytes) = capture.poll(ctx)? {
                return gpu::Capture::encode(capture.size, bytes)
                    .ok_or("Projection PNG illisible.".into());
            }
            thread::sleep(Duration::from_millis(12));
        }
    }
}
