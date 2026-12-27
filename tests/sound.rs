use crate::common::graph;
use gemma::{
    Endpoint, Engine, LiveGraph, Progress,
    sound::{Beat, Id, Offline, Recording, Voice},
};
use serde_json::{Value, json};
use std::{f64::consts::TAU, fs, path::Path, time::Duration};

const NODES: &[(&str, &str)] = &[
    (
        "tone",
        "inputs: { hz: input(number(), 440) }, outputs: { sound: sound() },
        execute: ({ hz }) => ({ sound: createSound('tone', { tone: 'sine', frequency: hz }) })",
    ),
    (
        "dull",
        "inputs: { sound: sound(), hz: input(number(), 900) }, outputs: { sound: sound() },
        execute: ({ sound, hz }) =>
            ({ sound: createSound('filter', { pass: 'low', from: sound, frequency: hz, resonance: 0.7 }) })",
    ),
    (
        "gaps",
        "outputs: { levels: array(number()) },
        execute() {
            const [low, high] = [220, 880].map(frequency => createSound('tone', { tone: 'sine', frequency }));
            return { levels: describeSound(createSound('mix', { from: [low, null, high], levels: [1, 0.5, 0.25] })).levels };
        }",
    ),
    (
        "speaker",
        "inputs: { sounds: union(sound(), array(sound())) }, speaker: true,
        execute({ sounds }) {
            if (sounds) play(createSound('mix', { from: sounds }));
            return {};
        }",
    ),
    (
        "gate",
        " settings: { open: setting(boolean(), true) },inputs: { sound: sound() }, outputs: { sound: sound() },
        execute: ({ sound, open }) => ({ sound: open ? sound : null })",
    ),
    (
        "ramp",
        "outputs: { y: number() }, execute: () => ({ y: 500 + Math.round(performance.now() * 0.12) })",
    ),
    (
        "notes",
        "settings: { to: setting(array(any()), []) }, outputs: { out: array(struct({ id: string(), hz: number() })) },
        execute: ({ to }) => ({ out: to.map(([id, hz]) => ({ id, hz })) })",
    ),
    (
        "hz",
        "inputs: { note: struct({ hz: number() }) }, outputs: { sound: sound() },
        execute: ({ note }) => ({ sound: createSound('tone', { tone: 'sine', frequency: note.hz }) })",
    ),
    (
        "again",
        " settings: { names: setting(array(any()), []) },inputs: { sound: sound() }, outputs: { sound: sound() },
        execute({ sound, names }) {
            const build = ({ kind, from, seconds, ...rest }, key) =>
                createSound(kind, { ...rest, key, ...from && { from: from.map((part, i) => build(part, key + '.' + i)) } });
            return { sound: createSound('mix', { from: names.map(name => build(describeSound(sound), name)) }) };
        }",
    ),
    (
        "count",
        "inputs: { sound: sound() }, execute() { appendFileSync('log', 'x'); return {}; }",
    ),
    (
        "clip",
        "settings: { path: setting(string(), 'tune.wav'), loop: setting(boolean(), false) }, outputs: { sound: sound(), duration: number() },
        execute({ path, loop }) {
            const file = openSound(path);
            if (!file) return null;
            const now = performance.now() / 1000;
            return { sound: createSound('clip', { file: path, position: loop ? now % file.seconds : now }), duration: file.seconds, shape: file.shape };
        }",
    ),
    (
        "ear",
        "inputs: { sound: sound() }, outputs: { peak: number() },
        execute({ sound }) {
            return { peak: listen(sound).samples.reduce((most, sample) => Math.max(most, sample), 0) };
        }",
    ),
];

fn wav(path: &Path, frames: u32, sound: impl Fn(u32) -> f32) {
    let [riff, wave, about, data] =
        [b"RIFF", b"WAVE", b"fmt ", b"data"].map(|w| u32::from_le_bytes(*w));
    let bytes = frames * 8;
    let head = [
        riff,
        bytes + 36,
        wave,
        about,
        16,
        3 | 2 << 16,
        48_000,
        384_000,
        8 | 32 << 16,
        data,
        bytes,
    ];
    let mut file: Vec<u8> = head.iter().flat_map(|word| word.to_le_bytes()).collect();
    for i in 0..frames {
        file.extend([sound(i).to_le_bytes(); 2].concat());
    }
    fs::write(path, file).unwrap();
}

fn count(i: u32) -> f32 {
    (i % 65_536 + 1) as f32 / 65_536.
}

struct Lab {
    folder: tempfile::TempDir,
    live: LiveGraph,
    tick: u32,
}

fn engine(folder: &Path) -> Engine {
    let prelude = include_str!("../src/prelude.ts");
    let budget = Some(Duration::from_secs(1));
    let mut engine = Engine::in_project(folder, prelude, budget).unwrap();
    for (kind, body) in NODES {
        let source = format!(
            "import {{ appendFileSync }} from 'node:fs'; import {{ listen, openSound, play }} from '@gemma/core/internal.ts'; export default {{ {body} }}"
        );
        engine.register_at(kind, &source, None).unwrap();
    }
    engine
}

impl Lab {
    fn new(nodes: Value) -> Self {
        let folder = tempfile::tempdir_in("target").unwrap();
        let live = engine(folder.path()).live(&graph(nodes)).unwrap();
        let tick = 0;
        Self { folder, live, tick }
    }

    fn look(&mut self, id: &str) {
        let time = Duration::from_secs_f64(f64::from(self.tick - 1) / 120.);
        self.live.refresh_at(&[id.into()], time).unwrap();
    }

    fn play(&mut self) -> Progress {
        let time = Duration::from_secs_f64(f64::from(self.tick) / 120.);
        self.tick += 1;
        self.live.play_to(time).unwrap()
    }

    fn step(&mut self) -> Beat {
        self.play();
        self.live.beats().pop().unwrap_or_default()
    }
}

fn ids(beat: &Beat) -> Vec<Id> {
    let ids = beat
        .set
        .iter()
        .filter(|(_, voice, _)| matches!(voice, Voice::Tone { .. }));
    ids.map(|(id, ..)| *id).collect()
}

fn mixed(beat: &Beat) -> Vec<Id> {
    let mixes = beat.set.iter().filter_map(|(_, voice, _)| match voice {
        Voice::Mix { from } => Some(from.clone()),
        _ => None,
    });
    mixes.max_by_key(Vec::len).unwrap()
}

#[test]
fn a_tick_sends_only_what_changed_and_wakes_nothing_downstream() {
    let mut lab = Lab::new(json!({
        "ramp": {"kind": "ramp"},
        "tone": {"kind": "tone", "inputs": {"hz": "ramp.y"}},
        "dull": {"kind": "dull", "inputs": {"sound": "tone.sound"}},
        "count": {"kind": "count", "inputs": {"sound": "dull.sound"}},
        "out": {"kind": "speaker", "inputs": {"sounds": "dull.sound"}}
    }));
    let first = lab.step();
    assert_eq!(first.set.len(), 3);
    let tone = ids(&first)[0];
    for tick in 1..20_u32 {
        let turn = vec![(tone, 0, Some(500. + f64::from(tick)))];
        let expected = Beat {
            tick: tick.into(),
            time: Duration::from_secs_f64(f64::from(tick) / 120.).as_secs_f64(),
            turn,
            ..Beat::default()
        };
        assert_eq!(lab.step(), expected);
    }
    let ran = fs::read_to_string(lab.folder.path().join("log")).unwrap();
    assert_eq!(ran, "x");
}

#[test]
fn a_voice_follows_its_node_and_its_item_through_edits() {
    let notes = |to: Value| {
        json!({
            "notes": {"kind":"notes", "settings":{"to":to}},
            "hz": {"kind":"hz", "inputs":{"note":"notes.out"}},
            "out": {"kind":"speaker", "inputs":{"sounds":"hz.sound"}}
        })
    };
    let mut lab = Lab::new(notes(json!([["a", 100], ["b", 200]])));
    let voices = mixed(&lab.step());
    let [a, b] = voices[..] else {
        panic!("{voices:?}");
    };

    let mut edited = notes(json!([["b", 200], ["c", 300], ["a", 110]]));
    edited["dull"] = json!({"kind":"dull"});
    edited["low"] = json!({"kind":"tone","settings":{"hz":50}});
    lab.live.update(&graph(edited)).unwrap();
    let beat = lab.step();
    assert_eq!(ids(&beat).len(), 1);
    assert_eq!(beat.turn, [(a, 0, Some(110.))]);
    assert!(beat.drop.is_empty());
    assert_eq!(mixed(&beat), [b, ids(&beat)[0], a]);

    let fewer = notes(json!([["a", 110]]));
    lab.live.update(&graph(fewer)).unwrap();
    assert_eq!(lab.step().drop.len(), 2);
}

#[test]
fn a_sound_made_again_under_a_name_keeps_its_voice() {
    let named = |names: Value| {
        json!({
            "tone": {"kind":"tone"},
            "dull": {"kind":"dull","inputs":{"sound":"tone.sound"}},
            "again": {"kind":"again","settings":{"names":names},"inputs":{"sound":"dull.sound"}},
            "out": {"kind":"speaker","inputs":{"sounds":"again.sound"}}
        })
    };
    let mut lab = Lab::new(named(json!(["a", "b"])));
    let first = mixed(&lab.step());
    let edited = graph(named(json!(["b", "c"])));
    lab.live.update(&edited).unwrap();
    let beat = lab.step();
    assert_eq!(mixed(&beat)[0], first[1]);
    assert!(beat.drop.contains(&first[0]));
    assert_eq!((ids(&beat).len(), beat.drop.len()), (1, 2));
}

#[test]
fn a_missing_sound_takes_no_level_from_the_others() {
    let mut lab = Lab::new(json!({
        "gaps": {"kind": "gaps"}
    }));
    lab.step();
    lab.look("gaps");
    assert_eq!(lab.live.results()["gaps"]["levels"], json!([1, 0.25]));
}

#[test]
fn a_voice_that_was_shut_out_stays_the_voice_of_its_node() {
    let mut lab = Lab::new(json!({}));
    let mut turn = |hz: u32, open: bool| {
        let nodes = json!({
            "tone": {"kind":"tone","settings":{"hz":hz}},
            "gate": {"kind":"gate","settings":{"open":open},"inputs":{"sound":"tone.sound"}},
            "out": {"kind":"speaker","inputs":{"sounds":"gate.sound"}}
        });
        lab.live.update(&graph(nodes)).unwrap();
        lab.step()
    };
    turn(100, true);
    assert_eq!(turn(100, false).drop.len(), 2);
    turn(100, false);
    let voice = ids(&turn(100, true))[0];
    assert_eq!(turn(200, true).turn, [(voice, 0, Some(200.))]);
}

#[test]
fn a_node_hears_what_was_played() {
    let mut lab = Lab::new(json!({
        "ramp": {"kind": "ramp"},
        "tone": {"kind": "tone", "inputs": {"hz": "ramp.y"}},
        "ear": {"kind": "ear", "inputs": {"sound": "tone.sound"}},
        "out": {"kind": "speaker", "inputs": {"sounds": "tone.sound"}}
    }));
    let mut film = Offline::new(48_000, 120);
    let mut peaks = vec![];
    for _ in 0..12 {
        let beat = lab.step();
        let heard = film.listen(&beat);
        lab.live.hear(48_000, heard);
        lab.look("ear");
        peaks.push(lab.live.results()["ear"]["peak"].as_f64().unwrap());
    }
    assert_eq!(peaks[..2], [0., 0.]);
    assert!(
        peaks[4..].iter().all(|peak| (0.24..=0.25).contains(peak)),
        "{peaks:?}"
    );
}

#[test]
fn a_rehearsal_hears_what_it_plays() {
    let mut lab = Lab::new(json!({
        "ramp": {"kind": "ramp"},
        "tone": {"kind": "tone", "inputs": {"hz": "ramp.y"}},
        "ear": {"kind": "ear", "inputs": {"sound": "tone.sound"}},
        "out": {"kind": "speaker", "inputs": {"sounds": "tone.sound"}}
    }));
    let until = Duration::from_millis(200);
    let mut rehearse = || lab.live.rehearse_to(until, None).unwrap();
    while !rehearse().reached {}
    lab.live.refresh_at(&["ear".into()], until).unwrap();
    let peak = lab.live.results()["ear"]["peak"].as_f64().unwrap();
    assert!((0.24..=0.25).contains(&peak), "{peak}");
}

#[test]
fn a_file_opens_beside_the_ticks_and_again_when_it_changes() {
    let mut lab = Lab::new(json!({
        "clip": {"kind": "clip"},
        "ramp": {"kind": "ramp"},
        "out": {"kind": "speaker", "inputs": {"sounds": "clip.sound"}}
    }));
    let path = lab.folder.path().join("tune.wav");
    let clip = |beat: Beat| {
        beat.set.into_iter().find_map(|(_, voice, _)| match voice {
            Voice::Clip { turn, .. } => Some(turn),
            _ => None,
        })
    };
    let mut wait = |file: &dyn Fn(&mut Lab) -> bool| crate::patience::until(|| file(&mut lab));
    let result = |lab: &mut Lab, key: &str| {
        lab.look("clip");
        match key {
            "error" => lab.live.errors().get("clip").cloned().unwrap_or_default(),
            _ => lab.live.results()["clip"][key].to_string(),
        }
    };
    wait(&|lab| {
        lab.step();
        result(lab, "error").contains("There is no such file: tune.wav")
    });
    wav(&path, 24_000, count);
    let first = std::cell::Cell::new(None);
    wait(&|lab| {
        first.set(clip(lab.step()));
        first.get().is_some()
    });
    wait(&|lab| {
        lab.step();
        result(lab, "duration") == "0.5"
    });
    wav(&path, 48_000, count);
    let second = std::cell::Cell::new(None);
    wait(&|lab| {
        second.set(clip(lab.step()));
        second.get().is_some()
    });
    assert!(second.get() > first.get());
    wait(&|lab| {
        lab.step();
        result(lab, "duration") == "1"
    });
    let from = Endpoint {
        node: "ramp".into(),
        port: "y".into(),
    };
    let feeds = lab.live.feeds(&from).unwrap();
    assert_eq!((feeds.seconds, feeds.sound), (Some(1.), true));
    assert!(feeds.nodes.contains("clip"));
}

#[test]
fn a_file_is_let_go_with_its_last_node() {
    let mut nodes = json!({
        "clip": {"kind":"clip"}, "tone": {"kind":"tone"},
        "out": {"kind":"speaker","inputs":{"sounds":"clip.sound"}}
    });
    let mut lab = Lab::new(nodes.clone());
    wav(&lab.folder.path().join("tune.wav"), 24_000, count);
    crate::patience::until(|| lab.play().look.is_some());
    nodes.as_object_mut().unwrap().remove("clip");
    nodes["out"]["inputs"]["sounds"] = "tone.sound".into();
    let without = graph(nodes);
    lab.live.update(&without).unwrap();
    assert_eq!(lab.play().look, None);
}

#[test]
fn a_film_holds_the_sound_of_its_files_to_the_sample() {
    let folder = tempfile::tempdir_in("target").unwrap();
    wav(&folder.path().join("tune.wav"), 96_000, count);
    let graph = graph(json!({
        "clip": {"kind": "clip"},
        "ear": {"kind": "ear", "inputs": {"sound": "clip.sound"}},
        "out": {"kind": "speaker", "inputs": {"sounds": "clip.sound"}}
    }));
    let mut engine = engine(folder.path());
    let mut film = engine.compile(&graph).unwrap();
    let mut sound = vec![];
    for frame in 0..24 {
        let time = Duration::from_secs_f64(f64::from(frame) / 24. + 1e-6);
        let values = film.run_at(time).unwrap();
        assert_eq!(values["clip"]["duration"], 2.);
        let peak = values["ear"]["peak"].as_f64().unwrap();
        assert_eq!(peak > 0., frame > 0, "frame {frame}");
        sound.extend(film.sound());
    }
    let end = Duration::from_secs_f64(1. + 1e-6);
    sound.extend(film.sound_until(end).unwrap());
    assert_eq!(sound.len(), 48_000);
    for (i, sample) in (0..).zip(&sound).skip(400) {
        assert_eq!(*sample, [count(i); 2], "sample {i}");
    }
}

#[test]
fn a_looped_film_never_leaves_its_picture() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let tune = folder.path().join("tune.wav");
    wav(&tune, 26_000, count);
    let picture = [
        "-v",
        "error",
        "-f",
        "lavfi",
        "-i",
        "color=s=64x64:r=30:d=0.5",
    ];
    let made = std::process::Command::new("ffmpeg")
        .args(picture)
        .arg("-i")
        .arg(tune)
        .args(["-c:a", "pcm_f32le"])
        .arg(folder.path().join("film.mov"))
        .status();
    assert!(made.unwrap().success());
    let graph = graph(json!({
        "clip": {"kind": "clip", "settings": {"path": "film.mov", "loop": true}},
        "out": {"kind": "speaker", "inputs": {"sounds": "clip.sound"}}
    }));
    let mut engine = engine(folder.path());
    let mut film = engine.compile(&graph).unwrap();
    film.run_at(Duration::ZERO).unwrap();
    let until = |half: u32| Duration::from_secs_f64(f64::from(half) / 2. + 1e-6);
    for half in 1..=120 {
        film.sound_until(until(half)).unwrap();
    }
    let last = film.sound_until(until(121)).unwrap();
    assert_eq!(last.len(), 24_000);
    for (i, [left, _]) in (0..).zip(last).skip(400).step_by(100) {
        assert!((left - count(i)).abs() < 1e-4, "frame {i}: {left}");
    }
}

#[test]
fn a_packed_file_keeps_its_place_wherever_it_is_read() {
    let tune = |frame: i64| {
        let time = frame as f64 / 48_000.;
        0.5 * (TAU * (300. + 60. * time) * time).sin()
    };
    for name in ["chirp.opus", "chirp.webm"] {
        let file = Recording::open(&Path::new("tests/sounds").join(name)).unwrap();
        assert!((file.seconds - 10.).abs() < 0.01, "{name}");
        for index in [0, 20, 1, 27, 11] {
            let chunk = file.read(index);
            let start = i64::from(index) * 16_384 + 8_000;
            let wrong = |shift: i64| -> f64 {
                let frames = start..start + 1_000;
                let gap = |i| tune(i + shift) - f64::from(chunk.frame(i)[0]);
                frames.map(|i| gap(i).powi(2)).sum()
            };
            let least = (-96..=96).map(wrong).fold(f64::MAX, f64::min);
            assert!(least < 10., "{name} {index} {least}");
        }
    }
}

#[test]
fn a_level_counts_only_what_lies_between_its_pitches() {
    let source = r#"
        import { number } from "@gemma/core";
        import { levels } from "LEVELS";
        const wave = i => 0.5 * Math.sin(2 * Math.PI * 100 * i / 48000) + 0.25 * Math.sin(2 * Math.PI * 2000 * i / 48000);
        const heard = { rate: 48000, samples: Float32Array.from({ length: 16384 }, (_, i) => wave(i >> 1)) };
        const between = (low, high) => levels(heard, [low, high])[0];
        export default {
            outputs: { bass: number(), treble: number(), rest: number(), all: number() },
            execute: () => ({ bass: between(20, 500), treble: between(500, 20000), rest: between(300, 1000),
                all: between(20, 20000) }),
        };"#;
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    let source = source.replace(
        "LEVELS",
        concat!(env!("CARGO_MANIFEST_DIR"), "/libraries/sound/analysis.ts"),
    );
    engine.register_at("levels", &source, None).unwrap();
    let mut live = engine
        .live(&graph(json!({
            "levels": {"kind": "levels"}
        })))
        .unwrap();
    live.play_to(Duration::ZERO).unwrap();
    live.refresh_at(&["levels".into()], Duration::ZERO).unwrap();
    let shown = |strength: f64| 1. + strength.log10() / 3.;
    for (port, expected) in [
        ("bass", shown(0.5)),
        ("treble", shown(0.25)),
        ("rest", 0.),
        ("all", shown(f64::hypot(0.5, 0.25))),
    ] {
        let level = live.results()["levels"][port].as_f64().unwrap();
        assert!((level - expected).abs() < 0.002, "{port}: {level}");
    }
}
