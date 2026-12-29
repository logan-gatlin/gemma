use crate::shown::look;
use std::time::{Duration, SystemTime};

use crate::common::library_node;
use gemma::{Engine, Graph, LiveGraph, Presenter, Values};
use serde_json::{Value, json};

fn graph(hz: u64, nodes: Value) -> Graph {
    Graph {
        ticks: hz as u32,
        ..crate::common::graph(nodes)
    }
}

fn editor() -> Engine {
    Engine::for_editor(include_str!("../src/prelude.ts"), Duration::from_secs(2)).unwrap()
}

fn milliseconds(tick: u64, hz: u64) -> f64 {
    (tick * 1000) as f64 / hz as f64
}

fn reader(ticking: bool) -> String {
    format!(
        "export default {{
            outputs: {{now: number(), again: number()}},
            execute() {{
                const now = performance.now();
                if (!{ticking}) Bun.sleepSync(1);
                return {{now, again: performance.now()}};
            }},
        }}"
    )
}

#[tokio::test]
async fn a_film_clock_reaches_a_cue_on_its_exact_picture() {
    let mut engine = Engine::new().unwrap();
    engine
        .register("clock", library_node("clock"))
        .await
        .unwrap();
    let graph = graph(10, json!({"clock":{"kind":"clock"}}));
    for (rate, frame, cue) in [
        (gemma::FrameRate(24_000, 1001), 168, 7.007),
        (gemma::FrameRate(30_000, 1001), 13, 13013. / 30_000.),
        (gemma::FrameRate(24, 1), 13, 13. / 24.),
    ] {
        let mut film = engine.compile_at(&graph, rate).unwrap();
        let mut now = |frame| {
            film.run_frame(frame, rate).unwrap()["clock"]["elapsed"]
                .as_f64()
                .unwrap()
        };
        assert!(now(frame - 1) < cue);
        assert_eq!(now(frame), cue);
    }
}

#[tokio::test]
async fn a_time_between_two_ticks_reads_as_the_earlier_one_at_every_rate() {
    let mut engine = Engine::new().unwrap();
    engine.register("pure", reader(false)).await.unwrap();
    engine.register("ticking", reader(true)).await.unwrap();
    let nodes = json!({"a":{"kind":"pure"},"b":{"kind":"pure"},"c":{"kind":"ticking"}});
    for hz in [1, 3, 24, 60, 144, 1000, 1024, 44_100, 1_000_000] {
        let g = graph(hz, nodes.clone());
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
                }
            }
        }
    }
}

#[tokio::test]
async fn one_millisecond_steps_never_show_a_fraction() {
    let mut engine = Engine::new().unwrap();
    engine.register("pure", reader(false)).await.unwrap();
    let g = graph(1000, json!({"n":{"kind":"pure"}}));
    let mut plan = engine.compile(&g).unwrap();
    for (ns, expected) in [
        (39_000_000, "39"),
        (39_400_000, "39"),
        (39_999_999, "39"),
        (40_000_000, "40"),
        (1_001_000_000, "1001"),
        (1_001_999_999, "1001"),
        (4_100_000_000, "4100"),
    ] {
        let sample = plan.run_at(Duration::from_nanos(ns)).unwrap();
        for port in ["now", "again"] {
            assert_eq!(sample["n"][port].to_string(), expected, "{port} at {ns} ns");
        }
    }
    drop(plan);
    engine
        .register(
            "watch",
            r#"export default {
        outputs:{ticks:number()},
        execute() {
            const now = performance.now();
            if (now !== performance.now() || !Number.isInteger(now)) throw Error(performance.now() + " reads " + now);
            return {ticks:performance.now()};
        }
    }"#,
        )
        .await
        .unwrap();
    let g = graph(1000, json!({"n":{"kind":"watch"}}));
    let mut plan = engine.compile(&g).unwrap();
    let sample = plan.run_at(Duration::from_secs(20)).unwrap();
    assert_eq!(sample["n"]["ticks"], 20_000);
}

#[tokio::test]
async fn dates_follow_the_wall_across_seeks_and_when_live() {
    let mut engine = Engine::new().unwrap();
    engine
        .register(
            "clocks",
            r#"
        import { performance as hooks } from "node:perf_hooks";
        const { now } = performance;
        export default {
            outputs: { ticks: array(number()), dates: array(number()), lasts: number() },
            execute: () => ({
                ticks: [performance.now(), hooks.now(), now()], lasts: delta(),
                dates: [Date.now(), +new Date(), new Date(Date()).getTime() + 999],
            }),
        }"#,
        )
        .await
        .unwrap();
    let g = graph(60, json!({"n":{"kind":"clocks"}}));
    let wall = || {
        let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        since.unwrap().as_millis() as u64
    };
    let before = wall();
    let mut plan = engine.compile(&g).unwrap();
    let mut seen = |ms| plan.run_at(Duration::from_millis(ms)).unwrap()["n"].clone();
    let check_dates = |dates: &Value| {
        let after = wall();
        for (i, date) in dates.as_array().unwrap().iter().enumerate() {
            let rounding = if i == 2 { 999 } else { 0 };
            assert!((before..=after + rounding).contains(&date.as_u64().unwrap()));
        }
    };
    for (ms, tick) in [(0, 0), (2090, 125), (1000, 60), (60_000, 3600), (2090, 125)] {
        let sample = seen(ms);
        for ticks in sample["ticks"].as_array().unwrap() {
            assert_eq!(ticks.as_f64().unwrap(), milliseconds(tick, 60));
        }
        assert_eq!(sample["lasts"], 1. / 60.);
        check_dates(&sample["dates"]);
    }
    drop(plan);
    let mut live = engine.live(&g).unwrap();
    live.rehearse_to(Duration::from_secs(1), None).unwrap();
    live.refresh(&["n".into()]).unwrap();
    check_dates(&live.results()["n"]["dates"]);
    live.refresh_at(&["n".into()], Duration::from_secs(60))
        .unwrap();
    check_dates(&live.results()["n"]["dates"]);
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
                    call: typeof Date(5) === "string" && Math.abs(+new Date(Date(5)) - Date.now()) < 2000,
                    instance: new Date() instanceof Date && new Date(5).constructor === Date,
                    subclass: new Deadline(Date.now() + 1e6).left() > 9e5 && new Deadline() instanceof Deadline,
                    methods: Date.prototype.getTime.call(new Date(3)) === 3,
                    shape: Date.name === "Date" && Date.length === 7,
                    brand: Object.prototype.toString.call(new Date()) === "[object Date]",
                    clone: structuredClone(new Date(1000)).getTime() === 1000,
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
    let g = graph(1000, json!({"n":{"kind":"dates"}}));
    let mut plan = engine.compile(&g).unwrap();
    let sample = plan.run_at(Duration::from_secs(1)).unwrap();
    assert_eq!(sample["n"]["failed"], "");
}

#[tokio::test]
async fn a_node_runs_at_every_tick_only_while_it_reads_the_clock() {
    let mut engine = Engine::new().unwrap();
    engine
        .register("fixed", library_node("fixed"))
        .await
        .unwrap();
    engine
        .register(
            "sometimes",
            r#"let calls = 0;
        export default {
            inputs: { on: boolean() }, outputs: {now: number(), calls: number()},
            execute: ({ on }) => ({now: on ? performance.now() : -1, calls: ++calls}),
        }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "after",
            r#"let calls = 0;
        export default {
            inputs: { x: number() }, outputs: {x: number(), calls: number()},
            execute: ({ x }) => ({x: x, calls: ++calls}),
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
        json!({
            "lever":{"kind":"fixed","settings":{"value":false}},
            "n":{"kind":"sometimes","inputs":{"on":"lever.value"}},
            "after":{"kind":"after","inputs":{"x":"n.now"}},
            "still":{"kind":"still"}
        }),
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
    let g = graph(1000, json!({"n":{"kind":"source"}}));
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
    display: () => gp.text(performance.now() + " " + performance.now()),
}"#;

#[tokio::test]
async fn displays_show_the_tick_of_the_values_wherever_the_cursor_is() {
    let mut engine = editor();
    engine.register("face", FACE).await.unwrap();
    engine.register("now", library_node("now")).await.unwrap();
    let ids = ["n".to_owned()];
    for (hz, text) in [
        (60, "33.333333333333336 33.333333333333336"),
        (1000, "39 39"),
    ] {
        let nodes = json!({"n":{"kind":"face"},"run":{"kind":"now"}});
        let mut live = engine.live(&graph(hz, nodes)).unwrap();
        let mut presenter = Presenter::default();
        let shown = |display: &Value| display["card"]["root"]["text"].as_str().unwrap().to_owned();
        assert_eq!(shown(&look(&mut live, &ids, None).displays["n"]), "0 0");
        let frame = live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
        assert_eq!(shown(&frame.displays["n"]), "0 0");
        live.advance_to(Duration::from_nanos(39_999_999), 100)
            .unwrap();
        assert_eq!(shown(&look(&mut live, &ids, None).displays["n"]), text);
        assert_eq!(shown(&look(&mut live, &ids, None).displays["n"]), text);
        assert_eq!(shown(&look(&mut live, &ids, None).displays["n"]), text);
        engine = editor();
        engine.register("face", FACE).await.unwrap();
        engine.register("now", library_node("now")).await.unwrap();
    }
}

#[tokio::test]
async fn reading_the_clock_does_not_schedule_another_async_call() {
    for now in ["Date.now()", "performance.now()", "delta()"] {
        let mut engine = editor();
        let source = format!(
            "let calls = 0;
            export default {{
                outputs: {{ n: number() }},
                async execute() {{
                    await Promise.resolve();
                    {now};
                    return {{ n: ++calls }};
                }}
            }}"
        );
        engine.register("time", source).await.unwrap();
        let ids = ["n".into()];
        let mut live = engine
            .live(&graph(1000, json!({"n":{"kind":"time"}})))
            .unwrap();
        for tick in 0..3 {
            assert!(live.step().unwrap().next.is_none());
            live.refresh_at(&ids, Duration::from_millis(tick)).unwrap();
            assert_eq!(live.results()["n"]["n"], 1, "{now}");
        }
    }
}

#[tokio::test]
async fn live_deadlines_keep_their_grid_until_a_whole_period_is_missed() {
    let source = r#"export default {
        outputs: { now: number(), dt: number() },
        execute() { return { now: performance.now(), dt: delta() }; }
    }"#;
    for nodes in [
        json!({"t":{"kind":"time"}}),
        json!({"g":{"independent":true,"nodes":{"t":{"kind":"time"}}}}),
    ] {
        let mut engine = editor();
        engine.register("time", source).await.unwrap();
        let mut live = engine.live(&graph(100, nodes)).unwrap();
        let mut previous = 0;
        for (start, next) in [
            (0, 10000),
            (10300, 20000),
            (20600, 30000),
            (40000, 50000),
            (50200, 60000),
            (84300, 94300),
            (94700, 104300),
        ] {
            let time = Duration::from_micros(start);
            let progress = live.play_to(time).unwrap();
            assert_eq!(progress.steps, 1);
            assert_eq!(
                Duration::from_secs_f64(progress.next.unwrap()),
                Duration::from_micros(next)
            );
            live.refresh_at(&["t".into()], time).unwrap();
            let sample = &live.results()["t"];
            assert!((sample["now"].as_f64().unwrap() - start as f64 / 1000.).abs() < 1e-9);
            assert!(
                (sample["dt"].as_f64().unwrap() - (start - previous) as f64 / 1e6).abs() < 1e-9
            );
            previous = start;
        }
    }
}

#[tokio::test]
async fn a_worker_and_its_face_share_the_elapsed_time_of_each_live_tick() {
    let mut engine = editor();
    let source = r#"const read = () => performance.now() + " " + delta();
        export default {
            outputs: { before: string(), after: string() },
            async *execute() {
                for (;;) {
                    const before = read();
                    await Bun.sleep(5);
                    yield { before, after: read() };
                }
            },
            display: () => gp.text(read()),
        }"#;
    engine.register("span", source).await.unwrap();
    let ids = ["s".to_owned()];
    let at = Duration::from_millis(500);
    let mut live = engine
        .live(&graph(1000, json!({"s":{"kind":"span"}})))
        .unwrap();
    for (i, (time, expected)) in [
        (Duration::ZERO, "0 0"),
        (at, "500 0.5"),
        (Duration::from_millis(507), "507 0.007"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut progress = live.play_to(time).unwrap();
        while progress.pending {
            assert!(live.settle(Duration::from_secs(5)).unwrap());
            progress = live.play_to(time + Duration::from_secs(2)).unwrap();
        }
        assert_eq!((progress.tick, progress.steps), (Some(i as u64), 1));
        let face = look(&mut live, &ids, None);
        assert_eq!(face.displays["s"]["card"]["root"]["text"], expected);
        live.refresh_at(&ids, time).unwrap();
        assert_eq!(live.results()["s"]["before"], expected);
        assert_eq!(live.results()["s"]["after"], expected);
    }
}

#[tokio::test]
async fn a_display_that_reads_the_clock_keeps_a_static_graph_awake() {
    let mut engine = editor();
    engine.register("face", FACE).await.unwrap();
    engine
        .register("fixed", library_node("fixed"))
        .await
        .unwrap();
    let mut g = graph(1000, json!({"n":{"kind":"fixed"},"face":{"kind":"face"}}));
    let mut live = engine.live(&g).unwrap();
    let mut presenter = Presenter::default();
    let mut draw = |live: &mut LiveGraph, ids: &[&str]| {
        let ids: Vec<_> = ids.iter().map(|id| id.to_string()).collect();
        let frame = live.prepare_preview(&ids, None, false)(&mut presenter).unwrap();
        let face = frame.displays.get("face");
        let text = face.map(|face| face["card"]["root"]["text"].as_str().unwrap().to_owned());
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
    assert_eq!(draw(&mut live, &["n", "face"]), (Some("6 6".into()), true));
    assert_eq!(next(&mut live, 7), Some(0.008));
    assert_eq!(draw(&mut live, &["face"]), (Some("7 7".into()), true));
    assert_eq!(draw(&mut live, &["n"]), (None, false));
    assert_eq!(next(&mut live, 8), None);
    assert_eq!(draw(&mut live, &["n", "face"]), (Some("8 8".into()), true));
    let played = live.play_to(Duration::from_millis(9)).unwrap();
    assert_eq!(played.next, Some(0.01));
    assert_eq!(draw(&mut live, &["face"]), (Some("9 9".into()), true));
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
        settings: { rate: setting(number(), 1) }, outputs: {phase: number(), last: number()},
        execute({rate}, {phase = 0, last = 0}) {
            const now = performance.now();
            return {phase: phase + (now - last) * rate, last: now};
        },
    }"#,
        )
        .await
        .unwrap();
    engine
        .register(
            "wave",
            "export default {
        settings: { scale: setting(number(), 1) }, outputs: {value: number(), at: number()},
        execute: ({ scale }) => ({value: Math.sin(performance.now()) * scale, at: performance.now()}),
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
        let mut g = graph(hz, json!({"phase":{"kind":"phase"},"wave":{"kind":"wave"}}));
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
                while !live.advance_to(at(tick), 5).unwrap().reached {}
                let before = read(live, at(tick));
                crate::patience::pause(5);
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
        let g = graph(hz, json!({"phase":{"kind":"phase"},"wave":{"kind":"wave"}}));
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
        const born = [performance.now()];
        const declared = [];
        const look = () => { declared.push(performance.now()); return {seen: string()}; };
        export default {
            outputs: look,
            execute: () => ({seen: [...new Set([...born, ...declared])].join() + "/" + performance.now()}),
        }"#;
    engine.register("first", source).await.unwrap();
    let mut g = graph(1000, json!({"n":{"kind":"first"}}));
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
async fn the_watchdog_and_the_stopwatch_of_the_console_measure_real_time() {
    let budget = Duration::from_millis(200);
    let mut engine = Engine::for_editor(include_str!("../src/prelude.ts"), budget).unwrap();
    engine
        .register(
            "waits",
            r#"export default {
        outputs: {now: number()},
        execute() { while (performance.now() < 50) Bun.sleepSync(1); return {now: performance.now()}; },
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
        json!({"waits":{"kind":"waits"},"times":{"kind":"times"}}),
    );
    let mut live = engine.live(&g).unwrap();
    let ids = ["waits", "times"].map(str::to_owned);
    live.refresh_at(&ids, Duration::ZERO).unwrap();
    let error = &live.errors()["waits"];
    assert!(error.contains("took longer than 0.2 s"), "{error}");
    let report = live.results()["times"]["report"].as_str().unwrap();
    let time: String = report
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let time: f64 = time.parse().unwrap();
    assert!(time >= 20., "{report}");
}
