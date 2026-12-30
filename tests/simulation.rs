use crate::common::{every_ms, library_node, wire, wired};
use crate::fixture::Fixture;
use crate::shown::look;
use gemma::{Engine, Error, Graph, GraphError, Node, Shape};
use serde_json::{Value, json};

fn library(kinds: &[&str]) -> Engine {
    let mut engine = Engine::new().unwrap();
    for kind in kinds {
        engine.fixture(kind, library_node(kind)).unwrap();
    }
    engine
}

const FORMAT: &str = "export default class { static test = 'in x:number; out y:string'; }";

#[test]
fn feedback_requires_a_finite_shape_and_checks_the_return_connection() {
    let mut engine = library(&["delay"]);
    engine.fixture("format", FORMAT).unwrap();
    for (kind, ports) in [
        ("wrap", "in x:T; out y:T[]"),
        ("grow", "in x:number[]; out y:number[]"),
    ] {
        engine
            .fixture(
                kind,
                format!("export default class {{ static test = '{ports}'; }}"),
            )
            .unwrap();
    }
    for (kind, recursive) in [("wrap", true), ("format", false)] {
        let mut g = every_ms(json!({
            "a":{"kind":kind,"inputs":{"x":"b.value"}},
            "b":{"kind":"delay","inputs":{"value":"a.y"}}
        }));
        for _ in 0..2 {
            match engine.check(&g) {
                Err(error) if recursive => {
                    assert!(error.to_string().contains("Circular"), "{error}")
                }
                Err(Error::Graph(GraphError::Mismatch { .. })) if !recursive => (),
                result => panic!("{result:?}"),
            }
            g.nodes.reverse();
        }
    }
    let growing = every_ms(json!({
        "grow":{"kind":"grow","inputs":{"x":"d.value"}},
        "d":{"kind":"delay","inputs":{"value":"grow.y"}}
    }));
    assert_eq!(
        serde_json::to_value(&engine.check(&growing).unwrap()["grow"].outputs["y"]).unwrap(),
        json!({"type":"array","items":{"type":"number"}})
    );
}

use std::time::Duration;
fn ms(t: u64) -> Duration {
    Duration::from_millis(t)
}

#[test]
fn a_graph_whose_nodes_all_rest_sleeps_until_an_edit() {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        (
            "limit",
            "export default class {
            top = 5;
            static test = 'fields top:number; in top x:number; out y:number';
            execute(rows) { return rows.map(({ x, top }) => ({ y: Math.min((x ?? 0) + 1, top) })); }
        }",
        ),
        (
            "ticks",
            "export default class {
            static test = 'in x:number; out at:number';
            execute([{ x }]) {
                if (x !== this.before) this.at = performance.now();
                this.before = x;
                return [{ at: this.at }];
            }
        }",
        ),
        (
            "last",
            "export default class {
            static test = 'in x:number; out y:number';
            previous = null;
            execute([{ x }]) {
                const y = this.previous;
                if (y !== x) performance.now();
                this.previous = x;
                return [{ y }];
            }
        }",
        ),
    ] {
        engine.fixture(kind, source).unwrap();
    }
    let mut g = every_ms(json!({
        "limit":{"kind":"limit","inputs":{"x":"limit.y"}},
        "last":{"kind":"last","inputs":{"x":"limit.y"}},
        "ticks":{"kind":"ticks","inputs":{"x":"last.y"}}
    }));
    let ids = ["limit", "last", "ticks"].map(String::from);
    let mut live = engine.live(&g).unwrap();
    let settle = |live: &mut gemma::LiveGraph, from: u64| {
        let ticks =
            (from..from + 50).take_while(|&at| live.advance_to(ms(at), 1).unwrap().next.is_some());
        let last = from + ticks.count() as u64;
        live.refresh_at(&ids, ms(last)).unwrap();
        let results = live.results();
        let seen = ["limit", "last", "ticks"]
            .map(|id| results[id].values().next().unwrap()[0].as_u64().unwrap());
        assert!(last < from + 50);
        (last, seen)
    };
    let (asleep, seen) = settle(&mut live, 0);
    assert_eq!(seen, [5, 5, 5]);
    assert!(asleep < 10);
    g.nodes[0].config.insert("top".into(), json!(7));
    live.update(&g).unwrap();
    let p = live.play_to(ms(1000)).unwrap();
    assert_eq!(
        (p.tick, p.steps, p.next),
        (Some(asleep + 1), 1, Some(1.001))
    );
    let (_, seen) = settle(&mut live, 1001);
    assert_eq!(seen, [7, 7, 1002]);
}

#[test]
fn a_node_that_waits_for_an_input_rests_by_itself() {
    let mut engine = library(&[]);
    for (kind, source) in [
        ("gaps", "export default class { list = []; static test = 'fields list:unknown[]; in list; out list:number'; execute([{ list }]) { return list.map(value => ({ list: value })); } }"),
        ("waits", "export default class {
            counts = false;
            static test = 'fields counts:boolean; in counts x:number; out y:number';
            execute(rows) { return rows.map(({ counts, x }) => { if (counts) performance.now(); return { y: x === null ? null : performance.now() }; }); }
        }"),
    ] {
        engine.fixture(kind, source).unwrap();
    }
    let mut live = engine.live(&every_ms(json!({}))).unwrap();
    for (list, counts, rests) in [
        (json!([]), false, true),
        (json!([]), true, false),
        (json!([null, null]), false, true),
        (json!([null, 1]), false, false),
    ] {
        let inputs = if list == json!([]) {
            json!({})
        } else {
            json!({"x":"gaps.list"})
        };
        let nodes = json!({
            "gaps":{"kind":"gaps","values":{"list":list}},
            "n":{"kind":"waits","values":{"counts":counts},"inputs":inputs}
        });
        live.update(&every_ms(nodes)).unwrap();
        let next = (0..4).map(|_| live.step().unwrap().next).last().unwrap();
        assert_eq!(next.is_none(), rests, "{list} {counts}");
    }
}

#[test]
fn simultaneous_transitions_never_leak_glitches_to_other_nodes() {
    let mut engine = library(&["both"]);
    engine
        .fixture(
            "edge",
            r#"export default class {
        high = true;
        static test = 'fields high:boolean; in high; out v:boolean';
        execute([{ high }]) {
            return [{v:performance.now()===0 ? high : !high}]
        }
    }"#,
        )
        .unwrap();
    engine
        .fixture(
            "trap",
            r#"export default class {
        static test = 'in value:boolean; out ok:boolean';
        execute([{ value }]) {if(value) throw Error("AND glitched");return [{ok:true}]}
    }"#,
        )
        .unwrap();
    let mut g = every_ms(json!({
        "a":{"kind":"edge"},
        "b":{"kind":"edge","values":{"high":false}},
        "and":{"kind":"both","inputs":{"a":"a.v","b":"b.v"}},
        "sink":{"kind":"trap","inputs":{"value":"and.value"}}
    }));
    for _ in 0..2 {
        let mut plan = engine.compile(&g).unwrap();
        let r = plan.run_at(ms(5)).unwrap();
        assert_eq!(r["a"]["v"][0], false);
        assert_eq!(r["b"]["v"][0], true);
        assert_eq!(r["sink"]["ok"][0], true);
        drop(plan);
        g.nodes.reverse();
    }
}

#[test]
fn advancing_and_rewinding_a_timed_feedback_loop_preserves_every_update() {
    let mut engine = library(&["fixed", "first", "delay"]);
    engine
        .fixture(
            "plus",
            r#"export default class {
       static test = 'in n:number; out v:number';
       execute(rows) { return rows.map(({ n }) => ({v:n===null?null:n+1})); }
   }"#,
        )
        .unwrap();
    let mut g = every_ms(json!({
        "seed":{"kind":"fixed","values":{"value":10}},
        "initial":{"kind":"first","inputs":{"b":"seed.value","a":"delay.value"}},
        "plus":{"kind":"plus","inputs":{"n":"initial.value"}},
        "delay":{"kind":"delay","values":{"delay":0.009},"inputs":{"value":"plus.v"}}
    }));
    for _ in 0..2 {
        let mut plan = engine.compile(&g).unwrap();
        let start = plan.run_at(ms(0)).unwrap();
        assert_eq!(start["initial"]["value"][0], 10);
        assert_eq!(start["delay"]["value"][0], Value::Null);
        assert_eq!(plan.run_at(ms(999)).unwrap()["delay"]["value"][0], 109);
        assert_eq!(plan.run_at(ms(1000)).unwrap()["delay"]["value"][0], 110);
        assert_eq!(plan.run_at(ms(500)).unwrap()["delay"]["value"][0], 60);
        assert_eq!(plan.run_at(ms(1000)).unwrap()["delay"]["value"][0], 110);
        drop(plan);
        g.nodes.reverse();
    }
    let mut live = engine.live(&g).unwrap();
    let mut progress = live.advance_to(ms(1000), 3).unwrap();
    assert!(progress.time < 1.);
    assert!(!progress.reached);
    while !progress.reached {
        progress = live.advance_to(ms(1000), 3).unwrap();
    }
    live.refresh_at(&["delay".into()], ms(1000)).unwrap();
    assert_eq!(live.results()["delay"]["value"][0], 110);
    live.reset().unwrap();
    live.refresh_at(&["delay".into()], ms(10)).unwrap();
    assert_eq!(live.results()["delay"]["value"][0], 11);
}

#[test]
fn an_alarm_rings_until_it_starts_again_or_is_reset() {
    let engine = library(&["alarm"]);
    let config = json!({"duration":0.005,"start":true});
    let mut g = every_ms(json!({"a":{"kind":"alarm","values":config}}));
    let mut live = engine.live(&g).unwrap();
    let mut rings = |g: &Graph, at| {
        live.update(g).unwrap();
        live.refresh_at(&["a".into()], ms(at)).unwrap();
        live.results()["a"]["ringing"][0] == true
    };
    let held = [0, 4, 5, 6, 10, 11].map(|at| rings(&g, at));
    assert_eq!(held, [false, false, true, false, true, false]);
    let mut press = |key: &str, down: bool, times: [u64; 3]| {
        g.nodes[0].config.insert(key.into(), down.into());
        times.map(|at| rings(&g, at))
    };
    assert_eq!(press("start", false, [12, 15, 20]), [false, true, true]);
    assert_eq!(press("start", true, [21, 25, 26]), [false, false, true]);
    assert_eq!(press("start", false, [27, 31, 40]), [false, true, true]);
    assert_eq!(press("start", true, [41, 42, 43]), [false; 3]);
    assert_eq!(press("start", false, [43, 44, 45]), [false; 3]);
    assert_eq!(press("start", true, [46, 47, 48]), [true, false, false]);
    assert_eq!(press("reset", true, [51, 52, 53]), [false; 3]);
}

#[test]
fn a_repeating_alarm_keeps_time_between_ticks() {
    for ticks in [30, 60, 120] {
        let engine = library(&["alarm"]);
        let config = json!({"duration":0.07,"start":true});
        let mut g = every_ms(json!({"a":{"kind":"alarm","values":config}}));
        g.ticks = ticks;
        let mut live = engine.live(&g).unwrap();
        live.advance_to(ms(1000), usize::MAX).unwrap();
        live.refresh_at(&["a".into()], ms(1000)).unwrap();
        let left = live.results()["a"]["remaining"][0].as_f64().unwrap();
        assert!((left - 0.05).abs() < 1e-9, "{ticks} Hz: {left}");
    }
}

#[test]
fn an_alarm_that_was_due_in_a_leap_rings_once() {
    let engine = library(&["alarm"]);
    let config = json!({"duration":0.005,"start":true});
    let g = every_ms(json!({"a":{"kind":"alarm","values":config}}));
    let mut live = engine.live(&g).unwrap();
    live.advance_to(ms(3), 10).unwrap();
    live.play_to(ms(100)).unwrap();
    let rings = [100, 101, 104, 105].map(|at| {
        live.refresh_at(&["a".into()], ms(at)).unwrap();
        live.results()["a"]["ringing"][0] == true
    });
    assert_eq!(rings, [true, false, false, true]);
}

#[test]
fn a_long_live_tick_brings_what_was_on_its_way() {
    let mut engine = library(&["delay"]);
    let source = "export default class {
        static test = 'out n:number pulse:boolean';
        execute() {
            const n = Math.round(performance.now());
            return [{ n, pulse: n === 3 }];
        }
    }";
    let delays = "export default class { static test = 'out delay:number'; execute() { return [{ delay: 0.01 }, { delay: 0.005 }]; } }";
    engine.fixture("delays", delays).unwrap();
    let memory = "export default class {
        static test = 'out delta:number runs:number';
        runs = 0;
        execute() { return [{ delta: delta(), runs: ++this.runs }]; }
    }";
    engine.fixture("source", source).unwrap();
    engine.fixture("memory", memory).unwrap();
    let late = |inputs: Value| json!({"kind":"delay","values":{"delay":0.01},"inputs":inputs});
    let g = every_ms(json!({
        "s":{"kind":"source"}, "m":{"kind":"memory"},
        "n":late(json!({"value":"s.n"})),
        "pulse":late(json!({"value":"s.pulse"})),
        "delays":{"kind":"delays"},
        "list":late(json!({"value":"s.pulse","delay":"delays.delay"}))
    }));
    let mut live = engine.live(&g).unwrap();
    live.advance_to(ms(5), 10).unwrap();
    let progress = live.play_to(ms(500)).unwrap();
    assert_eq!((progress.tick, progress.steps), (Some(6), 1));
    let ids = ["m", "n", "pulse", "list"].map(String::from);
    for (at, n, pulse, runs, elapsed) in [
        (500, 5, true, 7, 0.495),
        (501, 5, false, 8, 0.001),
        (510, 500, false, 9, 0.009),
    ] {
        live.refresh_at(&ids, ms(at)).unwrap();
        let results = live.results();
        assert_eq!(results["n"]["value"][0], n);
        assert_eq!(results["pulse"]["value"][0], pulse);
        assert_eq!(results["list"]["value"], json!([pulse, pulse]));
        assert_eq!(results["m"]["runs"][0], runs);
        assert_eq!(results["m"]["delta"][0], elapsed);
    }
}

#[test]
fn a_large_chain_runs_with_a_flat_stack() {
    use gemma::{Connection, Endpoint, Node};
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "pass",
            r#"export default class {
       static test = 'in v:number; out v:number';
       execute(rows) { return rows.map(({ v }) => ({v:(v ?? 0)+1})); }
   }"#,
        )
        .unwrap();
    let mut g = Graph::default();
    let port = |i: usize| Endpoint {
        node: i.to_string(),
        port: "v".into(),
    };
    let count = 10_000;
    for i in (0..count).rev() {
        g.nodes.push(Node::new(&i.to_string(), "pass"));
        if i > 0 {
            g.connections.push(Connection::new(port(i - 1), port(i)));
        }
    }
    let mut live = engine.live(&g).unwrap();
    let last = (count - 1).to_string();
    assert_eq!(live.advance_to(ms(0), 1).unwrap().steps, 1);
    live.refresh_at(std::slice::from_ref(&last), ms(0)).unwrap();
    assert_eq!(live.results()[&last]["v"][0], count);
}

#[test]
fn an_edit_and_a_delivery_are_read_on_the_same_tick() {
    let engine = library(&["fixed", "delay", "both", "tally"]);
    let mut g = every_ms(json!({
        "before":{"kind":"fixed","values":{"value":true}},
        "after":{"kind":"fixed","values":{"value":true}},
        "delayed":{"kind":"delay","values":{"delay":0.01},"inputs":{"value":"after.value"}},
        "and":{"kind":"both","inputs":{"a":"before.value","b":"delayed.value"}},
        "count":{"kind":"tally","inputs":{"count":"and.value"}}
    }));
    let mut live = engine.live(&g).unwrap();
    let p = live.advance_to(ms(9), 10).unwrap();
    assert_eq!((p.reached, p.steps), (true, 10));
    assert_eq!((p.time, p.next), (0.009, Some(0.01)));
    g.nodes[0].config.insert("value".into(), json!(false));
    live.update(&g).unwrap();
    let p = live.advance_to(ms(10), 1).unwrap();
    assert_eq!(p.steps, 1);
    let ids = ["count", "and", "delayed"].map(str::to_owned);
    live.refresh_at(&ids, ms(10)).unwrap();
    let values = ids.map(|id| live.results()[&id]["value"][0].clone());
    assert_eq!(values, [json!(0), json!(false), json!(true)]);
}

#[test]
fn deliveries_of_two_delays_on_one_tick_arrive_together() {
    let mut engine = library(&["window", "delay", "both", "tally"]);
    let mut g = every_ms(json!({
        "a":{"kind":"window","values":{"start":0,"width":1}},
        "b":{"kind":"window","values":{"start":0.002,"width":1}},
        "left":{"kind":"delay","values":{"delay":0.002},"inputs":{"value":"a.value"}},
        "right":{"kind":"delay","values":{"delay":0.001},"inputs":{"value":"b.value"}},
        "and":{"kind":"both","inputs":{"a":"left.value","b":"right.value"}},
        "count":{"kind":"tally","inputs":{"count":"and.value"}}
    }));
    for _ in 0..2 {
        let mut plan = engine.compile(&g).unwrap();
        assert_eq!(plan.run_at(ms(2)).unwrap()["left"]["value"][0], true);
        let values = plan.run_at(ms(3)).unwrap();
        let values = ["left", "right", "count"].map(|id| values[id]["value"][0].clone());
        assert_eq!(values, [json!(false), json!(true), json!(0)]);
        drop(plan);
        g.nodes.reverse();
    }
}

#[test]
fn batch_completion_respects_the_precision_of_the_simulation_clock() {
    let engine = library(&["now"]);
    let mut g = every_ms(json!({"t":{"kind":"now"}}));
    g.ticks = 120;
    let mut live = engine.live(&g).unwrap();
    let target = Duration::from_secs_f64(2. / 120.);
    let first = live.advance_to(target, 2).unwrap();
    assert!(!first.reached);
    assert_eq!(first.next, Some(2. / 120.));
    let before = live
        .advance_to(Duration::from_secs_f64(1. / 120.), 1)
        .unwrap();
    assert!(before.reached);
    assert_eq!(before.steps, 0);
    assert_eq!(before.time, 1. / 120.);
    let last = live.advance_to(target, 1).unwrap();
    assert!(last.reached);
    assert_eq!(last.steps, 1);
    assert_eq!(last.next, Some(0.025));
    assert_eq!(live.advance_to(target, 1).unwrap().steps, 0);
    let off_grid = live
        .advance_to(target + Duration::from_nanos(1), 1)
        .unwrap();
    assert_eq!(off_grid.tick, Some(2));
    assert_eq!(off_grid.steps, 0);
    let whole = live.advance_to(Duration::from_secs(60), 7200).unwrap();
    assert_eq!(whole.tick, Some(7200));
    assert_eq!(whole.time, 60.);
}

#[test]
fn repeated_reads_and_failed_edits_do_not_shift_an_exact_tick() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "count",
            r#"export default class {
        static test = 'out sample:number t:number';
        sample = 0;
        execute() { return [{ sample: ++this.sample, t: performance.now() }]; }
    }"#,
        )
        .unwrap();
    let mut g = every_ms(json!({"c":{"kind":"count"}}));
    g.ticks = 120;
    let mut live = engine.live(&g).unwrap();
    let tick = Duration::from_secs_f64(1. / 120.);
    let p = live.advance_to(Duration::ZERO, 10).unwrap();
    assert_eq!(p.next, Some(1. / 120.));
    g.nodes[0].kind = "missing".into();
    assert!(live.update(&g).is_err());
    assert_eq!(live.advance_to(tick, 1).unwrap().steps, 1);
    let ids = ["c".into()];
    for _ in 0..3 {
        assert_eq!(live.advance_to(tick, 1).unwrap().steps, 0);
        look(&mut live, &ids, None);
        live.refresh_at(&ids, tick).unwrap();
        assert_eq!(live.results()["c"]["sample"][0], 2);
        assert_eq!(live.results()["c"]["t"][0], 1000. / 120.);
    }
    live.refresh_at(&ids, ms(1000)).unwrap();
    assert_eq!(live.results()["c"]["sample"][0], 121);
}

#[test]
fn retrying_a_failed_batch_preserves_deliveries_and_history() {
    let mut engine = library(&["delay"]);
    engine
        .fixture(
            "sequence",
            r#"export default class {
        static test = 'out value:number wait:number';
        execute() {
            const n = Math.min(Math.round(performance.now() * 1000), 1023);
            return [{value:n,wait:0.005}];
        }
    }"#,
        )
        .unwrap();
    engine
        .fixture(
            "observe",
            r#"let failOnce = true;
    export default class {
        static test = 'in v:number; out count:number';
        count = 0;
        before = null;
        execute([given]) {
            const n = this.count;
            if (given.v === this.before) return [{ count: n }];
            if (Math.round(performance.now() * 1000) !== 5000+n || given.v !== n)
                throw Error("wrong value or order");
            if (n === 511 && failOnce) {
                failOnce = false;
                throw Error("stop midway");
            }
            this.before = given.v;
            return [{ count: ++this.count }];
        }
    }"#,
        )
        .unwrap();
    let mut g = every_ms(json!({
        "source":{"kind":"sequence"},
        "wait":{"kind":"delay","inputs":{"value":"source.value","delay":"source.wait"}},
        "sink":{"kind":"observe","inputs":{"v":"wait.value"}}
    }));
    g.ticks = 1_000_000;
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.run_at(ms(2)).unwrap()["sink"]["count"][0], 0);
    let error = plan.run_at(ms(7)).unwrap_err();
    assert!(error.to_string().contains("stop midway"), "{error}");
    assert_eq!(plan.run_at(ms(7)).unwrap()["sink"]["count"][0], 1024);
}

#[test]
fn delay_receives_each_press_after_edits_at_one_paused_time() {
    let engine = library(&["fixed", "delay", "tally"]);
    let mut g = every_ms(json!({
        "button":{"kind":"fixed","values":{"value":false}},
        "wait":{"kind":"delay","values":{"delay":0.01},"inputs":{"value":"button.value"}},
        "count":{"kind":"tally","inputs":{"count":"wait.value"}}
    }));
    let mut live = engine.live(&g).unwrap();
    live.advance_to(ms(0), 1).unwrap();
    for _ in 0..3 {
        for pressed in [true, false] {
            g.nodes[0].config.insert("value".into(), json!(pressed));
            live.update(&g).unwrap();
            live.advance_to(ms(0), 1).unwrap();
        }
    }
    let first = live.advance_to(ms(10), 1).unwrap();
    assert_eq!(first.tick, Some(1));
    assert!(!first.reached);
    assert_eq!(first.next, Some(0.002));
    let rest = live.advance_to(ms(10), 10).unwrap();
    assert!(rest.reached);
    assert_eq!(rest.steps, 9);
    live.refresh_at(&["count".into(), "wait".into()], ms(10))
        .unwrap();
    assert_eq!(live.results()["count"]["value"][0], 0);
    assert_eq!(live.results()["wait"]["value"][0], false);
    assert!(live.advance_to(ms(16), 6).unwrap().reached);
    live.refresh_at(&["count".into(), "wait".into()], ms(16))
        .unwrap();
    assert_eq!(live.results()["count"]["value"][0], 3);
    assert_eq!(live.results()["wait"]["value"][0], false);
}

#[test]
fn a_long_feedback_path_learns_one_anchor_type_and_propagates_the_seed() {
    use gemma::{Connection, Endpoint, Node};
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "anchor",
            r#"export default class {
      static test = 'in n:number; out n:number';
      execute(rows) { return rows.map(({ n }) => ({n:n ?? 9})); }
  }"#,
        )
        .unwrap();
    engine
        .fixture(
            "pass",
            r#"export default class {
      static test = 'in n:T; out n:T';
      execute(given) { return given; }
  }"#,
        )
        .unwrap();
    let count = 4096;
    let mut g = Graph {
        ticks: 1000,
        ..Graph::default()
    };
    let port = |i: usize| Endpoint {
        node: i.to_string(),
        port: "n".into(),
    };
    for i in 0..count {
        let kind = if i == 0 { "anchor" } else { "pass" };
        g.nodes.push(Node::new(&i.to_string(), kind));
        g.connections
            .push(Connection::new(port(i), port((i + 1) % count)));
    }
    let mut plan = engine.compile(&g).unwrap();
    assert!(
        plan.interfaces()
            .values()
            .all(|spec| spec.outputs["n"] == Shape::Number)
    );
    assert!(
        plan.run_at(ms(1))
            .unwrap()
            .values()
            .all(|out| out["n"] == json!([9]))
    );
}

#[test]
fn a_loop_needs_an_output_that_fits() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "inc",
            r#"export default class {
      x = 42;
      static test = 'fields x:number; in x; out y:number done:string';
      execute([{ x }]) {const y=Math.min((x ?? 0)+1,3); return [{y,done:y===3?"yes":"no"}]}
  }"#,
        )
        .unwrap();
    let named = |node: &str, port: &str| -> Graph {
        let nodes = json!({"f":{"kind":"inc"},"other":{"kind":"inc"}});
        Graph {
            ticks: 1000,
            ..wired(nodes, [wire([node, port, "f", "x"])])
        }
    };
    assert_eq!(
        engine
            .compile(&named("f", "y"))
            .unwrap()
            .run_at(ms(2))
            .unwrap()["f"]["y"][0],
        3
    );
    let covered = engine.check(&named("other", "gone")).unwrap();
    assert!(covered["other"].gone.contains("gone"));
    let mut error = |node, port| match engine.check(&named(node, port)) {
        Err(Error::Graph(e)) => e,
        other => panic!("{node}.{port}: {other:?}"),
    };
    assert!(matches!(
        error("other", "done"),
        GraphError::Mismatch { .. }
    ));
    assert!(matches!(error("lost", "y"), GraphError::UnknownNode(_)));
}

#[test]
fn closing_a_live_loop_does_not_recirculate_the_old_open_input() {
    let mut engine = library(&["delay"]);
    engine
        .fixture(
            "pass",
            r#"export default class {
        x = 42;
        static test = 'fields x:number; in x; out y:number';
        execute(rows) { return rows.map(({ x }) => ({y:x})); }
    }"#,
        )
        .unwrap();
    let mut g = every_ms(json!({
        "a":{"kind":"pass"},
        "b":{"kind":"pass","inputs":{"x":"a.y"}},
        "d":{"kind":"delay","values":{"delay":0.001},"inputs":{"value":"b.y"}},
        "e":{"kind":"pass"}
    }));
    let mut live = engine.live(&g).unwrap();
    let ids = ["a", "b"].map(str::to_owned);
    live.refresh_at(&ids, ms(0)).unwrap();
    assert_eq!(live.results()["b"]["y"][0], 42);
    g.connections.push(wire(["d", "value", "a", "x"]));
    live.update(&g).unwrap();
    live.refresh_at(&ids, ms(3)).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    for id in ids {
        assert!(live.results()[&id]["y"][0].is_null());
    }

    for (node, key, value) in [(3, "x", 7.), (2, "delay", 0.002), (3, "x", 8.)] {
        g.nodes[node].config.insert(key.into(), json!(value));
        live.update(&g).unwrap();
    }
    live.refresh_at(&["b".into(), "e".into()], ms(9)).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    assert_eq!(live.results()["e"]["y"][0], 8);
}

#[test]
fn feedback_preserves_declared_choices_and_follows_seeds_across_previous_ticks() {
    let mut engine = library(&["math"]);
    engine.fixture("format", FORMAT).unwrap();
    let memory = "static test = 'in value:T; out value:T'; execute(rows) { return rows; }";
    for (kind, body) in [
        ("delay", memory),
        ("hold", memory),
        ("tone", "static test = 'out y:sound';"),
        ("picture", "static test = 'out y:texture';"),
        ("history", "static test = 'in value:T; out history:T[]';"),
        (
            "choices",
            "static test = 'in x:vector2|vector3; out y:vector2|vector3';
            execute(rows) { return rows.map(({ x }) => ({ y:x ?? [1,2] })); }",
        ),
        (
            "pulse",
            "static test = 'out y:number';
            execute() { return [{ y:performance.now() === 0 ? 7 : null }]; }",
        ),
        (
            "switch",
            "static test = 'in case*?:T; out selected:T';
            execute(rows) { return rows.map(row => ({ selected: row.case[0] ?? row.case[1] })); }",
        ),
        (
            gemma::RECEIVER,
            "static test = 'fields receives:string; out value:unknown'; receives = '';",
        ),
        (
            gemma::TRANSMITTER,
            "static test = 'fields transmits:string; in value:unknown'; transmits = '';",
        ),
    ] {
        engine
            .fixture(kind, format!("export default class {{ {body} }}"))
            .unwrap();
    }
    let mismatch = every_ms(json!({
        "a":{"kind":"math","inputs":{"a":"~d.y"}},
        "d":{"kind":"format","inputs":{"x":"a.result"}}
    }));
    assert!(matches!(
        engine.check(&mismatch),
        Err(Error::Graph(GraphError::Mismatch { .. }))
    ));
    let open = every_ms(json!({
        "d":{"kind":"delay","inputs":{"value":"~h.value"}},
        "h":{"kind":"hold","inputs":{"value":"d.value"}}
    }));
    let spec = engine.check(&open).unwrap();
    for id in ["d", "h"] {
        assert_eq!(spec[id].outputs["value"], Shape::Any);
    }
    for kind in ["hold", "delay"] {
        let mut g = every_ms(json!({
            "p":{"kind":"picture"},
            "s":{"kind":"switch","inputs":{"case0":"~d.value","case1":"p.y"}},
            "d":{"kind":kind,"inputs":{"value":"s.selected"}}
        }));
        for _ in 0..2 {
            let spec = engine.check(&g).unwrap();
            assert_eq!(spec["s"].outputs["selected"], Shape::Texture);
            assert_eq!(spec["d"].outputs["value"], Shape::Texture);
            g.nodes.reverse();
        }
    }
    let mut intertwined = every_ms(json!({
        "p":{"kind":"picture"}, "t":{"kind":"tone"},
        "a":{"kind":"switch","inputs":{"case0":"~d.value","case1":"p.y"}},
        "b":{"kind":"switch","inputs":{"case0":"~h.value","case1":"t.y"}},
        "d":{"kind":"delay","inputs":{"value":"b.selected"}},
        "h":{"kind":"delay","inputs":{"value":"a.selected"}}
    }));
    for _ in 0..2 {
        let spec = engine.check(&intertwined).unwrap();
        for (id, key) in [
            ("a", "selected"),
            ("b", "selected"),
            ("d", "value"),
            ("h", "value"),
        ] {
            let ty = &spec[id].outputs[key];
            assert!(
                matches!(ty, Shape::Union { union } if union.len() == 2 && union.contains(&Shape::Texture) && union.contains(&Shape::Sound)),
                "{id}.{key} {ty:?}"
            );
        }
        intertwined.nodes.reverse();
    }
    let history = every_ms(json!({"past":{"kind":"history","inputs":{"value":"~past.history"}}}));
    let error = engine.check(&history).unwrap_err().to_string();
    for part in [
        "Circular port dependency",
        "past",
        "another level of nesting",
    ] {
        assert!(error.contains(part), "{error}");
    }

    let mut check = |nodes: Value, expected| {
        let mut graph = every_ms(nodes.clone());
        for _ in 0..2 {
            let spec = engine.check(&graph).unwrap();
            assert_eq!(spec["a"].outputs["result"], expected, "{nodes}");
            if spec.contains_key("d") {
                assert_eq!(spec["d"].outputs["value"], expected);
            }
            graph.nodes.reverse();
        }
    };
    check(json!({"a":{"kind":"math"}}), Shape::Number);
    check(
        json!({"a":{"kind":"math","inputs":{"a":"~a.result"}}}),
        Shape::Any,
    );
    check(
        json!({"a":{"kind":"math","inputs":{"b":"tone.y"}},"tone":{"kind":"tone"}}),
        Shape::Sound,
    );
    check(
        json!({"a":{"kind":"math","inputs":{"a":"~a.result","b":"tone.y"}},"tone":{"kind":"tone"}}),
        Shape::Sound,
    );
    for (a, value) in [("~d.value", "a.result"), ("d.value", "~a.result")] {
        check(
            json!({
                "a":{"kind":"math","inputs":{"a":a, "b":"tone.y"}},
                "d":{"kind":"delay","inputs":{"value":value}},
                "tone":{"kind":"tone"}
            }),
            Shape::Sound,
        );
    }
    check(
        json!({
            "a":{"kind":"math","inputs":{"a":"g.value"}},
            "g":{"name":"Loop","inputs":{"x":"~a.result"},"outputs":{"value":"d.value"},
                 "nodes":{"d":{"kind":"delay","inputs":{"value":"in.x"}}}}
        }),
        Shape::Any,
    );
    for (a, value) in [("~d.value", "a.result"), ("d.value", "~a.result")] {
        check(
            json!({
                "a":{"kind":"math","inputs":{"a":a}},
                "d":{"kind":gemma::RECEIVER,"values":{"receives":"channel:Count"}},
                "send":{"kind":gemma::TRANSMITTER,"values":{"transmits":"channel:Count"},"inputs":{"value":value}}
            }),
            Shape::Any,
        );
    }
    let g = every_ms(json!({
        "pulse":{"kind":"pulse"},
        "s":{"kind":"switch","inputs":{"case0":"pulse.y","case1":"~s.selected"}}
    }));
    let mut plan = engine.compile(&g).unwrap();
    for t in 0..=2 {
        let values = plan.run_at(ms(t)).unwrap();
        assert_eq!(values["pulse"]["y"][0].is_null(), t > 0);
        assert_eq!(values["s"]["selected"][0], 7);
    }
    assert_eq!(plan.interfaces()["s"].outputs["selected"], Shape::Number);
    drop(plan);
    let g = every_ms(json!({
        "a":{"kind":"choices","inputs":{"x":"~d.value"}},
        "d":{"kind":"delay","inputs":{"value":"a.y"}}
    }));
    let mut plan = engine.compile(&g).unwrap();
    assert!(matches!(
        plan.interfaces()["a"].outputs["y"],
        Shape::Union { .. }
    ));
    assert_eq!(plan.run_at(ms(0)).unwrap()["a"]["y"][0], json!([1, 2]));
}

#[test]
fn a_loop_starts_from_a_seed_of_another_size() {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        (
            "seed",
            "static test = 'out y:texture'; execute() { return [{ y: { width: 2, height: 1, data: new Uint8Array(8) } }]; }",
        ),
        (
            "either",
            r#"static test = 'in a:unknown b:unknown; out y:texture';
            execute(rows) { return rows.map(({ a, b }) => ({ y: a ?? b })); }"#,
        ),
        (
            "wider",
            "static test = 'in x:texture; out y:texture';
            execute([{ x }]) {
                const width = x.width + 1;
                return [{ y: { width, height: 1, data: new Uint8Array(4 * width) } }];
            }",
        ),
    ] {
        let source = format!("export default class {{ {source} }}");
        engine.fixture(kind, source).unwrap();
    }
    let g = every_ms(json!({
        "seed":{"kind":"seed"},
        "either":{"kind":"either","inputs":{"b":"seed.y","a":"~wider.y"}},
        "wider":{"kind":"wider","inputs":{"x":"either.y"}}
    }));
    let mut plan = engine.compile(&g).unwrap();
    for width in 3..6 {
        let results = plan.run_at(ms(width - 3)).unwrap();
        assert_eq!(results["wider"]["y"][0]["texture"]["width"], width);
    }
}

#[test]
fn a_sub_tick_window_opens_only_if_a_tick_lands_in_it() {
    let mut engine = library(&["window", "tally"]);
    let mut g = every_ms(json!({
        "pulse":{"kind":"window","values":{"start":0.000005,"width":0.003}},
        "count":{"kind":"tally","inputs":{"count":"pulse.value"}}
    }));
    for (hz, seen) in [(1000, false), (1_000_000, true)] {
        g.ticks = hz;
        let mut plan = engine.compile(&g).unwrap();
        for us in [4, 5, 6, 7, 8, 1000, 6] {
            let sample = plan.run_at(Duration::from_micros(us)).unwrap();
            assert_eq!(sample["pulse"]["value"][0], seen && (5..8).contains(&us));
            assert_eq!(sample["count"]["value"][0], i32::from(seen && us >= 5));
        }
    }
}

#[test]
fn a_hidden_counter_keeps_time_when_the_requested_outputs_change() {
    let engine = library(&["window", "tally", "fixed"]);
    let g = every_ms(json!({
        "window":{"kind":"window","values":{"start":0.01,"width":1}},
        "c":{"kind":"tally","inputs":{"count":"window.value"}},
        "n":{"kind":"fixed"}
    }));
    let mut live = engine.live(&g).unwrap();
    live.refresh_at(&["n".into()], ms(100)).unwrap();
    assert_eq!(live.results().len(), 1);
    live.refresh_at(&["c".into()], ms(100)).unwrap();
    assert_eq!(live.results()["c"]["value"][0], 1);
}

#[test]
fn a_node_runs_only_once_while_its_inputs_stay_and_another_one_remembers() {
    let mut engine = library(&[]);
    let nodes = [
        (
            "still",
            "let runs = 0; export default class { static test = 'out runs:number'; execute() { return [{ runs: ++runs }]; } }",
        ),
        (
            "ticks",
            "export default class {
                static test = 'out ticks:number';
                ticks = 0;
                execute() { performance.now(); return [{ ticks: ++this.ticks }]; }
            }",
        ),
    ];
    for (kind, source) in nodes {
        engine.fixture(kind, source).unwrap();
    }
    let g = every_ms(json!({"still":{"kind":"still"},"ticks":{"kind":"ticks"}}));
    let mut live = engine.live(&g).unwrap();
    for (time, ticks) in [(0, 1), (1, 2), (5, 6)] {
        live.refresh_at(&["still".into(), "ticks".into()], ms(time))
            .unwrap();
        let results = live.results();
        assert_eq!(
            [&results["still"]["runs"][0], &results["ticks"]["ticks"][0]],
            [1, ticks]
        );
    }
}

#[test]
fn watchdog_quarantines_a_clock_that_stalls_after_the_first_step() {
    let mut engine = Engine::for_editor(include_str!("../src/prelude.ts"), ms(120)).unwrap();
    engine
        .fixture(
            "slow",
            r#"export default class {
        blocked = true;
        static test = 'fields blocked:boolean; in blocked; out time:number';
        execute([{ blocked }]) {
            const time = performance.now();
            if (time > 0 && blocked) while (true) Bun.sleepSync(1);
            return [{time}];
        }
    }"#,
        )
        .unwrap();
    let mut g = every_ms(json!({"s":{"kind":"slow"}}));
    let ids = ["s".into()];
    let mut live = engine.live(&g).unwrap();
    live.advance_to(ms(0), 1).unwrap();
    let p = live.advance_to(ms(10), 1).unwrap();
    assert!(p.next.is_some());
    let report = look(&mut live, &ids, None);
    assert!(
        report
            .errors
            .get("s")
            .is_some_and(|error| error.contains("took longer")),
        "{:?}",
        report.errors
    );
    g.nodes[0].config.insert("blocked".into(), json!(false));
    live.update(&g).unwrap();
    live.refresh_at(&ids, ms(20)).unwrap();
    assert!(live.errors().is_empty());
    assert_eq!(live.results()["s"]["time"][0], 20);
}

fn narrow_window() -> Graph {
    every_ms(json!({
        "clock":{"kind":"now"},
        "signal":{"kind":"window","values":{"start":0.039,"width":2}},
        "n":{"kind":"tally","inputs":{"count":"signal.value"}},
        "capture":{"kind":"capture","inputs":{"trigger":"signal.value","value":"clock.value"}},
        "previous":{"kind":"last","inputs":{"value":"clock.value"}}
    }))
}

const WINDOW: [&str; 5] = ["now", "window", "tally", "capture", "last"];

#[test]
fn shutter_times_do_not_change_history() {
    let mut engine = library(&WINDOW);
    let g = narrow_window();
    let reference = engine.compile(&g).unwrap().run_at(ms(1000)).unwrap();
    assert_eq!(reference["n"]["value"][0], 1);
    assert_eq!(reference["capture"]["value"][0], 0.039);
    for (num, den) in [(24, 1), (25, 1), (30, 1), (60, 1), (30000, 1001), (240, 1)] {
        let mut plan = engine.compile(&g).unwrap();
        for i in 0..=num / den {
            let t = Duration::from_secs_f64(f64::from(i * den) / f64::from(num));
            let sample = plan.run_at(t).unwrap();
            if t == ms(40) {
                assert_eq!(sample["signal"]["value"][0], true);
                assert_eq!(sample["clock"]["value"][0], 0.04);
                assert_eq!(sample["previous"]["value"][0], 0.039);
            }
        }
        assert_eq!(plan.run_at(ms(1000)).unwrap(), reference, "{num}/{den} fps");
    }
}

#[test]
fn an_exact_run_works_out_every_tick_and_a_failed_one_leaves_nothing() {
    let mut engine = library(&["now", "last"]);
    engine
        .fixture(
            "draw",
            r#"export default class {
        static test = 'in x:number; out drawn:string';
        drawn = "";
        execute([{ x }]) {
            if (x === 0.04) throw Error("bad exposure");
            return [{drawn: this.drawn += x * 1000 + " "}];
        }
    }"#,
        )
        .unwrap();
    let mut g =
        every_ms(json!({"t":{"kind":"now"},"draw":{"kind":"draw","inputs":{"x":"t.value"}}}));
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.run_at(ms(0)).unwrap()["draw"]["drawn"][0], "0 ");
    assert_eq!(
        plan.run_at(ms(4)).unwrap()["draw"]["drawn"][0],
        "0 1 2 3 4 "
    );
    drop(plan);
    g.nodes.push(Node::new("history", "last"));
    g.connections.push(wire(["t", "value", "history", "value"]));
    let mut plan = engine.compile(&g).unwrap();
    let start = plan.run_at(ms(20)).unwrap();
    assert!(
        plan.run_at(ms(40))
            .unwrap_err()
            .to_string()
            .contains("bad exposure")
    );
    assert_eq!(plan.run_at(ms(20)).unwrap(), start);
    assert_eq!(plan.run_at(ms(39)).unwrap()["history"]["value"][0], 0.038);
    assert!(plan.run_at(ms(42)).is_err());
}

#[test]
fn live_sampling_and_edits_cannot_inject_clock_ticks() {
    let mut engine = library(&WINDOW);
    engine
        .fixture(
            "probe",
            r#"export default class {
        static test = 'out time:number tick:number delta:number samples:number';
        samples = 0;
        execute() {
            const time = performance.now() / 1000;
            return [{time,tick: performance.now(),delta: delta(),samples: ++this.samples}];
        }
        display() { const outputs = all().outputs[0] ?? {}; return gp.text(outputs.time); }
    }"#,
        )
        .unwrap();
    let mut g = narrow_window();
    g.nodes.push(Node::new("probe", "probe"));
    let ids = g.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
    let reference = engine.compile(&g).unwrap().run_at(ms(1000)).unwrap();
    let mut live = engine.live(&g).unwrap();
    live.refresh_at(&ids, ms(40)).unwrap();
    let shown = live.results().clone();
    assert_eq!(shown["signal"]["value"][0], true);
    assert_eq!(
        shown["probe"],
        serde_json::from_value::<gemma::Values>(
            json!({"time":[0.04],"tick":[40],"delta":[0.001],"samples":[41]})
        )
        .unwrap()
    );
    let endpoint = serde_json::from_value(json!({"node":"clock","port":"value"})).unwrap();
    for _ in 0..4 {
        live.refresh_at(&ids, ms(40)).unwrap();
        assert_eq!(live.results(), &shown);
        let view = look(&mut live, &ids, Some(&endpoint));
        assert_eq!(view.sample.as_deref(), Some("0.04"));
        assert_eq!(view.displays["probe"]["card"]["root"]["text"], "0.04");
    }
    let w = g.nodes.iter_mut().find(|n| n.id == "signal").unwrap();
    w.config.insert("width".into(), json!(1.5));
    live.update(&g).unwrap();
    live.refresh_at(&ids, ms(40)).unwrap();
    assert_eq!(live.results(), &shown);
    assert!(live.refresh_at(&ids, ms(20)).is_err());
    live.refresh_at(&ids, ms(1000)).unwrap();
    assert!(live.errors().is_empty());
    assert_eq!(live.results(), &reference);
    assert_eq!(live.results()["probe"]["samples"][0], 1001);
    assert_eq!(live.results()["probe"]["tick"][0], 1000);
}

#[test]
fn an_integrator_accounts_for_each_microsecond_once() {
    let mut engine = library(&["window", "fixed"]);
    engine
        .fixture(
            "integrator",
            r#"export default class {
        static test = 'in gate:boolean pressed:boolean; out total:number dt:number';
        total = 0;
        execute() {
            const dt = Math.round(delta()*1e6);
            return [{total: this.total += dt, dt}];
        }
    }"#,
        )
        .unwrap();
    let mut g = every_ms(json!({
        "clock":{"kind":"integrator","inputs":{"gate":"gate.value","pressed":"button.value"}},
        "gate":{"kind":"window","values":{"start":0.003,"width":1}},
        "button":{"kind":"fixed","values":{"value":false}}
    }));
    let mut live = engine.live(&g).unwrap();
    let ids = ["clock".into()];
    for (at, total, dt) in [
        (0, 1000, 1000),
        (3, 4000, 1000),
        (4, 5000, 1000),
        (6, 7000, 1000),
    ] {
        live.refresh_at(&ids, ms(at)).unwrap();
        assert_eq!(live.results()["clock"]["total"][0], total);
        assert_eq!(live.results()["clock"]["dt"][0], dt);
    }
    for pressed in [true, false] {
        g.nodes[2].config.insert("value".into(), json!(pressed));
        live.update(&g).unwrap();
        live.refresh_at(&ids, ms(6)).unwrap();
        assert_eq!(live.results()["clock"]["total"][0], 7000);
        assert_eq!(live.results()["clock"]["dt"][0], 1000);
    }
    live.refresh_at(&ids, Duration::from_micros(8333)).unwrap();
    assert_eq!(live.results()["clock"]["total"][0], 9000);
    assert_eq!(live.results()["clock"]["dt"][0], 1000);
    live.refresh_at(&ids, ms(1000)).unwrap();
    assert_eq!(live.results()["clock"]["total"][0], 1001000);
}

#[test]
fn off_grid_reads_show_the_last_tick_of_a_clock() {
    let mut engine = library(&["window"]);
    engine
        .fixture(
            "pure",
            "export default class { static test = 'out v:number'; execute() { return [{ v: performance.now() * 2 }]; } }",
        )
        .unwrap();
    engine
        .fixture(
            "probe",
            r#"export default class {
        x = 0;
        static test = 'fields x:number; in gate:boolean x; out x:number';
        held = null;
        execute([{ gate, x }]) { if (gate) this.held = x; return [{ x: this.held }]; }
    }"#,
        )
        .unwrap();
    let g = every_ms(json!({
        "p":{"kind":"pure"},
        "window":{"kind":"window","values":{"start":0.039,"width":2}},
        "result":{"kind":"probe","inputs":{"gate":"window.value","x":"p.v"}}
    }));
    let mut live = engine.live(&g).unwrap();
    let ids = ["result".into()];
    live.refresh_at(&ids, Duration::from_micros(39500)).unwrap();
    assert_eq!(
        look(&mut live, &ids, None).displays["result"]["driven"]["x"],
        78
    );
    assert_eq!(live.results()["result"]["x"][0], 78);
    live.refresh_at(&ids, ms(60)).unwrap();
    assert_eq!(live.results()["result"]["x"][0], 80);
}

#[test]
fn the_rate_round_trips_and_only_a_successful_rate_change_resets_history() {
    let engine = library(&["fixed", "delay"]);
    let mut g: Graph = serde_json::from_value(json!({"nodes":{
        "n":{"kind":"fixed","values":{"value":1}},
        "d":{"kind":"delay","inputs":{"value":"n.value"},"values":{"delay":0.002}}
    }}))
    .unwrap();
    assert_eq!(g.ticks, 120);
    assert_eq!(g.ticks, Graph::default().ticks);
    assert!(serde_json::to_value(&g).unwrap().get("ticks").is_none());
    let mut live = engine.live(&g).unwrap();
    let ids = ["d".into()];
    for _ in 0..3 {
        look(&mut live, &ids, None);
        look(&mut live, &ids, None);
    }
    let first = live.step().unwrap();
    assert_eq!((first.tick, first.time), (Some(0), 0.));
    for hz in [0, gemma::MOST_TICKS + 1] {
        g.ticks = hz;
        assert!(
            matches!(live.update(&g), Err(Error::Graph(GraphError::SimulationRate(n))) if n == hz)
        );
        assert_eq!(live.ticks(), 120);
    }
    g.ticks = 120;
    live.update(&g).unwrap();
    assert_eq!(live.step().unwrap().tick, Some(1));
    live.refresh_at(&ids, ms(9)).unwrap();
    assert_eq!(live.results()["d"]["value"][0], 1);
    g.ticks = 125;
    g.nodes[0].config.insert("value".into(), 2.into());
    let saved = serde_json::to_value(&g).unwrap();
    assert_eq!(saved["ticks"], 125);
    let restored: Graph = serde_json::from_value(saved).unwrap();
    assert_eq!(restored, g);
    live.update(&restored).unwrap();
    assert!(live.results().is_empty());
    let first = live.step().unwrap();
    assert_eq!((first.tick, first.next), (Some(0), Some(0.008)));
    live.refresh_at(&ids, ms(7)).unwrap();
    assert_eq!(live.results()["d"]["value"][0], Value::Null);
    live.refresh_at(&ids, ms(8)).unwrap();
    assert_eq!(live.results()["d"]["value"][0], 2);
}

#[test]
fn instance_fields_advance_once_per_tick_even_with_constant_inputs() {
    let mut engine = Engine::new().unwrap();
    engine
        .fixture(
            "memory",
            r#"export default class {
        amount = 1;
        static test = 'fields amount:number; in amount; out sum:number n:number at:number';
        sum = 0;
        execute([{ amount }]) {
            const time = performance.now();
            if (time % 1 && !Number.isInteger(Math.round(time * 60) / 1000) || delta() !== 1 / 60)
                throw Error("wrong clock");
            return [{sum: this.sum += amount, n:Math.round(time * 60 / 1000), at:time}];
        }
    }"#,
        )
        .unwrap();
    let mut g = every_ms(json!({
        "a":{"kind":"memory"},
        "b":{"kind":"memory","values":{"amount":3}}
    }));
    g.ticks = 60;
    let mut plan = engine.compile(&g).unwrap();
    assert_eq!(plan.run().unwrap()["a"]["sum"][0], 1);
    for i in [1, 2, 20, 20, 59, 0, 1, 59] {
        let frame = plan
            .run_at(Duration::from_secs_f64((i as f64 + 0.7) / 60.))
            .unwrap();
        assert_eq!(frame["a"]["sum"][0], i + 1);
        assert_eq!(frame["b"]["sum"][0], 3 * (i + 1));
        assert_eq!(frame["a"]["n"][0], i);
        assert_eq!(frame["b"]["at"][0], i as f64 * 1000. / 60.);
    }
    assert_eq!(plan.run().unwrap()["a"]["at"][0], 1000);
    drop(plan);
    let mut live = engine.live(&g).unwrap();
    let ids = ["a".into()];
    look(&mut live, &ids, None);
    assert_eq!(live.step().unwrap().tick, Some(0));
    live.refresh_at(&ids, ms(10)).unwrap();
    for _ in 0..4 {
        look(&mut live, &ids, None);
        look(&mut live, &ids, None);
    }
    live.refresh(&ids).unwrap();
    assert_eq!(live.results()["a"]["sum"][0], 2);
    assert_eq!(live.results()["a"]["n"][0], 1);
}
