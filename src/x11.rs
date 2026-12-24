use gpui::{App, Window};
use std::{cell::Cell, rc::Rc, time::Duration};
use x11rb::{
    connection::Connection,
    errors::ReplyError,
    protocol::xproto::{AtomEnum, ClientMessageEvent, ConnectionExt, EventMask},
};

const TRIES: usize = 40;
const PAUSE: Duration = Duration::from_millis(50);

pub fn request_first_frame(window: &Window, cx: &App) {
    if cx.compositor_name() != "X11" {
        return;
    }
    let drawn = Rc::new(Cell::new(false));
    window.on_next_frame({
        let drawn = drawn.clone();
        move |_, _| drawn.set(true)
    });
    cx.spawn(async move |cx| {
        for _ in 0..TRIES {
            cx.background_executor().timer(PAUSE).await;
            if drawn.get() {
                return;
            }
            let sent = cx
                .background_executor()
                .spawn(async { message_own_windows() });
            if let Err(error) = sent.await {
                eprintln!("Gemma could not ask X11 for its first frame: {error}");
                return;
            }
        }
    })
    .detach();
}

fn message_own_windows() -> Result<(), ReplyError> {
    let Ok((connection, _)) = x11rb::connect(None) else {
        return Ok(());
    };
    let process = connection.intern_atom(false, b"_NET_WM_PID")?.reply()?.atom;
    let mut windows: Vec<_> = connection.setup().roots.iter().map(|s| s.root).collect();
    while !windows.is_empty() {
        let replies = windows
            .iter()
            .map(|&window| {
                let owner =
                    connection.get_property(false, window, process, AtomEnum::CARDINAL, 0, 1)?;
                Ok((window, owner, connection.query_tree(window)?))
            })
            .collect::<Result<Vec<_>, ReplyError>>()?;
        windows.clear();
        for (window, owner, tree) in replies {
            let owner = owner.reply().ok().and_then(|owner| owner.value32()?.next());
            if owner == Some(std::process::id()) {
                let message = ClientMessageEvent::new(32, window, process, [0; 5]);
                connection.send_event(false, window, EventMask::NO_EVENT, message)?;
            }
            windows.extend(tree.reply().into_iter().flat_map(|tree| tree.children));
        }
    }
    connection.flush()?;
    Ok(())
}
