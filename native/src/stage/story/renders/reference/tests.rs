use super::*;
use crate::stage::{Camera, View, performance::tests::valley};

fn document() -> Document {
    let mut doc = Document::default();
    doc.cut.cast = valley();
    for id in 1..=2 {
        doc.cut.push(Camera {
            id,
            revision: 1,
            view: View::default(),
            locked: false,
            name: format!("Caméra {id}"),
        });
    }
    doc.cut.shots[1].source =
        Some(serde_json::from_str(r#"{"path":"retour.png","frames":null}"#).unwrap());
    doc
}

fn reference(doc: &Document, png: Hash) -> Stamp {
    let shot = &doc.cut.shots[1];
    Stamp {
        version: 1,
        binding: binding(doc, shot, shot.source.as_ref().unwrap()).unwrap(),
        camera: camera(shot).unwrap(),
        animation: Checks::default().animation(&doc.cut.cast).unwrap(),
        start: doc.cut.start(1),
        frames: shot.frames,
        png,
        media: None,
    }
}

#[test]
fn camera_timing_and_animation_invalidate_without_changing_the_legacy_source() {
    let mut doc = document();
    let stamp = reference(&doc, [0; 32]);
    let raw = serde_json::to_vec(&doc).unwrap();
    let restored: Document = serde_json::from_slice(&raw).unwrap();
    let mut checks = Checks::default();
    checks.matches(&stamp, &restored, 1).unwrap();
    doc.cut.shots[1].camera.name = "Autre libellé".into();
    doc.cut.shots[1].notes = "Note".into();
    doc.cut.cast.items[0].name = "Nouveau nom".into();
    checks.matches(&stamp, &doc, 1).unwrap();
    doc.cut.shots[1].camera.view.fov += 2.;
    doc.cut.shots[1].frames += 1;
    doc.cut.shots[0].frames += 1;
    doc.cut.cast.items[0].keys[0].pos[2] += 0.125;
    let err = checks.matches(&stamp, &doc, 1).unwrap_err();
    for reason in ["caméra", "durée", "début du plan", "animation"] {
        assert!(err.contains(reason));
    }
    checks.matches(&stamp, &restored, 1).unwrap();
    assert_eq!(
        serde_json::to_value(&doc.cut.shots[1].source).unwrap(),
        serde_json::json!({"path":"retour.png","frames":null})
    );
}

#[test]
fn new_session_checks_project_local_reference_and_rejects_replaced_or_missing_png() {
    let temp = std::env::temp_dir().join(format!(
        "gx-still-return-{}-{:?}",
        std::process::id(),
        thread::current().id()
    ));
    fs::create_dir(&temp).unwrap();
    let root = canonical(&temp).unwrap();
    let relative = Path::new("retour.png");
    let path = root.join(relative);
    let png = |red: u8| {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 16, 9);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[red; 16 * 9 * 3]).unwrap();
        writer.finish().unwrap();
        bytes
    };
    let original = png(120);
    fs::write(&path, &original).unwrap();
    let doc = document();
    let stamp = reference(&doc, Sha256::digest(&original).into());
    let filename = name(stamp.binding);
    assert!(Checks::default().check(&root, &doc, 1).unwrap().is_none());
    atomic(&root, &filename, &serde_json::to_vec(&stamp).unwrap()).unwrap();
    let proof = Checks::default().check(&root, &doc, 1).unwrap();
    assert!(proof.is_some());
    assert!(decode(&root, relative, proof).is_ok());
    fs::write(&path, png(110)).unwrap();
    assert!(
        decode(&root, relative, proof)
            .err()
            .unwrap()
            .contains("périmé")
    );
    fs::remove_file(&path).unwrap();
    assert!(Checks::default().check(&root, &doc, 1).is_err());
    fs::write(root.join(&filename), b"bad").unwrap();
    assert!(load(&root, stamp.binding).is_err());
    fs::remove_file(root.join(filename)).unwrap();
    fs::remove_dir(temp).unwrap();
}
