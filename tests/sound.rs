use crate::common::node_file;
use gemma::{
    Endpoint, Engine, Graph, LiveGraph, Progress,
    sound::{Beat, Id, Offline, Recording, Voice},
};
use serde_json::{Value, json};
use std::{f64::consts::TAU, fs, path::Path, time::Duration};

const NODES: &[(&str, &str)] = &[
    (
        "tone",
        "inputs: { hz: input(number(), 440) }, outputs: { sound: sound() },
        execute: ({ inputs: { hz } }) => ({ sound: createSound('tone', { tone: 'sine', frequency: hz }) })",
    ),
    (
        "dull",
        "inputs: { sound: sound(), hz: input(number(), 900) }, outputs: { sound: sound() },
        execute: ({ inputs: { sound, hz } }) =>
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
        execute({ inputs: { sounds }, play }) {
            if (sounds) play(createSound('mix', { from: sounds }));
            return {};
        }",
    ),
    (
        "gate",
        "inputs: { sound: sound() }, config: { open: true }, outputs: { sound: sound() },
        execute: ({ inputs: { sound }, config: { open } }) => ({ sound: open ? sound : null })",
    ),
    (
        "ramp",
        "everyTick: true, outputs: { y: number() }, execute: ({ tick }) => ({ y: 500 + tick })",
    ),
    (
        "notes",
        "config: { to: [] }, outputs: { out: array(struct({ id: string(), hz: number() })) },
        execute: ({ config: { to } }) => ({ out: to.map(([id, hz]) => ({ id, hz })) })",
    ),
    (
        "hz",
        "inputs: { note: struct({ hz: number() }) }, outputs: { sound: sound() },
        execute: ({ inputs: { note } }) => ({ sound: createSound('tone', { tone: 'sine', frequency: note.hz }) })",
    ),
    (
        "again",
        "inputs: { sound: sound() }, config: { names: [] }, outputs: { sound: sound() },
        execute({ inputs: { sound }, config: { names } }) {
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
        "config: { path: 'tune.wav', loop: false }, outputs: { sound: sound(), length: number() }, lasts: 'length',
        execute({ config: { path, loop }, openSound, report }) {
            const file = openSound(path);
            if (!file) return null;
            report(file.shape);
            const now = performance.now() / 1000;
            return { sound: createSound('clip', { file: path, position: loop ? now % file.seconds : now }), length: file.seconds };
        }",
    ),
    (
        "ear",
        "inputs: { sound: sound() }, outputs: { peak: number() },
        execute({ inputs: { sound }, listen }) {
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

fn graph(nodes: Value, wires: &[&str]) -> Graph {
    let end = |text: &str| {
        let (node, port) = text.split_once('.').unwrap();
        json!({"node": node, "port": port})
    };
    let nodes = nodes.as_object().unwrap().iter().map(|(id, node)| {
        let config = node.get(1).cloned().unwrap_or(json!({}));
        json!({"id": id, "kind": node[0], "config": config})
    });
    let nodes: Vec<_> = nodes.collect();
    let wires = wires.iter().map(|wire| {
        let (from, to) = wire.split_once(" > ").unwrap();
        json!({"from": end(from), "to": end(to)})
    });
    let wires: Vec<_> = wires.collect();
    serde_json::from_value(json!({"simulation_hz": 120, "nodes": nodes, "connections": wires}))
        .unwrap()
}

fn engine(folder: &Path) -> Engine {
    let prelude = include_str!("../src/prelude.js");
    let budget = Some(Duration::from_secs(1));
    let mut engine = Engine::in_project(folder, prelude, budget).unwrap();
    for (kind, body) in NODES {
        let source =
            format!("import {{ appendFileSync }} from 'node:fs'; export default {{ {body} }}");
        engine.register_at(kind, &source, None).unwrap();
    }
    engine
}

impl Lab {
    fn new(nodes: Value, wires: &[&str]) -> Self {
        let folder = tempfile::tempdir_in("target").unwrap();
        let live = engine(folder.path()).live(&graph(nodes, wires)).unwrap();
        let tick = 0;
        Self { folder, live, tick }
    }

    fn look(&mut self, id: &str) {
        let time = Duration::from_secs_f64(f64::from(self.tick - 1) / 120. + 1e-6);
        self.live.refresh_at(&[id.into()], time).unwrap();
    }

    fn play(&mut self) -> Progress {
        let time = Duration::from_secs_f64(f64::from(self.tick) / 120. + 1e-6);
        self.tick += 1;
        self.live.play_to(time, Duration::ZERO).unwrap()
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
    let mut lab = Lab::new(
        json!({"ramp": ["ramp"], "tone": ["tone"], "dull": ["dull"], "count": ["count"], "out": ["speaker"]}),
        &[
            "ramp.y > tone.hz",
            "tone.sound > dull.sound",
            "dull.sound > count.sound",
            "dull.sound > out.sounds",
        ],
    );
    let first = lab.step();
    assert_eq!(first.set.len(), 3);
    let tone = ids(&first)[0];
    for tick in 1..20_u32 {
        let turn = vec![(tone, 0, Some(500. + f64::from(tick)))];
        let expected = Beat {
            tick: tick.into(),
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
    let wires = ["notes.out > hz.note", "hz.sound > out.sounds"];
    let notes =
        |to: Value| json!({"notes": ["notes", {"to": to}], "hz": ["hz"], "out": ["speaker"]});
    let mut lab = Lab::new(notes(json!([["a", 100], ["b", 200]])), &wires);
    let voices = mixed(&lab.step());
    let [a, b] = voices[..] else {
        panic!("{voices:?}");
    };

    let mut edited = notes(json!([["b", 200], ["c", 300], ["a", 110]]));
    edited["dull"] = json!(["dull"]);
    edited["low"] = json!(["tone", {"hz": 50}]);
    lab.live.update(&graph(edited, &wires)).unwrap();
    let beat = lab.step();
    assert_eq!(ids(&beat).len(), 1);
    assert_eq!(beat.turn, [(a, 0, Some(110.))]);
    assert!(beat.drop.is_empty());
    assert_eq!(mixed(&beat), [b, ids(&beat)[0], a]);

    let fewer = notes(json!([["a", 110]]));
    lab.live.update(&graph(fewer, &wires)).unwrap();
    assert_eq!(lab.step().drop.len(), 2);
}

#[test]
fn a_sound_made_again_under_a_name_keeps_its_voice() {
    let wires = [
        "tone.sound > dull.sound",
        "dull.sound > again.sound",
        "again.sound > out.sounds",
    ];
    let named = |names: Value| json!({"tone": ["tone"], "dull": ["dull"], "again": ["again", {"names": names}], "out": ["speaker"]});
    let mut lab = Lab::new(named(json!(["a", "b"])), &wires);
    let first = mixed(&lab.step());
    let edited = graph(named(json!(["b", "c"])), &wires);
    lab.live.update(&edited).unwrap();
    let beat = lab.step();
    assert_eq!(mixed(&beat)[0], first[1]);
    assert!(beat.drop.contains(&first[0]));
    assert_eq!((ids(&beat).len(), beat.drop.len()), (1, 2));
}

#[test]
fn a_missing_sound_takes_no_level_from_the_others() {
    let mut lab = Lab::new(json!({"gaps": ["gaps"]}), &[]);
    lab.step();
    lab.look("gaps");
    assert_eq!(lab.live.results()["gaps"]["levels"], json!([1, 0.25]));
}

#[test]
fn a_voice_that_was_shut_out_stays_the_voice_of_its_node() {
    let mut lab = Lab::new(json!({}), &[]);
    let mut turn = |hz: u32, open: bool| {
        let nodes = json!({"tone": ["tone", {"hz": hz}], "gate": ["gate", {"open": open}], "out": ["speaker"]});
        let wires = ["tone.sound > gate.sound", "gate.sound > out.sounds"];
        lab.live.update(&graph(nodes, &wires)).unwrap();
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
    let mut lab = Lab::new(
        json!({"ramp": ["ramp"], "tone": ["tone"], "ear": ["ear"], "out": ["speaker"]}),
        &[
            "ramp.y > tone.hz",
            "tone.sound > ear.sound",
            "tone.sound > out.sounds",
        ],
    );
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
    let mut lab = Lab::new(
        json!({"ramp": ["ramp"], "tone": ["tone"], "ear": ["ear"], "out": ["speaker"]}),
        &[
            "ramp.y > tone.hz",
            "tone.sound > ear.sound",
            "tone.sound > out.sounds",
        ],
    );
    let until = Duration::from_millis(200);
    let mut rehearse = || lab.live.rehearse_to(until, Duration::ZERO, None).unwrap();
    while !rehearse().reached {}
    lab.live.refresh_at(&["ear".into()], until).unwrap();
    let peak = lab.live.results()["ear"]["peak"].as_f64().unwrap();
    assert!((0.24..=0.25).contains(&peak), "{peak}");
}

#[test]
fn a_file_opens_beside_the_ticks_and_again_when_it_changes() {
    let mut lab = Lab::new(
        json!({"clip": ["clip"], "ramp": ["ramp"], "out": ["speaker"]}),
        &["clip.sound > out.sounds"],
    );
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
        result(lab, "length") == "0.5"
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
        result(lab, "length") == "1"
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
    let mut nodes = json!({"clip": ["clip"], "tone": ["tone"], "out": ["speaker"]});
    let mut lab = Lab::new(nodes.clone(), &["clip.sound > out.sounds"]);
    wav(&lab.folder.path().join("tune.wav"), 24_000, count);
    crate::patience::until(|| lab.play().look.is_some());
    nodes.as_object_mut().unwrap().remove("clip");
    let without = graph(nodes, &["tone.sound > out.sounds"]);
    lab.live.update(&without).unwrap();
    assert_eq!(lab.play().look, None);
}

#[test]
fn a_film_holds_the_sound_of_its_files_to_the_sample() {
    let folder = tempfile::tempdir_in("target").unwrap();
    wav(&folder.path().join("tune.wav"), 96_000, count);
    let graph = graph(
        json!({"clip": ["clip"], "ear": ["ear"], "out": ["speaker"]}),
        &["clip.sound > out.sounds", "clip.sound > ear.sound"],
    );
    let mut engine = engine(folder.path());
    let mut film = engine.compile(&graph).unwrap();
    let mut sound = vec![];
    for frame in 0..24 {
        let time = Duration::from_secs_f64(f64::from(frame) / 24. + 1e-6);
        let values = film.run_at(time).unwrap();
        assert_eq!(values["clip"]["length"], 2.);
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
    let graph = graph(
        json!({"clip": ["clip", {"path": "film.mov", "loop": true}], "out": ["speaker"]}),
        &["clip.sound > out.sounds"],
    );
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
        import level from "LEVEL";
        const wave = i => 0.5 * Math.sin(2 * Math.PI * 100 * i / 48000) + 0.25 * Math.sin(2 * Math.PI * 2000 * i / 48000);
        const heard = { rate: 48000, samples: Float32Array.from({ length: 16384 }, (_, i) => wave(i >> 1)) };
        const between = (low, high) => level.execute({ inputs: { sound: {}, low, high }, listen: () => heard, report() {} }).level;
        export default {
            outputs: { bass: number(), treble: number(), turned: number(), rest: number(), all: number() },
            execute: () => ({ bass: between(20, 500), treble: between(500, 20000), turned: between(500, 20), rest: between(300, 1000),
                all: between(20, 20000) }),
        };"#;
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    let source = source.replace("LEVEL", node_file("sound-level").to_str().unwrap());
    engine.register_at("levels", &source, None).unwrap();
    let mut live = engine
        .live(&graph(json!({"levels": ["levels"]}), &[]))
        .unwrap();
    live.play_to(Duration::ZERO, Duration::ZERO).unwrap();
    live.refresh_at(&["levels".into()], Duration::ZERO).unwrap();
    let shown = |strength: f64| 1. + strength.log10() / 3.;
    for (port, expected) in [
        ("bass", shown(0.5)),
        ("treble", shown(0.25)),
        ("turned", shown(0.5)),
        ("rest", 0.),
        ("all", shown(f64::hypot(0.5, 0.25))),
    ] {
        let level = live.results()["levels"][port].as_f64().unwrap();
        assert!((level - expected).abs() < 0.002, "{port}: {level}");
    }
}
