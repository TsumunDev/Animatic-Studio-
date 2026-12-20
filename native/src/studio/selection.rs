//! Keep the exact block footprint and its inclusive chunk envelope together.
use crate::{Format, JobResult, MapRead, Notice, Studio, compact, parse_bounds};
use eframe::egui;

#[cfg(test)]
mod tests;

pub(crate) struct CenterRequest {
    pub(super) read: MapRead,
    bounds: [i32; 4],
    prior: Option<[i32; 3]>,
}

pub(super) fn whole_chunks([x, z, ex, ez]: [i32; 4]) -> [i32; 4] {
    [x * 16, z * 16, ex * 16 + 15, ez * 16 + 15]
}

fn midpoint([x, z, ex, ez]: [i32; 4]) -> [i32; 2] {
    [x + (ex - x) / 2, z + (ez - z) / 2]
}

fn height(atlas: &geonexis::terrain::Atlas, [x, z]: [i32; 2]) -> Result<i32, String> {
    let (cx, cz) = (x.div_euclid(16), z.div_euclid(16));
    let grid = atlas
        .preview([cx, cz, cx, cz], 1)
        .map_err(|e| e.to_string())?;
    grid.cells[z.rem_euclid(16) as usize][x.rem_euclid(16) as usize]
        .as_ref()
        .map(|(y, _)| *y)
        .filter(|y| (-2048..=2047).contains(y))
        .ok_or_else(|| "Surface indisponible au centre. Origine conservée.".into())
}

impl Studio {
    pub(super) fn cancel_center(&self) {
        if let Some(job) = &self.pending_center {
            job.read.cancel();
        }
    }

    pub(super) fn set_selection(&mut self, bounds: Option<[i32; 4]>, blocks: Option<[i32; 4]>) {
        self.cancel_center();
        self.selected = bounds;
        self.viewport.set_block_selection(
            self.block_mode,
            if self.block_mode {
                blocks.or_else(|| bounds.map(whole_chunks))
            } else {
                None
            },
        );
        self.bounds_edit = false;
        if self.foreground_selection != bounds.map(|b| (b, self.tile_side)) {
            self.foreground.clear();
            self.foreground_selection = bounds.map(|b| (b, self.tile_side));
        }
    }

    pub(super) fn selected_blocks(&self) -> Option<[i32; 4]> {
        if self.block_mode {
            self.viewport.block_bounds()
        } else {
            self.selected.map(whole_chunks)
        }
    }

    pub(super) fn export_crop(
        &self,
        bounds: [i32; 4],
        compact: bool,
    ) -> Result<Option<[i32; 4]>, String> {
        if self.pending_center.is_some() {
            return Err("Attends la lecture de l’altitude centrale.".into());
        }
        if !self.block_mode {
            return Ok(None);
        }
        let blocks = self
            .viewport
            .block_bounds()
            .ok_or("Sélection en blocs incomplète.")?;
        compact::validate_crop(Some(blocks), bounds)?;
        if !compact && blocks != whole_chunks(bounds) {
            return Err("Coupe au bloc près réservée au .blend compact texturé. Choisis ce mode ou aligne la sélection sur les chunks.".into());
        }
        Ok(compact.then_some(blocks))
    }

    pub(super) fn apply_bounds_input(&mut self) -> Result<(), String> {
        if self.block_mode {
            let mut blocks = [0; 4];
            for (value, raw) in blocks.iter_mut().zip(&self.bounds_input) {
                *value = raw
                    .trim()
                    .replace('−', "-")
                    .parse()
                    .map_err(|_| "Indique quatre coordonnées de blocs entières.")?;
            }
            self.set_selection(Some(compact::chunks(blocks)?), Some(blocks));
        } else {
            self.set_selection(Some(parse_bounds(&self.bounds_input)?), None);
        }
        Ok(())
    }

    pub(super) fn selection_controls(&mut self, ui: &mut egui::Ui) {
        let mut mode = self.block_mode;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut mode, false, "Chunks")
                .on_hover_text("Étendre aux chunks entiers");
            ui.selectable_value(&mut mode, true, "Blocs")
                .on_hover_text("Ajuster le contour au bloc près");
        });
        if mode != self.block_mode {
            self.block_mode = mode;
            self.set_selection(self.selected, None);
        }
        if mode {
            ui.small("Alt + glisser pour aligner sur les chunks. Coupe précise en .blend compact texturé.");
        }
        let (Some(bounds), Some(blocks @ [x, z, ex, ez])) = (self.selected, self.selected_blocks())
        else {
            ui.small("Glisse sur la carte ou ouvre Bornes…");
            return;
        };
        ui.label(
            egui::RichText::new(format!(
                "{} chunks · {} × {} blocs",
                crate::count_chunks(bounds),
                ex - x + 1,
                ez - z + 1
            ))
            .color(super::theme::accent(ui)),
        );
        ui.monospace(format!("Blocs X {x} … {ex}\nBlocs Z {z} … {ez}"));
        if self.format == Format::Blend {
            let [ox, oy, oz] = self
                .filters
                .origin
                .unwrap_or([bounds[0] * 16, 0, bounds[1] * 16]);
            ui.small(format!("Origine XYZ · {ox}, {oy}, {oz}"));
            if ui.add_enabled(!self.map_paused && self.pending_center.is_none() && !self.exporting,
                egui::Button::new("Centrer l’origine en surface"))
                .on_hover_text("Fixe le repère au bloc central sur la surface enregistrée, eau ou feuillage compris. Il reste fixe pour les exports suivants.")
                .clicked() {
                self.request_center(blocks, ui.ctx());
            }
            if self.filters.origin.is_some()
                && ui.small_button("Revenir à l’origine du chunk").clicked()
            {
                self.filters.origin = None;
                self.cancel_center();
            }
        }
        if ui.small_button("Effacer le cadre").clicked() {
            self.set_selection(None, None);
        }
    }

    fn request_center(&mut self, bounds: [i32; 4], ctx: &egui::Context) {
        let Some(atlas) = &self.atlas else { return };
        let read = atlas.request();
        self.pending_center = Some(CenterRequest {
            read: read.clone(),
            bounds,
            prior: self.filters.origin,
        });
        let (tx, repaint) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let result = height(&read, midpoint(bounds));
            let _ = tx.send(JobResult::CenterHeight(result));
            repaint.request_repaint();
        });
    }

    pub(super) fn finish_center(&mut self, result: Result<i32, String>) {
        let Some(job) = self.pending_center.take() else {
            return;
        };
        if job.read.cancelled()
            || self.selected_blocks() != Some(job.bounds)
            || self.filters.origin != job.prior
            || self.format != Format::Blend
        {
            return;
        }
        match result {
            Ok(y) => {
                let [x, z] = midpoint(job.bounds);
                self.filters.origin = Some([x, y, z]);
                self.notice = Notice::new(format!("Origine fixée en X {x}, Y {y}, Z {z}."));
            }
            Err(message) => self.notice = Notice::error(message),
        }
    }
}
