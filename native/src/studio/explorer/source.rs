use super::{FileKey, document::Document, video::Movie};
use crate::{project::canonical, stage};
use animatic_studio_engine::inventory::real_dir;
use eframe::egui;
use std::{
    fs::{self, File, Metadata},
    io::Read,
    path::{Path, PathBuf},
};

const MAX_CHILDREN: usize = 4096;
const MAX_PNG_BYTES: u64 = 32 * 1024 * 1024;
const MAX_WAV_BYTES: u64 = 640 * 1024;
const DOCUMENT_BYTES: u64 = 256 * 1024;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Png,
    Photo,
    Markdown,
    Video,
    Wav,
    Model,
    Other,
}
impl Kind {
    pub(super) fn of(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "png" => Self::Png,
            "jpg" | "jpeg" | "webp" | "gif" | "bmp" => Self::Photo,
            "md" | "markdown" | "mdown" => Self::Markdown,
            "mp4" | "m4v" | "mov" => Self::Video,
            "wav" => Self::Wav,
            "bbmodel" => Self::Model,
            _ => Self::Other,
        }
    }
}

pub(super) struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub folder: bool,
}
pub(super) struct Listing {
    pub entries: Vec<Entry>,
    pub limited: bool,
}

fn normal(meta: &Metadata) -> bool {
    if meta.is_symlink() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    meta.is_file() || meta.is_dir()
}

pub(super) fn directory(path: &Path) -> Result<(), String> {
    if !stage::local_resource_path(path)
        || !path.ancestors().all(real_dir)
        || canonical(path).as_deref() != Ok(path)
    {
        return Err("Dossier inaccessible ou déplacé.".into());
    }
    Ok(())
}

pub(super) fn scan(root: &Path, path: &Path) -> Result<Listing, String> {
    if !path.starts_with(root) {
        return Err("Dossier hors de l’espace ouvert.".into());
    }
    directory(path)?;
    let mut entries = Vec::new();
    let mut limited = false;
    for (index, entry) in fs::read_dir(path)
        .map_err(|_| "Dossier illisible.")?
        .enumerate()
    {
        if index == MAX_CHILDREN {
            limited = true;
            break;
        }
        let Ok(entry) = entry else { continue };
        let item = entry.path();
        if let Ok(meta) = item.symlink_metadata()
            && normal(&meta)
            && stage::local_resource_path(&item)
        {
            entries.push(Entry {
                name: entry.file_name().to_string_lossy().into_owned(),
                path: item,
                folder: meta.is_dir(),
            });
        }
    }
    entries.sort_by(|a, b| b.folder.cmp(&a.folder).then_with(|| a.path.cmp(&b.path)));
    Ok(Listing { entries, limited })
}

pub(super) fn check(key: &FileKey) -> Result<Metadata, String> {
    if !super::relative(&key.path) {
        return Err("Chemin hors du dossier ouvert.".into());
    }
    let path = key.full();
    let parent = path.parent().ok_or("Chemin incomplet.")?;
    directory(parent)?;
    path.symlink_metadata()
        .ok()
        .filter(|m| m.is_file() && normal(m))
        .filter(|_| stage::local_resource_path(&path) && canonical(&path).as_ref() == Ok(&path))
        .ok_or_else(|| "Fichier absent, inaccessible ou déplacé.".into())
}

pub(super) fn reveal(key: &FileKey) -> Result<(), String> {
    check(key)?;
    stage::reveal_resource(&key.full())
}

fn bounded(key: &FileKey, before: Metadata, max: u64) -> Result<Vec<u8>, String> {
    if !(1..=max).contains(&before.len()) {
        return Err("Taille hors limite pour l’aperçu.".into());
    }
    read_prefix(key, before, max)
}

fn read_prefix(key: &FileKey, before: Metadata, max: u64) -> Result<Vec<u8>, String> {
    let mut opts = File::options();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.custom_flags(0x0020_0000);
    }
    let file = opts.open(key.full()).map_err(|_| "Lecture impossible.")?;
    let stamp = before.modified().map_err(|_| "Fichier inaccessible.")?;
    let same = |m: Metadata| {
        m.is_file() && normal(&m) && m.len() == before.len() && m.modified().ok() == Some(stamp)
    };
    if !file.metadata().is_ok_and(same) {
        return Err("Fichier modifié pendant la lecture.".into());
    }
    let mut bytes = Vec::new();
    (&file)
        .take(max)
        .read_to_end(&mut bytes)
        .map_err(|_| "Lecture impossible.")?;
    if bytes.len() as u64 != before.len().min(max)
        || !file.metadata().is_ok_and(same)
        || !check(key).is_ok_and(same)
    {
        return Err("Fichier modifié pendant la lecture.".into());
    }
    Ok(bytes)
}

pub(super) enum Preview {
    Image(egui::ColorImage, egui::Vec2),
    Audio(Vec<u8>, f32),
    Model(Box<stage::ResourceModel>),
    Document(Document),
    Video(Movie),
    Details { size: u64, prefix: String },
}

pub(super) fn load(key: &FileKey) -> Result<Preview, String> {
    let meta = check(key)?;
    match Kind::of(&key.path) {
        Kind::Png => {
            let (image, size) = stage::resource_png(&bounded(key, meta, MAX_PNG_BYTES)?)?;
            Ok(Preview::Image(image, size))
        }
        Kind::Photo => photo(&key.path, bounded(key, meta, MAX_PNG_BYTES)?),
        Kind::Video => Movie::open(key.clone()).map(Preview::Video),
        Kind::Markdown | Kind::Other => {
            let size = meta.len();
            let prefix = read_prefix(key, meta, DOCUMENT_BYTES)?;
            let markdown = Kind::of(&key.path) == Kind::Markdown;
            if let Some(doc) = Document::read(&prefix, markdown, size > DOCUMENT_BYTES) {
                Ok(Preview::Document(doc))
            } else if markdown {
                Err("Encodage Markdown illisible. Utilise UTF-8 ou UTF-16 avec BOM.".into())
            } else {
                Ok(Preview::Details {
                    size,
                    prefix: hex_prefix(&prefix),
                })
            }
        }
        Kind::Wav => {
            let (wave, duration) = stage::resource_wave(&bounded(key, meta, MAX_WAV_BYTES)?)?;
            Ok(Preview::Audio(wave, duration))
        }
        Kind::Model => {
            stage::ResourceModel::open(&key.full()).map(|model| Preview::Model(Box::new(model)))
        }
    }
}

fn photo(path: &Path, bytes: Vec<u8>) -> Result<Preview, String> {
    use image::{ImageFormat, ImageReader, Limits};
    let format = ImageFormat::from_path(path).map_err(|_| "Format d’image non reconnu.")?;
    let mut reader = ImageReader::with_format(std::io::Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let source = reader
        .decode()
        .map_err(|_| "Image invalide ou trop grande.")?;
    let size = egui::vec2(source.width() as f32, source.height() as f32);
    let thumb = source.thumbnail(1280, 1280).to_rgba8();
    let data = egui::ColorImage::from_rgba_unmultiplied(
        [thumb.width() as usize, thumb.height() as usize],
        thumb.as_raw(),
    );
    Ok(Preview::Image(data, size))
}

fn hex_prefix(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut view = String::new();
    for (n, line) in bytes[..bytes.len().min(512)].chunks(16).enumerate() {
        let _ = write!(view, "{:04X}  ", n * 16);
        for b in line {
            let _ = write!(view, "{b:02X} ");
        }
        view.push('\n');
    }
    view
}
