use memmap2::MmapMut;
use std::{
    io,
    path::Path,
    sync::atomic::{AtomicI32, Ordering::SeqCst},
};

const HEADER: usize = 64;
const PLACES: usize = 3;

#[derive(Debug, PartialEq)]
pub enum Newest<'a> {
    Black,
    Picture(&'a [u8]),
}

pub struct Pages {
    map: MmapMut,
    size: usize,
    seen: i32,
}

impl Pages {
    pub fn open(path: &Path, width: u32, height: u32) -> io::Result<Option<Self>> {
        let file = gemma_shared::open(path)?;
        let size = width as usize * height as usize * 4;
        if file.metadata()?.len() != (HEADER + PLACES * size) as u64 {
            return Ok(None);
        }
        let map = unsafe { MmapMut::map_mut(&file)? };
        Ok(Some(Self { map, size, seen: 0 }))
    }

    fn cell(&self, at: usize) -> &AtomicI32 {
        assert!(at * 4 < HEADER);
        unsafe { &*self.map.as_ptr().cast::<AtomicI32>().add(at) }
    }

    pub fn ask(&self) {
        self.cell(0).fetch_add(1, SeqCst);
    }

    pub fn read<T>(&mut self, look: impl FnOnce(Newest) -> T) -> Option<T> {
        let mut newest = self.cell(1).load(SeqCst);
        if newest == self.seen {
            return None;
        }
        loop {
            self.cell(2).store((newest & 3) + 1, SeqCst);
            let now = self.cell(1).load(SeqCst);
            if now == newest {
                break;
            }
            newest = now;
        }
        self.seen = newest;
        let place = (newest & 3) as usize;
        let result = look(if place == PLACES {
            Newest::Black
        } else {
            let start = HEADER + place * self.size;
            Newest::Picture(&self.map[start..start + self.size])
        });
        self.cell(2).store(0, SeqCst);
        Some(result)
    }
}

#[test]
fn a_page_is_read_once_and_kept_from_the_writer_while_it_is_read() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("page");
    let file = std::fs::File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    file.set_len((HEADER + PLACES * 8) as u64).unwrap();
    let mut writer = unsafe { MmapMut::map_mut(&file) }.unwrap();
    let mut pages = Pages::open(&path, 2, 1).unwrap().unwrap();
    assert!(!path.exists());
    assert_eq!(pages.read(|_| ()), None);
    writer[HEADER + 8..HEADER + 16].copy_from_slice(&[7; 8]);
    writer[4..8].copy_from_slice(&(4 + 1i32).to_ne_bytes());
    let read = pages.read(|newest| (newest == Newest::Picture(&[7; 8]), writer[8]));
    assert_eq!(read, Some((true, 2)));
    assert_eq!(writer[8], 0);
    assert_eq!(pages.read(|_| ()), None);
    writer[4..8].copy_from_slice(&(8 + 3i32).to_ne_bytes());
    assert_eq!(pages.read(|newest| newest == Newest::Black), Some(true));
}
