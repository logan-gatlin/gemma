use std::{
    cell::OnceCell,
    fs::File,
    io::{BufReader, Error, ErrorKind, Read, Result, Seek, SeekFrom},
    path::Path,
};
use symphonia::core::io::MediaSource;

const SEGMENT: u64 = 0x1853_8067;
const INFO: u64 = 0x1549_a966;
const SCALE: u64 = 0x2a_d7b1;
const CLUSTER: u64 = 0x1f43_b675;
const TIME: u64 = 0xe7;
const EBML: u64 = 0x1a45_dfa3;

pub struct Matroska {
    file: File,
    clusters: OnceCell<Vec<(f64, u64)>>,
}

fn number(file: &mut impl Read, length: usize) -> Option<u64> {
    let mut bytes = [0; 8];
    file.read_exact(bytes.get_mut(8_usize.checked_sub(length)?..)?)
        .ok()?;
    Some(u64::from_be_bytes(bytes))
}

fn word(file: &mut impl Read) -> Option<(u64, usize)> {
    let first = number(file, 1)?;
    let more = (first as u8).leading_zeros() as usize;
    let rest = (more < 8).then(|| number(file, more))??;
    Some((first << (8 * more) | rest, more))
}

fn header(file: &mut impl Read) -> Option<(u64, Option<u64>)> {
    let ((kind, _), (size, more)) = (word(file)?, word(file)?);
    let free = (1 << (7 * (more + 1))) - 1;
    Some((kind, Some(size & free).filter(|size| *size != free)))
}

fn clusters(file: &File) -> Option<Vec<(f64, u64)>> {
    let mut file = BufReader::new(file);
    let (mut clusters, mut scale, mut open) = (vec![], 1e-3, None);
    file.rewind().ok()?;
    loop {
        let at = file.stream_position().ok()?;
        let Some((kind, size)) = header(&mut file) else {
            return Some(clusters);
        };
        match (kind, size) {
            (SEGMENT | INFO, _) => {}
            (CLUSTER, _) => {
                let start = file.stream_position().ok()?;
                open = Some((at, size.and_then(|size| start.checked_add(size))));
            }
            (SCALE, Some(size)) => scale = number(&mut file, size as usize)? as f64 * 1e-9,
            (TIME, Some(size)) => {
                let time = number(&mut file, size as usize)? as f64;
                if let Some((at, end)) = open.take() {
                    clusters.push((time * scale, at));
                    if let Some(end) = end {
                        file.seek(SeekFrom::Start(end)).ok()?;
                    }
                }
            }
            (_, Some(size)) => file.seek_relative(i64::try_from(size).ok()?).ok()?,
            _ => return Some(clusters),
        }
    }
}

impl Matroska {
    pub fn new(path: &Path) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        (number(&mut file, 4)? == EBML).then_some(Self {
            file,
            clusters: OnceCell::new(),
        })
    }

    pub fn from(&self, seconds: f64) -> Option<Splice> {
        let look = || clusters(&self.file).unwrap_or_default();
        let clusters = self.clusters.get_or_init(look);
        let after = clusters.partition_point(|(time, _)| *time <= seconds);
        let rest = clusters.get(after.saturating_sub(1))?.1;
        let mut file = self.file.try_clone().ok()?;
        file.rewind().ok()?;
        let head = clusters[0].1;
        Some(Splice { file, head, rest })
    }
}

pub struct Splice {
    file: File,
    head: u64,
    rest: u64,
}

impl Read for Splice {
    fn read(&mut self, out: &mut [u8]) -> Result<usize> {
        if self.head == 0 {
            return self.file.read(out);
        }
        let most = out
            .len()
            .min(usize::try_from(self.head).unwrap_or(usize::MAX));
        let got = self.file.read(&mut out[..most])?;
        self.head -= got as u64;
        if self.head == 0 {
            self.file.seek(SeekFrom::Start(self.rest))?;
        }
        Ok(got)
    }
}

impl Seek for Splice {
    fn seek(&mut self, _: SeekFrom) -> Result<u64> {
        Err(Error::from(ErrorKind::Unsupported))
    }
}

impl MediaSource for Splice {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        None
    }
}
