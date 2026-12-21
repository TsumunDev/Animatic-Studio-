//! An extension is loaded once as a union in the current world and floating origin.
// The current draft is not replaced until the user accepts a complete read.
use super::*;

#[derive(Default)]
pub(super) struct Extension {
    direction: usize,
    pub(super) proposal: Option<(Bounds, u64, [u8; 32])>,
    width: i32,
    message: String,
}

fn stamp(p: &Project, dimension: &str, b: Bounds) -> R<[u8; 32]> {
    let dir = animatic_studio_engine::world::region_dir(p.region(dimension)?)
        .map_err(|_| "Régions Java inaccessibles.")?;
    let mut files = std::collections::BTreeSet::new();
    for x in b[0]..=b[2] {
        for z in b[1]..=b[3] {
            files.insert(format!("r.{}.{}.mca", x.div_euclid(32), z.div_euclid(32)));
            files.insert(format!("c.{x}.{z}.mcc"));
        }
    }
    let mut hash = Sha256::new();
    for name in files {
        let file = dir.join(&name);
        match file.symlink_metadata() {
            Ok(meta) if meta.is_file() && canonical(&file)? == file => {
                hash.update(name.as_bytes());
                hash.update(meta.len().to_le_bytes());
                let time = meta
                    .modified()
                    .map_err(|_| "Horodatage Java absent.")?
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|_| "Horodatage Java invalide.")?;
                hash.update(time.as_nanos().to_le_bytes());
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err("Région Java inaccessible ou redirigée.".into()),
        }
    }
    Ok(hash.finalize().into())
}

fn adjacent(a: Bounds, direction: usize, width: i32) -> R<Bounds> {
    let axis = usize::from(direction >= 2);
    let mut b = a;
    if !(1..=19).contains(&width) || direction > 3 {
        return Err("Extension hors limites.".into());
    }
    if matches!(direction, 0 | 3) {
        b[axis] = a[axis + 2];
        b[axis + 2] += width;
    } else {
        b[axis + 2] = a[axis];
        b[axis] -= width;
    }
    union(a, b)?;
    Ok(b)
}

fn union(a: Bounds, b: Bounds) -> R<Bounds> {
    let out = [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ];
    if out[2] - out[0] >= 20 || out[3] - out[1] >= 20 {
        return Err("L’ensemble dépasserait 20 × 20 chunks.".into());
    }
    Ok(out)
}

impl Live {
    pub(in crate::stage) fn extend_location(&mut self, ui: &mut egui::Ui) {
        ui.collapsing("Étendre le lieu…",|ui|{
            if self.recovery.pending.is_some(){ui.spinner();return;}
            let dirty=self.dirty();
            let origin=&self.recovery.original;
            let info=&mut self.recovery.extension;
            if !info.message.is_empty(){ui.label(&info.message);}
            if self.frame!=*origin{
                if let Some((b,revision,expected))=info.proposal && self.frame.bounds()==b {
                    ui.label(format!("Aperçu {b:?} · {} chunks absents · {} faces",self.missing,self.quads));
                    if ui.add_enabled(self.missing==0&&!self.brush.busy()&&self.transfer.is_none(),egui::Button::new("Adopter ce cadre sur la carte")).clicked(){
                        let result=self.board.save(&self.project).and_then(|_|{
                            if stamp(&self.project,&self.frame.dimension,b)?!=expected{return Err("Terrain modifié depuis l’aperçu. Reviens au brouillon et relance l’extension.".into());}
                            self.project.draft(revision,self.frame.clone())
                        });
                        match result{
                            Ok(_)=>{
                                self.recovery.original=self.frame.clone();
                                self.rig.draft_view=None;
                                info.proposal=None;
                                info.message="Brouillon étendu. Les prises existantes sont conservées.".into();
                            }
                            Err(e)=>info.message=e,
                        }
                    }
                }
                ui.weak("Retour au brouillon rétablit le cadre précédent sans déplacer les acteurs.");
                return;
            }
            ui.horizontal_wrapped(|ui|{
                for (i,label) in ["Est","Ouest","Nord","Sud"].iter().enumerate(){ui.selectable_value(&mut info.direction,i,*label);}
            });
            let a=origin.bounds();
            let axis=usize::from(info.direction>=2);
            let span=a[axis+2]-a[axis]+1;
            let room=20-span;
            if room<1{ui.weak("Limite de 20 chunks sur cet axe. Sélectionne une autre direction.");return;}
            if info.width==0{info.width=span-1;}
            info.width=info.width.clamp(1,room);
            ui.add(egui::Slider::new(&mut info.width,1..=room).text("Chunks à ajouter"));
            let Ok(b)=adjacent(a,info.direction,info.width) else{return;};
            let full=match union(a,b){Ok(v)=>v,Err(e)=>{ui.weak(e);return;}};
            let footprint=(full[2]-full[0]+1)*(full[3]-full[1]+1);
            ui.label(format!("Voisin {b:?}\nUnion {full:?} · {footprint} chunks\nChevauchement 1 chunk · origine {:?} conservée",self.floor.origin));
            if origin.preset.block_bounds.is_some(){ui.weak("L’extension inclut les chunks entiers en X et Z.");}
            if ui.add_enabled(!self.brush.busy()&&!self.brush.compare&&self.transfer.is_none()&&!dirty,egui::Button::new("Prévisualiser l’union")).clicked(){
                match self.project.state(){
                    Ok(st) if st.draft.as_ref()==Some(origin)=>{
                        let digest=match stamp(&self.project,&origin.dimension,full){Ok(d)=>d,Err(error)=>{info.message=error;return;}};
                        info.proposal=Some((full,st.revision,digest));
                        info.message.clear();
                        self.request_terrain(Target::Extend(full));
                    }
                    Ok(_)=>info.message="Le cadre de la carte a changé. Recharge le brouillon.".into(),
                    Err(e)=>info.message=e,
                }
            }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn valley_fits_an_eastern_strip_without_doubling_the_whole_draft() {
        let a = [175, -64, 187, -54];
        assert_eq!(adjacent(a, 0, 1).unwrap(), [187, -64, 188, -54]);
        assert_eq!(
            union(a, adjacent(a, 0, 7).unwrap()).unwrap(),
            [175, -64, 194, -54]
        );
        assert!(adjacent(a, 0, 8).is_err());
        assert_eq!(adjacent(a, 1, 2).unwrap(), [173, -64, 175, -54]);
        assert_eq!(adjacent(a, 2, 2).unwrap(), [175, -66, 187, -64]);
        assert_eq!(adjacent(a, 3, 2).unwrap(), [175, -54, 187, -52]);
    }
    #[test]
    fn overlap_column_is_not_duplicated() {
        let a = [-8, 0, -1, 7];
        let b = crate::scout::adjacent(a, "east", 1).unwrap();
        assert_eq!(b, [-1, 0, 6, 7]);
        let all = union(a, b).unwrap();
        assert_eq!(all, [-8, 0, 6, 7]);
        assert_eq!(all[2] - all[0] + 1, 15);
        assert!(union(a, [3, 0, 15, 7]).is_err());
    }
}
