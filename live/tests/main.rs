#![cfg(target_os = "linux")]
mod camera;

use camera::{Camera, Stage};
use gemma::{Engine, LiveGraph};
use serde_json::json;
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

const TELLER: &str = "export default {
    config: { device: '' }, outputs: { number: number() },
    execute({ config: { device }, openLive }) {
        const live = openLive(device);
        if (!live) return null;
        const bytes = readBuffer(live.picture, 'r8'), { start, row, step } = live.parts[0];
        return { number: Array.from({ length: 16 }, (_, i) => bytes[start + 8 * row + (4 * i + 2) * step] > 128 ? 1 << i : 0).reduce((a, b) => a + b) };
    },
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
        let progress = self.live.play_to(target, Duration::from_millis(5));
        self.time = Duration::from_secs_f64(progress.unwrap().time);
        self.live.refresh_at(&ids, self.time).unwrap();
        match self.live.errors().get("teller") {
            Some(error) => Err(error.clone()),
            None => Ok(self.live.results()["teller"]["number"].as_u64()),
        }
    }

    fn until(&mut self, done: impl Fn(&Result<Option<u64>, String>) -> bool) -> Option<u64> {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let seen = self.look();
            if done(&seen) {
                return seen.unwrap_or_default();
            }
            assert!(Instant::now() < end, "{seen:?}");
            sleep(Duration::from_millis(5));
        }
    }

    fn gone(&mut self) {
        let told = "Counting Camera is not connected.";
        self.until(|seen| seen.as_ref().is_err_and(|error| error.contains(told)));
    }

    fn past(&mut self, number: u64) -> u64 {
        self.until(|seen| matches!(seen, Ok(Some(now)) if *now > number))
            .unwrap()
    }
}

#[test]
fn a_camera_shows_its_newest_picture_while_the_project_plays() {
    let _stage = Stage::new();
    let mut engine = Engine::new().unwrap();
    engine.register_at("teller", TELLER, None).unwrap();
    let config = json!({ "device": "Counting Camera" });
    let nodes = json!([{ "id": "teller", "kind": "teller", "config": config }]);
    let graph = serde_json::from_value(json!({ "nodes": nodes, "connections": [] })).unwrap();
    let mut show = Show {
        live: engine.live(&graph).unwrap(),
        start: Instant::now(),
        time: Duration::ZERO,
    };

    assert_eq!(show.look(), Ok(None));
    show.live.perform(true).unwrap();
    show.gone();

    let camera = Camera::plug();
    let first = show.past(0);
    let later = show.past(first + 5);

    sleep(Duration::from_millis(500));
    assert!(camera.count() > later + 10);
    let waiting = show.past(later);
    assert!(show.past(waiting) > later + 10);

    show.live.perform(false).unwrap();
    sleep(Duration::from_millis(500));
    let still = camera.count();
    sleep(Duration::from_millis(300));
    assert_eq!(camera.count(), still);
    assert!(show.look().unwrap().is_some());

    show.live.perform(true).unwrap();
    show.past(still);
    drop(camera);
    show.gone();
    let _camera = Camera::plug();
    show.past(0);
}
