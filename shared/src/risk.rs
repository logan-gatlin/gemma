use std::{
    fs::File,
    io::{Result, Seek, SeekFrom, Write},
    sync::{
        Mutex,
        atomic::{AtomicIsize, AtomicUsize, Ordering::SeqCst},
    },
};

const GULP: usize = 1 << 16;
static WORKERS: AtomicIsize = AtomicIsize::new(0);
static STIRS: AtomicUsize = AtomicUsize::new(0);
static GROWS: Mutex<Option<File>> = Mutex::new(None);
static KNOWN: Mutex<(usize, u64)> = Mutex::new((0, 0));

pub fn watch(file: Option<File>) {
    *GROWS.lock().unwrap() = file;
}

pub fn stir() {
    STIRS.fetch_add(1, SeqCst);
}

fn during<T>(workers: isize, act: impl FnOnce() -> T) -> T {
    stir();
    WORKERS.fetch_add(workers, SeqCst);
    let done = act();
    stir();
    WORKERS.fetch_sub(workers, SeqCst);
    done
}

pub fn work<T>(act: impl FnOnce() -> T) -> T {
    during(1, act)
}

pub fn calm<T>(act: impl FnOnce() -> T) -> T {
    during(-1, act)
}

pub(crate) fn moves_on() -> bool {
    let grows = GROWS.lock().unwrap();
    let size = grows.as_ref().and_then(|file| file.metadata().ok());
    let now = (STIRS.load(SeqCst), size.map_or(0, |file| file.len()));
    let known = std::mem::replace(&mut *KNOWN.lock().unwrap(), now);
    now != known || WORKERS.load(SeqCst) <= 0
}

pub struct Wary<W>(pub W);

impl<W: Write> Write for Wary<W> {
    fn write(&mut self, bytes: &[u8]) -> Result<usize> {
        stir();
        self.0.write(&bytes[..bytes.len().min(GULP)])
    }

    fn flush(&mut self) -> Result<()> {
        self.0.flush()
    }
}

impl<W: Seek> Seek for Wary<W> {
    fn seek(&mut self, to: SeekFrom) -> Result<u64> {
        self.0.seek(to)
    }
}
