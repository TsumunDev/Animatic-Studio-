use super::*;
#[derive(Default)]
pub(super) struct Group {
    selected: std::collections::BTreeSet<u64>,
    plane: usize,
    delta: [f64; 3],
    yaw: f32,
}
impl Group {
    fn apply(&self, cut: &mut Cut, frame: u32) -> R<()> {
        if self.selected.len() < 2 {
            return Err("Choisis deux éléments.".into());
        }
        let mut points = Vec::new();
        let mut centre = [0.; 3];
        for id in &self.selected {
            let i = cut
                .cast
                .items
                .iter()
                .position(|v| v.id == *id)
                .ok_or("Sélection périmée.")?;
            let s = cut.cast.items[i].context(frame);
            if s.locked || !s.visible || s.parent.is_some() {
                return Err(format!("{} est masqué, attaché ou verrouillé.", s.name));
            }
            for (p, q) in centre.iter_mut().zip(s.position) {
                *p += q / self.selected.len() as f64;
            }
            points.push((i, s));
        }
        let (sin, cos) = f64::from(self.yaw).to_radians().sin_cos();
        for (i, s) in points {
            let [x, _, z] = std::array::from_fn(|a| s.position[a] - centre[a]);
            let p = [
                centre[0] + x * cos - z * sin + self.delta[0],
                s.position[1] + self.delta[1],
                centre[2] + x * sin + z * cos + self.delta[2],
            ];
            cut.cast.items[i].update_root_at(frame, p, s.yaw + self.yaw)?;
        }
        Ok(())
    }
}
impl Live {
    pub(super) fn group_panel(&mut self, ui: &mut Ui) {
        ui.collapsing("Placement groupé",|ui|{
            let g=&mut self.board.cinema.group;
            for a in &self.board.doc.cut.cast.items{
                let mut selected=g.selected.contains(&a.id);
                if ui.checkbox(&mut selected,format!("{:02} · {}",a.id,a.name)).changed(){
                    if selected{g.selected.insert(a.id);}else{g.selected.remove(&a.id);}
                }
            }
            ui.horizontal_wrapped(|ui|{
                for (i,label) in ["XZ","XY","YZ"].into_iter().enumerate(){if ui.selectable_value(&mut g.plane,i,label).changed(){g.delta=[0.;3];}}
                if ui.button("Effacer").clicked(){*g=Default::default();}
            });
            let axes=[[0,2],[0,1],[1,2]][g.plane];
            let (r,response)=ui.allocate_exact_size(vec2(ui.available_width(),50.),egui::Sense::drag());
            ui.painter().rect_filled(r,5.,C::from_rgb(28,38,53));
            ui.painter().text(r.center(),Align2::CENTER_CENTER,"Glisser le pivot · 50 px / bloc",FontId::proportional(12.),GOLD);
            let d=response.drag_delta();
            g.delta[axes[0]]+=f64::from(d.x)/50.;g.delta[axes[1]]-=f64::from(d.y)/50.;
            ui.horizontal_wrapped(|ui|{
                for i in axes{ui.add(egui::DragValue::new(&mut g.delta[i]).speed(0.02).range(-512.0..=512.).prefix(["X ","Y ","Z "][i]));}
                ui.add(egui::DragValue::new(&mut g.yaw).speed(0.25).range(-180.0..=180.).prefix("Lacet "));
            });
            ui.weak("Pivot moyen · acteurs à cette image, accessoires sur toute la scène. Tangage et roulis de racine indisponibles.");
            if ui.add_enabled(g.selected.len()>=2 && self.board.playing.is_none(),Button::new("Appliquer au groupe")).clicked(){
                let group=std::mem::take(g);
                self.board.edit(false,|cut,pos|group.apply(cut,pos.head));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_group_operation_has_one_undo_and_refuses_a_locked_member() {
        let mut b = Board::default();
        b.doc.cut.cast = performance::tests::valley();
        let g = Group {
            selected: [1, 2].into_iter().collect(),
            delta: [1., 0., -0.5],
            ..Default::default()
        };
        let before = b.doc.cut.clone();
        b.edit(false, |cut, _| g.apply(cut, 12));
        assert_ne!(before, b.doc.cut);
        assert_eq!(b.undo.len(), 1);
        b.undo(false);
        assert_eq!(before, b.doc.cut);
        let mut item = serde_json::to_value(&b.doc.cut.cast.items[1]).unwrap();
        item["locked"] = serde_json::json!(true);
        b.doc.cut.cast.items[1] = serde_json::from_value(item).unwrap();
        let before = b.doc.cut.clone();
        assert!(g.apply(&mut b.doc.cut, 12).is_err());
        assert_eq!(before, b.doc.cut);
    }
}
