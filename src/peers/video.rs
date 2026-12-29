mod pipe;

use super::wire::{Item, LARGEST};
use pipe::{Decoder, Encoder};
use std::{
    collections::HashMap,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

const IDLE: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Eq, PartialEq)]
struct Shape {
    preview: bool,
    width: u32,
    height: u32,
}

impl Shape {
    fn fps(self) -> u32 {
        if self.preview {
            return 10;
        }
        if self.width * self.height > 1920 * 1080 {
            30
        } else {
            60
        }
    }
}

#[cfg(test)]
#[test]
#[ignore]
fn measure() {
    let (done, result) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(measure_pictures());
    });
    result
        .recv_timeout(Duration::from_secs(18))
        .unwrap()
        .expect("video round trip failed");
}

#[cfg(test)]
fn measure_pictures() -> Option<()> {
    let start = Instant::now();
    for (width, height) in [(1920, 1080), (3840, 2160)] {
        let shape = Shape {
            width,
            height,
            preview: false,
        };
        let swatches = [
            [0, 0, 0, 255],
            [255, 255, 255, 255],
            [128, 128, 128, 255],
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
        ];
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for x in 0..width {
            pixels.extend([(x * 255 / width) as u8, 32, 64, 255]);
        }
        let mut pixels = pixels.repeat(height as usize);
        for row in pixels.chunks_exact_mut(width as usize * 4).take(64) {
            for (pixel, colour) in row.as_chunks_mut::<256>().0.iter_mut().zip(swatches) {
                for p in pixel.as_chunks_mut::<4>().0 {
                    p.copy_from_slice(&colour);
                }
            }
        }
        let mut back = vec![0; pixels.len()];
        let (mut writer, (sample, _)) = Encoder::start(shape, 100_000_000, &pixels, false)?;
        let mut reader = Decoder::start(shape, &sample, &mut back)?;
        for (n, colour) in swatches.iter().enumerate() {
            let start = (width as usize * 32 + 64 * n + 32) * 4;
            let actual = &back[start..start + 4];
            println!("{colour:?} → {actual:?}");
            if actual.iter().zip(colour).any(|(a, b)| a.abs_diff(*b) > 6) {
                return None;
            }
        }
        let mut writing = Duration::ZERO;
        let mut reading = Duration::ZERO;
        let mut count = 0;
        let until = start + Duration::from_secs(if width == 1920 { 5 } else { 12 });
        while Instant::now() < until && count < 12 {
            pixels.rotate_left(16);
            let clock = Instant::now();
            let (sample, _) = writer.write(&pixels)?;
            writing += clock.elapsed();
            let clock = Instant::now();
            reader.read(&sample, &mut back)?;
            reading += clock.elapsed();
            count += 1;
        }
        if count == 0 {
            return None;
        }
        println!(
            "{width}×{height} {:?} → {}, {} Mbit/s, {count} pictures, write {:.1} ms, read {:.1} ms",
            writer.writer,
            if reader.card { "card" } else { "CPU" },
            writer.rate / 1_000_000,
            writing.as_secs_f64() * 1000. / count as f64,
            reading.as_secs_f64() * 1000. / count as f64
        );
    }
    Some(())
}

impl Shape {
    fn parse(data: &[u8]) -> Option<(Self, usize)> {
        if data.get(..3)? != b"Gmv" || !matches!(data.get(3)?, 4 | 8) {
            return None;
        }
        let width = u32::from_le_bytes(data.get(4..8)?.try_into().ok()?);
        let height = u32::from_le_bytes(data.get(8..12)?.try_into().ok()?);
        if ![width, height]
            .into_iter()
            .all(|v| (16..=8192).contains(&v) && v % 2 == 0)
        {
            return None;
        }
        let size = (width * height) as usize * data[3] as usize;
        (size < LARGEST).then_some((
            Self {
                width,
                height,
                preview: false,
            },
            size,
        ))
    }
}

#[derive(Default)]
struct Track<T> {
    state: Mutex<T>,
    ready: Condvar,
}

type Channels<T> = HashMap<(String, u64), (Instant, Arc<Track<T>>)>;
#[derive(Default)]
struct Tracks<T>(Arc<Mutex<Channels<T>>>);

impl<T: Default + Send + 'static> Tracks<T> {
    fn get(&self, name: &str, generation: u64) -> Option<Arc<Track<T>>> {
        let mut tracks = self.0.lock().unwrap();
        tracks.retain(|_, (last, _)| last.elapsed() < IDLE);
        let id = (name.to_owned(), generation);
        if tracks.len() >= 12 && !tracks.contains_key(&id) {
            return None;
        }
        let now = Instant::now();
        if let Some((last, track)) = tracks.get_mut(&id) {
            *last = now;
            return Some(track.clone());
        }
        let track = Arc::new(Track::default());
        tracks.insert(id.clone(), (now, track.clone()));
        let channels = Arc::downgrade(&self.0);
        let current = Arc::downgrade(&track);
        smol::spawn(async move {
            let mut deadline = now + IDLE;
            loop {
                smol::Timer::at(deadline).await;
                let Some(channels) = channels.upgrade() else {
                    break;
                };
                let mut channels = channels.lock().unwrap();
                let Some((last, track)) = channels.get(&id) else {
                    break;
                };
                if !current.ptr_eq(&Arc::downgrade(track)) {
                    break;
                }
                deadline = *last + IDLE;
                if deadline <= Instant::now() {
                    channels.remove(&id);
                    break;
                }
            }
        })
        .detach();
        Some(track)
    }
}

#[derive(Default)]
struct Writing {
    shape: Option<Shape>,
    encoder: Option<Encoder>,
    order: u64,
    previous: u64,
    last: Option<Arc<Vec<u8>>>,
    changed: Option<Instant>,
    failed: Option<(Shape, Instant)>,
    rates: HashMap<u64, (Instant, u32)>,
    joining: Option<Instant>,
    intra: bool,
    preview: String,
}

#[derive(Default)]
pub struct Movies(Tracks<Writing>);

#[derive(Default)]
struct Reading {
    shape: Option<Shape>,
    decoder: Option<Decoder>,
    order: u64,
}

#[derive(Default)]
pub struct Readers(Tracks<Reading>);

#[derive(Clone, Copy)]
pub struct Destination {
    pub port: u64,
    pub previous: u64,
    pub bits: u32,
}

pub fn eligible(item: &Item) -> bool {
    Shape::parse(&item.data).is_some_and(|(_, size)| {
        item.data.len() > 12 + size
            && gemma_shared::video::opaque(&item.data[12..12 + size], item.data[3] == 8).is_some()
    })
}

pub enum Picture {
    Video(Arc<Vec<u8>>, bool),
    Exact,
    Unavailable,
    Skip,
}

impl Movies {
    pub fn clear(&self) {
        self.0.0.lock().unwrap().clear();
    }

    pub fn preview(
        &self,
        id: &str,
        size: (u32, u32),
        pixels: &[u8],
        stamp: &str,
        to: Destination,
    ) -> Option<(u64, Arc<Vec<u8>>)> {
        let header = [*b"Gmv\x04", size.0.to_le_bytes(), size.1.to_le_bytes()].concat();
        let (mut shape, count) = Shape::parse(&header)?;
        if count != pixels.len() {
            return None;
        }
        shape.preview = true;
        let writer = self.0.get(id, 0)?;
        let mut writer = writer.state.lock().unwrap();
        if writer.shape == Some(shape) && writer.preview == stamp {
            return Some((writer.order, writer.last.clone()?));
        }
        let data = [&header[..], pixels].concat();
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let order = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let to = Destination {
            previous: writer.order,
            ..to
        };
        let Picture::Video(packet, _) = writer.encode(shape, count, &data, order, to) else {
            return None;
        };
        stamp.clone_into(&mut writer.preview);
        Some((order, packet))
    }

    pub async fn picture(&self, item: &Item, to: Destination) -> Picture {
        let Some((shape, size)) = Shape::parse(&item.data) else {
            return Picture::Exact;
        };
        if item.data.len() <= 12 + size {
            return Picture::Exact;
        }
        let Some(writer) = self.0.get(&item.id, item.origin.generation) else {
            return Picture::Unavailable;
        };
        let data = item.data.clone();
        let order = item.origin.order;
        smol::unblock(move || {
            writer
                .state
                .lock()
                .unwrap()
                .encode(shape, size, &data, order, to)
        })
        .await
    }
}

impl Writing {
    fn encode(
        &mut self,
        shape: Shape,
        size: usize,
        data: &[u8],
        order: u64,
        to: Destination,
    ) -> Picture {
        self.rates.retain(|_, (when, _)| when.elapsed() < IDLE);
        self.rates.insert(to.port, (Instant::now(), to.bits));
        if self
            .failed
            .is_some_and(|(bad, since)| bad == shape && since.elapsed() < IDLE)
        {
            return Picture::Unavailable;
        }
        if order <= self.order {
            if order < self.order || self.previous != 0 && self.previous != to.previous {
                self.joining = Some(Instant::now());
                return Picture::Skip;
            }
            return self.last.clone().map_or(Picture::Exact, |packet| {
                Picture::Video(packet, self.previous == 0)
            });
        }
        let rate = self
            .rates
            .values()
            .map(|(_, rate)| *rate)
            .min()
            .unwrap_or(to.bits)
            .clamp(500_000, 240_000_000);
        let Some(pixels) = gemma_shared::video::opaque(&data[12..12 + size], data[3] == 8) else {
            return Picture::Exact;
        };
        if self.order != to.previous && !shape.preview && self.rates.len() > 1 {
            self.joining = Some(Instant::now());
        }
        let intra = shape.preview || self.joining.is_some_and(|t| t.elapsed() < IDLE);
        let restart = self.shape != Some(shape)
            || self.intra != intra
            || !intra && self.order != to.previous
            || self.encoder.as_ref().is_some_and(|e| {
                (rate > e.rate * 2 || e.rate > rate * 2)
                    && self.changed.is_none_or(|t| t.elapsed() >= IDLE)
            });
        if restart {
            self.encoder = None;
        }
        let (bytes, key) = if let Some(writer) = &mut self.encoder {
            let Some(sample) = writer.write(&pixels) else {
                self.failed = Some((shape, Instant::now()));
                self.encoder = None;
                return Picture::Unavailable;
            };
            sample
        } else {
            let Some((writer, sample)) = Encoder::start(shape, rate, &pixels, intra) else {
                self.failed = Some((shape, Instant::now()));
                return Picture::Unavailable;
            };
            self.encoder = Some(writer);
            self.intra = intra;
            self.changed = Some(Instant::now());
            sample
        };
        self.failed = None;
        if bytes.len() + 12 >= size {
            self.encoder = None;
            return Picture::Unavailable;
        }
        self.shape = Some(shape);
        self.previous = if key { 0 } else { self.order };
        self.order = order;
        let packet = [
            &data[..12],
            &self.previous.to_le_bytes(),
            &(bytes.len() as u32).to_le_bytes(),
            &bytes,
            &data[12 + size..],
        ]
        .concat();
        let packet = Arc::new(packet);
        self.last = Some(packet.clone());
        Picture::Video(packet, key)
    }
}

impl Readers {
    pub async fn picture(
        &self,
        id: &str,
        generation: u64,
        order: u64,
        data: Vec<u8>,
        length: usize,
    ) -> Result<Option<Vec<u8>>, ()> {
        let (shape, size) = Shape::parse(&data).ok_or(())?;
        let previous = u64::from_le_bytes(data.get(12..20).ok_or(())?.try_into().unwrap());
        let n = u32::from_le_bytes(data.get(20..24).ok_or(())?.try_into().unwrap()) as usize;
        if n == 0 || 24 + n > data.len() || length != 12 + size + data.len() - (24 + n) {
            return Err(());
        }
        let reader = self.0.get(id, generation).ok_or(())?;
        smol::unblock(move || {
            let state = reader.state.lock().unwrap();
            let (mut state, _) = reader
                .ready
                .wait_timeout_while(state, Duration::from_millis(40), |s| previous > s.order)
                .unwrap();
            if order <= state.order || previous != 0 && previous != state.order {
                return Ok(None);
            }
            if state.shape != Some(shape) {
                state.decoder = None;
                state.shape = Some(shape);
            }
            let end = 12 + (shape.width * shape.height * 4) as usize;
            let mut raw = vec![0; if data[3] == 8 { end } else { length }];
            raw[..12].copy_from_slice(&data[..12]);
            let pixels = &mut raw[12..end];
            let sample = &data[24..24 + n];
            if let Some(decoder) = &mut state.decoder {
                if decoder.read(sample, pixels).is_none() {
                    state.decoder = None;
                    return Err(());
                }
            } else {
                state.decoder = Some(Decoder::start(shape, sample, pixels).ok_or(())?);
            }
            state.order = order;
            reader.ready.notify_all();
            drop(state);
            if data[3] == 8 {
                let mut linear = Vec::with_capacity(length);
                linear.extend_from_slice(&raw[..12]);
                gemma_shared::video::linear(&raw[12..], &mut linear);
                linear.extend_from_slice(&data[24 + n..]);
                raw = linear;
            } else {
                raw[end..].copy_from_slice(&data[24 + n..]);
            }
            Ok(Some(raw))
        })
        .await
    }
}
