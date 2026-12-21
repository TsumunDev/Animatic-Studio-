//! Compare a user-provided client frame with a frozen readback. Nothing is written to the project.
use super::*;
use std::io::Read;

struct Image {
    texture: egui::TextureHandle,
    label: String,
}
fn reference(path: &Path) -> R<(egui::ColorImage, String)> {
    let bad = "PNG Java illisible ou trop volumineux (4 096 px, 9 Mpx, 32 Mio).";
    if !path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= 32 << 20)
    {
        return Err(bad.into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| bad)?
        .take((32 << 20) + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| bad)?;
    if bytes.len() > 32 << 20 {
        return Err(bad.into());
    }
    let mut decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|_| bad)?;
    let (w, h) = (reader.info().width, reader.info().height);
    if w.max(h) > 4096 || w * h > 9_000_000 || reader.info().animation_control.is_some() {
        return Err(bad.into());
    }
    let mut pixels = vec![
        0;
        reader
            .output_buffer_size()
            .filter(|n| *n <= 36_000_000)
            .ok_or(bad)?
    ];
    let frame = reader.next_frame(&mut pixels).map_err(|_| bad)?;
    let size = [w as usize, h as usize];
    let image = match frame.color_type {
        png::ColorType::Rgb => egui::ColorImage::from_rgb(size, &pixels),
        png::ColorType::Rgba => egui::ColorImage::from_rgba_unmultiplied(size, &pixels),
        _ => return Err("Choisis un PNG Java RVB ou RVBA.".into()),
    };
    let label = format!(
        "{} · {w} × {h} · SHA-256 {:x}",
        path.file_name().unwrap_or_default().to_string_lossy(),
        Sha256::digest(&bytes)
    );
    Ok((image, label))
}

#[derive(Default)]
pub(super) struct Comparison {
    open: bool,
    camera: bool,
    mode: usize,
    java: Option<Image>,
    stage: Option<egui::TextureHandle>,
    capture: Option<gpu::Capture>,
    view: Option<View>,
    settings: String,
    conditions: String,
    review: String,
    zoom: f32,
    offset: egui::Vec2,
    alpha: u8,
    first: Option<(egui::Pos2, terrain::Hit)>,
    counts: BTreeMap<&'static str, usize>,
    message: String,
    hit: Option<terrain::Hit>,
}
fn crop(zoom: f32, offset: egui::Vec2) -> egui::Rect {
    let span = 1. / zoom.clamp(1., 12.);
    let limit = (1. - span) * 0.5;
    let center =
        egui::pos2(0.5, 0.5) + offset.clamp(egui::Vec2::splat(-limit), egui::Vec2::splat(limit));
    egui::Rect::from_center_size(center, egui::Vec2::splat(span))
}

fn ray(view: View, p: egui::Pos2) -> egui::Vec2 {
    egui::vec2((p.x * 2. - 1.) * view.aspect, p.y * 2. - 1.)
}

// Fingerprint only the winning decoded images in the active, bounded atlas.
// Changing a file on disk cannot silently change this frozen frame's provenance.
fn materials(source: &terrain::Source, project: &Project) -> String {
    let mut groups = BTreeMap::<u8, Sha256>::new();
    for (name, tile) in &source.atlas.images {
        if !name.starts_with("block/") {
            continue;
        }
        let hash = groups.entry(tile.rank).or_default();
        hash.update((name.len() as u64).to_le_bytes());
        hash.update(name.as_bytes());
        hash.update(tile.rect[2].to_le_bytes());
        hash.update(tile.rect[3].to_le_bytes());
        hash.update(&tile.rgba);
    }
    let names = std::iter::once("Client".to_string()).chain(
        project.binding.packs.iter().enumerate().map(|(i, p)| {
            format!(
                "Pack n°{} · {}",
                i + 1,
                p.file_name().unwrap_or_default().to_string_lossy()
            )
        }),
    );
    names
        .enumerate()
        .map(|(i, label)| {
            let digest = groups.remove(&(i as u8)).map_or_else(
                || "aucune texture active".to_string(),
                |h| format!("{:x}", h.finalize()),
            );
            format!("{label} · {digest}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

impl Comparison {
    fn survey(&mut self, source: &terrain::Source, applied: &[terrain::Change], view: View) {
        self.counts.clear();
        self.first = None;
        let mut cells = std::collections::BTreeSet::new();
        for y in 0..19 {
            for x in 0..33 {
                let p = egui::pos2((x as f32 + 0.5) / 33., (y as f32 + 0.5) / 19.);
                if let Some(hit) = source.pick(view, ray(view, p), applied)
                    && cells.insert(hit.cell)
                    && let Some(issue) = source.issue(hit, applied)
                {
                    *self.counts.entry(issue).or_default() += 1;
                    self.first.get_or_insert((p, hit));
                }
            }
        }
    }

    fn image(&mut self, ui: &mut egui::Ui, source: &terrain::Source, applied: &[terrain::Change]) {
        let Some(view) = self.view else { return };
        let Some(stage) = &self.stage else { return };
        let mut aspect = view.aspect;
        let mut paired = false;
        if let Some(java) = &self.java {
            let [w, h] = java.texture.resolution();
            let ratio = w as f32 / h as f32;
            paired = (ratio - aspect).abs() <= 1. / h as f32;
            if !paired {
                ui.colored_label(
                    crate::WARN,
                    "Formats différents · ajuste le cadre du client avant de superposer.",
                );
            }
            if self.mode == 1 {
                aspect = ratio;
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("PNG Java…").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Capture Java", &["png"])
                    .pick_file()
            {
                match reference(&path) {
                    Ok((img, label)) => {
                        self.java = Some(Image {
                            texture: ui.ctx().load_texture(
                                "java-reference",
                                img,
                                egui::TextureOptions::NEAREST,
                            ),
                            label,
                        });
                        self.mode = 1;
                        self.conditions.clear();
                        self.review.clear();
                        self.message.clear();
                        paired = false;
                        ui.ctx().request_repaint();
                    }
                    Err(e) => self.message = e,
                }
            }
            ui.add_enabled_ui(self.java.is_some(), |ui| {
                ui.selectable_value(&mut self.mode, 1, "Java");
            });
            ui.selectable_value(&mut self.mode, 0, "Plateau");
            ui.add_enabled_ui(paired, |ui| {
                ui.selectable_value(&mut self.mode, 2, "Superposer");
            });
        });
        if self.java.is_none() {
            ui.weak("Comparaison Java en attente · charge une capture du client.");
        }
        if self.mode == 2 && !paired {
            self.mode = 0;
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Slider::new(&mut self.zoom, 1.0..=12.0).text("Zoom"));
            if self.mode == 2 {
                ui.add(egui::Slider::new(&mut self.alpha, 0..=100).text("Java %"));
            }
            if ui.button("Recentrer").clicked() {
                self.zoom = 1.;
                self.offset = egui::Vec2::ZERO;
            }
        });
        let width = ui.available_width();
        let size = egui::vec2(
            width,
            (width / aspect).min(ui.ctx().content_rect().height() * 0.52),
        );
        let (outer, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        let rect = motion::fit(outer, aspect);
        if rect.width() < 2. || rect.height() < 2. {
            return;
        }
        if response.dragged() {
            self.offset -= response.drag_delta() / rect.size() / self.zoom;
        }
        let uv = crop(self.zoom, self.offset);
        self.offset = uv.center() - egui::pos2(0.5, 0.5);
        let painter = ui.painter_at(rect);
        if self.mode != 1 {
            painter.image(stage.id(), rect, uv, egui::Color32::WHITE);
        }
        if self.mode != 0
            && let Some(java) = &self.java
        {
            let alpha = if self.mode == 1 {
                255
            } else {
                (u16::from(self.alpha) * 255 / 100) as u8
            };
            painter.image(
                java.texture.id(),
                rect,
                uv,
                egui::Color32::from_white_alpha(alpha),
            );
        }
        if self.mode != 1
            && response.clicked()
            && let Some(p) = response
                .interact_pointer_pos()
                .filter(|p| rect.contains(*p))
        {
            let pos = uv.min + (p - rect.min) / rect.size() * uv.size();
            self.hit = source.pick(view, ray(view, pos), applied);
        }
        if self.mode != 1
            && let Some(hit) = self.hit
        {
            let pts = hit.corners.map(|p| {
                motion::project(view, p, rect).map(|p| {
                    rect.min
                        + ((p - rect.min) / rect.size() - (uv.min - egui::Pos2::ZERO)) / uv.size()
                            * rect.size()
                })
            });
            for i in 0..4 {
                if let (Some(a), Some(b)) = (pts[i], pts[(i + 1) % 4]) {
                    painter.line_segment([a, b], egui::Stroke::new(1.5, crate::WARN));
                }
            }
        }
        ui.weak("Glisse pour recadrer · clique sur le plateau pour inspecter une face.");
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(self.first.is_some(),egui::Button::new("Voir le premier écart")).clicked()
                && let Some((pos,hit))=self.first{
                self.hit=Some(hit); self.offset=pos-egui::pos2(0.5,0.5);self.zoom=4.;self.mode=if paired{2}else{0};
            }
            ui.collapsing("Détails des approximations",|ui|{
                ui.weak("Blocs distincts sur 33 × 19 rayons de terrain. Les acteurs et les trous alpha sont ignorés. Aucun verdict de conformité.");
                for (family,n) in &self.counts{ui.label(format!("{family} · {n}"));}
                if self.counts.is_empty(){ui.label("Aucun écart identifié dans cet échantillon.");}
            });
        });
        if let Some(hit) = self.hit {
            ui.label(source.inspect_hit(hit, applied));
        }
    }
}
impl Live {
    pub(super) fn comparison(&mut self, ui: &mut egui::Ui) {
        let enabled = !self.brush.busy();
        let launch = ui
            .add_enabled(enabled, egui::Button::new("Comparer à Java…"))
            .clicked();
        if !launch && !self.brush.matter.open {
            return;
        }
        let camera = self.active_camera();
        let b = &mut self.brush;
        let c = &mut b.matter;
        if launch {
            c.open = true;
            c.camera = camera.is_some();
            c.zoom = 1.;
            c.offset = egui::Vec2::ZERO;
            c.alpha = 50;
            c.mode = 0;
        }
        let mut open = c.open;
        egui::Window::new("Matière · comparaison du cadre").open(&mut open).default_width(670.).vscroll(true).show(ui.ctx(),|ui|{
            if !enabled{ui.weak("Terrain en cours de reconstruction…");return;}
            if camera.is_none(){c.camera=false;}
            let mut refresh=launch;
            ui.horizontal_wrapped(|ui|{
                refresh|=ui.selectable_value(&mut c.camera,false,"Vue libre").changed();
                if let Some(cam)=&camera{refresh|=ui.selectable_value(&mut c.camera,true,format!("Caméra · {}",cam.name)).changed();}
                refresh|=ui.button("Actualiser le plateau").clicked();
            });
            if refresh{
                let view=camera.as_ref().filter(|_|c.camera).map_or(self.rig.free,|cam|cam.view);
                c.stage=None;
                c.hit=None;
                c.review.clear();
                c.message.clear();
                c.view=Some(view);
                let projection=if view.ortho {format!("orthographique {:.2} blocs",view.scale)}
                    else { format!("champ vertical {:.2}°",view.fov) };
                let camera_name=camera.as_ref().filter(|_|c.camera).map_or("Vue libre",|cam|cam.name.as_str());
                let dimension=&self.frame.dimension;
                let data=b.source.data_versions();
                let missing=self.missing;
                let light=self.light.label();
                let packs=materials(&b.source,&self.project);
                let eye=view.eye;
                let yaw=view.yaw;
                let pitch=view.pitch;
                let aspect=view.aspect;
                c.settings=format!(
                    "{camera_name} · {dimension} · {light} · {missing} chunks absents\n\
                     DataVersion · {data}\nŒil {eye:?} · lacet {yaw:.2}° · inclinaison {pitch:.2}°\n\
                     {projection} · format {aspect:.4}\nTextures gagnantes · SHA-256 par source\n{packs}\n\
                     Ombres approximatives. Vérifie l’horizon et trois repères."
                );
                c.capture=match self.scene.capture(ui.ctx(),view){
                    Ok(gpu)=>{c.survey(&b.source,&b.applied,view);Some(gpu)}
                    Err(e)=>{c.message=e;None}
                };
            }
            if let Some(gpu)=&c.capture{
                match gpu.poll(ui.ctx()){
                    Ok(Some(pixels))=>{
                        let img=egui::ColorImage::from_rgba_unmultiplied(gpu.size.map(|v|v as usize),&pixels);
                        c.stage=Some(ui.ctx().load_texture("stage-reference",img,egui::TextureOptions::NEAREST));
                        c.capture=None;
                    }
                    Ok(None)=>{ui.spinner();}
                    Err(e)=>{c.message=e;c.capture=None;}
                }
            }
            c.image(ui,&b.source,&b.applied);
            if !c.message.is_empty(){ui.colored_label(crate::WARN,&c.message);}
            ui.collapsing("Réglages du cadre figé",|ui|{
                ui.label(&c.settings);
                if let Some(img)=&c.java{
                    ui.label(&img.label);
                    ui.add(egui::TextEdit::singleline(&mut c.conditions).hint_text("Heure, météo et éclairage du client").char_limit(180));
                    ui.horizontal_wrapped(|ui|{
                        for note in ["Bloquant","Simplification acceptée","Hors cadre"]{
                            ui.selectable_value(&mut c.review,note.into(),note);
                        }
                    });
                }
                if ui.button("Copier la fiche du cadre").clicked(){
                    let reference=c.java.as_ref().map_or("Capture Java en attente",|img|img.label.as_str());
                    let inspection=c.hit.map_or_else(String::new,|hit|b.source.inspect_hit(hit,&b.applied));
                    let note=if c.review.is_empty(){"Décision en attente"}else{&c.review};
                    ui.ctx().copy_text(format!("{}\n{reference}\n{}\n{inspection}\n{note}",c.settings,c.conditions));
                }
            });
        });
        c.open = open;
        if !open {
            c.capture = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synchronized_crop_stays_inside_both_frames() {
        for span in [1., 2., 12.] {
            let rect = crop(span, egui::vec2(-20., 30.));
            assert!(rect.left() >= -1e-6 && rect.bottom() <= 1.00001);
            assert!((rect.width() - 1. / span).abs() < 1e-6);
        }
        assert_eq!(ray(View::default(), egui::pos2(0.5, 0.5)), egui::Vec2::ZERO);
        assert!(reference(Path::new("absent.png")).is_err());
    }
}
