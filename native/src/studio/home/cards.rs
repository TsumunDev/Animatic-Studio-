//! Reusable square cards for the project landing page.
use super::{Entry, Home, WARN};
use eframe::egui::{
    self, Align2, Button, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2,
    vec2,
};

/// All shortcuts have the same baseline. The entire surface is a keyboard-focusable button.
pub(super) fn shortcut(
    ui: &mut Ui,
    label: &str,
    title: &str,
    detail: &str,
    primary: bool,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 80.), Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            ui.is_enabled(),
            format!("{label} · {title}"),
        )
    });
    let active = response.hovered() || response.has_focus();
    let accent = crate::studio::theme::accent(ui);
    let visual = ui.style().interact(&response);
    let bg = if active {
        visual.bg_fill
    } else if primary {
        ui.visuals().selection.bg_fill.gamma_multiply(0.48)
    } else {
        ui.visuals().faint_bg_color
    };
    let stroke = if active {
        Stroke::new(1.5, accent)
    } else {
        ui.visuals().window_stroke
    };
    let p = ui.painter();
    p.rect(rect, 4., bg, stroke, StrokeKind::Inside);
    let fg = ui.visuals().strong_text_color();
    for (text, y, size, color) in [
        (label, 8., 13., accent),
        (title, 27., 19., fg),
        (detail, 55., 12., ui.visuals().text_color()),
    ] {
        let mut job = egui::text::LayoutJob::simple_singleline(
            text.to_owned(),
            FontId::proportional(size),
            color,
        );
        job.wrap.max_width = (width - 26.).max(20.);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = p.layout_job(job);
        p.galley(rect.min + vec2(13., y), galley, color);
    }
    response.on_hover_text(format!("{label} · {title}\n{detail}"))
}

impl Home {
    pub(super) fn feature(&mut self, ui: &mut Ui, entry: &Entry) -> CardAction {
        let shot = self.shots.get(&entry.root).unwrap_or(&entry.subtitle);
        let response = shortcut(
            ui,
            crate::studio::theme::label(ui.ctx(), "Reprendre mon plan", "Resume shot"),
            &entry.title,
            shot,
            true,
        );
        let mut picked = if response.clicked() {
            CardAction::Open
        } else {
            CardAction::None
        };
        response.context_menu(|ui| actions(ui, entry, true, &mut picked));
        picked
    }
    pub(super) fn card(
        &mut self,
        ui: &mut Ui,
        entry: &Entry,
        width: f32,
        found: bool,
    ) -> CardAction {
        ui.push_id(&entry.root, |ui| {
            let card = ui.allocate_ui_with_layout(
                vec2(width, width / 1.94 + 67.),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(width);
                    let (rect, image) =
                        ui.allocate_exact_size(vec2(width, width / 1.94), Sense::click());
                    if ui.is_rect_visible(rect) {
                        let texture = self.covers.get(ui.ctx(), entry);
                        paint_cover(ui, rect, texture, found);
                        let stroke = if image.hovered()
                            || image.has_focus()
                            || self.cursor.as_ref() == Some(&entry.root)
                        {
                            Stroke::new(1.5, ui.visuals().selection.bg_fill)
                        } else {
                            ui.visuals().window_stroke
                        };
                        ui.painter()
                            .rect_stroke(rect, 0., stroke, StrokeKind::Inside);
                    }
                    let mut action = if image
                        .on_hover_text(entry.root.display().to_string())
                        .clicked()
                    {
                        CardAction::Open
                    } else {
                        CardAction::None
                    };
                    ui.add_space(3.);
                    ui.add(
                        egui::Label::new(RichText::new(&entry.title).size(16.).strong()).truncate(),
                    )
                    .on_hover_text(&entry.title);
                    let caption = if found {
                        &entry.subtitle
                    } else {
                        crate::studio::theme::label(
                            ui.ctx(),
                            "Dossier introuvable",
                            "Folder missing",
                        )
                    };
                    ui.add(
                        egui::Label::new(RichText::new(caption).small().color(if found {
                            ui.visuals().weak_text_color()
                        } else {
                            WARN
                        }))
                        .truncate(),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .small_button(if !found {
                                crate::studio::theme::label(ui.ctx(), "Relier…", "Relink…")
                            } else if crate::stage::resume(&entry.root) {
                                crate::studio::theme::label(
                                    ui.ctx(),
                                    "Reprendre · Plateau",
                                    "Resume · Stage",
                                )
                            } else {
                                crate::studio::theme::label(
                                    ui.ctx(),
                                    "Ouvrir · Carte",
                                    "Open · Map",
                                )
                            })
                            .clicked()
                        {
                            action = CardAction::Open;
                        }
                        if entry.pinned {
                            ui.weak(crate::studio::theme::label(ui.ctx(), "Épinglé", "Pinned"));
                        }
                        ui.menu_button("…", |ui| actions(ui, entry, found, &mut action))
                            .response
                            .on_hover_text("Gérer le projet · clic droit sur la carte");
                    });
                    action
                },
            );
            let mut action = card.inner;
            card.response
                .container_context_menu(|ui| actions(ui, entry, found, &mut action));
            action
        })
        .inner
    }
}

pub(super) fn remove_button(label: &str) -> Button<'_> {
    Button::new(RichText::new(label).color(Color32::WHITE)).fill(Color32::from_rgb(168, 42, 48))
}

fn actions(ui: &mut Ui, entry: &Entry, found: bool, action: &mut CardAction) {
    ui.set_min_width(182.);
    ui.set_max_width(320.);
    ui.add(egui::Label::new(RichText::new(&entry.title).strong().monospace()).truncate())
        .on_hover_text(entry.root.display().to_string());
    ui.separator();
    for (label, choice) in [
        (
            if found { "Ouvrir" } else { "Localiser…" },
            CardAction::Open,
        ),
        (
            if entry.pinned {
                "Désépingler"
            } else {
                "Épingler"
            },
            CardAction::Pin,
        ),
        ("Renommer dans la bibliothèque…", CardAction::Rename),
        ("Détails du projet…", CardAction::Details),
        ("Dupliquer la mise en scène…", CardAction::Duplicate),
        ("Récupérer un montage…", CardAction::Recovery),
        (
            if entry.archived {
                "Sortir des archives"
            } else {
                "Archiver dans ce profil"
            },
            CardAction::Archive,
        ),
        ("Identité du projet…", CardAction::Identify),
        ("Copier le chemin", CardAction::Copy),
    ] {
        if ui.button(label).clicked() {
            *action = choice;
            ui.close();
        }
    }
    ui.separator();
    if ui
        .add(remove_button("Retirer de la bibliothèque…"))
        .clicked()
    {
        *action = CardAction::Forget;
        ui.close();
    }
}

pub(super) enum CardAction {
    Archive,
    Duplicate,
    Recovery,
    Details,
    Identify,
    Forget,
    Rename,
    Copy,
    Open,
    Pin,
    None,
}

fn paint_cover(ui: &Ui, rect: Rect, texture: Option<(egui::TextureId, egui::Vec2)>, found: bool) {
    let paint = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
    paint.rect_filled(rect, 0., ui.visuals().extreme_bg_color);
    if let Some((texture, size)) = texture {
        let scale = (rect.width() / size.x).min(rect.height() / size.y);
        let image_rect = Rect::from_center_size(rect.center(), size * scale);
        let tint = if found {
            Color32::WHITE
        } else {
            Color32::from_gray(110)
        };
        paint.image(
            texture,
            image_rect,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            tint,
        );
    } else {
        let grid = Stroke::new(1., ui.visuals().faint_bg_color);
        for x in 1..8 {
            let x = rect.left() + rect.width() * x as f32 / 8.;
            paint.vline(x, rect.y_range(), grid);
        }
        for y in 1..4 {
            let y = rect.top() + rect.height() * y as f32 / 4.;
            paint.hline(rect.x_range(), y, grid);
        }
        paint.text(
            rect.center(),
            Align2::CENTER_CENTER,
            if found {
                "Aperçu du projet"
            } else {
                "Projet hors ligne"
            },
            FontId::monospace(11.),
            ui.visuals().weak_text_color(),
        );
    }
}
