#[cfg(feature = "opus")]
use super::opus::Opus;
#[cfg(not(target_family = "wasm"))]
use super::stream::Stream;
use super::{LOUDEST, Sample};
#[cfg(target_family = "wasm")]
mod web;
use film_length::reason;
#[cfg(not(target_family = "wasm"))]
use film_length::{edits, picture, sound_timing};
#[cfg(not(target_family = "wasm"))]
use gemma_shared::Stamp;
use std::{
    collections::{HashMap, VecDeque},
    io::{Cursor, Read, Seek, SeekFrom},
    ops::RangeInclusive,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex, MutexGuard, OnceLock},
    time::{Duration, Instant},
};
#[cfg(not(target_family = "wasm"))]
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::{LazyLock, Weak},
};
use symphonia::core::{
    codecs::audio::{
        AudioCodecId, AudioCodecParameters, AudioDecoder,
        well_known::{CODEC_ID_AAC, CODEC_ID_MP3, CODEC_ID_OPUS, CODEC_ID_VORBIS},
    },
    errors::Error as Fault,
    formats::{
        FormatReader, SeekMode, SeekTo, TrackType,
        probe::Hint,
        well_known::{
            FORMAT_ID_ADTS, FORMAT_ID_AIFF, FORMAT_ID_CAF, FORMAT_ID_FLAC, FORMAT_ID_ISOMP4,
            FORMAT_ID_MKV, FORMAT_ID_MP3, FORMAT_ID_OGG, FORMAT_ID_WAVE,
        },
    },
    io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions, ReadBytes, ReadOnlySource},
    packet::Packet,
    units::Timestamp,
};
#[cfg(target_family = "wasm")]
use web::Version;

pub const CHUNK: usize = 1 << 14;
pub const APRON: usize = 64;
const KEPT: usize = if cfg!(target_family = "wasm") { 1 } else { 48 };
const NEAR: i64 = 1 << 17;
const BROKEN: &str = "Gemma could not read the sound";
const SHORT: &str = "The sound ends sooner than the file says";
const DAMAGED: &str = "The sound file is damaged";
const DIFFERENT: &str = "The rest of the sound uses a different codec or sample rate";
#[cfg(not(target_family = "wasm"))]
const CHANGED: &str = "The sound file changed";
const RATES: RangeInclusive<u32> = 1_000..=1_536_000;
const LONGEST: u64 = 1 << 20;
const COLUMNS: usize = 512;
const STRANGE: &str = "This file is not a sound that Gemma can read. Use a WAV, FLAC or MP3";

type Chunk = Arc<[Sample]>;

enum Decoder {
    Usual(Box<dyn AudioDecoder>),
    #[cfg(feature = "opus")]
    Opus(Opus),
}

impl Decoder {
    fn new(params: &AudioCodecParameters) -> Option<Self> {
        #[cfg(feature = "opus")]
        if params.codec == CODEC_ID_OPUS {
            return Opus::new(params).map(Self::Opus);
        }
        symphonia::default::get_codecs()
            .make_audio_decoder(params, &Default::default())
            .ok()
            .map(Self::Usual)
    }

    fn decode(&mut self, packet: &Packet, out: &mut Vec<f32>) -> Option<usize> {
        match self {
            Self::Usual(decoder) => {
                let sound = decoder.decode(packet).ok()?;
                sound.copy_to_vec_interleaved(out);
                Some(sound.spec().channels().count().max(1))
            }
            #[cfg(feature = "opus")]
            Self::Opus(opus) => opus.decode(packet, out).then_some(2),
        }
    }
}

#[cfg(not(target_family = "wasm"))]
#[derive(Clone, Eq, Hash, PartialEq)]
struct Version {
    path: PathBuf,
    stamp: Stamp,
}

#[cfg(not(target_family = "wasm"))]
impl Version {
    fn extension(&self) -> Option<&str> {
        self.path.extension().and_then(|e| e.to_str())
    }

    fn check(&self) -> Result<(), String> {
        if Stamp::of(&self.path).as_ref() != Some(&self.stamp) {
            return Err(CHANGED.into());
        }
        Ok(())
    }

    fn file(&self) -> Result<File, String> {
        self.check()?;
        let mut options = File::options();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(libc::O_NONBLOCK);
        }
        let file = options.open(&self.path).map_err(|e| reason(&e))?;
        if !file.metadata().is_ok_and(|info| info.is_file())
            || Stamp::opened(&file).ok().as_ref() != Some(&self.stamp)
        {
            return Err(CHANGED.into());
        }
        Ok(file)
    }
}

struct Point {
    frame: i64,
    place: i64,
}

#[derive(Default)]
struct Index {
    points: Vec<Point>,
    clusters: Vec<(f64, u64)>,
    gaps: HashMap<i64, i64>,
    warning: OnceLock<&'static str>,
    chain: bool,
    linear: bool,
}

impl Index {
    fn reader(&self, version: &Version, start: i64) -> Result<Reader, String> {
        let extension = version.extension();
        let file = version.file()?;
        let source: Box<dyn MediaSource> = if self.linear {
            Box::new(ReadOnlySource::new(file))
        } else {
            Box::new(file)
        };
        let mut reader = Reader::from(source, extension)?;
        reader.position(start);
        Ok(reader)
    }

    #[cfg(not(target_family = "wasm"))]
    fn apply_gaps(&mut self, gaps: Vec<(i64, i64)>, unit: f64) -> i64 {
        let mut points = self.points.iter_mut().peekable();
        let mut ticks = 0;
        let mut shift = 0;
        for (frame, length) in gaps {
            while let Some(point) = points.next_if(|p| p.frame < frame) {
                point.frame += shift;
            }
            let from = frame + shift;
            ticks += length;
            shift = (ticks as f64 * unit).round() as i64;
            self.gaps.insert(from, frame + shift);
        }
        for point in points {
            point.frame += shift;
        }
        shift
    }

    fn before(&self, frame: i64) -> Option<&Point> {
        let next = self.points.partition_point(|point| point.frame <= frame);
        self.points.get(next.checked_sub(1)?)
    }

    fn cluster(&self, version: &Version, target: i64, rate: u32) -> Option<Reader> {
        let point = self.before(target)?;
        let near = point.frame as f64 / f64::from(rate) - 0.2;
        let after = self.clusters.partition_point(|(time, _)| *time <= near);
        let head = version.file().ok()?.take(self.clusters.first()?.1);
        let mut rest = version.file().ok()?;
        rest.seek(SeekFrom::Start(self.clusters[after.saturating_sub(1)].1))
            .ok()?;
        let source = ReadOnlySource::new(head.chain(rest));
        let mut reader = Reader::from(Box::new(source), Some("mkv")).ok()?;
        loop {
            let packet = reader.packet().ok()??;
            if packet.pts.get() < point.place {
                continue;
            }
            if packet.pts.get() != point.place {
                return None;
            }
            reader.position(point.frame);
            reader.decode_packet(&packet).ok()?;
            return Some(reader);
        }
    }
}

#[cfg(not(target_family = "wasm"))]
#[derive(Default)]
struct Timestamps {
    recent: VecDeque<f64>,
    before: Option<(i64, f64)>,
    gaps: Vec<(i64, i64)>,
}

#[cfg(not(target_family = "wasm"))]
impl Timestamps {
    fn mean(&self) -> f64 {
        self.recent.iter().sum::<f64>() / self.recent.len() as f64
    }

    fn add(&mut self, frame: i64, drift: f64) {
        const RUN: usize = 12;
        if self
            .recent
            .back()
            .is_some_and(|last| drift - last > 1.000_001)
        {
            self.finish();
            self.before = Some((frame, self.mean()));
            self.recent.clear();
        }
        if self.recent.len() == RUN {
            self.recent.pop_front();
        }
        self.recent.push_back(drift);
        if self.recent.len() == RUN {
            self.finish();
        }
    }

    fn finish(&mut self) {
        if let Some((frame, before)) = self.before.take() {
            let gap = (self.mean() - before).round() as i64;
            if gap > 0 {
                self.gaps.push((frame, gap));
            }
        }
    }
}

struct Reader {
    format: Box<dyn FormatReader>,
    decoder: Decoder,
    track: u32,
    data: u64,
    start: i64,
    begin: i64,
    base: i64,
    blocks: VecDeque<(i64, Vec<Sample>)>,
    warning: Option<&'static str>,
    chain: bool,
    skip: usize,
    last: usize,
    decoded: i64,
    failed: i64,
    rate: u32,
    codec: AudioCodecId,
    unit: f64,
    scratch: Vec<f32>,
}

impl Reader {
    fn from(source: Box<dyn MediaSource>, extension: Option<&str>) -> Result<Self, String> {
        let mut hint = Hint::new();
        if let Some(extension) = extension {
            hint.with_extension(extension);
        }
        let probe = |source| {
            let options = MediaSourceStreamOptions {
                buffer_len: 1 << 18,
            };
            let stream = MediaSourceStream::new(source, options);
            symphonia::default::get_probe()
                .probe(&hint, stream, Default::default(), Default::default())
                .map_err(|_| STRANGE.to_owned())
        };
        let size = source.byte_len();
        let mut warning = None;
        let mut data = 0;
        let mut format = probe(source)?;
        let kind = format.format_info().format;
        if size.is_some() && matches!(kind, FORMAT_ID_MP3 | FORMAT_ID_ADTS) {
            let mut stream = format.into_inner();
            data = stream.pos();
            stream.rewind().map_err(|e| reason(&e))?;
            format = probe(Box::new(ReadOnlySource::new(stream)))?;
        }
        if kind == FORMAT_ID_WAVE
            && let Some(len) = size
        {
            let mut stream = format.into_inner();
            let at = stream.pos();
            let end = at.checked_sub(4).ok_or(STRANGE)?;
            stream.seek(SeekFrom::Start(end)).map_err(|e| reason(&e))?;
            let bytes = stream.read_u32().map_err(|_| STRANGE)?;
            stream.rewind().map_err(|e| reason(&e))?;
            if bytes < u32::MAX && len < at + u64::from(bytes) && at <= 1 << 20 {
                let mut head = vec![0; at as usize];
                Read::read_exact(&mut stream, &mut head).map_err(|e| reason(&e))?;
                head[end as usize..].copy_from_slice(&((len - at) as u32).to_le_bytes());
                format = probe(Box::new(ReadOnlySource::new(
                    Cursor::new(head).chain(stream),
                )))?;
                warning = Some(SHORT);
            } else {
                format = probe(Box::new(stream))?;
            }
        }
        let track = format
            .default_track(TrackType::Audio)
            .ok_or("This file has no sound")?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or(STRANGE)?;
        let rate = params.sample_rate.ok_or(STRANGE)?;
        if !RATES.contains(&rate) || params.max_frames_per_packet.unwrap_or(0) > LONGEST {
            return Err(STRANGE.into());
        }
        let decoder = Decoder::new(params).ok_or(STRANGE)?;
        Ok(Self {
            track: track.id,
            codec: params.codec,
            rate,
            unit: track.time_base.map_or(1., |tb| {
                f64::from(rate) * f64::from(tb.numer.get()) / f64::from(tb.denom.get())
            }),
            format,
            decoder,
            data,
            warning,
            chain: false,
            decoded: 0,
            failed: 0,
            last: 0,
            skip: 0,
            base: 0,
            begin: 0,
            start: 0,
            blocks: VecDeque::new(),
            scratch: vec![],
        })
    }

    #[cfg(not(target_family = "wasm"))]
    fn timing(
        &mut self,
        file: &mut File,
        version: &Version,
        index: &mut Index,
    ) -> Result<(u32, u64), String> {
        let track = self.format.default_track(TrackType::Audio).ok_or(STRANGE)?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or(STRANGE)?;
        let rate = params.sample_rate.ok_or(STRANGE)?;
        let frames = |seconds: f64| (seconds * f64::from(rate)).round() as i64;
        let mut length = track.num_frames.filter(|n| *n > 0);
        let mut padding = 0;
        let mut limit = u64::MAX;
        let kind = self.format.format_info().format;
        let mut origin = 0;
        match kind {
            FORMAT_ID_MKV => {
                let timing = sound_timing(file, self.track).ok_or(STRANGE)?;
                index.clusters = timing.clusters;
                origin = frames(timing.start);
                if params.codec != CODEC_ID_VORBIS {
                    origin -= frames(timing.delay);
                }
                padding = frames(timing.padding) as u64;
                length = None;
            }
            FORMAT_ID_ISOMP4 => {
                if let Some(edits) = edits(file) {
                    origin = -frames(edits.skip);
                    if edits.length > 0. {
                        limit = frames(edits.length) as u64;
                    }
                }
            }
            _ if params.codec == CODEC_ID_OPUS => {
                origin = -i64::from(track.delay.unwrap_or(0));
            }
            _ => {}
        }
        self.position(origin);
        let mut scan = index.linear
            || length.is_none()
            || matches!(kind, FORMAT_ID_MP3 | FORMAT_ID_ADTS | FORMAT_ID_OGG);
        if kind == FORMAT_ID_FLAC
            && let Some(n) = length
        {
            let to = SeekTo::Timestamp {
                ts: Timestamp::new((n - 1) as i64),
                track_id: self.track,
            };
            scan =
                self.format.seek(SeekMode::Accurate, to).is_err()
                    || self.packet().ok().flatten().is_none_or(|p| {
                        p.pts.get().saturating_add_unsigned(p.dur.get()) < n as i64
                    });
            *self = index.reader(version, origin)?;
        }
        let count = if scan {
            let measured = catch_unwind(AssertUnwindSafe(|| self.measure(index, rate, version)))
                .map_err(|_| BROKEN)??
                .saturating_sub(padding);
            *self = index.reader(version, origin)?;
            if !index.chain
                && let Some(expected) = length
            {
                let expected = expected.saturating_add_signed(origin);
                if measured < expected {
                    let _ = index.warning.set(SHORT);
                }
                measured.min(expected)
            } else {
                measured
            }
        } else {
            length.unwrap().saturating_add_signed(origin)
        };
        if let Some(warning) = self.warning {
            let _ = index.warning.set(warning);
        }
        if count == 0 {
            return Err(BROKEN.into());
        }
        Ok((rate, count.min(limit)))
    }

    fn position(&mut self, start: i64) {
        self.start = start;
        self.base = start;
        self.begin = start;
        self.failed = 0;
        self.decoded = 0;
        self.blocks.clear();
    }

    fn seek(&mut self, frame: i64, sound: &Recording) -> Option<()> {
        let kind = self.format.format_info().format;
        let track = self.format.default_track(TrackType::Audio)?;
        let params = track.codec_params.as_ref()?.audio()?;
        let codec = params.codec;
        let run_up = match codec {
            CODEC_ID_OPUS => 4 * i64::from(sound.rate),
            CODEC_ID_MP3 => i64::from(sound.rate),
            CODEC_ID_AAC | CODEC_ID_VORBIS => 8192,
            _ => 0,
        };
        let target = frame - run_up;
        if target <= sound.origin {
            return None;
        }
        match kind {
            FORMAT_ID_ADTS | FORMAT_ID_MP3 => {
                let point = sound.index.before(target)?;
                let mut file = sound.version.file().ok()?;
                file.seek(SeekFrom::Start(point.place as u64)).ok()?;
                *self = Self::from(Box::new(ReadOnlySource::new(file)), None).ok()?;
                self.position(point.frame);
            }
            FORMAT_ID_MKV => {
                *self = sound.index.cluster(&sound.version, target, sound.rate)?;
            }
            _ => {
                if track.time_base.is_some_and(|unit| {
                    unit.numer.get().checked_mul(sound.rate) != Some(unit.denom.get())
                }) {
                    return None;
                }
                let block = if matches!(kind, FORMAT_ID_WAVE | FORMAT_ID_AIFF) {
                    params.frames_per_block.unwrap_or(1) as i64
                } else {
                    1
                };
                let to = SeekTo::Timestamp {
                    ts: Timestamp::new((target - sound.origin) / block),
                    track_id: self.track,
                };
                let at = self.format.seek(SeekMode::Accurate, to).ok()?;
                let start = at
                    .actual_ts
                    .get()
                    .checked_mul(block)?
                    .checked_add(sound.origin)?;
                if start > target || (kind == FORMAT_ID_CAF && target - start > NEAR) {
                    return None;
                }
                self.position(start);
                self.base = sound.origin;
                let track = self.format.default_track(TrackType::Audio)?;
                self.decoder = Decoder::new(track.codec_params.as_ref()?.audio()?)?;
                if codec == CODEC_ID_VORBIS {
                    let packet = self.packet().ok()??;
                    self.decode_packet(&packet).ok()?;
                    self.start += packet.dur.get() as i64;
                }
            }
        }
        Some(())
    }

    fn packet(&mut self) -> Result<Option<Packet>, String> {
        for _ in 0..64 {
            loop {
                match self.format.next_packet() {
                    Ok(Some(packet)) => {
                        #[cfg(not(target_family = "wasm"))]
                        gemma_shared::stir();
                        if packet.track_id == self.track {
                            return Ok(Some(packet));
                        }
                    }
                    Ok(None) => return Ok(None),
                    Err(Fault::ResetRequired)
                        if self.format.format_info().format == FORMAT_ID_OGG =>
                    {
                        let track = self.format.default_track(TrackType::Audio).ok_or(BROKEN)?;
                        let params = track
                            .codec_params
                            .as_ref()
                            .and_then(|p| p.audio())
                            .ok_or(BROKEN)?;
                        self.chain = true;
                        if params.codec != self.codec || params.sample_rate != Some(self.rate) {
                            self.warning = Some(DIFFERENT);
                            return Ok(None);
                        }
                        self.decoder = Decoder::new(params).ok_or(BROKEN)?;
                        self.track = track.id;
                        self.skip = if self.codec == CODEC_ID_OPUS {
                            track.delay.unwrap_or(0) as usize
                        } else {
                            0
                        };
                        self.base = self.start - self.skip as i64;
                    }
                    Err(Fault::DecodeError(_)) => break,
                    Err(Fault::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                        let open_end = self.format.format_info().format == FORMAT_ID_WAVE
                            && self
                                .format
                                .default_track(TrackType::Audio)
                                .is_some_and(|t| t.num_frames.is_none());
                        if !open_end {
                            self.warning = Some(SHORT);
                        }
                        return Ok(None);
                    }
                    Err(_) => return Err(BROKEN.into()),
                }
            }
        }
        Err(BROKEN.into())
    }

    fn place(&mut self, packet: &Packet) {
        if matches!(
            self.format.format_info().format,
            FORMAT_ID_FLAC | FORMAT_ID_ISOMP4 | FORMAT_ID_OGG
        ) {
            let at = (packet.pts.get() as f64 * self.unit).round() as i64;
            let at = at.saturating_add(self.base);
            if at.saturating_sub(self.start) as f64 >= self.unit {
                self.start = at;
            }
        }
    }

    fn advance(&mut self, index: &Index, until: i64) -> Result<bool, String> {
        catch_unwind(AssertUnwindSafe(|| {
            let Some(packet) = self.packet()? else {
                return Ok(false);
            };
            self.place(&packet);
            if let Some(until) = index.gaps.get(&self.start) {
                self.start = *until;
            }
            let from = self.start.max(0);
            let decoded = self.decode_packet(&packet)?;
            let frames = (self.start.min(until) - from).max(0);
            if decoded {
                self.decoded += frames;
            } else {
                self.failed += frames;
                if self.failed > until / 2 {
                    let _ = index.warning.set(DAMAGED);
                }
            }
            Ok(true)
        }))
        .map_err(|_| BROKEN)?
    }

    fn count(&self, packet: &Packet) -> Option<usize> {
        let measured = match self.codec {
            CODEC_ID_OPUS if self.last > 0 && packet.data.iter().all(|b| *b == 0) => {
                return Some(self.last);
            }
            #[cfg(feature = "opus")]
            CODEC_ID_OPUS => {
                ropus::opus::decoder::opus_packet_get_nb_samples(&packet.data, 48000).ok()? as u64
            }
            CODEC_ID_AAC => 1024,
            CODEC_ID_MP3 if self.format.format_info().format == FORMAT_ID_MP3 => packet.dur.get(),
            _ => return None,
        };
        Some(
            measured
                .saturating_sub(packet.trim_start.get())
                .saturating_sub(packet.trim_end.get()) as usize,
        )
    }

    fn decode_packet(&mut self, packet: &Packet) -> Result<bool, String> {
        self.scratch.clear();
        let empty = matches!(self.codec, CODEC_ID_AAC | CODEC_ID_OPUS | CODEC_ID_VORBIS)
            && packet.data.len() > 4
            && packet.data.iter().all(|v| *v == 0);
        let decoded = if empty {
            None
        } else {
            catch_unwind(AssertUnwindSafe(|| {
                self.decoder.decode(packet, &mut self.scratch)
            }))
            .ok()
            .flatten()
        };
        let count = if let Some(channels) = decoded {
            let count = self.scratch.len() / channels;
            if count > self.skip {
                let samples = self
                    .scratch
                    .chunks_exact(channels)
                    .skip(self.skip)
                    .map(|frame| {
                        [frame[0], *frame.get(1).unwrap_or(&frame[0])]
                            .map(|v| if v.abs() <= LOUDEST { v } else { 0. })
                    })
                    .collect();
                self.blocks.push_back((self.start, samples));
            }
            count
        } else {
            if self.codec == CODEC_ID_AAC {
                let params = self
                    .format
                    .default_track(TrackType::Audio)
                    .and_then(|track| track.codec_params.as_ref()?.audio())
                    .ok_or(BROKEN)?;
                self.decoder = Decoder::new(params).ok_or(BROKEN)?;
            }
            self.count(packet).unwrap_or_else(|| {
                if self.format.format_info().format == FORMAT_ID_MKV && self.last > 0 {
                    self.last
                } else {
                    (packet.dur.get() as f64 * self.unit).round() as usize
                }
            })
        };
        self.step(count)?;
        Ok(decoded.is_some())
    }

    fn step(&mut self, count: usize) -> Result<(), String> {
        self.last = count;
        self.start = self
            .start
            .checked_add(count.saturating_sub(self.skip) as i64)
            .ok_or(BROKEN)?;
        self.skip = self.skip.saturating_sub(count);
        Ok(())
    }

    fn drop_before(&mut self, first: i64) {
        while self
            .blocks
            .front()
            .is_some_and(|(at, frames)| *at + frames.len() as i64 <= first)
        {
            self.blocks.pop_front();
        }
        self.begin = self.begin.max(first.min(self.start));
    }

    fn window(&mut self, sound: &Recording, from: i64) -> Result<Box<[Sample]>, String> {
        let mut frames = vec![[0.; 2]; CHUNK + 2 * APRON].into_boxed_slice();
        let first = from.max(0).max(sound.origin);
        let to = (from + frames.len() as i64).min(sound.until);
        if first >= to {
            return Ok(frames);
        }
        let linear = sound.index.linear || sound.index.chain;
        if first < self.begin || (!linear && first > self.start + NEAR) {
            let jump = |reader: &mut Reader| {
                catch_unwind(AssertUnwindSafe(|| reader.seek(first, sound)))
                    .ok()
                    .flatten()
            };
            if linear || jump(self).is_none() {
                *self = sound.index.reader(&sound.version, sound.origin)?;
                if first > sound.origin + NEAR
                    && self.format.format_info().format == FORMAT_ID_CAF
                    && jump(self).is_none()
                {
                    *self = sound.index.reader(&sound.version, sound.origin)?;
                }
            }
        }
        while self.start < to {
            if !self.advance(&sound.index, sound.until)? {
                return Err(SHORT.into());
            }
            self.drop_before(first);
        }
        for (at, block) in &self.blocks {
            let lo = first.max(*at);
            let hi = to.min(*at + block.len() as i64);
            if lo < hi {
                frames[(lo - from) as usize..(hi - from) as usize]
                    .copy_from_slice(&block[(lo - at) as usize..(hi - at) as usize]);
            }
        }
        self.drop_before(to - 2 * APRON as i64);
        Ok(frames)
    }

    #[cfg(not(target_family = "wasm"))]
    fn measure(&mut self, index: &mut Index, rate: u32, version: &Version) -> Result<u64, String> {
        let kind = self.format.format_info().format;
        let mut stream = if matches!(kind, FORMAT_ID_MP3 | FORMAT_ID_ADTS) {
            Some(Stream::new(version.file()?, self.data, kind == FORMAT_ID_ADTS).ok_or(BROKEN)?)
        } else {
            None
        };
        let origin = self.start;
        let mut next = origin + i64::from(rate);
        let mut previous = i64::MIN;
        let mut times = Timestamps::default();
        let mut lost = vec![];
        let mut packet_frames = 0;
        let mut raw = 0;
        while let Some(packet) = self.packet()? {
            self.place(&packet);
            let frame = self.start;
            let place = if let Some(source) = &mut stream {
                packet_frames = if kind == FORMAT_ID_ADTS {
                    1024
                } else {
                    packet.dur.get()
                };
                raw += packet_frames;
                match source.find(&packet.data) {
                    Some((at, skipped)) => {
                        if skipped {
                            lost.push(frame);
                        }
                        at as i64
                    }
                    None => {
                        self.warning = Some(DAMAGED);
                        stream = None;
                        0
                    }
                }
            } else {
                packet.pts.get()
            };
            if let Some(count) = self.count(&packet) {
                self.step(count)?;
            } else if kind == FORMAT_ID_OGG {
                self.step(packet.dur.get() as usize)?;
            } else {
                self.decode_packet(&packet)?;
                self.blocks.clear();
            }
            if kind == FORMAT_ID_MKV && frame < self.start {
                times.add(frame, place as f64 - frame as f64 / self.unit);
            }
            if (stream.is_some() || kind == FORMAT_ID_MKV && place > previous) && frame >= next {
                let frame = if self.codec == CODEC_ID_VORBIS {
                    self.start
                } else {
                    frame
                };
                index.points.push(Point { frame, place });
                next = self.start + i64::from(rate);
            }
            previous = previous.max(place);
        }
        times.finish();
        if !lost.is_empty() && stream.is_some() {
            let track = self.format.default_track(TrackType::Audio).ok_or(BROKEN)?;
            let trim = u64::from(track.delay.unwrap_or(0)) + u64::from(track.padding.unwrap_or(0));
            let total = track
                .num_frames
                .map_or(0, |length| length.saturating_add(trim));
            let mut missing = total.saturating_sub(raw) / packet_frames.max(1);
            let mut left = lost.len() as u64;
            if missing < left {
                self.warning = Some(DAMAGED);
            }
            for at in lost {
                let count = missing.div_ceil(left);
                if count > 0 {
                    times.gaps.push((at, (count * packet_frames) as i64));
                }
                missing -= count;
                left -= 1;
            }
        }
        self.start += index.apply_gaps(times.gaps, self.unit);
        index.chain = self.chain;
        if let Some(warning) = self.warning {
            let _ = index.warning.set(warning);
        }
        Ok(self.start.max(0) as u64)
    }
}

pub struct Survey {
    index: Arc<Index>,
    reader: Option<Reader>,
    frames: u64,
    peaks: Vec<f32>,
    until: i64,
}

impl Survey {
    pub fn scan(&mut self, slice: Duration) -> Result<bool, String> {
        let Some(reader) = &mut self.reader else {
            return Ok(true);
        };
        let start = Instant::now();
        loop {
            if reader.start < self.until && !reader.advance(&self.index, self.until)? {
                return Err(SHORT.into());
            }
            for (mut pos, block) in reader.blocks.drain(..) {
                for [left, right] in block {
                    if (0..self.until).contains(&pos) {
                        let at = pos as u64 * COLUMNS as u64 / self.frames;
                        let peak = &mut self.peaks[at as usize];
                        *peak = peak.max(left.abs()).max(right.abs());
                    }
                    pos += 1;
                }
            }
            if reader.start >= self.until {
                if reader.decoded == 0 {
                    return Err(BROKEN.into());
                }
                if reader.failed > reader.decoded {
                    let _ = self.index.warning.set(DAMAGED);
                }
                self.reader = None;
                return Ok(true);
            }
            if start.elapsed() >= slice {
                return Ok(false);
            }
        }
    }

    pub fn shape(&self) -> Vec<f32> {
        let peaks = self.peaks.iter();
        peaks.map(|p| (p.min(1.) * 1000.).round() / 1000.).collect()
    }
}

pub fn decode(bytes: &'static [u8]) -> Result<Arc<[Sample]>, String> {
    let mut reader = Reader::from(Box::new(Cursor::new(bytes)), None)?;
    let index = Index::default();
    while reader.advance(&index, i64::MAX)? {}
    Ok(reader.blocks.into_iter().flat_map(|(_, v)| v).collect())
}

#[derive(Default)]
struct Shelf {
    chunks: HashMap<u32, (Chunk, u64)>,
    turn: u64,
}

pub struct Recording {
    pub rate: u32,
    pub frames: u64,
    pub seconds: f64,
    version: Version,
    index: Arc<Index>,
    origin: i64,
    until: i64,
    reader: Mutex<Option<Reader>>,
    shelf: Mutex<Shelf>,
}

pub type Opened = Result<Arc<Recording>, String>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Recording {
    #[cfg(not(target_family = "wasm"))]
    pub fn open(path: &Path) -> Opened {
        static OPEN: LazyLock<Mutex<HashMap<Version, Weak<Recording>>>> =
            LazyLock::new(Mutex::default);
        if !path.metadata().map_err(|e| reason(&e))?.is_file() {
            return Err("This is not a file".into());
        }
        let version = Version {
            path: path.to_owned(),
            stamp: Stamp::of(path).ok_or(CHANGED)?,
        };
        if let Some(known) = lock(&OPEN).get(&version).and_then(Weak::upgrade) {
            return Ok(known);
        }
        let recording = Self::load(&version, false)
            .or_else(|error| Self::load(&version, true).map_err(|_| error))?;
        let mut open = lock(&OPEN);
        open.retain(|_, recording| recording.strong_count() > 0);
        open.insert(version, Arc::downgrade(&recording));
        Ok(recording)
    }

    #[cfg(not(target_family = "wasm"))]
    fn load(version: &Version, linear: bool) -> Opened {
        let mut index = Index {
            linear,
            ..Index::default()
        };
        let mut reader = index.reader(version, 0)?;
        if linear
            && !matches!(
                reader.format.format_info().format,
                FORMAT_ID_ISOMP4 | FORMAT_ID_MKV
            )
        {
            return Err(STRANGE.into());
        }
        let mut file = version.file()?;
        let picture = picture(&mut file);
        let (rate, frames) = reader.timing(&mut file, version, &mut index)?;
        let origin = reader.start;
        let length = picture.map_or(frames, |seconds| (seconds * f64::from(rate)).round() as u64);
        if length.div_ceil(CHUNK as u64) > u64::from(u32::MAX) {
            return Err("This sound is too long".into());
        }
        let until = length.min(frames) as i64;
        while reader.decoded == 0 {
            if reader.start >= until || !reader.advance(&index, until)? {
                return Err(BROKEN.into());
            }
            reader.drop_before(0);
        }
        let recording = Arc::new(Self {
            rate,
            frames: length,
            seconds: picture.unwrap_or(frames as f64 / f64::from(rate)),
            version: version.clone(),
            index: Arc::new(index),
            origin,
            until,
            reader: Mutex::new(Some(reader)),
            shelf: Mutex::default(),
        });
        recording.read(0)?;
        recording.check()?;
        Ok(recording)
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn page(&self) -> serde_json::Value {
        use symphonia::core::codecs::audio::well_known::CODEC_ID_ALAC;
        let kind = lock(&self.reader)
            .as_ref()
            .map(|r| (r.format.format_info().format, r.codec));
        let decoder = match kind {
            Some((FORMAT_ID_MP3, _)) => "mp3",
            Some((FORMAT_ID_FLAC, _)) => "flac",
            Some((FORMAT_ID_WAVE, CODEC_ID_MP3)) => "all",
            Some((FORMAT_ID_WAVE, _)) => "wav",
            Some((FORMAT_ID_ADTS | FORMAT_ID_ISOMP4, CODEC_ID_AAC | CODEC_ID_ALAC)) => "mp4",
            Some((FORMAT_ID_OGG, CODEC_ID_OPUS)) => "opus",
            Some((FORMAT_ID_OGG, CODEC_ID_VORBIS)) => "vorbis",
            _ => "all",
        };
        let index = &self.index;
        let points: Vec<_> = index.points.iter().map(|p| (p.frame, p.place)).collect();
        let mut gaps: Vec<_> = index.gaps.iter().collect();
        gaps.sort_unstable();
        serde_json::json!({
            "decoder":decoder, "rate":self.rate, "frames":self.frames, "seconds":self.seconds,
            "warning":self.warning(), "origin":self.origin, "until":self.until,
            "linear":index.linear, "chain":index.chain, "points":points, "clusters":index.clusters, "gaps":gaps
        })
    }

    pub fn last(&self) -> u32 {
        (self.frames.saturating_sub(1) / CHUNK as u64) as u32
    }

    pub fn warning(&self) -> Option<&'static str> {
        self.index.warning.get().copied()
    }

    pub fn check(&self) -> Result<(), String> {
        self.version.check()
    }

    pub fn survey(&self) -> Result<Survey, String> {
        let reader = self.index.reader(&self.version, self.origin)?;
        self.check()?;
        Ok(Survey {
            reader: Some(reader),
            index: self.index.clone(),
            frames: self.frames,
            until: self.until,
            peaks: vec![0.; COLUMNS],
        })
    }

    pub fn window(&self, index: u32, bytes: &mut Vec<u8>) -> Result<(), String> {
        bytes.clear();
        if u64::from(index) * CHUNK as u64 >= self.frames {
            return Err("This window is outside the sound".into());
        }
        let chunk = self.read(index)?;
        self.check()?;
        bytes.reserve(size_of_val(&*chunk));
        for value in chunk.as_flattened() {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        Ok(())
    }

    fn ready(&self, index: u32) -> Option<Chunk> {
        let shelf = &mut *lock(&self.shelf);
        shelf.turn += 1;
        let (chunk, used) = shelf.chunks.get_mut(&index)?;
        *used = shelf.turn;
        Some(chunk.clone())
    }

    fn read(&self, index: u32) -> Result<Chunk, String> {
        let mut reader = lock(&self.reader);
        if let Some(chunk) = self.ready(index) {
            return Ok(chunk);
        }
        let from = i64::from(index) * CHUNK as i64;
        let mut cursor = match reader.take() {
            Some(cursor) => cursor,
            None => self.index.reader(&self.version, self.origin)?,
        };
        let frames = cursor.window(self, from - APRON as i64)?;
        *reader = Some(cursor);
        drop(reader);
        let chunk = Chunk::from(frames);
        let shelf = &mut *lock(&self.shelf);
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
        Ok(chunk)
    }
}
