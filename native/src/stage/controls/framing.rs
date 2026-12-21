use super::*;
pub(super) fn properties(ui: &mut Ui, v: &mut View) {
    ui.horizontal(|ui| {
        ui.selectable_value(&mut v.ortho, false, "Perspective");
        ui.selectable_value(&mut v.ortho, true, "Orthographique");
    });
    ui.horizontal_wrapped(|ui| {
        for (label, aspect) in [
            ("16:9", 16. / 9.),
            ("9:16", 9. / 16.),
            ("2.39", 2.39),
            ("1:1", 1.),
        ] {
            ui.selectable_value(&mut v.aspect, aspect, label)
                .on_hover_text("Modifie le format de cette vue en gardant la hauteur du cadre. La largeur varie autour du centre.");
        }
        ui.add(
            egui::DragValue::new(&mut v.aspect)
                .speed(0.01)
                .range(0.2..=6.)
                .fixed_decimals(3),
        );
    });
    if v.ortho {
        ui.add(
            egui::Slider::new(&mut v.scale, 0.05..=4096.)
                .logarithmic(true)
                .text("Hauteur"),
        );
    } else {
        ui.add(
            egui::Slider::new(&mut v.fov, 5.0..=150.)
                .text("Champ vertical")
                .suffix("°"),
        );
    }
    ui.horizontal(|ui| {
        ui.add(
            egui::DragValue::new(&mut v.yaw)
                .speed(0.25)
                .range(-360.0..=360.0)
                .prefix("Lacet  ")
                .suffix("°"),
        );
        ui.add(
            egui::DragValue::new(&mut v.pitch)
                .speed(0.25)
                .range(-90.0..=90.0)
                .prefix("Incl.  ")
                .suffix("°"),
        );
    });
    ui.horizontal_wrapped(|ui| {
        for (i, key) in ["X ", "Y ", "Z "].iter().enumerate() {
            let limit = if i == 1 { 4096. } else { 30_100_000. };
            ui.add(
                egui::DragValue::new(&mut v.eye[i])
                    .range(-limit..=limit)
                    .speed(0.1)
                    .prefix(*key)
                    .fixed_decimals(2),
            );
        }
    });
}
pub(super) fn framing(p: &egui::Painter, r: Rect, thirds: bool, safe: bool) {
    if safe {
        for (size, colour) in [
            (0.90, C::from_white_alpha(170)),
            (0.80, C::from_rgba_unmultiplied(255, 195, 98, 165)),
        ] {
            p.rect_stroke(
                Rect::from_center_size(r.center(), r.size() * size),
                0.,
                Stroke::new(1., colour),
                egui::StrokeKind::Inside,
            );
        }
    }
    if !thirds {
        return;
    }
    let stroke = Stroke::new(1., C::from_white_alpha(100));
    for t in [1. / 3., 2. / 3.] {
        p.vline(r.left() + t * r.width(), r.y_range(), stroke);
        p.hline(r.x_range(), r.top() + t * r.height(), stroke);
    }
    let c = r.center();
    p.line_segment([c - vec2(6., 0.), c + vec2(6., 0.)], stroke);
    p.line_segment([c - vec2(0., 6.), c + vec2(0., 6.)], stroke);
}
pub(super) fn tag(ui: &Ui, rect: Rect, name: &str, color: C) {
    let p = ui.painter_at(rect);
    let text = p.layout_no_wrap(name.into(), FontId::monospace(13.), color);
    let pos = rect.left_top() + vec2(13., 12.);
    p.rect_filled(
        Rect::from_min_size(pos, text.size()).expand2(vec2(6., 3.)),
        0.,
        C::from_black_alpha(196),
    );
    p.galley(pos, text, color);
}

pub(super) fn lighting(ui: &mut Ui, current: &mut gpu::Light, cast_shadow: &mut u8) {
    use gpu::Light::*;
    ui.menu_button(current.label(), |ui| {
        ui.strong("Lumière du plateau");
        for choice in [Day, Night, Silhouette, NewWorld, Dawn] {
            if choice == NewWorld {
                ui.separator();
                ui.weak("New World · ombres portées");
            }
            if ui
                .selectable_value(current, choice, choice.label())
                .clicked()
            {
                ui.close();
            }
        }
        ui.separator();
        if current.uses_sun() {
            ui.add(
                egui::Slider::new(cast_shadow, 0..=100)
                    .text("Ombres des acteurs et accessoires")
                    .suffix(" %"),
            );
        }
        ui.weak("Aperçu local · sans effet sur Blender.");
    })
    .response
    .on_hover_text("Jour, nuit, silhouettes ou éclairages inspirés du pilote New World.");
}
