//! Non-destructive cut lists for review. No media or external applications are modified.
use super::*;
use serde_json::json;
use std::fmt::Write as _;
use std::fs;
use std::io::Read;
use std::io::Write;

struct Report {
    decisions: Vec<u8>,
    edl: String,
}
fn report(doc: &Document) -> R<Report> {
    let cut = &doc.cut;
    cut.validate()?;
    if cut.shots.is_empty() {
        return Err("Ajoute un plan pour préparer la revue.".into());
    }
    let mut list = Vec::new();
    let mut edl = String::from("TITLE: GEONEXIS\nFCM: NON-DROP FRAME\n\n");
    let mut cursor = 0;
    for (i, s) in cut.shots.iter().enumerate() {
        let end = cursor + s.frames;
        let reel = format!("GX{:06}", i + 1);
        let cues=s.cues.iter().map(|c|{
            let frame=c.absolute(cursor);
            json!({"track":TRACKS[c.track as usize],"label":c.label,"wav":c.file,"locked":c.locked,
                "frame":frame,"tc":tc(frame),"inside_shot":(cursor..end).contains(&frame)})
        }).collect::<Vec<_>>();
        let keyframes = cut
            .cast
            .items
            .iter()
            .filter(|a| a.actor())
            .map(|a| {
                let keys = a
                    .keys
                    .iter()
                    .filter(|k| (cursor..end).contains(&k.at))
                    .map(|k| json!({"frame":k.at,"clip":a.label(k)}))
                    .collect::<Vec<_>>();
                json!({"id":a.id,"name":a.name,"keys":keys})
            })
            .collect::<Vec<_>>();
        list.push(json!({"reel":reel,"id":s.id,"action":s.action,"notes":s.notes,"camera":s.camera,
            "to_camera":s.end,"source":s.source,"trim":s.trim,"frames":s.frames,"in":cursor,"out_exclusive":end,
            "blender_first":cursor+1,"blender_last":end,"cues":cues,"actors":keyframes}));
        // Reel IDs map to the manifest. Never inject free-form project text into an EDL.
        writeln!(
            &mut edl,
            "{:03}  {reel} V     C        {} {} {} {}\n",
            i + 1,
            tc(s.trim),
            tc(s.trim + s.frames),
            tc(cursor),
            tc(end)
        )
        .unwrap();
        cursor = end;
    }
    let bytes = serde_json::to_vec(cut).map_err(|_| "Séquence invalide.")?;
    let decisions = serde_json::to_vec_pretty(&json!({"version":1,"fps":FPS,"scope":doc.scope,
        "revision":doc.revision,"edit_sha256":format!("{:x}",Sha256::digest(bytes)),
        "frames":cursor,"shots":list,"markers":cut.marks}))
    .map_err(|_| "Liste des plans invalide.")?;
    Ok(Report { decisions, edl })
}
fn write_copy(folder: &Path, report: &Report) -> R<()> {
    let existing = match fs::create_dir(folder) {
        Ok(()) => false,
        Err(e)
            if e.kind() == std::io::ErrorKind::AlreadyExists
                && crate::project::canonical(folder)? == folder
                && folder.is_dir() =>
        {
            true
        }
        Err(_) => return Err("Dossier de revue indisponible.".into()),
    };
    for (name, data) in [
        ("plans.json", &report.decisions[..]),
        ("montage.edl", report.edl.as_bytes()),
    ] {
        let path = folder.join(name);
        if existing {
            let error = "Revue modifiée ou incomplète. Les fichiers existants sont conservés.";
            if !path
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() == data.len() as u64)
                || crate::project::canonical(&path)? != path
            {
                return Err(error.into());
            }
            let mut disk = Vec::new();
            fs::File::open(&path)
                .and_then(|f| f.take(data.len() as u64 + 1).read_to_end(&mut disk))
                .map_err(|_| error)?;
            if disk != data {
                return Err(error.into());
            }
        } else {
            fs::File::create_new(&path)
                .and_then(|mut f| {
                    f.write_all(data)?;
                    f.sync_all()
                })
                .map_err(|_| "Revue incomplète.")?;
        }
    }
    Ok(())
}
pub(super) fn publish(project: &Project, doc: &Document) -> R<PathBuf> {
    let _guard = project.lock_for_edit()?;
    project.state()?;
    let saved = Document::load(&project.root, &doc.scope)?;
    if saved.revision != doc.revision || saved.cut != doc.cut {
        return Err("Le montage a changé. Recharge avant la revue.".into());
    }
    let output = report(doc)?;
    let hash = format!("{:x}", Sha256::digest(&output.decisions));
    let folder = project
        .root
        .join(format!("revue-r{}-{}", doc.revision, &hash[..12]));
    write_copy(&folder, &output)?;
    Ok(folder)
}
impl Live {
    pub(super) fn review_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Revue", |ui| {
            let cut = &self.board.doc.cut;
            let length = cut.total();
            ui.label(format!(
                "{} plans   /   {}   /   24 i/s",
                cut.shots.len(),
                tc(length)
            ));
            let warning = cut
                .shots
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let start = cut.start(i);
                    s.cues
                        .iter()
                        .filter(|c| !(start..start + s.frames).contains(&c.absolute(start)))
                        .count()
                })
                .sum::<usize>();
            if warning > 0 {
                ui.colored_label(WARN, format!("{warning} sons hors de leur plan"));
            }
            ui.weak("EDL vidéo et relevé JSON · médias à relier séparément");
            if ui
                .add_enabled(length > 0, Button::new("Créer la revue dans le projet"))
                .clicked()
            {
                self.board.pause();
                if self.board.flush(&self.project) {
                    match publish(&self.project, &self.board.doc) {
                        Ok(dir) => self.board.review = Some(dir),
                        Err(message) => self.board.error(message),
                    }
                }
            }
            if let Some(dir) = &self.board.review {
                ui.label(
                    dir.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .as_ref(),
                );
                if ui.button("Copier le chemin").clicked() {
                    ui.ctx().copy_text(dir.display().to_string());
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cuts_are_exclusive_and_edits_survive_reexport() {
        let mut doc = Document::default();
        for id in 1..=2 {
            doc.cut.push(Camera {
                id,
                name: format!("Caméra {id}"),
                revision: 1,
                view: View::default(),
                locked: false,
            });
        }
        doc.cut.shots[1].cues.push(Cue {
            track: 0,
            label: "Voix".into(),
            at: 5,
            locked: false,
            file: String::new(),
        });
        doc.cut.shots[0].action = "hello\n999  malicious".into();
        let out = report(&doc).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&out.decisions).unwrap();
        assert_eq!(v["shots"][0]["out_exclusive"], 72);
        assert_eq!(v["shots"][1]["blender_first"], 73);
        assert_eq!(v["shots"][1]["cues"][0]["frame"], 77);
        assert!(!out.edl.contains("malicious"));
        let root = std::env::temp_dir().join(format!(
            "gx-review-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        write_copy(&root, &out).unwrap();
        let root = crate::project::canonical(&root).unwrap();
        write_copy(&root, &out).unwrap();
        let file = root.join("montage.edl");
        fs::write(&file, b"local edit").unwrap();
        assert!(write_copy(&root, &out).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"local edit");
        fs::remove_file(file).unwrap();
        fs::remove_file(root.join("plans.json")).unwrap();
        fs::remove_dir(root).unwrap();
    }
    #[test]
    #[ignore = "GX_CAST_DEMO for an existing disposable montage"]
    fn review_valley() {
        let (p, f) = crate::stage::performance::tests::project();
        let rig = Rig::open(&p, &f, View::default()).unwrap();
        let board = Board::open(&p, &rig, None).unwrap();
        let folder = publish(&p, &board.doc).unwrap();
        assert_eq!(publish(&p, &board.doc).unwrap(), folder);
        println!("Verified {}", folder.display());
    }
}
