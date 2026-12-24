use film_length::{Clusters, clusters, is_matroska};
use std::{
    cell::OnceCell,
    fs::File,
    io::{Error, ErrorKind, Read, Result, Seek, SeekFrom},
    path::Path,
};
use symphonia::core::io::MediaSource;

pub struct Matroska {
    file: File,
    clusters: OnceCell<Clusters>,
}

impl Matroska {
    pub fn new(path: &Path) -> Option<Self> {
        let file = File::open(path).ok()?;
        is_matroska(&file).then_some(Self {
            file,
            clusters: OnceCell::new(),
        })
    }

    pub fn from(&self, seconds: f64) -> Option<Splice> {
        let look = || clusters(&self.file).unwrap_or_default();
        let clusters = &self.clusters.get_or_init(look).list;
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
