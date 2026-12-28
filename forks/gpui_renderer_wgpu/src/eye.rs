use anyhow::Context as _;
use std::{
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{Receiver, TryRecvError},
    },
    thread::sleep,
    time::{Duration, Instant},
};

const PAUSE: Duration = Duration::from_millis(2);
const PATIENCE: Duration = Duration::from_secs(30);

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub struct Exposure {
    pub(crate) device: Arc<wgpu::Device>,
    pub(crate) buffer: wgpu::Buffer,
    pub(crate) mapped: Receiver<Result<(), wgpu::BufferAsyncError>>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) padded: u32,
    pub(crate) swapped: bool,
}

impl Exposure {
    pub fn developed(self) -> anyhow::Result<Picture> {
        let late = Instant::now() + PATIENCE;
        loop {
            self.device.poll(wgpu::PollType::Poll)?;
            match self.mapped.try_recv() {
                Ok(mapped) => break mapped?,
                Err(TryRecvError::Disconnected) => anyhow::bail!("The picture was dropped"),
                Err(TryRecvError::Empty) => {
                    anyhow::ensure!(Instant::now() < late, "The picture took too long");
                    sleep(PAUSE);
                }
            }
        }
        let row = self.width as usize * 4;
        let mapped = self.buffer.slice(..).get_mapped_range()?;
        let size = row.checked_mul(self.height as usize);
        let mut pixels = Vec::with_capacity(size.context("The picture is too large")?);
        for line in mapped.chunks_exact(self.padded as usize) {
            pixels.extend_from_slice(&line[..row]);
        }
        drop(mapped);
        self.buffer.unmap();
        if self.swapped {
            for pixel in pixels.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
        }
        Ok(Picture {
            width: self.width,
            height: self.height,
            pixels,
        })
    }
}

enum Eye {
    Shut,
    Open,
    Seen(Exposure),
}

static EYE: Mutex<Eye> = Mutex::new(Eye::Shut);

fn turn(eye: Eye) -> Eye {
    let mut own = EYE.lock().unwrap_or_else(PoisonError::into_inner);
    std::mem::replace(&mut own, eye)
}

pub fn look() {
    turn(Eye::Open);
}

pub fn shut() {
    turn(Eye::Shut);
}

pub fn seen() -> Option<Exposure> {
    match turn(Eye::Shut) {
        Eye::Seen(exposure) => Some(exposure),
        other => {
            turn(other);
            None
        }
    }
}

pub(crate) fn looks() -> bool {
    matches!(
        *EYE.lock().unwrap_or_else(PoisonError::into_inner),
        Eye::Open
    )
}

pub(crate) fn see(exposure: Exposure) {
    turn(Eye::Seen(exposure));
}
