//! Bind the director's editorial approval to the existing cut, language and location.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Approval {
    version: u8,
    language: String,
    digest: [u8; 32],
    revision: u64,
}

fn entry(doc: &Document) -> R<(String, Approval)> {
    if doc.scope.len() != 64
        || !doc.scope.bytes().all(|c| c.is_ascii_hexdigit())
        || doc.cut.shots.is_empty()
    {
        return Err("Enregistre un plan pour approuver l’animatique.".into());
    }
    let cut = &doc.cut;
    let language = cut.language();
    let data = serde_json::to_vec(&(&doc.scope, language, &cut.shots, &cut.marks, &cut.cast))
        .map_err(|_| "Montage illisible.")?;
    Ok((
        format!("animatic-{}-{language}.json", doc.scope),
        Approval {
            version: 1,
            language: language.into(),
            digest: Sha256::digest(data).into(),
            revision: doc.revision,
        },
    ))
}
impl Board {
    fn approve_animatic(&mut self, project: &Project) -> R<()> {
        if self.pending || self.conflict || self.playing.is_some() {
            return Err("Mets en pause et enregistre le montage.".into());
        }
        let (name, approval) = entry(&self.doc)?;
        let _lock = project.lock_for_edit()?;
        project.state()?;
        let disk = Document::load(&project.root, &self.doc.scope)?;
        if entry(&disk)?.1 != approval {
            return Err("Le montage sur disque a changé.".into());
        }
        let data = serde_json::to_vec(&approval).map_err(|_| "Validation impossible.")?;
        crate::project::atomic(&project.root, &name, &data)
    }

    fn approval(&self, project: &Project) -> R<Option<(u64, bool)>> {
        let (name, current) = entry(&self.doc)?;
        let path = project.root.join(name);
        match path.symlink_metadata() {
            Ok(meta)
                if meta.is_file()
                    && meta.len() <= 1024
                    && crate::project::canonical(&path)? == path =>
            {
                let previous: Approval = crate::project::read(&path)?;
                if previous.version != 1 || previous.language != current.language {
                    return Err("Validation de l’animatique incompatible.".into());
                }
                Ok(Some((previous.revision, previous.digest == current.digest)))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            _ => Err("Validation de l’animatique inaccessible.".into()),
        }
    }
}

impl Live {
    pub(in crate::stage) fn render_preparation(&mut self, ui: &mut Ui) {
        ui.collapsing("Préparer le rendu…", |ui| {
            let cut = &self.board.doc.cut;
            if cut.shots.is_empty() {
                ui.weak("Crée un plan pour préparer le rendu.");
                return;
            }
            ui.label(format!(
                "{} · montage {} · {} plans · {} images",
                self.frame.slate.scene,
                cut.language(),
                cut.shots.len(),
                cut.total()
            ));
            if let Some((i, _)) = cut.locate(self.board.doc.pos.head) {
                let shot = &cut.shots[i];
                let end = cut.start(i) + shot.frames;
                ui.label(format!(
                    "P{:02} · {} · scène i{}–{} · Blender {}–{}",
                    shot.id,
                    shot.camera.name,
                    cut.start(i),
                    end - 1,
                    cut.start(i) + 1,
                    end
                ));
                ui.weak(format!(
                    "Format {:.3} · révision de caméra {}",
                    shot.camera.view.aspect, shot.camera.revision
                ));
            }
            let approval = self.board.approval(&self.project);
            match approval {
                Ok(Some((rev, true))) => {
                    ui.label(format!("Animatique validée · r{rev}"));
                }
                Ok(Some((rev, false))) => {
                    ui.colored_label(WARN, format!("Montage modifié depuis la validation r{rev}"));
                }
                Ok(None) => {
                    ui.weak("Animatique à valider");
                }
                Err(ref e) => {
                    ui.colored_label(WARN, e);
                }
            }
            if self.missing > 0 || self.brush.source.atlas.fallback > 0 {
                ui.colored_label(WARN, "Vérifie les ressources et le cadrage dans Revue.");
            }
            let ready = self.board.playing.is_none() && !self.dirty() && self.transfer.is_none();
            if ui
                .add_enabled(
                    ready && !matches!(approval, Ok(Some((_, true)))),
                    Button::new("Valider l’animatique"),
                )
                .on_hover_text("Enregistrer la décision de montage pour ce lieu et cette langue.")
                .clicked()
                && self.board.flush(&self.project)
                && let Err(e) = self.board.approve_animatic(&self.project)
            {
                self.board.error(e);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approval_depends_on_active_film_and_cut_instead_of_playhead() {
        let mut b = super::super::tests::example(
            &(1..=6)
                .map(|id| Camera {
                    id,
                    revision: 1,
                    view: View::default(),
                    locked: false,
                    name: format!("Caméra {id}"),
                })
                .collect::<Vec<_>>(),
        );
        b.doc.scope = "a".repeat(64);
        let (fr, reference) = entry(&b.doc).unwrap();
        b.seek(190);
        assert!(reference == entry(&b.doc).unwrap().1);
        b.doc.cut.switch_film(&mut b.doc.pos);
        let (en, english) = entry(&b.doc).unwrap();
        assert_ne!(en, fr);
        b.doc.cut.roll(2, 1).unwrap();
        assert!(english != entry(&b.doc).unwrap().1);
        b.doc.cut.switch_film(&mut b.doc.pos);
        assert!(reference == entry(&b.doc).unwrap().1);
    }
}
