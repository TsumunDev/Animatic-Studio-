//! Storyboard layout and panel presentation shared by the editor and the PNG.
use super::*;

pub(super) const BACKGROUND: C = C::from_rgb(15, 18, 23);
pub(super) const GAP: f32 = 10.;
const INK: C = C::from_rgb(225, 234, 244);
const DETAIL: C = C::from_rgb(163, 186, 210);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Panel {
    pub shot: usize,
    pub local: u32,
    pub primary: bool,
}

pub(super) fn panels(cut: &Cut) -> Vec<Panel> {
    cut.shots
        .iter()
        .enumerate()
        .flat_map(|(shot, s)| {
            std::iter::once(Panel {
                shot,
                local: s.poster(),
                primary: true,
            })
            .chain(
                s.card
                    .beats
                    .iter()
                    .copied()
                    .filter(|&local| local < s.frames && local != s.poster())
                    .map(move |local| Panel {
                        shot,
                        local,
                        primary: false,
                    }),
            )
        })
        .collect()
}

#[derive(Clone, Copy)]
pub(super) struct Grid {
    pub columns: usize,
    pub width: f32,
}
impl Default for Grid {
    fn default() -> Self {
        Self {
            columns: 1,
            width: 360.,
        }
    }
}
impl Grid {
    pub fn from_width(available: f32) -> Self {
        let columns = ((available + GAP) / 260.).floor().clamp(1., 5.) as usize;
        let width = ((available - GAP * (columns - 1) as f32) / columns as f32)
            .floor()
            .max(120.);
        Self { columns, width }
    }

    pub fn header(self, ui: &mut Ui, title: &str, revision: u64) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("STORYBOARD   /   {title}"))
                    .monospace()
                    .color(theme::accent(ui)),
            );
            ui.weak(format!("r{revision}"));
        });
    }
}
pub(super) struct Caption {
    text: Vec<std::sync::Arc<egui::Galley>>,
    pub height: f32,
}
impl Caption {
    pub fn new(ui: &Ui, width: f32, shot: &Shot, panel: Panel, state: &str, notes: bool) -> Self {
        let mut lines = vec![(shot.action.as_str(), 14., INK)];
        let detail = format!(
            "{state}   ·   {} · i{}{}",
            shot.framing,
            panel.local,
            if shot.moving() { "   /   MVT" } else { "" }
        );
        lines.push((&detail, 12., DETAIL));
        if notes {
            lines.extend(
                [
                    shot.card.intent.as_str(),
                    &shot.card.line,
                    &shot.card.gaze,
                    &shot.card.continuity,
                    &shot.notes,
                ]
                .into_iter()
                .filter(|v| !v.is_empty())
                .map(|v| (v, 13., INK)),
            );
        }
        let text: Vec<_> = lines
            .into_iter()
            .map(|(line, font, ink)| {
                ui.painter().layout(
                    line.to_owned(),
                    FontId::proportional(font),
                    ink,
                    (width - 14.).max(40.),
                )
            })
            .collect();
        let height = text.iter().map(|g| g.size().y + 3.).sum::<f32>() + 11.;
        Self { text, height }
    }
}

pub(super) fn card(ui: &Ui, rect: Rect, shot: &Shot, caption: &Caption, active: bool) -> Rect {
    let p = ui.painter_at(rect);
    let header = Rect::from_min_size(rect.min, vec2(rect.width(), 23.));
    p.rect_filled(rect, 1., C::from_rgb(32, 38, 47));
    let tint = theme::accent_over_image(ui);
    let fill = if active {
        tint.lerp_to_gamma(C::from_rgb(16, 20, 27), 0.60)
    } else {
        tint.lerp_to_gamma(C::from_rgb(30, 34, 41), 0.86)
    };
    p.rect_filled(header, 0., fill);
    p.text(
        header.left_center() + vec2(7., 0.),
        Align2::LEFT_CENTER,
        format!("P{:02}   /   CAM {:02}", shot.id, shot.camera.id),
        FontId::monospace(12.),
        INK,
    );
    p.text(
        header.right_center() - vec2(7., 0.),
        Align2::RIGHT_CENTER,
        format!("{} i", shot.frames),
        FontId::monospace(12.),
        INK,
    );
    let frame = Rect::from_min_size(
        header.left_bottom(),
        vec2(rect.width(), rect.width() * 0.52),
    );
    p.rect_filled(frame, 0., C::BLACK);
    let mut point = frame.left_bottom() + vec2(7., 6.);
    for galley in &caption.text {
        p.galley(point, galley.clone(), INK);
        point.y += galley.size().y + 3.;
    }
    frame
}

pub(super) fn border(ui: &Ui, rect: Rect, stroke: Stroke) {
    ui.painter_at(rect)
        .rect_stroke(rect, 0., stroke, egui::StrokeKind::Inside);
}

pub(super) fn ink(p: &egui::Painter, rect: Rect, shot: &Shot, strokes: &[cards::StrokeData]) {
    for line in strokes {
        cards::paint_line(p, rect, line);
    }
    if shot.arrow > 0 {
        let angle = (shot.arrow - 1) as f32 * std::f32::consts::FRAC_PI_4;
        let d = vec2(angle.cos(), angle.sin()) * rect.size().min_elem() * 0.43;
        p.arrow(rect.center() - d * 0.5, d, Stroke::new(2.4, GOLD));
    }
}

pub(super) fn status(shot: &Shot, cast: &[u8; 32], start: u32, cameras: &[Camera]) -> String {
    let stale = shot.cameras().any(|saved| {
        cameras
            .iter()
            .all(|c| c.id != saved.id || c.revision != saved.revision || c.view != saved.view)
    });
    let state = shot.state(cast, start);
    if stale {
        format!("{state} *")
    } else {
        state.to_owned()
    }
}

pub(super) fn reference(shot: &Shot, panel: Panel) -> Option<&renders::Source> {
    shot.card.pins.get(&panel.local).or_else(|| {
        (panel.primary && shot.card.pins.is_empty())
            .then_some(shot.card.reference.as_ref())
            .flatten()
    })
}

pub(super) fn beat_controls(ui: &mut Ui, shot: &mut Shot, local: u32) {
    ui.collapsing("Vignettes du plan", |ui| {
        if ui
            .add_enabled(
                shot.card.beats.len() < 16
                    && !shot.card.beats.contains(&local)
                    && local != shot.poster(),
                Button::new(format!("Ajouter la vignette i{local}")),
            )
            .clicked()
        {
            shot.card.beats.push(local);
        }
        let mut edit = None;
        for (i, &at) in shot.card.beats.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("i{at}"));
                if ui
                    .add_enabled(i > 0, Button::new("↑").small())
                    .on_hover_text("Monter la vignette")
                    .clicked()
                {
                    edit = Some((i, Some(i - 1)));
                }
                if ui
                    .add_enabled(i + 1 < shot.card.beats.len(), Button::new("↓").small())
                    .on_hover_text("Descendre la vignette")
                    .clicked()
                {
                    edit = Some((i, Some(i + 1)));
                }
                if theme::destructive(ui, Button::new("Retirer").small()).clicked() {
                    edit = Some((i, None));
                }
            });
        }
        match edit {
            Some((i, Some(j))) => shot.card.beats.swap(i, j),
            Some((i, None)) => {
                shot.card.beats.remove(i);
            }
            None => {}
        }
    });
}
