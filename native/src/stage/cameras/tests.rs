use super::*;
use crate::project::{Binding, Slate, canonical};
use serde_json::json;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static ID: AtomicU64 = AtomicU64::new(0);
        let tick = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "gx-camera-test-{}-{tick}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(canonical(&path).unwrap())
    }

    fn setup(&self, scene: &str) -> (Storage, Scope) {
        let world_id = "ab".repeat(32);
        let binding = json!({
            "version": 1,
            "world": self.0.join("world"),
            "world_id": world_id,
            "assets": null,
            "packs": []
        });
        fs::write(
            self.0.join("geonexis.json"),
            serde_json::to_vec(&binding).unwrap(),
        )
        .unwrap();
        fs::write(self.0.join("studio.lock"), []).unwrap();
        let binding: Binding = serde_json::from_value(binding).unwrap();
        let slate = Slate::default();
        let scope = Scope {
            world: world_id,
            dimension: "minecraft:overworld".into(),
            series: slate.series,
            episode: slate.episode,
            scene: scene.into(),
            location: slate.location,
        };
        (
            Storage::for_scope(self.0.clone(), binding, &scope).unwrap(),
            scope,
        )
    }

    fn load(&self, scene: &str) -> Rig {
        let (storage, scope) = self.setup(scene);
        Rig::load(storage, scope, View::default()).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // The helper owns only the files it creates under a fresh directory.
        for path in self.0.read_dir().unwrap().flatten() {
            let _ = fs::remove_file(path.path());
        }
        let _ = fs::remove_dir(&self.0);
    }
}

#[test]
fn temporary_orbit_does_not_replace_the_draft_on_camera_save() {
    let temp = Scratch::new();
    let mut rig = temp.load("Rive");
    rig.free.eye = [16., 85., -4.];
    let draft = rig.free;
    rig.draft_view = Some((draft, 12.));
    rig.free.eye = [310., 130., -39.];
    let id = rig.add(rig.free).unwrap();
    rig.save().unwrap();
    let loaded = temp.load("Rive");
    assert_eq!(loaded.free, draft);
    assert_eq!(loaded.selected, Some(id));
    assert_eq!(loaded.cameras[0].view, rig.free);
    assert!(loaded.draft_view.is_none());
}

#[test]
fn cameras_and_free_view_reopen_independently_per_scene() {
    let temp = Scratch::new();
    let mut rig = temp.load("Rive");
    let perspective = View {
        eye: [-21.875, 86.125, -53.625],
        yaw: -15.0,
        pitch: 21.0,
        ..View::default()
    };
    let id = rig.add(perspective).unwrap();
    let portrait = View {
        ortho: true,
        scale: 12.5,
        aspect: 9.0 / 16.0,
        ..perspective
    };
    let portrait_id = rig.add(portrait).unwrap();
    rig.edit(portrait_id, "Plan portrait".into(), portrait)
        .unwrap();
    rig.lock(id, true).unwrap();
    rig.save().unwrap();
    let mut rig = temp.load("Rive");
    assert_eq!(rig.selected, Some(portrait_id));
    assert_eq!(rig.cameras[1].name, "Plan portrait");
    assert_eq!(rig.cameras[1].view, portrait);
    assert_eq!(rig.cameras[1].revision, 2);
    assert!(rig.cameras[0].locked);
    assert!(rig.edit(id, "Écrasée".into(), portrait).is_err());
    assert!(rig.remove(id).is_err());
    rig.free = View {
        eye: [384.6939573202152, 128.2020534212708, -550.923835121832],
        ..perspective
    };
    rig.save().unwrap();
    // Saving again from the same process exercises JSON decoding in the CAS path.
    rig.free.eye[2] -= 0.125;
    rig.save().unwrap();
    let reopened = temp.load("Rive");
    assert_eq!(reopened.cameras, rig.cameras);
    for (saved, wanted) in reopened.free.eye.into_iter().zip(rig.free.eye) {
        assert!((saved - wanted).abs() < 1e-10);
    }
    let mut another = temp.load("Forêt");
    assert!(another.cameras.is_empty());
    another.add(portrait).unwrap();
    another.save().unwrap();
    assert_eq!(temp.load("Rive").cameras.len(), 2);
    assert_eq!(temp.load("Forêt").cameras.len(), 1);
}

#[test]
fn stable_ids_and_revision_conflicts_survive_retry() {
    let temp = Scratch::new();
    let mut a = temp.load("Scène");
    let mut b = a.clone();
    let id = a.add(View::default()).unwrap();
    a.save().unwrap();
    b.add(View::default()).unwrap();
    assert!(b.save().unwrap_err().contains("ailleurs"));
    let mut b = temp.load("Scène");
    b.remove(id).unwrap();
    b.save().unwrap();
    let mut b = temp.load("Scène");
    assert_eq!(b.selected, None);
    let next = b.add(View::default()).unwrap();
    assert!(next > id);
    b.save().unwrap();
    assert!(a.remove(id).is_ok());
    assert!(a.save().is_err());
    assert_eq!(temp.load("Scène").selected, Some(next));
}

#[test]
fn corrupt_and_moved_records_are_rejected_without_overwrite() {
    let temp = Scratch::new();
    let mut rig = temp.load("Rive");
    assert!(
        rig.add(View {
            yaw: f32::NAN,
            ..View::default()
        })
        .is_err()
    );
    let id = rig.add(View::default()).unwrap();
    assert!(
        rig.edit(id, "ligne\nparasite".into(), View::default())
            .is_err()
    );
    rig.save().unwrap();
    let (other, scope) = temp.setup("Colline");
    fs::copy(rig.record_path(), &other.record).unwrap();
    assert!(Rig::load(other, scope, View::default()).is_err());
    fs::write(rig.record_path(), b"broken").unwrap();
    assert!(rig.add(View::default()).is_ok());
    assert!(rig.save().is_err());
    assert_eq!(fs::read(rig.record_path()).unwrap(), b"broken");
    assert!(rig.record_path().parent().is_some_and(Path::is_dir));
}
