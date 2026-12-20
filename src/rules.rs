//! Validated export settings shared by the desktop and both Rust geometry paths.
use std::collections::BTreeSet;

pub const GROUPS: [(&str, &str); 16] = [
    ("water", "Eau et colonnes de bulles"),
    ("lava", "Lave"),
    ("leaves", "Feuillages"),
    ("wood", "Troncs et bois bruts"),
    ("grass", "Herbes et fougères"),
    ("flowers", "Fleurs et pétales"),
    ("aquatic", "Algues et plantes aquatiques"),
    ("vines", "Lianes et racines suspendues"),
    ("snow", "Neige et poudreuse"),
    ("ice", "Glace"),
    ("glass", "Verre et vitres"),
    ("ores", "Minerais"),
    ("bedrock", "Bedrock"),
    ("fire", "Feux et flammes"),
    ("rails", "Rails"),
    ("lights", "Torches et lanternes"),
];

fn family(name: &str) -> u32 {
    let Some(s) = name.strip_prefix("minecraft:") else {
        return 0;
    };
    1 << match s {
        "water" | "flowing_water" | "bubble_column" => 0,
        "lava" | "flowing_lava" => 1,
        v if v.ends_with("_leaves") => 2,
        v if v.ends_with("_log")
            || v.ends_with("_wood")
            || matches!(
                v,
                "warped_stem" | "crimson_stem" | "warped_hyphae" | "crimson_hyphae"
            ) =>
        {
            3
        }
        "grass" | "short_grass" | "tall_grass" | "fern" | "large_fern" | "dead_bush" | "bush"
        | "short_dry_grass" | "tall_dry_grass" => 4,
        "poppy" | "dandelion" | "blue_orchid" | "allium" | "azure_bluet" | "oxeye_daisy"
        | "cornflower" | "lily_of_the_valley" | "wither_rose" | "sunflower" | "lilac"
        | "rose_bush" | "peony" | "pink_petals" | "wildflowers" | "torchflower"
        | "pitcher_plant" | "open_eyeblossom" | "closed_eyeblossom" | "cactus_flower" => 5,
        v if v.ends_with("_tulip") => 5,
        "seagrass" | "tall_seagrass" | "kelp" | "kelp_plant" | "lily_pad" | "sea_pickle" => 6,
        "vine"
        | "cave_vines"
        | "cave_vines_plant"
        | "weeping_vines"
        | "twisting_vines"
        | "twisting_vines_plant"
        | "weeping_vines_plant"
        | "hanging_roots"
        | "pale_hanging_moss" => 7,
        "snow" | "snow_block" | "powder_snow" => 8,
        "ice" | "packed_ice" | "blue_ice" | "frosted_ice" => 9,
        "glass" | "glass_pane" | "tinted_glass" => 10,
        v if v.ends_with("_stained_glass") || v.ends_with("_stained_glass_pane") => 10,
        v if v.ends_with("_ore") || v == "ancient_debris" => 11,
        "bedrock" => 12,
        "fire" | "soul_fire" | "campfire" | "soul_campfire" => 13,
        "rail" | "powered_rail" | "detector_rail" | "activator_rail" => 14,
        "torch"
        | "wall_torch"
        | "soul_torch"
        | "soul_wall_torch"
        | "redstone_torch"
        | "redstone_wall_torch"
        | "lantern"
        | "soul_lantern" => 15,
        _ => return 0,
    }
}

#[derive(Default, Debug, Clone)]
pub struct Rules {
    groups: u32,
    exceptions: BTreeSet<String>,
    drop: BTreeSet<String>,
    only: BTreeSet<String>,
    split: BTreeSet<String>,
    boxes: Vec<[i32; 6]>,
    pub air: bool,
    pub inside: bool,
    pub hide: bool,
    pub fill: bool,
    pub individual: bool,
    pub keep_faces: bool,
}
pub(crate) fn ids(raw: &str) -> Result<BTreeSet<String>, String> {
    let mut list = BTreeSet::new();
    for item in raw.split(',') {
        let id = if item.contains(':') {
            item.to_owned()
        } else {
            format!("minecraft:{item}")
        };
        let (ns, path) = id.split_once(':').unwrap();
        let valid =
            |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'.' | b'-');
        if ns.is_empty()
            || path.is_empty()
            || id.len() > 192
            || !ns.bytes().all(valid)
            || !path.bytes().all(|c| valid(c) || c == b'/')
            || list.len() >= 256
        {
            return Err("Identifiant invalide. Exemple accepté : minecraft:oak_leaves. Maximum 256 par liste.".into());
        }
        list.insert(id);
    }
    Ok(list)
}
impl Rules {
    pub fn parse(raw: &str) -> Result<Self, String> {
        if raw.len() > 8192 || !raw.is_ascii() {
            return Err("Filtres trop longs ou caractères invalides.".into());
        }
        let mut r = Self::default();
        for part in raw.split(';') {
            let (key, value) = part.split_once(':').unwrap_or((part, ""));
            match key {
                "drop" if r.drop.is_empty() => r.drop = ids(value)?,
                "only" if r.only.is_empty() => r.only = ids(value)?,
                "except" if r.exceptions.is_empty() => r.exceptions = ids(value)?,
                "split" if r.split.is_empty() => r.split = ids(value)?,
                "groups" if r.groups == 0 => {
                    for group in value.split(',') {
                        r.groups |= 1
                            << GROUPS
                                .iter()
                                .position(|(id, _)| *id == group)
                                .ok_or("Famille inconnue.")?;
                    }
                }
                "box" if r.boxes.len() < 16 => {
                    let mut b = [0; 6];
                    let mut nums = value.split(',');
                    for n in &mut b {
                        *n = nums
                            .next()
                            .and_then(|v| v.parse::<i32>().ok())
                            .ok_or("Six coordonnées X Y Z min puis max sont requises.")?;
                    }
                    if nums.next().is_some()
                        || (0..3).any(|axis| {
                            let limit = if axis == 1 { 2048 } else { 30_000_000 };
                            b[axis] < -limit || b[axis] > b[axis + 3] || b[axis + 3] >= limit
                        })
                    {
                        return Err("Volume inversé ou hors limites du monde.".into());
                    }
                    r.boxes.push(b);
                }
                "inside" if part == key && !r.inside => r.inside = true,
                "air" if part == key && !r.air => r.air = true,
                "hide" if part == key && !r.hide => r.hide = true,
                "fill" if part == key && !r.fill => r.fill = true,
                "keep_faces" if part == key && !r.keep_faces => r.keep_faces = true,
                "individual" if part == key && !r.individual => r.individual = true,
                _ => return Err("Option d’export inconnue, répétée ou plus de 16 volumes.".into()),
            }
        }
        if (r.air || r.inside) && r.boxes.is_empty() {
            return Err("Le mode air exige un volume exclu.".into());
        }
        if r.inside {
            r.air = true;
        }
        if r.individual && !r.split.is_empty() {
            return Err("Choisir tous les objets ou une liste de blocs séparés.".into());
        }
        if !r.drop.is_disjoint(&r.only) {
            return Err("Un bloc est à la fois demandé et exclu.".into());
        }
        if r.fill && !r.keeps("minecraft:stone") {
            return Err("Le remplissage nécessite de conserver la pierre.".into());
        }
        Ok(r)
    }
    pub fn keeps(&self, id: &str) -> bool {
        (self.only.is_empty() || self.only.contains(id))
            && !self.drop.contains(id)
            && (self.groups == 0 || self.groups & family(id) == 0 || self.exceptions.contains(id))
    }
    pub fn excluded(&self, p: [i32; 3]) -> bool {
        self.inside
            != self
                .boxes
                .iter()
                .any(|b| (0..3).all(|a| (b[a]..=b[a + 3]).contains(&p[a])))
    }
    pub fn separates(&self, id: &str) -> bool {
        self.individual || self.split.contains(id)
    }
    pub fn validate_target(&self, textured: bool) -> Result<(), String> {
        if !textured && self.keep_faces {
            return Err("La conservation des faces internes exige Blender texturé.".into());
        }
        if !textured && (self.individual || !self.split.is_empty()) {
            return Err("Les objets individuels exigent Blender texturé.".into());
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn masks() {
        let r = Rules::parse(
            "drop:stone,mod:a;groups:leaves,grass,water;box:-10,-64,-2,3,7,10;air;split:dirt",
        )
        .unwrap();
        for b in [
            "mod:a",
            "minecraft:oak_leaves",
            "minecraft:stone",
            "minecraft:short_grass",
            "minecraft:water",
        ] {
            assert!(!r.keeps(b))
        }
        assert!(
            r.keeps("minecraft:grass_block")
                && r.keeps("mod:oak_leaves")
                && r.separates("minecraft:dirt")
        );
        assert!(r.excluded([-10, -64, -2]) && r.excluded([3, 7, 10]) && !r.excluded([4, 7, 10]));
        assert!(r.validate_target(false).is_err());
    }
    #[test]
    fn exceptions_only_override_family_removal() {
        let r = Rules::parse("except:glass,tinted_glass,oak_leaves;groups:leaves,glass;only:glass,tinted_glass,glass_pane;drop:oak_leaves;split:glass;box:0,1,2,3,4,5").unwrap();
        assert!(r.keeps("minecraft:glass") && r.separates("minecraft:glass"));
        assert!(r.keeps("minecraft:tinted_glass") && r.excluded([1, 1, 2]));
        assert!(!r.keeps("minecraft:glass_pane") && !r.keeps("minecraft:oak_leaves"));
        assert!(!Rules::parse("groups:glass;except:glass;drop:glass")
            .unwrap()
            .keeps("minecraft:glass"));
        assert!(!Rules::parse("groups:glass;except:glass;only:stone")
            .unwrap()
            .keeps("minecraft:glass"));
    }
    #[test]
    fn combined_caves() {
        let rules = Rules::parse("fill;hide").unwrap();
        assert!(rules.fill && rules.hide);
    }
    #[test]
    fn reject() {
        for raw in [
            "air",
            "drop:",
            "except:",
            "except:oak_leaves;except:glass",
            "groups:no",
            "only:stone;drop:stone",
            "box:1,0,0,0,0,0",
            "fill;fill",
            "individual;split:stone",
            "drop:UPPER",
            "drop:a:b:c",
            "box:1,-2049,0,4,0,0",
        ] {
            assert!(Rules::parse(raw).is_err(), "{raw}");
        }
    }
}
