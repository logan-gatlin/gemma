use super::Pos;
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    thread::{self, JoinHandle},
    time::Duration,
};

pub(super) const REST: Duration = Duration::from_millis(4);

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum State {
    #[default]
    Waits,
    Holds,
    Free,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Told {
    pub state: State,
    pub way: [f64; 2],
    pub pinned: Option<[f64; 2]>,
    ends: bool,
}

#[derive(Clone, Default)]
pub(super) struct Line(Arc<Mutex<Told>>);

impl Line {
    fn told(&self) -> MutexGuard<'_, Told> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(not(target_os = "macos"))]
    pub fn moved(&self, way: [f64; 2]) {
        let mut told = self.told();
        if told.state != State::Free {
            told.way = [told.way[0] + way[0], told.way[1] + way[1]];
        }
    }

    #[cfg(any(target_os = "macos", test))]
    pub fn dragged(&self, way: [f64; 2], pinned: bool) {
        let sum = |sum: [f64; 2]| [sum[0] + way[0], sum[1] + way[1]];
        let mut told = self.told();
        told.way = sum(told.way);
        if !pinned {
            told.pinned = told.pinned.map(sum);
        }
    }

    pub fn holds(&self) {
        let mut told = self.told();
        if told.state == State::Waits {
            told.state = State::Holds;
            told.pinned = Some(told.way);
        }
    }
}

struct Freed(Line);

impl Drop for Freed {
    fn drop(&mut self) {
        self.0.told().state = State::Free;
    }
}

pub(super) trait Grasp {
    fn tend(&mut self, line: &Line) -> bool;

    fn rest(&mut self) {
        thread::sleep(REST);
    }
}

pub(super) struct Hold {
    line: Line,
    hears: Box<dyn Fn(&Line)>,
    thread: RefCell<Option<JoinHandle<()>>>,
}

impl Hold {
    pub fn new<G: Grasp>(
        hears: impl Fn(&Line) + 'static,
        grasp: impl FnOnce(&Line) -> Option<G> + Send + 'static,
    ) -> Option<Rc<Self>> {
        let line = Line::default();
        let (tell, told) = mpsc::channel();
        let own = line.clone();
        let tends = move || {
            let freed = Freed(own);
            let line = &freed.0;
            let grasp = grasp(line);
            let _ = tell.send(grasp.is_some());
            let Some(mut grasp) = grasp else { return };
            while grasp.tend(line) && !line.told().ends {
                grasp.rest();
            }
            grasp.tend(line);
        };
        let thread = thread::Builder::new().name("pointer".into()).spawn(tends);
        let hold = Self {
            line,
            hears: Box::new(hears),
            thread: RefCell::new(Some(thread.ok()?)),
        };
        told.recv().ok()?.then(|| Rc::new(hold))
    }

    pub fn told(&self) -> Told {
        (self.hears)(&self.line);
        *self.line.told()
    }

    pub fn end(&self) -> Told {
        (self.hears)(&self.line);
        self.line.told().ends = true;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        *self.line.told()
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        self.end();
    }
}

pub(super) fn point([x, y]: [f64; 2]) -> Pos {
    gpui::point(gpui::px(x as f32), gpui::px(y as f32))
}
