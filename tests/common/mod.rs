use gemma::{Connection, Endpoint, Engine, Graph, PreviewFrame, Project};
use serde_json::{Value, json};
use std::{path::Path, sync::LazyLock};

const SMALL: [(&str, &str); 10] = [
    ("relay", "static test = 'fields value:number; in value; out value:number'; value = 0; execute(rows) { return rows; }"),
    ("tint", "static test = 'fields color:color; in color; out color:color'; color = [0, 0, 0, 1]; execute(rows) { return rows; }"),
    ("fixed", "static test = 'fields value:unknown; in value:T; out value:T'; value = 0; execute(rows) { return rows; }"),
    ("window", "static test = 'fields start:number width:number; in start width; out value:boolean';
        start = 0; width = 1;
        execute(rows) {
            const now = performance.now();
            return rows.map(({ start, width }) => ({ value: now >= start * 1000 && now < start * 1000 + width }));
        }"),
    ("now", "static test = 'out value:number'; execute() { return [{ value: performance.now() / 1000 }]; }"),
    ("both", "static test = 'in a:boolean b:boolean; out value:boolean';
        execute(rows) { return rows.map(({ a, b }) => ({ value: a && b })); }"),
    ("tally", "static test = 'in count:boolean; out value:number';
        total = 0;
        execute(rows) {
            return rows.map(({ count }) => {
                if (count && this.previous === false) this.total++;
                this.previous = count;
                return { value: this.total };
            });
        }"),
    ("capture", "static test = 'in value:number trigger:boolean; out value:number';
        held = null;
        execute(rows) {
            return rows.map(({ value, trigger }) => {
                if (trigger && this.previous === false) this.held = value;
                this.previous = trigger;
                return { value: this.held };
            });
        }"),
    ("last", "static test = 'in value:number; out value:number';
        previous = null;
        execute(rows) {
            performance.now();
            return rows.map(({ value }) => {
                const before = this.previous;
                this.previous = value;
                return { value: before };
            });
        }"),
    ("first", "static test = 'in a:T b:T c:T; out value:T';
        execute(rows) { return rows.map(({ a, b, c }) => ({ value: a ?? b ?? c })); }"),
];

#[track_caller]
pub fn close(actual: &Value, expected: &Value, tolerance: f64) {
    fn same(a: &Value, b: &Value, tolerance: f64) -> bool {
        match (a, b) {
            (Value::Number(a), Value::Number(b)) => {
                (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() <= tolerance
            }
            (Value::Array(a), Value::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b, tolerance))
            }
            (Value::Object(a), Value::Object(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .all(|(key, a)| b.get(key).is_some_and(|b| same(a, b, tolerance)))
            }
            _ => a == b,
        }
    }
    assert!(
        same(actual, expected, tolerance),
        "got      {actual}\nexpected {expected}"
    );
}

#[track_caller]
pub fn row(columns: &gemma::Values) -> Value {
    columns
        .iter()
        .map(|(key, column)| {
            assert!(
                column.is_null() || column.as_array().is_some_and(|rows| rows.len() == 1),
                "{key}: {column}"
            );
            (key.clone(), column[0].clone())
        })
        .collect()
}

pub fn graph(nodes: Value) -> Graph {
    serde_json::from_value(json!({"nodes": nodes})).unwrap()
}

pub fn every_ms(nodes: Value) -> Graph {
    Graph {
        ticks: 1000,
        ..graph(nodes)
    }
}

pub fn wire([from, output, to, input]: [&str; 4]) -> Connection {
    let [from, to] = [(from, output), (to, input)].map(|(node, port)| Endpoint {
        node: node.into(),
        port: port.into(),
    });
    Connection::new(from, to)
}

pub fn wired(nodes: Value, wires: impl IntoIterator<Item = Connection>) -> Graph {
    let mut graph = graph(nodes);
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
                    let fill = |value: &mut Value| {
                        if let Some(number) = value.as_u64() {
                            let part = &frame.parts[&number];
                            *value = serde_json::from_str(part.get()).unwrap();
                        }
                    };
                    match key.as_str() {
                        "root" | "face" => fill(value),
                        "children" if value.is_array() => {
                            value.as_array_mut().unwrap().iter_mut().for_each(fill)
                        }
                        _ => (),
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
        Some((_, body)) => format!("export default class {{ {body} }}"),
        None => format!("export {{ default }} from {:?};", node_file(kind)),
    }
}

pub fn signature(kind: &str) -> &'static gemma::signatures::NodeSignature {
    gemma::signatures::shipped(node_file(kind))
        .unwrap()
        .unwrap()
}

pub fn with_defaults(engine: &mut Engine, kind: &str, values: Value) {
    let source = format!(
        "import Base from {:?};
        export default class extends Base {{
            constructor() {{ super(); Object.assign(this, {values}); }}
        }}",
        node_file(kind),
    );
    let mut spec = signature(kind).clone();
    for key in values.as_object().unwrap().keys() {
        let port = spec.inputs.get_mut(key).unwrap();
        port.field = Some(key.clone());
        spec.fields.insert(
            key.clone(),
            gemma::signatures::Declaration {
                kind: port.kind.clone(),
                initialized: true,
                ..Default::default()
            },
        );
    }
    engine
        .register_signed_at(kind, &source, None, Some(&spec))
        .unwrap();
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
