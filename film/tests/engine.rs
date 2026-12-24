use crate::films::film;
use gemma::{Engine, Graph, MediaBuffer};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const TELLER: &str = "export default {
    config: { path: '', times: [0] }, outputs: { number: number() },
    execute({ config: { path, times }, openFilm }) {
        const film = openFilm(path), time = times[Math.floor(performance.now() / 1000 + 1e-6)];
        const picture = film?.show(time);
        if (!picture) return null;
        const bytes = readBuffer(picture, 'r8'), { start, row, step } = film.parts[0];
        return { number: Array.from({ length: 16 }, (_, i) => bytes[start + 8 * row + (8 * i + 4) * step] > 128 ? 1 << i : 0).reduce((a, b) => a + b) };
    },
};";
const TIMES: [f64; 6] = [0., 2.5, 0.31, 2.95, 2.9, 1.2];
const NUMBERS: [u32; 6] = [0, 75, 9, 88, 87, 36];

fn graph(nodes: &Value) -> Graph {
    serde_json::from_value(json!({ "nodes": nodes, "connections": [] })).unwrap()
}

fn teller() -> (Engine, Graph) {
    let mut engine = Engine::new().unwrap();
    engine.register_at("teller", TELLER, None).unwrap();
    let config = json!({ "path": film("plain.mp4"), "times": TIMES });
    let graph = graph(&json!([{ "id": "teller", "kind": "teller", "config": config }]));
    (engine, graph)
}

#[test]
fn an_export_waits_for_every_picture() {
    let (mut engine, graph) = teller();
    let mut plan = engine.compile(&graph).unwrap();
    for (second, number) in (0..).zip(NUMBERS) {
        let values = plan.run_at(Duration::from_secs(second)).unwrap();
        assert_eq!(values["teller"]["number"], number, "second {second}");
    }
}

#[test]
fn a_waiting_project_comes_to_the_right_picture() {
    let (engine, graph) = teller();
    let mut live = engine.live(&graph).unwrap();
    for (second, number) in (0..).zip(NUMBERS) {
        let start = Instant::now();
        loop {
            let progress = live
                .advance_to(Duration::from_secs(second), usize::MAX)
                .unwrap();
            if progress.reached && progress.running == 0 {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(5));
        }
        live.refresh(&["teller".into()]).unwrap();
        let values = &live.results()["teller"];
        assert_eq!(values["number"], number, "second {second}");
    }
}

#[test]
fn every_film_shows_its_own_colors() {
    let mut engine = Engine::new().unwrap();
    let library = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../libraries/graphics/video.js"
    );
    let source = format!("export {{ default }} from {library:?};");
    engine.register_at("video", &source, None).unwrap();
    for name in ["blue-601.mp4", "blue-709.mp4", "blue-2020.mkv"] {
        let nodes = json!([{ "id": "video", "kind": "video", "config": { "path": film(name) } }]);
        let mut plan = engine.compile(&graph(&nodes)).unwrap();
        plan.run_at(Duration::ZERO).unwrap();
        let picture = match plan.read_buffer("video", "image", None) {
            Ok(MediaBuffer::Bytes(bytes)) => bytes,
            Ok(_) => panic!("expected bytes"),
            Err(error) => {
                assert!(error.to_string().contains("needs WebGPU"), "{error}");
                return eprintln!("NOT CHECKED: there is no WebGPU adapter");
            }
        };
        for (shown, wanted) in picture[..4].iter().zip([51, 102, 204, 255]) {
            assert!(shown.abs_diff(wanted) <= 3, "{name}: {:?}", &picture[..4]);
        }
    }
}
