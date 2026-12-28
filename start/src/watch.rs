mod family;

#[cfg(unix)]
pub use family::launch;
use std::{
    env,
    io::{self, BufRead as _, BufReader, Read as _, Write as _},
    process::{self, Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

const WATCH: &str = "GEMMA_WATCH";
const CHECK: u8 = b'?';
const BUSY: u8 = b'+';
const STARTING: u8 = b'~';
const ALIVE: u8 = b'.';
const CLOSED: u8 = b'x';
const FAULT: u8 = b'!';
const INTERVAL: Duration = Duration::from_secs(1);
const START: Duration = Duration::from_mins(2);
const SILENCE: Duration = Duration::from_secs(5);
const STEADY: Duration = Duration::from_mins(1);
const LONGEST: Duration = Duration::from_mins(1);

pub fn watching() -> bool {
    env::var_os(WATCH).is_some()
}

fn say(word: u8) {
    let mut out = io::stdout().lock();
    let _ = out.write_all(&[word]).and_then(|()| out.flush());
}

pub fn closed() {
    say(CLOSED);
}

pub fn failed(reason: &str) {
    let _ = writeln!(
        io::stdout().lock(),
        "!{}",
        reason.replace(['\n', '\r'], " ")
    );
}

pub fn listen(
    ask: impl Fn(fn(bool)) + Send + 'static,
    busy: impl Fn() -> bool + Send + 'static,
    stop: impl FnOnce() + Send + 'static,
) -> io::Result<()> {
    let read = || {
        let mut byte = [0];
        io::stdin().read_exact(&mut byte).ok().map(|()| byte[0])
    };
    if read() != Some(CHECK) {
        return Err(io::ErrorKind::BrokenPipe.into());
    }
    thread::Builder::new()
        .name("gemma-watch".into())
        .spawn(move || {
            let mut next = Some(CHECK);
            loop {
                match next {
                    Some(CHECK) => ask(|shown| say(if shown { ALIVE } else { STARTING })),
                    Some(BUSY) => {
                        if busy() {
                            say(BUSY);
                        }
                    }
                    _ => {
                        stop();
                        process::exit(1);
                    }
                }
                next = read();
            }
        })?;
    Ok(())
}

enum Event {
    Reply(u8),
    Fault(String),
    Gone,
    Stop,
}

struct Dialog {
    child: Child,
    #[cfg(windows)]
    _group: family::Group,
}

impl Drop for Dialog {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Watch {
    send: Sender<Event>,
    replies: Receiver<Event>,
    pause: Duration,
    dialog: Option<Dialog>,
    shown: bool,
}

impl Watch {
    fn listen(&mut self, player: &mut Child) -> Event {
        let input = player.stdin.as_mut().unwrap();
        let mut healthy = None;
        let mut allowance = START;
        loop {
            if input.write_all(&[CHECK]).is_err() {
                return self.replies.recv_timeout(INTERVAL).unwrap_or(Event::Gone);
            }
            let mut wait = allowance;
            loop {
                let then = Instant::now();
                match self.replies.recv_timeout(wait) {
                    Ok(Event::Reply(ALIVE)) => {
                        self.shown = true;
                        self.dialog.take();
                        allowance = SILENCE;
                        let since = healthy.get_or_insert_with(Instant::now);
                        if since.elapsed() >= STEADY {
                            self.pause = INTERVAL;
                        }
                        break;
                    }
                    Ok(Event::Reply(STARTING)) => break,
                    Ok(Event::Reply(BUSY)) => wait = allowance,
                    Err(RecvTimeoutError::Timeout) => {
                        if wait == INTERVAL && then.elapsed() < INTERVAL * 2 {
                            return Event::Fault(format!(
                                "No answer for {} s.",
                                allowance.as_secs()
                            ));
                        }
                        let _ = input.write_all(&[BUSY]);
                        wait = INTERVAL;
                    }
                    other => return other.unwrap_or(Event::Gone),
                }
            }
            match self.replies.recv_timeout(INTERVAL) {
                Err(RecvTimeoutError::Timeout) | Ok(Event::Reply(BUSY)) => (),
                other => return other.unwrap_or(Event::Gone),
            }
        }
    }

    fn play(&mut self, player: &mut Child) -> io::Result<Option<String>> {
        let group = match family::Group::new(player) {
            Ok(group) => group,
            Err(error) => {
                let _ = player.kill();
                let _ = player.wait();
                return Ok(Some(format!("Could not watch the player. {error}")));
            }
        };
        let output = player.stdout.take().unwrap();
        let send = self.send.clone();
        let reader = thread::Builder::new().spawn(move || {
            let mut out = BufReader::new(output);
            let mut byte = [0];
            while out.read_exact(&mut byte).is_ok() {
                if byte[0] == FAULT {
                    let mut line = String::new();
                    let _ = out.read_line(&mut line);
                    let _ = send.send(Event::Fault(line.trim().into()));
                    break;
                }
                if send.send(Event::Reply(byte[0])).is_err() {
                    break;
                }
            }
            let _ = send.send(Event::Gone);
        });
        let end = match reader.as_ref() {
            Ok(_) => self.listen(player),
            Err(error) => Event::Fault(format!("Could not watch the player. {error}")),
        };
        let status = group.finish(player, matches!(end, Event::Reply(CLOSED)))?;
        if let Ok(reader) = reader {
            let _ = reader.join();
        }
        if self
            .replies
            .try_iter()
            .any(|e| matches!(e, Event::Stop | Event::Reply(CLOSED)))
        {
            return Ok(None);
        }
        Ok(match end {
            Event::Reply(CLOSED) | Event::Stop => None,
            Event::Fault(message) => Some(message),
            _ => Some(format!("Player ended ({status}).")),
        })
    }

    fn explain(&mut self, command: &Command, name: &str, reason: &str) {
        if let Some(dialog) = &mut self.dialog
            && dialog.child.try_wait().is_ok_and(|status| status.is_some())
        {
            self.dialog.take();
        }
        if self.shown {
            return;
        }
        self.shown = true;
        let mut dialog = Command::new(command.get_program());
        let started = gemma_shared::system::unseen(&mut dialog)
            .args(["retry", name, reason])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn();
        if let Ok(mut child) = started {
            #[cfg(windows)]
            let Ok(group) = family::Group::new(&child) else {
                let _ = child.kill();
                let _ = child.wait();
                return;
            };
            let mut reply = child.stdout.take().unwrap();
            self.dialog = Some(Dialog {
                child,
                #[cfg(windows)]
                _group: group,
            });
            let send = self.send.clone();
            thread::spawn(move || {
                let mut word = [0];
                if reply.read_exact(&mut word).is_ok() && word == [CLOSED] {
                    let _ = send.send(Event::Stop);
                }
            });
        }
    }
}

pub fn run(name: &str, mut command: Command) -> io::Result<()> {
    command
        .env(WATCH, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    family::prepare(&mut command)?;
    let (send, replies) = mpsc::channel();
    #[cfg(unix)]
    {
        let stop = send.clone();
        thread::Builder::new().spawn(move || {
            let _ = io::stdin().read_exact(&mut [0]);
            let _ = stop.send(Event::Stop);
        })?;
    }
    let mut watch = Watch {
        send,
        replies,
        pause: INTERVAL,
        dialog: None,
        shown: false,
    };
    loop {
        let reason = match command.spawn() {
            Err(error) => format!("Could not start the player. {error}"),
            Ok(mut player) => match watch.play(&mut player)? {
                None => return Ok(()),
                Some(reason) => reason,
            },
        };
        crate::repeat(name, &reason, watch.pause.as_secs());
        if watch.pause > INTERVAL {
            watch.explain(&command, name, &reason);
        }
        if watch.replies.recv_timeout(watch.pause).is_ok() {
            return Ok(());
        }
        watch.pause = (watch.pause * 2).min(LONGEST);
    }
}
