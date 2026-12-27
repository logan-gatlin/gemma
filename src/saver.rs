use crate::{
    editor::blank,
    keeping::{Taken, around, aside, carry, discard, location, recordings},
    release,
    saving::{Failure, FilmFormat, Paint, Recorder, Recovery, Wave, filmed, folder, mend, print},
};
use gemma::{Interrupt, Picture, project::moved, sound::Sample};
use gemma_shared::{Stamp, Wary, calm, system, work};
use image::{
    GrayImage, Luma,
    imageops::{self, FilterType},
};
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    io::{self, BufRead, Read as _, Write as _},
    iter,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
    time::{Duration, Instant, SystemTime},
};

const FPS: u32 = 60;
const USUAL: u32 = 48_000;
const APART: f64 = 0.25;
const NEAR: f64 = 0.9;
const PATIENCE: Duration = Duration::from_secs(10);
const REST: Duration = Duration::from_secs(1);

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Order {
    Open(PathBuf),
    Rescue(PathBuf, PathBuf),
    Picture(Option<Place>, f64),
    Sound { size: usize, rate: u32, time: f64 },
    Text(usize, usize),
    Wait(f64),
    Finish(f64),
    Move(PathBuf, PathBuf, bool),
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
    Saved(PathBuf, Option<String>, usize),
    Error(String),
}

fn tell(news: &News) {
    if let Ok(line) = serde_json::to_string(news) {
        let _ = writeln!(io::stdout(), "{line}");
    }
}

fn stands(file: &Path) -> bool {
    file.parent().is_some_and(Path::is_dir)
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct Note {
    goal: PathBuf,
    folder: PathBuf,
    whole: u64,
    end: Vec<u8>,
    file: Option<Stamp>,
    born: Option<SystemTime>,
}

impl Note {
    fn open(&self, made: &Path) -> io::Result<File> {
        let Some(known) = &self.file else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        if !fs::symlink_metadata(made)?.is_file() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let file = File::options().read(true).write(true).open(made)?;
        let stamp = Stamp::opened(&file)?;
        let born = file.metadata()?.created().ok();
        if born != self.born
            || !stamp.same_file(known) && !(born.is_some() && stamp.same_number(known))
        {
            return Err(io::Error::other("This is a different file."));
        }
        Ok(file)
    }

    fn made(&self, stage: &Path) -> PathBuf {
        let mut name = stage.file_name().unwrap_or_default().to_owned();
        name.push(".made");
        self.folder.join(name)
    }

    fn follow(&mut self, from: &Path, to: &Path) {
        self.folder = moved(&self.folder, from, to);
        self.goal = moved(&self.goal, from, to);
    }
}

struct State {
    note: Note,
    moves: usize,
    last: bool,
    warning: Option<String>,
}

struct Recording {
    stage: PathBuf,
    paper: File,
    state: Mutex<State>,
    news: Condvar,
}

type Kept = (PathBuf, Option<String>, usize);

impl Recording {
    fn new(stage: PathBuf, paper: File, note: Note) -> Self {
        let state = State {
            note,
            moves: 0,
            last: true,
            warning: None,
        };
        Self {
            stage,
            paper,
            state: Mutex::new(state),
            news: Condvar::new(),
        }
    }

    fn fresh(goal: PathBuf) -> io::Result<Self> {
        let folder = recordings()?;
        fs::create_dir_all(&folder)?;
        let fresh = blank(&folder)?;
        fresh.as_file().lock()?;
        system::pass_on(fresh.as_file().try_clone()?);
        let (paper, stage) = fresh.keep()?;
        let note = Note {
            goal,
            folder,
            ..Note::default()
        };
        let fresh = Self::new(stage, paper, note);
        let noted = fresh.change(|_| {}).and_then(|()| fresh.paper.sync_all());
        noted.inspect_err(|_| fresh.forget())?;
        Ok(fresh)
    }

    fn left(stage: &Path, patience: Duration) -> io::Result<Self> {
        if !fs::symlink_metadata(stage)?.is_file() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut paper = File::options().read(true).write(true).open(stage)?;
        let end = Instant::now() + patience;
        while let Err(error) = paper.try_lock() {
            if Instant::now() >= end {
                return Err(error.into());
            }
            thread::sleep(Duration::from_millis(20));
        }
        let mut text = vec![];
        paper.read_to_end(&mut text)?;
        let mut notes = serde_json::Deserializer::from_slice(&text).into_iter::<Note>();
        let note = notes.next().ok_or(io::ErrorKind::InvalidData)??;
        Ok(Self::new(stage.to_owned(), paper, note))
    }

    fn resume(&self, goal: Option<&Path>) -> Result<File, String> {
        let mut note = self.look(|state| state.note.clone());
        let old = note.made(&self.stage);
        if let Some(goal) = goal {
            let from = around(&note.goal).to_owned();
            note.follow(&from, around(goal));
            note.goal = goal.to_owned();
        }
        let mut made = note.made(&self.stage);
        let file = match note.open(&made) {
            Ok(file) => file,
            Err(error) if made != old => {
                let file = note.open(&old).map_err(|other| {
                    format!(
                        "Gemma cannot recover the recording from {} ({error}) or {} ({other}).",
                        made.display(),
                        old.display()
                    )
                })?;
                note.folder = around(&old).to_owned();
                made = old;
                file
            }
            Err(error) => {
                return Err(format!(
                    "Gemma cannot recover the recording from {} ({error}).",
                    made.display()
                ));
            }
        };
        let trouble =
            |error: io::Error| format!("The recording is still in {} ({error}).", made.display());
        if goal.is_some() {
            self.change(|state| state.note = note)
                .and_then(|()| self.paper.sync_all())
                .map_err(trouble)?;
        }
        let mut known = Stamp::opened(&file).map_err(trouble)?;
        loop {
            thread::sleep(REST);
            let now = Stamp::opened(&file).map_err(trouble)?;
            if now.same_version(&known) {
                return Ok(file);
            }
            known = now;
        }
    }

    fn look<T>(&self, look: impl FnOnce(&State) -> T) -> T {
        look(&self.state.lock().unwrap())
    }

    fn goal(&self) -> PathBuf {
        self.look(|state| state.note.goal.clone())
    }

    fn made(&self) -> PathBuf {
        self.look(|state| state.note.made(&self.stage))
    }

    fn change(&self, change: impl FnOnce(&mut State)) -> io::Result<()> {
        let mut state = self.state.lock().unwrap();
        change(&mut state);
        self.news.notify_all();
        let mut text = serde_json::to_vec(&state.note)?;
        text.push(b'\n');
        system::write_at(&self.paper, &text, 0)
    }

    fn now(&self) -> PathBuf {
        let gone = |state: &mut State| !state.last && !stands(&state.note.goal);
        let state = self.state.lock().unwrap();
        let (mut state, end) = self.news.wait_timeout_while(state, PATIENCE, gone).unwrap();
        state.last |= end.timed_out();
        state.note.goal.clone()
    }

    fn steady<T>(&self, act: impl Fn(&Path, &Path) -> io::Result<T>) -> io::Result<T> {
        loop {
            let (goal, made) = (self.now(), self.made());
            let there = || stands(&goal) && stands(&made);
            let stood = there();
            let done = act(&goal, &made);
            if done.is_ok() || self.now() == goal && there() == stood {
                return done;
            }
        }
    }

    fn begin(&self, home: &Path) -> Result<File, String> {
        let goal = self.goal();
        if let Err(error) = folder(&goal)
            && home.is_dir()
            && self.goal() == goal
        {
            return Err(sentence(&*error, around(&goal)));
        }
        let begun = self.steady(|goal, made| {
            if stands(goal) && !Stamp::same_volume(around(goal), around(made))? {
                self.change(|state| state.note.folder = around(&state.note.goal).to_owned())?;
            }
            self.look(|state| File::create_new(state.note.made(&self.stage)))
        });
        let made = begun.map_err(|e| sentence(&e, around(&self.made())))?;
        self.remember(&made)
            .inspect_err(|_| discard(&made, &self.made()))
            .map_err(|e| sentence(&e, around(&self.made())))?;
        Ok(made)
    }

    fn remember(&self, made: &File) -> io::Result<()> {
        let born = made.metadata()?.created().ok();
        let stamp = Stamp::opened(made)?;
        self.change(|state| {
            state.note.file = Some(stamp);
            state.note.born = born;
        })?;
        self.paper.sync_all()
    }

    fn put(&self, file: &File) -> io::Result<(PathBuf, usize)> {
        self.steady(|goal, made| {
            let hold = || {
                let state = self.state.lock().unwrap();
                let stays = state.note.goal == goal;
                stays.then_some(state).ok_or(io::ErrorKind::NotFound.into())
            };
            carry(file, made, goal, &Taken::Next, hold).map(|(kept, _, state)| (kept, state.moves))
        })
    }

    fn deliver(&self, mut file: File, error: Option<String>) -> Result<Option<Kept>, String> {
        let part = error.is_some();
        let mut said = error.unwrap_or_default();
        let note = self.look(|state| state.note.clone());
        let result = mend(&mut file, &ending(&note.goal), note.whole, &note.end, part);
        let stays = |said: &str| {
            let mut made = self.made();
            if !Stamp::opened(&file).is_ok_and(|stamp| stamp.is_at(&made)) {
                let backup = self.stage.with_extension("made");
                let (kept, _, ()) =
                    carry(&file, &made, &backup, &Taken::Next, || Ok(())).map_err(|error| {
                        format!(
                            "{said} Gemma could not keep the recording in {} ({error}).",
                            backup.display()
                        )
                    })?;
                made = kept;
            }
            let still = format!("{said} The recording is still in {}.", location(&made));
            Err(still.trim_start().to_owned())
        };
        match result {
            Ok(Recovery::Ready) => {}
            Ok(Recovery::Unplayable) => {
                let remaining = stays(&format!("{said} There is no complete picture to play."));
                self.forget();
                return remaining;
            }
            Ok(Recovery::Empty) => {
                discard(&file, &self.made());
                self.forget();
                return if said.is_empty() { Ok(None) } else { Err(said) };
            }
            Err(error) => {
                return stays(&format!(
                    "{said} {}",
                    sentence(&error, around(&self.made()))
                ));
            }
        }
        let (kept, moves) = match self.put(&file) {
            Ok(kept) => kept,
            Err(error) => {
                let goal = self.goal();
                if said.is_empty() {
                    said = sentence(&error, around(&goal));
                }
                let Ok(kept) = aside(&file, &self.made(), &goal) else {
                    return stays(&said);
                };
                (kept, self.look(|state| state.moves))
            }
        };
        self.forget();
        if let Some(warning) = self.look(|state| state.warning.clone()) {
            said = format!("{warning} {said}");
        }
        let words = (part || !said.is_empty()).then(|| {
            let part = if part { "first part of the " } else { "" };
            let words = format!(
                "The {part}recording is saved as {}. {said}",
                location(&kept)
            );
            words.trim_end().to_owned()
        });
        Ok(Some((kept, words, moves)))
    }

    fn forget(&self) {
        discard(&self.paper, &self.stage);
    }
}

pub fn recover() -> Vec<release::Note> {
    let warn = |said| release::Note::new("Recording", said);
    let stages = match recordings().and_then(fs::read_dir) {
        Ok(stages) => stages,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return vec![],
        Err(error) => return vec![warn(format!("Gemma cannot look for recordings ({error})."))],
    };
    let mut notes = vec![];
    for entry in stages {
        let stage = match entry {
            Ok(entry) => entry.path(),
            Err(error) => {
                notes.push(warn(format!(
                    "Gemma cannot look for a recording ({error})."
                )));
                continue;
            }
        };
        let name = stage.file_name().unwrap_or_default().to_string_lossy();
        if stage.extension().is_some() || !name.starts_with(".gemma-") {
            continue;
        }
        match rescue(&stage, None) {
            Ok(Some((_, Some(said), _))) | Err(said) => notes.push(warn(said)),
            _ => {}
        }
    }
    notes
}

fn attend(recording: &Arc<Recording>) -> mpsc::Receiver<Piece> {
    let (send, pieces) = mpsc::channel();
    let recording = recording.clone();
    recording.state.lock().unwrap().last = false;
    thread::spawn(move || {
        let (mut orders, mut send) = (io::stdin().lock(), Some(send));
        while let Ok(Some(piece)) = listen(&mut orders) {
            if let Piece::Order(Order::Move(from, to, copied)) = &piece {
                if *copied {
                    let mut state = recording.state.lock().unwrap();
                    state.last = state.last || state.note.goal.starts_with(from);
                    recording.news.notify_all();
                } else if let Err(error) = recording.change(|state| {
                    state.note.follow(from, to);
                    state.moves += 1;
                }) {
                    recording.state.lock().unwrap().warning = Some(format!(
                        "Gemma could not update the recording note {} ({error}).",
                        recording.stage.display()
                    ));
                }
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
        recording.state.lock().unwrap().last = true;
        recording.news.notify_all();
    });
    pieces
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
    let Ok(Some(Piece::Order(first))) = listen(&mut io::stdin().lock()) else {
        return 1;
    };
    let kept = work(|| match &first {
        Order::Open(file) => save(placed(file, &home), &home, &ring),
        Order::Rescue(stage, file) => rescue(stage, Some(&placed(file, &home))),
        _ => Ok(None),
    });
    tell(&match kept {
        Ok(Some((kept, words, moves))) => News::Saved(kept, words, moves),
        Ok(None) => News::Error("There was nothing to save.".into()),
        Err(said) => News::Error(said),
    });
    0
}

fn rescue(stage: &Path, goal: Option<&Path>) -> Result<Option<Kept>, String> {
    let patience = if goal.is_some() {
        PATIENCE
    } else {
        Duration::ZERO
    };
    let left = match Recording::left(stage, patience) {
        Ok(left) => left,
        Err(error)
            if goal.is_none()
                && matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::NotFound
                ) =>
        {
            return Ok(None);
        }
        Err(error) => {
            let made = stage.with_extension("made");
            let mut place = made.display().to_string();
            if let Some(goal) = goal {
                let local = around(goal).join(made.file_name().unwrap_or_default());
                place = format!("{} or {place}", local.display());
            }
            return Err(format!(
                "Gemma cannot read the recording note {} ({error}). Look for the recording in {place}.",
                stage.display()
            ));
        }
    };
    let made = left.resume(goal)?;
    let left = Arc::new(left);
    if goal.is_some() {
        attend(&left);
    }
    left.deliver(made, Some(String::new()))
}

fn save(goal: PathBuf, home: &Path, ring: &File) -> Result<Option<Kept>, String> {
    let folder = recordings().unwrap_or_default();
    let recording = Recording::fresh(goal).map_err(|error| sentence(&error, &folder))?;
    let recording = Arc::new(recording);
    let pieces = attend(&recording);
    let made = recording.begin(home).inspect_err(|_| recording.forget())?;
    tell(&News::Stage(recording.stage.clone()));
    let coming = iter::from_fn(|| calm(|| pieces.recv()).ok());
    let done = record(&recording, &made, coming, ring);
    let said = done.map_err(|error| sentence(&*error, around(&recording.made())));
    recording.deliver(made, said.err())
}

fn placed(file: &Path, home: &Path) -> PathBuf {
    match (env::var_os("GEMMA_SAVES"), file.strip_prefix(home)) {
        (Some(folder), Ok(inner)) => {
            let file = Path::new(&folder).join(inner);
            let _ = fs::create_dir_all(around(&file));
            file
        }
        _ => file.to_owned(),
    }
}

fn ending(file: &Path) -> String {
    let ending = file.extension().unwrap_or_default();
    ending.to_string_lossy().to_lowercase()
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

fn sentence(error: &(dyn std::error::Error + 'static), folder: &Path) -> String {
    let folder = folder.display();
    let kind = error.downcast_ref::<io::Error>().map(io::Error::kind);
    match kind {
        Some(io::ErrorKind::StorageFull) => format!("The disk with {folder} is full."),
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

fn record(
    recording: &Recording,
    made: &File,
    mut pieces: impl Iterator<Item = Piece>,
    ring: &File,
) -> Result<(), Failure> {
    let ending = ending(&recording.goal());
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
    match &*ending {
        "mp4" => {
            let mut film =
                recording.steady(|_, path| Shoot::new((made.try_clone()?, path.into())))?;
            let shot = pieces.try_for_each(|piece| {
                film.recorder.place = recording.made();
                match piece {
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
                    Piece::Order(Order::Wait(time)) => film.wait(time),
                    Piece::Order(Order::Finish(time)) => film.wait(time.max(1. / f64::from(FPS))),
                    _ => Ok(()),
                }
            });
            let done = shot.and_then(|()| film.recorder.finish());
            if done.is_err() {
                film.recorder.close();
            }
            done
        }
        "wav" => {
            let (mut made, mut wave) = (Some(made.try_clone()?), None);
            let mut ear = Ear::default();
            for piece in pieces {
                if let Piece::Sound(sound, rate, time) = piece {
                    if let Some(made) = made.take() {
                        wave = Some(Wave::new(made, rate)?);
                    }
                    let Some(wave) = &mut wave else { continue };
                    ear.hear(&sound, rate, time, |sound| Ok(wave.write(sound)?))?;
                }
            }
            Ok(wave.map_or(Ok(()), |mut wave| wave.finish())?)
        }
        _ => {
            let mut page = Wary(made);
            for piece in pieces {
                let (words, end, still) = match piece {
                    Piece::Order(Order::Picture(Some(taken), _)) => {
                        (print(&look(&taken)?, ending.as_ref())?, 0, true)
                    }
                    Piece::Text(words, end) => (words, end, false),
                    _ => continue,
                };
                let (words, end) = words.split_at(words.len().saturating_sub(end));
                page.write_all(words)?;
                recording.change(|State { note, .. }| {
                    note.whole += words.len() as u64;
                    note.end = end.to_vec();
                })?;
                if still {
                    break;
                }
            }
            Ok(())
        }
    }
}

struct Shoot {
    recorder: Recorder,
    made: u32,
}

impl Shoot {
    fn new(made: (File, PathBuf)) -> io::Result<Self> {
        let film = FilmFormat {
            fps: FPS,
            size: None,
            rate: USUAL,
            live: true,
        };
        let stop = Interrupt::default();
        let recorder = Recorder::new(film, &stop, made, Duration::ZERO)?;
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

    fn begun(folder: &Path, name: &str) -> (Recording, File) {
        let (paper, stage) = blank(folder).unwrap().keep().unwrap();
        let note = Note {
            goal: folder.join(name),
            folder: folder.to_owned(),
            ..Note::default()
        };
        let begun = Recording::new(stage, paper, note);
        let made = File::create_new(begun.made()).unwrap();
        begun.remember(&made).unwrap();
        (begun, made)
    }

    fn again(begun: Recording) -> Result<Option<Kept>, String> {
        let stage = begun.stage.clone();
        drop(begun);
        let left = Recording::left(&stage, Duration::ZERO).unwrap();
        let file = left.resume(None)?;
        left.deliver(file, Some(String::new()))
    }

    fn files(folder: &Path) -> Vec<String> {
        let files = fs::read_dir(folder).unwrap().map(|file| file.unwrap());
        let mut files: Vec<_> = files
            .map(|file| file.file_name().into_string().unwrap())
            .collect();
        files.sort();
        files
    }

    #[test]
    fn a_tape_that_breaks_off_inside_a_value_ends_with_the_one_before() {
        let folder = tempfile::tempdir().unwrap();
        let (begun, made) = begun(folder.path(), "tape.json");
        let ring = tempfile::tempfile().unwrap();
        let pieces = ["[1]", ",2]"].map(|piece| Piece::Text(piece.into(), 1));
        record(&begun, &made, pieces.into_iter(), &ring).unwrap();
        let mut made = File::options().append(true).open(begun.made()).unwrap();
        made.write_all(b",[3, 3, 3").unwrap();
        again(begun).unwrap().unwrap();
        assert_eq!(files(folder.path()), ["tape.json"]);
        let tape = fs::read_to_string(folder.path().join("tape.json")).unwrap();
        assert_eq!(tape, "[1,2]");
    }

    #[test]
    fn a_recording_left_behind_spares_what_is_not_its_own() {
        let folder = tempfile::tempdir().unwrap();
        let take = folder.path().join("take.wav");
        fs::write(&take, "another").unwrap();
        let (begun, made) = begun(folder.path(), "take.wav");
        let mut wave = Wave::new(made, 8000).unwrap();
        wave.write(&[[0.5; 2]; 80]).unwrap();
        drop(wave);
        let (_, told, _) = again(begun).unwrap().unwrap();
        let saved = folder.path().join("take 2.wav");
        let first = format!(
            "The first part of the recording is saved as {}.",
            saved.display()
        );
        assert_eq!(told.unwrap(), first);
        let sound = fs::read(saved).unwrap();
        assert_eq!(
            (sound.len(), &sound[40..44]),
            (44 + 480, &480_u32.to_le_bytes()[..])
        );
        assert_eq!(fs::read(take).unwrap(), b"another");
        assert_eq!(files(folder.path()), ["take 2.wav", "take.wav"]);
    }

    #[test]
    fn a_film_with_only_headers_is_kept_but_not_called_saved() {
        let folder = tempfile::tempdir().unwrap();
        let (begun, mut made) = begun(folder.path(), "take.mp4");
        let (place, stage) = (begun.made(), begun.stage.clone());
        let headers = b"\0\0\0\x10mdat\0\0\0\x08ftyp\0\0\0\x08moov";
        made.write_all(headers).unwrap();
        let said = again(begun).unwrap_err();
        assert!(
            said.contains("no complete picture") && said.contains(&place.display().to_string())
        );
        assert_eq!(fs::read(place).unwrap(), headers);
        assert!(!stage.exists());
        assert!(!folder.path().join("take.mp4").exists());
    }

    #[test]
    fn a_recording_that_lost_its_end_stays_as_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let (begun, mut made) = begun(folder.path(), "tape.json");
        let (stage, place) = (begun.stage.clone(), begun.made());
        made.write_all(b"[1,").unwrap();
        let changed = begun.change(|State { note, .. }| {
            note.whole = 5;
            note.end = b"]".into();
        });
        changed.unwrap();
        assert!(again(begun).is_err());
        assert_eq!(fs::read(place).unwrap(), b"[1,");
        assert!(stage.exists() && !folder.path().join("tape.json").exists());
    }

    #[test]
    fn recovery_leaves_links_and_files_from_another_time_alone() {
        let folder = tempfile::tempdir().unwrap();
        let (begun, _) = begun(folder.path(), "tape.json");
        let (stage, made) = (begun.stage.clone(), begun.made());
        begun
            .change(|state| {
                state.note.whole = 1;
                state.note.born = Some(SystemTime::UNIX_EPOCH);
            })
            .unwrap();
        drop(begun);
        let mine = folder.path().join("mine.txt");
        fs::write(&mine, "mine").unwrap();
        fs::remove_file(&made).unwrap();
        system::link(&mine, &made).unwrap();
        let left = Recording::left(&stage, Duration::ZERO).unwrap();
        assert!(left.resume(None).is_err());
        assert_eq!(fs::read(mine).unwrap(), b"mine");
        assert!(made.exists() && stage.exists());
        fs::remove_file(&made).unwrap();
        fs::write(&made, "someone else's text").unwrap();
        if fs::metadata(&made).unwrap().created().is_ok() {
            assert!(left.resume(None).is_err());
        }
        assert_eq!(fs::read(&made).unwrap(), b"someone else's text");
    }
}
