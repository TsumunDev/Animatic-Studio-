use super::super::{Light, Scene, Vertex, View, egui, test_support};
use super::*;

fn plane(edge: f32, x: f32, y: f32, rect: [u16; 4]) -> [Vertex; 4] {
    [[0., 0.], [1., 0.], [0., 1.], [1., 1.]].map(|uv| Vertex {
        position: [x + (uv[0] * 2. - 1.) * edge, y, (uv[1] * 2. - 1.) * edge],
        color: [180, 160, 140, 255],
        uv,
        rect,
    })
}

fn capture(scene: &mut Scene, view: View) -> Vec<u8> {
    let (size, pixels) = test_support::capture_frame(scene, &egui::Context::default(), view);
    assert_eq!(size, [640, 640]);
    pixels
}

fn pixel(bytes: &[u8], view: View, [x, z]: [f32; 2]) -> [u8; 3] {
    let col = (320. - (x - view.eye[0] as f32) * 40.) as usize;
    let row = (320. - z * 40.) as usize;
    let start = (row * 640 + col) * 4;
    bytes[start..start + 3].try_into().unwrap()
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn gpu_capture_tracks_alpha_cutout_and_moving_cast() {
    let indices = [0, 1, 2, 1, 3, 2];
    let mesh = Mesh {
        quality: Default::default(),
        atlas: Default::default(),
        vertices: plane(12., 0., 0., [0; 4]).into(),
        indices: indices.into(),
        min: [-12., 0., -12.],
        max: [12., 0., 12.],
        missing: 0,
    };
    let mut scene = Scene::upload(test_support::renderer(), &mesh, [0; 3]).unwrap();
    let rect = scene.image(2, 1, &[255, 255, 255, 0, 255, 255, 255, 255]);
    let stage = |scene: &mut Scene, x| {
        let prop = plane(1., x, 4., rect);
        scene.set_dynamic(&indices.map(|i| prop[i as usize]));
    };
    let view = View {
        eye: [0., 12., 0.],
        ortho: true,
        pitch: 90.,
        scale: 16.,
        aspect: 1.,
        ..View::default()
    };
    let opaque = [0.5 - 4. * SHEAR[0], 0.6 - 4. * SHEAR[1]];
    let hole = [-0.5 - 4. * SHEAR[0], opaque[1]];
    scene.set_light(Light::NewWorld);
    stage(&mut scene, 0.);
    scene.set_cast_shadow(0);
    let clear = capture(&mut scene, view);
    let terrain = scene.render.sun.terrain.clone();
    assert!(scene.render.sun.cast.is_none());
    scene.set_cast_shadow(100);
    let shaded = capture(&mut scene, view);
    assert!(pixel(&shaded, view, opaque)[0] + 8 < pixel(&clear, view, opaque)[0]);
    assert_eq!(pixel(&shaded, view, hole), pixel(&clear, view, hole));
    let cast = scene.render.sun.cast.as_ref().unwrap();
    let key = cast.key;
    let depth = cast.view.clone();

    scene.set_light(Light::Dawn);
    let monitor = View {
        eye: [1., 12., 0.],
        ..view
    };
    let dawn = capture(&mut scene, monitor);
    assert_eq!(scene.render.sun.cast.as_ref().unwrap().key, key);
    scene.set_cast_shadow(0);
    let dawn_clear = capture(&mut scene, monitor);
    assert!(pixel(&dawn, monitor, opaque)[0] + 8 < pixel(&dawn_clear, monitor, opaque)[0]);
    assert_eq!(
        pixel(&dawn, monitor, hole),
        pixel(&dawn_clear, monitor, hole)
    );

    scene.set_light(Light::NewWorld);
    scene.set_cast_shadow(100);
    stage(&mut scene, 4.);
    let moved = capture(&mut scene, view);
    let moved_opaque = [opaque[0] + 4., opaque[1]];
    assert_eq!(pixel(&moved, view, opaque), pixel(&clear, view, opaque));
    assert!(pixel(&moved, view, moved_opaque)[0] + 8 < pixel(&clear, view, moved_opaque)[0]);
    let cast = scene.render.sun.cast.as_ref().unwrap();
    assert_ne!(cast.key, key);
    assert_eq!(cast.view, depth);
    assert_eq!(scene.render.sun.terrain, terrain);

    for light in [Light::Day, Light::Night, Light::Silhouette] {
        scene.set_light(light);
        scene.set_cast_shadow(0);
        let off = capture(&mut scene, view);
        scene.set_cast_shadow(100);
        assert_eq!(capture(&mut scene, view), off);
    }
    scene.set_light(Light::NewWorld);
    scene.set_dynamic(&[]);
    let empty = capture(&mut scene, view);
    assert_eq!(
        pixel(&empty, view, moved_opaque),
        pixel(&clear, view, moved_opaque)
    );
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn gpu_stained_pane_coverage_is_limited_to_marked_terrain() {
    use crate::stage::textures::{Atlas, Tile};
    let mut atlas = Atlas::default();
    let rect = [0, 0, 1, 1];
    atlas.images.insert(
        "block/test".into(),
        Tile {
            rank: 0,
            rect,
            rgba: vec![255, 0, 0, 128],
        },
    );
    let mut vertices = plane(1., 2., 4., rect).to_vec();
    for vertex in &mut vertices {
        vertex.color[3] = crate::stage::terrain::slabs::STAINED_PANE;
    }
    vertices.extend(plane(1., -2., 4., rect));
    let mesh = Mesh {
        quality: Default::default(),
        atlas: atlas.into(),
        vertices,
        indices: vec![0, 1, 2, 1, 3, 2, 4, 5, 6, 5, 7, 6],
        min: [-3., 0., -1.],
        max: [3., 4., 1.],
        missing: 0,
    };
    let mut scene = Scene::upload(test_support::renderer(), &mesh, [0; 3]).unwrap();
    scene.set_light(Light::Day);
    let frame = capture(
        &mut scene,
        View {
            eye: [0., 12., 0.],
            ortho: true,
            pitch: 90.,
            scale: 16.,
            aspect: 1.,
            ..View::default()
        },
    );
    let count = |center: usize| {
        (312usize..328)
            .map(|row| {
                (center - 8..center + 8)
                    .filter(|&col| {
                        let i = (row * 640 + col) * 4;
                        frame[i] > 100 && frame[i + 1] < 10
                    })
                    .count()
            })
            .sum::<usize>()
    };
    assert_eq!(count(240), 128);
    assert_eq!(count(400), 256);
}
