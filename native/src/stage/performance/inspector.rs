use super::*;
use crate::{WARN, studio::theme};
use egui::{Button, DragValue, RichText, Ui};
impl Editor {
    pub(in crate::stage) fn open(cast: &Cast) -> Self {
        Self {
            open: !cast.items.is_empty(),
            selected: cast.items.first().map(|s| s.id),
            ..Default::default()
        }
    }
    pub(in crate::stage) fn cancel_delete(&mut self) {
        self.delete = false;
    }
    pub(in crate::stage) fn select(&mut self, id: u64) {
        self.selected = Some(id);
        self.delete = false;
        self.place = false;
        self.bone = 0;
    }
}
impl Live {
    pub(in crate::stage) fn cast_panel(&mut self, ui: &mut Ui) {
        let t = self.board.doc.pos.head;
        let mut pick = None;
        let mut imported = None;
        theme::strip(ui, "SCÈNE    /    MISE EN PLACE");
        ui.horizontal_wrapped(|ui| {
            for (name, range) in [("+ Acteur", 0..ACTORS), ("+ Décor", ACTORS..NAMES.len())] {
                ui.menu_button(name, |ui| {
                    for n in range {
                        if ui.button(NAMES[n]).clicked() {
                            pick = Some(n);
                            ui.close();
                        }
                    }
                });
            }
            if ui
                .button("Blockbench…")
                .on_hover_text(
                    "Modèle .bbmodel · textures PNG intégrées, cubes, maillages et animations",
                )
                .clicked()
                && let Some(file) = rfd::FileDialog::new()
                    .add_filter("Blockbench", &["bbmodel"])
                    .pick_file()
            {
                match blockbench::Asset::load(&file) {
                    Ok(asset) => {
                        imported = Some(asset);
                        pick = Some(0);
                    }
                    Err(e) => self.board.error(e),
                }
            }
            if ui.button("Annuler").on_hover_text("Ctrl+Z").clicked() {
                self.board.undo(false)
            }
            if ui.button("Refaire").on_hover_text("Ctrl+Y").clicked() {
                self.board.undo(true)
            }
        });
        let brush = ui.collapsing("Terrain · pinceau", |ui| self.terrain_panel(ui));
        if brush.body_returned.is_none() {
            self.brush.mode = 0;
            self.brush.compare = false;
        }
        if let Some(a) = self.models_panel(ui) {
            imported = Some(a);
            pick = Some(0);
        }
        if let Some(model) = pick {
            self.brush.mode = 0;
            self.brush.compare = false;
            let view = self.rig.free;
            let position = self.floor.hit(view, egui::Vec2::ZERO).unwrap_or_else(|| {
                let f = motion::basis(view)[2];
                std::array::from_fn(|i| view.eye[i] + f[i] as f64 * 5.)
            });
            let id = self.board.doc.cut.cast.next;
            self.board.edit(false, |cut, _| {
                let mut item = Item::new(id, model, position);
                if let Some(asset) = imported {
                    item.name = asset.name().chars().take(32).collect();
                    item.keys[0].clip = 0;
                    item.skin = 0;
                    item.asset = Some(asset);
                }
                cut.cast.items.push(item);
                cut.cast.next += 1;
                Ok(())
            });
            if !self.board.doc.cut.cast.items.iter().any(|s| s.id == id) {
                return;
            }
            self.editor.select(id);
            self.editor.place = true;
            self.solo = false;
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
                self.board.lane = i / 3 * 3;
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
        ui.collapsing("Décor partagé du lieu", |ui| self.set_library(ui));
        let cast = &self.board.doc.cut.cast;
        let Some(original) = cast
            .items
            .iter()
            .find(|i| Some(i.id) == self.editor.selected)
            .cloned()
        else {
            ui.weak("Choisis un élément, puis clique au sol pour le placer. La sauvegarde Java reste intacte.");
            return;
        };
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
                if ui.button("Cadrer").clicked() || frame_item{
                    let root=cast.evaluate(&original,t).1[0].p;
                    self.rig.free=View{eye:[root[0]+1.4*item.scale as f64,root[1]+1.7*item.scale as f64,root[2]+3.6*item.scale as f64],yaw:159.,pitch:12.,fov:48.,..Default::default()};
                    self.distance=4.*item.scale;
                    self.last_input=Some(std::time::Instant::now());
                    self.solo=false;
                }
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
                    if ui.toggle_value(&mut self.editor.place,"Placer au clic").clicked(){self.solo=false;}
                    if ui.button("Poser au sol").clicked(){
                        if let Some(h)=self.floor.ground(key.pos[0],key.pos[2]){key.pos[1]=h;}
                        else {self.notice="Aucun sol dans cette colonne.".into();self.failed=true;}
                    }
                });
                if item.visible && !self.editor.place && !self.editor.bones {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Axes");
                        ui.selectable_value(&mut self.editor.gizmo.local, false, "Monde");
                        ui.selectable_value(&mut self.editor.gizmo.local, true, "Locaux");
                    });
                    ui.weak("Carré central · échelle globale. Anneau · lacet. Maj · 1 bloc, 15° ou 0,1×. Ctrl · sol en X/Z.");
                }
                ui.horizontal_wrapped(|ui|{
                    for (n,title) in ["X ","Y ","Z "].iter().enumerate(){
                        ui.add(DragValue::new(&mut key.pos[n]).prefix(*title).fixed_decimals(2).speed(0.03));
                    }
                });
            }
            ui.horizontal_wrapped(|ui|{
                ui.add(DragValue::new(&mut key.yaw).prefix("Lacet  ").suffix("°").speed(0.5).range(-720.0..=720.0));
                ui.add(DragValue::new(&mut item.scale).prefix("Échelle  ").speed(0.01).range(0.05..=10.).fixed_decimals(2));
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
                pose_fields(ui,&mut self.editor,&item,&mut key);
            } else {
                attachment_fields(ui,&mut self.editor,cast,&original,&mut item,&mut key,t);
            }
            ui.horizontal_wrapped(|ui|{
                if self.editor.delete{
                    let n=cast.items.iter().filter(|i|i.link.as_ref().is_some_and(|l|l.target==item.id)).count();
                    ui.label(format!("« {} » · {} clés · {n} accessoires liés",item.name,item.keys.len()));
                }
                if ui.small_button(if self.editor.delete{"Confirmer le retrait"}else{"Retirer…"}).clicked(){
                    delete=self.editor.delete;
                    self.editor.delete = !delete;
                }
                if self.editor.delete && ui.small_button("Garder").clicked(){self.editor.delete=false;}
            });
        });
        if let Some(at) = go {
            self.board.seek(at);
        }
        if remove {
            item.keys.retain(|k| k.at != t);
        } else if key != before || insert {
            if insert || key.clip != before.clip {
                key.start = t;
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
                    if items
                        .iter()
                        .any(|i| i.link.as_ref().is_some_and(|l| l.target == item.id))
                    {
                        return Err("Détache d’abord les accessoires de cet acteur.".into());
                    }
                    items.retain(|i| i.id != item.id);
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

fn pose_fields(ui: &mut Ui, editor: &mut Editor, item: &Item, key: &mut Keyframe) {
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
        }
    });
}
