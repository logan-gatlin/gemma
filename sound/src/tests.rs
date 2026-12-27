use super::{
    Beat, Offline, Pass, Sample, Tone, Voice,
    desk::{Book, Files},
    live::Live,
    mixer::{Mixer, sides},
    room::Room,
};
use film_length::edits;
use std::{
    cell::RefCell,
    f64::consts::TAU,
    io::Cursor,
    ops::Range,
    path::{Path, PathBuf},
    rc::Rc,
};

const RATE: u32 = 48_000;
const TICK: u64 = 400;
const BLOCK: usize = 256;

fn wav(path: &Path, rate: u32, frames: usize, sound: impl Fn(usize) -> Sample) -> PathBuf {
    let bytes = frames as u32 * 8;
    let mut file = b"RIFF".to_vec();
    file.extend((bytes + 36).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend(3_u16.to_le_bytes());
    file.extend(2_u16.to_le_bytes());
    file.extend(rate.to_le_bytes());
    file.extend((rate * 8).to_le_bytes());
    file.extend(8_u16.to_le_bytes());
    file.extend(32_u16.to_le_bytes());
    file.extend(b"data");
    file.extend(bytes.to_le_bytes());
    for i in 0..frames {
        file.extend(sound(i).iter().flat_map(|s| s.to_le_bytes()));
    }
    std::fs::write(path, file).unwrap();
    path.to_owned()
}

fn count(i: usize) -> Sample {
    [((i % 65_536) as f32 + 1.) / 65_536., -0.25]
}

fn sine(hz: f64, i: usize) -> f32 {
    (TAU * hz * i as f64 / f64::from(RATE)).sin() as f32
}

struct Rig {
    live: Live,
    mixer: Mixer,
    book: Book,
    out: Vec<Sample>,
    clock: f64,
}

impl Rig {
    fn new() -> Self {
        let mut files = Files::default();
        files.patient = true;
        let files = Rc::new(RefCell::new(files));
        let (mut live, mixer) = Live::new(RATE, files);
        live.play(1.);
        Self {
            live,
            mixer,
            book: Book::default(),
            out: vec![],
            clock: 0.,
        }
    }

    fn until(&mut self, frame: f64) {
        while self.out.len() as f64 <= frame {
            let mut block = [[0.; 2]; BLOCK];
            allocations::forbid(|| self.mixer.render(&mut block));
            self.out.extend(block);
            self.live.tend(self.out.len() as f64);
        }
        self.clock = self.clock.max(frame);
    }

    fn beat(&mut self, beat: Beat, arrives: f64) {
        let due = (beat.tick * TICK) as f64;
        self.beat_due(beat, due, arrives);
    }

    fn beat_due(&mut self, beat: Beat, due: f64, arrives: f64) {
        self.until(arrives);
        self.book.note(&beat);
        let part = self.book.part();
        let [due, now] = [due, self.clock].map(|frame| frame + BLOCK as f64);
        self.live.beat(&beat, &self.book, part, due, now);
    }
}

mod allocations {
    use std::{
        alloc::{GlobalAlloc, Layout, System},
        cell::Cell,
    };

    struct Watched;

    thread_local! {
        static FORBIDDEN: Cell<bool> = const { Cell::new(false) };
        static BROKEN: Cell<usize> = const { Cell::new(0) };
    }

    fn note() {
        if FORBIDDEN.get() {
            BROKEN.set(BROKEN.get() + 1);
        }
    }

    unsafe impl GlobalAlloc for Watched {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            note();
            unsafe { System.alloc(layout) }
        }
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            note();
            unsafe { System.alloc_zeroed(layout) }
        }
        unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
            note();
            unsafe { System.dealloc(at, layout) }
        }
    }

    #[global_allocator]
    static WATCHED: Watched = Watched;

    pub fn forbid(work: impl FnOnce()) {
        FORBIDDEN.set(true);
        work();
        FORBIDDEN.set(false);
        assert_eq!(BROKEN.replace(0), 0, "the audio thread touched the heap");
    }
}

fn clip(file: &Path) -> Voice {
    Voice::Clip {
        file: file.to_owned(),
        turn: 0,
    }
}

fn start(tick: u64, voices: Vec<(u32, Voice, Vec<f64>)>, heard: u32) -> Beat {
    Beat {
        tick,
        time: tick as f64 / 120.,
        set: voices
            .into_iter()
            .map(|(id, voice, numbers)| (id, voice, numbers.into_iter().map(Some).collect()))
            .collect(),
        heard: Some([(String::new(), vec![heard])].into()),
        ..Beat::default()
    }
}

fn turn(tick: u64, turns: &[(u32, usize, f64)]) -> Beat {
    Beat {
        tick,
        time: tick as f64 / 120.,
        turn: turns.iter().map(|&(id, i, v)| (id, i, Some(v))).collect(),
        ..Beat::default()
    }
}

fn late(tick: u64) -> f64 {
    let noise = (tick.wrapping_mul(2_654_435_761) >> 7) % 1000;
    (tick * TICK) as f64 + noise as f64 * 0.3
}

fn bend(sound: &[Sample]) -> f32 {
    sound
        .windows(3)
        .map(|w| (w[2][0] - 2. * w[1][0] + w[0][0]).abs())
        .fold(0., f32::max)
}

#[test]
fn a_clip_plays_every_sample_once_through_uneven_ticks_and_a_stall() {
    let dir = tempfile::tempdir().unwrap();
    let file = wav(&dir.path().join("count.wav"), RATE, 200_000, count);
    let mut rig = Rig::new();
    for tick in 0..400 {
        let at = tick as f64 / 120.;
        let beat = match tick {
            0 => start(0, vec![(1, clip(&file), vec![at])], 1),
            _ => turn(tick, &[(1, 0, at)]),
        };
        let stalled = (100..136).contains(&tick);
        let arrives = if stalled {
            136. * 400. + tick as f64
        } else {
            late(tick)
        };
        rig.beat(beat, arrives);
    }
    let first = rig.out.iter().position(|s| s[1] != 0.).unwrap();
    assert!((400..1400).contains(&first), "{first}");
    for (i, sample) in rig.out[first..first + 150_000].iter().enumerate() {
        assert_eq!(*sample, count(i), "sample {i}");
    }
}

const LONG: f32 = 1_048_576.;

fn leaps(sound: &[Sample]) -> Vec<(usize, f64)> {
    let place = |i: usize| f64::from(sound[i][0] * LONG) - i as f64;
    let mut leaps = vec![];
    let mut i = 0;
    while i + 8_000 < sound.len() {
        if (place(i + 1_000) - place(i)).abs() > 50. {
            leaps.push((i, (place(i + 8_000) - place(i)) / f64::from(RATE)));
            i += 8_000;
        } else {
            i += 1_000;
        }
    }
    leaps
}

fn falling_behind(due: impl Fn(u64) -> f64, ticks: u64, mute: Range<u64>) -> Vec<Sample> {
    let dir = tempfile::tempdir().unwrap();
    let file = wav(&dir.path().join("count.wav"), RATE, 600_000, |i| {
        [(i + 1) as f32 / LONG, -0.25]
    });
    let mut rig = Rig::new();
    for tick in 0..ticks {
        let at = tick as f64 / 120.;
        let beat = match tick {
            0 => start(
                0,
                vec![
                    (1, clip(&file), vec![at]),
                    (2, Voice::Mix { from: vec![1] }, vec![1.]),
                ],
                2,
            ),
            _ if tick == ticks - 1 => turn(tick, &[(1, 0, at), (2, 0, 0.)]),
            _ => {
                let volume = f64::from(!mute.contains(&tick));
                turn(tick, &[(1, 0, at), (2, 0, volume)])
            }
        };
        rig.beat_due(beat, due(tick), due(tick));
    }
    let end = due(ticks - 1) as usize;
    rig.until(end as f64 + 4_000.);
    assert!(rig.out[end..end + 500].iter().any(|s| s[1] != 0.));
    assert!(rig.out[end + 2_000..].iter().all(|s| s[1] == 0.));
    let first = rig.out.iter().position(|s| s[1] != 0.).unwrap();
    rig.out[first..end].to_vec()
}

#[test]
fn a_clip_of_a_slow_project_runs_on_and_goes_back_once_every_few_seconds() {
    let slow = falling_behind(|tick| (tick * TICK) as f64 / 0.8, 960, 0..0);
    let leaps = leaps(&slow);
    assert!((3..=4).contains(&leaps.len()), "{leaps:?}");
    for (_, back) in leaps {
        assert!((-0.52..-0.46).contains(&back), "{back}");
    }
}

#[test]
fn a_clip_goes_back_once_after_lost_time() {
    let lost = |tick| (tick * TICK) as f64 + if tick < 240 { 0. } else { 14_400. };
    let leaps = leaps(&falling_behind(lost, 720, 0..0));
    assert_eq!(leaps.len(), 1, "{leaps:?}");
    let (at, back) = leaps[0];
    assert!((110_000..145_000).contains(&at), "{at}");
    assert!((back + 0.3).abs() < 0.01, "{back}");
}

#[test]
fn a_small_shift_is_made_good_at_once_only_after_the_start_or_in_silence() {
    let shifted = |from| move |tick| (tick * TICK) as f64 + if tick < from { 0. } else { 3_840. };
    let early = leaps(&falling_behind(shifted(60), 720, 0..0));
    assert_eq!(early.len(), 1, "{early:?}");
    let (at, back) = early[0];
    assert!((24_000..110_000).contains(&at), "{at}");
    assert!((back + 0.08).abs() < 0.005, "{back}");

    let late = leaps(&falling_behind(shifted(720), 1_200, 0..0));
    assert!(late.is_empty(), "{late:?}");

    let sound = falling_behind(shifted(800), 1_200, 760..1_040);
    let place = |i: usize| f64::from(sound[i][0] * LONG) - i as f64;
    let back = place(1_100 * 400) - place(700 * 400);
    assert!((back + 3_840.).abs() < 240., "{back}");
}

#[test]
fn a_volume_that_ticks_turn_makes_no_steps() {
    let mut rig = Rig::new();
    let volume = |tick: u64| 0.5 + 0.5 * (tick as f64 / 120. * TAU * 2.).sin();
    for tick in 0..600 {
        let beat = match tick {
            0 => start(
                0,
                vec![
                    (1, Voice::Tone { tone: Tone::Sine }, vec![440.]),
                    (2, Voice::Mix { from: vec![1] }, vec![volume(0)]),
                ],
                2,
            ),
            _ => turn(tick, &[(2, 0, volume(tick))]),
        };
        rig.beat(beat, late(tick));
    }
    let steady = 0.25 * (TAU * 440. / f64::from(RATE)).powi(2) as f32;
    let worst = bend(&rig.out[2_000..200_000]);
    assert!(worst < steady * 1.1, "{worst} against {steady}");
}

#[test]
fn a_voice_that_leaves_in_a_stall_leaves_softly() {
    let mut rig = Rig::new();
    for tick in 0..200 {
        let beat = match tick {
            0 => start(
                0,
                vec![
                    (1, Voice::Tone { tone: Tone::Sine }, vec![440.]),
                    (2, Voice::Mix { from: vec![1] }, vec![1.]),
                ],
                2,
            ),
            101..104 => turn(tick, &[(2, 0, (104 - tick) as f64 / 4.)]),
            104 => {
                let mut beat = start(tick, vec![(2, Voice::Mix { from: vec![] }, vec![])], 2);
                beat.drop = vec![1];
                beat
            }
            _ => turn(tick, &[]),
        };
        let arrives = if (100..120).contains(&tick) {
            (120 * TICK + tick) as f64
        } else {
            (tick * TICK) as f64
        };
        rig.beat(beat, arrives);
    }
    assert!(rig.out[49_000..].iter().all(|sample| *sample == [0.; 2]));
    let worst = bend(&rig.out[2_000..]);
    assert!(worst < 0.003, "{worst}");
}

#[test]
fn a_tone_keeps_its_phase_when_the_piece_around_it_changes() {
    let tone = |hz| (Voice::Tone { tone: Tone::Sine }, vec![hz]);
    let play = |edit: bool| {
        let mut rig = Rig::new();
        for tick in 0..240 {
            let mut beat = match tick {
                0 => {
                    let (voice, hz) = tone(330.);
                    let mix = Voice::Mix { from: vec![1] };
                    start(0, vec![(1, voice, hz), (2, mix, vec![1.])], 2)
                }
                _ => turn(tick, &[]),
            };
            if edit && tick == 100 {
                let (voice, hz) = tone(5000.);
                let mix = Voice::Mix { from: vec![3, 1] };
                beat = start(tick, vec![(3, voice, hz), (2, mix, vec![0., 1.])], 2);
            }
            if edit && tick == 180 {
                let mix = Voice::Mix { from: vec![1] };
                beat = start(tick, vec![(2, mix, vec![1.])], 2);
                beat.drop = vec![3];
            }
            rig.beat(beat, late(tick));
        }
        rig.out
    };
    let (plain, edited) = (play(false), play(true));
    let gap = plain.iter().zip(&edited).map(|(a, b)| (a[0] - b[0]).abs());
    assert!(gap.fold(0., f32::max) < 1e-6);
}

#[test]
fn an_edit_fades_in_and_out() {
    let mut rig = Rig::new();
    let tone = |tone, hz| (Voice::Tone { tone }, vec![hz]);
    for tick in 0..240 {
        let low = tone(Tone::Sine, 110.);
        let beat = match tick {
            0 => start(0, vec![(1, low.0, low.1)], 1),
            60 => {
                let filter = Voice::Filter {
                    pass: Pass::Low,
                    from: [1],
                };
                start(60, vec![(2, filter, vec![4000., 0.7])], 2)
            }
            120 => start(120, vec![], 1),
            180 => Beat {
                tick: 180,
                time: 1.5,
                heard: Some(Default::default()),
                drop: vec![1, 2],
                ..Beat::default()
            },
            _ => turn(tick, &[]),
        };
        rig.beat(beat, late(tick));
    }
    let worst = bend(&rig.out);
    assert!(worst < 0.00125, "{worst}");
    assert!(rig.out[182 * 400 + 1400..].iter().all(|s| s[0] == 0.));
}

#[test]
fn a_filter_lets_through_what_its_curve_says() {
    let (middle, ring) = (1000., 4.);
    for (pass, hz) in [Pass::Low, Pass::High, Pass::Band, Pass::Notch]
        .into_iter()
        .flat_map(|pass| [250., 900., 1000., 5000., 15_000.].map(|hz| (pass, hz)))
    {
        let mut rig = Rig::new();
        for tick in 0..120 {
            let beat = match tick {
                0 => {
                    let tone = Voice::Tone { tone: Tone::Sine };
                    let filter = Voice::Filter { pass, from: [1] };
                    let voices = vec![(1, tone, vec![hz]), (2, filter, vec![middle, ring])];
                    start(0, voices, 2)
                }
                _ => turn(tick, &[]),
            };
            rig.beat(beat, late(tick));
        }
        let warp = |hz: f64| (TAU / 2. * hz / f64::from(RATE)).tan();
        let w = warp(hz) / warp(middle);
        let over = match pass {
            Pass::Low => 1.,
            Pass::High => w * w,
            Pass::Band => w / ring,
            Pass::Notch => (1. - w * w).abs(),
        };
        let expected = 0.25 * over / (1. - w * w).hypot(w / ring);
        let power: f64 = rig.out[20_000..44_000]
            .iter()
            .map(|s| f64::from(s[0]).powi(2))
            .sum();
        let level = (power / 12_000.).sqrt();
        assert!(
            (level - expected).abs() < 0.002,
            "{pass:?} {hz}: {level} against {expected}"
        );
    }
}

#[test]
fn a_loop_and_a_new_start_are_exact() {
    let dir = tempfile::tempdir().unwrap();
    let length = 30_100;
    let file = wav(&dir.path().join("count.wav"), RATE, length, count);
    let seconds = length as f64 / f64::from(RATE);
    let mut rig = Rig::new();
    let restart = 400;
    for tick in 0..600_u64 {
        let at = if tick < restart {
            tick as f64 / 120. % seconds
        } else {
            (tick - restart) as f64 / 120.
        };
        let beat = match tick {
            0 => start(0, vec![(1, clip(&file), vec![at])], 1),
            _ => turn(tick, &[(1, 0, at)]),
        };
        rig.beat(beat, late(tick));
    }
    let first = rig.out.iter().position(|s| s[1] != 0.).unwrap();
    let leap = (restart * TICK) as usize;
    for i in 0..leap {
        assert_eq!(rig.out[first + i], count(i % length), "sample {i}");
    }
    for i in 300..20_000 {
        assert_eq!(
            rig.out[first + leap + i],
            count(i),
            "sample {i} of the new start"
        );
    }
}

#[test]
fn a_film_gets_the_sound_that_was_heard() {
    let dir = tempfile::tempdir().unwrap();
    let file = wav(&dir.path().join("tune.wav"), 44_100, 90_000, |i| {
        [sine(500., i) * 0.5, sine(900., i) * 0.5]
    });
    let beats = |tick: u64| {
        let numbers = [
            (1, 0, tick as f64 / 120. * 1.3),
            (2, 0, 800. + 700. * (tick as f64 / 17.).sin()),
        ];
        if tick > 0 {
            return turn(tick, &numbers);
        }
        let filter = Voice::Filter {
            pass: Pass::Low,
            from: [1],
        };
        let echo = Voice::Echo {
            longest: 1.,
            from: [2],
        };
        let mix = Voice::Mix { from: vec![2, 3] };
        start(
            0,
            vec![
                (1, clip(&file), vec![numbers[0].2]),
                (2, filter, vec![numbers[1].2, 2.]),
                (3, echo, vec![0.11, 0.4]),
                (4, mix, vec![0.6, 0.4]),
            ],
            4,
        )
    };
    let mut rig = Rig::new();
    let mut film = Offline::new(RATE, 120);
    for tick in 0..240 {
        rig.beat(
            beats(tick),
            (tick * TICK) as f64 + (late(tick) % 400.) * 0.4,
        );
        film.listen(&beats(tick));
    }
    let sound = film.sound;
    assert_eq!(sound.len() as u64, 239 * TICK);
    let first = |sound: &[Sample]| sound.iter().position(|s| s[0].abs() > 1e-3).unwrap();
    let shift = first(&rig.out) - first(&sound);
    let gap = sound
        .iter()
        .zip(&rig.out[shift..])
        .map(|(a, b)| (a[0] - b[0]).abs());
    let worst = gap.fold(0., f32::max);
    assert!(worst < 1e-4, "{worst}");
}

#[test]
fn a_file_that_skips_its_first_frames_says_so() {
    fn boxed(kind: &[u8; 4], inside: &[u8]) -> Vec<u8> {
        let size = (inside.len() as u32 + 8).to_be_bytes();
        [&size, &kind[..], inside].concat()
    }
    let words = |words: &[i32]| -> Vec<u8> { words.iter().flat_map(|n| n.to_be_bytes()).collect() };
    let about = |kind: &[u8; 4]| boxed(b"hdlr", &[&words(&[0, 0]), &kind[..]].concat());
    let track = |kind: &[u8; 4], list: &[i32]| {
        let times = boxed(b"mdhd", &words(&[0, 0, 0, 44_100, 0]));
        let media = boxed(b"mdia", &[times, about(kind)].concat());
        let edits = boxed(b"edts", &boxed(b"elst", &words(list)));
        boxed(b"trak", &[edits, media].concat())
    };
    let one = 1 << 16;
    let movie = [
        boxed(b"mvhd", &words(&[0, 0, 0, 1000, 0])),
        track(b"vide", &[0, 1, 9000, 0, one]),
        track(b"soun", &[0, 2, 500, -1, one, 2000, 1024, one]),
    ];
    let file = [
        boxed(b"ftyp", b"M4A "),
        boxed(b"mdat", &[0; 99]),
        boxed(b"moov", &movie.concat()),
    ];
    let found = edits(&mut Cursor::new(file.concat())).unwrap();
    assert_eq!(found.length, 2.5);
    assert_eq!(found.skip, 1024. / 44_100. - 0.5);
    assert!(edits(&mut Cursor::new(b"RIFF and so on".to_vec())).is_none());
}

#[test]
fn another_speed_keeps_the_sound_clean() {
    let dir = tempfile::tempdir().unwrap();
    let hz = 1000.;
    let file = wav(&dir.path().join("sine.wav"), 44_100, 200_000, |i| {
        [(TAU * hz * i as f64 / 44_100.).sin() as f32; 2]
    });
    let mut film = Offline::new(RATE, 120);
    for tick in 0..240 {
        let at = tick as f64 / 120.;
        let beat = match tick {
            0 => start(0, vec![(1, clip(&file), vec![at])], 1),
            _ => turn(tick, &[(1, 0, at)]),
        };
        film.listen(&beat);
    }
    let sound = film.sound;
    let error = (1_000..90_000)
        .map(|i| (f64::from(sound[i][0]) - (TAU * hz * i as f64 / f64::from(RATE)).sin()).powi(2))
        .sum::<f64>()
        / 89_000.;
    let noise = 10. * (error / 0.5).log10();
    assert!(noise < -85., "{noise} dB");
}

#[test]
fn a_volume_beyond_all_numbers_is_gone_once_it_is_turned_down() {
    let mut rig = Rig::new();
    for tick in 0..240 {
        let beat = match tick {
            0 => {
                let mut voices = vec![(1, Voice::Tone { tone: Tone::Sine }, vec![330.])];
                for id in 2..8 {
                    voices.push((id, Voice::Mix { from: vec![id - 1] }, vec![1e300]));
                }
                let pass = Pass::Low;
                voices.push((8, Voice::Filter { pass, from: [7] }, vec![4000., 0.7]));
                let echo = Voice::Echo {
                    longest: 0.2,
                    from: [8],
                };
                voices.push((9, echo, vec![0.1, 0.]));
                start(0, voices, 9)
            }
            60 => turn(60, &[2, 3, 4, 5, 6, 7].map(|id| (id, 0, 1.))),
            _ => turn(tick, &[]),
        };
        rig.beat(beat, late(tick));
    }
    assert!(rig.out.iter().flatten().all(|value| value.is_finite()));
    let peak = rig.out[60_000..]
        .iter()
        .fold(0_f32, |p, s| p.max(s[0].abs()));
    assert!((0.24..0.26).contains(&peak), "{peak}");
}

fn overhear(rate: u32, true_rate: f64, seconds: f64, gone: std::ops::Range<f64>) -> Vec<Sample> {
    let (source, mut ear) = super::mic::pair();
    let kernel = super::kernel::Kernel::shared();
    let (mut out, mut sent, mut turn) = (vec![], 0_usize, 0_u32);
    while (out.len() as f64) < seconds * f64::from(RATE) {
        let now = out.len() as f64 / f64::from(RATE);
        turn += 1;
        let late = f64::from(turn * 7919 % 100) / 100. * 0.002;
        while (sent + BLOCK) as f64 / true_rate + late < now {
            let tone = |i: usize| [(TAU * 440. * (sent + i) as f64 / true_rate).sin() as f32; 2];
            if !gone.contains(&now) {
                allocations::forbid(|| source.hear(rate, (0..BLOCK).map(tone)));
            }
            sent += BLOCK;
        }
        let mut block = [[0.; 2]; 128];
        allocations::forbid(|| ear.render(kernel, RATE as f32, &mut block));
        out.extend(block);
    }
    out
}

fn bends(out: &[Sample]) -> f32 {
    let bend = |w: &[Sample]| (w[0][0] - 2. * w[1][0] + w[2][0]).abs();
    out.windows(3).map(bend).fold(0., f32::max)
}

#[test]
fn an_input_with_a_clock_of_its_own_is_heard_without_gaps() {
    for (rate, true_rate, seconds) in [
        (48_000, 48_100., 5.),
        (48_000, 47_900., 5.),
        (44_100, 44_170., 4.),
        (96_000, 95_960., 5.),
    ] {
        let out = overhear(rate, true_rate, seconds, 0.0..0.0);
        let steady = &out[RATE as usize..];
        let calm = (TAU * 440. / f64::from(RATE)).powi(2) as f32;
        assert!(
            bends(steady) < 1.3 * calm,
            "{rate} {true_rate}: {}",
            bends(steady)
        );
        for part in steady.as_chunks::<480>().0 {
            let peak = part.iter().fold(0_f32, |most, s| most.max(s[0]));
            assert!(peak > 0.98, "{rate} {true_rate}: {peak}");
        }
    }
}

#[test]
fn an_input_that_was_gone_for_a_moment_comes_back_softly() {
    let out = overhear(48_000, 48_000., 4., 2.0..2.3);
    assert!(bends(&out[4800..]) < 0.1, "{}", bends(&out[4800..]));
    let at = |seconds: f64| &out[(seconds * f64::from(RATE)) as usize..][..480];
    let peak = |seconds| at(seconds).iter().fold(0_f32, |most, s| most.max(s[0]));
    assert!(peak(2.2) < 1e-3 && peak(1.9) > 0.98 && peak(2.4) > 0.98);
}

#[test]
fn an_echo_repeats_a_sound_ever_quieter() {
    let dir = tempfile::tempdir().unwrap();
    let click = |i| [f32::from(u8::from(i == 1000)); 2];
    let file = wav(&dir.path().join("click.wav"), RATE, 2000, click);
    let mut rig = Rig::new();
    for tick in 0..120 {
        let at = tick as f64 / 120.;
        let echo = Voice::Echo {
            longest: 1.,
            from: [1],
        };
        let beat = match tick {
            0 => start(
                0,
                vec![(1, clip(&file), vec![at]), (2, echo, vec![0.1, 0.5])],
                2,
            ),
            _ => turn(tick, &[(1, 0, at)]),
        };
        rig.beat(beat, late(tick));
    }
    let heard = rig.out.iter().enumerate();
    let clicks: Vec<_> = heard.filter(|(_, s)| s[0].abs() > 0.05).collect();
    let first = clicks[0].0;
    let found: Vec<_> = clicks.iter().map(|(i, s)| (i - first, s[0])).collect();
    assert_eq!(
        found,
        [
            (0, 1.),
            (4800, 0.5),
            (9600, 0.25),
            (14_400, 0.125),
            (19_200, 0.0625)
        ]
    );
}

#[test]
fn a_sound_keeps_its_loudness_on_its_way_from_left_to_right() {
    let middle = sides(0.).concat().into_iter().zip([1., 0., 0., 1.]);
    assert!(middle.into_iter().all(|(a, b)| (a - b).abs() < 1e-6));
    for place in -10..=10 {
        let ears = sides(place as f32 / 10.).map(|from| from[0] + from[1]);
        let power = ears[0].powi(2) + ears[1].powi(2);
        assert!((power - 2.).abs() < 1e-5, "{place}: {power}");
        assert!(place == 0 || (place > 0) == (ears[1] > ears[0]), "{place}");
    }
}

#[test]
fn a_room_fades_as_long_as_it_says() {
    let level = |sound: &[Sample]| {
        let power: f64 = sound.iter().map(|s| f64::from(s[0]).powi(2)).sum();
        (power / sound.len() as f64).sqrt()
    };
    for (size, decay) in [(1., 0.3), (12., 1.2), (40., 3.), (3., 1.5)] {
        let mut room = Room::new(RATE as f32, size, decay);
        let mut state = 1_u32;
        let mut noise = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state.cast_signed() as f32 / 2_147_483_648.
        };
        let long = (decay * RATE as f32) as usize;
        let dry: Vec<Sample> = (0..2 * long).map(|_| [noise(), noise()]).collect();
        let mut out = dry.clone();
        out.resize(3 * long, [0.; 2]);
        for block in out.chunks_mut(BLOCK) {
            allocations::forbid(|| room.render(block));
        }
        let wet: Vec<Sample> = (long..2 * long)
            .map(|i| [out[i][0] - dry[i][0]; 2])
            .collect();
        let share = level(&wet) / level(&dry);
        assert!((0.35..0.6).contains(&share), "{size} {decay}: {share}");
        let fall = 20. * (level(&out[3 * long - long / 10..]) / level(&wet)).log10();
        assert!((-67. ..-60.).contains(&fall), "{size} {decay}: {fall}");
    }
}

#[test]
fn walls_move_without_a_click() {
    let mut room = Room::new(RATE as f32, 5., 1.);
    let mut out: Vec<Sample> = (0..200_000).map(|i| [sine(110., i); 2]).collect();
    for (i, block) in out.chunks_mut(TICK as usize).enumerate() {
        if (100..200).contains(&i) {
            room.turn(0, 5. + (i - 100) as f32 * 0.4, TICK as u32);
        }
        if i == 300 {
            room.turn(0, 2., TICK as u32);
        }
        room.render(block);
    }
    let rough = |sound: &[Sample]| bend(sound) / sound.iter().fold(0., |p, s| s[0].abs().max(p));
    let steady = rough(&out[20_000..40_000]);
    for (i, part) in out[40_000..].chunks(4000).enumerate() {
        assert!(rough(part) < 2. * steady, "{i}: {} {steady}", rough(part));
    }
}
