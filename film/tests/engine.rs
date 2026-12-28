use crate::{films::film, patience::until};
use gemma::{Engine, Graph, LiveGraph, MediaBuffer};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, time::Duration};

const TELLER: &str = "import { openFilm } from '@gemma/core/internal.ts';
export default {
    settings: { path: setting(string(), ''), times: setting(array(number()), [0]) }, outputs: { number: number(), ready: boolean() },
    execute({ path, times }) {
        const film = openFilm(path), time = times[Math.min(times.length - 1, Math.floor(performance.now() / 1000 + 1e-6))];
        const picture = film?.show(time);
        if (!picture) return null;
        const light = picture.data, row = 8 * film.width;
        return { ready: film.ready(time), number: Array.from({ length: 16 }, (_, i) => light[4 * (row + 16 * i + 8)] > 0.5 ? 1 << i : 0).reduce((a, b) => a + b) };
    },
};";
const TIMES: [f64; 9] = [0., 2.5, 0.31, 2.95, 2.9, 1.2, 0.033, 0.066, 0.099];
const NUMBERS: [u32; 9] = [0, 75, 9, 88, 87, 36, 0, 1, 2];

fn graph(nodes: &Value) -> Graph {
    serde_json::from_value(json!({ "nodes": nodes })).unwrap()
}

fn graphics() -> bool {
    let wanted = std::env::var_os("GEMMA_NO_GRAPHICS").is_none();
    if !wanted {
        eprintln!("NOT CHECKED, because GEMMA_NO_GRAPHICS is set");
    }
    wanted
}

fn teller() -> (Engine, Graph) {
    let mut engine = Engine::new().unwrap();
    engine.register_at("teller", TELLER, None).unwrap();
    let config = json!({ "path": film("plain.mp4"), "times": TIMES });
    let graph = graph(&json!({"teller":{"kind":"teller","settings":config}}));
    (engine, graph)
}

#[test]
fn an_export_waits_for_every_picture() {
    if !graphics() {
        return;
    }
    let (mut engine, graph) = teller();
    let mut plan = engine.compile(&graph).unwrap();
    for (second, number) in (0..).zip(NUMBERS) {
        let values = plan.run_at(Duration::from_secs(second)).unwrap();
        assert_eq!(values["teller"]["ready"], true);
        assert_eq!(values["teller"]["number"], number, "second {second}");
    }
}

#[test]
fn a_waiting_project_comes_to_the_right_picture() {
    if !graphics() {
        return;
    }
    let (engine, graph) = teller();
    let mut live = engine.live(&graph).unwrap();
    for (second, number) in (0..).zip(NUMBERS) {
        until(|| {
            let time = Duration::from_secs(second);
            let progress = live.advance_to(time, usize::MAX).unwrap();
            live.refresh_at(&["teller".into()], time).unwrap();
            let seen = &live.results()["teller"];
            if !progress.reached || seen["ready"] != true {
                return false;
            }
            assert_eq!(seen["number"], number, "second {second}");
            progress.running == 0
        });
    }
}

#[test]
fn the_first_live_tick_waits_for_the_requested_picture_without_aging() {
    if !graphics() {
        return;
    }
    let mut engine = Engine::new().unwrap();
    engine
        .register_at(
            "watch",
            r#"import { openFilm } from '@gemma/core/internal.ts';
        export default {
            settings: { path: setting(string(), '') },
            outputs: { ready: boolean() },
            execute({ path }) {
                const film = openFilm(path), picture = film?.show(1.2);
                return { ready: !!picture && film.ready(1.2) && !performance.now() && !delta() };
            }
        }"#,
            None,
        )
        .unwrap();
    let nodes = json!({"watch":{"kind":"watch","settings":{"path":film("plain.mp4")}}});
    let mut live = engine.live(&graph(&nodes)).unwrap();
    assert!(live.play_to(Duration::ZERO).unwrap().pending);
    until(|| {
        let p = live.play_to(Duration::from_secs(2)).unwrap();
        assert_eq!(p.time, 0.);
        !p.pending
    });
    live.refresh_at(&["watch".into()], Duration::ZERO).unwrap();
    assert_eq!(
        live.results()["watch"]["ready"],
        true,
        "{:?}",
        live.errors()
    );
}

#[test]
fn a_replaced_film_changes_its_length_with_its_picture() {
    if !graphics() {
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let [place, fresh] = ["film", "fresh"].map(|name| folder.path().join(name));
    let put = |name| {
        fs::copy(film(name), &fresh).unwrap();
        fs::rename(&fresh, &place).unwrap();
    };
    let source = "import { openFilm } from '@gemma/core/internal.ts';
        export default {
            settings: { path: setting(string(), '') }, outputs: { short: boolean(), blue: boolean(), ready: boolean() },
            execute({ path }) {
                const film = openFilm(path), at = Math.round(performance.now() * 0.06) % 2 ? 2.9 : 0, light = film?.show(at)?.data;
                return light ? { ready: film.ready(at), short: film.seconds < 1, blue: light[2] - light[0] > 0.1 } : null;
            },
        };";
    let mut engine = Engine::new().unwrap();
    engine.register_at("watch", source, None).unwrap();
    put("plain.mp4");
    let nodes = json!({"watch":{"kind":"watch","settings":{"path":place}}});
    let mut live = engine.live(&graph(&nodes)).unwrap();
    let mut time = Duration::ZERO;
    for (i, name) in ["plain.mp4", "blue-709.mp4"]
        .into_iter()
        .cycle()
        .take(6)
        .enumerate()
    {
        put(name);
        until(|| {
            time += Duration::from_nanos(16_666_667);
            live.advance_to(time, usize::MAX).unwrap();
            live.refresh_at(&["watch".into()], time).unwrap();
            let shown = &live.results()["watch"];
            if i > 0 {
                assert!(shown["blue"].is_boolean());
            }
            assert_eq!(shown["short"], shown["blue"], "{i}");
            if shown["ready"] == true {
                assert_eq!(shown["short"], i % 2 == 1);
            }
            shown["ready"] == true
        });
    }
}

#[test]
fn every_film_shows_its_own_colors() {
    if !graphics() {
        return;
    }
    let mut engine = Engine::new().unwrap();
    let library = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../libraries/graphics/video.ts"
    );
    let source = format!("export {{ default }} from {library:?};");
    engine.register_at("video", &source, None).unwrap();
    for name in ["blue-601.mp4", "blue-709.mp4", "blue-2020.mkv"] {
        let nodes = json!({"video":{"kind":"video","settings":{"file":film(name)}}});
        let mut plan = engine.compile(&graph(&nodes)).unwrap();
        plan.run_at(Duration::ZERO).unwrap();
        let picture = match plan.read_buffer("video", "image", None) {
            Ok(MediaBuffer::Bytes(bytes)) => bytes,
            Ok(_) => panic!("expected bytes"),
            Err(error) => panic!("{error}"),
        };
        for (shown, wanted) in picture[..4].iter().zip([51, 102, 204, 255]) {
            assert!(shown.abs_diff(wanted) <= 3, "{name}: {:?}", &picture[..4]);
        }
    }
}

#[cfg(target_os = "linux")]
fn reader(film: &Path) -> Option<String> {
    let reads = |program: &Path| {
        let own = fs::read_link(program.join("exe")).is_ok_and(|exe| exe.ends_with("gemma-film"));
        let files = fs::read_dir(program.join("fd")).into_iter().flatten();
        let mut files = files.flatten().filter(|_| own);
        files.any(|file| fs::read_link(file.path()).is_ok_and(|file| file == film))
    };
    let programs = fs::read_dir("/proc").unwrap().flatten();
    let found = programs
        .map(|program| program.path())
        .find(|at| reads(at))?;
    Some(found.file_name()?.to_str()?.to_owned())
}

#[cfg(target_os = "linux")]
#[test]
fn a_film_that_brings_its_reader_down_twice_stays_out_alone() {
    if !graphics() {
        return;
    }
    let folder = tempfile::tempdir().unwrap();
    let films = ["bad", "good"].map(|name| folder.path().join(name));
    for copy in &films {
        fs::copy(film("plain.mp4"), copy).unwrap();
    }
    let ids = ["bad", "good"].map(str::to_owned);
    let node = |i: usize| {
        let config = json!({ "path": films[i], "times": [0] });
        json!({ "kind": "teller", "settings": config })
    };
    let mut engine = Engine::new().unwrap();
    engine.register_at("teller", TELLER, None).unwrap();
    let mut live = engine
        .live(&graph(&json!({ "bad": node(0), "good": node(1) })))
        .unwrap();
    let mut time = Duration::ZERO;
    let mut play = |done: &dyn Fn(&LiveGraph) -> bool| {
        until(|| {
            time += Duration::from_millis(5);
            live.advance_to(time, usize::MAX).unwrap();
            live.refresh_at(&ids, time).unwrap();
            done(&live).then_some(()).ok_or(live.errors().clone())
        });
    };
    let shows = |live: &LiveGraph, i: usize| live.results()[&ids[i]]["number"] == 0;
    play(&|live| shows(live, 0) && shows(live, 1));
    let [bad, good] = [0, 1].map(|i| reader(&films[i]).unwrap());
    let kill = |program: &str| {
        let killed = Command::new("kill").args(["-9", program]).status();
        assert!(killed.unwrap().success());
    };
    kill(&bad);
    let next = std::cell::RefCell::new(None);
    play(&|_| {
        *next.borrow_mut() = reader(&films[0]).filter(|program| *program != bad);
        next.borrow().is_some()
    });
    kill(&next.take().unwrap());
    play(&|live| {
        let error = live.errors().get(&ids[0]);
        error.is_some_and(|error| error.contains("crash")) && shows(live, 1)
    });
    assert_eq!(reader(&films[0]), None);
    assert_eq!(reader(&films[1]), Some(good));
}
