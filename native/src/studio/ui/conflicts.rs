//! An explicit, bounded comparison of PNG names, independent of export results.
use super::*;
use std::{path::PathBuf, thread::JoinHandle};
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Report {
    total: usize,
    textures: usize,
    examples: Vec<(String, Vec<usize>)>,
}
impl Report {
    fn valid(&self, n: usize) -> bool {
        self.textures <= 120000
            && self.total <= self.textures
            && self.examples.len() == self.total.min(16)
            && self.examples.iter().all(|(name, ranks)| {
                name.len() <= 256
                    && !name.is_empty()
                    && !name.contains("..")
                    && name.bytes().all(|b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-:/".contains(&b)
                    })
                    && ranks.len() >= 2
                    && ranks
                        .windows(2)
                        .all(|p| p[0] >= 1 && p[0] < p[1] && p[1] <= n)
            })
    }
}
#[derive(Default)]
pub(crate) struct PackScan {
    paths: Vec<PathBuf>,
    job: Option<JoinHandle<Option<Report>>>,
    result: Option<Option<Report>>,
}
fn inspect(tools: &crate::Tools, paths: &[PathBuf]) -> Option<Report> {
    if !(2..=MAX_PACKS).contains(&paths.len()) || paths.iter().any(|p| !p.is_absolute()) {
        return None;
    }
    let mut cmd = crate::backend::quiet_command(tools.python.as_deref()?);
    cmd.args(["-B", "-X", "utf8"])
        .arg(tools.pipeline.with_file_name("stage_textures.py"))
        .arg("--inspect-packs")
        .args(paths);
    let bytes = crate::backend::run_inner(cmd, "Comparaison des packs", 16384, None).ok()?;
    let report: Report = serde_json::from_slice(&bytes).ok()?;
    report.valid(paths.len()).then_some(report)
}
impl Studio {
    pub(super) fn pack_report(&mut self, ui: &mut egui::Ui) {
        let scan = &mut self.pack_scan;
        let paths = &self.first_wins_packs;
        if scan.job.as_ref().is_some_and(|job| job.is_finished()) {
            scan.result = Some(scan.job.take().unwrap().join().ok().flatten());
        }
        if scan.paths != *paths {
            scan.result = None;
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong("Conflits de textures");
            if scan.job.is_some() {
                ui.spinner();
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            } else if paths.len() >= 2 && ui.button("Analyser").clicked() {
                scan.result = None;
                scan.paths = paths.clone();
                let input = paths.clone();
                let tools = self.tools.clone();
                scan.job = std::thread::Builder::new()
                    .name("pack-index".into())
                    .spawn(move || inspect(tools.as_ref()?, &input))
                    .ok();
                if scan.job.is_none() {
                    scan.result = Some(None)
                }
                ui.ctx().request_repaint();
            }
        });
        if paths.len() < 2 {
            ui.small("Ajoute au moins deux packs dans Client et packs pour les comparer. Base Minecraft exclue.");
        } else if let Some(result) = &scan.result {
            if let Some(r) = result {
                ui.label(format!("{} en commun sur {} PNG", r.total, r.textures));
                if r.total > 0 {
                    egui::CollapsingHeader::new("Priorités · 16 premiers résultats")
                        .default_open(true)
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("pack-overlaps")
                                .max_height(122.)
                                .show(ui, |ui| {
                                    for (name, ranks) in &r.examples {
                                        ui.add(egui::Label::new(name).truncate())
                                            .on_hover_text(name);
                                        let winner = &paths[ranks[0] - 1];
                                        ui.add(egui::Label::new(display_name(winner)).truncate())
                                            .on_hover_text(winner.display().to_string());
                                        ui.small(format!(
                                            "Retenu · n°{}     Masqués · {}",
                                            ranks[0],
                                            ranks[1..]
                                                .iter()
                                                .map(usize::to_string)
                                                .collect::<Vec<_>>()
                                                .join(", ")
                                        ));
                                    }
                                });
                        });
                }
                ui.small("Inventaire des noms à la dernière analyse. Relance après modification.");
            } else {
                ui.colored_label(WARN,"Analyse impossible. Vérifie les packs, Python et la limite de 120 000 entrées.");
            }
        } else {
            ui.small("Comparer tous les noms de PNG, hors client. L’export précise les textures utilisées.");
        }
    }
}
#[test]
fn candidate_priority_is_strict() {
    let mut r = Report {
        total: 1,
        textures: 2,
        examples: vec![("minecraft:block/stone".into(), vec![1, 2])],
    };
    assert!(r.valid(2));
    r.examples[0].1.reverse();
    assert!(!r.valid(2));
    r.examples[0].1 = vec![1, 3];
    assert!(!r.valid(2));
}

#[cfg(test)]
pub(crate) fn inspect_for_test(
    tools: &crate::Tools,
    paths: &[PathBuf],
) -> Vec<(String, Vec<usize>)> {
    inspect(tools, paths).unwrap().examples
}
