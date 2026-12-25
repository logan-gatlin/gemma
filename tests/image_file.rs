use crate::patience::LONG;
use gemma::{Graph, LiveGraph, MediaBuffer, Project};
use serde_json::{Value, json};
use std::{fs, path::Path, time::Duration};

struct Photo {
    width: u64,
    height: u64,
    pixels: Vec<[u8; 4]>,
}

impl Photo {
    fn at(&self, x: u64, y: u64) -> [u8; 4] {
        self.pixels[(y * self.width + x) as usize]
    }
}

fn near(pixel: [u8; 4], [r, g, b]: [u8; 3], slack: u8) -> bool {
    let wanted = [r, g, b, 255];
    (pixel.iter().zip(wanted)).all(|(n, wanted)| n.abs_diff(wanted) <= slack)
}

fn sample(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/images")
        .join(name)
}

struct Lab {
    folder: tempfile::TempDir,
    live: LiveGraph,
}

impl Lab {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let package = root.join("node_modules/@gemma/graphics");
        fs::create_dir_all(&package).unwrap();
        for entry in fs::read_dir("libraries/graphics").unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_file() {
                fs::copy(entry.path(), package.join(entry.file_name())).unwrap();
            }
        }
        let manifest = json!({"dependencies": {"@gemma/graphics": "*"}});
        fs::write(root.join("package.json"), manifest.to_string()).unwrap();
        Self::open(folder)
    }

    fn open(folder: tempfile::TempDir) -> Self {
        fs::create_dir(folder.path().join("assets")).unwrap();
        let project = Project::open(folder.path()).unwrap();
        let graph = Self::graph("");
        let live = project.engine(&graph).unwrap().live(&graph).unwrap();
        Self { folder, live }
    }

    fn graph(path: &str) -> Graph {
        serde_json::from_value(json!({
            "simulation_hz": 1000,
            "nodes": [
                {"id": "source", "kind": "@gemma/graphics#image", "config": {"file": path}},
            ],
        }))
        .unwrap()
    }

    fn save(&self, name: &str, to: &str) {
        fs::copy(sample(name), self.folder.path().join(to)).unwrap();
    }

    fn load(&mut self, path: &str) -> Value {
        self.live.update(&Self::graph(path)).unwrap();
        self.live.step().unwrap();
        assert!(self.live.settle(LONG).unwrap());
        let tick = self.live.step().unwrap().tick.unwrap();
        let time = Duration::from_millis(tick);
        self.live.refresh_at(&["source".into()], time).unwrap();
        self.live.results()["source"]["image"].clone()
    }

    fn show(&mut self, path: &str) -> Option<Photo> {
        let image = self.load(path);
        if image.is_null() {
            return None;
        }
        assert_eq!(image["texture"]["format"], "rgba8");
        let buffer = self.live.read_buffer("source", "image", None).unwrap();
        let MediaBuffer::Bytes(bytes) = buffer else {
            panic!("expected bytes")
        };
        Some(Photo {
            width: image["texture"]["width"].as_u64().unwrap(),
            height: image["texture"]["height"].as_u64().unwrap(),
            pixels: bytes.as_chunks().0.to_vec(),
        })
    }

    fn light(&mut self, name: &str) -> (u64, Vec<[f32; 4]>) {
        let image = self.load(sample(name).to_str().unwrap());
        assert_eq!(self.error(), "", "{name}");
        let shape = &image["texture"];
        assert_eq!(shape["format"], "rgba16f", "{name}");
        let MediaBuffer::F32(light) = self
            .live
            .read_buffer("source", "image", Some("rgba16f"))
            .unwrap()
        else {
            panic!("expected numbers")
        };
        let pixels = light.as_chunks().0.to_vec();
        (shape["width"].as_u64().unwrap(), pixels)
    }

    fn error(&self) -> &str {
        self.live.errors().get("source").map_or("", String::as_str)
    }
}

#[test]
fn photographs_come_out_upright_whatever_the_camera_wrote() {
    let mut lab = Lab::new();
    for turn in [3, 5, 6, 8] {
        let path = format!("assets/{turn}.JPG");
        lab.save(&format!("turned-{turn}.jpg"), &path);
        let photo = lab.show(&path).unwrap();
        assert_eq!((photo.width, photo.height), (48, 32), "{turn}");
        for (x, y, color) in [
            (8, 8, [255, 255, 255]),
            (18, 3, [230, 40, 40]),
            (40, 8, [40, 200, 60]),
            (8, 28, [40, 70, 230]),
            (40, 28, [240, 210, 40]),
        ] {
            let pixel = photo.at(x, y);
            assert!(near(pixel, color, 6), "{turn} at {x}, {y}: {pixel:?}");
        }
    }
}

#[test]
fn a_project_without_packages_reads_its_own_files() {
    let mut lab = Lab::open(tempfile::tempdir().unwrap());
    lab.save("turned-6.jpg", "assets/source.jpg");
    let photo = lab.show("assets/source.jpg").unwrap();
    assert_eq!((photo.width, photo.height), (48, 32));
}

#[test]
fn another_file_takes_the_place_of_the_last_one_and_a_bad_one_says_why() {
    let mut lab = Lab::new();
    assert!(lab.show("").is_none());
    assert_eq!(lab.error(), "");

    lab.save("cutout.png", "assets/source.png");
    let cutout = lab.show("assets/source.png").unwrap();
    assert_eq!((cutout.width, cutout.height), (240, 160));
    assert_eq!(cutout.at(200, 100), [84, 180, 210, 128]);
    assert_eq!(cutout.at(90, 80), [175, 160, 127, 255]);
    assert_eq!(cutout.at(2, 2), [0; 4]);

    lab.save("cutout.png", "my picture.png");
    assert_eq!(lab.show(" my picture.png ").unwrap().pixels, cutout.pixels);

    let photo = lab.show(sample("display-p3.png").to_str().unwrap());
    let photo = photo.unwrap();
    assert!(
        near(photo.at(0, 0), [217, 42, 39], 1),
        "{:?}",
        photo.at(0, 0)
    );
    assert!(near(photo.at(0, 1), [228, 178, 145], 1));
    assert!(near(photo.at(3, 0), [128, 128, 128], 0));

    fs::write(lab.folder.path().join("assets/notes.jpg"), "Not a picture").unwrap();
    let whole = fs::read(sample("cutout.png")).unwrap();
    fs::write(lab.folder.path().join("assets/half.png"), &whole[..900]).unwrap();
    for (path, reason) in [
        ("assets/gone.jpg", "no such file"),
        ("assets", "not a file"),
        ("assets/notes.jpg", "not a picture"),
        ("assets/half.png", "damaged"),
    ] {
        assert!(lab.show(path).is_none(), "{path}");
        let error = lab.error();
        assert!(error.contains(reason) && error.contains(path), "{error}");
        assert_eq!(error.lines().count(), 1, "{error}");
    }
    assert!(lab.show("assets/source.png").is_some());
    assert_eq!(lab.error(), "");
}

#[test]
fn a_list_of_paths_gives_a_picture_for_each_and_a_bad_one_leaves_the_others() {
    let folder = tempfile::tempdir().unwrap();
    fs::create_dir(folder.path().join("nodes")).unwrap();
    let paths = r#"
        import { array, input, string } from "@gemma/core";
        export default {
          inputs: { paths: input(array(string()), []) }, outputs: { paths: array(string()) },
          execute: ({ inputs }) => inputs,
        };"#;
    fs::write(folder.path().join("nodes/paths.js"), paths).unwrap();
    let mut lab = Lab::open(folder);
    lab.save("cutout.png", "assets/one.png");
    lab.save("turned-6.jpg", "assets/two.jpg");
    let graph = |paths: &[&str]| -> Graph {
        serde_json::from_value(json!({
            "simulation_hz": 1000,
            "nodes": [
                {"id": "paths", "kind": "paths", "config": {"paths": paths}},
                {"id": "source", "kind": "@gemma/graphics#image"},
            ],
            "connections": [{
                "from": {"node": "paths", "port": "paths"},
                "to": {"node": "source", "port": "file"},
            }],
        }))
        .unwrap()
    };
    let project = Project::open(lab.folder.path()).unwrap();
    lab.live = project
        .engine(&graph(&[]))
        .unwrap()
        .live(&graph(&[]))
        .unwrap();
    let mut show = |paths: &[&str]| {
        lab.live.update(&graph(paths)).unwrap();
        lab.live.step().unwrap();
        assert!(lab.live.settle(LONG).unwrap());
        let tick = lab.live.step().unwrap().tick.unwrap();
        let time = Duration::from_millis(tick);
        lab.live.refresh_at(&["source".into()], time).unwrap();
        let images = lab.live.results()["source"]["image"].clone();
        let widths = images.as_array().unwrap().iter();
        let widths: Vec<_> = widths
            .map(|image| image["texture"]["width"].as_u64())
            .collect();
        (widths, lab.error().to_owned())
    };
    let (one, two) = ("assets/one.png", "assets/two.jpg");
    assert_eq!(
        show(&[one, two]),
        (vec![Some(240), Some(48)], String::new())
    );
    let (widths, error) = show(&[two, "assets/gone.png", "", one]);
    assert_eq!(widths, [Some(48), None, None, Some(240)]);
    assert!(error.contains("assets/gone.png"), "{error}");
    assert_eq!(show(&[]), (vec![], String::new()));
}

#[test]
fn light_above_white_and_fine_steps_come_out_of_the_file_unharmed() {
    let mut lab = Lab::new();
    for name in ["sun.hdr", "sun.exr"] {
        let (width, pixels) = lab.light(name);
        assert_eq!((width, pixels.len()), (240, 240 * 136), "{name}");
        let sun = pixels[40 * 240 + 170];
        let close = sun
            .iter()
            .zip([42.500, 34.188, 19.766, 1.000])
            .all(|(n, wanted)| (n - wanted).abs() < 0.2);
        assert!(close, "{name}: {sun:?}");
    }
    let (width, pixels) = lab.light("steps.exr");
    assert_eq!(pixels[0], [0.; 4]);
    for (x, y) in [(0, 0), (3, 9), (12, 15)] {
        let pixel = pixels[(y + 2) * width as usize + x + 4];
        let alpha = if x < 8 { 0.5 } else { 1. };
        assert_eq!(pixel, [y as f32 / 2., x as f32 / 4., 3., alpha]);
    }
    let (_, pixels) = lab.light("deep.png");
    assert_eq!((pixels[0], pixels[1][0]), ([0., 0., 0., 1.], 1.));
    assert!((pixels[1][1] - 0.991_1).abs() < 5e-4, "{pixels:?}");
}
