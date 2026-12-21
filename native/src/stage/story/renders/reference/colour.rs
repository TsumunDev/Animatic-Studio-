//! Record source encoding without expanding arbitrary ICC profiles.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Media {
    size: [u32; 2],
    depth: u8,
    mode: u8,
    alpha: bool,
    srgb: bool,
    gamma: Option<u32>,
    embedded: bool,
    profile: Hash,
}

impl Media {
    pub(super) fn read(bytes: &[u8]) -> Result<Self, String> {
        let mut input = bytes.get(8..).ok_or(INVALID_PNG)?;
        let mut media = Self {
            size: [0, 0],
            depth: 0,
            mode: 0,
            alpha: false,
            srgb: false,
            gamma: None,
            embedded: false,
            profile: [0; 32],
        };
        let mut hash = Sha256::new();
        // Inspect the original header before conversion to eight-bit monitor pixels.
        for _ in 0..4096 {
            let header = input.get(..8).ok_or(INVALID_PNG)?;
            let n = u32::from_be_bytes(header[..4].try_into().unwrap()) as usize;
            let data = input.get(8..8 + n).ok_or(INVALID_PNG)?;
            match &header[4..] {
                b"IHDR" if n == 13 => {
                    media.size = [
                        u32::from_be_bytes(data[..4].try_into().unwrap()),
                        u32::from_be_bytes(data[4..8].try_into().unwrap()),
                    ];
                    media.depth = data[8];
                    media.mode = data[9];
                    media.alpha = matches!(media.mode, 4 | 6);
                }
                b"IDAT" if !media.size.contains(&0) => {
                    media.profile = hash.finalize().into();
                    return Ok(media);
                }
                b"tRNS" => media.alpha = true,
                b"sRGB" | b"cHRM" | b"iCCP" | b"gAMA" | b"cICP" | b"mDCv" | b"cLLi" => {
                    hash.update(header);
                    hash.update(data);
                    match &header[4..] {
                        b"sRGB" => media.srgb = true,
                        b"gAMA" if n == 4 => {
                            media.gamma = Some(u32::from_be_bytes(data.try_into().unwrap()))
                        }
                        b"iCCP" | b"cICP" | b"mDCv" | b"cLLi" => media.embedded = true,
                        _ => {}
                    }
                }
                _ => {}
            }
            input = input.get(12 + n..).ok_or(INVALID_PNG)?;
        }
        Err(INVALID_PNG.into())
    }

    pub(super) fn label(self) -> String {
        let mode = match self.mode {
            0 | 4 => "Gris",
            3 => "Palette",
            _ => "RVB",
        };
        let alpha = if self.alpha { "alpha droit" } else { "opaque" };
        let colour = if self.embedded {
            "profil intégré non converti · aperçu sRGB".to_owned()
        } else if self.srgb {
            "sRGB".into()
        } else if let Some(g) = self.gamma {
            format!("gamma {:.5} · aperçu sRGB", g as f64 / 100000.)
        } else {
            "sRGB présumé".into()
        };
        format!(
            "{} × {} · {mode} {} bits · {alpha} · {colour}",
            self.size[0], self.size[1], self.depth
        )
    }
}
