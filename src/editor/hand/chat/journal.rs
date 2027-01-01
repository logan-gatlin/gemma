use super::{Attachment, Id, Message};
use crate::mcp::Talk;
use futures::channel::oneshot;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock, PoisonError,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc,
    },
    thread,
    time::Duration,
};

const MESSAGES: &str = "messages.jsonl";
const AGAIN: Duration = Duration::from_millis(500);
const TRIES: usize = 10;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Line {
    Say(Box<Message>),
    Read(Id),
    Done(Id, usize),
    Steps(Id, Vec<String>),
    End(Id, usize, Option<String>),
    Gone(Id),
    Last(String),
    Unread(bool),
    Talk(Option<String>, PathBuf),
}

#[derive(Default)]
pub struct Past {
    pub messages: Vec<Message>,
    pub last: String,
    pub unread: bool,
    pub lost: bool,
    pub talk: Option<Talk>,
    folder: PathBuf,
}

pub struct Folder {
    path: Mutex<PathBuf>,
    fails: AtomicBool,
}

#[derive(Clone)]
pub struct Place(Arc<Folder>);

impl Place {
    pub fn at(path: PathBuf) -> Self {
        Self(Arc::new(Folder {
            path: path.into(),
            fails: false.into(),
        }))
    }

    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    pub fn path(&self) -> PathBuf {
        let path = self.0.path.lock();
        path.unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn fails(&self) -> bool {
        self.0.fails.load(Relaxed)
    }

    pub fn go(&self, to: PathBuf) {
        if self.path() != to {
            send(Job::Go(self.clone(), to));
        }
    }

    pub fn note(&self, line: &Line) {
        let text = serde_json::to_string(line).expect("a line of the chat");
        send(Job::Write(self.clone(), Ink::Text(format!("\n{text}"))));
    }

    pub fn keep(&self, message: &Message) {
        for item in &message.attachments {
            if let Attachment::Image {
                file,
                image: Some(image),
            } = item
            {
                let ink = Ink::Picture(file.clone(), image.clone());
                send(Job::Write(self.clone(), ink));
            }
        }
        self.note(&Line::Say(message.clone().into()));
    }

    pub fn take_over(&self, from: &Self, messages: &[Message]) {
        let pictures = messages.iter().flat_map(|message| &message.attachments);
        for item in pictures {
            if let Attachment::Image { file, .. } = item {
                let ink = Ink::Copy(from.clone(), file.clone());
                send(Job::Write(self.clone(), ink));
            }
        }
        for message in messages {
            self.note(&Line::Say(message.clone().into()));
        }
        send(Job::Write(
            self.clone(),
            Ink::Left(from.clone(), messages.to_vec()),
        ));
    }

    pub fn read(&self) -> oneshot::Receiver<Past> {
        let (tell, told) = oneshot::channel();
        send(Job::Read(self.clone(), tell));
        told
    }
}

pub fn finish() {
    let (done, saved) = mpsc::channel();
    send(Job::Flush(done));
    let _ = saved.recv_timeout(Duration::from_secs(2));
}

enum Ink {
    Text(String),
    Picture(String, Arc<gpui::Image>),
    Copy(Place, String),
    Left(Place, Vec<Message>),
}

enum Job {
    Write(Place, Ink),
    Go(Place, PathBuf),
    Read(Place, oneshot::Sender<Past>),
    Flush(mpsc::Sender<()>),
}

struct Due {
    place: Place,
    inks: Vec<Ink>,
    tries: usize,
}

fn send(job: Job) {
    static JOBS: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
    let jobs = JOBS.get_or_init(|| {
        let (send, jobs) = mpsc::channel();
        thread::spawn(move || work(&jobs));
        send
    });
    let _ = jobs.send(job);
}

fn work(jobs: &mpsc::Receiver<Job>) {
    let mut due: Vec<Due> = vec![];
    loop {
        let first = if due.is_empty() {
            jobs.recv().ok()
        } else {
            match jobs.recv_timeout(AGAIN) {
                Err(mpsc::RecvTimeoutError::Disconnected) => None,
                job => {
                    let first = job.ok();
                    if first.is_none() {
                        settle(&mut due);
                        continue;
                    }
                    first
                }
            }
        };
        let Some(first) = first else { return };
        for job in std::iter::once(first).chain(jobs.try_iter()) {
            match job {
                Job::Write(place, ink) => match due.iter_mut().find(|own| own.place.is(&place)) {
                    Some(own) => own.add(ink),
                    None => due.push(Due {
                        place,
                        inks: vec![ink],
                        tries: 0,
                    }),
                },
                Job::Go(place, to) => {
                    settle(&mut due);
                    moved(&place, to);
                }
                Job::Read(place, tell) => {
                    settle(&mut due);
                    let _ = tell.send(read(&place.path()));
                }
                Job::Flush(done) => {
                    settle(&mut due);
                    let _ = done.send(());
                }
            }
        }
        settle(&mut due);
    }
}

impl Due {
    fn add(&mut self, ink: Ink) {
        if let (Some(Ink::Text(text)), Ink::Text(more)) = (self.inks.last_mut(), &ink) {
            return text.push_str(more);
        }
        self.inks.push(ink);
    }

    fn settle(&mut self) -> io::Result<()> {
        let folder = self.place.path();
        made(&folder)?;
        while let Some(ink) = self.inks.first() {
            ink.write(&folder)?;
            self.inks.remove(0);
        }
        Ok(())
    }
}

fn settle(due: &mut Vec<Due>) {
    due.retain_mut(|own| {
        let done = own.settle();
        let failed = done.is_err();
        if let Err(error) = done
            && !own.place.0.fails.load(Relaxed)
        {
            eprintln!("Could not save {}: {error}", own.place.path().display());
        }
        own.place.0.fails.store(failed, Relaxed);
        own.tries += 1;
        failed && (Arc::strong_count(&own.place.0) > 1 || own.tries < TRIES)
    });
}

fn plain(path: &Path) -> io::Result<bool> {
    match path.symlink_metadata() {
        Ok(it) if it.is_file() => Ok(true),
        Ok(_) => Err(io::ErrorKind::InvalidInput.into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn dir(path: &Path) -> io::Result<bool> {
    match fs::create_dir(path) {
        Ok(()) => Ok(true),
        Err(error)
            if error.kind() == io::ErrorKind::AlreadyExists
                && path.symlink_metadata()?.is_dir() =>
        {
            Ok(false)
        }
        Err(error) => Err(error),
    }
}

fn made(folder: &Path) -> io::Result<()> {
    let around = folder.parent().ok_or(io::ErrorKind::InvalidInput)?;
    if !around.ends_with(crate::editor::types::PRIVATE) {
        fs::create_dir_all(around)?;
    } else if dir(around)? {
        fs::write(around.join(".gitignore"), "*\n")?;
    }
    dir(folder).map(drop)
}

impl Ink {
    fn write(&self, folder: &Path) -> io::Result<()> {
        match self {
            Self::Text(text) => {
                let path = folder.join(MESSAGES);
                plain(&path)?;
                let mut file = fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)?;
                file.write_all(text.as_bytes())?;
                file.sync_data()
            }
            Self::Picture(file, image) => put(&folder.join(file), &image.bytes),
            Self::Copy(from, file) => match picture(&from.path().join(file)) {
                Some(bytes) => put(&folder.join(file), &bytes),
                None => Ok(()),
            },
            Self::Left(from, messages) => {
                for message in messages {
                    from.note(&Line::Gone(message.id));
                    for item in &message.attachments {
                        if let Attachment::Image { file, .. } = item {
                            let _ = fs::remove_file(from.path().join(file));
                        }
                    }
                }
                Ok(())
            }
        }
    }
}

fn put(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if plain(path)? {
        return Ok(());
    }
    let mut file = crate::editor::blank(path.parent().unwrap_or(path))?;
    file.write_all(bytes)?;
    gemma_shared::system::persist(file, path)?;
    Ok(())
}

fn moved(place: &Place, to: PathBuf) {
    let from = place.path();
    if from.is_dir() && !to.exists() && made(&to).is_ok() {
        let _ = fs::remove_dir(&to);
        let _ = fs::rename(&from, &to);
    }
    let path = place.0.path.lock();
    *path.unwrap_or_else(PoisonError::into_inner) = to;
}

pub fn picture(path: &Path) -> Option<Vec<u8>> {
    plain(path).ok().filter(|there| *there)?;
    let bytes = fs::read(path).ok()?;
    bytes.starts_with(b"\x89PNG").then_some(bytes)
}

fn read(folder: &Path) -> Past {
    let mut past = Past {
        folder: folder.to_owned(),
        ..Default::default()
    };
    let path = folder.join(MESSAGES);
    let text = match plain(&path) {
        Ok(false) => return past,
        Ok(true) => fs::read(&path),
        Err(error) => Err(error),
    };
    let text = match text {
        Ok(text) => text,
        Err(error) => {
            eprintln!("Could not read {}: {error}", path.display());
            past.lost = true;
            return past;
        }
    };
    for line in text.split(|byte| *byte == b'\n') {
        if let Ok(line) = serde_json::from_slice(line) {
            past.add(line);
        }
    }
    if past.messages.is_empty() && past.talk.is_none() && !past.lost {
        let _ = fs::remove_file(&path);
    }
    for message in &mut past.messages {
        if let Some(work) = &mut message.work
            && !work.finished
        {
            work.finished = true;
            work.error = Some("Gemma closed before this batch finished.".into());
        }
    }
    past
}

impl Past {
    fn of(&mut self, id: Id) -> Option<&mut Message> {
        self.messages.iter_mut().rfind(|message| message.id == id)
    }

    fn work(&mut self, id: Id) -> Option<&mut super::Work> {
        self.of(id)?.work.as_mut()
    }

    fn add(&mut self, line: Line) {
        match line {
            Line::Say(message) => {
                let named = |file: &str| {
                    Path::new(file)
                        .file_name()
                        .is_some_and(|name| name == file && !file.starts_with('.'))
                };
                let fits = message.attachments.iter().all(|item| match item {
                    Attachment::Image { file, .. } => named(file),
                    Attachment::Card { .. } => true,
                });
                if fits && self.of(message.id).is_none() {
                    self.messages.push(*message);
                }
            }
            Line::Read(id) => {
                if let Some(message) = self.of(id) {
                    message.pending = false;
                }
            }
            Line::Done(id, done) => {
                if let Some(work) = self.work(id) {
                    work.done = done;
                }
            }
            Line::Steps(id, steps) => {
                if let Some(work) = self.work(id) {
                    work.steps = steps;
                }
            }
            Line::End(id, done, error) => {
                if let Some(work) = self.work(id) {
                    work.finished = true;
                    work.done = done;
                    work.error = error;
                }
            }
            Line::Gone(id) => self.messages.retain(|message| message.id != id),
            Line::Last(name) => self.last = name,
            Line::Unread(unread) => self.unread = unread,
            Line::Talk(id, at) => {
                let copied = at != self.folder;
                self.talk = id.map(|id| Talk { id, copied });
            }
        }
    }
}
