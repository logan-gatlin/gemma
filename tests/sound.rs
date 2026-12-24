use gemma::{
    Engine, Graph, LiveGraph,
    sound::{Beat, Id, Offline, Voice},
};
use serde_json::{Value, json};
use std::{fs, time::Duration};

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
        "speaker",
        "inputs: { sounds: union(sound(), array(sound())) }, outputs: { sound: sound() }, speaker: 'sound',
        execute: ({ inputs: { sounds } }) => ({ sound: sounds && createSound('mix', { from: sounds }) })",
    ),
    (
        "gate",
        "inputs: { sound: sound() }, config: { open: true }, outputs: { sound: sound() },
        execute: ({ inputs: { sound }, config: { open } }) => ({ sound: open ? sound : null })",
    ),
    (
        "ramp",
        "stateful: true, outputs: { y: number() }, execute: ({ tick }) => ({ y: 500 + tick })",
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
        "count",
        "inputs: { sound: sound() }, execute() { appendFileSync('log', 'x'); return {}; }",
    ),
    (
        "ear",
        "inputs: { sound: sound() }, outputs: { peak: number() },
        execute({ inputs: { sound }, listen }) {
            return { peak: listen(sound).samples.reduce((most, sample) => Math.max(most, sample), 0) };
        }",
    ),
];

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

impl Lab {
    fn new(nodes: Value, wires: &[&str]) -> Self {
        let folder = tempfile::tempdir_in("target").unwrap();
        let prelude = include_str!("../src/prelude.js");
        let budget = Some(Duration::from_secs(1));
        let mut engine = Engine::in_project(folder.path(), prelude, budget).unwrap();
        for (kind, body) in NODES {
            let source =
                format!("import {{ appendFileSync }} from 'node:fs'; export default {{ {body} }}");
            engine.register_at(kind, &source, None).unwrap();
        }
        let live = engine.live(&graph(nodes, wires)).unwrap();
        let tick = 0;
        Self { folder, live, tick }
    }

    fn step(&mut self) -> Beat {
        let time = Duration::from_secs_f64(f64::from(self.tick) / 120. + 1e-6);
        self.tick += 1;
        self.live.play_to(time, Duration::ZERO).unwrap();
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
    let mixed = |beat: &Beat| {
        let mut mixes = beat.set.iter().filter_map(|(_, voice, _)| match voice {
            Voice::Mix { from } => Some(from.clone()),
            _ => None,
        });
        mixes.next().unwrap()
    };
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
        let time = Duration::from_secs_f64(f64::from(lab.tick - 1) / 120. + 1e-6);
        lab.live.refresh_at(&["ear".into()], time).unwrap();
        peaks.push(lab.live.results()["ear"]["peak"].as_f64().unwrap());
    }
    assert_eq!(peaks[..2], [0., 0.]);
    assert!(peaks[4..].iter().all(|peak| *peak > 0.99), "{peaks:?}");
}
