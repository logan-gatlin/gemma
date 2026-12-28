use ffmpeg_sys_next::*;
use std::{
    ffi::{c_int, c_void},
    fs::File,
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::Path,
};

pub(super) struct Input(pub *mut AVIOContext);

impl Input {
    pub fn open(path: &Path) -> Option<Self> {
        let size = 32 * 1024;
        let file = Box::new(BufReader::with_capacity(size, File::open(path).ok()?));
        unsafe {
            let buffer = av_malloc(size);
            if buffer.is_null() {
                return None;
            }
            let opaque = Box::into_raw(file);
            let stream = avio_alloc_context(
                buffer.cast(),
                size as c_int,
                0,
                opaque.cast(),
                Some(read),
                None,
                Some(seek),
            );
            if stream.is_null() {
                drop(Box::from_raw(opaque));
                av_free(buffer);
                return None;
            }
            Some(Self(stream))
        }
    }
}

impl Drop for Input {
    fn drop(&mut self) {
        unsafe {
            drop(Box::from_raw((*self.0).opaque.cast::<BufReader<File>>()));
            av_freep((&raw mut (*self.0).buffer).cast());
            avio_context_free(&mut self.0);
        }
    }
}

unsafe extern "C" fn read(opaque: *mut c_void, buffer: *mut u8, size: c_int) -> c_int {
    let file = unsafe { &mut *opaque.cast::<BufReader<File>>() };
    let bytes = match file.fill_buf() {
        Ok([]) => return AVERROR_EOF,
        Ok(bytes) => bytes,
        Err(_) => return AVERROR(EIO),
    };
    let count = bytes.len().min(size as usize);
    unsafe { buffer.copy_from_nonoverlapping(bytes.as_ptr(), count) };
    file.consume(count);
    count as c_int
}

unsafe extern "C" fn seek(opaque: *mut c_void, offset: i64, from: c_int) -> i64 {
    let file = unsafe { &mut *opaque.cast::<BufReader<File>>() };
    let at = match from & !AVSEEK_FORCE {
        AVSEEK_SIZE => file.get_ref().metadata().map(|info| info.len()),
        0 if offset >= 0 => file.seek(SeekFrom::Start(offset as u64)),
        1 => file.seek(SeekFrom::Current(offset)),
        2 => file.seek(SeekFrom::End(offset)),
        _ => return i64::from(AVERROR(EINVAL)),
    };
    at.map_or(i64::from(AVERROR(EIO)), |n| n as i64)
}
