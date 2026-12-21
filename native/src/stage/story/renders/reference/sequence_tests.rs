use super::*;
use crate::stage::{Camera, View};

#[test]
#[ignore = "GX_CAST_DEMO disposable 432-frame board and GX_RETURN_DIR containing 50 consecutive P03 PNGs"]
fn beta_p03_trim_and_reload() {
    let (p, frame) = crate::stage::performance::tests::project();
    let rig = crate::stage::Rig::open(&p, &frame, View::default()).unwrap();
    let board = Board::open(&p, &rig, None).unwrap();
    let mut doc: Document =
        serde_json::from_slice(&serde_json::to_vec(&board.doc).unwrap()).unwrap();
    assert_eq!(doc.cut.start(2), 168);
    assert_eq!(doc.cut.shots[2].frames, 48);
    let dir = canonical(&PathBuf::from(std::env::var_os("GX_RETURN_DIR").unwrap())).unwrap();
    let mut files: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .take(256)
        .map(|p| p.unwrap().path())
        .filter(|p| {
            p.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        })
        .collect();
    files.sort();
    assert_eq!(files.len(), 50);
    let src = discover(&dir, &files[0], true).unwrap();
    assert_eq!(src.frames, Some(50));
    let root = std::env::temp_dir().join(format!(
        "gx-beta-{}-{:?}",
        std::process::id(),
        thread::current().id()
    ));
    fs::create_dir(&root).unwrap();
    let root = canonical(&root).unwrap();
    for i in 0..50 {
        let rel = src.frame_path(i).unwrap();
        let bytes = read_png(&dir, &rel).unwrap();
        fs::write(root.join(rel), bytes).unwrap();
    }
    doc.pos.head = 184;
    doc.cut.shots[2].source = Some(src.clone());
    doc.cut.shots[2].trim = 2;
    let target = Target::new(&root, &doc, 2).unwrap();
    let shot = &doc.cut.shots[2];
    let manifest = Manifest {
        count: 50,
        trim: 2,
        stamp: Stamp {
            version: 1,
            binding: target.key,
            camera: camera(shot).unwrap(),
            animation: Checks::default().animation(&doc.cut.cast).unwrap(),
            start: 168,
            frames: 48,
            png: [0; 32],
            media: None,
        },
    };
    let cancel = AtomicBool::new(false);
    let capture = scan(
        &root,
        &src,
        manifest,
        Some(shot.camera.view.aspect),
        &cancel,
    )
    .unwrap();
    atomic(
        &root,
        &filename(target.key),
        &serde_json::to_vec(&capture.manifest).unwrap(),
    )
    .unwrap();
    let reopened: Document = serde_json::from_slice(&serde_json::to_vec(&doc).unwrap()).unwrap();
    let target = Target::new(&root, &reopened, 2).unwrap();
    let verified = target.verify(None, &cancel).unwrap().unwrap();
    let mut renders = Renders::default();
    renders.sequences.record(target.clone(), Ok(Some(verified)));
    let label = renders.status(&root, &reopened, 2).unwrap();
    assert!(label.contains(&format!(
        "image 184 → PNG {}",
        numbered(&src.path).unwrap().first + 18
    )));
    println!("GX_P03_REOPEN {label}");
    for offset in [2, 18, 49] {
        let State::Verified([Some(proof), _]) =
            renders.sequence_state(&root, &reopened, 2, offset).unwrap()
        else {
            panic!()
        };
        assert!(proof == capture.proofs[offset as usize]);
        decode(&root, &src.frame_path(offset).unwrap(), Some(proof)).unwrap();
    }
    let middle = root.join(src.frame_path(18).unwrap());
    fs::write(&middle, rgb(5, 16, 9)).unwrap();
    assert!(matches!(target.verify(None,&cancel),Err(e) if e.contains("périmé")));
    fs::remove_file(&middle).unwrap();
    assert!(matches!(target.verify(None,&cancel),Err(e) if e.contains("absente")));
    for i in 0..50 {
        if i != 18 {
            fs::remove_file(root.join(src.frame_path(i).unwrap())).unwrap();
        }
    }
    fs::remove_file(root.join(filename(target.key))).unwrap();
    fs::remove_dir(root).unwrap();
}

#[test]
fn alpha_changes_are_rejected_even_when_dimensions_match() {
    let f = Fixture::new();
    let mut data = Vec::new();
    let mut png = png::Encoder::new(&mut data, 16, 9);
    png.set_color(png::ColorType::Rgba);
    let mut writer = png.write_header().unwrap();
    writer.write_image_data(&[127; 16 * 9 * 4]).unwrap();
    writer.finish().unwrap();
    assert!(Media::read(&data).unwrap().label().contains("alpha droit"));
    fs::write(f.root.join("image-0003.png"), data).unwrap();
    assert!(matches!(f.capture(),Err(e) if e.contains("alpha")&&e.contains("0003")));
}

fn rgb(red: u8, w: u32, h: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, w, h);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&vec![red; (w * h * 3) as usize])
        .unwrap();
    writer.finish().unwrap();
    bytes
}

struct Fixture {
    root: PathBuf,
    doc: Document,
    target: Target,
    manifest: Manifest,
}
impl Fixture {
    fn new() -> Self {
        let temp = std::env::temp_dir().join(format!(
            "gx-sequence-{}-{:?}",
            std::process::id(),
            thread::current().id()
        ));
        fs::create_dir(&temp).unwrap();
        let root = canonical(&temp).unwrap();
        for n in 1..=4 {
            fs::write(root.join(format!("image-{n:04}.png")), rgb(25 * n, 16, 9)).unwrap();
        }
        let mut doc = Document::default();
        doc.cut.push(Camera {
            id: 2,
            name: "Vallée".into(),
            view: View::default(),
            locked: false,
            revision: 1,
        });
        let shot = &mut doc.cut.shots[0];
        shot.source = Some(discover(&root, &root.join("image-0001.png"), true).unwrap());
        shot.trim = 1;
        shot.frames = 2;
        let target = Target::new(&root, &doc, 0).unwrap();
        let manifest = Manifest {
            stamp: Stamp {
                version: 1,
                binding: target.key,
                camera: camera(&doc.cut.shots[0]).unwrap(),
                animation: Checks::default().animation(&doc.cut.cast).unwrap(),
                start: 0,
                frames: 2,
                png: [0; 32],
                media: None,
            },
            trim: 1,
            count: 4,
        };
        Self {
            root,
            doc,
            target,
            manifest,
        }
    }
    fn capture(&self) -> ResultOf<Verified> {
        scan(
            &self.root,
            &self.target.src,
            self.manifest.clone(),
            Some(16. / 9.),
            &AtomicBool::new(false),
        )
    }
    fn publish(&self) {
        let verified = self.capture().unwrap();
        atomic(
            &self.root,
            &filename(self.target.key),
            &serde_json::to_vec(&verified.manifest).unwrap(),
        )
        .unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        for n in 1..=4 {
            let _ = fs::remove_file(self.root.join(format!("image-{n:04}.png")));
        }
        let _ = fs::remove_file(self.root.join(filename(self.target.key)));
        fs::remove_dir(&self.root).unwrap();
    }
}

#[test]
fn legacy_sequence_is_opt_in_and_verified_after_reload_including_unused_frames() {
    let f = Fixture::new();
    let cancel = AtomicBool::new(false);
    assert!(f.target.verify(None, &cancel).unwrap().is_none());
    let original = serde_json::to_vec(&f.doc).unwrap();
    f.publish();
    assert_eq!(serde_json::to_vec(&f.doc).unwrap(), original);
    let v = f.target.verify(None, &cancel).unwrap().unwrap();
    assert_eq!(v.proofs.len(), 4);
    assert!(
        v.manifest
            .stamp
            .media
            .unwrap()
            .label()
            .contains("RVB 8 bits")
    );
    let middle = f.root.join("image-0002.png");
    fs::write(&middle, rgb(220, 16, 9)).unwrap();
    assert!(matches!(f.target.verify(None,&cancel),Err(e) if e.contains("périmé")));
    assert!(decode(&f.root, Path::new("image-0002.png"), Some(v.proofs[1])).is_err());
    fs::write(&middle, rgb(50, 16, 9)).unwrap();
    fs::remove_file(f.root.join("image-0004.png")).unwrap();
    assert!(
        matches!(f.target.verify(None,&cancel),Err(e) if e.contains("absente") && e.contains('4'))
    );
    assert!(
        matches!(f.target.verify(Some(v),&cancel),Err(e) if e.contains("périmé")||e.contains("absente"))
    );
}

#[test]
fn sequence_uses_exact_frame_proofs_and_rejects_trim_camera_and_duration_changes() {
    let mut f = Fixture::new();
    let v = f.capture().unwrap();
    let mut renders = Renders::default();
    renders
        .sequences
        .record(f.target.clone(), Ok(Some(v.clone())));
    let State::Verified([Some(current), Some(next)]) =
        renders.sequence_state(&f.root, &f.doc, 0, 1).unwrap()
    else {
        panic!()
    };
    assert!(current == v.proofs[1] && next == v.proofs[2]);
    assert!(
        renders
            .status(&f.root, &f.doc, 0)
            .unwrap()
            .contains("conforme")
    );
    f.doc.cut.shots[0].trim = 0;
    assert!(
        renders
            .status(&f.root, &f.doc, 0)
            .unwrap_err()
            .contains("entrée")
    );
    f.doc.cut.shots[0].trim = 1;
    f.doc.cut.shots[0].frames = 1;
    f.doc.cut.shots[0].camera.view.fov += 1.;
    let err = renders.status(&f.root, &f.doc, 0).unwrap_err();
    assert!(err.contains("durée") && err.contains("caméra"));
}

#[test]
fn sequence_capture_refuses_inconsistent_size_corruption_and_bad_manifest() {
    let f = Fixture::new();
    let path = f.root.join("image-0003.png");
    fs::write(&path, rgb(35, 32, 18)).unwrap();
    assert!(matches!(f.capture(),Err(e) if e.contains("Format")));
    fs::write(&path, rgb(35, 9, 16)).unwrap();
    assert!(f.capture().is_err());
    let mut broken = rgb(35, 16, 9);
    broken.truncate(broken.len() - 6);
    fs::write(&path, broken).unwrap();
    assert!(f.capture().is_err());
    fs::write(f.root.join(filename(f.target.key)), b"{}").unwrap();
    assert!(load_manifest(&f.root, f.target.key).is_err());
}

#[test]
fn sequence_checks_use_a_single_cancellable_worker_and_recheck_drops_cached_proofs() {
    let f = Fixture::new();
    f.publish();
    let mut renders = Renders::default();
    assert!(matches!(
        renders.sequence_state(&f.root, &f.doc, 0, 1),
        Ok(State::Pending)
    ));
    assert!(renders.sequence_busy());
    assert!(
        renders
            .sequences
            .start(f.target.clone(), None, |_, _| Ok(None))
            .is_err()
    );
    let job = renders.sequences.job.take().unwrap();
    let value = job.worker.join().unwrap();
    assert!(matches!(&value, Ok(Some(_))));
    renders.sequences.record(f.target.clone(), value);
    renders.recheck();
    assert!(renders.sequences.entries.is_empty());
    assert!(matches!(
        renders.sequence_state(&f.root, &f.doc, 0, 1),
        Ok(State::Pending)
    ));
    renders.recheck();
    let job = renders.sequences.job.take().unwrap();
    assert!(job.cancel.load(Ordering::Relaxed));
    let _ = job.worker.join().unwrap();
    assert!(
        scan(
            &f.root,
            &f.target.src,
            f.manifest.clone(),
            None,
            &job.cancel
        )
        .is_err()
    );
}

#[test]
#[ignore = "GX_SHOT_DEMO points to the original Studio-1.7.0/Vallee example. Read only."]
fn effectcraft_return_matches_all_32_external_digests() {
    let root = canonical(&PathBuf::from(std::env::var_os("GX_SHOT_DEMO").unwrap())).unwrap();
    let receipt: serde_json::Value =
        crate::project::read(&root.parent().unwrap().join("EffectCraft/retour-106.json")).unwrap();
    let mut doc = Document::load(
        &root,
        "beaa9102ac26ac7247d4d4b6cd7fd3921eb490f80855764e943a1a52d68dd8d0",
    )
    .unwrap();
    let shot = &mut doc.cut.shots[0];
    assert_eq!(receipt["shot"], shot.id);
    assert_eq!(shot.frames, 32);
    shot.source = Some(discover(&root, &root.join("rendus/P01-106/image-0001.png"), true).unwrap());
    let aspect = shot.camera.view.aspect;
    let target = Target::new(&root, &doc, 0).unwrap();
    assert_eq!(target.src.frames, Some(32));
    let manifest = Manifest {
        stamp: Stamp {
            version: 1,
            binding: target.key,
            camera: camera(&doc.cut.shots[0]).unwrap(),
            animation: Checks::default().animation(&doc.cut.cast).unwrap(),
            start: 0,
            frames: 32,
            png: [0; 32],
            media: None,
        },
        trim: 0,
        count: 32,
    };
    let verified = scan(
        &root,
        &target.src,
        manifest,
        Some(aspect),
        &AtomicBool::new(false),
    )
    .unwrap();
    let expected = receipt["returned"].as_array().unwrap();
    assert_eq!(verified.proofs.len(), expected.len());
    for (proof, value) in verified.proofs.iter().zip(expected) {
        assert_eq!(
            value,
            &proof
                .digest
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
    }
}
