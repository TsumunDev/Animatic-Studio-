use super::*;
use crate::{WARN, studio::theme};
use egui::{Button, DragValue, RichText, Ui};
impl Editor {
    pub(in crate::stage) fn open(cast: &Cast) -> Self {
        Self {
            open: true,
            selected: cast.items.first().map(|s| s.id),
            ..Default::default()
        }
    }
    pub(in crate::stage) fn cancel_delete(&mut self) {
        self.delete = false;
    }
    pub(in crate::stage) fn select(&mut self, id: u64) {
        self.poses.cancel();
        self.acting = None;
        self.replacement = None;
        self.selected = Some(id);
        self.delete = false;
        self.place = false;
        self.bone = 0;
    }
}
impl Live {
    pub(in crate::stage) fn frame_selection(&mut self) -> bool {
        let cast = &self.board.doc.cut.cast;
        let Some(item) = cast
            .items
            .iter()
            .find(|item| Some(item.id) == self.editor.selected)
        else {
            return false;
        };
        if let Some((view, distance)) = cast.framing_view(
            item,
            self.board.doc.pos.head,
            self.pose_preview(),
            self.scene.atlas(),
            self.rig.free,
        ) {
            self.board.pause();
            self.rig.free = view;
            self.distance = distance;
            self.solo = false;
            self.last_input = Some(std::time::Instant::now());
        } else {
            self.board.error("Cadrage hors limites.".into());
        }
        true
    }
    pub(in crate::stage) fn story_resources(&mut self, ui: &mut Ui) {
        self.editor.model_folder.pump(ui.ctx());
        ui.weak("Glisse un PNG sur un plan, un WAV du dossier audio sur une piste son ou une animation sur un personnage.");
        if self.editor.model_folder.panel(ui).is_some() {
            self.board
                .error("Pour placer un modèle, utilise le plateau 3D.".into());
        }
    }
    fn actor_source(&mut self, ui: &mut Ui) {
        if let Some(asset) = self
            .board
            .doc
            .cut
            .cast
            .items
            .iter()
            .find(|i| Some(i.id) == self.editor.selected)
            .and_then(|i| i.asset.as_ref())
        {
            self.editor.model_folder.source(ui, asset);
        }
    }
    pub(in crate::stage) fn cast_panel(&mut self, ui: &mut Ui) {
        if self.review_saved_pose(ui) {
            return;
        }
        let t = self.board.doc.pos.head;
        let mut pick = None;
        let mut imported = None;
        if self.editor.browser || !self.board.doc.cut.cast.items.is_empty() {
            self.editor.model_folder.pump(ui.ctx());
        }
        let empty = self.board.doc.cut.cast.items.is_empty();
        theme::strip(ui, theme::label(ui.ctx(), "DISTRIBUTION", "CAST"));
        if empty && !self.editor.browser && self.editor.pending_model.is_none() {
            ui.add_space(6.);
            ui.strong(theme::label(
                ui.ctx(),
                "Le plateau est prêt",
                "The stage is ready",
            ));
            ui.weak(theme::label(
                ui.ctx(),
                "Choisis un modèle, puis place-le sur le terrain.",
                "Choose a model and place it on the ground.",
            ));
        }
        let add = theme::label(ui.ctx(), "Ajouter un personnage", "Add a character");
        if ui
            .add_sized(
                [ui.available_width(), 30.],
                Button::new(if self.editor.browser {
                    theme::label(ui.ctx(), "Fermer la bibliothèque", "Close library")
                } else {
                    add
                })
                .selected(empty && !self.editor.browser),
            )
            .clicked()
        {
            self.editor.browser = !self.editor.browser;
            if self.editor.browser {
                self.editor.pending_model = None;
            }
        }
        if self.editor.browser {
            ui.weak(theme::label(ui.ctx(),"Glisse un modèle sur le sol ou un clip sur une piste. Un clic sur le clip l’applique à l’image courante.","Drag a model to the ground or a clip to a track. Click a clip to apply it at the playhead."));
            if let Some(file) = self.editor.model_folder.panel(ui) {
                match file.open() {
                    Ok(mut catalog) => {
                        if let Some(i) = file.clip {
                            if let Some(id) = self.editor.selected {
                                let resource = Resource::Clip {
                                    path: file.path,
                                    digest: file.digest,
                                    name: catalog.names()[i].clone(),
                                };
                                self.board.insert_clip(&resource, id, t);
                                return;
                            }
                            match catalog.import(Some(i)) {
                                Ok(asset) => {
                                    catalog.preview = Some(blockbench::Turntable::new(asset))
                                }
                                Err(e) => {
                                    self.board.error(e);
                                    return;
                                }
                            }
                        }
                        self.editor.as_prop = file.prop;
                        self.editor.pending_model = Some((catalog, None));
                        self.editor.browser = false;
                    }
                    Err(e) => self.board.error(e),
                }
            }
            ui.horizontal_wrapped(|ui| {
                ui.menu_button(
                    crate::studio::theme::label(ui.ctx(), "Figurants", "Extras"),
                    |ui| {
                        ui.weak(crate::studio::theme::label(
                            ui.ctx(),
                            "Modèles de repérage",
                            "Stand-ins",
                        ));
                        for (n, name) in NAMES.iter().take(ACTORS).enumerate() {
                            if ui.button(*name).clicked() {
                                pick = Some(n);
                                ui.close();
                            }
                        }
                    },
                );
                if ui
                    .button("+ Blockbench…")
                    .on_hover_text(
                        "Modèle .bbmodel · textures PNG intégrées, cubes, maillages et animations",
                    )
                    .clicked()
                    && let Some(file) = rfd::FileDialog::new()
                        .add_filter("Blockbench", &["bbmodel"])
                        .pick_file()
                {
                    self.begin_model_import(&file, None);
                }
                if ui
                    .button(crate::studio::theme::label(ui.ctx(), "Annuler", "Undo"))
                    .on_hover_text("Ctrl+Z")
                    .clicked()
                {
                    self.board.undo(false)
                }
                if ui
                    .button(crate::studio::theme::label(ui.ctx(), "Rétablir", "Redo"))
                    .on_hover_text("Ctrl+Y")
                    .clicked()
                {
                    self.board.undo(true)
                }
            });
            if let Some(a) = self.models_panel(ui) {
                imported = Some(a);
                pick = Some(0);
            }
        }
        if self.editor.pending_model.is_some() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.editor.pending_model = None;
        }
        if let Some((catalog, target)) = &mut self.editor.pending_model {
            if let Some([x, y, z]) = target {
                ui.label(format!("Point de dépôt · {x:.2} / {y:.2} / {z:.2}"));
            }
            if catalog.preview.is_some() {
                ui.weak("Clique sur le sol pour déplacer l’aperçu. Échap annule.");
                if ui.button("Viser au centre de la vue libre").clicked() {
                    *target = self
                        .floor
                        .hit(self.rig.free, egui::Vec2::ZERO)
                        .filter(|p| p[1] <= self.rig.free.eye[1]);
                    if target.is_none() {
                        self.board
                            .error("Aucun appui au centre de la vue libre.".into());
                    }
                }
            }
            ui.checkbox(&mut self.editor.as_prop, "Importer comme accessoire")
                .on_hover_text(
                    "Modèle statique attachable à un acteur. L’animation du modèle est désactivée.",
                );
            if let Some(result) = catalog.panel(ui, target.is_some()) {
                let mut pose = catalog
                    .preview
                    .as_ref()
                    .map(|p| (p.item.keys[0].yaw, p.item.keys[0].clip))
                    .unwrap_or_default();
                let position = *target;
                match result {
                    Ok(asset) => {
                        if asset.is_some()
                            && let Err(e) = catalog.verify()
                        {
                            self.board.error(e);
                            return;
                        }
                        self.editor.pending_model = None;
                        if let Some(asset) = asset {
                            let model = if std::mem::take(&mut self.editor.as_prop) {
                                pose.1 = 0;
                                ACTORS
                            } else {
                                0
                            };
                            self.add_stage_model(model, Some(asset), position, pose);
                        }
                    }
                    Err(e) => self.board.error(e),
                }
            }
        }
        let brush = ui.collapsing(
            crate::studio::theme::label(
                ui.ctx(),
                "Blocs Minecraft · pinceau",
                "Minecraft blocks · brush",
            ),
            |ui| self.terrain_panel(ui),
        );
        if brush.body_returned.is_none() {
            self.brush.mode = 0;
            self.brush.compare = false;
        }
        if let Some(model) = pick {
            self.add_stage_model(model, imported, None, (0., 0));
        }
        let mut select = None;
        let mut frame_item = false;
        egui::ScrollArea::vertical()
            .id_salt("cast-list")
            .auto_shrink([false, true])
            .max_height(139.)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.;
                for item in &self.board.doc.cut.cast.items {
                    let prefix = if item.actor() {
                        "ACT"
                    } else if item.link.is_some() {
                        "LIE"
                    } else {
                        "OBJ"
                    };
                    let text = format!(
                        "{prefix}  {:02}    {}{}{}",
                        item.id,
                        item.name,
                        if item.visible { "" } else { "  [masqué]" },
                        if item.locked { "  [V]" } else { "" }
                    );
                    let button = ui.add_sized(
                        [ui.available_width(), 21.],
                        Button::selectable(
                            self.editor.selected == Some(item.id),
                            RichText::new(text).monospace(),
                        )
                        .truncate(),
                    );
                    if button.clicked() {
                        select = Some(item.id);
                    }
                    button.context_menu(|ui| {
                        ui.strong(&item.name);
                        if ui.button("Sélectionner").clicked() {
                            select = Some(item.id);
                            ui.close();
                        }
                        if ui.button("Cadrer dans la vue libre").clicked() {
                            select = Some(item.id);
                            frame_item = true;
                            ui.close();
                        }
                        if ui.button("Copier le nom").clicked() {
                            ui.ctx().copy_text(item.name.clone());
                            ui.close();
                        }
                    });
                }
            });
        if let Some(id) = select {
            self.editor.select(id);
            if let Some(i) = self
                .board
                .doc
                .cut
                .cast
                .items
                .iter()
                .filter(|s| s.actor())
                .position(|s| s.id == id)
            {
                self.board.reveal_lane = Some(i);
            }
        }
        if self.board.doc.cut.cast.items.iter().any(|i| i.actor() && i.asset.is_none() && i.skin==0) && !self.scene.atlas().images.is_empty() && ui.button("Habiller les acteurs avec les skins Java").on_hover_text("Conserve les modèles Blockbench et les acteurs verrouillés. Ctrl+Z pour annuler.").clicked(){
            self.board.edit(false,|cut,_|{
                for s in &mut cut.cast.items{
                    if !s.locked&&s.actor()&&s.asset.is_none()&&s.skin==0{s.skin=if s.model==1{5}else{1};}
                }
                Ok(())
            });
        }
        ui.collapsing(
            crate::studio::theme::label(
                ui.ctx(),
                "Lieux · états et continuité",
                "Places · states and continuity",
            ),
            |ui| {
                self.set_library(ui);
                self.extend_location(ui);
            },
        );
        if self.board.doc.cut.cast.items.is_empty() {
            return;
        }
        if self.editor.selected.is_some() {
            theme::details(ui);
        }
        self.actor_source(ui);
        if self.replacement_panel(ui) {
            return;
        }
        if self.pose_library(ui) {
            return;
        }
        let cast = &self.board.doc.cut.cast;
        let Some(original) = cast
            .items
            .iter()
            .find(|i| Some(i.id) == self.editor.selected)
            .cloned()
        else {
            self.editor.cancel_delete();
            ui.weak("Choisis un élément, puis clique au sol pour le placer. La sauvegarde Java reste intacte.");
            return;
        };
        self.acting_panel(ui, &original, t);
        self.handoff_panel(ui, &original, t);
        let cast = &self.board.doc.cut.cast;
        let mut item = original.clone();
        let mut key = item.sample(t);
        let before = key.clone();
        let actor = item.actor();
        let mut insert = false;
        let mut remove = false;
        let mut go = None;
        let mut retime = None;
        let mut delete = false;
        ui.add_space(4.);
        theme::strip(
            ui,
            &format!("{}   /   {:04} i", item.title().to_uppercase(), t),
        );
        ui.push_id(item.id,|ui|{
            ui.horizontal_wrapped(|ui|{
                ui.toggle_value(&mut item.visible,"Visible");
                ui.toggle_value(&mut item.locked,"Verrou");
                frame_item |= ui.button("Cadrer").on_hover_text("Centrer la vue libre sur cet élément").clicked();
                ui.toggle_value(&mut self.editor.bones,"Os");
            });
            if item.locked{self.editor.place=false;return;}
            ui.add(egui::TextEdit::singleline(&mut item.name).desired_width(f32::INFINITY).char_limit(32));
            if item.asset.is_none(){
                use crate::stage::textures::{skin,SKINS,FOX};
                if item.model<2{
                    let current=if item.skin==0{"Original"}else{SKINS[item.skin as usize-1]};
                    egui::ComboBox::from_label("Skin Java").selected_text(current).show_ui(ui,|ui|{
                        ui.selectable_value(&mut item.skin,0,"Original");
                        for (i,name) in SKINS.iter().enumerate(){
                            if self.scene.atlas().images.contains_key(&skin(i)){ui.selectable_value(&mut item.skin,i as u8+1,*name);}
                        }
                    });
                }else{
                    let mut enabled=item.skin!=0;
                    if ui.checkbox(&mut enabled,"Textures du client Java").changed(){item.skin=u8::from(enabled);}
                }
                let resource=match item.model{0|1=>skin(item.skin.saturating_sub(1) as usize),2=>FOX.into(),_=>"block/oak_planks".into()};
                if item.skin!=0&&!self.scene.atlas().images.contains_key(&resource){ui.colored_label(WARN,"PNG absent · modèle original");}
            }
            if item.link.is_none(){
                ui.horizontal_wrapped(|ui|{
                    if ui.toggle_value(&mut self.editor.place,crate::studio::theme::label(ui.ctx(), "Placer au clic", "Place on click")).clicked(){self.solo=false;}
                    if ui.button(crate::studio::theme::label(ui.ctx(), "Poser au sol", "Ground")).clicked(){
                        if let Some(h)=self.floor.ground(key.pos[0],key.pos[2]){key.pos[1]=h;}
                        else {self.notice="Aucun sol dans cette colonne.".into();self.failed=true;}
                    }
                });
                if item.visible && !self.editor.place && !self.editor.bones {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Axes").on_hover_text("Carré central · échelle globale. Anneau · lacet. Maj · 1 bloc, 15° ou 0,1×. Ctrl · sol en X/Z.");
                        ui.selectable_value(&mut self.editor.gizmo.local, false, "Monde");
                        ui.selectable_value(&mut self.editor.gizmo.local, true, "Locaux");
                    });

                }
                ui.horizontal_wrapped(|ui|{
                    for (n,title) in ["X ","Y ","Z "].iter().enumerate(){
                        ui.add(DragValue::new(&mut key.pos[n]).prefix(*title).fixed_decimals(2).speed(0.03));
                    }
                });
            }
            ui.add_enabled_ui(!item.has_handoffs(), |ui| {
                ui.horizontal_wrapped(|ui|{
                    ui.add(DragValue::new(&mut key.yaw).prefix("Lacet  ").suffix("°").speed(0.5).range(-720.0..=720.0));
                    ui.add(DragValue::new(&mut item.scale).prefix("Échelle  ").speed(0.01).range(0.05..=10.).fixed_decimals(2));
                });
            });
            if actor{
                let exact=key.at==t;
                ui.add_space(4.);
                ui.horizontal_wrapped(|ui|{
                    ui.label(RichText::new("ANIMATION").color(theme::accent(ui)).monospace());
                    egui::ComboBox::from_id_salt("clip").selected_text(item.label(&key)).width(92.).show_ui(ui,|ui|{
                        for (i,c) in item.clips().iter().enumerate(){ui.selectable_value(&mut key.clip,i,*c);}
                    });
                    ui.add(DragValue::new(&mut key.speed).speed(0.01).range(0.1..=4.0).suffix(" ×").fixed_decimals(2));
                });
                if let Some(mode) = item.asset.as_mut().and_then(|asset|asset.playback_mut(key.clip)) {
                    use blockbench::Playback;
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Fin du clip");
                        ui.selectable_value(mode, Playback::Once, "Retour au neutre");
                        ui.selectable_value(mode, Playback::Hold, "Maintenir");
                        ui.selectable_value(mode, Playback::Loop, "Boucler");
                    });
                    if let Some(asset)=&mut item.asset {asset.clip_controls(ui,key.clip);}
                    ui.weak("Ces réglages valent pour toutes les clés de ce clip sur cet acteur. Le fichier source reste intact.");
                }
                ui.horizontal_wrapped(|ui|{
                    insert=ui.button(if exact{"Relancer ici"}else{"+ Clé ici"}).on_hover_text("Les changements de pose et de position créent une clé à l’image courante").clicked();
                    remove=ui.add_enabled(exact && t!=0,Button::new("Retirer la clé")).clicked();
                });
                ui.horizontal_wrapped(|ui|{
                    for k in &item.keys {
                        if ui.add_enabled(k.at<self.board.doc.cut.duration(),Button::selectable(k.at==key.at,format!("{} i",k.at))).on_hover_text(item.label(k)).clicked(){go=Some(k.at)}
                    }
                });
                if exact && t>0 {
                    let i=item.keys.partition_point(|k|k.at<t);
                    let low=item.keys[i-1].at+1;
                    let high=item.keys.get(i+1).map_or(self.board.doc.cut.duration()-1,|k|k.at-1).min(self.board.doc.cut.duration()-1);
                    let mut at=t;
                    if ui.add(DragValue::new(&mut at).prefix("Déplacer la clé    ").suffix(" i").range(low..=high).speed(0.35)).changed(){
                        retime=Some((i,at));
                    }
                }
                pose_fields(ui,&mut self.editor,&item,&mut key,t);
            } else {
                if item.has_handoffs() {
                    ui.weak("Le porteur suit les contacts du montage.");
                } else {
                    attachment_fields(ui,&mut self.editor,cast,&original,&mut item,&mut key,t);
                }
            }
            if ui.small_button("Retirer…").clicked() {
                self.editor.delete = true;
            }
        });
        if self.editor.delete {
            let links = cast
                .items
                .iter()
                .filter(|i| i.ever_held_by(item.id))
                .count();
            let mut keep = false;
            let modal = egui::Modal::new(egui::Id::unique("remove-stage-item")).show(ui.ctx(), |ui| {
                ui.set_width((ui.ctx().content_rect().width() - 42.).clamp(160., 390.));
                ui.heading("Retirer de la scène ?");
                ui.strong(format!("{} · n° {}", item.name, item.id));
                ui.label(format!("Le retrait concerne les {} clés de cet élément sur toute la scène. Ctrl+Z permet de l’annuler.", item.keys.len()));
                if links != 0 {
                    ui.colored_label(WARN, format!("Détache d’abord les accessoires liés ({links})."));
                }
                ui.horizontal_wrapped(|ui| {
                    keep = ui.button("Garder").clicked();
                    delete = ui.add_enabled(links == 0 && !item.locked, Button::new("Confirmer le retrait")).clicked();
                });
            });
            if keep || modal.should_close() || item.locked {
                delete = false;
                self.editor.cancel_delete();
            } else if delete {
                self.editor.cancel_delete();
            }
        }
        if frame_item {
            self.frame_if_loaded();
        }
        if let Some(at) = go {
            self.board.seek(at);
        }
        if remove {
            item.keys.retain(|k| k.at != t);
        } else if key != before || insert {
            if insert || key.clip != before.clip {
                key.start = t as i32;
            }
            item.insert(key, if actor { t } else { 0 });
        }
        if let Some((index, at)) = retime {
            item.retime(index, at);
        }
        if delete || item != original {
            let group = ui.ctx().egui_wants_keyboard_input() || ui.input(|i| i.pointer.any_down());
            self.board.edit(group, |cut, pos| {
                if let Some((_, at)) = retime {
                    pos.head = at;
                }
                let items = &mut cut.cast.items;
                if delete {
                    if items.iter().any(|i| i.ever_held_by(item.id)) {
                        return Err("Détache d’abord les accessoires de cet acteur.".into());
                    }
                    items.retain(|i| i.id != item.id);
                    pos.focus = items.first().map(|s| s.id);
                } else if let Some(slot) = items.iter_mut().find(|i| i.id == item.id) {
                    *slot = item;
                }
                Ok(())
            });
        }
        if !self.notice.is_empty() {
            ui.label(&self.notice);
        }
    }
}

fn pose_fields(ui: &mut Ui, editor: &mut Editor, item: &Item, key: &mut Keyframe, t: u32) {
    let model = item.rig(0, 0.);
    ui.collapsing("Pose par os", |ui| {
        editor.bone = editor.bone.min(model.bones.len() - 1);
        egui::ComboBox::from_id_salt("bones")
            .selected_text(model.bones[editor.bone].name.as_str())
            .show_ui(ui, |ui| {
                for (i, bone) in model.bones.iter().enumerate() {
                    ui.selectable_value(&mut editor.bone, i, bone.name.as_str());
                }
            });
        let n = editor.bone;
        let old = key.angle(n);
        let time = (i64::from(t) - i64::from(key.start)) as f32 * key.speed / 24.;
        let [x, y, z] = item.rig(key.clip, time).bones[n].rotation;
        ui.weak(format!(
            "Image {t} · repos + clip {x:.1}° / {y:.1}° / {z:.1}°"
        ));
        ui.label("Correction locale");
        let mut angles = old;
        ui.horizontal_wrapped(|ui| {
            for (d, v) in angles.iter_mut().enumerate() {
                ui.add(
                    DragValue::new(v)
                        .prefix(["X ", "Y ", "Z "][d])
                        .speed(0.5)
                        .suffix("°")
                        .range(-720.0..=720.0),
                );
            }
            if ui.small_button("Zéro").clicked() {
                angles = [0.; 3];
            }
        });
        if old != angles {
            key.set_angle(n, angles);
        }
    });
}
fn attachment_fields(
    ui: &mut Ui,
    editor: &mut Editor,
    cast: &Cast,
    original: &Item,
    item: &mut Item,
    key: &mut Keyframe,
    t: u32,
) {
    ui.collapsing("Attache à un acteur", |ui| {
        let target = item
            .link
            .as_ref()
            .and_then(|l| cast.items.iter().find(|p| p.id == l.target));
        egui::ComboBox::from_id_salt("target")
            .selected_text(target.map_or("Indépendant", |p| p.name.as_str()))
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(target.is_none(), "Indépendant")
                    .clicked()
                {
                    if item.link.is_some() {
                        key.pos = cast.evaluate(original, t).1[0].p;
                    }
                    item.link = None;
                }
                for parent in cast.items.iter().filter(|s| s.actor()) {
                    if ui
                        .selectable_label(target.is_some_and(|p| p.id == parent.id), &parent.name)
                        .clicked()
                    {
                        let m = parent.rig(0, 0.);
                        item.link = Some(Link {
                            target: parent.id,
                            bone: m
                                .bones
                                .iter()
                                .position(|b| b.name == "right_hand")
                                .unwrap_or(0),
                            offset: [0.; 3],
                        });
                        editor.place = false;
                    }
                }
            });
        if let Some(link) = &mut item.link
            && let Some(parent) = cast.items.iter().find(|p| p.id == link.target)
        {
            let m = parent.rig(0, 0.);
            egui::ComboBox::from_id_salt("joint")
                .selected_text(m.bones[link.bone].name.as_str())
                .show_ui(ui, |ui| {
                    for (i, b) in m.bones.iter().enumerate() {
                        ui.selectable_value(&mut link.bone, i, b.name.as_str());
                    }
                });
            ui.horizontal_wrapped(|ui| {
                for (d, v) in link.offset.iter_mut().enumerate() {
                    ui.add(
                        DragValue::new(v)
                            .prefix(["X ", "Y ", "Z "][d])
                            .speed(0.01)
                            .range(-32.0..=32.0),
                    );
                }
            });
            let [x, y, z] = cast.evaluate(parent, t).1[link.bone].point(link.offset);
            ui.weak(format!(
                "Ancrage XYZ · image {t} · {x:.3} / {y:.3} / {z:.3}"
            ));
        }
    });
}
