//! Cancellation and revision checks keep the inspector responsive during multi-ray sweeps.
use super::*;
use std::sync::Weak;
use terrain::visibility::Sight;
type Flags = u16;
const OUTSIDE: Flags = 1;
const INSIDE: Flags = 2;
const UNCERTAIN: Flags = 4;
const OFF: Flags = 8;
const HEAD: Flags = 16;
const BLOCKED: Flags = 32;
const HIDDEN: Flags = 64;
const SECOND: u32 = 4;
#[derive(Clone, Copy, Debug, PartialEq)]
struct Range {
    kind: Flags,
    first: u32,
    last: u32,
}
fn ranges(events: &[Flags]) -> Vec<Range> {
    let mut list = Vec::new();
    for bit in 0..11 {
        let kind = 1 << bit;
        let mut start = None;
        for (i, event) in events.iter().copied().chain([0]).enumerate() {
            if event & kind != 0 {
                start.get_or_insert(i as u32);
            } else if let Some(first) = start.take() {
                list.push(Range {
                    kind,
                    first,
                    last: i as u32 - 1,
                })
            }
        }
    }
    list.sort_by_key(|r| r.first);
    list
}
fn camera_stamp(cut: &story::Cut, i: usize) -> [u8; 32] {
    let s = &cut.shots[i];
    let data = (
        &s.id,
        cut.start(i),
        s.frames,
        &s.camera,
        &s.end,
        &s.path,
        s.interpolation,
        s.tracking,
        s.composition,
    );
    Sha256::digest(serde_json::to_vec(&data).expect("serializable shot")).into()
}
fn subject(
    v: View,
    point: [f64; 3],
    radius: f32,
    mut trace: impl FnMut([f64; 3]) -> Sight,
) -> Flags {
    let rect = egui::Rect::from_center_size(egui::Pos2::ZERO, egui::vec2(v.aspect * 2., 2.));
    let Some(centre) = motion::project(v, point, rect) else {
        return OFF;
    };
    let [right, up, _] = motion::basis(v);
    let sample = |axis: [f32; 3], factor: f32| {
        std::array::from_fn(|j| point[j] + f64::from(axis[j] * radius * factor))
    };
    let top = sample(up, 1.);
    let mut result = 0;
    for p in [
        point,
        top,
        sample(up, -1.),
        sample(right, -1.),
        sample(right, 1.),
    ] {
        if motion::project(v, p, rect).is_none_or(|xy| !rect.contains(xy)) {
            result |= OFF;
        }
    }
    if rect.contains(centre) && motion::project(v, top, rect).is_some_and(|p| p.y < -0.90) {
        result |= HEAD
    }
    let mut blocked = 0;
    for p in [point, sample(up, 0.65), sample(up, -0.65)] {
        match trace(p) {
            Sight::Clear => {}
            Sight::Unknown => result |= UNCERTAIN,
            Sight::Blocked => blocked += 1,
        }
    }
    if blocked >= 2 {
        result |= BLOCKED
    } else if blocked == 1 {
        result |= UNCERTAIN
    }
    result
}
fn sweep(
    cut: &story::Cut,
    key: Key,
    source: &terrain::Source,
    cancel: &AtomicBool,
) -> R<Vec<Range>> {
    let i = key.shot.ok_or("Plan indisponible.")?;
    let shot = &cut.shots[i];
    let start = cut.start(i);
    let cast = &cut.cast;
    let mut events = Vec::with_capacity(shot.frames as usize);
    let composition = shot.composition.unwrap_or_default();
    for at in 0..shot.frames {
        if cancel.load(Ordering::Relaxed) {
            return Err("Vérification annulée.".into());
        }
        let v = shot.directed(cast, start, at);
        let b = footprint(v, key.distance, key.margin);
        let mut event = if (0..2).any(|a| b[a] < key.area[a] || b[a + 2] > key.area[a + 2]) {
            OUTSIDE
        } else {
            0
        };
        match source.occupancy_at(v.eye, &cast.changes) {
            Sight::Blocked => event |= INSIDE,
            Sight::Unknown => event |= UNCERTAIN,
            Sight::Clear => {}
        }
        if let Some(t) = shot.tracking {
            for (n, id) in [Some(t.actor), composition.second].into_iter().enumerate() {
                let Some(actor) = cast.items.iter().find(|a| Some(a.id) == id) else {
                    continue;
                };
                let shift = n as u32 * SECOND;
                if !actor.visible {
                    event |= HIDDEN << shift;
                    continue;
                }
                let p = actor.tracking_point(start + at, t.height);
                let flags = subject(v, p, composition.radii[n], |p| {
                    source.line_of_sight(v, p, &cast.changes)
                });
                event |= (flags & UNCERTAIN) | ((flags & !UNCERTAIN) << shift);
            }
        } else if let Some(p) = shot.anchor(cast, start, at) {
            event |= subject(v, p, composition.radii[0], |p| {
                source.line_of_sight(v, p, &cast.changes)
            });
        }
        events.push(event);
    }
    Ok(ranges(&events))
}
struct Pending {
    key: Key,
    source: Weak<terrain::Source>,
    cancel: Arc<AtomicBool>,
    worker: JoinHandle<R<Vec<Range>>>,
}
impl Drop for Review {
    fn drop(&mut self) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed)
        }
    }
}
#[derive(Default)]
pub(super) struct Review {
    job: Option<Pending>,
    report: Option<(Key, Weak<terrain::Source>, Vec<Range>)>,
    problem: String,
}
fn label(kind: Flags) -> String {
    let second = kind > HIDDEN;
    let text = match if second { kind >> SECOND } else { kind } {
        OUTSIDE => "Couverture X/Z dépassée",
        INSIDE => "Caméra dans un solide",
        UNCERTAIN => "Visibilité incertaine",
        OFF => "Sujet hors cadre",
        HEAD => "Marge haute < 5 %",
        BLOCKED => "Occultation probable",
        HIDDEN => "Acteur masqué",
        _ => "À vérifier",
    };
    if second {
        format!("{text} · B")
    } else if kind >= OFF {
        format!("{text} · A")
    } else {
        text.into()
    }
}
fn current<T>(key: Key, stored: Key, source: &Weak<T>, previous: &Weak<T>, ready: bool) -> bool {
    ready && key == stored && source.ptr_eq(previous)
}
impl Live {
    pub(super) fn visibility_panel(&mut self, ui: &mut egui::Ui, i: usize) {
        let controls = &mut self.recovery.coverage;
        let key = Key {
            shot: Some(i),
            revision: self.board.doc.revision,
            area: area(&self.frame),
            distance: controls.distance,
            margin: controls.margin,
        };
        let ready = !self.board.pending
            && self.board.playing.is_none()
            && !self.brush.busy()
            && !self.brush.compare
            && self.recovery.pending.is_none();
        let source = Arc::downgrade(&self.brush.source);
        let review = &mut controls.review;
        if review
            .report
            .as_ref()
            .is_some_and(|(k, src, _)| !current(key, *k, &source, src, ready))
        {
            review.report = None;
            review.problem = "Plan ou terrain modifié · relance le contrôle.".into();
        }
        if let Some(job) = &review.job {
            if !current(key, job.key, &source, &job.source, ready) {
                job.cancel.store(true, Ordering::Relaxed);
            }
            if !job.worker.is_finished() {
                ui.ctx().request_repaint_after(Duration::from_millis(70));
                ui.horizontal(|ui| {
                    ui.spinner();
                    if ui.button("Annuler le contrôle").clicked() {
                        job.cancel.store(true, Ordering::Relaxed);
                    }
                });
                return;
            }
            let job = review.job.take().unwrap();
            let result = job
                .worker
                .join()
                .unwrap_or_else(|_| Err("Contrôle interrompu.".into()));
            if job.cancel.load(Ordering::Relaxed) {
                review.problem = "Contrôle annulé ou périmé.".into();
            } else {
                match result {
                    Ok(list) => review.report = Some((key, source.clone(), list)),
                    Err(e) => review.problem = e,
                }
            }
        }
        if ui.add_enabled(ready,egui::Button::new("Vérifier le plan"))
            .on_hover_text("Chaque image · limites X/Z, caméra, cadre et trois rayons par cible. Aucun déplacement automatique.")
            .on_disabled_hover_text("Arrête la lecture et attends la fin de l’enregistrement et du chargement.").clicked(){
            let terrain=self.brush.source.clone();
            let cut=self.board.doc.cut.clone();
            let cancel=Arc::new(AtomicBool::new(false));
            let flag=cancel.clone();
            review.problem.clear();review.report=None;
            match thread::Builder::new().name("geonexis-visibility".into()).spawn(move||sweep(&cut,key,&terrain,&flag)){
                Ok(worker)=>review.job=Some(Pending{key,source,cancel,worker}),
                Err(_)=>review.problem="Contrôle indisponible.".into(),
            }
            ui.ctx().request_repaint();
        }
        if !review.problem.is_empty() {
            ui.weak(&review.problem);
        }
        let Some((_, _, list)) = &review.report else {
            return;
        };
        let cut = &self.board.doc.cut;
        let shot = &cut.shots[i];
        let stamp = camera_stamp(cut, i);
        let start = cut.start(i);
        ui.weak(format!(
            "{} images · {} chunks absents · portée {} blocs",
            shot.frames, self.missing, key.distance
        ));
        if shot.tracking.is_none() && shot.composition.is_none() {
            ui.weak("Sans cible · contrôle du décor et de la caméra uniquement.");
        }
        if self.missing > 0 {
            ui.colored_label(crate::WARN, "Terrain incomplet · visibilité incertaine.");
        }
        if list.is_empty() {
            ui.label("Aucun écart détecté dans le décor représenté.");
        }
        let mut jump = None;
        let mut mark = shot.occlusion;
        if let Some((hash, [a, b])) = mark {
            ui.horizontal_wrapped(|ui| {
                ui.weak(if hash == stamp {
                    format!("Occultation voulue · {a}–{b}")
                } else {
                    "Ancienne intention · caméra modifiée".into()
                });
                if ui.small_button("Effacer").clicked() {
                    mark = None;
                }
            });
        }
        egui::ScrollArea::vertical().id_salt("visibility-ranges").max_height(172.).show_rows(ui,23.,list.len(),|ui,range|{
            for n in range{
                let r=list[n];
                ui.push_id(n,|ui|{
                    ui.horizontal(|ui|{
                        if ui.small_button(format!("{}–{}",r.first,r.last)).on_hover_text("Voir la première image du signalement").clicked(){jump=Some(start+r.first);}
                        if matches!(r.kind,BLOCKED)||r.kind==BLOCKED<<SECOND{
                            let m=Some((stamp,[r.first,r.last]));
                            if ui.selectable_label(mark==m,"Voulue").on_hover_text("Mémoriser cet intervalle pour cette trajectoire. Remplace le précédent.").clicked(){mark=m;}
                        }
                        ui.add(egui::Label::new(label(r.kind)).truncate()).on_hover_text(label(r.kind));
                    });
                });
            }
        });
        if mark != shot.occlusion {
            self.board.edit(false, |cut, _| {
                cut.shots[i].occlusion = mark;
                Ok(())
            });
        }
        if let Some(at) = jump {
            self.board.seek(at)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_terrain_or_revision_invalidates_report() {
        let key = Key {
            shot: Some(1),
            revision: 5,
            area: [1, 2, 3, 4],
            distance: 4,
            margin: 1,
        };
        let a = Arc::new(1);
        let b = Arc::new(1);
        let source = Arc::downgrade(&a);
        assert!(current(key, key, &source, &source, true));
        assert!(!current(key, key, &source, &Arc::downgrade(&b), true));
        assert!(!current(
            Key { revision: 6, ..key },
            key,
            &source,
            &source,
            true
        ));
        assert!(!current(key, key, &source, &source, false));
    }
    #[test]
    fn separate_walls_and_independent_warnings() {
        let r = ranges(&[0, BLOCKED, BLOCKED | HEAD, HEAD, 0, BLOCKED, 0]);
        assert_eq!(
            r,
            vec![
                Range {
                    kind: BLOCKED,
                    first: 1,
                    last: 2
                },
                Range {
                    kind: HEAD,
                    first: 2,
                    last: 3
                },
                Range {
                    kind: BLOCKED,
                    first: 5,
                    last: 5
                }
            ]
        );
        let v = View::default();
        assert_eq!(subject(v, [0., 0., 5.], 0.3, |_| Sight::Unknown), UNCERTAIN);
        assert_eq!(subject(v, [0., 0., 5.], 0.3, |_| Sight::Blocked), BLOCKED);
        assert_eq!(subject(v, [0., 0., -5.], 0.3, |_| Sight::Clear), OFF);
    }
}
