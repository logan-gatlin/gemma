use memmap2::MmapMut;
use std::{
    fs::File,
    io,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicI32, Ordering::SeqCst},
    },
};

const HEADER: usize = 64;
const PLACES: usize = 3;

pub struct Map(MmapMut);

impl Map {
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    fn cell(&self, at: usize) -> &AtomicI32 {
        assert!(at * 4 < HEADER);
        unsafe { &*self.0.as_ptr().cast::<AtomicI32>().add(at) }
    }
}

pub struct Fresh {
    map: Arc<Map>,
    pub at: Option<usize>,
}

impl Drop for Fresh {
    fn drop(&mut self) {
        self.map.cell(2).store(0, SeqCst);
    }
}

pub struct Pages {
    pub map: Arc<Map>,
    pub file: File,
    pub row: u32,
    size: usize,
    seen: i32,
}

impl Pages {
    pub fn open(path: &Path, width: u32, height: u32) -> io::Result<Option<Self>> {
        let file = gemma_shared::open(path)?;
        let row = (4 * width).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let size = row as usize * height as usize;
        if file.metadata()?.len() != (HEADER + PLACES * size) as u64 {
            return Ok(None);
        }
        let map = Arc::new(Map(unsafe { MmapMut::map_mut(&file)? }));
        Ok(Some(Self {
            map,
            file,
            row,
            size,
            seen: 0,
        }))
    }

    pub fn picture(&self) -> [f64; 2] {
        [3, 4].map(|at| self.map.cell(at).load(SeqCst).into())
    }

    pub fn ask(&self) {
        self.map.cell(0).store(self.seen, SeqCst);
    }

    pub fn fresh(&mut self) -> Option<Fresh> {
        let [newest, held] = [1, 2].map(|at| self.map.cell(at));
        let mut now = newest.load(SeqCst);
        if now == self.seen || held.load(SeqCst) != 0 {
            return None;
        }
        while {
            self.seen = now;
            held.store((now & 3) + 1, SeqCst);
            now = newest.load(SeqCst);
            now != self.seen
        } {}
        let place = (now & 3) as usize;
        Some(Fresh {
            map: self.map.clone(),
            at: (place < PLACES).then_some(HEADER + place * self.size),
        })
    }
}

#[test]
fn a_page_is_read_once_and_kept_from_the_writer_while_it_is_read() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("page");
    let file = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    file.set_len((HEADER + PLACES * 256) as u64).unwrap();
    let writer = Map(unsafe { MmapMut::map_mut(&file) }.unwrap());
    let mut pages = Pages::open(&path, 2, 1).unwrap().unwrap();
    assert!(!path.exists());
    assert!(pages.fresh().is_none());
    writer.cell(1).store(4 + 1, SeqCst);
    let first = pages.fresh().unwrap();
    assert_eq!((first.at, pages.row), (Some(HEADER + 256), 256));
    writer.cell(1).store(8 + 3, SeqCst);
    assert_eq!(writer.cell(2).load(SeqCst), 2);
    assert!(pages.fresh().is_none());
    drop(first);
    assert_eq!(writer.cell(2).load(SeqCst), 0);
    assert_eq!(pages.fresh().unwrap().at, None);
    assert!(pages.fresh().is_none());
}
