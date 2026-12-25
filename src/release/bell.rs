use super::crash;
use futures::channel::oneshot::{Receiver, channel};
use libc::{SIG_DFL, SIG_IGN, SIGHUP, SIGINT, SIGTERM};
use std::{
    io::{self, Read as _, Write as _},
    os::unix::net::UnixStream,
    sync::{Mutex, OnceLock},
    thread::{sleep, spawn},
    time::Duration,
};

const PATIENCE: Duration = Duration::from_secs(8);

static CORD: OnceLock<UnixStream> = OnceLock::new();
static RUNG: Mutex<Option<Receiver<()>>> = Mutex::new(None);

extern "C" fn ring(_: i32) {
    if let Some(mut cord) = CORD.get() {
        let _ = cord.write(&[1]);
    }
}

fn answer(with: usize) {
    for sign in [SIGTERM, SIGINT, SIGHUP] {
        unsafe {
            if libc::signal(sign, with) == SIG_IGN {
                libc::signal(sign, SIG_IGN);
            }
        }
    }
}

pub fn hang() -> io::Result<()> {
    let (mut bell, cord) = UnixStream::pair()?;
    let (tell, hear) = channel();
    let _ = CORD.set(cord);
    *RUNG.lock().unwrap() = Some(hear);
    gemma::stay();
    answer(ring as extern "C" fn(i32) as usize);
    spawn(move || {
        let _ = bell.read_exact(&mut [0]);
        answer(SIG_DFL);
        crash::end();
        let _ = tell.send(());
        sleep(PATIENCE);
        unsafe { libc::_exit(1) }
    });
    Ok(())
}

pub fn rung() -> Option<Receiver<()>> {
    RUNG.lock().unwrap().take()
}
