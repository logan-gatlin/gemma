mod common;

use std::time::{Duration, Instant, SystemTime};

use common::library_node;
use gemma::{Engine, Graph, LiveGraph, Presenter, Values};
use serde_json::{Value, json};

fn graph(simulation_hz: u64, nodes: Value, wires: &[[&str; 4]]) -> Graph {
    let wires: Vec<_> = wires
        .iter()
        .map(|[a, b, c, d]| json!({"from":{"node":a,"port":b},"to":{"node":c,"port":d}}))
        .collect();
    serde_json::from_value(
        json!({"simulation_hz": simulation_hz, "nodes": nodes, "connections": wires}),
    )
    .unwrap()
}

fn editor() -> Engine {
    Engine::for_editor(include_str!("../src/prelude.js"), Duration::from_secs(2)).unwrap()
}

fn milliseconds(tick: u64, hz: u64) -> f64 {
    (tick * 1000) as f64 / hz as f64
}

fn reader(stateful: bool) -> String {
    format!(
        "export default {{
            stateful: {stateful},
            outputs: {{now: number(), again: number(), date: number()}},
            execute() {{
                const now = performance.now();
                if (!{stateful}) Bun.sleepSync(1);
                return {{now, again: performance.now(), date: Date.now()}};
            }},
        }}"
    )
}

#[tokio::test]
async fn a_time_between_two_ticks_reads_as_the_earlier_one_at_every_rate() {
    let mut engine = Engine::new().unwrap();
    engine.register("pure", reader(false)).await.unwrap();
    engine.register("stateful", reader(true)).await.unwrap();
    let nodes = json!([
        {"id":"a","kind":"pure"},{"id":"b","kind":"pure"},{"id":"c","kind":"stateful"}
    ]);
    for hz in [1, 3, 24, 60, 144, 1000, 1024, 44_100, 1_000_000] {
        let g = graph(hz, nodes.clone(), &[]);
        let mut plan = engine.compile(&g).unwrap();
        for tick in [0, 1, 39, 1001, 7] {
            let [start, next] = [tick, tick + 1].map(|t: u64| (t * 1_000_000_000).div_ceil(hz));
            for ns in [start, (start + next) / 2, next - 2] {
                let sample = plan.run_at(Duration::from_nanos(ns)).unwrap();
                for id in ["a", "b", "c"] {
                    let read = |port: &str| sample[id][port].as_f64().unwrap();
                    let expected = milliseconds(tick, hz);
                    assert_eq!(read("now"), expected, "{id} at {ns} ns and {hz} Hz");
                    assert_eq!(read("again"), expected, "{id} at {ns} ns and {hz} Hz");
                    assert_eq!(read("date"), expected.floor(), "{id} at {ns} ns, {hz} Hz");
                }
            }
        }
    }
}

#[tokio::test]
async fn one_millisecond_steps_never_show_a_fraction() {
    let mut engine = Engine::new().unwrap();
    engine.register("pure", reader(false)).await.unwrap();
    let g = graph(1000, json!([{"id":"n","kind":"pure"}]), &[]);
    let mut plan = engine.compile(&g).unwrap();
    for (ns, expected) in [
        (39_000_000, "39"),
        (39_400_000, "39"),
        (39_999_999, "39"),
        (40_000_000, "40"),
        (1_001_000_000, "1001"),
        (1_001_999_999, "1001"),
        (16_383_001_000_000, "16383001"),
    ] {
        let sample = plan.run_at(Duration::from_nanos(ns)).unwrap();
        for port in ["now", "again", "date"] {
            assert_eq!(sample["n"][port].to_string(), expected, "{port} at {ns} ns");
        }
    }
    drop(plan);
    engine
        .register(
            "watch",
            r#"export default {
        stateful:true, outputs:{ticks:number()},
        execute({tick}) {
            const now = performance.now();
            if (now !== tick || !Number.isInteger(now) || Date.now() !== tick) throw Error(tick + " reads " + now);
            return {ticks:tick};
        }
    }"#,
        )
        .await
        .unwrap();
    let g = graph(1000, json!([{"id":"n","kind":"watch"}]), &[]);
    let mut plan = engine.compile(&g).unwrap();
    let sample = plan.run_at(Duration::from_secs(20)).unwrap();
    assert_eq!(sample["n"]["ticks"], 20_000);
}

#[tokio::test]
async fn every_standard_clock_gives_the_time_of_the_same_tick() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "clocks",
            r#"
        import { hrtime, uptime } from "node:process";
        import { performance as hooks, PerformanceMark as Mark } from "node:perf_hooks";
        import { nanoseconds } from "bun";
        const utc = new Intl.DateTimeFormat("en", {
            timeZone:"UTC", minute:"2-digit", second:"2-digit", fractionalSecondDigits:3,
        });
        const { now } = performance;
        export default {
            outputs: { seen: string() },
            execute() {
                const { Now } = Temporal;
                performance.mark("start");
                return { seen: JSON.stringify({
                    exact: [
                        performance.now(), hooks.now(), now(), performance.timeOrigin + performance.now(),
                        performance.mark("a").startTime, new PerformanceMark("b").startTime,
                        new Mark("c").startTime, performance.measure("d").duration,
                        performance.measure("e", "start").startTime,
                    ],
                    whole: [
                        Date.now(), new Date().getTime(), +new Date, Number(new (new Date(0).constructor)()),
                        Reflect.construct(Date, []).getTime(), new (class extends Date {})().getTime(),
                        Now.instant().epochMilliseconds,
                    ],
                    nanoseconds: [
                        Bun.nanoseconds(), nanoseconds(), Number(process.hrtime.bigint()), Number(hrtime.bigint()),
                        Number(Now.instant().epochNanoseconds),
                        Number(Now.zonedDateTimeISO("UTC").epochNanoseconds),
                    ],
                    seconds: [process.uptime(), uptime()],
                    pairs: [process.hrtime(), hrtime(), process.hrtime([0, 999999999])],
                    text: [
                        new Date(Date()).getTime(), utc.format(), utc.formatToParts().map(p => p.value).join(""),
                        Now.plainDateTimeISO("UTC"), Now.plainDateISO("UTC"), Now.plainTimeISO("UTC"),
                    ],
                }) };
            },
        }"#,
        )
        .await
        .unwrap();
    let g = graph(60, json!([{"id":"n","kind":"clocks"}]), &[]);
    let mut plan = engine.compile(&g).unwrap();
    let sample = plan.run_at(Duration::from_millis(2090)).unwrap();
    let seen: Value = serde_json::from_str(sample["n"]["seen"].as_str().unwrap()).unwrap();
    let same = |key: &str, n: usize, expected: Value| {
        assert_eq!(seen[key], json!(vec![expected; n]), "{key}");
    };
    same("exact", 9, json!(125_000. / 60.));
    same("whole", 7, json!(2083));
    same("nanoseconds", 6, json!(2_083_333_333u64));
    same("seconds", 2, json!(125. / 60.));
    assert_eq!(
        seen["pairs"],
        json!([[2, 83_333_333], [2, 83_333_333], [1, 83_333_334]])
    );
    assert_eq!(
        seen["text"],
        json!([
            2000,
            "00:02.083",
            "00:02.083",
            "1970-01-01T00:00:02.083333333",
            "1970-01-01",
            "00:00:02.083333333"
        ])
    );
}

#[tokio::test]
async fn dates_with_arguments_and_the_other_tools_of_date_stay_as_they_were() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "dates",
            r#"
        class Deadline extends Date { left() { return this - new Date(); } }
        export default {
            outputs: { failed: string() },
            execute() {
                const checks = {
                    number: new Date(5).getTime() === 5,
                    text: new Date("2020-01-01T00:00:00Z").getTime() === 1577836800000,
                    fields: new Date(2020, 1, 3, 4, 5, 6, 7).getSeconds() === 6,
                    copy: new Date(new Date(7)).getTime() === 7,
                    undefined: Number.isNaN(new Date(undefined).getTime()),
                    null: new Date(null).getTime() === 0,
                    utc: Date.UTC(2020, 0) === 1577836800000,
                    parse: Date.parse("2020-01-01") === 1577836800000,
                    call: typeof Date(5) === "string" && Date(5) === new Date().toString(),
                    instance: new Date() instanceof Date && new Date(5).constructor === Date,
                    subclass: new Deadline(1500).left() === 500 && new Deadline() instanceof Deadline,
                    methods: Date.prototype.getTime.call(new Date(3)) === 3,
                    shape: Date.name === "Date" && Date.length === 7,
                    brand: Object.prototype.toString.call(new Date()) === "[object Date]",
                    clone: structuredClone(new Date()).getTime() === 1000,
                    format: new Intl.DateTimeFormat("en", {timeZone:"UTC", year:"numeric"}).format(new Date(2e12)) === "2033",
                    mark: performance.mark("m", {startTime:3}).startTime === 3,
                    measure: performance.measure("n", {start:3, end:10}).duration === 7,
                    span: performance.measure("o", {start:3, duration:5}).duration === 5,
                };
                return { failed: Object.keys(checks).filter(name => !checks[name]).join() };
            },
        }"#,
        )
        .await
        .unwrap();
    let g = graph(1000, json!([{"id":"n","kind":"dates"}]), &[]);
    let mut plan = engine.compile(&g).unwrap();
    let sample = plan.run_at(Duration::from_secs(1)).unwrap();
    assert_eq!(sample["n"]["failed"], "");
}

#[tokio::test]
async fn a_node_runs_at_every_tick_only_while_it_reads_the_clock() {
    let mut engine = Engine::new().unwrap();
    engine
        .register("boolean", library_node("boolean"))
        .await
        .unwrap();
    engine
        .register(
            "sometimes",
            r#"let calls = 0;
        export default {
            inputs: {on: boolean()}, outputs: {now: number(), calls: number()},
            execute: ({inputs}) => ({now: inputs.on ? performance.now() : -1, calls: ++calls}),
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "after",
            r#"let calls = 0;
        export default {
            inputs: {x: number()}, outputs: {x: number(), calls: number()},
            execute: ({inputs}) => ({x: inputs.x, calls: ++calls}),
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "still",
            r#"let calls = 0;
        export default {outputs: {calls: number()}, execute: () => ({calls: ++calls})}"#,
        )
        .await
        .unwrap();
    let mut g = graph(
        1000,
        json!([
            {"id":"lever","kind":"boolean"},{"id":"n","kind":"sometimes"},
            {"id":"after","kind":"after"},{"id":"still","kind":"still"}
        ]),
        &[["lever", "value", "n", "on"], ["n", "now", "after", "x"]],
    );
    let ids = ["n", "after", "still"].map(str::to_owned);
    let mut live = engine.live(&g).unwrap();
    let run = |live: &mut LiveGraph, g: &Graph, ms: u64| {
        live.update(g).unwrap();
        let progress = live.advance_to(Duration::from_millis(ms), 1000).unwrap();
        assert!(progress.reached);
        live.refresh_at(&ids, Duration::from_millis(ms)).unwrap();
        let seen = |id: &str, port: &str| live.results()[id][port].as_i64().unwrap();
        (
            seen("n", "now"),
            [
                seen("n", "calls"),
                seen("after", "calls"),
                seen("still", "calls"),
            ],
            progress.next.is_some(),
        )
    };
    assert_eq!(run(&mut live, &g, 10), (-1, [1, 1, 1], false));
    assert_eq!(run(&mut live, &g, 20), (-1, [1, 1, 1], false));
    g.nodes[0].config.insert("value".into(), json!(true));
    let (now, calls, awake) = run(&mut live, &g, 40);
    assert_eq!((now, awake), (40, true));
    assert_eq!(calls, [21, 21, 1]);
    g.nodes[0].config.insert("value".into(), json!(false));
    assert_eq!(run(&mut live, &g, 50), (-1, [22, 22, 1], false));
    assert_eq!(run(&mut live, &g, 90), (-1, [22, 22, 1], false));
    g.nodes[0].config.insert("value".into(), json!(true));
    assert_eq!(run(&mut live, &g, 91), (91, [23, 23, 1], true));
}

#[tokio::test]
async fn a_node_that_failed_after_it_read_the_clock_runs_again_at_the_next_tick() {
    let mut engine = editor();
    engine
        .register(
            "source",
            r#"export default {
        outputs: {now: number()},
        execute() {
            const now = performance.now();
            if (now === 3) throw Error("not at three");
            return {now};
        },
    }"#,
        )
        .await
        .unwrap();
    let g = graph(1000, json!([{"id":"n","kind":"source"}]), &[]);
    let mut live = engine.live(&g).unwrap();
    let ids = ["n".to_owned()];
    for ms in 0..6 {
        live.refresh_at(&ids, Duration::from_millis(ms)).unwrap();
        assert_eq!(live.errors().contains_key("n"), ms == 3);
        let expected = if ms == 3 { Value::Null } else { json!(ms) };
        assert_eq!(live.results()["n"]["now"], expected);
    }
}

const FACE: &str = r#"export default {
    display: () => [ui.text(performance.now() + " " + Date.now() + " " + performance.now())],
}"#;

#[tokio::test]
async fn displays_show_the_tick_of_the_values_wherever_the_cursor_is() {
    let mut engine = editor();
    engine.register("face", FACE).await.unwrap();
    engine
        .register("clock", library_node("clock"))
        .await
        .unwrap();
    let ids = ["n".to_owned()];
    for (hz, text) in [
        (60, "33.333333333333336 33 33.333333333333336"),
        (1000, "39 39 39"),
    ] {
        let nodes = json!([{"id":"n","kind":"face"},{"id":"run","kind":"clock"}]);
        let mut live = engine.live(&graph(hz, nodes, &[])).unwrap();
        let mut presenter = Presenter::default();
        let shown = |display: &Value| display["widgets"][0]["text"].as_str().unwrap().to_owned();
        assert_eq!(shown(&live.displays(&ids).unwrap()["n"]), "0 0 0");
        let frame = live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
        assert_eq!(shown(&frame.displays["n"]), "0 0 0");
        live.advance_to(Duration::from_nanos(39_999_999), 100)
            .unwrap();
        assert_eq!(shown(&live.displays(&ids).unwrap()["n"]), text);
        assert_eq!(shown(&live.render(&ids).unwrap().displays["n"]), text);
        assert_eq!(
            shown(&live.present(&ids, None).unwrap().displays["n"]),
            text
        );
        for cursor in [None, Some(0), Some(39_400), Some(49_900), Some(3_000_100)] {
            let cursor = cursor.map(Duration::from_micros);
            let frame = live.prepare_preview_at(&ids, None, false, cursor)(&mut presenter).unwrap();
            assert_eq!(shown(&frame.displays["n"]), text, "{cursor:?}");
        }
        engine = editor();
        engine.register("face", FACE).await.unwrap();
        engine
            .register("clock", library_node("clock"))
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn traces_scroll_in_whole_ticks() {
    let mut engine = editor();
    for kind in ["boolean", "rising-edge"] {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let mut g = graph(
        10,
        json!([{"id":"lever","kind":"boolean"},{"id":"n","kind":"rising-edge"}]),
        &[["lever", "value", "n", "value"]],
    );
    let mut live = engine.live(&g).unwrap();
    live.advance_to(Duration::from_secs(1), 100).unwrap();
    g.nodes[0].config.insert("value".into(), json!(true));
    live.update(&g).unwrap();
    live.advance_to(Duration::from_secs(2), 100).unwrap();
    let mut presenter = Presenter::default();
    let mut drawn = |ms| {
        let cursor = Some(Duration::from_millis(ms));
        let frame = live.prepare_preview_at(&["n".into()], None, false, cursor);
        frame(&mut presenter).unwrap().displays["n"].to_string()
    };
    let at = drawn(2300);
    assert_eq!(drawn(2399), at);
    assert_ne!(drawn(2400), at);
}

#[tokio::test]
async fn a_display_that_reads_the_clock_keeps_a_static_graph_awake() {
    let mut engine = editor();
    engine.register("face", FACE).await.unwrap();
    engine
        .register("number", library_node("number"))
        .await
        .unwrap();
    let mut g = graph(
        1000,
        json!([{"id":"n","kind":"number"},{"id":"face","kind":"face"}]),
        &[],
    );
    let mut live = engine.live(&g).unwrap();
    let mut presenter = Presenter::default();
    let mut draw = |live: &mut LiveGraph, ids: &[&str]| {
        let ids: Vec<_> = ids.iter().map(|id| id.to_string()).collect();
        let frame = live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
        let face = frame.displays.get("face");
        let text = face.map(|face| face["widgets"][0]["text"].as_str().unwrap().to_owned());
        (text, live.shows_clock())
    };
    let next = |live: &mut LiveGraph, ms| {
        let progress = live.advance_to(Duration::from_millis(ms), 100).unwrap();
        assert!(progress.reached);
        progress.next
    };
    assert_eq!(next(&mut live, 5), None);
    assert_eq!(draw(&mut live, &["n"]), (None, false));
    assert_eq!(next(&mut live, 6), None);
    assert_eq!(
        draw(&mut live, &["n", "face"]),
        (Some("6 6 6".into()), true)
    );
    assert_eq!(next(&mut live, 7), Some(0.008));
    assert_eq!(draw(&mut live, &["face"]), (Some("7 7 7".into()), true));
    assert_eq!(draw(&mut live, &["n"]), (None, true));
    assert_eq!(next(&mut live, 8), Some(0.009));
    let slice = Duration::from_millis(100);
    let played = live.play_to(Duration::from_millis(9), slice).unwrap();
    assert_eq!(played.next, Some(0.01));
    assert_eq!(draw(&mut live, &["face"]), (Some("9 9 9".into()), true));
    g.nodes.pop();
    live.update(&g).unwrap();
    assert_eq!(draw(&mut live, &["n"]), (None, false));
    assert_eq!(next(&mut live, 10), None);
}

async fn oscillators(engine: &mut Engine) {
    engine
        .register(
            "phase",
            r#"export default {
        stateful: true, config: {rate: 1}, outputs: {phase: number(), last: number()},
        execute({config, previous}) {
            const now = performance.now(), {phase = 0, last = 0} = previous?.outputs ?? {};
            return {phase: phase + (now - last) * config.rate, last: now};
        },
    }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "wave",
            "export default {
        config: {scale: 1}, outputs: {value: number(), at: number()},
        execute: ({config}) => ({value: Math.sin(Date.now()) * config.scale, at: performance.now()}),
    }",
        )
        .await
        .unwrap();
}

fn read(live: &mut LiveGraph, at: Duration) -> [Values; 2] {
    let ids = ["phase", "wave"].map(str::to_owned);
    live.refresh_at(&ids, at).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    ids.map(|id| live.results()[&id].clone())
}

#[tokio::test]
async fn steps_pauses_batches_and_replays_reach_the_same_values() {
    for hz in [60, 1000] {
        let mut engine = Engine::new().unwrap();
        oscillators(&mut engine).await;
        let mut g = graph(
            hz,
            json!([{"id":"phase","kind":"phase"},{"id":"wave","kind":"wave"}]),
            &[],
        );
        let at = |tick: u64| Duration::from_secs_f64(tick as f64 / hz as f64);
        let mut live = engine.live(&g).unwrap();
        let mut play = |live: &mut LiveGraph, run: &dyn Fn(&mut LiveGraph, u64)| {
            g.nodes[0].config.insert("rate".into(), json!(1));
            live.update(&g).unwrap();
            live.reset().unwrap();
            run(live, 19);
            let early = read(live, at(19));
            g.nodes[0].config.insert("rate".into(), json!(3));
            live.update(&g).unwrap();
            run(live, 50);
            (early, read(live, at(50)))
        };
        let stepped = play(&mut live, &|live, end| {
            while live.step().unwrap().tick != Some(end) {}
        });
        let end = Some(milliseconds(50, hz));
        assert_eq!(stepped.1[0]["last"].as_f64(), end);
        assert_eq!(stepped.1[1]["at"].as_f64(), end);
        let batched = play(&mut live, &|live, end| {
            assert!(live.advance_to(at(end), 1000).unwrap().reached);
        });
        assert_eq!(batched, stepped, "one batch at {hz} Hz");
        let paused = play(&mut live, &|live, end| {
            for tick in [end - 9, end - 4, end] {
                let slice = Duration::from_millis(500);
                while !live.play_to(at(tick), slice).unwrap().reached {}
                let before = read(live, at(tick));
                std::thread::sleep(Duration::from_millis(5));
                assert_eq!(read(live, at(tick)), before);
            }
        });
        assert_eq!(paused, stepped, "with pauses at {hz} Hz");
    }
}

#[tokio::test]
async fn seeking_in_any_order_gives_what_playback_gave() {
    let mut engine = Engine::new().unwrap();
    oscillators(&mut engine).await;
    for hz in [50, 60, 1000, 48_000] {
        let g = graph(
            hz,
            json!([{"id":"phase","kind":"phase"},{"id":"wave","kind":"wave"}]),
            &[],
        );
        let mut plan = engine.compile(&g).unwrap();
        let played: Vec<_> = (0..=40).map(|_| plan.run().unwrap()).collect();
        for tick in [40, 3, 17, 0, 39, 40, 1] {
            let ns = ((tick as u64 + 1) * 1_000_000_000).div_ceil(hz) - 2;
            let sample = plan.run_at(Duration::from_nanos(ns)).unwrap();
            assert_eq!(sample, played[tick], "tick {tick} at {hz} Hz");
        }
    }
}

#[tokio::test]
async fn modules_and_declarations_stand_at_the_start_of_the_simulation() {
    let mut engine = Engine::new().unwrap();
    let source = r#"
        const born = [performance.now(), Date.now(), Bun.nanoseconds()];
        const declared = [];
        const look = () => { declared.push(performance.now(), Date.now()); return {seen: string()}; };
        export default {
            outputs: look,
            execute: () => ({seen: [...new Set([...born, ...declared])].join() + "/" + performance.now()}),
        }"#;
    engine.register("first", source).await.unwrap();
    let mut g = graph(1000, json!([{"id":"n","kind":"first"}]), &[]);
    let mut live = engine.live(&g).unwrap();
    let ids = ["n".to_owned()];
    live.refresh_at(&ids, Duration::from_millis(500)).unwrap();
    assert_eq!(live.results()["n"]["seen"], "0/500");
    live.register("second", source).await.unwrap();
    g.nodes[0].kind = "second".into();
    live.update(&g).unwrap();
    live.refresh_at(&ids, Duration::from_millis(501)).unwrap();
    assert_eq!(live.results()["n"]["seen"], "0/501");
}

#[tokio::test]
async fn a_live_connection_keeps_the_real_clocks_and_no_other_node_sees_them() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "device",
            r#"
        const clocks = () => [Date.now(), new Date().getTime(), performance.timeOrigin + performance.now()];
        export default {
            inputs: {n: number()},
            outputs: {connected: any(), later: any(), waited: number(), received: any(), at: number()},
            connect({emit}) {
                const start = performance.now(), connected = clocks();
                const none = {connected, later: null, waited: null, received: null, at: null};
                setTimeout(() => emit({...none, later: clocks(), waited: performance.now() - start}), 20);
                return async ({time}) => {
                    await Bun.sleep(1);
                    emit({...none, received: clocks(), at: time});
                };
            },
        }"#,
        )
        .await
        .unwrap();
    engine.register("reader", reader(false)).await.unwrap();
    let g = graph(
        1000,
        json!([{"id":"device","kind":"device"},{"id":"n","kind":"reader"}]),
        &[["n", "now", "device", "n"]],
    );
    let now = || {
        let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        since.unwrap().as_secs_f64() * 1000.
    };
    let (began, limit) = (now(), Instant::now() + Duration::from_secs(10));
    let mut live = engine.live(&g).unwrap();
    let ids = ["device", "n"].map(str::to_owned);
    let mut seen = Values::new();
    for tick in 0.. {
        assert!(Instant::now() < limit, "{seen:?}");
        live.advance_to(Duration::from_millis(tick), 1).unwrap();
        let values = live.present(&ids, None).unwrap();
        assert!(values.errors.is_empty(), "{:?}", values.errors);
        live.refresh_at(&ids[1..], Duration::from_millis(tick))
            .unwrap();
        assert_eq!(live.results()["n"]["now"], tick);
        assert_eq!(live.results()["n"]["date"], tick);
        live.refresh_at(&ids, Duration::from_millis(tick)).unwrap();
        for (port, value) in &live.results()["device"] {
            if !value.is_null() {
                seen.insert(port.clone(), value.clone());
            }
        }
        if seen.len() == 5 {
            break;
        }
    }
    let ended = now();
    for port in ["connected", "later", "received"] {
        for clock in seen[port].as_array().unwrap() {
            let real = began - 1000. ..=ended + 1000.;
            assert!(real.contains(&clock.as_f64().unwrap()), "{port}: {clock}");
        }
    }
    assert!(seen["waited"].as_f64().unwrap() >= 19., "{seen:?}");
    let at = seen["at"].as_f64().unwrap() * 1000.;
    assert!(at < 10_000. && (at - at.round()).abs() < 1e-9, "{at}");
}

#[tokio::test]
async fn the_watchdog_and_the_stopwatch_of_the_console_measure_real_time() {
    let budget = Duration::from_millis(500);
    let mut engine = Engine::for_editor(include_str!("../src/prelude.js"), budget).unwrap();
    engine
        .register(
            "waits",
            r#"export default {
        outputs: {now: number()},
        execute() { while (performance.now() < 50); return {now: performance.now()}; },
    }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "times",
            r#"export default {
        outputs: {report: string()},
        execute() {
            const { write } = process.stderr;
            let report = "";
            process.stderr.write = text => { report += text; return true; };
            console.time("work");
            Bun.sleepSync(20);
            console.timeEnd("work");
            process.stderr.write = write;
            return {report};
        },
    }"#,
        )
        .await
        .unwrap();
    let g = graph(
        1000,
        json!([{"id":"waits","kind":"waits"},{"id":"times","kind":"times"}]),
        &[],
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["waits", "times"].map(str::to_owned);
    let start = Instant::now();
    live.refresh_at(&ids, Duration::ZERO).unwrap();
    assert!(start.elapsed() < Duration::from_secs(5));
    let error = &live.errors()["waits"];
    assert!(
        error.starts_with("waits.execute timed out after 0.5 s."),
        "{error}"
    );
    let report = live.results()["times"]["report"].as_str().unwrap();
    let time: String = report
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let time: f64 = time.parse().unwrap();
    assert!(time >= 20., "{report}");
}

#[tokio::test]
async fn what_older_nodes_used_says_what_to_use_instead() {
    let mut engine = editor();
    let clock = "Call performance.now() for the simulation time in milliseconds";
    let fields = "outputs:{v:number()}";
    for (kind, source, hint) in [
        (
            "flag",
            format!("export default {{timeDependent:true, {fields}}}"),
            clock,
        ),
        (
            "import",
            format!(
                "import {{global, input, number}} from '@gemma/core';
                export default {{inputs:{{t:input(number(), global('Time'))}}, {fields}}}"
            ),
            clock,
        ),
        (
            "free",
            format!("export default {{inputs:{{t:input(number(), global('Time', 5))}}, {fields}}}"),
            clock,
        ),
        (
            "other",
            format!("export default {{inputs:{{t:gobal('Time')}}, {fields}}}"),
            "gobal",
        ),
    ] {
        let error = engine.register(kind, source).await.unwrap_err().to_string();
        assert!(error.contains(hint), "{kind}: {error}");
        assert_eq!(error.contains(clock), hint == clock, "{kind}: {error}");
    }
    for (kind, source, hint) in [
        (
            "pure",
            format!("export default {{{fields}, execute:({{time}})=>({{v:time}})}}"),
            clock,
        ),
        (
            "stateful",
            format!("export default {{stateful:true, {fields}, execute:c=>({{v:c.time}})}}"),
            clock,
        ),
        (
            "names",
            format!("export default {{stateful:true, {fields}, execute:c=>({{v:c.globals.x}})}}"),
            "Connect a cable for the value",
        ),
    ] {
        engine.register(kind, source).await.unwrap();
        let g = graph(1000, json!([{"id":"n","kind":kind}]), &[]);
        let error = engine.compile(&g).unwrap().run().unwrap_err().to_string();
        assert!(error.contains(hint), "{kind}: {error}");
    }
    let source = format!(
        "export default {{{fields}, execute(context) {{
            const copy = {{...context}};
            if ('time' in copy || Object.keys(context).includes('globals')) throw Error('listed');
            return {{v:Object.keys(copy).length}};
        }}}}"
    );
    engine.register("copy", source).await.unwrap();
    let g = graph(1000, json!([{"id":"n","kind":"copy"}]), &[]);
    assert!(engine.compile(&g).unwrap().run().unwrap()["n"]["v"].as_u64() > Some(0));
}
