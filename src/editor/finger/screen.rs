use super::{wayland, x11};
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{TouchEvent, Window};
use std::{
    io::{PipeReader, PipeWriter, pipe},
    os::fd::AsRawFd,
    thread::{self, JoinHandle},
};

pub(super) enum Screen {
    Wayland(Box<wayland::Screen>),
    X11(Box<x11::Screen>),
}

impl Screen {
    pub(super) fn open(window: &Window) -> Option<Self> {
        let wayland = wayland::Screen::open(window).map(|screen| Self::Wayland(screen.into()));
        wayland.or_else(|| x11::Screen::open(window).map(|screen| Self::X11(screen.into())))
    }

    pub(super) fn listen(&mut self) -> Option<UnboundedReceiver<TouchEvent>> {
        match self {
            Self::Wayland(screen) => screen.listen(),
            Self::X11(screen) => screen.listen(),
        }
    }

    pub(super) fn physical(&self) -> bool {
        matches!(self, Self::X11(_))
    }
}

pub(super) struct Watch {
    stop: Option<PipeWriter>,
    thread: Option<JoinHandle<()>>,
}

impl Watch {
    pub(super) fn begin(work: impl FnOnce(&PipeReader) + Send + 'static) -> Option<Self> {
        let (stopped, stop) = pipe().ok()?;
        Some(Self {
            stop: Some(stop),
            thread: Some(thread::spawn(move || work(&stopped))),
        })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub(super) fn wait(connection: &impl AsRawFd, stop: &PipeReader) -> [bool; 2] {
    let mut waits = [connection.as_raw_fd(), stop.as_raw_fd()].map(|fd| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    });
    unsafe { libc::poll(waits.as_mut_ptr(), 2, -1) };
    waits.map(|wait| wait.revents != 0)
}
