use crate::common::{graphics, library_node, wire, wired};
use crate::fixture::Fixture;
use crate::patience::{again, until};
use gemma::{CompiledGraph, Endpoint, Engine, Graph, LiveGraph};
use gemma_shared::Real as _;
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

const PAINT: &str =
    "export default class {
    static test = 'out image:texture';
    execute() {
    const data = new Float16Array(18 * 16 * 4).fill(1);
    for (let i = 0; i < 288; i++) data[4 * i] = performance.now() % 256 / 255, data[4 * i + 1] = 4.5;
    return [{ image: { width: 18, height: 16, data } }];
}
}";
const DRAWN: &str = "import { pass } from 'ROOT/libraries/graphics/index.ts';
export default class {
        static test = 'out image:texture';
        execute() { return [pass(`fn draw(at: vec2f) -> vec4f {
        return select(vec4f(0.5, 0, 0, 0.5), vec4f(0, 0.2159, 1, 1), at.x > 8.0);
    }`, { size: [16, 16] })]; }
    }";
const LAID: &str = "export default class {
    static test = 'out image:texture';
    execute() {
    const data = new Uint8Array(16 * 16 * 4);
    for (let i = 0; i < 256; i++) data.set(i % 16 < 8 ? [255, 0, 0, 128] : [0, 128, 255, 255], 4 * i);
    return [{ image: { width: 16, height: 16, data } }];
}
}";
const REST: &str = "export default class {
    static test = 'out sound:sound data:unknown';
    execute() { return [{
    sound: { rate: 48000, samples: new Float32Array(2 * Math.round(48000 * delta())).fill(0.5) },
    data: [{ name: 'a, b', size: 1 }, { size: 2.5, place: [1, 2] }] }]; }
}";
const TAKE: &str = "import { internal, saver } from '@gemma/core/internal.ts';
export default class {
    static [internal] = { saves: true };
    file = '';
    start = 0;
    end = 9;
    hush = 9;
    static test = 'fields file:string start:number end:number hush:number; in file start end hush';
    execute([{ file, start, end, hush }]) {
    const take = saver(0), now = performance.now() / 1000, on = now >= start && now < end, going = take.file !== null;
    if (on && !going) take.start(file, undefined, true);
    if (on || going) take.sound(now >= hush ? null : { rate: 48000,
        samples: new Float32Array(2 * Math.round(48000 * delta())).fill((1 + Math.floor(now) % 3) / 4) });
    if (going && !on) take.finish(); return [{}]; }
}";

struct Desk {
    folder: tempfile::TempDir,
    live: LiveGraph,
    paint: &'static str,
    file: String,
    start: Instant,
    time: Duration,
}

fn graph(paint: &str, file: &str, pressed: bool) -> Graph {
    let nodes = json!({
        "image":{"kind":paint},
        "rest":{"kind":"rest"},
        "save":{"kind":"save","values":{"file": file, "button": pressed}}
    });
    let wires = [("image", "image"), ("rest", "sound"), ("rest", "data")];
    wired(
        nodes,
        wires.map(|(from, port)| wire([from, port, "save", port])),
    )
}

impl Desk {
    fn new() -> Self {
        Self::with(&[("paint", PAINT)])
    }

    fn with(paints: &[(&'static str, &str)]) -> Self {
        Self::around("target", paints)
    }

    fn around(place: &str, paints: &[(&'static str, &str)]) -> Self {
        let folder = tempfile::tempdir_in(place).unwrap();
        let prelude = include_str!("../src/prelude.ts");
        let mut engine =
            Engine::in_project(folder.path(), prelude, Some(Duration::from_secs(5))).unwrap();
        for (kind, source) in paints.iter().chain(&[("rest", REST)]) {
            engine.fixture(kind, source).unwrap();
        }
        let path = crate::common::node_file("save");
        let save = format!(
            "import Save from {path:?};
            export default class extends Save {{
                button = false;
                execute(rows) {{
                    if (this.button) this.pressed.add(0);
                    else this.pressed.delete(0);
                    return super.execute(rows);
                }}
            }}"
        );
        let mut signature = gemma::signatures::shipped(path).unwrap().unwrap().clone();
        let trigger = signature.inputs["save"].clone();
        signature.fields.insert("button".into(), trigger.clone());
        signature.fields.insert("save".into(), trigger);
        signature.inputs["save"].field = Some("save".into());
        engine
            .register_signed_at("save", &save, None, Some(&signature))
            .unwrap();
        let paint = paints[0].0;
        let live = engine.live(&graph(paint, "", false)).unwrap();
        let start = Instant::now();
        let file = String::new();
        let mut desk = Self {
            folder,
            live,
            paint,
            file,
            start,
            time: Duration::ZERO,
        };
        desk.go();
        desk
    }

    fn go(&mut self) {
        self.time = self.start.elapsed();
        self.live.rehearse_to(self.time, None).unwrap();
        again();
    }

    fn button(&mut self, pressed: bool) {
        let graph = graph(self.paint, &self.file, pressed);
        self.live.update(&graph).unwrap();
    }

    fn update(&mut self, pressed: bool) {
        self.button(pressed);
        self.go();
    }

    fn press(&mut self) {
        self.update(true);
        self.update(false);
    }

    fn name(&mut self, file: &str) {
        self.file = file.into();
        self.update(false);
    }

    fn turn(&mut self, paint: &'static str) {
        self.paint = paint;
        self.update(false);
    }

    fn saved(&mut self) -> Value {
        self.live.refresh_at(&["save".into()], self.time).unwrap();
        self.live.results()["save"]["savedFile"][0].clone()
    }

    fn arrives(&mut self, name: &str) {
        let file = self.folder.path().real().unwrap().join(name);
        until(|| {
            self.go();
            let saved = self.saved();
            (saved == json!(file))
                .then_some(())
                .ok_or((saved, self.live.errors().clone()))
        });
    }

    fn learns(&mut self, name: &str) {
        let known = ("save".to_owned(), "file".to_owned(), name.to_owned());
        until(|| {
            self.go();
            let taken = self.live.taken();
            taken.contains(&known).then_some(()).ok_or(taken)
        });
    }

    fn shows(&self, name: &str) -> Vec<[u8; 3]> {
        Self::decode(&self.folder.path().join(name)).unwrap()
    }

    fn decode(file: &Path) -> Result<Vec<[u8; 3]>, String> {
        let shown = Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(file)
            .args([
                "-fps_mode",
                "passthrough",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "-",
            ])
            .output()
            .unwrap();
        if !shown.status.success() || shown.stdout.is_empty() {
            let bytes = fs::metadata(file).map(|meta| meta.len());
            let why = String::from_utf8_lossy(&shown.stderr);
            return Err(format!(
                "{file:?} ({bytes:?} bytes), {}. {why}",
                shown.status
            ));
        }
        Ok(shown.stdout.as_chunks::<3>().0.to_vec())
    }

    fn new_trouble(&mut self) -> String {
        let before = self.live.errors().get("save").cloned();
        self.press();
        until(|| {
            self.go();
            self.saved();
            let said = self.live.errors().get("save");
            said.filter(|_| said != before.as_ref()).cloned().ok_or(())
        })
    }

    fn runs(&mut self, seconds: f64) {
        let start = Instant::now();
        until(|| {
            self.go();
            start.elapsed().as_secs_f64() > seconds
        });
    }
}

const BLUE: [u8; 3] = [0, 128, 255];

fn close(shown: [u8; 3], color: [u8; 3]) -> bool {
    shown.iter().zip(color).all(|(a, b)| a.abs_diff(b) < 9)
}

fn files(folder: &Path) -> Vec<String> {
    let files = fs::read_dir(folder).unwrap();
    let mut files: Vec<_> = files
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    files
}

#[test]
fn a_recording_ends_when_the_project_sleeps_or_closes() {
    fn record(desk: &mut Desk) {
        desk.button(true);
        let start = desk.live.step().unwrap().time;
        desk.button(false);
        let end = Duration::from_secs_f64(start + 0.3);
        until(|| desk.live.rehearse_to(end, None).unwrap().reached);
        desk.start = Instant::now() - end;
    }

    let mut desk = Desk::new();
    desk.live.perform(true).unwrap();
    desk.name("take.mp4");
    fs::write(desk.folder.path().join("take.mp4"), "mine").unwrap();
    record(&mut desk);
    desk.live.perform(false).unwrap();
    let film = desk.folder.path().join("take 2.mp4");
    until(|| film.exists());
    desk.live.perform(true).unwrap();
    desk.arrives("take 2.mp4");
    assert_eq!(
        fs::read(desk.folder.path().join("take.mp4")).unwrap(),
        b"mine"
    );
    let told = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_name,width,height,duration,duration_ts,time_base",
            "-of",
            "json",
        ])
        .arg(film)
        .output()
        .unwrap();
    let told: Value = serde_json::from_slice(&told.stdout).unwrap();
    let [picture, sound] = [0, 1].map(|i| &told["streams"][i]);
    assert_eq!([&picture["width"], &picture["height"]], [18, 16], "{told}");
    let seconds: f64 = picture["duration"].as_str().unwrap().parse().unwrap();
    assert!((0.3..=0.316667).contains(&seconds), "{told}");
    assert_eq!(sound["codec_name"], "aac");
    assert_eq!(sound["time_base"], "1/48000");
    assert_eq!(sound["duration_ts"], 14_400, "{told}");

    desk.name("take.wav");
    record(&mut desk);
    let Desk { folder, live, .. } = desk;
    drop(live);
    until(|| files(folder.path()).contains(&"take.wav".into()));
    assert_eq!(files(folder.path()), ["take 2.mp4", "take.mp4", "take.wav"]);
    let wave = fs::read(folder.path().join("take.wav")).unwrap();
    assert_eq!([&wave[..4], &wave[36..40]], [b"RIFF", b"data"]);
    let size = u32::from_le_bytes(wave[40..44].try_into().unwrap()) as usize;
    assert_eq!(size, wave.len() - 44);
    assert_eq!(size, 14_400 * 6);
    assert!(wave[44..].iter().any(|byte| *byte != 0));
}

#[test]
fn a_film_goes_along_when_its_project_moves() {
    for (renamed, late) in [(true, false), (true, true), (false, false), (false, true)] {
        let mut desk = Desk::new();
        desk.live.perform(true).unwrap();
        desk.press();
        desk.runs(0.1);
        if late {
            desk.press();
            let film = desk.folder.path().join("take.mp4");
            until(|| {
                let there = film.exists();
                if !there {
                    desk.go();
                }
                there
            });
        }
        let mut new = tempfile::tempdir_in("target").unwrap();
        let [from, to] = [&desk.folder, &new].map(|folder| folder.path().real().unwrap());
        if renamed {
            desk.live.aside(true);
            fs::remove_dir(&to).unwrap();
            fs::rename(&from, &to).unwrap();
            std::mem::swap(&mut desk.folder, &mut new);
        }
        desk.live.move_to(&from, &to, !renamed).unwrap();
        if !late {
            desk.runs(0.1);
            desk.press();
        }
        desk.arrives("take.mp4");
        assert_eq!(files(desk.folder.path()), ["take.mp4"]);
        assert!(!desk.shows("take.mp4").is_empty());
        if renamed {
            desk.learns("take.mp4");
        } else {
            assert!(files(&to).is_empty());
        }
    }
}

#[test]
fn a_film_goes_along_without_the_node_that_took_it() {
    let mut desk = Desk::new();
    desk.live.perform(true).unwrap();
    desk.press();
    desk.runs(0.1);
    let bare = serde_json::from_value(json!({"nodes":{}})).unwrap();
    let new = tempfile::tempdir_in("target").unwrap();
    let [from, to] = [&desk.folder, &new].map(|folder| folder.path().real().unwrap());
    desk.live.update(&bare).unwrap();
    desk.go();
    desk.live.aside(true);
    fs::remove_dir(&to).unwrap();
    fs::rename(&from, &to).unwrap();
    desk.live.move_to(&from, &to, false).unwrap();
    until(|| {
        desk.go();
        files(&to) == ["take.mp4"]
    });
    assert_eq!(desk.live.taken(), []);
}

#[cfg(target_os = "linux")]
#[test]
fn a_film_keeps_recording_when_its_folder_moves_between_drives() {
    let mut desk = Desk::around("/dev/shm", &[("paint", PAINT)]);
    desk.live.perform(true).unwrap();
    desk.press();
    let from = desk.folder.path().real().unwrap();
    let draft = until(|| {
        desk.go();
        files(&from)
            .into_iter()
            .find(|name| name.ends_with(".made"))
            .ok_or(())
    });
    let new = tempfile::tempdir_in("target").unwrap();
    let to = new.path().real().unwrap();
    desk.live.aside(true);
    fs::copy(from.join(&draft), to.join(&draft)).unwrap();
    let snapshot = fs::read(to.join(&draft)).unwrap();
    let old = std::mem::replace(&mut desk.folder, new);
    old.close().unwrap();
    desk.live.move_to(&from, &to, false).unwrap();
    desk.runs(0.1);
    desk.press();
    desk.arrives("take.mp4");
    assert!(!desk.shows("take.mp4").is_empty());
    assert_eq!(fs::read(to.join(&draft)).unwrap(), snapshot);
}

#[test]
fn closing_saves_the_first_picture_and_lets_its_maker_finish_writing() {
    let paint = "import { write } from '@gemma/core';
        import { existsSync } from 'node:fs';
        export default class {
            static test = 'out image:texture';
            async *execute() {
            try {
                write('log', '[');
                yield [{ image: { width: 18, height: 16, data: new Uint8Array(18 * 16 * 4) } }];
            } finally {
                while (!existsSync('go')) await Bun.sleep(1);
                write('log?append', ']');
            }
        }
        }";
    let mut desk = Desk::with(&[("paint", PAINT), ("writer", paint)]);
    desk.live
        .update(&graph("writer", "still.png", true))
        .unwrap();
    desk.live.step().unwrap();
    let Desk { folder, live, .. } = desk;
    drop(live);
    let file = folder.path().join("still.png");
    until(|| file.exists());
    assert_eq!(image::image_dimensions(file).unwrap(), (18, 16));
    fs::write(folder.path().join("go"), "").unwrap();
    until(|| fs::read(folder.path().join("log")).unwrap_or_default() == b"[]");
}

#[cfg(target_os = "linux")]
fn kill(desk: &mut Desk, all: bool) {
    let own = format!("save {}", desk.folder.path().real().unwrap().display());
    let helper = until(|| {
        desk.go();
        let found = Command::new("pgrep").args(["-f", &own]).output().unwrap();
        String::from_utf8(found.stdout)
            .unwrap()
            .trim()
            .parse::<u32>()
    });
    let file = until(|| {
        desk.go();
        fs::read_dir(format!("/proc/{helper}/fd"))
            .unwrap()
            .flatten()
            .filter_map(|entry| fs::read_link(entry.path()).ok())
            .find(|path| path.extension().is_some_and(|ext| ext == "made"))
            .ok_or(helper)
    });
    let mut length = 0;
    until(|| {
        desk.go();
        let before = length;
        length = fs::metadata(&file).unwrap().len();
        length > before && Desk::decode(&file).is_ok()
    });
    let whom = if all {
        format!("-{helper}")
    } else {
        helper.to_string()
    };
    let sent = Command::new("kill").args(["-KILL", "--", &whom]).status();
    assert!(sent.unwrap().success());
}

#[cfg(target_os = "linux")]
#[test]
fn a_film_outlives_its_helper_also_on_another_drive() {
    for (around, paint, all) in [("target", PAINT, false), ("/dev/shm", LAID, true)] {
        let mut desk = Desk::around(around, &[("paint", paint)]);
        desk.live.perform(true).unwrap();
        desk.press();
        let new = tempfile::tempdir_in(around).unwrap();
        let [from, to] = [&desk.folder, &new].map(|folder| folder.path().real().unwrap());
        if !all {
            fs::write(to.join("take.mp4"), "older").unwrap();
            desk.live.move_to(&from, &to, true).unwrap();
        }
        kill(&mut desk, all);
        if all {
            desk.live.aside(true);
            fs::remove_dir(&to).unwrap();
            fs::rename(&from, &to).unwrap();
            desk.live.move_to(&from, &to, false).unwrap();
            desk.folder = new;
        }
        let trouble = until(|| {
            desk.go();
            desk.saved();
            desk.live.errors().get("save").cloned().ok_or(())
        });
        let film = desk
            .folder
            .path()
            .real()
            .unwrap()
            .join("take unfinished.mp4");
        let told = format!(
            "The film up to there is saved as {}. The program that saves files stopped.",
            film.display()
        );
        assert_eq!(trouble, told);
        if !all {
            assert_eq!(fs::read(to.join("take.mp4")).unwrap(), b"older");
        }
        desk.arrives("take unfinished.mp4");
        assert_eq!(files(desk.folder.path()), ["take unfinished.mp4"]);
        assert!(!desk.shows("take unfinished.mp4").is_empty());
    }
}

#[test]
fn a_film_has_the_colors_of_its_pictures() {
    if !graphics() {
        return;
    }
    let drawn = DRAWN.replace("ROOT", env!("GEMMA_TEST_ROOT"));
    let mut desk = Desk::with(&[("drawn", &drawn), ("laid", LAID)]);
    desk.live.perform(true).unwrap();
    desk.name("take.mp4");
    desk.press();
    desk.runs(0.1);
    desk.turn("laid");
    desk.runs(0.1);
    desk.press();
    desk.arrives("take.mp4");
    let pixels = desk.shows("take.mp4");
    for frame in [&pixels[..16 * 16], &pixels[pixels.len() - 16 * 16..]] {
        for (at, color) in [(2, [188, 0, 0]), (13, BLUE)] {
            let shown = frame[8 * 16 + at];
            assert!(close(shown, color), "{shown:?} instead of {color:?}");
        }
    }
}

#[test]
fn a_press_survives_a_change_of_ports_before_the_tick() {
    let mut desk = Desk::new();
    desk.live.perform(false).unwrap();
    desk.live.reset().unwrap();
    for (file, down) in [
        ("rows.json", false),
        ("take.mp4", false),
        ("take.mp4", true),
        ("take.mp4", false),
    ] {
        desk.live.update(&graph("paint", file, down)).unwrap();
        desk.live.rehearse_to(Duration::ZERO, None).unwrap();
    }
    desk.live.step().unwrap();
    desk.live.refresh(&["save".into()]).unwrap();
    assert!(desk.live.errors()["save"].starts_with("Press play first."));
    let before = Duration::from_secs_f64(desk.live.step().unwrap().time);
    for (file, down) in [
        ("rows.json", true),
        ("rows.json", false),
        ("next.png", false),
    ] {
        desk.live.update(&graph("paint", file, down)).unwrap();
        desk.live.rehearse_to(before, None).unwrap();
    }
    desk.start = Instant::now() - Duration::from_secs_f64(desk.live.step().unwrap().time);
    desk.arrives("rows.json");
    assert_eq!(files(desk.folder.path()), ["rows.json"]);
}

#[test]
fn a_save_that_is_on_when_the_project_opens_writes_nothing_yet() {
    fn turn(desk: &mut Desk, file: &str, on: bool) {
        let mut graph = graph("paint", file, false);
        let save = graph.nodes.iter_mut().find(|node| node.id == "save");
        save.unwrap().config.insert("save".into(), on.into());
        desk.live.update(&graph).unwrap();
    }
    let mut desk = Desk::new();
    turn(&mut desk, "first.csv", true);
    desk.live.reset().unwrap();
    desk.live.perform(true).unwrap();
    desk.go();
    for on in [false, true] {
        turn(&mut desk, "next.csv", on);
        desk.go();
    }
    desk.arrives("next.csv");
    assert_eq!(files(desk.folder.path()), ["next.csv"]);
}

fn film(graph: Value, fps: u32, run: impl FnOnce(&mut CompiledGraph)) -> tempfile::TempDir {
    const WRITER: &str = "import { write } from '@gemma/core';
        export default class {
            static test = '';
            async *execute() {
            try { for (;;) { write('ticks?append', String(performance.now() / 250)); yield [{}]; } }
            finally { write('ticks?append', '!'); throw 'late trouble'; }
        }
        }";
    const FAULT: &str = "import { write } from '@gemma/core';
        export default class { static test = ''; async execute() { write('gone/info', 'fault'); throw 'no answer'; } }";
    let folder = tempfile::tempdir_in("target").unwrap();
    let prelude = include_str!("../src/prelude.ts");
    let budget = Some(Duration::from_secs(5));
    let mut engine = Engine::in_project(folder.path(), prelude, budget).unwrap();
    let now = library_node("now");
    for (kind, source) in [
        ("now", &*now),
        ("take", TAKE),
        ("writer", WRITER),
        ("fault", FAULT),
    ] {
        engine.fixture(kind, source).unwrap();
    }
    let graph = serde_json::from_value(graph).unwrap();
    let mut film = engine.compile(&graph).unwrap();
    let source = Endpoint {
        node: "now".into(),
        port: "value".into(),
    };
    film.export_only(&source, fps).unwrap();
    run(&mut film);
    folder
}

#[test]
fn a_film_runs_detached_writers_until_its_exclusive_end_and_reports_their_faults() {
    let graph = json!({"ticks":4,"nodes":{
        "now":{"kind":"now"},"writer":{"kind":"writer"},"fault":{"kind":"fault"},
        "take":{"kind":"take","values":{"file":"tone.wav"}}
    }});
    let mut warnings = Default::default();
    let folder = film(graph, 8, |film| {
        film.run_frame(3, 8).unwrap();
        film.run_frame(3, 8).unwrap();
        film.advance_until(Duration::from_nanos(1_483_333_333))
            .unwrap();
        film.finish().unwrap();
        warnings = film.warned();
    });
    let tone = fs::metadata(folder.path().join("tone.wav")).unwrap();
    assert_eq!(tone.len(), 44 + 71_200 * 6);
    for (node, message) in [
        ("fault", "no answer"),
        ("fault", "There is no such folder: gone"),
        ("writer", "late trouble"),
    ] {
        let mut told = warnings.iter();
        let told = told.any(|(id, text)| id == node && text.contains(message));
        assert!(told, "{warnings:?}");
    }
    let ticks = fs::read_to_string(folder.path().join("ticks")).unwrap();
    assert_eq!(ticks, "012345!");
}

#[test]
fn each_take_gets_its_own_samples_even_when_a_tick_is_longer_than_the_buffer() {
    let graph = json!({"ticks":1,"nodes":{
        "now":{"kind":"now"},
        "all":{"kind":"take","values":{"file":"all.wav"}},
        "cut":{"kind":"take","values":{"file":"cut.wav","hush":2}},
        "one":{"kind":"take","values":{"file":"one.wav","start":1,"end":2}}
    }});
    let folder = film(graph, 30, |film| {
        film.advance_until(Duration::from_secs(3)).unwrap();
        film.finish().unwrap();
    });
    let second = 48_000 * 6;
    let [all, cut, one] = ["all.wav", "cut.wav", "one.wav"]
        .map(|file| fs::read(folder.path().join(file)).unwrap().split_off(44));
    assert_eq!(all.len(), 3 * second);
    let parts = all.as_chunks::<{ 6 * 100 }>().0;
    assert!(parts.iter().all(|part| part.iter().any(|b| *b != 0)));
    assert!(cut[..2 * second] == all[..2 * second]);
    assert!(cut[2 * second..] == vec![0; second]);
    assert!(one == all[second..2 * second]);
}

#[test]
fn a_picture_and_a_table_need_no_playing_project() {
    let mut desk = Desk::new();
    desk.live.perform(false).unwrap();
    let folder = desk.folder.path().to_owned();
    let made = [
        "rows.csv",
        "rows.json",
        "still.exr",
        "still.jpg",
        "still.png",
    ];
    for file in made {
        desk.name(file);
        desk.press();
        desk.arrives(file);
    }
    for file in &made[2..] {
        let size = image::image_dimensions(folder.join(file)).unwrap();
        assert_eq!(size, (18, 16), "{file}");
    }
    let still = image::open(folder.join("still.exr")).unwrap();
    let still = still.into_rgba32f();
    assert_eq!(still.get_pixel(17, 15).0[1..], [4.5, 1., 1.]);
    let text = fs::read_to_string(folder.join("rows.csv")).unwrap();
    assert_eq!(text, "name,size,place\n\"a, b\",1,\n,2.5,\"[1,2]\"\n");
    let data: Value = serde_json::from_slice(&fs::read(folder.join("rows.json")).unwrap()).unwrap();
    assert_eq!(
        data,
        json!([{"name": "a, b", "size": 1}, {"size": 2.5, "place": [1, 2]}])
    );

    desk.name("take.mp4");
    assert!(desk.new_trouble().starts_with("Press play first."));
    desk.name("gone/still.png");
    assert!(desk.new_trouble().ends_with("gone does not exist."));
    assert_eq!(files(&folder), made);
}

#[test]
fn a_file_ends_with_the_item_that_writes_it() {
    const WRITER: &str = "import { internal, saver } from '@gemma/core/internal.ts';
        export default class {
        static [internal] = { saves: true };
        static test = 'in name:string; out name:string';
        execute(rows) {
            performance.now();
            return rows.map(({ name }, i) => {
                const take = saver(i);
                if (!take.name) take.start(name + '.txt');
                take.text('.');
                return { name: take.name };
            });
        }
    }";
    const NAMES: &str = "export default class {
        count = 2;
        static test = 'fields count:number; in count; out names:string[]';
        execute(rows) { return rows.map(({ count }) => ({ names: ['a', 'b'].slice(0, count) })); }
    }";
    let folder = tempfile::tempdir_in("target").unwrap();
    let prelude = include_str!("../src/prelude.ts");
    let budget = Some(Duration::from_secs(5));
    let mut engine = Engine::in_project(folder.path(), prelude, budget).unwrap();
    engine.fixture("writer", WRITER).unwrap();
    engine.fixture("names", NAMES).unwrap();
    let graph = |count: u32| -> Graph {
        let graph = json!({"nodes":{
            "names":{"kind":"names","values":{"count":count}},
            "writer":{"kind":"writer","inputs":{"name":"names.names"}}
        }});
        serde_json::from_value(graph).unwrap()
    };
    let mut live = engine.live(&graph(2)).unwrap();
    live.perform(true).unwrap();
    for (count, there) in [
        (1, vec!["b.txt"]),
        (2, vec!["b.txt"]),
        (1, vec!["b 2.txt", "b.txt"]),
    ] {
        live.step().unwrap();
        live.update(&graph(count)).unwrap();
        until(|| {
            live.step().unwrap();
            let mut files = files(folder.path());
            files.retain(|file| file.ends_with(".txt"));
            (files == there).then_some(()).ok_or(files)
        });
    }
    live.perform(false).unwrap();
    assert!(folder.path().join("a.txt").is_file());
}

#[test]
fn a_run_that_the_card_keeps_waiting_records_nothing() {
    const WRITER: &str = "import { internal, saver } from '@gemma/core/internal.ts';
        export default class {
        static [internal] = { saves: true };
        static test = '';
        execute() {
        const take = saver(0), { card } = globalThis[Symbol.for('gemma.media')], tick = Math.round(performance.now() / 100);
        if (tick === 0) take.start('a.txt');
        else if (tick < 4) {
            take.start('b.txt');
            take.finish();
            throw card.trouble('late');
        }
        if (tick < 5) take.text(String(tick));
        if (tick === 4) take.finish();
        return [{}];
    }
    }";
    let folder = tempfile::tempdir_in("target").unwrap();
    let prelude = include_str!("../src/prelude.ts");
    let budget = Some(Duration::from_secs(5));
    let mut engine = Engine::in_project(folder.path(), prelude, budget).unwrap();
    engine.fixture("writer", WRITER).unwrap();
    let graph = json!({"ticks": 10, "nodes": {"writer": {"kind": "writer"}}});
    let graph = serde_json::from_value(graph).unwrap();
    let mut live = engine.live(&graph).unwrap();
    live.perform(true).unwrap();
    for tick in 0..5 {
        live.advance_to(Duration::from_millis(100 * tick), 1)
            .unwrap();
    }
    live.perform(false).unwrap();
    until(|| {
        let mut files = files(folder.path());
        files.retain(|file| file.ends_with(".txt"));
        (files == ["a.txt"]).then_some(()).ok_or(files)
    });
    let text = fs::read_to_string(folder.path().join("a.txt")).unwrap();
    assert_eq!(text, "04");
}

#[test]
fn a_step_that_was_not_made_writes_nothing() {
    const WRITER: &str = "import { internal, saver } from '@gemma/core/internal.ts';
        export default class {
        static [internal] = { saves: true };
        static test = 'out n:number';
        execute() {
        const take = saver(0), tick = Math.round(performance.now() / 100);
        take.start('a' + tick + '.txt');
        take.text(String(tick));
        take.finish();
        return [{ n: tick }];
    }
    }";
    const SHY: &str = "let tries = 0;
        export default class {
        static test = 'in n:number; out n:number';
        execute([{ n }]) {
        const { card } = globalThis[Symbol.for('gemma.media')];
        if (n === 0 && tries++ < 2) throw card.trouble('late');
        return [{ n }];
    }
    }";
    let folder = tempfile::tempdir_in("target").unwrap();
    let prelude = include_str!("../src/prelude.ts");
    let budget = Some(Duration::from_secs(5));
    let mut engine = Engine::in_project(folder.path(), prelude, budget).unwrap();
    engine.fixture("writer", WRITER).unwrap();
    engine.fixture("shy", SHY).unwrap();
    let graph = json!({"ticks": 10, "nodes": {
        "writer": {"kind": "writer"},
        "shy": {"kind": "shy", "inputs": {"n": "writer.n"}}
    }});
    let mut live = engine
        .live(&serde_json::from_value(graph).unwrap())
        .unwrap();
    live.perform(true).unwrap();
    for _ in 0..2 {
        let late = live.step().unwrap_err().to_string();
        assert!(
            late.contains("shy") && late.contains("still at work"),
            "{late}"
        );
    }
    live.step().unwrap();
    live.perform(false).unwrap();
    until(|| {
        let mut files = files(folder.path());
        files.retain(|file| file.ends_with(".txt"));
        files.sort();
        let there = files.iter().any(|file| file == "a0.txt");
        there.then_some(()).ok_or(files)
    });
    let made = files(folder.path());
    let first = made.iter().filter(|file| file.starts_with("a0"));
    assert_eq!(first.count(), 1, "{made:?}");
}
