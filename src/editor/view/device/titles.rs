use std::collections::HashMap;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    backend::ObjectId,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry,
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1::{self as handle, ExtForeignToplevelHandleV1 as Handle},
    ext_foreign_toplevel_list_v1::{self as list, ExtForeignToplevelListV1 as List},
};
use x11rb::{
    connection::Connection as _,
    protocol::xproto::{AtomEnum, ConnectionExt, MapState},
};

pub(super) fn list() -> Vec<String> {
    let names = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        wayland()
    } else {
        x11()
    };
    let mut names = names.unwrap_or_default();
    names.retain(|name| !name.trim().is_empty());
    names.sort();
    names.dedup();
    names
}

fn x11() -> Option<Vec<String>> {
    let (connection, screen) = x11rb::connect(None).ok()?;
    let root = connection.setup().roots[screen].root;
    let atom = |name| Some(connection.intern_atom(true, name).ok()?.reply().ok()?.atom);
    let read = |window, atom: u32| {
        connection
            .get_property(false, window, atom, AtomEnum::ANY, 0, 65536)
            .ok()?
            .reply()
            .ok()
    };
    let listed = read(root, atom(b"_NET_CLIENT_LIST")?);
    let clients: Vec<_> = match listed.as_ref().and_then(|p| p.value32()) {
        Some(ids) => ids.collect(),
        None => connection.query_tree(root).ok()?.reply().ok()?.children,
    };
    let title = atom(b"_NET_WM_NAME")?;
    Some(
        clients
            .into_iter()
            .filter_map(|id| {
                let attributes = connection.get_window_attributes(id).ok()?.reply().ok()?;
                if attributes.override_redirect || attributes.map_state == MapState::UNMAPPED {
                    return None;
                }
                let property = read(id, title)
                    .filter(|p| !p.value.is_empty())
                    .or_else(|| read(id, AtomEnum::WM_NAME.into()))?;
                Some(
                    String::from_utf8_lossy(&property.value)
                        .trim_end_matches('\0')
                        .to_owned(),
                )
            })
            .collect(),
    )
}

#[derive(Default)]
struct Titles(HashMap<ObjectId, String>);

fn wayland() -> Option<Vec<String>> {
    let connection = Connection::connect_to_env().ok()?;
    let (globals, mut events) = registry_queue_init::<Titles>(&connection).ok()?;
    let list: List = globals.bind(&events.handle(), 1..=1, ()).ok()?;
    let mut names = Titles::default();
    events.roundtrip(&mut names).ok()?;
    list.stop();
    Some(names.0.into_values().collect())
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Titles {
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

impl Dispatch<List, ()> for Titles {
    fn event(
        _: &mut Self,
        _: &List,
        _: list::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
    wayland_client::event_created_child!(Titles, List, [list::EVT_TOPLEVEL_OPCODE => (Handle, ())]);
}

impl Dispatch<Handle, ()> for Titles {
    fn event(
        titles: &mut Self,
        window: &Handle,
        event: handle::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            handle::Event::Title { title } => {
                titles.0.insert(window.id(), title);
            }
            handle::Event::Closed => {
                titles.0.remove(&window.id());
            }
            _ => {}
        }
    }
}
