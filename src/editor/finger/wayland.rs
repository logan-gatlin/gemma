use crate::editor::{Pos, pos};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gpui::{TouchEvent, TouchId, TouchPhase, Window};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use std::{
    collections::HashMap,
    io::{PipeReader, PipeWriter, pipe},
    os::fd::AsRawFd,
    thread::{self, JoinHandle},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
    backend::{Backend, ObjectId},
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry, wl_seat, wl_surface::WlSurface, wl_touch},
};

struct Glass {
    surface: ObjectId,
    seat: wl_seat::WlSeat,
    touch: Option<wl_touch::WlTouch>,
    down: HashMap<i32, (TouchId, Pos)>,
    count: u64,
    told: UnboundedSender<TouchEvent>,
}

impl Glass {
    fn tell(&self, phase: TouchPhase, id: TouchId, position: Pos) {
        let _ = self.told.unbounded_send(TouchEvent {
            id,
            phase,
            position,
            ..Default::default()
        });
    }

    fn watch(mut self, mut queue: EventQueue<Self>, stop: &PipeReader) {
        while queue.dispatch_pending(&mut self).is_ok() {
            let _ = queue.flush();
            let Some(guard) = queue.prepare_read() else {
                continue;
            };
            let mut waits =
                [guard.connection_fd().as_raw_fd(), stop.as_raw_fd()].map(|fd| libc::pollfd {
                    fd,
                    events: libc::POLLIN,
                    revents: 0,
                });
            unsafe { libc::poll(waits.as_mut_ptr(), 2, -1) };
            let [comes, stops] = waits.map(|wait| wait.revents != 0);
            if stops || comes && guard.read().is_err() {
                break;
            }
        }
        let _ = queue.flush();
    }
}

impl Drop for Glass {
    fn drop(&mut self) {
        if let Some(touch) = self.touch.take() {
            touch.release();
        }
        self.seat.release();
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Glass {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Glass {
    fn event(
        glass: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(has),
        } = event
        else {
            return;
        };
        if !has.contains(wl_seat::Capability::Touch) {
            if let Some(touch) = glass.touch.take() {
                touch.release();
            }
        } else if glass.touch.is_none() {
            glass.touch = Some(seat.get_touch(queue, ()));
        }
    }
}

impl Dispatch<wl_touch::WlTouch, ()> for Glass {
    fn event(
        glass: &mut Self,
        _: &wl_touch::WlTouch,
        event: wl_touch::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_touch::Event::Down {
                surface, id, x, y, ..
            } if surface.id() == glass.surface => {
                glass.count += 1;
                let (known, at) = (TouchId(glass.count), pos(x as f32, y as f32));
                glass.down.insert(id, (known, at));
                glass.tell(TouchPhase::Started, known, at);
            }
            wl_touch::Event::Motion { id, x, y, .. } => {
                let Some((known, at)) = glass.down.get_mut(&id) else {
                    return;
                };
                *at = pos(x as f32, y as f32);
                let (known, at) = (*known, *at);
                glass.tell(TouchPhase::Moved, known, at);
            }
            wl_touch::Event::Up { id, .. } => {
                if let Some((known, at)) = glass.down.remove(&id) {
                    glass.tell(TouchPhase::Ended, known, at);
                }
            }
            wl_touch::Event::Cancel => {
                for (known, at) in std::mem::take(&mut glass.down).into_values() {
                    glass.tell(TouchPhase::Cancelled, known, at);
                }
            }
            _ => {}
        }
    }
}

pub(super) struct Screen {
    waits: Option<(Glass, EventQueue<Glass>, UnboundedReceiver<TouchEvent>)>,
    watch: Option<(PipeWriter, JoinHandle<()>)>,
}

impl Screen {
    pub(super) fn open(window: &Window) -> Option<Self> {
        let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else {
            return None;
        };
        let RawWindowHandle::Wayland(handle) =
            HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        let (backend, surface) = unsafe {
            (
                Backend::from_foreign_display(display.display.as_ptr().cast()),
                ObjectId::from_ptr(WlSurface::interface(), handle.surface.as_ptr().cast()).ok()?,
            )
        };
        let conn = Connection::from_backend(backend);
        let (globals, mut queue) = registry_queue_init::<Glass>(&conn).ok()?;
        let seat = globals.bind(&queue.handle(), 5..=5, ()).ok()?;
        globals.destroy();
        let (told, touches) = unbounded();
        let mut glass = Glass {
            surface,
            seat,
            touch: None,
            down: HashMap::new(),
            count: 0,
            told,
        };
        queue.roundtrip(&mut glass).ok()?;
        Some(Self {
            waits: Some((glass, queue, touches)),
            watch: None,
        })
    }

    pub(super) fn listen(&mut self) -> Option<UnboundedReceiver<TouchEvent>> {
        let (glass, queue, _) = self.waits.as_mut()?;
        queue.dispatch_pending(glass).ok()?;
        glass.touch.as_ref()?;
        let (stop, stopper) = pipe().ok()?;
        let (glass, queue, touches) = self.waits.take()?;
        let watch = thread::spawn(move || glass.watch(queue, &stop));
        self.watch = Some((stopper, watch));
        Some(touches)
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        if let Some((stopper, watch)) = self.watch.take() {
            drop(stopper);
            let _ = watch.join();
        }
    }
}
