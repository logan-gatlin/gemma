use crate::common::{graph, node_path};
use crate::fixture::Fixture;
use gemma::{Engine, sound::Recording};
use serde_json::{Value, json};
use std::{f64::consts::TAU, fs, path::Path, time::Duration};

fn wave<const N: usize>(path: &Path, frames: u32, sound: impl Fn(u32) -> [f32; N]) {
    let [riff, wave, about, data] =
        [b"RIFF", b"WAVE", b"fmt ", b"data"].map(|w| u32::from_le_bytes(*w));
    let stride = N as u32 * 4;
    let bytes = frames * stride;
    let head = [
        riff,
        bytes + 36,
        wave,
        about,
        16,
        3 | (N as u32) << 16,
        48_000,
        48_000 * stride,
        stride | 32 << 16,
        data,
        bytes,
    ];
    let mut file: Vec<u8> = head.iter().flat_map(|word| word.to_le_bytes()).collect();
    for i in 0..frames {
        for sample in sound(i) {
            file.extend_from_slice(&sample.to_le_bytes());
        }
    }
    fs::write(path, file).unwrap();
}

fn count(i: u32) -> f32 {
    (i % 65_536 + 1) as f32 / 65_536.
}

#[test]
fn a_sound_file_gives_both_edges_of_each_window_and_forgets_the_previous_file() {
    use gemma_shared::Real as _;
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};

    let folder = tempfile::tempdir_in("target").unwrap();
    let path = folder.path().real().unwrap().join("clip.wav");
    let frames = 17 * 16_384 + 73;
    let stereo = |i: u32| [(i + 1) as f32 / 65_536., -count(i)];
    wave(&path, frames, stereo);
    let ring = gemma_shared::make().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_gemma"))
        .arg("sound-file")
        .arg(ring.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut ask = |request: Value| -> Value {
        writeln!(child.stdin.as_mut().unwrap(), "{request}").unwrap();
        serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap()
    };
    let info = ask(json!({"open":path}));
    assert_eq!(
        info,
        json!({"mono":false, "rate":48000, "frames":frames, "seconds":f64::from(frames)/48000., "chunk":16_384, "guard":64})
    );
    let window = |index| json!({"window":index});
    for i in [-1_i64, 18, 1 << 40] {
        assert!(ask(window(i))["error"].is_string());
    }
    for index in [0, 16, 1, 17, 0] {
        assert_eq!(ask(window(index)), json!({"window":index, "size":132096}));
        let bytes = gemma_shared::read(ring.as_file(), 0, 132_096).unwrap();
        for (at, pair) in bytes.as_chunks::<8>().0.iter().enumerate() {
            let i = index * 16_384 - 64 + at as i64;
            let expected = if (0..i64::from(frames)).contains(&i) {
                stereo(i as u32)
            } else {
                [0.; 2]
            };
            assert_eq!(
                pair,
                expected.map(f32::to_le_bytes).as_flattened(),
                "frame {i}"
            );
        }
    }
    let shape = json!({"shape":true});
    let _ = ask(shape.clone());
    fs::remove_file(&path).unwrap();
    wave(&path, 512, |_| [0.25]);
    assert!(ask(window(0))["error"].is_string());
    assert!(ask(shape.clone())["error"].is_string());
    let single = ask(json!({"open":path}));
    assert_eq!(single["frames"], 512);
    assert_eq!(single["mono"], true);
    assert_eq!(ask(window(0))["size"], 132_096);
    assert_eq!(
        gemma_shared::read(ring.as_file(), 64 * 8, 8).unwrap(),
        [0.25f32.to_le_bytes(); 2].concat()
    );
    crate::patience::until(|| ask(shape.clone())["shape"] == json!(vec![0.25; 512]));
    assert!(ask(window(1))["error"].is_string());
    assert_eq!(ring.as_file().metadata().unwrap().len(), 0);
    assert!(ask(json!({"open":folder.path()}))["error"].is_string());
    assert!(ask(window(0))["error"].is_string());
    wave(&path, frames, stereo);
    let stream = folder.path().join("stream.wav");
    let mut bytes = fs::read(&path).unwrap();
    bytes[4..8].fill(255);
    bytes[40..44].fill(255);
    fs::write(&stream, bytes).unwrap();
    assert_eq!(ask(json!({"open":stream})), info);
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_len(200_000)
        .unwrap();
    let shorter = ask(json!({"open":path}));
    let kept = (200_000 - 44) / 8;
    assert_eq!(shorter["frames"], kept);
    assert!(shorter["warning"].is_string());
    assert!(ask(window(12))["error"].is_string());
    assert_eq!(ring.as_file().metadata().unwrap().len(), 0);
    assert_eq!(ask(window(1))["warning"], shorter["warning"]);
    let at = (64 + kept - 16_384 - 1) * 8;
    let edge = gemma_shared::read(ring.as_file(), u64::from(at), 16).unwrap();
    assert_eq!(
        &edge[..8],
        stereo(kept - 1).map(f32::to_le_bytes).as_flattened()
    );
    assert_eq!(&edge[8..], &[0; 8]);
    crate::patience::until(|| {
        let reply = ask(shape.clone());
        assert_eq!(reply["warning"], shorter["warning"]);
        reply["shape"]
            .as_array()
            .is_some_and(|peaks| peaks.len() == 512)
    });
    drop(child.stdin.take());
    assert!(child.wait().unwrap().success());
    assert!(lines.next().is_none());
}

fn engine(folder: &Path) -> Engine {
    Engine::in_project(
        folder,
        include_str!("../src/prelude.ts"),
        Some(Duration::from_secs(3)),
    )
    .unwrap()
}

fn sender(folder: &Path) -> Engine {
    let mut engine = engine(folder);
    engine.fixture("send", r#"
        import {write} from '@gemma/core';
        export default class {
            to = "";
            rate = 48000;
            more = 0;
            values = [1];
            stop = 1e9;
            static test = 'fields to:string rate:number more:number values:number[] stop:number; in to rate more values stop; out took:boolean';
            execute({to, rate, more, values, stop}) {
                if (performance.now() >= stop) return {took: false};
                const n = delta() && Math.round(delta()*rate/values.length) + more;
                const send = x => write(`sound:${to}?append`, {rate, samples:new Float32Array(2*n).fill(x)});
                return {took: values.map(send).every(Boolean)};
            }
        }"#).unwrap();
    engine
}

#[test]
fn a_packed_file_keeps_its_place_wherever_it_is_read() {
    let tune = |frame: i64| {
        let time = frame as f64 / 48_000.;
        0.5 * (TAU * (300. + 60. * time) * time).sin()
    };
    for name in ["chirp.opus", "chirp.webm"] {
        let path = Path::new("tests/sounds").join(name);
        let samples = |file: &mut Recording, index: u32| {
            let mut bytes = Vec::new();
            file.window(index, &mut bytes).unwrap();
            bytes
        };
        let reference = {
            let mut file = Recording::open(&path).unwrap();
            (0..file.frames.div_ceil(16_384) as u32)
                .map(|i| samples(&mut file, i))
                .collect::<Vec<_>>()
        };
        let mut file = Recording::open(&path).unwrap();
        assert_eq!(file.frames, 480_000, "{name}");
        for index in [0, 20, 1, 27, 11] {
            let chunk = samples(&mut file, index);
            let start = i64::from(index) * 16_384 + 8_000;
            assert!(chunk == reference[index as usize], "{name} {index}");
            let heard = |i: i64| {
                let at = (64 + 8000 + (i - start) as usize) * 8;
                f32::from_le_bytes(chunk[at..at + 4].try_into().unwrap())
            };
            let wrong = |shift: i64| -> f64 {
                let frames = start..start + 1_000;
                let gap = |i| tune(i + shift) - f64::from(heard(i));
                frames.map(|i| gap(i).powi(2)).sum()
            };
            let least = (-96..=96).map(wrong).fold(f64::MAX, f64::min);
            assert!(least < 10., "{name} {index} {least}");
        }
    }
    let folder = tempfile::tempdir_in("target").unwrap();
    let path = folder.path().join("twice.opus");
    let clip = fs::read("tests/sounds/chirp.opus").unwrap();
    fs::write(&path, clip.repeat(2)).unwrap();
    let mut both = Recording::open(&path).unwrap();
    assert_eq!(both.frames, 960_000);
    let mut bytes = Vec::new();
    both.window(29, &mut bytes).unwrap();
    let edge = (480_000 - 29 * 16_384 + 64) * 8;
    let mut first = Vec::new();
    both.window(0, &mut first).unwrap();
    assert_eq!(&bytes[edge..edge + 8192], &first[512..512 + 8192]);
}

#[test]
fn a_level_counts_only_what_lies_between_its_pitches() {
    let source = r#"
        import { levels } from "LEVELS";
        const wave = i => 0.5 * Math.sin(2 * Math.PI * 100 * i / 48000) + 0.25 * Math.sin(2 * Math.PI * 2000 * i / 48000);
        const heard = { rate: 48000, samples: Float32Array.from({ length: 16384 }, (_, i) => wave(i >> 1)) };
        const between = (low, high) => levels(heard, [low, high])[0];
        export default class {
            static test = 'out bass:number treble:number rest:number all:number silence:number';
            execute() {
                const kept = levels(heard, [20, 500, 20000]);
                const quiet = levels({ rate: 48000, samples: new Float32Array(8192) }, [20, 20000]);
                return { bass: kept[0], treble: kept[1], rest: between(300, 1000), all: between(20, 20000), silence: quiet[0] };
            }
        };"#;
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    let source = source.replace(
        "LEVELS",
        concat!(env!("GEMMA_TEST_ROOT"), "/libraries/sound/analysis.ts"),
    );
    engine.fixture("levels", source).unwrap();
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
        ("silence", 0.),
        ("all", shown(f64::hypot(0.5, 0.25))),
    ] {
        let level = live.results()["levels"][port].as_f64().unwrap();
        assert!((level - expected).abs() < 0.002, "{port}: {level}");
    }
}

#[test]
fn a_beat_is_found_held_through_a_break_and_not_heard_in_noise() {
    let source = r#"
        import { beatsOf, listen } from "PULSE";
        const rate = 48000, bpm = 124, block = 800;
        let seed = 1;
        const noise = () => (seed = seed * 48271 % 2147483647) / 1073741824 - 1;
        const struck = (since, fade) => since < 0 ? 0 : Math.exp(-since / fade);
        function drums(time) {
            const beat = time * bpm / 60, whole = Math.floor(beat), since = part => (beat - part) * 60 / bpm;
            if (whole >= 16 && whole < 24) return 0;
            const kick = Math.sin(2 * Math.PI * 55 * since(whole)) * struck(since(whole), 0.09);
            const snare = whole % 2 ? noise() * struck(since(whole), 0.06) : 0;
            return 0.6 * kick + 0.3 * snare + 0.1 * noise() * struck(since(Math.floor(2 * beat) / 2), 0.02);
        }
        function follow(seconds, wave) {
            const found = [];
            for (let pulse, at = 0; at < seconds * rate; at += block) {
                const samples = Float32Array.from({ length: 2 * block }, (_, i) => i % 2 ? 0 : wave((at + i / 2) / rate));
                pulse = listen(pulse, { rate, samples }, null);
                found.push([(at + block) / rate, pulse.tempo === null ? null : pulse.pace, beatsOf(pulse)]);
            }
            return found;
        }
        export default class {
            static test = 'out tempo:number[] away:number noise:number';
            execute() {
                const heard = follow(15, drums).filter(([time]) => time > 5);
                const off = heard.map(([time, , beats]) => beats - time * bpm / 60);
                return {
                    tempo: heard.map(([, tempo]) => tempo), away: Math.max(...off.map(n => Math.abs(n - Math.round(n)))) * 60 / bpm,
                    noise: follow(8, () => 0.4 * noise()).filter(([, tempo]) => tempo !== null).length,
                };
            }
        };"#;
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    let source = source.replace(
        "PULSE",
        concat!(env!("GEMMA_TEST_ROOT"), "/libraries/sound/pulse.ts"),
    );
    engine.fixture("beat", source).unwrap();
    let project = graph(json!({"beat": {"kind": "beat"}}));
    let mut live = engine.live(&project).unwrap();
    live.play_to(Duration::ZERO).unwrap();
    live.refresh_at(&["beat".into()], Duration::ZERO).unwrap();
    let found = crate::common::row(&live.results()["beat"]);
    for tempo in found["tempo"].as_array().unwrap() {
        assert!((tempo.as_f64().unwrap() - 124.).abs() < 1., "{found:?}");
    }
    assert!(found["away"].as_f64().unwrap() < 0.03, "{found:?}");
    assert_eq!(found["noise"], 0);
}

#[test]
fn sound_mix_adds_all_128_sounds_from_a_list() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    let source = r#"
        import Mix from "MIX";
        export default class {
            static test = 'out level:number';
            blocks = Array.from({length:128}, (_,i) => ({
                samples:new Float32Array(960).fill((i+1)/16384), rate:48000
            }));
            mix = new Mix();
            execute() {
                delta();
                const {mixed} = this.mix.execute({sound:[this.blocks]});
                return {level:mixed.samples[959]};
            }
        }"#
    .replace("MIX", &node_path("sound-mix"));
    engine.fixture("mix", source).unwrap();
    let mut live = engine.live(&graph(json!({"mix":{"kind":"mix"}}))).unwrap();
    live.play_to(Duration::ZERO).unwrap();
    let at = Duration::from_millis(10);
    live.play_to(at).unwrap();
    live.refresh_at(&["mix".into()], at).unwrap();
    assert!(live.errors().is_empty(), "{:?}", live.errors());
    assert_eq!(live.results()["mix"]["level"], 8256. / 16384.);
}

#[test]
fn speaker_preserves_sparse_pairs_and_reports_a_smaller_interface() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    engine
        .fixture(
            "speaker",
            r#"
        import {speaker} from "@gemma/core/internal.ts";
        export default class {
            static test = '';
            execute() {
                const frames = Math.round(delta() * 48000);
                for (const first of [63, 3, 39]) {
                    const samples = new Float32Array(frames * 2);
                    if (frames) samples.set([first / 64, (first + 1) / 64]);
                    speaker("sound:Rack%3F?" + first + "?desk", {samples, rate:48000});
                } return {}; }
        }"#,
        )
        .unwrap();
    let project = graph(json!({"out":{"kind":"speaker"}}));
    let mut live = engine.live(&project).unwrap();
    live.perform(true).unwrap();
    live.play_to(Duration::ZERO).unwrap();
    let device = "Rack?\0desk";
    for (ms, status, issue) in [
        (10, Ok(64), ""),
        (20, Ok(16), "39–40"),
        (
            30,
            Err("Could not open 64 outputs at 48000 Hz".to_owned()),
            "48000 Hz",
        ),
        (40, Ok(64), ""),
    ] {
        let open = status.is_ok();
        live.capture(vec![(device.into(), false, status)], vec![], []);
        let at = Duration::from_millis(ms);
        live.play_to(at).unwrap();
        live.refresh_at(&["out".into()], at).unwrap();
        let errors = live.errors();
        assert_eq!(errors.is_empty(), issue.is_empty(), "{errors:?}");
        if !issue.is_empty() {
            assert!(errors["out"].contains(issue), "{errors:?}");
        }
        let (blocks, _) = live.audio();
        assert_eq!(blocks.len(), usize::from(open));
        let retry = live.retry_outputs();
        assert_eq!(retry.iter().any(|name| name == device), !open);
        if open {
            let block = &blocks[0];
            assert_eq!(block.device, device);
            assert_eq!(block.pairs, (1 << 1) | (1 << 19) | (1 << 31));
            assert_eq!(block.samples.len(), 3 * 480);
            for (lane, first) in block
                .samples
                .as_chunks::<480>()
                .0
                .iter()
                .zip([3., 39., 63.])
            {
                assert_eq!(lane[0], [first / 64., (first + 1.) / 64.]);
                assert!(lane[1..].iter().all(|s| *s == [0.; 2]));
            }
        }
    }
}

#[test]
fn each_writer_appends_in_order_and_their_samples_add_on_the_same_clock() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = sender(folder.path());
    let send = |values| json!({"kind":"send","values":{"to":"desk%3Ftwo","values":values}});
    let project = graph(json!({"a":send([1., -1.]),"b":send([0.5, -0.5])}));
    let answer = engine.compile(&project).unwrap().run().unwrap();
    assert_eq!(answer["a"]["took"], false);
    let mut live = engine.live(&project).unwrap();
    live.perform(true).unwrap();
    assert!(!live.listens().unwrap());
    live.play_to(Duration::ZERO).unwrap();
    assert!(live.audio().0.is_empty());
    for time in [10, 20, 52] {
        live.play_to(Duration::from_millis(time)).unwrap();
        let (blocks, _) = live.audio();
        assert_eq!(blocks.len(), 1, "{:?}", live.errors());
        let part = &blocks[0];
        assert_eq!(part.device, "desk?two");
        assert_eq!(part.end, time as f64 / 1000.);
        let n = (48000. * (part.end - part.start)).round() as usize;
        assert_eq!(part.samples.len(), n);
        assert!(part.samples[..n / 2].iter().all(|s| *s == [1.5; 2]));
        assert!(part.samples[n / 2..].iter().all(|s| *s == [-1.5; 2]));
    }
    live.capture(
        vec![(
            "desk?two".into(),
            false,
            Err("This sound output is unavailable".into()),
        )],
        vec![],
        [],
    );
    live.play_to(Duration::from_millis(62)).unwrap();
    assert!(live.audio().0.is_empty());
    live.capture(vec![("desk?two".into(), false, Ok(2))], vec![], []);
    live.play_to(Duration::from_millis(72)).unwrap();
    assert_eq!(live.audio().0.len(), 1);
    live.capture(vec![], vec![("desk?two".into(), String::new(), 39)], []);
    for (ms, told) in [(82, true), (4082, true), (6082, false)] {
        let at = Duration::from_millis(ms);
        live.play_to(at).unwrap();
        live.refresh_at(&["a".into()], at).unwrap();
        let error = live.errors().get("a").cloned().unwrap_or_default();
        assert_eq!(error.contains("lost 39 frames"), told, "{ms}: {error}");
        assert_eq!(live.audio().0.len(), 1);
    }
    live.perform(false).unwrap();
    live.play_to(Duration::from_millis(6092)).unwrap();
    assert!(live.audio().0.is_empty());
}

#[test]
fn leaving_a_shared_output_fades_the_last_delivered_frame_at_the_output_rate() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let engine = sender(folder.path());
    let mut live = engine.live(&graph(json!({}))).unwrap();
    for (rate, ns) in [(8000, 8_354_000), (44100, 8_333_334), (48000, 8_333_334)] {
        live.update(&graph(json!({
            "a":{"kind":"send","values":{"values":[0.25]}},
            "b":{"kind":"send","values":{"rate":rate,"more":u8::from(rate == 48000),"values":[0.5],"stop":10}}
        })))
        .unwrap();
        live.reset().unwrap();
        live.perform(true).unwrap();
        live.play_to(Duration::ZERO).unwrap();
        live.play_to(Duration::from_nanos(ns)).unwrap();
        let before = live.audio().0.pop().unwrap();
        assert_eq!(before.samples.last(), Some(&[0.75; 2]));
        live.play_to(Duration::from_millis(20)).unwrap();
        let after = live.audio().0.pop().unwrap();
        for (i, frame) in after.samples.iter().enumerate() {
            let expected = 0.25 + 0.5 * 95usize.saturating_sub(i) as f32 / 96.;
            assert!((frame[0] - expected).abs() < 1e-7, "{rate} at {i}");
        }
    }
}

#[test]
fn a_tick_rate_change_starts_every_sound_writer_fresh() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let engine = sender(folder.path());
    let mut live = engine.live(&graph(json!({}))).unwrap();
    for independent in [false, true] {
        let project = |old| {
            let send = |to, rate, more| {
                let (more, value) = if old { (more, 0.5) } else { (0, -0.25) };
                json!({"kind":"send","values":{"to":to,"rate":rate,"more":more,"values":[value]}})
            };
            let nodes = json!({
                "a":send("ahead", 48000, 2),
                "b":send("behind", 48000, -2),
                "c":send("converted", 44100, 0)
            });
            let mut project = graph(if independent {
                json!({"group":{"independent":true,"nodes":nodes}})
            } else {
                nodes
            });
            project.ticks = if old { 120 } else { 200 };
            project
        };
        live.update(&project(true)).unwrap();
        live.perform(true).unwrap();
        live.play_to(Duration::ZERO).unwrap();
        live.play_to(Duration::from_nanos(8_333_334)).unwrap();
        live.update(&project(false)).unwrap();
        let mut play = || {
            for ms in [0, 5, 10] {
                live.play_to(Duration::from_millis(ms)).unwrap();
            }
            let audio = live.audio().0;
            assert_eq!(audio.len(), 6);
            live.reset().unwrap();
            audio.into_iter().map(|a| a.samples).collect::<Vec<_>>()
        };
        let restarted = play();
        let fresh = play();
        assert_eq!(restarted, fresh);
    }
}

#[test]
fn a_writer_that_cannot_fit_its_samples_fails_on_its_own_card() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    engine
        .fixture(
            "send",
            r#"
        import {write} from '@gemma/core';
        export default class {
            rate = 48000;
            static test = 'fields rate:number; in rate';
            execute({rate}) {
                write('sound:?append', {rate, samples: new Float32Array(32).fill(delta() ? 0.5 : 0.25)}); return {}; }
        }"#)
        .unwrap();
    let project = graph(json!({
        "large":{"kind":"send","values":{"rate":1e12}},
        "slow":{"kind":"send","values":{"rate":1}},
        "ok":{"kind":"send"}
    }));
    let mut live = engine.live(&project).unwrap();
    live.perform(true).unwrap();
    for ms in [0, 10] {
        let at = Duration::from_millis(ms);
        live.play_to(at).unwrap();
        live.refresh_at(&["large".into(), "slow".into(), "ok".into()], at)
            .unwrap();
        if ms == 0 {
            assert!(live.errors().is_empty());
            assert!(live.audio().0.is_empty());
            continue;
        }
        assert!(live.errors()["large"].contains("too many samples"));
        assert!(live.errors()["slow"].contains("More sound"));
        assert!(!live.errors().contains_key("ok"));
    }
    assert_eq!(live.audio().0[0].samples[0], [0.5; 2]);
}

#[test]
fn concurrent_writers_keep_every_frame_when_their_cuts_differ() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    engine
        .fixture(
            "send",
            r#"import {write} from "@gemma/core";
    export default class {
        even = false;
        static test = 'fields even:boolean; in even';
        next = 0;
        execute({even}) {
            const next = this.next;
            if (!delta()) return {};
            const n = even ? 480 : next%960 ? 481 : 479;
            const samples = Float32Array.from({length:n*2}, (_,i) => next+(i>>1)+1);
            if (even) samples[0] = NaN;
            write("sound:?append",{rate:48000,samples});
            this.next += n;
            return {};
        }
    }"#,
        )
        .unwrap();
    let mut live = engine
        .live(&graph(
            json!({"a":{"kind":"send"},"b":{"kind":"send","values":{"even":true}}}),
        ))
        .unwrap();
    live.perform(true).unwrap();
    live.play_to(Duration::ZERO).unwrap();
    let mut frame = 0;
    for ms in [10, 20, 30, 40] {
        live.play_to(Duration::from_millis(ms)).unwrap();
        let blocks = live.audio().0;
        let [block] = &blocks[..] else {
            panic!("{:?}", live.errors())
        };
        assert_eq!((block.start * 48000.).round() as usize, frame);
        assert_eq!(block.samples.len(), if ms % 20 == 0 { 481 } else { 479 });
        for &[l, r] in &block.samples {
            let value = (frame + 1) as f32;
            assert_eq!(r, 2. * value);
            assert_eq!(
                l,
                if frame.is_multiple_of(480) {
                    value
                } else {
                    2. * value
                }
            );
            frame += 1;
        }
        assert_eq!((block.end * 48000.).round() as usize, frame);
    }
}

#[test]
fn a_standing_sound_plays_only_the_winning_value_once() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    engine.fixture("play", r#"
        import {write} from '@gemma/core';
        export default class {
            level = 1;
            static test = 'fields level:number; in level';
            execute({level}) {
                if (delta()) {
                    const play = x => write("sound:plain", {rate:48000, samples:new Float32Array(960).fill(x)});
                    play(level);
                    if (level === 1) write("sound:short?append", {rate:96000, samples:new Float32Array([1,-1,0,0])});
                }
                return {};
            }
        }"#).unwrap();
    let mut live = engine
        .live(&graph(
            json!({"a":{"kind":"play"},"b":{"kind":"play","values":{"level":0.5}}}),
        ))
        .unwrap();
    live.perform(true).unwrap();
    live.play_to(Duration::ZERO).unwrap();
    live.capture(
        vec![(
            "plain".into(),
            false,
            Err("This sound output is unavailable".into()),
        )],
        vec![],
        [],
    );
    for ms in [10, 20] {
        let at = Duration::from_millis(ms);
        live.play_to(at).unwrap();
        live.refresh_at(&["b".into()], at).unwrap();
        assert!(live.errors()["b"].contains("unavailable"));
        assert!(live.audio().0.iter().all(|block| block.device == "short"));
    }
    live.capture(vec![("plain".into(), false, Ok(2))], vec![], []);
    live.play_to(Duration::from_millis(30)).unwrap();
    let (blocks, _) = live.audio();
    let find = |device: &str| &blocks.iter().find(|b| b.device == device).unwrap().samples;
    assert!(find("plain").iter().all(|frame| *frame == [0.5; 2]));
    assert!(find("short")[16][0] > 0.4);
    live.play_to(Duration::from_millis(40)).unwrap();
    let (blocks, _) = live.audio();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].device, "short");
    assert!(blocks[0].samples[16][1] < -0.4);
}

#[test]
fn a_script_continues_from_its_own_cursor_after_a_silent_rehearsal() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    engine
        .fixture(
            "clock",
            r#"import {write} from "@gemma/core";
        export default class {
            static test = 'out total:number';
            turn = 0;
            frame = 0;
            carry = 0;
            execute() {
                const { turn, frame, carry } = this;
                const rate=48000, pitch=440, exact=delta()*rate+carry, count=Math.round(exact);
                const samples=new Float32Array(2*count);
                for (let i=0; i<count; i++) {
                    samples[2*i]=0.25*Math.sin(2*Math.PI*(turn+i*pitch/rate));
                    samples[2*i+1]=(frame+i)/262144;
                }
                write("sound:?append",{rate,samples});
                this.turn = (turn + count*pitch/rate) % 1;
                this.frame += count;
                this.carry = exact - count;
                this.total = this.total == null ? 0 : this.total + delta();
                return { total: this.total };
            }
        }"#,
        )
        .unwrap();
    let mut project = graph(json!({
        "a":{"kind":"clock"},
        "group":{"independent":true,"nodes":{"b":{"kind":"clock"}}}
    }));
    project.ticks = 100;
    let mut live = engine.live(&project).unwrap();
    for us in [0, 3_400_000, 3_404_730] {
        live.perform(false).unwrap();
        live.reset().unwrap();
        let at = Duration::from_micros(us);
        crate::patience::until(|| live.rehearse_to(at, None).unwrap().reached);
        assert!(live.audio().0.is_empty());
        live.refresh_at(&["a".into(), "b".into()], at).unwrap();
        let total = if us == 0 { 0. } else { 3.4 };
        for id in ["a", "b"] {
            assert!((live.results()[id]["total"].as_f64().unwrap() - total).abs() < 1e-12);
        }
        assert!(!live.perform(true).unwrap());
        let first = live.play_to(at).unwrap();
        assert_eq!(first.steps, 0);
        assert!((first.next.unwrap() - at.as_secs_f64() - 0.01).abs() < 1e-12);
        assert!(live.audio().0.is_empty());
        for step in 1..=3 {
            live.play_to(at + Duration::from_millis(step * 10)).unwrap();
            let blocks = live.audio().0;
            assert_eq!(blocks.len(), 2, "{:?}", live.errors());
            assert_ne!(blocks[0].group, blocks[1].group);
            let first = ((us * 48 + 500) / 1000 + step * 480) as usize;
            for block in blocks {
                assert!((block.start - at.as_secs_f64() - (step - 1) as f64 * 0.01).abs() < 1e-12);
                assert_eq!(block.samples.len(), 480);
                for (i, [sample, index]) in block.samples.into_iter().enumerate() {
                    let frame = first + i;
                    assert_eq!(index * 262144., frame as f32);
                    let sine = 0.25 * (TAU * frame as f64 * 440. / 48000.).sin();
                    assert!((f64::from(sample) - sine).abs() < 1e-7);
                }
            }
        }
    }
}

#[test]
fn steps_and_live_ticks_share_one_sample_cursor() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    engine
        .fixture(
            "span",
            r#"import {soundSpan} from "@gemma/core/internal.ts";
        export default class {
            static test = 'out first:number count:number';
            execute() {
                const {first,count}=soundSpan(48000), other=soundSpan(44100);
                if (this.end !== undefined && this.end !== other.first) throw "Skipped or repeated a frame";
                this.end = other.first + other.count;
                return { first, count };
            }
        }"#)
        .unwrap();
    let mut project = graph(json!({"a":{"kind":"span"}}));
    let mut live = engine.live(&project).unwrap();
    for (hz, start) in [
        (120, true),
        (120, false),
        (59, false),
        (119, false),
        (144, false),
    ] {
        project.ticks = hz;
        live.update(&project).unwrap();
        live.reset().unwrap();
        let mut first = 0;
        let edge = |n: u32| (48000 * n + hz / 2) / hz;
        let mut times = vec![(None, edge(1)), (None, edge(2) - edge(1))];
        if start {
            times.splice(0..0, [(Some(0), 0), (Some(10), 480)]);
        }
        times.push((Some(40), if start { 640 } else { 1920 + edge(1) - edge(2) }));
        for (ms, count) in times {
            live.perform(ms.is_some()).unwrap();
            let progress = match ms {
                Some(time) => live.play_to(Duration::from_millis(time)),
                None => live.step(),
            }
            .unwrap();
            live.refresh_at(&["a".into()], Duration::from_secs_f64(progress.time))
                .unwrap();
            assert_eq!(
                crate::common::row(&live.results()["a"]),
                json!({"first":first,"count":count})
            );
            first += count;
        }
    }
    for (hz, ms) in [
        (120, 0),
        (120, 503),
        (120, 577),
        (100, 505),
        (4, 62),
        (4, 500),
        (4, 553),
    ] {
        project.ticks = hz;
        live.perform(false).unwrap();
        live.update(&project).unwrap();
        live.reset().unwrap();
        crate::patience::until(|| {
            live.rehearse_to(Duration::from_millis(ms), None)
                .unwrap()
                .reached
        });
        live.refresh_at(&["a".into()], Duration::from_millis(ms))
            .unwrap();
        let period = 48000 / u64::from(hz);
        let grid = ms * u64::from(hz) / 1000 * period;
        let first = grid.saturating_sub(period);
        assert_eq!(
            crate::common::row(&live.results()["a"]),
            json!({"first":first,"count":grid-first})
        );
        live.perform(true).unwrap();
        let end = Duration::from_millis(ms + 250);
        live.play_to(end).unwrap();
        live.refresh_at(&["a".into()], end).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        assert_eq!(
            crate::common::row(&live.results()["a"]),
            json!({"first":grid,"count":(ms+250)*48-grid})
        );
    }
}

#[test]
fn the_same_input_frames_reach_each_reader_once() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    engine
        .fixture(
            "hear",
            r#"
        import {read,write} from '@gemma/core';
        export default class {
            static test = '';
            execute() {
                const s = read('sound:');
                if (s) write('sound:?append',s);
                return {};
            }
        }"#,
        )
        .unwrap();
    let mut live = engine
        .live(&graph(json!({"a":{"kind":"hear"},"b":{"kind":"hear"}})))
        .unwrap();
    live.perform(true).unwrap();
    live.play_to(Duration::ZERO).unwrap();
    let (blocks, inputs) = live.audio();
    assert!(blocks.is_empty());
    assert_eq!(inputs, [""]);
    assert_eq!(live.audio().1, [""]);
    let frames = (0..960).map(|i| [count(i), -count(i)]).collect::<Vec<_>>();
    live.capture(vec![], vec![], [(String::new(), 10, 0, frames.clone())]);
    for (i, at) in [10, 20].into_iter().enumerate() {
        live.play_to(Duration::from_millis(at)).unwrap();
        let (blocks, _) = live.audio();
        assert_eq!(blocks.len(), 1, "{:?}", live.errors());
        assert_eq!(
            blocks[0].samples,
            frames[480 * i..480 * (i + 1)]
                .iter()
                .map(|s| s.map(|x| 2. * x))
                .collect::<Vec<_>>()
        );
    }
    let at = Duration::from_millis(30);
    live.capture(
        vec![],
        vec![],
        [
            (String::new(), 10, 0, vec![[-0.5; 2]; 960]),
            (String::new(), 11, 5, vec![[0.25; 2]; 475]),
        ],
    );
    live.play_to(at).unwrap();
    let part = live.audio().0.pop().unwrap();
    assert_eq!(part.samples[..5], [[0.; 2]; 5]);
    assert_eq!(part.samples[5..], [[0.5; 2]; 475]);
    live.refresh_at(&["a".into()], at).unwrap();
    assert!(live.errors()["a"].contains("lost 5 frames"));
}

#[test]
fn independent_readers_split_and_join_finished_blocks_on_cables_and_channels() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    engine
        .fixture(
            "send",
            r#"
        import { write } from '@gemma/core';
        export default class {
            static test = 'out s:sound tagged:sound';
            i = 0;
            execute() {
                const i = this.i;
                delta();
                if (i === 5) {
                    write('channel:music', null);
                    return;
                }
                this.i++;
                const s = {rate:1000, samples:Float32Array.from({length:30}, (_,j)=>15*(i-1)+1+(j>>1))};
                write('channel:music',s);
                return { s, tagged: { ...s, number: i + 1 } };
            }
        }"#)
        .unwrap();
    engine.fixture("hear",r#"
        import { read } from '@gemma/core';
        export default class {
            static test = 'in s?:sound tagged?:sound; out heard:unknown';
            execute({s,tagged}) {
                delta();
                const data = block => block ? Array.from(block.samples.filter((_,j)=>!(j%2))) : null;
                return {heard:[data(s),data(read('channel:music')),tagged?.number ?? null,tagged?.samples.length ?? null]};
            }
        }"#).unwrap();
    let listener = json!({"kind":"hear","inputs":{"s":"in.s","tagged":"in.tagged"}});
    let mut project = graph(json!({
        "source":{"kind":"send"},
        "g":{"independent":true,"inputs":{"s":"source.s","tagged":"source.tagged"},
            "nodes":{"a":listener,"b":listener}}
    }));
    project.ticks = 100;
    let mut live = engine.live(&project).unwrap();
    for (ms, start, count, tag) in [
        (0, 0, 0, 0),
        (10, 0, 0, 1),
        (20, 0, 0, 2),
        (40, 1, 20, 3),
        (50, 21, 10, 4),
        (60, 31, 10, 5),
        (70, 41, 10, 0),
        (80, 51, 10, 0),
        (90, 0, 0, 0),
    ] {
        let time = Duration::from_millis(ms);
        live.play_to(time).unwrap();
        live.refresh_at(&["a".into(), "b".into()], time).unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        for id in ["a", "b"] {
            let heard = &live.results()[id]["heard"];
            let expected = if ms == 0 || ms == 90 {
                Value::Null
            } else {
                let mut sent = (start..start + count).collect::<Vec<_>>();
                sent.resize(if ms == 40 { 20 } else { 10 }, 0);
                json!(sent)
            };
            assert_eq!(heard[0], expected, "{id} cable at {ms}");
            assert_eq!(heard[1], expected, "{id} channel at {ms}");
            assert_eq!(heard[2], json!((tag > 0).then_some(tag)));
            assert_eq!(heard[3], json!((tag > 0).then_some(30)));
        }
    }
}

#[test]
fn a_waiting_group_publishes_its_samples_only_once_and_keeps_the_next_ones() {
    let folder = tempfile::tempdir_in("target").unwrap();
    let mut engine = engine(folder.path());
    engine
        .fixture(
            "source",
            r#"
        import { write } from '@gemma/core';
        export default class {
            static test = 'out s:sound';
            i = 0;
            execute() {
            const i = this.i++;
            delta();
            const s={rate:1000,samples:Float32Array.from({length:20},(_,j)=>10*i+1+(j>>1))};
            write('channel:music',s);
            return { s };
        }
        }
    "#,
        )
        .unwrap();
    engine.fixture("wait",r#"
        import { existsSync, writeFileSync } from 'node:fs';
        import { read, write } from '@gemma/core';
        export default class {
            static test = 'in s?:sound; out got:unknown';
            async *execute({s}) {
                for(let i=0;;i++){
                    const part = read('channel:music'), input = read('sound:source');
                    if (i === 1) {
                        writeFileSync('ready', '');
                        while (!existsSync('go')) await Bun.sleep(1);
                        if (input?.samples[0] !== read('sound:source')?.samples[0]) throw 'Different readings during one tick';
                    }
                    if (s && part) write('sound:?append', {rate:48000,samples:new Float32Array(2*Math.round(48000*delta())).fill(i)});
                    const data = block => block ? Array.from(block.samples.filter((_,j)=>!(j%2))) : null;
                    ({s} = yield {got:[data(s),data(part),input?.samples[0] ?? null]});
                }
            }
        }
    "#).unwrap();
    let mut live=engine.live(&graph(json!({
        "first":{"kind":"source"},
        "g":{"independent":true,"inputs":{"s":"first.s"},"nodes":{"later":{"kind":"wait","inputs":{"s":"in.s"}}}}
    }))).unwrap();
    live.perform(true).unwrap();
    let play = |live: &mut gemma::LiveGraph, ms| live.play_to(Duration::from_millis(ms)).unwrap();
    let end = |live: &mut gemma::LiveGraph, ms| {
        assert!(live.settle(Duration::from_secs(4)).unwrap());
        play(live, ms);
        live.refresh_at(&["later".into()], Duration::from_millis(ms))
            .unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
        live.results()["later"]["got"].clone()
    };
    assert!(play(&mut live, 0).pending);
    assert_eq!(end(&mut live, 0), json!([null, null, null]));
    assert_eq!(live.audio().1, ["source"]);
    let mut input = vec![[0.5; 2]; 2400];
    input[..480].fill([0.25; 2]);
    live.capture(vec![], vec![], [("source".into(), 1, 0, input)]);
    assert!(play(&mut live, 10).pending);
    crate::patience::until(|| {
        live.settle(Duration::from_millis(5)).unwrap();
        folder.path().join("ready").exists()
    });
    live.capture(
        vec![],
        vec![],
        [("source".into(), 2, 0, vec![[0.75; 2]; 1920])],
    );
    for ms in [20, 30, 40] {
        assert!(play(&mut live, ms).pending);
        assert!(live.audio().0.is_empty());
    }
    fs::write(folder.path().join("go"), "").unwrap();
    let first = [0; 10];
    assert_eq!(end(&mut live, 40), json!([first, first, 0.25]));
    let audio = live.audio().0;
    assert_eq!(audio.len(), 1);
    assert_eq!(audio[0].samples, vec![[1.; 2]; 480]);
    assert!(play(&mut live, 50).pending);
    let next = [0; 8].into_iter().chain(11..=42).collect::<Vec<_>>();
    assert_eq!(end(&mut live, 50), json!([next, next, 0.75]));
    let audio = live.audio().0;
    assert_eq!(audio.len(), 1);
    assert_eq!(audio[0].samples, vec![[2.; 2]; 1920]);
    play(&mut live, 50);
    assert!(live.audio().0.is_empty());
}

#[test]
fn standby_checks_the_whole_block_and_starts_on_its_first_sample() {
    let folder = tempfile::tempdir_in("target").unwrap();
    wave(&folder.path().join("cue.wav"), 48_000, |i| [count(i)]);
    let mut engine = engine(folder.path());
    let source = r#"import Player from 'NODE';
        export default class extends Player {
            execute(given) {
                const play = performance.now() > 0;
                const result = super.execute({ ...given, play, time: 1/3 });
                const samples = result.sound?.samples;
                return { ...result, first: samples?.[0], end: samples?.at(-1) };
            }
        }"#;
    let mut spec = crate::common::signature("sound").clone();
    for key in ["first", "end"] {
        spec.outputs
            .insert(key.into(), spec.outputs["duration"].clone());
    }
    engine
        .register_signed_at(
            "player",
            &source.replace("NODE", &node_path("sound")),
            None,
            Some(&spec),
        )
        .unwrap();
    let g = graph(json!({"cue":{"kind":"player","values":{"file":"cue.wav"}}}));
    let mut plan = engine.compile(&g).unwrap();
    let silent = plan.run_frame(0, g.ticks).unwrap();
    assert_eq!(silent["cue"]["ready"], true);
    assert_eq!(silent["cue"]["first"], 0);
    let play = plan.run_frame(1, g.ticks).unwrap();
    let heard = &play["cue"];
    assert_eq!(heard["ready"], true);
    assert_eq!(heard["first"], count(16_000));
    assert_eq!(heard["end"], count(16_000 + 48_000 / g.ticks - 1));
}
