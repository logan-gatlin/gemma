use super::{Index, Point, Recording};
use std::{
    cell::RefCell,
    io::{self, Read, Seek, SeekFrom},
    sync::Arc,
};
use symphonia::core::io::MediaSource;

#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn read_at(at: f64, into: *mut u8, size: usize);
    fn error(words: *const u8, length: usize);
    fn samples(data: *const u8, size: usize);
}

#[derive(Clone)]
pub(super) struct Version(u64);

impl Version {
    pub(super) fn extension(&self) -> Option<&str> {
        None
    }

    pub(super) fn check(&self) -> Result<(), String> {
        Ok(())
    }

    pub(super) fn file(&self) -> Result<File, String> {
        Ok(File {
            at: 0,
            length: self.0,
        })
    }
}

pub(super) struct File {
    at: u64,
    length: u64,
}

impl Read for File {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let n = (bytes.len() as u64).min(self.length.saturating_sub(self.at)) as usize;
        if n != 0 {
            unsafe { read_at(self.at as f64, bytes.as_mut_ptr(), n) }
            self.at += n as u64;
        }
        Ok(n)
    }
}

impl Seek for File {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        self.at = match from {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(n) => self.length.checked_add_signed(n),
            SeekFrom::Current(n) => self.at.checked_add_signed(n),
        }
        .ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

impl MediaSource for File {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        Some(self.length)
    }
}

thread_local!(static FILE: RefCell<Option<Recording>> = const { RefCell::new(None) });

#[unsafe(no_mangle)]
pub extern "C" fn open(
    size: f64,
    rate: u32,
    frames: f64,
    origin: f64,
    until: f64,
    linear: bool,
    chain: bool,
) {
    FILE.set(Some(Recording {
        rate,
        frames: frames as u64,
        seconds: frames / f64::from(rate),
        version: Version(size as u64),
        origin: origin as i64,
        until: until as i64,
        index: Arc::new(Index {
            linear,
            chain,
            ..Index::default()
        }),
        reader: Default::default(),
        shelf: Default::default(),
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn index(kind: u32, a: f64, b: f64) {
    FILE.with_borrow_mut(|file| {
        let index = Arc::get_mut(&mut file.as_mut().unwrap().index).unwrap();
        match kind {
            0 => index.points.push(Point {
                frame: a as i64,
                place: b as i64,
            }),
            1 => index.clusters.push((a, b as u64)),
            _ => {
                index.gaps.insert(a as i64, b as i64);
            }
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn window(index: u32) {
    FILE.with_borrow(|file| {
        let mut bytes = Vec::new();
        match file.as_ref().unwrap().window(index, &mut bytes) {
            Ok(()) => unsafe { samples(bytes.as_ptr(), bytes.len()) },
            Err(e) => unsafe { error(e.as_ptr(), e.len()) },
        }
    });
}
