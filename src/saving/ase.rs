use super::{Failure, Picture, check};
use flate2::{Compression, write::ZlibEncoder};
use std::io::{Seek, SeekFrom, Write};

fn header(width: u32, height: u32, count: u16, size: u32) -> [u8; 128] {
    let mut head = [0; 128];
    head[..4].copy_from_slice(&size.to_le_bytes());
    for (at, word) in [
        (4, 0xa5e0),
        (6, count),
        (8, width as u16),
        (10, height as u16),
        (12, 32),
        (14, 1),
        (18, 100),
        (32, 256),
        (34, 0x101),
    ] {
        head[at..at + 2].copy_from_slice(&word.to_le_bytes());
    }
    head
}

fn frame(
    width: u32,
    height: u32,
    rgba: &[u8],
    duration: u16,
    first: bool,
) -> Result<Vec<u8>, Failure> {
    check(width, height)?;
    if rgba.len() > 128 << 20 {
        return Err("This picture is too large to save as Aseprite.".into());
    }
    if rgba.len() != width as usize * height as usize * 4 {
        return Err("This picture is incomplete.".into());
    }
    let mut frame = vec![0; 16];
    let count = if first { 2_u16 } else { 1 };
    frame[4..6].copy_from_slice(&0xf1fa_u16.to_le_bytes());
    for (at, value) in [(6, count), (8, duration), (12, count)] {
        frame[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    if first {
        frame.extend(31u32.to_le_bytes());
        frame.extend(0x2004u16.to_le_bytes());
        frame.extend([3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 0, 0, 0, 7, 0]);
        frame.extend(b"Layer 1");
    }
    let start = frame.len();
    frame.extend([0; 4]);
    frame.extend(0x2005u16.to_le_bytes());
    frame.extend([0, 0, 0, 0, 0, 0, 255, 2, 0, 0, 0, 0, 0, 0, 0, 0]);
    frame.extend((width as u16).to_le_bytes());
    frame.extend((height as u16).to_le_bytes());
    let mut zip = ZlibEncoder::new(&mut frame, Compression::fast());
    zip.write_all(rgba)?;
    zip.finish()?;
    let size = u32::try_from(frame.len())?;
    frame[start..start + 4].copy_from_slice(&(size - start as u32).to_le_bytes());
    frame[..4].copy_from_slice(&size.to_le_bytes());
    Ok(frame)
}

pub(super) fn aseprite(
    width: u32,
    height: u32,
    rgba: &[u8],
    out: &mut impl Write,
) -> Result<(), Failure> {
    let bytes = frame(width, height, rgba, 100, true)?;
    if bytes.len() > 128 << 20 {
        return Err("This picture is too large to save as Aseprite.".into());
    }
    out.write_all(&header(width, height, 1, 128 + bytes.len() as u32))?;
    out.write_all(&bytes)?;
    Ok(())
}

#[derive(Default)]
pub struct Animation {
    count: u16,
    size: (u32, u32),
}

impl Animation {
    pub fn append(
        &mut self,
        mut file: &std::fs::File,
        picture: &Picture,
        mut ms: u64,
    ) -> Result<u64, Failure> {
        let (w, h) = (picture.width, picture.height);
        if self.count == 0 {
            self.size = (w, h);
            file.write_all(&header(w, h, 0, 128))?;
        } else if self.size != (w, h) {
            return Err("Every frame of an Aseprite file needs the same size.".into());
        }
        loop {
            self.count = self
                .count
                .checked_add(1)
                .ok_or("Aseprite holds at most 65,535 frames.")?;
            let delay = ms.min(u16::MAX.into());
            let bytes = frame(w, h, &picture.pixels, delay as u16, self.count == 1)?;
            let len = file.stream_position()? + bytes.len() as u64;
            if len > 128 << 20 {
                return Err("This animation is too large for Gemma to open as Aseprite.".into());
            }
            file.write_all(&bytes)?;
            file.rewind()?;
            file.write_all(&header(w, h, self.count, len as u32))?;
            file.seek(SeekFrom::Start(len))?;
            ms -= delay;
            if ms == 0 {
                return Ok(len);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;

    #[test]
    fn cels_keep_their_timing_and_transparency() {
        let mut file = tempfile::tempfile().unwrap();
        let mut animation = Animation::default();
        for delay in [67, 120] {
            let picture = Picture {
                width: 1,
                height: 1,
                pixels: vec![30, 42, 8, delay],
            };
            animation.append(&file, &picture, delay.into()).unwrap();
        }
        file.rewind().unwrap();
        let mut bytes = vec![];
        file.read_to_end(&mut bytes).unwrap();
        assert_eq!(
            u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize,
            bytes.len()
        );
        assert_eq!(&bytes[4..8], &[224, 165, 2, 0]);
        let mut next = 128;
        for (delay, layers) in [(67, 31), (120, 0)] {
            let size = u32::from_le_bytes(bytes[next..next + 4].try_into().unwrap()) as usize;
            assert_eq!(bytes[next + 8], delay);
            let cel = &bytes[next + 16 + layers..next + size];
            let mut pixels = vec![];
            flate2::read::ZlibDecoder::new(&cel[26..])
                .read_to_end(&mut pixels)
                .unwrap();
            assert_eq!(pixels, [30, 42, 8, delay]);
            next += size;
        }
        assert_eq!(next, bytes.len());
    }
}
