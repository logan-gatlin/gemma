use std::{
    fs,
    io::{Result, Seek, SeekFrom, Write},
    sync::{
        Mutex,
        atomic::{AtomicIsize, AtomicU32, AtomicUsize, Ordering::SeqCst},
    },
};

const GULP: usize = 1 << 16;
static WORKERS: AtomicIsize = AtomicIsize::new(0);
static STIRS: AtomicUsize = AtomicUsize::new(0);
static CHILD: AtomicU32 = AtomicU32::new(0);
static KNOWN: Mutex<(usize, Option<u64>)> = Mutex::new((0, None));

fn worked(process: u32) -> Option<u64> {
    let stat = fs::read_to_string(format!("/proc/{process}/stat")).ok()?;
    let mut times = stat.rsplit_once(") ")?.1.split(' ').skip(11);
    let mut time = || times.next()?.parse::<u64>().ok();
    Some(time()? + time()?)
}

pub fn lean_on(child: u32) {
    CHILD.store(child, SeqCst);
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
    let child = CHILD.load(SeqCst);
    let unseen = child != 0 && !cfg!(target_os = "linux");
    let now = (STIRS.load(SeqCst), worked(child));
    let known = std::mem::replace(&mut *KNOWN.lock().unwrap(), now);
    unseen || now != known || WORKERS.load(SeqCst) <= 0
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
