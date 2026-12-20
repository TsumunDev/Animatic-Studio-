use crate::{JobResult, Studio, compact::Progress};
use eframe::egui;

#[test]
fn footer_click_cancels_and_displays_confirmed_progress() {
    let ctx = egui::Context::default();
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    let mut studio = Studio::new(&cc, Default::default());
    let progress = Progress::in_folder(Some(std::env::temp_dir()), false).unwrap();
    progress.line(b"GX_STEP 3 64");
    studio.compact_progress = Some(progress.clone());
    studio.exporting = true;

    let draw = |studio: &mut Studio, events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            events,
            ..Default::default()
        };
        let frame = ctx.run_ui(input, |ui| {
            studio.pump(&ctx);
            egui::Panel::bottom("footer").show(ui, |ui| studio.footer(ui));
        });
        let labels: Vec<_> = frame
            .shapes
            .iter()
            .filter_map(|s| {
                if let egui::Shape::Text(t) = &s.shape {
                    Some((
                        t.galley.text().to_owned(),
                        t.visual_bounding_rect().center(),
                    ))
                } else {
                    None
                }
            })
            .collect();
        frame.drop_without_applying_deltas();
        labels
    };
    let labels = draw(&mut studio, vec![]);
    let pos = labels.iter().find(|(s, _)| s == "Annuler").unwrap().1;
    for pressed in [true, false] {
        draw(
            &mut studio,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: Default::default(),
                },
            ],
        );
    }
    assert!(progress.cancelled() && !progress.path().exists());
    let notice = progress.cancellation_notice();
    studio
        .tx
        .send(JobResult::Blend(Err(notice.clone())))
        .unwrap();
    let labels = draw(&mut studio, vec![]);
    assert!(!studio.exporting && studio.compact_progress.is_none());
    assert!(notice.contains("3 / 64") && notice.contains("même dossier"));
    assert!(labels.iter().any(|(s, _)| s == &notice));
}
