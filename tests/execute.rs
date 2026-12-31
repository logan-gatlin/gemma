use crate::common::every_ms;
use crate::fixture::Fixture;
use crate::shown::look;
use gemma::{Engine, Graph, LiveGraph};
use serde_json::{Value, json};
use std::time::Duration;

struct Lab {
    graph: Graph,
    live: LiveGraph,
    time: Duration,
}

impl Lab {
    fn new(kinds: &[(&str, &str)], nodes: Value) -> Self {
        let mut engine = Engine::new().unwrap();
        for (kind, body) in kinds {
            let source = format!(
                "import {{ equalValues }} from '@gemma/core/internal.ts'; export default class {{ {body} }}"
            );
            engine.fixture(kind, source).unwrap();
        }
        let graph = every_ms(nodes);
        let live = engine.live(&graph).unwrap();
        let time = Duration::ZERO;
        let mut lab = Self { graph, live, time };
        lab.at(0);
        lab
    }

    fn at(&mut self, time: u64) -> bool {
        self.time = Duration::from_millis(time);
        let progress = self.live.advance_to(self.time, usize::MAX).unwrap();
        progress.next.is_some()
    }

    fn values(&mut self, places: &[&str]) -> Value {
        let ends = places.iter().map(|place| place.split_once('.').unwrap());
        let ends: Vec<_> = ends.collect();
        let ids: Vec<_> = ends.iter().map(|(node, _)| (*node).to_owned()).collect();
        self.live.refresh_at(&ids, self.time).unwrap();
        let results = self.live.results();
        json!(ends.map_values(results))
    }

    fn value(&mut self, place: &str) -> Value {
        self.values(&[place])[0].clone()
    }

    fn set(&mut self, node: &str, name: &str, value: Value) {
        let node = self.graph.nodes.iter_mut().find(|own| own.id == node);
        node.unwrap().config.insert(name.into(), value);
        self.live.update(&self.graph).unwrap();
    }

    fn face(&mut self, node: &str) -> String {
        let ids = [node.to_owned()];
        for _ in 0..3 {
            look(&mut self.live, &ids, None);
        }
        look(&mut self.live, &ids, None).displays[node].to_string()
    }
}

trait Found {
    fn map_values(&self, results: &std::collections::BTreeMap<String, gemma::Values>)
    -> Vec<Value>;
}

impl Found for Vec<(&str, &str)> {
    fn map_values(
        &self,
        results: &std::collections::BTreeMap<String, gemma::Values>,
    ) -> Vec<Value> {
        self.iter()
            .map(|(node, port)| results[*node].get(*port).cloned().unwrap_or_default())
            .collect()
    }
}

const GIVE: (&str, &str) = (
    "give",
    "static test = 'fields value:number; in value; out value:number'; value = 0; execute(row) { return row; }",
);

#[test]
fn tracing_the_last_run_leaves_the_node_alone() {
    let pick = (
        "pick",
        "a = 3;
        b = 5;
        static test = 'fields a:number b:number; in a b; out value:number';
        execute(inputs) { return { value: this.value = this.value ? inputs.b : inputs.a }; }",
    );
    let mut lab = Lab::new(&[pick], json!({"p": {"kind": "pick"}}));
    for _ in 0..2 {
        let runs = lab.live.trace_values().unwrap().runs;
        let run = &runs["p"];
        assert_eq!(run.inputs["a"].read, gemma::InputRead::Read);
        assert_eq!(run.inputs["b"].read, gemma::InputRead::Unused);
        assert_eq!(run.outputs["value"].value.as_deref(), Some("3"));
    }
}

#[test]
fn names_belong_to_the_node_even_when_object_has_them_too() {
    let names = ["constructor", "toString", "__proto__", "valueOf"];
    for i in 0..names.len() {
        let name = names[i];
        let body = r#"["KEY"] = 11;
            ["INPUT"] = 2;
            static test = 'fields KEY:number INPUT:number; in KEY INPUT; out OUTPUT:number field:record(KEY:number)';
            execute(given) {
                return { ["OUTPUT"]: given.KEY, field: { ["KEY"]: given.INPUT } };
            }"#
        .replace("KEY", name)
        .replace("INPUT", names[(i + 1) % 4])
        .replace("OUTPUT", names[(i + 2) % 4]);
        let mut lab = Lab::new(&[("one", &body)], json!({"n":{"kind":"one"}}));
        lab.at(1);
        assert_eq!(lab.value(&format!("n.{}", names[(i + 2) % 4])), 11);
        assert_eq!(lab.value("n.field")[name], 2);
    }
}

#[test]
fn what_comes_in_has_the_names_of_inputs() {
    let kind = ("plain", "way = 'up';
        c = 3;
        static test = 'fields way:string c:number; in way a?:number b?:number c place*?:number; out said:unknown';
        execute({ a, b = 'free', c, way, place }) { return { said: [a === undefined, b, c, way, place] }; }");
    let nodes = json!({
        "n": {"kind": "plain", "inputs": {"place0": "g.value"}},
        "g": {"kind": "give", "values": {"value": 7}}
    });
    let mut lab = Lab::new(&[kind, GIVE], nodes);
    assert_eq!(lab.value("n.said"), json!([true, "free", 3, "up", [7]]));
}

#[test]
fn a_missing_required_input_leaves_memory_untouched_and_still_draws() {
    let kind = (
        "counter",
        "static test = 'in n:number; out count:number';
        count = 0;
        execute() { return { count: ++this.count }; }
        display({ n }) { return gp.text(`${typeof n} at ${this.count}`); }",
    );
    let mut lab = Lab::new(&[kind], json!({"n":{"kind":"counter"}}));
    lab.at(10);
    let face = lab.face("n");
    assert!(face.contains("undefined at 0"), "{face}");
    lab.live.refresh_at(&["n".into()], lab.time).unwrap();
    assert!(!lab.live.results()["n"].contains_key("count"));
}

const SPRING: (&str, &str) = (
    "ease",
    "static test = 'in goal:number; out value:number';
    execute({ goal }) {
        const value = this.value ??= goal;
        if (value === goal) return { value };
        const next = goal + (value - goal) * 0.5 ** (delta() / 0.1);
        return { value: this.value = Math.abs(next - goal) > 0.001 ? next : goal };
    }",
);

#[test]
fn a_node_that_asks_for_the_time_runs_until_it_no_longer_asks() {
    let nodes = json!({
        "n": {"kind": "ease", "inputs": {"goal": "g.value"}},
        "g": {"kind": "give", "values": {"value": 0}}
    });
    let mut lab = Lab::new(&[SPRING, GIVE], nodes);
    assert!(!lab.at(1));
    lab.set("g", "value", json!(1));
    assert!(lab.at(101));
    let half = lab.value("n.value").as_f64().unwrap();
    assert!((half - 0.5).abs() < 0.01, "{half}");
    assert!(!lab.at(5000));
    assert_eq!(lab.value("n.value"), json!(1));
}

#[test]
fn a_long_list_arrives_whole_and_read_only() {
    let list = (
        "list",
        "static test = 'out values:number[] anchors:vector2[]';
        execute() {
            const values = Array.from({ length: 64 }, (_, i) => i + performance.now());
            return { values, anchors: values.map((_, i) => [i, i]) };
        }",
    );
    let each = (
        "each",
        "static test = 'in x:number[] anchor:vector2[]; out y:number[]';
        execute(row) {
            const { x, anchor } = row;
            try { Reflect.set(row, 'x', -1); } catch {}
            try { Reflect.set(anchor[0], 0, -1); } catch {}
            if (row.x !== x || anchor[0][0] === -1) throw 'Writable input';
            return { y: x };
        }",
    );
    let nodes = json!({
        "g":{"kind":"list"},
        "n":{"kind":"each","inputs":{"x":"g.values","anchor":"g.anchors"}}
    });
    let mut lab = Lab::new(&[list, each], nodes);
    for tick in 0..3 {
        lab.at(tick);
        let expected: Value = (tick..tick + 64).map(Value::from).collect();
        assert_eq!(lab.values(&["n.y"])[0], expected);
    }
}

#[test]
fn a_node_plugged_into_itself_goes_on_from_its_last_round() {
    let kind = (
        "grow",
        "static test = 'in n?:number; out n:number'; execute({ n = 0 }) { return { n: n + 1 }; }",
    );
    let nodes = json!({"n": {"kind": "grow", "inputs": {"n": "n.n"}}});
    let mut lab = Lab::new(&[kind], nodes);
    assert!(lab.at(10));
    assert_eq!(lab.value("n.n"), json!(11));
}

#[test]
fn a_simulation_keeps_a_long_list() {
    let kind = (
        "fall",
        "places = new Float64Array(1000);
        speeds = new Float64Array(1000);
        static test = 'out high:number[]';
        execute() {
            const time = delta();
            for (let i = 0; i < this.places.length; i++) this.places[i] += (this.speeds[i] += (i + 1) * time) * time;
            return { high: [...this.places.slice(0, 3)] };
        }",
    );
    let nodes = json!({"n": {"kind": "fall"}});
    let mut lab = Lab::new(&[kind], nodes);
    lab.at(99);
    let high: Vec<f64> = serde_json::from_value(lab.value("n.high")).unwrap();
    for (i, high) in (1..).zip(high) {
        assert!((high - 0.00505 * f64::from(i)).abs() < 1e-9, "{high}");
    }
}

#[test]
fn a_list_or_column_is_different_from_a_record_in_either_order() {
    let kind = (
        "compares",
        "static test = 'out same:boolean[]';
            execute() {
            const pairs = [[[], {}], [Uint8Array.of(7), {0: 7}]];
            return { same: pairs.flatMap(([a,b]) => [equalValues(a,b), equalValues(b,a)]) };
        }",
    );
    let mut lab = Lab::new(&[kind], json!({"n":{"kind":"compares"}}));
    assert_eq!(lab.value("n.same"), json!([false, false, false, false]));
}

#[test]
fn what_a_node_does_not_read_does_not_run_it() {
    let kind = (
        "reads",
        "shown = 1;
        a = 1;
        b = 1;
        static test = 'fields shown:number a:number b:number; in shown a b; out runs:number';
        runs = 0;
        execute({ a }) { return { runs: ++this.runs }; }
        display({ shown, b }) { return gp.text(`${shown} ${b}`); }",
    );
    let nodes = json!({"n": {"kind": "reads"}});
    let mut lab = Lab::new(&[kind], nodes);
    for (time, name) in [(1, "shown"), (2, "b")] {
        lab.set("n", name, json!(5));
        lab.at(time);
        assert_eq!(lab.value("n.runs"), json!(1), "{name}");
    }
    let face = lab.face("n");
    assert!(face.contains("5 5"), "{face}");
    lab.set("n", "a", json!(5));
    lab.at(3);
    assert_eq!(lab.value("n.runs"), json!(2));
}
