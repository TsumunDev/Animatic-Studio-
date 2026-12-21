use super::*;

pub(super) fn panel(ui: &mut Ui, board: &mut Board, i: usize) -> bool {
    let cut = &board.doc.cut;
    let shot = &cut.shots[i];
    let mut go = None;
    let mut selective = None;
    egui::CollapsingHeader::new("Déplacer avec le jeu…").id_salt("move-performance").show(ui,|ui|{
        let id=ui.make_persistent_id(("place",shot.id,i,cut.shots.len()));
        let mut j=ui.ctx().data(|d|d.get_temp::<usize>(id)).unwrap_or(if i==0 {1} else {i-1});
        egui::ComboBox::from_id_salt("target-index").width(ui.available_width()-2.)
            .selected_text(format!("Position {} · P{:02}",j+1,cut.shots[j].id))
            .show_ui(ui,|ui|{
                for (idx,s) in cut.shots.iter().enumerate(){
                    if idx!=i {
                        ui.selectable_value(&mut j,idx,format!("{} · P{:02} {}",idx+1,s.id,s.action));
                    }
                }
            });
        ui.ctx().data_mut(|d|d.insert_temp(id,j));
        let a=i.min(j);
        let b=i.max(j);
        let first=cut.start(a);
        let end=cut.start(b+1);
        let dest=if i<j {end-shot.frames} else {first};
        let moved=cut.shots[a..=b].iter().flat_map(|s|&s.cues).filter(|c|!c.locked).count();
        let fixed=cut.shots.iter().flat_map(|s|&s.cues).filter(|c|c.locked && (first..end).contains(&c.at)).count();
        let marks=cut.marks.iter().filter(|m|(first..end).contains(&m.at)).count();
        ui.monospace(format!("P{:02}  {} → {}",shot.id,tc(cut.start(i)),tc(dest)));
        ui.label(format!("{} plans · {moved} sons relatifs déplacés", b-a+1));
        ui.weak(format!("Restent à leur image · {fixed} sons fixes, {marks} repères"));
        ui.collapsing("Clés et gestes de la plage",|ui|{
            for item in cut.cast.items.iter().filter(|a|a.actor()) {
                let count=item.keys.iter().filter(|k|(first..end).contains(&k.at)).count();
                ui.label(format!("{} · {count} clés",item.name));
            }
        });
        ui.weak("Avec le jeu, les gestes suivent les plans. Des clés sont ajoutées aux raccords. Les accessoires attachés suivent leur acteur.");
        if ui.button("Choisir les acteurs…").on_hover_text("Comparer les intervalles et ne déplacer que le jeu choisi.").clicked(){
            selective=Some(retime::Change::Move{shot:shot.id,to:cut.shots[j].id});
        }
        ui.horizontal_wrapped(|ui|{
            if ui.button("Plans seuls").on_hover_text("Les clés restent à leur image, comme avec Avant et Après.").clicked(){go=Some((j,false));}
            if ui.button("Plans et jeu").on_hover_text("Déplace tous les acteurs de cette plage avec leurs plans. Ctrl+Z annule l’ensemble.").clicked(){go=Some((j,true));}
        });
    });
    if let Some(change) = selective {
        board.begin_retime(change);
        true
    } else if let Some((j, with_action)) = go {
        board.move_shot(i, j, with_action);
        true
    } else {
        false
    }
}
