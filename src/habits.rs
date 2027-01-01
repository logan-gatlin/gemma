use crate::editor::{memory, remembered, revise};
use gpui::{App, Bounds, DisplayId, Pixels, Window, WindowBounds, point, px, size};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

const FILE: &str = "habits.json";
const USUAL: [f32; 2] = [1180., 760.];
const PLACES: bool = cfg!(not(target_os = "linux"));

#[derive(Clone, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Habits {
    pub window: Option<Frame>,
    pub chat: Option<f32>,
    pub film: Option<String>,
    pub newest: bool,
    pub all: BTreeSet<String>,
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Serialize)]
enum Spread {
    #[default]
    Window,
    Large,
    Full,
}

#[derive(Clone, Default, Deserialize, PartialEq, Serialize)]
pub struct Frame {
    size: [f32; 2],
    place: Option<[f32; 2]>,
    screen: Option<String>,
    spread: Spread,
}

type Change = Box<dyn FnOnce(&mut Habits) + Send>;

static KNOWN: LazyLock<Mutex<Habits>> = LazyLock::new(|| {
    let known = file().map(|file| remembered(&file));
    Mutex::new(known.unwrap_or_default())
});
static DUE: Mutex<Vec<Change>> = Mutex::new(vec![]);
static WRITING: Mutex<()> = Mutex::new(());

fn file() -> Option<PathBuf> {
    memory(FILE).filter(|_| !cfg!(test))
}

fn held<T>(lock: &'static Mutex<T>) -> MutexGuard<'static, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn known<T>(read: impl FnOnce(&Habits) -> T) -> T {
    read(&held(&KNOWN))
}

pub fn learn(change: impl Fn(&mut Habits) + Send + 'static) {
    let changed = {
        let mut known = held(&KNOWN);
        let before = known.clone();
        change(&mut known);
        *known != before
    };
    if changed {
        held(&DUE).push(Box::new(change));
        std::thread::spawn(finish);
    }
}

pub fn finish() {
    let _alone = held(&WRITING);
    let due = std::mem::take(&mut *held(&DUE));
    if let Some(file) = file().filter(|_| !due.is_empty()) {
        let _ = revise(&file, |habits: &mut Habits| {
            for change in due {
                change(habits);
            }
        });
    }
}

pub fn keep_frame(window: &Window, cx: &App) {
    let bounds = window.window_bounds();
    let spread = match bounds {
        _ if window.is_fullscreen() => Spread::Full,
        WindowBounds::Fullscreen(_) => Spread::Full,
        WindowBounds::Maximized(_) => Spread::Large,
        WindowBounds::Windowed(_) => Spread::Window,
    };
    let screen = window.display(cx).and_then(|screen| screen.uuid().ok());
    let screen = screen.map(|screen| screen.to_string());
    let bounds = bounds.get_bounds();
    let place = PLACES.then(|| [bounds.origin.x.into(), bounds.origin.y.into()]);
    let size = [bounds.size.width.into(), bounds.size.height.into()];
    learn(move |habits| {
        let old = habits.window.take().unwrap_or_default();
        let whole = spread == Spread::Window || PLACES;
        habits.window = Some(Frame {
            size: if whole { size } else { old.size },
            place,
            screen: screen.clone(),
            spread,
        });
    });
}

pub fn frame(cx: &App) -> (WindowBounds, Option<DisplayId>) {
    let Frame {
        size: [wide, high],
        place,
        screen,
        spread,
    } = known(|habits| habits.window.clone()).unwrap_or_default();
    let screen = screen.and_then(|name| {
        let mut screens = cx.displays().into_iter();
        screens.find(|screen| screen.uuid().is_ok_and(|own| own.to_string() == name))
    });
    let room = screen.clone().or_else(|| cx.primary_display());
    let room = room.map(|screen| screen.visible_bounds().size);
    let wanted = if wide < 1. || high < 1. {
        size(px(USUAL[0]), px(USUAL[1]))
    } else {
        size(px(wide), px(high))
    };
    let extent = room
        .filter(|room| room.width > px(1.) && room.height > px(1.))
        .map_or(wanted, |room| wanted.min(&room));
    let id = screen.as_ref().map(|screen| screen.id());
    let bounds = match (place, &screen) {
        (Some([x, y]), Some(_)) => Bounds::<Pixels>::new(point(px(x), px(y)), extent),
        _ => Bounds::centered(id, extent, cx),
    };
    let bounds = match spread {
        Spread::Window => WindowBounds::Windowed(bounds),
        Spread::Large => WindowBounds::Maximized(bounds),
        Spread::Full => WindowBounds::Fullscreen(bounds),
    };
    (bounds, id)
}
