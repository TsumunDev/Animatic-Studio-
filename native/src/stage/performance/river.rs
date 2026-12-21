use super::*;
use std::{env, fs, io::Write, path::PathBuf};

#[test]
#[ignore = "Local approved New World files and empty QA output"]
fn prepare_river_models() {
    let root = PathBuf::from(env::var_os("GX_BETA_MODELS").unwrap());
    let out = PathBuf::from(env::var_os("GX_BETA_DIR").unwrap());
    for (name, file, clip) in [
        ("fox", "Creatures/fox.bbmodel", "02_deplacement_course"),
        ("chest", "Objets/chest.bbmodel", ""),
    ] {
        let catalog = blockbench::Catalog::open(&root.join(file)).unwrap();
        let asset = catalog
            .import(if clip.is_empty() {
                None
            } else {
                Some(catalog.find(clip).expect("missing performance"))
            })
            .unwrap();
        let mut item = Item::new(
            if clip.is_empty() { 4 } else { 3 },
            if clip.is_empty() { ACTORS } else { 0 },
            [2958., 120., -982.],
        );
        item.name = asset.name().to_owned();
        item.skin = 0;
        item.asset = Some(asset);
        let mut cast = Cast {
            next: 5,
            items: vec![item.clone()],
            ..Default::default()
        };
        cast.validate().unwrap();
        if !item.actor() {
            let mut actor = Item::new(1, 0, item.keys[0].pos);
            actor.keys[0].clip = 0;
            cast.items.push(actor);
            cast.items[0].link = Some(Link {
                target: 1,
                bone: 1,
                offset: [0.; 3],
            });
            cast.validate().unwrap();
            assert!(
                cast.evaluate(&cast.items[0], 240).1[0]
                    .p
                    .iter()
                    .all(|v| v.is_finite())
            );
        }
        let bytes = serde_json::to_vec(&item).unwrap();
        println!("GX_ASSET {name} {} {:?}", bytes.len(), item.clips());
        fs::File::create_new(out.join(format!("{name}.json")))
            .unwrap()
            .write_all(&bytes)
            .unwrap();
    }
}
