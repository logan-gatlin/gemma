use gemma::{Engine, Graph, LiveGraph};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

fn runtime(root: &Path) -> Engine {
    Engine::in_project(
        root,
        include_str!("../src/prelude.js"),
        Some(Duration::from_secs(1)),
    )
    .unwrap()
}

fn graph(value: Value) -> Graph {
    serde_json::from_value(value).unwrap()
}

fn drive(live: &mut LiveGraph, mut predicate: impl FnMut(&mut LiveGraph) -> bool) {
    let start = Instant::now();
    for t in 0.. {
        live.advance_to(Duration::from_millis(t), 100).unwrap();
        if predicate(live) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "I/O did not settle"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn no_device_is_opened_by_registration_previews_or_offline_replay() {
    let dir = tempfile::tempdir_in("target").unwrap();
    let log = dir.path().join("log");
    let mut engine = runtime(dir.path());
    engine
        .register_at(
            "device",
            r#"
        import {appendFileSync} from "node:fs";
        const record = s=>appendFileSync("log",s);
        export default {outputs:{n:number()},connect({signal,emit}) {
            record("open ");
            signal.addEventListener("abort",()=>record("close "));
            emit({n:5});
            return ()=>record("input ");
        }};
    "#,
            None,
        )
        .unwrap();
    let plan = graph(json!({"nodes":[{"id":"dev","kind":"device"}]}));
    let mut offline = engine.compile(&plan).unwrap();
    assert_eq!(
        offline.run_at(Duration::from_secs(3)).unwrap()["dev"]["n"],
        Value::Null
    );
    offline.run_at(Duration::ZERO).unwrap();
    drop(offline);
    let mut live = engine.live(&plan).unwrap();
    live.template("device").unwrap();
    live.refresh_at(&["dev".into()], Duration::ZERO).unwrap();
    live.present(&["dev".into()], None).unwrap();
    assert!(!log.exists());
    drive(&mut live, |live| {
        live.present(&["dev".into()], None)
            .unwrap()
            .flowing
            .iter()
            .any(|e| e.port == "n")
    });
    live.update(&plan).unwrap();
    for i in 1..6 {
        live.advance_to(Duration::from_secs(i), 1).unwrap();
    }
    assert_eq!(fs::read_to_string(&log).unwrap(), "open input ");
    live.reset().unwrap();
    assert_eq!(fs::read_to_string(&log).unwrap(), "open input close ");
    live.advance_to(Duration::ZERO, 1).unwrap();
    live.update(&Graph::default()).unwrap();
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        "open input close open input close "
    );
    live.update(&plan).unwrap();
    live.step().unwrap();
    live.present(&[], None).unwrap();
    drop(live);
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        "open input close open input close open input close "
    );
}

#[test]
fn async_writes_stay_in_order() {
    let dir = tempfile::tempdir_in("target").unwrap();
    let mut engine = runtime(dir.path());
    engine
        .register_at(
            "reader",
            r#"
        export default {stateful:true,outputs:{n:number()},
            execute:({tick})=>({n:tick ? Math.min(3,tick) : null})};
    "#,
            None,
        )
        .unwrap();
    engine
        .register_at(
            "combine",
            r#"
        export default {inputs:{a:number(),b:number()},outputs:{total:number()},
            execute:({inputs:{a,b}})=>({total:a===null||b===null?null:a+2*b})};
    "#,
            None,
        )
        .unwrap();
    engine
        .register_at(
            "writer",
            r#"
        import {appendFileSync} from "node:fs";
        export default {inputs:{n:number()},connect() {
            return async ({inputs,sequence,time})=>{
                if (inputs.n===null) return;
                if (inputs.n===3) await Bun.sleep(25);
                appendFileSync("writes",sequence+"="+inputs.n+"@"+time+" ");
            };
        }};
    "#,
            None,
        )
        .unwrap();
    let mut live = engine
        .live(&graph(json!({
            "simulation_hz":1000,
            "nodes":[{"id":"reader","kind":"reader"},{"id":"second","kind":"reader"},
                     {"id":"calc","kind":"combine"},{"id":"writer","kind":"writer"}],
            "connections":[
             {"from":{"node":"reader","port":"n"},"to":{"node":"calc","port":"a"}},
             {"from":{"node":"second","port":"n"},"to":{"node":"calc","port":"b"}},
             {"from":{"node":"calc","port":"total"},"to":{"node":"writer","port":"n"}}
            ]
        })))
        .unwrap();
    let file = dir.path().join("writes");
    live.step().unwrap();
    for _ in 0..3 {
        assert_eq!(live.advance_to(Duration::ZERO, 1).unwrap().steps, 0);
        live.present(&[], None).unwrap();
    }
    drive(&mut live, |_| {
        fs::read_to_string(&file)
            .unwrap_or_default()
            .contains("3=9")
    });
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        "1=3@0.001 2=6@0.002 3=9@0.003 "
    );
}

#[test]
fn stale_results_are_ignored_and_bad_outputs_are_reported_on_the_device() {
    let dir = tempfile::tempdir_in("target").unwrap();
    let mut engine = runtime(dir.path());
    engine.register_at("sensor",r#"
        export default {config:{mode:1},outputs:{n:number()},connect({config,signal,emit}) {
          signal.addEventListener("abort",()=>{if (emit({n:80})) throw Error("late response accepted")});
          emit({n:config.mode===2?"wrong":1});
        }};
    "#,None).unwrap();
    let mut plan = graph(json!({"nodes":[{"id":"s","kind":"sensor"}]}));
    let mut live = engine.live(&plan).unwrap();
    live.advance_to(Duration::ZERO, 1).unwrap();
    plan.nodes[0].config.insert("mode".into(), 2.into());
    live.update(&plan).unwrap();
    drive(&mut live, |live| {
        live.present(&["s".into()], None)
            .unwrap()
            .errors
            .contains_key("s")
    });
    let frame = live.present(&["s".into()], None).unwrap();
    assert!(
        frame.errors["s"].contains("expected number"),
        "{:?}",
        frame.errors
    );
    assert!(frame.flowing.is_empty());
}

#[test]
fn cancelling_a_draft_leaves_the_live_process_and_connection_intact() {
    let dir = tempfile::tempdir_in("target").unwrap();
    let mut engine = runtime(dir.path());
    engine
        .register_at(
            "device",
            r#"
        import { appendFileSync } from "node:fs";
        export default {outputs:{pid:number()},connect({signal,emit}) {
            appendFileSync("session","open ");
            signal.addEventListener("abort",()=>appendFileSync("session","close "));
            emit({pid:process.pid});
        }};
    "#,
            None,
        )
        .unwrap();
    let plan = graph(json!({"nodes":[{"id":"dev","kind":"device"}]}));
    let mut live = engine.live(&plan).unwrap();
    drive(&mut live, |live| {
        live.present(&["dev".into()], None)
            .unwrap()
            .flowing
            .iter()
            .any(|e| e.port == "pid")
    });
    live.refresh_at(&["dev".into()], Duration::from_secs(3))
        .unwrap();
    let pid = live.results()["dev"]["pid"].clone();
    let mut stage = live.validation(None).unwrap();
    let interrupt = live.interrupt_handle();
    let started = dir.path().join("started");
    let cancel = std::thread::spawn(move || {
        let now = Instant::now();
        while !started.exists() && now.elapsed() < Duration::from_secs(1) {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(interrupt.terminate_execution());
        interrupt
    });
    let error = stage
        .register_at(
            "draft",
            r#"
        import {writeFileSync} from "node:fs";
        writeFileSync("started","1");
        while(true) {}
        export default {};
    "#,
            None,
        )
        .unwrap_err();
    assert!(cancel.join().unwrap().cancel_terminate_execution());
    assert!(error.to_string().contains("cancelled"), "{error}");
    drop(stage);
    live.advance_to(Duration::from_secs(4), 1).unwrap();
    live.refresh_at(&["dev".into()], Duration::from_secs(4))
        .unwrap();
    assert_eq!(live.results()["dev"]["pid"], pid);
    assert_eq!(
        fs::read_to_string(dir.path().join("session")).unwrap(),
        "open "
    );
}

#[test]
fn failed_batch_keeps_device_inputs_queued_and_discarded_ticks_never_write() {
    let dir = tempfile::tempdir_in("target").unwrap();
    let mut engine = runtime(dir.path());
    engine
        .register_at(
            "source",
            r#"export default {
        outputs:{n:boolean()}, connect({emit}) { emit({n:true}); emit({n:false}); }
    }"#,
            None,
        )
        .unwrap();
    engine
        .register_at(
            "delay",
            r#"export default {
        delay:"delay",inputs:{n:boolean(),delay:input(number(),0.001)},outputs:{n:boolean()},
        execute:({inputs})=>({n:inputs.n})
    }"#,
            None,
        )
        .unwrap();
    engine
        .register_at(
            "writer",
            r#"
        import {appendFileSync} from "node:fs";
        export default {inputs:{n:boolean()},connect(){
            return ({inputs,sequence})=>appendFileSync("log",sequence+"="+inputs.n+" ");
        }}"#,
            None,
        )
        .unwrap();
    let mut g = graph(json!({
        "simulation_hz": 1000,
        "nodes":[{"id":"src","kind":"source"},{"id":"out","kind":"writer"},
                 {"id":"d","kind":"delay","config":{"delay":9007199254740.99}}],
        "connections":[
            {"from":{"node":"src","port":"n"},"to":{"node":"d","port":"n"}},
            {"from":{"node":"src","port":"n"},"to":{"node":"out","port":"n"}}
        ]
    }));
    let mut live = engine.live(&g).unwrap();
    assert_eq!(live.step().unwrap().tick, Some(0));
    let err = live.advance_to(Duration::from_millis(2), 2).unwrap_err();
    assert!(err.to_string().contains("simulation time range"), "{err}");
    let log = dir.path().join("log");
    assert_eq!(fs::read_to_string(&log).unwrap(), "0=null ");
    g.nodes[2].config.insert("delay".into(), 0.001.into());
    live.update(&g).unwrap();
    for (tick, n) in [(1, true), (2, false)] {
        assert_eq!(live.step().unwrap().tick, Some(tick));
        live.refresh_at(&["src".into(), "d".into()], Duration::from_millis(tick))
            .unwrap();
        assert_eq!(live.results()["src"]["n"], n);
    }
    assert_eq!(live.results()["d"]["n"], true);
    assert_eq!(fs::read_to_string(&log).unwrap(), "0=null 1=true 2=false ");
}

#[test]
fn a_tick_takes_all_events_and_the_newest_value_and_misses_no_press() {
    let dir = tempfile::tempdir_in("target").unwrap();
    let mut engine = runtime(dir.path());
    engine
        .register_at(
            "source",
            r#"
        import {existsSync,writeFileSync} from "node:fs";
        export default {events:["all"],outputs:{all:array(number()),n:number(),on:boolean()},async connect({emit}) {
            const send = n => emit({all:[n],n,on:n === 4 || n === 10});
            for (let n = 1; n <= 9; n++) send(n);
            emit({n:9,on:false});
            while (!existsSync("go")) await Bun.sleep(1);
            for (let n = 10; n <= 69_900; n++) send(n);
            emit({all:Array.from({length:100},(_, i) => 69_901 + i),n:70_000});
            writeFileSync("sent","");
        }};
    "#,
            None,
        )
        .unwrap();
    let mut live = engine
        .live(&graph(
            json!({"simulation_hz":1000,"nodes":[{"id":"s","kind":"source"}]}),
        ))
        .unwrap();
    let mut read = |tick: u64| {
        live.advance_to(Duration::from_millis(tick), 1).unwrap();
        live.refresh_at(&["s".into()], Duration::from_millis(tick))
            .unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        json!(live.results()["s"])
    };
    assert_eq!(read(0), json!({"all":null,"n":null,"on":null}));
    let first: Vec<_> = (1..=9).collect();
    assert_eq!(read(1), json!({"all":first,"n":9,"on":true}));
    assert_eq!(read(2), json!({"all":[],"n":9,"on":false}));
    std::thread::sleep(Duration::from_millis(700));
    fs::write(dir.path().join("go"), "").unwrap();
    let start = Instant::now();
    while !dir.path().join("sent").exists() {
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(2));
    }
    let late = read(3);
    let all = late["all"].as_array().unwrap();
    assert_eq!(
        (all.len(), &all[0], &all[65_436], &all[65_535]),
        (65_536, &json!(4465), &json!(69_901), &json!(70_000))
    );
    assert_eq!((&late["n"], &late["on"]), (&json!(70_000), &json!(false)));
    assert_eq!(read(4), json!({"all":[],"n":70_000,"on":false}));
}

#[test]
fn only_a_setting_that_connect_reads_opens_the_device_again() {
    let dir = tempfile::tempdir_in("target").unwrap();
    let mut engine = runtime(dir.path());
    engine
        .register_at(
            "device",
            r#"
        import {appendFileSync} from "node:fs";
        const log = text => appendFileSync("log",text + " ");
        export default {config:{port:1,color:"red"},inputs:{level:input(number(),0)},outputs:{port:number()},
            connect({config:{port},signal,emit}) {
                log("open" + port);
                signal.addEventListener("abort",() => log("close" + port));
                emit({port});
                return ({inputs}) => log("level" + inputs.level);
            }};
    "#,
            None,
        )
        .unwrap();
    let mut plan = graph(json!({"nodes":[{"id":"d","kind":"device"}]}));
    let mut live = engine.live(&plan).unwrap();
    let mut tick = 0;
    let mut turn = |live: &mut LiveGraph| {
        for _ in 0..2 {
            live.step().unwrap();
            live.present(&[], None).unwrap();
            tick += 1;
        }
        live.refresh_at(
            &["d".into()],
            Duration::from_secs_f64(f64::from(tick - 1) / 120.),
        )
        .unwrap();
        live.results()["d"]["port"].clone()
    };
    assert_eq!(turn(&mut live), 1);
    for (key, value) in [("level", json!(2)), ("color", json!("blue"))] {
        plan.nodes[0].config.insert(key.into(), value);
        live.update(&plan).unwrap();
        assert_eq!(turn(&mut live), 1);
    }
    plan.nodes[0].config.insert("port".into(), json!(5));
    live.update(&plan).unwrap();
    assert_eq!(turn(&mut live), 5);
    assert_eq!(
        fs::read_to_string(dir.path().join("log")).unwrap(),
        "open1 level0 level2 close1 open5 level2 "
    );
}
