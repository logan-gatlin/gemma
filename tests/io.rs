use crate::{
    patience::{pause, until},
    shown::look,
};
use gemma::{Engine, Graph, LiveGraph, devices};
use serde_json::{Value, json};
use std::{fs, path::Path, time::Duration};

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
    let mut ms = 0..;
    until(|| {
        let time = Duration::from_millis(ms.next().unwrap());
        live.advance_to(time, 100).unwrap();
        predicate(live)
    });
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
    look(&mut live, &["dev".into()], None);
    assert!(!log.exists());
    drive(&mut live, |live| {
        look(live, &["dev".into()], None)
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
    look(&mut live, &[], None);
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
        export default {inputs:{n:number()},connect({sent}) {
            return async ({inputs,sequence,time})=>{
                if (inputs.n===null) return;
                if (inputs.n===3) await Bun.sleep(25);
                appendFileSync("writes",sequence+"="+inputs.n+"@"+time+" ");
                sent();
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
        look(&mut live, &[], None);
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
    live.step().unwrap();
    assert_eq!(live.sent(), ["writer"]);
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
        look(live, &["s".into()], None).errors.contains_key("s")
    });
    let frame = look(&mut live, &["s".into()], None);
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
        look(live, &["dev".into()], None)
            .flowing
            .iter()
            .any(|e| e.port == "pid")
    });
    live.refresh_at(&["dev".into()], Duration::from_secs(3))
        .unwrap();
    let pid = live.results()["dev"]["pid"].clone();
    let mut stage = live.validation(None).unwrap();
    let interrupt = live.interrupt_handle();
    let other = interrupt.clone();
    let started = dir.path().join("started");
    let cancel = std::thread::spawn(move || {
        until(|| started.exists());
        other.cancel();
    });
    let draft = r#"
        import {writeFileSync} from "node:fs";
        writeFileSync("started","1");
        while(true) {}
        export default {};
    "#;
    let result = interrupt.job(|| stage.register_at("draft", draft, None));
    cancel.join().unwrap();
    let error = result.unwrap_err().to_string();
    assert!(error.contains("stopped"), "{error}");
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
    pause(550);
    fs::write(dir.path().join("go"), "").unwrap();
    until(|| dir.path().join("sent").exists());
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
            look(live, &[], None);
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

#[test]
fn a_watched_control_wakes_the_node_and_the_newest_of_hand_and_face_counts() {
    let dir = tempfile::tempdir_in("target").unwrap();
    let mut engine = runtime(dir.path());
    engine
        .register_at(
            "knob",
            r#"
        import {appendFileSync} from "node:fs";
        export default {config:{control:"Knob",level:0.25},outputs:{n:number(),on:boolean()},
            connect({config,watch,emit}) {
                appendFileSync("log",config.control + " ");
                watch(config.control,(value,shown) => {
                    const n = value.by ? shown.n + value.by : value;
                    emit({n,on:n > 0.5});
                });
            },
            execute:({config,arrived}) => arrived ?? {n:config.level,on:false},
        };
    "#,
            None,
        )
        .unwrap();
    let mut plan = graph(json!({"nodes":[{"id":"k","kind":"knob"}]}));
    let mut offline = engine.compile(&plan).unwrap();
    let still = offline.run_at(Duration::from_secs(1)).unwrap();
    assert_eq!(still["k"]["n"], json!(0.25));
    drop(offline);

    let mut live = engine.live(&plan).unwrap();
    let mut at = 0;
    let mut turn = |live: &mut LiveGraph| {
        at += 20;
        let mut next = None;
        for _ in 0..4 {
            at += 10;
            let now = Duration::from_millis(at);
            next = live.advance_to(now, 100).unwrap().next;
        }
        live.refresh_at(&["k".into()], Duration::from_millis(at))
            .unwrap();
        (json!(live.results()["k"]), next.is_some())
    };
    let shown = |n: f64, on: bool| json!({"n":n,"on":on});
    let news = |n: f64| devices::News("Knob".into(), json!(n), None);
    assert_eq!(turn(&mut live), (shown(0.25, false), false));
    let watched = live.watched().unwrap();
    let knob = std::collections::BTreeSet::from(["Knob".to_owned()]);
    assert_eq!((&watched.controls, &watched.fresh), (&knob, &knob));
    assert!(live.watched().is_none());

    live.touch(&[news(0.75), news(0.5)]).unwrap();
    assert!(
        live.advance_to(Duration::from_millis(70), 1)
            .unwrap()
            .next
            .is_some()
    );
    assert_eq!(turn(&mut live), (shown(0.5, false), false));
    plan.nodes[0].config.insert("level".into(), json!(0.1));
    live.update(&plan).unwrap();
    assert_eq!(turn(&mut live), (shown(0.1, false), false));
    let by = |n: f64| devices::News("Knob".into(), json!({"by": n}), None);
    live.touch(&[by(0.25), by(0.5)]).unwrap();
    assert_eq!(turn(&mut live), (shown(0.85, true), false));
    plan.nodes[0].config.insert("level".into(), json!(0.25));
    live.update(&plan).unwrap();
    live.touch(&[by(0.25)]).unwrap();
    assert_eq!(turn(&mut live), (shown(0.5, false), false));
    live.touch(&[news(0.875)]).unwrap();
    assert_eq!(turn(&mut live), (shown(0.875, true), false));
    assert!(live.watched().is_none(), "the same session goes on");

    let gone = "Box is not connected.";
    live.touch(&[devices::News(
        "Knob".into(),
        json!(0.875),
        Some(gone.into()),
    )])
    .unwrap();
    assert_eq!(turn(&mut live).0, shown(0.875, true));
    let errors = |live: &mut LiveGraph| look(live, &["k".into()], None).errors.clone();
    assert_eq!(errors(&mut live)["k"], gone);
    live.touch(&[news(0.875)]).unwrap();
    turn(&mut live);
    assert!(errors(&mut live).is_empty());

    plan.nodes[0]
        .config
        .insert("control".into(), "Fader".into());
    live.update(&plan).unwrap();
    assert_eq!(turn(&mut live), (shown(0.25, false), false));
    assert!(live.watched().unwrap().controls.contains("Fader"));
    live.update(&Graph::default()).unwrap();
    live.step().unwrap();
    assert!(live.watched().unwrap().controls.is_empty());
    let log = fs::read_to_string(dir.path().join("log")).unwrap();
    assert_eq!(log, "Knob Fader ");
}

#[test]
fn a_connected_node_can_change_what_it_watches_and_say_what_is_wrong() {
    let dir = tempfile::tempdir_in("target").unwrap();
    let mut engine = runtime(dir.path());
    engine
        .register_at(
            "sender",
            r#"
        export default {inputs:{from:input(string(),"Knob")},outputs:{},
            connect({watch,complain}) {
                let stop;
                return ({inputs:{from}}) => {
                    stop?.();
                    stop = from ? watch(from,() => {}) : undefined;
                    complain(from ? null : "Say what to follow.");
                };
            },
        };
    "#,
            None,
        )
        .unwrap();
    let mut plan = graph(json!({"nodes":[{"id":"s","kind":"sender"}]}));
    let mut live = engine.live(&plan).unwrap();
    let mut at = 0;
    let mut follow = |live: &mut LiveGraph, from: &str| {
        plan.nodes[0].config.insert("from".into(), from.into());
        live.update(&plan).unwrap();
        let mut asleep = false;
        for _ in 0..9 {
            at += 20;
            let now = Duration::from_millis(at);
            asleep = live.advance_to(now, 100).unwrap().next.is_none();
            if asleep {
                break;
            }
        }
        let watched = live.watched().map(|watched| watched.controls);
        let error = look(live, &["s".into()], None).errors.get("s").cloned();
        (
            watched.unwrap_or_default().into_iter().collect::<Vec<_>>(),
            error,
            asleep,
        )
    };
    assert_eq!(follow(&mut live, "Knob"), (vec!["Knob".into()], None, true));
    assert_eq!(
        follow(&mut live, "Fader"),
        (vec!["Fader".into()], None, true)
    );
    let wrong = Some("Say what to follow.".into());
    assert_eq!(follow(&mut live, ""), (vec![], wrong, false));
    assert_eq!(follow(&mut live, "Knob"), (vec!["Knob".into()], None, true));
}

#[test]
fn an_export_refuses_only_the_live_input_it_needs() {
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        (
            "knob",
            "{config:{device:''},outputs:{n:number()},connect() {},execute:()=>({n:1})}",
        ),
        (
            "dial",
            "{config:{device:'',n:3},outputs:{n:number()},connect() {},execute:({config:{n},arrived})=>arrived??{n}}",
        ),
        (
            "ear",
            "{outputs:{s:sound()},execute:()=>({s:createSound('input',{device:''})})}",
        ),
        (
            "speaker",
            "{inputs:{s:sound()},speaker:true,execute({inputs:{s},play}) { play(s); return {}; }}",
        ),
        (
            "face",
            "{inputs:{n:input(number(),0)},outputs:{n:number()},execute:({inputs})=>inputs}",
        ),
    ] {
        let source = format!("export default {source}");
        engine.register_at(kind, &source, None).unwrap();
    }
    for (source, device, sound, told) in [
        ("knob", "", false, Ok(1.)),
        (
            "knob",
            "USB",
            false,
            Err("knob: Live input cannot be saved."),
        ),
        ("dial", "USB", false, Ok(7.)),
        ("dial", "USB", true, Err("ear: Live input cannot be saved.")),
    ] {
        let plan = graph(json!({"nodes":[
            {"id":"knob","kind":"knob","config":{"device":device}},
            {"id":"dial","kind":"dial","config":{"device":device}},
            {"id":"ear","kind":"ear"},{"id":"speaker","kind":"speaker"},{"id":"face","kind":"face"},
        ],"connections":[
            {"from":{"node":source,"port":"n"},"to":{"node":"face","port":"n"}},
            {"from":{"node":"ear","port":"s"},"to":{"node":"speaker","port":"s"}},
        ]}));
        let shown = serde_json::from_value(json!({"dial":{"n":7}})).unwrap();
        let mut film = engine.compile(&plan).unwrap();
        let made = film.export_only("face", sound, &shown);
        let made = made.and_then(|()| film.run());
        let made = made.map(|made| made["face"]["n"].as_f64().unwrap());
        match (made, told) {
            (Ok(made), Ok(told)) => assert_eq!(made, told),
            (Err(made), Err(told)) => assert!(made.to_string().starts_with(told), "{made}"),
            (made, told) => panic!("{made:?} {told:?}"),
        }
    }
}
