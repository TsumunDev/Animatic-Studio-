use super::*;
use crate::{WARN, stage::Live};

pub(super) struct Preview {
    slot: usize,
    pair: [Option<egui::TextureHandle>; 2],
}

fn version(asset: &Asset) -> String {
    let [a, b, c, d, ..] = asset.digest();
    format!("{} · {a:02x}{b:02x}{c:02x}{d:02x}", asset.name())
}

impl Replacement {
    fn bindings_panel(&mut self, ui: &mut egui::Ui) {
        let Some(old) = &self.before.asset else {
            return;
        };
        let mut changed = false;
        for (i, bone) in old.bones.iter().enumerate() {
            let stable = bone.uuid.as_ref().and_then(|id| {
                self.source
                    .bones
                    .iter()
                    .position(|b| b.uuid.as_ref() == Some(id))
            });
            if self
                .source
                .bones
                .iter()
                .any(|b| b.name == bone.name && (bone.uuid.is_none() || b.uuid == bone.uuid))
            {
                continue;
            }
            ui.strong(format!("Associer « {} »", bone.name));
            let selected = &mut self.bindings[i];
            egui::ComboBox::from_id_salt(("bind-joint", i))
                .selected_text(
                    selected.map_or("Choisir un os…", |j| self.source.bones[j].name.as_str()),
                )
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(selected, None, "Sans association")
                        .changed();
                    for (j, b) in self
                        .source
                        .bones
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| stable.is_none_or(|s| s == *j))
                    {
                        changed |= ui.selectable_value(selected, Some(j), &b.name).changed();
                    }
                });
            ui.weak(
                "Les corrections locales, les pistes et les attaches suivront cette articulation.",
            );
        }
        if changed {
            self.sockets = self.attached.iter().map(|p| p.link.bone).collect();
            if let Err(e) = self.refresh() {
                self.delta.refused.push(e);
            }
        }
    }

    fn contacts(&mut self, ui: &mut egui::Ui) {
        if !self.delta.refused.is_empty() {
            return;
        }
        let mut actor = self.before.clone();
        actor.asset = Some(self.candidate.clone());
        ui.add(
            egui::Slider::new(&mut self.angle, -180.0..=180.)
                .suffix("°")
                .text("Rotation de comparaison"),
        );
        ui.columns(2, |cols| {
            cols[0].label(format!("Avant · image {}", self.frame));
            self.views[0].paint(&mut cols[0], &self.before, self.frame, self.angle, 158.);
            cols[1].label("Après · même image");
            self.views[1].paint(&mut cols[1], &actor, self.frame, self.angle, 158.);
        });
        ui.weak("Aperçus recadrés séparément · sans décor ni accessoires.");
        let cast = Cast::default();
        let was = cast.evaluate(&self.before, self.frame).1;
        let now = cast.evaluate(&actor, self.frame).1;
        for (i, prop) in self.attached.iter().enumerate() {
            ui.strong(format!("Attache · {}", prop.name));
            let socket = &mut self.sockets[i];
            egui::ComboBox::from_id_salt(("bind-socket", i))
                .selected_text(&self.candidate.bones[*socket].name)
                .show_ui(ui, |ui| {
                    for (j, b) in self.candidate.bones.iter().enumerate() {
                        ui.selectable_value(socket, j, &b.name);
                    }
                });
            let [x, y, z] = prop.link.offset;
            let a = was[prop.link.bone].point(prop.link.offset);
            let b = now[*socket].point(prop.link.offset);
            ui.label(format!("Décalage local · {x:.3} / {y:.3} / {z:.3}"));
            ui.label(format!(
                "Contact XYZ · image {} · déplacement en blocs {:+.3} / {:+.3} / {:+.3}",
                self.frame,
                b[0] - a[0],
                b[1] - a[1],
                b[2] - a[2]
            ));
        }
    }

    fn load_previews(&mut self, ctx: &egui::Context) {
        let Some(old) = &self.before.asset else {
            return;
        };
        for i in 0..old.images.len().max(self.candidate.images.len()) {
            let pair = [old.images.get(i), self.candidate.images.get(i)];
            if pair[0] == pair[1] {
                continue;
            }
            self.previews.push(Preview {
                slot: i + 1,
                pair: pair.map(|image| {
                    image.map(|v| {
                        let pixels = egui::ColorImage::from_rgba_unmultiplied(
                            [v.width as usize, v.height as usize],
                            &v.rgba,
                        );
                        ctx.load_texture("model-version", pixels, egui::TextureOptions::NEAREST)
                    })
                }),
            });
        }
    }

    fn details(&mut self, ui: &mut egui::Ui) {
        if let Some(old) = &self.before.asset {
            if old.digest() != self.candidate.digest() {
                ui.strong("Source modifiée · contenu différent du modèle en scène");
            }
            if old.bones.iter().all(|b| b.uuid.is_none()) {
                ui.weak("Ancienne version sans identifiants. Association par nom exact.");
            }
            ui.label(format!(
                "Source · {} → {}",
                version(old),
                version(&self.candidate)
            ));
            ui.label(format!(
                "{} clés de scène · {} clips conservés si compatible · {} accessoires",
                self.before.keys.len(),
                old.animations.len(),
                self.attached.len()
            ));
        }
        self.bindings_panel(ui);
        self.contacts(ui);
        for issue in &self.delta.refused {
            ui.colored_label(WARN, issue);
        }
        for change in &self.delta.changes {
            ui.label(format!("• {change}"));
        }
        for preview in &self.previews {
            ui.separator();
            ui.strong(format!("Texture {}", preview.slot));
            ui.columns(2, |cols| {
                for ((col, caption), image) in cols
                    .iter_mut()
                    .zip(["Dans la scène", "Fichier choisi"])
                    .zip(&preview.pair)
                {
                    col.label(caption);
                    if let Some(image) = image {
                        let size = image.resolution_vec2();
                        let scale = (col.available_width() / size.x).min(160. / size.y);
                        col.add(egui::Image::new(image).fit_to_exact_size(size * scale));
                    } else {
                        col.weak("Absente");
                    }
                }
            });
        }
    }
}

impl Live {
    pub(in crate::stage::performance) fn replacement_panel(&mut self, ui: &mut egui::Ui) -> bool {
        let selected = self.editor.selected;
        let Some(actor) = self
            .board
            .doc
            .cut
            .cast
            .items
            .iter()
            .find(|i| Some(i.id) == selected && i.imported())
        else {
            self.editor.replacement = None;
            return false;
        };
        if self.editor.replacement.is_none() {
            let enabled = !actor.locked
                && !self.editor.delete
                && !self.gizmo_active()
                && self.pose_preview().is_none();
            if !ui.add_enabled(enabled,egui::Button::new("Comparer un .bbmodel…"))
                .on_hover_text("Comparer puis remplacer cet acteur sur toute la scène, sans modifier le fichier source.")
                .on_disabled_hover_text("Déverrouille l’acteur et termine la modification en cours.")
                .clicked() { return false; }
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Blockbench", &["bbmodel"])
                .pick_file()
            else {
                return false;
            };
            match Catalog::open(&path).and_then(|source| {
                Replacement::prepare(&self.board.doc.cut.cast, actor.id, &source)
            }) {
                Ok(mut proposal) => {
                    self.board.pause();
                    proposal.frame = self.board.doc.pos.head;
                    proposal.load_previews(ui.ctx());
                    self.editor.replacement = Some(proposal);
                }
                Err(error) => {
                    self.board.error(format!("Comparaison impossible. {error}"));
                    return false;
                }
            }
        }
        let Some(mut proposal) = self.editor.replacement.take() else {
            return false;
        };
        if selected != Some(proposal.before.id)
            || self.board.doc.pos.head != proposal.frame
            || self.board.playing.is_some()
        {
            self.board.error(STALE.into());
            return false;
        }
        let mut confirm = false;
        let mut cancel = false;
        let ctx = ui.ctx();
        let dialog = egui::Modal::new(egui::Id::unique("compare-actor-version")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width()-48.).clamp(200.,590.));
            ui.heading(format!("Remplacer « {} » · n° {} ?",proposal.before.name,proposal.before.id));
            ui.label(format!("Cette instance dans les {} plans de la scène. Les autres instances et le fichier Blockbench restent intacts. Aucun plan épinglé séparément.",self.board.doc.cut.shots.len()));
            ui.separator();
            egui::ScrollArea::vertical().max_height((ctx.content_rect().height()-245.).max(90.)).show(ui, |ui|proposal.details(ui));
            ui.separator();
            if proposal.delta.refused.is_empty() {
                ui.weak("Ancien modèle archivé dans la bibliothèque du projet. Les clés et les décalages locaux sont conservés. Ctrl+Z annule le remplacement.");
            } else {
                ui.colored_label(WARN,"Remplacement bloqué. La scène reste intacte.");
            }
            ui.horizontal_wrapped(|ui| {
                cancel = ui.button("Garder cette version").clicked();
                confirm = ui.add_enabled(proposal.delta.refused.is_empty(),egui::Button::new("Mettre à jour la sélection · tous les plans")).clicked();
            });
        });
        if !cancel && !dialog.should_close() {
            if confirm {
                if let Some(previous) = &proposal.before.asset
                    && let Err(e) =
                        crate::stage::performance::library::save(&self.project, previous)
                {
                    self.board
                        .error(format!("Archivage impossible, scène intacte. {e}"));
                    return true;
                }
                self.board
                    .edit(false, |cut, _| proposal.apply(&mut cut.cast, selected));
            } else {
                self.editor.replacement = Some(proposal);
            }
        }
        true
    }
}
