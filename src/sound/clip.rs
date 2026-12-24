use super::{Sample, edits::edits, kernel::WIDEST, mixer::LOUDEST};
use std::{
    collections::HashMap,
    fs::File,
    io::{Cursor, Seek},
    ops::RangeInclusive,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, Weak},
    thread,
    time::SystemTime,
};
use symphonia::core::{
    codecs::audio::AudioDecoder,
    errors::Error as Fault,
    formats::{FormatReader, SeekMode, SeekTo, TrackType, probe::Hint},
    io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions},
    units::Timestamp,
};

pub const CHUNK: usize = 1 << 14;
pub const APRON: usize = WIDEST;
const KEPT: usize = 48;
const RUN_UP: i64 = 8192;
const NEAR: i64 = 1 << 17;
const READERS: usize = 2;
const TRIES: u32 = 64;
const RATES: RangeInclusive<u32> = 1_000..=1_536_000;
const LONGEST: u64 = 1 << 20;

pub struct Chunk {
    pub index: u32,
    frames: Box<[Sample]>,
}

impl Chunk {
    pub fn around(&self, frame: i64, reach: usize) -> &[Sample] {
        let at = (frame - i64::from(self.index) * CHUNK as i64) as usize + APRON;
        &self.frames[at + 1 - reach..at + 1 + reach]
    }

    pub fn frame(&self, frame: i64) -> Sample {
        self.frames[(frame - i64::from(self.index) * CHUNK as i64) as usize + APRON]
    }
}

struct Reader {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    frames_per_unit: f64,
    skip: i64,
    start: i64,
    frames: Vec<Sample>,
    loose: bool,
    ended: bool,
    broken: u32,
    scratch: Vec<f32>,
}

impl Reader {
    fn open(path: &Path) -> Result<(Self, u32, Option<u64>), String> {
        let mut file = File::open(path).map_err(|e| e.to_string())?;
        let edits = edits(&mut file);
        file.rewind().map_err(|e| e.to_string())?;
        let extension = path.extension().and_then(|e| e.to_str());
        let (mut reader, rate, mut length) = Self::from(Box::new(file), extension)?;
        if let Some(edits) = edits {
            reader.skip = (edits.skip * f64::from(rate)).round() as i64;
            length = length.map(|frames| frames.saturating_add_signed(-reader.skip));
            let listed = (edits.length * f64::from(rate)).round() as u64;
            if listed > 0 {
                length = Some(length.map_or(listed, |frames| frames.min(listed)));
            }
        }
        Ok((reader, rate, length))
    }

    fn from(
        source: Box<dyn MediaSource>,
        extension: Option<&str>,
    ) -> Result<(Self, u32, Option<u64>), String> {
        let mut hint = Hint::new();
        if let Some(extension) = extension {
            hint.with_extension(extension);
        }
        let options = MediaSourceStreamOptions {
            buffer_len: 1 << 18,
        };
        let stream = MediaSourceStream::new(source, options);
        let format = symphonia::default::get_probe()
            .probe(&hint, stream, Default::default(), Default::default())
            .map_err(|_| "Not a sound file that can be read".to_owned())?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or("The file has no sound")?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|params| params.audio())
            .ok_or("The file has no sound that can be read")?;
        let rate = params.sample_rate.ok_or("The file has no sample rate")?;
        let packet = params.max_frames_per_packet.unwrap_or(0);
        if !RATES.contains(&rate) || packet > LONGEST {
            return Err("Not a sound file that can be read".into());
        }
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &Default::default())
            .map_err(|_| "The file uses a sound format that cannot be read".to_owned())?;
        let unit = track.time_base.map_or(1. / f64::from(rate), |base| {
            f64::from(base.numer.get()) / f64::from(base.denom.get())
        });
        let (track, length) = (track.id, track.num_frames);
        let about = format.media_info();
        let length = length.or_else(|| {
            let (base, lasts) = (about.time_base?, about.duration?);
            let seconds =
                lasts.get() as f64 * f64::from(base.numer.get()) / f64::from(base.denom.get());
            Some((seconds * f64::from(rate)).round() as u64)
        });
        let reader = Self {
            format,
            decoder,
            track,
            frames_per_unit: unit * f64::from(rate),
            skip: 0,
            start: 0,
            frames: vec![],
            loose: true,
            ended: false,
            broken: 0,
            scratch: vec![],
        };
        Ok((reader, rate, length))
    }

    fn end(&self) -> i64 {
        self.start + self.frames.len() as i64
    }

    fn seek(&mut self, frame: i64) {
        let frame = frame + self.skip;
        let ts = |frame: i64| Timestamp::new((frame.max(0) as f64 / self.frames_per_unit) as i64);
        let track_id = self.track;
        let to = |ts| SeekTo::Timestamp { ts, track_id };
        let mut reached = self.format.seek(SeekMode::Accurate, to(ts(frame - RUN_UP)));
        if reached.as_ref().is_ok_and(|at| at.actual_ts > ts(frame)) {
            reached = self.format.seek(SeekMode::Accurate, to(ts(0)));
        }
        self.ended = reached.is_err();
        self.decoder.reset();
        self.frames.clear();
        self.loose = true;
    }

    fn advance(&mut self) {
        let packet = match self.format.next_packet() {
            Ok(Some(packet)) => packet,
            Err(Fault::DecodeError(_)) if self.broken < TRIES => {
                self.broken += 1;
                return;
            }
            _ => {
                self.ended = true;
                return;
            }
        };
        self.broken = 0;
        if packet.track_id != self.track {
            return;
        }
        let units = packet.pts.get() + packet.trim_start.get() as i64;
        let at = (units as f64 * self.frames_per_unit).round() as i64 - self.skip;
        self.scratch.clear();
        let mut channels = 1;
        if let Ok(sound) = self.decoder.decode(&packet) {
            channels = sound.spec().channels().count().max(1);
            sound.copy_to_vec_interleaved(&mut self.scratch);
            for value in &mut self.scratch {
                *value = if value.abs() <= LOUDEST { *value } else { 0. };
            }
        } else {
            let missing = (packet.dur.get() as f64 * self.frames_per_unit).round();
            self.scratch.resize((missing as usize).min(CHUNK), 0.);
        }
        if self.loose && !self.scratch.is_empty() {
            self.start = at;
            self.loose = false;
        }
        self.frames.extend(
            self.scratch
                .chunks_exact(channels)
                .map(|frame| match frame {
                    [both] => [*both; 2],
                    [left, right, ..] => [*left, *right],
                    [] => [0.; 2],
                }),
        );
    }

    fn window(&mut self, from: i64, to: i64) -> Box<[Sample]> {
        let first = from.max(0);
        let fresh = self.frames.is_empty() && self.loose && first < NEAR && !self.ended;
        if !fresh && (first < self.start || self.loose || first > self.end() + NEAR) {
            self.seek(first);
        }
        while !self.ended && (self.loose || self.end() < to) {
            self.advance();
            if self.start < first - 4 * CHUNK as i64 {
                let old = (first - self.start).min(self.frames.len() as i64);
                self.frames.drain(..old as usize);
                self.start += old;
            }
        }
        let frames = (from..to)
            .map(|i| {
                let at = usize::try_from(i - self.start).ok();
                at.and_then(|at| self.frames.get(at)).copied()
            })
            .map(Option::unwrap_or_default)
            .collect();
        let past = (to - self.start - 4 * APRON as i64).clamp(0, self.frames.len() as i64);
        self.frames.drain(..past as usize);
        self.start += past;
        frames
    }

    fn measure(&mut self) -> u64 {
        while !self.ended {
            self.advance();
            let old = self.frames.len();
            self.start += old as i64;
            self.frames.clear();
        }
        self.start.max(0) as u64
    }
}

pub fn decode(bytes: &'static [u8]) -> Result<Arc<[Sample]>, String> {
    let (mut reader, ..) = Reader::from(Box::new(Cursor::new(bytes)), None)?;
    while !reader.ended {
        reader.advance();
    }
    Ok(reader.frames.into())
}

#[derive(Default)]
struct Shelf {
    chunks: HashMap<u32, (Arc<Chunk>, u64)>,
    asked: Vec<u32>,
    turn: u64,
}

pub struct Recording {
    pub rate: u32,
    pub frames: u64,
    reader: Mutex<Reader>,
    shelf: Mutex<Shelf>,
}

type Stamp = (PathBuf, Option<SystemTime>, u64);
type Job = (Weak<Recording>, u32);

struct Readers {
    jobs: Mutex<Vec<Job>>,
    bell: Condvar,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn readers() -> &'static Readers {
    static READING: LazyLock<Readers> = LazyLock::new(|| {
        for _ in 0..READERS {
            let _ = thread::Builder::new().name("gemma-clips".into()).spawn(|| {
                loop {
                    let mut jobs = lock(&readers().jobs);
                    while jobs.is_empty() {
                        jobs = readers()
                            .bell
                            .wait(jobs)
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                    }
                    let (recording, index) = jobs.remove(0);
                    drop(jobs);
                    if let Some(recording) = recording.upgrade() {
                        recording.read(index);
                    }
                }
            });
        }
        Readers {
            jobs: Mutex::default(),
            bell: Condvar::new(),
        }
    });
    &READING
}

impl Recording {
    pub fn open(path: &Path) -> Result<Arc<Self>, String> {
        static OPEN: LazyLock<Mutex<HashMap<Stamp, Weak<Recording>>>> =
            LazyLock::new(Mutex::default);
        let about = path.metadata().map_err(|e| e.to_string())?;
        let stamp = (path.to_owned(), about.modified().ok(), about.len());
        if let Some(known) = lock(&OPEN).get(&stamp).and_then(Weak::upgrade) {
            return Ok(known);
        }
        let (mut reader, rate, length) = Reader::open(path)?;
        let frames = match length {
            Some(frames) if frames > 0 => frames,
            _ => {
                let frames = reader.measure();
                reader = Reader::open(path)?.0;
                frames
            }
        };
        let recording = Arc::new(Self {
            rate,
            frames,
            reader: Mutex::new(reader),
            shelf: Mutex::default(),
        });
        recording.read(0);
        let mut open = lock(&OPEN);
        open.retain(|_, recording| recording.strong_count() > 0);
        open.insert(stamp, Arc::downgrade(&recording));
        Ok(recording)
    }

    pub fn seconds(&self) -> f64 {
        self.frames as f64 / f64::from(self.rate)
    }

    pub fn last(&self) -> u32 {
        (self.frames.saturating_sub(1) / CHUNK as u64) as u32
    }

    pub fn ready(&self, index: u32) -> Option<Arc<Chunk>> {
        let shelf = &mut *lock(&self.shelf);
        shelf.turn += 1;
        let (chunk, used) = shelf.chunks.get_mut(&index)?;
        *used = shelf.turn;
        Some(chunk.clone())
    }

    pub fn ask(self: &Arc<Self>, index: u32) {
        let shelf = &mut *lock(&self.shelf);
        if shelf.chunks.contains_key(&index) || shelf.asked.contains(&index) {
            return;
        }
        shelf.asked.push(index);
        let readers = readers();
        lock(&readers.jobs).push((Arc::downgrade(self), index));
        readers.bell.notify_one();
    }

    pub fn read(&self, index: u32) -> Arc<Chunk> {
        let mut reader = lock(&self.reader);
        if let Some(chunk) = self.ready(index) {
            return chunk;
        }
        let from = i64::from(index) * CHUNK as i64;
        let frames = reader.window(from - APRON as i64, from + (CHUNK + APRON) as i64);
        drop(reader);
        let chunk = Arc::new(Chunk { index, frames });
        let shelf = &mut *lock(&self.shelf);
        shelf.asked.retain(|asked| *asked != index);
        shelf.turn += 1;
        shelf.chunks.insert(index, (chunk.clone(), shelf.turn));
        while shelf.chunks.len() > KEPT {
            let idle = shelf
                .chunks
                .iter()
                .filter(|(index, (chunk, _))| **index > 0 && Arc::strong_count(chunk) == 1);
            let Some(oldest) = idle.min_by_key(|(_, (_, used))| *used).map(|(i, _)| *i) else {
                break;
            };
            shelf.chunks.remove(&oldest);
        }
        chunk
    }
}
