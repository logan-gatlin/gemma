use gemma::{Connection, Endpoint, Engine, Graph, PreviewFrame, Project};
use serde_json::{Value, json};
use std::{path::Path, sync::LazyLock};

const SMALL: [(&str, &str); 10] = [
    ("relay", "inputs: { value: input(number(), 0) }, outputs: { value: number() }, execute: ({ forward }) => ({ value: forward('value') })"),
    ("tint", "inputs: { color: input(vector(3), [0, 0, 0]) }, outputs: { color: color() }, execute: ({ forward }) => ({ color: forward('color') })"),
    ("fixed", "settings: { value: setting(any(), 0), shape: setting(any(), 0) },
        outputs: ({ value, shape }) => ({ value: shape || ({ boolean, number, string }[typeof value] ?? any)() }),
        execute: ({ config }) => ({ value: config.value })"),
    ("window", "settings: { start: setting(number(), 0), width: setting(number(), 1) }, outputs: { value: boolean() },
        execute({ config: { start, width } }) {
            const now = performance.now();
            return { value: now >= start * 1000 && now < start * 1000 + width };
        }"),
    ("now", "outputs: { value: number() }, execute: () => ({ value: performance.now() / 1000 })"),
    ("both", "inputs: { a: boolean(), b: boolean() }, outputs: { value: boolean() },
        execute: ({ inputs: { a, b } }) => ({ value: a && b })"),
    ("tally", "remembers: true, everyTick: true, inputs: { count: boolean() }, outputs: { value: number() },
        execute: ({ previous, rises }) => ({ value: (previous?.outputs.value ?? 0) + (rises('count') ? 1 : 0) })"),
    ("capture", "remembers: true, everyTick: true, inputs: { value: number(), trigger: boolean() }, outputs: { value: number() },
        execute: ({ inputs, previous, rises }) => ({ value: rises('trigger') ? inputs.value : previous?.outputs.value ?? null })"),
    ("last", "remembers: true, everyTick: true, inputs: { value: number() }, outputs: { value: number() },
        execute: ({ previous }) => ({ value: previous?.inputs.value ?? null })"),
    ("first", "inputs: { a: any(), b: any(), c: any() }, outputs() {
            const known = ['a', 'b', 'c'].map(name => typeOf(name)).filter(Boolean);
            return { value: known.length ? union(...known) : any() };
        },
        execute: ({ inputs: { a, b, c } }) => ({ value: a ?? b ?? c })"),
];

pub fn wire([from, output, to, input]: [&str; 4]) -> Connection {
    let [from, to] = [(from, output), (to, input)].map(|(node, port)| Endpoint {
        node: node.into(),
        port: port.into(),
    });
    Connection::new(from, to)
}

pub fn cable(from: &str, to: &str) -> Connection {
    let [from, to] = [from, to].map(|end| end.trim().rsplit_once(['.', ':']).unwrap());
    wire([from.0, from.1, to.0, to.1])
}

pub fn wired(nodes: Value, wires: impl IntoIterator<Item = Connection>) -> Graph {
    let mut graph: Graph = serde_json::from_value(json!({"nodes": nodes})).unwrap();
    graph.connections.extend(wires);
    graph
}

pub fn refused(engine: &mut Engine, kind: &str, config: &Value) -> String {
    let config = serde_json::from_value(config.clone()).unwrap();
    let refused = engine.resolve(kind, &config).unwrap().refused;
    Vec::from_iter(refused.into_values().map(|refused| refused.message)).join(" ")
}

pub fn face(frame: &PreviewFrame, id: &str) -> Value {
    fn rooted(value: &mut Value, frame: &PreviewFrame) {
        match value {
            Value::Object(fields) => {
                for (key, value) in fields {
                    if key == "root"
                        && let Some(number) = value.as_u64()
                    {
                        let part = &frame.parts[&(number as u32)];
                        *value = serde_json::from_str(part.get()).unwrap();
                    }
                    rooted(value, frame);
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|item| rooted(item, frame)),
            _ => {}
        }
    }
    let mut face = serde_json::from_str(frame.displays[id].get()).unwrap();
    rooted(&mut face, frame);
    face
}

pub fn shipped() -> &'static Project {
    static SHIPPED: LazyLock<Project> = LazyLock::new(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        Project::restore(root).unwrap();
        Project::open(root).unwrap()
    });
    &SHIPPED
}

pub fn graphics() -> bool {
    let wanted = std::env::var_os("GEMMA_NO_GRAPHICS").is_none();
    if !wanted {
        eprintln!("NOT CHECKED, because GEMMA_NO_GRAPHICS is set");
    }
    wanted
}

pub fn needs_graphics(error: impl std::fmt::Display) -> ! {
    panic!("{error}\nGEMMA_NO_GRAPHICS=1 leaves out the tests that need a graphics card.")
}

pub fn library_node(kind: &str) -> String {
    match SMALL.iter().find(|(name, _)| *name == kind) {
        Some((_, body)) => format!("export default {{ {body} }}"),
        None => format!("export {{ default }} from {:?};", node_file(kind)),
    }
}

pub fn node_file(kind: &str) -> &'static Path {
    #[cfg(target_os = "linux")]
    crate::meter::node(kind);
    let named = |key: &String| key == kind || key.split_once('#').is_some_and(|(_, id)| id == kind);
    let (_, file) = shipped().nodes.iter().find(|(key, _)| named(key)).unwrap();
    file
}

pub fn node_path(kind: &str) -> String {
    node_file(kind).to_str().unwrap().replace('\\', "/")
}

pub fn in_own_process(test: &str) -> bool {
    if std::env::var_os("GEMMA_OWN_PROCESS").is_some() {
        return true;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env("GEMMA_OWN_PROCESS", "1")
        .output()
        .unwrap();
    let said = [output.stdout, output.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    assert!(
        output.status.success() && said.contains("1 passed"),
        "{said}"
    );
    false
}
