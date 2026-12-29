use crate::common::{self, graph};
use crate::{patience::until, shown::look};
use gemma::{Ahead, Engine, Graph, LiveGraph, Presenter, PreviewFrame};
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

fn live(budget: u64, nodes: &[(&str, &str)], graph: &Graph) -> LiveGraph {
    let prelude = include_str!("../src/prelude.ts");
    until(|| {
        let mut engine = Engine::for_editor(prelude, ms(budget))?;
        for (kind, source) in nodes {
            engine.register_at(kind, source, None)?;
        }
        engine.live(graph)
    })
}

fn update(live: &mut LiveGraph, graph: &Graph) {
    until(|| live.update(graph));
}

const VALUE: &str = "export default { settings: { n: setting(number(), 1) }, outputs: { n: number() }, execute: (given) => given };";
const CLOCK: &str =
    "export default { outputs: { n: number() }, execute: () => ({ n: performance.now() }) };";
const WORK: &str = "let runs = 0;
export default {
    settings: { runs: setting(number(), 0) }, inputs: { n: number() }, outputs: { n: number() },
    execute({ n }) { runs++; if (n > 1000) for (;;) Bun.sleepSync(1); return { n }; },
    display: () => gp.text(runs),
};";

fn runs(live: &mut LiveGraph) -> u64 {
    let (_, face) = until(|| live.template("work", &[]));
    face["card"]["root"]["text"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}

#[test]
fn many_quick_nodes_may_take_longer_together_than_one_may_alone() {
    let _turn = alone();
    let ids: Vec<_> = (0..24).map(|i| format!("w{i}")).collect();
    let nodes = ids.iter().map(|id| (id.as_str(), json!({"kind": "work"})));
    let work = "export default { outputs: { n: number() }, execute() { Bun.sleepSync(12); return { n: 1 }; } };";
    let mut live = live(200, &[("work", work)], &graph(nodes.collect()));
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
    let work =
        "export default { settings: { on: setting(boolean(), false) }, outputs: { n: number() },
        execute({ on }) { if (on) for (;;) Bun.sleepSync(1); return { n: 1 }; } };";
    let nodes = ids.each_ref().map(|id| {
        let on = ["b", "d"].contains(&id.as_str());
        (id.as_str(), json!({"kind": "work", "settings": {"on": on}}))
    });
    let nodes = nodes.into_iter().collect();
    let mut live = live(100, &[("work", work)], &graph(nodes));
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
        let nodes = json!({
            "n":{"kind":"value","settings":{"n":n}},
            "w":{"kind":"work","inputs":{"n":"n.n"}}
        });
        graph(nodes)
    };
    let ids = ["w".to_owned()];
    let mut live = live(100, &[("value", VALUE), ("work", WORK)], &with(5));
    live.advance_to(ms(0), 1).unwrap();
    let mut before = runs(&mut live);
    for (tick, (n, fails)) in (1..).zip([(5000, true), (6, false), (5000, true), (4999, true)]) {
        for new in [true, false, false] {
            update(&mut live, &with(n));
            live.advance_to(ms(10 * tick), 100).unwrap();
            let frame = look(&mut live, &ids, None);
            assert_eq!(frame.errors.contains_key("w"), fails, "{n}");
            let after = runs(&mut live);
            assert_eq!(after > before, new, "{n}");
            before = after;
        }
    }
}

#[test]
fn a_node_on_a_clock_waits_before_it_tries_again_and_the_clock_outlives_every_stop() {
    let _turn = alone();
    let nodes = json!({"t":{"kind":"clock"},"w":{"kind":"work","inputs":{"n":"t.n"}}});
    let clock = CLOCK.replace("performance.now()", "performance.now() + 2000");
    let kinds = [("clock", clock.as_str()), ("work", WORK)];
    let mut live = live(100, &kinds, &graph(nodes));
    let start = Instant::now();
    live.advance_to(ms(0), 1).unwrap();
    let (mut tick, first) = (0, runs(&mut live));
    until(|| {
        tick += 10;
        assert!(live.advance_to(ms(tick), 100).unwrap().next.is_some());
        runs(&mut live) > first
    });
    assert!(start.elapsed() > ms(600));
    let at = tick.next_multiple_of(100) + 100;
    live.advance_to(ms(at), 100).unwrap();
    live.refresh_at(&["t".into()], ms(at)).unwrap();
    assert_eq!(live.results()["t"]["n"], 2000 + at);
}

#[test]
fn a_node_that_blocks_the_engine_is_named_and_the_rest_goes_on() {
    let _turn = alone();
    let nodes = json!({
        "n":{"kind":"count"},
        "bad":{"kind":"block"},
        "end":{"kind":"work","inputs":{"n":"n.n"}},
        "seven":{"kind":"long","settings":{"n":7}},
        "eight":{"kind":"long","settings":{"n":8}}
    });
    let mut graph = graph(nodes);
    let count = "export default { outputs: { n: number() },
        execute: (_, last) => (performance.now(), ({ n: (last.n ?? 0) + 1 })) };";
    let block = "export default { settings: { on: setting(boolean(), true) }, outputs: { n: number() },
        execute({ on }) { if (on && performance.now() > 4) Bun.sleepSync(60_000); return { n: 1 }; },
        display({ on }) { if (on) Bun.sleepSync(60_000); return gp.div(); } };";
    let long = "export default { settings: { n: setting(number(), 0) }, outputs: { list: array(array(number())) },
        execute: ({ n }) => ({ list: Array.from({ length: 200 }, () => [n, 1]) }),
        display: (_,outputs) => gp.text(String(outputs.list[199][0])) };";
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
        let frame = live.prepare_frame(&long, None, false)(&mut presenter).unwrap();
        for (id, n) in [("seven", "7"), ("eight", "8")] {
            let display = common::face(&frame, id).to_string();
            assert!(display.contains(&format!("\"text\":\"{n}\"")), "{display}");
        }
    }
    assert_eq!(restarts, 1);
    let frame = live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
    assert_eq!(frame.errors.keys().collect::<Vec<_>>(), ["bad"]);
    assert!(frame.errors["bad"].contains("restart its engine. It runs again"));
    let shown = frame.displays["bad"]["error"].as_str().unwrap();
    assert!(
        shown.contains("restart its engine. It is drawn again"),
        "{shown}"
    );
    for tick in 20..40 {
        assert!(!live.advance_to(ms(tick), 1).unwrap().restarted);
        live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
    }
    graph.nodes[1].config.insert("on".into(), json!(false));
    update(&mut live, &graph);
    live.advance_to(ms(50), 100).unwrap();
    let frame = live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
    assert!(frame.errors.is_empty(), "{:?}", frame.errors);
    assert!(frame.displays["bad"]["error"].is_null());
}

#[test]
fn slow_pictures_of_other_nodes_do_not_count_against_their_reader() {
    let _turn = alone();
    let inks: Vec<_> = (0..24).map(|i| format!("p{i}")).collect();
    let mut nodes = json!({
        "bad": {"kind": "ink", "settings": {"on": true}},
        "good": {"kind": "sum"},
        "dark": {"kind": "sum", "inputs": {"p0": "bad.image", "p1": "p1.image"}}
    });
    for id in &inks {
        nodes[id]["kind"] = "ink".into();
        nodes["good"]["inputs"][id] = format!("{id}.image").into();
    }
    let ink = "export default { settings: { on: setting(boolean(), false) }, outputs: { image: texture() },
        execute: ({ on }) => ({ image: { width: 1, height: 1, data: () => {
            if (on) for (;;) Bun.sleepSync(1); Bun.sleepSync(12); return new Uint8Array(4).fill(7); } } }) };";
    let sum = "export default {
        inputs: Object.fromEntries(Array.from({ length: 24 }, (_, i) => ['p' + i, texture()])),
        outputs: { n: number() },
        execute(given) { let n = 0;
            for (const image of Object.values(given)) if (image) n += image.data[0];
            return { n }; } };";
    let kinds = [("ink", ink), ("sum", sum)];
    let mut live = live(200, &kinds, &graph(nodes));
    let ids = ["good", "dark", "bad"].map(String::from);
    live.refresh_at(&ids, ms(0)).unwrap();
    live.refresh_at(&ids, ms(10)).unwrap();
    assert_eq!(live.results()["good"]["n"], 7 * 24);
    assert_eq!(live.results()["dark"]["n"], 7);
    assert_eq!(live.errors().keys().collect::<Vec<_>>(), ["bad"]);
}

#[test]
fn a_blocked_face_retries_once_even_if_its_outputs_keep_changing() {
    let _turn = alone();
    let folder = tempfile::tempdir_in("target").unwrap();
    let view = r#"import { appendFileSync } from "node:fs";
        export default { outputs: { time: number() },
            execute: () => ({ time: performance.now() }),
            display() {
                appendFileSync("tries", "-");
                Bun.sleepSync(60_000);
            } };"#;
    let mut engine = Engine::in_project(
        folder.path(),
        include_str!("../src/prelude.ts"),
        Some(ms(100)),
    )
    .unwrap();
    engine.register_at("view", view, None).unwrap();
    let mut live = engine
        .live(&graph(json!({"view":{"kind":"view"}})))
        .unwrap();
    let mut presenter = Presenter::default();
    let mut show = |tick| {
        live.advance_to(ms(tick), 1).unwrap();
        live.prepare_frame(&["view".into()], None, false)(&mut presenter).unwrap()
    };
    let first = show(0);
    assert!(first.late && first.animate);
    until(|| !show(0).late);
    crate::patience::pause(250);
    for tick in [100, 200, 300] {
        assert!(!show(tick).late);
    }
    assert_eq!(
        std::fs::read_to_string(folder.path().join("tries")).unwrap(),
        "--"
    );
}

#[test]
fn a_display_that_ran_out_of_time_tries_again_with_another_value() {
    let _turn = alone();
    let with = |n: i32| {
        let nodes = json!({
            "n":{"kind":"value","settings":{"n":n}},
            "view":{"kind":"view","inputs":{"n":"n.n"}}
        });
        graph(nodes)
    };
    let view = "export default { inputs: { n: number() },
        display({ n }) { if (n > 1000) for (;;) Bun.sleepSync(1); return gp.text(String(n)); } };";
    let mut live = live(100, &[("value", VALUE), ("view", view)], &with(5));
    let mut presenter = Presenter::default();
    let mut show = |live: &mut LiveGraph| {
        live.advance_to(ms(0), 1).unwrap();
        live.prepare_frame(&["view".into()], None, false)(&mut presenter).unwrap()
    };
    let error = |frame: &PreviewFrame| {
        let shown = frame.displays.contains_key("view");
        shown.then(|| common::face(frame, "view")["error"].clone())
    };
    assert!(error(&show(&mut live)).unwrap().is_null());
    update(&mut live, &with(5000));
    until(|| {
        let frame = show(&mut live);
        error(&frame).is_some_and(|error| error.to_string().contains("took longer"))
    });
    update(&mut live, &with(6));
    until(|| {
        let frame = show(&mut live);
        let well = error(&frame).unwrap().is_null();
        assert!(well || frame.animate && frame.late);
        well
    });
}

#[test]
fn a_picture_or_face_that_is_slow_once_comes_by_itself_and_one_that_never_ends_is_given_up() {
    fn ready<T>(mut ask: impl FnMut() -> Result<T, gemma::Error>) -> T {
        until(|| match ask() {
            Err(gemma::Error::Execution(message))
                if message == "The code took longer than 0.1 s and was stopped." =>
            {
                Err(message)
            }
            result => Ok(result.unwrap()),
        })
    }

    let _turn = alone();
    let kind = |picture: &str, face: &str| {
        format!(
            "let slow = true;
            const once = () => {{ if (slow) {{ slow = false; never(); }} return 7; }};
            const never = () => {{ for (;;) Bun.sleepSync(1); }};
            export default {{ execute: () => ({{ picture: () => {picture} }}),
                display: (_, {{ picture, error }}) => gp.text(String(error ?? (picture && {face}))) }};"
        )
    };
    let kinds = [
        ("once", kind("once()", "once()")),
        ("dark", kind("never()", "7")),
        ("blank", kind("7", "never()")),
    ];
    let kinds = kinds.each_ref().map(|(name, code)| (*name, code.as_str()));
    let ids = ["once", "dark", "blank"].map(String::from);
    let nodes = kinds.iter().map(|(name, _)| (*name, json!({"kind": name})));
    let mut live = live(100, &kinds, &graph(nodes.collect()));
    ready(|| live.advance_to(ms(0), 1));
    let mut presenter = Presenter::default();
    let faces = until(|| {
        let frame = ready(|| live.prepare_frame(&ids, None, false)(&mut presenter));
        let faces = ids.each_ref().map(|id| {
            let Some(face) = frame.displays.get(id) else {
                return String::new();
            };
            let shown: Value = serde_json::from_str(face.get()).unwrap();
            let root = &shown["card"]["root"];
            let part = root.as_u64().map_or_else(
                || root.to_string(),
                |part| frame.parts[&(part as u32)].get().to_owned(),
            );
            format!("{} {part}", shown["error"])
        });
        assert!(!faces[0].contains("took longer"), "{}", faces[0]);
        if frame.late { Err(faces) } else { Ok(faces) }
    });
    assert!(faces[0].contains(r#""text":"7""#), "{}", faces[0]);
    for (face, part) in [(&faces[1], "function picture"), (&faces[2], "face")] {
        let said = format!("This {part} took longer than 0.1 s");
        assert!(face.contains(&said), "{face}");
    }
}

#[test]
fn a_face_that_is_slow_now_and_then_never_stops() {
    let _turn = alone();
    let with = |n: i32| {
        let nodes = json!({
            "n":{"kind":"value","settings":{"n":n}},
            "view":{"kind":"view","inputs":{"n":"n.n"}}
        });
        graph(nodes)
    };
    let view = "let last = 0, stalls = 0;
        export default { inputs: { n: number() },
            display({ n }) { if (last !== n) [last, stalls] = [n, 2]; if (stalls) { stalls--; for (;;) Bun.sleepSync(1); } return gp.text(String(n)); } };";
    let mut live = live(100, &[("value", VALUE), ("view", view)], &with(0));
    let mut presenter = Presenter::default();
    let mut quickest = Duration::MAX;
    for n in 0..4 {
        let start = Instant::now();
        update(&mut live, &with(n));
        live.advance_to(ms(0), 1).unwrap();
        until(|| {
            let shown =
                live.prepare_preview(&["view".into()], None, false)(&mut presenter).unwrap();
            let face = shown.displays.get("view").ok_or("late")?;
            assert!(face["error"].is_null(), "{n}: {face}");
            face.to_string()
                .contains(&format!("\"{n}\""))
                .then_some(())
                .ok_or("old")
        });
        if n > 1 {
            quickest = quickest.min(start.elapsed());
        }
    }
    assert!(quickest < ms(1200), "{quickest:?}");
}

#[test]
fn a_face_that_ends_in_no_place_of_a_drag_is_seldom_tried() {
    let _turn = alone();
    let view = "let stops = 0;
        export default { settings: { n: setting(number(), 0) },
            display({ n }) { if (n) { stops++; for (;;) Bun.sleepSync(1); } return gp.text(`${stops} stops`); } };";
    let nodes = graph(json!({"view":{"kind":"view"}}));
    let mut live = live(100, &[("view", view)], &nodes);
    let mut presenter = Presenter::default();
    let ids = ["view".to_owned()];
    live.advance_to(ms(0), 1).unwrap();
    let frame = live.prepare_frame(&ids, None, false)(&mut presenter).unwrap();
    let mut drag = |n: u32| {
        let ahead = Ahead {
            begin: n == 1,
            steps: vec![(None, json!({"n": n % 9}))],
        };
        until(|| presenter.steer(frame.basis.only("view").unwrap(), &ahead, 0))
    };
    let start = Instant::now();
    for n in 1..9 {
        drag(n);
    }
    let stops = until(|| {
        let frame = drag(9);
        let shown = common::face(&frame, "view").to_string();
        let before = shown.split(" stops").next().unwrap();
        let digits = before.rsplit('"').next().unwrap();
        digits
            .parse()
            .ok()
            .filter(|stops: &u32| *stops > 0)
            .ok_or("late")
    });
    assert!(ms(100) * (2 * stops - 1) <= start.elapsed(), "{stops}");
}

#[test]
fn an_interrupted_tick_ends_like_one_where_nothing_was_slow() {
    let _turn = alone();
    let run = |on: bool| {
        let nodes = json!({
            "early":{"kind":"tally"},
            "early-late":{"kind":"later","inputs":{"n":"early.n"}},
            "slow":{"kind":"slow","settings":{"on":on},"inputs":{"n":"early.n"}},
            "reader":{"kind":"tally","inputs":{"image":"slow.image"}},
            "late":{"kind":"tally","inputs":{"n":"early-late.n"}},
            "late-late":{"kind":"later","inputs":{"n":"late.n"}}
        });
        let tally = "export default {
            inputs: { n: number(), image: texture() }, outputs: { n: number() },
            execute(given, last) { performance.now();
                const n = (last.n ?? 0) + (given.n ?? 0) + 1;
                if (given.image) try { given.image.data; } catch {}
                return { n }; } };";
        let later =
            "export default { inputs: { n: number() }, outputs: { n: number() },
            execute({ n: now }, { state: [next, n] = [null, null] }) { performance.now(); return { n, state: [now ?? 0, next] }; } };";
        let slow = "export default { settings: { on: setting(boolean(), true) }, inputs: { n: number() },
            outputs: { n: number(), image: texture() },
            execute({ n, on }) {
                if (on && n === 4) for (;;) Bun.sleepSync(1);
                return { n, image: { width: 1, height: 1, data: () => { if (on) for (;;) Bun.sleepSync(1); return new Uint8Array(4); } } };
            } };";
        let kinds = [("tally", tally), ("later", later), ("slow", slow)];
        let mut live = live(100, &kinds, &graph(nodes));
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
