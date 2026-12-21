use super::*;
use crate::project::{atomic, canonical, read};
use serde::{Deserialize, Serialize};
use std::io::ErrorKind;

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Document {
    pub version: u8,
    pub scope: String,
    pub revision: u64,
    pub cut: Cut,
    pub pos: Position,
}
impl Document {
    pub fn load(root: &Path, scope: &str) -> R<Self> {
        let file = root.join(format!("storyboard-{scope}.json"));
        match file.symlink_metadata() {
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Ok(Self {
                    version: 1,
                    scope: scope.into(),
                    ..Default::default()
                });
            }
            Ok(m) if m.is_file() && m.len() <= 4 * 1024 * 1024 && canonical(&file)? == file => {}
            _ => return Err("Storyboard inaccessible ou trop grand.".into()),
        }
        let doc: Self = read(&file)?;
        if doc.version != 1 || doc.scope != scope || doc.revision == 0 {
            return Err("Storyboard incompatible avec ce lieu.".into());
        }
        doc.cut.validate()?;
        let mut checked = doc.pos.clone();
        checked.clamp(doc.cut.duration());
        if checked != doc.pos {
            return Err("Position de lecture invalide.".into());
        }
        Ok(doc)
    }
    pub fn publish(&mut self, root: &Path) -> R<()> {
        self.cut.validate()?;
        let disk = Self::load(root, &self.scope)?;
        if disk.revision != self.revision {
            return Err(
                "Montage modifié ailleurs. Recharge pour utiliser la version disque.".into(),
            );
        }
        let rev = self.revision;
        self.revision = rev.checked_add(1).ok_or("Trop de révisions.")?;
        let result = (|| {
            let bytes = serde_json::to_vec(self).map_err(|_| "Storyboard invalide.")?;
            if bytes.len() > 4 * 1024 * 1024 {
                return Err("Storyboard trop volumineux.".into());
            }
            if disk.cut != self.cut && rescue::scope(&self.scope) {
                rescue::checkpoint(root, &disk, self, &bytes)?;
            }
            atomic(root, &format!("storyboard-{}.json", self.scope), &bytes)
        })();
        if result.is_err() {
            self.revision = rev
        }
        result
    }
}
impl Board {
    pub(in crate::stage) fn read_revision(p: &Project, scope: &str) -> R<u64> {
        Ok(Document::load(&p.root, scope)?.revision)
    }
    pub(in crate::stage) fn edit_saved(
        &mut self,
        p: &Project,
        edit: impl FnOnce(&mut Cut, &mut Position) -> R<()>,
    ) -> R<()> {
        if self.pending || self.conflict || self.playing.is_some() {
            return Err("Le montage n’est pas prêt à recevoir une proposition.".into());
        }
        // The edit may verify another record in the same project. Keep the
        // comparison and publication under one lock, with no nested writes.
        let _lock = p.lock_for_edit()?;
        p.state()?;
        let (cut, pos) = self.prepare_edit(edit)?.ok_or("Modification sans effet.")?;
        let mut next = Document {
            version: self.doc.version,
            scope: self.doc.scope.clone(),
            revision: self.doc.revision,
            cut,
            pos,
        };
        next.publish(&p.root)?;
        self.accept_edit(false, next.cut, next.pos);
        self.doc.revision = next.revision;
        Ok(())
    }
    pub(super) fn rig_scope(rig: &Rig) -> R<&str> {
        rig.record_path()
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix("cameras-"))
            .ok_or_else(|| "Scène invalide.".into())
    }
    pub(in crate::stage) fn open(p: &Project, rig: &Rig, start: Option<Mode>) -> R<Self> {
        let doc = Document::load(&p.root, Self::rig_scope(rig)?)?;
        let mut b = Self {
            doc,
            ..Default::default()
        };
        if let Some(mode) = start {
            b.doc.pos.mode = mode;
        }
        b.tracks = b.doc.cut.shots.iter().any(|s| !s.cues.is_empty());
        if b.mode() == Mode::Film
            && let Some((i, 0)) = b.current()
            && i > 0
        {
            b.cut = Some(i);
        }
        Ok(b)
    }
    pub(in crate::stage) fn save(&mut self, p: &Project) -> R<()> {
        if !self.pending {
            return Ok(());
        }
        let _lock = p.lock_for_edit()?;
        p.state()?;
        self.doc.publish(&p.root)?;
        self.pending = false;
        self.conflict = false;
        self.notice.clear();
        Ok(())
    }
}
