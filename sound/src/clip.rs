use super::{Sample, kernel::WIDEST, matroska::Matroska, mixer::LOUDEST, opus::Opus, warm::Grip};
use film_length::{edits, picture_seconds, readable, reason};
use gemma_shared::Stamp;
use std::{
    collections::HashMap,
    fs::File,
    io::{Cursor, Seek},
    ops::{Deref, RangeInclusive},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, Weak},
    thread,
};
use symphonia::core::{
    codecs::audio::{AudioCodecParameters, AudioDecoder, well_known::CODEC_ID_OPUS},
    errors::Error as Fault,
    formats::{FormatReader, SeekMode, SeekTo, TrackType, probe::Hint},
    io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions},
    packet::Packet,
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
const COLUMNS: usize = 512;
const STRANGE: &str = "This file is not a sound that Gemma can read. Use a WAV, FLAC or MP3";

pub struct Chunk {
    pub index: u32,
    frames: Box<[Sample]>,
    grip: Mutex<Weak<Grip>>,
}

pub struct Held {
    chunk: Arc<Chunk>,
    _grip: Arc<Grip>,
}

impl Deref for Held {
    type Target = Chunk;

    fn deref(&self) -> &Chunk {
        &self.chunk
    }
}

impl Chunk {
    pub fn hold(self: Arc<Self>) -> Held {
        let mut known = lock(&self.grip);
        let grip = known
            .upgrade()
            .unwrap_or_else(|| Arc::new(Grip::new(&self.frames)));
        *known = Arc::downgrade(&grip);
        drop(known);
        Held {
            chunk: self,
            _grip: grip,
        }
    }

    pub fn around(&self, frame: i64, reach: usize) -> &[Sample] {
        let at = (frame - i64::from(self.index) * CHUNK as i64) as usize + APRON;
        &self.frames[at + 1 - reach..at + 1 + reach]
    }

    pub fn frame(&self, frame: i64) -> Sample {
        self.frames[(frame - i64::from(self.index) * CHUNK as i64) as usize + APRON]
    }
}

enum Decoder {
    Usual(Box<dyn AudioDecoder>),
    Opus(Opus),
}

impl Decoder {
    fn new(params: &AudioCodecParameters) -> Option<Self> {
        if params.codec == CODEC_ID_OPUS {
            return Opus::new(params).map(Self::Opus);
        }
        symphonia::default::get_codecs()
            .make_audio_decoder(params, &Default::default())
            .ok()
            .map(Self::Usual)
    }

    fn reset(&mut self) {
        match self {
            Self::Usual(decoder) => decoder.reset(),
            Self::Opus(opus) => opus.reset(),
        }
    }

    fn decode(&mut self, packet: &Packet, out: &mut Vec<f32>) -> Option<usize> {
        match self {
            Self::Usual(decoder) => {
                let sound = decoder.decode(packet).ok()?;
                sound.copy_to_vec_interleaved(out);
                Some(sound.spec().channels().count().max(1))
            }
            Self::Opus(opus) => opus.decode(packet, out).then_some(2),
        }
    }
}

struct Reader {
    format: Box<dyn FormatReader>,
    decoder: Decoder,
    track: u32,
    frames_per_unit: f64,
    seconds_per_frame: f64,
    matroska: Option<Matroska>,
    skip: i64,
    start: i64,
    frames: Vec<Sample>,
    loose: bool,
    ended: bool,
    broken: u32,
    scratch: Vec<f32>,
}

fn probe(
    source: Box<dyn MediaSource>,
    extension: Option<&str>,
) -> Result<Box<dyn FormatReader>, String> {
    let mut hint = Hint::new();
    if let Some(extension) = extension {
        hint.with_extension(extension);
    }
    let options = MediaSourceStreamOptions {
        buffer_len: 1 << 18,
    };
    let stream = MediaSourceStream::new(source, options);
    symphonia::default::get_probe()
        .probe(&hint, stream, Default::default(), Default::default())
        .map_err(|_| STRANGE.to_owned())
}

impl Reader {
    fn open(path: &Path) -> Result<(Self, u32, Option<u64>), String> {
        let mut file = File::open(path).map_err(|e| reason(&e))?;
        let edits = edits(&mut file);
        file.rewind().map_err(|e| e.to_string())?;
        let extension = path.extension().and_then(|e| e.to_str());
        let matroska = Matroska::new(path);
        let (mut reader, rate, mut length) = Self::from(Box::new(file), extension)?;
        reader.matroska = matroska;
        if let Some(edits) = edits {
            reader.skip += (edits.skip * f64::from(rate)).round() as i64;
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
        let format = probe(source, extension)?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or("This file has no sound")?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|params| params.audio())
            .ok_or(STRANGE)?;
        let rate = params.sample_rate.ok_or(STRANGE)?;
        let packet = params.max_frames_per_packet.unwrap_or(0);
        if !RATES.contains(&rate) || packet > LONGEST {
            return Err(STRANGE.into());
        }
        let decoder = Decoder::new(params).ok_or(STRANGE)?;
        let unit = track.time_base.map_or(1. / f64::from(rate), |base| {
            f64::from(base.numer.get()) / f64::from(base.denom.get())
        });
        let delay = track.delay.filter(|_| params.codec == CODEC_ID_OPUS);
        let skip = delay.unwrap_or(0);
        let length = track.num_frames.map(|n| n.saturating_sub(skip.into()));
        let track = track.id;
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
            seconds_per_frame: 1. / f64::from(rate),
            matroska: None,
            skip: skip.into(),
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
        let near = (frame - RUN_UP).max(0) as f64;
        if let Some(matroska) = &self.matroska {
            let source = matroska.from(near * self.seconds_per_frame);
            let format = source.and_then(|source| probe(Box::new(source), Some("mkv")).ok());
            self.ended = format.is_none();
            if let Some(format) = format {
                self.format = format;
            }
        } else {
            let to = SeekTo::Timestamp {
                ts: Timestamp::new((near / self.frames_per_unit) as i64),
                track_id: self.track,
            };
            self.ended = self.format.seek(SeekMode::Accurate, to).is_err();
        }
        self.decoder.reset();
        self.frames.clear();
        self.loose = true;
    }

    fn advance(&mut self) {
        let read = catch_unwind(AssertUnwindSafe(|| self.take_packet()));
        self.ended |= read.is_err();
    }

    fn take_packet(&mut self) {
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
        let decoded = self.decoder.decode(&packet, &mut self.scratch);
        let channels = decoded.unwrap_or(1);
        if decoded.is_some() {
            for value in &mut self.scratch {
                *value = if value.abs() <= LOUDEST { *value } else { 0. };
            }
        } else {
            let missing = (packet.dur.get() as f64 * self.frames_per_unit).round();
            self.scratch.clear();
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

pub struct Survey {
    reader: Reader,
    frames: u64,
    peaks: Vec<f32>,
}

impl Survey {
    pub fn new(path: &Path, frames: u64) -> Result<Self, String> {
        Ok(Self {
            reader: Reader::open(path)?.0,
            frames: frames.max(1),
            peaks: vec![0.; COLUMNS],
        })
    }

    pub fn step(&mut self) -> bool {
        self.reader.advance();
        for [left, right] in self.reader.frames.drain(..) {
            let place = self.reader.start as i128 * COLUMNS as i128 / i128::from(self.frames);
            let peak = usize::try_from(place).ok();
            if let Some(peak) = peak.and_then(|place| self.peaks.get_mut(place)) {
                *peak = peak.max(left.abs()).max(right.abs());
            }
            self.reader.start += 1;
        }
        self.reader.ended || self.reader.start >= self.frames as i64
    }

    pub fn shape(&self) -> Vec<f32> {
        let peaks = self.peaks.iter();
        peaks.map(|p| (p.min(1.) * 1000.).round() / 1000.).collect()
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
    pub seconds: f64,
    reader: Mutex<Reader>,
    shelf: Mutex<Shelf>,
}

pub type Opened = Result<Arc<Recording>, String>;
type Version = (PathBuf, Option<Stamp>);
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
    pub fn open(path: &Path) -> Opened {
        static OPEN: LazyLock<Mutex<HashMap<Version, Weak<Recording>>>> =
            LazyLock::new(Mutex::default);
        readable(path)?;
        let stamp = (path.to_owned(), Stamp::of(path));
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
        let picture = picture_seconds(path);
        let recording = Arc::new(Self {
            rate,
            frames: picture.map_or(frames, |seconds| (seconds * f64::from(rate)).round() as u64),
            seconds: picture.unwrap_or(frames as f64 / f64::from(rate)),
            reader: Mutex::new(reader),
            shelf: Mutex::default(),
        });
        recording.read(0);
        let mut open = lock(&OPEN);
        open.retain(|_, recording| recording.strong_count() > 0);
        open.insert(stamp, Arc::downgrade(&recording));
        Ok(recording)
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
        let chunk = Arc::new(Chunk {
            index,
            frames,
            grip: Mutex::default(),
        });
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
