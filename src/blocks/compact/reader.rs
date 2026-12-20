//! Striped Anvil reads. A worker retains one file and hands off one chunk at a time.
//! The consumer always receives in the original tile/Z/X order, including missing chunks.
use super::{Result, Selection};
use crate::world::{self, Chunk};
use std::{fs::File, io, path::Path, sync::mpsc::sync_channel, thread};

fn read_worker(
    biomes: bool,
    dir: &Path,
    jobs: impl Iterator<Item = (i32, i32)>,
    send: impl Fn(io::Result<Option<Chunk>>) -> bool,
) {
    let mut current = None;
    for (x, z) in jobs {
        let coords = (x.div_euclid(32), z.div_euclid(32));
        if !matches!(current,Some((key,_)) if key == coords) {
            let path = dir.join(format!("r.{}.{}.mca", coords.0, coords.1));
            let handle = match File::open(path) {
                Ok(f) => Some(f),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => {
                    send(Err(e));
                    return;
                }
            };
            current = Some((coords, handle));
        }
        let chunk = match &mut current {
            Some((_, Some(f))) => world::read_slot(f, dir, x, z, biomes),
            _ => Ok(None),
        };
        if !send(chunk) {
            break;
        }
    }
}

// Keep a reserve for Blender, the grid and the OS. Missing telemetry
// retains the original four-worker cap. The channel has no queue.
fn worker_count(cpu: usize, free_mib: Option<u64>, jobs: usize) -> usize {
    let budget = match free_mib {
        Some(0..=3583) => 1,
        Some(3584..=4607) => 2,
        None | Some(4608..=8191) => 4,
        Some(_) => 8,
    };
    budget.min(cpu).min(jobs)
}

pub fn ordered(
    biomes: bool,
    dir: &Path,
    b: &Selection,
    side: i32,
    mut accept: impl FnMut(i32, i32, Option<Chunk>) -> Result<()>,
) -> Result<()> {
    let mut jobs = Vec::new();
    for tz in (b.z0..=b.z1).step_by(side as usize) {
        for tx in (b.x0..=b.x1).step_by(side as usize) {
            for z in tz..=b.z1.min(tz + side - 1) {
                for x in tx..=b.x1.min(tx + side - 1) {
                    jobs.push((x, z));
                }
            }
        }
    }
    let count = worker_count(
        thread::available_parallelism().map_or(1, usize::from),
        std::env::var("GEONEXIS_FREE_MIB")
            .ok()
            .and_then(|v| v.parse().ok()),
        jobs.len(),
    );
    eprintln!("GX_READERS {count}");
    thread::scope(|scope| {
        let mut streams = Vec::new();
        for index in 0..count {
            let stripe = jobs.iter().copied().skip(index).step_by(count);
            let (tx, rx) = sync_channel(0);
            streams.push(rx);
            thread::Builder::new().spawn_scoped(scope, move || {
                read_worker(biomes, dir, stripe, |v| tx.send(v).is_ok())
            })?;
        }
        for (i, &(x, z)) in jobs.iter().enumerate() {
            let chunk = streams[i % count]
                .recv()?
                .map_err(|e| format!("Chunk ({x},{z}) : {e}"))?;
            accept(x, z, chunk)?;
        }
        Ok(())
    })
}

#[test]
fn memory_limits_parallelism() {
    for (m, n) in [
        (None, 4),
        (Some(2000), 1),
        (Some(4000), 2),
        (Some(12000), 8),
    ] {
        assert_eq!(worker_count(16, m, 100), n);
        assert_eq!(worker_count(16, m, 1), 1);
        assert!(worker_count(3, m, 10) <= 3);
    }
}
