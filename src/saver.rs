use crate::editor::{self, FULL, stage};
use crate::saving::{
    Failure, FilmFormat, PAGE, Paint, Recorder, Taken, Wave, develop, filmed, folder, keep, lodge,
    mend, put, real, told,
};
use gemma::{Interrupt, Picture, sound::Sample};
use gemma_shared::{Stamp, Wary, calm, system, work};
use image::{
    GrayImage, Luma,
    imageops::{self, FilterType},
};
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    io::{self, BufRead, Seek as _, SeekFrom, Write as _},
    iter,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, OnceLock, mpsc},
    thread,
    time::{Duration, Instant},
};
use tempfile::{PathPersistError, TempDir, TempPath};

const FPS: u32 = 60;
const USUAL: u32 = 48_000;
const APART: f64 = 0.25;
const NEAR: f64 = 0.9;
const PATIENCE: Duration = Duration::from_secs(10);
const OURS: &str = ".gemma-";
const NOTE: &str = ".gemma-goal";
const PART: &str = "The first part of the recording is";

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Order {
    Open(PathBuf),
    Rescue(PathBuf),
    Picture(Option<Place>, f64),
    Sound { size: usize, rate: u32, time: f64 },
    Text(usize, usize),
    Finish(f64),
    Move(PathBuf),
}

#[derive(Deserialize)]
struct Place {
    slot: u32,
    at: u64,
    width: u32,
    height: u32,
    format: Paint,
}

enum Piece {
    Order(Order),
    Sound(Vec<Sample>, u32, f64),
    Text(Vec<u8>, usize),
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum News {
    Free(u32),
    Stage(PathBuf),
    Saved(PathBuf, Option<String>, Option<String>),
    Error(String),
}

fn saved(path: PathBuf, words: Option<String>) -> News {
    let mark = Stamp::of(&path).and_then(|file| file.mark());
    News::Saved(path, words, mark)
}

fn tell(news: &News) {
    if let Ok(line) = serde_json::to_string(news) {
        let _ = writeln!(io::stdout(), "{line}");
    }
}

fn stands(file: &Path) -> bool {
    file.parent().is_some_and(Path::is_dir)
}

struct Goal {
    file: Mutex<(PathBuf, bool)>,
    note: OnceLock<PathBuf>,
    news: Condvar,
}

impl Goal {
    fn change(&self, change: impl FnOnce(&mut (PathBuf, bool))) {
        let mut file = self.file.lock().unwrap();
        change(&mut file);
        if let Some(note) = self.note.get() {
            let _ = fs::write(note, file.0.as_os_str().as_encoded_bytes());
        }
        self.news.notify_all();
    }

    fn hold(&self, stage: &Path) -> io::Result<()> {
        let path = stage.join(NOTE);
        let note = File::create(&path)?;
        let _ = note.lock();
        system::pass_on(note);
        let _ = self.note.set(path);
        self.change(|_| ());
        Ok(())
    }

    fn within(&self, time: Duration) -> PathBuf {
        let gone = |(file, last): &mut (PathBuf, bool)| !*last && !stands(file);
        let file = self.file.lock().unwrap();
        let (file, _) = self.news.wait_timeout_while(file, time, gone).unwrap();
        file.0.clone()
    }

    fn now(&self) -> PathBuf {
        self.within(PATIENCE)
    }

    fn deliver(&self, mut made: TempPath, stage: TempDir) -> (PathBuf, Option<String>) {
        loop {
            let file = self.now();
            let stood = stands(&file);
            let PathPersistError { error, path } = match put(made, &file, Taken::Next) {
                Ok(path) => return (path, None),
                Err(failure) => failure,
            };
            if stood && !stands(&file) {
                made = path;
                continue;
            }
            let kept = safe(path, &file, stage);
            let words = sentence(&error, &file);
            let words = format!("The recording is {} {words}", told(&kept, &file));
            return (kept, Some(words));
        }
    }
}

fn stays(failure: PathPersistError) -> PathBuf {
    let path = failure.path.to_path_buf();
    let _ = failure.path.keep();
    path
}

fn safe(made: TempPath, file: &Path, stage: TempDir) -> PathBuf {
    lodge(made, file).unwrap_or_else(|failure| {
        let _ = stage.keep();
        stays(failure)
    })
}

fn still(stage: &Path) -> String {
    format!("The recording is still in {}.", stage.display())
}

fn clear(stage: &Path) -> io::Result<()> {
    for file in fs::read_dir(stage)? {
        let file = file?;
        let ours = file.file_name().to_string_lossy().starts_with(OURS);
        if ours && file.file_type()?.is_file() {
            fs::remove_file(file.path())?;
        }
    }
    fs::remove_dir(stage)
}

fn rescue(stage: &Path, patience: Duration) -> Result<Option<(PathBuf, String)>, Failure> {
    let note = stage.join(NOTE);
    let held = File::open(&note)?;
    let end = Instant::now() + patience;
    while held.try_lock().is_err() {
        if Instant::now() >= end {
            return Err(still(stage).into());
        }
        thread::sleep(Duration::from_millis(20));
    }
    let goal = PathBuf::from(fs::read_to_string(&note)?);
    if goal.file_name().is_none() {
        return Err(still(stage).into());
    }
    let made = made(stage, &goal);
    let film = if real(&made) {
        Some(made)
    } else {
        mend(stage)?
    };
    let film = film.map(TempPath::try_from_path).transpose()?;
    let kept = film.map(|film| lodge(film, &goal)).transpose();
    let kept = kept.map_err(|failure| {
        stays(failure);
        still(stage)
    })?;
    let _ = clear(stage);
    Ok(kept.map(|kept| {
        let words = format!("{PART} {}", told(&kept, &goal));
        (kept, words)
    }))
}

fn made(stage: &Path, file: &Path) -> PathBuf {
    let ending = file.extension().unwrap_or_default().to_ascii_lowercase();
    stage.join(".gemma-made").with_extension(ending)
}

pub fn recover() {
    thread::spawn(|| {
        for left in fs::read_dir(editor::projects()?).ok()?.flatten() {
            let _ = rescue(&left.path(), Duration::ZERO);
        }
        Some(())
    });
}

pub fn command() -> i32 {
    let mut words = env::args_os().skip(2).map(PathBuf::from);
    let (Some(home), Some(ring)) = (words.next(), words.next()) else {
        return 1;
    };
    let Ok(ring) = gemma_shared::open(&ring) else {
        return 1;
    };
    system::step_back(10);
    let _stage = gemma_shared::perform();
    let file = match listen(&mut io::stdin().lock()) {
        Ok(Some(Piece::Order(Order::Open(file)))) => file,
        Ok(Some(Piece::Order(Order::Rescue(stage)))) => {
            thread::spawn(|| {
                let mut orders = io::stdin().lock();
                while gemma_shared::order(&mut orders).is_some() {}
            });
            tell(&match work(|| rescue(&stage, PATIENCE)) {
                Ok(Some((kept, words))) => saved(kept, Some(words)),
                Ok(None) => News::Error("Nothing of the recording could be saved.".into()),
                Err(_) => News::Error(still(&stage)),
            });
            return 0;
        }
        _ => return 1,
    };
    let (file, ready) = placed(file, &home);
    let goal = Arc::new(Goal {
        file: Mutex::new((file.clone(), false)),
        note: OnceLock::new(),
        news: Condvar::new(),
    });
    let (send, pieces) = mpsc::channel();
    let told = goal.clone();
    thread::spawn(move || {
        let (mut orders, mut send) = (io::stdin().lock(), Some(send));
        while let Ok(Some(piece)) = listen(&mut orders) {
            if let Piece::Order(Order::Move(file)) = piece {
                told.change(|goal| goal.0 = file);
                continue;
            }
            let last = matches!(piece, Piece::Order(Order::Finish(_)));
            if let Some(send) = &send {
                let _ = send.send(piece);
            }
            if last {
                send = None;
            }
        }
        told.change(|goal| goal.1 = true);
    });
    let made = ready.and_then(|()| work(|| save(&file, &home, &goal, &pieces, &ring)));
    match made {
        Ok(Some((path, words))) => tell(&saved(path, words)),
        Ok(None) => tell(&News::Error("There was nothing to save.".into())),
        Err(error) => {
            let file = goal.within(Duration::ZERO);
            tell(&News::Error(sentence(&*error, &file)));
        }
    }
    0
}

fn placed(file: PathBuf, home: &Path) -> (PathBuf, Result<(), Failure>) {
    match (env::var_os("GEMMA_SAVES"), file.strip_prefix(home)) {
        (Some(folder), Ok(inner)) => {
            let file = Path::new(&folder).join(inner);
            let ready = fs::create_dir_all(file.parent().unwrap_or(&file));
            (file, ready.map_err(Failure::from))
        }
        _ => (file, Ok(())),
    }
}

fn listen(orders: &mut impl BufRead) -> io::Result<Option<Piece>> {
    let Some(line) = gemma_shared::order(orders) else {
        return Ok(None);
    };
    let mut bytes = |size| {
        let mut bytes = vec![0; size];
        orders.read_exact(&mut bytes).map(|()| bytes)
    };
    Ok(Some(match serde_json::from_str(&line)? {
        Order::Sound { size, rate, time } => {
            let bytes = bytes(size)?;
            let numbers = bytes.as_chunks::<8>().0.iter().map(|frame| {
                let [left, right] = [0, 4].map(|at| frame[at..at + 4].try_into());
                [left, right].map(|side| side.map_or(0., f32::from_le_bytes))
            });
            Piece::Sound(numbers.collect(), rate, time)
        }
        Order::Text(size, end) => Piece::Text(bytes(size)?, end),
        order => Piece::Order(order),
    }))
}

fn sentence(error: &(dyn std::error::Error + 'static), file: &Path) -> String {
    let folder = file.parent().unwrap_or(file).display();
    let kind = error.downcast_ref::<io::Error>().map(io::Error::kind);
    match kind {
        Some(io::ErrorKind::StorageFull) => format!("{FULL}."),
        Some(io::ErrorKind::NotFound) => format!("The folder {folder} is gone."),
        Some(io::ErrorKind::PermissionDenied) => format!("You may not write in {folder}."),
        Some(io::ErrorKind::ReadOnlyFilesystem) => format!("Nothing can be written in {folder}."),
        _ => {
            let said = error.to_string();
            let end = if said.ends_with(['.', '!', '?', ')']) {
                ""
            } else {
                "."
            };
            format!("{said}{end}")
        }
    }
}

fn save(
    file: &Path,
    home: &Path,
    goal: &Goal,
    pieces: &mpsc::Receiver<Piece>,
    ring: &File,
) -> Result<Option<(PathBuf, Option<String>)>, Failure> {
    let now = loop {
        let stood = home.is_dir();
        let now = goal.within(if stood { Duration::ZERO } else { PATIENCE });
        match folder(&now) {
            Err(_) if stood && !home.is_dir() => {}
            place => break place.map(|_| now.clone())?,
        }
    };
    let around = home.parent().filter(|_| file.starts_with(home));
    let apart = around.and_then(|around| stage(around).ok());
    let stage = apart.map_or_else(|| stage(folder(&now)?).map_err(Failure::from), Ok)?;
    goal.hold(stage.path())?;
    tell(&News::Stage(stage.path().to_owned()));
    let made = made(stage.path(), file);
    let coming = iter::from_fn(|| calm(|| pieces.recv()).ok());
    let error = match record(stage.path(), &made, coming, ring) {
        Ok(true) => return Ok(Some(goal.deliver(TempPath::try_from_path(made)?, stage))),
        Ok(false) => return Ok(None),
        Err(error) => error,
    };
    let raw = match mend(stage.path()) {
        Ok(Some(raw)) => raw,
        Ok(None) => return Err(error),
        Err(_) => {
            let words = sentence(&*error, file);
            return Err(format!("{words} {}", still(&stage.keep())).into());
        }
    };
    let file = goal.now();
    let kept = safe(TempPath::try_from_path(raw)?, &file, stage);
    let words = sentence(&*error, &file);
    let words = format!("{PART} {} {words}", told(&kept, &file));
    Ok(Some((kept, Some(words))))
}

fn record(
    stage: &Path,
    made: &Path,
    mut pieces: impl Iterator<Item = Piece>,
    ring: &File,
) -> Result<bool, Failure> {
    let ending = made.extension().unwrap_or_default();
    let look = |place: &Place| -> io::Result<Picture> {
        let (width, height) = (place.width, place.height);
        let size = place.format.weigh(width, height);
        let pixels = gemma_shared::read(ring, place.at, size)?;
        tell(&News::Free(place.slot));
        Ok(Picture {
            width,
            height,
            pixels,
        })
    };
    match ending.to_str() {
        Some("mp4") => {
            let mut film = Shoot::new(stage)?;
            let shot = pieces.try_for_each(|piece| match piece {
                Piece::Order(Order::Picture(taken, time)) => {
                    let shot = |place: Place| {
                        let taken = look(&place)?;
                        Ok::<_, io::Error>(match place.format {
                            Paint::Rgba8 => filmed(taken),
                            _ => taken,
                        })
                    };
                    film.see(taken.map(shot).transpose()?, time)
                }
                Piece::Sound(sound, rate, time) => film.hear(&sound, rate, time),
                Piece::Order(Order::Finish(time)) => film.wait(time.max(1. / f64::from(FPS))),
                _ => Ok(()),
            });
            let done = shot.and_then(|()| film.recorder.develop(made, Taken::Refuse));
            if done.is_err() {
                film.recorder.close();
            }
            done.map(|_| true)
        }
        Some("wav") => {
            let mut wave = None;
            let mut ear = Ear::default();
            for piece in pieces {
                if let Piece::Sound(sound, rate, time) = piece {
                    let wave = match &mut wave {
                        Some(wave) => wave,
                        None => wave.insert(Wave::new(stage, rate)?),
                    };
                    ear.hear(&sound, rate, time, |sound| Ok(wave.write(sound)?))?;
                }
            }
            let wave = wave.map_or_else(|| Wave::new(stage, USUAL), Ok)?;
            wave.finish(made, Taken::Refuse)?;
            Ok(true)
        }
        _ => {
            let (mut page, mut at, text) = (None, 0, stage.join(PAGE));
            for piece in pieces {
                match piece {
                    Piece::Order(Order::Picture(Some(taken), _)) => {
                        let deep = taken.format == Paint::Rgba16f;
                        let write = if deep { keep } else { develop };
                        write(&look(&taken)?, made, Taken::Refuse)?;
                        return Ok(true);
                    }
                    Piece::Text(words, end) => {
                        let page = match &mut page {
                            Some(page) => page,
                            None => page.insert(Wary(File::create(&text)?)),
                        };
                        let next = words.len().saturating_sub(end);
                        page.seek(SeekFrom::Start(at))?;
                        if let Err(error) = page.write_all(&words) {
                            page.seek(SeekFrom::Start(at))?;
                            page.write_all(&words[next..])?;
                            page.0.set_len(at + end as u64)?;
                            return Err(error.into());
                        }
                        at += next as u64;
                    }
                    _ => {}
                }
            }
            if page.is_some() {
                fs::rename(&text, made)?;
            }
            Ok(page.is_some())
        }
    }
}

struct Shoot {
    recorder: Recorder,
    made: u32,
}

impl Shoot {
    fn new(stage: &Path) -> io::Result<Self> {
        let film = FilmFormat {
            fps: FPS,
            size: None,
            rate: USUAL,
            live: true,
        };
        let stop = Interrupt::default();
        let recorder = Recorder::new(film, &stop, stage, Duration::ZERO)?;
        Ok(Self { recorder, made: 0 })
    }

    fn wait(&mut self, time: f64) -> Result<(), Failure> {
        while f64::from(self.made) < (time * f64::from(FPS)).round() {
            self.recorder.hold()?;
            self.made += 1;
        }
        Ok(())
    }

    fn hear(&mut self, sound: &[Sample], rate: u32, time: f64) -> Result<(), Failure> {
        let mut ear = Ear {
            rate: Some(self.recorder.tuned(rate)),
            heard: self.recorder.heard(),
        };
        ear.hear(sound, rate, time, |sound| self.recorder.record(sound))
    }

    fn see(&mut self, taken: Option<Picture>, time: f64) -> Result<(), Failure> {
        let taken = match (taken, self.recorder.size()) {
            (Some(taken), Some(size)) if size != (taken.width, taken.height) => {
                Some(fitted(taken, size)?)
            }
            (taken, _) => taken,
        };
        let time = if self.made == 0 { 0. } else { time };
        let ahead = f64::from(self.made) - time * f64::from(FPS);
        if ahead > NEAR {
            return self.recorder.change(taken, time);
        }
        if ahead < -NEAR {
            self.wait(time)?;
        }
        self.made += 1;
        self.recorder.expose(taken, time)
    }
}

fn fitted(taken: Picture, (width, height): (u32, u32)) -> Result<Picture, Failure> {
    let part = [(width, taken.width), (height, taken.height)]
        .map(|(to, from)| f64::from(to) / f64::from(from));
    let part = part[0].min(part[1]) / 2.;
    let [w, h] = [(taken.width, width), (taken.height, height)]
        .map(|(from, most)| ((f64::from(from) * part).round() as u32).clamp(1, most / 2));
    let [x, y] = [width / 2 - w, height / 2 - h].map(|room| room / 2);
    let lay = |plane: Vec<u8>, blank: u8, times: u32| {
        let print = GrayImage::from_raw(taken.width * times / 2, taken.height * times / 2, plane);
        let print = print.ok_or("This picture is not complete.")?;
        let print = imageops::resize(&print, w * times, h * times, FilterType::Triangle);
        let mut paper = GrayImage::from_pixel(width * times / 2, height * times / 2, Luma([blank]));
        imageops::replace(&mut paper, &print, (x * times).into(), (y * times).into());
        Ok::<_, Failure>(paper.into_raw())
    };
    let (light, tint) = taken
        .pixels
        .split_at(taken.width as usize * taken.height as usize);
    let tint = tint.as_chunks::<2>().0;
    let [far, near] = [0, 1].map(|side| lay(tint.iter().map(|tint| tint[side]).collect(), 128, 1));
    let mut pixels = lay(light.to_vec(), 16, 2)?;
    pixels.extend(
        far?.into_iter()
            .zip(near?)
            .flat_map(|(far, near)| [far, near]),
    );
    Ok(Picture {
        width,
        height,
        pixels,
    })
}

#[derive(Default)]
struct Ear {
    rate: Option<u32>,
    heard: usize,
}

impl Ear {
    fn hear(
        &mut self,
        sound: &[Sample],
        rate: u32,
        time: f64,
        mut write: impl FnMut(&[Sample]) -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let own = *self.rate.get_or_insert(rate);
        let turned = (rate != own).then(|| paced(sound, f64::from(rate) / f64::from(own)));
        let sound = turned.as_deref().unwrap_or(sound);
        let due = (time * f64::from(own)) as usize;
        let late = due.saturating_sub(self.heard + sound.len());
        if late > (APART * f64::from(own)) as usize {
            write(&vec![[0.; 2]; late])?;
            self.heard += late;
        }
        self.heard += sound.len();
        write(sound)
    }
}

fn paced(sound: &[Sample], step: f64) -> Vec<Sample> {
    let count = (sound.len() as f64 / step).round() as usize;
    let at = |i: usize| sound[i.min(sound.len() - 1)];
    let made = (0..count).map(|i| {
        let place = i as f64 * step;
        let (a, b, part) = (
            at(place as usize),
            at(place as usize + 1),
            place.fract() as f32,
        );
        [0, 1].map(|side| a[side] + (b[side] - a[side]) * part)
    });
    made.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_of_another_size_lies_whole_in_the_middle_of_a_film() {
        let (light, tint) = ([90; 8 * 16], [[60, 200]; 4 * 8]);
        let taken = Picture {
            width: 8,
            height: 16,
            pixels: [&light[..], tint.as_flattened()].concat(),
        };
        let pixels = fitted(taken, (16, 8)).unwrap().pixels;
        let (light, tint) = pixels.split_at(16 * 8);
        let shows = |x: usize| (6..10).contains(&x);
        for (i, shown) in light.iter().enumerate() {
            assert_eq!(*shown, if shows(i % 16) { 90 } else { 16 });
        }
        for (i, shown) in tint.as_chunks::<2>().0.iter().enumerate() {
            assert_eq!(
                *shown,
                if shows(i % 8 * 2) {
                    [60, 200]
                } else {
                    [128; 2]
                }
            );
        }
    }

    #[test]
    fn a_text_is_whole_after_every_piece() {
        let stage = tempfile::tempdir().unwrap();
        let mut pieces = ["[1]", ",2]", ",3]"].into_iter();
        let mut whole = vec![];
        let coming = iter::from_fn(|| {
            whole.extend(fs::read_to_string(stage.path().join(PAGE)).ok());
            Some(Piece::Text(pieces.next()?.into(), 1))
        });
        let made = made(stage.path(), Path::new("tape.json"));
        let ring = tempfile::tempfile().unwrap();
        assert!(record(stage.path(), &made, coming, &ring).unwrap());
        assert_eq!(whole, ["[1]", "[1,2]", "[1,2,3]"]);
    }

    #[test]
    fn a_recording_left_behind_is_whole_even_if_its_project_is_gone() {
        let around = tempfile::tempdir().unwrap();
        let stage = around.path().join(".gemma-left");
        fs::create_dir(&stage).unwrap();
        let mut wave = Wave::new(&stage, 8000).unwrap();
        wave.write(&[[0.5; 2]; 80]).unwrap();
        drop(wave);
        let goal = around.path().join("gone").join("take.wav");
        fs::write(stage.join(NOTE), goal.to_str().unwrap()).unwrap();
        let (kept, _) = rescue(&stage, Duration::ZERO).unwrap().unwrap();
        assert!(!stage.exists() && !goal.exists());
        let sound = fs::read(&kept).unwrap();
        fs::remove_file(kept).unwrap();
        assert_eq!(
            (sound.len(), &sound[40..44]),
            (44 + 480, &480_u32.to_le_bytes()[..])
        );
    }
}
