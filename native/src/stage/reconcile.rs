//! Compare the recorded source of a sparse edit with the Java snapshot loaded on entry.
// Re-read just the affected chunk before accepting either side of a conflict.
use super::*;
use performance::layers::Layer;

pub(super) struct Conflict {
    target: u8,
    shot: Option<u64>,
    before: Layer,
    cell: [i32; 3],
    hash: String,
    name: String,
    material: u8,
    same: bool,
}

fn resolve(layer: &mut Layer, c: &Conflict, local: bool) -> R<()> {
    if *layer != c.before || layer.locked {
        return Err("Calque modifié ou verrouillé. Relance la comparaison.".into());
    }
    let i = layer
        .source
        .binary_search_by_key(&c.cell, |v| v.0)
        .map_err(|_| "Source de cellule absente.")?;
    if local {
        layer.source[i].1 = c.hash.clone();
    } else {
        layer.source.remove(i);
        layer.cells.retain(|(p, _)| *p != c.cell);
    }
    Ok(())
}

impl Live {
    pub(super) fn reconcile_layer(&mut self, ui: &mut egui::Ui) {
        let b = &mut self.brush;
        if b.conflict.is_none() {
            if ui
                .small_button("Comparer ce calque au terrain Java")
                .on_hover_text(
                    "Après une modification du monde, rouvre le plateau pour relire sa source.",
                )
                .clicked()
            {
                let cut = &self.board.doc.cut;
                let shot = cut
                    .locate(self.board.doc.pos.head)
                    .map(|(i, _)| cut.shots[i].id);
                let mut cast = cut.cast.clone();
                let Ok(layer) = cast.layers_mut().target(b.target, shot) else {
                    return;
                };
                let mut unknown = layer.cells.len() - layer.source.len();
                for (p, old) in &layer.source {
                    let Some((hash, name)) = b.source.original_cell(*p) else {
                        unknown += 1;
                        continue;
                    };
                    if hash != *old
                        && let Ok(i) = layer.cells.binary_search_by_key(p, |v| v.0)
                    {
                        let material = layer.cells[i].1;
                        let same = name.strip_prefix("minecraft:")
                            == Some(terrain::BLOCKS[usize::from(material)]);
                        b.conflict = Some(Conflict {
                            target: b.target,
                            shot,
                            before: layer.clone(),
                            cell: *p,
                            hash,
                            name: name.into(),
                            material,
                            same,
                        });
                        break;
                    }
                }
                if b.conflict.is_none() {
                    self.board.error(format!(
                        "Aucun écart Java détecté · {unknown} retouches sans source comparable."
                    ));
                }
            }
            return;
        }
        let c = b.conflict.as_ref().unwrap();
        ui.colored_label(
            crate::WARN,
            format!(
                "Source modifiée {:?} · {} ici · {} dans Java",
                c.cell,
                NAMES[usize::from(c.material)],
                c.name
            ),
        );
        if c.same {
            ui.weak(
                "Même type de bloc. Retirer la retouche laissera apparaître la couche inférieure.",
            );
        }
        let local = if ui.button("Conserver ici").clicked() {
            true
        } else if ui
            .button("Prendre la nouvelle version")
            .on_hover_text("Effacer la retouche de cette cellule sur ce calque.")
            .clicked()
        {
            false
        } else {
            if ui.button("Annuler").clicked() {
                b.conflict = None;
            }
            return;
        };
        let p = &self.project;
        self.board.pause();
        let result = self.board.save(p).and_then(|_| {
            self.board.edit_saved(p, |cut, _| {
                let [x, y, z] = c.cell;
                let (cx, cz) = (x.div_euclid(16), z.div_euclid(16));
                let now = terrain::read(
                    p.region(&self.frame.dimension)?,
                    [cx, cz, cx, cz],
                    Some([x, z, x, z]),
                    Some([y, y]),
                    c.cell,
                    &MaterialColors::default(),
                    &AtomicBool::new(false),
                )?;
                if !now
                    .original_cell(c.cell)
                    .is_some_and(|(hash, _)| hash == c.hash)
                {
                    return Err("Le monde a encore changé. Rouvre le plateau.".into());
                }
                cut.cast
                    .change_layer(c.target, c.shot, |l| resolve(l, c, local))
            })
        });
        self.board.error(result.err().unwrap_or_else(|| {
            "Cellule réconciliée. Relance la comparaison pour la suivante.".into()
        }));
        b.conflict = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conflict_cannot_overwrite_a_newer_layer() {
        let cell = [-1, 4, -1];
        let mut layer = Layer {
            cells: vec![(cell, 0)],
            source: vec![(cell, "1".repeat(64))],
            ..Default::default()
        };
        let c = Conflict {
            target: 1,
            shot: None,
            before: layer.clone(),
            cell,
            hash: "2".repeat(64),
            name: "minecraft:stone".into(),
            material: 0,
            same: false,
        };
        resolve(&mut layer, &c, true).unwrap();
        assert_eq!(layer.cells, vec![(cell, 0)]);
        assert!(resolve(&mut layer, &c, false).is_err());
        let mut original = c.before.clone();
        resolve(&mut original, &c, false).unwrap();
        assert!(original.cells.is_empty() && original.source.is_empty());
    }
}
