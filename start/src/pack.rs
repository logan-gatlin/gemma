use crate::{
    CHUNK, PAGE,
    show::{Entry, Show, seal},
};
use gemma_shared::system;
use std::{
    fs::File,
    io::{self, Error, ErrorKind, Seek as _, SeekFrom, Write as _},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
};

const LEVEL: i32 = 12;
const BITES: u64 = 8;
const BITE: u64 = 128 << 10;
const DENSE: f64 = 0.95;
const SMALL: f64 = 0.25;
const CLOSER: f64 = 0.8;

#[derive(Clone)]
pub enum Cargo {
    File(PathBuf),
    Text(Vec<u8>),
    Link(String),
}

#[derive(Clone)]
pub struct Piece {
    pub to: String,
    pub cargo: Cargo,
    pub size: u64,
    pub guess: u64,
    pub runs: bool,
}

fn changed(path: &Path) -> Error {
    let name = path.display();
    Error::other(format!("{name} has changed while it was being packed."))
}

impl Piece {
    pub fn new(to: String, cargo: Cargo, runs: bool) -> io::Result<Self> {
        let size = match &cargo {
            Cargo::File(path) => path.metadata()?.len(),
            Cargo::Text(text) => text.len() as u64,
            Cargo::Link(_) => 0,
        };
        let mut piece = Self {
            to,
            cargo,
            size,
            guess: 0,
            runs,
        };
        let share = piece.share()?;
        let share = if share > DENSE { 1. } else { share * CLOSER };
        piece.guess = (size as f64 * share) as u64;
        Ok(piece)
    }

    fn read(&self, at: u64, into: &mut [u8]) -> io::Result<()> {
        match &self.cargo {
            Cargo::Text(text) => into.copy_from_slice(&text[at as usize..][..into.len()]),
            Cargo::Link(_) => {}
            Cargo::File(path) => {
                let read = system::read_at(&File::open(path)?, into, at);
                read.map_err(|error| match error.kind() {
                    ErrorKind::UnexpectedEof => changed(path),
                    _ => error,
                })?;
            }
        }
        Ok(())
    }

    fn share(&self) -> io::Result<f64> {
        let part = (self.size / BITES).min(BITE);
        if part < BITE {
            return Ok(SMALL);
        }
        let mut taste = vec![0; (part * BITES) as usize];
        for (bite, at) in taste.chunks_mut(part as usize).zip(0..) {
            self.read(at * (self.size - part) / (BITES - 1), bite)?;
        }
        let packed = zstd::bulk::compress(&taste, 1)?;
        Ok(packed.len() as f64 / taste.len() as f64)
    }

    fn dense(&self) -> io::Result<bool> {
        Ok(self.share()? > DENSE)
    }
}

struct Stream<'a>(Vec<(&'a Piece, u64)>, u64);

impl Stream<'_> {
    fn chunk(&self, number: usize) -> io::Result<Vec<u8>> {
        let start = (number * CHUNK) as u64;
        let end = self.1.min(start + CHUNK as u64);
        let mut bytes = vec![0; (end - start) as usize];
        let first = self
            .0
            .partition_point(|(piece, at)| at + piece.size <= start);
        for (piece, at) in self.0[first..].iter().take_while(|(_, at)| *at < end) {
            let [from, until] = [start.max(*at), end.min(at + piece.size)];
            let part = &mut bytes[(from - start) as usize..(until - start) as usize];
            piece.read(from - at, part)?;
        }
        zstd::bulk::compress(&bytes, LEVEL)
    }
}

#[derive(Default)]
pub struct Contents {
    pub watch: bool,
    pub cached: Vec<String>,
}

pub fn pack(
    starter: &Path,
    [name, place]: [&str; 2],
    made: u64,
    pieces: &[Piece],
    contents: Contents,
    out: &mut File,
    tell: impl Fn(f32) -> bool,
) -> io::Result<()> {
    let halted = || Error::new(ErrorKind::Interrupted, "Stopped");
    let all: u64 = pieces.iter().map(|piece| piece.size).sum();
    let mut done = 0;
    let mut step = |size: u64| {
        done += size;
        tell(done as f32 / all.max(1) as f32)
            .then_some(())
            .ok_or_else(halted)
    };
    io::copy(&mut File::open(starter)?, out)?;
    let mut show = Show {
        name: name.into(),
        place: place.into(),
        made,
        watch: contents.watch,
        cached: contents.cached,
        files: vec![],
        links: vec![],
        chunks: vec![],
    };
    let mut stream = Stream(vec![], 0);
    for piece in pieces {
        if let Cargo::Link(target) = &piece.cargo {
            show.links.push((piece.to.clone(), target.clone()));
            continue;
        }
        let whole = piece.dense()?;
        let at = if whole {
            let at = out.stream_position()?.next_multiple_of(PAGE);
            out.seek(SeekFrom::Start(at))?;
            let mut bytes = vec![0; CHUNK];
            for from in (0..piece.size).step_by(CHUNK) {
                let size = (piece.size - from).min(CHUNK as u64);
                piece.read(from, &mut bytes[..size as usize])?;
                out.write_all(&bytes[..size as usize])?;
                step(size)?;
            }
            at
        } else {
            let at = stream.1;
            stream.0.push((piece, at));
            stream.1 += piece.size;
            at
        };
        show.files.push(Entry {
            path: piece.to.clone(),
            runs: piece.runs,
            size: piece.size,
            at,
            whole,
        });
    }
    let count = (stream.1 as usize).div_ceil(CHUNK);
    let next = AtomicUsize::new(0);
    let hands = thread::available_parallelism().map_or(1, |count| count.get().clamp(2, 9) - 1);
    thread::scope(|scope| {
        let (send, chunks) = mpsc::sync_channel(hands);
        for _ in 0..hands {
            let (send, next, stream) = (send.clone(), &next, &stream);
            scope.spawn(move || {
                system::step_back(10);
                loop {
                    let number = next.fetch_add(1, Ordering::Relaxed);
                    if number >= count || send.send((number, stream.chunk(number))).is_err() {
                        return;
                    }
                }
            });
        }
        drop(send);
        show.chunks = vec![(0, 0); count];
        for (number, packed) in chunks {
            let packed = packed?;
            show.chunks[number] = (out.stream_position()?, packed.len() as u64);
            out.write_all(&packed)?;
            step((stream.1 - (number * CHUNK) as u64).min(CHUNK as u64))?;
        }
        Ok::<_, Error>(())
    })?;
    seal(&show, out, LEVEL)
}
