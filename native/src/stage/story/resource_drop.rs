//! Drop into an existing actor lane or shot. Never create a cut as a side effect.
use super::*;
use crate::stage::performance::Resource;

impl Board {
    pub(in crate::stage) fn insert_clip(&mut self, resource: &Resource, id: u64, at: u32) {
        self.edit(false, |cut, pos| {
            if at >= cut.duration() {
                return Err("Image hors montage.".into());
            }
            let item = cut
                .cast
                .items
                .iter_mut()
                .find(|s| s.id == id)
                .ok_or("Acteur absent.")?;
            item.compatible_clip(resource)?;
            resource.check()?;
            item.place_clip(resource, at)?;
            pos.focus = Some(id);
            Ok(())
        });
    }
    pub(super) fn resource_drop(
        &mut self,
        ui: &Ui,
        root: &Path,
        r: &egui::Response,
        at: u32,
        row: i32,
        lanes: usize,
    ) -> bool {
        let Some(resource) = r.dnd_hover_payload::<Resource>() else {
            return false;
        };
        let (Some(pt), true) = (
            ui.input(|i| i.pointer.hover_pos()),
            !ui.input(|i| i.key_pressed(egui::Key::Escape)),
        ) else {
            return false;
        };
        let released = r.dnd_release_payload::<Resource>().is_some();
        let target = match resource.as_ref() {
            Resource::Clip { name, .. } => {
                let actor = self
                    .doc
                    .cut
                    .cast
                    .items
                    .iter()
                    .filter(|s| s.actor())
                    .nth(row.max(0) as usize)
                    .filter(|_| row >= 0);
                actor
                    .ok_or_else(|| "Vise la piste d’un personnage.".to_owned())
                    .and_then(|item| {
                        item.compatible_clip(&resource)?;
                        Ok((item.id, format!("{} · {name} · i{at}", item.name)))
                    })
                    .map(|(id, label)| {
                        if released {
                            self.insert_clip(&resource, id, at);
                        }
                        label
                    })
            }
            Resource::Media(path) => {
                let track = row - lanes as i32;
                let wav = path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"));
                if let Some((i, local)) = self.doc.cut.locate(at) {
                    let id = self.doc.cut.shots[i].id;
                    if wav
                        && self.tracks
                        && (0..3).contains(&track)
                        && path.parent() == Some(root.join("audio").as_path())
                    {
                        let name = path.file_name().unwrap_or_default().to_string_lossy();
                        if released {
                            self.edit(false, |cut, _| {
                                if audio::load_clip(root, &name).is_none() {
                                    return Err("WAV absent ou invalide.".into());
                                }
                                if track == 0 {
                                    cut.shots[i].card.candidate =
                                        Some(profiles::Take::read(root, &name, local)?);
                                    return Ok(());
                                }
                                cut.shots[i].cues.push(Cue {
                                    track: track as u8,
                                    label: name.chars().take(50).collect(),
                                    file: name.to_string(),
                                    at: local,
                                    locked: false,
                                });
                                Ok(())
                            });
                        }
                        Ok(format!("{} · P{id:02} · i{local}", TRACKS[track as usize]))
                    } else if !wav
                        && pt.y >= r.rect.top() + 22.
                        && row < 0
                        && path.starts_with(root)
                    {
                        if released {
                            self.pin_image(root, path, id, local);
                        }
                        Ok(format!("Référence · P{id:02}"))
                    } else {
                        Err("Dépose un WAV du dossier audio sur sa piste ou un PNG du projet sur un plan.".into())
                    }
                } else {
                    Err("Crée un plan avant de lui associer un média.".into())
                }
            }
        };
        let col = if target.is_ok() {
            theme::accent_over_image(ui)
        } else {
            WARN
        };
        if released && let Err(e) = &target {
            self.error(e.clone());
        }
        let p = ui.painter_at(r.rect);
        p.vline(pt.x, r.rect.y_range(), egui::Stroke::new(2., col));
        p.text(
            egui::pos2(r.rect.left() + 6., r.rect.top() + 3.),
            egui::Align2::LEFT_TOP,
            target.unwrap_or_else(|e| e),
            egui::FontId::proportional(14.),
            col,
        );
        true
    }
    pub(super) fn attach_image(&mut self, root: &Path, path: &Path, id: u64) {
        let at = self
            .current()
            .filter(|(i, _)| self.doc.cut.shots[*i].id == id)
            .map_or(0, |(_, t)| t);
        self.pin_image(root, path, id, at)
    }
    fn pin_image(&mut self, root: &Path, path: &Path, id: u64, local: u32) {
        self.edit(false, |cut, _| {
            let shot = cut
                .shots
                .iter_mut()
                .find(|s| s.id == id)
                .ok_or("Plan indisponible.")?;
            let src = renders::discover(root, path, false)?;
            if let Some(old) = &shot.card.reference
                && shot.card.pins.is_empty()
            {
                shot.card.pins.insert(shot.poster(), old.clone());
            }
            shot.card.pins.insert(local, src.clone());
            shot.card.reference = Some(src);
            Ok(())
        });
    }
}
