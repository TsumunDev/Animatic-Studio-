use super::*;
use crate::stage::story::Board;
use serde_json::{Value, json};

fn owl() -> Value {
    serde_json::from_slice(include_bytes!(
        "../../../../../../benchmarks/fixtures/Chouette.bbmodel"
    ))
    .unwrap()
}

fn catalog(value: &Value) -> Catalog {
    Catalog::from_bytes("Chouette", serde_json::to_vec(value).unwrap()).unwrap()
}

fn stage(model: Asset) -> Board {
    let mut actor = Item::new(1, 0, [1., 2., 3.]);
    actor.name = "Acteur conservé".into();
    actor.asset = Some(model);
    actor.keys[0].clip = 1;
    let mut key = actor.sample(12);
    key.set_angle(1, [15., 0., 0.]);
    actor.insert(key, 12);
    let mut prop = Item::new(2, 3, [0.; 3]);
    prop.link = Some(Link {
        target: 1,
        bone: 1,
        offset: [0.5, 0., 0.],
    });
    let mut board = Board::default();
    let cast = &mut board.doc.cut.cast;
    cast.items = vec![actor, prop];
    cast.next = 3;
    cast.validate().unwrap();
    board
}

#[test]
fn explicit_joint_and_socket_remap_reopens_without_changing_the_other_instance() {
    let mut value = owl();
    let mut board = stage(catalog(&value).import(None).unwrap());
    let mut copy = board.doc.cut.cast.items[0].clone();
    copy.id = 3;
    board.doc.cut.cast.items.push(copy.clone());
    board.doc.cut.cast.next = 4;
    let before = board.doc.cut.cast.clone();
    value["groups"][1]["name"] = json!("Masque révisé");
    value["groups"][1]["origin"] = json!([1, 9, 0]);
    let source = catalog(&value);
    let mut proposal = Replacement::prepare(&before, 1, &source).unwrap();
    assert!(!proposal.delta.refused.is_empty());
    let joint = proposal
        .source
        .bones
        .iter()
        .position(|b| b.name == "Masque révisé")
        .unwrap();
    proposal.bindings[1] = Some(joint);
    proposal.refresh().unwrap();
    assert!(
        proposal.delta.refused.is_empty(),
        "{:?}",
        proposal.delta.refused
    );
    let socket = proposal
        .candidate
        .bones
        .iter()
        .position(|b| b.name == "AileG")
        .unwrap();
    proposal.sockets[0] = socket;
    board.edit(false, |cut, _| proposal.apply(&mut cut.cast, Some(1)));
    let after = &board.doc.cut.cast;
    assert_eq!(after.items[2], copy);
    assert_eq!(after.items[1].link.as_ref().unwrap().bone, socket);
    let reopened: Cast = serde_json::from_slice(&serde_json::to_vec(after).unwrap()).unwrap();
    reopened.validate().unwrap();
    for frame in [0, 12, 24] {
        let contact = reopened.evaluate(&reopened.items[0], frame).1[socket];
        let prop = reopened.evaluate(&reopened.items[1], frame).1[0];
        assert_eq!(prop.p, contact.point([0.5, 0., 0.]));
        assert_eq!(after.evaluate(&after.items[1], frame).1[0], prop);
    }
    let mut duplicate = after.clone();
    assert!(
        Replacement::prepare(after, 1, &source)
            .unwrap()
            .apply(&mut duplicate, Some(1))
            .is_err()
    );
    assert_eq!(&duplicate, after);
    board.undo(false);
    assert_eq!(board.doc.cut.cast, before);
}

#[test]
fn legacy_snapshot_has_no_uuid_and_rejects_ambiguous_or_incompatible_bindings() {
    let input = catalog(&owl());
    let mut asset = input.import(None).unwrap();
    for bone in &mut asset.bones {
        bone.uuid = None;
    }
    let bytes = serde_json::to_vec(&asset).unwrap();
    assert!(!String::from_utf8_lossy(&bytes).contains("uuid"));
    let old: Asset = serde_json::from_slice(&bytes).unwrap();
    old.validate().unwrap();
    let mut board = stage(old);
    let before = board.doc.cut.cast.clone();
    let mut next = Replacement::prepare(&before, 1, &input).unwrap();
    next.bindings[1] = Some(0);
    next.refresh().unwrap();
    assert!(next.apply(&mut board.doc.cut.cast, Some(1)).is_err());
    let mut invalid = Replacement::prepare(&before, 1, &input).unwrap();
    invalid.sockets[0] = usize::MAX;
    assert!(invalid.apply(&mut board.doc.cut.cast, Some(1)).is_err());
    assert_eq!(board.doc.cut.cast, before);
    let mut cyclic = before;
    cyclic.items[0].link = Some(Link {
        target: 1,
        bone: 0,
        offset: [0.; 3],
    });
    assert!(cyclic.validate().is_err());
}

#[test]
fn actor_replacement_keeps_indices_links_overrides_and_undo_after_source_reordering() {
    let mut value = owl();
    value["textures"] = json!([{"source":super::super::tests::texture_png(&[255;16])}]);
    let mut old = catalog(&value).import(None).unwrap();
    old.animations[0].playback = Playback::Hold;
    let mut board = stage(old);
    let before = board.doc.cut.cast.clone();
    value["textures"][0]["source"] = json!(super::super::tests::texture_png(&[128; 16]));
    value["groups"][1]["origin"] = json!([4, 8, 2]);
    value["outliner"][0]["children"]
        .as_array_mut()
        .unwrap()
        .reverse();
    value["animations"].as_array_mut().unwrap().reverse();
    let proposal = Replacement::prepare(&before, 1, &catalog(&value)).unwrap();
    assert!(
        proposal.delta.refused.is_empty(),
        "{:?}",
        proposal.delta.refused
    );
    assert!(proposal.delta.changes.iter().any(|s| s.contains("Texture")));
    assert!(proposal.delta.changes.iter().any(|s| s.contains("Pivot")));
    assert_eq!(board.doc.cut.cast, before);
    board.edit(false, |cut, _| proposal.apply(&mut cut.cast, Some(1)));
    let after = board.doc.cut.cast.clone();
    assert_ne!(before, after);
    assert_eq!(after.items[0].keys, before.items[0].keys);
    assert_eq!(after.items[0].name, before.items[0].name);
    assert_eq!(after.items[1], before.items[1]);
    let model = after.items[0].asset.as_ref().unwrap();
    assert_eq!(model.bones[1].name, "Masque");
    assert_eq!(model.animations[0].name, "Guet");
    assert_eq!(model.animations[0].playback, Playback::Hold);
    assert_eq!(model.images[0].rgba, [128; 16]);
    let restored: Cast = serde_json::from_slice(&serde_json::to_vec(&after).unwrap()).unwrap();
    restored.validate().unwrap();
    assert_eq!(restored, after);
    board.undo(false);
    assert_eq!(board.doc.cut.cast, before);
    board.undo(true);
    assert_eq!(board.doc.cut.cast, after);
}

#[test]
fn losing_the_embedded_texture_cannot_replace_the_actor() {
    let mut source = owl();
    let plain = catalog(&source);
    source["textures"] = json!([{"source":super::super::tests::texture_png(&[255;16])}]);
    let mut board = stage(catalog(&source).import(None).unwrap());
    let before = board.doc.cut.cast.clone();
    let proposal = Replacement::prepare(&before, 1, &plain).unwrap();
    assert!(
        proposal
            .delta
            .refused
            .iter()
            .any(|issue| issue.contains("Texture"))
    );
    assert!(proposal.apply(&mut board.doc.cut.cast, Some(1)).is_err());
    assert_eq!(before, board.doc.cut.cast);
}

#[test]
fn removed_bone_missing_clip_shorter_range_or_missing_track_cannot_commit() {
    let mut value = owl();
    value["animations"][0]["length"] = json!(6);
    let mut board = stage(catalog(&value).import(None).unwrap());
    let before = board.doc.cut.cast.clone();
    for reason in [
        "Os absent",
        "Clip absent",
        "Durée",
        "pistes absentes",
        "Parent de",
    ] {
        let mut changed = value.clone();
        match reason {
            "Os absent" => changed["groups"][1]["name"] = json!("Renommé"),
            "Clip absent" => changed["animations"][0]["name"] = json!("Autre"),
            "Durée" => changed["animations"][0]["length"] = json!(4),
            "pistes absentes" => changed["animations"][0]["animators"] = json!({}),
            _ => {
                let children = changed["outliner"][0]["children"].as_array_mut().unwrap();
                let index = children.iter().position(Value::is_object).unwrap();
                let moved = children.remove(index);
                changed["outliner"].as_array_mut().unwrap().push(moved);
            }
        }
        let proposal = Replacement::prepare(&before, 1, &catalog(&changed)).unwrap();
        assert!(
            proposal.delta.refused.iter().any(|s| s.contains(reason)),
            "{:?}",
            proposal.delta.refused
        );
        assert!(proposal.apply(&mut board.doc.cut.cast, Some(1)).is_err());
        assert_eq!(board.doc.cut.cast, before);
    }
}

#[test]
fn stale_locked_or_misdirected_proposal_does_not_modify_the_scene() {
    let mut value = owl();
    let mut board = stage(catalog(&value).import(None).unwrap());
    value["groups"][1]["origin"] = json!([7, 3, 2]);
    let input = catalog(&value);
    let cast = &mut board.doc.cut.cast;
    for change in 0..4 {
        let proposal = Replacement::prepare(cast, 1, &input).unwrap();
        let original = cast.clone();
        let mut selected = Some(1);
        match change {
            0 => cast.items[0].locked = true,
            1 => cast.items[1].locked = true,
            2 => cast.items[0].keys[0].yaw = 15.,
            _ => selected = Some(2),
        }
        let changed = cast.clone();
        assert!(proposal.apply(cast, selected).is_err());
        assert_eq!(*cast, changed);
        *cast = original;
    }
    cast.items[1].locked = true;
    assert!(
        !Replacement::prepare(cast, 1, &input)
            .unwrap()
            .delta
            .refused
            .is_empty()
    );
    cast.items[0].locked = true;
    assert!(Replacement::prepare(cast, 1, &input).is_err());
}

#[test]
#[ignore = "GX_CAST_DEMO river and GX_BETA_MODELS approved source directory"]
fn river_sleeve_and_renamed_socket_keep_contact() {
    use crate::stage::{Rig, View};
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let (project, frame) = crate::stage::performance::tests::project();
    let rig = Rig::open(&project, &frame, View::default()).unwrap();
    let mut board = Board::open(&project, &rig, None).unwrap();
    let original = board.doc.cut.clone();
    let before = &original.cast;
    let actor = before.items[0].asset.as_ref().unwrap();
    assert_eq!(actor.bones[7].name, "right_elbow");
    let path = std::path::PathBuf::from(std::env::var_os("GX_BETA_MODELS").unwrap())
        .join("Joueurs/Tsumun.bbmodel");
    let (_, bytes) = super::super::source::read(&path).unwrap();
    use sha2::{Digest, Sha256};
    assert_eq!(actor.digest, <[u8; 32]>::from(Sha256::digest(&bytes)));
    let mut copy = String::from_utf8(bytes).unwrap().replacen(
        r#""name":"right_elbow","uuid""#,
        r#""name":"poignet_droit","uuid""#,
        1,
    );
    let mut sleeve = actor.images[0].clone();
    assert_eq!((sleeve.width, sleeve.height), (64, 64));
    let px = (36 * 64 + 44) * 4;
    sleeve.rgba[px] ^= 0xff;
    sleeve.rgba[px + 3] = 255;
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 64, 64);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&sleeve.rgba).unwrap();
    writer.finish().unwrap();
    let prefix = "data:image/png;base64,";
    let i = copy.find(prefix).unwrap() + prefix.len();
    let j = i + copy[i..].find('"').unwrap();
    copy.replace_range(i..j, &STANDARD.encode(png));
    let changed = Catalog::from_bytes("Tsumun", copy.into_bytes()).unwrap();
    let mut proposal = Replacement::prepare(before, 1, &changed).unwrap();
    let joint = proposal
        .source
        .bones
        .iter()
        .position(|b| b.name == "poignet_droit")
        .unwrap();
    proposal.bindings[7] = Some(joint);
    proposal.refresh().unwrap();
    assert!(
        proposal.delta.refused.is_empty(),
        "{:?}",
        proposal.delta.refused
    );
    board.edit(false, |cut, _| proposal.apply(&mut cut.cast, Some(1)));
    let after = &board.doc.cut.cast;
    assert_eq!(after.items[0].asset.as_ref().unwrap().images[0], sleeve);
    assert_eq!(after.items[0].keys, before.items[0].keys);
    assert_eq!(after.items[1..], before.items[1..]);
    for t in [216, 240, 255] {
        assert_eq!(
            after.evaluate(&after.items[3], t).1[0],
            before.evaluate(&before.items[3], t).1[0]
        );
    }
    board.undo(false);
    assert_eq!(board.doc.cut, original);
}

#[test]
#[ignore = "set GEONEXIS_BBMODEL_DIR to the local player model directory"]
fn studio_actor_replacement_compares_an_in_memory_copy_only() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let root = std::path::PathBuf::from(
        std::env::var_os("GEONEXIS_BBMODEL_DIR").expect("GEONEXIS_BBMODEL_DIR"),
    );
    for (actor, clip) in [("Tsumun", "P09_chercher"), ("Lye", "P06_quiche")] {
        let path = root.join(format!("{actor}.bbmodel"));
        let source = Catalog::open(&path).unwrap();
        let original = source.import(Some(source.find(clip).unwrap())).unwrap();
        drop(source);
        let arm = original
            .bones
            .iter()
            .position(|b| b.name == "right_arm")
            .unwrap();
        let mut sleeve = original.images[0].clone();
        assert_eq!((sleeve.width, sleeve.height), (64, 64));
        // North face of the right sleeve in both director-supplied 64x64 models.
        let pixel = (36 * 64 + 44) * 4;
        sleeve.rgba[pixel] ^= 0xff;
        sleeve.rgba[pixel + 3] = 255;
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, 64, 64);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&sleeve.rgba).unwrap();
        writer.finish().unwrap();
        let (_, bytes) = super::super::source::read(&path).unwrap();
        let mut copy = String::from_utf8(bytes).unwrap();
        let group = copy.find(r#""name":"right_arm","uuid""#).unwrap();
        let origin = r#""origin":[5,22,0]"#;
        let pivot = group + copy[group..].find(origin).unwrap();
        copy.replace_range(pivot..pivot + origin.len(), r#""origin":[5,23,0]"#);
        let prefix = "data:image/png;base64,";
        let start = copy.find(prefix).unwrap() + prefix.len();
        let end = start + copy[start..].find('"').unwrap();
        copy.replace_range(start..end, &STANDARD.encode(png));
        let mut board = stage(original.clone());
        board.doc.cut.cast.items[1].link.as_mut().unwrap().bone = arm;
        let before = board.doc.cut.cast.clone();
        let changed = Catalog::from_bytes(actor, copy.as_bytes().to_vec()).unwrap();
        let proposal = Replacement::prepare(&before, 1, &changed).unwrap();
        drop(changed);
        assert!(
            proposal.delta.refused.is_empty(),
            "{:?}",
            proposal.delta.refused
        );
        assert!(
            proposal
                .delta
                .changes
                .iter()
                .any(|s| s.contains("Pivot de right_arm"))
        );
        assert!(proposal.delta.changes.iter().any(|s| s.contains("Texture")));
        board.edit(false, |cut, _| proposal.apply(&mut cut.cast, Some(1)));
        let after = &board.doc.cut.cast;
        let model = after.items[0].asset.as_ref().unwrap();
        assert_ne!(model.digest, original.digest);
        assert_eq!(model.images[0], sleeve);
        assert_eq!(model.bones[arm].pivot[1], 23. / 16.);
        assert_eq!(after.items[0].keys, before.items[0].keys);
        assert_eq!(after.items[1], before.items[1]);
        for frame in [0, 12, 24] {
            let shoulder = after.evaluate(&after.items[0], frame).1[arm];
            let attached = after.evaluate(&after.items[1], frame).1[0];
            assert_ne!(
                shoulder.p,
                before.evaluate(&before.items[0], frame).1[arm].p
            );
            assert_eq!(attached.p, shoulder.point([0.5, 0., 0.]));
        }
        board.undo(false);
        assert_eq!(board.doc.cut.cast, before);
        let missing = copy.replacen(
            r#""name":"right_arm","uuid""#,
            r#""name":"arm_renamed","uuid""#,
            1,
        );
        let removed = Catalog::from_bytes(actor, missing.into_bytes()).unwrap();
        let invalid = Replacement::prepare(&before, 1, &removed).unwrap();
        assert!(invalid.apply(&mut board.doc.cut.cast, Some(1)).is_err());
        assert_eq!(board.doc.cut.cast, before);
        let (_, untouched) = super::super::source::read(&path).unwrap();
        use sha2::{Digest, Sha256};
        assert_eq!(original.digest, <[u8; 32]>::from(Sha256::digest(untouched)));
    }
}
