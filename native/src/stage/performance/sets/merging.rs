//! Three-way merge of named sets, independent of scene-local prop handles.
use super::*;
use crate::stage::performance::layers::Layer;
pub(super) fn keyed(cast: &Cast, scope: &str) -> Cast {
    let mut next = free(cast);
    let ids: Vec<_> = next.items.iter().map(|i| i.id).collect();
    let keys = &mut next.layers_mut().prop_keys;
    for id in ids {
        if !keys.iter().any(|(n, _)| *n == id) {
            keys.push((
                id,
                format!("{:x}", Sha256::digest(format!("{scope}/{id}").as_bytes())),
            ));
        }
    }
    next
}
type Cell = (u8, Option<String>);
type Cells = Delta<[i32; 3], Cell>;
type Conflict<K, V> = (K, Option<V>, Option<V>);
pub(super) struct Delta<K, V> {
    pub(super) values: BTreeMap<K, V>,
    pub(super) conflicts: Vec<Conflict<K, V>>,
}
impl<K: Ord + Clone, V: PartialEq + Clone> Delta<K, V> {
    fn compare([base, here, other]: [BTreeMap<K, V>; 3]) -> Self {
        let mut values = BTreeMap::new();
        let mut conflicts = vec![];
        for k in base
            .keys()
            .chain(here.keys())
            .chain(other.keys())
            .collect::<BTreeSet<_>>()
        {
            let (a, b, c) = (base.get(k), here.get(k), other.get(k));
            let chosen = if b == c || a == c {
                b
            } else if a == b {
                c
            } else {
                conflicts.push((k.clone(), b.cloned(), c.cloned()));
                continue;
            };
            if let Some(v) = chosen {
                values.insert(k.clone(), v.clone());
            }
        }
        Self { values, conflicts }
    }
    fn decide(&mut self, local: bool) {
        if let Some((key, a, b)) = self.conflicts.pop()
            && let Some(v) = if local { a } else { b }
        {
            self.values.insert(key, v);
        }
    }
}
pub(super) struct Merge {
    pub(super) cells: [Cells; 2],
    flags: [(bool, bool); 2],
    props: Delta<String, Item>,
}
fn materials(l: &Layer) -> BTreeMap<[i32; 3], Cell> {
    l.cells
        .iter()
        .map(|&(p, m)| {
            let hash = l
                .source
                .binary_search_by_key(&p, |v| v.0)
                .ok()
                .map(|i| l.source[i].1.clone());
            (p, (m, hash))
        })
        .collect()
}
fn props(cast: &Cast) -> BTreeMap<String, Item> {
    let keys = &cast.layers.as_ref().unwrap().prop_keys;
    cast.items
        .iter()
        .map(|i| {
            let key = keys.iter().find(|k| k.0 == i.id).unwrap().1.clone();
            let mut v = i.clone();
            v.id = 0;
            (key, v)
        })
        .collect()
}
pub(super) fn reconcile(base: &Cast, here: &Cast, other: &Cast) -> Merge {
    let casts = [base, here, other].map(|c| keyed(c, "legacy"));
    let layers = casts.each_ref().map(|c| c.layers.as_ref().unwrap());
    let groups = [layers.map(|l| &l.base), layers.map(|l| &l.event)];
    let flag = |a, b, c| if a == b { c } else { b };
    Merge {
        cells: groups.map(|group| Cells::compare(group.map(materials))),
        flags: groups.map(|[a, b, c]| {
            (
                flag(a.muted, b.muted, c.muted),
                flag(a.locked, b.locked, c.locked),
            )
        }),
        props: Delta::compare(casts.each_ref().map(props)),
    }
}
impl Merge {
    #[cfg(test)]
    pub(super) fn has_prop_conflicts(&self) -> bool {
        !self.props.conflicts.is_empty()
    }
    #[cfg(test)]
    pub(super) fn keep_local_prop(&mut self) {
        self.props.decide(true);
    }
    pub(super) fn show(&mut self, ui: &mut egui::Ui) -> bool {
        for (i, cells) in self.cells.iter_mut().enumerate() {
            if let Some((pos, a, b)) = cells.conflicts.last() {
                let name = |v: &Option<Cell>| {
                    v.as_ref()
                        .map_or("Hérité", |v| crate::stage::brush::NAMES[v.0 as usize])
                };
                ui.label(format!(
                    "{} · {pos:?} · {} choix restant(s)",
                    ["Socle", "Événement"][i],
                    cells.conflicts.len()
                ));
                ui.label(format!("Ici · {}  /  Version · {}", name(a), name(b)));
                if let Some(local) = choice(ui) {
                    cells.decide(local);
                }
                return false;
            }
        }
        if let Some((_, a, b)) = self.props.conflicts.last() {
            ui.label(format!(
                "Accessoires · {} choix restant(s)",
                self.props.conflicts.len()
            ));
            for (label, v) in [("Ici", a), ("Version", b)] {
                ui.label(format!(
                    "{label} · {}",
                    v.as_ref().map_or_else(
                        || "Supprimé".into(),
                        |v| format!("{} · {:?}", v.name, v.keys.first().map(|k| k.pos))
                    )
                ));
            }
            if let Some(local) = choice(ui) {
                self.props.decide(local);
            }
            return false;
        }
        true
    }
    pub(super) fn apply(self, cast: &mut Cast) {
        let mut keys = vec![];
        cast.items = self
            .props
            .values
            .into_iter()
            .enumerate()
            .map(|(i, (key, mut v))| {
                v.id = i as u64 + 1;
                keys.push((v.id, key));
                v
            })
            .collect();
        cast.next = cast.items.len() as u64 + 1;
        let l = cast.layers_mut();
        l.prop_keys = keys;
        for ((target, cells), (muted, locked)) in [&mut l.base, &mut l.event]
            .into_iter()
            .zip(self.cells)
            .zip(self.flags)
        {
            *target = Layer {
                muted,
                locked,
                ..Default::default()
            };
            for (p, (m, hash)) in cells.values {
                target.cells.push((p, m));
                if let Some(hash) = hash {
                    target.source.push((p, hash));
                }
            }
        }
        cast.changes = l.resolve(None);
    }
}
