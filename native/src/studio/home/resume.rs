//! The scout view is a local hint, independent of a project draft or take.
use super::{Home, catalog};
use crate::{Dimension, Notice, Studio};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io,
    path::{Path, PathBuf},
};
const NAME: &str = "world-views-v1.json";

pub(in crate::studio) fn stamp(root: &Path) -> Option<String> {
    let file = crate::project::canonical(root).ok()?.join("level.dat");
    let bytes = catalog::read_bytes(&file, 16 * 1024 * 1024).ok()?;
    (!bytes.is_empty()).then(|| format!("{:x}", Sha256::digest(bytes)))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Scout {
    pub path: PathBuf,
    pub digest: String,
    pub dimension: String,
    view: [f64; 3],
    pub chunks: Option<[i32; 4]>,
    blocks: Option<[i32; 4]>,
}
impl Scout {
    fn accepts(&self, dim: &Dimension) -> bool {
        let Some([a, b, c, d]) = dim.chunk_bounds else {
            return false;
        };
        if self.dimension != dim.id
            || dim.chunk_count == 0
            || !self.view.iter().all(|v| v.is_finite())
        {
            return false;
        }
        let Some([x, z, r, s]) = self.chunks else {
            return self.blocks.is_none();
        };
        a <= x
            && x <= r
            && r <= c
            && b <= z
            && z <= s
            && s <= d
            && self.blocks.is_none_or(|v| {
                v[0] <= v[2] && v[1] <= v[3] && v.map(|i| i.div_euclid(16)) == [x, z, r, s]
            })
    }
}
#[derive(Default, Serialize, Deserialize)]
pub(super) struct Views(Vec<Scout>);
impl Views {
    pub(super) fn read(profile: &Path) -> io::Result<Self> {
        match catalog::read_json::<Self>(&profile.join(NAME), 512 * 1024) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Ok(v) if v.0.len() > 96 => Err(io::Error::other("Trop de vues enregistrées.")),
            r => r,
        }
    }
    pub(super) fn get(&self, root: &Path) -> Option<&Scout> {
        self.0.iter().find(|r| r.path == root)
    }
    pub(super) fn edit(profile: &Path, path: &Path, record: Option<Scout>) -> io::Result<Self> {
        catalog::edit_profile(profile, NAME, "world-views-v1.lock", Self::read, |all| {
            all.0.retain(|v| v.path != path);
            if let Some(record) = record {
                all.0.retain(|v| v.path != record.path);
                all.0.insert(0, record);
                all.0.truncate(96);
            }
            Ok(())
        })
    }
}
impl Home {
    pub(in crate::studio) fn problem(&mut self, text: &str) {
        self.notice = Some(text.to_owned());
    }
    pub(in crate::studio) fn failed_world(&mut self, path: &Path) {
        self.worlds.offline.insert(path.to_owned());
    }
}
impl Studio {
    pub(in crate::studio) fn persist_scout(&mut self) {
        if self.desk.project.is_some()
            || self.world_loading
            || self.create_at.is_some()
            || self.world.is_none()
        {
            return;
        }
        let (Some(root), Some(digest), Some(dim), Some(profile)) = (
            self.world_root.as_ref(),
            self.home.stamp.as_ref(),
            self.dimensions.get(self.active_dimension),
            self.home.profile.as_deref(),
        ) else {
            return;
        };
        let Ok(path) = crate::project::canonical(root) else {
            return;
        };
        let record = Scout {
            path: path.clone(),
            digest: digest.clone(),
            dimension: dim.id.clone(),
            view: self.viewport.saved_view(),
            chunks: self.selected,
            blocks: self.selected.and_then(|_| self.viewport.block_bounds()),
        };
        if !record.accepts(dim) {
            return;
        }
        match Views::edit(profile, &path, Some(record)) {
            Ok(book) => {
                self.home.worlds.views = book;
                if let Some(image) = self.viewport.home_preview() {
                    self.home
                        .worlds
                        .covers
                        .remember_map(profile, &path, digest, image);
                }
            }
            Err(_) => self
                .home
                .problem("Vue de repérage non enregistrée. Vérifie le profil local."),
        }
    }
    pub(in crate::studio) fn restore_scout(
        &mut self,
        stamp: Option<String>,
        ctx: &eframe::egui::Context,
    ) {
        self.home.stamp = stamp;
        let Some(path) = self.world_root.clone() else {
            return;
        };
        self.home.worlds.offline.remove(&path);
        if let Some(ref digest) = self.home.stamp
            && let Some(v) = self.home.worlds.views.get(&path).cloned()
        {
            if &v.digest == digest
                && let Some(i) = self.dimensions.iter().position(|d| v.accepts(d))
            {
                if self.active_dimension != i {
                    self.set_dimension(i, ctx);
                }
                self.viewport.recall_view(v.view);
                self.block_mode = v.blocks.is_some();
                self.set_selection(v.chunks, v.blocks);
                self.schedule_preview(ctx);
                self.notice = Notice::new("Repérage repris · sélection provisoire, sans export.");
            } else {
                self.notice = Notice::new("Monde modifié · vérifie la zone avant de reprendre.");
                self.home.create_from = None;
            }
        }
        if let Some(root) = self.home.create_from.take()
            && self
                .dimensions
                .get(self.active_dimension)
                .is_some_and(|d| d.chunk_count > 0)
        {
            self.create_at = Some((path, root));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_negative_crop_only_in_matching_dimension() {
        let mut v = Scout {
            path: "world".into(),
            digest: "file".into(),
            dimension: "a".into(),
            view: [-0.1, 0., 20.],
            chunks: Some([-1, 0, 0, 1]),
            blocks: Some([-1, 1, 1, 17]),
        };
        let mut d = Dimension {
            id: "a".into(),
            region_dir: "region".into(),
            chunk_bounds: Some([-1, 0, 0, 2]),
            chunk_count: 5,
            regions: vec![],
        };
        assert!(v.accepts(&d));
        d.id = "b".into();
        assert!(!v.accepts(&d));
        d.id = "a".into();
        v.blocks = Some([-17, 1, 1, 17]);
        assert!(!v.accepts(&d));
        v.blocks = None;
        d.chunk_bounds = None;
        assert!(!v.accepts(&d));
    }
}
