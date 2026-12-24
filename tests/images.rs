mod shown;
use gemma::{Engine, Graph, MediaBuffer, Project, Values};
use serde_json::{Value, json};
use shown::look;
use std::collections::BTreeMap;

const PICTURE: &str = r#"export default {
    config: { width: 1, height: 1, format: "rgba8", bytes: [] },
    outputs: { image: texture() },
    execute: ({ config: { width, height, format, bytes } }) =>
        ({ image: createTexture({ width, height, format }, bytes) }),
}"#;
const NOTHING: &str = "export default {
    outputs: { image: texture(), value: number(), mode: choice('Over', 'Add', 'Multiply') },
    execute: () => null,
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

    fn alpha(&self) -> Vec<u8> {
        self.bytes.iter().skip(3).step_by(4).copied().collect()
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
    Wire("@gemma/basics#number", "value", json!({ "value": value }))
}

fn nothing(port: &'static str) -> Wire {
    Wire("nothing", port, json!({}))
}

struct Bench(Engine);

impl Bench {
    async fn new() -> Self {
        let kinds = [COMPOSITE, MASK, "@gemma/basics#number"];
        let nodes = kinds.map(|kind| json!({"id": kind, "kind": kind}));
        let graph = serde_json::from_value(json!({"nodes": nodes})).unwrap();
        let project = Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
        let mut engine = project.engine(&graph).unwrap();
        engine.register("picture", PICTURE).await.unwrap();
        engine.register("nothing", NOTHING).await.unwrap();
        Self(engine)
    }

    fn graph(node: &str, config: Value, wires: Vec<(&str, Wire)>) -> Graph {
        let mut nodes = vec![json!({"id": "n", "kind": node, "config": config})];
        let mut connections = vec![];
        for (port, Wire(kind, output, config)) in wires {
            nodes.push(json!({"id": port, "kind": kind, "config": config}));
            connections.push(json!({
                "from": {"node": port, "port": output}, "to": {"node": "n", "port": port},
            }));
        }
        serde_json::from_value(json!({"nodes": nodes, "connections": connections})).unwrap()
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
        let image = &results["n"]["image"];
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

    fn composite(
        &mut self,
        front: Option<&Picture>,
        back: Option<&Picture>,
        config: Value,
    ) -> Option<Vec<[f64; 4]>> {
        let wires = [("foreground", front), ("background", back)]
            .into_iter()
            .filter_map(|(port, picture)| Some((port, picture?.node())))
            .collect();
        let mut plan = self
            .0
            .compile(&Self::graph(COMPOSITE, config, wires))
            .unwrap();
        plan.run().unwrap();
        match plan.read_buffer("n", "image", Some("rgba16f")) {
            Ok(MediaBuffer::F32(light)) => {
                let pixels = light
                    .as_chunks()
                    .0
                    .iter()
                    .map(|&[r, g, b, a]| [r * a, g * a, b * a, a].map(f64::from));
                Some(pixels.collect())
            }
            Ok(other) => panic!("{other:?}"),
            Err(error) => {
                let error = error.to_string();
                assert!(error.contains("needs WebGPU"), "{error}");
                eprintln!("NOT CHECKED: there is no WebGPU adapter");
                None
            }
        }
    }

    fn mask(&mut self, image: &Picture, mask: &Picture, config: Value) -> Picture {
        let wires = vec![("image", image.node()), ("mask", mask.node())];
        self.run(MASK, config, wires).1.unwrap()
    }

    fn coverage(&mut self, width: usize, height: usize, mask: &Picture, config: Value) -> Vec<u8> {
        let white = Picture::new(width, height, |_, _| [255; 4]);
        self.mask(&white, mask, config).alpha()
    }
}

const COMPOSITE: &str = "@gemma/graphics#composite";
const MASK: &str = "@gemma/graphics#mask";

fn bytes(buffer: MediaBuffer) -> Vec<u8> {
    match buffer {
        MediaBuffer::Bytes(bytes) => bytes,
        other => panic!("{other:?}"),
    }
}

fn light(level: u8) -> f64 {
    let n = f64::from(level) / 255.;
    if n <= 0.04045 {
        n / 12.92
    } else {
        ((n + 0.055) / 1.055).powf(2.4)
    }
}

fn blended(mode: &str, opacity: f64, front: [u8; 4], back: [u8; 4]) -> [f64; 4] {
    let part = |p: [u8; 4], share: f64| {
        let alpha = f64::from(p[3]) / 255. * share;
        [
            light(p[0]) * alpha,
            light(p[1]) * alpha,
            light(p[2]) * alpha,
            alpha,
        ]
    };
    let (f, b) = (part(front, opacity), part(back, 1.));
    let mut mixed = std::array::from_fn(|c| match mode {
        "Over" => f[c] + b[c] * (1. - f[3]),
        "Add" => f[c] + b[c],
        _ => f[c] * (1. - b[3]) + b[c] * (1. - f[3]) + f[c] * b[c],
    });
    mixed[3] = mixed[3].min(1.);
    mixed
}

#[tokio::test]
async fn every_mode_blends_light_in_the_frame_of_the_background() {
    let mut bench = Bench::new().await;
    let (front, back) = (Picture::noise(31, 48, 1), Picture::noise(64, 33, 2));
    for mode in ["Over", "Add", "Multiply"] {
        for opacity in [0.25, 1.] {
            let config = json!({"mode": mode, "opacity": opacity});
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
                let exact = blended(mode, opacity, from, back.at(x, y));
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
async fn composite_says_what_an_empty_input_means() {
    let mut bench = Bench::new().await;
    let picture = Picture::noise(5, 4, 7);
    let wires = vec![("background", picture.node())];
    let (results, out) = bench.run(COMPOSITE, json!({"opacity": 0.3}), wires);
    assert_eq!(out.unwrap(), picture);
    assert_eq!(results["n"], results["background"]);
    let clear = Picture::new(5, 4, |_, _| [0; 4]);
    let config = json!({"mode": "Multiply", "opacity": 0.3});
    let alone = bench.composite(Some(&picture), None, config.clone());
    assert_eq!(alone, bench.composite(Some(&picture), Some(&clear), config));
    for wires in [
        vec![],
        vec![
            ("foreground", nothing("image")),
            ("background", nothing("image")),
        ],
        vec![
            ("foreground", picture.node()),
            ("opacity", nothing("value")),
        ],
        vec![("foreground", picture.node()), ("mode", nothing("mode"))],
    ] {
        assert_eq!(bench.run(COMPOSITE, json!({}), wires).1, None);
    }
}

fn luminance([r, g, b, a]: [u8; 4]) -> f64 {
    (0.2126 * light(r) + 0.7152 * light(g) + 0.0722 * light(b)) * f64::from(a)
}

#[tokio::test]
async fn a_mask_scales_alpha_by_its_alpha_luminance_or_coverage() {
    let mut bench = Bench::new().await;
    let (image, matte) = (Picture::noise(40, 30, 8), Picture::noise(40, 30, 9));
    let gray = Picture::gray(40, 30, |x, y| matte.at(x, y)[0]);
    for (mask, channel) in [
        (&matte, "Alpha"),
        (&matte, "Luminance"),
        (&gray, "Alpha"),
        (&gray, "Luminance"),
    ] {
        for invert in [false, true] {
            let out = bench.mask(&image, mask, json!({"channel": channel, "invert": invert}));
            for (x, y) in (0..30).flat_map(|y| (0..40).map(move |x| (x, y))) {
                let m = matte.at(x, y);
                let level = match (mask.format, channel) {
                    ("r8", _) => f64::from(m[0]),
                    (_, "Alpha") => f64::from(m[3]),
                    _ => (luminance(m) + 0.5 - 1e-9).floor(),
                };
                let level = if invert { 255. - level } else { level };
                let (from, to) = (image.at(x, y), out.at(x, y));
                let alpha = f64::from(from[3]) * level / 255.;
                assert!(
                    (f64::from(to[3]) - alpha).abs() <= 0.5 + 1e-9,
                    "{from:?} {m:?} {to:?}"
                );
                let color = if to[3] == 0 {
                    [0; 3]
                } else {
                    from[..3].try_into().unwrap()
                };
                assert_eq!(to[..3], color);
            }
        }
    }
    let ends = Picture::new(3, 1, |x, _| {
        [[255; 4], [0, 0, 0, 255], [255, 255, 255, 0]][x]
    });
    let config = json!({"channel": "Luminance"});
    assert_eq!(bench.coverage(3, 1, &ends, config), [255, 0, 0]);
}

#[tokio::test]
async fn a_mask_and_its_inverse_share_out_every_pixel() {
    let mut bench = Bench::new().await;
    let matte = Picture::noise(31, 22, 10);
    for channel in ["Alpha", "Luminance"] {
        for feather in [0., 0.4, 7.3, 60.] {
            let mut part = |invert: bool| {
                let config = json!({"channel": channel, "invert": invert, "feather": feather});
                bench.coverage(36, 20, &matte, config)
            };
            let (keep, rest) = (part(false), part(true));
            assert!(keep.iter().zip(&rest).all(|(a, b)| a ^ b == 255));
        }
    }
}

fn blurred(line: &[f64], radius: f64) -> Vec<f64> {
    let (n, reach) = (line.len() as i64, radius.floor() as i64);
    let mut line = line.to_vec();
    for _ in 0..3 {
        let at = |x: i64| line[x.clamp(0, n - 1) as usize];
        let sums = (0..n).map(|x| {
            let inside: f64 = (x - reach..=x + reach).map(at).sum();
            let ends = at(x - reach - 1) + at(x + reach + 1);
            (inside + ends * (radius - reach as f64)) / (2. * radius + 1.)
        });
        line = sums.collect();
    }
    line
}

#[tokio::test]
async fn feathering_is_a_soft_blur_of_the_mask() {
    let mut bench = Bench::new().await;
    let (width, height) = (33, 21);
    let matte = Picture::noise(width, height, 11);
    let dots = Picture::new(width, height, |x, y| {
        let inside = (y == 3 && (x == 2 || x > 27)) || (y == 12 && x == 9);
        [255, 255, 255, if inside { 200 } else { 0 }]
    });
    let feathers = [0.6, 3., 6., 13.7, 80., 1000.];
    for (matte, feather) in [&matte, &dots]
        .into_iter()
        .flat_map(|m| feathers.map(|f| (m, f)))
    {
        let radius = feather / 6.;
        let mut rows: Vec<Vec<f64>> = (0..height)
            .map(|y| (0..width).map(|x| f64::from(matte.at(x, y)[3])).collect())
            .collect();
        rows.iter_mut().for_each(|row| *row = blurred(row, radius));
        for x in 0..width {
            let column: Vec<_> = rows.iter().map(|row| row[x]).collect();
            for (y, level) in blurred(&column, radius).into_iter().enumerate() {
                rows[y][x] = level;
            }
        }
        let out = bench.coverage(width, height, matte, json!({"feather": feather}));
        for (a, e) in out.iter().zip(rows.iter().flatten()) {
            assert!((f64::from(*a) - e).abs() <= 0.501, "{feather}: {a} {e}");
        }
    }
    let mut wide =
        |feather: f64| bench.coverage(width, height, &matte, json!({"feather": feather}));
    assert_eq!(wide(1e300), wide(1e6));
}

#[tokio::test]
async fn feather_is_the_width_of_the_soft_edge() {
    let mut bench = Bench::new().await;
    let edge = Picture::gray(200, 3, |x, _| if x < 100 { 255 } else { 0 });
    for feather in [6, 20, 60] {
        let out = bench.coverage(200, 3, &edge, json!({"feather": feather}));
        assert_eq!(out[..200], out[200..400]);
        let row = &out[..200];
        assert!(row.windows(2).all(|pair| pair[0] >= pair[1]), "{row:?}");
        for x in 0..100 {
            let sum = u16::from(row[x]) + u16::from(row[199 - x]);
            assert!(sum.abs_diff(255) <= 1);
        }
        let reach = feather / 2 + 2;
        assert!(row[..100 - reach].iter().all(|v| *v == 255));
        assert!(row[100 + reach..].iter().all(|v| *v == 0));
        let soft = row.iter().filter(|v| (1..255).contains(*v)).count();
        assert!(
            (feather * 7 / 10..=feather + 4).contains(&soft),
            "{feather}: {soft}"
        );
    }
    let sharp = bench.coverage(200, 3, &edge, json!({"feather": 0}));
    assert_eq!(
        bench.coverage(200, 3, &edge, json!({"feather": 0})),
        edge.bytes
    );
    let wires = vec![
        ("image", Picture::new(200, 3, |_, _| [255; 4]).node()),
        ("mask", edge.node()),
        ("feather", number(-5.)),
    ];
    let negative = bench.run(MASK, json!({"feather": 30}), wires).1.unwrap();
    assert_eq!(negative.alpha(), sharp);
}

#[tokio::test]
async fn an_even_mask_stays_even_up_to_the_border() {
    let mut bench = Bench::new().await;
    for level in [255, 77] {
        let even = Picture::gray(24, 16, |_, _| level);
        for feather in [5., 40., 1e6, 1e300] {
            let out = bench.coverage(24, 16, &even, json!({"feather": feather}));
            assert!(
                out.iter().all(|v| *v == level),
                "{level} {feather}: {out:?}"
            );
        }
    }
    let small = Picture::gray(8, 6, |_, _| 255);
    let out = bench.coverage(24, 16, &small, json!({}));
    for (i, v) in out.iter().enumerate() {
        let inside = (8..16).contains(&(i % 24)) && (5..11).contains(&(i / 24));
        assert_eq!(*v, if inside { 255 } else { 0 });
    }
    let soft = bench.coverage(24, 16, &small, json!({"feather": 6}));
    assert!(soft[5 * 24 + 7] > 0 && soft[5 * 24 + 8] < 255);
    assert_eq!(soft[0], 0);
    let large = Picture::gray(64, 16, |x, _| if (18..46).contains(&x) { 255 } else { 0 });
    let out = bench.coverage(24, 16, &large, json!({"feather": 12}));
    assert!(out[0] < 255 && out[0] > 200 && out[12] == 255, "{out:?}");
}

#[tokio::test]
async fn a_moving_mask_keeps_its_shape() {
    let mut bench = Bench::new().await;
    let blob = |shift: usize| {
        Picture::gray(90, 40, move |x, y| {
            let (dx, dy) = (x as f64 - 30. - shift as f64, y as f64 - 19.);
            (255. * (9.5 - dx.hypot(dy)).clamp(0., 1.)).round() as u8
        })
    };
    let config = json!({"feather": 17.3});
    let first = bench.coverage(90, 40, &blob(0), config.clone());
    for shift in [1, 2, 23] {
        let moved = bench.coverage(90, 40, &blob(shift), config.clone());
        for y in 0..40 {
            assert_eq!(
                moved[y * 90 + shift..(y + 1) * 90],
                first[y * 90..(y + 1) * 90 - shift]
            );
        }
    }
}

#[tokio::test]
async fn a_mask_cuts_pixels_anywhere_in_a_buffer() {
    let mut engine = Engine::new().unwrap();
    let source = format!(
        r#"import {{ cut }} from "{}/libraries/graphics/pixels.js";
        export default {{
            outputs: {{ result: any() }},
            execute: () => ({{ result: [0, 1, 2, 3, 4].map(offset => {{
                const all = new Uint8Array(20).fill(64);
                cut({{ data: all.subarray(offset, offset + 12) }}, [0, 127, 255]);
                return Array.from(all);
            }}) }}),
        }};"#,
        env!("CARGO_MANIFEST_DIR")
    );
    engine.register("probe", source).await.unwrap();
    let none = Values::new();
    let result = engine.execute("probe", &none, &none).unwrap()["result"].clone();
    for offset in 0..5 {
        let mut expected = [64; 20];
        expected[offset..offset + 4].fill(0);
        expected[offset + 7] = 32;
        assert_eq!(result[offset], json!(expected), "{offset}");
    }
}

#[tokio::test]
async fn mask_says_what_an_empty_input_means() {
    let mut bench = Bench::new().await;
    let picture = Picture::noise(5, 4, 12);
    let config = json!({"invert": true, "feather": 3});
    let (results, out) = bench.run(MASK, config.clone(), vec![("image", picture.node())]);
    assert_eq!(out.unwrap(), picture);
    assert_eq!(results["n"], results["image"]);
    let wires = vec![("image", picture.node()), ("feather", nothing("value"))];
    assert_eq!(bench.run(MASK, config.clone(), wires).1.unwrap(), picture);
    for wires in [
        vec![],
        vec![("mask", picture.node())],
        vec![("image", nothing("image")), ("mask", picture.node())],
        vec![("image", picture.node()), ("mask", nothing("image"))],
        vec![
            ("image", picture.node()),
            ("mask", picture.node()),
            ("feather", nothing("value")),
        ],
    ] {
        assert_eq!(bench.run(MASK, config.clone(), wires).1, None);
    }
}

#[tokio::test]
async fn faces_show_every_kind_of_picture_without_an_error() {
    let one = Picture::new(1, 1, |_, _| [9, 8, 7, 0]);
    let line = Picture::noise(400, 1, 13);
    let noise = Picture::noise(300, 200, 14);
    let gray = Picture::gray(300, 200, |x, y| (x * y) as u8);
    let states = [
        (COMPOSITE, json!({}), vec![]),
        (
            COMPOSITE,
            json!({}),
            vec![
                ("foreground", nothing("image")),
                ("opacity", nothing("value")),
            ],
        ),
        (
            COMPOSITE,
            json!({"mode": "Add"}),
            vec![("foreground", one.node()), ("background", line.node())],
        ),
        (
            COMPOSITE,
            json!({}),
            vec![("foreground", noise.node()), ("background", one.node())],
        ),
        (
            COMPOSITE,
            json!({}),
            vec![("background", noise.node()), ("opacity", number(-1e300))],
        ),
        (MASK, json!({}), vec![]),
        (
            MASK,
            json!({}),
            vec![("mask", noise.node()), ("feather", nothing("value"))],
        ),
        (
            MASK,
            json!({}),
            vec![
                ("image", one.node()),
                ("mask", noise.node()),
                ("feather", number(1e300)),
            ],
        ),
        (
            MASK,
            json!({"channel": "Luminance"}),
            vec![("image", noise.node()), ("mask", line.node())],
        ),
        (
            MASK,
            json!({"invert": true}),
            vec![("image", line.node()), ("mask", gray.node())],
        ),
    ];
    for (i, (node, config, wires)) in states.into_iter().enumerate() {
        let graph = Bench::graph(node, config, wires);
        let mut live = Bench::new().await.0.live(&graph).unwrap();
        let shown = &look(&mut live, &["n".into()], None).displays["n"];
        assert_eq!(shown["error"], Value::Null, "{i}: {shown}");
        assert_eq!(live.errors(), &Default::default());
    }
}

#[tokio::test]
async fn a_failed_picture_leaves_the_controls_and_comes_back_when_it_is_repaired() {
    const INK: &str = r#"export default {
        config: { torn: false }, outputs: { image: texture() },
        execute: ({ config }) => ({ image: createTexture({ width: 4, height: 4 }, () => {
            if (config.torn) throw Error("torn ink");
            return new Uint8Array(64).fill(255);
        }) }),
    }"#;
    for (node, ports, controls) in [
        (COMPOSITE, ["foreground", "background"], ["opacity", "mode"]),
        (MASK, ["image", "mask"], ["feather", "channel"]),
    ] {
        let mut engine = Bench::new().await.0;
        engine.register("ink", INK).await.unwrap();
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
}
