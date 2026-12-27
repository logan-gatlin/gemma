use film_length::edits;
use std::io::Cursor;

pub(crate) mod allocations {
    use std::{
        alloc::{GlobalAlloc, Layout, System},
        cell::Cell,
    };

    struct Watched;

    thread_local! {
        static FORBIDDEN: Cell<bool> = const { Cell::new(false) };
        static BROKEN: Cell<usize> = const { Cell::new(0) };
    }

    fn note() {
        if FORBIDDEN.get() {
            BROKEN.set(BROKEN.get() + 1);
        }
    }

    unsafe impl GlobalAlloc for Watched {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            note();
            unsafe { System.alloc(layout) }
        }
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            note();
            unsafe { System.alloc_zeroed(layout) }
        }
        unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
            note();
            unsafe { System.dealloc(at, layout) }
        }
    }

    #[global_allocator]
    static WATCHED: Watched = Watched;

    pub fn forbid(work: impl FnOnce()) {
        FORBIDDEN.set(true);
        work();
        FORBIDDEN.set(false);
        assert_eq!(BROKEN.replace(0), 0, "the audio thread touched the heap");
    }
}

#[test]
fn a_file_that_skips_its_first_frames_says_so() {
    fn boxed(kind: &[u8; 4], inside: &[u8]) -> Vec<u8> {
        let size = (inside.len() as u32 + 8).to_be_bytes();
        [&size, &kind[..], inside].concat()
    }
    let words = |words: &[i32]| -> Vec<u8> { words.iter().flat_map(|n| n.to_be_bytes()).collect() };
    let about = |kind: &[u8; 4]| boxed(b"hdlr", &[&words(&[0, 0]), &kind[..]].concat());
    let track = |kind: &[u8; 4], list: &[i32]| {
        let times = boxed(b"mdhd", &words(&[0, 0, 0, 44_100, 0]));
        let media = boxed(b"mdia", &[times, about(kind)].concat());
        let edits = boxed(b"edts", &boxed(b"elst", &words(list)));
        boxed(b"trak", &[edits, media].concat())
    };
    let one = 1 << 16;
    let movie = [
        boxed(b"mvhd", &words(&[0, 0, 0, 1000, 0])),
        track(b"vide", &[0, 1, 9000, 0, one]),
        track(b"soun", &[0, 2, 500, -1, one, 2000, 1024, one]),
    ];
    let file = [
        boxed(b"ftyp", b"M4A "),
        boxed(b"mdat", &[0; 99]),
        boxed(b"moov", &movie.concat()),
    ];
    let found = edits(&mut Cursor::new(file.concat())).unwrap();
    assert_eq!(found.length, 2.5);
    assert_eq!(found.skip, 1024. / 44_100. - 0.5);
    assert!(edits(&mut Cursor::new(b"RIFF and so on".to_vec())).is_none());
}
