use gemma::{DisplayFrame, Endpoint, LiveGraph, Presenter};
use std::cell::RefCell;

thread_local!(static PRESENTER: RefCell<Presenter> = RefCell::default());

pub fn look(live: &mut LiveGraph, ids: &[String], inspect: Option<&Endpoint>) -> DisplayFrame {
    let paint = live.prepare_preview(ids, inspect, false, None);
    PRESENTER
        .with_borrow_mut(|presenter| paint(presenter))
        .unwrap()
}
