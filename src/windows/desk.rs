use super::Place;
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use smithay_client_toolkit::{
    delegate_dispatch2, delegate_registry,
    dispatch2::Dispatch2,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
};
use std::{any::Any, collections::HashMap, error::Error};
use wayland_client::{
    Connection, Proxy, QueueHandle,
    backend::{Backend, ObjectId},
    globals::registry_queue_init,
    protocol::{wl_output::WlOutput, wl_surface::WlSurface},
};
use wayland_protocols::wp::idle_inhibit::zv1::client::{
    zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1 as Inhibitors,
    zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1 as Inhibitor,
};
use winit::window::Window;
use x11rb::{
    connection::{Connection as _, RequestConnection},
    protocol::{
        randr::ConnectionExt as _,
        screensaver::{self, ConnectionExt as _},
        xproto::ConnectionExt as _,
    },
};

#[derive(Default)]
pub struct Output {
    pub model: String,
    pub place: Option<Place>,
}

type Outputs = HashMap<String, Output>;

struct Desk {
    registry: RegistryState,
    outputs: OutputState,
}

impl OutputHandler for Desk {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
}

impl ProvidesRegistryState for Desk {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

delegate_registry!(Desk);
delegate_dispatch2!(Desk);

struct Quiet;

impl<I: Proxy> Dispatch2<I, Desk> for Quiet {
    fn event(&self, _: &mut Desk, _: &I, _: I::Event, _: &Connection, _: &QueueHandle<Desk>) {}
}

pub fn outputs(wayland: bool) -> Outputs {
    let found = if wayland {
        wayland_outputs()
    } else {
        x11_outputs()
    };
    found.unwrap_or_else(|error| {
        eprintln!("gemma windows: {error}");
        Outputs::default()
    })
}

fn wayland_outputs() -> Result<Outputs, Box<dyn Error>> {
    let (globals, mut queue) = registry_queue_init(&Connection::connect_to_env()?)?;
    let mut desk = Desk {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &queue.handle()),
    };
    queue.roundtrip(&mut desk)?;
    let found = desk.outputs.outputs().filter_map(|output| {
        let info = desk.outputs.info(&output)?;
        let place = info.logical_position.zip(info.logical_size);
        let output = Output {
            model: info.model,
            place: place.map(|((x, y), (w, h))| [x, y, w, h].map(f64::from)),
        };
        Some((info.name?, output))
    });
    Ok(found.collect())
}

fn x11_outputs() -> Result<Outputs, Box<dyn Error>> {
    let (x, screen) = x11rb::connect(None)?;
    let root = x.setup().roots[screen].root;
    let edid = x.intern_atom(true, b"EDID")?.reply()?.atom;
    let resources = x.randr_get_screen_resources_current(root)?.reply()?;
    let mut found = Outputs::default();
    for output in resources.outputs {
        let info = x
            .randr_get_output_info(output, resources.config_timestamp)?
            .reply()?;
        let data = x.randr_get_output_property(output, edid, 0u32, 0, 64, false, false)?;
        let model = data.reply().ok().and_then(|data| model(&data.data));
        let output = Output {
            model: model.unwrap_or_default(),
            place: None,
        };
        found.insert(String::from_utf8(info.name)?, output);
    }
    Ok(found)
}

fn model(edid: &[u8]) -> Option<String> {
    let mut texts = edid.get(54..126)?.chunks(18);
    let name = texts.find(|text| text.starts_with(&[0, 0, 0, 0xfc, 0]))?;
    Some(String::from_utf8_lossy(&name[5..]).trim().to_owned())
}

struct Awake(Connection, Inhibitor);

impl Drop for Awake {
    fn drop(&mut self) {
        self.1.destroy();
        let _ = self.0.flush();
    }
}

pub fn keep_awake(window: &dyn Window) -> Result<Box<dyn Any>, Box<dyn Error>> {
    let display = window.rwh_06_display_handle().display_handle()?.as_raw();
    let surface = window.rwh_06_window_handle().window_handle()?.as_raw();
    let (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(surface)) =
        (display, surface)
    else {
        let (x, _) = x11rb::connect(None)?;
        x.extension_information(screensaver::X11_EXTENSION_NAME)?;
        x.screensaver_query_version(1, 1)?.reply()?;
        x.screensaver_suspend(1)?.check()?;
        return Ok(Box::new(x));
    };
    let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
    let connection = Connection::from_backend(backend);
    let id =
        unsafe { ObjectId::from_ptr(WlSurface::interface(), surface.surface.as_ptr().cast())? };
    let surface = WlSurface::from_id(&connection, id)?;
    let (globals, queue) = registry_queue_init::<Desk>(&connection)?;
    let inhibitors: Inhibitors = globals.bind(&queue.handle(), 1..=1, Quiet)?;
    let inhibitor = inhibitors.create_inhibitor(&surface, &queue.handle(), Quiet);
    inhibitors.destroy();
    connection.flush()?;
    Ok(Box::new(Awake(connection, inhibitor)))
}

#[test]
fn a_monitor_says_its_model() {
    let mut edid = [0; 128];
    edid[72..90].copy_from_slice(b"\0\0\0\xfc\0DELL U2720Q\n ");
    assert_eq!(model(&edid).as_deref(), Some("DELL U2720Q"));
    assert_eq!(model(&[0; 128]), None);
    assert_eq!(model(&[]), None);
}
