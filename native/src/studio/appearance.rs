use crate::Studio;
use eframe::egui;
impl Studio {
    pub(super) fn appearance_controls(&mut self, ui: &mut egui::Ui) {
        let a = &mut self.appearance;
        ui.collapsing("Eau, biomes et grottes", |ui| terrain(ui, a));
        ui.collapsing("Matériaux et animation Java", |ui| shading(ui, a));
    }
}
use animatic_studio_engine::appearance::Appearance;

fn terrain(ui: &mut egui::Ui, a: &mut Appearance) {
    ui.checkbox(&mut a.fluids, "Niveaux, pentes, lave et blocs immergés")
        .on_hover_text("L’eau suit les demi-dalles et les marches des escaliers Minecraft, y compris les angles et les marches inversées.");
    ui.checkbox(&mut a.biomes, "Teintes de biomes en 3D");
    if a.biomes {
        ui.checkbox(&mut a.smooth, "Lisser aux sommets");
        ui.add(egui::Slider::new(&mut a.radius, 0..=16).text("Rayon en blocs"));
    }
    ui.small("Le calcul par sommet et les surfaces de liquide peuvent augmenter le nombre de faces stockées.");
    ui.collapsing("Décalage des plantes", |ui| {
        ui.small("Identifiants séparés par des virgules. Décalage stable par colonne sur les modèles ouverts.");
        ui.label("Horizontal, jusqu’à 0,25 bloc");
        ui.add(egui::TextEdit::singleline(&mut a.offset_xz).char_limit(1400).hint_text("short_grass,tall_grass,fern"));
        ui.label("Vertical, jusqu’à 0,2 bloc vers le bas");
        ui.add(egui::TextEdit::singleline(&mut a.offset_y).char_limit(1400).hint_text("short_grass,fern"));
    });
    ui.checkbox(&mut a.cave_search, "Recherche de grottes par énergie");
    if a.cave_search {
        ui.small("Active aussi le masquage ou le remplissage dans les filtres. Peut fermer des passages ouverts en profondeur.");
        ui.add(egui::Slider::new(&mut a.search_radius, 0..=16).text("Rayon de recherche"));
        ui.add(egui::Slider::new(&mut a.surface_radius, 0..=16).text("Rayon de surface"));
        ui.add(egui::Slider::new(&mut a.energy, 1..=64).text("Énergie"));
        ui.add(egui::Slider::new(&mut a.air_cost, 1..=64).text("Coût de l’air"));
        ui.add(egui::Slider::new(&mut a.block_cost, 1..=64).text("Coût de la roche"));
    }
}
fn shading(ui: &mut egui::Ui, a: &mut Appearance) {
    ui.small(
        "Contrôler en aperçu des matériaux ou au rendu. La vue solide affiche la texture de base.",
    );
    ui.checkbox(&mut a.double_sided, "Double face");
    ui.checkbox(&mut a.prevent_z_fighting, "Écarter les faces superposées");
    let mut limit = a.max_name != 0;
    if ui
        .checkbox(&mut limit, "Limiter la longueur des noms")
        .changed()
    {
        a.max_name = if limit { 48 } else { 0 };
    }
    if limit {
        ui.add(egui::Slider::new(&mut a.max_name, 16..=63).text("Caractères"));
    }

    ui.add(egui::Slider::new(&mut a.gamma, 10..=400).text("Gamma de teinte (%)"));
    ui.add(egui::Slider::new(&mut a.alpha_cutoff, 0..=100).text("Seuil alpha (%)"));
    ui.small("À zéro, l’alpha original est conservé.");
    ui.add(egui::Slider::new(&mut a.emission, 0..=1000).text("Émission lumineuse (%)"));
    ui.checkbox(&mut a.animate, "Animer les textures .mcmeta");
    if a.animate {
        ui.checkbox(&mut a.interpolate, "Respecter l’interpolation du pack");
        ui.add(egui::Slider::new(&mut a.fps, 1..=120).text("Images/s"));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::DragValue::new(&mut a.first)
                    .range(0..=1_000_000)
                    .prefix("Début "),
            );
            ui.add(
                egui::DragValue::new(&mut a.last)
                    .range(0..=1_000_000)
                    .prefix("Fin "),
            );
        });
        ui.add(egui::Slider::new(&mut a.speed, 1..=1000).text("Durée d’image (%)"));
        ui.add(
            egui::DragValue::new(&mut a.phase)
                .range(0..=24000)
                .prefix("Décalage en ticks "),
        );
    }
    if let Err(e) = a.validate() {
        ui.colored_label(crate::WARN, e);
    }
}
