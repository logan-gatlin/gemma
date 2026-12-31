#![cfg(target_os = "linux")]
mod camera;
#[path = "../../tests/fixture.rs"]
mod fixture;
#[path = "../../tests/meter.rs"]
mod meter;
#[path = "../../tests/patience.rs"]
mod patience;

use camera::{Camera, Stage};
use fixture::Fixture;
use gemma::{Engine, LiveGraph};
use patience::{pause, until};
use serde_json::json;
use std::time::{Duration, Instant};

const TELLER: &str = "import { read } from '@gemma/core';
export default class {
    static test = 'args device:string; out number:number';
    constructor(device = '') { this.device = device; }
    execute() {
        const picture = read('camera:' + this.device);
        if (!picture) return { number: undefined };
        const light = picture.data, row = 8 * picture.width;
        return { number: Array.from({ length: 16 }, (_, i) => light[4 * (row + 4 * i + 2)] > 0.5 ? 1 << i : 0).reduce((a, b) => a + b) };
    }
};";

const PAPER: &str = "import { write } from '@gemma/core';
import { pass } from 'ROOT/graphics/index.ts';
export default class {
    number = 0;
    on = false;
    static test = 'fields number:number on:boolean; in number on; out image:texture';
    execute({ number, on }) {
        const result = pass(`input number: f32;
            fn draw(at: vec2f) -> vec4f { return vec4f(vec3f(f32((u32(number) >> (u32(at.x) / 4)) & 1)), 1); }`, { size: [64, 16], number });
        write('camera:Beam', on ? result.image : null);
        return result;
    }
};";

struct Show {
    live: LiveGraph,
    start: Instant,
    time: Duration,
}

impl Show {
    fn look(&mut self) -> Result<Option<u64>, String> {
        let ids = ["teller".to_owned()];
        let target = self.start.elapsed().max(self.time);
        let progress = self.live.play_to(target);
        self.time = Duration::from_secs_f64(progress.unwrap().time);
        self.live.refresh_at(&ids, self.time).unwrap();
        match self.live.errors().get("teller") {
            Some(error) => Err(error.clone()),
            None => Ok(self.live.results()["teller"]
                .get("number")
                .and_then(|value| value.as_u64())),
        }
    }

    fn until(&mut self, done: impl Fn(&Result<Option<u64>, String>) -> bool) -> Option<u64> {
        let seen = until(|| {
            let seen = self.look();
            if done(&seen) { Ok(seen) } else { Err(seen) }
        });
        seen.unwrap_or_default()
    }

    fn gone(&mut self, name: &str) {
        let told = format!("{name} is not connected.");
        self.until(|seen| seen.as_ref().is_err_and(|error| error.contains(&told)));
    }

    fn past(&mut self, number: u64) -> u64 {
        self.until(|seen| matches!(seen, Ok(Some(now)) if *now > number))
            .unwrap()
    }
}

#[test]
fn cameras_are_read_and_pictures_are_sent_while_the_project_plays() {
    if std::env::var_os("GEMMA_NO_GRAPHICS").is_some() {
        return eprintln!("NOT CHECKED, because GEMMA_NO_GRAPHICS is set");
    }
    let _stage = Stage::new();
    let mut engine = Engine::new().unwrap();
    let libraries = concat!(env!("CARGO_MANIFEST_DIR"), "/../libraries");
    let path = gemma::libraries()
        .unwrap()
        .join("graphics/virtual-webcam.ts");
    let webcam = format!("export {{ default }} from {path:?};");
    let paper = PAPER.replace("ROOT", libraries);
    for (kind, source) in [
        ("teller", TELLER.into()),
        ("paper", paper),
        ("webcam", webcam),
    ] {
        engine.fixture(kind, source).unwrap();
    }
    let config = json!({ "device": "Counting Camera" });
    let nodes = json!({"teller":{"kind":"teller","args":config}});
    let graph = serde_json::from_value(json!({ "nodes": nodes })).unwrap();
    let mut show = Show {
        live: engine.live(&graph).unwrap(),
        start: Instant::now(),
        time: Duration::ZERO,
    };

    assert_eq!(show.look(), Ok(None));
    show.live.perform(true).unwrap();
    show.gone("Counting Camera");

    let camera = Camera::plug();
    let first = show.past(0);
    let later = show.past(first + 5);

    until(|| camera.count() > later + 15);
    let waiting = show.past(later);
    assert!(show.past(waiting) > later + 10);

    show.live.perform(false).unwrap();
    pause(300);
    let still = camera.count();
    pause(200);
    assert_eq!(camera.count(), still);
    assert!(show.look().unwrap().is_some());

    show.live.perform(true).unwrap();
    show.past(still);
    drop(camera);
    show.gone("Counting Camera");
    let again = Camera::plug();
    show.past(0);
    drop(again);

    let mut send = |device: &str, number: u64, on: bool| {
        let graph = json!({"nodes":{
            "paper":{"kind":"paper","values":{"number":number,"on":on}},
            "webcam":{
                "kind":"webcam",
                "inputs":{"image":"paper.image"},
                "values":{"name":"camera:Paper","on":on}
            },
            "teller":{"kind":"teller","args":{"device":device}}
        }});
        show.live
            .update(&serde_json::from_value(graph).unwrap())
            .unwrap();
        if on {
            show.until(|seen| *seen == Ok(Some(number)));
        } else {
            show.gone(device);
        }
    };
    for device in ["Paper", "Beam"] {
        send(device, 5, false);
        send(device, 5, true);
        send(device, 9, true);
        send(device, 9, false);
    }
}
