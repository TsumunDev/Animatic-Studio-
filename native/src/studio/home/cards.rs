//! Reusable square cards for the project landing page.
use super::{Entry, Home, WARN};
use eframe::egui::{
    self, Align2, Button, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2,
    vec2,
};

impl Home {
    pub(super) fn feature(&mut self, ui: &mut Ui, entry: &Entry) -> CardAction {
        let width = ui.available_width();
        let picture = vec2((width * 0.53).min(565.), 226.);
        let texture = self.covers.get(ui.ctx(), entry);
        let frame = egui::Frame::NONE
            .fill(ui.visuals().widgets.noninteractive.bg_fill)
            .stroke(ui.visuals().window_stroke)
            .show(ui, |ui| {
                ui.set_min_width(width - 2.);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.;
                    let (rect, clicked) = ui.allocate_exact_size(picture, Sense::click());
                    paint_cover(ui, rect, texture, true);
                    ui.allocate_ui_with_layout(
                        vec2((width - picture.x - 26.).max(200.), picture.y),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.add_space(19.);
                            ui.horizontal(|ui| {
                                ui.add_space(18.);
                                ui.vertical(|ui| {
                                    ui.set_width((width - picture.x - 42.).max(176.));
                                    ui.label(
                                        RichText::new(if entry.opened == 0 {
                                            "PROJET DE DÉMONSTRATION"
                                        } else {
                                            "DERNIER PROJET"
                                        })
                                        .monospace()
                                        .color(crate::studio::theme::accent(ui)),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&entry.title).size(29.).strong(),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(&entry.title);
                                    ui.add(
                                        egui::Label::new(RichText::new(&entry.subtitle).weak())
                                            .truncate(),
                                    )
                                    .on_hover_text(&entry.subtitle);
                                    ui.add_space(8.);
                                    let workspace = if crate::stage::resume(&entry.root) {
                                        "Plateau 3D / Storyboard"
                                    } else {
                                        "Carte"
                                    };
                                    ui.label(workspace);
                                    ui.add_space(12.);
                                    ui.add(
                                        Button::new(if entry.opened == 0 {
                                            "Ouvrir la démonstration"
                                        } else {
                                            "Reprendre"
                                        })
                                        .min_size(vec2(145., 32.))
                                        .fill(ui.visuals().selection.bg_fill),
                                    )
                                    .clicked()
                                })
                                .inner
                            })
                            .inner
                        },
                    )
                    .inner
                        || clicked.on_hover_text(&entry.title).clicked()
                })
                .inner
            });
        let mut action = if frame.inner {
            CardAction::Open
        } else {
            CardAction::None
        };
        frame
            .response
            .container_context_menu(|ui| actions(ui, entry, true, &mut action));
        action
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
                    ui.add(egui::Label::new(RichText::new(&entry.title).strong()).truncate())
                        .on_hover_text(&entry.title);
                    let caption = if found {
                        &entry.subtitle
                    } else {
                        "Dossier introuvable"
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
                            .small_button(if found { "Ouvrir" } else { "Localiser…" })
                            .clicked()
                        {
                            action = CardAction::Open;
                        }
                        if ui
                            .selectable_label(
                                entry.pinned,
                                if entry.pinned {
                                    "Épinglé"
                                } else {
                                    "Épingler"
                                },
                            )
                            .clicked()
                        {
                            action = CardAction::Pin;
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
