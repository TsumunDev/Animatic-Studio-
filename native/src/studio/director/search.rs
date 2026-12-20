//! A search result is applicable only to its original frame and filters.
use super::*;
use egui::{Button, DragValue, Ui};
use serde_json::{Value, json};
#[derive(Default, Clone, PartialEq, Eq)]
pub(super) struct Query {
    terrain: &'static str,
    biome: String,
    water: u32,
    heights: bool,
    min: i32,
    max: i32,
}
pub(super) struct Ranking {
    frame: Frame,
    query: Query,
    overlap: u32,
    results: Value,
}
impl Desk {
    fn rank(&mut self, app: &Studio) -> R<()> {
        let frame = self.frame(app)?;
        let path = self
            .project
            .as_ref()
            .unwrap()
            .region(&frame.dimension)?
            .to_owned();
        let query = self.query.clone();
        let overlap = self.overlap;
        let mut filters = json!({"overlap_chunks":overlap});
        if !query.terrain.is_empty() {
            filters["terrain"] = json!(query.terrain)
        }
        if query.water != 0 {
            filters["min_water_fraction"] = json!(f64::from(query.water) / 100.)
        }
        if query.heights {
            filters["min_altitude"] = json!(query.min);
            filters["max_altitude"] = json!(query.max)
        }
        if !query.biome.trim().is_empty() {
            filters["biome"] = json!(query.biome.trim())
        }
        self.note("Lecture des surfaces voisines…");
        self.worker = Some(thread::spawn(move || {
            let results = crate::scout::search(&path, frame.bounds(), &filters)?;
            Ok(ResultData::Ranked(Box::new(Ranking {
                frame,
                query,
                overlap,
                results,
            })))
        }));
        Ok(())
    }
    pub(super) fn search(&mut self, app: &mut Studio, ui: &mut Ui, ready: bool) {
        ui.collapsing("Comparer les terrains voisins", |ui| {
            let q = &mut self.query;
            ui.horizontal_wrapped(|ui| {
                for (name, id) in [
                    ("Tout", ""),
                    ("Eau", "water"),
                    ("Neige", "snow"),
                    ("Herbe", "grass"),
                    ("Sable", "sand"),
                    ("Roche", "stone"),
                ] {
                    ui.selectable_value(&mut q.terrain, id, name);
                }
            });
            ui.add(
                egui::TextEdit::singleline(&mut q.biome)
                    .hint_text("Biome · minecraft:river")
                    .char_limit(128),
            );
            ui.horizontal(|ui| {
                ui.label("Eau min.");
                ui.add(DragValue::new(&mut q.water).range(0..=100).suffix(" %"));
                ui.checkbox(&mut q.heights, "Altitude");
            });
            if q.heights {
                ui.horizontal(|ui| {
                    ui.add(
                        DragValue::new(&mut q.min)
                            .range(-2048..=q.max)
                            .prefix("Y min "),
                    );
                    ui.add(
                        DragValue::new(&mut q.max)
                            .range(q.min..=2047)
                            .prefix("Y max "),
                    );
                });
            }
            if ui
                .add_enabled(ready, Button::new("Classer les cadres"))
                .clicked()
                && let Err(e) = self.rank(app)
            {
                self.error(e)
            }
            let Some(r) = &self.ranking else { return };
            if self.query != r.query
                || self.overlap != r.overlap
                || self.frame(app).as_ref().ok() != Some(&r.frame)
            {
                ui.small("Critères modifiés · relance le classement.");
                return;
            }
            let mut pick = None;
            for c in r.results["candidates"].as_array().into_iter().flatten() {
                let Some(dir) = c["direction"].as_str() else {
                    continue;
                };
                let label = match dir {
                    "same" => "Ici",
                    "north" => "Nord",
                    "south" => "Sud",
                    "east" => "Est",
                    "west" => "Ouest",
                    _ => continue,
                };
                let missing = c["summary"]["missing_chunks"]
                    .as_array()
                    .map_or(0, Vec::len);
                let matched = if c["matched"] == true {
                    format!("{:.0} %", 100. * c["score"].as_f64().unwrap_or_default())
                } else {
                    "hors filtre".into()
                };
                let name = format!("{label}   /   {matched}   /   {missing} abs.");
                let wet = c["water_seam_pairs"].as_u64().unwrap_or_default();
                if ui
                    .add_enabled(ready, Button::new(name))
                    .on_hover_text(format!(
                        "{wet} colonnes d’eau au raccord · {missing} chunks absents"
                    ))
                    .clicked()
                {
                    pick = Some(r.frame.extend(dir, r.overlap));
                }
            }
            if let Some(frame) = pick
                && let Err(e) = frame.and_then(|f| self.apply(app, ui.ctx(), &f))
            {
                self.error(e)
            }
        });
    }
}
