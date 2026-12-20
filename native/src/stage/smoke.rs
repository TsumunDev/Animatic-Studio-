//! Explicit viewport QA only. No desktop capture or project edits.
use super::*;
use std::sync::OnceLock;
pub(super) fn preview_light() -> gpu::Light {
    if std::env::var_os("GX_STAGE_PNG").is_some() {
        match std::env::var("GX_STAGE_LIGHT").as_deref() {
            Ok("new_world") => return gpu::Light::NewWorld,
            Ok("dawn") => return gpu::Light::Dawn,
            _ => {}
        }
    }
    gpu::Light::Day
}

#[derive(Default)]
pub(super) struct Capture {
    #[cfg(test)]
    pub inner: Option<egui::Rect>,
    since: Option<Instant>,
    sent: bool,
}
pub(crate) fn home(ctx: &egui::Context) {
    static SENT: AtomicBool = AtomicBool::new(false);
    static SINCE: OnceLock<Instant> = OnceLock::new();
    if let Some(path) = std::env::var_os("GX_HOME_PNG") {
        if SINCE.get_or_init(Instant::now).elapsed().as_secs_f32() > 1.8 {
            if !SENT.swap(true, Ordering::Relaxed) {
                screenshot(ctx, path.into());
            }
        } else {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}
pub(super) fn fail(ctx: &egui::Context, e: &str) {
    if let Some(path) = std::env::var_os("GX_STAGE_PNG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::File::create_new(PathBuf::from(path).with_extension("error")) {
            let _ = f.write_all(e.as_bytes());
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}
impl Capture {
    // Desktop scroll inertia can reach a newly opened QA viewport.
    pub fn fixed_view(&self) -> bool {
        static FIXED: OnceLock<bool> = OnceLock::new();
        *FIXED.get_or_init(|| std::env::var_os("GX_STAGE_PNG").is_some())
    }

    pub fn tick(&mut self, ctx: &egui::Context) {
        if self.sent {
            return;
        }
        if let Some(path) = std::env::var_os("GX_STAGE_PNG") {
            if self
                .since
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_secs_f32()
                > 1.8
            {
                self.sent = true;
                screenshot(ctx, path.into());
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }
    }
}
fn screenshot(ctx: &egui::Context, path: PathBuf) {
    let exit = ctx.clone();
    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
        egui::ScreenshotCallback::new(move |im| {
            if let Ok(file) = std::fs::File::create_new(path) {
                let [w, h] = im.resolution();
                let mut enc = png::Encoder::new(file, w as u32, h as u32);
                enc.set_color(png::ColorType::Rgb);
                if let Ok(mut writer) = enc.write_header() {
                    let rgb = im
                        .pixels()
                        .iter()
                        .flat_map(|p| [p.r(), p.g(), p.b()])
                        .collect::<Vec<_>>();
                    let _ = writer.write_image_data(&rgb);
                }
            }
            exit.send_viewport_cmd(egui::ViewportCommand::Close);
        }),
    ));
}
