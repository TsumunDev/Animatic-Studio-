//! Construct editable stance keys on the existing scene clock.
use super::*;
use std::collections::{BTreeMap, VecDeque};

const MAX_POINTS: usize = 96;
const MAX_ROUTE: f64 = 35.;
const MAX_STEP: f64 = 0.6;
const MAX_VISITED: usize = 1600;
const MAX_GUIDES: usize = 6;
type Cell = (i32, i32);

pub(super) fn heading(from: Point, to: Point) -> f32 {
    ((from[0] - to[0]).atan2(from[2] - to[2]).to_degrees()) as f32
}

fn horizontal(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

fn safe(a: Point, b: Point, ground: &impl Fn(f64, f64) -> Option<f64>) -> bool {
    let n = (horizontal(a, b) * 4.).ceil().max(1.) as u32;
    let mut previous = a[1];
    (1..=n).all(|i| {
        let t = f64::from(i) / f64::from(n);
        let x = a[0] + (b[0] - a[0]) * t;
        let z = a[2] + (b[2] - a[2]) * t;
        let Some(y) = ground(x, z) else { return false };
        let expected = a[1] + (b[1] - a[1]) * t;
        let supported = (y - previous).abs() <= MAX_STEP && (y - expected).abs() <= MAX_STEP;
        previous = y;
        supported
    })
}

fn anchor(c: Cell, ground: &impl Fn(f64, f64) -> Option<f64>) -> Option<Point> {
    let (x, z) = (f64::from(c.0) + 0.5, f64::from(c.1) + 0.5);
    Some([x, ground(x, z)?, z])
}

fn segment(a: Point, b: Point, ground: &impl Fn(f64, f64) -> Option<f64>) -> R<Vec<Point>> {
    if horizontal(a, b) > MAX_ROUTE {
        return Err("Destination trop éloignée du départ.".into());
    }
    if safe(a, b, ground) {
        return Ok(vec![a, b]);
    }
    let locate = |p: Point| (p[0].floor() as i32, p[2].floor() as i32);
    let first = locate(a);
    let last = locate(b);
    if first == last {
        return Err("Le trajet rencontre un relief trop abrupt dans ce bloc.".into());
    }
    let mut parents = BTreeMap::from([(first, first)]);
    let mut pending = VecDeque::from([first]);
    while let Some(cell) = pending.pop_front() {
        if cell == last {
            let mut cursor = cell;
            let mut path = vec![b];
            while cursor != first {
                cursor = parents[&cursor];
                path.push(if cursor == first {
                    a
                } else {
                    anchor(cursor, ground).ok_or("Sol modifié.")?
                });
            }
            path.reverse();
            return Ok(path);
        }
        let Some(at) = (if cell == first {
            Some(a)
        } else {
            anchor(cell, ground)
        }) else {
            continue;
        };
        for (x, z) in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
            let next = (cell.0 + x, cell.1 + z);
            if parents.len() >= MAX_VISITED
                || parents.contains_key(&next)
                || (next.0 - first.0).abs() + (next.1 - first.1).abs() > MAX_ROUTE as i32
            {
                continue;
            }
            let Some(point) = (if next == last {
                Some(b)
            } else {
                anchor(next, ground)
            }) else {
                continue;
            };
            if safe(at, point, ground) {
                parents.insert(next, cell);
                pending.push_back(next);
            }
        }
    }
    Err("Passage bloqué ou hors décor. Ajoute un détour au sol.".into())
}

pub(super) fn solve(
    start: Point,
    destination: Point,
    guides: &[Point],
    ground: impl Fn(f64, f64) -> Option<f64>,
) -> R<Vec<Point>> {
    if guides.len() > MAX_GUIDES
        || horizontal(start, destination) < 0.12
        || ground(start[0], start[2]).is_none_or(|y| (y - start[1]).abs() > MAX_STEP)
    {
        return Err(
            "Le départ et la destination doivent être distincts et soutenus par le décor.".into(),
        );
    }
    let mut points = vec![start];
    let mut length = 0.;
    let mut at = start;
    for target in guides.iter().copied().chain([destination]) {
        let path = segment(at, target, &ground)?;
        let mut i = 0;
        while i + 1 < path.len() {
            let last = (i + 1..path.len())
                .rev()
                .find(|&j| safe(path[i], path[j], &ground))
                .ok_or("Le terrain ne soutient pas ce segment.")?;
            length += horizontal(path[i], path[last]);
            points.push(path[last]);
            i = last;
        }
        at = target;
    }
    if points.len() > MAX_POINTS || length > MAX_ROUTE {
        return Err("Trajet trop long pour une seule action. Prépare deux étapes.".into());
    }
    Ok(points)
}

pub(super) fn build_keys(
    actor: &Item,
    first: u32,
    duration: u32,
    clip: usize,
    speed: f32,
    points: &[Point],
) -> R<Vec<Keyframe>> {
    if actor.locked
        || actor.link.is_some()
        || !actor.actor()
        || !actor.visible
        || clip == 0
        || clip >= actor.clips().len()
        || !speed.is_finite()
        || !(0.5..=4.).contains(&speed)
        || points.len() < 2
        || actor.keys.iter().any(|k| k.at > first)
    {
        return Err(
            "Le trajet exige un acteur visible, un clip et une plage sans clés ultérieures.".into(),
        );
    }
    let mut keys = Vec::with_capacity(points.len());
    let mut t = first;
    let original = actor.sample(first);
    for pair in points.windows(2) {
        let mut key = original.clone();
        key.at = t;
        key.start = first as i32;
        key.pos = pair[0];
        key.yaw = heading(pair[0], pair[1]);
        key.clip = clip;
        key.speed = (speed / 2.2).clamp(0.25, 2.);
        keys.push(key);
        t = t
            .saturating_add((horizontal(pair[0], pair[1]) * 24. / f64::from(speed)).ceil() as u32)
            .max(t + 1);
    }
    if t >= duration || actor.keys.len() + keys.len() + 1 > 256 {
        return Err("L’arrivée dépasse le montage ou la limite de clés. Raccourcis le trajet ou augmente la vitesse.".into());
    }
    let mut last = keys.last().unwrap().clone();
    last.at = t;
    last.start = t as i32;
    last.pos = *points.last().unwrap();
    last.clip = 0;
    last.speed = 1.;
    keys.push(last);
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detours_around_a_step_and_refuses_a_gap() {
        let a = [0.5, 0., 0.5];
        let b = [4.5, 0., 0.5];
        let ground = |x: f64, z: f64| {
            Some(if (2. ..3.).contains(&x) && (0. ..1.).contains(&z) {
                2.
            } else {
                0.
            })
        };
        let path = solve(a, b, &[], ground).unwrap();
        assert!(path.len() > 2);
        assert!(path.windows(2).all(|p| safe(p[0], p[1], &ground)));
        assert!(solve(a, b, &[], |x, _| (!(2. ..3.).contains(&x)).then_some(0.)).is_err());
    }

    #[test]
    fn supports_frames_across_the_cut_and_protects_future_keys() {
        let a = [0.5, 0., 0.5];
        let b = [4.5, 0., 0.5];
        let mut actor = Item::new(1, 0, a);
        let path = solve(a, b, &[], |_, _| Some(0.)).unwrap();
        let keys = build_keys(&actor, 40, 100, 2, 2.2, &path).unwrap();
        let end = keys.last().unwrap().at;
        assert!(end > 48 && end < 100);
        for k in keys {
            let at = k.at;
            actor.insert(k, at);
        }
        assert_eq!(actor.sample(48).clip, 2);
        assert_eq!(actor.sample(end).clip, 0);
        assert_eq!(actor.sample(end).pos, b);
        assert!(build_keys(&actor, 42, 100, 2, 2.2, &path).is_err());
    }
}
