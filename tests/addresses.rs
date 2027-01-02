use crate::fixture::Fixture;
use crate::{common::library_node, patience::until};
use gemma::{Engine, Graph, LiveGraph, Load, devices::News};
use gemma_shared::Real as _;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read as _, Write as _},
    net::TcpListener,
    path::PathBuf,
    process::Stdio,
    thread,
    time::{Duration, Instant},
};

struct Place(tempfile::TempDir);

impl Place {
    fn new() -> Self {
        Self(tempfile::tempdir_in("target").unwrap())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn put(&self, name: &str, text: &str) {
        fs::write(self.path(name), text).unwrap();
    }

    fn text(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap_or_default()
    }

    fn engine(&self, nodes: &[(&str, &str)]) -> Engine {
        let (root, budget) = (self.0.path(), Some(Duration::from_secs(3)));
        let mut engine =
            Engine::in_project(root, include_str!("../src/prelude.ts"), budget).unwrap();
        let cache = json!(root.real().unwrap().join("cache"));
        for (kind, source) in nodes {
            let source = format!(
                "import {{ read, write, keep, download }} from '@gemma/core';
                import {{ soundFile }} from '@gemma/core/internal.ts';
                for (const name of ['XDG_CACHE_HOME', 'LOCALAPPDATA', 'HOME']) process.env[name] = {cache};
                export default class {{ {source} }};"
            );
            engine.fixture(kind, source).unwrap();
        }
        engine
    }

    fn live(&self, nodes: &[(&str, &str)], graph: Value) -> Live {
        Live(self.engine(nodes).live(&plan(graph)).unwrap(), 0)
    }
}

struct Live(LiveGraph, u64);

impl Live {
    fn update(&mut self, graph: Value) {
        self.0.update(&plan(graph)).unwrap();
    }

    fn now(&mut self, id: &str) -> Value {
        self.1 += 1;
        let time = Duration::from_millis(self.1);
        self.0.advance_to(time, 1).unwrap();
        self.0.refresh_at(&[id.into()], time).unwrap();
        match self.0.errors().get(id) {
            Some(error) => json!(error.lines().next()),
            None => crate::common::row(&self.0.results()[id]),
        }
    }

    #[track_caller]
    fn gives(&mut self, id: &str, value: &Value) {
        until(|| {
            let now = self.now(id);
            if now == *value {
                Ok(())
            } else {
                Err((id.to_owned(), now))
            }
        });
    }
}

fn plan(nodes: Value) -> Graph {
    serde_json::from_value(json!({"ticks":1000,"nodes":nodes})).unwrap()
}

const READER: (&str, &str) = (
    "reader",
    "file = '';
    static test = 'fields file:string; in file; out told:unknown';
    execute({ file }) {
        const found = read(file);
        return { told: Buffer.isBuffer(found) ? found.toString() : found };
    }",
);
const LATER: (&str, &str) = (
    "later",
    "file = '';
    static test = 'fields file:string; in file; out told:unknown';
    async execute({ file }) {
        await Bun.sleep(1);
        const found = read(file);
        return { told: Buffer.isBuffer(found) ? found.toString() : found };
    }",
);

#[test]
fn load_names_an_oversized_file_and_the_limit() {
    let place = Place::new();
    fs::File::create(place.path("enormous.csv"))
        .unwrap()
        .set_len(1 << 30)
        .unwrap();
    let mut engine = place.engine(&[]);
    engine.fixture("load", library_node("load")).unwrap();
    let graph = plan(json!({"load":{"kind":"load","values":{"file":"enormous.csv"}}}));
    let mut live = Live(engine.live(&graph).unwrap(), 0);
    live.gives(
        "load",
        &json!("Load reads files up to 128 MB: enormous.csv"),
    );
}

#[test]
fn a_node_follows_the_file_and_the_folder_that_it_reads() {
    let place = Place::new();
    fs::create_dir(place.path("box")).unwrap();
    for name in ["take 10.txt", "take 2.txt", ".hidden"] {
        place.put(&format!("box/{name}"), "");
    }
    let node = |kind, file| json!({"kind":kind,"values":{"file":file}});
    let mut live = place.live(
        &[READER, LATER],
        json!({
            "a":node("reader", "why%25.txt"), "b":node("later", "why%25.txt"),
            "c":node("reader", "box/"), "d":node("later", "box/"),
            "e":node("reader", "why?.txt"),
        }),
    );
    for id in ["a", "b"] {
        live.gives(id, &json!("There is no such file: why%.txt"));
    }
    for id in ["c", "d"] {
        live.gives(id, &json!({"told":["take 2.txt","take 10.txt"]}));
    }
    let wrong = "A question mark in the name of a file is written %3F: why%3F.txt";
    live.gives("e", &json!(wrong));
    place.put("why%.txt", "because");
    fs::create_dir(place.path("box/more")).unwrap();
    for id in ["a", "b"] {
        live.gives(id, &json!({"told":"because"}));
    }
    place.put("why%.txt", "why not");
    for id in ["a", "b"] {
        live.gives(id, &json!({"told":"why not"}));
    }
    for id in ["c", "d"] {
        live.gives(id, &json!({"told":["more/","take 2.txt","take 10.txt"]}));
    }
}

const WRITER: (&str, &str) = (
    "writer",
    "file = '';
    text = '';
    static test = 'fields file:string text:string; in file text; out passed:unknown';
    execute({ file, text }) {
        const passed = [write(file, text), write(file, text), write('log.txt?append', text)];
        if (text === 'wrong') throw 'This is wrong';
        return { passed };
    }",
);

fn writing(nodes: &[(&str, &str, &str)]) -> Value {
    let nodes = nodes.iter().map(|(id, file, text)| {
        let node = json!({"kind":"writer","values":{"file":file,"text":text}});
        ((*id).to_owned(), node)
    });
    Value::Object(nodes.collect())
}

#[test]
fn a_file_holds_what_was_written_last_and_nothing_is_written_because_someone_left() {
    let place = Place::new();
    let mut live = place.live(&[WRITER], writing(&[("a", "it.txt", "one")]));
    live.gives("a", &json!({"passed":[true, false, true]}));
    live.update(writing(&[("a", "it.txt", "one"), ("b", "it.txt", "two")]));
    live.gives("b", &json!({"passed":[true, false, true]}));
    live.update(writing(&[("a", "it.txt", "three"), ("b", "it.txt", "two")]));
    live.gives("a", &json!({"passed":[false, false, true]}));
    until(|| place.text("log.txt") == "onetwothree");
    live.update(writing(&[("b", "it.txt?append", "more")]));
    live.gives("b", &json!({"passed":[true, true, true]}));
    until(|| place.text("log.txt") == "onetwothreemore" && place.text("it.txt") == "twomoremore");
    live.update(writing(&[("b", "it.txt", "wrong")]));
    live.gives("b", &json!("This is wrong"));
    live.update(writing(&[("a", "it.txt", "four")]));
    live.gives("a", &json!({"passed":[true, false, true]}));
    until(|| place.text("it.txt") == "four");
}

#[cfg(unix)]
#[test]
fn nothing_is_added_to_a_file_that_could_not_be_written_anew() {
    use std::os::unix::fs::PermissionsExt as _;
    let place = Place::new();
    let shut = |mode| {
        let folder = place.path("box");
        fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
    };
    fs::create_dir(place.path("box")).unwrap();
    place.put("box/log.txt", "old");
    shut(0o555);
    let logger = "text = '';
        static test = 'fields text:string; in text; out told:unknown';
        execute({ text }) {
        write('box/log.txt', '');
        return { told: write('box/log.txt?append', text) };
    }";
    let log = |text| json!({"a":{"kind":"logger","values":{"text":text}}});
    let mut live = place.live(&[("logger", logger)], log("new"));
    live.gives("a", &json!("Gemma may not write this file: box/log.txt"));
    assert_eq!(place.text("box/log.txt"), "old");
    shut(0o755);
    live.update(log("newer"));
    live.gives("a", &json!({"told":true}));
    until(|| place.text("box/log.txt") == "newer");
}

#[cfg(unix)]
#[test]
fn a_write_goes_to_the_very_file_that_its_address_names() {
    let place = Place::new();
    place.put("it", "old");
    std::os::unix::fs::symlink("far.txt", place.path("link")).unwrap();
    let mut live = place.live(
        &[WRITER],
        writing(&[("a", "it ", "new"), ("b", "link", "far"), ("c", ".", "x")]),
    );
    live.gives("c", &json!("This is a folder: ."));
    until(|| place.text("it ") == "new" && place.text("far.txt") == "far");
    assert_eq!(place.text("it"), "old");
    assert!(place.path("link").is_symlink());
}

#[test]
fn an_exact_run_reads_at_once_and_ends_at_what_cannot_be_written() {
    let place = Place::new();
    place.put("it.txt", "there");
    let mut engine = place.engine(&[
        READER,
        LATER,
        WRITER,
        (
            "slow",
            "static test = 'out passed:unknown'; async execute() { await Bun.sleep(1); return { passed: write('slow.txt', 'done') }; }",
        ),
    ]);
    let graph = plan(json!({
        "a":{"kind":"reader","values":{"file":"it.txt"}},
        "b":{"kind":"later","values":{"file":"it.txt"}},
        "c":{"kind":"writer","values":{"file":"new.txt","text":"new"}},
        "d":{"kind":"slow"},
    }));
    let mut film = engine.compile(&graph).unwrap();
    let values = film.run_at(Duration::ZERO).unwrap();
    assert_eq!(crate::common::row(&values["a"]), json!({"told":"there"}));
    assert_eq!(crate::common::row(&values["b"]), json!({"told":"there"}));
    assert_eq!(place.text("new.txt") + &place.text("slow.txt"), "newdone");
    drop(film);
    let graph = plan(json!({"c":{"kind":"writer","values":{"file":"no/it.txt","text":"new"}}}));
    let mut film = engine.compile(&graph).unwrap();
    let error = film.run_at(Duration::ZERO).unwrap_err().to_string();
    assert!(error.contains("c: There is no such folder: no"), "{error}");
}

#[test]
fn an_exact_run_reads_what_was_written_before() {
    let place = Place::new();
    let near = "static test = 'out told:unknown';
        execute() {
            const tick = Math.round(performance.now());
            const before = tick ? read('a.txt').toString() : '';
            write('a.txt', 'x'.repeat(1e6));
            write('a.txt', before + tick);
            write('a.txt?append', '!');
            return { told: read('a.txt').toString() };
        }";
    let far = "static test = 'in text:unknown; out told:unknown';
        async execute({ text }) {
            write('b.txt', 'x'.repeat(1e6));
            write('b.txt', read('a.txt'));
            await Bun.sleep(1);
            write('b.txt?append', '?');
            return { told: read('b.txt').toString() };
        }";
    let later = "static test = 'in text:unknown; out told:unknown';
        async execute({ text }) {
            await Bun.sleep(1);
            return { told: text && read('b.txt').toString() };
        }";
    let mut engine = place.engine(&[("near", near), ("far", far), ("later", later)]);
    let graph = plan(json!({
        "a":{"kind":"near"},
        "b":{"kind":"far","inputs":{"text":"a.told"}},
        "c":{"kind":"later","inputs":{"text":"b.told"}}
    }));
    let mut film = engine.compile(&graph).unwrap();
    for (tick, told) in ["0!", "0!1!", "0!1!2!"].into_iter().enumerate() {
        let values = film.run_at(Duration::from_millis(tick as u64)).unwrap();
        assert_eq!(crate::common::row(&values["a"]), json!({"told":told}));
        assert_eq!(
            crate::common::row(&values["b"]),
            json!({"told":told.to_owned() + "?"})
        );
        assert_eq!(values["c"], values["b"]);
    }
}

#[test]
fn previewing_an_edit_keeps_the_write_for_the_next_tick() {
    for prefix in ["", "async"] {
        let place = Place::new();
        let source = format!(
            "text = ''; static test = 'fields text:string; in text; out wrote:boolean';
            {prefix} execute({{ text }}) {{ return {{ wrote: write('log?append', text) }}; }}"
        );
        let graph = |text| json!({"a":{"kind":"writes","values":{"text":text}}});
        let mut live = place.live(&[("writes", &source)], graph("a"));
        live.0.step().unwrap();
        live.update(graph("b"));
        until(|| !live.0.advance_to(Duration::ZERO, 1).unwrap().pending);
        live.0.refresh_at(&["a".into()], Duration::ZERO).unwrap();
        assert_eq!(live.0.results()["a"]["wrote"], false);
        assert_eq!(place.text("log"), "a");
        live.0.step().unwrap();
        assert_eq!(place.text("log"), "ab");
    }
}

#[test]
fn previewing_a_nested_list_keeps_its_write_for_the_next_tick() {
    let place = Place::new();
    let list = "x = 1;
        static test = 'fields x:number; in x; out rows:number[][]';
        execute({ x }) { return { rows: [[x]] }; }";
    let writer = "static test = 'in x:number[][]; out ok:boolean[][]';
        execute({ x }) { return { ok: x.map(row => row.map(n => write('log?append', String(n)))) }; }";
    let graph = |x| json!({"a":{"kind":"list","values":{"x":x}},"b":{"kind":"writer","inputs":{"x":"a.rows"}}});
    let mut live = place.live(&[("list", list), ("writer", writer)], graph(1));
    live.0.step().unwrap();
    live.update(graph(2));
    live.0.advance_to(Duration::ZERO, 1).unwrap();
    assert_eq!(place.text("log"), "1");
    live.0.step().unwrap();
    live.0
        .refresh_at(&["b".into()], Duration::from_millis(1))
        .unwrap();
    assert_eq!(live.0.results()["b"]["ok"], json!([[true]]));
    assert_eq!(place.text("log"), "12");
}

#[test]
fn a_film_keeps_running_after_an_execute_error() {
    for prefix in ["", "async"] {
        let place = Place::new();
        let job = format!("static test = 'out x:number'; {prefix} execute() {{ throw 'bad'; }}");
        let mut engine = place.engine(&[("job", &job)]);
        let mut film = engine.compile(&plan(json!({"a":{"kind":"job"}}))).unwrap();
        let results = film.run_at(Duration::ZERO).unwrap();
        assert!(!results["a"].contains_key("x"));
        assert!(film.warned().iter().any(|(_, text)| text.contains("bad")));
    }
}

#[test]
fn waiting_writers_append_in_plan_order_even_when_the_second_one_is_ready_first() {
    let place = Place::new();
    let source = "text = '';
        static test = 'fields text:string; in text; out told:unknown';
        async execute({ text }) {
            if (text === 'a') await Bun.sleep(25);
            write('log?append', text);
            return { told: read('log').toString() };
        }";
    let mut engine = place.engine(&[("writes", source)]);
    let graph = plan(json!({
        "a":{"kind":"writes","values":{"text":"a"}},
        "b":{"kind":"writes","values":{"text":"b"}}
    }));
    let mut film = engine.compile(&graph).unwrap();
    let result = film.run_at(Duration::ZERO).unwrap();
    assert_eq!(result["a"]["told"], "a");
    assert_eq!(result["b"]["told"], "ab");
    drop(film);
    assert_eq!(place.text("log"), "ab");
}

#[test]
fn a_line_is_added_once_to_a_tick_that_had_to_be_worked_out_again_for_a_sound() {
    let place = Place::new();
    let samples = vec![0_u8; 9600];
    let (rate, size) = (48_000_u32, samples.len() as u32);
    let mut clip = [&b"RIFF"[..], &(36 + size).to_le_bytes(), b"WAVEfmt "].concat();
    for number in [16, 0x0001_0001, rate, 2 * rate, 0x0010_0002] {
        clip.extend(u32::to_le_bytes(number));
    }
    clip.extend([&b"data"[..], &size.to_le_bytes(), &samples].concat());
    fs::write(place.path("clip.wav"), clip).unwrap();
    let source = "static test = 'in path:string; out seconds:unknown';
        execute({ path }) {
            write('log?append', 'x');
            return { seconds: soundFile(path)?.seconds ?? null };
        }";
    let worker = "static test = 'out path:string';
        async execute() {
        write('log?append', 'y');
        return { path: 'clip.wav' };
    }";
    let mut engine = place.engine(&[("clip", source), ("worker", worker)]);
    let mut film = engine
        .compile(&plan(json!({
            "a":{"kind":"clip","inputs":{"path":"b.path"}},
            "b":{"kind":"worker"}
        })))
        .unwrap();
    let values = film.run_at(Duration::ZERO).unwrap();
    assert_eq!(crate::common::row(&values["a"]), json!({"seconds":0.1}));
    drop(film);
    drop(engine);
    until(|| place.text("log") == "yx");
}

#[test]
fn a_failed_call_keeps_the_bytes_it_appended() {
    for prefix in ["", "async"] {
        let place = Place::new();
        let source = format!(
            "static test = ''; {prefix} execute() {{ write('log?append', 'x'); throw 'stop'; }}"
        );
        let mut engine = place.engine(&[("writer", &source)]);
        let mut film = engine
            .compile(&plan(json!({"a":{"kind":"writer"}})))
            .unwrap();
        film.run_at(Duration::ZERO).unwrap();
        assert!(film.warned().iter().any(|(_, text)| text.contains("stop")));
        until(|| place.text("log") == "x");
    }
}

#[test]
fn a_run_ends_its_file_after_the_project_was_closed() {
    let place = Place::new();
    let source = "static test = 'out n:unknown';
        async execute() {
            const closed = new Promise(done => signal().addEventListener('abort', done));
            write('film', '[');
            await closed;
            for (let n = 0; n < 20; n++) {
                await Bun.sleep(30);
                write('film?append', '.');
            }
            write('film?append', ']'); return { n: null }; }";
    let mut live = place.live(&[("film", source)], json!({"a":{"kind":"film"}}));
    assert!(live.0.try_step().unwrap().pending);
    until(|| place.text("film") == "[");
    let start = Instant::now();
    drop(live);
    let closed = start.elapsed();
    assert!(closed < Duration::from_millis(500), "{closed:?}");
    let _reopened = place.live(&[], json!({}));
    assert_eq!(place.text("film"), format!("[{}]", ".".repeat(20)));
}

#[test]
fn a_move_lets_an_open_run_close_its_file_before_it_starts_again() {
    let (old, new) = (Place::new(), Place::new());
    old.put("here", "old");
    new.put("here", "new");
    let run = "static test = 'out name:string';
        async execute() {
        const name = read('here').toString();
        if (name === 'old') {
            const end = new Promise(done => signal().addEventListener('abort', done));
            write('book', '[');
            try { await end; } finally { write('book?append', ']'); }
        }
        return { name };
    }";
    let mut live = old.live(&[("run", run)], json!({"a":{"kind":"run"}}));
    live.now("a");
    until(|| old.text("book") == "[");
    let [from, to] = [&old, &new].map(|place| place.0.path().real().unwrap());
    live.0.move_to(&from, &to, true).unwrap();
    live.gives("a", &json!({"name":"new"}));
    assert_eq!(old.text("book"), "[]");
    assert!(!new.path("book").exists());
}

#[test]
fn a_device_is_heard_tick_by_tick_and_gets_something_while_the_project_plays() {
    let place = Place::new();
    let hears = |wait: &str| {
        format!(
            "static test = 'out told:unknown';
            {wait} execute() {{
                const came = read('midi:Desk'), told = this.history ?? [];
                {}
                const history = came?.length ? [...told, ...came.map(([, note]) => note)] : told;
                this.history = history;
                return {{ told: history }};
            }}",
            if wait.is_empty() {
                ""
            } else {
                "await Bun.sleep(20);"
            }
        )
    };
    let plays = "note = 0;
        static test = 'fields note:number; in note; out told:unknown';
        execute({ note }) { return { told: write('midi:Desk', [Uint8Array.of(144, note, 1)]) }; }";
    let graph = |note| {
        json!({
            "a":{"kind":"hears"},
            "b":{"kind":"later"},
            "c":{"kind":"plays","values":{"note":note}},
        })
    };
    let nodes = [
        ("hears", &*hears("")),
        ("later", &hears("async")),
        ("plays", plays),
    ];
    let mut live = place.live(&nodes, graph(60));
    let said = |note: u8| [("midi:Desk".to_owned(), vec![vec![144, note, 1]], true)];
    let news = |line: &str, value, trouble: Option<&str>| {
        News(line.into(), value, trouble.map(str::to_owned))
    };
    live.gives("c", &json!({"told":false}));
    let watched = live.0.watched().unwrap();
    assert!(watched.controls.iter().eq(["midi:Desk", "to midi:Desk"]));
    assert!(live.0.said().is_empty());
    assert!(live.0.perform(true).unwrap());
    live.now("c");
    assert_eq!(live.0.said(), said(60));
    live.update(graph(61));
    live.gives("c", &json!({"told":true}));
    assert_eq!(
        live.0.said(),
        [(
            "midi:Desk".to_owned(),
            vec![vec![128, 60, 0], vec![144, 61, 1]],
            true
        )]
    );
    for notes in [&[][..], &[1], &[1], &[], &[2, 3]] {
        let mut came = vec![news("midi:Desk", json!(true), None)];
        came.extend(
            notes
                .iter()
                .map(|note| news("midi:Desk", json!([144, note, 1]), None)),
        );
        live.0.touch(&came).unwrap();
        live.now("a");
    }
    for id in ["a", "b"] {
        live.gives(id, &json!({"told":[1, 1, 2, 3]}));
    }
    let gone = "Desk is not connected.";
    let lost = ["midi:Desk", "to midi:Desk"].map(|line| news(line, json!(null), Some(gone)));
    live.0.touch(&lost).unwrap();
    for id in ["a", "b", "c"] {
        live.gives(id, &json!(gone));
    }
    assert!(live.0.said().is_empty());
    let back = [
        news("midi:Desk", json!(true), None),
        news("to midi:Desk", json!(null), None),
    ];
    live.0.touch(&back).unwrap();
    live.gives("a", &json!({"told":[1, 1, 2, 3]}));
    assert_eq!(live.0.said(), said(61));
}

fn check_bursts(kind: &str, values: Value, line: &str, bursts: Vec<(Vec<Value>, Value)>) {
    let place = Place::new();
    let mut engine = place.engine(&[]);
    engine.register_at(kind, &library_node(kind), None).unwrap();
    let mut graph = plan(json!({"input":{"kind":kind, "values":values}}));
    graph.ticks = 10;
    let mut live = engine.live(&graph).unwrap();
    live.perform(true).unwrap();
    let mut time = Duration::ZERO;
    let mut picture = |packets: Vec<Value>| {
        for packet in packets {
            live.touch(&[News(line.into(), packet, None)]).unwrap();
        }
        time += Duration::from_millis(100);
        live.advance_to(time, 1).unwrap();
        live.refresh_at(&["input".into()], time).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        crate::common::row(&live.results()["input"])
    };
    picture(vec![]);
    for (packets, want) in bursts {
        let got = picture(packets);
        for (key, value) in want.as_object().unwrap() {
            assert_eq!(&got[key], value, "{kind} {got}");
        }
        assert_eq!(picture(vec![])["arrived"], json!([]), "{kind}");
    }
}

#[test]
fn osc_keeps_equal_messages_in_order() {
    let osc = json!(b"/value\0\0,i\0\0\0\0\0\x07");
    check_bursts(
        "osc",
        json!({}),
        "udp:8000",
        vec![(
            vec![osc.clone(), osc, json!(b"/value\0\0,T\0\0")],
            json!({"arrived":[7,7,true],"value":true}),
        )],
    );
}

#[test]
fn serial_keeps_whole_lines_and_the_unfinished_tail() {
    check_bursts(
        "serial",
        json!({"device":"serial:Desk"}),
        "serial:Desk?9600",
        vec![
            (
                vec![json!(b"1\n2,"), json!(b"3\nok\npar")],
                json!({"arrived":[1,[2,3],"ok"],"value":"ok"}),
            ),
            (
                vec![json!(b"t\n")],
                json!({"arrived":["part"],"value":"part"}),
            ),
        ],
    );
}

#[test]
fn midi_notes_keeps_a_tap_between_two_pictures() {
    check_bursts(
        "midi-notes",
        json!({"keyboard":"Notes on Desk","count":1}),
        "midi:Desk",
        vec![
            (
                vec![json!([144, 61, 127]), json!([128, 61, 0])],
                json!({"arrived":[
                    {"pitch":61,"velocity":1,"pressed":true},{"pitch":61,"velocity":0,"pressed":false}
                ],"pressed":[false]}),
            ),
            (
                vec![
                    json!([144, 61, 127]),
                    json!([144, 63, 127]),
                    json!([176, 123, 0]),
                ],
                json!({"arrived":[
                    {"pitch":61,"velocity":1,"pressed":true},{"pitch":63,"velocity":1,"pressed":true},
                    {"pitch":61,"velocity":0,"pressed":false},{"pitch":63,"velocity":0,"pressed":false}
                ],"pressed":[false]}),
            ),
        ],
    );
}

#[test]
fn a_serial_line_gives_bytes_and_takes_a_text() {
    let place = Place::new();
    let source = "line = '';
        static test = 'fields line:string; in line; out told:unknown';
        execute({ line }) {
        write(line + (line.includes('?') ? '&' : '?') + 'append', 'a');
        write(line, 'bc');
        return { told: read(line)?.toString() ?? null };
    }";
    let wired = |line| json!({"a":{"kind":"wire","values":{"line":line}}});
    let mut live = place.live(&[("wire", source)], wired("serial:/dev/tty"));
    live.0.perform(true).unwrap();
    live.gives("a", &json!({"told":null}));
    let line = "serial:/dev/tty?9600".to_owned();
    let said = |text: &[u8], more| (line.clone(), vec![text.to_vec()], more);
    assert_eq!(live.0.said(), [said(b"a", true), said(b"bc", false)]);
    let news =
        [json!(true), json!(b"on"), json!(b"e")].map(|bytes| News(line.clone(), bytes, None));
    live.0.touch(&news).unwrap();
    live.gives("a", &json!({"told":"one"}));
    live.gives("a", &json!({"told":""}));
    live.update(wired("serial:/dev/tty?fast"));
    let wrong = "The speed of a line is a number: serial:/dev/tty?9600";
    live.gives("a", &json!(wrong));
}

#[test]
fn a_web_socket_takes_and_gives_messages_until_its_line_ends() {
    let source = |wait: &str| {
        format!(
            "text = ''; static test = 'fields text:string; in text; out port:number told:unknown';
            {wait} execute({{ text }}) {{
                const {{ port }} = globalThis.server ??= Bun.serve({{
                    port: 0, hostname: '127.0.0.1',
                    fetch(request, server) {{ server.upgrade(request); }},
                    websocket: {{
                        open(line) {{ line.send('hi'); line.send(Uint8Array.of(1, 2)); }},
                        message(line, text) {{ line.send(text); if (text === 'bye') line.close(); }},
                    }},
                }});
                const address = 'ws://127.0.0.1:' + port, told = [...this.told ?? []];
                write(address, text);
                for (const message of read(address) ?? []) told.push(typeof message === 'string' ? message : [...message]);
                return {{ port, told: this.told = told.slice(-3) }};
            }}"
        )
    };
    for wait in ["", "async"] {
        let place = Place::new();
        let node = |text| json!({"a":{"kind":"chat","values":{"text":text}}});
        let mut live = place.live(&[("chat", &source(wait))], node("hello"));
        let port = until(|| live.now("a")["port"].as_u64().ok_or("no port"));
        let gives = |text| json!({"port":port,"told":["hi", [1, 2], text]});
        live.gives("a", &json!({"port":port,"told":[]}));
        live.0.perform(true).unwrap();
        live.gives("a", &gives("hello"));
        live.0.perform(false).unwrap();
        live.update(node("again"));
        live.1 += 1;
        let time = Duration::from_millis(live.1);
        until(|| !live.0.advance_to(time, 1).unwrap().pending);
        live.0.perform(true).unwrap();
        live.gives("a", &gives("again"));
        live.update(node("bye"));
        live.gives("a", &json!(format!("127.0.0.1:{port} ended the line")));
        live.update(node("once more"));
        live.gives("a", &gives("once more"));
    }
}

#[test]
fn rehearsal_notes_the_direction_of_picture_and_sound_addresses_without_opening_any_output() {
    let place = Place::new();
    let source = "show = false;
        play = false;
        static test = 'fields show:boolean play:boolean; in show play; out text:string';
        execute({ show, play }) {
            read('window:Notes');
            read('camera:Desk');
            read('sound:Desk');
            if (play) write('SOUND:?append', { rate: 48000, samples: new Float32Array(0) });
            if (show) {
                const image = { width: 1, height: 1, data: () => Uint8Array.of(1, 2, 3, 255) };
                write('SCREEN:Left', image);
                write('camera:Out', image);
                write('midi:Desk', new Uint8Array([1]));
                write('out.txt', 'forbidden');
            }
            return { text: 'screen:Right' };
        }";
    let graph = |show, play| json!({"a":{"kind":"desk","values":{"show":show,"play":play}}});
    let mut live = place.live(&[("desk", source)], graph(false, false));
    for (show, play) in [(false, false), (false, true), (true, false)] {
        live.update(graph(show, play));
        let progress = live.0.rehearse_to(Duration::ZERO, None).unwrap();
        assert_eq!(progress.presents, show || play);
        let used = live.0.inventory().unwrap();
        assert_eq!(used.presents, progress.presents);
        assert_eq!(used.captures, ["window:Notes", "camera:Desk"]);
        if show {
            assert_eq!(used.displays, ["screen:Left", "camera:Out"]);
        } else {
            assert!(used.displays.is_empty());
        }
        assert!(live.0.watched().is_none_or(|w| w.controls.is_empty()));
        assert!(live.0.webcams().unwrap().is_empty());
        assert!(live.0.said().is_empty());
        assert!(!place.path("out.txt").exists());
    }
}

#[test]
fn a_monitor_shows_a_picture_from_the_first_play_on_until_null() {
    let place = Place::new();
    let source = "on = true;
        static test = 'fields on:boolean; in on; out told:unknown';
        execute({ on }) {
        const picture = { width: 1, height: 1, data: () => Uint8Array.of(1, 2, 3, 255) };
        return { told: [write('screen:Left', on ? picture : null), read('screen:')?.length ?? null] };
    }";
    let show = |on| json!({"a":{"kind":"show","values":{"on":on}}});
    let mut live = place.live(&[("show", source)], show(true));
    let watched = |live: &mut Live| {
        live.now("a");
        let watched = live.0.watched().map(|watched| watched.controls);
        watched.map(|controls| controls.into_iter().collect::<Vec<_>>())
    };
    let news = |line: &str, value, trouble: Option<&str>| {
        [News(line.into(), value, trouble.map(str::to_owned))]
    };
    assert_eq!(watched(&mut live).unwrap(), ["screen:"]);
    live.0
        .touch(&news("screen:", json!([{"name":"Left"}]), None))
        .unwrap();
    live.gives("a", &json!({"told":[false, 1]}));
    live.0.perform(true).unwrap();
    assert_eq!(watched(&mut live).unwrap(), ["screen:", "to screen:Left"]);
    live.0.perform(false).unwrap();
    let goal = "to screen:Left";
    let gone = "Left is not connected.";
    live.0.touch(&news(goal, json!(false), Some(gone))).unwrap();
    live.gives("a", &json!(gone));
    live.0.touch(&news(goal, json!(true), None)).unwrap();
    live.0.touch(&news("screen:", json!([]), None)).unwrap();
    live.gives("a", &json!({"told":[true, 0]}));
    assert_eq!(watched(&mut live), None);
    live.update(show(false));
    live.gives("a", &json!({"told":[false, 0]}));
    assert_eq!(live.0.watched().unwrap().controls.len(), 1);
}

#[test]
fn a_short_press_between_two_ticks_is_seen() {
    let place = Place::new();
    let source = "static test = 'out told:unknown';
        execute() {
        const pad = read('pad:Pad'), told = this.told ?? '';
        return { told: this.told = told + (pad ? pad.axes[0] + (pad.buttons[0].pressed ? '!' : '') : '?') };
    }";
    let node = json!({"kind":"pad"});
    let mut live = place.live(&[("pad", source)], json!({"a":node}));
    live.gives("a", &json!({"told":"?"}));
    let moves = [(1, false), (2, false), (3, true), (4, true), (5, false)];
    let news = moves.map(|(at, pressed)| {
        let pad = json!({"axes":[at],"buttons":[{"pressed":pressed}]});
        News("pad:Pad".into(), pad, None)
    });
    live.0.touch(&news).unwrap();
    live.gives("a", &json!({"told":"?4!"}));
    live.gives("a", &json!({"told":"?4!5"}));
    live.now("a");
    live.gives("a", &json!({"told":"?4!5"}));
}

#[test]
fn what_the_wheel_turned_is_told_once() {
    let place = Place::new();
    let source = "static test = 'out told:unknown';
        execute() {
        const { x, wheel, buttons } = read('mouse:') ?? {}, told = this.told ?? [];
        return { told: this.told = x === undefined ? told : [...told, [x, wheel, buttons]].slice(-3) };
    }";
    let node = json!({"kind":"turn"});
    let mut live = place.live(&[("turn", source)], json!({"a":node}));
    live.now("a");
    let news = [(1, 0), (1, 2), (2, 0), (2, 1)].map(|(x, wheel)| {
        let at = json!({"x":x,"y":0,"buttons":[],"wheel":wheel,"width":9,"height":9});
        News("mouse:".into(), at, None)
    });
    live.0.touch(&news).unwrap();
    live.gives("a", &json!({"told":[[2, 3, []]]}));
    live.gives("a", &json!({"told":[[2, 3, []], [2, 0, []]]}));
    let click = [json!(["Back"]), json!([])].map(|buttons| {
        let at = json!({"x":3,"y":0,"buttons":buttons,"wheel":0,"width":9,"height":9});
        News("mouse:".into(), at, None)
    });
    live.0.touch(&click).unwrap();
    live.gives(
        "a",
        &json!({"told":[[2, 3, []], [2, 0, []], [3, 0, ["Back"]]]}),
    );
    live.gives(
        "a",
        &json!({"told":[[2, 0, []], [3, 0, ["Back"]], [3, 0, []]]}),
    );
}

const KEEPER: (&str, &str) = (
    "keeper",
    "static test = 'out told:unknown';
    execute() {
        const known = keep('numbers');
        keep('numbers', { list: new Float32Array([1, 2, (known?.list[2] ?? 0) + 1]) });
        return { told: [known && [...known.list], keep('nothing')] };
    }",
);

#[test]
fn what_is_kept_is_there_in_the_next_run_of_gemma() {
    let place = Place::new();
    let graph = json!({"a":{"kind":"keeper"}});
    for told in [json!([null, null]), json!([[1, 2, 1], null])] {
        let mut live = place.live(&[KEEPER], graph.clone());
        live.gives("a", &json!({"told":told}));
        let kept = live.0.inventory().unwrap().kept;
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].0, "numbers");
    }
}

#[test]
fn a_web_address_is_read_and_not_taken_for_a_file() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = server.local_addr().unwrap().to_string();
    thread::spawn(move || {
        for stream in server.incoming() {
            let (mut stream, mut asked) = (stream.unwrap(), [0; 4096]);
            let size = stream.read(&mut asked).unwrap();
            let asked = String::from_utf8_lossy(&asked[..size]).into_owned();
            let path = asked.split(' ').nth(1).unwrap();
            let status = if path == "/no.txt" { 404 } else { 200 };
            let _ = write!(
                stream,
                "HTTP/1.1 {status} -\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{path}",
                path.len()
            );
        }
    });
    let place = Place::new();
    let told = [
        ("/it.txt?a=1&b=2", json!({"told":"/it.txt?a=1&b=2"})),
        (
            "/no.txt",
            json!(format!("{host} doesn't give no.txt (404)")),
        ),
    ];
    for (path, told) in &told {
        let address = format!("http://{host}{path}");
        for kind in ["reader", "later"] {
            let node = json!({"kind":kind,"values":{"file":address}});
            let graph = json!({"a":node});
            place.live(&[READER, LATER], graph.clone()).gives("a", told);
            let mut engine = place.engine(&[READER, LATER]);
            let mut film = engine.compile(&plan(graph)).unwrap();
            let values = film.run_at(Duration::ZERO).unwrap();
            if let Some(error) = told.as_str() {
                assert!(values["a"].is_empty());
                assert!(
                    film.warned()
                        .iter()
                        .any(|(_, warning)| warning.contains(error))
                );
            } else {
                assert_eq!(crate::common::row(&values["a"]), *told);
            }
        }
    }
    let mut live = place.live(
        &[WRITER],
        json!({"a":{"kind":"writer","values":{"file":"https://here/it.txt","text":""}}}),
    );
    live.gives(
        "a",
        &json!("This address can only be read: https://here/it.txt"),
    );
}

#[test]
fn a_large_file_is_loaded_once_and_only_when_someone_allows_it() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/model.bin", server.local_addr().unwrap());
    thread::spawn(move || {
        for stream in server.incoming() {
            let mut stream = stream.unwrap();
            thread::spawn(move || {
                let _ = stream.read(&mut [0; 4096]);
                let head =
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 12000000\r\n\r\n";
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&vec![7; 12_000_000]);
            });
        }
    });
    let place = Place::new();
    let source = "address = '';
        again = 0;
        static test = 'fields address:string again:number; in address again; out size:unknown';
        async execute({ address, again }) {
            const path = await download(address);
            return { size: [path.endsWith('model.bin'), Bun.file(path).size] };
        }";
    let nodes = [("model", source)];
    let graph = |again| json!({"a":{"kind":"model","values":{"address":address,"again":again}}});
    let asks = |live: &mut Live, refused| {
        let (host, name) = address[7..].split_once('/').unwrap();
        let load = Load {
            address: address.clone(),
            name: name.into(),
            from: host.into(),
            label: format!("{name} from {host}"),
            size: Some(12_000_000),
            nodes: vec!["a".into()],
            refused,
        };
        until(|| {
            live.now("a");
            live.0.asked() == [load.clone()]
        });
    };
    let refused = json!("model.bin (12 MB) was not loaded");
    let mut live = place.live(&nodes, graph(0));
    asks(&mut live, false);
    live.0.allow(&address, false).unwrap();
    live.gives("a", &refused);
    drop(live);
    let mut live = place.live(&nodes, graph(0));
    live.gives("a", &refused);
    asks(&mut live, true);
    live.0.allow(&address, true).unwrap();
    live.gives("a", &json!({"size":[true, 12_000_000]}));
    drop(live);
    let mut engine = place.engine(&nodes);
    let mut film = engine.compile(&plan(graph(1))).unwrap();
    let values = film.run_at(Duration::ZERO).unwrap();
    assert_eq!(
        crate::common::row(&values["a"]),
        json!({"size":[true, 12_000_000]})
    );
    let place = Place::new();
    let mut live = place.live(&nodes, graph(0));
    asks(&mut live, false);
    live.0.allow(&address, true).unwrap();
    live.gives("a", &json!({"size":[true, 12_000_000]}));
}

#[test]
fn a_film_runs_the_whole_finally_before_the_last_file_is_closed() {
    let place = Place::new();
    let job = "static test = 'out count:number';
        async *execute() {
            try {
                for (let count = 0; ; count++) {
                    write('film?append', String(count));
                    yield { count };
                }
            } finally {
                await Bun.sleep(10);
                write('film?append', '!');
                yield {};
                write('film?append', '?');
            }
        }";
    let mut engine = place.engine(&[("job", job)]);
    let mut film = engine.compile(&plan(json!({"a":{"kind":"job"}}))).unwrap();
    for n in 0..3 {
        let values = film.run_at(Duration::from_millis(n)).unwrap();
        assert_eq!(crate::common::row(&values["a"]), json!({"count":n}));
    }
    film.finish().unwrap();
    assert_eq!(place.text("film"), "012!?");
}

#[test]
fn channels_are_discovered_once_and_keep_the_previous_sender() {
    let place = Place::new();
    let send = "n = 1;
        static test = 'fields n:number; in n';
        execute({ n }) { write('channel:Breath', n); return {}; }";
    let receive = "static test = 'out value:unknown names:string[]';
        async execute() { await Promise.resolve(); return { value: read('channel:Breath'), names: read('channel:') }; }";
    let first = json!({"kind":"send"});
    let other = json!({"kind":"send", "values":{"n":0}});
    let listener = json!({"kind":"receive"});
    let mut live = place.live(
        &[("send", send), ("receive", receive)],
        json!({"r":listener, "a":first}),
    );
    live.gives("r", &json!({"value":1,"names":["Breath"]}));
    live.update(json!({"r":listener, "a":first, "b":other}));
    live.gives("r", &json!({"value":0,"names":["Breath"]}));
    live.update(json!({"r":listener,"a":first}));
    live.gives("r", &json!({"value":1,"names":["Breath"]}));
    live.update(json!({"r":listener}));
    live.gives("r", &json!({"value":null,"names":[]}));
}

#[test]
fn a_reader_sees_the_sender_of_this_tick_even_when_they_take_turns() {
    let place = Place::new();
    let first = "static test = 'out n:number';
        n = 0;
        execute() {
        performance.now();
        const n = ++this.n;
        write('channel:X', n % 2 ? n : null);
        return { n };
    }";
    let second = "static test = 'in n:number';
        execute({ n }) { write('channel:X', n % 2 ? null : -n); return {}; }";
    let graph = json!({
        "r":{"kind":"reader","values":{"file":"channel:X"}},
        "a":{"kind":"first"}, "b":{"kind":"second","inputs":{"n":"a.n"}}
    });
    let nodes = [READER, ("first", first), ("second", second)];
    let mut live = place.live(&nodes, graph.clone());
    let mut engine = place.engine(&nodes);
    let mut film = engine.compile(&plan(graph)).unwrap();
    for (tick, value) in [Value::Null, json!(-2), json!(3), json!(-4)]
        .iter()
        .enumerate()
    {
        let time = Duration::from_millis(tick as u64);
        let frame = film.run_at(time).unwrap();
        assert_eq!(json!(frame["r"]["told"]), *value);
        live.0.advance_to(time, 1).unwrap();
        live.0.refresh_at(&["r".into()], time).unwrap();
        assert_eq!(json!(live.0.results()["r"]["told"]), *value);
    }
}

#[test]
fn a_channel_waits_for_its_sender_to_yield() {
    let place = Place::new();
    let sending = "static test = ''; async *execute() {
        for (let n = 1;; n++) {
            await Bun.sleep(5);
            if (n === 4) throw 'Lost the sender';
            write('channel:X', n);
            yield {};
        }
    }";
    let nodes = [READER, ("send", sending)];
    let graph = json!({
        "out":{"kind":"reader","values":{"file":"channel:X"}},
        "a":{"kind":"send"}
    });
    let mut live = place.live(&nodes, graph.clone());
    let mut engine = place.engine(&nodes);
    let mut film = engine.compile(&plan(graph)).unwrap();
    let from = serde_json::from_value(json!({"node":"out","port":"told"})).unwrap();
    film.export_only(&from, 1000).unwrap();
    for tick in 0..3 {
        let time = Duration::from_millis(tick);
        let frame = film.run_at(time).unwrap();
        live.0.step().unwrap();
        live.0.refresh_at(&["out".into()], time).unwrap();
        if tick > 0 {
            assert_eq!(frame["out"]["told"], tick + 1);
            assert_eq!(live.0.results()["out"]["told"], tick + 1);
        }
    }
    let error = film.run_at(Duration::from_millis(3)).unwrap_err();
    assert!(error.to_string().contains("Lost the sender"));
}

#[test]
fn a_paused_reader_follows_each_edit_of_its_sender() {
    let place = Place::new();
    let sending = "count = 0; static test = 'fields count:number';
        execute() { write('channel:X', this.count); }";
    let graph = |count: u8| {
        json!({
            "a":{"kind":"send","values":{"count":count}},
            "out":{"kind":"reader","values":{"file":"channel:X"}}
        })
    };
    let mut live = place.live(&[READER, ("send", sending)], graph(0));
    live.0.step().unwrap();
    for count in [1, 2, 1] {
        live.update(graph(count));
        live.0.refresh_at(&["out".into()], Duration::ZERO).unwrap();
        assert_eq!(live.0.results()["out"]["told"], count);
    }
}

#[test]
fn a_film_appends_one_gap_when_a_channel_goes_quiet() {
    let place = Place::new();
    let send = "static test = ''; execute() {
        const t = performance.now();
        if (t <= 2) write('channel:X', t < 2 ? 7 : null); return {}; }";
    let hear = "static test = 'out y:number|null';
        execute() {
        const y = read('channel:X');
        write('record?append', String(y) + ' ');
        return { y };
    }";
    let mut engine = place.engine(&[("send", send), ("hear", hear)]);
    let graph = plan(json!({"a":{"kind":"send"}, "r":{"kind":"hear"}}));
    let mut film = engine.compile(&graph).unwrap();
    let from = serde_json::from_value(json!({"node":"r","port":"y"})).unwrap();
    film.export_only(&from, 1000).unwrap();
    film.run_at(Duration::from_millis(5)).unwrap();
    drop(film);
    drop(engine);
    assert_eq!(place.text("record"), "7 null ");
}

#[test]
fn a_film_traces_a_clear_back_to_the_cable_that_failed() {
    let place = Place::new();
    let source = "static test = 'out x:number';
        execute() {
        if (performance.now() === 3) throw 'No source';
        return { x: performance.now() };
    }";
    let send = "static test = 'in x:number'; execute({ x }) { write('channel:X', x); return {}; }";
    let relay =
        "static test = ''; async execute() { write('channel:Y', read('channel:X')); return {}; }";
    let mut engine = place.engine(&[READER, ("src", source), ("send", send), ("relay", relay)]);
    let graph = plan(json!({
        "a":{"kind":"src"},
        "b":{"kind":"send","inputs":{"x":"a.x"}},
        "c":{"kind":"relay"},
        "r":{"kind":"reader","values":{"file":"channel:Y"}}
    }));
    let mut film = engine.compile(&graph).unwrap();
    let from = serde_json::from_value(json!({"node":"r","port":"told"})).unwrap();
    film.export_only(&from, 1000).unwrap();
    let frame = film.run_at(Duration::from_millis(2)).unwrap();
    assert_eq!(frame["r"]["told"], 2);
    let error = film.run_at(Duration::from_millis(3)).unwrap_err();
    assert!(error.to_string().contains("No source"));
}

#[test]
fn plain_midi_holds_raw_messages_and_single_values_refuse_append() {
    let place = Place::new();
    let send = r#"channel = 0;
    static test = 'fields channel:number; in channel; out rejected:string[]';
    execute({ channel }) {
        const rejected = [];
        for (const address of ["screen:One", "channel:A", "page:Result"]) {
            try { write(address + "?append", null); }
            catch (error) { if (String(error).includes("Remove ?append")) rejected.push(address); }
        }
        const patch = performance.now() < 3 ? 8 : 9;
        write("midi:Desk", [
            Uint8Array.of(176 + channel, 0, 3),
            Uint8Array.of(176 + channel, 32, 1),
            Uint8Array.of(192 + channel, patch),
            Uint8Array.of(176 + channel, 7, 90),
        ]);
        return { rejected };
    }"#;
    let a = json!({"kind":"play"});
    let b = json!({"kind":"play","values":{"channel":1}});
    let mut live = place.live(&[("play", send)], json!({"a":a, "b":b}));
    live.0.perform(true).unwrap();
    let mut messages = vec![];
    for _ in 0..6 {
        let reply = live.now("a");
        assert_eq!(
            reply["rejected"],
            json!(["screen:One", "channel:A", "page:Result"])
        );
        messages.extend(live.0.said().into_iter().flat_map(|(_, sent, _)| sent));
    }
    let bank = |c: u8, patch| {
        vec![
            vec![176 + c, 0, 3],
            vec![176 + c, 32, 1],
            vec![192 + c, patch],
            vec![176 + c, 7, 90],
        ]
    };
    assert_eq!(
        messages,
        [bank(0, 8), bank(1, 8), vec![vec![192, 9], vec![193, 9]]].concat()
    );
    let reconnect = |live: &mut Live| {
        live.0
            .touch(&[News(
                "to midi:Desk".into(),
                Value::Null,
                Some("Gone".into()),
            )])
            .unwrap();
        live.0
            .touch(&[News("to midi:Desk".into(), Value::Null, None)])
            .unwrap();
        live.now("a");
        live.0
            .said()
            .into_iter()
            .flat_map(|(_, sent, _)| sent)
            .collect::<Vec<_>>()
    };
    assert_eq!(reconnect(&mut live), [bank(0, 9), bank(1, 9)].concat());
    live.update(json!({"a":a}));
    live.now("a");
    assert!(live.0.said().is_empty());
    assert_eq!(reconnect(&mut live), bank(0, 9));
}

#[test]
fn appended_notes_and_bank_changes_keep_their_order() {
    let place = Place::new();
    let sent = "[[176,0,7],[176,32,31],[192,12],[144,60,56],[128,60,0],[144,61,56]]";
    let send = format!(
        "static test = ''; execute() {{ for (const bytes of {sent}) write('midi:Desk?append', Uint8Array.from(bytes)); write('midi:Desk?append', []); return {{}}; }}"
    );
    let mut live = place.live(&[("play", &send)], json!({"a":{"kind":"play"}}));
    live.0.perform(true).unwrap();
    live.now("a");
    let messages = live.0.said().into_iter().flat_map(|(_, sent, _)| sent);
    assert_eq!(json!(messages.collect::<Vec<_>>()).to_string(), sent);
}

#[test]
fn a_lighting_desk_gives_one_level_per_slot_and_no_blackout_on_loss() {
    let place = Place::new();
    let mut engine = place.engine(&[]);
    engine
        .register_at("lights-in", &library_node("lights-in"), None)
        .unwrap();
    let graph = plan(json!({"desk":{"kind":"lights-in"}}));
    let mut live = Live(engine.live(&graph).unwrap(), 0);
    live.0.perform(true).unwrap();
    let idle = json!({"live":false});
    live.gives("desk", &idle);
    let line = "lights:sACN:1";
    assert_eq!(live.0.watched().unwrap().controls, [line.to_owned()].into());
    let frame = |levels: &[u8]| {
        [News(
            line.to_owned(),
            json!({"levels":levels, "live":!levels.is_empty()}),
            None,
        )]
    };
    live.0.touch(&frame(&[255, 0, 51])).unwrap();
    live.gives("desk", &json!({"levels":[1,0,0.2],"live":true}));
    live.0.touch(&frame(&[])).unwrap();
    live.gives("desk", &idle);
    live.update(json!({"desk":{"kind":"lights-in","values":{"universe":2}}}));
    live.now("desk");
    assert_eq!(
        live.0.watched().unwrap().controls,
        ["lights:sACN:2".to_owned()].into()
    );
    live.update(json!({}));
    live.0
        .advance_to(Duration::from_millis(live.1 + 1), 1)
        .unwrap();
    assert!(live.0.watched().unwrap().controls.is_empty());
}

#[test]
fn a_lamp_gets_three_channels_for_a_color_and_each_number_of_a_plain_list() {
    let place = Place::new();
    let source = "static test = 'out colors:color[] numbers:vector4[]';
        execute() { return {
        colors: [[1, 0.2, 0, 0.5], [0, 0.4, 1, 1]], numbers: [[1, 0.2, 0, 0.6]] }; }";
    for (port, channels) in [
        ("colors", vec![128, 26, 0, 0, 102, 255]),
        ("numbers", vec![255, 51, 0, 153]),
    ] {
        let mut engine = place.engine(&[("source", source)]);
        let lights = library_node("lights");
        engine.register_at("lights", &lights, None).unwrap();
        let graph = plan(json!({
            "source":{"kind":"source"},
            "lights":{"kind":"lights","inputs":{"levels":format!("source.{port}")}}
        }));
        let mut live = Live(engine.live(&graph).unwrap(), 0);
        live.0.perform(true).unwrap();
        live.now("lights");
        let said = live.0.said();
        assert_eq!(said[0].1[1], channels, "{port}");
    }
}

#[test]
fn a_color_never_lies_across_two_groups_of_channels() {
    let place = Place::new();
    let source = "static test = 'out colors:color[] numbers:number[]';
        execute() { return {
        colors: Array(171).fill([1, 0.2, 0, 1]), numbers: Array(513).fill(1) }; }";
    for (port, sizes) in [("colors", [510, 3]), ("numbers", [512, 1])] {
        let mut engine = place.engine(&[("source", source)]);
        let lights = library_node("lights");
        engine.register_at("lights", &lights, None).unwrap();
        let graph = plan(json!({
            "source":{"kind":"source"},
            "lights":{"kind":"lights","inputs":{"levels":format!("source.{port}")}}
        }));
        let mut live = Live(engine.live(&graph).unwrap(), 0);
        live.0.perform(true).unwrap();
        live.now("lights");
        let said = live.0.said();
        let sent = said[0].1[1..].iter().map(Vec::len);
        assert_eq!(sent.collect::<Vec<_>>(), sizes, "{port}");
    }
}

#[test]
fn each_card_of_lights_is_a_source_of_its_own_that_ends_when_nothing_is_shown() {
    let place = Place::new();
    let mut engine = place.engine(&[(
        "source",
        "static test = 'out levels:number[]'; execute() { return { levels: [1, 0.5] }; }",
    )]);
    engine
        .register_at("lights", &library_node("lights"), None)
        .unwrap();
    let card = |universe: u32| json!({"kind":"lights","values":{"protocol":"sACN","universe":universe},"inputs":{"levels":"source.levels"}});
    let graph = plan(json!({"source":{"kind":"source"},"a":card(5),"b":card(5)}));
    let mut live = Live(engine.live(&graph).unwrap(), 0);
    live.0.perform(true).unwrap();
    live.now("a");
    let said = live.0.said();
    let names: Vec<_> = said.iter().map(|(name, ..)| name.clone()).collect();
    assert_eq!(names.len(), 2);
    assert_ne!(names[0], names[1]);
    let place = json!({"protocol":"sACN","host":"","port":5568,"universe":5});
    for (_, messages, _) in &said {
        let told: Value = serde_json::from_slice(&messages[0]).unwrap();
        assert_eq!((told, &*messages[1]), (place.clone(), &[255, 128][..]));
    }
    live.update(json!({"source":{"kind":"source"},"a":card(6)}));
    live.now("a");
    let said = live.0.said();
    assert_eq!((said.len(), &said[0].0), (1, &names[0]));
    let controls = live.0.watched().unwrap().controls;
    assert_eq!(
        controls.into_iter().collect::<Vec<_>>(),
        [format!("to {}", names[0])]
    );
}

#[test]
fn a_web_socket_counts_equal_messages_and_speaks_anew_on_each_connection() {
    let place = Place::new();
    let server = r#"
        import { appendFileSync, writeFileSync } from "node:fs";
        let first = true;
        const server = Bun.serve({
            port: 0, hostname: "127.0.0.1",
            fetch(request, server) { server.upgrade(request); },
            websocket: {
                open(line) { for (const text of ["a", "a", "a"]) line.send(text); },
                message(line, text) {
                    appendFileSync("heard", text + "\n");
                    if (first) { first = false; line.close(); }
                },
            },
        });
        writeFileSync("port", String(server.port));
        await Bun.stdin.text();
        server.stop(true);
    "#;
    let mut server = gemma::bun_command()
        .args(["-e", server])
        .current_dir(place.0.path())
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let port = until(|| place.text("port").parse::<u16>());
    let mut engine = place.engine(&[]);
    let node = library_node("websocket");
    engine.register_at("websocket", &node, None).unwrap();
    let graph = plan(json!({
        "socket":{"kind":"websocket","values":{"message":{"on":true},"address":format!("localhost:{port}")}}
    }));
    let mut live = Live(engine.live(&graph).unwrap(), 0);
    let mut count = 0;
    for connections in [2, 3] {
        live.0.perform(true).unwrap();
        until(|| {
            let now = live.now("socket");
            let heard = place.text("heard");
            count += now["arrived"].as_array().map_or(0, Vec::len);
            let all = heard == "{\"on\":true}\n".repeat(connections);
            if all && count == 3 * connections {
                Ok(())
            } else {
                Err(json!([now, heard, count]))
            }
        });
        live.0.perform(false).unwrap();
    }
    assert!(server.wait().unwrap().success());
}

fn server_ports<const N: usize>() -> [u16; N] {
    let sockets: [_; N] = std::array::from_fn(|_| TcpListener::bind("127.0.0.1:0").unwrap());
    sockets.map(|socket| socket.local_addr().unwrap().port())
}

#[test]
fn a_reopened_server_gets_the_current_network_even_if_it_has_not_changed() {
    let place = Place::new();
    place.put("index.html", "home");
    let [port] = server_ports();
    let line = format!("networks:{port}");
    let devices = gemma::devices::Devices::new(false);
    devices.touch(&line, json!([{"address":"192.168.1.2"}]));
    devices.play(true);
    let reader = format!(
        "static test = 'out link:unknown'; execute() {{ return {{ link: read('server:{port}?index.html')?.link ?? null }}; }}"
    );
    for _ in 0..2 {
        let mut live = place.live(&[("host", &reader)], json!({"page":{"kind":"host"}}));
        live.0.perform(true).unwrap();
        live.now("page");
        devices.watch(live.0.watched().unwrap());
        live.0.touch(&devices.news()).unwrap();
        let link = until(|| {
            live.now("page")["link"]
                .as_str()
                .map(str::to_owned)
                .ok_or(())
        });
        assert_eq!(link, format!("http://192.168.1.2:{port}"));
        live.0.perform(false).unwrap();
    }
}

#[test]
fn visitors_get_only_the_chosen_file_or_the_visible_contents_of_the_chosen_folder() {
    let place = Place::new();
    fs::create_dir(place.path("show")).unwrap();
    place.put("show/index.html", "page");
    place.put("show/style.css", "style");
    place.put("show/.notes", "hidden");
    place.put("notes", "private");
    #[cfg(unix)]
    for (name, to) in [("outside", "../notes"), ("inside", ".notes")] {
        std::os::unix::fs::symlink(to, place.path(&format!("show/{name}"))).unwrap();
    }
    let node = "static test = 'out got:unknown';
        async execute() {
        const file = read('server:127.0.0.1:ONE?show/index.html'), folder = read('server:127.0.0.1:ALL?show/');
        if (!file || !folder) return { got: null };
        const get = async (door, path) => {
            const reply = await fetch(door.link + '/' + path);
            return reply.ok ? reply.text() : [reply.status, await reply.text()];
        };
        return { got: await Promise.all([get(file, ''), get(file, 'style.css'), get(folder, 'style.css'),
            ...['.notes', 'inside', 'outside', 'missing'].map(path => get(folder, path))]) };
    }";
    let [one, all] = server_ports();
    let node = node
        .replace("ONE", &one.to_string())
        .replace("ALL", &all.to_string());
    let mut live = place.live(&[("door", &node)], json!({"door":{"kind":"door"}}));
    live.0.perform(true).unwrap();
    let no = json!([404, ""]);
    live.gives("door", &json!({"got":["page",no,"style",no,no,no,no]}));
}

#[test]
fn web_server_shares_one_page_reports_a_taken_port_and_closes_on_the_last_read() {
    let place = Place::new();
    place.put("a.html", "a");
    place.put("b.html", "b");
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = taken.local_addr().unwrap();
    let node = format!("page = 'a.html';
        static test = 'fields page:string; in page; out link:string';
        execute({{ page }}) {{ return {{ link: read(`server:{address}?${{page}}`)?.link ?? null }}; }}");
    let mut live = place.live(&[("host", &node)], json!({"one":{"kind":"host"}}));
    live.0.perform(true).unwrap();
    live.gives("one", &json!(format!("Port {} is in use", address.port())));
    drop(taken);
    let up = json!({"link":format!("http://{address}")});
    live.gives("one", &up);
    live.update(json!({"one":{"kind":"host"}, "two":{"kind":"host"}}));
    live.gives("two", &up);
    live.update(json!({"one":{"kind":"host"}, "two":{"kind":"host","values":{"page":"b.html"}}}));
    live.gives(
        "two",
        &json!(format!(
            "Another node already shows a.html at server:{address}"
        )),
    );
    live.update(json!({"two":{"kind":"host","values":{"page":"b.html"}}}));
    live.gives("two", &up);
    live.update(json!({}));
    until(|| {
        live.1 += 1;
        live.0.advance_to(Duration::from_millis(live.1), 1).unwrap();
        TcpListener::bind(address).map(drop)
    });
}

fn open_tab(place: &Place, port: u16, script: &str) -> std::process::Child {
    let client = r#"
        import { appendFileSync, existsSync } from "node:fs";
        const here = new URL("http://127.0.0.1:PORT/");
        const source = await (await fetch(new URL("gemma.js", here))).text();
        const run = new Function("location", "document", "addEventListener", "PerformanceObserver", source);
        run(here, { addEventListener() {} }, () => {}, class { observe() {} });
        SCRIPT
        await Bun.stdin.text();
        process.exit(0);
    "#
    .replace("PORT", &port.to_string())
    .replace("SCRIPT", script);
    gemma::bun_command()
        .args(["-e", &client])
        .current_dir(place.0.path())
        .stdin(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn a_server_address_delivers_bursts_in_order_and_answers_on_its_port() {
    for wait in ["", "async"] {
        let place = Place::new();
        place.put("vote.html", "Vote");
        let [port] = server_ports();
        let reader = "static test = 'out seen:unknown'; WAIT execute() {
            const door = read('server:127.0.0.1:PORT?vote.html');
            if (!door) return { seen: null };
            const visitor = door.visitors[0];
            let seen = this.seen ?? 0;
            for (const value of visitor?.sent ?? []) {
                if (seen < 250) {
                    if (value !== Math.floor(seen / 2)) throw 'Out of order';
                } else {
                    try { value.point.x = 22; } catch {}
                    if (value.point.x !== 2 || visitor.value.point.x !== 2) throw 'Changed';
                    write('server:PORT', value.word);
                    const pixels = 'x'.repeat(720000);
                    for (let offset = 0; offset < 12; offset++) write('server:PORT/1', { offset, pixels });
                    write('server:PORT/1', 'reply');
                    if (write('server:PORT/92', 'gone')) throw 'Nobody there';
                }
                ++seen;
            }
            return { seen: this.seen = seen };
        }"
        .replace("WAIT", wait)
        .replace("PORT", &port.to_string());
        let mut live = place.live(&[("reader", &reader)], json!({"read":{"kind":"reader"}}));
        live.0.perform(true).unwrap();
        live.gives("read", &json!({"seen":0}));
        let mut tab = open_tab(
            &place,
            port,
            r#"
            const word = "A literal __proto__ word", stars = "x🌟".repeat(500000);
            gemma.onmessage = ({ data }) => {
                if (data?.pixels?.length === 720000) appendFileSync("heard", data.offset + " ");
                else if (data === word + stars) appendFileSync("heard", word + "\n");
                else appendFileSync("heard", data + "\n");
            };
            for (let i = 0; i < 250; ++i) gemma.send(Math.floor(i / 2));
            gemma.send({ point: { x: 2 }, word: word + stars });
            "#,
        );
        live.gives("read", &json!({"seen":251}));
        until(|| {
            let heard = place.text("heard");
            (heard == "A literal __proto__ word\n0 1 2 3 4 5 6 7 8 9 10 11 reply\n")
                .then_some(())
                .ok_or(heard)
        });
        assert!(tab.wait().unwrap().success());
    }
}

#[test]
fn a_slow_tab_gets_one_large_reply_and_the_latest_broadcast_whole() {
    let place = Place::new();
    place.put("view.html", "View");
    let [port] = server_ports();
    let reader = "static test = 'out sent:number'; execute() {
        const door = read('server:127.0.0.1:PORT?view.html');
        if (!door) return { sent: -1 };
        if (door.visitors[0]?.sent.length) {
            write('server:PORT/1', 'x'.repeat(20000000));
            this.start = performance.now();
        }
        const sent = Math.min(3, performance.now() - (this.start ?? performance.now()));
        if (sent) write('server:PORT', { sent, stars: 'y'.repeat(1500000) });
        return { sent };
    }"
    .replace("PORT", &port.to_string());
    let mut live = place.live(&[("reader", &reader)], json!({"read":{"kind":"reader"}}));
    live.0.perform(true).unwrap();
    live.gives("read", &json!({"sent":0}));
    let mut tab = open_tab(
        &place,
        port,
        r#"
        gemma.onmessage = ({ data }) => {
            if (data === "x".repeat(20000000)) appendFileSync("heard", "reply ");
            else if (data.stars === "y".repeat(1500000)) appendFileSync("heard", String(data.sent));
        };
        while (gemma.id === null) await Bun.sleep(1);
        gemma.send("go");
        const until = Date.now() + 10000;
        while (!existsSync("resume") && Date.now() < until) Bun.sleepSync(5);
        "#,
    );
    live.gives("read", &json!({"sent":3}));
    place.put("resume", "");
    until(|| {
        let heard = place.text("heard");
        (heard == "reply 3").then_some(()).ok_or(heard)
    });
    assert!(tab.wait().unwrap().success());
}

#[test]
fn what_leads_to_a_node_counts_a_script_that_sends_nothing_yet() {
    let send = "to = '';
        static test = 'fields to:string; in to';
        execute({ to }) { write(to, null); return {}; }";
    let hear =
        "static test = 'out value:unknown'; execute() { return { value: read('channel:a') }; }";
    let nodes = json!({
        "quiet": {"kind": "send", "values": {"to": "channel:a"}},
        "other": {"kind": "send", "values": {"to": "channel:b"}},
        "hear": {"kind": "hear"},
    });
    let mut live = Place::new().live(&[("send", send), ("hear", hear)], nodes);
    live.now("quiet");
    live.now("other");
    live.gives("hear", &json!({"value": null}));
    let from = gemma::Endpoint {
        node: "hear".into(),
        port: "value".into(),
    };
    let feeds = live.0.feeds(&from).unwrap().nodes;
    assert_eq!(feeds, ["hear", "quiet"].map(String::from).into());
}

#[test]
fn the_server_follows_loaded_files_even_between_ticks() {
    for (page, path) in [("show/index.html", "/"), ("show/", "/style.css")] {
        let place = Place::new();
        fs::create_dir(place.path("show")).unwrap();
        place.put("show/index.html", "page");
        let [port] = server_ports();
        let reader = format!(
            "static test = 'out ready:boolean'; execute() {{ return {{ ready: !!read('server:127.0.0.1:{port}?{page}') }}; }}"
        );
        let mut live = place.live(&[("reader", &reader)], json!({"door":{"kind":"reader"}}));
        live.0.perform(true).unwrap();
        live.gives("door", &json!({"ready":true}));
        let client = r#"
            import { writeFileSync } from "node:fs";
            const tab = new WebSocket("ws://127.0.0.1:PORT/?tab");
            tab.onopen = () => tab.send("?PATH");
            tab.onmessage = ({ data }) => {
                const { file, stamp } = JSON.parse(data);
                if (file === "PATH") writeFileSync("stamp", stamp);
            };
            await Bun.stdin.text();
            tab.close();
        "#
        .replace("PORT", &port.to_string())
        .replace("PATH", path);
        let mut tab = gemma::bun_command()
            .args(["-e", &client])
            .current_dir(place.0.path())
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let before = until(|| {
            Some(place.text("stamp"))
                .filter(|s| !s.is_empty())
                .ok_or(())
        });
        if path == "/" {
            place.put("show/draft", "new contents");
            fs::rename(place.path("show/draft"), place.path(page)).unwrap();
        } else {
            place.put("show/style.css", "new contents");
        }
        until(|| {
            let stamp = place.text("stamp");
            (!stamp.is_empty() && stamp != before)
                .then_some(())
                .ok_or(stamp)
        });
        assert!(tab.wait().unwrap().success());
    }
}
