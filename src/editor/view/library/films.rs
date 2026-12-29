use crate::editor::{
    catalog::Library,
    motion::{Glide, MOVE, Slide},
    sources::split,
    stash::{Examples, Saved},
};
use gpui::{App, Pixels, RenderImage, Size, Window};
use image::{ImageReader, imageops::FilterType};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    fs,
    io::Read as _,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError, sync_channel},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

const KEPT: usize = 256 << 20;
const AHEAD: usize = 4;
const BEHIND: u64 = 8;
const WAIT: Duration = Duration::from_millis(8);
const LEAST: Duration = Duration::from_millis(2);
const SLOW: Duration = Duration::from_millis(60);
const REST: Duration = Duration::from_millis(700);

pub type Extent = (u32, u32);

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct File {
    path: PathBuf,
    made: Option<SystemTime>,
}

#[derive(Clone, PartialEq)]
pub struct Demo {
    pub example: Option<Arc<Saved>>,
    pub still: File,
    pub film: Option<PathBuf>,
    pub size: Extent,
}

#[derive(Default)]
pub struct Demos {
    nodes: HashMap<String, HashMap<String, Demo>>,
    saved: HashMap<PathBuf, Demo>,
}

impl Demo {
    fn read(path: PathBuf) -> Option<Self> {
        let made = fs::metadata(&path).ok()?.modified().ok();
        let film = path.with_extension("webm");
        let size = ImageReader::open(&path).ok()?;
        Some(Self {
            example: None,
            film: film.is_file().then_some(film),
            size: size.with_guessed_format().ok()?.into_dimensions().ok()?,
            still: File { path, made },
        })
    }
}

impl Demos {
    pub fn read(project: &gemma::Project, library: &Library, saved: &[Arc<Saved>]) -> Self {
        let examples = Examples::new(project, library);
        let demos = |package: &str, folder: &Path| -> HashMap<String, Demo> {
            let files = fs::read_dir(folder.join("demos")).into_iter().flatten();
            let files = files.filter_map(|file| {
                let path = file.ok()?.path();
                (path.extension()? == "webp").then_some(())?;
                let id = path.file_stem()?.to_str()?.to_owned();
                let mut demo = Demo::read(path)?;
                demo.example = examples.node(&demo.still.path, package, &id);
                Some((id, demo))
            });
            files.collect()
        };
        let packages = project
            .packages
            .iter()
            .map(|(name, package)| (name.clone(), demos(name, &package.dir)));
        let saved = saved.iter().filter_map(|item| {
            let mut demo = Demo::read(item.path.join("demo.webp"))?;
            if let Some(package) = &item.package {
                demo.example = examples.read(&demo.still.path, package, &item.name);
            }
            Some((item.path.clone(), demo))
        });
        Self {
            nodes: packages.collect(),
            saved: saved.collect(),
        }
    }

    pub fn of(&self, stem: &str) -> Option<&Demo> {
        let (package, id) = split(stem);
        self.nodes.get(package)?.get(id)
    }

    pub fn of_saved(&self, folder: &Path) -> Option<&Demo> {
        self.saved.get(folder)
    }
}

pub fn extent(size: Size<Pixels>, pixels: f32) -> Extent {
    let whole = |v: Pixels| (f32::from(v) * pixels).round().max(1.) as u32;
    (whole(size.width), whole(size.height))
}

pub fn sharpness(view: Size<Pixels>, pixels: f32) -> f32 {
    let whole = f32::from(view.width) * f32::from(view.height);
    pixels.min((KEPT as f32 / 4. / whole.max(1.)).sqrt())
}

pub type Wanted = (File, Extent);

struct Still {
    image: Option<Arc<RenderImage>>,
    used: Instant,
}

#[derive(Default)]
struct Stills {
    kept: HashMap<Wanted, Still>,
    coming: HashSet<Wanted>,
}

thread_local! {
    static STILLS: RefCell<Stills> = RefCell::default();
}

fn weight((width, height): Extent) -> usize {
    width as usize * height as usize * 4
}

pub fn spare(extent: Extent) -> usize {
    KEPT / 2 / weight(extent)
}

pub fn still(wanted: &Wanted, now: Instant) -> Option<Arc<RenderImage>> {
    STILLS.with_borrow_mut(|stills| {
        if let Some(still) = stills.kept.get_mut(wanted) {
            still.used = now;
            return still.image.clone();
        }
        let same = |((file, _), _): &(&Wanted, &mut Still)| file.path == wanted.0.path;
        let near = stills.kept.iter_mut().filter(same);
        let near = near.max_by_key(|((_, size), _)| size.0.min(wanted.1.0));
        let (_, still) = near?;
        still.used = now;
        still.image.clone()
    })
}

pub fn claim(wanted: &Wanted) -> bool {
    STILLS.with_borrow_mut(|stills| {
        !stills.kept.contains_key(wanted) && stills.coming.insert(wanted.clone())
    })
}

pub fn keep(wanted: Wanted, image: Option<Arc<RenderImage>>, cx: &mut App) {
    let used = Instant::now();
    let gone = STILLS.with_borrow_mut(|stills| {
        stills.coming.remove(&wanted);
        stills.kept.insert(wanted, Still { image, used });
        let mut whole: usize = stills.kept.keys().map(|(_, size)| weight(*size)).sum();
        let mut gone = vec![];
        while whole > KEPT {
            let oldest = stills.kept.iter().min_by_key(|(_, still)| still.used);
            let Some(oldest) = oldest.map(|(wanted, _)| wanted.clone()) else {
                break;
            };
            whole -= weight(oldest.1);
            gone.extend(stills.kept.remove(&oldest).and_then(|still| still.image));
        }
        gone
    });
    for image in gone {
        cx.drop_image(image, None);
    }
}

fn picture(size: Extent, mut pixels: Vec<u8>, turned: bool) -> Option<Arc<RenderImage>> {
    if turned {
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
    }
    let pixels = image::RgbaImage::from_raw(size.0, size.1, pixels)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}

pub fn develop((file, (width, height)): &Wanted) -> Option<Arc<RenderImage>> {
    let source = ImageReader::open(&file.path).ok()?;
    let mut source = source.with_guessed_format().ok()?.decode().ok()?;
    if source.width() > 2 * width && source.height() > 2 * height {
        source = source.thumbnail_exact(2 * width, 2 * height);
    }
    let (width, height) = if source.width() < *width {
        (source.width(), (source.width() * height / width).max(1))
    } else {
        (*width, *height)
    };
    let source = source.resize_to_fill(width, height, FilterType::CatmullRom);
    picture((width, height), source.into_rgba8().into_raw(), true)
}

pub struct Reel {
    pub film: PathBuf,
    pub size: Extent,
    from: f64,
    frames: Option<Receiver<(f64, Vec<u8>)>>,
    speed: Glide,
    turned: Instant,
    at: f64,
    since: Option<Instant>,
    pace: f64,
    count: u64,
    shown: Option<Arc<RenderImage>>,
}

fn roll(film: &Path, size: Extent, from: f64, tell: impl Fn((f64, Vec<u8>)) -> bool) -> Option<()> {
    let mut child = gemma::helper("gemma-film")
        .arg("strip")
        .arg(film)
        .args([size.0.to_string(), size.1.to_string(), from.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let mut pace = [0; 8];
    if out.read_exact(&mut pace).is_ok() {
        let pace = f64::from_le_bytes(pace);
        loop {
            let mut frame = vec![0; weight(size)];
            if out.read_exact(&mut frame).is_err() || !tell((pace, frame)) {
                break;
            }
        }
    }
    let _ = child.kill();
    child.wait().ok().map(drop)
}

impl Reel {
    pub fn new(film: PathBuf, size: Extent, from: f64) -> Self {
        let (tell, frames) = sync_channel(AHEAD);
        let path = film.clone();
        let _ = thread::Builder::new()
            .name("gemma-strip".into())
            .spawn(move || roll(&path, size, from, |frame| tell.send(frame).is_ok()));
        Self {
            film,
            size,
            from,
            frames: Some(frames),
            speed: Glide::rest(1.),
            turned: Instant::now(),
            at: 0.,
            since: None,
            pace: 0.,
            count: 0,
            shown: None,
        }
    }

    pub fn plays(&mut self, on: bool, now: Instant) {
        if on && !self.moving(now) {
            self.turned = now;
        }
        let span = if on { MOVE } else { REST };
        self.speed.coast_to(f32::from(on), span, now);
    }

    pub fn turn(&mut self, now: Instant, window: &mut Window, cx: &mut App) {
        if !self.moving(now) {
            return;
        }
        let passed = now.saturating_duration_since(self.turned).as_secs_f64();
        self.turned = now;
        if self.since.is_some() {
            self.at += passed * f64::from(self.speed.at(now));
        }
        let due = if self.pace > 0. {
            (self.at / self.pace) as u64
        } else {
            0
        };
        let mut newest = None;
        while self.count <= due {
            let Some(frames) = &self.frames else {
                break;
            };
            let (pace, frame) = match frames.try_recv() {
                Ok(frame) => frame,
                Err(error) => {
                    if error == TryRecvError::Disconnected {
                        self.frames = None;
                    }
                    break;
                }
            };
            self.pace = pace.clamp(0.005, 1.);
            self.since.get_or_insert(now);
            self.count += 1;
            newest = Some(frame);
        }
        if due > self.count + BEHIND {
            self.at = self.count as f64 * self.pace;
        }
        let newest = newest.and_then(|frame| picture(self.size, frame, false));
        if newest.is_some()
            && let Some(old) = std::mem::replace(&mut self.shown, newest)
        {
            cx.drop_image(old, Some(window));
        }
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.winds() && (self.speed.end() > 0. || self.speed.moving(now))
    }

    pub fn wait(&self, now: Instant) -> Option<Duration> {
        self.moving(now).then(|| {
            if self.since.is_none() {
                return WAIT;
            }
            let left = (self.count as f64 * self.pace - self.at).max(0.);
            let speed = f64::from(self.speed.at(now)).max(0.05);
            Duration::from_secs_f64(left / speed).clamp(LEAST, SLOW)
        })
    }

    pub fn plays_on(&self) -> bool {
        self.winds() && self.speed.end() > 0.
    }

    pub fn winds(&self) -> bool {
        self.frames.is_some()
    }

    pub fn stop(&mut self) {
        self.frames = None;
    }

    pub fn reached(&self) -> f64 {
        self.from + self.count as f64 * self.pace
    }

    pub fn begun(&self) -> bool {
        self.shown.is_some()
    }

    pub fn shown(&self, now: Instant) -> Option<(&Arc<RenderImage>, f32)> {
        let shown = Slide::appear(MOVE, self.since?);
        Some((self.shown.as_ref()?, shown.linear(now)))
    }

    pub fn end(self, cx: &mut App) {
        if let Some(shown) = self.shown {
            cx.drop_image(shown, None);
        }
    }
}
