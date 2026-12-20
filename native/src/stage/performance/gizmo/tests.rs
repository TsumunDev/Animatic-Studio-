use super::*;
use crate::stage::performance::{Link, validate_root_pose};
use eframe::egui::{Pos2, vec2};

fn viewport() -> (View, Rect) {
    let view = View {
        ortho: true,
        scale: 8.,
        ..Default::default()
    };
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(800., 400.));
    (view, rect)
}

fn drag_at(item: &Item, frame: u32) -> Drag {
    let (view, rect) = viewport();
    let tip = Handles::new(view, rect, item.sample(frame).pos, 0., false).axes[0]
        .unwrap()
        .tip;
    Drag::start(item, frame, view, rect, false, tip).unwrap()
}

#[test]
fn preview_does_not_change_board_and_commit_has_one_undo_entry() {
    let mut board = Board::default();
    let mut actor = Item::new(1, 0, [0.25, 1., 8.]);
    let mut end = actor.keys[0].clone();
    end.pos[1] = 4.;
    end.yaw = 45.;
    end.speed = 2.;
    actor.insert(end, 30);
    board.doc.cut.cast.items.push(actor);
    board.doc.cut.cast.next = 2;
    board.seek(10);
    let initial = board.doc.cut.cast.clone();
    let mut drag = drag_at(&initial.items[0], 10);
    let at = drag.pointer();
    let (_, rect) = viewport();
    drag.update(rect, at - vec2(10., 0.), false);
    assert!((drag.position()[0] - 0.45).abs() < 0.0001);
    drag.update(rect, at - vec2(36., 0.), true);
    assert_eq!(drag.position(), [1., 2., 8.]);
    assert_eq!(board.doc.cut.cast, initial);
    drag.commit(&mut board);

    let mut expected = initial.items[0].sample(10);
    expected.pos[0] = 1.;
    expected.at = 10;
    let actor = &board.doc.cut.cast.items[0];
    assert_eq!(actor.keys[1], expected);
    assert_eq!(actor.keys[0], initial.items[0].keys[0]);
    assert_eq!(actor.keys[2], initial.items[0].keys[1]);
    board.undo(false);
    assert_eq!(board.doc.cut.cast, initial);
    board.undo(true);
    assert_eq!(board.doc.cut.cast.items[0].keys[1], expected);
}

#[test]
fn clicking_a_handle_creates_no_key_or_grid_jump() {
    let mut board = Board::default();
    board.doc.cut.cast.next = 2;
    board
        .doc
        .cut
        .cast
        .items
        .push(Item::new(1, 0, [0.25, 1., 8.]));
    board.seek(10);
    let initial = board.doc.cut.cast.clone();
    let mut drag = drag_at(&initial.items[0], 10);
    drag.update(viewport().1, drag.pointer() - vec2(2., 0.), true);
    drag.commit(&mut board);
    assert_eq!(board.doc.cut.cast, initial);
}

#[test]
fn attachments_preview_with_parent_and_props_keep_the_static_key() {
    let mut actor = Item::new(1, 0, [0., 1., 8.]);
    let mut prop = Item::new(2, 3, [0., 1., 8.]);
    let mut drag = drag_at(&actor, 10);
    drag.update(viewport().1, drag.pointer() - vec2(50., 0.), false);
    use crate::stage::performance::{Cast, RootPreview};
    let mut cast = Cast::default();
    cast.items.push(actor.clone());
    let preview = Some(RootPreview {
        id: actor.id,
        pos: drag.position(),
        yaw: 40.,
        scale: None,
        rotations: &[],
    });
    assert_ne!(
        cast.evaluate(&actor, 10).1,
        cast.evaluate_preview(&actor, 10, preview).1
    );
    assert_eq!(
        cast.evaluate(&prop, 10).1,
        cast.evaluate_preview(&prop, 10, preview).1
    );
    let pos = drag.position();
    prop.update_root_at(10, pos, 0.).unwrap();
    assert_eq!(prop.keys.len(), 1);
    assert_eq!((prop.keys[0].at, prop.keys[0].pos), (0, pos));

    prop.link = Some(Link {
        target: 1,
        bone: 0,
        offset: [0.; 3],
    });
    let joints = cast.evaluate_preview(&prop, 10, preview).1;
    assert_ne!(cast.evaluate(&prop, 10).1, joints);
    cast.items[0].set_root_pose_at(10, pos, 40.).unwrap();
    assert_eq!(cast.evaluate(&prop, 10).1, joints);
    assert!(prop.update_root_at(10, [2., 1., 8.], 0.).is_err());
    actor.locked = true;
    assert!(!drag.matches(&actor, 10));
    assert!(actor.set_root_pose_at(10, pos, 0.).is_err());
    actor.locked = false;
    actor.visible = false;
    assert!(!drag.matches(&actor, 10));
    assert!(actor.set_root_pose_at(10, pos, 0.).is_err());
    actor.visible = true;
    assert!(!drag.matches(&actor, 11));
}

#[test]
fn pose_limits_reject_non_finite_values() {
    assert!(validate_root_pose(ROOT_LIMITS, 720.).is_ok());
    assert!(validate_root_pose([f64::NAN, 1., 8.], 0.).is_err());
    assert!(validate_root_pose([0., 4096.25, 8.], 0.).is_err());
    assert!(validate_root_pose([0., 1., 8.], f32::INFINITY).is_err());
}

#[test]
fn egui_press_drag_release_moves_actor_and_never_orbits() {
    use eframe::egui::{Context, Event, Modifiers, PointerButton, RawInput, Sense};
    let mut board = Board::default();
    board.doc.cut.cast.next = 2;
    board.doc.cut.cast.items.push(Item::new(1, 0, [0., 0., 8.]));
    board.seek(15);
    let ctx = Context::default();
    let mut gizmo = Gizmo::default();
    let mut view = View {
        ortho: true,
        scale: 8.,
        ..Default::default()
    };
    let before = view;
    let mut orbit = 12.;
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(900., 620.));
    let mut tip = Pos2::ZERO;
    let mut tick = |events: Vec<Event>, snap: bool| {
        let mut captured = false;
        ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events,
                focused: true,
                ..Default::default()
            },
            |ui| {
                ui.input_mut(|input| input.modifiers.shift = snap);
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                let inner = crate::stage::motion::fit(rect, view.aspect);
                tip = Handles::new(view, inner, [0., 0., 8.], 0., false).axes[0]
                    .unwrap()
                    .tip;
                captured = gizmo.input(&mut board, Some(1), view, inner, &response, |_, _| None);
                if !captured {
                    crate::stage::motion::navigate(&response, &mut view, &mut orbit, 10.);
                }
            },
        )
        .drop_without_applying_deltas();
        (tip, captured, board.doc.cut.cast.items[0].sample(15).pos)
    };
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let (a, _, _) = tick(vec![], false);
    let b = a - vec2(74., 0.);
    assert!(tick(vec![Event::PointerMoved(a), button(a, true)], false).1);
    let (_, held, pos) = tick(vec![Event::PointerMoved(b)], true);
    assert!(held);
    assert_eq!(pos, [0., 0., 8.]);
    let (_, released, pos) = tick(vec![button(b, false)], true);
    assert!(released);
    assert_eq!(pos, [1., 0., 8.]);
    assert_eq!(view, before);
    board.undo(false);
    assert_eq!(board.doc.cut.cast.items[0].keys.len(), 1);
}

#[test]
fn local_axis_recovers_rotated_displacement_in_both_projections() {
    use crate::stage::motion::project;
    let (mut view, rect) = viewport();
    let root = [30_000_000., 50., -29_000_000.];
    view.eye = [29_999_994., 54., -29_000_007.];
    view.yaw = -42.;
    view.pitch = 24.;
    for ortho in [false, true] {
        view.ortho = ortho;
        let handles = Handles::new(view, rect, root, 31., true);
        let local_x = handles.axes[0].unwrap();
        assert!(local_x.axis[2] < -0.5);
        for guide in handles.axes.into_iter().flatten() {
            for delta in [-2., 0.25, 3.] {
                let position = std::array::from_fn(|i| root[i] + guide.axis[i] * delta);
                let travel = project(view, position, rect).unwrap() - guide.center;
                assert!((guide.displacement(travel).unwrap() - delta).abs() < 0.0001);
            }
        }
        let world_x = Handles::new(view, rect, root, 31., false).axes[0].unwrap();
        assert_eq!(world_x.axis, [1., 0., 0.]);
    }
}

#[test]
fn yaw_passes_the_wrap_boundary_and_a_full_turn_creates_no_key() {
    use crate::stage::performance::{Cast, RootPreview};
    let (view, rect) = viewport();
    let mut actor = Item::new(1, 0, [0., 0., 8.]);
    actor.keys[0].yaw = 710.;
    let ring = Handles::new(view, rect, actor.keys[0].pos, 710., false)
        .ring
        .unwrap();
    let at = |degrees: f32| ring.point(degrees.to_radians());
    let mut drag = Drag::start(&actor, 10, view, rect, false, at(170.)).unwrap();

    assert!(drag.update(rect, at(-165.), true));
    assert_eq!(drag.delta(), 30.);
    assert_eq!(drag.yaw(), 20.);
    assert_eq!(drag.position(), actor.keys[0].pos);

    let mut attachment = Item::new(2, 3, [0.; 3]);
    attachment.link = Some(Link {
        target: 1,
        bone: 0,
        offset: [1., 0., 0.],
    });
    let mut cast = Cast {
        items: vec![actor.clone(), attachment.clone()],
        next: 3,
        ..Default::default()
    };
    let preview = RootPreview {
        id: actor.id,
        pos: drag.position(),
        yaw: drag.yaw(),
        scale: None,
        rotations: &[],
    };
    let attached = cast.evaluate_preview(&attachment, 10, Some(preview)).1;
    assert_ne!(cast.evaluate(&attachment, 10).1, attached);
    cast.items[0]
        .update_root_at(10, drag.position(), drag.yaw())
        .unwrap();
    assert_eq!(cast.evaluate(&attachment, 10).1, attached);

    for degrees in [-100., -20., 60., 130., 170.] {
        assert!(drag.update(rect, at(degrees), true));
    }
    assert_eq!(drag.delta(), 360.);
    assert_eq!(drag.yaw(), actor.keys[0].yaw);
}

#[test]
fn articulated_pose_applies_one_complete_key_and_preview_matches_attachment() {
    use crate::stage::performance::{Cast, RootPreview};
    let mut board = Board::default();
    let actor = Item::new(1, 0, [0., 1., 8.]);
    let frame = 10;
    let bone = actor
        .articulations(frame)
        .into_iter()
        .find(|bone| bone.parent.is_some())
        .unwrap();
    let rotations = [(bone.id, [0., 35., 0.])];
    let mut prop = Item::new(2, 3, [0.; 3]);
    prop.link = Some(Link {
        target: actor.id,
        bone: bone.id,
        offset: [1., 0., 0.],
    });
    let original = Cast {
        items: vec![actor, prop.clone()],
        next: 3,
        ..Default::default()
    };
    board.doc.cut.cast = original.clone();
    board.seek(frame);
    let pos = [0.5, 1., 8.];
    let yaw = 15.;
    let preview = RootPreview {
        id: 1,
        pos,
        yaw,
        scale: None,
        rotations: &rotations,
    };
    let joints = original.evaluate_preview(&prop, frame, Some(preview)).1;
    board.edit(false, |cut, _| {
        cut.cast.items[0].set_articulated_pose_at(frame, Some((pos, yaw)), &rotations)
    });
    let cast = &board.doc.cut.cast;
    assert_eq!(cast.items[0].keys.len(), 2);
    assert_eq!(cast.items[0].sample(frame).angle(bone.id), rotations[0].1);
    assert_eq!(cast.evaluate(&prop, frame).1, joints);
    board.undo(false);
    assert_eq!(board.doc.cut.cast, original);

    let actor = &mut board.doc.cut.cast.items[0];
    assert!(
        actor
            .set_articulated_pose_at(frame, Some((pos, yaw)), &[rotations[0]; 2])
            .is_err()
    );
    assert_eq!(actor, &original.items[0]);
    actor
        .set_articulated_pose_at(frame, None, &[(bone.id, [0.; 3])])
        .unwrap();
    assert_eq!(actor, &original.items[0]);
}

#[test]
fn egui_yaw_survives_relayout_but_escape_and_outside_release_discard_it() {
    use eframe::egui::{
        CentralPanel, Context, Event, Event::PointerMoved, Modifiers, PointerButton, RawInput,
        Sense,
    };
    use projection::RING_RADIUS;

    let mut board = Board::default();
    board.doc.cut.cast.next = 2;
    board.doc.cut.cast.items.push(Item::new(1, 3, [0., 0., 8.]));
    board.seek(15);
    let ctx = Context::default();
    let mut gizmo = Gizmo::default();
    let (view, screen) = viewport();
    let mut tick = |screen: Rect, events, snap| {
        let mut captured = false;
        let mut center = Pos2::ZERO;
        ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events,
                focused: true,
                ..Default::default()
            },
            |ui| {
                ui.input_mut(|input| input.modifiers.shift = snap);
                CentralPanel::default().show(ui, |ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                    let inner = crate::stage::motion::fit(rect, view.aspect);
                    center = inner.center();
                    captured =
                        gizmo.input(&mut board, Some(1), view, inner, &response, |_, _| None);
                });
            },
        )
        .drop_without_applying_deltas();
        let preview = gizmo.drag.as_ref().map(Drag::yaw);
        (
            center,
            captured,
            preview,
            board.doc.cut.cast.items[0].keys[0].yaw,
        )
    };
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers {
            shift: true,
            ..Modifiers::NONE
        },
    };
    let resized = Rect::from_min_size(screen.min, screen.size() + vec2(20., 28.));
    let start = tick(screen, vec![], false).0 + vec2(RING_RADIUS, 0.);
    let press = tick(screen, vec![PointerMoved(start), button(start, true)], true);
    assert!(press.1);
    let half = tick(screen, vec![PointerMoved(start + vec2(-22., 54.))], true);
    assert_eq!((half.2, half.3), (Some(45.), 0.));
    let held = tick(resized, vec![], true);
    assert_eq!((held.2, held.3), (Some(45.), 0.));
    let end = held.0 + vec2(0., RING_RADIUS);
    let released = tick(resized, vec![button(end, false)], true);
    assert!(released.1);
    assert_eq!((released.2, released.3), (None, 90.));

    let start = held.0 + vec2(RING_RADIUS, 0.);
    assert!(
        tick(
            resized,
            vec![PointerMoved(start), button(start, true)],
            true
        )
        .1
    );
    assert!(tick(resized, vec![PointerMoved(end)], true).2.is_some());
    let cancelled = tick(
        resized,
        vec![Event::Key {
            key: super::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        false,
    );
    assert_eq!((cancelled.2, cancelled.3), (None, 90.));
    assert!(tick(resized, vec![button(end, false)], false).1);

    assert!(
        tick(
            resized,
            vec![PointerMoved(start), button(start, true)],
            true
        )
        .1
    );
    let outside = resized.right_bottom() + vec2(10., 10.);
    let discarded = tick(
        resized,
        vec![button(outside, false), PointerMoved(end)],
        true,
    );
    assert!(discarded.1);
    assert_eq!((discarded.2, discarded.3), (None, 90.));

    assert_eq!(board.doc.cut.cast.items[0].keys.len(), 1);
    assert_eq!(board.doc.cut.cast.items[0].keys[0].at, 0);
    board.undo(false);
    assert_eq!(board.doc.cut.cast.items[0].keys[0].yaw, 0.);
}
