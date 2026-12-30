use crate::common::{graphics, library_node, needs_graphics, wire, wired};
use crate::fixture::Fixture;
use gemma::{Engine, Graph, MediaBuffer, Values};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const PICTURE: &str = r#"export default class {
    width = 1;
    height = 1;
    format = "rgba8";
    bytes = [];
    static test = 'fields width:number height:number format:string bytes:unknown[]; in width height format bytes; out image:texture';
    execute(rows) { return rows.map(({ width, height, format, bytes }) => ({ image: { width, height, data: (format === 'rgba16f' ? Float16Array : format.endsWith('32f') ? Float32Array : Uint8Array).from(bytes) } })); }
}"#;
const NOTHING: &str = "export default class {
    static test = 'out image:texture value:number mode:string pressed:boolean';
    execute() { return [{ image: null, value: null, mode: null, pressed: null }]; }
}";

#[derive(Clone, Debug, PartialEq)]
struct Picture {
    width: usize,
    height: usize,
    format: &'static str,
    bytes: Vec<u8>,
}

impl Picture {
    fn new(width: usize, height: usize, pixel: impl Fn(usize, usize) -> [u8; 4]) -> Self {
        let at = (0..width * height).map(|i| pixel(i % width, i / width));
        Self {
            width,
            height,
            format: "rgba8",
            bytes: at.flatten().collect(),
        }
    }

    fn gray(width: usize, height: usize, level: impl Fn(usize, usize) -> u8) -> Self {
        Self {
            width,
            height,
            format: "r8",
            bytes: (0..width * height)
                .map(|i| level(i % width, i / width))
                .collect(),
        }
    }

    fn noise(width: usize, height: usize, seed: u32) -> Self {
        let mut state = seed;
        let mut next = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            match state >> 28 {
                0..=2 => 0,
                3..=4 => 255,
                _ => (state >> 16) as u8,
            }
        };
        let bytes: Vec<_> = (0..4 * width * height).map(|_| next()).collect();
        Self {
            width,
            height,
            format: "rgba8",
            bytes,
        }
    }

    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let i = 4 * (y * self.width + x);
        self.bytes[i..i + 4].try_into().unwrap()
    }

    fn node(&self) -> Wire {
        let config = json!({
            "width": self.width, "height": self.height, "format": self.format, "bytes": self.bytes,
        });
        Wire("picture", "image", config)
    }
}

struct Wire(&'static str, &'static str, Value);

fn number(value: f64) -> Wire {
    Wire("fixed", "value", json!({ "value": value }))
}

fn nothing(port: &'static str) -> Wire {
    Wire("nothing", port, json!({}))
}

struct Bench(Engine);

impl Bench {
    async fn new(kind: &str) -> Self {
        let mut engine = Engine::new().unwrap();
        for kind in [kind, "fixed"] {
            engine.fixture(kind, library_node(kind)).unwrap();
        }
        engine.fixture("picture", PICTURE).unwrap();
        engine.fixture("nothing", NOTHING).unwrap();
        Self(engine)
    }

    fn graph(node: &str, config: Value, wires: Vec<(&str, Wire)>) -> Graph {
        let mut nodes = json!({"n": {"kind": node, "values": config}});
        let mut cables = vec![];
        for (port, Wire(kind, output, config)) in wires {
            nodes[port] = json!({"kind": kind, "values": config});
            cables.push(wire([port, output, "n", port]));
        }
        wired(nodes, cables)
    }

    fn run(
        &mut self,
        node: &str,
        config: Value,
        wires: Vec<(&str, Wire)>,
    ) -> (BTreeMap<String, Values>, Option<Picture>) {
        let graph = Self::graph(node, config, wires);
        let mut plan = self.0.compile(&graph).unwrap();
        let results = plan.run().unwrap();
        let image = &results["n"]["image"][0];
        if image.is_null() {
            return (results, None);
        }
        let side = |key: &str| image["texture"][key].as_u64().unwrap() as usize;
        assert_eq!(image["texture"]["format"], "rgba8");
        let picture = Picture {
            width: side("width"),
            height: side("height"),
            format: "rgba8",
            bytes: bytes(plan.read_buffer("n", "image", None).unwrap()),
        };
        assert_eq!(picture.bytes.len(), 4 * picture.width * picture.height);
        (results, Some(picture))
    }

    fn light<const N: usize>(
        &mut self,
        node: &str,
        config: Value,
        wires: [(&str, Option<&Picture>); N],
    ) -> Option<Vec<[f64; 4]>> {
        if !graphics() {
            return None;
        }
        let wires = wires.into_iter();
        let wires = wires.filter_map(|(port, picture)| Some((port, picture?.node())));
        let graph = Self::graph(node, config, wires.collect());
        let mut plan = self.0.compile(&graph).unwrap();
        plan.run().unwrap();
        match plan.read_buffer("n", "image", Some("rgba16f")) {
            Ok(MediaBuffer::F32(light)) => {
                let pixels = light
                    .as_chunks()
                    .0
                    .iter()
                    .map(|pixel: &[f32; 4]| pixel.map(f64::from));
                Some(pixels.collect())
            }
            Ok(other) => panic!("{other:?}"),
            Err(error) => needs_graphics(error),
        }
    }

    fn composite(
        &mut self,
        front: Option<&Picture>,
        back: Option<&Picture>,
        config: Value,
    ) -> Option<Vec<[f64; 4]>> {
        let wires = [("layer0", front), ("background", back)];
        self.light(COMPOSITE, config, wires)
    }
}

const COMPOSITE: &str = "composite";
const MASK: &str = "mask";

fn bytes(buffer: MediaBuffer) -> Vec<u8> {
    match buffer {
        MediaBuffer::Bytes(bytes) => bytes,
        other => panic!("{other:?}"),
    }
}

fn light(level: u8) -> f64 {
    lit(f64::from(level) / 255.)
}

fn lit(n: f64) -> f64 {
    if n <= 0.04045 {
        n / 12.92
    } else {
        ((n + 0.055) / 1.055).powf(2.4)
    }
}

fn painted(light: f64) -> f64 {
    if light <= 0.0031308 {
        light * 12.92
    } else {
        1.055 * light.powf(1. / 2.4) - 0.055
    }
}

fn veiled([r, g, b, a]: [u8; 4], opacity: f64) -> [f64; 4] {
    let alpha = f64::from(a) / 255. * opacity;
    [light(r) * alpha, light(g) * alpha, light(b) * alpha, alpha]
}

fn blended(mode: &str, f: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let (near, far) = (f[3], b[3]);
    let mut mixed = std::array::from_fn(|c| {
        let apart = f[c] * (1. - far) + b[c] * (1. - near);
        let (over, under) = (f[c] * far, b[c] * near);
        apart
            + match mode {
                "Over" => over,
                "Add" => over + under,
                "Multiply" => f[c] * b[c],
                "Screen" => over + under - f[c] * b[c],
                "Lighten" => over.max(under),
                "Darken" => over.min(under),
                "Subtract" => under - over,
                "Difference" => (over - under).abs(),
                _ => {
                    let [top, base] = [f, b].map(|p| painted(p[c] / p[3].max(1e-9)));
                    lit(base + (2. * top - 1.) * base.min(1. - base)) * near * far
                }
            }
    });
    mixed[3] = near + far - if mode == "Add" { 0. } else { near * far };
    mixed[3] = mixed[3].min(1.);
    mixed
}

#[tokio::test]
async fn every_mode_blends_light_in_the_frame_of_the_background() {
    let mut bench = Bench::new(COMPOSITE).await;
    let (front, back) = (Picture::noise(31, 48, 1), Picture::noise(64, 33, 2));
    for mode in [
        "Over",
        "Add",
        "Multiply",
        "Screen",
        "Overlay",
        "Lighten",
        "Darken",
        "Subtract",
        "Difference",
    ] {
        for opacity in [0.25, 1.] {
            let config = json!({"modes":{"layer0": mode}, "opacity0": opacity});
            let Some(out) = bench.composite(Some(&front), Some(&back), config) else {
                return;
            };
            assert_eq!(out.len(), 64 * 33);
            for (x, y) in (0..33).flat_map(|y| (0..64).map(move |x| (x, y))) {
                let (u, v) = (x as i64 - 16, y as i64 + 7);
                let inside = (0..31).contains(&u);
                let from = if inside {
                    front.at(u as usize, v as usize)
                } else {
                    [0; 4]
                };
                let exact = blended(mode, veiled(from, opacity), veiled(back.at(x, y), 1.));
                let pixel = out[64 * y + x];
                for (a, e) in pixel.into_iter().zip(exact) {
                    assert!(
                        (a - e).abs() < 0.02,
                        "{mode} {opacity} {from:?}: {pixel:?}, not {exact:?}"
                    );
                }
            }
        }
    }
}

#[tokio::test]
async fn layers_blend_from_the_lowest_up() {
    let mut bench = Bench::new(COMPOSITE).await;
    let back = Picture::noise(40, 30, 21);
    let sizes = [(36, 34), (30, 30), (44, 26)];
    let [zero, one, two] = sizes.map(|(w, h)| Picture::noise(w, h, w as u32));
    let config = json!({
        "order": ["layer1", "layer2", "layer0"],
        "modes": {"layer0":"Multiply", "layer1":"Difference", "layer2":"Subtract"},
        "opacity0": 0.7, "opacity1": 0.9, "opacity2": 0.4,
    });
    let wires = [
        ("background", Some(&back)),
        ("layer0", Some(&zero)),
        ("layer1", Some(&one)),
        ("layer2", Some(&two)),
    ];
    let Some(out) = bench.light(COMPOSITE, config, wires) else {
        return;
    };
    let rising = [
        ("Multiply", 0.7, zero),
        ("Subtract", 0.4, two),
        ("Difference", 0.9, one),
    ];
    for (i, pixel) in out.into_iter().enumerate() {
        let (x, y) = (i % 40, i / 40);
        let mut exact = veiled(back.at(x, y), 1.);
        for (mode, opacity, layer) in &rising {
            let (u, v) = (x + layer.width / 2, y + layer.height / 2);
            if (20..20 + layer.width).contains(&u) && (15..15 + layer.height).contains(&v) {
                let front = veiled(layer.at(u - 20, v - 15), *opacity);
                exact = blended(mode, front, exact);
            }
        }
        for (a, e) in pixel.into_iter().zip(exact) {
            assert!((a - e).abs() < 0.02, "{x} {y}: {pixel:?}, not {exact:?}");
        }
    }
}

#[tokio::test]
async fn composite_says_what_an_empty_input_means() {
    let mut bench = Bench::new(COMPOSITE).await;
    let picture = Picture::noise(5, 4, 7);
    let wires = vec![("background", picture.node())];
    let (results, out) = bench.run(COMPOSITE, json!({"opacity0": 0.3}), wires);
    assert_eq!(out.unwrap(), picture);
    assert_eq!(results["n"]["image"][0], results["background"]["image"][0]);
    let clear = Picture::new(5, 4, |_, _| [0; 4]);
    let config = json!({"modes":{"layer0":"Multiply"}, "opacity0": 0.3});
    let alone = bench.composite(Some(&picture), None, config.clone());
    assert_eq!(alone, bench.composite(Some(&picture), Some(&clear), config));
    let unsaid = vec![
        ("layer0", picture.node()),
        ("opacity0", nothing("value")),
        ("background", picture.node()),
    ];
    let out = bench.run(COMPOSITE, json!({}), unsaid).1;
    assert_eq!(out.unwrap(), picture);
    for wires in [
        vec![],
        vec![
            ("layer0", nothing("image")),
            ("background", nothing("image")),
        ],
    ] {
        assert_eq!(bench.run(COMPOSITE, json!({}), wires).1, None);
    }
}

#[tokio::test]
async fn a_mask_scales_light_by_its_alpha_or_painted_brightness() {
    let mut bench = Bench::new(MASK).await;
    let (image, matte) = (Picture::noise(40, 30, 8), Picture::noise(20, 36, 9));
    let gray = Picture::gray(20, 36, |x, y| matte.at(x, y)[0]);
    for (mask, channel) in [(&matte, "Alpha"), (&matte, "Luminance"), (&gray, "Alpha")] {
        for invert in [false, true] {
            let config = json!({"channel": channel, "invert": invert});
            let wires = [("image", Some(&image)), ("mask", Some(mask))];
            let Some(out) = bench.light(MASK, config, wires) else {
                return;
            };
            for (x, y) in (0..30).flat_map(|y| (0..40).map(move |x| (x, y))) {
                let level = if (10..30).contains(&x) {
                    let [r, g, b, a] = matte.at(x - 10, y + 3);
                    let bright = 0.2126 * light(r) + 0.7152 * light(g) + 0.0722 * light(b);
                    match (mask.format, channel) {
                        ("r8", _) => f64::from(r) / 255.,
                        (_, "Alpha") => f64::from(a) / 255.,
                        _ => painted(bright) * f64::from(a) / 255.,
                    }
                } else {
                    0.
                };
                let [r, g, b, a] = image.at(x, y);
                let alpha = f64::from(a) / 255. * if invert { 1. - level } else { level };
                let exact = [light(r) * alpha, light(g) * alpha, light(b) * alpha, alpha];
                let pixel = out[40 * y + x];
                let near = |(a, e): (f64, f64)| (a - e).abs() < 0.02;
                assert!(
                    pixel.into_iter().zip(exact).all(near),
                    "{channel} {invert} {x} {y}: {pixel:?}, not {exact:?}"
                );
            }
        }
    }
}

#[tokio::test]
async fn mask_says_what_an_empty_input_means() {
    let mut bench = Bench::new(MASK).await;
    let picture = Picture::noise(5, 4, 12);
    let config = json!({"invert": true});
    let (results, out) = bench.run(MASK, config.clone(), vec![("image", picture.node())]);
    assert_eq!(out.unwrap(), picture);
    assert_eq!(results["n"]["image"][0], results["image"]["image"][0]);
    let wires = vec![("image", picture.node()), ("invert", nothing("pressed"))];
    assert_eq!(bench.run(MASK, config.clone(), wires).1.unwrap(), picture);
    for wires in [
        vec![],
        vec![("mask", picture.node())],
        vec![("image", nothing("image")), ("mask", picture.node())],
        vec![("image", picture.node()), ("mask", nothing("image"))],
        vec![
            ("image", picture.node()),
            ("mask", picture.node()),
            ("invert", nothing("pressed")),
        ],
    ] {
        assert_eq!(bench.run(MASK, config.clone(), wires).1, None);
    }
}

async fn shows_without_an_error(node: &str, states: Vec<(Value, Vec<(&str, Wire)>)>) {
    let mut live = Bench::new(node).await.0.live(&Graph::default()).unwrap();
    let mut presenter = gemma::Presenter::default();
    for (i, (config, wires)) in states.into_iter().enumerate() {
        live.update(&Bench::graph(node, config, wires)).unwrap();
        live.refresh(&["n".into()]).unwrap();
        let frame = live.prepare_preview(&["n".into()], None, false)(&mut presenter).unwrap();
        let shown = &frame.displays["n"];
        assert_eq!(shown["error"], Value::Null, "{i}: {shown}");
        assert_eq!(live.errors(), &Default::default());
    }
}

#[tokio::test]
async fn composite_shows_every_kind_of_picture_without_an_error() {
    let one = Picture::new(1, 1, |_, _| [9, 8, 7, 0]);
    let line = Picture::noise(400, 1, 13);
    let noise = Picture::noise(150, 100, 14);
    let states = vec![
        (json!({}), vec![]),
        (
            json!({}),
            vec![("layer0", nothing("image")), ("opacity0", nothing("value"))],
        ),
        (
            json!({"modes":{"layer0":"Add"}}),
            vec![("layer0", one.node()), ("background", line.node())],
        ),
        (
            json!({}),
            vec![("layer0", noise.node()), ("background", one.node())],
        ),
        (
            json!({}),
            vec![("background", noise.node()), ("opacity0", number(-1e300))],
        ),
    ];
    shows_without_an_error(COMPOSITE, states).await;
}

#[tokio::test]
async fn mask_shows_every_kind_of_picture_without_an_error() {
    let one = Picture::new(1, 1, |_, _| [9, 8, 7, 0]);
    let line = Picture::noise(400, 1, 13);
    let noise = Picture::noise(150, 100, 14);
    let gray = Picture::gray(300, 40, |x, y| (x * y) as u8);
    let states = vec![
        (json!({}), vec![]),
        (
            json!({}),
            vec![("mask", noise.node()), ("invert", nothing("pressed"))],
        ),
        (
            json!({}),
            vec![("image", one.node()), ("mask", noise.node())],
        ),
        (
            json!({"channel": "Luminance"}),
            vec![("image", noise.node()), ("mask", line.node())],
        ),
        (
            json!({"invert": true}),
            vec![("image", line.node()), ("mask", gray.node())],
        ),
    ];
    shows_without_an_error(MASK, states).await;
}

#[tokio::test]
async fn composite_keeps_its_controls_when_a_picture_failed_and_shows_it_once_it_is_repaired() {
    survives_a_failed_picture(COMPOSITE, ["layer0", "background"], ["opacity0", "modes"]).await;
}

#[tokio::test]
async fn mask_keeps_its_controls_when_a_picture_failed_and_shows_it_once_it_is_repaired() {
    survives_a_failed_picture(MASK, ["image", "mask"], ["invert", "channel"]).await;
}

async fn survives_a_failed_picture(node: &str, ports: [&'static str; 2], controls: [&str; 2]) {
    const INK: &str = r#"export default class {
        torn = false;
        static test = 'fields torn:boolean; in torn; out image:texture';
        execute(rows) { return rows.map(({ torn }) => ({ image: { width: 4, height: 4, data: () => {
            if (torn) throw Error("torn ink");
            return new Uint8Array(64).fill(255);
        } } })); }
    }"#;
    let mut engine = Bench::new(node).await.0;
    engine.fixture("ink", INK).unwrap();
    let graph = |torn: [bool; 2]| {
        let wire = |i: usize| (ports[i], Wire("ink", "image", json!({"torn": torn[i]})));
        Bench::graph(node, json!({}), vec![wire(0), wire(1)])
    };
    let mut live = engine.live(&graph([false, false])).unwrap();
    let mut presenter = gemma::Presenter::default();
    for torn in [[true, false], [false, true], [true, true], [false, false]] {
        live.update(&graph(torn)).unwrap();
        live.refresh(&["n".into()]).unwrap();
        let frame = live.prepare_preview(&["n".into()], None, false)(&mut presenter).unwrap();
        let card = &frame.displays["n"];
        assert_eq!(card["error"], Value::Null, "{node} {torn:?}: {card}");
        let drawn = card.to_string();
        for control in controls {
            assert!(drawn.contains(&format!("\"{control}\"")), "{node}: {drawn}");
        }
        let failed = torn.iter().filter(|torn| **torn).count();
        assert_eq!(
            drawn.matches("\"Failed\"").count(),
            failed,
            "{node} {torn:?}: {drawn}"
        );
        let reason = card["media_error"].as_str().unwrap_or_default();
        assert_eq!(reason.contains("torn ink"), failed > 0, "{node}: {reason}");
    }
}

#[tokio::test]
async fn levels_reads_and_returns_the_numbers_of_a_picture_of_numbers() {
    if !graphics() {
        return;
    }
    let mut bench = Bench::new("levels").await;
    let picture = json!({"width": 4, "format": "r32f", "bytes": [-3, 500, 1250, 100_000]});
    let config = json!({"black": 500, "white": 2000});
    let wires = vec![("image", Wire("picture", "image", picture))];
    let graph = Bench::graph("levels", config, wires);
    let mut plan = bench.0.compile(&graph).unwrap();
    let results = plan.run().unwrap();
    assert_eq!(results["n"]["image"][0]["texture"]["format"], "r32f");
    match plan.read_buffer("n", "image", Some("r32f")) {
        Ok(MediaBuffer::F32(found)) if cfg!(target_os = "macos") => {
            assert_eq!(found.len(), 4);
            for (level, wanted) in found.iter().zip([0., 0., 0.5, 1.]) {
                assert!((level - wanted).abs() <= f32::EPSILON, "{found:?}");
            }
        }
        Ok(MediaBuffer::F32(found)) => assert_eq!(found, [0., 0., 0.5, 1.]),
        Ok(other) => panic!("{other:?}"),
        Err(error) => needs_graphics(error),
    }
}
