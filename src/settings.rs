mod book;
pub mod downloads;
pub mod keys;

use crate::{editor, peers};
pub use book::Words;
use book::{Book, place};
use gemma_shared::Stamp;
use gpui::App;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::{
        LazyLock, RwLock, RwLockReadGuard, RwLockWriteGuard,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::Duration,
};

const LOOK: Duration = Duration::from_secs(1);
pub const SYSTEM: &str = "System default";

pub trait Worth: Sized {
    fn read(value: &Value, kind: &Kind) -> Option<Self>;
    fn told(&self) -> Value;
}

impl Worth for bool {
    fn read(value: &Value, _: &Kind) -> Option<Self> {
        value.as_bool()
    }

    fn told(&self) -> Value {
        (*self).into()
    }
}

impl Worth for f64 {
    fn read(value: &Value, kind: &Kind) -> Option<Self> {
        let Kind::Slide(slide) = kind else {
            return None;
        };
        let number = value.as_f64()?;
        (slide.least..=slide.most)
            .contains(&number)
            .then_some(number)
    }

    fn told(&self) -> Value {
        if self.fract() == 0. {
            (*self as i64).into()
        } else {
            (*self).into()
        }
    }
}

impl Worth for String {
    fn read(value: &Value, kind: &Kind) -> Option<Self> {
        let text = value.as_str()?;
        let fits =
            !matches!(kind, Kind::Folder(_)) || text.is_empty() || Path::new(text).is_absolute();
        fits.then(|| text.trim().to_owned())
    }

    fn told(&self) -> Value {
        self.as_str().into()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slide {
    pub least: f64,
    pub most: f64,
    pub step: f64,
    pub unit: &'static str,
    pub late: bool,
}

impl Slide {
    fn wide(&self) -> bool {
        self.least > 0. && self.most / self.least >= 10.
    }

    pub fn share(&self, value: f64) -> f64 {
        if self.wide() {
            (value / self.least).ln() / (self.most / self.least).ln()
        } else {
            (value - self.least) / (self.most - self.least)
        }
    }

    pub fn at(&self, share: f64) -> f64 {
        let share = share.clamp(0., 1.);
        let value = if self.wide() {
            self.least * (self.most / self.least).powf(share)
        } else {
            self.least + (self.most - self.least) * share
        };
        self.fit(value)
    }

    pub fn fit(&self, value: f64) -> f64 {
        let steps = (1. / self.step).round();
        let whole = if steps > 1. {
            (value * steps).round() / steps
        } else {
            (value / self.step).round() * self.step
        };
        whole.clamp(self.least, self.most)
    }

    pub fn says(&self, value: f64) -> String {
        let number = ((value * 100.).round() / 100.).to_string();
        if self.unit.is_empty() {
            number
        } else {
            format!("{number} {}", self.unit)
        }
    }

    pub fn read(&self, text: &str) -> Option<f64> {
        let text = text.trim().trim_end_matches(self.unit).trim();
        let value = text.replace(',', ".").parse::<f64>().ok()?;
        value.is_finite().then(|| self.fit(value))
    }
}

#[derive(Clone, Copy)]
pub enum Kind {
    Switch,
    Choice(&'static [&'static str]),
    Slide(Slide),
    Folder(fn() -> Option<PathBuf>),
    Output,
    Input,
    Text(fn() -> String),
    Keys(keys::Place),
}

const fn slide(least: f64, most: f64, step: f64, unit: &'static str) -> Kind {
    Kind::Slide(Slide {
        least,
        most,
        step,
        unit,
        late: false,
    })
}

const SCALE: Kind = Kind::Slide(Slide {
    least: 75.,
    most: 200.,
    step: 5.,
    unit: "%",
    late: true,
});

pub struct Setting {
    pub key: &'static str,
    pub section: Section,
    pub name: &'static str,
    pub note: &'static str,
    pub also: &'static str,
    pub kind: Kind,
    factory: fn() -> Value,
    reads: fn(&Value) -> Option<Value>,
}

impl Setting {
    pub fn factory(&self) -> Value {
        (self.factory)()
    }

    pub fn says(&self, value: &Value) -> String {
        match self.kind {
            Kind::Switch if value == true => "On".into(),
            Kind::Switch => "Off".into(),
            Kind::Choice(_) => value.as_str().unwrap_or_default().into(),
            Kind::Slide(slide) => slide.says(value.as_f64().unwrap_or_default()),
            Kind::Output | Kind::Input if value == "" => SYSTEM.into(),
            Kind::Folder(_) | Kind::Text(_) | Kind::Output | Kind::Input => {
                value.as_str().unwrap_or_default().into()
            }
            Kind::Keys(_) => keys::says(value),
        }
    }

    pub fn value(&self) -> Value {
        match self.kind {
            Kind::Keys(_) => book().keys.told(self.key),
            _ => book().values.told(self.key),
        }
    }

    pub fn changed(&self) -> bool {
        self.value() != self.factory()
    }

    pub fn reads(&self, value: &Value) -> Option<Value> {
        (self.reads)(value)
    }
}

pub fn bounded(key: &str, value: f64) -> Value {
    match find(key).map(|setting| setting.kind) {
        Some(Kind::Slide(slide)) => value.clamp(slide.least, slide.most).told(),
        _ => Value::Null,
    }
}

pub fn find(key: &str) -> Option<&'static Setting> {
    all().find(|setting| setting.key == key)
}

pub fn all() -> impl Iterator<Item = &'static Setting> + Clone {
    ALL.iter().chain(keys::ALL)
}

macro_rules! choices {
    ($($name:ident { $($way:ident = $word:literal),+ $(,)? })+) => {$(
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($way),+
        }

        impl $name {
            const KIND: Kind = Kind::Choice(&[$($word),+]);
        }

        impl Worth for $name {
            fn read(value: &Value, _: &Kind) -> Option<Self> {
                match value.as_str()? {
                    $($word => Some(Self::$way),)+
                    _ => None,
                }
            }

            fn told(&self) -> Value {
                match self {
                    $(Self::$way => $word.into()),+
                }
            }
        }
    )+};
}

macro_rules! settings {
    ($($section:ident $title:literal {
        $($key:ident: $type:ty = $factory:expr, $kind:expr, $name:literal, $note:literal, $also:literal;)*
    })+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Section {
            $($section),+
        }

        impl Section {
            pub const ALL: &[Self] = &[$(Self::$section),+];

            pub fn title(self) -> &'static str {
                match self {
                    $(Self::$section => $title),+
                }
            }
        }

        static ALL: &[Setting] = &[$($(Setting {
            key: stringify!($key),
            section: Section::$section,
            name: $name,
            note: $note,
            also: $also,
            kind: $kind,
            factory: || <$type as Worth>::told(&$factory),
            reads: |value| <$type as Worth>::read(value, &$kind).map(|value| value.told()),
        },)*)+];

        #[derive(Clone)]
        struct Values {
            $($($key: $type,)*)+
        }

        impl Values {
            fn of(known: &Words) -> Self {
                Self {
                    $($($key: known
                        .get(stringify!($key))
                        .and_then(|value| Worth::read(value, &$kind))
                        .unwrap_or($factory),)*)+
                }
            }

            fn told(&self, key: &str) -> Value {
                match key {
                    $($(stringify!($key) => self.$key.told(),)*)+
                    _ => Value::Null,
                }
            }
        }

        $($(
            pub fn $key() -> $type {
                book().values.$key.clone()
            }
        )*)+
    };
}

choices! {
    Scroll { Zoom = "Zoom", Pan = "Pan" }
    CanvasDrag { Select = "Select", Pan = "Pan" }
    Tooltips { Fast = "Fast", Slow = "After 1 second", Off = "Off" }
    Animations { System = "System", Full = "Full", Reduced = "Reduced" }
    Startup { Projects = "Reopen last projects", Page = "Show start page" }
    HandSpeed { Slow = "Slow", Normal = "Normal", Fast = "Fast" }
    Updates { Install = "Install automatically", Notify = "Notify only", Manual = "Manual" }
}

settings! {
    Canvas "Mouse and canvas" {
        scroll_wheel: Scroll = Scroll::Zoom, Scroll::KIND,
            "Scroll wheel", "Ctrl and the wheel always zoom.", "mouse wheel moves";
        trackpad_scroll: Scroll = Scroll::Pan, Scroll::KIND,
            "Trackpad scroll", "Some fine mouse wheels count as a trackpad.", "two fingers touchpad moves";
        zoom_speed: f64 = 1., slide(0.25, 4., 0.05, "×"),
            "Zoom speed", "", "speed of zooming";
        reverse_zoom: bool = false, Kind::Switch,
            "Reverse zoom direction", "", "turn the zoom around invert natural";
        canvas_drag: CanvasDrag = CanvasDrag::Select, CanvasDrag::KIND,
            "Drag on empty canvas", "", "dragging moves";
        number_drag_speed: f64 = 1., slide(0.25, 4., 0.05, "×"),
            "Number drag speed", "", "speed of dragging a number";
        wrap_pointer: bool = true, Kind::Switch,
            "Wrap pointer at screen edges",
            "While you drag a number. Turn it off for a pen tablet or a remote screen.",
            "mouse goes on";
        hand_cursor: bool = true, Kind::Switch,
            "Use Gemma's hand cursor", "", "mouse pointer";
        tooltips: Tooltips = Tooltips::Fast, Tooltips::KIND,
            "Tooltips", "", "hints under the pointer";
    }
    Interface "Interface" {
        interface_scale: f64 = 100., SCALE,
            "Interface scale", "A small window grows only as far as everything still fits.",
            "look size of everything larger smaller ui dpi";
        animations: Animations = Animations::System, Animations::KIND,
            "Animations", "Reduced shows every change at once.", "look movement motion little";
    }
    Sound "Sound" {
        output_device: String = String::new(), Kind::Output,
            "Output device", "For every node without a device of its own.", "speakers headphones";
        input_device: String = String::new(), Kind::Input,
            "Input device", "For every node without a device of its own.", "microphone";
        cable_click_volume: f64 = 100., slide(0., 100., 1., "%"),
            "Cable click volume", "", "click of a cable loudness";
    }
    Projects "Projects" {
        on_startup: Startup = Startup::Projects, Startup::KIND,
            "On startup", "", "gemma starts with opens";
        play_on_open: bool = true, Kind::Switch,
            "Play projects when they open", "", "plays starts";
        projects_folder: String = String::new(), Kind::Folder(editor::usual_projects),
            "Projects folder", "What is in the old folder stays there.", "folder for projects";
        library_folder: String = String::new(), Kind::Folder(editor::usual_library),
            "Library folder", "For your own nodes and setups. What is in the old folder stays there.",
            "folder for your own nodes";
    }
    Code "Code editor" {
        font_size: f64 = 15., slide(11., 28., 1., ""),
            "Font size", "", "writing nodes size of the letters text larger smaller";
        wrap_lines: bool = false, Kind::Switch,
            "Wrap lines", "", "writing nodes wrap long lines word";
    }
    Ai "AI" {
        allow_ai: bool = true, Kind::Switch,
            "Allow AI to work in Gemma",
            "Claude or another program on this computer. Turning it off also ends its work.",
            "may";
        ai_hand_speed: HandSpeed = HandSpeed::Normal, HandSpeed::KIND,
            "AI hand speed", "", "speed of its hand pace calm quick";
    }
    Network "Network" {
        computer_name: String = String::new(), Kind::Text(peers::usual_name),
            "Computer name", "Other computers see it.", "name of this computer";
    }
    Storage "Updates and storage" {
        updates: Updates = Updates::Install, Updates::KIND,
            "Updates", "", "new versions of gemma load offer tell ask";
        record_slowdowns: bool = true, Kind::Switch,
            "Record slowdowns",
            "Notes what was slow, with the texts of the project, for 60 days. It stays on this computer.",
            "slow moments";
        downloads_folder: String = String::new(), Kind::Folder(downloads::usual),
            "Model downloads folder",
            "For models and files that projects need. Gemma makes a folder of its own in it, for projects opened from now on.",
            "disk folder for loaded models and files";
    }
    Shortcuts "Shortcuts" {}
}

static USUAL: AtomicBool = AtomicBool::new(false);
static BOOK: LazyLock<RwLock<Book>> = LazyLock::new(|| RwLock::new(Book::open(place())));

fn book() -> RwLockReadGuard<'static, Book> {
    BOOK.read().unwrap_or_else(|held| held.into_inner())
}

fn book_mut() -> RwLockWriteGuard<'static, Book> {
    BOOK.write().unwrap_or_else(|held| held.into_inner())
}

pub fn set(key: &'static str, value: impl Into<Value>, cx: &mut App) {
    debug_assert!(find(key).is_some());
    change([(key.to_owned(), value.into())].into_iter().collect(), cx);
}

pub fn change(words: Words, cx: &mut App) {
    let begins = {
        let mut book = book_mut();
        book.change(words);
        book.begins()
    };
    if begins {
        std::thread::spawn(write);
    }
    cx.refresh_windows();
}

pub fn kept() -> Words {
    let kept = all().filter(|setting| setting.changed());
    kept.map(|setting| (setting.key.to_owned(), setting.value()))
        .collect()
}

pub fn restore(words: &Words, cx: &mut App) {
    let all = all().map(|setting| {
        let value = words.get(setting.key).cloned().unwrap_or_default();
        (setting.key.to_owned(), value)
    });
    change(all.collect(), cx);
}

pub fn drop_strange(cx: &mut App) {
    let strange = book().strange();
    change(
        strange.into_iter().map(|key| (key, Value::Null)).collect(),
        cx,
    );
}

pub fn strange() -> Vec<String> {
    book().strange()
}

pub fn trouble() -> Option<String> {
    book().trouble().cloned()
}

impl HandSpeed {
    pub fn slower(self) -> f32 {
        match self {
            Self::Slow => 1.7,
            Self::Normal => 1.,
            Self::Fast => 0.5,
        }
    }
}

pub fn folder(text: &str) -> Option<PathBuf> {
    (!text.is_empty()).then(|| text.into())
}

pub fn file() -> Option<PathBuf> {
    place()
}

fn write() {
    loop {
        let (place, due) = {
            let mut book = book_mut();
            let Some(work) = book.due() else { return };
            work
        };
        let done = book::write(&place, &due);
        if !book_mut().wrote(&due, done) {
            return;
        }
    }
}

pub fn prepare() {
    gemma::sound::prefer(&output_device(), &input_device());
    gemma::load_into(downloads::chosen());
}

pub fn stay_usual() {
    USUAL.store(true, Relaxed);
}

pub fn finish() {
    while book().busy() {
        std::thread::sleep(Duration::from_millis(5));
    }
    if book_mut().begins() {
        write();
    }
}

pub fn follow(cx: &App) {
    let Some(place) = place() else { return };
    cx.spawn(async move |cx| {
        let mut told = trouble();
        loop {
            cx.background_executor().timer(LOOK).await;
            let place = place.clone();
            let changed = cx.background_executor().spawn(async move {
                let stamp = Stamp::of(&place);
                let known = book().knows(stamp.as_ref());
                let news = !known && {
                    let file = book::read(&place);
                    book_mut().learn(stamp, file)
                };
                let begins = {
                    let mut book = book_mut();
                    !(known && book.waits()) && book.begins()
                };
                if begins {
                    write();
                }
                news
            });
            let (news, now) = (changed.await, trouble());
            if news || now != told {
                told = now;
                cx.update(App::refresh_windows);
            }
        }
    })
    .detach();
}
