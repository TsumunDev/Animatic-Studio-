//! Java yaw and pitch. Keep positions in f64 until the floating origin is subtracted.
use super::{cameras::View, terrain::Mesh};
use eframe::egui::{self, Key, PointerButton, Rect, Response};

pub fn basis(v: View) -> [[f32; 3]; 3] {
    let (s, c) = v.yaw.to_radians().sin_cos();
    let (p, q) = v.pitch.to_radians().sin_cos();
    [[-c, 0., -s], [-s * p, q, c * p], [-s * q, -p, c * q]]
}
pub(super) fn ray(view: View, uv: egui::Vec2) -> ([f64; 3], [f64; 3]) {
    let [r, u, f] = basis(view);
    let h = if view.ortho {
        view.scale * 0.5
    } else {
        (view.fov.to_radians() / 2.).tan()
    };
    let delta: [f64; 3] = std::array::from_fn(|i| f64::from((uv.x * r[i] - uv.y * u[i]) * h));
    if view.ortho {
        (
            std::array::from_fn(|i| view.eye[i] + delta[i]),
            f.map(f64::from),
        )
    } else {
        (
            view.eye,
            std::array::from_fn(|i| f64::from(f[i]) + delta[i]),
        )
    }
}
/// Centre a point without changing the lens or moving through the selected surface.
pub(super) fn pivot(view: &mut View, orbit: &mut f32, point: [f64; 3]) -> bool {
    let forward = basis(*view)[2].map(f64::from);
    let depth = (0..3)
        .map(|a| (point[a] - view.eye[a]) * forward[a])
        .sum::<f64>();
    if !(0.05..=2048.).contains(&depth) {
        return false;
    }
    let distance = depth.max(0.4);
    let next = View {
        eye: std::array::from_fn(|a| point[a] - forward[a] * distance),
        ..*view
    };
    if next.validate().is_err() {
        return false;
    }
    *view = next;
    *orbit = distance as f32;
    true
}
fn shift(v: &mut View, axis: [f32; 3], d: f32) {
    for (a, e) in axis.iter().zip(v.eye.iter_mut()) {
        *e += f64::from(a * d)
    }
}
pub fn overview(mesh: &Mesh, origin: [i32; 3]) -> (View, f32) {
    let span = (mesh.max[0] - mesh.min[0])
        .max(mesh.max[2] - mesh.min[2])
        .max(6.);
    let mut target: [f32; 3] = std::array::from_fn(|i| (mesh.min[i] + mesh.max[i]) * 0.5);
    // Frame the top of the set. Underground depth should not pull the eye below the surface.
    // Use the median surface across the central tiles so one mountain or tall tower
    // cannot aim the camera at empty sky.
    let mut tops = [f32::NEG_INFINITY; 81];
    for v in &mesh.vertices {
        let [x, y, z] = v.position;
        let cell = |offset: f32| (offset * 15.0 / span + 4.5).floor() as i32;
        let (i, j) = (cell(x - target[0]), cell(z - target[2]));
        if (0..9).contains(&i) && (0..9).contains(&j) {
            let t = &mut tops[(i + 9 * j) as usize];
            *t = t.max(y);
        }
    }
    tops.sort_unstable_by(f32::total_cmp);
    let valid = &tops[tops.partition_point(|v| !v.is_finite())..];
    target[1] = valid.get(valid.len() / 2).copied().unwrap_or(mesh.max[1]) - 0.03 * span;
    let mut view = View {
        eye: std::array::from_fn(|i| f64::from(origin[i]) + f64::from(target[i])),
        yaw: -28.,
        pitch: 33.,
        scale: span * 0.93,
        ..Default::default()
    };
    let dist = span * 0.64;
    let f = basis(view)[2];
    shift(&mut view, f, -dist);
    (view, dist)
}
pub fn navigate(response: &Response, view: &mut View, orbit: &mut f32, speed: f32) {
    let ctx = &response.ctx;
    let secondary = response.dragged_by(PointerButton::Secondary);
    if !response.hovered() && !response.dragged() {
        return;
    }
    let before = *view;
    let m = response.drag_delta();
    let rotating = response.dragged_by(PointerButton::Primary);
    let [right, up, forward] = basis(*view);
    if rotating || secondary {
        if rotating {
            shift(view, forward, *orbit)
        }
        let sign = if rotating { -1. } else { 1. };
        view.yaw = (view.yaw + sign * m.x * 0.23 + 180.).rem_euclid(360.) - 180.;
        view.pitch = (view.pitch + sign * m.y * 0.23).clamp(-89.95, 89.95);
        if rotating {
            let axis = basis(*view)[2];
            shift(view, axis, -*orbit)
        }
    } else if response.dragged_by(PointerButton::Middle) {
        let k = if view.ortho { view.scale } else { *orbit } / response.rect.height().max(1.);
        shift(view, right, -k * m.x);
        shift(view, up, k * m.y)
    }
    let keys = !ctx.egui_wants_keyboard_input() && !crate::studio::theme::settings_open(ctx);
    ctx.input(|i| {
        let wheel = i.smooth_scroll_delta.y;
        if wheel.abs() > 0.01 {
            let factor = (-wheel * 0.004).clamp(-1., 1.).exp();
            if view.ortho {
                view.scale = (view.scale * factor).clamp(0.05, 4096.)
            } else {
                let next = (*orbit * factor).clamp(0.4, 2048.);
                shift(view, forward, *orbit - next);
                *orbit = next;
            }
        }
        if keys && !i.modifiers.command && !i.modifiers.alt {
            let down = |k| f32::from(i.key_down(k));
            let dt =
                i.stable_dt.clamp(0.001, 0.06) * speed * if i.modifiers.shift { 4. } else { 1. };
            let a = down(Key::W).max(down(Key::Z)).max(down(Key::ArrowUp))
                - down(Key::S).max(down(Key::ArrowDown));
            let b = down(Key::D).max(down(Key::ArrowRight))
                - down(Key::A).max(down(Key::Q)).max(down(Key::ArrowLeft));
            let c = down(Key::E).max(down(Key::PageUp)) - down(Key::R).max(down(Key::PageDown));
            shift(view, forward, a * dt);
            shift(view, right, b * dt);
            view.eye[1] += f64::from(c * dt);
        }
    });
    if view.validate().is_err() {
        *view = before
    }
    if *view != before {
        ctx.request_repaint();
    }
}
pub fn fit(rect: Rect, aspect: f32) -> Rect {
    let h = rect.height().min(rect.width() / aspect).max(0.);
    Rect::from_center_size(rect.center(), egui::vec2(h * aspect, h))
}
pub fn project(view: View, point: [f64; 3], rect: Rect) -> Option<egui::Pos2> {
    let [r, u, f] = basis(view);
    let dot = |axis: [f32; 3]| {
        (0..3)
            .map(|i| (point[i] - view.eye[i]) as f32 * axis[i])
            .sum::<f32>()
    };
    let z = dot(f);
    if z < 0.05 {
        return None;
    }
    let height = if view.ortho {
        view.scale
    } else {
        2. * z * (view.fov.to_radians() / 2.).tan()
    };
    Some(rect.center() + egui::vec2(dot(r), -dot(u)) * (rect.height() / height))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orbit_preserves_lens_and_centers_a_step() {
        for ortho in [true, false] {
            let mut view = View {
                eye: [-2., 3., -4.],
                yaw: -19.,
                pitch: 23.,
                ortho,
                ..Default::default()
            };
            let original = view;
            let mut distance = 22.;
            let point = [-0.25, 0.5, 0.25];
            assert!(pivot(&mut view, &mut distance, point));
            assert_eq!(
                View {
                    eye: original.eye,
                    ..view
                },
                original
            );
            let r = fit(
                Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024., 800.)),
                view.aspect,
            );
            assert!(project(view, point, r).unwrap().distance(r.center()) < 0.001);
            let before = (view, distance);
            assert!(!pivot(&mut view, &mut distance, [0., 0., -50.]));
            assert_eq!((view, distance), before);
        }
    }
    #[test]
    fn projection_matches_java_axes_and_portrait() {
        let rect = fit(
            Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 800.)),
            0.5,
        );
        assert_eq!(rect.width(), 400.);
        let v = View {
            aspect: 0.5,
            fov: 90.,
            ..Default::default()
        };
        assert!(project(v, [0., 0., -1.], rect).is_none());
        assert_eq!(project(v, [0., 0., 5.], rect), Some(rect.center()));
        let p = project(v, [-2., 2., 8.], rect).unwrap();
        assert!((p.x - rect.center().x - 100.).abs() < 0.01 && (p.y - 300.).abs() < 0.01);
        let o = View {
            ortho: true,
            scale: 16.,
            ..v
        };
        assert_eq!(project(o, [-2., 2., 80.], rect), Some(p));
    }

    #[test]
    fn drag_orbits_while_right_drag_looks_from_the_same_eye() {
        use egui::{Event, Modifiers, RawInput, Sense, pos2, vec2};
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(900., 620.));
        let mut v = View::default();
        let mut orbit = 12.;
        let mut frame = |events: Vec<Event>| {
            ctx.run_ui(
                RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let (_, r) =
                        ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                    navigate(&r, &mut v, &mut orbit, 10.);
                },
            )
            .drop_without_applying_deltas();
            v
        };
        let button = |pos, button, pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let a = pos2(300., 200.);
        let b = pos2(420., 250.);
        frame(vec![]);
        frame(vec![
            Event::PointerMoved(a),
            button(a, PointerButton::Primary, true),
        ]);
        let moved = frame(vec![Event::PointerMoved(b)]);
        assert!(moved.eye[0].abs() > 1.);
        let mut pivot = moved;
        shift(&mut pivot, basis(moved)[2], 12.);
        for (x, y) in pivot.eye.into_iter().zip([0., 0., 12.]) {
            assert!((x - y).abs() < 0.0001);
        }
        frame(vec![button(b, PointerButton::Primary, false)]);
        frame(vec![button(b, PointerButton::Secondary, true)]);
        let turned = frame(vec![Event::PointerMoved(a)]);
        assert_eq!(turned.eye, moved.eye);
        assert_ne!(turned.yaw, moved.yaw);
        assert_ne!(turned.pitch, moved.pitch);
    }
}
