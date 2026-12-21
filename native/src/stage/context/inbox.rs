//! Bounded profile queues for desktop review.
use super::*;
use serde::de::DeserializeOwned;

const COUNT: usize = 4;
const LIMIT: u64 = 16 * 1024;
pub(super) trait Entry: Serialize + DeserializeOwned {
    const MAX_COUNT: usize = COUNT;
    const MAX_BYTES: u64 = LIMIT;
    const FILE: &'static str;
    const LOCK: &'static str;
    fn id(&self) -> &str;
    fn valid(&self) -> bool;
}

pub(super) fn directory(p: &Project) -> R<PathBuf> {
    let root = presence::directory(&home::profile().ok_or("Profil absent.")?, &p.root);
    if canonical(&root)? != root {
        return Err("Profil déplacé.".into());
    }
    Ok(root)
}

pub(super) fn load<T: Entry>(root: &Path) -> R<Vec<T>> {
    let path = root.join(T::FILE);
    if !path.try_exists().map_err(|_| "Boîte indisponible.")? {
        return Ok(vec![]);
    }
    let mut bytes = vec![];
    presence::file(&path, false)
        .map_err(|_| "Boîte invalide.")?
        .take(T::MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Lecture impossible.")?;
    if bytes.len() > T::MAX_BYTES as usize {
        return Err("Boîte trop volumineuse.".into());
    }
    let offers: Vec<T> = serde_json::from_slice(&bytes).map_err(|_| "Boîte illisible.")?;
    if offers.len() > T::MAX_COUNT || !offers.iter().all(T::valid) {
        return Err("Suggestion invalide.".into());
    }
    Ok(offers)
}

pub(super) fn update<T: Entry>(root: &Path, change: impl FnOnce(&mut Vec<T>) -> R<()>) -> R<()> {
    if canonical(root).as_deref() != Ok(root) {
        return Err("Profil déplacé.".into());
    }
    let lock = presence::file(&root.join(T::LOCK), true).map_err(|_| "Verrou indisponible.")?;
    lock.try_lock().map_err(|_| "Boîte occupée.")?;
    let mut offers = load(root)?;
    change(&mut offers)?;
    let bytes = serde_json::to_vec(&offers).map_err(|_| "Boîte invalide.")?;
    if bytes.len() > T::MAX_BYTES as usize {
        return Err("Boîte pleine.".into());
    }
    atomic(root, T::FILE, &bytes)
}

pub(super) fn enqueue<T: Entry>(offers: &mut Vec<T>, offer: T) -> R<()> {
    if offers.iter().any(|o| o.id() == offer.id()) {
        return Ok(());
    }
    if offers.len() >= T::MAX_COUNT {
        return Err("Examine les propositions en attente.".into());
    }
    offers.push(offer);
    Ok(())
}
