//! Transpose two consecutive time intervals while preserving each sampled pose.
use super::*;

impl Keyframe {
    pub(in crate::stage) fn phase(&self, head: u32) -> i32 {
        head as i32 - self.start
    }
}
impl Item {
    pub(in crate::stage) fn move_keys(
        &mut self,
        keys: &[Keyframe],
        delta: i32,
        copy: bool,
        total: u32,
    ) -> R<()> {
        if self.locked || self.link.is_some() || !self.actor() || keys.is_empty() {
            return Err("Choix de clés indisponible ou acteur verrouillé.".into());
        }
        let mut next = self.keys.clone();
        if !copy {
            if keys.iter().any(|k| k.at == 0 || !next.contains(k)) {
                return Err("Clé initiale fixe ou sélection modifiée.".into());
            }
            next.retain(|k| !keys.contains(k));
        }
        for k in keys {
            let mut k = k.clone();
            k.at =
                k.at.checked_add_signed(delta)
                    .filter(|v| *v < total)
                    .ok_or("Clé hors montage.")?;
            if next.iter().any(|e| e.at == k.at) {
                return Err(format!("Clé déjà présente à l’image {}.", k.at));
            }
            k.start = k.start.checked_add(delta).ok_or("Décalage hors limites.")?;
            next.push(k);
        }
        if next.len() > 256 {
            return Err("Limite de 256 clés.".into());
        }
        next.sort_by_key(|k| k.at);
        self.keys = next;
        Ok(())
    }
}
impl Cast {
    // Replace only the clip clock. Preserve the recipient's root motion and hand keys.
    pub(in crate::stage) fn transfer_clip(
        &mut self,
        from: u64,
        to: u64,
        at: u32,
        dest: u32,
        total: u32,
    ) -> R<u32> {
        let find = |id| {
            self.items
                .iter()
                .position(|a| a.id == id && a.actor() && !a.locked && a.link.is_none())
                .ok_or("Acteur absent ou verrouillé.")
        };
        let (a, b) = (find(from)?, find(to)?);
        let source = &self.items[a];
        let target = &self.items[b];
        let idx = source
            .keys
            .binary_search_by_key(&at, |k| k.at)
            .map_err(|_| "Clip déplacé entre-temps.")?;
        let key = &source.keys[idx];
        if idx == 0 || at >= total {
            return Err("La pose initiale reste à l’image zéro.".into());
        }
        let end = source.keys.get(idx + 1).map_or(total, |k| k.at.min(total));
        let stop = dest
            .checked_add(end - at)
            .filter(|v| *v <= total)
            .ok_or("Le clip dépasserait la séquence.")?;
        if source.key_source() != target.key_source()
            || !target
                .clips()
                .get(key.clip)
                .is_some_and(|s| *s == source.label(key))
        {
            return Err("Modèle ou clip incompatible.".into());
        }
        if target
            .keys
            .iter()
            .any(|k| (dest..stop).contains(&k.at) && !(from == to && k.at == at))
        {
            return Err("Une clé existe sur la plage de destination.".into());
        }
        let mut moved = target.sample(dest);
        moved.clip = key.clip;
        moved.speed = key.speed;
        moved.start = key.start + (dest as i32 - at as i32);
        let restore =
            (stop < total && target.keys.iter().all(|k| k.at != stop)).then(|| target.sample(stop));
        let previous = source.keys[idx - 1].clone();
        let reset = |k: &mut Keyframe| {
            k.clip = previous.clip;
            k.start = previous.start;
            k.speed = previous.speed;
        };
        reset(&mut self.items[a].keys[idx]);
        if from == to && dest < at && at < stop {
            let k = &mut self.items[a].keys[idx];
            k.clip = moved.clip;
            k.start = moved.start;
            k.speed = moved.speed;
        }
        if let Some(mut tail) = restore {
            if from == to && (at..end).contains(&stop) {
                reset(&mut tail)
            }
            self.items[b].insert(tail, stop);
        }
        self.items[b].insert(moved, dest);
        Ok(stop)
    }
}
impl Cast {
    pub(in crate::stage) fn move_performance(
        &mut self,
        a: u32,
        split: u32,
        end: u32,
        total: u32,
    ) -> R<()> {
        if !(a < split && split < end && end <= total && total <= MAX_TIME) {
            return Err("Plage de jeu invalide.".into());
        }
        if self.items.iter().any(Item::has_handoffs) {
            return Err("Le découpage est modifiable seul. Le déplacement lié du jeu déplacerait un contact d’accessoire.".into());
        }
        for item in self.items.iter_mut().filter(|item| item.actor()) {
            if item.keys.len() == 1 && item.keys[0].clip == 0 {
                continue;
            }
            if item.locked {
                return Err(format!(
                    "{} est verrouillé. Le déplacement du jeu est annulé.",
                    item.name
                ));
            }
            let mut keys = std::collections::BTreeSet::from([a, split - 1, split, end - 1]);
            if a > 0 {
                keys.insert(a - 1);
            }
            if end < total || item.keys.last().is_some_and(|k| k.at >= end) {
                keys.insert(end);
            }
            keys.extend(item.keys.iter().map(|k| k.at));
            if keys.len() > 256 {
                return Err(format!("{} dépasserait 256 clés.", item.name));
            }
            let mut result = Vec::with_capacity(keys.len());
            for at in keys {
                let mut key = item.sample(at);
                let next = if (a..split).contains(&at) {
                    at + (end - split)
                } else if (split..end).contains(&at) {
                    at - (split - a)
                } else {
                    at
                };
                key.at = next;
                key.start += next as i32 - at as i32;
                result.push(key);
            }
            result.sort_by_key(|k| k.at);
            item.keys = result;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn refuse_locked_actor_and_empty_interval() {
        let mut cast = super::super::tests::valley();
        cast.items[0].locked = true;
        assert!(cast.move_performance(0, 0, 9, 20).is_err());
        assert!(cast.move_performance(0, 5, 9, 20).is_err());
    }
    #[test]
    fn transpose_keeps_interpolation_phase_and_attached_prop() {
        let before = super::super::tests::valley();
        for (start, mid, end) in [(0, 72, 168), (69, 70, 158), (73, 168, 432)] {
            let mut after = before.clone();
            after.move_performance(start, mid, end, 432).unwrap();
            after.validate().unwrap();
            for frame in 0..432 {
                let at = if (start..mid).contains(&frame) {
                    frame + (end - mid)
                } else if (mid..end).contains(&frame) {
                    frame - (mid - start)
                } else {
                    frame
                };
                for (a, b) in before.items.iter().zip(&after.items) {
                    let old = a.sample(frame);
                    let new = b.sample(at);
                    assert_eq!(old.clip, new.clip);
                    if a.actor() {
                        assert_eq!(frame as i32 - old.start, at as i32 - new.start);
                    }
                    assert!((old.yaw - new.yaw).abs() < 0.001);
                    for i in 0..3 {
                        assert!((old.pos[i] - new.pos[i]).abs() < 1e-8);
                    }
                    assert_eq!(a.link, b.link);
                }
            }
        }
    }
}
