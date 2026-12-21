//! The scene owns the private edits. Only the resolved scene patch is shared with older set readers.
use super::*;
use crate::stage::{brush, terrain::Change};
use std::collections::BTreeMap;

#[derive(Default, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Layer {
    pub muted: bool,
    pub locked: bool,
    pub cells: Vec<Change>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source: Vec<([i32; 3], String)>,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Layers {
    pub anchor: Option<(String, u64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prop_keys: Vec<(u64, String)>,
    pub base: Layer,
    pub event: Layer,
    pub shots: BTreeMap<u64, Layer>,
}

impl Layers {
    pub(super) fn resolve(&self, shot: Option<u64>) -> Vec<Change> {
        let mut map = BTreeMap::new();
        for layer in [&self.base, &self.event]
            .into_iter()
            .chain(shot.and_then(|id| self.shots.get(&id)))
        {
            if !layer.muted {
                map.extend(layer.cells.iter().copied());
            }
        }
        map.into_iter().collect()
    }
    pub fn check(&self, changes: &[Change]) -> bool {
        self.prop_keys.len() <= 96
            && self.prop_keys.iter().enumerate().all(|(i, (id, key))| {
                *id > 0
                    && key.len() == 64
                    && key.bytes().all(|b| b.is_ascii_hexdigit())
                    && !self.prop_keys[..i].iter().any(|(n, k)| id == n || key == k)
            })
            && self.shots.len() <= 160
            && !self.shots.contains_key(&0)
            && self.anchor.as_ref().is_none_or(|(s, id)| {
                s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()) && *id > 0
            })
            && [&self.base, &self.event]
                .into_iter()
                .chain(self.shots.values())
                .all(|l| {
                    brush::validate(&l.cells)
                        && l.source.len() <= l.cells.len()
                        && l.source.windows(2).all(|pair| pair[0].0 < pair[1].0)
                        && l.source.iter().all(|(p, hash)| {
                            hash.len() == 64
                                && hash.bytes().all(|v| v.is_ascii_hexdigit())
                                && l.cells.binary_search_by_key(p, |v| v.0).is_ok()
                        })
                })
            && self.base.cells.len()
                + self.event.cells.len()
                + self.shots.values().map(|l| l.cells.len()).sum::<usize>()
                <= 4096
            && self.resolve(None) == changes
    }
    pub fn target(&mut self, index: u8, shot: Option<u64>) -> R<&mut Layer> {
        match index {
            0 => Ok(&mut self.base),
            1 => Ok(&mut self.event),
            2 => Ok(self
                .shots
                .entry(shot.ok_or("Place la tête de lecture dans le plan à retoucher.")?)
                .or_default()),
            _ => Err("Choisis un calque.".into()),
        }
    }
}

impl Cast {
    pub(in crate::stage) fn layers_mut(&mut self) -> &mut Layers {
        self.layers.get_or_insert_with(|| Layers {
            event: Layer {
                cells: self.changes.clone(),
                ..Default::default()
            },
            ..Default::default()
        })
    }
    pub(in crate::stage) fn change_layer(
        &mut self,
        index: u8,
        shot: Option<u64>,
        edit: impl FnOnce(&mut Layer) -> R<()>,
    ) -> R<()> {
        let layers = self.layers_mut();
        edit(layers.target(index, shot)?)?;
        let patch = layers.resolve(None);
        if !layers.check(&patch) {
            return Err("Les calques acceptent 4 096 retouches au total.".into());
        }
        self.changes = patch;
        Ok(())
    }
    pub(in crate::stage) fn patch(&self, shot: Option<u64>) -> std::borrow::Cow<'_, [Change]> {
        if let Some(layers) = &self.layers
            && let Some(id) = shot
            && layers
                .shots
                .get(&id)
                .is_some_and(|l| !l.muted && !l.cells.is_empty())
        {
            return std::borrow::Cow::Owned(layers.resolve(shot));
        }
        std::borrow::Cow::Borrowed(&self.changes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn air_mute_lock_and_plan_isolation_survive_restart() {
        let mut cast = Cast::default();
        let p = [-1, 2, -1];
        cast.changes.push((p, 3));
        cast.change_layer(0, None, |l| {
            l.cells.push((p, 1));
            l.locked = true;
            Ok(())
        })
        .unwrap();
        cast.change_layer(2, Some(12), |l| {
            l.cells.push((p, 0));
            Ok(())
        })
        .unwrap();
        cast.validate().unwrap();
        let mut restored: Cast =
            serde_json::from_slice(&serde_json::to_vec(&cast).unwrap()).unwrap();
        assert_eq!(restored.patch(Some(12)).as_ref(), &[(p, 0)]);
        assert_eq!(restored.patch(Some(13)).as_ref(), &[(p, 3)]);
        restored
            .change_layer(1, None, |l| {
                l.muted = true;
                Ok(())
            })
            .unwrap();
        assert_eq!(restored.changes, vec![(p, 1)]);
        assert!(restored.layers.as_ref().unwrap().base.locked);
        restored.changes.clear();
        assert!(restored.validate().is_err());
    }
}
