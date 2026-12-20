//! Java 26.3 static pot. UV units are relative to the 16² sides and 32² base.
use super::*;
use serde_json::json;

fn texture(id: &str) -> String {
    let prefix = "minecraft:entity/decorated_pot";
    let name = id
        .strip_prefix("minecraft:")
        .and_then(|s| s.strip_suffix("_pottery_sherd"));
    if let Some(name) = name.filter(|s| {
        !s.is_empty() && s.len() <= 64 && s.bytes().all(|c| c.is_ascii_lowercase() || c == b'_')
    }) {
        format!("{prefix}/{name}_pottery_pattern")
    } else {
        format!("{prefix}/decorated_pot_side")
    }
}

pub(super) fn append(out: &mut impl Write, state: &BlockState, turn: f32) -> io::Result<()> {
    let base = "minecraft:entity/decorated_pot/decorated_pot_base";
    let rotation = json!({"axis":"y","origin":[8,8,8],"angle":turn});
    let mut faces = serde_json::Map::new();
    for (i, d) in ["north", "west", "east", "south"].iter().enumerate() {
        let key = format!("gx_sherd_{i}");
        let id = state
            .properties
            .iter()
            .find(|(k, _)| k == &key)
            .map_or("", |(_, v)| v.as_str());
        faces.insert((*d).into(), json!({"texture":texture(id),"uv":[1,0,15,16]}));
    }
    faces.insert("up".into(), json!({"texture":base,"uv":[0,6.5,7,13.5]}));
    faces.insert("down".into(), json!({"texture":base,"uv":[7,13.5,14,6.5]}));
    let mut parts = vec![json!({"from":[1,0,1],"to":[15,16,15],"rotation":rotation,"faces":faces})];
    // Both neck pieces rotate by pi around local X in the client.
    for (lo, hi, w, h, v) in [
        ([4.1, 17.1, 4.1], [11.9, 19.9, 11.9], 8, 3, 0),
        ([4.8, 15.8, 4.8], [11.2, 17.2, 11.2], 6, 1, 5),
    ] {
        let mut faces = serde_json::Map::new();
        let top = v + w;
        let bottom = top + h;
        for (d, u) in [("west", 0), ("south", w), ("east", 2 * w), ("north", 3 * w)] {
            faces.insert(
                d.into(),
                json!({"texture":base,"uv":([u,bottom,u+w,top].map(|a|a as f32/2.))}),
            );
        }
        faces.insert(
            "up".into(),
            json!({"texture":base,"uv":([w,top,2*w,v].map(|a|a as f32/2.))}),
        );
        faces.insert(
            "down".into(),
            json!({"texture":base,"uv":([2*w,v,3*w,top].map(|a|a as f32/2.))}),
        );
        parts.push(json!({"from":lo,"to":hi,"rotation":rotation,"faces":faces}));
    }
    write!(out, r#","builtin":{}"#, json!(parts))
}

#[test]
fn texture_is_never_an_nbt_path() {
    assert!(texture("minecraft:arms_up_pottery_sherd").ends_with("/arms_up_pottery_pattern"));
    for id in [
        "minecraft:../../bad_pottery_sherd",
        "other:bad",
        "minecraft:brick",
        "",
    ] {
        assert!(texture(id).ends_with("/decorated_pot_side"));
    }
}
