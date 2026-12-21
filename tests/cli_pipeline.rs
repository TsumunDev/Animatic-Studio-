//! Exercise the real compiled process on uncompressed, locally synthesized Anvil/NBT.
#[path = "cli/compact_recovery.rs"]
mod compact_recovery;

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "geonexis-cli-test-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        fs::create_dir(path.join("region")).unwrap();
        Self(path)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn run(dir: &Path, out: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_animatic-studio-engine"))
        .arg("export")
        .arg(dir)
        .arg(dir.join(out))
        .args(args)
        .output()
        .unwrap()
}
fn success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
fn tag(out: &mut Vec<u8>, kind: u8, name: &[u8]) {
    out.push(kind);
    string(out, name);
}
fn string(out: &mut Vec<u8>, value: &[u8]) {
    out.extend_from_slice(&(value.len() as u16).to_be_bytes());
    out.extend_from_slice(value);
}
fn solid_chunk(cx: i32, block: &[u8]) -> Vec<u8> {
    let mut v = vec![];
    tag(&mut v, 10, b"");
    for (name, value) in [
        (&b"xPos"[..], cx),
        (&b"zPos"[..], 0),
        (&b"DataVersion"[..], 3953),
    ] {
        tag(&mut v, 3, name);
        v.extend_from_slice(&value.to_be_bytes());
    }
    tag(&mut v, 9, b"sections");
    v.extend_from_slice(&[10, 0, 0, 0, 1]);
    tag(&mut v, 1, b"Y");
    v.push(255); // -1 => origin Y=-16
    tag(&mut v, 10, b"block_states");
    tag(&mut v, 9, b"palette");
    v.extend_from_slice(&[10, 0, 0, 0, 1]);
    tag(&mut v, 8, b"Name");
    string(&mut v, block);
    v.extend_from_slice(&[0, 0, 0, 0]);
    v
}
fn region(dir: &Path, cx: i32, payload: &[u8]) {
    let mut bytes = vec![0; 3 * 4096];
    let index = 4 * (cx.rem_euclid(32) as usize);
    bytes[index..index + 4].copy_from_slice(&[0, 0, 2, 1]);
    bytes[8192..8196].copy_from_slice(&((payload.len() + 1) as u32).to_be_bytes());
    bytes[8196] = 3; // uncompressed NBT
    bytes[8197..8197 + payload.len()].copy_from_slice(payload);
    fs::write(
        dir.join("region")
            .join(format!("r.{}.0.mca", cx.div_euclid(32))),
        bytes,
    )
    .unwrap();
}
fn face_count(path: &Path) -> usize {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("f "))
        .count()
}
#[test]
fn export_culls_joins_caps_crops_and_is_byte_stable() {
    let d = Scratch::new();
    let dir = &d.0;
    for cx in [-1, 0] {
        region(dir, cx, &solid_chunk(cx, b"minecraft:stone"));
    }
    for out in ["a.obj", "b.obj"] {
        success(&run(
            dir,
            out,
            &["-1", "0", "0", "0", "--greedy", "--memory-mib=8"],
        ));
        assert_eq!(face_count(&dir.join(out)), 10); // two 16³ cubes, no faces at their interface
    }
    assert_eq!(
        fs::read(dir.join("a.obj")).unwrap(),
        fs::read(dir.join("b.obj")).unwrap()
    );
    assert!(fs::read_to_string(dir.join("a.obj"))
        .unwrap()
        .lines()
        .any(|line| line.starts_with("v -16 -16 ")));
    success(&run(dir, "cull.obj", &["-1", "0", "0", "0", "--cull"]));
    assert_eq!(face_count(&dir.join("cull.obj")), 2560);
    success(&run(dir, "crop.obj", &["-1", "0", "-1", "0"]));
    assert_eq!(face_count(&dir.join("crop.obj")), 6);
    success(&run(
        dir,
        "local.obj",
        &["-1", "0", "0", "0", "--local-origin"],
    ));
    let local = fs::read_to_string(dir.join("local.obj")).unwrap();
    assert!(local
        .lines()
        .any(|l| l == "# geonexis:world-origin -16 0 0"));
    assert!(local.lines().filter(|l| l.starts_with("v ")).all(|l| {
        let x: i32 = l.split_whitespace().nth(1).unwrap().parse().unwrap();
        (0..=32).contains(&x)
    }));
}
#[test]
fn failed_export_preserves_old_file_and_publishes_no_partial() {
    let d = Scratch::new();
    let dir = &d.0;
    fs::write(dir.join("old.obj"), b"keep").unwrap();
    let old = run(dir, "old.obj", &["0", "0", "0", "0"]);
    assert!(!old.status.success());
    assert_eq!(fs::read(dir.join("old.obj")).unwrap(), b"keep");
    let missing = run(dir, "missing.obj", &["0", "0", "0", "0"]);
    assert!(!missing.status.success());
    assert!(!dir.join("missing.obj").exists());
    region(dir, -1, &solid_chunk(-1, b"minecraft:stone"));
    region(dir, 0, &[10, 0]); // truncated root string, in neighbour slot
    let corrupt = run(dir, "bad.obj", &["-1", "0", "0", "0"]);
    assert!(!corrupt.status.success());
    assert!(!dir.join("bad.obj").exists());
    assert!(fs::read_dir(dir).unwrap().all(|e| !e
        .unwrap()
        .file_name()
        .to_string_lossy()
        .ends_with(".part")));
}
#[test]
fn air_only_chunk_is_valid_and_bad_areas_do_not_run() {
    let d = Scratch::new();
    let dir = &d.0;
    region(dir, 0, &solid_chunk(0, b"minecraft:air"));
    success(&run(dir, "air.obj", &["0", "0", "0", "0"]));
    assert_eq!(face_count(&dir.join("air.obj")), 0);
    for args in [
        vec!["1", "0", "0", "0"],
        vec!["2147483647", "0", "0", "0"],
        vec!["0", "0", "0", "0", "--memory-mib=0"],
        vec!["0", "0", "0", "0", "--greedy", "--cull"],
    ] {
        assert!(!run(dir, "invalid.obj", &args).status.success());
        assert!(!dir.join("invalid.obj").exists());
    }
}

#[test]
fn vertical_crop_caps_at_exact_inclusive_block_height() {
    let dir = Scratch::new();
    region(&dir.0, 0, &solid_chunk(0, b"minecraft:stone"));
    success(&run(
        &dir.0,
        "slice.obj",
        &["0", "0", "0", "0", "--y-range=-8,-8"],
    ));
    assert_eq!(face_count(&dir.0.join("slice.obj")), 6);
    let slice = fs::read_to_string(dir.0.join("slice.obj")).unwrap();
    let mut heights: Vec<i32> = slice
        .lines()
        .filter(|l| l.starts_with("v "))
        .map(|l| l.split_whitespace().nth(2).unwrap().parse().unwrap())
        .collect();
    heights.sort_unstable();
    heights.dedup();
    assert_eq!(heights, [-8, -7]);
    assert!(slice.contains("# geonexis:vertical-range -8 -8"));
    assert!(
        !run(&dir.0, "wrong.obj", &["0", "0", "0", "0", "--y-range=4,3"])
            .status
            .success()
    );
}

#[test]
fn export_filters_change_faces_on_real_process_boundaries() {
    let d = Scratch::new();
    region(&d.0, -1, &solid_chunk(-1, b"minecraft:stone"));
    region(&d.0, 0, &solid_chunk(0, b"minecraft:oak_leaves"));
    for (out, rules, count) in [
        ("only.obj", "only:stone", 6),
        ("families.obj", "groups:leaves", 6),
        ("box.obj", "drop:oak_leaves;box:-16,-16,0,-9,-1,15;air", 6),
        ("mask.obj", "drop:oak_leaves;box:-16,-16,0,-9,-1,15", 5),
    ] {
        success(&run(
            &d.0,
            out,
            &["-1", "0", "0", "0", &format!("--rules={rules}")],
        ));
        assert_eq!(face_count(&d.0.join(out)), count, "{out}");
    }
    let stream = |rules: &str| {
        Command::new(env!("CARGO_BIN_EXE_animatic-studio-engine"))
            .arg("blocks")
            .arg(&d.0)
            .args([
                "-1",
                "0",
                "0",
                "0",
                "--vanilla-cull",
                &format!("--rules={rules}"),
            ])
            .output()
            .unwrap()
    };
    let result = stream("groups:leaves;box:-1,-7,4,-1,-7,4;inside;split:stone");
    success(&result);
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains(r#""x":15,"y":-7,"z":4,"id":"minecraft:stone""#));
    assert!(text.contains(r#""individual":true,"faces":63"#));
    assert!(text.contains(r#""blocks":1}"#));
    for (mode, mask) in [("", "0"), (";air", "1")] {
        let result = stream(&format!("box:-16,-16,0,-9,-1,15{mode}"));
        success(&result);
        let text = String::from_utf8(result.stdout).unwrap();
        let rec = text.lines().find(|l| l.contains(r#""x":8,"y":-8,"z":8,"#));
        if mask == "0" {
            assert!(rec.is_none())
        } else {
            assert!(rec.unwrap().contains(r#""faces":1}"#))
        }
    }
    assert!(!stream("drop:;air").status.success());
}
