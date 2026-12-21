//! Project-local Blender PNG sources for the animatic monitor.
mod reference;
use eframe::egui;
pub(super) use reference::{PanelInput, ReturnDesk};
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    fs::{self, File, Metadata},
    io::{self, Cursor, Read},
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
    time::Duration,
};

const MAX_FRAMES: u32 = 4096;
const MAX_FRAME_NUMBER: u32 = 999_999_999;
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_EDGE: usize = 4096;
const MAX_PIXELS: usize = 4096 * 2304;
const PREVIEW_EDGE: usize = 1600;
const CACHE_ITEMS: usize = 4;
const BOARD_CACHE_ITEMS: usize = 48;
const BOARD_PREVIEW_EDGE: usize = 512;
const INVALID_PATH: &str = "Choisis un PNG ordinaire dans le projet.";
const UNREADABLE: &str = "PNG absent ou illisible dans le projet.";
const INVALID_PNG: &str = "Image PNG invalide ou trop volumineuse.";
const OUTSIDE_SEQUENCE: &str = "Image hors de la séquence Blender.";

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
    path: String,
    frames: Option<u32>,
}

impl Source {
    pub(super) fn validate(&self) -> Result<(), String> {
        if self.path.len() > 1024
            || self.path.split('/').count() > 32
            || !self.path.split('/').all(ordinary_name)
            || !Path::new(&self.path)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        {
            return Err(INVALID_PATH.into());
        }
        if let Some(frames) = self.frames {
            if !(1..=MAX_FRAMES).contains(&frames) {
                return Err(OUTSIDE_SEQUENCE.into());
            }
            numbered(&self.path)?.path(frames - 1)?;
        }
        Ok(())
    }

    pub(super) fn frames(&self) -> Option<u32> {
        self.frames
    }

    pub(super) fn label(&self) -> String {
        let name = self.path.rsplit('/').next().unwrap_or_default();
        match self.frames {
            Some(frames) => format!("{name} · {frames} images"),
            None => name.to_owned(),
        }
    }

    fn frame_path(&self, offset: u32) -> Result<PathBuf, String> {
        match self.frames {
            None => Ok(PathBuf::from(&self.path)),
            Some(frames) if offset < frames => numbered(&self.path)?.path(offset),
            Some(_) => Err(OUTSIDE_SEQUENCE.into()),
        }
    }
}

pub(super) fn ordinary_name(name: &str) -> bool {
    if name.is_empty()
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || r#"\:<>"|?*"#.contains(c))
    {
        return false;
    }
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let device = stem.to_ascii_uppercase();
    !matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !device
            .strip_prefix("COM")
            .or_else(|| device.strip_prefix("LPT"))
            .is_some_and(|suffix| {
                matches!(suffix.as_bytes(), [b'1'..=b'9']) || matches!(suffix, "¹" | "²" | "³")
            })
}

struct Numbered<'a> {
    prefix: &'a str,
    extension: &'a str,
    first: u32,
    width: usize,
}

fn numbered(path: &str) -> Result<Numbered<'_>, String> {
    let (stem, extension) = path.rsplit_once('.').ok_or(INVALID_PATH)?;
    let width = stem.bytes().rev().take_while(u8::is_ascii_digit).count();
    if !(1..=9).contains(&width) {
        return Err("Choisis le premier PNG numéroté de la séquence.".into());
    }
    let (prefix, digits) = stem.split_at(stem.len() - width);
    Ok(Numbered {
        prefix,
        extension,
        first: digits.parse().map_err(|_| INVALID_PATH)?,
        width,
    })
}

impl Numbered<'_> {
    fn path(&self, offset: u32) -> Result<PathBuf, String> {
        let number = self
            .first
            .checked_add(offset)
            .filter(|&n| n <= MAX_FRAME_NUMBER)
            .ok_or(OUTSIDE_SEQUENCE)?;
        Ok(PathBuf::from(format!(
            "{}{number:0width$}.{}",
            self.prefix,
            self.extension,
            width = self.width
        )))
    }
}

fn ordinary_file(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.is_file() && meta.file_attributes() & 0x400 == 0
    }
    #[cfg(not(windows))]
    meta.is_file()
}

fn local_path(root: &Path, relative: &Path) -> Result<PathBuf, String> {
    let mut parent = root.to_owned();
    if !relative
        .components()
        .all(|part| matches!(part, std::path::Component::Normal(_)))
        || !animatic_studio_engine::inventory::real_dir(root)
        || crate::project::canonical(root)? != root
    {
        return Err(INVALID_PATH.into());
    }
    for folder in relative.parent().iter().flat_map(|path| path.components()) {
        parent.push(folder);
        if !animatic_studio_engine::inventory::real_dir(&parent) {
            return Err(INVALID_PATH.into());
        }
    }
    Ok(root.join(relative))
}

pub(super) fn discover(root: &Path, selected: &Path, sequence: bool) -> Result<Source, String> {
    let relative = selected.strip_prefix(root).map_err(|_| INVALID_PATH)?;
    let path = relative
        .iter()
        .map(|part| part.to_str().ok_or(INVALID_PATH))
        .collect::<Result<Vec<_>, _>>()?
        .join("/");
    let mut source = Source { path, frames: None };
    source.validate()?;
    let selected = local_path(root, relative)?;
    if !fs::symlink_metadata(&selected).is_ok_and(|meta| ordinary_file(&meta)) {
        return Err(INVALID_PATH.into());
    }
    if sequence {
        let numbered = numbered(&source.path)?;
        let mut frames = 1;
        while let Ok(path) = numbered.path(frames) {
            match fs::symlink_metadata(root.join(path)) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => break,
                Ok(meta) if ordinary_file(&meta) => (),
                Ok(_) => return Err(INVALID_PATH.into()),
                Err(_) => return Err(UNREADABLE.into()),
            }
            if frames == MAX_FRAMES {
                return Err(format!("La séquence dépasse {MAX_FRAMES} images."));
            }
            frames += 1;
        }
        source.frames = Some(frames);
    }
    source.validate()?;
    Ok(source)
}

pub(super) type Pixels = (egui::ColorImage, egui::Vec2);
type Texture = (egui::TextureHandle, egui::Vec2);

#[derive(PartialEq, Eq)]
struct Key {
    root: PathBuf,
    relative: PathBuf,
    proof: Option<reference::Proof>,
    thumbnail: bool,
}

struct Decode {
    key: Key,
    pending: JoinHandle<Result<Pixels, String>>,
    discard: bool,
}

#[derive(Default)]
pub(super) struct Renders {
    checks: reference::Checks,
    sequences: reference::Scans,
    cache: VecDeque<(Key, Result<Texture, String>)>,
    worker: Option<Decode>,
    thumbnail: bool,
}

impl Renders {
    pub(super) fn choose(&mut self, root: &Path, sequence: bool) -> Result<Option<Source>, String> {
        let title = if sequence {
            "Premier PNG de la séquence Blender"
        } else {
            "Image PNG Blender"
        };
        let Some(path) = rfd::FileDialog::new()
            .set_directory(root)
            .set_title(title)
            .add_filter("PNG", &["png"])
            .pick_file()
        else {
            return Ok(None);
        };
        let source = discover(root, &path, sequence)?;
        self.clear();
        Ok(Some(source))
    }

    fn clear(&mut self) {
        self.cache.clear();
        self.checks = Default::default();
        self.sequences.cancel();
        if let Some(worker) = &mut self.worker {
            worker.discard = true;
        }
    }

    pub(super) fn storyboard_thumbnails(&mut self, thumbnail: bool) {
        self.thumbnail = thumbnail;
    }

    pub(super) fn paint_reference(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        root: &Path,
        source: &Source,
    ) -> Result<bool, String> {
        self.paint(ui, rect, root, source, 0, [None, None])
    }
    fn paint(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        root: &Path,
        source: &Source,
        offset: u32,
        proofs: [Option<reference::Proof>; 2],
    ) -> Result<bool, String> {
        source.validate()?;
        let [proof, next_proof] = proofs;
        let ctx = ui.ctx();
        self.collect(ctx);
        let relative = source.frame_path(offset)?;
        if let Some(index) = self.cache.iter().position(|(key, _)| {
            key.root == root
                && key.relative == relative
                && key.proof == proof
                && key.thumbnail == self.thumbnail
        }) {
            let hit = self.cache.remove(index).expect("index from this cache");
            self.cache.push_front(hit);
            let (texture, size) = self.cache[0].1.as_ref().map_err(Clone::clone)?;
            let scale = (rect.width() / size.x).min(rect.height() / size.y);
            let fit = egui::Rect::from_center_size(rect.center(), *size * scale.max(0.0));
            let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
            ui.painter().rect_filled(rect, 0.0, egui::Color32::BLACK);
            ui.painter()
                .image(texture.id(), fit, uv, egui::Color32::WHITE);
            if !self.thumbnail
                && rect.width() > 300.
                && let Some(next) = offset.checked_add(1)
                && source.frames().is_some_and(|frames| next < frames)
                && let Ok(relative) = source.frame_path(next)
            {
                let _ = self.request(ctx, root, relative, next_proof);
            }
            return Ok(true);
        }
        self.request(ctx, root, relative, proof)?;
        ctx.request_repaint_after(Duration::from_millis(16));
        Ok(false)
    }

    fn collect(&mut self, ctx: &egui::Context) {
        if self
            .worker
            .as_ref()
            .is_some_and(|job| job.pending.is_finished())
            && let Some(worker) = self.worker.take()
            && !worker.discard
        {
            let decoded = worker
                .pending
                .join()
                .unwrap_or_else(|_| Err(UNREADABLE.into()));
            let texture = decoded.map(|(pixels, size)| {
                let tex = ctx.load_texture("blender-preview", pixels, egui::TextureOptions::LINEAR);
                (tex, size)
            });
            self.cache.push_front((worker.key, texture));
            let (mut thumbnails, mut monitor) = (0, 0);
            self.cache.retain(|(key, _)| {
                if key.thumbnail {
                    thumbnails += 1;
                    thumbnails <= BOARD_CACHE_ITEMS
                } else {
                    monitor += 1;
                    monitor <= CACHE_ITEMS
                }
            });
        }
    }

    fn request(
        &mut self,
        ctx: &egui::Context,
        root: &Path,
        relative: PathBuf,
        proof: Option<reference::Proof>,
    ) -> Result<(), String> {
        if self.worker.is_some()
            || self.cache.iter().any(|(key, _)| {
                key.root == root
                    && key.relative == relative
                    && key.proof == proof
                    && key.thumbnail == self.thumbnail
            })
        {
            return Ok(());
        }
        let key = Key {
            root: root.to_owned(),
            relative,
            proof,
            thumbnail: self.thumbnail,
        };
        let (root, relative) = (key.root.clone(), key.relative.clone());
        let wake = ctx.clone();
        let edge = if key.thumbnail {
            BOARD_PREVIEW_EDGE
        } else {
            PREVIEW_EDGE
        };
        let pending = thread::Builder::new()
            .name("geonexis-blender-preview".into())
            .spawn(move || {
                let image = decode_at(&root, &relative, proof, edge);
                wake.request_repaint();
                image
            })
            .map_err(|_| UNREADABLE)?;
        self.worker = Some(Decode {
            key,
            pending,
            discard: false,
        });
        Ok(())
    }
}

fn read_png(root: &Path, relative: &Path) -> Result<Vec<u8>, String> {
    let path = local_path(root, relative)?;
    let meta = fs::symlink_metadata(&path).map_err(|_| UNREADABLE)?;
    if !ordinary_file(&meta) || meta.len() > MAX_FILE_BYTES {
        return Err(INVALID_PNG.into());
    }
    if !crate::project::canonical(&path)?.starts_with(root) {
        return Err(INVALID_PATH.into());
    }
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let file = options.open(path).map_err(|_| UNREADABLE)?;
    if !file.metadata().is_ok_and(|meta| ordinary_file(&meta)) {
        return Err(INVALID_PATH.into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| UNREADABLE)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(INVALID_PNG.into());
    }
    Ok(bytes)
}

fn decode(root: &Path, relative: &Path, proof: Option<reference::Proof>) -> Result<Pixels, String> {
    decode_at(root, relative, proof, PREVIEW_EDGE)
}

fn decode_at(
    root: &Path,
    relative: &Path,
    proof: Option<reference::Proof>,
    edge: usize,
) -> Result<Pixels, String> {
    let bytes = read_png(root, relative)?;
    if let Some(proof) = proof
        && proof.digest != <[u8; 32]>::from(Sha256::digest(&bytes))
    {
        return Err("Retour périmé · le fichier PNG a changé.".into());
    }
    resource_png_at(&bytes, edge)
}

fn png_pixels(bytes: &[u8]) -> Result<(png::OutputInfo, Vec<u8>), String> {
    let mut decoder = png::Decoder::new_with_limits(
        Cursor::new(bytes),
        png::Limits {
            bytes: 48 * 1024 * 1024,
        },
    );
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    let mut reader = decoder.read_info().map_err(|_| INVALID_PNG)?;
    let info = reader.info();
    let (width, height) = (info.width as usize, info.height as usize);
    if width == 0
        || height == 0
        || width > MAX_EDGE
        || height > MAX_EDGE
        || width * height > MAX_PIXELS
        || info.animation_control().is_some()
    {
        return Err(INVALID_PNG.into());
    }
    let size = reader
        .output_buffer_size()
        .filter(|&size| size <= MAX_PIXELS * 4)
        .ok_or(INVALID_PNG)?;
    let mut pixels = vec![0; size];
    let frame = reader.next_frame(&mut pixels).map_err(|_| INVALID_PNG)?;
    reader.finish().map_err(|_| INVALID_PNG)?;
    Ok((frame, pixels))
}

pub(crate) fn resource_png(bytes: &[u8]) -> Result<Pixels, String> {
    resource_png_at(bytes, PREVIEW_EDGE)
}

fn resource_png_at(bytes: &[u8], edge: usize) -> Result<Pixels, String> {
    let (frame, pixels) = png_pixels(bytes)?;
    let (width, height) = (frame.width as usize, frame.height as usize);
    let channels = frame.color_type.samples();
    let stride = width.max(height).div_ceil(edge);
    let resolution = [width.div_ceil(stride), height.div_ceil(stride)];
    let mut preview = Vec::with_capacity(resolution[0] * resolution[1]);
    for y in (0..height).step_by(stride) {
        for x in (0..width).step_by(stride) {
            let i = y * frame.line_size + x * channels;
            preview.push(match &pixels[i..i + channels] {
                [gray] => egui::Color32::from_gray(*gray),
                [gray, a] => egui::Color32::from_rgba_unmultiplied(*gray, *gray, *gray, *a),
                [r, g, b] => egui::Color32::from_rgb(*r, *g, *b),
                [r, g, b, a] => egui::Color32::from_rgba_unmultiplied(*r, *g, *b, *a),
                _ => return Err(INVALID_PNG.into()),
            });
        }
    }
    Ok((
        egui::ColorImage::new(resolution, preview),
        egui::vec2(width as f32, height as f32),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(path: &str, frames: Option<u32>) -> Source {
        Source {
            path: path.into(),
            frames,
        }
    }

    #[test]
    fn persisted_sources_require_project_relative_png_paths() {
        for path in [
            "../0001.png",
            "/tmp/frame.png",
            "C:/frame.png",
            "//host/frame.png",
            r"externes\frame.png",
            "rendus/../frame.png",
            "rendus/./frame.png",
            "rendus//frame.png",
            "rendus./frame.png",
            "NUL.png",
            "file.png:stream.png",
            "plan.jpg",
            "plan\n.png",
        ] {
            let value = serde_json::json!({"path":path,"frames":null});
            let path: Source = serde_json::from_value(value).unwrap();
            assert!(path.validate().is_err(), "{path:?}");
        }
        for source in [
            source("image.png", Some(1)),
            source("shot0001.png", Some(0)),
            source("shot0001.png", Some(MAX_FRAMES + 1)),
            source("shot999999999.png", Some(2)),
        ] {
            assert!(source.validate().is_err(), "{source:?}");
        }
    }

    #[test]
    fn fixed_png_holds_and_sequence_maps_offsets_without_clamping() {
        let still = source("rendus/Coquelicot.png", None);
        still.validate().unwrap();
        assert_eq!(still.frame_path(u32::MAX).unwrap(), Path::new(&still.path));
        let seq = source("rendus/Plan 7_0099.PNG", Some(2));
        seq.validate().unwrap();
        assert_eq!(seq.frame_path(0).unwrap(), Path::new(&seq.path));
        assert_eq!(
            seq.frame_path(1).unwrap(),
            Path::new("rendus/Plan 7_0100.PNG")
        );
        assert!(seq.frame_path(2).is_err());
        let restored: Source = serde_json::from_str(&serde_json::to_string(&seq).unwrap()).unwrap();
        assert_eq!(restored, seq);
    }

    #[test]
    fn discovers_the_consecutive_prefix_and_decodes_only_its_exact_frame() {
        let name = format!(
            "geonexis-renders-{}-{:?}",
            std::process::id(),
            thread::current().id()
        );
        let root = std::env::temp_dir().join(name);
        fs::create_dir(&root).unwrap();
        let project = crate::project::canonical(&root).unwrap();
        let files = ["seq009.png", "seq010.png", "seq012.png"];
        for (i, name) in files.iter().enumerate() {
            let file = File::create(project.join(name)).unwrap();
            let mut encoder = png::Encoder::new(file, 2, 1);
            encoder.set_color(png::ColorType::Rgb);
            let mut writer = encoder.write_header().unwrap();
            let red = (i as u8 + 1) * 50;
            writer.write_image_data(&[red, 0, 0, 0, 0, 0]).unwrap();
        }
        let seq = discover(&project, &project.join(files[0]), true).unwrap();
        assert_eq!(seq.frames(), Some(2));
        for (offset, expected) in [(0, 50), (1, 100)] {
            let (image, size) = decode(&project, &seq.frame_path(offset).unwrap(), None).unwrap();
            assert_eq!(size, egui::vec2(2.0, 1.0));
            assert_eq!(image.pixels()[0], egui::Color32::from_rgb(expected, 0, 0));
        }
        let ctx = egui::Context::default();
        let mut renders = Renders::default();
        let relative = seq.frame_path(0).unwrap();
        let (image, size) = decode(&project, &relative, None).unwrap();
        let image = ctx.load_texture("first-frame", image, egui::TextureOptions::LINEAR);
        let key = Key {
            root: project.clone(),
            relative,
            proof: None,
            thumbnail: false,
        };
        renders.cache.push_front((key, Ok((image, size))));
        let _ = ctx.run_ui(Default::default(), |ui| {
            let rect = ui.available_rect_before_wrap();
            assert!(
                !renders
                    .paint(ui, rect, &project, &seq, 1, [None; 2])
                    .unwrap()
            );
        });
        let pending = renders.worker.take().unwrap();
        assert_eq!(pending.key.relative, seq.frame_path(1).unwrap());
        assert!(pending.pending.join().unwrap().is_ok());
        assert!(discover(&project, &project.with_file_name(files[0]), true).is_err());
        #[cfg(unix)]
        {
            let alias = project.join("alias.png");
            std::os::unix::fs::symlink(project.join(files[0]), &alias).unwrap();
            assert!(discover(&project, &alias, false).is_err());
            assert!(decode(&project, Path::new("alias.png"), None).is_err());
            fs::remove_file(alias).unwrap();
        }
        for name in files {
            fs::remove_file(project.join(name)).unwrap();
        }
        fs::remove_dir(project).unwrap();
    }
}
