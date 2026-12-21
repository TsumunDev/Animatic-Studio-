//! Two edit decisions share one cast, terrain and camera library.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Alternate {
    english: bool,
    shots: Vec<Shot>,
    marks: Vec<Mark>,
}

impl Cut {
    pub(in crate::stage) fn language(&self) -> &'static str {
        if self.alternate.as_ref().is_some_and(|p| !p.english) {
            "EN"
        } else {
            "FR"
        }
    }

    pub(super) fn check_profiles(&self) -> R<()> {
        if let Some(other) = &self.alternate {
            Self {
                cast: self.cast.clone(),
                next: self.next,
                shots: other.shots.clone(),
                marks: other.marks.clone(),
                alternate: None,
            }
            .validate()?;
        }
        Ok(())
    }

    pub(super) fn switch_film(&mut self, pos: &mut Position) {
        let beat = self
            .locate(pos.head)
            .map(|(i, local)| (self.shots[i].id, local));
        let other = self.alternate.get_or_insert_with(|| {
            let mut shots = self.shots.clone();
            for s in &mut shots {
                s.card.new_translation();
                s.source = None;
                s.trim = 0;
            }
            Alternate {
                english: true,
                shots,
                marks: self.marks.clone(),
            }
        });
        std::mem::swap(&mut self.shots, &mut other.shots);
        std::mem::swap(&mut self.marks, &mut other.marks);
        other.english = !other.english;
        if let Some((id, local)) = beat
            && let Ok(i) = self.shot_index(id)
        {
            pos.head = self.start(i) + local.min(self.shots[i].frames - 1);
        }
        pos.range = None;
        pos.repeat = false;
        pos.clamp(self.duration());
    }
}

impl Board {
    pub(super) fn film_selector(&mut self, ui: &mut Ui) {
        let en = self.doc.cut.language() == "EN";
        ui.horizontal(|ui|{
            ui.label(theme::label(ui.ctx(),"Montage","Film edit"));
            for (name,target) in [("FR",false),("EN",true)]{
                if ui.selectable_label(en==target,name)
                    .on_hover_text("Même jeu et mêmes lieux. Chaque langue garde ses coupes, ses voix et ses validations.")
                    .clicked() && en!=target{
                    self.edit(false,|cut,pos|{cut.switch_film(pos);Ok(())});
                    self.cut=None;
                    self.recenter=true;
                    self.delivery_issue=None;
                    self.renders.recheck();
                }
            }
        });
        if self.doc.cut.alternate.is_some() {
            ui.weak("Jeu partagé · FR et EN");
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::stage) struct Take {
    file: String,
    digest: [u8; 32],
    pub(super) at: u32,
    frames: u32,
}

impl Take {
    pub(super) fn read(root: &Path, file: &str, at: u32) -> R<Self> {
        let pcm = audio::load_clip(root, file).ok_or("WAV absent ou invalide.")?;
        let per_second = u32::from_le_bytes(pcm[28..32].try_into().unwrap());
        let bytes = u32::from_le_bytes(pcm[40..44].try_into().unwrap());
        let frames = (bytes * FPS).div_ceil(per_second);
        Ok(Self {
            file: file.to_owned(),
            digest: Sha256::digest(pcm).into(),
            at,
            frames,
        })
    }
    pub(super) fn valid(&self) -> bool {
        audio::valid_name(&self.file) && self.at < MAX_LEN && (1..=MAX_LEN).contains(&self.frames)
    }
    pub(super) fn verify(&self, root: &Path) -> R<()> {
        if Self::read(root, &self.file, self.at)? != *self {
            return Err(format!(
                "Prise modifiée · {}. Importe-la à nouveau.",
                self.file
            ));
        }
        Ok(())
    }
}

impl Shot {
    pub(super) fn sync_voice(&mut self, start: u32) {
        if let Some(take) = &self.card.accepted
            && !self.cues.iter().any(|c| {
                c.track == 0 && c.file == take.file && c.absolute(start) == start + take.at
            })
        {
            self.card.accepted = None;
            self.card.revisit();
        }
    }

    pub(super) fn propose_take(&self, start: u32) -> R<Self> {
        let take = self.card.candidate.as_ref().ok_or("Choisis une prise.")?;
        if take.at >= self.frames {
            return Err("Le début de la prise sort du plan. Repositionne la voix.".into());
        }
        let mut next = self.clone();
        let end = take.at + take.frames;
        next.frames = next.frames.max(end);
        let replacement = Cue {
            track: 0,
            label: "Voix retenue".into(),
            file: take.file.clone(),
            at: take.at,
            locked: false,
        };
        if let Some(c) = next
            .cues
            .iter_mut()
            .find(|c| c.track == 0 && c.absolute(start) == start + take.at)
        {
            if c.locked {
                return Err(format!("Voix verrouillée · {} à i{}", c.label, c.at));
            }
            *c = replacement;
        } else {
            next.cues.push(replacement);
        }
        next.card.accepted = next.card.candidate.take();
        next.card.revisit();
        next.validate()?;
        Ok(next)
    }

    pub(super) fn voice_panel(
        &mut self,
        ui: &mut Ui,
        root: &Path,
        cut: &Cut,
        start: u32,
        local: u32,
    ) {
        if let Some(take) = &self.card.accepted {
            ui.label(format!(
                "Voix {} · {} · {} i",
                cut.language(),
                take.file,
                take.frames
            ));
        }
        if ui.small_button("Proposer une voix WAV…").clicked()
            && let Some(p) = rfd::FileDialog::new()
                .set_directory(root.join("audio"))
                .add_filter("WAV", &["wav"])
                .pick_file()
        {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            if p.parent() == Some(root.join("audio").as_path())
                && let Ok(t) = Take::read(root, &name, local)
            {
                self.card.candidate = Some(t);
            } else {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(
                        ui.scope_id().with(("wav-error", self.id, cut.language())),
                        true,
                    )
                });
            }
        }
        if ui
            .ctx()
            .data(|d| {
                d.get_temp::<bool>(ui.scope_id().with(("wav-error", self.id, cut.language())))
            })
            .unwrap_or_default()
        {
            ui.colored_label(WARN, "Choisis un WAV PCM valide dans audio/ du projet.");
            if ui.small_button("Fermer").clicked() {
                ui.ctx().data_mut(|d| {
                    d.remove::<bool>(ui.scope_id().with(("wav-error", self.id, cut.language())))
                });
            }
        }
        let Some(t) = &self.card.candidate else {
            return;
        };
        ui.label(format!(
            "Proposition {} · {} · i{} → i{}",
            cut.language(),
            t.file,
            start + t.at,
            start + t.at + t.frames
        ));
        let proposal = self.propose_take(start);
        if let Ok(next) = &proposal {
            let before = start + self.frames;
            let after = start + next.frames;
            ui.label(format!("Fin du plan {before} → {after} · jeu inchangé"));
            if after > before {
                ui.weak(format!(
                    "Plans suivants +{} i · repères absolus conservés",
                    after - before
                ));
                cut.show_impact(ui, before, cut.total() + after - before);
            }
            for c in cut
                .shots
                .iter()
                .flat_map(|s| &s.cues)
                .filter(|c| c.locked && (start + t.at..after).contains(&c.at))
            {
                ui.colored_label(WARN, format!("Verrouillé · {} à i{}", c.label, c.at));
            }
        } else if let Err(e) = &proposal {
            ui.colored_label(WARN, e);
        }
        if ui
            .add_enabled(
                proposal.is_ok(),
                Button::new("Retenir la voix et le minutage"),
            )
            .clicked()
        {
            match t.verify(root) {
                Ok(()) => *self = proposal.unwrap(),
                Err(_) => {
                    ui.ctx().data_mut(|d| {
                        d.insert_temp(
                            ui.scope_id().with(("wav-error", self.id, cut.language())),
                            true,
                        )
                    });
                }
            }
        }
        if ui.small_button("Écarter la proposition").clicked() {
            self.card.candidate = None
        }
    }
}
