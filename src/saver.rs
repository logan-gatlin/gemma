use crate::{
    editor::blank,
    keeping::{Taken, around, carry, discard, location, recordings},
    release,
    saving::{
        Failure, FilmFormat, Paint, Paper, Recorder, Recovery, Wave, destination, filmed, folder,
        mend, print,
    },
};
use gemma::{
    FrameRate, Interrupt, Picture,
    project::moved,
    sound::{RATE, Sample},
};
use gemma_shared::{Stamp, Wary, calm, system, work};
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    io::{self, BufRead, Write as _},
    iter,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
    time::{Duration, Instant, SystemTime},
};

const FPS: u32 = 60;
const NEAR: f64 = 0.9;
const PATIENCE: Duration = Duration::from_secs(10);
const REST: Duration = Duration::from_secs(1);

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Order {
    Open(PathBuf, bool, Option<FrameRate>),
    Publish(bool),
    Rescue(PathBuf, PathBuf),
    Picture(Option<Place>, f64),
    Sound(usize),
    Text(usize, usize),
    Stored(u64, usize, Option<usize>),
    Wait(f64),
    Finish(f64, bool),
    Move(PathBuf, PathBuf, bool),
}

#[derive(Deserialize)]
struct Place {
    slot: u32,
    at: u64,
    width: u32,
    height: u32,
    format: Paint,
    paper: Option<Paper>,
}

enum Piece {
    Order(Order),
    Sound(Vec<Sample>),
    Text(Vec<u8>, usize),
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum News {
    Wrote(bool),
    Free(u32),
    Stage(PathBuf),
    Ready(bool),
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
    saved: Option<(PathBuf, String)>,
    publishing: Option<(PathBuf, Stamp)>,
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
        if let Some((file, _)) = &mut self.publishing {
            *file = moved(file, from, to);
        }
    }
}

struct State {
    note: Note,
    moves: usize,
    last: bool,
    publish: Option<bool>,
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
            publish: None,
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
        let paper = File::options().read(true).write(true).open(stage)?;
        let end = Instant::now() + patience;
        while let Err(error) = paper.try_lock() {
            if Instant::now() >= end {
                return Err(error.into());
            }
            thread::sleep(Duration::from_millis(20));
        }
        let mut note = None;
        for line in io::BufReader::new(&paper).split(b'\n') {
            if let Ok(update) = serde_json::from_slice(&line?) {
                note = Some(update);
            }
        }
        let note = note.ok_or(io::ErrorKind::InvalidData)?;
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
        self.append(&state.note)
    }

    fn append(&self, note: &Note) -> io::Result<()> {
        let mut text = vec![b'\n'];
        serde_json::to_writer(&mut text, note)?;
        text.push(b'\n');
        system::write_at(&self.paper, &text, self.paper.metadata()?.len())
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
            let create = || self.look(|state| File::create_new(state.note.made(&self.stage)));
            if stands(goal) && !Stamp::same_volume(around(goal), around(made))? {
                if cfg!(windows)
                    && goal.starts_with(home)
                    && let Some(parent) = home.parent()
                    && Stamp::same_volume(parent, around(goal)).unwrap_or(false)
                {
                    self.change(|state| state.note.folder = parent.to_owned())?;
                    if let Ok(file) = create() {
                        return Ok(file);
                    }
                }
                self.change(|state| state.note.folder = around(&state.note.goal).to_owned())?;
            }
            create()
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

    fn put(
        &self,
        file: &File,
        whole: bool,
        elsewhere: Option<&Path>,
    ) -> io::Result<(PathBuf, usize)> {
        self.steady(|goal, made| {
            let mut target = destination(goal, whole);
            if let Some(folder) = elsewhere {
                target = folder.join(target.file_name().unwrap_or_default());
            }
            for name in gemma_shared::numbered(&target, true) {
                let path = target.with_file_name(name);
                if path.try_exists()? {
                    continue;
                }
                let hold = |draft: &File| {
                    let mut state = self.state.lock().unwrap();
                    if state.note.goal != goal {
                        return Err(io::ErrorKind::NotFound.into());
                    }
                    state.note.publishing = Some((path.clone(), Stamp::opened(draft)?));
                    self.append(&state.note)?;
                    self.paper.sync_all()?;
                    Ok(state)
                };
                match carry(file, made, &path, &Taken::Refuse, hold) {
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                    done => return done.map(|(kept, _, state)| (kept, state.moves)),
                }
            }
            unreachable!()
        })
    }

    fn deliver(
        &self,
        mut file: File,
        error: Option<String>,
        announce: bool,
    ) -> Result<Option<Kept>, String> {
        let part = error.is_some();
        let mut said = error.unwrap_or_default();
        let note = self.look(|state| state.note.clone());
        let ending = ending(&note.goal);
        let result = mend(&mut file, &ending, note.whole, &note.end, part);
        let stays = |said: &str| {
            let mut made = self.made();
            if !Stamp::opened(&file).is_ok_and(|stamp| stamp.is_at(&made)) {
                let backup = self.stage.with_extension("made");
                let (kept, _, ()) = carry(&file, &made, &backup, &Taken::Next, |_| Ok(()))
                    .map_err(|error| {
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
                return stays(&format!("{said} There is no complete picture to play."));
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
        let (kept, moves) = match self.put(&file, !part, None) {
            Ok(kept) => kept,
            Err(error) => {
                let goal = destination(&self.goal(), !part);
                if said.is_empty() {
                    said = sentence(&error, around(&goal));
                }
                let Some(kept) = crate::editor::projects().and_then(|folder| {
                    fs::create_dir_all(&folder).ok()?;
                    self.put(&file, !part, Some(&folder)).ok()
                }) else {
                    return stays(&said);
                };
                kept
            }
        };
        if let Some(warning) = self.look(|state| state.warning.clone()) {
            said = format!("{warning} {said}");
        }
        let words = (part || !said.is_empty()).then(|| {
            let what = match ending.as_str() {
                "mp4" => "film",
                "wav" => "sound",
                _ => "recording",
            };
            let part = if part { " up to there" } else { "" };
            let words = format!("The {what}{part} is saved as {}. {said}", location(&kept));
            words.trim_end().to_owned()
        });
        if announce && let Some(message) = &words {
            self.change(|state| state.note.saved = Some((kept.clone(), message.clone())))
                .and_then(|()| self.paper.sync_all())
                .map_err(|error| format!("{message} {error}"))?;
        } else {
            self.forget();
        }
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
            if let Piece::Order(Order::Publish(whole)) = piece {
                recording.state.lock().unwrap().publish = Some(whole);
                break;
            }
            if let Piece::Order(Order::Move(from, to, copied)) = &piece {
                if *copied {
                    let mut state = recording.state.lock().unwrap();
                    state.last = state.last || state.note.goal.starts_with(from);
                    recording.news.notify_all();
                } else if let Err(error) = recording
                    .change(|state| {
                        state.note.follow(from, to);
                        state.moves += 1;
                    })
                    .and_then(|()| recording.paper.sync_all())
                {
                    recording.state.lock().unwrap().warning = Some(format!(
                        "Gemma could not update the recording note {} ({error}).",
                        recording.stage.display()
                    ));
                }
                continue;
            }
            let last = matches!(piece, Piece::Order(Order::Finish(..)));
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

pub fn writing<T>(file: &File, write: impl FnOnce() -> T) -> T {
    if env::args_os().nth(1).as_deref() != Some("save".as_ref()) {
        return write();
    }
    thread::scope(|scope| {
        let (stop, wait) = mpsc::channel::<()>();
        scope.spawn(move || {
            let mut size = 0;
            while wait.recv_timeout(Duration::from_millis(100))
                == Err(mpsc::RecvTimeoutError::Timeout)
            {
                if let Ok(info) = file.metadata()
                    && info.len() > size
                {
                    size = info.len();
                    tell(&News::Wrote(true));
                }
            }
        });
        let result = write();
        drop(stop);
        result
    })
}

pub fn command() -> i32 {
    let mut words = env::args_os().skip(2).map(PathBuf::from);
    let (Some(home), Some(ring)) = (words.next(), words.next()) else {
        return 1;
    };
    let Ok(ring) = gemma_shared::open(&ring) else {
        return 1;
    };
    let _stage = gemma_shared::perform();
    let Ok(Some(Piece::Order(first))) = listen(&mut io::stdin().lock()) else {
        return 1;
    };
    let kept = work(|| match &first {
        Order::Open(file, audio, fps) => save(placed(file, &home), &home, &ring, *audio, *fps),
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
    if let Some((file, message)) = left.look(|state| {
        state.note.saved.clone().or_else(|| {
            let (file, stamp) = state.note.publishing.as_ref()?;
            stamp.is_at(file).then(|| {
                (
                    file.clone(),
                    format!("The recording is saved as {}.", location(file)),
                )
            })
        })
    }) {
        if goal.is_none() {
            left.forget();
        }
        return Ok(Some((file, Some(message), 0)));
    }
    let made = left.resume(goal)?;
    let left = Arc::new(left);
    if goal.is_some() {
        attend(&left);
    }
    left.deliver(made, Some(String::new()), goal.is_some())
}

fn save(
    goal: PathBuf,
    home: &Path,
    ring: &File,
    audio: bool,
    fps: Option<FrameRate>,
) -> Result<Option<Kept>, String> {
    let folder = recordings().unwrap_or_default();
    let recording = Recording::fresh(goal).map_err(|error| sentence(&error, &folder))?;
    let recording = Arc::new(recording);
    let pieces = attend(&recording);
    let made = recording.begin(home).inspect_err(|_| recording.forget())?;
    tell(&News::Stage(recording.stage.clone()));
    let mut complete = false;
    let coming = iter::from_fn(|| calm(|| pieces.recv()).ok()).inspect(|piece| {
        if let Piece::Order(Order::Finish(_, whole)) = piece {
            complete = *whole;
        }
    });
    let done = writing(&made, || {
        record(&recording, &made, coming, ring, audio, fps)
    });
    let error = done
        .err()
        .map(|error| sentence(&*error, around(&recording.made())));
    if fps.is_some() {
        tell(&News::Ready(true));
        let publish = calm(|| {
            let state = recording.state.lock().unwrap();
            recording
                .news
                .wait_while(state, |state| !state.last)
                .unwrap()
                .publish
        });
        complete &= publish == Some(true);
    }
    recording.deliver(made, error.or_else(|| (!complete).then(String::new)), true)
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

fn samples(bytes: &[u8]) -> Piece {
    let numbers = bytes.as_chunks::<8>().0.iter().map(|frame| {
        let [left, right] = [0, 4].map(|at| frame[at..at + 4].try_into());
        [left, right].map(|side| side.map_or(0., f32::from_le_bytes))
    });
    Piece::Sound(numbers.collect())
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
        Order::Sound(size) => samples(&bytes(size)?),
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
    pieces: impl Iterator<Item = Piece>,
    ring: &File,
    audio: bool,
    fps: Option<FrameRate>,
) -> Result<(), Failure> {
    let ending = ending(&recording.goal());
    let mut pieces = pieces.map(|piece| match piece {
        Piece::Order(Order::Stored(at, size, end)) => {
            let bytes = gemma_shared::read(ring, at, size)?;
            Ok(match end {
                Some(end) => Piece::Text(bytes, end),
                None => samples(&bytes),
            })
        }
        _ => Ok::<_, io::Error>(piece),
    });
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
            let mut film = recording
                .steady(|_, path| Shoot::new((made.try_clone()?, path.into()), audio, fps))?;
            let mut end = None;
            let shot = pieces.try_for_each(|piece| {
                film.recorder.place = recording.made();
                match piece? {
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
                    Piece::Sound(sound) => film.recorder.record(&sound),
                    Piece::Order(Order::Wait(time)) => film.wait(time),
                    Piece::Order(Order::Finish(time, _)) => {
                        end = fps.map(|_| time);
                        film.wait(end.unwrap_or_else(|| time.max(1. / f64::from(FPS))))
                    }
                    _ => Ok(()),
                }
            });
            let done = shot.and_then(|()| film.recorder.finish(end));
            if done.is_err() {
                film.recorder.close();
            }
            done
        }
        "wav" => {
            let mut wave = Wave::new(made.try_clone()?, RATE)?;
            for piece in pieces {
                if let Piece::Sound(sound) = piece? {
                    wave.write(&sound)?;
                }
            }
            Ok(wave.finish()?)
        }
        _ => {
            let mut page = Wary(made);
            for piece in pieces {
                let (whole, end) = match piece? {
                    Piece::Order(Order::Picture(Some(taken), _)) => {
                        print(
                            &look(&taken)?,
                            ending.as_ref(),
                            taken.paper.unwrap_or_default(),
                            &mut page,
                        )?;
                        page.flush()?;
                        (made.metadata()?.len(), vec![])
                    }
                    Piece::Text(words, end) => {
                        let (words, end) = words.split_at(words.len().saturating_sub(end));
                        page.write_all(words)?;
                        (
                            recording.look(|state| state.note.whole) + words.len() as u64,
                            end.to_vec(),
                        )
                    }
                    _ => continue,
                };
                recording.change(|State { note, .. }| {
                    note.whole = whole;
                    note.end = end;
                })?;
            }
            Ok(())
        }
    }
}

struct Shoot {
    recorder: Recorder,
    made: u32,
    fps: Option<FrameRate>,
    next: Option<Option<Picture>>,
}

impl Shoot {
    fn new(made: (File, PathBuf), audio: bool, fps: Option<FrameRate>) -> io::Result<Self> {
        let film = FilmFormat {
            fps: fps.unwrap_or_default(),
            size: None,
            alpha: false,
            audio,
            live: fps.is_none(),
        };
        let stop = Interrupt::default();
        let recorder = Recorder::new(film, &stop, made)?;
        Ok(Self {
            recorder,
            made: 0,
            fps,
            next: None,
        })
    }

    fn wait(&mut self, time: f64) -> Result<(), Failure> {
        let until = match self.fps {
            Some(fps) => u32::try_from(fps.before(Duration::from_secs_f64(time)))?,
            None => (time * f64::from(FPS)).round() as u32,
        };
        while self.made < until {
            if let Some(taken) = self.next.take() {
                self.recorder.change(taken)?;
            }
            self.recorder.hold()?;
            self.made += 1;
        }
        Ok(())
    }

    fn see(&mut self, taken: Option<Picture>, time: f64) -> Result<(), Failure> {
        if self.fps.is_some() {
            self.wait(time)?;
            self.next = Some(taken);
            return Ok(());
        }
        let time = if self.made == 0 { 0. } else { time };
        let ahead = f64::from(self.made) - time * f64::from(FPS);
        if ahead > NEAR {
            return self.recorder.change(taken);
        }
        if ahead < -NEAR {
            self.wait(time)?;
        }
        self.made += 1;
        self.recorder.expose(taken)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        left.deliver(file, Some(String::new()), false)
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
        record(&begun, &made, pieces.into_iter(), &ring, false, None).unwrap();
        let mut made = File::options().append(true).open(begun.made()).unwrap();
        made.write_all(b",[3, 3, 3").unwrap();
        again(begun).unwrap().unwrap();
        assert_eq!(files(folder.path()), ["tape unfinished.json"]);
        let tape = fs::read_to_string(folder.path().join("tape unfinished.json")).unwrap();
        assert_eq!(tape, "[1,2]");
    }

    #[test]
    fn a_whole_picture_survives_an_interrupted_note() {
        let folder = tempfile::tempdir().unwrap();
        let png = include_bytes!("../libraries/basics/groups/Crossfade/picture.png");
        for torn in [false, true] {
            let (begun, mut made) = begun(folder.path(), "still.png");
            made.write_all(png).unwrap();
            if torn {
                let mut paper = File::options().append(true).open(&begun.stage).unwrap();
                paper.write_all(b"{\"goal\":").unwrap();
            }
            let (kept, _, _) = again(begun).unwrap().unwrap();
            assert_eq!(fs::read(kept).unwrap(), png);
        }
    }

    #[test]
    fn a_note_finds_the_numbered_file_after_publication() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("take.csv"), "mine").unwrap();
        let (begun, mut made) = begun(folder.path(), "take.csv");
        let stage = begun.stage.clone();
        made.write_all(b"one").unwrap();
        let (file, _) = begun.put(&made, true, None).unwrap();
        drop(begun);
        let (kept, _, _) = rescue(&stage, None).unwrap().unwrap();
        assert_eq!(kept, file);
        assert_eq!(fs::read(file).unwrap(), b"one");
        assert_eq!(files(folder.path()), ["take 2.csv", "take.csv"]);
    }

    #[test]
    fn a_rescued_recording_is_reported_once_on_reopening() {
        let folder = tempfile::tempdir().unwrap();
        let (begun, mut made) = begun(folder.path(), "take.json");
        let stage = begun.stage.clone();
        made.write_all(b"[1]").unwrap();
        begun.change(|state| state.note.whole = 3).unwrap();
        let kept = begun
            .deliver(made, Some(String::new()), true)
            .unwrap()
            .unwrap();
        drop(begun);
        assert_eq!(fs::read(&kept.0).unwrap(), b"[1]");
        assert_eq!(rescue(&stage, None).unwrap().unwrap(), kept);
        assert!(rescue(&stage, None).unwrap().is_none());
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
        let saved = folder.path().join("take unfinished.wav");
        let first = format!("The sound up to there is saved as {}.", saved.display());
        assert_eq!(told.unwrap(), first);
        let sound = fs::read(saved).unwrap();
        assert_eq!(
            (sound.len(), &sound[40..44]),
            (44 + 480, &480_u32.to_le_bytes()[..])
        );
        assert_eq!(fs::read(take).unwrap(), b"another");
        assert_eq!(files(folder.path()), ["take unfinished.wav", "take.wav"]);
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
        assert!(stage.exists());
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
