//! Compact, square immediate-mode controls shared by every desktop window.
mod chrome;
mod font;
mod shortcuts;
pub(crate) use chrome::{details, label, settings_open, stage_top, tool_status, top, workshop};
use eframe::egui::{self, Color32 as C, Stroke, vec2};
pub(crate) use shortcuts::{key, key_label};
pub(crate) fn copy_board_style(source: &egui::Context, target: &egui::Context) {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        target.set_style_of(theme, source.style_of(theme));
    }
    target.set_theme(source.theme());
    font::install(target);
}

pub(crate) fn init(ctx: &egui::Context) {
    font::install(ctx);
    chrome::restore(ctx);
}

pub(crate) fn accent(ui: &egui::Ui) -> C {
    ui.visuals().hyperlink_color
}

pub(crate) fn accent_over_image(ui: &egui::Ui) -> C {
    accent_text(accent(ui), false)
}

fn install(ctx: &egui::Context, preferences: chrome::Preferences) {
    let light = preferences.light;
    let [r, g, b] = preferences.rgb;
    let custom = C::from_rgb(r, g, b);
    let text = accent_text(custom, light);
    let tint = |base, weight| custom.lerp_to_gamma(base, weight);
    let unchanged = custom == crate::ACCENT;
    let rgb = C::from_rgb;
    let mut v = if light {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    v.window_corner_radius = 1.into();
    v.menu_corner_radius = 1.into();
    v.collapsing_header_frame = true;
    if !light {
        v.panel_fill = rgb(24, 27, 33);
        v.window_fill = rgb(29, 33, 40);
        v.extreme_bg_color = rgb(14, 17, 22);
        v.text_edit_bg_color = Some(rgb(16, 21, 29));
        v.selection.bg_fill = rgb(32, 94, 153);
        v.selection.stroke = Stroke::new(1., rgb(219, 237, 255));
        v.window_stroke = Stroke::new(1., rgb(72, 86, 104));
        v.faint_bg_color = rgb(32, 37, 44);
    }
    v.hyperlink_color = if unchanged && !light {
        crate::ACCENT
    } else {
        text
    };
    if !unchanged || light {
        v.selection.bg_fill = if light {
            tint(C::WHITE, 0.61)
        } else {
            tint(rgb(16, 20, 27), 0.52)
        };
        v.selection.stroke = Stroke::new(1.0, if light { C::BLACK } else { C::WHITE });
    }
    let tone = |original, shade| {
        if unchanged {
            original
        } else {
            tint(rgb(19, 25, 34), shade)
        }
    };
    let w = &mut v.widgets;
    for (style, bg, fg) in [
        (&mut w.noninteractive, rgb(48, 55, 66), rgb(199, 208, 218)),
        (
            &mut w.inactive,
            tone(rgb(43, 62, 85), 0.84),
            rgb(219, 228, 237),
        ),
        (
            &mut w.hovered,
            tone(rgb(42, 94, 150), 0.61),
            rgb(245, 248, 255),
        ),
        (
            &mut w.active,
            tone(rgb(17, 107, 196), 0.43),
            rgb(250, 252, 255),
        ),
        (
            &mut w.open,
            tone(rgb(32, 76, 121), 0.69),
            rgb(229, 241, 255),
        ),
    ] {
        style.corner_radius = 1.into();
        style.expansion = 0.;
        if !light {
            style.bg_fill = bg;
            style.weak_bg_fill = bg;
            style.bg_stroke = Stroke::NONE;
            style.fg_stroke = Stroke::new(1., fg);
        }
    }
    if light {
        for (style, amount) in [
            (&mut w.inactive, 0.87),
            (&mut w.hovered, 0.70),
            (&mut w.active, 0.62),
            (&mut w.open, 0.78),
        ] {
            style.bg_fill = tint(C::WHITE, amount);
            style.weak_bg_fill = style.bg_fill;
        }
    }
    if !light {
        w.noninteractive.bg_stroke = Stroke::new(1., rgb(55, 64, 76));
    }
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        let extra = f32::from(preferences.roomy) * 2.;
        s.spacing.item_spacing = vec2(5. + extra, 4. + extra);
        s.spacing.button_padding = vec2(6. + extra, 3. + extra);
        s.spacing.interact_size = vec2(38., 20. + extra * 2.);
        s.spacing.window_margin = 7.into();
        s.spacing.indent = 13.;
        s.animation_time = if preferences.workshop.still { 0. } else { 0.07 };
    });
}
fn accent_text(color: C, light: bool) -> C {
    let tone = if light { C::BLACK } else { C::WHITE };
    let luma = |c: C| {
        let gamma = |v: u8| {
            let v = f32::from(v) / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * gamma(c.r()) + 0.7152 * gamma(c.g()) + 0.0722 * gamma(c.b())
    };
    (0..=10)
        .map(|step| color.lerp_to_gamma(tone, step as f32 * 0.1))
        .find(|&c| {
            if light {
                luma(c) <= 0.16
            } else {
                luma(c) >= 0.32
            }
        })
        .unwrap_or(tone)
}

pub fn strip(ui: &mut egui::Ui, name: &str) {
    let fill = ui.visuals().widgets.open.bg_fill;
    egui::Frame::NONE
        .fill(fill)
        .inner_margin(egui::Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(egui::RichText::new(name).strong().monospace());
        });
}

pub(crate) fn destructive(ui: &mut egui::Ui, button: egui::Button<'_>) -> egui::Response {
    ui.scope(|ui| {
        let red = egui::Color32::from_rgb(255, 104, 104);
        ui.visuals_mut().widgets.hovered.fg_stroke.color = red;
        ui.visuals_mut().widgets.active.fg_stroke.color = red;
        ui.add(button)
    })
    .inner
}

pub(super) fn panel_close(ui: &mut egui::Ui) -> bool {
    destructive(ui, egui::Button::new("×").frame(false))
        .on_hover_text(label(ui.ctx(), "Replier le volet", "Collapse panel"))
        .clicked()
}

pub(super) fn search_button(ui: &mut egui::Ui, title: &str) -> egui::Response {
    let response = ui.add_sized([23., 23.], egui::Button::new(""));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), title));
    let center = response.rect.center() - vec2(1.6, 1.6);
    let pen = ui.style().interact(&response).fg_stroke;
    ui.painter().circle_stroke(center, 4., pen);
    ui.painter()
        .line_segment([center + vec2(2.9, 2.9), center + vec2(6.7, 6.7)], pen);
    response.on_hover_text(title)
}
