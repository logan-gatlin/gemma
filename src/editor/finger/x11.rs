use super::screen::{Watch, wait};
use crate::editor::pos;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gpui::{TouchEvent, TouchId, TouchPhase, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{collections::HashMap, io::PipeReader};
use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xinput::{
            ConnectionExt, Device, DeviceClassData, EventMask, TouchBeginEvent, TouchMode,
            XIEventMask,
        },
    },
    rust_connection::RustConnection,
};

struct Glass {
    connection: RustConnection,
    direct: HashMap<u16, bool>,
    told: UnboundedSender<TouchEvent>,
}

impl Glass {
    fn touches(&mut self, device: u16) -> Option<bool> {
        if let Some(known) = self.direct.get(&device) {
            return Some(*known);
        }
        let asked = self.connection.xinput_xi_query_device(device).ok()?;
        let answer = asked.reply().ok()?;
        let direct = answer.infos.iter().flat_map(|info| &info.classes).any(
            |class| matches!(&class.data, DeviceClassData::Touch(touch) if touch.mode == TouchMode::DIRECT),
        );
        self.direct.insert(device, direct);
        Some(direct)
    }

    fn tell(&mut self, phase: TouchPhase, event: &TouchBeginEvent) {
        if self.touches(event.sourceid) == Some(true) {
            let [x, y] = [event.event_x, event.event_y].map(|at| at as f32 / 65536.);
            let _ = self.told.unbounded_send(TouchEvent {
                id: TouchId(event.detail.into()),
                phase,
                position: pos(x, y),
                ..Default::default()
            });
        }
    }

    fn watch(mut self, stop: &PipeReader) {
        while let Ok(event) = self.connection.poll_for_event() {
            match event {
                Some(Event::XinputTouchBegin(event)) => self.tell(TouchPhase::Started, &event),
                Some(Event::XinputTouchUpdate(event)) => self.tell(TouchPhase::Moved, &event),
                Some(Event::XinputTouchEnd(event)) => self.tell(TouchPhase::Ended, &event),
                Some(_) => {}
                None => {
                    let [_, stops] = wait(self.connection.stream(), stop);
                    if stops {
                        break;
                    }
                }
            }
        }
    }
}

pub(super) struct Screen {
    waits: Option<(Glass, UnboundedReceiver<TouchEvent>)>,
    watch: Option<Watch>,
}

impl Screen {
    pub(super) fn open(window: &Window) -> Option<Self> {
        let RawWindowHandle::Xcb(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        let (connection, _) = x11rb::connect(None).ok()?;
        let version = connection
            .xinput_xi_query_version(2, 2)
            .ok()?
            .reply()
            .ok()?;
        if (version.major_version, version.minor_version) < (2, 2) {
            return None;
        }
        let mask = XIEventMask::TOUCH_BEGIN | XIEventMask::TOUCH_UPDATE | XIEventMask::TOUCH_END;
        let masks = [EventMask {
            deviceid: Device::ALL_MASTER.into(),
            mask: vec![mask],
        }];
        let selected = connection.xinput_xi_select_events(handle.window.get(), &masks);
        selected.ok()?.check().ok()?;
        let (told, touches) = unbounded();
        let glass = Glass {
            connection,
            direct: HashMap::new(),
            told,
        };
        Some(Self {
            waits: Some((glass, touches)),
            watch: None,
        })
    }

    pub(super) fn listen(&mut self) -> Option<UnboundedReceiver<TouchEvent>> {
        let (glass, touches) = self.waits.take()?;
        self.watch = Watch::begin(move |stop| glass.watch(stop));
        Some(touches)
    }
}
