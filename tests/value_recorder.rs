use crate::common::library_node;
use crate::fixture::Fixture;
use crate::hand::controls;
use crate::patience::{again, until};
use crate::shown::look;
use gemma::{Engine, Graph, LiveGraph};
use serde_json::{Value, json};
use std::{fs, path::Path, time::Duration};

const HZ: u32 = 20;
const HAND: &str = "export default class { static test = 'out value:unknown'; execute() {
    const tick = Math.round(performance.now() / 50);
    return { value: { place: [tick, tick * tick], down: tick % 8 === 5 } };
} }";

fn hand(tick: u64) -> Value {
    json!({"place": [tick, tick * tick], "down": tick % 8 == 5})
}

struct Deck {
    folder: tempfile::TempDir,
    live: LiveGraph,
    config: Value,
    tick: u64,
}

impl Deck {
    fn new() -> Self {
        let folder = tempfile::tempdir_in("target").unwrap();
        let prelude = include_str!("../src/prelude.ts");
        let limit = Some(Duration::from_secs(5));
        let mut engine = Engine::in_project(folder.path(), prelude, limit).unwrap();
        engine.fixture("hand", HAND).unwrap();
        engine
            .register_at("value-recorder", &library_node("value-recorder"), None)
            .unwrap();
        let time =
            "export default class { at = 0; static test = 'fields at:number; in at; out at:number';
            execute(row) { return row } }";
        engine.fixture("time", time).unwrap();
        let config = json!({"file": ""});
        let live = engine.live(&graph(&config, None)).unwrap();
        let mut deck = Self {
            folder,
            live,
            config,
            tick: 0,
        };
        deck.step();
        deck.live.perform(true).unwrap();
        deck
    }

    fn step(&mut self) -> Value {
        self.tick += 1;
        let time = Duration::from_secs_f64((self.tick as f64 + 0.01) / f64::from(HZ));
        self.live.rehearse_to(time, None).unwrap();
        self.live.refresh_at(&["recorder".into()], time).unwrap();
        assert!(self.live.errors().is_empty(), "{:?}", self.live.errors());
        json!(self.live.results()["recorder"])["value"].clone()
    }

    fn set(&mut self, key: &str, value: Value) {
        self.config[key] = value;
        self.live.update(&graph(&self.config, None)).unwrap();
    }

    fn press(&mut self) {
        let frame = look(&mut self.live, &["recorder".into()], None);
        let drag = controls(&frame.displays["recorder"], "drag")
            .last()
            .unwrap()
            .0;
        for held in [true, false] {
            let event = json!({"gesture":"drag","begin":held,"held":held});
            self.live.ui_action("recorder", drag, &event).unwrap();
        }
        self.step();
    }

    fn record(&mut self, steps: u64) -> (u64, String) {
        self.press();
        let first = self.tick;
        for _ in 1..steps {
            assert_eq!(self.step(), hand(self.tick));
        }
        self.press();
        let (_, key, file) = until(|| {
            again();
            self.step();
            self.live.taken().pop().ok_or(self.tick)
        });
        assert_eq!(key, "file");
        self.set("file", json!(file));
        (first, file)
    }

    fn led(&mut self, port: &str, at: f64) -> Value {
        self.live
            .update(&graph(&self.config, Some((port, at))))
            .unwrap();
        self.step()
    }

    fn at(&mut self, seconds: f64) -> Value {
        self.led("time", seconds)
    }
}

fn graph(config: &Value, led: Option<(&str, f64)>) -> Graph {
    let mut graph = json!({
        "ticks":HZ,
        "nodes":{
            "hand":{"kind":"hand"},
            "recorder":{"kind":"value-recorder","inputs":{"value":"hand.value"},"values":config}
        }
    });
    if let Some((port, at)) = led {
        graph["nodes"]["time"] = json!({"kind": "time", "values": {"at": at}});
        graph["nodes"]["recorder"]["inputs"][port] = "time.at".into();
    }
    serde_json::from_value(graph).unwrap()
}

#[test]
fn a_take_comes_back_tick_for_tick_also_faster_and_backwards() {
    let mut deck = Deck::new();
    let (first, file) = deck.record(16);
    assert_eq!(file, "assets/recording.json");
    for i in 0..40 {
        assert_eq!(deck.step(), hand(first + i % 16), "{i}");
    }
    let second = 1. / f64::from(HZ);
    for i in (0..16).rev() {
        assert_eq!(deck.at(i as f64 * second), hand(first + i), "{i}");
    }
    for (at, i) in [(1., 15), (0.5, 8), (0., 0), (-1., 0), (2., 15)] {
        assert_eq!(deck.led("progress", at)["place"], hand(first + i)["place"]);
    }
    let mut pressed = 0;
    for i in 0..4 {
        let seen = deck.at(i as f64 * 4. * second);
        assert_eq!(seen["place"], hand(first + 4 * i)["place"]);
        pressed += u32::from(seen["down"] == json!(true));
    }
    assert!(pressed >= 1);
    let half = deck.at(0.5 * second);
    let middle = (first * first + (first + 1) * (first + 1)) as f64 / 2.;
    assert_eq!(half["place"], json!([first as f64 + 0.5, middle]));
}

#[test]
fn undo_brings_back_the_earlier_take() {
    let mut deck = Deck::new();
    let (first, before) = deck.record(5);
    let (second, after) = deck.record(7);
    assert_eq!(after, "assets/recording 2.json");
    assert_eq!(deck.step(), hand(second));
    deck.set("file", json!(before));
    assert_eq!(deck.step(), hand(first));
    assert!(Path::new(deck.folder.path()).join(&after).exists());
    deck.set("file", json!(""));
    assert_eq!(deck.step(), hand(deck.tick));
    assert_eq!(
        fs::read_dir(deck.folder.path().join("assets"))
            .unwrap()
            .count(),
        2
    );
}
