//! Index the immutable source buffer without building a JSON tree for every clip.
use super::*;
use eframe::egui;
use serde::de::{Error, SeqAccess, Visitor};
use serde_json::value::RawValue;
use std::ops::Range;

const MAX_CATALOG: usize = 256;
const MAX_NORMALIZED_INPUT: usize = 8 * 1024 * 1024;

#[derive(Deserialize)]
struct Header {
    name: String,
    #[serde(default)]
    length: Option<f32>,
}

#[derive(Deserialize)]
struct Index<'a> {
    #[serde(default, borrow, deserialize_with = "entries")]
    animations: Vec<&'a RawValue>,
}

fn entries<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<&'de RawValue>, D::Error> {
    struct Entries;
    impl<'de> Visitor<'de> for Entries {
        type Value = Vec<&'de RawValue>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a bounded list of Blockbench clips")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut rows = Vec::new();
            while let Some(row) = seq.next_element()? {
                if rows.len() == MAX_CATALOG {
                    return Err(A::Error::custom("too many clips"));
                }
                rows.push(row);
            }
            Ok(rows)
        }
    }
    d.deserialize_seq(Entries)
}

pub(in crate::stage::performance) struct Catalog {
    name: String,
    path: Option<std::path::PathBuf>,
    bytes: Vec<u8>,
    rows: Vec<(Header, Range<usize>)>,
    base_size: usize,
    query: String,
    all_error: Option<String>,
    pub(in crate::stage::performance) preview: Option<Turntable>,
}

impl Catalog {
    pub(in crate::stage::performance) fn digest(&self) -> [u8; 32] {
        use sha2::{Digest, Sha256};
        Sha256::digest(&self.bytes).into()
    }
    pub(in crate::stage::performance) fn names(&self) -> Vec<String> {
        self.rows.iter().map(|(h, _)| h.name.clone()).collect()
    }

    pub(in crate::stage::performance) fn open(path: &Path) -> Result<Self, String> {
        let (name, bytes) = source::read(path)?;
        let mut catalog = Self::from_bytes(name, bytes)?;
        catalog.path = Some(path.to_owned());
        Ok(catalog)
    }

    pub(in crate::stage::performance) fn verify(&self) -> Result<(), String> {
        if let Some(path) = &self.path
            && source::read(path)?.1 != self.bytes
        {
            return Err("Le fichier a changé depuis l’aperçu. Rouvre la source.".into());
        }
        Ok(())
    }

    pub(super) fn from_bytes(name: &str, bytes: Vec<u8>) -> Result<Self, String> {
        if bytes.len() as u64 > source::MAX_FILE || !valid_name(name) {
            return Err(INVALID.into());
        }
        let index: Index<'_> = serde_json::from_slice(&bytes).map_err(|e| {
            format!(
                "Catalogue Blockbench illisible à la ligne {} ou plus de {MAX_CATALOG} animations.",
                e.line()
            )
        })?;
        let mut rows = Vec::new();
        let mut names = BTreeSet::new();
        let mut base_size = bytes.len();
        for entry in index.animations {
            let raw = entry.get();
            let header: Header = serde_json::from_str(raw).map_err(|_| INVALID)?;
            if !valid_name(&header.name)
                || header.name == NEUTRAL
                || !names.insert(header.name.clone())
            {
                return Err("Nom d’animation invalide, réservé ou en double.".into());
            }
            // Borrowed RawValue spans refer to the original slice, including escaped strings.
            let start = raw.as_ptr().addr() - bytes.as_ptr().addr();
            rows.push((header, start..start + raw.len()));
            base_size -= raw.len();
        }
        if base_size > MAX_NORMALIZED_INPUT {
            return Err("Modèle hors animations supérieur à 8 Mio.".into());
        }
        Ok(Self {
            name: name.into(),
            path: None,
            bytes,
            rows,
            base_size,
            query: String::new(),
            all_error: None,
            preview: None,
        })
    }

    pub(in crate::stage::performance) fn import(
        &self,
        choice: Option<usize>,
    ) -> Result<Asset, String> {
        let rows = match choice {
            Some(i) => std::slice::from_ref(self.rows.get(i).ok_or(INVALID)?),
            None => self.rows.as_slice(),
        };
        self.normalize(&rows.iter().map(|(_, range)| range).collect::<Vec<_>>())
    }

    // Keep the existing project-local subset, even when the file contains hundreds of clips.
    pub(super) fn for_actor(&self, current: &Asset) -> Result<(Asset, usize), String> {
        let ranges: Vec<_> = current
            .animations
            .iter()
            .filter_map(|clip| {
                self.rows
                    .iter()
                    .find(|(header, _)| header.name == clip.name)
                    .map(|(_, range)| range)
            })
            .collect();
        let skipped = self.rows.len() - ranges.len();
        Ok((self.normalize(&ranges)?, skipped))
    }

    fn normalize(&self, ranges: &[&Range<usize>]) -> Result<Asset, String> {
        if ranges.len() > MAX_CLIPS
            || self.base_size + ranges.iter().map(|r| r.len()).sum::<usize>() > MAX_NORMALIZED_INPUT
        {
            return Err("Choisis un seul clip. Limite de 16 clips et 8 Mio pour le modèle avec la sélection.".into());
        }
        let selected = ranges
            .iter()
            .map(|&range| serde_json::from_slice(&self.bytes[range.clone()]).map_err(|_| INVALID))
            .collect::<Result<Vec<_>, _>>()?;
        source::normalize(&self.name, &self.bytes, &selected)
    }

    pub(in crate::stage::performance) fn neutral(&self) -> Result<Asset, String> {
        source::normalize(&self.name, &self.bytes, &[])
    }

    fn all_limit(&self) -> Option<String> {
        if self.rows.len() > MAX_CLIPS {
            Some(format!(
                "{} clips dépassent la limite de {MAX_CLIPS}.",
                self.rows.len()
            ))
        } else if self.bytes.len() > MAX_NORMALIZED_INPUT {
            Some("Le modèle avec tous ses clips dépasse 8 Mio.".into())
        } else {
            self.all_error.clone()
        }
    }

    pub(in crate::stage::performance) fn panel(
        &mut self,
        ui: &mut egui::Ui,
        positioned: bool,
    ) -> Option<Result<Option<Asset>, String>> {
        let mut action = None;
        ui.group(|ui| {
            ui.label(format!("{} · {} animations", self.name, self.rows.len()));
            if let Some(preview) = &mut self.preview {
                preview.panel(ui);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(positioned, egui::Button::new("Placer ce modèle"))
                        .on_disabled_hover_text("Choisis un point au sol dans la vue libre.")
                        .clicked()
                    {
                        action = Some(Ok(Some(preview.asset().clone())));
                    }
                    if ui.button("Annuler").clicked() {
                        action = Some(Ok(None));
                    }
                });
                if ui.button("Changer la sélection").clicked() {
                    self.preview = None;
                }
                return;
            }
            ui.weak(format!(
                "Choisis un clip ou la pose neutre. Limite de {MAX_KEYS} clés au total."
            ));
            let limit = self.all_limit();
            if let Some(reason) = &limit {
                ui.weak(format!("Import complet indisponible. {reason}"));
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Neutre · sans animation").clicked() {
                    action = Some(self.neutral().map(Some));
                }
                if ui
                    .add_enabled(limit.is_none(), egui::Button::new("Tout importer"))
                    .clicked()
                {
                    let result = self.import(None);
                    self.all_error = result.as_ref().err().cloned();
                    action = Some(result.map(Some));
                }
                if ui.button("Fermer").clicked() {
                    action = Some(Ok(None));
                }
            });
            ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Rechercher un clip")
                    .char_limit(63),
            );
            let query = self.query.to_lowercase();
            egui::ScrollArea::vertical()
                .id_salt("blockbench-choices")
                .max_height(145.)
                .show(ui, |ui| {
                    let mut found = false;
                    for (i, (header, _)) in self.rows.iter().enumerate() {
                        if header.name.to_lowercase().contains(&query) {
                            found = true;
                            let mut label = header.name.clone();
                            if let Some(duration) =
                                header.length.filter(|t| *t > 0. && *t <= MAX_SECONDS)
                            {
                                label.push_str(&format!(" · {duration:.2} s"));
                            }
                            if ui.button(label).clicked() {
                                action = Some(self.import(Some(i)).map(Some));
                            }
                        }
                    }
                    if !found {
                        ui.weak("Aucun clip correspondant.");
                    }
                });
        });
        match action {
            Some(Ok(Some(asset))) if self.preview.is_none() => {
                self.preview = Some(Turntable::new(asset));
                None
            }
            other => other,
        }
    }

    #[cfg(test)]
    pub(in crate::stage::performance) fn find(&self, name: &str) -> Option<usize> {
        self.rows.iter().position(|(header, _)| header.name == name)
    }
}
