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
        if let Some(i) = self.images.iter().position(|(p, _)| p == &path) {
            let hit = self.images.remove(i).expect("position from this queue");
            let id = hit.1.as_ref().map(|tex| (tex.id(), tex.resolution_vec2()));
            self.images.push_front(hit);
            return id;
        }
        if self.worker.is_none() {
            let wake = ctx.clone();
            let custom = custom(entry);
            self.worker = Some(thread::spawn(move || {
                let cover = path.with_file_name("cover.png");
                let pixels = custom
                    .as_deref()
                    .and_then(decode)
                    .or_else(|| decode(&cover))
                    .or_else(|| if path == cover { None } else { decode(&path) });
                wake.request_repaint();
                (path, pixels)
            }));
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        None
    }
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
