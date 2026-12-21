use super::*;
use crate::studio::theme;
use source::{Entry, Kind};

impl Explorer {
    pub(in crate::studio) fn panel(&mut self, ui: &mut egui::Ui) {
        self.pump(ui.ctx());
        if !self.visible() {
            return;
        }
        let limit = (ui.available_width() * 0.46).clamp(175., 500.);
        let width = self.prefs.width.clamp(175., limit);
        let out = egui::Panel::left("project-explorer")
            .resizable(true)
            .default_size(width)
            .size_range(175. ..=limit)
            .show(ui, |ui| self.tree(ui));
        let resized = out.response.rect.width();
        if (width - resized).abs() >= 1. {
            self.prefs.width = resized;
            self.changed();
        }
    }

    fn flatten<'a>(
        &'a self,
        path: &Path,
        depth: usize,
        query: &str,
        rows: &mut Vec<(&'a Entry, usize)>,
    ) {
        let Some(Ok(list)) = self.cache.get(path) else {
            return;
        };
        for entry in &list.entries {
            if rows.len() == MAX_ROWS {
                break;
            }
            let kind = Kind::of(&entry.path);
            if entry.folder
                || entry.name.to_lowercase().contains(query)
                    && match self.filter {
                        1 => kind == Kind::Model,
                        2 => kind == Kind::Wav,
                        3 => matches!(kind, Kind::Png | Kind::Photo),
                        4 => kind == Kind::Video,
                        5 => kind == Kind::Markdown,
                        _ => true,
                    }
            {
                rows.push((entry, depth));
            }
            if entry.folder
                && self
                    .expanded
                    .contains(entry.path.strip_prefix(&self.root).unwrap_or(&entry.path))
            {
                self.flatten(&entry.path, depth + 1, query, rows);
            }
        }
    }

    fn tree(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let title = if self.standalone {
                label(ui.ctx(), "Fichiers", "Files")
            } else {
                label(ui.ctx(), "Fichiers du projet", "Project files")
            };
            ui.strong(title);
            if !self.standalone && theme::panel_close(ui) {
                self.toggle();
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(label(ui.ctx(), "Ouvrir un dossier…", "Open folder…"))
                .clicked()
                && let Some(root) = rfd::FileDialog::new().pick_folder()
            {
                self.change_root(root);
            }
            if let Some(project) = &self.project
                && project != &self.root
                && ui
                    .button(label(ui.ctx(), "Dossier du projet", "Project folder"))
                    .clicked()
            {
                self.change_root(project.clone());
            }
            if ui
                .small_button(label(ui.ctx(), "Actualiser", "Refresh"))
                .clicked()
            {
                self.cache.clear();
            }
        });
        ui.horizontal(|ui| {
            file_icon(ui, true, Kind::Other);
            ui.add(
                egui::Label::new(egui::RichText::new(crate::display_name(&self.root)).strong())
                    .truncate(),
            )
            .on_hover_text(self.root.display().to_string());
        });
        if let Some((path, Some(repo))) = &self.repository
            && path == &self.root
        {
            ui.horizontal(|ui| {
                branch_icon(ui);
                ui.add(
                    egui::Label::new(egui::RichText::new(repo.caption()).weak().small()).truncate(),
                );
            });
        }
        ui.horizontal_wrapped(|ui| {
            for (i, title) in [
                label(ui.ctx(), "Tous", "All"),
                "Blockbench",
                "Audio",
                "Images",
                label(ui.ctx(), "Vidéos", "Videos"),
                "Markdown",
            ]
            .into_iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.filter, i, title);
            }
        });
        if let Some(message) = &self.message {
            ui.colored_label(crate::WARN, message);
        }
        let query = if let Some(search) = &mut self.search {
            let input = ui.add(
                egui::TextEdit::singleline(search)
                    .desired_width(f32::INFINITY)
                    .hint_text(label(
                        ui.ctx(),
                        "Rechercher dans les dossiers ouverts",
                        "Search open folders",
                    )),
            );
            if std::mem::take(&mut self.focus_search) {
                input.request_focus();
            }
            search.trim().to_lowercase()
        } else {
            String::new()
        };
        let mut rows = Vec::new();
        self.flatten(&self.root, 0, &query, &mut rows);
        match self.cache.get(&self.root) {
            None => {
                ui.spinner();
            }
            Some(Err(e)) => {
                ui.colored_label(crate::WARN, e);
            }
            Some(Ok(list)) if list.entries.is_empty() => {
                ui.weak(label(ui.ctx(), "Dossier vide.", "Empty folder."));
            }
            Some(Ok(_)) if rows.is_empty() => {
                ui.weak(label(
                    ui.ctx(),
                    "Aucun fichier de ce type.",
                    "No files of this type.",
                ));
            }
            _ => {}
        }
        if rows.len() == MAX_ROWS
            || self
                .cache
                .values()
                .any(|r| r.as_ref().is_ok_and(|list| list.limited))
        {
            ui.weak(label(
                ui.ctx(),
                "Liste limitée · ouvre un sous-dossier.",
                "List limited · open a subfolder.",
            ));
        }
        let mut wanted = None;
        let row_height = ui.spacing().interact_size.y;
        egui::ScrollArea::vertical()
            .id_salt(("explorer", &self.root, self.filter))
            .show_rows(ui, row_height, rows.len(), |ui, range| {
                for (entry, depth) in &rows[range] {
                    let Ok(rel) = entry.path.strip_prefix(&self.root) else {
                        continue;
                    };
                    if !relative(rel) {
                        continue;
                    }
                    let folder_open = entry.folder && self.expanded.contains(rel);
                    ui.horizontal(|ui| {
                        ui.add_space((*depth).min(10) as f32 * 13.);
                        file_icon(ui, entry.folder, Kind::of(&entry.path));
                        let marker = if folder_open {
                            "▾ "
                        } else if entry.folder {
                            "▸ "
                        } else {
                            "  "
                        };
                        let selected = self
                            .key()
                            .is_some_and(|k| k.root == self.root && k.path == rel);
                        let row = ui
                            .add_sized(
                                [ui.available_width(), row_height],
                                egui::Button::selectable(
                                    selected,
                                    format!("{marker}{}", entry.name),
                                )
                                .truncate()
                                .sense(egui::Sense::click_and_drag()),
                            )
                            .on_hover_text(entry.path.display().to_string());
                        let key = || FileKey {
                            root: self.root.clone(),
                            path: rel.to_owned(),
                        };
                        if entry.folder {
                            if row.clicked() {
                                wanted = Some(TreeAction::Folder(rel.to_owned()));
                            }
                        } else {
                            if row.double_clicked() {
                                wanted = Some(TreeAction::Open(key(), true));
                            } else if row.clicked() {
                                wanted = Some(TreeAction::Open(key(), false));
                            }
                            if row.drag_started()
                                && matches!(Kind::of(&entry.path), Kind::Png | Kind::Wav)
                            {
                                crate::stage::drag_media(&row, entry.path.clone());
                            }
                            row.context_menu(|ui| {
                                if ui
                                    .button(label(ui.ctx(), "Ouvrir dans un onglet", "Open in tab"))
                                    .clicked()
                                {
                                    wanted = Some(TreeAction::Open(key(), true));
                                    ui.close();
                                }
                                if ui
                                    .button(label(
                                        ui.ctx(),
                                        "Afficher dans l’Explorateur",
                                        "Show in Explorer",
                                    ))
                                    .clicked()
                                {
                                    wanted = Some(TreeAction::Reveal(key()));
                                    ui.close();
                                }
                            });
                        }
                        if folder_open && !self.cache.contains_key(&entry.path) {
                            ui.spinner();
                        }
                    });
                }
            });
        match wanted {
            Some(TreeAction::Folder(path)) => {
                if self.expanded.remove(&path) {
                    self.expanded.retain(|p| !p.starts_with(&path));
                    self.cache
                        .retain(|p, _| !p.starts_with(self.root.join(&path)));
                } else if self.expanded.len() < MAX_DIRS {
                    self.expanded.insert(path);
                }
                self.changed();
            }
            Some(TreeAction::Open(key, pin)) => {
                self.clear_document_history();
                self.open(key, pin);
            }
            Some(TreeAction::Reveal(key)) => self.message = source::reveal(&key).err(),
            None => {}
        }
    }

    pub(in crate::studio) fn view(
        &mut self,
        ui: &mut egui::Ui,
        stage_ready: bool,
    ) -> Option<crate::stage::ResourceModel> {
        let key = self.key()?.clone();
        let mut pin = false;
        let mut reload = false;
        let mut import = false;
        let mut link = None;
        let markdown = Kind::of(&key.path) == Kind::Markdown;
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading(crate::display_name(&key.path))
                    .on_hover_text(key.full().display().to_string());
                if self.active == Some(Tab::Preview) {
                    pin = ui
                        .button(label(ui.ctx(), "Ouvrir dans un onglet", "Open in tab"))
                        .clicked();
                }
                let mut actions = |ui: &mut egui::Ui| {
                    reload = ui
                        .button(label(ui.ctx(), "Actualiser", "Refresh"))
                        .clicked();
                    let reveal = ui
                        .button(label(
                            ui.ctx(),
                            "Afficher dans l’Explorateur",
                            "Show in Explorer",
                        ))
                        .clicked();
                    if reveal {
                        self.message = source::reveal(&key).err();
                    }
                    reload || reveal
                };
                if markdown {
                    ui.menu_button("…", |ui| {
                        if actions(ui) {
                            ui.close();
                        }
                    })
                    .response
                    .on_hover_text(label(
                        ui.ctx(),
                        "Actions du fichier",
                        "File actions",
                    ));
                } else {
                    actions(ui);
                }
            });
            if !markdown {
                ui.add(egui::Label::new(key.full().display().to_string()).truncate())
                    .on_hover_text(key.full().display().to_string());
            }
            if let Some(message) = &self.message {
                ui.colored_label(crate::WARN, message);
            }
            match self.displayed.as_mut().map(|(_, p)| p) {
                None => {
                    ui.spinner();
                }
                Some(Err(e)) => {
                    ui.colored_label(crate::WARN, e);
                }
                Some(Ok(Preview::Details { size, prefix })) => {
                    ui.label(format!("{size} octets"));
                    ui.weak(label(
                        ui.ctx(),
                        "Aperçu hexadécimal · début du fichier",
                        "Hexadecimal preview · beginning of file",
                    ));
                    egui::ScrollArea::both().show(ui, |ui| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(prefix.as_str()).monospace())
                                .selectable(true),
                        );
                    });
                }
                Some(Ok(Preview::Document(doc))) => {
                    link = doc.panel(ui, &key, self.doc_anchor.take())
                }
                Some(Ok(Preview::Video(movie))) => self.video.panel(ui, movie),
                Some(Ok(Preview::Image(image, original))) => {
                    let texture = self.texture.get_or_insert_with(|| {
                        ui.ctx().load_texture(
                            "project-file",
                            image.clone(),
                            egui::TextureOptions::NEAREST,
                        )
                    });
                    ui.label(format!(
                        "{} × {} px",
                        original.x as usize, original.y as usize
                    ));
                    let size = texture.resolution_vec2();
                    let fit = (ui.available_width() / size.x)
                        .min(ui.available_height() / size.y)
                        .clamp(0.1, 1.);
                    ui.add(egui::Image::new((texture.id(), size * fit)));
                }
                Some(Ok(Preview::Audio(wave, seconds))) => self.audio.panel(ui, wave, *seconds),
                Some(Ok(Preview::Model(model))) => {
                    model.panel(ui);
                    import = ui
                        .add_enabled(
                            stage_ready,
                            egui::Button::new(label(
                                ui.ctx(),
                                "Préparer l’import au plateau",
                                "Prepare stage import",
                            )),
                        )
                        .clicked();
                }
            }
        });
        if let Some(place) = link {
            self.follow_document_link(place);
        } else if pin {
            self.open(key, true);
        } else if reload {
            self.select(self.active);
        } else if import && let Some((_, Ok(Preview::Model(model)))) = self.displayed.take() {
            self.dismiss();
            return Some(*model);
        }
        None
    }
}

enum TreeAction {
    Folder(PathBuf),
    Open(FileKey, bool),
    Reveal(FileKey),
}

fn file_icon(ui: &mut egui::Ui, folder: bool, kind: Kind) {
    use egui::{Stroke, pos2, vec2};
    let (r, _) = ui.allocate_exact_size(vec2(13., 15.), egui::Sense::hover());
    let icon = ui.painter_at(r);
    let muted = ui.visuals().weak_text_color();
    let stroke = Stroke::new(1.1, muted);
    let point = |x, y| pos2(r.left() + x, r.top() + y);
    let outline = if folder {
        vec![
            point(1., 12.),
            point(1., 4.),
            point(5., 4.),
            point(7., 6.),
            point(12., 6.),
            point(12., 12.),
        ]
    } else {
        vec![
            point(3., 13.),
            point(3., 3.),
            point(8., 3.),
            point(11., 6.),
            point(11., 13.),
        ]
    };
    icon.add(egui::Shape::closed_line(outline, stroke));
    if matches!(kind, Kind::Markdown | Kind::Video) && !folder {
        icon.line_segment(
            [point(5., 9.), point(9., 9.)],
            Stroke::new(1.3, ui.visuals().hyperlink_color),
        );
    }
}

fn branch_icon(ui: &mut egui::Ui) {
    use egui::{Stroke, pos2, vec2};
    let (r, _) = ui.allocate_exact_size(vec2(12., 12.), egui::Sense::hover());
    let stroke = Stroke::new(1., ui.visuals().weak_text_color());
    let p = |x, y| pos2(r.left() + x, r.top() + y);
    let paint = ui.painter_at(r);
    paint.line_segment([p(3., 4.), p(3., 9.)], stroke);
    paint.line_segment([p(3., 7.), p(9., 4.)], stroke);
    for dot in [p(3., 2.5), p(9., 2.5), p(3., 10.)] {
        paint.circle_stroke(dot, 1.3, stroke);
    }
}
