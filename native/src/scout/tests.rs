use super::{adjacent, render, search};
use serde_json::json;
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

struct Regions(PathBuf);

impl Regions {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let directory = std::env::temp_dir().join(format!(
            "geonexis-scout-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        fs::create_dir(&directory).unwrap();
        Self(directory)
    }
}

impl Drop for Regions {
    fn drop(&mut self) {
        if let Ok(files) = fs::read_dir(&self.0) {
            for entry in files.flatten() {
                let path = entry.path();
                let _ = if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                    fs::remove_dir(path)
                } else {
                    fs::remove_file(path)
                };
            }
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn string(out: &mut Vec<u8>, value: &[u8]) {
    out.extend_from_slice(&(value.len() as u16).to_be_bytes());
    out.extend_from_slice(value);
}

fn tag(out: &mut Vec<u8>, kind: u8, name: &[u8]) {
    out.push(kind);
    string(out, name);
}

fn river_chunk(x: i32) -> Vec<u8> {
    let mut bytes = Vec::new();
    tag(&mut bytes, 10, b"");
    for (name, value) in [
        (&b"xPos"[..], x),
        (&b"zPos"[..], 0),
        (&b"DataVersion"[..], 3953),
    ] {
        tag(&mut bytes, 3, name);
        bytes.extend_from_slice(&value.to_be_bytes());
    }
    tag(&mut bytes, 9, b"sections");
    bytes.extend_from_slice(&[10, 0, 0, 0, 1]);
    tag(&mut bytes, 1, b"Y");
    bytes.push(255); // Section -1, so the top surface is at Y=-1.
    tag(&mut bytes, 10, b"block_states");
    tag(&mut bytes, 9, b"palette");
    bytes.extend_from_slice(&[10, 0, 0, 0, 2]);
    for block in [&b"minecraft:stone"[..], &b"minecraft:water"[..]] {
        tag(&mut bytes, 8, b"Name");
        string(&mut bytes, block);
        bytes.push(0);
    }
    tag(&mut bytes, 12, b"data");
    bytes.extend_from_slice(&256_u32.to_be_bytes());
    for row in 0..256 {
        let packed = if (6..10).contains(&(row % 16)) {
            [0x11; 8]
        } else {
            [0; 8]
        };
        bytes.extend_from_slice(&packed);
    }
    bytes.push(0);
    tag(&mut bytes, 10, b"biomes");
    tag(&mut bytes, 9, b"palette");
    bytes.extend_from_slice(&[8, 0, 0, 0, 1]);
    string(&mut bytes, b"minecraft:river");
    bytes.extend_from_slice(&[0, 0, 0]);
    bytes
}

fn write_region(path: &Path, x: i32) -> Vec<u8> {
    let payload = river_chunk(x);
    let mut data = vec![0; 3 * 4096];
    let index = 4 * x.rem_euclid(32) as usize;
    data[index..index + 4].copy_from_slice(&[0, 0, 2, 1]);
    data[8192..8196].copy_from_slice(&((payload.len() + 1) as u32).to_be_bytes());
    data[8196] = 3;
    data[8197..8197 + payload.len()].copy_from_slice(&payload);
    fs::write(path, &data).unwrap();
    data
}

#[test]
fn inclusive_cardinals_agree_with_the_roadmap() {
    let base = [-8, 0, -1, 7];
    assert_eq!(adjacent(base, "east", 0).unwrap(), [0, 0, 7, 7]);
    assert_eq!(adjacent(base, "east", 1).unwrap(), [-1, 0, 6, 7]);
    assert_eq!(adjacent(base, "west", 1).unwrap(), [-15, 0, -8, 7]);
    assert_eq!(adjacent(base, "north", 1).unwrap(), [-8, -7, -1, 0]);
    assert_eq!(adjacent(base, "south", 1).unwrap(), [-8, 7, -1, 14]);
    assert_eq!(adjacent(base, "same", 0).unwrap(), base);
    assert!(adjacent(base, "east", 8).is_err());
    assert!(adjacent([1_874_999, 0, 1_874_999, 0], "east", 0).is_err());
}

#[test]
fn java_river_crosses_negative_region_seam_and_missing_next_chunk_is_visible() {
    let fixture = Regions::new();
    let west = fixture.0.join("r.-1.0.mca");
    let east = fixture.0.join("r.0.0.mca");
    let before_west = write_region(&west, -1);
    let before_east = write_region(&east, 0);

    let (png, metadata) = render(&fixture.0, [-1, 0, 1, 0], &[[-1, 0, 0, 0]], false).unwrap();
    assert_eq!(metadata["block_bounds"], json!([-16, 0, 31, 15]));
    assert_eq!(metadata["summary"]["missing_chunks"], json!([[1, 0]]));
    assert_eq!(metadata["summary"]["water_fraction"], json!(0.25));
    assert_eq!(metadata["summary"]["biomes"]["minecraft:river"], json!(512));
    let mut decoder = png::Decoder::new(Cursor::new(&png)).read_info().unwrap();
    let mut rgb = vec![0; decoder.output_buffer_size().unwrap()];
    let info = decoder.next_frame(&mut rgb).unwrap();
    assert_eq!((info.width, info.height), (48, 16));
    assert_eq!(info.color_type, png::ColorType::Rgb);
    assert_eq!(&rgb[..3], &[249, 216, 125]);
    assert_eq!(
        render(&fixture.0, [-1, 0, 1, 0], &[[-1, 0, 0, 0]], false)
            .unwrap()
            .0,
        png
    );

    let (png, metadata) = render(&fixture.0, [-1, 0, 1, 0], &[], true).unwrap();
    let decoder = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    assert_eq!((decoder.info().width, decoder.info().height), (129, 65));
    assert_eq!(metadata["projection"], "isometric");

    let result = search(
        &fixture.0,
        [-1, 0, -1, 0],
        &json!({
            "direction": "east", "rings": 2, "terrain": "water", "biome": "minecraft:river",
            "min_altitude": -1, "max_altitude": -1, "min_water_fraction": 0.25,
        }),
    )
    .unwrap();
    let candidates = result["candidates"].as_array().unwrap();
    assert_eq!(candidates[0]["bounds"], json!([0, 0, 0, 0]));
    assert_eq!(candidates[0]["water_seam_pairs"], 4);
    assert_eq!(candidates[0]["sampled_seam_pairs"], 16);
    assert_eq!(candidates[0]["matched"], true);
    assert_eq!(candidates[1]["bounds"], json!([1, 0, 1, 0]));
    assert_eq!(candidates[1]["water_seam_pairs"], 0);
    assert_eq!(candidates[1]["sampled_seam_pairs"], 0);
    assert_eq!(candidates[1]["summary"]["missing_chunks"], json!([[1, 0]]));
    assert_eq!(candidates[1]["summary"]["water_fraction"], json!(null));
    let overlap = search(
        &fixture.0,
        [-2, 0, -1, 0],
        &json!({"direction": "east", "overlap_chunks": 1}),
    )
    .unwrap();
    assert_eq!(overlap["candidates"][0]["bounds"], json!([-1, 0, 0, 0]));
    assert_eq!(overlap["candidates"][0]["water_seam_pairs"], 4);
    assert_eq!(fs::read(west).unwrap(), before_west);
    assert_eq!(fs::read(east).unwrap(), before_east);
}

#[test]
fn requests_are_bounded_before_source_io_and_link_like_inputs_fail_closed() {
    let fixture = Regions::new();
    let absent = fixture.0.join("absent");
    assert!(
        render(&absent, [0, 0, 20, 0], &[], false)
            .unwrap_err()
            .contains("20 × 20")
    );
    assert!(
        search(&absent, [0, 0, 19, 19], &json!({"rings": 4}))
            .unwrap_err()
            .contains("4096")
    );
    assert!(search(&absent, [0, 0, 0, 0], &json!({"unknown": true})).is_err());

    write_region(&fixture.0.join("r.0.0.mca"), 0);
    fs::create_dir(fixture.0.join("c.0.0.mcc")).unwrap();
    assert!(
        render(&fixture.0, [0, 0, 0, 0], &[], false)
            .unwrap_err()
            .contains("regular")
    );
    assert!(
        search(&fixture.0, [-1, 0, -1, 0], &json!({"direction": "east"}))
            .unwrap_err()
            .contains("regular")
    );
}
