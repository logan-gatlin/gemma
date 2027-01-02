use super::screen::{Does, why};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufWriter, Write as _},
    path::Path,
    process::Command,
};

const INK: &str = "name Rings;\ninput soft: f32 = 0.4, 0 to 1;\n\nfn draw(at: vec2f) -> vec4f {\n  let p = (at - 0.5 * size) / size.y;\n  let ring = fract(length(p) * 9 + soft);\n  return vec4f(ring, 0.4 * ring, 1 - ring, tone);\n}\nconst tone = 1.0;";

const LATE: &str = "const cell = new Int32Array(new SharedArrayBuffer(4));\nexport default class {\n  static test = 'out x:number';\n  execute() {\n    Atomics.wait(cell, 0, 0, 1500);\n    return { x: performance.now() };\n  }\n}\n";

fn card(kind: &str, at: [i32; 2], values: Value, inputs: Value) -> Value {
    json!({"kind": format!("@gemma/{kind}"), "at": at, "values": values, "inputs": inputs})
}

fn keep(folder: &Path, view: [f64; 3], nodes: Value) -> Does<()> {
    let [zoom, x, y] = view;
    let whole = json!({"view": {"zoom": zoom, "center": [x, y]}, "nodes": nodes});
    fs::create_dir_all(folder).map_err(why)?;
    fs::write(folder.join("workspace.json"), whole.to_string()).map_err(why)
}

pub fn canvas(folder: &Path) -> Does<()> {
    let mut nodes = json!({
        "dial": card("basics#number", [0, 0], json!({"value": 60}), json!({})),
        "bent": card("math#math", [440, 0], json!({"op": "Add", "b": 40}), json!({"a": "dial.value"})),
        "shape": card("graphics#shape", [880, 0], json!({"shape": "Ellipse", "height": 220}), json!({"width": "bent.result"})),
        "paint": card("graphics#paint", [1320, 0], json!({"fill0": [1, 0.4, 0.2, 1], "thickness": 0}), json!({"path": "shape.path"})),
        "sheet": card("graphics#rasterize", [0, 660], json!({"size": [1280, 720]}), json!({"drawing0": "paint.drawing"})),
        "soft": card("graphics#blur", [640, 660], json!({"radius": 6}), json!({"image": "sheet.image"})),
        "screen": card("graphics#monitor", [1100, 660], json!({"size": [480, 270]}), json!({"image": "soft.image"})),
        "loose": card("basics#number", [0, 330], json!({"value": 130}), json!({})),
        "rings": card("graphics#shader", [1760, 0], json!({"source": INK, "size": [640, 360]}), json!({})),
        "box": {
            "name": "Box", "at": [880, 400], "inputs": {"In": "dial.value"},
            "outputs": {"Out": "inner.result"}, "ends": [[-600, 0], [600, 0]],
            "nodes": {"inner": card("math#math", [0, 0], json!({"op": "Add", "b": 5}), json!({"a": "in.In"}))},
        },
    });
    nodes["dial"]["name"] = "Dial".into();
    for row in 0..18 {
        for column in 0..16 {
            let (id, at) = (
                format!("n{row}-{column}"),
                [column * 440 - 2640, row * 330 + 1320],
            );
            let before = format!("n{row}-{}", column - 1);
            nodes[id] = match (column, column % 8) {
                (0, _) => card("basics#number", at, json!({"value": row}), json!({})),
                (_, 7) => card(
                    "graphics#shader",
                    at,
                    json!({"source": INK, "size": [320, 180]}),
                    json!({"soft": format!("n{row}-{}.result", column - 1)}),
                ),
                (_, 0) => card(
                    "basics#number",
                    at,
                    json!({"value": 0.1 * f64::from(row)}),
                    json!({}),
                ),
                (_, 1) => card(
                    "math#math",
                    at,
                    json!({"op": "Add", "b": 0.05}),
                    json!({"a": format!("{before}.value")}),
                ),
                _ => card(
                    "math#math",
                    at,
                    json!({"op": "Add", "b": 0.05}),
                    json!({"a": format!("{before}.result")}),
                ),
            };
        }
    }
    keep(folder, [0.62, 1000., 480.], nodes)
}

pub fn running(folder: &Path) -> Does<()> {
    let mut nodes = json!({
        "clock": card("motion#clock", [-1900, 0], json!({}), json!({})),
        "loose": card("basics#number", [-940, 0], json!({"value": 130}), json!({})),
        "shape": card("graphics#shape", [-440, 0], json!({"shape": "Ellipse"}), json!({})),
        "rings": card("graphics#shader", [680, 0], json!({"source": INK.replace(", 0 to 1", ""), "size": [256, 144]}), json!({"soft": "clock.elapsed"})),
        "screen": card("graphics#monitor", [1200, 0], json!({"size": [256, 144]}), json!({"image": "rings.image"})),
    });
    for row in 0..6 {
        let y = (row - if row < 3 { 3 } else { 2 }) * 480;
        let at = |column: i32| [(column - 4) * 520, y];
        let number = format!("fixed-{row}");
        nodes[&number] = card("basics#number", at(0), json!({"value": row}), json!({}));
        nodes[format!("list-{row}")] = card(
            "basics#list",
            at(1),
            json!({}),
            json!({"in0": "clock.elapsed", "in1": format!("{number}.value"), "in2": "clock.elapsed", "in3": "loose.value"}),
        );
        nodes[format!("series-{row}")] = card(
            "basics#number-series",
            at(2),
            json!({"count": 24, "to": row + 10}),
            json!({"from": "clock.elapsed"}),
        );
        nodes[format!("ellipse-{row}")] = card(
            "graphics#shape",
            at(3),
            json!({"shape": "Ellipse", "width": 12 + row, "square": 5}),
            json!({"height": "clock.elapsed"}),
        );
        for column in 4..9 {
            nodes[format!("dial-{row}-{column}")] = card(
                "basics#number",
                at(column),
                json!({"value": 10 * column + row}),
                json!({}),
            );
        }
    }
    keep(folder, [0.27, 160., 120.], nodes)
}

pub const BLUE: &str = "vec3f(0., 0., 1.)";

pub fn stars(folder: &Path, projects: &Path) -> Does<()> {
    let workspace = fs::read(projects.join("cube-ticking/workspace.json")).map_err(why)?;
    let mut nodes: Value = serde_json::from_slice(&workspace).map_err(why)?;
    let mut nodes = nodes["nodes"].take();
    nodes["sky"] = json!({"kind": "star-field", "at": [1200, 1000]});
    let code = fs::read_to_string(projects.join("stars/nodes/star-field.ts")).map_err(why)?;
    let old = "vec4f(col, 1.)";
    if !code.contains(old) {
        return Err("The code of the star field is another one".into());
    }
    let code = code.replace(old, &format!("vec4f({BLUE}, 1.)"));
    fs::create_dir_all(folder.join("nodes")).map_err(why)?;
    fs::write(folder.join("nodes/star-field.ts"), code).map_err(why)?;
    keep(folder, [0.45, 1500., 500.], nodes)
}

pub fn films(folder: &Path) -> Does<()> {
    fs::create_dir_all(folder).map_err(why)?;
    let mut nodes = json!({
        "dial": card("basics#number", [0, 0], json!({"value": 12}), json!({})),
        "soft": card("graphics#blur", [1000, 0], json!({}), json!({"image": "film0.image", "radius": "dial.value"})),
        "screen": card("graphics#monitor", [1500, 0], json!({"size": [560, 315]}), json!({"image": "soft.image"})),
    });
    for at in 0..4 {
        let name = format!("film{at}.mp4");
        let source = format!(
            "testsrc2=size=1920x1080:rate=30:duration=12,hue=h={}",
            at * 80
        );
        let (id, shown) = (format!("film{at}"), format!("shown{at}"));
        let across = 500 * at;
        nodes[&id] = card(
            "graphics#video",
            [across, 520],
            json!({"file": name}),
            json!({}),
        );
        nodes[&shown] = card(
            "graphics#monitor",
            [across, 1000],
            json!({"size": [320, 180]}),
            json!({"image": format!("{id}.image")}),
        );
        if folder.join("workspace.json").exists() && folder.join(&name).exists() {
            continue;
        }
        let made = Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i", &source])
            .args(["-c:v", "libx264", "-preset", "ultrafast", "-crf", "20"])
            .args(["-pix_fmt", "yuv420p", "-g", "30"])
            .arg(folder.join(&name))
            .status()
            .map_err(|e| format!("ffmpeg: {e}"))?;
        if !made.success() {
            return Err("ffmpeg makes no film".into());
        }
    }
    keep(folder, [0.62, 900., 520.], nodes)
}

const COUNT: u32 = 1_000_000;

fn cloud(folder: &Path) -> Does<()> {
    let file = fs::File::create(folder.join("cloud.ply")).map_err(why)?;
    let mut file = BufWriter::new(file);
    let head = "property float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue";
    let head = format!(
        "ply\nformat binary_little_endian 1.0\nelement vertex {COUNT}\n{head}\nend_header\n"
    );
    file.write_all(head.as_bytes()).map_err(why)?;
    let mut seed = 7u32;
    let mut chance = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    for _ in 0..COUNT {
        let (turn, high) = (chance() * std::f32::consts::TAU, chance() * 2. - 1.);
        let far = 140. + 40. * (turn * 5.).sin() * (high * 9.).cos();
        let wide = far * (1. - high * high).sqrt();
        for n in [wide * turn.cos(), far * high, wide * turn.sin()] {
            file.write_all(&n.to_le_bytes()).map_err(why)?;
        }
        let tint = [far, 90. + 80. * high, 220. * chance()].map(|n| n as u8);
        file.write_all(&tint).map_err(why)?;
    }
    file.flush().map_err(why)
}

pub fn busy(folder: &Path) -> Does<()> {
    let nodes = json!({
        "late": {"kind": "late", "at": [0, 0]},
        "stays": card("basics#number", [0, 300], json!({"value": 1}), json!({})),
        "goes": card("basics#number", [400, 300], json!({"value": 2}), json!({})),
    });
    keep(folder, [0.8, 300., 200.], nodes)?;
    fs::create_dir_all(folder.join("nodes")).map_err(why)?;
    fs::write(folder.join("nodes/late.js"), LATE).map_err(why)
}

pub fn points(folder: &Path) -> Does<()> {
    fs::create_dir_all(folder).map_err(why)?;
    if !folder.join("workspace.json").exists() {
        cloud(folder)?;
    }
    let nodes = json!({
        "cloud": card("scene#point-cloud", [0, 0], json!({"file": "cloud.ply"}), json!({})),
        "turn": card("scene#transform-3d", [0, 640], json!({}), json!({})),
        "thing": card("scene#object", [520, 200], json!({}), json!({"geometry": "cloud.places", "transform": "turn.transform"})),
        "camera": card("scene#camera", [520, 700], json!({"position": [0, 60, 620]}), json!({})),
        "render": card("scene#render", [1040, 200], json!({"size": [1280, 720]}), json!({"camera": "camera.camera", "object0": "thing.object"})),
        "screen": card("graphics#monitor", [1500, 200], json!({"size": [640, 360]}), json!({"image": "render.image"})),
    });
    keep(folder, [0.6, 1000., 520.], nodes)
}
