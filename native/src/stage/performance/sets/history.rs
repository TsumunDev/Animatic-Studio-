//! Keep the legacy head as the only commit point. Alternating history
//! slots ensure a failed publish cannot displace the current head's archive.
use super::*;
use std::io::Read;
use std::path::Path;

pub(super) const PREVIOUS: usize = 6;
const MAX_BYTES: usize = 8 << 20;
const MAX_VERSION: usize = 1 << 20;

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    pub revision: u64,
    pub location: String,
    pub cast: Cast,
    #[serde(skip)]
    pub previous: Vec<Previous>,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Previous {
    pub revision: u64,
    pub cast: Cast,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    location: String,
    revision: u64,
    head_sha256: String,
    previous: Vec<Previous>,
}

fn archive_name(id: &str, revision: u64) -> String {
    format!("decor-{id}.history-{}.json", revision % 2)
}

fn ordinary(path: &Path, limit: usize) -> R<bool> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Ok(m) if m.is_file() && m.len() <= limit as u64 && canonical(path)? == path => Ok(true),
        _ => Err("Décor inaccessible ou trop volumineux.".into()),
    }
}

pub(super) fn load(root: &Path, id: &str) -> R<Option<Snapshot>> {
    let path = root.join(format!("decor-{id}.json"));
    if !ordinary(&path, MAX_VERSION)? {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&path)
        .map_err(|_| "Décor inaccessible.")?
        .take(MAX_VERSION as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Décor inaccessible.")?;
    if bytes.len() > MAX_VERSION {
        return Err("Décor trop volumineux.".into());
    }
    let mut head: Snapshot = serde_json::from_slice(&bytes).map_err(|_| "Décor invalide.")?;
    let slot = root.join(archive_name(id, head.revision));
    if ordinary(&slot, MAX_BYTES)? {
        let archive: Archive = read(&slot)?;
        // An older editor may have published a new head without a sidecar.
        // Never attach history for another revision, location or payload.
        if archive.revision == head.revision
            && archive.location == id
            && archive.head_sha256 == format!("{:x}", Sha256::digest(&bytes))
        {
            head.previous = archive.previous;
        }
    }
    head.validate(id)?;
    Ok(Some(head))
}

impl Snapshot {
    fn prepare(self, root: &Path) -> R<(Vec<u8>, Self)> {
        let bytes = serde_json::to_vec(&self).map_err(|_| "Décor invalide.")?;
        if bytes.len() > MAX_VERSION {
            return Err("Le décor dépasse la limite de 1 Mio.".into());
        }
        let mut saved: Self = serde_json::from_slice(&bytes).map_err(|_| "Décor invalide.")?;
        let name = archive_name(&self.location, self.revision);
        let archive = Archive {
            location: self.location,
            revision: self.revision,
            head_sha256: format!("{:x}", Sha256::digest(&bytes)),
            previous: self.previous,
        };
        let data = serde_json::to_vec(&archive).map_err(|_| "Historique invalide.")?;
        if data.len() > MAX_BYTES {
            return Err("Historique du décor trop volumineux.".into());
        }
        let round_trip: Archive =
            serde_json::from_slice(&data).map_err(|_| "Historique invalide.")?;
        saved.previous = round_trip.previous;
        saved.validate(&archive.location)?;
        ordinary(&root.join(&name), MAX_BYTES)?;
        atomic(root, &name, &data)?;
        Ok((bytes, saved))
    }

    pub fn publish(self, root: &Path) -> R<Self> {
        let (bytes, saved) = self.prepare(root)?;
        atomic(root, &format!("decor-{}.json", saved.location), &bytes)?;
        Ok(saved)
    }

    pub fn versions(&self) -> impl Iterator<Item = (u64, &Cast)> {
        std::iter::once((self.revision, &self.cast))
            .chain(self.previous.iter().map(|s| (s.revision, &s.cast)))
    }

    pub fn validate(&self, id: &str) -> R<()> {
        if self.location != id || self.previous.len() > PREVIOUS {
            return Err("Historique du décor incompatible avec ce lieu.".into());
        }
        for (index, (revision, cast)) in self.versions().enumerate() {
            if revision == 0
                || self.revision.checked_sub(index as u64) != Some(revision)
                || cast.items.iter().any(|i| i.actor() || i.link.is_some())
            {
                return Err("Révision de décor incompatible.".into());
            }
            cast.validate()?;
            if serde_json::to_vec(cast).map_or(true, |bytes| bytes.len() > MAX_VERSION) {
                return Err("Décor trop volumineux. Limite de 1 Mio par révision.".into());
            }
        }
        Ok(())
    }

    pub fn next(id: String, current: Option<Self>, source: &Cast) -> R<Self> {
        let mut cast = source.clone();
        cast.layers = None;
        cast.items.retain(|i| !i.actor() && i.link.is_none());
        let mut previous = Vec::new();
        let mut revision = 1;
        if let Some(head) = current {
            revision = head.revision.checked_add(1).ok_or("Limite de révisions.")?;
            previous.push(Previous {
                revision: head.revision,
                cast: head.cast,
            });
            previous.extend(head.previous.into_iter().take(PREVIOUS - 1));
        }
        let next = Self {
            revision,
            location: id,
            cast,
            previous,
        };
        next.validate(&next.location)?;
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_snapshot_rotates_without_rewriting_past_casts() {
        let tmp = std::env::temp_dir().join(format!(
            "gx-set-history-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&tmp).unwrap();
        let root = canonical(&tmp).unwrap();
        let old = serde_json::json!({"revision":12,"location":"lieu","cast":Cast::default()});
        let mut head: Snapshot = serde_json::from_value(old.clone()).unwrap();
        head.validate("lieu").unwrap();
        assert_eq!(serde_json::to_value(&head).unwrap(), old);
        for n in 13..=21 {
            let mut cast = Cast::default();
            cast.changes.push(([n, 1, -1], 0));
            head = Snapshot::next("lieu".into(), Some(head), &cast).unwrap();
            head.publish(&root).unwrap();
            head = load(&root, "lieu").unwrap().unwrap();
            head.validate("lieu").unwrap();
        }
        assert_eq!(head.previous.len(), PREVIOUS);
        for (i, (rev, cast)) in head.versions().enumerate() {
            assert_eq!(rev, 21 - i as u64);
            assert_eq!(cast.changes[0].0[0], rev as i32);
        }
        assert!(head.validate("autre").is_err());
        let file = root.join("decor-lieu.json");
        let raw: serde_json::Value = read(&file).unwrap();
        assert_eq!(raw.as_object().unwrap().len(), 3);
        assert!(raw.get("previous").is_none());
        let staged = Snapshot::next("lieu".into(), Some(head), &Cast::default()).unwrap();
        staged.prepare(&root).unwrap();
        let mut head = load(&root, "lieu").unwrap().unwrap();
        assert_eq!(head.revision, 21);
        assert_eq!(head.previous.len(), PREVIOUS);
        let mut foreign = raw;
        foreign["cast"] = serde_json::to_value(Cast::default()).unwrap();
        std::fs::write(&file, serde_json::to_vec(&foreign).unwrap()).unwrap();
        assert!(load(&root, "lieu").unwrap().unwrap().previous.is_empty());
        std::fs::remove_dir_all(&root).unwrap();
        head.previous[0].revision = head.revision;
        assert!(head.validate("lieu").is_err());
    }

    #[test]
    fn historical_actors_and_bad_versions_are_rejected() {
        let mut head = Snapshot::next("a".into(), None, &Cast::default()).unwrap();
        head = Snapshot::next("a".into(), Some(head), &Cast::default()).unwrap();
        head.previous[0].cast = super::super::super::tests::valley();
        assert!(head.validate("a").is_err());
        head.previous[0].cast = Cast::default();
        head.previous[0].revision = 0;
        assert!(head.validate("a").is_err());
    }
}
