//! One bounded preview per active selection, built from the same joints as the stage.
use super::{
    super::{Cast, Item},
    Asset,
};
use eframe::egui::{self, Color32, Pos2, Vec2};

#[derive(Default)]
pub(super) struct Materials(Vec<egui::TextureHandle>);

impl Materials {
    pub(super) fn paint(
        &mut self,
        ui: &mut egui::Ui,
        item: &Item,
        frame: u32,
        yaw: f32,
        height: f32,
    ) {
        let Some(asset) = &item.asset else { return };
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width().max(1.), height),
            egui::Sense::hover(),
        );
        if !ui.is_rect_visible(rect) {
            return;
        }
        if self.0.is_empty() {
            for image in &asset.images {
                let pixels = egui::ColorImage::from_rgba_unmultiplied(
                    [image.width as usize, image.height as usize],
                    &image.rgba,
                );
                self.0.push(ui.ctx().load_texture(
                    "blockbench-plate",
                    pixels,
                    egui::TextureOptions::NEAREST,
                ));
            }
        }
        let (_, joints) = Cast::default().evaluate(item, frame);
        let (s, c) = yaw.to_radians().sin_cos();
        let origin = item.sample(frame).pos;
        let mut bounds = egui::Rect::NOTHING;
        let mut faces = Vec::with_capacity(asset.quads.len());
        for q in &asset.quads {
            let pivot = asset.bones[q.bone].pivot;
            let mut depth = 0.;
            let points = q.positions.map(|p| {
                let world = joints[q.bone].point(std::array::from_fn(|i| p[i] - pivot[i]));
                let [x, y, z]: [f32; 3] = std::array::from_fn(|i| (world[i] - origin[i]) as f32);
                let d = z * c - x * s;
                depth += d * 0.98 + y * 0.2;
                let point = egui::pos2(x * c + z * s, -y * 0.98 + d * 0.2);
                bounds.extend_with(point);
                point
            });
            faces.push((depth, points, q));
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4., ui.visuals().extreme_bg_color);
        if faces.is_empty() {
            return;
        }
        faces.sort_by(|a, b| a.0.total_cmp(&b.0));
        let scale = 0.9
            * (rect.width() / bounds.width().max(0.001)).min(height / bounds.height().max(0.001));
        let project = |p: Pos2| rect.center() + (p - bounds.center()) * scale;
        for (_, points, q) in faces {
            let [r, g, b] = q.color;
            let color = if q.texture.is_some() {
                Color32::WHITE
            } else {
                Color32::from_rgb(r, g, b)
            };
            let mut mesh = egui::Mesh::default();
            if let Some(i) = q.texture {
                mesh.texture_id = self.0[i].id();
            }
            for (p, [u, v]) in points.into_iter().zip(q.uv) {
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: project(p),
                    uv: if q.texture.is_some() {
                        egui::pos2(u, v)
                    } else {
                        egui::epaint::WHITE_UV
                    },
                    color,
                });
            }
            mesh.indices.extend([0, 1, 2, 0, 2, 3]);
            painter.add(mesh);
        }
    }
}

pub(in crate::stage::performance) struct Turntable {
    pub(in crate::stage::performance) item: Item,
    materials: Materials,
    frame: u32,
    angle: f32,
}

impl Turntable {
    pub(in crate::stage::performance) fn ghost(
        &self,
        ui: &egui::Ui,
        rect: egui::Rect,
        view: crate::stage::View,
        p: [f64; 3],
    ) {
        let painter = ui.painter_at(rect);
        let (_, joints) = Cast::default().evaluate(&self.item, self.frame);
        let origin = self.item.sample(self.frame).pos;
        let asset = self.asset();
        let ink = egui::Stroke::new(1., crate::WARN);
        for q in asset.quads.iter().take(2048) {
            let pivot = asset.bones[q.bone].pivot;
            let pts = q.positions.map(|v| {
                let w = joints[q.bone].point(std::array::from_fn(|i| v[i] - pivot[i]));
                crate::stage::motion::project(
                    view,
                    std::array::from_fn(|i| w[i] - origin[i] + p[i]),
                    rect,
                )
            });
            if let [Some(a), Some(b), Some(c), Some(d)] = pts {
                painter.add(egui::Shape::closed_line(vec![a, b, c, d], ink));
            }
        }
    }

    pub(in crate::stage::performance) fn new(asset: Asset) -> Self {
        let mut item = Item::new(1, 0, [0.; 3]);
        item.keys[0].clip = usize::from(!asset.animations.is_empty());
        item.asset = Some(asset);
        Self {
            item,
            materials: Materials::default(),
            frame: 0,
            angle: 158.,
        }
    }
    pub(in crate::stage::performance) fn asset(&self) -> &Asset {
        self.item
            .asset
            .as_ref()
            .expect("preview owns a validated asset")
    }
    pub(in crate::stage::performance) fn panel(&mut self, ui: &mut egui::Ui) {
        let asset = self
            .item
            .asset
            .as_ref()
            .expect("preview owns a validated asset");
        let key = &mut self.item.keys[0];
        ui.add(
            egui::Slider::new(&mut key.yaw, -180.0..=180.0)
                .text("Orientation du modèle")
                .suffix("°"),
        );
        if !asset.animations.is_empty() {
            egui::ComboBox::from_id_salt("clip-preview")
                .selected_text(asset.clips()[key.clip])
                .show_ui(ui, |ui| {
                    for (i, name) in asset.clips().into_iter().enumerate() {
                        if ui.selectable_value(&mut key.clip, i, name).changed() {
                            self.frame = 0;
                        }
                    }
                });
            if let Some(clip) = key
                .clip
                .checked_sub(1)
                .and_then(|i| asset.animations.get(i))
            {
                ui.add(
                    egui::Slider::new(&mut self.frame, 0..=(clip.length * 24.).ceil() as u32)
                        .text("Image"),
                );
            }
        }
        ui.add(
            egui::Slider::new(&mut self.angle, -180.0..=180.)
                .suffix("°")
                .text("Rotation"),
        );
        self.materials
            .paint(ui, &self.item, self.frame, self.angle, 158.);
        ui.weak(
            "Aperçu orthographique · tri des faces simplifié · 16 unités par bloc · Y vertical",
        );
        ui.label(format!(
            "{} os · {} volumes · {} faces · {} PNG · {} clips",
            asset.bones.len(),
            asset.cubes.len(),
            asset.quads.len(),
            asset.images.len(),
            asset.animations.len()
        ));
        let plain = asset.quads.iter().filter(|q| q.texture.is_none()).count();
        if plain > 0 {
            ui.colored_label(
                crate::WARN,
                format!("{plain} faces sans texture · couleurs de repérage."),
            );
        }
        ui.collapsing("Pivots, dimensions et matières", |ui| {
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for p in asset.quads.iter().flat_map(|q| q.positions) {
                for i in 0..3 {
                    min[i] = min[i].min(p[i]);
                    max[i] = max[i].max(p[i]);
                }
            }
            if !asset.quads.is_empty() {
                ui.label(format!(
                    "XYZ avant pose · {:.3} / {:.3} / {:.3} blocs · bas Y {:.3}",
                    max[0] - min[0],
                    max[1] - min[1],
                    max[2] - min[2],
                    min[1]
                ));
            }
            for (i, image) in asset.images.iter().enumerate() {
                ui.label(format!(
                    "PNG {} · {} × {}",
                    i + 1,
                    image.width,
                    image.height
                ));
            }
            for bone in &asset.bones {
                let [x, y, z] = bone.pivot;
                ui.label(format!("{} · {x:.3} / {y:.3} / {z:.3}", bone.name));
            }
        });
    }
}
