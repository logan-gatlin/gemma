use rtrb::{Consumer, Producer, RingBuffer};
use std::{hint::black_box, mem::MaybeUninit};

const PAGE: usize = 4096;

pub fn line<T: Copy + Default>(length: usize) -> Box<[T]> {
    let mut line = vec![T::default(); length].into_boxed_slice();
    black_box(&mut line).fill(T::default());
    line
}

pub fn ring<T: Default>(length: usize) -> (Producer<T>, Consumer<T>) {
    let (mut tx, mut rx) = RingBuffer::new(length);
    while tx.push(T::default()).is_ok() {}
    while rx.pop().is_ok() {}
    (tx, rx)
}

pub fn wake<T>(line: &[T]) {
    let bytes = size_of_val(line);
    let start = line.as_ptr().cast::<MaybeUninit<u8>>();
    for at in (0..bytes).step_by(PAGE).chain(bytes.checked_sub(1)) {
        unsafe { start.add(at).read_volatile() };
    }
}

#[cfg(target_os = "linux")]
pub use grip::Grip;

#[cfg(target_os = "linux")]
mod grip {
    use super::PAGE;
    use std::{
        os::fd::{AsRawFd, FromRawFd, OwnedFd},
        sync::atomic::{AtomicUsize, Ordering::Relaxed},
    };

    const MOST: usize = 2048;
    const LARGEST: usize = 256;

    static HELD: AtomicUsize = AtomicUsize::new(0);

    #[derive(Default)]
    pub struct Grip {
        pipes: Vec<OwnedFd>,
        pages: usize,
    }

    fn hold(start: usize, length: usize, pages: usize) -> Option<OwnedFd> {
        let mut ends = [0; 2];
        unsafe {
            if libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) != 0 {
                return None;
            }
            let [out, into] = ends.map(|end| OwnedFd::from_raw_fd(end));
            let part = libc::iovec {
                iov_base: std::ptr::with_exposed_provenance_mut(start),
                iov_len: length,
            };
            let sized = libc::fcntl(into.as_raw_fd(), libc::F_SETPIPE_SZ, (pages * PAGE) as i32);
            let held = libc::vmsplice(
                into.as_raw_fd(),
                &raw const part,
                1,
                libc::SPLICE_F_NONBLOCK,
            );
            (sized > 0 && held == length.cast_signed()).then_some(out)
        }
    }

    impl Grip {
        pub fn new<T>(line: &[T]) -> Self {
            super::wake(line);
            let mut grip = Self::default();
            let range = line.as_ptr_range();
            let (mut start, end) = (range.start.expose_provenance(), range.end.addr());
            while start < end {
                let left = end.div_ceil(PAGE) - start / PAGE;
                let pages = 1 << left.min(LARGEST).ilog2();
                let next = end.min((start / PAGE + pages) * PAGE);
                grip.pages += pages;
                let used = HELD.fetch_add(pages, Relaxed);
                let pipe = (used + pages <= MOST).then(|| hold(start, next - start, pages));
                let Some(pipe) = pipe.flatten() else {
                    break;
                };
                grip.pipes.push(pipe);
                start = next;
            }
            grip
        }
    }

    impl Drop for Grip {
        fn drop(&mut self) {
            HELD.fetch_sub(self.pages, Relaxed);
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub struct Grip;

#[cfg(not(target_os = "linux"))]
impl Grip {
    pub fn new<T>(line: &[T]) -> Self {
        wake(line);
        Self
    }
}

pub fn under<T>(ring: &mut Producer<T>) -> Option<Grip> {
    let free = ring.slots();
    let mut whole = ring.write_chunk_uninit(free).ok()?;
    Some(Grip::new(whole.as_mut_slices().0))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn a_new_line_is_in_memory_before_it_is_used() {
        let line = line::<f32>(1 << 20);
        let start = line.as_ptr().addr().next_multiple_of(PAGE);
        let end = line.as_ptr_range().end.addr() / PAGE * PAGE;
        let mut there = vec![0; (end - start) / PAGE];
        let answer = unsafe {
            let start = std::ptr::with_exposed_provenance_mut(start);
            libc::mincore(start, there.len() * PAGE, there.as_mut_ptr())
        };
        assert_eq!(answer, 0);
        assert!(there.iter().all(|page| page & 1 == 1));
    }

    #[test]
    fn a_new_ring_is_empty_and_takes_as_much_as_it_should() {
        let (mut tx, mut rx) = ring::<u32>(100);
        assert!(rx.pop().is_err());
        assert!((0..100).all(|n| tx.push(n).is_ok()) && tx.push(100).is_err());
        assert!((0..100).all(|n| rx.pop() == Ok(n)));
    }
}
