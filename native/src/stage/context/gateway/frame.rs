//! A single director-approved stage render. Never read a desktop or window surface.
use super::*;

pub(super) const FILE: &str = "shared-frame-v1.png";
const LIMIT_PNG: usize = 2 * 1024 * 1024;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Still {
    missing_chunks: usize,
    texture_fallbacks: usize,
    camera_revision: Option<u64>,
    light: gpu::Light,
    // Captures from 1.5.0 only included terrain shadows.
    #[serde(default)]
    cast_shadow: u8,
    captured_ms: u64,
    head: u32,
    shot_id: Option<u64>,
    rig_revision: u64,
    cut_revision: u64,
    scope: String,
    monitor_id: Option<u64>,
    proposal_preview: bool,
    view: View,
    size: [u32; 2],
    digest: [u8; 32],
}

enum Job {
    Read(gpu::Capture),
    Encode(JoinHandle<Option<Vec<u8>>>),
}

pub(super) struct Pending {
    job: Job,
    still: Still,
}

fn encode([w, h]: [u32; 2], pixels: Vec<u8>) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::Fast);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&pixels).ok()?;
    writer.finish().ok()?;
    (bytes.len() <= LIMIT_PNG).then_some(bytes)
}

impl Share {
    fn update(&mut self, still: Option<Still>) -> R<()> {
        if profile_root()? != self.profile {
            return Err("Profil déplacé.".into());
        }
        let mut next = self.target.clone();
        next.frame = still;
        let bytes = serde_json::to_vec(&next).map_err(|_| "Partage impossible.")?;
        if bytes.len() > TARGET_LIMIT as usize {
            return Err("Cadre trop volumineux.".into());
        }
        atomic(&self.profile, TARGET, &bytes)?;
        self.target = next;
        Ok(())
    }
    fn clear(&mut self) -> R<()> {
        self.update(None)?;
        let _ = fs::remove_file(self.profile.join(FILE));
        Ok(())
    }
    fn advance(&mut self, ctx: &egui::Context) -> R<()> {
        let Some(mut pending) = self.pending.take() else {
            return Ok(());
        };
        ctx.request_repaint_after(Duration::from_millis(16));
        match pending.job {
            Job::Read(ref capture) => {
                if let Some(pixels) = capture.poll(ctx)? {
                    let size = capture.size;
                    pending.job = Job::Encode(
                        thread::Builder::new()
                            .name("stage-frame".into())
                            .spawn(move || encode(size, pixels))
                            .map_err(|_| "Encodeur indisponible.")?,
                    );
                }
            }
            Job::Encode(handle) if handle.is_finished() => {
                let png = handle
                    .join()
                    .ok()
                    .flatten()
                    .ok_or("Encodage PNG impossible.")?;
                pending.still.digest = Sha256::digest(&png).into();
                if profile_root()? != self.profile {
                    return Err("Profil déplacé.".into());
                }
                atomic(&self.profile, FILE, &png)?;
                return self.update(Some(pending.still));
            }
            _ => {}
        }
        self.pending = Some(pending);
        Ok(())
    }
}
impl Live {
    pub(in crate::stage) fn frame_bar(&mut self, ui: &mut egui::Ui) {
        let monitored = self
            .review
            .preview
            .clone()
            .or_else(|| self.board.monitor())
            .or_else(|| self.edit.clone());
        let Some(share) = self.stream.as_mut().and_then(|s| s.share.as_mut()) else {
            return;
        };
        if let Err(e) = share.advance(ui.ctx()) {
            self.board.error(e);
        }
        let mut request = None;
        egui::Panel::top("shared-frame").show(ui,|ui|{
            ui.horizontal_wrapped(|ui|{
                ui.strong("Image pour Codex");
                if share.pending.is_some(){
                    ui.spinner();
                    return;
                }
                if self.board.mode()==Mode::Stage && !self.brush.busy() {
                    if ui.small_button("Vue libre").on_hover_text("Partager ce cadre 3D seul, sans interface. Remplace l’image précédente.").clicked(){request=Some(None);}
                    if ui.add_enabled(monitored.is_some(),egui::Button::new("Moniteur").small())
                        .on_hover_text("Partager l’image 3D de la caméra, y compris la proposition en aperçu.")
                        .on_disabled_hover_text("Sélectionne une caméra.").clicked(){request=Some(monitored);}
                }
                if self.brush.busy(){ui.weak("Actualisation du terrain…");}
                if let Some(still)=&share.target.frame {
                    let source=still.monitor_id.map_or_else(||"Vue libre".to_owned(),|id|format!("Caméra {id}"));
                    ui.label(format!("{} · {} · image {} · {} × {}",source,still.light.label(),still.head,still.size[0],still.size[1]));
                    if ui.small_button("Retirer").on_hover_text("Couper l’accès à cette image. Les copies déjà reçues restent chez leur destinataire.").clicked()
                        && let Err(e)=share.clear(){self.board.error(e);}
                }else{ui.weak("Aucune image partagée");}
            });
        });
        if let Some(cam) = request {
            let view = cam.as_ref().map_or(self.rig.free, |c| c.view);
            self.stage_frame();
            let Ok(capture) = self.scene.capture(ui.ctx(), view) else {
                self.board.error("Vue invalide.".into());
                return;
            };
            let doc = &self.board.doc;
            let head = doc.pos.head;
            let still = Still {
                missing_chunks: self.missing,
                texture_fallbacks: self.brush.source.atlas.fallback,
                camera_revision: cam.as_ref().map(|c| c.revision),
                light: self.light,
                cast_shadow: self.cast_shadow,
                captured_ms: now(),
                head,
                shot_id: doc.cut.locate(head).map(|(i, _)| doc.cut.shots[i].id),
                rig_revision: self.rig.revision(),
                cut_revision: doc.revision,
                scope: doc.scope.clone(),
                monitor_id: cam.as_ref().map(|c| c.id),
                proposal_preview: cam.is_some() && self.review.preview.is_some(),
                view,
                size: capture.size,
                digest: [0; 32],
            };
            if let Some(share) = self.stream.as_mut().and_then(|s| s.share.as_mut()) {
                if let Err(e) = share.clear() {
                    self.board.error(e);
                    return;
                }
                share.pending = Some(Pending {
                    job: Job::Read(capture),
                    still,
                });
            }
        }
    }
}

fn verified(still: &Still, png: &[u8]) -> bool {
    let [w, h] = still.size;
    w.max(h) == 640
        && w.min(h) > 0
        && still.cast_shadow <= 100
        && still.view.validate().is_ok()
        && png.len() <= LIMIT_PNG
        && png.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
        && png.get(16..20) == Some(w.to_be_bytes().as_slice())
        && png.get(20..24) == Some(h.to_be_bytes().as_slice())
        && <[u8; 32]>::from(Sha256::digest(png)) == still.digest
}

fn same_light(scene: &Value, still: &Still) -> bool {
    scene["preview_light"] == json!(still.light)
        && (!matches!(still.light, gpu::Light::NewWorld | gpu::Light::Dawn)
            || scene["cast_shadow"].as_u64() == Some(u64::from(still.cast_shadow)))
}

pub(super) fn read(t: &Target, live: &Value) -> R<(Value, Vec<u8>)> {
    let s = t.frame.as_ref().ok_or("Image absente.")?;
    let profile = profile_root()?;
    let mut png = Vec::new();
    presence::file(&profile.join(FILE), false)
        .map_err(|_| "Image absente.")?
        .take(LIMIT_PNG as u64 + 1)
        .read_to_end(&mut png)
        .map_err(|_| "Image illisible.")?;
    if !verified(s, &png) || target(&profile).is_none_or(|(current, _)| current != *t) {
        return Err("Partage périmé.".into());
    }
    let scene = &live["scene"];
    let current = if s.monitor_id.is_some() {
        &scene["monitor"]["view"]
    } else {
        &scene["free"]
    };
    Ok((
        json!({"version":1,"session":t.session,"kind":"manual_stage_snapshot","fps":24,
        "age_ms":now().saturating_sub(s.captured_ms),"capture":s,
        "simplifications":"Stage preview only. Unsupported models use approximate geometry. Lighting is a preview. No UI, guides, audio or imported renders.",
        "same_light":same_light(scene,s),
        "live_head":scene["head"],"same_view":*current==json!(s.view),
        "same_revisions":scene["rig_revision"]==s.rig_revision && scene["cut_revision"]==s.cut_revision,
        "source":if s.monitor_id.is_some(){"monitor"}else{"free"}}),
        png,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_verified_capture_rejects_replaced_or_truncated_pixels() {
        let mut png = encode([640, 360], vec![110; 640 * 360 * 4]).unwrap();
        let mut s = Still {
            missing_chunks: 0,
            texture_fallbacks: 0,
            camera_revision: None,
            light: gpu::Light::Day,
            cast_shadow: 0,
            captured_ms: 0,
            head: 0,
            shot_id: None,
            rig_revision: 0,
            cut_revision: 0,
            scope: "test".into(),
            monitor_id: None,
            proposal_preview: false,
            view: View::default(),
            size: [640, 360],
            digest: Sha256::digest(&png).into(),
        };
        let mut scene = json!({"preview_light":gpu::Light::Day, "cast_shadow":100});
        assert!(same_light(&scene, &s));
        for mode in [gpu::Light::NewWorld, gpu::Light::Dawn] {
            s.light = mode;
            scene["preview_light"] = json!(mode);
            s.cast_shadow = 0;
            assert!(!same_light(&scene, &s));
            s.cast_shadow = 100;
            assert!(same_light(&scene, &s));
        }
        assert!(verified(&s, &png));
        assert!(!verified(&s, &png[..19]));
        s.size = [360, 640];
        assert!(!verified(&s, &png));
        s.size = [640, 360];
        png[32] ^= 1;
        assert!(!verified(&s, &png));
    }
}
