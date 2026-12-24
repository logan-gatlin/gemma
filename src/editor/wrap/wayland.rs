use super::Pos;
use gpui::Window;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use std::{cell::RefCell, rc::Rc};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
    backend::{Backend, ObjectId},
    delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_callback, wl_pointer, wl_registry, wl_seat, wl_surface::WlSurface},
};
use wayland_protocols::wp::{
    pointer_constraints::zv1::client::{
        zwp_confined_pointer_v1::ZwpConfinedPointerV1,
        zwp_locked_pointer_v1::ZwpLockedPointerV1,
        zwp_pointer_constraints_v1::{Lifetime, ZwpPointerConstraintsV1},
    },
    pointer_warp::v1::client::wp_pointer_warp_v1::WpPointerWarpV1,
};

#[derive(Default)]
struct Focus {
    serial: Option<u32>,
    frame: Option<wl_callback::WlCallback>,
}

impl Dispatch<wl_callback::WlCallback, ()> for Focus {
    fn event(
        state: &mut Self,
        callback: &wl_callback::WlCallback,
        _: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if state.frame.as_ref() == Some(callback) {
            state.frame = None;
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Focus {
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
impl Dispatch<wl_pointer::WlPointer, ()> for Focus {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter { serial, .. } => state.serial = Some(serial),
            wl_pointer::Event::Leave { .. } => state.serial = None,
            _ => {}
        }
    }
}
delegate_noop!(Focus: ignore wl_seat::WlSeat);
delegate_noop!(Focus: ignore WpPointerWarpV1);
delegate_noop!(Focus: ignore ZwpPointerConstraintsV1);
delegate_noop!(Focus: ignore ZwpLockedPointerV1);
delegate_noop!(Focus: ignore ZwpConfinedPointerV1);

pub(super) struct Session {
    conn: Connection,
    queue: RefCell<EventQueue<Focus>>,
    seat: wl_seat::WlSeat,
    warp: Option<WpPointerWarpV1>,
    constraints: Option<ZwpPointerConstraintsV1>,
}

impl Session {
    pub(super) fn open(window: &Window) -> Option<Rc<Self>> {
        let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else {
            return None;
        };
        let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
        let conn = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<Focus>(&conn).ok()?;
        let qh = queue.handle();
        let seat = globals.bind(&qh, 5..=5, ()).ok()?;
        let warp = globals.bind(&qh, 1..=1, ()).ok();
        let constraints = globals.bind(&qh, 1..=1, ()).ok();
        globals.destroy();
        Some(Rc::new(Self {
            conn,
            queue: RefCell::new(queue),
            seat,
            warp,
            constraints,
        }))
    }

    fn surface(&self, window: &Window) -> Option<WlSurface> {
        let RawWindowHandle::Wayland(handle) =
            HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        let id = unsafe {
            ObjectId::from_ptr(WlSurface::interface(), handle.surface.as_ptr().cast()).ok()?
        };
        WlSurface::from_id(&self.conn, id).ok()
    }

    pub(super) fn begin(self: &Rc<Self>, window: &Window) -> Option<Rc<Grab>> {
        let surface = self.surface(window)?;
        let pointer = self.seat.get_pointer(&self.queue.borrow().handle(), ());
        let grab = Rc::new(Grab {
            session: self.clone(),
            pointer,
            focus: RefCell::default(),
            confinement: RefCell::default(),
            lock: RefCell::default(),
        });
        grab.confine(&surface);
        self.conn.flush().ok()?;
        Some(grab)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(warp) = self.warp.take() {
            warp.destroy();
        }
        if let Some(manager) = self.constraints.take() {
            manager.destroy();
        }
        self.seat.release();
        let _ = self.conn.flush();
    }
}

pub(super) struct Grab {
    session: Rc<Session>,
    pointer: wl_pointer::WlPointer,
    focus: RefCell<Focus>,
    confinement: RefCell<Option<ZwpConfinedPointerV1>>,
    lock: RefCell<Option<ZwpLockedPointerV1>>,
}

impl Grab {
    fn confine(&self, surface: &WlSurface) {
        if let Some(manager) = &self.session.constraints {
            self.confinement.replace(Some(manager.confine_pointer(
                surface,
                &self.pointer,
                None,
                Lifetime::Oneshot,
                &self.session.queue.borrow().handle(),
                (),
            )));
        }
    }
    fn release(&self) {
        if let Some(confined) = self.confinement.take() {
            confined.destroy();
        }
    }
    pub(super) fn dispatch(&self) {
        let _ = self
            .session
            .queue
            .borrow_mut()
            .dispatch_pending(&mut self.focus.borrow_mut());
    }
    fn after_commit(self: &Rc<Self>, window: &Window) {
        let weak = Rc::downgrade(self);
        window.on_next_frame(move |window, _| {
            let Some(grab) = weak.upgrade() else { return };
            grab.dispatch();
            if grab.focus.borrow().frame.is_some() {
                grab.after_commit(window);
                window.refresh();
            } else if let Some(lock) = grab.lock.take() {
                lock.destroy();
                if let Some(surface) = grab.session.surface(window) {
                    grab.confine(&surface);
                }
                let _ = grab.session.conn.flush();
            }
        });
    }

    pub(super) fn warp(self: &Rc<Self>, window: &Window, to: Pos) -> Option<()> {
        if self.lock.borrow().is_some() {
            return None;
        }
        let session = &self.session;
        let surface = session.surface(window)?;
        let x = f32::from(to.x) as f64;
        let y = f32::from(to.y) as f64;
        if let Some(warp) = &session.warp {
            let serial = self.focus.borrow().serial?;
            warp.warp_pointer(&surface, &self.pointer, x, y, serial);
        } else {
            let manager = session.constraints.as_ref()?;
            self.release();
            let lock = manager.lock_pointer(
                &surface,
                &self.pointer,
                None,
                Lifetime::Oneshot,
                &session.queue.borrow().handle(),
                (),
            );
            lock.set_cursor_position_hint(x, y);
            self.focus.borrow_mut().frame =
                Some(surface.frame(&session.queue.borrow().handle(), ()));
            self.lock.replace(Some(lock));
            surface.commit();
            self.after_commit(window);
        }
        session.conn.flush().ok()
    }
}

impl Drop for Grab {
    fn drop(&mut self) {
        self.release();
        if let Some(lock) = self.lock.take() {
            lock.destroy();
        }
        self.pointer.release();
        let _ = self.session.conn.flush();
    }
}
