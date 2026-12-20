//! Decode small embedded PNGs. Paths and URLs in the source are inert.
use super::{INVALID, Resolution};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::io::Cursor;

pub(super) const MAX_IMAGES: usize = 8;
const MAX_SIDE: u32 = 512;
const MAX_RGBA: usize = MAX_SIDE as usize * MAX_SIDE as usize * 4;
const MAX_TOTAL: usize = 2 * MAX_RGBA;
const BAD_IMAGE: &str = "Texture Blockbench invalide. PNG intégré de 512 × 512 pixels au maximum.";
pub(super) const EMBED_PNG: &str =
    "Enregistre les textures en PNG dans le fichier Blockbench avant de l’importer.";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage::performance) struct Image {
    pub width: u32,
    pub height: u32,
    #[serde(serialize_with = "encode", deserialize_with = "decode")]
    pub rgba: Vec<u8>,
}

impl Image {
    fn from_png(bytes: &[u8]) -> Result<Self, String> {
        let limits = png::Limits {
            bytes: 4 * MAX_RGBA,
        };
        let mut decoder = png::Decoder::new_with_limits(Cursor::new(bytes), limits);
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let header = decoder.read_header_info().map_err(|_| BAD_IMAGE)?;
        if !valid_dims(header.width, header.height) || header.animation_control.is_some() {
            return Err(BAD_IMAGE.into());
        }
        let mut reader = decoder.read_info().map_err(|_| BAD_IMAGE)?;
        if reader.info().animation_control.is_some() {
            return Err(BAD_IMAGE.into());
        }
        let mut output = vec![
            0;
            reader
                .output_buffer_size()
                .filter(|n| *n <= MAX_RGBA)
                .ok_or(BAD_IMAGE)?
        ];
        let info = reader.next_frame(&mut output).map_err(|_| BAD_IMAGE)?;
        let bytes = &output[..info.buffer_size()];
        let rgba = match info.color_type {
            png::ColorType::Rgba => bytes.to_vec(),
            png::ColorType::Rgb => bytes
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[1], p[2], 255])
                .collect(),
            png::ColorType::Grayscale => bytes.iter().flat_map(|p| [*p, *p, *p, 255]).collect(),
            png::ColorType::GrayscaleAlpha => bytes
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[0], p[0], p[1]])
                .collect(),
            png::ColorType::Indexed => return Err(BAD_IMAGE.into()),
        };
        let image = Self {
            width: info.width,
            height: info.height,
            rgba,
        };
        if !image.valid() {
            return Err(BAD_IMAGE.into());
        }
        Ok(image)
    }

    fn valid(&self) -> bool {
        valid_dims(self.width, self.height)
            && self.rgba.len() == self.width as usize * self.height as usize * 4
    }
}

pub(super) fn validate(images: &[Image]) -> bool {
    images.len() <= MAX_IMAGES
        && images.iter().all(Image::valid)
        && images.iter().map(|im| im.rgba.len()).sum::<usize>() <= MAX_TOTAL
}

/// Maps referenced source slots to their decoded snapshot images.
pub(super) struct Images<'a> {
    source: &'a [serde_json::Value],
    offsets: Vec<Option<(usize, Resolution)>>,
    rgba_bytes: usize,
    pub(super) resolved: Vec<Image>,
}
impl<'a> Images<'a> {
    pub(super) fn new(source: &'a [serde_json::Value]) -> Result<Self, String> {
        if source.len() > MAX_IMAGES {
            return Err(INVALID.into());
        }
        Ok(Self {
            source,
            offsets: vec![None; source.len()],
            resolved: Vec::new(),
            rgba_bytes: 0,
        })
    }

    pub(super) fn implicit_source(&self) -> bool {
        matches!(self.source, [texture] if texture.is_object())
    }

    pub(super) fn is_empty(&self) -> bool {
        self.source.is_empty()
    }

    pub(super) fn get(
        &mut self,
        slot: usize,
        resolution: Resolution,
    ) -> Result<(usize, Resolution), String> {
        let cached = self.offsets.get_mut(slot).ok_or(INVALID)?;
        if let Some(texture) = *cached {
            return Ok(texture);
        }
        let texture = &self.source[slot];
        let source = texture["source"]
            .as_str()
            .and_then(|value| value.strip_prefix("data:image/png;base64,"))
            .ok_or(EMBED_PNG)?;
        if source.len() > MAX_RGBA.div_ceil(3) * 4 {
            return Err(BAD_IMAGE.into());
        }
        let bytes = STANDARD.decode(source).map_err(|_| BAD_IMAGE)?;
        let image = Image::from_png(&bytes)?;
        self.rgba_bytes += image.rgba.len();
        if self.rgba_bytes > MAX_TOTAL {
            return Err("Les textures intégrées dépassent le budget d’un modèle.".into());
        }
        let size = Resolution {
            width: field(texture, "uv_width", resolution.width)?,
            height: field(texture, "uv_height", resolution.height)?,
        };
        let texture = (self.resolved.len(), size);
        *cached = Some(texture);
        self.resolved.push(image);
        Ok(texture)
    }
}

fn field(value: &serde_json::Value, field: &str, fallback: u32) -> Result<u32, String> {
    match value.get(field) {
        Some(value) => value
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| (1..=4096).contains(n))
            .ok_or_else(|| INVALID.into()),
        None => Ok(fallback),
    }
}

fn valid_dims(width: u32, height: u32) -> bool {
    (1..=MAX_SIDE).contains(&width) && (1..=MAX_SIDE).contains(&height)
}

fn encode<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&STANDARD.encode(bytes))
}

fn decode<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
    use serde::de::Error as _;
    let encoded = <std::borrow::Cow<'_, str>>::deserialize(deserializer)?;
    if encoded.len() > MAX_RGBA.div_ceil(3) * 4 {
        return Err(D::Error::custom(BAD_IMAGE));
    }
    let bytes = STANDARD
        .decode(encoded.as_bytes())
        .map_err(D::Error::custom)?;
    if bytes.len() > MAX_RGBA {
        return Err(D::Error::custom(BAD_IMAGE));
    }
    Ok(bytes)
}
