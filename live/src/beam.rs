use crate::{
    desk::{Event, Line, Mail},
    shape::{note, noted, offered, pod, room},
};
use pipewire::{
    self as pw,
    core::CoreRc,
    properties::properties,
    spa::{
        param::{ParamType, video::VideoInfoRaw},
        pod::Pod,
        sys,
        utils::Direction,
    },
    stream::{Stream, StreamFlags, StreamListener, StreamRc, StreamState},
    sys::{pw_buffer, pw_core_get_mempool, pw_mempool_find_ptr},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs, mem, process,
    rc::Rc,
    slice,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
    time::{Duration, Instant},
};

const PIXEL: usize = 4;
const INK: [u8; PIXEL] = [0, 0, 0, 255];
const STILL: Duration = Duration::from_secs(1);
const BRIEF: Duration = Duration::from_millis(4);
static HALLS: AtomicU64 = AtomicU64::new(0);

type Spot = (u64, u64);

#[derive(Clone, Deserialize, PartialEq)]
pub struct Wish {
    pub name: String,
    pub width: u32,
    pub height: u32,
}

struct Hall {
    file: i32,
    places: usize,
}

struct Light {
    core: CoreRc,
    line: Line,
    row: usize,
    size: usize,
    every: Duration,
    count: u64,
    watched: bool,
    halls: BTreeMap<u64, Hall>,
    spots: Vec<(*mut pw_buffer, Spot)>,
    lent: BTreeMap<Spot, *mut pw_buffer>,
    last: Option<(Instant, Spot)>,
    kept: Option<*mut pw_buffer>,
    pushed: Instant,
}

pub struct Beam {
    _listener: StreamListener<Rc<RefCell<Light>>>,
    light: Rc<RefCell<Light>>,
    stream: StreamRc,
}

fn whereabouts(place: usize) -> Option<(u64, u64)> {
    let maps = fs::read_to_string("/proc/self/maps").ok()?;
    maps.lines().find_map(|line| {
        let words: Vec<_> = line.split_ascii_whitespace().collect();
        let (from, to) = words[0].split_once('-')?;
        let [from, to] = [from, to].map(|n| usize::from_str_radix(n, 16).unwrap_or(0));
        let start = u64::from_str_radix(words.get(2)?, 16).ok()?;
        let inode = words.get(4)?.parse().ok()?;
        let within = (from..to).contains(&place);
        within.then(|| (inode, start + (place - from) as u64))
    })
}

fn now() -> i64 {
    let mut time = unsafe { mem::zeroed::<libc::timespec>() };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &raw mut time) };
    time.tv_sec * 1_000_000_000 + time.tv_nsec
}

fn data(buffer: *mut pw_buffer) -> Option<&'static mut sys::spa_data> {
    unsafe { (*(*buffer).buffer).datas.as_mut() }
}

impl Light {
    fn add(&mut self, buffer: *mut pw_buffer) -> Option<()> {
        let place = data(buffer)?.data;
        let file = unsafe {
            let pool = pw_core_get_mempool(self.core.as_raw_ptr());
            pw_mempool_find_ptr(pool, place).as_ref()?.fd
        };
        let (inode, at) = whereabouts(place as usize)?;
        let known = self.halls.iter_mut().find(|(_, hall)| hall.file == file);
        let number = if let Some((number, hall)) = known {
            hall.places += 1;
            *number
        } else {
            let number = HALLS.fetch_add(1, Relaxed);
            self.line.say(json!({
                "hall": number,
                "file": format!("/proc/{}/fd/{file}", process::id()),
                "inode": inode,
                "width": self.row / PIXEL,
                "height": self.size / self.row.max(1),
                "every": self.every.as_secs_f64() * 1e3,
            }));
            self.halls.insert(number, Hall { file, places: 1 });
            number
        };
        self.spots.push((buffer, (number, at)));
        Some(())
    }

    fn remove(&mut self, buffer: *mut pw_buffer) {
        let gone = self.spots.extract_if(.., |(other, _)| *other == buffer);
        for (_, spot) in gone {
            self.lent.remove(&spot);
            if self.last.is_some_and(|(_, last)| last == spot) {
                (self.last, self.kept) = (None, None);
            }
            if let Some(hall) = self.halls.get_mut(&spot.0) {
                hall.places -= 1;
                if hall.places == 0 {
                    self.halls.remove(&spot.0);
                    self.line.say(json!({ "gone": spot.0 }));
                }
            }
        }
    }

    fn collect(&mut self, stream: &Stream) {
        if !self.watched {
            return;
        }
        for _ in 0..self.spots.len() {
            let buffer = unsafe { stream.dequeue_raw_buffer() };
            let spot = self.spots.iter().find(|(other, _)| *other == buffer);
            let Some((_, spot)) = spot.copied() else {
                return;
            };
            if self.last.is_some_and(|(_, last)| last == spot) {
                self.kept = Some(buffer);
            } else {
                self.lend(spot, buffer);
            }
        }
    }

    fn lend(&mut self, spot: Spot, buffer: *mut pw_buffer) {
        self.lent.insert(spot, buffer);
        self.line.say(json!({ "free": spot }));
    }

    fn agree(&mut self, format: &Pod) {
        let mut info = VideoInfoRaw::new();
        if info.parse(format).is_err() {
            return;
        }
        let (size, rate) = (info.size(), info.framerate());
        self.row = size.width as usize * PIXEL;
        self.size = self.row * size.height as usize;
        let rate = f64::from(rate.num) / f64::from(rate.denom.max(1));
        self.every = Duration::from_secs_f64(if rate > 0. { 1. / rate } else { 0. });
    }

    fn watch(&mut self, stream: &Stream, watched: bool) {
        if self.watched != watched {
            self.watched = watched;
            self.line.say(json!({ "watched": watched }));
            self.collect(stream);
        }
    }

    fn send(&mut self, stream: &Stream, spot: Spot, black: bool) -> Option<()> {
        let buffer = self.lent.remove(&spot)?;
        let data = data(buffer)?;
        if black {
            let pixels = unsafe { slice::from_raw_parts_mut(data.data.cast::<u8>(), self.size) };
            pixels.as_chunks_mut().0.fill(INK);
        }
        let chunk = unsafe { data.chunk.as_mut()? };
        (chunk.offset, chunk.size, chunk.stride) = (0, self.size as u32, self.row as i32);
        let before = self.last.take().zip(self.kept.take());
        self.queue(stream, spot, buffer);
        if let Some(((_, spot), buffer)) = before {
            self.lend(spot, buffer);
        }
        Some(())
    }

    fn push_at(&self) -> Option<Instant> {
        let wait = if self.lent.is_empty() {
            self.every.max(BRIEF)
        } else {
            self.last
                .filter(|_| self.kept.is_none())
                .map(|_| STILL / 2)?
        };
        self.watched.then_some(self.pushed + wait)
    }

    fn repeat_at(&self) -> Option<Instant> {
        let (at, _) = self.last.filter(|_| self.watched && self.kept.is_some())?;
        Some(at + STILL)
    }

    fn queue(&mut self, stream: &Stream, spot: Spot, buffer: *mut pw_buffer) {
        let raw = unsafe { (*buffer).buffer };
        if let Some(header) = noted::<sys::spa_meta_header>(raw, sys::SPA_META_Header) {
            self.count += 1;
            *header = sys::spa_meta_header {
                flags: 0,
                offset: 0,
                pts: now(),
                dts_offset: 0,
                seq: self.count,
            };
        }
        self.last = Some((Instant::now(), spot));
        unsafe { stream.queue_raw_buffer(buffer) };
    }
}

impl Drop for Light {
    fn drop(&mut self) {
        for hall in self.halls.keys() {
            self.line.say(json!({ "gone": hall }));
        }
    }
}

impl Beam {
    pub fn open(core: &CoreRc, wish: &Wish, line: Line, mail: &Mail) -> Result<Self, pw::Error> {
        let words = properties! {
            *pw::keys::MEDIA_CLASS => "Video/Source",
            *pw::keys::MEDIA_ROLE => "Camera",
            *pw::keys::NODE_NAME => format!("gemma.{}", wish.name),
            *pw::keys::NODE_DESCRIPTION => &*wish.name,
        };
        let stream = StreamRc::new(core.clone(), "Gemma", words)?;
        let live = line.live;
        let light = Rc::new(RefCell::new(Light {
            core: core.clone(),
            line,
            row: 0,
            size: 0,
            every: Duration::ZERO,
            count: 0,
            watched: false,
            halls: BTreeMap::new(),
            spots: vec![],
            lent: BTreeMap::new(),
            last: None,
            kept: None,
            pushed: Instant::now(),
        }));
        let mail = mail.clone();
        let listener = stream
            .add_local_listener_with_user_data(light.clone())
            .state_changed(move |stream, light, _, new| {
                if matches!(new, StreamState::Error(_)) {
                    mail.put(Event::Lost(live));
                }
                let watched = new == StreamState::Streaming;
                light.borrow_mut().watch(stream, watched);
            })
            .param_changed(|stream, light, id, format| {
                if id == ParamType::Format.as_raw()
                    && let Some(format) = format
                {
                    light.borrow_mut().agree(format);
                    let (size, row) = (light.borrow().size, light.borrow().row);
                    let header = note::<sys::spa_meta_header>(sys::SPA_META_Header);
                    let _ = stream.update_params(&mut [pod(&room(size, row)), pod(&header)]);
                }
            })
            .add_buffer(|_, light, buffer| _ = light.borrow_mut().add(buffer))
            .remove_buffer(|_, light, buffer| light.borrow_mut().remove(buffer))
            .process(|stream, light| light.borrow_mut().collect(stream))
            .register()?;
        stream.connect(
            Direction::Output,
            None,
            StreamFlags::DRIVER | StreamFlags::MAP_BUFFERS,
            &mut [pod(&offered(wish.width, wish.height))],
        )?;
        Ok(Self {
            _listener: listener,
            light,
            stream,
        })
    }

    pub fn hear(&self, order: &Value) {
        for (key, black) in [("full", false), ("black", true)] {
            if let Ok(spot) = Spot::deserialize(&order[key]) {
                self.light.borrow_mut().send(&self.stream, spot, black);
                self.push();
            }
        }
    }

    pub fn resize(&self, wish: &Wish) {
        let _ = self
            .stream
            .update_params(&mut [pod(&offered(wish.width, wish.height))]);
    }

    fn push(&self) {
        if self.stream.is_driving() {
            let _ = self.stream.trigger_process();
        }
        let mut light = self.light.borrow_mut();
        light.pushed = Instant::now();
        light.collect(&self.stream);
    }

    pub fn patience(&self) -> Option<Duration> {
        let light = self.light.borrow();
        let next = light.push_at().into_iter().chain(light.repeat_at()).min()?;
        Some(next.saturating_duration_since(Instant::now()))
    }

    pub fn nudge(&self) {
        let now = Instant::now();
        let mut light = self.light.borrow_mut();
        let repeats = light.repeat_at().is_some_and(|at| at <= now);
        let pushes = repeats || light.push_at().is_some_and(|at| at <= now);
        if repeats
            && let Some((_, spot)) = light.last
            && let Some(buffer) = light.kept.take()
        {
            light.queue(&self.stream, spot, buffer);
        }
        drop(light);
        if pushes {
            self.push();
        }
    }
}
