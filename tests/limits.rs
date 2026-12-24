use gemma::{Engine, Graph, LiveGraph, Presenter};
use serde_json::{Value, json};
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

fn alone() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

fn graph(nodes: Value, wires: &[(&str, &str)]) -> Graph {
    let end = |end: &str| {
        let (node, port) = end.split_once('.').unwrap();
        json!({"node": node, "port": port})
    };
    let wires: Vec<_> = wires
        .iter()
        .map(|(from, to)| json!({"from": end(from), "to": end(to)}))
        .collect();
    serde_json::from_value(json!({"nodes": nodes, "connections": wires})).unwrap()
}

const SPIN: &str = "const used = () => { const { user, system } = process.threadCpuUsage(); return (user + system) / 1000; };
const spin = ms => { const end = used() + ms; while (used() < end); };
";

fn live(budget: u64, nodes: &[(&str, &str)], graph: &Graph) -> LiveGraph {
    let prelude = include_str!("../src/prelude.js");
    let mut engine = Engine::for_editor(prelude, ms(budget)).unwrap();
    for (kind, source) in nodes {
        engine
            .register_at(kind, &format!("{SPIN}{source}"), None)
            .unwrap();
    }
    engine.live(graph).unwrap()
}

const VALUE: &str = "export default { config: { n: 1 }, outputs: { n: number() }, execute: ({ config }) => config };";
const CLOCK: &str =
    "export default { outputs: { n: number() }, execute: () => ({ n: performance.now() }) };";
const WORK: &str = "export default {
    config: { each: 1 }, inputs: { n: number() }, outputs: { n: number() },
    execute({ inputs: { n }, config }) { spin(n * config.each); return { n }; },
};";

#[test]
fn many_quick_nodes_may_take_longer_together_than_one_may_alone() {
    let _turn = alone();
    let work: Vec<_> = (0..12)
        .map(|i| json!({"id": format!("w{i}"), "kind": "work", "config": {"each": 60}}))
        .chain([json!({"id": "n", "kind": "value"})])
        .collect();
    let names: Vec<_> = (0..12).map(|i| format!("w{i}.n")).collect();
    let wires: Vec<_> = names.iter().map(|name| ("n.n", name.as_str())).collect();
    let graph = graph(json!(work), &wires);
    let mut live = live(300, &[("value", VALUE), ("work", WORK)], &graph);
    let start = Instant::now();
    let progress = live.advance_to(ms(0), 1).unwrap();
    assert!(start.elapsed() > ms(700));
    assert!(progress.reached && !progress.restarted);
    let ids: Vec<_> = (0..12).map(|i| format!("w{i}")).collect();
    let frame = live.render(&ids).unwrap();
    assert!(frame.errors.is_empty(), "{:?}", frame.errors);
}

#[test]
fn only_the_slow_nodes_of_a_row_are_switched_off() {
    let _turn = alone();
    let nodes = json!([
        {"id": "n", "kind": "value", "config": {"n": 100}},
        {"id": "a", "kind": "work"}, {"id": "b", "kind": "work", "config": {"each": 1e9}},
        {"id": "c", "kind": "work"}, {"id": "d", "kind": "work", "config": {"each": 1e9}},
        {"id": "e", "kind": "work"},
    ]);
    let ids = ["a", "b", "c", "d", "e"];
    let ends = ids.map(|id| format!("{id}.n"));
    let wires = ends.each_ref().map(|end| ("n.n", end.as_str()));
    let graph = graph(nodes, &wires);
    let mut live = live(300, &[("value", VALUE), ("work", WORK)], &graph);
    live.advance_to(ms(0), 1).unwrap();
    let frame = live.render(&ids.map(String::from)).unwrap();
    assert_eq!(frame.errors.keys().collect::<Vec<_>>(), ["b", "d"]);
    assert!(
        frame.errors["b"].starts_with("b.execute timed out after 0.3 s."),
        "{}",
        frame.errors["b"]
    );
}

#[test]
fn a_node_that_ran_out_of_time_tries_again_with_another_value() {
    let _turn = alone();
    let with = |n: i32| {
        let nodes = json!([
            {"id": "n", "kind": "value", "config": {"n": n}},
            {"id": "w", "kind": "work", "config": {"each": 1}},
        ]);
        graph(nodes, &[("n.n", "w.n")])
    };
    let ids = ["w".to_owned()];
    let mut live = live(200, &[("value", VALUE), ("work", WORK)], &with(5));
    live.advance_to(ms(0), 1).unwrap();
    for (tick, (n, fails)) in [
        (5000, true),
        (6, false),
        (5000, true),
        (4999, true),
        (5, false),
    ]
    .into_iter()
    .enumerate()
    {
        live.update(&with(n)).unwrap();
        for _ in 0..3 {
            let start = Instant::now();
            live.advance_to(ms(10 * tick as u64 + 10), 100).unwrap();
            let frame = live.present(&ids, None).unwrap();
            assert_eq!(frame.errors.contains_key("w"), fails, "{n}");
            assert!(start.elapsed() < ms(1000));
        }
        live.update(&with(n)).unwrap();
    }
    live.refresh_at(&ids, ms(100)).unwrap();
    assert_eq!(live.results()["w"]["n"], 5);
}

#[test]
fn a_node_on_a_clock_waits_longer_and_longer_before_it_tries_again() {
    let _turn = alone();
    let nodes = json!([{"id": "t", "kind": "clock"}, {"id": "w", "kind": "busy"}]);
    let graph = graph(nodes, &[("t.n", "w.n")]);
    let busy = "export default { inputs: { n: number() }, outputs: { n: number() },
        execute({ inputs: { n } }) { if (n > 0) for (;;); return { n }; } };";
    let mut live = live(40, &[("clock", CLOCK), ("busy", busy)], &graph);
    let (start, mut stalls) = (Instant::now(), 0);
    for tick in 0.. {
        let tried = Instant::now();
        let progress = live.advance_to(ms(tick), 1).unwrap();
        assert!(progress.next.is_some());
        stalls += u32::from(tried.elapsed() > ms(30));
        if start.elapsed() > ms(1500) {
            break;
        }
        std::thread::sleep(ms(1));
    }
    assert!((2..=4).contains(&stalls), "{stalls}");
}

#[test]
fn a_node_that_blocks_the_engine_is_named_and_the_rest_goes_on() {
    let _turn = alone();
    let nodes = json!([
        {"id": "n", "kind": "count"}, {"id": "bad", "kind": "block"}, {"id": "end", "kind": "work"},
    ]);
    let mut graph = graph(nodes, &[("n.n", "end.n")]);
    let count = "export default { stateful: true, outputs: { n: number() },
        execute: ({ previous }) => ({ n: (previous?.outputs.n ?? 0) + 1 }) };";
    let block = "export default { config: { on: true }, outputs: { n: number() },
        execute({ config }) { if (config.on && performance.now() > 4) Bun.sleepSync(60_000); return { n: 1 }; },
        display({ config }) { if (config.on) Bun.sleepSync(60_000); return []; } };";
    let nodes = [("count", count), ("block", block), ("work", WORK)];
    let mut live = live(100, &nodes, &graph);
    let ids = ["n", "bad", "end"].map(String::from);
    let mut presenter = Presenter::default();
    let mut restarts = 0;
    for tick in 0..20 {
        let progress = live.advance_to(ms(tick), 1).unwrap();
        restarts += u32::from(progress.restarted);
    }
    assert_eq!(restarts, 1);
    let start = Instant::now();
    let frame = live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
    assert!(start.elapsed() < ms(4000));
    assert_eq!(frame.errors.keys().collect::<Vec<_>>(), ["bad"]);
    assert!(frame.errors["bad"].starts_with("bad.execute stopped responding"));
    let shown = frame.displays["bad"]["error"].as_str().unwrap();
    assert!(
        shown.starts_with("bad.display stopped responding"),
        "{shown}"
    );
    let start = Instant::now();
    for tick in 20..40 {
        live.advance_to(ms(tick), 1).unwrap();
        live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
    }
    assert!(start.elapsed() < ms(1000));
    graph.nodes[1].config.insert("on".into(), json!(false));
    live.update(&graph).unwrap();
    live.advance_to(ms(50), 100).unwrap();
    let frame = live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
    assert!(frame.errors.is_empty(), "{:?}", frame.errors);
    assert!(frame.displays["bad"]["error"].is_null());
}

#[test]
fn slow_pictures_of_other_nodes_do_not_count_against_their_reader() {
    let _turn = alone();
    let nodes = json!([
        {"id": "a", "kind": "ink"}, {"id": "b", "kind": "ink"}, {"id": "c", "kind": "ink"},
        {"id": "bad", "kind": "ink", "config": {"ms": 1e9}},
        {"id": "good", "kind": "sum"}, {"id": "dark", "kind": "sum"},
    ]);
    let wires = [
        ("a.image", "good.a"),
        ("b.image", "good.b"),
        ("c.image", "good.c"),
        ("a.image", "dark.a"),
        ("bad.image", "dark.b"),
        ("c.image", "dark.c"),
    ];
    let ink = "export default { config: { ms: 300 }, outputs: { image: texture() },
        execute: ({ config }) => ({ image: createTexture({ width: 1, height: 1 }, () => {
            spin(config.ms); return new Uint8Array(4).fill(7); }) }) };";
    let sum = "export default { inputs: { a: texture(), b: texture(), c: texture() }, outputs: { n: number() },
        execute({ inputs }) { let n = 0;
            for (const image of Object.values(inputs)) if (image) { n += readBuffer(image)[0]; spin(40); }
            return { n }; } };";
    let mut live = live(800, &[("ink", ink), ("sum", sum)], &graph(nodes, &wires));
    let ids = ["good", "dark", "bad"].map(String::from);
    live.refresh_at(&ids, ms(0)).unwrap();
    assert_eq!(live.results()["good"]["n"], 21);
    live.refresh_at(&ids, ms(1)).unwrap();
    assert_eq!(live.results()["good"]["n"], 21);
    assert_eq!(live.errors().keys().collect::<Vec<_>>(), ["bad"]);
    assert_eq!(live.results()["dark"]["n"], 14);
}

#[test]
fn a_display_that_ran_out_of_time_tries_again_with_another_value() {
    let _turn = alone();
    let with = |n: i32| {
        let nodes = json!([
            {"id": "n", "kind": "value", "config": {"n": n}}, {"id": "view", "kind": "view"},
        ]);
        graph(nodes, &[("n.n", "view.n")])
    };
    let view = "export default { inputs: { n: number() },
        display({ ports }) { spin(ports.n.value); return [ui.labelValue('n', String(ports.n.value))]; } };";
    let mut live = live(40, &[("value", VALUE), ("view", view)], &with(5));
    let mut presenter = Presenter::default();
    let mut show = |live: &mut LiveGraph| {
        live.advance_to(ms(0), 1).unwrap();
        live.prepare_preview(&["view".into()], None, false)(&mut presenter).unwrap()
    };
    assert!(show(&mut live).displays["view"]["error"].is_null());
    live.update(&with(5000)).unwrap();
    let frame = show(&mut live);
    let error = frame.displays["view"]["error"].as_str().unwrap();
    assert!(error.contains("timed out"), "{error}");
    live.update(&with(6)).unwrap();
    let start = Instant::now();
    let mut frame = show(&mut live);
    while !frame.displays["view"]["error"].is_null() {
        assert!(frame.animate && start.elapsed() < ms(1000));
        std::thread::sleep(ms(5));
        frame = show(&mut live);
    }
}

#[test]
fn an_interrupted_tick_ends_like_one_where_nothing_was_slow() {
    let _turn = alone();
    let run = |slow: bool| {
        let (pause, busy) = if slow { (130, 1e9) } else { (0, 0.) };
        let nodes = json!([
            {"id": "beat", "kind": "beat"},
            {"id": "early", "kind": "tally"}, {"id": "early-late", "kind": "later", "config": {"ms": 30}},
            {"id": "a", "kind": "ink", "config": {"ms": pause}},
            {"id": "b", "kind": "ink", "config": {"ms": pause}},
            {"id": "c", "kind": "ink", "config": {"ms": pause}},
            {"id": "reader", "kind": "reader"},
            {"id": "slow", "kind": "slow", "config": {"ms": busy}},
            {"id": "late", "kind": "tally"}, {"id": "late-late", "kind": "later", "config": {"ms": 20}},
            {"id": "last", "kind": "tally"},
        ]);
        let wires = [
            ("beat.on", "early.on"),
            ("early.n", "early-late.n"),
            ("early.n", "slow.n"),
            ("a.image", "reader.a"),
            ("b.image", "reader.b"),
            ("c.image", "reader.c"),
            ("early.n", "reader.n"),
            ("early-late.n", "late.on"),
            ("late.n", "late-late.n"),
            ("late-late.n", "last.on"),
        ];
        let beat = "export default { stateful: true, outputs: { on: number() },
            execute({ previous, saveState }) { const n = (previous?.state ?? 0) + 1; saveState(n);
                return { on: n % 5 ? 0 : n }; } };";
        let tally = "export default { stateful: true, inputs: { on: number() }, outputs: { n: number(), ticks: number() },
            execute({ inputs: { on }, previous, saveState }) {
                const old = previous?.state ?? { n: 0, ticks: 0 };
                const next = { n: old.n + Number(!!on && on !== previous?.inputs.on), ticks: old.ticks + 1 };
                saveState(next); return next; } };";
        let later = "export default { delay: 'ms', inputs: { n: number(), ms: input(number(), 1) },
            outputs: { n: number() }, execute: ({ inputs }) => ({ n: inputs.n ?? 0 }) };";
        let ink = "export default { config: { ms: 0 }, outputs: { image: texture() },
            execute: ({ config }) => ({ image: createTexture({ width: 1, height: 1 }, () => {
                spin(config.ms); return new Uint8Array(4).fill(7); }) }) };";
        let reader = "export default { stateful: true,
            inputs: { a: texture(), b: texture(), c: texture(), n: number() }, outputs: { sum: number(), ticks: number() },
            execute({ inputs, previous, saveState }) {
                const ticks = (previous?.state ?? 0) + 1; saveState(ticks);
                const sum = inputs.n > 0 ? [inputs.a, inputs.b, inputs.c].reduce((n, image) => n + readBuffer(image)[0], 0) : 0;
                return { sum, ticks }; } };";
        let slow_node = "export default { config: { ms: 0 }, inputs: { n: number() }, outputs: { n: number() },
            execute({ inputs: { n }, config }) { if (n === 2 || n === 4) spin(config.ms); return { n }; } };";
        let kinds = [
            ("beat", beat),
            ("tally", tally),
            ("later", later),
            ("ink", ink),
            ("reader", reader),
            ("slow", slow_node),
        ];
        let graph = graph(nodes, &wires);
        let mut live = live(300, &kinds, &graph);
        let ids: Vec<_> = graph.nodes.iter().map(|node| node.id.clone()).collect();
        let same = [
            "beat",
            "early",
            "early-late",
            "reader",
            "late",
            "late-late",
            "last",
        ];
        let (mut seen, mut errors) = (vec![], 0);
        for tick in 0..40 {
            let progress = live.advance_to(ms(10 * tick), 1).unwrap();
            assert!(!progress.restarted);
            live.refresh_at(&ids, ms(10 * tick)).unwrap();
            errors += live.errors().len();
            let shown = live.displays(&ids).unwrap();
            seen.push(same.map(|id| (live.results()[id].clone(), shown[id].clone())));
        }
        (seen, errors)
    };
    let (slow, quick) = (run(true), run(false));
    assert!(slow.1 > 0 && quick.1 == 0);
    for (tick, (slow, quick)) in slow.0.iter().zip(&quick.0).enumerate() {
        assert_eq!(slow, quick, "{tick}");
    }
    let (last, reader) = (&quick.0[39][6].0, &quick.0[39][3].0);
    assert_eq!((&last["n"], &last["ticks"]), (&json!(8), &json!(47)));
    assert_eq!((&reader["sum"], &reader["ticks"]), (&json!(21), &json!(47)));
}
