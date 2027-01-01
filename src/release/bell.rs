use super::crash;
use futures::channel::oneshot::{Receiver, channel};
use libc::{SIG_IGN, SIGINT, SIGTERM};
use std::{
    io::{self, PipeWriter, Read as _, Write as _},
    sync::{Mutex, OnceLock},
    thread::spawn,
    time::{Duration, Instant},
};

const ECHO: Duration = Duration::from_secs(1);

const SIGNS: &[i32] = &[
    SIGTERM,
    SIGINT,
    #[cfg(unix)]
    libc::SIGHUP,
];

static CORD: OnceLock<PipeWriter> = OnceLock::new();
static RUNG: Mutex<Option<Receiver<()>>> = Mutex::new(None);

extern "C" fn ring(_: i32) {
    if let Some(mut cord) = CORD.get() {
        let _ = cord.write(&[1]);
    }
}

fn answer(with: usize) {
    for &sign in SIGNS {
        unsafe {
            if libc::signal(sign, with) == SIG_IGN {
                libc::signal(sign, SIG_IGN);
            }
        }
    }
}

pub fn hang() -> io::Result<()> {
    let (mut bell, cord) = io::pipe()?;
    let (tell, hear) = channel();
    let _ = CORD.set(cord);
    *RUNG.lock().unwrap() = Some(hear);
    gemma::stay();
    answer(ring as extern "C" fn(i32) as usize);
    spawn(move || {
        let _ = bell.read_exact(&mut [0]);
        answer(ring as extern "C" fn(i32) as usize);
        crash::end();
        if tell.send(()).is_ok() {
            let first = Instant::now();
            while bell.read_exact(&mut [0]).is_ok() && first.elapsed() < ECHO {}
        }
        gemma::force();
    });
    Ok(())
}

pub fn rung() -> Option<Receiver<()>> {
    RUNG.lock().unwrap().take()
}
