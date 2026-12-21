//! A ring of checked native cuts. Recovery always forks the project, even after a failed publish.
use super::*;
use crate::project::{atomic, canonical};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Record {
    revision: u64,
    digest: [u8; 32],
    time: u64,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Index {
    slots: [Option<Record>; 4],
}
#[derive(Clone)]
pub(crate) struct Choice {
    pub label: String,
    pub target: String,
    scope: String,
    slot: usize,
    record: Record,
    current: Option<[u8; 32]>,
}
pub(super) fn scope(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|v| v.is_ascii_hexdigit())
}
fn bounded(path: &Path, limit: usize) -> R<Vec<u8>> {
    let err = "Copie de secours indisponible.";
    if !path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= limit as u64)
        || canonical(path)? != path
    {
        return Err(err.into());
    }
    let mut b = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| err)?
        .take(limit as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|_| err)?;
    if b.len() > limit {
        return Err(err.into());
    }
    Ok(b)
}
fn index(root: &Path, id: &str) -> R<Index> {
    let p = root.join(format!("reprises-{id}.json"));
    match p.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Index::default()),
        _ => serde_json::from_slice(&bounded(&p, 4096)?)
            .map_err(|_| "Index de secours invalide. Original conservé.".into()),
    }
}
fn validate(bytes: &[u8], id: &str, record: &Record) -> R<Document> {
    let err = "Révision de secours invalide.";
    if Sha256::digest(bytes)[..] != record.digest {
        return Err(err.into());
    }
    let doc: Document = serde_json::from_slice(bytes).map_err(|_| err)?;
    if doc.scope != id || doc.version != 1 || doc.revision != record.revision || doc.revision == 0 {
        return Err(err.into());
    }
    doc.cut.validate()?;
    let mut p = doc.pos.clone();
    p.clamp(doc.cut.duration());
    if p != doc.pos {
        return Err(err.into());
    }
    Ok(doc)
}
fn data(root: &Path, id: &str, slot: usize, r: &Record) -> R<(Vec<u8>, Document)> {
    let bytes = bounded(&root.join(format!("reprise-{id}-{slot}.json")), 4 << 20)?;
    let doc = validate(&bytes, id, r)?;
    Ok((bytes, doc))
}
pub(super) fn checkpoint(root: &Path, old: &Document, new: &Document, bytes: &[u8]) -> R<()> {
    let id = &new.scope;
    let mut list = index(root, id)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "Horloge invalide.")?
        .as_secs();
    let mut put = |rev: u64, buf: &[u8]| -> R<()> {
        let rec = Record {
            revision: rev,
            digest: Sha256::digest(buf).into(),
            time: now,
        };
        validate(buf, id, &rec)?;
        if list.slots.iter().flatten().any(|v| v.digest == rec.digest) {
            return Ok(());
        }
        let slot = (0..4)
            .min_by_key(|i| list.slots[*i].as_ref().map_or(0, |v| v.revision))
            .unwrap();
        atomic(root, &format!("reprise-{id}-{slot}.json"), buf)?;
        data(root, id, slot, &rec)?;
        list.slots[slot] = Some(rec);
        atomic(
            root,
            &format!("reprises-{id}.json"),
            &serde_json::to_vec(&list).map_err(|_| "Index invalide.")?,
        )
    };
    if old.revision > 0 {
        put(
            old.revision,
            &bounded(&root.join(format!("storyboard-{id}.json")), 4 << 20)?,
        )?;
    }
    put(new.revision, bytes)
}
fn fingerprint(root: &Path, name: &str) -> R<Option<[u8; 32]>> {
    let file = root.join(name);
    if !file.try_exists().map_err(|_| "Montage inaccessible.")? {
        return Ok(None);
    }
    Ok(Some(Sha256::digest(bounded(&file, 4 << 20)?).into()))
}
impl Choice {
    pub(crate) fn load(&self, root: &Path) -> R<Vec<u8>> {
        if index(root, &self.scope)?.slots[self.slot].as_ref() != Some(&self.record)
            || self.current != fingerprint(root, &self.target)?
        {
            return Err("Révision modifiée depuis la comparaison. Relance la récupération.".into());
        }
        Ok(data(root, &self.scope, self.slot, &self.record)?.0)
    }
}
pub(crate) fn scan(root: &Path) -> R<Vec<Choice>> {
    let mut choices = vec![];
    let mut count = 0;
    for (n, item) in root
        .read_dir()
        .map_err(|_| "Dossier inaccessible.")?
        .enumerate()
    {
        if n >= 4096 {
            return Err("Trop de fichiers.".into());
        }
        let entry = item.map_err(|_| "Lecture interrompue.")?;
        let name = entry.file_name();
        let Some(id) = name
            .to_str()
            .and_then(|s| s.strip_prefix("reprises-"))
            .and_then(|s| s.strip_suffix(".json"))
            .filter(|s| scope(s))
        else {
            continue;
        };
        count += 1;
        if count > 32 {
            break;
        }
        let target = format!("storyboard-{id}.json");
        let current = fingerprint(root, &target)?;
        let existing = Document::load(root, id).ok().filter(|d| d.revision > 0);
        for (slot, rec) in index(root, id)?.slots.into_iter().enumerate() {
            let Some(record) = rec else { continue };
            let Ok((_, doc)) = data(root, id, slot, &record) else {
                continue;
            };
            let status = existing.as_ref().map_or_else(
                || "Original absent ou illisible".to_owned(),
                |old| {
                    if old.cut == doc.cut {
                        "Montage identique".to_owned()
                    } else {
                        format!(
                            "Écart avec r{} · {:+} images",
                            old.revision,
                            i64::from(doc.cut.total()) - i64::from(old.cut.total())
                        )
                    }
                },
            );
            let shot = doc
                .cut
                .locate(doc.pos.head)
                .map(|(i, _)| doc.cut.shots[i].id)
                .unwrap_or_default();
            let age = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                .saturating_sub(record.time);
            let label = format!(
                "{} · r{} · P{shot:02} · i{} · {} plans · il y a {} min\n{status}",
                &id[..8],
                record.revision,
                doc.pos.head,
                doc.cut.shots.len(),
                age / 60
            );
            choices.push(Choice {
                label,
                target: target.clone(),
                scope: id.into(),
                slot,
                record,
                current,
            });
        }
    }
    choices.sort_by_key(|c| std::cmp::Reverse((c.record.time, c.record.revision)));
    if choices.is_empty() {
        return Err("Aucune révision de secours vérifiable pour ce projet.".into());
    }
    Ok(choices)
}
#[cfg(test)]
pub(crate) fn edit_fixture(root: &Path) -> (String, Vec<u8>) {
    let path = root
        .read_dir()
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("storyboard-")
        })
        .unwrap();
    let name = path.file_name().unwrap().to_str().unwrap();
    let id = name
        .strip_prefix("storyboard-")
        .unwrap()
        .strip_suffix(".json")
        .unwrap();
    let mut doc = Document::load(root, id).unwrap();
    doc.cut.shots[0].action = "Essai de reprise".to_owned();
    doc.publish(root).unwrap();
    (name.to_owned(), bounded(&path, 4 << 20).unwrap())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn damaged_original_and_stale_recovery_are_never_overwritten() {
        let root = std::env::temp_dir().join(format!(
            "gx-backup-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let root = crate::project::canonical(&root).unwrap();
        let id = "b".repeat(64);
        let mut d = Document::load(&root, &id).unwrap();
        d.cut.push(Camera {
            id: 1,
            view: View::default(),
            locked: false,
            name: "Test".into(),
            revision: 1,
        });
        d.publish(&root).unwrap();
        let file = root.join(format!("storyboard-{id}.json"));
        let original = std::fs::read(&file).unwrap();
        d.cut.shots[0].action = "B".into();
        d.publish(&root).unwrap();
        let stale = scan(&root).unwrap();
        assert_eq!(stale.len(), 2);
        std::fs::write(&file, b"{").unwrap();
        assert!(stale[1].load(&root).is_err());
        let next = scan(&root).unwrap();
        assert_eq!(next[1].load(&root).unwrap(), original);
        assert!(d.publish(&root).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"{");
        std::fs::write(root.join(format!("reprise-{id}-1.json")), b"partial").unwrap();
        assert_eq!(scan(&root).unwrap().len(), 1);
        for item in root.read_dir().unwrap() {
            std::fs::remove_file(item.unwrap().path()).unwrap();
        }
        std::fs::remove_dir(root).unwrap();
    }
}
