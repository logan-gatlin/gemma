use crate::common::every_ms;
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
    async fn new(kinds: &[(&str, &str)], nodes: Value) -> Self {
        let mut engine = Engine::new().unwrap();
        for (kind, body) in kinds {
            let source = format!(
                "import {{ equalValues }} from '@gemma/core/internal.ts'; export default {{ {body} }}"
            );
            engine.register(kind, source).await.unwrap();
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

    fn fault(&mut self, node: &str) -> Option<String> {
        self.live.refresh_at(&[node.into()], self.time).unwrap();
        self.live.errors().get(node).cloned()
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
            .map(|(node, port)| results[*node][*port].clone())
            .collect()
    }
}

const GIVE: (&str, &str) = (
    "give",
    "settings: { value: setting(any()) }, outputs: ({ value }) => ({ value: typeof value === 'boolean' ? boolean() : typeof value === 'number' ? number() : any() }), execute: ({ value }) => ({ value })",
);

#[tokio::test]
async fn tracing_the_last_run_leaves_the_node_alone() {
    let pick = (
        "pick",
        "inputs: { a: input(number(), 3), b: input(number(), 5) },
        outputs: { value: number() },
        execute(inputs, last) { return { value: last.value ? inputs.b : inputs.a }; }",
    );
    let mut lab = Lab::new(&[pick], json!({"p": {"kind": "pick"}})).await;
    for _ in 0..2 {
        let runs = lab.live.trace_values().unwrap().runs;
        let run = &runs["p"];
        assert_eq!(run.inputs["a"].read, gemma::InputRead::Read);
        assert_eq!(run.inputs["b"].read, gemma::InputRead::Unused);
        assert_eq!(run.outputs["value"].value.as_deref(), Some("3"));
    }
}

#[tokio::test]
async fn tracing_a_previous_input_does_not_count_a_scheduling_read() {
    let prior = (
        "prior",
        "inputs: { x: input(number(), 3) }, outputs: { value: number() },
        execute(_, last) { performance.now(); return { value: last.x ?? null }; }",
    );
    let mut lab = Lab::new(&[prior], json!({"p": {"kind": "prior"}})).await;
    lab.at(1);
    let capture = lab.live.trace_values().unwrap();
    let run = &capture.runs["p"];
    assert_eq!(run.outputs["value"].value.as_deref(), Some("3"));
    assert_eq!(run.retention, Some(gemma::Retention::Held));
    assert_eq!(run.inputs["x"].read, gemma::InputRead::Unused);
}

#[tokio::test]
async fn names_belong_to_the_node_even_when_object_has_them_too() {
    let names = ["constructor", "toString", "__proto__", "valueOf"];
    for i in 0..names.len() {
        let name = names[i];
        let body = r#"settings: { ["KEY"]: setting(number(), 11) },
            inputs: { ["INPUT"]: input(number(), 2) },
            outputs: { ["OUTPUT"]: number(), field: struct({ ["KEY"]: number() }) },
            execute(given, last) {
                if (performance.now() > 0) return { field: { ["KEY"]: last.MEMORY } };
                if (last.MEMORY !== undefined || last.OUTPUT !== undefined) throw "inherited";
                return { ["OUTPUT"]: given.KEY, ["MEMORY"]: given.INPUT };
            }"#
        .replace("KEY", name)
        .replace("INPUT", names[(i + 1) % 4])
        .replace("OUTPUT", names[(i + 2) % 4])
        .replace("MEMORY", names[(i + 3) % 4]);
        let mut lab = Lab::new(&[("one", &body)], json!({"n":{"kind":"one"}})).await;
        lab.at(1);
        assert_eq!(lab.value(&format!("n.{}", names[(i + 2) % 4])), 11);
        assert_eq!(lab.value("n.field")[name], 2);
    }
}

#[tokio::test]
async fn what_comes_in_has_the_names_of_inputs_and_settings() {
    let kind = ("plain", "settings: { way: setting(string(), 'up') }, inputs: { a: number(), b: optional(number()), c: input(number(), 3), place: i => optional(number()) },
        outputs: { said: any() },
        execute: ({ a, b = 'free', c, way, place }) => ({ said: [a, b, c, way, Object.entries(place)] })");
    let nodes = json!({
        "n": {"kind": "plain", "inputs": {"place0": "g.value"}},
        "g": {"kind": "give", "settings": {"value": 7}}
    });
    let mut lab = Lab::new(&[kind, GIVE], nodes).await;
    assert_eq!(
        lab.value("n.said"),
        json!([null, "free", 3, "up", [["place0", 7]]])
    );
}

#[tokio::test]
async fn a_node_remembers_what_it_answers() {
    let kind = (
        "count",
        "inputs: { trigger: boolean(), reset: input(boolean(), false) }, outputs: { total: number(), runs: number() },
        execute({ trigger, reset }, { trigger: before, total = 0, seen = 0 }) {
            const runs = seen + 1;
            if (reset) return { total: 0, seen: runs, runs };
            const rises = trigger && before === false;
            return { total: total + (rises ? 1 : 0), seen: runs, runs };
        }",
    );
    let nodes = json!({
        "n": {"kind": "count", "inputs":{"trigger":"g.value"}},
        "g": {"kind": "give", "settings": {"value": false}}
    });
    let mut lab = Lab::new(&[kind, GIVE], nodes).await;
    for (i, on) in [true, true, false, true].into_iter().enumerate() {
        lab.set("g", "value", json!(on));
        lab.at(2 * i as u64 + 1);
        assert!(!lab.at(2 * i as u64 + 2));
    }
    assert_eq!(lab.values(&["n.total", "n.runs"]), json!([2, 7]));
    lab.set("n", "reset", json!(true));
    lab.at(9);
    assert_eq!(lab.values(&["n.total", "n.runs"]), json!([0, 8]));
}

#[tokio::test]
async fn an_answer_names_only_what_changes() {
    let kind = (
        "answer",
        "settings: { way: setting(string(), 'keep') }, outputs: { a: number(), b: number() },
        execute({ way }, { n = 0 }) {
            if (way === 'nothing') return;
            if (way === 'empty') return null;
            if (way === 'throws') throw 'No';
            if (way === 'says') return { error: 'Look here' };
            if (way === 'quiet') return { error: null };
            return n ? { b: n, n: n + 1 } : { a: 1, b: 0, n: 1 };
        }",
    );
    let nodes = json!({"n": {"kind": "answer"}});
    let mut lab = Lab::new(&[kind], nodes).await;
    assert_eq!(lab.values(&["n.a", "n.b"]), json!([1, 0]));
    let says = Some("Look here".to_owned());
    for (time, (way, a, b, error)) in (1..).zip([
        ("again", json!(1), json!(1), None),
        ("says", json!(1), json!(1), says.clone()),
        ("nothing", json!(1), json!(1), says),
        ("quiet", json!(1), json!(1), None),
        ("throws", Value::Null, Value::Null, Some("No".to_owned())),
        ("more", json!(1), json!(2), None),
        ("empty", Value::Null, Value::Null, None),
        ("last", Value::Null, json!(3), None),
    ]) {
        lab.set("n", "way", json!(way));
        lab.at(time);
        assert_eq!(lab.values(&["n.a", "n.b"]), json!([a, b]), "{way}");
        assert_eq!(lab.fault("n"), error, "{way}");
    }
}

#[tokio::test]
async fn answers_can_only_name_an_input_or_setting_if_it_is_also_an_output() {
    let kind = (
        "answer",
        "settings: { on: setting(boolean(), true) }, inputs: { size: input(number(), 1) },
        outputs: { got: any() },
        execute({ on }) { return on ? { size: 2 } : { on: true }; }",
    );
    let mut lab = Lab::new(&[kind], json!({"n": {"kind": kind.0}})).await;
    assert!(
        lab.fault("n")
            .unwrap()
            .contains("size: execute cannot change")
    );
    lab.set("n", "on", json!(false));
    lab.at(1);
    assert!(
        lab.fault("n")
            .unwrap()
            .contains("on: execute cannot change")
    );
}

const SPRING: (&str, &str) = (
    "ease",
    "inputs: { goal: number() }, outputs: { value: number() },
    execute({ goal }, { value = goal }) {
        globalThis.eased = (globalThis.eased ?? 0) + 1;
        if (value === goal) return { value };
        const next = goal + (value - goal) * 0.5 ** (delta() / 0.1);
        return { value: Math.abs(next - goal) > 0.001 ? next : goal };
    }",
);

#[tokio::test]
async fn a_node_that_asks_for_the_time_runs_until_it_no_longer_asks() {
    let nodes = json!({
        "n": {"kind": "ease", "inputs": {"goal": "g.value"}},
        "g": {"kind": "give", "settings": {"value": 0}}
    });
    let mut lab = Lab::new(&[SPRING, GIVE], nodes).await;
    assert!(!lab.at(1));
    lab.set("g", "value", json!(1));
    assert!(lab.at(101));
    let half = lab.value("n.value").as_f64().unwrap();
    assert!((half - 0.5).abs() < 0.01, "{half}");
    assert!(!lab.at(5000));
    assert_eq!(lab.value("n.value"), json!(1));
}

#[tokio::test]
async fn every_item_of_a_list_has_a_memory_of_its_own() {
    let kind = (
        "each",
        "inputs: { item: struct({ id: string(), n: number() }), all: array(number()) }, outputs: { sum: number(), at: any() },
        execute({ item, all: list }, { sum = 0 }) {
            if (item.n < 0) throw 'Below 0';
            const [given, held] = all();
            return { sum: sum + item.n, at: [held.item, given.item.length, held.sum?.length ?? null] };
        }",
    );
    let items = |all: &[(&str, i32)]| -> Value {
        all.iter()
            .map(|(id, n)| json!({"id": id, "n": n}))
            .collect()
    };
    let give = (
        "items",
        "settings: { value: setting(any()) }, outputs: { value: array(struct({ id: string(), n: number() })) }, execute: ({ value }) => ({ value })",
    );
    let nodes = json!({
        "g": {"kind": "items", "settings": {"value": items(&[("a", 1), ("b", 2)])}},
        "n": {"kind": "each", "settings": {"all": []}, "inputs": {"item": "g.value"}},
    });
    let mut lab = Lab::new(&[kind, give], nodes).await;
    assert_eq!(lab.value("n.sum"), json!([1, 2]));
    lab.set("g", "value", items(&[("b", 10), ("c", 5), ("a", 20)]));
    lab.at(1);
    assert_eq!(lab.value("n.sum"), json!([12, 5, 21]));
    assert_eq!(lab.value("n.at"), json!([[0, 3, 2], [1, 3, 2], [2, 3, 2]]));
    lab.set("g", "value", items(&[("b", 1), ("c", -1), ("a", 1)]));
    lab.at(2);
    assert_eq!(lab.value("n.sum"), json!([13, null, 22]));
    assert_eq!(lab.fault("n"), Some("Item 1: Below 0".into()));
    lab.set("g", "value", items(&[("b", 1), ("c", 2), ("a", 1)]));
    lab.at(3);
    assert_eq!(lab.value("n.sum"), json!([14, 7, 23]));
}

#[tokio::test]
async fn an_item_remembers_the_inputs_of_its_own_last_run() {
    let list = (
        "list",
        "outputs: { x: array(number()), gate: number(), t: number() },
        execute() {
            const t = performance.now();
            return { x: Array.from({ length: 64 }, (_, i) => i), gate: +(t > 1), t };
        }",
    );
    let each = (
        "each",
        "inputs: { x: number(), gate: number(), t: number() }, outputs: { seen: number(), runs: number() },
        execute(g, last) {
            const seen = g.x ? g.t : g.gate ? last.t : -1;
            return { seen, runs: (last.runs ?? 0) + 1 };
        }",
    );
    let nodes = json!({
        "g":{"kind":"list"},
        "n":{"kind":"each","inputs":{"x":"g.x","gate":"g.gate","t":"g.t"}}
    });
    let mut lab = Lab::new(&[list, each], nodes).await;
    lab.at(2);
    let seen = lab.value("n.seen");
    let runs = lab.value("n.runs");
    assert_eq!(
        json!([seen[0], seen[1], runs[0], runs[1]]),
        json!([0, 2, 2, 3])
    );
}

#[tokio::test]
async fn a_long_list_gives_each_item_read_only_values_and_takes_its_answer_once() {
    let list = (
        "list",
        "outputs: { values: array(number()), anchors: array(vector(2)) },
        execute: () => ({
            values: Array.from({ length: 64 }, (_, i) => i + performance.now()),
            anchors: Array.from({ length: 64 }, (_, i) => [i, i])
        })",
    );
    let each = (
        "each",
        "inputs: { x: number(), anchor: vector(2) }, outputs: { y: number() },
        execute: (() => { let count = 0; return (given, last) => {
            const { x, anchor } = given;
            count++;
            try { Reflect.set(given, 'x', -1); } catch {}
            try { Reflect.set(anchor, 0, -1); } catch {}
            if (given.x !== x || anchor[0] === -1) throw 'Writable input';
            if (count <= 64) return { y: x };
            if (count <= 128) return { memo: x };
            if (last.anchor !== anchor) throw 'New copy of the same vector';
            return { y: count + last.memo };
        }; })()",
    );
    let nodes = json!({
        "g":{"kind":"list"},
        "n":{"kind":"each","inputs":{"x":"g.values","anchor":"g.anchors"}}
    });
    let mut lab = Lab::new(&[list, each], nodes).await;
    let first: Value = (0..64).map(Value::from).collect();
    assert_eq!(lab.value("n.y"), first);
    lab.at(1);
    assert_eq!(lab.value("n.y"), first);
    lab.at(2);
    let third: Value = (0..64).map(|i| Value::from(130 + 2 * i)).collect();
    assert_eq!(lab.value("n.y"), third);
}

#[tokio::test]
async fn a_node_plugged_into_itself_goes_on_from_its_last_round() {
    let kind = (
        "grow",
        "inputs: { n: number() }, outputs: { n: number() }, execute: ({ n }) => ({ n: (n ?? 0) + 1 })",
    );
    let nodes = json!({"n": {"kind": "grow", "inputs": {"n": "n.n"}}});
    let mut lab = Lab::new(&[kind], nodes).await;
    assert!(lab.at(10));
    assert_eq!(lab.value("n.n"), json!(11));
}

#[tokio::test]
async fn a_simulation_keeps_a_long_list() {
    let kind = (
        "fall",
        "inputs: { count: input(number(), 1000) }, outputs: { high: array(number()), sum: number() },
        execute({ count }, { places = new Float64Array(count), speeds = new Float64Array(count) }) {
            const time = delta(), next = places.slice(), fast = speeds.slice();
            for (let i = 0; i < count; i++) next[i] += (fast[i] += (i + 1) * time) * time;
            return { places: next, speeds: fast, high: [...next.slice(0, 3)], sum: next.reduce((a, b) => a + b) };
        }",
    );
    let nodes = json!({"n": {"kind": "fall"}});
    let mut lab = Lab::new(&[kind], nodes).await;
    lab.at(99);
    let high: Vec<f64> = serde_json::from_value(lab.value("n.high")).unwrap();
    for (i, high) in (1..).zip(high) {
        assert!((high - 0.00505 * f64::from(i)).abs() < 1e-9, "{high}");
    }
}

#[tokio::test]
async fn outputs_and_memory_keep_the_value_taken_once() {
    let page = (
        "page",
        "outputs: { page: union(struct({ info: struct({ n: string() }) }), struct({ info: struct({ n: number() }), bytes: any() })) },
        execute(_, last) {
            performance.now();
            if (last.page) { globalThis.bytes.fill(9); return; }
            const bytes = globalThis.bytes = Buffer.from([7]);
            let n = 0;
            return { page: Object.freeze({ info: { get n() { return ++n } }, bytes }) };
        }",
    );
    let kind = (
        "takes",
        "inputs: { page: any() }, outputs: { read: any(), sent: any() },
        execute({ page }, last) {
            performance.now();
            return { kept: page, sent: page, read: [page.info.n, page.bytes[0], page.bytes.constructor.name,
                Object.isFrozen(page), page === last.kept, page === last.sent, page.bytes === last.page?.bytes] };
        }",
    );
    let nodes = json!({"n": {"kind": "takes","inputs":{"page":"p.page"}}, "p": {"kind": "page"}});
    let mut lab = Lab::new(&[page, kind], nodes).await;
    lab.at(1);
    assert_eq!(
        lab.value("n.read"),
        json!([1, 7, "Uint8Array", true, true, true, true])
    );
}

#[tokio::test]
async fn a_list_or_column_is_different_from_a_record_in_either_order() {
    let kind = (
        "compares",
        "outputs: { same: any() }, execute() {
            const pairs = [[[], {}], [Uint8Array.of(7), {0: 7}]];
            return { same: pairs.flatMap(([a,b]) => [equalValues(a,b), equalValues(b,a)]) };
        }",
    );
    let mut lab = Lab::new(&[kind], json!({"n":{"kind":"compares"}})).await;
    assert_eq!(lab.value("n.same"), json!([false, false, false, false]));
}

#[tokio::test]
async fn a_face_reads_the_memory_and_work_that_only_it_needs() {
    let kind = (
        "shows",
        "inputs: { list: array(number()) }, outputs: { sum: number() },
        execute({ list }) {
            return { sum: list?.length ?? 0, note: `took ${list?.length}`, bars: ({ list }, { sum, note }) => `bars ${list} of ${sum}, ${note}` };
        },
        display: (_, { sum, note, bars, error }) => gp.text(`${sum} ${note} ${bars} ${error}`)",
    );
    let nodes = json!({
        "n": {"kind": "shows", "inputs": {"list": "g.value"}},
        "g": {"kind": "give", "settings": {"value": [4, 5]}},
    });
    let mut lab = Lab::new(&[kind, GIVE], nodes).await;
    let face = lab.face("n");
    assert!(
        face.contains("2 took 2 bars 4,5 of 2, took 2 null"),
        "{face}"
    );
}

#[tokio::test]
async fn what_a_node_does_not_read_does_not_run_it() {
    let kind = (
        "reads",
        "settings: { shown: setting(number(), 1) }, inputs: { a: input(number(), 1), b: input(number(), 1) }, outputs: { runs: number() },
        execute: ({ a }, { runs = 0 }) => ({ runs: runs + 1 }),
        display: ({ shown, b }) => gp.text(`${shown} ${b}`)",
    );
    let nodes = json!({"n": {"kind": "reads"}});
    let mut lab = Lab::new(&[kind], nodes).await;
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

#[tokio::test]
async fn what_a_run_made_goes_when_it_was_replaced_twice() {
    let kind = (
        "makes",
        "inputs: { n: number() }, outputs: { tick: number(), drawn: texture() },
        execute({ n }, last) {
            const tick = Math.round(performance.now()), made = globalThis.made ??= [];
            const note = () => (last.note ? last.tick : 0), image = { width: 1, height: 1, data: () => new Uint8Array(4).fill(last.tick === tick ? 1 : 2) };
            made.push(new WeakRef(note), new WeakRef(image));
            return { tick, note, drawn: image };
        }",
    );
    let counts = (
        "counts",
        "outputs: { left: number() }, execute() {
            performance.now();
            Bun.gc(true);
            return { left: globalThis.made?.filter(ref => ref.deref()).length ?? 0 };
        }",
    );
    let nodes = json!({
        "n": {"kind": "makes"},
        "each": {"kind": "makes", "inputs": {"n": "g.value"}},
        "g": {"kind": "list"},
        "c": {"kind": "counts"},
    });
    let list = (
        "list",
        "outputs: { value: array(number()) }, execute: () => ({ value: [1, 2] })",
    );
    let mut lab = Lab::new(&[kind, counts, list], nodes).await;
    for time in 1..=300 {
        lab.at(time);
    }
    let left = lab.value("c.left").as_f64().unwrap();
    assert_eq!(lab.fault("each"), None);
    assert!(left < 1200.0, "{left} of 1800");
}

#[tokio::test]
async fn a_picture_that_a_function_makes_knows_all_items() {
    let body = |begin: &str| {
        format!("inputs: {{ n: number() }}, outputs: {{ picture: texture() }},
        {begin}execute({{ n }}) {{
            const count = all()[0].n.length, index = all()[1].item;
            return {{ picture: {{ width: 1, height: 1, data: () => new Uint8Array([n, count, index, 9]) }} }};
        }}")
    };
    let (now, later) = (body(""), body("async "));
    let read = (
        "read",
        "inputs: { picture: texture() }, outputs: { seen: any() }, execute: ({ picture }) => ({ seen: [...picture.data] })",
    );
    let list = (
        "list",
        "outputs: { value: array(number()) }, execute: () => ({ value: [1, 2, 3] })",
    );
    let nodes = json!({
        "a": {"kind": "now", "inputs": {"n": "g.value"}},
        "b": {"kind": "later", "inputs": {"n": "g.value"}},
        "ra": {"kind": "read", "inputs": {"picture": "a.picture"}},
        "rb": {"kind": "read", "inputs": {"picture": "b.picture"}},
        "g": {"kind": "list"}
    });
    let mut lab = Lab::new(&[("now", &now), ("later", &later), read, list], nodes).await;
    let seen = json!([[1, 3, 0, 9], [2, 3, 1, 9], [3, 3, 2, 9]]);
    let mut time = 0;
    crate::patience::until(|| {
        time += 1;
        lab.at(time);
        let found = lab.values(&["ra.seen", "rb.seen"]);
        (found == json!([seen, seen]))
            .then_some(())
            .ok_or((found, lab.live.errors().clone()))
    });
}
