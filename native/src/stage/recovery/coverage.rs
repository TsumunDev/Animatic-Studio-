//! Conservative horizontal frustum bounds. An occluder can make this estimate too large.
use super::*;
#[path = "visibility.rs"]
mod visibility;

pub(super) struct Coverage {
    review: visibility::Review,
    distance: u32,
    margin: u32,
    all: bool,
    last: Option<(Key, Estimate)>,
}
impl Default for Coverage {
    fn default() -> Self {
        Self {
            review: Default::default(),
            distance: 24,
            margin: 2,
            all: false,
            last: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Key {
    revision: u64,
    shot: Option<usize>,
    area: Bounds,
    distance: u32,
    margin: u32,
}

#[derive(Clone, Copy, Debug)]
struct Estimate {
    blocks: Bounds,
    first: Option<u32>,
    outside: u32,
    frames: u32,
}
impl Estimate {
    fn preview(self, loaded: Bounds) -> Option<Bounds> {
        let mut b = self.blocks.map(|n| n.div_euclid(16));
        for axis in 0..2 {
            b[axis] = b[axis].min(loaded[axis]);
            b[axis + 2] = b[axis + 2].max(loaded[axis + 2]);
            if b[axis] < -1_875_000 || b[axis + 2] > 1_874_999 || b[axis + 2] - b[axis] >= 20 {
                return None;
            }
        }
        Some(b)
    }
}

fn footprint(view: View, distance: u32, margin: u32) -> Bounds {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for x in [-view.aspect, view.aspect] {
        for y in [-1., 1.] {
            let (origin, dir) = motion::ray(view, egui::vec2(x, y));
            for (j, a) in [0, 2].into_iter().enumerate() {
                let far = origin[a] + dir[a] * f64::from(distance);
                lo[j] = lo[j].min(origin[a]).min(far);
                hi[j] = hi[j].max(origin[a]).max(far);
            }
        }
    }
    let low = lo.map(|v| (v.floor() as i32).saturating_sub(margin as i32));
    let high = hi.map(|v| (v.floor() as i32).saturating_add(margin as i32));
    [low[0], low[1], high[0], high[1]]
}

fn scan(cut: &story::Cut, key: Key) -> Estimate {
    let mut result = Estimate {
        blocks: [i32::MAX, i32::MAX, i32::MIN, i32::MIN],
        first: None,
        outside: 0,
        frames: 0,
    };
    for (i, s) in cut.shots.iter().enumerate() {
        if key.shot.is_some_and(|id| id != i) {
            continue;
        }
        let start = cut.start(i);
        result.frames += s.frames;
        for t in 0..if s.moving() { s.frames } else { 1 } {
            let b = footprint(s.directed(&cut.cast, start, t), key.distance, key.margin);
            let mut outside = false;
            for a in 0..2 {
                result.blocks[a] = result.blocks[a].min(b[a]);
                result.blocks[a + 2] = result.blocks[a + 2].max(b[a + 2]);
                outside |= b[a] < key.area[a] || b[a + 2] > key.area[a + 2];
            }
            if outside {
                result.outside += if s.moving() { 1 } else { s.frames };
                result.first.get_or_insert(start + t);
            }
        }
    }
    result
}

impl Live {
    pub(in crate::stage) fn coverage_panel(&mut self, ui: &mut egui::Ui, i: usize) {
        self.visibility_panel(ui, i);
        ui.collapsing("Couverture du décor",|ui|{
            let busy=self.recovery.pending.is_some() || self.brush.busy() || self.brush.compare || self.transfer.is_some() || self.dirty();
            let controls=&mut self.recovery.coverage;
            ui.horizontal_wrapped(|ui|{
                ui.selectable_value(&mut controls.all,false,"Plan");
                ui.selectable_value(&mut controls.all,true,"Séquence");
            });
            ui.horizontal_wrapped(|ui|{
                ui.add(egui::DragValue::new(&mut controls.distance).range(1..=128).prefix("Portée ").suffix(" blocs"));
                ui.add(egui::DragValue::new(&mut controls.margin).range(0..=16).prefix("Marge ").suffix(" blocs"));
            });
            if controls.all && self.board.doc.cut.total()>crate::stage::story::MAX_LEN {
                ui.label("Au-delà de 14 400 images, vérifie le décor plan par plan.");
                return;
            }
            let key=Key{revision:self.board.doc.revision,shot:(!controls.all).then_some(i),area:area(&self.frame),distance:controls.distance,margin:controls.margin};
            let ready=!self.board.pending && self.board.playing.is_none();
            if !ready || !controls.last.is_some_and(|(k,_)|k==key) { controls.last=None; }
            if ui.add_enabled(ready,egui::Button::new("Vérifier le décor"))
                .on_hover_text("Estime la zone X/Z de chaque cadrage jusqu’à la portée choisie. Ignore le relief et les obstacles.")
                .on_disabled_hover_text("Arrête la lecture et attends la sauvegarde automatique.").clicked(){
                controls.last=Some((key,scan(&self.board.doc.cut,key)));
            }
            if self.missing>0 {ui.colored_label(crate::WARN,format!("{} chunks absents dans la zone chargée",self.missing));}
            let Some((_,result))=controls.last else{return};
            let [x,z,r,b]=result.blocks;
            ui.monospace(format!("X {x}…{r}  Z {z}…{b}"));
            ui.weak("Estimation X/Z sans occultation ni contrôle de hauteur.");
            if let Some(frame)=result.first{
                ui.colored_label(crate::WARN,format!("{} / {} images dépassent la zone",result.outside,result.frames));
                if ui.button(format!("Voir le premier écart · {}",story::tc(frame))).clicked(){
                    self.board.seek(frame);
                    return;
                }
                if let Some(bounds)=result.preview(self.recovery.original.bounds()){
                    let [x,z,r,b]=bounds;
                    if ui.add_enabled(!busy,egui::Button::new(format!("Aperçu temporaire · {} × {} chunks",r-x+1,b-z+1)))
                        .on_hover_text("Même origine. Ne modifie ni la sélection de la carte ni une prise exportée.")
                        .clicked(){
                        self.request_terrain(Target::Actors(bounds));
                    }
                } else {
                    ui.weak("Extension impossible en une zone de 20 × 20 chunks. Vérifie le plan seul ou ajuste la portée.");
                }
            } else {
                ui.label(format!("{} images dans les limites X/Z",result.frames));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn camera(id: u64, x: f64) -> Camera {
        Camera {
            id,
            name: "cadre".into(),
            locked: false,
            revision: 1,
            view: View {
                eye: [x, 80., -3.],
                ortho: true,
                scale: 2.,
                aspect: 1.,
                ..Default::default()
            },
        }
    }
    #[test]
    fn intermediate_key_exposes_missing_region_and_respects_signed_tiles() {
        let mut cut = story::Cut::default();
        cut.push(camera(1, -2.));
        cut.shots[0].frames = 12;
        cut.push(camera(2, -2.));
        let s = &mut cut.shots[1];
        s.frames = 3;
        s.end = Some(camera(3, -2.));
        s.set_camera_key(1, camera(4, -17.)).unwrap();
        let k = Key {
            area: [-16, -16, 15, 15],
            distance: 4,
            margin: 0,
            revision: 1,
            shot: None,
        };
        let result = scan(&cut, k);
        assert_eq!(
            (result.frames, result.outside, result.first),
            (15, 1, Some(13))
        );
        assert_eq!(result.preview([-1, -1, 0, 0]), Some([-2, -1, 0, 0]));
        assert_eq!(scan(&cut, Key { shot: Some(0), ..k }).first, None);
        assert!(result.preview([-1, 0, 18, 0]).is_none());
    }
    #[test]
    fn perspective_margin_and_aspect_are_in_blocks() {
        let v = View {
            fov: 90.,
            aspect: 2.,
            ..View::default()
        };
        assert_eq!(footprint(v, 4, 1), [-9, -1, 9, 5]);
        assert_eq!(footprint(View { aspect: 0.5, ..v }, 4, 0), [-2, 0, 2, 4]);
    }
}
