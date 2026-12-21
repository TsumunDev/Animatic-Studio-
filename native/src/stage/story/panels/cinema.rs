//! A/B decisions and movement sketches live outside the authored cut until accepted.
use super::*;
#[path = "group.rs"]
mod group;
#[cfg(test)]
#[path = "cinema_tests.rs"]
mod tests;
#[derive(Clone, Copy, PartialEq, Default)]
enum Move {
    #[default]
    Travel,
    Pan,
    Orbit,
    Crane,
}
#[derive(Clone, Copy)]
struct Sketch {
    kind: Move,
    amount: f32,
    distance: f32,
}
impl Default for Sketch {
    fn default() -> Self {
        Self {
            kind: Move::Travel,
            amount: 3.,
            distance: 8.,
        }
    }
}
#[derive(Default)]
pub(in crate::stage::story) struct Session {
    sketch: Sketch,
    local_axes: bool,
    vertical: bool,
    pinned: Option<Shot>,
    other_format: bool,
    compare: bool,
    guides: bool,
    group: group::Group,
}
impl Sketch {
    fn build(self, shot: &Shot) -> R<Shot> {
        if shot.cameras().any(|c| c.locked) {
            return Err("Déverrouille la caméra de départ.".into());
        }
        if shot.cameras().any(|c| {
            if shot.camera.view.ortho {
                c.view.scale != shot.camera.view.scale
            } else {
                c.view.fov != shot.camera.view.fov
            }
        }) {
            return Err(
                "Focale animée. Retire explicitement le mouvement avant de créer ce préréglage."
                    .into(),
            );
        }
        if self.kind == Move::Pan
            && (shot.tracking.is_some_and(|t| t.mode == Follow::Aim)
                || shot.composition.is_some_and(|c| c.world.is_some()))
        {
            return Err("Libère la visée avant de créer un panoramique.".into());
        }
        if shot.frames < 2 {
            return Err("Deux images au minimum.".into());
        }
        if self.amount.abs() < 0.001 {
            return Err("Choisis un déplacement non nul.".into());
        }
        let mut next = shot.clone();
        next.clear_motion();
        let start = shot.camera.view;
        let forward = motion::basis(start)[2].map(f64::from);
        let centre: [f64; 3] =
            std::array::from_fn(|i| start.eye[i] + forward[i] * f64::from(self.distance));
        let steps = if self.kind == Move::Orbit {
            if start.pitch.abs() > 89.9 {
                return Err("Choisis une vue moins verticale pour l’orbite.".into());
            }
            (self.amount.abs() / 12.).ceil().max(1.) as u32
        } else {
            1
        };
        if steps > shot.frames - 1 || steps as usize > MAX_KEYS + 1 {
            return Err(format!(
                "Cet arc exige {} clés intérieures. Réduis l’angle ou allonge le plan.",
                steps - 1
            ));
        }
        for n in 1..=steps {
            let at = (n * (shot.frames - 1) + steps / 2) / steps;
            let d = self.amount * at as f32 / (shot.frames - 1) as f32;
            let mut c = shot.camera.clone();
            let v = &mut c.view;
            match self.kind {
                Move::Travel => {
                    v.eye = std::array::from_fn(|i| start.eye[i] + forward[i] * f64::from(d))
                }
                Move::Crane => v.eye[1] += f64::from(d),
                Move::Pan | Move::Orbit => {
                    v.yaw = (start.yaw + d + 180.).rem_euclid(360.) - 180.;
                    if self.kind == Move::Orbit {
                        let axis = motion::basis(*v)[2];
                        v.eye = std::array::from_fn(|i| {
                            centre[i] - f64::from(axis[i]) * f64::from(self.distance)
                        });
                    }
                }
            }
            if n == steps {
                next.end = Some(c)
            } else {
                next.path.push(CameraKey { at, camera: c })
            }
        }
        next.interpolation = Interpolation::Linear;
        next.validate()?;
        Ok(next)
    }
}

fn variant(shot: &Shot) -> Shot {
    let mut copy = shot.clone();
    let aspect = if shot.camera.view.aspect >= 1. {
        9. / 16.
    } else {
        16. / 9.
    };
    for c in std::iter::once(&mut copy.camera)
        .chain(copy.path.iter_mut().map(|k| &mut k.camera))
        .chain(&mut copy.end)
    {
        c.view.aspect = aspect
    }
    copy.source = None;
    copy.trim = 0;
    copy.occlusion = None;
    copy
}
fn guides(ui: &Ui, rect: Rect) {
    let paint = ui.painter().with_clip_rect(rect);
    let line = Stroke::new(1., C::from_white_alpha(120));
    for f in [1. / 3., 2. / 3.] {
        paint.vline(rect.left() + rect.width() * f, rect.y_range(), line);
        paint.hline(rect.x_range(), rect.top() + rect.height() * f, line);
    }
    paint.rect_stroke(
        rect.shrink2(rect.size() * 0.05),
        0.,
        line,
        egui::StrokeKind::Inside,
    );
    paint.hline(
        rect.x_range(),
        rect.top() + rect.height() * 0.1,
        Stroke::new(1., GOLD),
    );
}

impl Live {
    pub(super) fn cinematography(
        &mut self,
        ui: &mut Ui,
        index: usize,
        local: u32,
        shot: &mut Shot,
    ) {
        let start = self.board.doc.cut.start(index);
        let editable = self.board.playing.is_none()
            && !shot.has_source()
            && !shot
                .cameras()
                .any(|c| c.locked || self.rig.cameras.iter().any(|r| r.id == c.id && r.locked));
        ui.collapsing("Cinématographie",|ui|{
            let state=&mut self.board.cinema;
            ui.horizontal_wrapped(|ui|{
                if ui.button("Épingler A").on_hover_text("Conserver cette trajectoire pendant la session.").clicked(){state.pinned=Some(shot.clone());state.other_format=false;}
                if ui.button("Comparer les formats").clicked(){
                    state.other_format=true;state.compare=true;self.board.doc.pos.mode=Mode::Film;
                }
            });
            if state.other_format && state.pinned.as_ref().is_some_and(|p|p.id==shot.id) && ui.small_button("Revoir la trajectoire épinglée").clicked(){state.other_format=false;state.compare=true;}
            let alternate=state.other_format.then(||variant(shot));
            if let Some(a)=alternate.as_ref().or(state.pinned.as_ref()).filter(|a|a.id==shot.id){
                if state.other_format{ui.weak("A · autre format, même hauteur de cadre. B · montage actuel.");}
                ui.horizontal_wrapped(|ui|{
                    if ui.checkbox(&mut state.compare,"Comparer A / B").changed() && state.compare{self.board.doc.pos.mode=Mode::Film}
                    ui.checkbox(&mut state.guides,"Tiers et marges");
                });
                if !state.other_format && ui.add_enabled(editable && a.frames==shot.frames,Button::new("Reprendre la caméra A")).clicked(){
                    shot.camera=a.camera.clone();shot.end=a.end.clone();shot.path=a.path.clone();shot.interpolation=a.interpolation;shot.tracking=a.tracking;shot.composition=a.composition;
                }
                if ui.add_enabled(editable && self.board.doc.cut.shots.len()<MAX_SHOTS,Button::new("Ajouter A en fin de montage"))
                    .on_hover_text("Plan indépendant sans son ni PNG. La durée augmente, les clés des acteurs restent à leur image.").clicked(){
                    let mut copy=a.clone();
                    copy.cues.clear();copy.source=None;copy.trim=0;copy.occlusion=None;
                    self.board.edit(false,|cut,_|{copy.id=cut.next;cut.next+=1;cut.shots.push(copy);Ok(())});
                    return;
                }
            }
            if !editable {ui.weak("Modification indisponible pendant la lecture, avec un PNG ou une caméra verrouillée.");return;}
            let sketch=&mut self.board.cinema.sketch;
            ui.horizontal_wrapped(|ui|{
                for (kind,label) in [(Move::Travel,"Travelling"),(Move::Pan,"Panoramique"),(Move::Orbit,"Orbite"),(Move::Crane,"Grue")]{
                    if ui.selectable_value(&mut sketch.kind,kind,label).changed(){sketch.amount=if matches!(kind,Move::Pan|Move::Orbit){45.}else{3.};}
                }
            });
            let rotation=matches!(sketch.kind,Move::Pan|Move::Orbit);
            ui.horizontal_wrapped(|ui|{
                ui.add(egui::DragValue::new(&mut sketch.amount).speed(if rotation{1.}else{0.05}).range(-179.0..=179.).suffix(if rotation{"°"}else{" blocs"}));
                if sketch.kind==Move::Orbit{ui.add(egui::DragValue::new(&mut sketch.distance).prefix("Centre à ").speed(0.1).range(0.1..=512.)).on_hover_text("Distance le long de l’axe initial.");}
            });
            if rotation && (shot.tracking.is_some_and(|t|t.mode==Follow::Aim)||shot.composition.is_some_and(|c|c.world.is_some())){
                ui.weak("La visée pilote la rotation. Libère-la pour un panoramique.");

            }
            match sketch.build(shot){
                Err(e)=>{ui.colored_label(WARN,e);}
                Ok(next)=>{
                    let w=((ui.available_width()-2.*ui.spacing().item_spacing.x)/3.).max(40.);
                    ui.horizontal(|ui|{
                        for at in [0,(shot.frames-1)/2,shot.frames-1]{
                            let (r,response)=ui.allocate_exact_size(vec2(w,72.),egui::Sense::click());
                            let view=next.directed(&self.board.doc.cut.cast,start,at);
                            if ui.is_rect_visible(r) {
                                self.board.doc.cut.cast.draw(&mut self.scene,self.floor.origin,start+at);
                                self.scene.still(ui,motion::fit(r,view.aspect),view,&self.project.root);
                            }
                            if response.on_hover_text(format!("Image {at} · {:.1}°",view.fov)).clicked(){self.board.seek(start+at);}
                        }
                    });
                    if ui.button("Créer le mouvement").on_hover_text("Remplace la trajectoire, conserve le suivi et la focale de départ. La première trajectoire reste épinglée en A.").clicked(){
                        if self.board.cinema.pinned.as_ref().is_none_or(|a|a.id!=shot.id){self.board.cinema.pinned=Some(shot.clone());}self.board.cinema.other_format=false;*shot=next;
                    }
                }
            }
            if shot.end.is_some(){
                let state=&mut self.board.cinema;
                ui.horizontal_wrapped(|ui|{
                    ui.checkbox(&mut state.local_axes,"Axes locaux");
                    ui.checkbox(&mut state.vertical,"Plan vertical");
                });
                if let Some(at)=draw_path(ui,shot,&self.board.doc.cut,start,local,state){self.board.seek(start+at)}
            }
        });
        self.group_panel(ui);
    }

    pub(super) fn compare_player(&mut self, ui: &mut Ui, i: usize, t: u32) -> bool {
        let state = &self.board.cinema;
        let mut close = false;
        let cut = &self.board.doc.cut;
        let shot = &cut.shots[i];
        let other = (state.compare && state.other_format).then(|| variant(shot));
        let Some(a) = other
            .as_ref()
            .or(state.pinned.as_ref())
            .filter(|s| s.id == shot.id && state.compare && s.frames == shot.frames)
        else {
            return false;
        };
        ui.horizontal_wrapped(|ui| {
            ui.strong(if state.other_format {
                "A · autre format    /    B · montage"
            } else {
                "A · épinglée    /    B · montage"
            });
            ui.weak(format!("3D · image {t}"));
            close = ui.button("Fermer").clicked();
        });
        let (r, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
        for (n, s) in [a, shot].into_iter().enumerate() {
            let v = s.directed(&cut.cast, cut.start(i), t);
            let half = Rect::from_min_size(
                r.min + vec2(n as f32 * r.width() * 0.5, 0.),
                vec2((r.width() * 0.5 - 3.).max(1.), r.height()),
            );
            let rect = motion::fit(half, v.aspect);
            self.scene.paint(ui, rect, v, n);
            if state.guides {
                guides(ui, rect);
            }
            if let Some(anchor) = s
                .anchor(&cut.cast, cut.start(i), t)
                .and_then(|p| motion::project(v, p, rect))
                .filter(|p| rect.contains(*p))
            {
                ui.painter()
                    .circle_stroke(anchor, 5., Stroke::new(1.5, GOLD));
            }
        }
        if close {
            self.board.cinema.compare = false;
        }
        true
    }
}

fn draw_path(
    ui: &mut Ui,
    shot: &mut Shot,
    cut: &Cut,
    start: u32,
    local: u32,
    state: &Session,
) -> Option<u32> {
    let base = shot.camera.view;
    let [right, _, _] = motion::basis(base);
    let x = if state.local_axes {
        right.map(f64::from)
    } else {
        [1., 0., 0.]
    };
    let y = if state.vertical {
        [0., 1., 0.]
    } else if state.local_axes {
        let yaw = base.yaw.to_radians();
        [-f64::from(yaw.sin()), 0., f64::from(yaw.cos())]
    } else {
        [0., 0., 1.]
    };
    let project = |p: [f64; 3]| {
        let dot =
            |axis: [f64; 3]| (0..3).map(|i| (p[i] - base.eye[i]) * axis[i]).sum::<f64>() as f32;
        vec2(dot(x), -dot(y))
    };
    let at: Vec<_> = std::iter::once(0)
        .chain(shot.path.iter().map(|k| k.at))
        .chain([shot.frames - 1])
        .collect();
    let eval = |t| shot.directed(&cut.cast, start, t);
    let points: Vec<_> = at.iter().map(|&t| project(eval(t).eye)).collect();
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 159.), egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(r);
    painter.rect_filled(r, 5., C::from_rgb(19, 24, 31));
    let bounds = points.iter().fold(
        Rect::from_center_size(egui::Pos2::ZERO, vec2(2., 2.)),
        |mut b, p| {
            b.extend_with(p.to_pos2());
            b
        },
    );
    let scale = ((r.width() - 36.) / bounds.width())
        .min((r.height() - 36.) / bounds.height())
        .max(0.000001);
    let pos = |p: egui::Vec2| r.center() + (p - bounds.center().to_vec2()) * scale;
    let mut previous = pos(points[0]);
    for n in 1..=64 {
        let p = pos(project(eval((shot.frames - 1) * n / 64).eye));
        painter.line_segment([previous, p], Stroke::new(1.7, C::from_rgb(71, 165, 204)));
        previous = p;
    }
    for pair in points.windows(2) {
        let dir = pair[1] - pair[0];
        if dir.length() * scale > 32. {
            painter.arrow(
                pos(pair[0] + dir * 0.45),
                dir.normalized() * 12.,
                Stroke::new(1., GOLD),
            );
        }
    }
    let live = eval(local);
    let here = pos(project(live.eye));
    painter.circle_stroke(here, 11., Stroke::new(2., GOLD));
    for v in [-1., 1.] {
        let (origin, dir) = motion::ray(
            live,
            if state.vertical {
                vec2(0., v)
            } else {
                vec2(v * live.aspect, 0.)
            },
        );
        let p = std::array::from_fn(|i| origin[i] + dir[i]);
        painter.line_segment(
            [
                here,
                here + (project(p) - project(live.eye)).normalized() * 39.,
            ],
            Stroke::new(1., GOLD),
        );
    }
    if let Some(target) = shot.anchor(&cut.cast, start, local) {
        let p = pos(project(target));
        painter.line_segment([here, p], Stroke::new(1., C::from_gray(115)));
        painter.circle_stroke(p, 5., Stroke::new(2., GOLD));
    }
    let mut jump = None;
    for (n, &p) in points.iter().enumerate() {
        let center = pos(p);
        painter.circle_filled(center, 8., C::from_rgb(48, 88, 124));
        painter.text(
            center,
            Align2::CENTER_CENTER,
            (n + 1).to_string(),
            FontId::monospace(11.),
            C::WHITE,
        );
        let hit = ui
            .interact(
                Rect::from_center_size(center, vec2(17., 17.)),
                ui.scope_id().with(("stop", n)),
                egui::Sense::click_and_drag(),
            )
            .on_hover_text(format!("Image {} · glisser une clé intérieure", at[n]));
        if hit.clicked() {
            jump = Some(at[n]);
        }
        if hit.dragged() && n > 0 && n + 1 < points.len() {
            let d = hit.drag_delta() / scale;
            let eye = &mut shot.path[n - 1].camera.view.eye;
            for k in 0..3 {
                eye[k] += x[k] * f64::from(d.x) - y[k] * f64::from(d.y);
            }
        }
    }
    ui.weak(format!("Image {local} · clé intérieure à glisser"));
    if let Ok(i) = shot.path.binary_search_by_key(&local, |k| k.at) {
        let next = shot.path.get(i + 1).map_or(shot.frames - 1, |k| k.at);
        if ui
            .add_enabled(
                shot.path.len() < MAX_KEYS && next > local + 1,
                Button::new("Dupliquer la clé"),
            )
            .clicked()
        {
            let mut k = shot.path[i].clone();
            k.at = (local + next) / 2;
            jump = Some(k.at);
            shot.path.insert(i + 1, k);
        }
    }
    jump
}

impl Live {
    pub(in crate::stage) fn camera_dependencies(&mut self, ui: &mut Ui) {
        let Some(camera) = self
            .rig
            .cameras
            .iter()
            .find(|c| Some(c.id) == self.rig.selected)
        else {
            return;
        };
        let uses: Vec<_> = self
            .board
            .doc
            .cut
            .shots
            .iter()
            .enumerate()
            .flat_map(|(i, s)| s.cameras().enumerate().map(move |(j, c)| (i, j, c)))
            .filter(|(_, _, c)| c.id == camera.id)
            .collect();
        if uses.is_empty() {
            return;
        }
        let mut refresh = None;
        ui.collapsing(format!("Cadrages liés · {}", uses.len()), |ui| {
            ui.weak("Chaque plan conserve sa copie. Actualise uniquement les instantanés voulus.");
            egui::ScrollArea::vertical()
                .max_height(155.)
                .show(ui, |ui| {
                    for (i, j, c) in uses {
                        let shot = &self.board.doc.cut.shots[i];
                        let at = if j == 0 {
                            0
                        } else {
                            shot.path.get(j - 1).map_or(shot.frames - 1, |k| k.at)
                        };
                        let ready = !self.dirty()
                            && !camera.locked
                            && self.board.playing.is_none()
                            && !c.matches_snapshot(camera);
                        ui.horizontal_wrapped(|ui| {
                            ui.monospace(format!("P{:02} · {} i · r{}", shot.id, at, c.revision));
                            if ui.add_enabled(ready, Button::new("Actualiser")).clicked() {
                                refresh = Some((i, j));
                            }
                        });
                    }
                });
        });
        if let Some((i, j)) = refresh {
            let next = camera.clone();
            self.board.edit(false, |cut, _| {
                let s = &mut cut.shots[i];
                if j == 0 {
                    s.camera = next
                } else if let Some(k) = s.path.get_mut(j - 1) {
                    k.camera = next
                } else {
                    s.end = Some(next)
                }
                Ok(())
            });
        }
    }
}
