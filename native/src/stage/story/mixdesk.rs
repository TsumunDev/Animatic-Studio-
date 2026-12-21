use super::*;
use std::collections::{BTreeMap, BTreeSet};
type Peaks = BTreeMap<String, Option<Vec<f32>>>;

pub(super) struct Desk {
    pub gain: [u8; 3],
    pub end: Option<u32>,
    pub peaks: Peaks,
    solo: Option<usize>,
    job: Option<std::thread::JoinHandle<Peaks>>,
}
impl Default for Desk {
    fn default() -> Self {
        Self {
            gain: [100; 3],
            end: None,
            peaks: Peaks::new(),
            solo: None,
            job: None,
        }
    }
}
impl Board {
    pub fn audible(&self, i: usize) -> bool {
        !self.muted[i] && self.mix.solo.is_none_or(|id| id == i)
    }
    pub fn mix_panel(&mut self, ui: &mut Ui, root: &Path) {
        if let Some(job) = &self.mix.job {
            if job.is_finished() {
                self.mix.peaks = self.mix.job.take().unwrap().join().unwrap_or_default();
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            }
        }
        ui.menu_button("Mix témoin", |ui| {
            let previous = (self.mix.solo, self.mix.gain, self.muted);
            for (i, label) in TRACKS.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(*label);
                    ui.checkbox(&mut self.muted[i], "Muet");
                    let selected = self.mix.solo == Some(i);
                    if ui.selectable_label(selected, "Solo").clicked() {
                        self.mix.solo = (!selected).then_some(i);
                    }
                    ui.add(
                        egui::DragValue::new(&mut self.mix.gain[i])
                            .range(0..=150)
                            .suffix(" %"),
                    );
                });
            }
            if previous != (self.mix.solo, self.mix.gain, self.muted) && self.playing.is_some() {
                self.pause();
            }
            if ui
                .add_enabled(
                    self.mix.job.is_none(),
                    Button::new("Actualiser les formes d’onde"),
                )
                .clicked()
            {
                let files = self
                    .doc
                    .cut
                    .shots
                    .iter()
                    .flat_map(|s| &s.cues)
                    .filter(|c| !c.file.is_empty())
                    .map(|c| c.file.clone())
                    .collect::<BTreeSet<_>>();
                let root = root.to_owned();
                self.mix.job = Some(std::thread::spawn(move || {
                    files
                        .into_iter()
                        .map(|f| {
                            let v = audio::mix::peaks(&root, &f);
                            (f, v)
                        })
                        .collect()
                }));
                self.tracks = true;
            }
            if self.mix.job.is_some() {
                ui.spinner();
            }
            for (name, _) in self.mix.peaks.iter().filter(|(_, p)| p.is_none()) {
                ui.colored_label(WARN, format!("WAV absent ou invalide · {name}"));
            }
            ui.weak("Réglages de session · écoute et exports témoins");
        });
    }
}
