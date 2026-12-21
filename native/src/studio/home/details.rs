//! Bounded inspection of an offline card. No project code or shell commands.
use super::{Entry, catalog, covers, egui};
use crate::project::{State, canonical, read};
use std::{path::Path, thread::JoinHandle};

struct Report {
    rows: Vec<(String, String, bool)>,
    summary: String,
}
impl Report {
    fn push(&mut self, label: &str, value: String, ok: bool) {
        self.rows.push((label.into(), value, ok));
    }
    fn check(&mut self, label: &str, path: &Path, dir: bool) {
        let exists = local(path)
            && canonical(path).as_deref() == Ok(path)
            && if dir { path.is_dir() } else { path.is_file() };
        self.summary
            .push_str(&format!("\n{label} = {}", if exists { "ok" } else { "?" }));
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.push(
            label,
            format!("{} · {name}", if exists { "Présent" } else { "À vérifier" }),
            exists,
        );
    }
}
fn local(p: &Path) -> bool {
    #[cfg(windows)]
    {
        matches!(p.components().next(),Some(std::path::Component::Prefix(x)) if matches!(x.kind(),std::path::Prefix::Disk(_)))
            && p.is_absolute()
    }
    #[cfg(not(windows))]
    {
        p.is_absolute()
    }
}

fn usage(root: &Path) -> (u64, bool) {
    let mut dirs = vec![root.to_owned()];
    let (mut count, mut bytes, mut complete) = (0, 0u64, true);
    while let Some(dir) = dirs.pop() {
        if canonical(&dir).as_deref() != Ok(dir.as_path()) {
            complete = false;
            continue;
        }
        let Ok(entries) = dir.read_dir() else {
            complete = false;
            continue;
        };
        for entry in entries {
            count += 1;
            if count > 4096 {
                return (bytes, false);
            }
            let Ok(entry) = entry else {
                complete = false;
                continue;
            };
            let Ok(m) = entry.metadata() else {
                complete = false;
                continue;
            };
            if m.is_file() {
                bytes = bytes.saturating_add(m.len());
            } else if m.is_dir() {
                dirs.push(entry.path())
            } else {
                complete = false
            }
        }
    }
    (bytes, complete)
}
fn inspect(e: &Entry) -> Report {
    let mut r = Report {
        rows: vec![],
        summary: format!("Animatic Studio {}", crate::STUDIO_VERSION),
    };
    let Ok(b) = catalog::binding(&e.root) else {
        r.push("Dossier", "Hors ligne · utiliser Localiser…".into(), false);
        r.summary.push_str("\nProjet indisponible");
        return r;
    };
    if b.world_id != e.world_id
        || b.packs.len() > crate::MAX_PACKS
        || crate::project::identity::load(&e.root) != Ok(e.project_id.clone())
    {
        r.push("Identité", "Carte à actualiser".into(), false);
        r.summary.push_str("\nCarte à actualiser");
        return r;
    }
    if let Ok(st) = read::<State>(&e.root.join("locations.json")) {
        r.summary.push_str(&format!(
            " · r{} · {} prises",
            st.revision,
            st.history.len()
        ));
        if let Some(f) = st.draft {
            r.push(
                "Scène",
                format!(
                    "{} / {} · {}",
                    f.slate.episode, f.slate.scene, f.slate.location
                ),
                true,
            )
        }
        if let Some(t) = st.history.last() {
            r.push(
                "Dernière prise",
                format!("{} · r{}", t.plan.frame.slate.shot, t.plan.revision),
                true,
            );
            let id = &t.plan.id;
            if id.len() == 64 && id.bytes().all(|c| c.is_ascii_hexdigit()) {
                r.check(
                    "Fichier Blender",
                    &e.root.join("takes").join(id).join("scene.blend"),
                    false,
                )
            }
        } else {
            r.push("Prises", "Aucune prise enregistrée".into(), true)
        }
    } else {
        r.push("Registre", "Illisible".into(), false);
        r.summary.push_str("\nRegistre illisible")
    }
    r.check("Monde", &b.world, true);
    if let Some(p) = b.assets {
        r.check("Client", &p, false)
    } else {
        r.push("Client", "Non inscrit".into(), false);
        r.summary.push_str("\nClient non inscrit")
    }
    if b.packs.is_empty() {
        r.push("Packs", "Aucun".into(), true)
    }
    for (i, p) in b.packs.iter().enumerate() {
        r.check(&format!("Pack {:02}", i + 1), p, local(p) && p.is_dir())
    }
    let (bytes, complete) = usage(&e.root);
    let value = format!(
        "{:.1} Mio{}",
        bytes as f64 / 1048576.,
        if complete { "" } else { " minimum" }
    );
    r.summary.push_str(&format!("\nDossier · {value}"));
    r.push("Dossier", value, complete);
    r
}

pub(super) struct Details {
    entry: Entry,
    job: Option<JoinHandle<Report>>,
    report: Option<Report>,
    notice: String,
}
impl Details {
    pub(super) fn new(entry: &Entry) -> Self {
        let e = entry.clone();
        Self {
            entry: entry.clone(),
            job: Some(std::thread::spawn(move || inspect(&e))),
            report: None,
            notice: String::new(),
        }
    }
    pub(super) fn show(&mut self, ctx: &egui::Context) -> bool {
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            self.report = self.job.take().unwrap().join().ok();
        }
        let mut close = false;
        let dialog=egui::Modal::new(egui::Id::unique("details")).show(ctx,|ui|{
            ui.set_width((ctx.content_rect().width()-42.).clamp(160.,440.));
            ui.heading("Détails du projet");
            ui.add(egui::Label::new(egui::RichText::new(&self.entry.title).strong()).truncate());
            ui.separator();
            if let Some(r)=&self.report{
                egui::ScrollArea::vertical().max_height(280.).show(ui,|ui|{
                    for (label,value,ok) in &r.rows{
                        ui.horizontal(|ui|{
                            ui.add_sized([122.,18.],egui::Label::new(label));
                            let color=if *ok{ui.visuals().text_color()}else{super::WARN};
                            ui.add(egui::Label::new(egui::RichText::new(value).color(color)).truncate()).on_hover_text(value);
                        });
                    }
                });
                ui.weak("Présence sur disque · empreintes non vérifiées ici. Le premier pack est prioritaire.");
                ui.separator();
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Copier le diagnostic").on_hover_text("Sans noms de fichiers ni chemins").clicked(){
                        ctx.copy_text(r.summary.clone());self.notice="Diagnostic copié.".into()
                    }
                    if self.entry.available() {
                        #[cfg(windows)]
                        if ui.button("Voir le dossier").clicked() && std::process::Command::new(std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join("explorer.exe")).arg(&self.entry.root).spawn().is_err(){self.notice="Ouverture impossible.".into()}
                        if ui.button("Couverture du profil…").on_hover_text("Remplacer la vignette locale de cette carte. Le projet reste intact.").clicked()
                            && let Some(path)=rfd::FileDialog::new().add_filter("PNG",&["png"]).pick_file(){
                            self.notice=if covers::choose(&self.entry,&path).is_ok(){"Couverture du profil enregistrée."}else{"PNG RVB ou RVBA requis · 1 281 × 1 153 max · 4 Mio."}.into();
                        }
                    }
                });
            }else if self.job.is_some(){ui.spinner();ctx.request_repaint_after(std::time::Duration::from_millis(100));}
            else{ui.label("Inspection indisponible.");}
            if !self.notice.is_empty(){ui.label(&self.notice);}
            close=ui.button("Fermer").clicked();
        });
        close || dialog.should_close()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostic_excludes_paths_and_labels() {
        let mut r = Report {
            rows: vec![],
            summary: String::new(),
        };
        r.check("Pack 01", Path::new("private-name.zip"), false);
        assert!(r.rows[0].1.contains("private-name"));
        assert_eq!(r.summary, "\nPack 01 = ?");
    }
}
