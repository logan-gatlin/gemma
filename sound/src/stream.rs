use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
};

pub struct Stream {
    bytes: BufReader<File>,
    at: u64,
    adts: bool,
}

impl Stream {
    pub fn new(mut file: File, at: u64, adts: bool) -> Option<Self> {
        file.seek(SeekFrom::Start(at)).ok()?;
        Some(Self {
            bytes: BufReader::new(file),
            at,
            adts,
        })
    }

    pub fn find(&mut self, data: &[u8]) -> Option<(u64, bool)> {
        let mut lost = 0;
        let mut at = self.at;
        loop {
            let mut head = [0; 10];
            let n = if self.adts { 7 } else { 4 };
            self.bytes.read_exact(&mut head[..n]).ok()?;
            if head.starts_with(b"ID3") {
                self.bytes.read_exact(&mut head[n..]).ok()?;
                let mut size = head[6..].iter().try_fold(0_u64, |size, &b| {
                    (b < 128).then_some((size << 7) | u64::from(b))
                })?;
                if head[3] == 4 && head[5] & 16 != 0 {
                    size += 10;
                }
                at += 10 + size;
                self.bytes.seek_relative(size as i64).ok()?;
                continue;
            }
            let header = if self.adts {
                if head[1] & 1 == 0 { 9 } else { 7 }
            } else {
                0
            };
            let size = header + data.len();
            let matches = if self.adts {
                let length = (usize::from(head[3] & 3) << 11)
                    | (usize::from(head[4]) << 3)
                    | usize::from(head[5] >> 5);
                head[0] == 255 && head[1] & 0xf6 == 0xf0 && length == size
            } else {
                data.starts_with(&head[..n])
            };
            if matches {
                self.bytes.seek_relative(size as i64 - n as i64).ok()?;
                self.at = at + size as u64;
                return Some((at, lost > 0));
            }
            lost += 1;
            at += 1;
            if lost > 1 << 24 {
                return None;
            }
            self.bytes.seek_relative(1 - n as i64).ok()?;
        }
    }
}
