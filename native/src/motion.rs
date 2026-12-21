//! One timeline per scene, shared with Java texture animation when enabled.
use crate::{Studio, WARN};
use animatic_studio_engine::appearance::Appearance;
use animatic_studio_engine::world::entities::MOB_TYPES;
use eframe::egui;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Motion {
    pub visible: bool,
    pub salute: bool,
    pub spin: bool,
    pub plants: bool,
    pub walk: bool,
    pub idle: bool,
    first: i32,
    last: i32,
    fps: u8,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            visible: false,
            salute: false,
            spin: false,
            plants: false,
            walk: false,
            idle: false,
            first: 1,
            last: 97,
            fps: 24,
        }
    }
}

fn contains_mob(types: &[String]) -> bool {
    types.iter().any(|id| MOB_TYPES.contains(&id.as_str()))
}

impl Motion {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
    fn timeline(&self, a: &Appearance) -> [i32; 3] {
        if a.animate {
            [a.first, a.last, i32::from(a.fps)]
        } else {
            [self.first, self.last, i32::from(self.fps)]
        }
    }
    fn enabled(&self) -> bool {
        self.salute || self.spin || self.plants || self.walk || self.idle
    }

    pub fn validate(&self, types: &[String], a: &Appearance) -> Result<(), String> {
        if self.walk && self.idle {
            return Err("Choisis un seul mouvement de créature.".into());
        }
        if self.visible && types.is_empty()
            || self.salute && (!self.visible || !types.iter().any(|k| k == "armor_stand"))
            || self.spin && (!self.visible || !types.iter().any(|k| k == "item"))
            || (self.walk || self.idle) && (!self.visible || !contains_mob(types))
        {
            return Err("Choisis un type visible pour chaque mouvement d’entité.".into());
        }
        let valid = |[start, end, fps]: [i32; 3]| {
            start >= 1 && start < end && end <= 24000 && (1..=120).contains(&fps)
        };
        if !valid([self.first, self.last, i32::from(self.fps)])
            || self.enabled() && !valid(self.timeline(a))
        {
            return Err("Mouvements · choisis deux images croissantes de 1 à 24 000 et une cadence de 1 à 120.".into());
        }
        let [first, last, _] = self.timeline(a);
        if (self.walk || self.idle) && last - first < 2 {
            return Err("Prévois au moins trois images pour une boucle de créature.".into());
        }
        Ok(())
    }
    pub fn args(&self, a: &Appearance) -> Vec<String> {
        let mut args = Vec::new();
        if self.visible {
            args.push("--entity-models".into());
        }
        let motion: Vec<_> = [
            (self.salute, "armor_stand"),
            (self.spin, "item"),
            (self.plants, "plants"),
            (self.walk, "walk"),
            (self.idle, "idle"),
        ]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect();
        if !motion.is_empty() {
            args.extend(["--motion".into(), motion.join(","), "--timeline".into()]);
            args.extend(self.timeline(a).map(|v| v.to_string()));
        }
        args
    }
}

impl Studio {
    pub(crate) fn motion_controls(&mut self, ui: &mut egui::Ui) {
        let m = &mut self.motion;
        let types = &mut self.entity_types;
        ui.collapsing("Entités et mouvements", |ui| {
            ui.small("Entités enregistrées dans la dimension, limitées au cadre et à la coupe Y. Les filtres de blocs ne s’appliquent pas aux entités.");
            let mut toggle_type = |ui: &mut egui::Ui, id: &str, label: &str| {
                let mut active = types.iter().any(|k| k == id);
                if ui.checkbox(&mut active, label).changed() {
                    if active {
                        types.push(id.into());
                    } else {
                        types.retain(|k| k != id);
                    }
                }
            };
            for (id,label) in [
                ("item_frame","Cadres"),("glow_item_frame","Cadres lumineux"),
                ("painting","Tableaux"),("armor_stand","Porte-armures"),
                ("block_display","Affichages de blocs"),("item_display","Affichages d’objets"),
                ("text_display","Affichages de texte · plaque sans contenu"),("item","Objets au sol")
            ] {
                toggle_type(ui, id, label);
            }
            ui.collapsing("Créatures sauvegardées", |ui| {
                for (id, label) in [
                    ("cow", "Vaches"), ("pig", "Cochons"), ("sheep", "Moutons"),
                    ("chicken", "Poules"), ("zombie", "Zombies"), ("skeleton", "Squelettes"),
                    ("creeper", "Creepers"), ("spider", "Araignées"), ("enderman", "Endermen"),
                ] {
                    toggle_type(ui, id, label);
                }
            });
            if ui.button("Désactiver les entités").clicked(){types.clear();}
            if types.is_empty(){m.visible=false;}
            ui.add_enabled(!types.is_empty(),egui::Checkbox::new(&mut m.visible,"Modèles visibles et équipements"));
            if m.visible {
                ui.small("Jusqu’à 1 024 modèles, dont 256 créatures articulées. Les formes non reconnues peuvent être simplifiées.");
            } else {
                ui.small("Repères seuls · jusqu’à 4 096 flèches sans rendu. Active les superpositions dans Blender.");
            }
            ui.separator();
            if m.visible && types.iter().any(|v|v=="armor_stand"){
                ui.checkbox(&mut m.salute,"Salut du porte-armure · bras droit et tête");
            } else { m.salute=false; }
            if m.visible && types.iter().any(|v|v=="item"){
                ui.checkbox(&mut m.spin,"Rotation et flottement des objets au sol");
            } else { m.spin=false; }
            if m.visible && contains_mob(types) {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Mouvements des créatures");
                    if ui.radio(!m.walk && !m.idle, "Immobile").clicked() {
                        m.walk = false;
                        m.idle = false;
                    }
                    if ui.radio(m.idle, "Repos animé").clicked() {
                        m.walk = false;
                        m.idle = true;
                    }
                    if ui.radio(m.walk, "Marche sur place").clicked() {
                        m.walk = true;
                        m.idle = false;
                    }
                });
            } else {
                m.walk = false;
                m.idle = false;
            }
            ui.checkbox(&mut m.plants,"Faire osciller les petits végétaux séparés");
            if m.plants {
                ui.small("Sépare les plantes dans Contenu de l’export, par exemple fern,poppy. Les blocs fusionnés restent fixes.");
            }
            if m.enabled() {
                ui.small("Clés Blender éditables, sans simulation.");
                if m.salute {
                    ui.small("Un salut dure quatre secondes.");
                }
                if self.appearance.animate {
                    let [first,last,fps]=m.timeline(&self.appearance);
                    ui.small(format!("Images {first} à {last} · {fps} images/s. Réglages communs dans Matériaux et animation Java."));
                }else{
                    ui.horizontal_wrapped(|ui|{
                        ui.add(egui::DragValue::new(&mut m.first).range(1..=23999).prefix("Début "));
                        ui.add(egui::DragValue::new(&mut m.last).range(2..=24000).prefix("Fin "));
                    });
                    ui.add(egui::Slider::new(&mut m.fps,1..=120).text("Images/s"));
                }
            }
            if let Err(e)=m.validate(types,&self.appearance){ui.colored_label(WARN,e);}
        });
    }
}

#[test]
fn timeline_is_explicit_and_shared() {
    let mut m = Motion::default();
    let mut a = Appearance::default();
    assert!(m.args(&a).is_empty());
    m.salute = true;
    let ids = ["armor_stand".into()];
    assert!(m.validate(&ids, &a).is_err());
    m.visible = true;
    assert!(m.validate(&ids, &a).is_ok());
    assert!(m.validate(&[], &a).is_err());
    assert_eq!(
        m.args(&a),
        [
            "--entity-models",
            "--motion",
            "armor_stand",
            "--timeline",
            "1",
            "97",
            "24"
        ]
    );
    a.animate = true;
    assert!(m.validate(&ids, &a).is_err());
    a.first = 4;
    a.last = 112;
    a.fps = 30;
    assert!(m.validate(&ids, &a).is_ok());
    assert_eq!(&m.args(&a)[4..], ["4", "112", "30"]);
}

#[test]
fn mob_motion_requires_visible_supported_species_and_one_mode() {
    let mut m: Motion = serde_json::from_str("{\"visible\":true,\"salute\":true}").unwrap();
    let appearance = Appearance::default();
    let ids = ["cow".into(), "armor_stand".into(), "spider".into()];
    assert!(!m.walk && !m.idle && m.validate(&ids, &appearance).is_ok());
    m.walk = true;
    assert!(m.validate(&ids, &appearance).is_ok());
    assert!(m.validate(&ids[1..2], &appearance).is_err());
    assert_eq!(m.args(&appearance)[2], "armor_stand,walk");
    m.last = 2;
    assert!(m.validate(&ids, &appearance).is_err());
    m.last = 49;
    m.idle = true;
    assert!(m.validate(&ids, &appearance).is_err());
    m.walk = false;
    assert!(m.validate(&ids, &appearance).is_ok());
    assert_eq!(m.args(&appearance)[2], "armor_stand,idle");
    m.visible = false;
    assert!(m.validate(&ids, &appearance).is_err());
    m.salute = false;
    assert!(m.validate(&ids, &appearance).is_err());
}
