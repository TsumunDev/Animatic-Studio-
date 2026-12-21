//! Explicit viewport profiles. Regrid foreground only if its footprint is identical.
use crate::Studio;
use eframe::egui;
use std::collections::BTreeSet;

type Cells = BTreeSet<(i32, i32)>;

fn remap(bounds: [i32; 4], cells: &Cells, old: u8, new: u8) -> Option<Cells> {
    let [x, z, end_x, end_z] = bounds;
    let (a, b) = (i32::from(old), i32::from(new));
    let mut result = Cells::new();
    if !(1..=8).contains(&a) || !(1..=8).contains(&b) || cells.len() > 128 {
        return None;
    }
    let (width, depth) = (end_x - x + 1, end_z - z + 1);
    let mut marked = 0;
    for &(i, j) in cells {
        if i < 0 || j < 0 || i > (width - 1) / a || j > (depth - 1) / a {
            return None;
        }
        let max_x = ((i + 1) * a).min(width);
        let max_z = ((j + 1) * a).min(depth);
        marked += (max_x - i * a) * (max_z - j * a);
        for u in i * a / b..=(max_x - 1) / b {
            for v in j * a / b..=(max_z - 1) / b {
                result.insert((u, v));
                if result.len() > 128 {
                    return None;
                }
            }
        }
    }
    let covered = result
        .iter()
        .map(|(i, j)| (width - i * b).min(b) * (depth - j * b).min(b))
        .sum::<i32>();
    (covered == marked).then_some(result)
}

fn center(bounds: [i32; 4], side: u8) -> Cells {
    let [x, z, x1, z1] = bounds;
    let last_x = (x1 - x) / i32::from(side);
    let last_z = (z1 - z) / i32::from(side);
    let mut result = Cells::new();
    for u in last_x / 2..=(last_x + 1) / 2 {
        for v in last_z / 2..=(last_z + 1) / 2 {
            result.insert((u, v));
        }
    }
    result
}

impl Studio {
    pub(crate) fn opening_controls(&mut self, ui: &mut egui::Ui) {
        if self.tile_side != 8 {
            return;
        }
        if let Some(bounds) = self.selected {
            if ui.button("Préparer l’ouverture progressive").on_hover_text("Le fichier démarre sur le premier plan. Animatic Studio ouvre ensuite toutes les zones dans Blender.").clicked() {
                if self.foreground_selection!=Some((bounds,8)) || self.foreground.is_empty(){
                    self.foreground=center(bounds,8);
                    self.foreground_selection=Some((bounds,8));
                }
                self.focus=true;
                self.progressive=true;
                self.open_when_ready=true;
            }
            if self.focus {
                ui.checkbox(
                    &mut self.progressive,
                    "Charger ensuite toute la carte dans Blender",
                );
                if self.progressive {
                    ui.small("Le fichier garde le premier plan marqué (centre si vide lors de la préparation). Échap arrête l’ajout de zones. Sous Windows, le chargement ralentit ou s’arrête si la marge de RAM estimée passe sous 3 Gio.");
                }
            }
        }
    }

    pub(crate) fn navigation_controls(&mut self, ui: &mut egui::Ui) {
        let active = self
            .selected
            .filter(|b| self.foreground_selection == Some((*b, self.tile_side)));
        let marked = active.is_some() && !self.foreground.is_empty();
        let caves = self.filters.hide || self.filters.fill;
        ui.label(format!(
            "Secteurs de {} × {} chunks",
            self.tile_side, self.tile_side
        ));
        ui.horizontal_wrapped(|ui| {
            for (side,label) in [(8,"Navigation 8 × 8"),(2,"Édition 2 × 2")] {
                let target = if marked {
                    active.and_then(|b| remap(b,&self.foreground,self.tile_side,side))
                } else {Some(Cells::new())};
                let available = target.is_some() && (!caves || self.tile_side==side);
                let selected = self.tile_side == side && (side!=8 || self.instances && self.dense);
                if ui.add_enabled(available, egui::Button::selectable(selected,label))
                    .on_disabled_hover_text("Le premier plan doit couvrir des secteurs entiers (128 maximum). Les filtres de grottes dépendent de la grille.")
                    .clicked() && let Some(cells)=target {
                    self.tile_side=side;
                    self.foreground=cells;
                    self.foreground_selection = self.selected.map(|b| (b,side));
                    if side==8 { self.instances=true; self.dense=true; }
                }
            }
        });
        if self.tile_side == 8 && self.instances && self.dense {
            ui.small("Navigation · faces regroupées par bloc, moins de maillages à dessiner. Même détail, sélection par secteurs de 128 blocs.");
        } else {
            ui.small("Navigation active les deux partages. Édition garde tes options avec des secteurs de 32 blocs.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn center_keeps_whole_tiles_even_at_negative_coordinates() {
        assert_eq!(
            center([128, -64, 191, -1], 8),
            Cells::from([(3, 3), (3, 4), (4, 3), (4, 4)])
        );
        assert_eq!(center([-10, -12, -10, -11], 8), Cells::from([(0, 0)]));
    }
    #[test]
    fn exact_foreground_round_trip_and_clipped_edge() {
        let bounds = [-9, -4, 0, 4];
        let a = Cells::from([(0, 0), (1, 1)]);
        let b = remap(bounds, &a, 8, 2).unwrap();
        assert_eq!(b.len(), 17);
        assert_eq!(remap(bounds, &b, 2, 8), Some(a));
        assert_eq!(remap(bounds, &Cells::from([(0, 0)]), 2, 8), None);
        assert_eq!(
            remap(
                [0, 0, 63, 63],
                &(0..9).map(|i| (i % 8, i / 8)).collect(),
                8,
                2
            ),
            None
        );
    }
}
