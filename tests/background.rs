use crate::fixture::Fixture;
use crate::{
    patience::{LONG, arrives, until},
    shown::look,
};
use gemma::{Engine, Error, Graph, LiveGraph, MediaBuffer, Presenter, Progress};
use gemma_shared::Real as _;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
    sync::mpsc,
    time::Duration,
};

const TICK: (&str, &str) = (
    "tick",
    "export default class { static test = 'out n:number'; execute() { return [{ n: performance.now() }]; } }",
);

struct Lab(tempfile::TempDir, Duration);

impl Lab {
    fn new() -> Self {
        Self::within(Duration::from_secs(3))
    }

    fn within(budget: Duration) -> Self {
        Self(tempfile::tempdir_in("target").unwrap(), budget)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn engine(&self, nodes: &[(&str, &str)]) -> Engine {
        let budget = Some(self.1);
        let mut engine =
            Engine::in_project(self.0.path(), include_str!("../src/prelude.ts"), budget).unwrap();
        for (kind, source) in nodes {
            let source = format!(
                r#"import {{ appendFileSync, existsSync }} from "node:fs";
                import {{ again, exporting, nodeError, number, report, reported, vector, watchFile }} from "@gemma/core/internal.ts";
                const log = text => appendFileSync("log", text + " ");
                const file = async name => {{ while (!existsSync(name)) await Bun.sleep(1); }};
                {source}"#
            );
            engine.fixture(kind, source).unwrap();
        }
        engine
    }

    fn live(&self, nodes: &[(&str, &str)], graph: Value) -> Live {
        let graph = self.engine(nodes).live(&plan(graph)).unwrap();
        Live { graph, tick: None }
    }

    fn create(&self, name: &str) {
        fs::write(self.path(name), "").unwrap();
    }

    fn log(&self) -> String {
        fs::read_to_string(self.path("log")).unwrap_or_default()
    }

    #[track_caller]
    fn logs(&self, count: usize) -> String {
        until(|| {
            let log = self.log();
            let enough = log.split_whitespace().count() >= count;
            if enough { Ok(log) } else { Err(log) }
        })
    }
}

struct Live {
    graph: LiveGraph,
    tick: Option<u64>,
}

impl Live {
    fn begin(&mut self) {
        assert!(self.graph.try_step().unwrap().pending);
    }

    fn step(&mut self) -> Progress {
        let progress = self.graph.step().unwrap();
        self.tick = progress.tick;
        progress
    }

    fn look(&mut self) -> Progress {
        let time = Duration::from_millis(self.tick.unwrap_or_default());
        self.graph.advance_to(time, 1).unwrap()
    }

    #[track_caller]
    fn settle(&mut self) -> Progress {
        assert!(self.graph.settle(LONG).unwrap(), "a run does not end");
        self.step()
    }

    fn read(&mut self, id: &str) -> Value {
        crate::common::row(self.columns(id))
    }

    fn columns(&mut self, id: &str) -> &gemma::Values {
        let time = Duration::from_millis(self.tick.unwrap_or_default());
        self.graph.refresh_at(&[id.into()], time).unwrap();
        &self.graph.results()[id]
    }

    fn play(&mut self, at: u64) -> Progress {
        self.graph.play_to(Duration::from_millis(at)).unwrap()
    }

    #[track_caller]
    fn await_value(&mut self, at: u64, id: &str, expected: Value) {
        until(|| {
            self.play(at);
            let got = self.read(id);
            if got == expected {
                Ok(())
            } else {
                Err(format!(
                    "{id} at {at} gave {got}, {:?}",
                    self.graph.errors()
                ))
            }
        });
    }

    fn error(&self, id: &str) -> &str {
        self.graph.errors().get(id).map_or("", String::as_str)
    }

    fn busy(&mut self, id: &str) -> bool {
        let frame = look(&mut self.graph, &[id.into()], None);
        frame.displays[id]
            .get("busy")
            .is_some_and(|busy| busy == true)
    }

    fn update(&mut self, graph: Value) {
        self.graph.update(&plan(graph)).unwrap();
    }

    fn ask_again(&mut self, id: &str) {
        let edits = self.graph.ui_action(id, "$gemma.again", &json!({}));
        assert_eq!(edits.unwrap(), gemma::Deed::default());
    }
}

fn plan(mut graph: Value) -> Graph {
    graph
        .as_object_mut()
        .unwrap()
        .entry("ticks")
        .or_insert(json!(1000));
    serde_json::from_value(graph).unwrap()
}

#[test]
fn a_tick_waits_for_io_then_supplies_the_answer() {
    let lab = Lab::new();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.local_addr().unwrap());
    let (asked, request) = mpsc::channel();
    let (answer, answers) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        let _ = stream.read(&mut [0; 4096]).unwrap();
        asked.send(()).unwrap();
        answers.recv().unwrap();
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n42").unwrap();
    });
    let fetch = "export default class {
        url = '';
        static test = 'fields url:string; in url; out n:number';
        async execute([{ url }]) {
            const response = await fetch(url, { signal: signal() });
            return [{ n: await response.json() }];
        }
    }";
    let plus = "export default class {
        static test = 'in a:number b:number; out n:number';
        execute(rows) { return rows.map(({a,b}) => ({ n: a+b })); }
    }";
    let mut live = lab.live(
        &[TICK, ("fetch", fetch), ("plus", plus)],
        json!({"nodes":{
            "clock":{"kind":"tick"},
            "fetch":{"kind":"fetch","values":{"url":url}},
            "plus":{"kind":"plus","inputs":{"a":"fetch.n","b":"clock.n"}}
        }}),
    );
    assert!(live.graph.try_step().unwrap().pending);
    arrives(&request);
    let progress = live
        .graph
        .advance_to(Duration::from_millis(500), 1)
        .unwrap();
    assert!(progress.pending && progress.tick.is_none() && progress.next.is_none());
    assert_eq!(progress.steps, 0);
    assert!(live.busy("fetch"));
    assert!(!live.busy("clock"));
    answer.send(()).unwrap();
    assert_eq!(live.step().tick, Some(0));
    assert_eq!(live.read("clock"), json!({"n":0}));
    assert_eq!(live.read("plus"), json!({"n":42}));
    assert_eq!(live.read("fetch"), json!({"n":42}));
    assert!(!live.busy("fetch"));
}

#[test]
fn only_a_tick_with_a_new_value_starts_a_run() {
    let lab = Lab::new();
    let job = "export default class {
        m = 0;
        n = 1;
        static test = 'fields m:number n:number; in m n; out n:number';
        async execute([{ n, m }]) {
            log(n + ':' + m);
            return [{ n: n + m }];
        }
    }";
    let graph = |config| json!({"nodes":{"job":{"kind":"job","values":config}}});
    let mut live = lab.live(&[("job", job)], graph(json!({})));
    let ids = ["job".to_string()];
    let mut presenter = Presenter::default();
    let mut look = |live: &mut Live| {
        live.graph.template("job", &[]).unwrap();
        look(&mut live.graph, &ids, None);
        look(&mut live.graph, &ids, None);
        look(&mut live.graph, &ids, None);
        let draw = live.graph.prepare_preview(&ids, None, false);
        let frame = draw(&mut presenter).unwrap();
        assert_eq!(
            frame.displays["job"].get("busy").is_some(),
            live.busy("job")
        );
    };
    look(&mut live);
    assert_eq!(lab.log(), "");

    let mut run = |live: &mut Live| {
        live.step();
        look(live);
        live.settle();
        for _ in 0..100 {
            live.step();
        }
        look(live);
        assert_eq!(live.step().next, None);
    };
    run(&mut live);
    assert_eq!(lab.log(), "1:0 ");
    live.update(graph(json!({})));
    run(&mut live);
    assert_eq!(lab.log(), "1:0 ");
    live.update(graph(json!({"m":5})));
    assert!(!live.busy("job"));
    assert_eq!(live.read("job"), json!({"n":1}));
    assert_eq!(lab.log(), "1:0 ");
    run(&mut live);
    live.update(graph(json!({"m":5,"n":2})));
    run(&mut live);
    assert_eq!(lab.log(), "1:0 1:5 2:5 ");
    assert_eq!(live.read("job"), json!({"n":7}));
}

#[test]
fn a_pause_stops_the_time_but_no_run() {
    let lab = Lab::new();
    let job = "export default class {
        n = 1;
        static test = 'fields n:number; in n; out n:number';
        async execute([{ n }]) {
            log(n);
            await file('go' + n);
            if (n === 2) throw Error('no luck');
            return [{ n: 10 * n }];
        }
    }";
    let next = "export default class {
        static test = 'in n:number; out n:number';
        execute(rows) { return rows.map(({ n }) => ({ n: n && n + 1 })); }
    }";
    let graph = |n: u32| {
        json!({"nodes":{
            "job":{"kind":"job","values":{"n":n}},
            "next":{"kind":"next","inputs":{"n":"job.n"}}
        }})
    };
    let nodes = [TICK, ("job", job), ("next", next)];
    let mut live = lab.live(&nodes, json!({"nodes":{"tick":{"kind":"tick"}}}));
    live.step();
    for (n, shown) in [(1, Some(11)), (2, None), (3, Some(31))] {
        live.update(graph(n));
        assert_eq!(live.look().running, 1);
        assert!(live.busy("job"));
        lab.create(&format!("go{n}"));
        assert!(live.graph.settle(LONG).unwrap());
        let progress = live.look();
        assert!(progress.io_changed && progress.next.is_some());
        assert_eq!((progress.tick, progress.running), (Some(0), 0));
        assert!(!live.busy("job"));
        assert_eq!(live.read("next"), json!({"n":shown}));
        assert_eq!(live.error("job").contains("no luck"), n == 2);
        assert!(!live.look().io_changed);
    }
    live.update(graph(1));
    live.look();
    live.settle();
    live.step();
    assert_eq!(live.read("next"), json!({"n":11}));
    assert_eq!(lab.log(), "1 2 3 1 ");
}

#[test]
fn an_edit_upstream_of_a_waiting_reader_aborts_its_signal() {
    let lab = Lab::new();
    let job = "export default class {
        static test = 'in n:number; out n:number';
        async execute([{ n }]) {
            if (n === 1) await new Promise(resolve => {
                signal().addEventListener('abort', () => { log('stop'); resolve(); });
                log('start');
            });
            return [{ n }];
        }
    }";
    let source = "export default class { n = 1; static test = 'fields n:number; in n; out n:number'; execute(given) { return given; } }";
    let reader = "export default class {
        static test = 'in n:number; out count:number';
        count = 0;
        execute([{ n }]) { log('saw' + n); return [{ count: ++this.count }]; }
    }";
    let graph = |n: u32, other: u32| {
        json!({"nodes":{
            "source":{"kind":"source","values":{"n":n}},
            "other":{"kind":"source","values":{"n":other}},
            "job":{"kind":"job","inputs":{"n":"source.n"}},
            "reader":{"kind":"reader","inputs":{"n":"job.n"}}
        }})
    };
    let mut live = lab.live(
        &[("source", source), ("job", job), ("reader", reader)],
        graph(1, 0),
    );
    live.begin();
    lab.logs(1);
    live.update(graph(1, 1));
    assert!(live.look().pending);
    live.update(graph(2, 1));
    assert_eq!(lab.logs(2), "start stop ");
    assert_eq!(live.step().tick, Some(0));
    assert_eq!(live.read("reader"), json!({"count":null}));
    assert_eq!(lab.log(), "start stop ");
    assert_eq!(live.step().tick, Some(1));
    assert_eq!(live.read("reader"), json!({"count":1}));
    assert_eq!(lab.log(), "start stop saw2 ");
    assert_eq!(live.read("job"), json!({"n":2}));
    assert_eq!(live.error("job"), "");
}

#[test]
fn a_wait_preserves_each_press_release_and_request_to_run_again() {
    let lab = Lab::new();
    let button = "export default class {
        down = false;
        static test = 'fields down:boolean; in down; out down:boolean';
        execute([{ down }]) { return [{ down }]; }
    }";
    let job = "export default class {
        static test = 'out n:number';
        n = 0;
        async execute() {
            if (!this.n) { log('start'); await file('go'); }
            return [{ n: ++this.n }];
        }
    }";
    let graph = |down| json!({"nodes":{"key":{"kind":"button","values":{"down":down}},"job":{"kind":"job"}}});
    let mut live = lab.live(&[("button", button), ("job", job)], graph(false));
    live.begin();
    lab.logs(1);
    live.update(graph(true));
    assert!(live.look().pending);
    live.update(graph(false));
    live.ask_again("job");
    live.ask_again("job");
    lab.create("go");
    for (down, n) in [
        (false, 1),
        (true, 1),
        (false, 1),
        (false, 2),
        (false, 3),
        (false, 3),
    ] {
        live.step();
        assert_eq!(live.read("key"), json!({"down": down}));
        assert_eq!(live.read("job"), json!({"n": n}));
    }
}

#[test]
fn a_release_already_in_the_queue_cannot_cancel_the_press() {
    let lab = Lab::new();
    let key = "export default class {
        down = false;
        static test = 'fields down:boolean; in down; out down:boolean';
        execute([{ down }]) { return [{ down }]; }
    }";
    let count = "export default class {
        static test = 'in down:boolean; out n:number';
        n = 0;
        async execute([{ down }]) { signal(); return [{ n: this.n += Number(down) }]; }
    }";
    let graph = |down| json!({"nodes":{"key":{"kind":"key","values":{"down":down}},"count":{"kind":"count","inputs":{"down":"key.down"}}}});
    let mut live = lab.live(&[("key", key), ("count", count)], graph(false));
    live.step();
    live.update(graph(true));
    live.ask_again("count");
    live.update(graph(false));
    for (down, n) in [(true, 1), (true, 2), (false, 2)] {
        live.step();
        assert_eq!(live.read("key")["down"], down);
        assert_eq!(live.read("count")["n"], n);
    }
}

#[test]
fn a_wait_holds_the_tick_and_the_next_tick_takes_the_latest_edit() {
    let lab = Lab::new();
    let job = "export default class {
        n = 0;
        static test = 'fields n:number; in n; out n:number';
        state = 0;
        async execute([{ n }]) {
            log(n);
            if (!n) await file('go');
            return [{ n: this.state++ + n }];
        }
    }";
    let graph = |n| json!({"nodes":{"job":{"kind":"job","values":{"n":n}}}});
    let mut live = lab.live(&[("job", job)], graph(0));
    live.begin();
    lab.logs(1);
    for n in 1..=4 {
        live.update(graph(n));
        assert!(live.look().pending);
    }
    lab.create("go");
    assert_eq!(live.step().tick, Some(0));
    assert_eq!(live.step().tick, Some(1));
    assert_eq!(live.read("job"), json!({"n":5}));
    assert_eq!(lab.log(), "0 4 ");
}

#[test]
fn a_changed_input_before_the_first_signal_is_seen_when_the_run_subscribes() {
    let lab = Lab::new();
    let job = "export default class {
        n = 0;
        static test = 'fields n:number; in n; out n:number';
        async execute([{ n }]) {
            log(n);
            await file('go');
            if (!n) await new Promise(resolve => {
                const done = () => { log('stop'); resolve(); };
                const s = signal();
                if (s.aborted) done();
                else s.addEventListener('abort', done);
            });
            return [{ n }];
        }
    }";
    let graph = |n| json!({"nodes":{"job":{"kind":"job","values":{"n":n}}}});
    let mut live = lab.live(&[("job", job)], graph(0));
    live.begin();
    lab.logs(1);
    live.update(graph(3));
    lab.create("go");
    assert_eq!(lab.logs(2), "0 stop ");
    live.step();
    live.step();
    assert_eq!(live.read("job"), json!({"n":3}));
    assert_eq!(lab.log(), "0 stop 3 ");
}

#[test]
fn changing_a_watched_file_aborts_the_pending_reader() {
    let lab = Lab::new();
    let job = "export default class {
        static test = 'out n:number';
        async execute() {
            watchFile('go');
            if (!existsSync('go')) {
                await new Promise(resolve => {
                    signal().addEventListener('abort', () => { log('stop'); resolve(); });
                    log('start');
                });
                return [{ n: -1 }];
            }
            return [{ n: 7 }];
        }
    }";
    let mut live = lab.live(&[("job", job)], json!({"nodes":{"job":{"kind":"job"}}}));
    assert!(live.look().pending);
    lab.logs(1);
    lab.create("go");
    until(|| !live.look().pending);
    assert_eq!(lab.log(), "start stop ");
    live.tick = Some(0);
    assert_eq!(live.read("job"), json!({"n":null}));
    live.step();
    assert_eq!(live.read("job"), json!({"n":7}));
}

#[test]
fn a_failed_run_clears_the_outputs_and_the_next_value_can_succeed() {
    let lab = Lab::new();
    let cases = [
        ("rejects", "await 0; throw Error('no answer');", "no answer"),
        ("throws", "throw Error('broken');", "broken"),
        (
            "mistypes",
            "return [{ n: 'x' }];",
            "expected number, got string",
        ),
    ];
    let sources = cases.map(|(kind, body, _)| {
        let source = format!(
            "export default class {{
                fail = false;
                static test = 'fields fail:boolean; in fail; out n:number';
                async execute([{{ fail }}]) {{
                    log('{kind}');
                    if (fail) {{ {body} }}
                    return [{{ n: 1 }}];
                }}
            }}"
        );
        (kind, source)
    });
    let mut nodes: Vec<_> = sources.iter().map(|(k, s)| (*k, s.as_str())).collect();
    let plain = "export default class { static test = 'out n:number'; execute() { return Promise.resolve([{ n: 1 }]); } }";
    nodes.push(("plain", plain));
    nodes.push((
        "yields",
        "export default class { static test = 'out n:number'; *execute() { yield [{ n: 1 }]; } }",
    ));
    let graph = |fail: bool| {
        let cases = cases.iter().map(|(kind, ..)| {
            let node = json!({"kind":kind,"values":{"fail":fail}});
            (*kind, node)
        });
        let mut nodes: Value = cases.collect();
        nodes["plain"] = json!({"kind":"plain"});
        nodes["yields"] = json!({"kind":"yields"});
        json!({"nodes":nodes})
    };
    let mut live = lab.live(&nodes, graph(false));
    let mut runs = 0;
    for fail in [false, true, false] {
        live.update(graph(fail));
        live.step();
        live.settle();
        for _ in 0..50 {
            live.step();
        }
        runs += cases.len();
        assert_eq!(lab.logs(runs).split_whitespace().count(), runs);
        for (id, _, error) in cases {
            assert_eq!(
                live.read(id),
                json!({"n":if fail { None } else { Some(1) }})
            );
            let message = live.error(id);
            if fail {
                assert!(message.contains(error), "{message}");
            } else {
                assert_eq!(message, "");
            }
        }
    }
    assert_eq!(live.read("plain"), json!({"n":null}));
    assert_eq!(
        live.error("plain"),
        "execute: expected a list of output records"
    );
    assert_eq!(live.read("yields"), json!({"n":null}));
    assert_eq!(
        live.error("yields"),
        "execute: expected a list of output records"
    );
}

#[test]
fn an_async_run_waits_for_each_row_and_keeps_the_clock() {
    let lab = Lab::new();
    let list = "export default class { static test = 'out x:number[]'; execute() { return [{ x: [2, 4].map(x => x + performance.now()) }]; } }";
    let plain = "export default class {
        static test = 'in x:number; out n:number';
        async execute(rows) {
            const result = [];
            for (const { x } of rows) {
                log('start' + x);
                await file('go');
                log('end' + x);
                result.push({ n: x + performance.now() });
            }
            return result;
        }
    }";
    let next = "export default class {
        static test = 'in n:number; out n:number';
        execute(rows) { return rows.map(({ n }) => ({ n: 10 * n })); }
    }";
    let mut live = lab.live(&[("list", list),("plain", plain),("next", next)],json!({"nodes":{
        "a":{"kind":"list"},"b":{"kind":"plain","inputs":{"x":"a.x"}},"c":{"kind":"next","inputs":{"n":"b.n"}}
    }}));
    live.begin();
    assert_eq!(lab.logs(1), "start2 ");
    assert!(live.busy("b"));
    lab.create("go");
    for n in 0..3 {
        live.step();
        assert_eq!(
            json!(live.columns("c")),
            json!({"n":[10*(2*n+2),10*(2*n+4)]})
        );
    }
    assert_eq!(
        lab.log(),
        "start2 end2 start4 end4 start3 end3 start5 end5 start4 end4 start6 end6 "
    );
}

#[test]
fn a_deleted_consumer_never_starts_when_its_input_arrives() {
    let lab = Lab::new();
    let source = "export default class {
        static test = 'out n:number';
        async execute() { log('waiting'); await file('go'); return [{ n: 1 }]; }
    }";
    let sink = "export default class { static test = 'in n:number'; async execute([{ n }]) { log(n); return [{}]; } }";
    let mut live = lab.live(
        &[("source", source), ("sink", sink)],
        json!({"nodes":{
            "source":{"kind":"source"},
            "sink":{"kind":"sink","inputs":{"n":"source.n"}}
        }}),
    );
    live.begin();
    lab.logs(1);
    live.update(json!({"nodes":{"source":{"kind":"source"}}}));
    lab.create("go");
    assert_eq!(live.step().tick, Some(0));
    assert_eq!(live.read("source"), json!({"n":1}));
    assert_eq!(lab.log(), "waiting ");
}

#[test]
fn a_reset_a_removal_and_the_end_of_the_graph_stop_a_run() {
    let lab = Lab::new();
    let job = "export default class {
        static test = 'out n:number';
        async execute() {
            log('start');
            await new Promise(resolve => signal().addEventListener('abort', () => { log('stop'); resolve(); }));
            return [{ n: 1 }];
        }
    }";
    let graph = json!({"nodes":{"job":{"kind":"job"}}});
    let mut live = lab.live(&[("job", job)], graph.clone());
    let mut expected = String::new();
    let mut started = |live: &mut Live, lab: &Lab| {
        live.begin();
        expected += "start ";
        until(|| {
            let log = lab.log();
            if log.len() < expected.len() {
                assert!(live.look().pending);
                return Err(log);
            }
            assert_eq!(log, expected);
            Ok(())
        });
        expected += "stop ";
        expected.clone()
    };
    let log = started(&mut live, &lab);
    live.graph.reset().unwrap();
    assert_eq!(lab.logs(2), log);
    let log = started(&mut live, &lab);
    live.update(json!({"nodes":{}}));
    assert_eq!(lab.logs(4), log);
    assert_eq!(live.step().tick, Some(0));
    live.update(graph.clone());
    let log = started(&mut live, &lab);
    let mut faster = graph.clone();
    faster["ticks"] = json!(2000);
    live.update(faster);
    assert_eq!(lab.logs(6), log);
    let log = started(&mut live, &lab);
    drop(live);
    until(|| lab.log() == log);
}

#[test]
fn a_run_reads_the_time_of_the_tick_that_started_it() {
    let lab = Lab::new();
    let late = "const late = () => globalThis[Symbol.for('gemma.media')].lateMesh({ ms: number() }, () => ({ ms: [performance.now()] }), 1);";
    let job = format!(
        "{late} export default class {{
            run = 0;
            static test = 'fields run:number; in run; out late:mesh(ms:number) times:vector2';
            async execute([{{ run }}]) {{
                const before = performance.now();
                await file('go' + run);
                return [{{ late: late(), times: [before, performance.now()] }}];
            }}
        }}"
    );
    let graph = |run: u32| json!({"nodes":{"job":{"kind":"job","values":{"run":run}}}});
    let check = |live: &mut Live, tick: u8| {
        live.settle();
        assert_eq!(live.read("job")["times"], json!([tick, tick]));
        let late = live.graph.read_buffer("job", "late", Some("ms"));
        assert_eq!(late.unwrap(), MediaBuffer::F32(vec![tick.into()]));
    };
    let mut live = lab.live(&[("job", &job)], graph(0));
    lab.create("go0");
    live.begin();
    check(&mut live, 0);
    while live.tick < Some(24) {
        live.step();
    }
    live.update(graph(1));
    live.begin();
    for _ in 0..3 {
        let progress = live.graph.advance_to(Duration::from_millis(99), 1).unwrap();
        assert!(progress.pending && progress.tick == Some(24));
    }
    lab.create("go1");
    check(&mut live, 25);
}

#[test]
fn a_failed_send_does_not_consume_the_trigger() {
    let lab = Lab::new();
    let send = "export default class {
        text = '';
        send = 0;
        static test = 'fields text:string send:number; in text send; out sent:string';
        count = 0;
        sent = null;
        async execute([{ text, send }]) {
            this.before ??= send;
            if (send !== this.before) {
                log(text);
                if (text === 'bad') throw Error('refused');
                this.sent = ++this.count + text;
                this.before = send;
            }
            return [{ sent: this.sent }];
        }
    }";
    let graph = |text: &str, send: u32| {
        json!({"nodes":{"send":{
            "kind":"send",
            "values":{"text":text,"send":send}
        }}})
    };
    let mut live = lab.live(&[("send", send)], graph("a", 7));
    let mut set = |text: &str, send: u32| {
        live.update(graph(text, send));
        live.step();
        (
            live.read("send")["sent"].clone(),
            live.error("send").is_empty(),
        )
    };
    assert_eq!(set("a", 7), (json!(null), true));
    assert_eq!(set("b", 7), (json!(null), true));
    assert_eq!(set("b", 8), (json!("1b"), true));
    assert_eq!(set("bad", 8), (json!("1b"), true));
    assert_eq!(set("bad", 9), (json!(null), false));
    assert_eq!(set("c", 9), (json!("2c"), true));
    assert_eq!(set("d", 9), (json!("2c"), true));
    assert_eq!(set("d", 10), (json!("3d"), true));
    assert_eq!(lab.log(), "b bad c d ");
}

#[test]
fn compiled_graphs_and_single_executions_wait_for_the_result() {
    let lab = Lab::within(LONG);
    let job = "export default class {
        n = 1;
        static test = 'fields n:number; in n; out depth:texture n:number';
        async execute([{ n }]) {
            log(exporting() && n);
            if (n < 0) throw Error('negative');
            await Bun.sleep(5);
            return [{ depth: { width: 2, height: 1, data: new Float32Array([n, 2]) }, n: 2 * n }];
        }
    }";
    let timed = "export default class {
        static test = 'in n:number; out ms:number';
        async execute(rows) { await 0; return rows.map(({ n }) => ({ ms: n + performance.now() })); }
    }";
    let list = "export default class { static test = 'out n:number[]'; execute() { return [{ n: [0, 1].map(i => performance.now() + i) }]; } }";
    let mut engine = lab.engine(&[("job", job), ("timed", timed), ("list", list)]);
    let values = |n: i32| serde_json::from_value(json!({"n":n})).unwrap();
    let samples = |n: f32| MediaBuffer::F32(vec![n, 2.]);
    let run = |engine: &mut Engine, n| engine.execute("job", &Default::default(), &values(n));
    assert_eq!(run(&mut engine, 3).unwrap()["n"][0], 6);
    assert!(
        run(&mut engine, -1)
            .unwrap_err()
            .to_string()
            .contains("negative")
    );
    assert_eq!(run(&mut engine, 4).unwrap()["n"][0], 8);
    assert_eq!(
        engine.read_buffer("job", "depth", Some("r32f")).unwrap(),
        samples(4.)
    );
    assert_eq!(lab.log(), "3 -1 4 ");

    let graph = json!({"nodes":{
        "job":{"kind":"job","values":{"n":5}},
        "timed":{"kind":"timed","inputs":{"n":"list.n"}},
        "list":{"kind":"list"}
    }});
    let mut graph = engine.compile(&plan(graph)).unwrap();
    for ms in 0..3 {
        let outputs = graph.run().unwrap();
        assert_eq!(
            (&outputs["job"]["n"], &outputs["timed"]["ms"]),
            (&json!([10]), &json!([2 * ms, 2 * ms + 1]))
        );
    }
    for ms in [700, 20] {
        let outputs = graph.run_at(Duration::from_millis(ms)).unwrap();
        assert_eq!(outputs["timed"]["ms"], json!([2 * ms, 2 * ms + 1]));
    }
    assert_eq!(
        graph.read_buffer("job", "depth", Some("r32f")).unwrap(),
        samples(5.)
    );
    assert_eq!(lab.log(), "3 -1 4 5 5 ");
}

#[test]
fn an_async_run_returns_the_same_handles_for_old_data() {
    let lab = Lab::new();
    let source =
        "export default class {
        static test = 'out mesh:mesh(position:vector3) picture:texture empty:points(position:vector3)';
        execute() { return [{
            mesh: { position: [1, 2, 3, 4, 5, 6, 7, 8, 9], label: { kind: 'mesh' } },
            empty: { length: 0, position: [], weight: [], label: 'empty' },
            picture: { width: 1, height: 1, label: 'picture', data: () => new Uint8Array([9, 8, 7, 255]) },
        }]; }
    }";
    let job = "export default class {
        scale = 2;
        static test = 'fields scale:number; in scale mesh:mesh(position:vector3) picture:texture empty:points(position:vector3); out mesh:mesh(position:vector3) same:mesh(position:vector3) red:number data:record(picture:texture,text:string)';
        async execute([{ mesh, picture, empty, scale }]) {
            const position = mesh.position.map(n => n * scale);
            const [red] = picture.data;
            return [{
                mesh: { position }, same: mesh, red: red / 255,
                data: { picture, text: '\\0 5', labels: [mesh.label.kind, picture.label, empty.label, empty.position.length + empty.weight.length] },
            }];
        }
    }";
    let watch = "export default class { static test = 'in same:unknown'; execute([{ same }]) { log(same ? 'mesh' : 'none'); return [{}]; } }";
    let graph = |scale: f32| {
        json!({"nodes":{
            "source":{"kind":"source"},
            "watch":{"kind":"watch","inputs":{"same":"job.same"}},
            "job":{
                "kind":"job",
                "inputs":{"mesh":"source.mesh","picture":"source.picture","empty":"source.empty"},
                "values":{"scale":scale}
            }
        }})
    };
    let nodes = [("source", source), ("job", job), ("watch", watch)];
    let mut live = lab.live(&nodes, graph(2.));
    for scale in [2., 10.] {
        live.update(graph(scale));
        live.step();
        live.settle();
        let outputs = live.read("job");
        assert_eq!(live.error("job"), "");
        let position = live.graph.read_buffer("job", "mesh", Some("position"));
        assert_eq!(
            position.unwrap(),
            MediaBuffer::F32((1..=9).map(|n| n as f32 * scale).collect())
        );
        assert_eq!(outputs["red"], 9. / 255.);
        assert_eq!(outputs["data"]["text"], "\0 5");
        assert_eq!(
            outputs["data"]["labels"],
            json!(["mesh", "picture", "empty", 0])
        );
        let source = live.read("source");
        assert_eq!(outputs["same"], source["mesh"]);
        assert_eq!(outputs["data"]["picture"], source["picture"]);
    }
    assert_eq!(lab.log(), "mesh ");
}

#[test]
fn an_async_run_leaves_media_lazy_until_the_first_read() {
    let lab = Lab::new();

    let source = "export default class {
            static test = 'out mesh:mesh(x:vector3) picture:texture';
            execute() { return [{
            mesh: globalThis[Symbol.for('gemma.media')].lateMesh({ x: vector(3) }, () => { log('mesh'); return { x: [1, 2, 3] }; }, 1),
            picture: { width: 2, height: 2, data: () => { log('picture'); return new Uint8Array(16); } },
        }]; }
        }";
    let job = "export default class {
            scale = 1;
            static test = 'fields scale:number; in mesh:mesh(x:vector3) picture:texture scale; out mesh:mesh(x:vector3) picture:texture scaled:mesh(x:vector3)';
            async execute([given]) {
                if (!given.mesh) return [{ mesh: null, picture: null, scaled: null }];
                const { mesh, scale } = given;
                const columns = () => ({ x: mesh.x.map(x => x * scale) });
                return [{ mesh: given.mesh, picture: given.picture, scaled: globalThis[Symbol.for('gemma.media')].lateMesh({ x: vector(3) }, columns, 1) }];
            } }";
    let graph = |scale: f32| {
        json!({"nodes":{
            "source":{"kind":"source"},
            "a":{
                "kind":"job",
                "inputs":{"mesh":"source.mesh","picture":"source.picture"},
                "values":{"scale":scale}
            },
            "b":{
                "kind":"job",
                "inputs":{"mesh":"a.scaled","picture":"a.picture"},
                "values":{"scale":scale}
            }
        }})
    };
    let mut live = lab.live(&[("source", source), ("job", job)], graph(2.));
    for scale in [2., 10.] {
        live.update(graph(scale));
        live.step();
        live.settle();
        live.settle();
        let [source, a, b] = ["source", "a", "b"].map(|id| live.read(id));
        assert!(live.graph.errors().is_empty(), "{:?}", live.graph.errors());
        assert_eq!(
            [&a["mesh"], &a["picture"]],
            [&source["mesh"], &source["picture"]]
        );
        assert_eq!(
            [&b["mesh"], &b["picture"]],
            [&a["scaled"], &source["picture"]]
        );
        for (id, factor) in [("a", scale), ("b", scale * scale)] {
            let x = live.graph.read_buffer(id, "scaled", Some("x")).unwrap();
            assert_eq!(x, MediaBuffer::F32([1., 2., 3.].map(|n| n * factor).into()));
        }
        assert_eq!(lab.log(), "mesh ");
    }
}

#[test]
fn a_busy_card_gets_the_samples_of_its_ports() {
    let port = "const late = n => ({ mesh: globalThis[Symbol.for('gemma.media')].lateMesh({ x: number() }, () => ({ x: [n] }), 1) });";
    let source = format!(
        "{port} export default class {{ static test = 'out mesh:mesh(x:number)'; execute() {{ return [late(5)]; }} }}"
    );
    for (reads, shown) in [
        ("x(given)", ["true:5", "false:5"]),
        ("x(outputs.mesh)", ["true:none", "false:6"]),
        (
            "outputs.mesh && Object.hasOwn(outputs.mesh, 'x') ? 1 : undefined",
            ["true:undefined", "false:1"],
        ),
    ] {
        let lab = Lab::new();
        let job = format!(
            "{port} export default class {{
                static test = 'in given:mesh(x:number); out mesh:mesh(x:number)';
                async execute() {{ await file('go'); return [late(6)]; }}
                display({{ given }}) {{ const outputs = all().outputs[0] ?? {{}};
                    const x = mesh => mesh ? mesh.x[0] : 'none';
                    return gp.text(String({reads}));
                }}
            }}"
        );
        let graph = json!({"nodes":{
            "source":{"kind":"source"},
            "job":{"kind":"job","inputs":{"given":"source.mesh"}}
        }});
        let mut live = lab.live(&[("source", &source), ("job", &job)], graph);
        let mut presenter = Presenter::default();
        let mut show = |live: &mut Live, text: &str| {
            let draw = live.graph.prepare_preview(&["job".into()], None, false);
            let display = &draw(&mut presenter).unwrap().displays["job"];
            assert_eq!(
                format!(
                    "{}:{}",
                    display["busy"] == true,
                    display["card"]["root"]["text"].as_str().unwrap()
                ),
                text,
                "{reads}: {display}"
            );
            assert_eq!(display.get("busy").is_some(), live.busy("job"));
        };
        live.begin();
        show(&mut live, shown[0]);
        lab.create("go");
        live.settle();
        show(&mut live, shown[1]);
    }
}

#[test]
fn a_card_shows_the_last_report_of_a_run_and_why_it_failed_even_in_a_pause() {
    let lab = Lab::new();
    let job = "export default class {
        go = 0;
        static test = 'fields go:number; in go; out n:number';
        async execute([{ go }]) {
            if (go) return [{ n: 1 }];
            for (const last of [3, 500]) {
                for (let done = 0; done <= last; done++) report({ done });
                await file('go' + last);
            }
            throw RangeError('no luck');
        }
        display() { return gp.text([reported().done, nodeError()].join(':')); }
    }";
    let node = |go| json!({"nodes":{"job":{"kind":"job","values":{"go":go}}}});
    let mut live = lab.live(&[("job", job)], node(0));
    let mut presenter = Presenter::default();
    let describe = |display: &Value| {
        format!(
            "{}:{}",
            display["busy"] == true,
            display["card"]["root"]["text"].as_str().unwrap()
        )
    };
    let mut card = String::new();
    let mut await_card = |live: &mut Live, text: &str| {
        let mut changed = false;
        until(|| {
            changed |= live.look().io_changed;
            let draw = live.graph.prepare_preview(&["job".into()], None, false);
            if let Some(display) = draw(&mut presenter).unwrap().displays.get("job") {
                card = describe(display);
            }
            let frame = look(&mut live.graph, &["job".into()], None);
            let shown = describe(&frame.displays["job"]);
            if changed && card.starts_with(text) && shown.starts_with(text) {
                Ok(())
            } else {
                Err(format!("{changed} {text}: {card}"))
            }
        });
    };
    live.begin();
    await_card(&mut live, "true:3:");
    lab.create("go3");
    await_card(&mut live, "true:500:");
    lab.create("go500");
    await_card(&mut live, "false:500:no luck");
    live.update(node(1));
    await_card(&mut live, "false::");
}

#[test]
fn an_input_that_cannot_be_made_is_no_run_to_remember() {
    let lab = Lab::new();
    let source =
        "export default class {
        fail = false;
        static test = 'fields fail:boolean; in fail; out mesh:mesh(x:number)';
        execute([{ fail }]) {
            const columns = () => { if (fail) throw Error('no mesh'); return { x: [1] }; };
            return [{ mesh: globalThis[Symbol.for('gemma.media')].lateMesh({ x: number() }, columns, 1) }];
        }
    }";
    let job = "export default class {
        static test = 'in mesh:mesh(x:number); out runs:number';
        count = 0;
        async execute([{ mesh }]) { this.count += mesh.x[0]; return [{ runs: this.count }]; }
    }";
    let graph = |fail: bool| {
        json!({"nodes":{
            "source":{"kind":"source","values":{"fail":fail}},
            "job":{"kind":"job","inputs":{"mesh":"source.mesh"}}
        }})
    };
    let mut live = lab.live(&[("source", source), ("job", job)], graph(false));
    for (fail, runs) in [(false, Some(1)), (true, None), (false, Some(2))] {
        live.update(graph(fail));
        live.step();
        live.settle();
        assert_eq!(live.read("job"), json!({"runs":runs}));
        let failed = live.graph.errors().values().any(|e| e.contains("no mesh"));
        assert_eq!(failed, fail, "{:?}", live.graph.errors());
    }
}

#[test]
fn an_async_run_receives_a_picture_inside_a_record() {
    let lab = Lab::new();
    let source = "export default class {
        static test = 'out picture:texture';
        execute() { return [{ picture: { width: 1, height: 1, data: Uint8Array.of(7), desk: 'wood' } }]; }
    }";
    let spread = "export default class {
        static test = 'in picture:texture; out copy:record(width:number)';
        execute(rows) { return rows.map(({ picture }) => ({ copy: { ...picture, tag: 6 } })); }
    }";
    let job = "export default class {
        static test = 'in copy:record(width:number); out picture:texture info:unknown';
        async execute([{ copy }]) { return [{ picture: copy, info: [copy.data[0], copy.tag, copy.desk] }]; }
    }";
    let kinds = [("source", source), ("spread", spread), ("job", job)];
    let mut live = lab.live(
        &kinds,
        json!({"nodes":{
            "a":{"kind":"source"}, "b":{"kind":"spread","inputs":{"picture":"a.picture"}},
            "c":{"kind":"job","inputs":{"copy":"b.copy"}}
        }}),
    );
    live.step();
    live.settle();
    assert_eq!(live.read("c")["info"], json!([7, 6, "wood"]));
}

#[test]
fn a_run_asked_for_again_knows_it_for_every_item_and_so_does_the_run_that_replaces_it() {
    let lab = Lab::new();
    let list = "export default class { static test = 'out all:number[]'; execute() { return [{ all: [4, 5] }]; } }";
    let job = "export default class {
        ends = true;
        static test = 'fields ends:boolean; in ends x:number; out n:number';
        async execute(rows) {
            for (const { x } of rows) log((exporting() || (again() ? 'again' : 'first')) + x);
            if (!rows[0].ends) await new Promise(resolve => signal().addEventListener('abort', resolve));
            return rows.map(({ x }) => ({ n: x }));
        }
    }";
    let graph = |ends: bool| {
        json!({"nodes":{
            "list":{"kind":"list"},
            "job":{"kind":"job","inputs":{"x":"list.all"},"values":{"ends":ends}}
        }})
    };
    let mut live = lab.live(&[("list", list), ("job", job)], graph(true));
    live.step();
    live.settle();
    live.ask_again("job");
    live.step();
    live.settle();
    assert_eq!(lab.log(), "first4 first5 again4 again5 ");
    live.update(graph(false));
    live.ask_again("job");
    live.begin();
    lab.logs(5);
    live.update(graph(true));
    live.step();
    live.step();
    assert!(
        lab.log().ends_with("again4 again5 again4 again5 "),
        "{}",
        lab.log()
    );
}

#[test]
fn a_changed_file_refreshes_the_whole_list_even_in_a_pause() {
    let lab = Lab::new();
    let names = "export default class { all = []; static test = 'fields all:string[]; in all; out all:string[]'; execute(rows) { return rows; } }";
    let job = "import { readFileSync } from 'node:fs';
        export default class {
        static test = 'in name:string; out text:string';
        async execute(rows) {
            return rows.map(({ name }) => {
                watchFile(name);
                log(name);
                return { text: existsSync(name) ? readFileSync(name, 'utf8') : null };
            });
        }
    }";
    fs::write(lab.path("a"), "1").unwrap();
    fs::write(lab.path("b"), "2").unwrap();
    let graph = |names: &[&str]| {
        json!({"nodes":{
            "names":{"kind":"names","values":{"all":names}},
            "job":{"kind":"job","inputs":{"name":"names.all"}}
        }})
    };
    let mut live = lab.live(&[("names", names), ("job", job)], graph(&["a", "b", "c"]));
    live.step();
    live.settle();
    assert_eq!(json!(live.columns("job")), json!({"text":["1", "2", null]}));
    let expect = |live: &mut Live, text: Value, log: &str| {
        until(|| {
            if json!(live.columns("job")) == json!({ "text": text }) {
                return Ok(());
            }
            let progress = live.look();
            assert!(progress.look.is_some() || progress.running > 0, "{log}");
            Err(lab.log())
        });
        assert_eq!(lab.log(), log);
    };
    fs::write(lab.path("b"), "two").unwrap();
    expect(&mut live, json!(["1", "two", null]), "a b c a b c ");
    fs::write(lab.path("c"), "3").unwrap();
    expect(&mut live, json!(["1", "two", "3"]), "a b c a b c a b c ");

    live.update(graph(&["c", "a", "b", "a"]));
    live.step();
    live.settle();
    let moved = json!({"text":["3", "1", "two", "1"]});
    assert_eq!(json!(live.columns("job")), moved);

    let all = lab.log().split_whitespace().count() + 4;
    let away = tempfile::tempdir_in("target").unwrap();
    let [old, new] = [lab.0.path(), away.path()].map(|path| path.real().unwrap());
    let new = new.join("renamed");
    live.graph.aside(true);
    fs::rename(&old, &new).unwrap();
    live.graph.move_to(&old, &new, false).unwrap();
    until(|| {
        live.look();
        assert_eq!(json!(live.columns("job")), moved);
        let log = fs::read_to_string(new.join("log")).unwrap();
        let runs = log.split_whitespace().count();
        if runs < all { Err(runs) } else { Ok(()) }
    });
}

#[test]
fn async_nodes_refresh_on_request_and_save_only_when_triggered() {
    let forecast = include_str!("fixtures/forecast.js");
    let save = include_str!("fixtures/save.js");

    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/forecast", server.local_addr().unwrap());
    std::thread::spawn(move || {
        for (count, stream) in server.incoming().enumerate() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];
            let size = stream.read(&mut request).unwrap();
            let request = String::from_utf8_lossy(&request[..size]);
            let text = format!("{count} {}", request.split_whitespace().nth(1).unwrap());
            let head = format!("Connection: close\r\nContent-Length: {}", text.len());
            write!(stream, "HTTP/1.1 200 OK\r\n{head}\r\n\r\n{text}").unwrap();
        }
    });

    let lab = Lab::new();
    let source = "export default class {
        text = 'one';
        save = 0;
        static test = 'fields text:string save:number; in text save; out text:string save:number';
        execute(given) { return given; }
    }";
    let nodes = [("forecast", forecast), ("save", save), ("source", source)];
    let graph = |text: &str, save: i32| {
        json!({"nodes":{
            "forecast":{"kind":"forecast","args":{"address":address}},
            "source":{"kind":"source","values":{"text":text,"save":save}},
            "save":{
                "kind":"save",
                "inputs":{"text":"source.text","save":"source.save"},
                "args":{"file":lab.path("notes.txt")}
            }
        }})
    };
    let written = || fs::read_to_string(lab.path("notes.txt")).unwrap_or_default();
    let mut live = lab.live(&nodes, graph("one", 0));
    for (again, count, text, save, file) in [
        (false, 0, "one", 0, ""),
        (true, 1, "two", 0, ""),
        (false, 1, "two", 1, "two"),
        (true, 2, "three", 1, "two"),
    ] {
        live.update(graph(text, save));
        if again {
            live.ask_again("forecast");
        }
        live.step();
        live.settle();
        let forecast = json!({"text": format!("{count} /forecast?day=0")});
        assert_eq!(live.read("forecast"), forecast, "{:?}", live.graph.errors());
        assert_eq!(written(), file);
    }
    assert_eq!(live.read("save"), json!({"saved": 1}));
    let frame = look(&mut live.graph, &["forecast".into()], None);
    assert_eq!(frame.displays["forecast"].get("error"), None);
}

#[cfg(unix)]
const SHOUT: &str = r#"
    import { dlopen, ptr } from "bun:ffi";
    import { fstatSync } from "node:fs";
    const libc = { darwin: "libSystem.B.dylib", freebsd: "libc.so.7" }[process.platform] ?? "libc.so.6";
    const { write } = dlopen(libc, { write: { args: ["i32", "ptr", "u64"], returns: "i64" } }).symbols;
    const shout = text => {
        const bytes = Buffer.from(text);
        if (Number(write(1, ptr(bytes), bytes.length)) !== bytes.length) throw Error("lost " + text);
        const [out, err] = [1, 2].map(fd => fstatSync(fd));
        return out.dev === err.dev && out.ino === err.ino;
    };
"#;

#[cfg(unix)]
#[test]
fn native_output_never_reaches_the_responses() {
    let lab = Lab::new();
    let main = format!(
        r#"{SHOUT}
        const code = `{SHOUT} shout("line of a worker\\n"); postMessage(shout("j part of a worker "));`;
        const worker = new Worker(URL.createObjectURL(new Blob([code], {{ type: "text/javascript" }})));
        const answer = await new Promise((resolve, reject) => {{
            worker.onmessage = ({{ data }}) => resolve(data);
            worker.onerror = reject;
        }});
        worker.terminate();
        export default class {{
            static test = 'out n:number calm:unknown big:texture';
            execute() {{
            const calm = [answer, shout("line\n"), shout("m12\n"), shout("j part ")];
            const child = Bun.spawnSync(["sh", "-c", "printf 'e part of a child '"], {{ stdio: ["ignore", "inherit", "inherit"] }});
            console.log("console");
            const big = {{ width: 600, height: 500, data: new Float32Array(300_000).fill(performance.now()) }};
            return [{{ n: performance.now(), calm: [...calm, child.success], big }}];
        }}
        }}"#
    );
    let thread = format!(
        r#"{SHOUT}
        export default class {{
            n = 0;
            static test = 'fields n:number; in n; out n:number calm:unknown';
            async execute([{{ n }}]) {{
            const calm = [shout("line of a thread\n"), shout("j part of a thread ")];
            await Bun.sleep(1);
            return [{{ n: 2 * n, calm: [...calm, shout("b7\n")] }}];
        }}
        }}"#
    );
    let graph = json!({"nodes":{
        "main":{"kind":"main"},
        "thread":{"kind":"thread","values":{"n":21}}
    }});
    let mut live = lab.live(&[("main", &main), ("thread", &thread)], graph);
    for _ in 0..5 {
        live.step();
        live.settle();
        assert_eq!((live.error("main"), live.error("thread")), ("", ""));
        let tick = live.tick.unwrap();
        let main = live.read("main");
        assert_eq!(main["n"], tick);
        assert_eq!(main["calm"], json!([true, true, true, true, true]));
        assert_eq!(
            live.graph.read_buffer("main", "big", Some("r32f")).unwrap(),
            MediaBuffer::F32(vec![tick as f32; 300_000])
        );
        assert_eq!(
            live.read("thread"),
            json!({"n":42,"calm":[true, true, true]})
        );
    }
}

#[cfg(unix)]
#[test]
fn a_dead_process_is_noticed_while_its_child_still_has_the_output() {
    let lab = Lab::new();
    let source = "export default class {
        die = false;
        static test = 'fields die:boolean; in die; out n:number';
        execute([{ die }]) {
            if (die) {
                Bun.spawn(['sleep', '90'], { stdio: ['ignore', 'inherit', 'ignore'] }).unref();
                process.kill(process.pid, 'SIGKILL');
                for (;;) {}
            }
            return [{ n: performance.now() }];
        }
    }";
    let graph = |die: bool| json!({"nodes":{"node":{"kind":"node","values":{"die":die}}}});
    let mut live = lab.live(&[("node", source)], graph(false));
    live.step();
    live.update(graph(true));
    let start = std::time::Instant::now();
    let error = live.graph.step().unwrap_err().to_string();
    assert!(start.elapsed() < LONG, "{:?}", start.elapsed());
    assert!(error.contains("crashed"), "{error}");
    live.update(graph(false));
    live.step();
    let tick = live.tick.unwrap();
    assert_eq!(live.read("node")["n"], tick);
}

#[test]
fn a_node_can_turn_into_another_kind_with_the_same_code() {
    let lab = Lab::new();
    let module = lab.path("shared.js");
    let source = "export const node = class {
        n = 1;
        static test = 'fields n:number; in n; out n:number';
        async execute(rows) { return rows; }
    };";
    fs::write(&module, source).unwrap();
    let module = module.real().unwrap();
    let shared = format!("export {{ node as default }} from {module:?};");
    let graph = |kind: &str, n: u32| json!({"nodes":{"job":{"kind":kind,"values":{"n":n}}}});
    let mut engine = lab.engine(&[]);
    let signature = crate::fixture::signature(source).unwrap();
    for kind in ["first", "second"] {
        engine
            .register_signed_at(kind, &shared, None, Some(&signature))
            .unwrap();
    }
    let mut live = Live {
        graph: engine.live(&plan(graph("first", 1))).unwrap(),
        tick: None,
    };
    for (kind, n) in [("first", 1), ("second", 2)] {
        live.update(graph(kind, n));
        live.step();
        live.settle();
        assert_eq!((live.read("job"), live.error("job")), (json!({"n":n}), ""));
    }
}

#[test]
fn a_node_in_the_background_can_pass_and_process_samples() {
    let lab = Lab::new();
    let source = "import { internal } from '@gemma/core/internal.ts'; export default class { static test = ''; static [internal] = { saves: true }; async execute() { return [{}]; } }";
    let error = lab.engine(&[]).fixture("bad", source).unwrap_err();
    assert!(error.to_string().contains("has no saver"), "{error}");
    let nodes = [
        (
            "source",
            "export default class {
            static test = 'out s:sound';
            execute() { return [{
            s: {rate:44100, samples:Float32Array.of(1.25, -0.5), label:'one'} }]; }
        }",
        ),
        (
            "takes",
            "export default class {
            static test = 'in s:sound; out heard:unknown';
            async execute([{s}]) { await Promise.resolve();
                return [{heard:[s.rate, s.label, s.samples instanceof Float32Array, ...s.samples]}];
            }
        }",
        ),
    ];
    let graph = json!({"nodes":{
        "source":{"kind":"source"},
        "takes":{"kind":"takes","inputs":{"s":"source.s"}}
    }});
    let mut live = lab.live(&nodes, graph);
    live.step();
    live.settle();
    assert_eq!(
        live.read("takes")["heard"],
        json!([44100, "one", true, 1.25, -0.5])
    );
}

fn shy(nature: &str, late: &str) -> String {
    format!(
        "export default class {{
        static test = 'in i:number n:number; out runs:number';
        runs = 0;
        {nature}execute(rows) {{
            const {{ card }} = globalThis[Symbol.for('gemma.media')];
            if (rows.some(({{ i, n }}) => i === 1) && {late}) {{
                log('late');
                throw card.trouble('late');
            }}
            this.runs++;
            return rows.map(() => ({{ runs: this.runs }}));
        }} }}"
    )
}
const TRIO: (&str, &str) = (
    "trio",
    "export default class { static test = 'out i:number[]'; execute() { return [{ i: [0, 1, 2] }]; } }",
);

fn trio() -> Value {
    json!({
        "ticks": 100,
        "nodes": {
            "tick": {"kind":"tick"},
            "trio": {"kind":"trio"},
            "shy": {"kind":"shy","inputs":{"i":"trio.i","n":"tick.n"}}
        }
    })
}

#[test]
fn a_list_with_an_item_that_the_card_keeps_waiting_runs_whole_or_not_at_all() {
    for nature in ["", "async "] {
        let lab = Lab::new();
        let shy = shy(nature, "this.runs && !existsSync('come')");
        let mut live = lab.live(&[TICK, TRIO, ("shy", &shy)], trio()).graph;
        let mut tick = 0;
        let mut runs = |least: u64, log: &str| {
            until(|| {
                let time = Duration::from_millis(10 * tick);
                live.advance_to(time, 1).unwrap();
                live.refresh_at(&["shy".into()], time).unwrap();
                tick += 1;
                assert!(live.errors().is_empty(), "{:?}", live.errors());
                let runs = live.results()["shy"]["runs"].clone();
                let first = runs[0].as_u64().unwrap_or(0);
                assert!(
                    runs.is_null() || runs == json!([first, first, first]),
                    "{runs}"
                );
                let there = first >= least && lab.log().starts_with(log);
                if there { Ok(first) } else { Err(runs) }
            })
        };
        assert_eq!(runs(1, "late"), 1);
        lab.create("come");
        runs(3, "");
    }
}

#[test]
fn a_rehearsal_ends_when_the_card_is_still_at_work_for_an_async_node() {
    let lab = Lab::new();
    let shy = shy("async ", "true");
    let mut live = lab.live(&[TICK, TRIO, ("shy", &shy)], trio()).graph;
    let end = live.rehearse_to(Duration::from_millis(100), None);
    assert!(matches!(end, Err(Error::Late(_))), "{end:?}");
}

#[test]
fn a_step_can_wait_while_its_face_is_drawn_and_finishes_only_once() {
    let lab = Lab::new();
    let source = "export default class {
        static test = 'out n:number';
        async execute() {
            log('began');
            await file('go');
            return [{ n: 1 }];
        }
    }";
    let mut live = lab.live(&[("job", source)], json!({"nodes":{"job":{"kind":"job"}}}));
    let waiting = live.graph.try_step().unwrap();
    assert!(waiting.pending && waiting.next.is_none() && waiting.look.is_some());
    assert_eq!((waiting.tick, waiting.steps), (None, 0));
    lab.logs(1);
    assert!(live.busy("job"));
    assert!(live.graph.advance_to(Duration::ZERO, 1).unwrap().pending);
    lab.create("go");
    assert!(live.graph.settle(LONG).unwrap());
    let done = live.graph.advance_to(Duration::ZERO, 1).unwrap();
    assert_eq!((done.tick, done.steps), (Some(0), 1));
    live.tick = done.tick;
    assert_eq!(live.look().steps, 0);
    assert_eq!(lab.log(), "began ");
}

#[test]
fn a_step_waits_for_a_shader_of_an_async_node() {
    let lab = Lab::new();
    let source = "let tries = 0;
        export default class {
        static test = 'in n:number; out n:number';
        async execute([{ n }]) {
            const { card } = globalThis[Symbol.for('gemma.media')];
            if (n !== 1 || ++tries === 3) return [{ n }];
            throw card.trouble('late');
        }
    }";
    let graph =
        json!({"nodes":{"tick":{"kind":"tick"},"shy":{"kind":"shy","inputs":{"n":"tick.n"}}}});
    let mut live = lab.live(&[TICK, ("shy", source)], graph);
    live.step();
    for _ in 0..2 {
        let late = live.graph.step();
        assert!(matches!(late, Err(Error::Late(why)) if why.contains("still at work")));
        assert_eq!(live.look().tick, Some(0));
    }
    assert_eq!(live.step().tick, Some(1));
    assert_eq!(live.read("shy")["n"], 1);
}

#[test]
fn a_list_that_was_short_for_a_run_that_never_happened_has_all_its_rows_again() {
    let lab = Lab::new();
    let list = "export default class {
        n = [];
        static test = 'fields n:number[]; in n; out n:number[]';
        execute(rows) { return rows; }
    }";
    let slow = "export default class {
        static test = 'in n:number; out n:number';
        async execute(rows) {
            const { card } = globalThis[Symbol.for('gemma.media')];
            if (existsSync('late')) throw card.trouble('late');
            return rows.map(({ n }) => ({ n: 10 * n }));
        }
    }";
    let graph = |n: &[u32]| {
        json!({"nodes":{
            "list":{"kind":"list","values":{"n":n}},
            "slow":{"kind":"slow","inputs":{"n":"list.n"}}
        }})
    };
    let mut live = lab.live(&[("list", list), ("slow", slow)], graph(&[1, 2, 3]));
    let mut goes = |n: &[u32], ticks: usize| {
        live.update(graph(n));
        for _ in 0..ticks {
            let tick = live.tick.map_or(0, |tick| tick + 1);
            live.tick = Some(tick);
            live.look();
            assert!(live.graph.settle(LONG).unwrap());
        }
        live.columns("slow")["n"].clone()
    };
    assert_eq!(goes(&[1, 2, 3], 2), json!([10, 20, 30]));
    lab.create("late");
    assert_eq!(goes(&[4], 2), json!([10, 20, 30]));
    assert_eq!(goes(&[1, 2, 3], 1), json!([10, 20, 30]));
}

#[test]
fn optional_fields_stay_absent_in_an_async_run() {
    let lab = Lab::new();
    let source = r#"export default class {
        one = { ["__proto__"]: 3 };
        static test = 'fields one:record(__proto__:number,constructor?:number); in one; out rows:record(__proto__:number,constructor?:number)[] checked:number';
        async execute([{ one }]) {
            if (one.constructor !== undefined) throw "inherited";
            const checked = this.rows?.every(item => item.constructor === undefined) ? this.rows[0].__proto__ : null;
            this.rows = Array(64).fill(one);
            return [{ rows: this.rows, checked }];
        }
    }"#;
    let mut live = lab.live(
        &[("sample", source)],
        json!({"nodes":{"n":{"kind":"sample"}}}),
    );
    live.step();
    assert_eq!(live.read("n")["rows"][0]["__proto__"], 3);
    live.update(json!({"nodes":{"n":{"kind":"sample","values":{"one":{"__proto__":4}}}}}));
    live.step();
    assert_eq!(live.read("n")["checked"], 3);
}

#[test]
fn an_async_generator_keeps_its_node_instance() {
    let lab = Lab::new();
    let source = r#"export default class {
        #size = 7;
        n = this.#size;
        static test = 'fields n:number; in n; out result:number';
        async *execute([{ n }]) {
            await Promise.resolve();
            yield [{ result: n + this.#size }];
            return [{ result: this.#size }];
        }
    }"#;
    let mut live = lab.live(
        &[("sample", source)],
        json!({"nodes":{"n":{"kind":"sample"}}}),
    );
    live.step();
    assert_eq!(live.read("n"), json!({"result":14}));
    live.step();
    assert_eq!(live.read("n"), json!({"result":7}));
}

#[test]
fn a_yield_answers_this_tick_and_return_ends_a_turn() {
    let lab = Lab::new();
    let job = "export default class {
        n = 0;
        static test = 'fields n:number; in n; out value:number';
        async *execute([{ n }]) {
            log('start');
            await Bun.sleep(2);
            const [now] = yield [{ value: n }];
            yield [{ value: now.n + n }];
            return [{ value: n }];
        }
    }";
    let graph = |n| json!({"nodes":{"a":{"kind":"job","values":{"n":n}}}});
    let mut live = lab.live(&[("job", job)], graph(3));
    for (n, value) in [(3, 3), (4, 7), (5, 3), (6, 6), (7, 13)] {
        live.update(graph(n));
        live.step();
        assert_eq!(
            live.read("a"),
            json!({"value":value}),
            "{}",
            live.error("a")
        );
    }
    assert_eq!(lab.log(), "start start ");
}

#[test]
fn a_suspended_run_can_subscribe_to_the_fields_it_read_and_gets_closed_on_deletion() {
    let lab = Lab::new();
    let job = "export default class {
        n = 0;
        other = 0;
        static test = 'fields n:number other:number; in n other; out value:number';
        async *execute([{ n }]) {
            const stop = signal();
            try {
                for (let i=0;;i++) yield [{ value: n+i }];
            } finally {
                await Bun.sleep(5);
                log(n + ':' + stop.aborted);
            }
        }
    }";
    let graph = |n, other| json!({"nodes":{"a":{"kind":"job","values":{"n":n,"other":other}}}});
    let mut live = lab.live(&[("job", job)], graph(2, 0));
    live.step();
    live.update(graph(2, 1));
    live.step();
    assert_eq!(live.read("a"), json!({"value":3}));
    live.update(graph(8, 1));
    live.step();
    assert_eq!(lab.logs(1), "2:true ");
    assert_eq!(live.read("a"), json!({"value":8}));
    live.update(json!({"nodes":{}}));
    assert_eq!(lab.logs(2), "2:true 8:true ");
}

#[test]
fn a_signal_first_requested_after_a_yield_knows_what_changed() {
    let lab = Lab::new();
    let job = "export default class {
        n = 0;
        static test = 'fields n:number; in n; out value:number';
        async *execute([{ n }]) {
            yield [{ value: n }];
            log(signal().aborted);
            return [{ value: -1 }];
        }
    }";
    let graph = |n| json!({"nodes":{"a":{"kind":"job","values":{"n":n}}}});
    let mut live = lab.live(&[("job", job)], graph(3));
    live.step();
    live.update(graph(5));
    live.step();
    assert_eq!(lab.log(), "true ");
    assert_eq!(live.read("a"), json!({"value":3}));
    live.step();
    assert_eq!(live.read("a"), json!({"value":5}));
}

#[test]
fn only_a_marked_group_can_finish_a_tick_while_another_is_working() {
    let lab = Lab::new();
    let slow = "export default class {
        static test = 'in x:number; out n:number';
        async execute([{ x }]) {
            log('start');
            await file('go');
            return [{ n: x ?? -1 }];
        }
    }";
    let read = "export default class {
        static test = 'in a:number b:number; out n:number m:number';
        execute(rows) { return rows.map(({a,b}) => ({ n: a ?? -2, m: b ?? -3 })); }
    }";
    let nodes = [TICK, ("slow", slow), ("read", read)];
    let graph = json!({"nodes":{
        "clock":{"kind":"tick"},
        "g":{"independent":true,"inputs":{"x":"clock.n"},"outputs":{"one":"slow.n","two":"in.x"},
            "nodes":{"slow":{"kind":"slow","inputs":{"x":"in.x"}}}},
        "end":{"kind":"read","inputs":{"a":"g.one","b":"g.two"}}
    }});
    let mut live = lab.live(&nodes, graph.clone());
    assert!(live.play(0).pending);
    assert_eq!(lab.logs(1), "start ");
    for ms in [0, 12, 57, 150] {
        live.await_value(ms, "clock", json!({"n":ms}));
        assert_eq!(live.read("end"), json!({"n":-2,"m":-3}));
    }
    lab.create("go");
    assert!(live.graph.settle(LONG).unwrap());
    live.await_value(160, "end", json!({"n":-1,"m":-3}));
    live.await_value(200, "clock", json!({"n":200}));
    assert!(live.graph.settle(LONG).unwrap());
    live.await_value(205, "end", json!({"n":160,"m":160}));
    assert!(live.graph.errors().is_empty(), "{:?}", live.graph.errors());
    drop(live);
    let mut engine = lab.engine(&nodes);
    let mut film = engine.compile(&plan(graph)).unwrap();
    assert_eq!(
        crate::common::row(&film.run_at(Duration::ZERO).unwrap()["end"]),
        json!({"n":0,"m":0})
    );
}

#[test]
fn time_in_a_marked_group_begins_at_its_first_answer_and_includes_later_waits() {
    let lab = Lab::new();
    let slow = "export default class {
        static test = 'out n:number d:number i:number';
        async *execute() {
            for (let i=0;; i++) {
                log('turn' + i);
                await file('go' + i);
                yield [{ n: performance.now(), d: delta(), i }];
            }
        }
    }";
    let mut live = lab.live(
        &[TICK, ("slow", slow)],
        json!({"nodes":{
            "clock":{"kind":"tick"},
            "g":{"independent":true,"nodes":{"slow":{"kind":"slow"}}}
        }}),
    );
    assert!(live.play(0).pending);
    for (i, start, end, time, d) in [
        (0, 0, 700, 0, 0.),
        (1, 720, 900, 20, 0.02),
        (2, 950, 1330, 250, 0.23),
    ] {
        live.await_value(start, "clock", json!({"n":start}));
        lab.logs(i + 1);
        lab.create(&format!("go{i}"));
        assert!(live.graph.settle(LONG).unwrap());
        live.await_value(end, "clock", json!({"n":end}));
        let value = live.read("slow");
        assert!((value["n"].as_f64().unwrap() - f64::from(time)).abs() < 1e-9);
        assert_eq!(value["i"], i);
        assert!((value["d"].as_f64().unwrap() - d).abs() < 1e-10);
    }
    lab.create("go3");
    live.step();
    assert_eq!(live.read("slow"), json!({"n":251,"d":0.001,"i":3}));
}

#[test]
fn a_marked_group_can_pass_the_parent_and_use_its_own_last_value() {
    let lab = Lab::new();
    let slow = "export default class { static test = 'out n:number'; async execute() { await file('free'); return [{n:1}] } }";
    let fast = "export default class {
        static test = 'out n:number i:number';
        i = 0;
        execute() { return [{ n: performance.now(), i: this.i++ }]; }
    }";
    let mut live = lab.live(
        &[("fast", fast), ("slow", slow)],
        json!({"nodes":{
            "slow":{"kind":"slow"},
            "g":{"independent":true,"nodes":{"fast":{"kind":"fast"},"pair":{"kind":"fast"}}}
        }}),
    );
    for (index, at) in [0, 13, 99, 213].into_iter().enumerate() {
        assert!(live.play(at).pending);
        for id in ["fast", "pair"] {
            assert_eq!(live.read(id), json!({"n":at,"i":index}));
        }
    }
    lab.create("free");
    live.step();
    for id in ["fast", "pair"] {
        let read = live.read(id);
        assert_eq!(read["i"], 4);
        assert_eq!(read["n"], 214);
    }
}

#[test]
fn a_marked_group_shares_channels_when_its_whole_tick_is_ready() {
    let lab = Lab::new();
    let send = "import { write } from '@gemma/core'; export default class {
        static test = 'out n:number';
        async *execute() {
        for (let n = 1;; n++) {
            write('channel:test', n);
            log('started'+n);
            await file('go'+n);
            yield [{ n }];
        }
    }
    }";
    let receive = "import { read } from '@gemma/core'; export default class {
        static test = 'out value:number';
        execute() { return [{ value:read('channel:test') ?? -1 }]; }
    }";
    let mut live = lab.live(
        &[("send", send), ("receive", receive)],
        json!({"nodes":{
            "a":{"kind":"receive"},
            "g":{"independent":true,"nodes":{"b":{"kind":"send"}}}
        }}),
    );
    assert!(live.play(0).pending);
    live.await_value(0, "a", json!({"value":-1}));
    for (i, before) in [-1, 1].into_iter().enumerate() {
        lab.logs(i + 1);
        let time = (i as u64 + 1) * 10;
        assert!(live.play(time).pending);
        assert_eq!(live.read("a")["value"], before);
        lab.create(&format!("go{}", i + 1));
        assert!(live.graph.settle(LONG).unwrap());
        live.await_value(time + 1, "a", json!({"value":i+1}));
        if i == 0 {
            assert!(live.play(time + 2).pending);
        }
    }
}

#[test]
fn a_waiting_group_holds_the_picture_and_mesh_it_started_with() {
    let lab = Lab::new();
    let source = "export default class {
        static test = 'out picture:texture shape:mesh(position:vector3) n:number';
        execute() {
            const n=performance.now();
            return [{ picture:{ width:1, height:1, data:()=>new Uint8Array([n,0,0,255]) },
                shape:{ position:[n,1,2,3,4,5,6,7,8] }, n }];
        }
    }";
    let check = "export default class {
        static test = 'in picture:texture shape:mesh(position:vector3); out result:unknown';
        async execute([{picture,shape}]) {
            if(!picture || !shape) return [{result:[]}];
            log('received');
            await file('view');
            return [{result:[picture.data[0],shape.position[0]]}];
        }
    }";
    let nodes = [("source", source), ("check", check)];
    let graph = json!({"nodes":{
        "a":{"kind":"source"},
        "g":{"independent":true,"inputs":{"pic":"a.picture","mesh":"a.shape"},
            "nodes":{"b":{"kind":"check","inputs":{"picture":"in.pic","shape":"in.mesh"}}}}
    }});
    let mut live = lab.live(&nodes, graph.clone());
    live.play(0);
    assert!(live.graph.settle(LONG).unwrap());
    live.await_value(0, "b", json!({"result":[]}));
    for at in [10, 20, 30] {
        assert!(live.play(at).pending);
        assert_eq!(live.read("a")["n"], at);
        assert_eq!(live.read("b"), json!({"result":[]}));
    }
    assert_eq!(lab.logs(1), "received ");
    lab.create("view");
    live.await_value(30, "b", json!({"result":[0,0]}));
    live.await_value(40, "b", json!({"result":[30,30]}));
    drop(live);
    let mut engine = lab.engine(&nodes);
    let mut film = engine.compile(&plan(graph)).unwrap();
    for n in 0..3 {
        let outputs = film.run_at(Duration::from_millis(n)).unwrap();
        assert_eq!(outputs["b"]["result"][0], json!([n, n]));
    }
}

#[test]
fn removing_the_last_mark_keeps_a_waiting_parent_run() {
    let lab = Lab::new();
    let slow = "export default class {
        static test = 'out n:number';
        n = 0;
        async execute() {
            log('begin'); await file('end'); return [{ n: ++this.n }];
    }
    }";
    let plan = |marked| {
        json!({"nodes":{"slow":{"kind":"slow"},
        "g":{"independent":marked,"nodes":{"clock":{"kind":"tick"}}}}})
    };
    let mut live = lab.live(&[TICK, ("slow", slow)], plan(true));
    live.await_value(0, "clock", json!({"n":0}));
    assert_eq!(lab.logs(1), "begin ");
    live.update(plan(false));
    lab.create("end");
    live.await_value(0, "slow", json!({"n":1}));
    assert_eq!(lab.log(), "begin ");
}

#[test]
fn changing_the_mark_keeps_each_parent_nodes_memory() {
    let lab = Lab::new();
    let count = "export default class {
        static test = 'out n:number';
        n = 0;
        execute() {
            performance.now(); return [{ n: ++this.n }];
    }
    }";
    let plan = |marked| {
        json!({"nodes":{
        "a":{"kind":"count"},"b":{"kind":"count"},
        "g":{"independent":marked,"nodes":{"clock":{"kind":"tick"}}}}})
    };
    let mut live = lab.live(&[TICK, ("count", count)], plan(false));
    for (n, marked) in [false, true, true, false].into_iter().enumerate() {
        live.update(plan(marked));
        live.step();
        for id in ["a", "b"] {
            assert_eq!(live.read(id)["n"], n + 1, "{id} with mark {marked}");
        }
    }
}

#[test]
fn a_cancelled_write_is_visible_only_to_the_call_that_made_it() {
    let lab = Lab::new();
    let sender = "import { read, write } from '@gemma/core';
        export default class {
        v = 0;
        static test = 'fields v:number; in v t:number; out y:number';
        async execute([{ v,t }]) {
            const stop = signal();
            write('channel:X', 100 + t);
            if (t === 2) {
                log(read('channel:X'));
                await new Promise(resolve => stop.addEventListener('abort', resolve));
                log('aborted');
            }
            return [{ y: 100 + t + v }];
        }
    }";
    let receiver = "import { read } from '@gemma/core';
        export default class { static test = 'out y:number'; execute() { return [{ y:read('channel:X') }]; } }";
    let graph = |v| json!({"nodes":{"time":{"kind":"tick"},"a":{"kind":"sender","values":{"v":v},"inputs":{"t":"time.n"}},"r":{"kind":"receiver"}}});
    let mut live = lab.live(
        &[TICK, ("sender", sender), ("receiver", receiver)],
        graph(0),
    );
    live.step();
    live.step();
    assert_eq!(live.read("a"), json!({"y":101}));
    assert_eq!(live.read("r"), json!({"y":101}));
    live.begin();
    assert_eq!(lab.logs(1), "102 ");
    live.update(graph(1));
    assert_eq!(lab.logs(2), "102 aborted ");
    live.step();
    for id in ["a", "r"] {
        assert_eq!(live.read(id), json!({"y":101}));
    }
}

#[test]
fn a_waiting_group_does_not_publish_a_sender_that_was_replaced() {
    let lab = Lab::new();
    let send = "import { write } from '@gemma/core'; export default class {
        static test = 'out x:number';
        execute() { write('channel:X',700); return [{ x:1 }]; }
    }";
    let blank =
        "export default class { static test = 'out x:number'; execute() { return [{ x:2 }]; } }";
    let delay = "export default class {
        static test = 'in x:number';
        async execute([{x}]) {
        log(x); await file('go'); return [{}]; }
    }";
    let hear = "import { read } from '@gemma/core'; export default class {
        static test = 'out x:number';
        execute() { return [{ x:read('channel:X') ?? -1 }]; }
    }";
    let scene = |kind| {
        json!({"nodes":{
            "r":{"kind":"hear"},
            "g":{"independent":true,"nodes":{
                "a":{"kind":kind},"b":{"kind":"delay","inputs":{"x":"a.x"}}
            }}
        }})
    };
    let mut live = lab.live(
        &[
            ("send", send),
            ("blank", blank),
            ("delay", delay),
            ("hear", hear),
        ],
        scene("send"),
    );
    live.await_value(0, "r", json!({"x":-1}));
    assert_eq!(lab.logs(1), "1 ");
    live.update(scene("blank"));
    lab.create("go");
    assert!(live.graph.settle(LONG).unwrap());
    live.play(0);
    live.await_value(10, "a", json!({"x":2}));
    live.play(20);
    assert_eq!(live.read("r"), json!({"x":-1}));
}
