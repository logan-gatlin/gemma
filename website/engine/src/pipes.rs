use super::Response;
use crate::{scripts::Scripts, words};
use std::{
    io,
    path::{Path, PathBuf},
    process::ChildStdin,
};

#[link(wasm_import_module = "page")]
unsafe extern "C" {
    fn open() -> u32;
    fn close(engine: u32);
    fn exchange(engine: u32, line: *const u8, size: usize, blocks: *const u32, count: usize)
    -> u32;
    fn parts() -> usize;
    fn size(part: usize) -> usize;
    fn take(part: usize, to: *mut u8);
}

pub(super) struct Pipes(u32);

impl Pipes {
    pub fn open(
        _: &Path,
        scripts: &Scripts,
        _: Option<PathBuf>,
        _: super::Interrupt,
    ) -> Result<Self, String> {
        scripts.program()?;
        Ok(Self(unsafe { open() }))
    }

    pub fn send(
        &mut self,
        _: Option<&mut ChildStdin>,
        bytes: &[u8],
        blocks: &[&[u8]],
    ) -> io::Result<Result<Response, String>> {
        let places = blocks.iter();
        let places = places.flat_map(|block| [block.as_ptr() as u32, block.len() as u32]);
        let places: Vec<_> = places.collect();
        let kind = unsafe {
            exchange(
                self.0,
                bytes.as_ptr(),
                bytes.len(),
                places.as_ptr(),
                blocks.len(),
            )
        };
        let mut answer = (0..unsafe { parts() }).map(|part| {
            let mut bytes = vec![0; unsafe { size(part) }];
            unsafe { take(part, bytes.as_mut_ptr()) };
            bytes
        });
        let first = answer.next().ok_or(io::ErrorKind::UnexpectedEof)?;
        let blocks: Vec<_> = answer.collect();
        match u8::try_from(kind).unwrap_or_default() {
            b'j' if blocks.is_empty() => Ok(Ok(Response::Json(words::spell(first)))),
            b'j' => Ok(Ok(Response::Blocks {
                json: words::spell(first),
                blocks,
            })),
            b'e' => Ok(Err(serde_json::from_slice(&words::spell(first))?)),
            kind => Ok(Ok(Response::Buffer {
                floats: kind == b'f',
                bytes: first,
            })),
        }
    }
}

impl Drop for Pipes {
    fn drop(&mut self) {
        unsafe { close(self.0) };
    }
}

impl Scripts {
    pub(crate) fn program(&self) -> Result<PathBuf, String> {
        Ok(PathBuf::new())
    }
}
