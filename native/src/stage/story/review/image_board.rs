//! Compose a scroll-independent PNG from the current storyboard layout.
use super::*;
use board_view::{Caption, Grid, Panel};
use eframe::egui::{ColorImage, TextureHandle};
use std::{
    sync::Arc,
    thread::{self, JoinHandle},
};

const MAX_PANELS: usize = 24;
const MAX_HEIGHT: f32 = 4096.;
const MARGIN: f32 = 12.;

#[derive(Default)]
pub(in crate::stage::story) struct BoardImage {
    pub(in crate::stage::story) grid: Grid,
    pub(in crate::stage::story) notes: bool,
    dialog: Option<Dialog>,
    #[cfg(test)]
    test_target: Option<PathBuf>,
}

struct Dialog {
    range: std::ops::RangeInclusive<usize>,
    notes: bool,
    state: Phase,
    message: String,
}

#[derive(Default)]
enum Phase {
    #[default]
    Choose,
    Gather(Box<Gather>),
    Compose(gpu::Capture),
    Preview(Preview),
    Save(Preview, JoinHandle<R<PathBuf>>),
}

struct Gather {
    revision: u64,
    grid: Grid,
    title: String,
    notes: bool,
    panels: Vec<Panel>,
    images: Vec<ColorImage>,
    capture: Option<gpu::Checked>,
    file: Option<JoinHandle<R<renders::Pixels>>>,
}

struct Preview {
    texture: TextureHandle,
    pixels: Arc<[u8]>,
    size: [u32; 2],
}

impl Live {
    pub(in crate::stage::story) fn open_image_board(&mut self) {
        let board = &mut self.board;
        let count = board_view::panels(&board.doc.cut).len();
        if count == 0 {
            return;
        }
        board.pause();
        if board.flush(&self.project) {
            board.image_board.dialog = Some(Dialog {
                range: 1..=count.min(MAX_PANELS),
                notes: board.image_board.notes,
                state: Phase::Choose,
                message: String::new(),
            });
        }
    }

    pub(in crate::stage) fn image_board_dialog(&mut self, ui: &mut Ui) -> bool {
        let Some(mut dialog) = self.board.image_board.dialog.take() else {
            return false;
        };
        let ctx = ui.ctx();
        let limit = ctx.content_rect().width();
        let selection = board_view::panels(&self.board.doc.cut);
        let mut start = false;
        let mut save = false;
        let mut back = false;
        let id = egui::Id::unique("storyboard-png");
        let anchor = egui::Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0., 58.));
        let modal = egui::Modal::new(id).area(anchor).show(ctx, |ui| {
            ui.set_width((limit - 66.).clamp(236., 1000.));
            ui.heading("Exporter l’image du storyboard");
            match &dialog.state {
                Phase::Choose => {
                    let mut first = *dialog.range.start();
                    let mut last = *dialog.range.end();
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Vignettes");
                        ui.add(egui::DragValue::new(&mut first).range(1..=last));
                        ui.label("à");
                        ui.add(egui::DragValue::new(&mut last).range(first..=selection.len()));
                    });
                    dialog.range = first..=last;
                    ui.checkbox(&mut dialog.notes, "Afficher les annotations");
                    let count = last - first + 1;
                    if count > MAX_PANELS {
                        ui.weak(format!("Choisis jusqu’à {MAX_PANELS} vignettes par image."));
                    }
                    start = ui
                        .add_enabled(count <= MAX_PANELS, Button::new("Préparer l’aperçu"))
                        .clicked();
                }
                Phase::Gather(gather) => {
                    ui.add(
                        egui::ProgressBar::new(
                            gather.images.len() as f32 / gather.panels.len() as f32,
                        )
                        .text(format!(
                            "{} / {}",
                            gather.images.len(),
                            gather.panels.len()
                        )),
                    );
                }
                Phase::Compose(_) => {
                    ui.spinner();
                }
                Phase::Preview(preview) => {
                    let size = preview.texture.resolution_vec2();
                    let width = ui.available_width();
                    let scale = (width / size.x).min(1.);
                    ui.horizontal_wrapped(|ui| {
                        save = ui.button("Enregistrer le PNG…").clicked();
                        back = ui.button("Modifier la sélection").clicked();
                        ui.monospace(format!("{} × {} px", preview.size[0], preview.size[1]));
                    });
                    save |=
                        ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, Key::S));
                    egui::ScrollArea::vertical()
                        .max_height(ctx.content_rect().height() * 0.62)
                        .show(ui, |ui| {
                            ui.image((preview.texture.id(), size * scale));
                        });
                }
                Phase::Save(..) => {
                    ui.spinner();
                }
            }
            if !dialog.message.is_empty() {
                ui.colored_label(WARN, &dialog.message);
            }
            ui.button("Fermer").clicked()
        });
        let escape = ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::Escape));
        if escape && matches!(dialog.state, Phase::Preview(_)) {
            back = true;
        } else if (escape || modal.inner || modal.should_close())
            && !matches!(dialog.state, Phase::Save(..))
        {
            self.stage_frame();
            return true;
        }

        if start {
            dialog.message.clear();
            self.board.image_board.notes = dialog.notes;
            dialog.state = Phase::Gather(Box::new(Gather {
                revision: self.board.doc.revision,
                grid: self.board.image_board.grid,
                title: self.frame.slate.scene.clone(),
                notes: dialog.notes,
                panels: selection[*dialog.range.start() - 1..*dialog.range.end()].to_vec(),
                images: Vec::new(),
                capture: None,
                file: None,
            }));
        } else if back {
            dialog.state = Phase::Choose;
            dialog.message.clear();
        } else if save
            && let Phase::Preview(_) = dialog.state
            && let Some(path) = self.choose_board_png()
            && let Phase::Preview(preview) = std::mem::take(&mut dialog.state)
        {
            let protected = std::iter::once(self.project.binding.world.clone())
                .chain(self.project.binding.assets.clone())
                .chain(self.project.binding.packs.clone())
                .collect::<Vec<_>>();
            let ctx = ctx.clone();
            let pixels = preview.pixels.clone();
            let size = preview.size;
            dialog.state = Phase::Save(
                preview,
                thread::spawn(move || {
                    let result = publish(&path, size, &pixels, &protected);
                    ctx.request_repaint();
                    result
                }),
            );
        }
        let status = self.image_board_step(ctx, &mut dialog);
        if let Err(error) = status {
            dialog.message = error;
            dialog.state = Phase::Choose;
            self.stage_frame();
        }
        if matches!(
            dialog.state,
            Phase::Gather(_) | Phase::Compose(_) | Phase::Save(..)
        ) {
            ctx.request_repaint_after(Duration::from_millis(20));
        }
        self.board.image_board.dialog = Some(dialog);
        true
    }

    fn choose_board_png(&mut self) -> Option<PathBuf> {
        #[cfg(test)]
        if let Some(path) = self.board.image_board.test_target.take() {
            return Some(path);
        }
        rfd::FileDialog::new()
            .set_title("Enregistrer l’image du storyboard")
            .add_filter("Image PNG", &["png"])
            .set_file_name(format!("Storyboard-r{}.png", self.board.doc.revision))
            .save_file()
    }

    fn image_board_step(&mut self, ctx: &egui::Context, dialog: &mut Dialog) -> R<()> {
        match &mut dialog.state {
            Phase::Gather(gather) => {
                if gather.revision != self.board.doc.revision
                    || self.board.pending
                    || self.board.playing.is_some()
                    || self.brush.busy()
                    || self.brush.compare
                {
                    return Err("Le storyboard a changé. Prépare un nouvel aperçu.".into());
                }
                if gather.step(self, ctx)? {
                    dialog.state = Phase::Compose(gather.compose(self, ctx)?);
                    self.stage_frame();
                }
            }
            Phase::Compose(capture) => {
                if let Some(pixels) = capture.poll(ctx)? {
                    let size = capture.size;
                    let image =
                        ColorImage::from_rgba_unmultiplied(size.map(|v| v as usize), &pixels);
                    let texture = ctx.load_texture(
                        "Aperçu de la planche",
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    dialog.state = Phase::Preview(Preview {
                        size,
                        pixels: pixels.into(),
                        texture,
                    });
                }
            }
            Phase::Save(_, worker) if worker.is_finished() => {
                let Phase::Save(preview, worker) = std::mem::take(&mut dialog.state) else {
                    unreachable!()
                };
                dialog.state = Phase::Preview(preview);
                match worker
                    .join()
                    .unwrap_or_else(|_| Err("Enregistrement de la planche interrompu.".into()))
                {
                    Ok(path) => {
                        dialog.message =
                            format!("Image enregistrée · {}", crate::display_name(&path));
                        self.board.review = Some(path);
                    }
                    Err(error) => dialog.message = error,
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl Gather {
    fn step(&mut self, live: &mut Live, ctx: &egui::Context) -> R<bool> {
        let panel = self.panels[self.images.len()];
        let at = live.board.doc.cut.start(panel.shot) + panel.local;
        let shot = live.board.doc.cut.shots[panel.shot].id;
        self.step_panel(live, ctx, panel, at)
            .map_err(|reason| format!("P{shot:02} · i{} · {reason}", panel.local))?;
        Ok(self.images.len() == self.panels.len())
    }

    fn step_panel(&mut self, live: &mut Live, ctx: &egui::Context, panel: Panel, at: u32) -> R<()> {
        if let Some(capture) = &mut self.capture {
            if let Some(pixels) = capture.poll(ctx, &live.scene)? {
                self.images.push(ColorImage::from_rgba_unmultiplied(
                    capture.size.map(|v| v as usize),
                    &pixels,
                ));
                self.capture = None;
            }
        } else if let Some(file) = &self.file {
            if file.is_finished() {
                let (image, _) = self
                    .file
                    .take()
                    .unwrap()
                    .join()
                    .map_err(|_| "Lecture du PNG interrompue.")??;
                self.images.push(image);
            }
        } else {
            let root = &live.project.root;
            match live
                .board
                .renders
                .panel_input(root, &live.board.doc, panel)?
            {
                renders::PanelInput::Stage => self.capture = Some(live.delivery_frame(ctx, at)?),
                renders::PanelInput::Pending => {}
                input @ renders::PanelInput::File(..) => {
                    let root = root.clone();
                    self.file = Some(thread::spawn(move || input.load(&root)));
                }
            }
        }
        Ok(())
    }

    fn compose(&mut self, live: &mut Live, ctx: &egui::Context) -> R<gpu::Capture> {
        let composition = egui::Context::default();
        theme::copy_board_style(ctx, &composition);
        let grid = self.grid;
        let width = 2. * MARGIN
            + grid.columns as f32 * grid.width
            + (grid.columns - 1) as f32 * board_view::GAP;
        let textures = std::mem::take(&mut self.images)
            .into_iter()
            .map(|pixels| {
                composition.load_texture("Vignette", pixels, egui::TextureOptions::LINEAR)
            })
            .collect::<Vec<_>>();
        let doc = &live.board.doc;
        let cut = &doc.cut;
        let fingerprint = live.board.desk.fingerprint(cut);
        let drawings = self
            .panels
            .iter()
            .map(|panel| {
                let s = &cut.shots[panel.shot];
                if self.notes
                    && panel.primary
                    && let Some(id) = s.drawing()
                {
                    return cards::read(&live.project.root, id)
                        .map_err(|e| format!("P{:02} · {e}", s.id));
                }
                Ok(Vec::new())
            })
            .collect::<R<Vec<_>>>()?;
        let mut bottom = MAX_HEIGHT;
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(width, MAX_HEIGHT),
            )),
            ..Default::default()
        };
        // This is output density, not a UI zoom that changes the logical clip rectangle.
        input
            .viewports
            .get_mut(&input.viewport_id)
            .unwrap()
            .native_pixels_per_point = Some(2.);
        let output = composition.run_ui(input, |ui| {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::NONE
                        .inner_margin(MARGIN)
                        .fill(board_view::BACKGROUND),
                )
                .show(ui, |ui| {
                    grid.header(ui, &self.title, doc.revision);
                    ui.separator();
                    for (line, row) in self.panels.chunks(grid.columns).enumerate() {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = board_view::GAP;
                            for (column, &panel) in row.iter().enumerate() {
                                let index = line * grid.columns + column;
                                let shot = &cut.shots[panel.shot];
                                let state = board_view::status(
                                    shot,
                                    &fingerprint,
                                    cut.start(panel.shot),
                                    &live.rig.cameras,
                                );
                                let caption =
                                    Caption::new(ui, grid.width, shot, panel, &state, self.notes);
                                let (rect, _) = ui.allocate_exact_size(
                                    vec2(grid.width, 23. + grid.width * 0.52 + caption.height),
                                    egui::Sense::hover(),
                                );
                                let frame = board_view::card(ui, rect, shot, &caption, false);
                                let texture = &textures[index];
                                let p = ui.painter_at(rect);
                                let aspect = cut.shot_view(panel.shot, panel.local).aspect;
                                let camera = motion::fit(frame, aspect);
                                let image = motion::fit(camera, texture.aspect_ratio());
                                p.image(
                                    texture.id(),
                                    image,
                                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                                    C::WHITE,
                                );
                                if self.notes {
                                    board_view::ink(&p, camera, shot, &drawings[index]);
                                }
                                board_view::border(
                                    ui,
                                    rect,
                                    Stroke::new(1., C::from_rgb(60, 73, 89)),
                                );
                            }
                        });
                        ui.add_space(6.);
                    }
                    bottom = ui.cursor().top() + MARGIN;
                });
        });
        if bottom > MAX_HEIGHT {
            output.drop_without_applying_deltas();
            return Err("Planche trop longue. Réduis la sélection.".into());
        }
        let size = [width, bottom].map(|v| (v * output.pixels_per_point).ceil() as u32);
        live.scene.capture_board(ctx, &composition, output, size)
    }
}

fn publish(path: &Path, size: [u32; 2], pixels: &[u8], protected: &[PathBuf]) -> R<PathBuf> {
    let name = path
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or("Nom de PNG invalide.")?;
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        || !super::super::renders::ordinary_name(name)
    {
        return Err("Choisis un nouveau fichier .png.".into());
    }
    let root = crate::project::canonical(path.parent().ok_or("Destination absente.")?)?;
    if protected.iter().any(|source| root.starts_with(source)) {
        return Err("Choisis un emplacement hors des sources du projet.".into());
    }
    let target = root.join(name);
    if target
        .try_exists()
        .map_err(|_| "Destination inaccessible.")?
    {
        return Err("PNG existant conservé. Choisis un nouveau nom.".into());
    }
    let tmp = root.join(format!(
        ".planche-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "Horloge invalide.")?
            .as_nanos()
    ));
    let data = gpu::Capture::encode(size, pixels).ok_or("Encodage PNG impossible.")?;
    let mut file = fs::File::create_new(&tmp).map_err(|_| "Destination inaccessible.")?;
    let write = file.write_all(&data).and_then(|_| file.sync_all());
    drop(file);
    let result = write.and_then(|_| fs::hard_link(&tmp, &target));
    let _ = fs::remove_file(tmp);
    result
        .map(|_| target)
        .map_err(|_| "Enregistrement impossible. Les exports précédents sont conservés.".into())
}

#[cfg(test)]
impl crate::stage::Stage {
    pub(crate) fn prepare_board_rehearsal(&mut self, notes: &str, references: &Path) -> Vec<u32> {
        let live = self.live.as_mut().unwrap();
        let board = &mut live.board;
        let lengths = board.doc.cut.shots.iter().map(|s| s.frames).collect();
        let at = board.doc.cut.shots[0].frames / 2;
        board.edit(false, |cut, _| {
            let shot = &mut cut.shots[0];
            shot.notes = notes.into();
            shot.card.beats = vec![at, shot.frames - 1];
            Ok(())
        });
        for panel in board_view::panels(&board.doc.cut) {
            let frame = board.doc.cut.start(panel.shot) + panel.local;
            let id = board.doc.cut.shots[panel.shot].id;
            board.seek(frame);
            board.attach_image(
                &live.project.root,
                &references.join(format!("frame-{:04}.png", frame + 1)),
                id,
            );
        }
        board.seek(0);
        board.switch(Mode::Board);
        assert!(board.flush(&live.project));
        lengths
    }

    pub(crate) fn board_test_destination(&mut self, path: PathBuf) {
        self.live.as_mut().unwrap().board.image_board.test_target = Some(path);
    }

    pub(crate) fn exported_board_test_pixels(&self) -> ([u32; 2], Arc<[u8]>) {
        let phase = &self
            .live
            .as_ref()
            .unwrap()
            .board
            .image_board
            .dialog
            .as_ref()
            .unwrap()
            .state;
        let Phase::Preview(preview) = phase else {
            panic!("Board image is not ready")
        };
        (preview.size, preview.pixels.clone())
    }

    pub(crate) fn board_test_timing(&self) -> (Vec<u32>, Vec<u32>) {
        let cut = &self.live.as_ref().unwrap().board.doc.cut;
        (
            cut.shots.iter().map(|s| s.frames).collect(),
            cut.shots[0].card.beats.clone(),
        )
    }
}
