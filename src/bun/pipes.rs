use super::{HALTED, Interrupt, LOADS, Response, STAYS, Shared};
use crate::{profiler, scripts::Scripts, touch, trust, words};
use gemma_start::watch::{self, Closing};
use serde_json::json;
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Seek, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Stdio},
    sync::{Arc, Mutex, Weak, atomic::Ordering, mpsc},
    thread,
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;

const BLINK: Duration = Duration::from_millis(1);
static ACTIVE: Mutex<Option<Vec<Weak<Shared>>>> = Mutex::new(Some(Vec::new()));
#[cfg(unix)]
static GROUPS: Mutex<Vec<i32>> = Mutex::new(Vec::new());

pub fn force() -> ! {
    #[cfg(unix)]
    unsafe {
        if watch::watching() {
            libc::killpg(libc::getpid(), libc::SIGKILL);
        }
        for group in GROUPS.lock().unwrap().iter() {
            libc::killpg(*group, libc::SIGKILL);
        }
    }
    std::process::exit(1)
}

pub(super) struct Reports {
    closing: Closing,
    #[cfg(windows)]
    _group: watch::Group,
}

pub(super) fn ending(engine: Interrupt) {
    thread::spawn(move || {
        let since = Instant::now();
        loop {
            thread::sleep(BLINK);
            let mut state = engine.0.0.lock().unwrap();
            if !state.running {
                return;
            }
            if state
                .closing
                .as_ref()
                .is_none_or(|r| !r.closing.waiting(since))
            {
                if let Some(child) = &mut state.child {
                    let _ = child.kill();
                }
                return;
            }
        }
    });
}

pub(super) fn finish() {
    let mut running: Vec<_> = ACTIVE
        .lock()
        .unwrap()
        .take()
        .unwrap()
        .into_iter()
        .filter_map(|engine| engine.upgrade().map(Interrupt))
        .collect();
    for engine in &running {
        engine.end();
    }
    while !running.is_empty() {
        running.retain(|engine| {
            if engine.0.0.lock().unwrap().running {
                return true;
            }
            engine.close(Path::new(""));
            false
        });
        thread::sleep(BLINK);
    }
}

pub(super) struct Pipes {
    output: mpsc::Receiver<(u8, Vec<u8>)>,
    ours: Option<NamedTempFile>,
    theirs: Option<File>,
    recording: Option<u64>,
    pub waits: Option<Box<dyn Fn(bool) + Send>>,
}

impl Pipes {
    pub fn open(
        root: &Path,
        scripts: &Scripts,
        beat: Option<PathBuf>,
        interrupt: Interrupt,
    ) -> Result<Self, String> {
        let program = scripts.program()?;
        let mut registry = ACTIVE.lock().unwrap();
        let active = registry.as_mut().ok_or(HALTED)?;
        let mut command = trust::bun(root)?;
        if !interrupt.0.0.lock().unwrap().limit.is_zero() {
            command.env("BUN_JSC_usePollingTraps", "true");
        }
        if !watch::watching() {
            gemma_shared::system::group_apart(&mut command);
        }
        let mut child = command
            .arg("--no-install")
            .arg(program)
            .args(beat)
            .env("BUN_JSC_largeHeapSize", (64 << 20).to_string())
            .envs(
                LOADS
                    .lock()
                    .unwrap()
                    .as_ref()
                    .map(|dir| ("GEMMA_LOADS", dir)),
            )
            .envs(
                STAYS
                    .load(Ordering::Relaxed)
                    .then_some(("GEMMA_STAYS", "1")),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| match e.kind() {
                io::ErrorKind::NotFound if root.is_dir() => {
                    "Gemma's engine is missing. Install Gemma again.".into()
                }
                _ => format!("Cannot start Bun in {}: {e}.", root.display()),
            })?;
        let (send, output) = mpsc::channel();
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        let owner = Arc::downgrade(&interrupt.0);
        active.retain(|entry| entry.strong_count() > 0 && !entry.ptr_eq(&owner));
        active.push(owner);
        let report = Closing::default();
        #[cfg(unix)]
        if !watch::watching() {
            GROUPS.lock().unwrap().push(child.id() as i32);
        }
        let closing = Reports {
            closing: report.clone(),
            #[cfg(windows)]
            _group: watch::Group::new(&child).map_err(|error| {
                let _ = child.kill();
                error.to_string()
            })?,
        };
        {
            let mut state = interrupt.0.0.lock().unwrap();
            state.child = Some(child);
            state.closing = Some(closing);
        }
        drop(registry);
        thread::spawn(move || {
            let mut kind = [0];
            while reader.read_exact(&mut kind).is_ok() {
                let mut line = Vec::new();
                if reader.read_until(b'\n', &mut line).is_err() {
                    break;
                }
                line.pop();
                if kind[0] == b'r' {
                    interrupt.ready();
                } else if kind[0] == b'l' {
                    interrupt.landed();
                } else if kind[0] == b'p' {
                    if let Ok(script) = serde_json::from_slice(&line) {
                        profiler::merge(script);
                    }
                } else if kind[0] == b'd' {
                    report.report(&line);
                } else {
                    let _ = send.send((kind[0], line));
                }
            }
        });
        Ok(Self {
            output,
            ours: None,
            theirs: None,
            recording: None,
            waits: None,
        })
    }

    pub fn leave(mut child: Child, reports: Reports) {
        let since = Instant::now();
        #[cfg(unix)]
        let group = child.id() as i32;
        if let Some(input) = child.stdin.as_mut() {
            let _ = input.write_all(b"x\n");
        } else {
            let _ = child.kill();
        }
        while matches!(child.try_wait(), Ok(None)) {
            if !reports.closing.waiting(since) {
                let _ = child.kill();
                thread::spawn(move || child.wait());
                break;
            }
            thread::sleep(BLINK);
        }
        #[cfg(unix)]
        if !watch::watching() {
            unsafe {
                libc::killpg(group, libc::SIGKILL);
            }
            GROUPS.lock().unwrap().retain(|id| *id != group);
        }
    }

    pub fn send(
        &mut self,
        owner: profiler::Owner,
        input: Option<&mut ChildStdin>,
        bytes: &[u8],
        blocks: &[&[u8]],
    ) -> io::Result<Result<Response, String>> {
        let input = input.ok_or(io::ErrorKind::BrokenPipe)?;
        let active = owner.active();
        let recording = active.map(|(epoch, _)| epoch);
        if recording != self.recording {
            let elapsed = active.map_or(0., |(_, start)| start.elapsed().as_secs_f64() * 1000.);
            let command = format!("[\"profile\",{},{elapsed}]\n", recording.unwrap_or(0));
            self.recording = recording;
            let _ = self.exchange(input, command.as_bytes(), &[])?;
        }
        let _span = recording.and_then(|_| {
            profiler::named_span(|| {
                let name = bytes[2..].split(|b| *b == b'"').next().unwrap_or_default();
                format!("request: {}", String::from_utf8_lossy(name))
            })
        });
        let _asking = touch::ask(owner, bytes);
        self.exchange(input, bytes, blocks)
    }

    fn exchange(
        &mut self,
        input: &mut ChildStdin,
        bytes: &[u8],
        blocks: &[&[u8]],
    ) -> io::Result<Result<Response, String>> {
        self.lend(input, blocks)?;
        input.write_all(bytes)?;
        let mut blocks = Vec::new();
        let (kind, line) = loop {
            let (kind, line) = self
                .output
                .recv()
                .map_err(|_| io::ErrorKind::UnexpectedEof)?;
            match kind {
                b'q' => touch::told(&line),
                b's' => {
                    let path: PathBuf = serde_json::from_slice(&line)?;
                    self.theirs = Some(gemma_shared::open(&path)?);
                }
                b'm' => blocks.push(self.block(&line)?),
                b'w' => {
                    if let Some(waits) = &self.waits {
                        waits(line == b"true");
                    }
                }
                kind => break (kind, words::spell(line)),
            }
        };
        match kind {
            b'j' if blocks.is_empty() => Ok(Ok(Response::Json(line))),
            b'j' => Ok(Ok(Response::Blocks { json: line, blocks })),
            b'e' => Ok(Err(serde_json::from_slice(&line)
                .unwrap_or_else(|_| String::from_utf8_lossy(&line).into_owned()))),
            b'b' | b'f' => Ok(Ok(Response::Buffer {
                floats: kind == b'f',
                bytes: self.block(&line)?,
            })),
            _ => Err(io::ErrorKind::InvalidData.into()),
        }
    }

    fn lend(&mut self, input: &mut ChildStdin, blocks: &[&[u8]]) -> io::Result<()> {
        if blocks.is_empty() {
            return Ok(());
        }
        if self.ours.is_none() {
            let ours = self.ours.insert(gemma_shared::make()?);
            writeln!(input, "s{}", json!(ours.path()))?;
        }
        let Some(ours) = &mut self.ours else {
            return Ok(());
        };
        ours.rewind()?;
        let mut at = 0;
        for block in blocks {
            ours.write_all(block)?;
            writeln!(input, "m[{at},{}]", block.len())?;
            at += block.len();
        }
        Ok(())
    }

    fn block(&self, place: &[u8]) -> io::Result<Vec<u8>> {
        let (at, size) = serde_json::from_slice(place)?;
        let theirs = self.theirs.as_ref().ok_or(io::ErrorKind::InvalidData)?;
        gemma_shared::read(theirs, at, size)
    }
}
