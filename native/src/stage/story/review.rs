//! Non-destructive cut lists for review. No media or external applications are modified.
use super::*;
use serde_json::json;
use std::fmt::Write as _;
use std::fs;
use std::io::Read;
use std::io::Write;
mod board;
mod image_board;
pub(in crate::stage::story) use image_board::BoardImage;
mod exchange;
mod plates;
mod rehearsal;
pub(super) use exchange::Exchange;
pub(super) use plates::Batch;
use plates::Plate;

const SAMPLE_RATE: u32 = 48_000;
const fn sample(frame: u32) -> u64 {
    frame as u64 * SAMPLE_RATE as u64 / FPS as u64
}

impl Live {
    fn delivery_error(&mut self, frame: u32, reason: String) {
        if let Some((i, _)) = self.board.doc.cut.locate(frame) {
            let id = self.board.doc.cut.shots[i].id;
            self.board.seek(frame);
            self.board.cut = None;
            self.board.delivery_issue = Some((
                frame,
                format!("Contrôle Java · P{id:02} · image {frame} · {reason}"),
            ));
        } else {
            self.board.error(reason)
        }
    }
    fn delivery_frame(&mut self, ctx: &egui::Context, frame: u32) -> R<gpu::Checked> {
        let cut = &self.board.doc.cut;
        let (i, local) = cut.locate(frame).ok_or("Plan indisponible")?;
        if self.missing != 0 {
            return Err("Chunks Java manquants · recharge le terrain".into());
        }
        if cut.cast.patch(Some(cut.shots[i].id)).as_ref() != self.brush.applied {
            return Err("Sol différent du plateau chargé · vérifie les calques du plan".into());
        }
        cut.cast.draw(&mut self.scene, self.floor.origin, frame);
        self.scene.checked(ctx, cut.shot_view(i, local))
    }
}
struct Report {
    decisions: Vec<u8>,
    edl: String,
    plates: Vec<Plate>,
}
fn report(doc: &Document, plates: Vec<Plate>) -> R<Report> {
    let cut = &doc.cut;
    cut.validate()?;
    if cut.shots.is_empty() {
        return Err("Ajoute un plan pour préparer la revue.".into());
    }
    if !plates.is_empty() && plates.len() != cut.shots.len() {
        return Err("Revue incomplète.".into());
    }
    let total = cut.total();
    let mut list = Vec::new();
    let mut edl = String::from("TITLE: ANIMATIC STUDIO\nFCM: NON-DROP FRAME\n\n");
    let mut cursor = 0;
    for (i, s) in cut.shots.iter().enumerate() {
        let end = cursor + s.frames;
        let reel = format!("GX{:06}", i + 1);
        let cues=s.cues.iter().map(|c|{
            let frame=c.absolute(cursor);
            json!({"track":TRACKS[c.track as usize],"label":c.label,"wav":c.file,"locked":c.locked,
                "frame":frame,"sample":sample(frame),"tc":tc(frame),"inside_shot":(cursor..end).contains(&frame),
                "inside_edit":frame<total})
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
            "to_camera":s.end,"camera_path":s.path,"tracking":s.tracking,"interpolation":s.interpolation,"source":s.source,"trim":s.trim,"frames":s.frames,"in":cursor,"out_exclusive":end,
            "sample_in":sample(cursor),"sample_out_exclusive":sample(end),
            "blender_first":cursor+1,"blender_last":end,"cues":cues,"actors":keyframes}));
        list[i]["dialogue"] =
            json!({"line":s.card.line,"accepted":s.card.accepted,"references":s.card.pins});
        if let Some(c) = s.composition {
            list[i]["composition"] = json!(c);
        }
        if let Some(p) = plates.get(i) {
            list[i]["stage_still"] = json!({"file":p.file,"shot_id":s.id,"frame":cursor,
                "camera_id":s.camera.id,"camera_revision":s.camera.revision,"size":p.size,
                "light":p.light,"cast_shadow":p.shadow,"missing_chunks":p.missing,
                "texture_fallbacks":p.fallbacks,"sha256":format!("{:x}",Sha256::digest(&p.png))});
        }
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
    let decisions = serde_json::to_vec_pretty(
        &json!({"version":1,"fps":FPS,"scope":doc.scope,"film_language":cut.language(),
        "revision":doc.revision,"edit_sha256":format!("{:x}",Sha256::digest(bytes)),
        "audio_timeline":{"sample_rate":SAMPLE_RATE,"samples_per_frame":SAMPLE_RATE/FPS,
            "samples":sample(cursor)},"frames":cursor,"shots":list,"markers":cut.marks}),
    )
    .map_err(|_| "Liste des plans invalide.")?;
    Ok(Report {
        decisions,
        edl,
        plates,
    })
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
    for (name, data) in report
        .plates
        .iter()
        .map(|p| (p.file.as_str(), &p.png[..]))
        .chain([
            ("montage.edl", report.edl.as_bytes()),
            ("plans.json", &report.decisions[..]),
        ])
    {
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
fn publish(project: &Project, doc: &Document, plates: Vec<Plate>) -> R<PathBuf> {
    let _guard = project.lock_for_edit()?;
    project.state()?;
    let saved = Document::load(&project.root, &doc.scope)?;
    if saved.revision != doc.revision || saved.cut != doc.cut {
        return Err("Le montage a changé. Recharge avant la revue.".into());
    }
    let output = report(doc, plates)?;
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
            self.rehearsal_menu(ui);
            let head=self.board.doc.pos.head;
            if ui.add_enabled(self.board.current().is_some() && !self.brush.busy() && !self.brush.compare,
                Button::new("Vérifier cette image")).on_hover_text("Contrôle des ressources visibles dans le cadre du plan, sans créer de fichier.").clicked(){
                self.board.pause();
                if self.board.flush(&self.project){
                    self.board.delivery_issue=None;
                    let mut batch=Batch::new(self.board.doc.revision);
                    batch.probe=Some(head);
                    self.board.batch=Some(batch);
                }
                ui.close();
            }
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
            ui.weak("EDL vidéo et relevé JSON · repères son à 48 kHz · médias séparés");
            if ui
                .add_enabled(length > 0, Button::new("Créer la revue dans le projet"))
                .clicked()
            {
                self.board.pause();
                if self.board.flush(&self.project) {
                    match publish(&self.project, &self.board.doc,vec![]) {
                        Ok(dir) => self.board.review = Some(dir),
                        Err(message) => self.board.error(message),
                    }
                }
            }
            if ui.add_enabled(length>0 && !self.brush.busy() && !self.brush.compare,Button::new("Créer avec les images du plateau"))
                .on_hover_text("Une image 3D au début de chaque plan, avec ses acteurs et sa caméra. Les rendus liés restent séparés.")
                .clicked(){
                self.board.pause();
                if self.board.flush(&self.project){
                    self.board.batch=Some(Batch::new(self.board.doc.revision));
                    ui.close();
                }
            }
            for (label,notes) in [("Planche contact · propre",false),("Planche contact · dessins et dialogue",true)]{
                if ui.add_enabled(length>0&&!self.brush.busy()&&!self.brush.compare,Button::new(label)).on_hover_text("Page HTML locale avec les images choisies du plateau. Les rendus liés restent séparés.").clicked(){
                    self.board.pause();
                    if self.board.flush(&self.project){
                        let mut job=Batch::new(self.board.doc.revision);
                        job.sheet=Some(notes);self.board.batch=Some(job);ui.close();
                    }
                }
            }
            self.exchange_menu(ui);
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
        let out = report(&doc, vec![]).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&out.decisions).unwrap();
        assert_eq!(v["shots"][0]["out_exclusive"], 72);
        assert_eq!(v["shots"][1]["blender_first"], 73);
        assert_eq!(v["shots"][1]["cues"][0]["frame"], 77);
        assert!(!out.edl.contains("malicious"));
        assert_eq!(v["audio_timeline"]["samples_per_frame"], 2000);
        assert_eq!(v["shots"][1]["cues"][0]["sample"], 154_000);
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
    fn sample_map_preserves_locked_contact_when_a_cut_moves_by_one_frame() {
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
        doc.cut.shots[0].frames = 167;
        for locked in [true, false] {
            doc.cut.shots[1].cues.push(Cue {
                track: 0,
                label: "Contact".into(),
                at: if locked { 167 } else { 0 },
                locked,
                file: String::new(),
            });
        }
        for step in [0, 1, -1] {
            if step != 0 {
                doc.cut.roll(1, step).unwrap();
            }
            let out = report(&doc, vec![]).unwrap();
            let v: serde_json::Value = serde_json::from_slice(&out.decisions).unwrap();
            let next = &v["shots"][1];
            let contact = &next["cues"][0];
            assert_eq!(contact["sample"], 334_000);
            assert_eq!(contact["inside_shot"], step != 1);
            assert_eq!(contact["inside_edit"], true);
            assert_eq!(next["sample_in"], v["shots"][0]["sample_out_exclusive"]);
            assert_eq!(
                next["cues"][1]["sample"],
                if step == 1 { 336_000 } else { 334_000 }
            );
            assert_eq!(next["cues"][1]["sample"], next["sample_in"]);
            assert_eq!(v["audio_timeline"]["samples"], 478_000);
        }
    }

    #[test]
    #[ignore = "GX_CAST_DEMO for an existing disposable montage"]
    fn review_valley() {
        let (p, f) = crate::stage::performance::tests::project();
        let rig = Rig::open(&p, &f, View::default()).unwrap();
        let board = Board::open(&p, &rig, None).unwrap();
        let folder = publish(&p, &board.doc, vec![]).unwrap();
        assert_eq!(publish(&p, &board.doc, vec![]).unwrap(), folder);
        println!("Verified {}", folder.display());
    }
}
