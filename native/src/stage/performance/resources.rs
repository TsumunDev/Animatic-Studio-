//! Drag identity comes from the source index. Placement only uses pinned project clips.
use super::*;
use std::path::PathBuf;

#[derive(Clone)]
pub(in crate::stage) enum Resource {
    Clip {
        path: PathBuf,
        digest: [u8; 32],
        name: String,
    },
    Media(PathBuf),
}

impl Resource {
    pub(in crate::stage) fn check(&self) -> R<()> {
        if let Self::Clip { path, digest, .. } = self
            && blockbench::Catalog::open(path)?.digest() != *digest
        {
            return Err("Source modifiée. Actualise la bibliothèque.".into());
        }
        Ok(())
    }
}
impl Item {
    pub(in crate::stage) fn key_source(&self) -> (usize, Option<[u8; 32]>) {
        (self.model, self.asset.as_ref().map(|a| a.digest()))
    }
    pub(in crate::stage) fn compatible_clip(&self, resource: &Resource) -> R<usize> {
        let Resource::Clip { digest, name, .. } = resource else {
            return Err("Choisis un clip.".into());
        };
        if !self.actor() || self.locked || self.asset.as_ref().is_none_or(|a| a.digest() != *digest)
        {
            return Err("Acteur verrouillé ou version de modèle incompatible.".into());
        }
        self.clips()
            .iter()
            .position(|c| c == name)
            .ok_or("Clip absent de la version importée.".into())
    }
    pub(in crate::stage) fn place_clip(&mut self, resource: &Resource, t: u32) -> R<()> {
        let mut key = self.sample(t);
        key.clip = self.compatible_clip(resource)?;
        key.start = t as i32;
        self.insert(key, t);
        Ok(())
    }
}

#[test]
fn a_foreign_revision_cannot_retarget_a_clip_by_name() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("benchmarks/fixtures/Chouette.bbmodel");
    let mut item = Item::new(1, 0, [0.; 3]);
    item.asset = Some(blockbench::Asset::load(&path).unwrap());
    let before = item.clone();
    let other = Resource::Clip {
        path,
        digest: [0; 32],
        name: "Guet".into(),
    };
    assert!(item.place_clip(&other, 12).is_err());
    assert_eq!(item, before);
}

/// A read-only turntable backed by the same validated catalog as the stage importer.
pub(crate) struct ResourceModel {
    catalog: blockbench::Catalog,
    preview: blockbench::Turntable,
}

impl ResourceModel {
    pub(crate) fn open(path: &std::path::Path) -> R<Self> {
        let catalog = blockbench::Catalog::open(path)?;
        let preview = blockbench::Turntable::new(catalog.neutral()?);
        Ok(Self { catalog, preview })
    }

    pub(crate) fn panel(&mut self, ui: &mut egui::Ui) {
        self.preview.panel(ui);
        ui.weak(self.catalog.names().join(" · "));
    }
}

impl crate::stage::Stage {
    pub(crate) fn import_resource(&mut self, model: ResourceModel) {
        if let Some(scene) = &mut self.live {
            scene.editor.open = true;
            scene.editor.as_prop = false;
            scene.editor.pending_model = Some((model.catalog, None));
        }
    }
}

pub(crate) fn drag_media(row: &egui::Response, path: PathBuf) {
    row.dnd_set_drag_payload(Resource::Media(path));
}
