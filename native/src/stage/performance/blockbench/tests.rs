use super::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::Write,
    time::SystemTime,
};

fn fixture() -> Value {
    json!({
        "meta": {"format_version": "5.0"},
        "elements": [{"type": "cube", "uuid": "box", "from": [0, 0, 0], "to": [16, 8, 4], "color": 2}],
        "groups": [
            {"uuid": "arm", "name": "Bras", "origin": [4, 8, 0], "rotation": [5, 0, 0]},
            {"uuid": "body", "name": "Corps", "origin": [0, 0, 0]}
        ],
        "outliner": [{"uuid": "body", "children": [{"uuid": "arm", "children": ["box"]}]}],
        "textures": [{"path": "missing-texture.png"}],
        "animations": [{"name": "Salut", "loop": "loop", "length": 2, "animators": {"arm": {
            "type": "bone", "keyframes": [
                {"channel": "rotation", "time": 1, "interpolation": "linear", "data_points": [{"x": "90", "y": 20, "z": 0}]},
                {"channel": "rotation", "time": 0, "interpolation": "linear", "data_points": [{"x": "0", "y": 0, "z": 0}]}
            ]
        }}}]
    })
}

fn asset(value: &Value) -> Result<Asset, String> {
    source::parse("Éclaireur", &serde_json::to_vec(value).unwrap())
}

#[test]
fn clip_range_reverse_and_end_modes_do_not_retime_the_source() {
    let mut model = asset(&fixture()).unwrap();
    let source = model.clone();
    model.animations[0].window = Some([0.25, 0.75]);
    model.animations[0].reverse = true;
    assert_eq!(model.sample(1, 0.), source.sample(1, 0.75));
    assert_eq!(model.sample(1, 0.625), source.sample(1, 0.625));
    model.animations[0].playback = Playback::Hold;
    assert_eq!(model.sample(1, 5.), source.sample(1, 0.25));
    model.animations[0].playback = Playback::Once;
    assert_eq!(model.once_length(1), Some(0.5));
    assert_eq!(model.sample(1, 0.51), source.sample(0, 0.));
    let reopened: Asset = serde_json::from_slice(&serde_json::to_vec(&model).unwrap()).unwrap();
    assert_eq!(reopened, model);
    model.animations[0].window = Some([0.75, 0.25]);
    assert!(model.validate().is_err());
}

#[test]
fn playback_changes_only_the_selected_instance_and_preserves_the_source() {
    use super::super::Item;
    let original = asset(&fixture()).unwrap();
    let mut item = Item::new(1, 0, [0.; 3]);
    item.asset = Some(original.clone());
    let mut key = item.keys[0].clone();
    key.clip = 1;
    key.start = 7;
    key.speed = 1.7;
    assert_eq!(item.once_span(&key), None);
    *item.asset.as_mut().unwrap().playback_mut(1).unwrap() = Playback::Once;
    assert_eq!(item.once_span(&key), Some([7, 36]));
    assert_eq!(item.rig(1, 2.5), item.rig(0, 0.));
    *item.asset.as_mut().unwrap().playback_mut(1).unwrap() = Playback::Hold;
    assert_eq!(item.once_span(&key), None);
    assert_eq!(item.rig(1, 2.5), item.rig(1, 2.));
    assert_ne!(item.rig(1, 2.5), original.sample(1, 2.5));
    let saved = serde_json::to_vec(&item).unwrap();
    let restored: Item = serde_json::from_slice(&saved).unwrap();
    assert_eq!(restored.rig(1, 2.5), item.rig(1, 2.5));
    assert_eq!(restored.asset.unwrap().digest(), original.digest());
}

#[test]
fn selected_clip_is_complete_and_other_expressions_are_inert() {
    let mut value = fixture();
    let mut bad = value["animations"][0].clone();
    bad["name"] = json!("Expression");
    bad["animators"]["arm"]["keyframes"][0]["data_points"][0]["x"] = json!("query.anim_time");
    value["animations"].as_array_mut().unwrap().insert(0, bad);
    let bytes = serde_json::to_vec(&value).unwrap();
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    let catalog = Catalog::from_bytes("Test", bytes).unwrap();
    assert!(catalog.import(None).is_err());
    assert!(catalog.import(Some(0)).is_err());
    assert_eq!(catalog.neutral().unwrap().clips(), [NEUTRAL]);
    assert!(catalog.import(Some(2)).is_err());
    let selected = catalog.import(Some(1)).unwrap();
    assert_eq!(selected.digest(), digest);
    assert_eq!(selected.clips(), [NEUTRAL, "Salut"]);
    assert_eq!(selected.animations[0].tracks[0].keys.len(), 2);
    value["animations"][0]["name"] = json!("Salut");
    assert!(Catalog::from_bytes("Test", serde_json::to_vec(&value).unwrap()).is_err());
}

#[test]
fn catalog_limits_refuse_excess_rows_and_keys_without_truncating() {
    let mut value = fixture();
    let first = value["animations"][0].clone();
    value["animations"] = Value::Array(
        (0..257)
            .map(|i| json!({"name":format!("clip-{i}")}))
            .collect(),
    );
    assert!(Catalog::from_bytes("Test", serde_json::to_vec(&value).unwrap()).is_err());
    value["animations"].as_array_mut().unwrap().pop();
    value["animations"][0] = first;
    let catalog = Catalog::from_bytes("Test", serde_json::to_vec(&value).unwrap()).unwrap();
    assert!(catalog.import(None).is_err());
    assert_eq!(catalog.import(Some(0)).unwrap().clips(), [NEUTRAL, "Salut"]);
    assert_eq!(catalog.neutral().unwrap().clips(), [NEUTRAL]);
    let keys = value["animations"][0]["animators"]["arm"]["keyframes"]
        .as_array_mut()
        .unwrap();
    keys.resize(MAX_KEYS + 1, keys[0].clone());
    let catalog = Catalog::from_bytes("Test", serde_json::to_vec(&value).unwrap()).unwrap();
    assert!(
        catalog
            .import(Some(0))
            .unwrap_err()
            .contains(&MAX_KEYS.to_string())
    );
}

#[test]
#[ignore = "set GEONEXIS_BBMODEL_DIR to the local player model directory"]
fn studio_selected_clips() {
    use super::super::{Cast, Item};
    let root = std::path::PathBuf::from(
        std::env::var_os("GEONEXIS_BBMODEL_DIR").expect("GEONEXIS_BBMODEL_DIR"),
    );
    for (actor, name, count, bones, cubes) in [
        ("Tsumun", "P09_chercher", 1095, 15, 16),
        ("Lye", "P06_quiche", 611, 13, 12),
    ] {
        let catalog = Catalog::open(&root.join(format!("{actor}.bbmodel"))).unwrap();
        let neutral = catalog.neutral().unwrap();
        assert_eq!(neutral.clips(), [NEUTRAL]);
        assert_eq!(neutral.images.len(), 1);
        assert_eq!(neutral.bones.len(), bones);
        assert!(catalog.import(None).is_err());
        let selected = catalog
            .import(Some(catalog.find(name).expect("missing clip")))
            .unwrap();
        assert_eq!(selected.clips(), [NEUTRAL, name]);
        assert_eq!(selected.bones.len(), bones);
        assert_eq!(selected.cubes.len(), cubes);
        assert_eq!(selected.images.len(), 1);
        assert_eq!(
            selected.animations[0]
                .tracks
                .iter()
                .map(|t| t.keys.len())
                .sum::<usize>(),
            count
        );
        let saved = serde_json::to_vec(&selected).unwrap();
        drop(catalog);
        let restored: Asset = serde_json::from_slice(&saved).unwrap();
        restored.validate().unwrap();
        assert_eq!(selected, restored);
        let mut item = Item::new(1, 0, [0.; 3]);
        item.keys[0].clip = 1;
        item.asset = Some(restored.clone());
        let mut cast = Cast::default();
        cast.items.push(item);
        cast.next = 2;
        cast.validate().unwrap();
        let sampled = cast.evaluate(&cast.items[0], 12).0;
        let head = sampled
            .bones
            .iter()
            .find(|bone| bone.name == "head")
            .unwrap();
        let expected = if actor == "Tsumun" { 2.2963 } else { 16.77843 };
        assert!((head.rotation[0] - expected).abs() < 0.0001);
        assert_ne!(restored.sample(1, 0.), restored.sample(1, 0.5));
    }
}

#[test]
fn loads_a_regular_local_file_and_hashes_the_selected_bytes() {
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path =
        std::env::temp_dir().join(format!("gx-bbmodel-{}-{now}.bbmodel", std::process::id()));
    let bytes = serde_json::to_vec(&fixture()).unwrap();
    let mut file = File::create_new(&path).unwrap();
    file.write_all(&bytes).unwrap();
    drop(file);
    let result = Asset::load(&path);
    fs::remove_file(path).unwrap();
    let model = result.unwrap();
    assert_eq!(model.digest, <[u8; 32]>::from(Sha256::digest(&bytes)));
    assert!(Asset::load(Path::new("relative.bbmodel")).is_err());
}

#[test]
fn reads_modern_outliner_and_samples_linear_loop() {
    let imported = asset(&fixture()).unwrap();
    assert_eq!(imported.name(), "Éclaireur");
    assert_eq!(imported.clips(), ["Neutre", "Salut"]);
    let model = imported.sample(1, 2.5);
    assert_eq!(model.bones[0].name, "Corps");
    assert_eq!(model.bones[1].parent, Some(0));
    assert_eq!(model.bones[1].pivot, [0.25, 0.5, 0.]);
    assert_eq!(model.bones[1].rotation, [50., 10., 0.]);
    assert_eq!(model.cubes[0].bone, 1);
    assert_eq!(model.cubes[0].center, [0.5, 0.25, 0.125]);
    assert_eq!(model.cubes[0].size, [1., 0.5, 0.25]);
    assert_eq!(imported.sample(0, 0.).bones[1].rotation, [5., 0., 0.]);
    assert_eq!(
        imported.sample(usize::MAX, f32::NAN),
        imported.sample(0, 0.)
    );
}

#[test]
fn reads_legacy_outliner_and_converts_rotation_signs() {
    let mut value = fixture();
    value["meta"]["format_version"] = json!("4.10");
    value["groups"] = json!([]);
    value["outliner"] =
        json!([{"uuid": "arm", "name": "Bras", "origin": [4, 8, 0], "children": ["box"]}]);
    let imported = asset(&value).unwrap();
    assert_eq!(imported.sample(1, 0.5).bones[0].rotation, [-45., -10., 0.]);
}

#[test]
fn refuses_unsupported_model_fields() {
    let mut value = fixture();
    value["animations"][0]["animators"]["arm"]["keyframes"][0]["data_points"][0]["x"] =
        json!("query.anim_time");
    assert!(asset(&value).is_err());
    let mut value = fixture();
    value["elements"][0]["rescale"] = json!(true);
    value["elements"][0]["stretch"] = json!([1, 0, 1]);
    assert!(asset(&value).is_err());
    let mut value = fixture();
    value["outliner"][0]["children"][0]["children"] = json!(["box", "box"]);
    assert!(asset(&value).is_err());
}

#[test]
fn validates_deserialized_snapshots_and_bounds_key_count() {
    let imported = asset(&fixture()).unwrap();
    let restored: Asset = serde_json::from_slice(&serde_json::to_vec(&imported).unwrap()).unwrap();
    assert_eq!(restored, imported);
    assert!(restored.validate().is_ok());

    let mut snapshot = serde_json::to_value(&imported).unwrap();
    snapshot["bones"][0]["parent"] = json!(1);
    assert!(
        serde_json::from_value::<Asset>(snapshot.clone())
            .unwrap()
            .validate()
            .is_err()
    );
    snapshot["cubes"][0]["texture_path"] = json!("missing-texture.png");
    assert!(serde_json::from_value::<Asset>(snapshot).is_err());

    let mut hostile = imported;
    let keys = &mut hostile.animations[0].tracks[0].keys;
    let first = keys[0];
    keys.resize(MAX_KEYS + 1, first);
    assert!(hostile.validate().is_err());
}

#[test]
fn owl_wing_tips_inherit_their_parent_and_loop_on_the_timeline() {
    use super::super::{Cast, Item};
    let bytes = include_bytes!("../../../../../benchmarks/fixtures/Chouette.bbmodel");
    let asset = source::parse("Chouette", bytes).unwrap();
    assert_eq!(asset.clips(), ["Neutre", "Guet", "Battement"]);
    let mut owl = Item::new(1, 0, [0., 0., 0.]);
    owl.asset = Some(asset);
    let mut wing = owl.sample(96);
    wing.clip = 2;
    wing.start = 96;
    owl.insert(wing, 96);
    let mut cast = Cast::default();
    cast.items.push(owl);
    cast.next = 2;
    let cast: Cast = serde_json::from_slice(&serde_json::to_vec(&cast).unwrap()).unwrap();
    cast.validate().unwrap();
    let pose = |frame| cast.evaluate(&cast.items[0], frame).1;
    assert_ne!(pose(0)[1], pose(24)[1]);
    assert_eq!(pose(96), pose(120));
    assert_ne!(pose(96)[3].p, pose(108)[3].p);
    assert_ne!(pose(96)[5].p, pose(108)[5].p);
}

pub(super) fn texture_png(rgba: &[u8]) -> String {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let mut buffer = Vec::new();
    let mut encoder = png::Encoder::new(&mut buffer, 2, 2);
    encoder.set_color(png::ColorType::Rgba);
    let mut png = encoder.write_header().unwrap();
    png.write_image_data(rgba).unwrap();
    png.finish().unwrap();
    format!("data:image/png;base64,{}", STANDARD.encode(&buffer))
}

#[test]
fn rotates_cube_and_face_uv_while_preserving_embedded_alpha() {
    let rgba = [255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 0, 0, 0, 255];
    let mut value = fixture();
    value["textures"] = json!([{"uv_width": 32, "uv_height": 16, "source": texture_png(&rgba)}]);
    value["elements"][0]["rotation"] = json!([0, 0, 90]);
    value["elements"][0]["faces"] =
        json!({"north": {"uv": [8, 0, 16, 8], "rotation": 90, "texture": 0}});
    let imported = asset(&value).unwrap();
    assert!(imported.has_quads());
    let faces = imported.quads().collect::<Vec<_>>();
    assert_eq!(faces.len(), 1);
    let Quad {
        bone,
        positions,
        uv,
        texture,
        ..
    } = faces[0];
    assert_eq!(bone, 1);
    assert_eq!(texture, Some(0));
    assert!((positions[0][0] + 0.5).abs() < 1e-6);
    assert!((positions[0][1] - 1.).abs() < 1e-6);
    assert_eq!(uv, [[0.25, 0.5], [0.5, 0.5], [0.5, 0.], [0.25, 0.]]);
    assert_eq!(imported.images()[0].rgba, rgba);
    let serialized = serde_json::to_string(&imported).unwrap();
    assert!(serialized.contains("\"rgba\":\""));
    let roundtrip: Asset = serde_json::from_str(&serialized).unwrap();
    roundtrip.validate().unwrap();
    assert_eq!(roundtrip, imported);
    let mut bad = roundtrip;
    bad.images[0].width = u32::MAX;
    assert!(bad.validate().is_err());
    value["textures"] = json!([{"path": "outside.png"}]);
    let diagnostic = asset(&value).unwrap_err();
    assert!(diagnostic.contains(images::EMBED_PNG) && diagnostic.contains("box"));
}

#[test]
fn box_uv_and_mesh_corners_use_their_own_bound_textures() {
    let mut value = fixture();
    value["textures"] = json!([{"uv_width":64,"uv_height":64,"source":texture_png(&[255;16])}]);
    value["elements"][0]["box_uv"] = json!(true);
    value["elements"][0]["uv_offset"] = json!([8, 4]);
    let imported = asset(&value).unwrap();
    assert_eq!(imported.quads().next().unwrap().uv[0], [8. / 64., 8. / 64.]);

    value["elements"][0] = json!({
        "type":"mesh", "uuid":"box", "origin":[0,8,0],
        "vertices":{"a":[0,0,0], "b":[16,0,0], "c":[0,16,0], "d":[16,16,0]},
        "faces":{
            "tri":{"vertices":["a","b","c"], "uv":{"a":[0,0],"b":[0,32],"c":[16,0]}, "texture":0},
            "quad":{"vertices":["a","b","c","d"], "uv":{"a":[0,0],"b":[0,32],"c":[16,0],"d":[16,32]}, "texture":0}
        }
    });
    let imported = asset(&value).unwrap();
    let faces: Vec<_> = imported.quads().collect();
    assert_eq!(faces.len(), 2);
    let tri = faces
        .iter()
        .find(|f| f.positions[2] == f.positions[3])
        .unwrap();
    assert_eq!(tri.positions[0], [0., 0.5, 0.]);
    assert_eq!(tri.uv[1], [0., 0.5]);
    assert_eq!(tri.texture, Some(0));
    assert!(faces.iter().any(|f| f.positions[2] != f.positions[3]));
    value["elements"][0]["vertices"]["d"][2] = json!(4);
    assert!(asset(&value).is_err());
}

#[test]
fn samples_position_and_scale_channels_without_disrupting_older_rotations() {
    let mut value = fixture();
    let keys = value["animations"][0]["animators"]["arm"]["keyframes"]
        .as_array_mut()
        .unwrap();
    for (channel, values, interpolation) in [
        ("position", [[0, 0, 0], [16, 32, 0]], "linear"),
        ("scale", [[1, 1, 1], [2, 3, 1]], "step"),
    ] {
        for (frame, [x, y, z]) in values.into_iter().enumerate() {
            keys.push(json!({"channel":channel, "time":frame, "interpolation":interpolation, "data_points":[{"x":x,"y":y,"z":z}]}));
        }
    }
    let imported = asset(&value).unwrap();
    let offsets = imported.offsets(1, 0.5);
    assert_eq!(offsets[1], ([0.5, 1., 0.], [1., 1., 1.]));
    assert_eq!(imported.sample(1, 0.5).bones[1].rotation, [50., 10., 0.]);
    assert_eq!(imported.offsets(1, 1.)[1], ([1., 2., 0.], [2., 3., 1.]));
    let mut historical = serde_json::to_value(asset(&fixture()).unwrap()).unwrap();
    let key = historical["animations"][0]["tracks"][0]["keys"][0]
        .as_object_mut()
        .unwrap();
    let value = key.remove("value").unwrap();
    key.insert("rotation".into(), value);
    let legacy: Asset = serde_json::from_value(historical).unwrap();
    assert_eq!(legacy.sample(1, 0.5).bones[1].rotation, [50., 10., 0.]);
}

#[test]
fn evaluates_numeric_curves_and_distinct_pre_post_key_values() {
    let value = |mode: &str| {
        let mut model = fixture();
        model["animations"][0]["animators"]["arm"]["keyframes"] = json!([
            {"channel":"rotation", "time":0, "interpolation":mode,
             "bezier_right_value": [9,0,0], "bezier_right_time": [0.33,0,0],
             "data_points":[{"x":0}, {"x":10}]},
            {"channel":"rotation", "time":1, "data_points":[{"x":44}, {"x":80}]}
        ]);
        asset(&model).unwrap()
    };
    let linear = value("linear");
    assert_eq!(linear.sample(1, 0.).bones[1].rotation[0], 15.);
    assert_eq!(linear.sample(1, 0.5).bones[1].rotation[0], 32.);
    assert_eq!(linear.sample(1, 1.).bones[1].rotation[0], 85.);
    let curved = value("catmullrom");
    assert!(
        curved.sample(1, 0.25).bones[1].rotation[0] < linear.sample(1, 0.25).bones[1].rotation[0]
    );
    let bezier = value("bezier");
    // Cubic control points (0,10), (.33,19), (1,44), (1,44) at parameter 0.5,
    // plus the five-degree resting rotation of the arm.
    assert!((bezier.sample(1, 0.62375).bones[1].rotation[0] - 35.375).abs() < 0.001);
}
