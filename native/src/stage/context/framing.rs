//! Read-only diagnostics derived from one shared packet. A root can be outside
//! the picture while a raised hand or the entire upper body is still visible.
use super::*;

fn aperture(view: Option<View>, p: [f64; 3]) -> Option<&'static str> {
    let v = view?;
    v.validate().ok()?;
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(v.aspect, 1.));
    Some(match motion::project(v, p, rect) {
        None => "behind_or_near",
        Some(pos) if rect.contains(pos) => "inside",
        Some(_) => "outside",
    })
}

fn contains_xz(chunks: [i32; 4], blocks: Option<[i32; 4]>, p: [f64; 3]) -> bool {
    let (b, unit) = blocks.map_or((chunks, 16.), |bounds| (bounds, 1.));
    [p[0], p[2]]
        .into_iter()
        .enumerate()
        .all(|(i, x)| (f64::from(b[i]) * unit..(f64::from(b[i + 2]) + 1.) * unit).contains(&x))
}

pub(super) fn root(scene: &Scene, item: &Subject) -> Value {
    let p = item.position;
    json!({
        "inside_terrain_xz":contains_xz(scene.chunks,scene.blocks,p),
        "free":aperture(scene.free,p),
        "monitor":aperture(scene.monitor.as_ref().map(|c|c.view),p)
    })
}

pub(super) fn compare(shots: &Value, cameras: &Value) -> R<Value> {
    let Some(shots) = shots.as_array().filter(|s| s.len() <= 160) else {
        return Err("Découpage invalide.".into());
    };
    let mut registry = std::collections::BTreeMap::new();
    if let Some(rows) = cameras.as_array() {
        for c in rows {
            let id = c["id"].as_u64().ok_or("Caméra invalide.")?;
            let rev = c["revision"]
                .as_u64()
                .ok_or("Révision de caméra absente.")?;
            if registry.insert(id, rev).is_some() {
                return Err("Caméra ambiguë.".into());
            }
        }
    }
    let mut out = Vec::with_capacity(shots.len());
    for shot in shots {
        let id = shot["camera_id"]
            .as_u64()
            .ok_or("Caméra de plan absente.")?;
        let revision = shot["camera_revision"]
            .as_u64()
            .ok_or("Révision du plan absente.")?;
        let registered = registry.get(&id).copied();
        let status = match registered {
            Some(r) if r == revision => "same_revision",
            Some(_) => "different_revision",
            None if cameras.is_array() => "unregistered",
            None => "unknown",
        };
        let mut row = shot.clone();
        row["start_camera_status"] = json!(status);
        row["registered_revision"] = json!(registered);
        out.push(row);
    }
    Ok(Value::Array(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn framing_uses_the_camera_lens_and_signed_block_bounds() {
        let view = View::default();
        assert_eq!(aperture(Some(view), [0., 0., 4.]), Some("inside"));
        assert_eq!(aperture(Some(view), [0., 0., -1.]), Some("behind_or_near"));
        assert_eq!(
            aperture(
                Some(View {
                    aspect: 0.5,
                    ..view
                }),
                [2., 0., 4.]
            ),
            Some("outside")
        );
        assert_eq!(
            aperture(
                Some(View {
                    ortho: true,
                    scale: 6.,
                    ..view
                }),
                [2., 0., 4.]
            ),
            Some("inside")
        );
        assert_eq!(aperture(None, [0.; 3]), None);
        let chunks = [-1, -1, 0, 0];
        assert!(contains_xz(chunks, None, [-16., 0., 15.99]));
        assert!(!contains_xz(chunks, None, [16., 0., -1.]));
        assert!(!contains_xz(chunks, Some([-1, -1, 0, 0]), [1., 0., 0.]));
    }
    #[test]
    fn revisions_do_not_retarget_the_shot() {
        let shots = json!([{"camera_id":9,"camera_revision":3}]);
        for (cameras, status) in [
            (json!([{"id":9,"revision":3}]), "same_revision"),
            (json!([{"id":9,"revision":4}]), "different_revision"),
            (json!([{"id":10,"revision":3}]), "unregistered"),
            (Value::Null, "unknown"),
        ] {
            let result = compare(&shots, &cameras).unwrap();
            assert_eq!(result[0]["start_camera_status"], status);
            assert_eq!(result[0]["camera_revision"], 3);
        }
        assert!(
            compare(
                &shots,
                &json!([{"id":9,"revision":3},{"id":9,"revision":4}])
            )
            .is_err()
        );
    }
}
