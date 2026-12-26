use crate::common;
use crate::{patience::until, shown::look};
use gemma::{Engine, Graph, LiveGraph, Presenter, devices::News};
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

fn live(budget: u64, nodes: &[(&str, &str)], graph: &Graph) -> LiveGraph {
    let prelude = include_str!("../src/prelude.ts");
    let mut engine = Engine::for_editor(prelude, ms(budget)).unwrap();
    for (kind, source) in nodes {
        engine.register_at(kind, source, None).unwrap();
    }
    engine.live(graph).unwrap()
}

const VALUE: &str = "export default { config: { n: 1 }, outputs: { n: number() }, execute: ({ config }) => config };";
const CLOCK: &str =
    "export default { outputs: { n: number() }, execute: () => ({ n: performance.now() }) };";
const WORK: &str = "let runs = 0;
export default {
    config: { runs: 0 }, inputs: { n: number() }, outputs: { n: number() },
    execute({ inputs: { n } }) { runs++; if (n > 1000) for (;;) Bun.sleepSync(1); return { n }; },
    actions: { count: () => ({ runs }) },
};";

fn runs(live: &mut LiveGraph, id: &str) -> u64 {
    let counted = live.ui_action(id, "count", &json!({})).unwrap();
    counted["runs"].as_u64().unwrap()
}

#[test]
fn many_quick_nodes_may_take_longer_together_than_one_may_alone() {
    let _turn = alone();
    let ids: Vec<_> = (0..24).map(|i| format!("w{i}")).collect();
    let nodes: Vec<_> = ids
        .iter()
        .map(|id| json!({"id": id, "kind": "work"}))
        .collect();
    let work = "export default { outputs: { n: number() }, execute() { Bun.sleepSync(12); return { n: 1 }; } };";
    let mut live = live(200, &[("work", work)], &graph(json!(nodes), &[]));
    let start = Instant::now();
    let progress = live.advance_to(ms(0), 1).unwrap();
    assert!(start.elapsed() > ms(225));
    assert!(progress.reached && !progress.restarted);
    let frame = look(&mut live, &ids, None);
    assert!(frame.errors.is_empty(), "{:?}", frame.errors);
}

#[test]
fn only_the_slow_nodes_of_a_row_are_switched_off() {
    let _turn = alone();
    let ids = ["a", "b", "c", "d", "e"].map(String::from);
    let work = "export default { config: { on: false }, outputs: { n: number() },
        execute({ config }) { if (config.on) for (;;) Bun.sleepSync(1); return { n: 1 }; } };";
    let nodes = ids.each_ref().map(|id| {
        let on = ["b", "d"].contains(&id.as_str());
        json!({"id": id, "kind": "work", "config": {"on": on}})
    });
    let mut live = live(100, &[("work", work)], &graph(json!(nodes), &[]));
    live.advance_to(ms(0), 1).unwrap();
    let frame = look(&mut live, &ids, None);
    assert_eq!(frame.errors.keys().collect::<Vec<_>>(), ["b", "d"]);
    assert!(
        frame.errors["b"].contains("took longer than 0.1 s"),
        "{}",
        frame.errors["b"]
    );
}

#[test]
fn a_node_that_ran_out_of_time_tries_again_with_another_value() {
    let _turn = alone();
    let with = |n: i32| {
        let nodes = json!([
            {"id": "n", "kind": "value", "config": {"n": n}}, {"id": "w", "kind": "work"},
        ]);
        graph(nodes, &[("n.n", "w.n")])
    };
    let ids = ["w".to_owned()];
    let mut live = live(100, &[("value", VALUE), ("work", WORK)], &with(5));
    live.advance_to(ms(0), 1).unwrap();
    let mut before = runs(&mut live, "w");
    for (tick, (n, fails)) in (1..).zip([(5000, true), (6, false), (5000, true), (4999, true)]) {
        for new in [true, false, false] {
            live.update(&with(n)).unwrap();
            live.advance_to(ms(10 * tick), 100).unwrap();
            let frame = look(&mut live, &ids, None);
            assert_eq!(frame.errors.contains_key("w"), fails, "{n}");
            let after = runs(&mut live, "w");
            assert_eq!(after > before, new, "{n}");
            before = after;
        }
    }
}

#[test]
fn a_node_on_a_clock_waits_before_it_tries_again_and_the_clock_outlives_every_stop() {
    let _turn = alone();
    let nodes = json!([{"id": "t", "kind": "clock"}, {"id": "w", "kind": "work"}, {"id": "k", "kind": "knob"}]);
    let clock = CLOCK.replace("performance.now()", "performance.now() + 2000");
    let knob = "export default { outputs: { n: number() },
        connect({ watch }) { watch('Knob', () => { for (;;); }); } };";
    let kinds = [("clock", clock.as_str()), ("work", WORK), ("knob", knob)];
    let mut live = live(100, &kinds, &graph(nodes, &[("t.n", "w.n")]));
    let start = Instant::now();
    live.advance_to(ms(0), 1).unwrap();
    let (mut tick, first) = (0, runs(&mut live, "w"));
    until(|| {
        tick += 10;
        assert!(live.advance_to(ms(tick), 100).unwrap().next.is_some());
        runs(&mut live, "w") > first
    });
    assert!(start.elapsed() > ms(600));
    let turned = News("Knob".into(), json!(1), None);
    assert!(live.touch(&[turned]).is_err());
    let at = tick.next_multiple_of(100) + 100;
    live.advance_to(ms(at), 100).unwrap();
    live.refresh_at(&["t".into()], ms(at)).unwrap();
    assert_eq!(live.results()["t"]["n"], 2000 + at);
}

#[test]
fn a_node_that_blocks_the_engine_is_named_and_the_rest_goes_on() {
    let _turn = alone();
    let nodes = json!([
        {"id": "n", "kind": "count"}, {"id": "bad", "kind": "block"}, {"id": "end", "kind": "work"},
        {"id": "seven", "kind": "long", "config": {"n": 7}},
        {"id": "eight", "kind": "long", "config": {"n": 8}},
    ]);
    let mut graph = graph(nodes, &[("n.n", "end.n")]);
    let count = "export default { remembers: true, everyTick: true, outputs: { n: number() },
        execute: ({ previous }) => ({ n: (previous?.outputs.n ?? 0) + 1 }) };";
    let block = "export default { config: { on: true }, outputs: { n: number() },
        execute({ config }) { if (config.on && performance.now() > 4) Bun.sleepSync(60_000); return { n: 1 }; },
        display({ config }) { if (config.on) Bun.sleepSync(60_000); return []; } };";
    let long = "export default { config: { n: 0 }, outputs: { list: array(array(number())) },
        execute: ({ config: { n } }) => ({ list: Array.from({ length: 200 }, () => [n, 1]) }),
        display: ({ outputs }) => [ui.field(gp.text(String(outputs.list[199][0])))] };";
    let nodes = [
        ("count", count),
        ("block", block),
        ("work", WORK),
        ("long", long),
    ];
    let mut live = live(100, &nodes, &graph);
    let ids = ["n", "bad", "end"].map(String::from);
    let mut long = ["seven", "eight"].map(String::from);
    let mut presenter = Presenter::default();
    let mut restarts = 0;
    for tick in 0..20 {
        let progress = live.advance_to(ms(tick), 1).unwrap();
        restarts += u32::from(progress.restarted);
        if progress.restarted {
            long.reverse();
        }
        let frame = live.prepare_frame(&long, None, false, None)(&mut presenter).unwrap();
        for (id, n) in [("seven", "7"), ("eight", "8")] {
            let display = common::face(&frame, id).to_string();
            assert!(display.contains(&format!("\"text\":\"{n}\"")), "{display}");
        }
    }
    assert_eq!(restarts, 1);
    let frame = live.prepare_preview(&ids, None, false, None)(&mut presenter).unwrap();
    assert_eq!(frame.errors.keys().collect::<Vec<_>>(), ["bad"]);
    assert!(frame.errors["bad"].contains("restart its engine. It runs again"));
    let shown = frame.displays["bad"]["error"].as_str().unwrap();
    assert!(
        shown.contains("restart its engine. It is drawn again"),
        "{shown}"
    );
    for tick in 20..40 {
        assert!(!live.advance_to(ms(tick), 1).unwrap().restarted);
        live.prepare_preview(&ids, None, false, None)(&mut presenter).unwrap();
    }
    graph.nodes[1].config.insert("on".into(), json!(false));
    live.update(&graph).unwrap();
    live.advance_to(ms(50), 100).unwrap();
    let frame = live.prepare_preview(&ids, None, false, None)(&mut presenter).unwrap();
    assert!(frame.errors.is_empty(), "{:?}", frame.errors);
    assert!(frame.displays["bad"]["error"].is_null());
}

#[test]
fn slow_pictures_of_other_nodes_do_not_count_against_their_reader() {
    let _turn = alone();
    let inks: Vec<_> = (0..24).map(|i| format!("p{i}")).collect();
    let mut nodes = vec![
        json!({"id": "bad", "kind": "ink", "config": {"on": true}}),
        json!({"id": "good", "kind": "sum"}),
        json!({"id": "dark", "kind": "sum"}),
    ];
    nodes.extend(inks.iter().map(|id| json!({"id": id, "kind": "ink"})));
    let ends: Vec<_> = inks
        .iter()
        .map(|id| (format!("{id}.image"), format!("good.{id}")))
        .collect();
    let mut wires: Vec<_> = ends.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    wires.extend([("bad.image", "dark.p0"), ("p1.image", "dark.p1")]);
    let ink = "export default { config: { on: false }, outputs: { image: texture() },
        execute: ({ config }) => ({ image: createTexture({ width: 1, height: 1 }, () => {
            if (config.on) for (;;) Bun.sleepSync(1); Bun.sleepSync(12); return new Uint8Array(4).fill(7); }) }) };";
    let sum = "export default {
        inputs: Object.fromEntries(Array.from({ length: 24 }, (_, i) => ['p' + i, texture()])),
        outputs: { n: number() },
        execute({ inputs }) { let n = 0;
            for (const image of Object.values(inputs)) if (image) n += readBuffer(image)[0];
            return { n }; } };";
    let kinds = [("ink", ink), ("sum", sum)];
    let mut live = live(200, &kinds, &graph(json!(nodes), &wires));
    let ids = ["good", "dark", "bad"].map(String::from);
    live.refresh_at(&ids, ms(0)).unwrap();
    live.refresh_at(&ids, ms(10)).unwrap();
    assert_eq!(live.results()["good"]["n"], 7 * 24);
    assert_eq!(live.results()["dark"]["n"], 7);
    assert_eq!(live.errors().keys().collect::<Vec<_>>(), ["bad"]);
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
        display({ ports }) { if (ports.n.value > 1000) for (;;) Bun.sleepSync(1); return [ui.field(gp.text(String(ports.n.value)))]; } };";
    let mut live = live(100, &[("value", VALUE), ("view", view)], &with(5));
    let mut presenter = Presenter::default();
    let mut show = |live: &mut LiveGraph| {
        live.advance_to(ms(0), 1).unwrap();
        live.prepare_preview(&["view".into()], None, false, None)(&mut presenter).unwrap()
    };
    assert!(show(&mut live).displays["view"]["error"].is_null());
    live.update(&with(5000)).unwrap();
    let frame = show(&mut live);
    let error = frame.displays["view"]["error"].as_str().unwrap();
    assert!(error.contains("took longer"), "{error}");
    live.update(&with(6)).unwrap();
    until(|| {
        let frame = show(&mut live);
        let well = frame.displays["view"]["error"].is_null();
        assert!(well || frame.animate);
        well
    });
}

#[test]
fn an_interrupted_tick_ends_like_one_where_nothing_was_slow() {
    let _turn = alone();
    let run = |on: bool| {
        let nodes = json!([
            {"id": "early", "kind": "tally"}, {"id": "early-late", "kind": "later"},
            {"id": "slow", "kind": "slow", "config": {"on": on}},
            {"id": "reader", "kind": "tally"},
            {"id": "late", "kind": "tally"}, {"id": "late-late", "kind": "later"},
        ]);
        let wires = [
            ("early.n", "early-late.n"),
            ("early.n", "slow.n"),
            ("slow.image", "reader.image"),
            ("early-late.n", "late.n"),
            ("late.n", "late-late.n"),
        ];
        let tally = "export default { remembers: true, everyTick: true,
            inputs: { n: number(), image: texture() }, outputs: { n: number() },
            execute({ inputs, previous, saveState }) {
                const n = (previous?.state ?? 0) + (inputs.n ?? 0) + 1;
                saveState(n);
                if (inputs.image) try { readBuffer(inputs.image); } catch {}
                return { n }; } };";
        let later =
            "export default { remembers: true, everyTick: true, inputs: { n: number() }, outputs: { n: number() },
            execute({ inputs, previous, saveState }) { const [next, n] = previous?.state ?? [null, null]; saveState([inputs.n ?? 0, next]); return { n }; } };";
        let slow = "export default { config: { on: true }, inputs: { n: number() },
            outputs: { n: number(), image: texture() },
            execute({ inputs: { n }, config: { on } }) {
                if (on && n === 4) for (;;) Bun.sleepSync(1);
                return { n, image: createTexture({ width: 1, height: 1 }, () => { if (on) for (;;) Bun.sleepSync(1); throw Error('no'); }) };
            } };";
        let kinds = [("tally", tally), ("later", later), ("slow", slow)];
        let mut live = live(100, &kinds, &graph(nodes, &wires));
        let ids = ["slow", "early", "early-late", "reader", "late", "late-late"].map(String::from);
        let (mut seen, mut late) = (vec![], 0);
        for tick in 0..10 {
            assert!(!live.advance_to(ms(10 * tick), 1).unwrap().restarted);
            live.refresh_at(&ids, ms(10 * tick)).unwrap();
            late += live.errors().len();
            seen.push(
                ids[1..]
                    .iter()
                    .map(|id| live.results()[id].clone())
                    .collect::<Vec<_>>(),
            );
        }
        (seen, late)
    };
    let (slow, quick) = (run(true), run(false));
    assert_eq!(slow.0, quick.0);
    assert!(slow.1 > 0 && quick.1 == 0);
}
