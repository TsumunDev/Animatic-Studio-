//! Stop the actual compact worker while the second sector is in flight.
use super::{region, solid_chunk, success, Scratch};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    process::{Child, Command, Output, Stdio},
};

fn worker(world: &Path, work: Option<&Path>, context: &str) -> Child {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_animatic-studio-engine"));
    cmd.arg("compact")
        .arg(world)
        .args(["-1", "0", "0", "0", "1"]);
    cmd.env_remove("GEONEXIS_SCRATCH");
    if let Some(dir) = work {
        cmd.arg("--work").arg(dir).arg(context);
    }
    let mut child = cmd
        .arg("--expanded")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Non-mergeable faces keep each batch larger than the writer and pipe
    // buffers. Backpressure gives a deterministic stop point without sleeps.
    let face = serde_json::json!({
        "v": [[0,1,0],[1,1,0],[1,1,1],[0,1,1]],
        "uv": [[0,0],[1,0],[1,1],[0,1]],
        "mat": 0, "cull": 6, "opaque": false, "repeat": false, "missing": false
    });
    let model = serde_json::json!({"choices": [], "variants": [vec![face; 5]]});
    writeln!(child.stdin.take().unwrap(), "{model}").unwrap();
    child
}

fn resumed(output: &Output) -> usize {
    success(output);
    std::str::from_utf8(&output.stderr)
        .unwrap()
        .lines()
        .find_map(|s| s.strip_prefix("GX_RESUME "))
        .unwrap()
        .split_once(' ')
        .unwrap()
        .1
        .parse()
        .unwrap()
}

#[test]
fn interrupted_compact_replays_only_finished_sectors() {
    let world = Scratch::new();
    let work = Scratch::new();
    let ctx = "a".repeat(64);
    for x in [-1, 0] {
        region(&world.0, x, &solid_chunk(x, b"minecraft:stone"));
    }
    let source = || [-1, 0].map(|x| fs::read(world.0.join(format!("region/r.{x}.0.mca"))).unwrap());
    let original = source();
    let clean = worker(&world.0, None, &ctx).wait_with_output().unwrap();
    success(&clean);
    let second = clean
        .stdout
        .windows(6)
        .position(|w| w == b"S 1 0\n")
        .unwrap();
    let start = || worker(&world.0, Some(&work.0), &ctx);
    let mut interrupted = start();
    let mut prefix = vec![0; second + 6];
    interrupted
        .stdout
        .as_mut()
        .unwrap()
        .read_exact(&mut prefix)
        .unwrap();
    interrupted.kill().unwrap();
    assert!(!interrupted.wait().unwrap().success());
    assert!(clean.stdout.starts_with(&prefix));
    let journal = fs::read_dir(&work.0)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.join("owner").exists())
        .unwrap();
    assert!(journal.join("0_0.mesh").is_file());
    assert!(!journal.join("1_0.mesh").exists());
    // A disconnected Blender reader is different from a killed engine.
    // The engine can still clean up its own partial batch. Do not sweep
    // earlier leftovers or other files in the recovery directory.
    let entries = || {
        fs::read_dir(&journal)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect::<std::collections::BTreeSet<_>>()
    };
    let before = entries();
    let mut disconnected = start();
    disconnected
        .stdout
        .take()
        .unwrap()
        .read_exact(&mut prefix)
        .unwrap();
    let failed = disconnected.wait_with_output().unwrap();
    assert!(!failed.status.success());
    assert_eq!(entries(), before);
    let changed = worker(&world.0, Some(&work.0), &"b".repeat(64))
        .wait_with_output()
        .unwrap();
    assert_eq!(resumed(&changed), 0);
    let restored = start().wait_with_output().unwrap();
    assert_eq!(resumed(&restored), 1);
    assert!(
        clean.stdout == restored.stdout,
        "resumed stream differs from a fresh export"
    );
    assert_eq!(resumed(&start().wait_with_output().unwrap()), 2);
    assert!(original == source());
}
