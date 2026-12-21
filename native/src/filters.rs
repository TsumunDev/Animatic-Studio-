//! Desktop edits, validated by the same grammar as the exporter.
use animatic_studio_engine::rules::{GROUPS, Rules};
use eframe::egui;

#[derive(Default, Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Filters {
    groups: [bool; 16],
    exceptions: String,
    drop: String,
    only: String,
    split: String,
    pub(crate) boxes: Vec<[i32; 6]>,
    pub origin: Option<[i32; 3]>,
    pub(crate) air: bool,
    pub(crate) inside: bool,
    pub(crate) hide: bool,
    pub(crate) fill: bool,
    pub(crate) individual: bool,
    keep_faces: bool,
}
impl Filters {
    /// Restore compact rule strings only after validating their grammar.
    pub(crate) fn restore(origin: [i32; 3], raw: Option<&str>) -> Result<Self, String> {
        let mut f = Self {
            origin: Some(origin),
            ..Default::default()
        };
        if let Some(raw) = raw {
            let rules = Rules::parse(raw)?;
            rules.validate_target(true)?;
            f.air = rules.air;
            f.inside = rules.inside;
            f.hide = rules.hide;
            f.fill = rules.fill;
            f.individual = rules.individual;
            f.keep_faces = rules.keep_faces;
            for (key, value) in raw.split(';').filter_map(|s| s.split_once(':')) {
                match key {
                    "groups" => {
                        for id in value.split(',') {
                            let index = GROUPS
                                .iter()
                                .position(|(g, _)| *g == id)
                                .ok_or("Famille inconnue.")?;
                            f.groups[index] = true;
                        }
                    }
                    "except" => f.exceptions = value.into(),
                    "drop" => f.drop = value.into(),
                    "only" => f.only = value.into(),
                    "split" => f.split = value.into(),
                    "box" => f.boxes.push(
                        value
                            .split(',')
                            .map(str::parse)
                            .collect::<Result<Vec<i32>, _>>()
                            .map_err(|_| "Volume invalide.")?
                            .try_into()
                            .map_err(|_| "Volume incomplet.")?,
                    ),
                    _ => return Err("Filtre inconnu.".into()),
                }
            }
        }
        f.encode(true)?;
        Ok(f)
    }

    pub(crate) fn changes_geometry(&self) -> bool {
        self.groups.iter().any(|&v| v)
            || !self.drop.is_empty()
            || !self.only.is_empty()
            || !self.split.is_empty()
            || !self.boxes.is_empty()
            || self.hide
            || self.fill
            || self.individual
            || self.keep_faces
    }

    pub fn toggle_sector(
        &mut self,
        bounds: [i32; 4],
        side: i32,
        (tx, tz): (i32, i32),
    ) -> Result<(), String> {
        if self.inside {
            return Err("Désactive le mode intérieur avant d’exclure des secteurs.".into());
        }
        let x = bounds[0] + tx * side;
        let z = bounds[1] + tz * side;
        let b = [
            x * 16,
            -2048,
            z * 16,
            (x + side).min(bounds[2] + 1) * 16 - 1,
            2047,
            (z + side).min(bounds[3] + 1) * 16 - 1,
        ];
        if let Some(i) = self.boxes.iter().position(|v| *v == b) {
            self.boxes.remove(i);
            if self.boxes.is_empty() {
                self.clear_regions();
            }
        } else if self.boxes.len() >= 16 {
            return Err("Maximum de 16 volumes atteint.".into());
        } else {
            self.boxes.push(b);
        }
        Ok(())
    }

    pub fn clear_regions(&mut self) {
        self.boxes.clear();
        self.air = false;
        self.inside = false;
    }

    pub fn encode(&self, textured: bool) -> Result<Option<String>, String> {
        if let Some([x, y, z]) = self.origin
            && (!(-30_000_000..30_000_000).contains(&x)
                || !(-30_000_000..30_000_000).contains(&z)
                || !(-2048..2048).contains(&y))
        {
            return Err("Origine XYZ hors limites.".into());
        }
        let mut flags = Vec::new();
        let groups: Vec<_> = GROUPS
            .iter()
            .zip(self.groups)
            .filter_map(|((key, _), on)| on.then_some(*key))
            .collect();
        if !groups.is_empty() {
            flags.push(format!("groups:{}", groups.join(",")));
        }
        for (key, value) in [
            ("except", &self.exceptions),
            ("only", &self.only),
            ("drop", &self.drop),
            ("split", &self.split),
        ] {
            if value.contains(';') {
                return Err("Sépare les blocs par des espaces ou des virgules.".into());
            }
            let ids: Vec<_> = value
                .split(|c: char| c == ',' || c.is_whitespace())
                .filter(|s| !s.is_empty())
                .collect();
            if !ids.is_empty() {
                flags.push(format!("{key}:{}", ids.join(",")));
            }
        }
        if self.boxes.len() > 16 {
            return Err("16 volumes maximum.".into());
        }
        for b in &self.boxes {
            flags.push(format!("box:{}", b.map(|v| v.to_string()).join(",")));
        }
        for (key, on) in [
            ("inside", self.inside),
            ("air", self.air),
            ("hide", self.hide),
            ("fill", self.fill),
            ("individual", self.individual),
            ("keep_faces", self.keep_faces),
        ] {
            if on {
                flags.push(key.to_owned());
            }
        }
        if flags.is_empty() {
            return Ok(None);
        }
        let raw = flags.join(";");
        Rules::parse(&raw)?.validate_target(textured)?;
        Ok(Some(raw))
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        blocks: Option<[i32; 4]>,
        y: Option<[i32; 2]>,
        textured: bool,
    ) {
        ui.separator();
        ui.horizontal(|ui| {
            ui.heading("Contenu de l’export");
            if ui.button("Réinitialiser les filtres").clicked() {
                *self = Self::default();
            }
        });
        ui.small("Par défaut, tous les blocs sont conservés. Les filtres ne modifient ni la carte ni le monde.");
        ui.collapsing(format!("Familles à retirer · {} cochées",self.groups.iter().filter(|v|**v).count()),|ui|{
            egui::Grid::new("remove-groups").num_columns(2).show(ui,|ui|{
                for (i,(_,label)) in GROUPS.iter().enumerate(){
                    ui.checkbox(&mut self.groups[i], *label);
                    if i%2==1 {ui.end_row();}
                }
            });
            ui.small("Blocs Minecraft reconnus par identifiant. Les blocs de mods se règlent ci-dessous.");
            ui.label("Exceptions aux familles retirées");
            ui.add(egui::TextEdit::singleline(&mut self.exceptions).hint_text("oak_leaves, tinted_glass").char_limit(8192).desired_width(f32::INFINITY));
            ui.small("Les listes « Garder uniquement », « Retirer » et les volumes restent prioritaires.");
        });
        ui.collapsing("Blocs par identifiant et objets individuels",|ui|{
            ui.small("Virgules ou espaces • 256 noms par liste • les exclusions priment.");
            for (name,field,hint) in [("Garder uniquement",&mut self.only,"Vide pour tout garder"),("Retirer",&mut self.drop,"stone, minecraft:dirt, mod:bloc")] {
                ui.label(name);
                ui.add(egui::TextEdit::singleline(field).hint_text(hint).char_limit(8192).desired_width(f32::INFINITY));
            }
            ui.label("Objets séparés dans Blender texturé");
            ui.add(egui::TextEdit::singleline(&mut self.split).hint_text("chest, torch").char_limit(8192).desired_width(f32::INFINITY));
            ui.checkbox(&mut self.individual,"Un objet par bloc pour toute la sélection");
            ui.small("Faces complètes pour les blocs séparés. Limite de 8 192 objets individuels par fichier source. Préférer une petite zone.");
        });
        ui.collapsing(format!("Volumes XYZ · {} sur 16",self.boxes.len()),|ui|{
            ui.small("Coordonnées de blocs inclusives. Ajoute une sélection, puis élargis le cadre d’export si nécessaire.");
            if ui.add_enabled(blocks.is_some() && self.boxes.len()<16,egui::Button::new("Ajouter la sélection")).clicked()
                && let Some([x,z,u,v])=blocks {
                let [lo,hi]=y.unwrap_or([-2048,2047]);
                self.boxes.push([x,lo,z,u,hi,v]);
            }
            let mut remove=None;
            for (i,b) in self.boxes.iter_mut().enumerate() {
                ui.push_id(i,|ui|{
                    ui.horizontal(|ui|{
                        ui.strong(format!("Volume {}",i+1));
                        if ui.small_button("Retirer ce volume").clicked(){remove=Some(i);}
                    });
                    for (row,coords) in b.chunks_mut(3).enumerate() {
                        ui.horizontal(|ui|{
                            ui.label(if row==0 {"Min"}else{"Max"});
                            for (a,value) in coords.iter_mut().enumerate() {
                                let limit=if a==1 {2048}else{30_000_000};
                                ui.add(egui::DragValue::new(value).range(-limit..=limit-1).prefix(["X ","Y ","Z "][a]));
                            }
                        });
                    }
                });
            }
            if let Some(i)=remove { self.boxes.remove(i); if self.boxes.is_empty(){ self.clear_regions(); } }
            if !self.boxes.is_empty() {
                ui.checkbox(&mut self.inside,"Garder uniquement l’intérieur des volumes");
                if !self.inside {ui.checkbox(&mut self.air,"Traiter les volumes retirés comme de l’air");}
                ui.small("Le mode air révèle les faces voisines. Le mode intérieur révèle les faces de coupe.");
            }
        });
        ui.collapsing("Origine de la scène .blend",|ui|{
            let mut custom=self.origin.is_some();
            if ui.checkbox(&mut custom,"Fixer le repère XYZ pour les exports successifs").changed(){
                self.origin=custom.then(||blocks.map_or([0;3],|[x,z,_,_]|[x,0,z]));
            }
            if let Some(coords)=&mut self.origin {
                ui.horizontal(|ui|{
                    for (axis,value) in coords.iter_mut().enumerate(){
                        let limit=if axis==1 {2048}else{30_000_000};
                        ui.add(egui::DragValue::new(value).range(-limit..=limit-1).prefix(["X ","Y ","Z "][axis]));
                    }
                });
                ui.small("Le fichier .blend utilisera cette origine. Le mode classique conservera aussi ses secteurs.");
            }
        });
        if textured || self.keep_faces {
            ui.checkbox(&mut self.keep_faces,"Conserver aussi les faces internes des cubes texturés")
                .on_hover_text("Désactive l’occlusion automatique des cubes opaques. Peut augmenter fortement la mémoire et le nombre de faces.");
        }
        ui.checkbox(&mut self.hide, "Masquer les cavités fermées");
        ui.checkbox(&mut self.fill, "Remplir les cavités fermées de pierre");
        if self.hide && self.fill {
            ui.small("La pierre remplit les cavités fermées. Avec la recherche par énergie en compact, les passages profonds encore ouverts sont seulement masqués.");
        }
        if let Err(e) = self.encode(textured) {
            ui.colored_label(crate::WARN, e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edge_sector_is_clipped_and_reversible() {
        let mut f = Filters::default();
        for n in [1, 0] {
            f.toggle_sector([-3, -2, -1, 0], 2, (1, 1)).unwrap();
            assert_eq!(f.boxes.len(), n);
            if n == 1 {
                assert_eq!(f.boxes[0], [-16, -2048, 0, -1, 2047, 15]);
            }
        }
        assert_eq!(f, Filters::default());
    }

    #[test]
    fn round_trip_and_target() {
        let mut f = Filters {
            exceptions: "bubble_column".into(),
            split: "chest, mod:block".into(),
            boxes: vec![[-10, -64, 0, 10, 20, 20]],
            air: true,
            ..Default::default()
        };
        f.groups[0] = true;
        assert!(f.encode(false).is_err());
        let copy: Filters = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
        assert_eq!(
            copy.encode(true).unwrap().unwrap(),
            "groups:water;except:bubble_column;split:chest,mod:block;box:-10,-64,0,10,20,20;air"
        );
        f.clear_regions();
        f.split = "stone;hide".into();
        assert!(f.encode(true).is_err());
        assert_eq!(Filters::default().encode(false).unwrap(), None);
    }
}
