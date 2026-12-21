//! Decode one bounded cover at a time and keep the latest thumbnails in memory.
use super::catalog::{Entry, read_bytes, thumbnail_name};
use eframe::egui;
use std::{
    collections::VecDeque,
    io::Cursor,
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
};

const MAX_DECODE: usize = 6 * 1024 * 1024;
const CACHE_ITEMS: usize = 24;
type Picture = (PathBuf, Option<egui::ColorImage>);

#[derive(Default)]
pub(super) struct Covers {
    images: VecDeque<(PathBuf, Option<egui::TextureHandle>)>,
    worker: Option<JoinHandle<Picture>>,
}

impl Covers {
    // Generate a disposable fallback only when a project actually opens.
    // The catalog never needs to index a world to display a card.
    pub fn prepare(
        &mut self,
        entry: &Entry,
        p: &crate::project::Project,
        frame: &crate::project::Frame,
    ) {
        if self.worker.as_ref().is_some_and(|job| !job.is_finished())
            || entry.image.is_some()
            || entry.root.join("cover.png").exists()
            || custom(entry).is_some_and(|file| file.exists())
        {
            return;
        }
        let Some(profile) =
            super::profile().filter(|root| crate::project::canonical(root).as_ref() == Ok(root))
        else {
            return;
        };
        let name = preview_name(&entry.root.join("cover.png"), &fingerprint(entry));
        if profile.join(&name).exists() {
            return;
        }
        let project = p.clone();
        let frame = frame.clone();
        let source = entry.clone();
        self.images.retain(|(k, _)| k != Path::new(&name));
        self.worker = Some(thread::spawn(move || {
            let image = project.preview(&frame, true).ok().and_then(|(bytes, _)| {
                let image = pixels(&bytes)?;
                if !source.available() || project.state().ok()?.draft.as_ref() != Some(&frame) {
                    return None;
                }
                let _ = crate::project::atomic(&profile, &name, &bytes);
                Some(image)
            });
            (PathBuf::from(name), image)
        }));
    }
    pub fn pump(&mut self, ctx: &egui::Context) {
        if self.worker.as_ref().is_some_and(|job| job.is_finished())
            && let Some(finished) = self.worker.take()
            && let Ok((path, image)) = finished.join()
        {
            let texture = image.map(|pixels| {
                ctx.load_texture("project-cover", pixels, egui::TextureOptions::LINEAR)
            });
            self.images.push_front((path, texture));
            self.images.truncate(CACHE_ITEMS);
        }
    }

    pub fn get(
        &mut self,
        ctx: &egui::Context,
        entry: &Entry,
    ) -> Option<(egui::TextureId, egui::Vec2)> {
        let path = entry.root.join(
            entry
                .image
                .as_deref()
                .filter(|s| thumbnail_name(s))
                .unwrap_or("cover.png"),
        );
        let source = entry.clone();
        let fingerprint = fingerprint(entry);
        self.request(ctx, path, &fingerprint, move |path| {
            let mut candidates = custom(&source).into_iter().collect::<Vec<_>>();
            if source.available() {
                candidates.push(path.with_file_name("cover.png"));
                candidates.push(path.to_owned());
            }
            candidates
        })
    }

    pub fn remember_map(
        &mut self,
        profile: &Path,
        path: &Path,
        digest: &str,
        image: &egui::ColorImage,
    ) {
        let [w, h] = image.resolution();
        let size = w.min(h).min(160);
        if size == 0 || crate::project::canonical(profile).as_deref() != Ok(profile) {
            return;
        }
        let mut rgb = Vec::with_capacity(3 * size * size);
        let side = w.min(h);
        for y in 0..size {
            for x in 0..size {
                let p = image.pixels()
                    [((h - side) / 2 + y * side / size) * w + (w - side) / 2 + x * side / size];
                rgb.extend_from_slice(&p.to_array()[..3]);
            }
        }
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, size as u32, size as u32);
        encoder.set_color(png::ColorType::Rgb);
        if encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&rgb))
            .is_ok()
        {
            let name = preview_name(&path.join("icon.png"), digest);
            if crate::project::atomic(profile, &name, &bytes).is_ok() {
                self.images.retain(|(p, _)| p != Path::new(&name));
            }
        }
    }

    pub fn world(
        &mut self,
        ctx: &egui::Context,
        root: &Path,
        digest: &str,
    ) -> Option<(egui::TextureId, egui::Vec2)> {
        let expected = digest.to_owned();
        self.request(ctx, root.join("icon.png"), digest, move |path| {
            let mut candidates = Vec::new();
            if let Some(profile) = super::profile() {
                candidates.push(profile.join(preview_name(path, &expected)));
            }
            if path.parent().and_then(super::resume::stamp).as_ref() == Some(&expected) {
                candidates.push(path.to_owned());
            }
            candidates
        })
    }

    fn request(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
        identity: &str,
        sources: impl FnOnce(&Path) -> Vec<PathBuf> + Send + 'static,
    ) -> Option<(egui::TextureId, egui::Vec2)> {
        let name = preview_name(&path, identity);
        let key = PathBuf::from(&name);
        if let Some(i) = self.images.iter().position(|(p, _)| p == &key) {
            let hit = self.images.remove(i).expect("position from this queue");
            let id = hit.1.as_ref().map(|tex| (tex.id(), tex.resolution_vec2()));
            self.images.push_front(hit);
            return id;
        }
        if self.worker.is_none() {
            let wake = ctx.clone();
            self.worker = Some(thread::spawn(move || {
                let profile =
                    super::profile().filter(|p| crate::project::canonical(p).as_ref() == Ok(p));
                let image = sources(&path)
                    .into_iter()
                    .find_map(|p| {
                        let data = read_bytes(&p, 4 * 1024 * 1024).ok()?;
                        let image = pixels(&data)?;
                        if let Some(root) = &profile
                            && !root.join(&name).exists()
                        {
                            let _ = crate::project::atomic(root, &name, &data);
                        }
                        Some(image)
                    })
                    .or_else(|| decode(&profile?.join(&name)));
                wake.request_repaint();
                (key, image)
            }));
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        None
    }
}

fn fingerprint(entry: &Entry) -> String {
    format!(
        "project:{:?}:{}:{:?}",
        entry.project_id, entry.world_id, entry.image
    )
}
fn preview_name(path: &Path, identity: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(path.as_os_str().as_encoded_bytes());
    h.update([0]);
    h.update(identity.as_bytes());
    format!("preview-{:x}.png", h.finalize())
}
fn custom(e: &Entry) -> Option<PathBuf> {
    use sha2::{Digest, Sha256};
    let root = super::profile()?;
    let key = Sha256::digest(
        e.project_id
            .as_ref()
            .map_or_else(|| e.root.as_os_str().as_encoded_bytes(), |s| s.as_bytes()),
    );
    Some(root.join(format!("cover-{key:x}.png")))
}
pub(super) fn choose(e: &Entry, path: &Path) -> Result<(), ()> {
    let source = read_bytes(path, 4 * 1024 * 1024).map_err(|_| ())?;
    pixels(&source).ok_or(())?;
    let out = custom(e).ok_or(())?;
    let root = out.parent().ok_or(())?;
    if crate::project::canonical(root).as_deref() != Ok(root) {
        return Err(());
    }
    crate::project::atomic(root, out.file_name().unwrap().to_str().unwrap(), &source)
        .map_err(|_| ())
}
fn decode(path: &Path) -> Option<egui::ColorImage> {
    pixels(&read_bytes(path, 4 * 1024 * 1024).ok()?)
}
fn pixels(source: &[u8]) -> Option<egui::ColorImage> {
    let mut decoder =
        png::Decoder::new_with_limits(Cursor::new(source), png::Limits { bytes: MAX_DECODE });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let size = reader.output_buffer_size().filter(|&n| n <= MAX_DECODE)?;
    let mut rgba = vec![0u8; size];
    let frame = reader.next_frame(&mut rgba).ok()?;
    let channels = match frame.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        _ => return None,
    };
    let width = frame.width as usize;
    let height = frame.height as usize;
    if width == 0 || height == 0 || width > 1281 || height > 1153 {
        return None;
    }

    let stride = width.div_ceil(480).max(height.div_ceil(384));
    let resolution = [width.div_ceil(stride), height.div_ceil(stride)];
    let mut rgb = Vec::with_capacity(resolution[0] * resolution[1] * 3);
    for y in (0..height).step_by(stride) {
        for x in (0..width).step_by(stride) {
            let i = (y * width + x) * channels;
            rgb.extend_from_slice(&rgba[i..i + 3]);
        }
    }
    Some(egui::ColorImage::from_rgb(resolution, &rgb))
}
