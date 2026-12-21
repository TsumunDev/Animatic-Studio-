//! Measure the same material point across frames, without moving the actor or guessing a floor.
use super::*;
use egui::Ui;

pub(super) struct Anchor {
    actor: u64,
    digest: [u8; 32],
    bone: usize,
    frame: u32,
    local: V,
    planted: Point,
    support: f64,
}

impl Anchor {
    fn capture(actor: &Item, bone: usize, frame: u32) -> Option<Self> {
        let asset = actor.asset.as_ref()?;
        let (model, joints) = Cast::default().evaluate(actor, frame);
        let pivot = model.bones.get(bone)?.pivot;
        let (local, planted) = asset
            .quads()
            .filter(|q| q.bone == bone)
            .flat_map(|q| q.positions)
            .map(|p| {
                let local = std::array::from_fn(|i| p[i] - pivot[i]);
                (local, joints[bone].point(local))
            })
            .min_by(|a, b| a.1[1].total_cmp(&b.1[1]))?;
        Some(Self {
            actor: actor.id,
            digest: asset.digest(),
            bone,
            frame,
            local,
            planted,
            support: planted[1],
        })
    }

    fn difference(&self, actor: &Item, frame: u32) -> Option<(f64, f64)> {
        if self.actor != actor.id || actor.asset.as_ref()?.digest() != self.digest {
            return None;
        }
        let joints = Cast::default().evaluate(actor, frame).1;
        let [x, y, z] = joints.get(self.bone)?.point(self.local);
        Some((
            (x - self.planted[0]).hypot(z - self.planted[2]),
            y - self.support,
        ))
    }
}

pub(super) fn panel(ui: &mut Ui, actor: &Item, frame: u32, bone: usize, mark: &mut Option<Anchor>) {
    ui.collapsing("Contrôle d’appui",|ui|{
        let rig=actor.rig(0,0.);
        let bone=bone.min(rig.bones.len()-1);
        ui.label(format!("{} · image {frame}",rig.bones[bone].name));
        ui.weak("Choisis un pied dans « Pose par os ». Le repère suit le sommet le plus bas de cet os à l’image marquée. Aucun déplacement automatique.");
        if ui.button("Marquer cet appui").clicked(){*mark=Anchor::capture(actor,bone,frame);}
        let Some(anchor)=mark.as_mut() else {ui.weak("Appui inconnu sans repère sur une face de cet os.");return;};
        if anchor.actor!=actor.id || actor.asset.as_ref().map(|a|a.digest())!=Some(anchor.digest) {
            ui.weak("Choisis un repère pour cette version.");
            return;
        }
        ui.label(format!("{} · depuis l’image {}",rig.bones[anchor.bone].name,anchor.frame));
        ui.add(egui::DragValue::new(&mut anchor.support).speed(0.01).range(-4096.0..=4096.0).prefix("Plan Y choisi · "));
        if let Some((slide,vertical))=anchor.difference(actor,frame) {
            ui.label(format!("Dérive XZ · {slide:.3} bloc · écart Y {vertical:+.3}"));
            if slide>0.03125 {ui.colored_label(crate::WARN,"Glissement possible");}
            if vertical.abs()>0.03125 {ui.colored_label(crate::WARN,if vertical<0. {"Sous le plan choisi"}else{"Au-dessus du plan choisi"});}
        }
        ui.weak("Repère de session · seuil 1/32 de bloc. Collision et présence réelle du support inconnues.");
        if ui.small_button("Effacer le repère").clicked(){*mark=None;}
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn material_point_distinguishes_slide_and_penetration_without_snapping() {
        let mut actor = Item::new(1, 0, [0.; 3]);
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("benchmarks/fixtures/Chouette.bbmodel");
        actor.asset = Some(blockbench::Asset::load(&path).unwrap());
        actor.keys[0].clip = 0;
        let mut end = actor.sample(10);
        end.pos = [0.25, -0.5, 0.];
        actor.insert(end, 10);
        let mark = Anchor::capture(&actor, 0, 0).unwrap();
        assert_eq!(mark.difference(&actor, 0), Some((0., 0.)));
        assert_eq!(mark.difference(&actor, 10), Some((0.25, -0.5)));
        actor.id = 2;
        assert_eq!(mark.difference(&actor, 10), None);
    }
}
