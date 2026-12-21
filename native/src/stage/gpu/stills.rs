//! Demand-driven storyboard thumbnails, independent of the two live viewports.
use super::{ContentKey, DrawKey, Mesh, Surface, TerrainRender, View, egui, w};
use crate::project::canonical;
use animatic_studio_engine::inventory::real_dir;
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    fs::{self, File, Metadata},
    io::{BufReader, ErrorKind, Read},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    time::Duration,
};

const EDGE: u32 = 256;
const MAX_TEXTURES: usize = 192;
const MAX_PNG: u64 = (EDGE * EDGE * 4 + 16 * 1024) as u64;
const KEYWORD: &str = "Geonexis still";
type Key = ContentKey;

pub(super) struct Stills {
    mesh: Key,
    textures: VecDeque<(Key, Option<egui::TextureHandle>)>,
    disk_misses: VecDeque<Key>,
    project: PathBuf,
    disk: Option<SyncSender<Disk>>,
    pending: Option<Pending>,
    frame: Option<u64>,
}

#[derive(Clone, Copy)]
struct Shot {
    key: Key,
    draw: DrawKey,
    view: View,
    size: [u32; 2],
}

enum Pending {
    Disk(Shot, Receiver<Option<Vec<u8>>>),
    Gpu(Shot, w::Buffer, Receiver<bool>),
}

impl Stills {
    pub(super) fn new(mesh: &Mesh, origin: [i32; 3]) -> Self {
        let mut hash = Sha256::new();
        hash.update(b"Geonexis stage still v1");
        hash.update(include_bytes!("../terrain.wgsl"));
        for axis in origin {
            hash.update(axis.to_le_bytes());
        }
        hash.update((mesh.vertices.len() as u64).to_le_bytes());
        hash.update(bytemuck::cast_slice(&mesh.vertices));
        hash.update(bytemuck::cast_slice(&mesh.indices));
        for (name, cycle) in &mesh.atlas.cycles {
            hash.update(name);
            hash.update([u8::from(cycle.blend)]);
            for (end, index) in &cycle.ends {
                hash.update(end.to_le_bytes());
                hash.update(index.to_le_bytes());
            }
            for data in &cycle.frames {
                hash.update(data);
            }
        }
        for tile in mesh.atlas.images.values() {
            hash.update(&tile.rgba);
        }
        Self {
            mesh: hash.finalize(),
            textures: VecDeque::new(),
            disk_misses: VecDeque::new(),
            project: PathBuf::new(),
            disk: None,
            pending: None,
            frame: None,
        }
    }

    fn shot(&self, view: View, draw: DrawKey) -> Shot {
        let size = if view.aspect >= 1. {
            [EDGE, (EDGE as f32 / view.aspect).round() as u32]
        } else {
            [(EDGE as f32 * view.aspect).round() as u32, EDGE]
        };
        let mut hash = Sha256::new();
        hash.update(self.mesh);
        for axis in view.eye {
            hash.update(axis.to_le_bytes());
        }
        for value in [view.yaw, view.pitch, view.fov, view.scale, view.aspect] {
            hash.update(value.to_le_bytes());
        }
        hash.update([u8::from(view.ortho)]);
        for extent in size {
            hash.update(extent.to_le_bytes());
        }
        hash.update(draw.tick.to_le_bytes());
        hash.update([draw.light as u8, draw.cast_shadow]);
        if let Some((dynamic, materials)) = draw.dynamic {
            hash.update(dynamic);
            hash.update(materials);
        }
        Shot {
            key: hash.finalize(),
            draw,
            view,
            size,
        }
    }

    pub(super) fn paint(
        &mut self,
        render: &mut TerrainRender,
        ui: &egui::Ui,
        rect: egui::Rect,
        view: View,
        project: &Path,
    ) -> bool {
        if !ui.is_rect_visible(rect) || !rect.is_positive() || view.validate().is_err() {
            return false;
        }
        if self.project != project {
            self.project = project.to_owned();
            self.textures.clear();
            self.disk_misses.clear();
            self.pending = None;
        }
        let ctx = ui.ctx();
        let frame = ctx.cumulative_frame_nr();
        if self.frame != Some(frame) {
            self.frame = Some(frame);
            self.advance(render, ctx);
        }
        let shot = self.shot(view, render.draw_key());
        if let Some(position) = self.textures.iter().position(|(key, _)| *key == shot.key) {
            let entry = self.textures.remove(position).unwrap();
            if let Some(texture) = &entry.1 {
                ui.painter().image(
                    texture.id(),
                    rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                    egui::Color32::WHITE,
                );
            }
            let painted = entry.1.is_some();
            self.textures.push_back(entry);
            return painted;
        }
        if self.pending.is_none() {
            self.pending = Some(self.request(render, ctx, shot));
        }
        false
    }

    fn request(&mut self, render: &mut TerrainRender, ctx: &egui::Context, shot: Shot) -> Pending {
        if let Some(position) = self.disk_misses.iter().position(|key| *key == shot.key) {
            self.disk_misses.remove(position);
            return render_still(render, ctx, shot);
        }
        if self.disk.is_none() {
            self.disk = start_disk();
        }
        let (reply, result) = mpsc::sync_channel(1);
        if self.disk.as_ref().is_some_and(|disk| {
            disk.try_send(Disk::Read(self.project.clone(), shot, reply, ctx.clone()))
                .is_ok()
        }) {
            return Pending::Disk(shot, result);
        }
        render_still(render, ctx, shot)
    }

    fn advance(&mut self, render: &mut TerrainRender, ctx: &egui::Context) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        match pending {
            Pending::Disk(shot, result) => match result.try_recv() {
                Ok(Some(pixels)) => self.cache(ctx, shot, Some(pixels)),
                Ok(None) | Err(TryRecvError::Disconnected) => {
                    // The disk reply may arrive while another instant is staged.
                    if shot.draw == render.draw_key() {
                        self.pending = Some(render_still(render, ctx, shot));
                    } else {
                        if self.disk_misses.len() == MAX_TEXTURES {
                            self.disk_misses.pop_front();
                        }
                        self.disk_misses.push_back(shot.key);
                    }
                }
                Err(TryRecvError::Empty) => self.pending = Some(Pending::Disk(shot, result)),
            },
            Pending::Gpu(shot, buffer, result) => {
                let polled = render.state.device.poll(w::PollType::Poll);
                match result.try_recv() {
                    Ok(true) => {
                        let pixels = unpack(shot.size, &buffer);
                        if let Some((disk, pixels)) = self.disk.as_ref().zip(pixels.as_ref()) {
                            let _ = disk.try_send(Disk::Write(
                                self.project.clone(),
                                shot,
                                pixels.clone(),
                            ));
                        }
                        self.cache(ctx, shot, pixels);
                    }
                    Err(TryRecvError::Empty) if polled.is_ok() => {
                        self.pending = Some(Pending::Gpu(shot, buffer, result));
                        ctx.request_repaint_after(Duration::from_millis(16));
                    }
                    _ => self.cache(ctx, shot, None),
                }
            }
        }
    }

    fn cache(&mut self, ctx: &egui::Context, shot: Shot, pixels: Option<Vec<u8>>) {
        let texture = pixels.map(|pixels| {
            let image =
                egui::ColorImage::from_rgba_unmultiplied(shot.size.map(|n| n as usize), &pixels);
            ctx.load_texture("Storyboard still", image, egui::TextureOptions::LINEAR)
        });
        if self.textures.len() == MAX_TEXTURES {
            self.textures.pop_front();
        }
        self.textures.push_back((shot.key, texture));
    }
}

fn row_stride(width: u32) -> u32 {
    let align = w::COPY_BYTES_PER_ROW_ALIGNMENT;
    (width * 4).div_ceil(align) * align
}

fn render_still(render: &mut TerrainRender, ctx: &egui::Context, shot: Shot) -> Pending {
    let (buffer, result) = readback(render, ctx, shot.view, shot.size, false);
    Pending::Gpu(shot, buffer, result)
}

pub(super) fn readback(
    render: &mut TerrainRender,
    ctx: &egui::Context,
    view: View,
    size: [u32; 2],
    identify: bool,
) -> (w::Buffer, Receiver<bool>) {
    let s = &render.state;
    let surface = Surface::new(s, size, &render.layout, w::TextureUsages::COPY_SRC);
    let mut encoder = s.device.create_command_encoder(&Default::default());
    render.draw(&mut encoder, &surface, view, identify);
    read_texture(&render.state, ctx, &surface.color, size, encoder)
}

pub(super) fn read_texture(
    s: &eframe::egui_wgpu::RenderState,
    ctx: &egui::Context,
    texture: &w::Texture,
    size: [u32; 2],
    mut encoder: w::CommandEncoder,
) -> (w::Buffer, Receiver<bool>) {
    let [width, height] = size;
    let stride = row_stride(width);
    let buffer = s.device.create_buffer(&w::BufferDescriptor {
        label: Some("Storyboard readback"),
        size: u64::from(stride * height),
        usage: w::BufferUsages::COPY_DST | w::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        w::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: w::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: Some(height),
            },
        },
        w::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    let (reply, result) = mpsc::sync_channel(1);
    let repaint = ctx.clone();
    encoder.map_buffer_on_submit(&buffer, w::MapMode::Read, .., move |status| {
        let _ = reply.try_send(status.is_ok());
        repaint.request_repaint();
    });
    s.queue.submit([encoder.finish()]);
    ctx.request_repaint_after(Duration::from_millis(16));
    (buffer, result)
}

pub(super) fn unpack([width, height]: [u32; 2], buffer: &w::Buffer) -> Option<Vec<u8>> {
    let bytes = buffer.slice(..).get_mapped_range().ok()?;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for row in bytes.chunks_exact(row_stride(width) as usize) {
        pixels.extend_from_slice(&row[..(width * 4) as usize]);
    }
    drop(bytes);
    buffer.unmap();
    Some(pixels)
}

enum Disk {
    Read(PathBuf, Shot, SyncSender<Option<Vec<u8>>>, egui::Context),
    Write(PathBuf, Shot, Vec<u8>),
}

fn start_disk() -> Option<SyncSender<Disk>> {
    let (send, receive) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name("storyboard-stills".into())
        .spawn(move || {
            while let Ok(task) = receive.recv() {
                match task {
                    Disk::Read(root, shot, reply, ctx) => {
                        let _ = reply.try_send(read_png(&root, shot));
                        ctx.request_repaint();
                    }
                    Disk::Write(root, shot, pixels) => {
                        let _ = write_png(&root, shot, &pixels);
                    }
                }
            }
        })
        .ok()?;
    Some(send)
}

fn cache_dir(root: &Path, create: bool) -> Option<PathBuf> {
    if !real_dir(root) || canonical(root).ok().as_deref() != Some(root) {
        return None;
    }
    let dir = root.join("storyboard-stills");
    if create {
        match fs::create_dir(&dir) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(_) => return None,
        }
    }
    if real_dir(&dir) && canonical(&dir).ok().as_ref() == Some(&dir) {
        Some(dir)
    } else {
        None
    }
}

// 256 slots bound disk use. The full key inside the PNG distinguishes colliding slots.
fn slot(dir: &Path, key: Key) -> PathBuf {
    dir.join(format!("{:02x}.png", key[0]))
}

fn ordinary(path: &Path, meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    meta.is_file() && canonical(path).ok().as_deref() == Some(path)
}

fn read_png(root: &Path, shot: Shot) -> Option<Vec<u8>> {
    let path = slot(&cache_dir(root, false)?, shot.key);
    let meta = fs::symlink_metadata(&path).ok()?;
    if meta.len() > MAX_PNG || !ordinary(&path, &meta) {
        return None;
    }
    let file = File::open(path).ok()?;
    let mut reader = png::Decoder::new_with_limits(
        BufReader::new(file.take(MAX_PNG)),
        png::Limits {
            bytes: MAX_PNG as usize,
        },
    )
    .read_info()
    .ok()?;
    let info = reader.info();
    let key = format!("{:x}", shot.key);
    if [info.width, info.height] != shot.size
        || info.color_type != png::ColorType::Rgba
        || info.bit_depth != png::BitDepth::Eight
        || !info
            .uncompressed_latin1_text
            .iter()
            .any(|text| text.keyword == KEYWORD && text.text == key)
    {
        return None;
    }
    let mut pixels = vec![0; reader.output_buffer_size()?];
    reader.next_frame(&mut pixels).ok()?;
    reader.finish().ok()?;
    Some(pixels)
}

fn local_entry(path: &Path) -> Option<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) if ordinary(path, &meta) => Some(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Some(false),
        _ => None,
    }
}

fn write_png(root: &Path, shot: Shot, pixels: &[u8]) -> Option<()> {
    let dir = cache_dir(root, true)?;
    let lock = dir.join("writer.lock");
    let guard = if local_entry(&lock)? {
        File::options().read(true).write(true).open(&lock).ok()?
    } else {
        File::create_new(&lock).ok()?
    };
    // A single temporary path bounds leftovers even after process interruption.
    guard.try_lock().ok()?;
    let path = slot(&dir, shot.key);
    local_entry(&path)?;
    let temp = dir.join("pending.tmp");
    if local_entry(&temp)? {
        fs::remove_file(&temp).ok()?;
    }
    let file = File::create_new(&temp).ok()?;
    let mut encoder = png::Encoder::new(file, shot.size[0], shot.size[1]);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    encoder
        .add_text_chunk(KEYWORD.into(), format!("{:x}", shot.key))
        .ok()?;
    let written = encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(pixels)?;
            writer.finish()
        })
        .is_ok();
    if written && cache_dir(root, false).as_ref() == Some(&dir) && fs::rename(&temp, path).is_ok() {
        return Some(());
    }
    if cache_dir(root, false).as_ref() == Some(&dir) {
        let _ = fs::remove_file(temp);
    }
    None
}
