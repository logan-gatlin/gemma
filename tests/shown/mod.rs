use gemma::{Connection, DisplayFrame, Endpoint, LiveGraph, Presenter};
use std::cell::RefCell;

thread_local!(static PRESENTER: RefCell<Presenter> = RefCell::default());

pub fn look(live: &mut LiveGraph, ids: &[String], inspect: Option<&Endpoint>) -> DisplayFrame {
    let loose = || Endpoint {
        node: String::new(),
        port: String::new(),
    };
    let wire = inspect.map(|from| Connection::new(from.clone(), loose()));
    let paint = live.prepare_preview(ids, wire.as_ref(), false, None);
    PRESENTER
        .with_borrow_mut(|presenter| paint(presenter))
        .unwrap()
}
