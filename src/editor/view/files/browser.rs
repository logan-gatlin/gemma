mod folder;
mod goods;
mod places;

use super::{
    super::art::paper_folder,
    palette::{CREAM, CREASE, FIELD, INK, MIST, ORANGE, PATCH, SAYING, TOP, WORD, YELLOW},
    wall::{self, Escape, Shape, Wall, Way, arriving},
    *,
};
use crate::{
    editor::{
        disk::apart,
        motion::{self, QUICK, Slide},
        parcel::Parcel,
        project_preview::{bounded, contents, preview},
        projects,
        view::pictures::{Likeness, Picture, Pictures, developed, drawing, likeness, picture},
        web::Web,
    },
    naming::flaw,
};
use folder::{Kind, Listing, Sieve, Watch, read, refusal};
use futures::{StreamExt as _, channel::mpsc};
pub(super) use goods::PRINT;
use gpui::{ClickEvent, Focusable as _};
use gpui_component::input::{self, InputEvent};
use places::{Place, around};
use std::{ffi::OsString, io::PipeWriter, process::Stdio, sync::Arc, time::SystemTime};

const LENGTHS: [f64; 14] = [
    1., 2., 5., 10., 15., 20., 30., 45., 60., 90., 120., 180., 300., 600.,
];
const HEAD: f32 = BAR + TOP;
const TRAIL: f32 = 32.;
const MORE: f32 = 44.;
const CHOOSE: f32 = 300.;
const WIDE: f32 = 860.;
const PLACES: f32 = 184.;
const LEFT: f32 = PLACES + SHAPE.edge;
const CAPTION: f32 = 38.;
const LINE: f32 = 16.;
const SHAPE: Shape = Shape {
    edge: 20.,
    gap: 18.,
    least: 148.,
    columns: 12,
    caption: CAPTION,
    rows: 16.,
};
const LOOK: Duration = Duration::from_millis(500);
const LARGEST: u64 = 128 << 20;
const SHOWN: u32 = 4096;
const PICTURES: [&str; 11] = [
    "png", "jpg", "jpeg", "jfif", "webp", "gif", "bmp", "exr", "hdr", "svg", "json",
];
const FILMS: [&str; 5] = ["mp4", "mov", "mkv", "webm", "avi"];

pub(in crate::editor) enum BrowserEvent {
    Pick(PathBuf),
    NewFolder(PathBuf, Pos),
    See(String, String),
    Leave,
}

#[derive(Clone)]
pub(in crate::editor::view) enum Goods {
    Program(Arc<Parcel>),
    Page(Arc<Web>),
}

pub(in crate::editor::view) struct Start {
    folder: PathBuf,
    name: String,
    length: String,
    sound: bool,
    vast: bool,
}

impl Start {
    pub fn at(folder: PathBuf, name: String) -> Self {
        Self {
            folder,
            name,
            length: String::new(),
            sound: false,
            vast: false,
        }
    }

    pub fn lasting(self, seconds: f64, sound: bool, side: u32) -> Self {
        let length = names::length(seconds);
        Self {
            length,
            sound,
            vast: side > SHOWN,
            ..self
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Taken {
    Project,
    File,
}

pub(in crate::editor::view) struct Wish {
    pub errand: Errand,
    pub kind: String,
    pub endings: Vec<String>,
}

pub(in crate::editor) struct Browser {
    input: Entity<InputState>,
    length: Entity<InputState>,
    sound: bool,
    vast: bool,
    text: String,
    name: String,
    wish: Wish,
    base: PathBuf,
    folder: PathBuf,
    listing: Listing,
    trouble: Option<String>,
    shown: Vec<u32>,
    sieve: Sieve,
    marked: Option<OsString>,
    goods: Option<Result<Goods, String>>,
    held: Option<PipeWriter>,
    chosen: bool,
    waiting: bool,
    house: bool,
    places: Vec<Vec<Place>>,
    wall: Wall,
    open: Slide,
    arrived: Option<Slide>,
    pictures: Pictures<Option<SystemTime>>,
    reading: Option<Task<()>>,
    finding: Option<Task<()>>,
    weighing: Option<Task<()>>,
}

impl EventEmitter<BrowserEvent> for Browser {}

fn pictured(entry: &folder::Entry) -> bool {
    match entry.kind {
        Kind::Project { .. } => true,
        Kind::File => PICTURES.iter().chain(&FILMS).any(|e| *e == entry.ending()),
        Kind::Folder | Kind::Lost | Kind::Silent => false,
    }
}

fn film(path: &Path, room: (u32, u32)) -> Option<Picture> {
    let made = std::process::Command::new(gemma::program("gemma-film"))
        .arg("still")
        .arg(path)
        .args([2 * room.0, 2 * room.1].map(|side| side.to_string()))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let made = made.ok().filter(|made| made.status.success())?.stdout;
    let (head, pixels) = made.split_at_checked(12)?;
    let [width, height, turn] = [0, 4, 8].map(|at| {
        let number = [head[at], head[at + 1], head[at + 2], head[at + 3]];
        u32::from_le_bytes(number)
    });
    let mut film = image::RgbaImage::from_raw(width, height, pixels.to_vec())?;
    film.pixels_mut().for_each(|pixel| pixel.0.swap(0, 2));
    let film = image::DynamicImage::from(film);
    let film = match turn {
        1 => film.rotate90(),
        2 => film.rotate180(),
        3 => film.rotate270(),
        _ => film,
    };
    Some(developed(film, room))
}

fn drawn(path: &Path, room: (u32, u32)) -> Option<Likeness> {
    let text = String::from_utf8(bounded(path, LARGEST)?).ok()?;
    drawing(&text, room).map(Likeness::Picture)
}

fn load(path: &Path, faces: &Faces, room: (u32, u32)) -> Option<Likeness> {
    let ending = path.extension()?.to_string_lossy().to_lowercase();
    let picture = |bytes| picture(bytes, room).map(Likeness::Picture);
    match ending.as_str() {
        "json" if let Some(still) = drawn(&path.with_extension("svg"), room) => Some(still),
        "json" => likeness(preview(path), || contents(path), faces, room, 0.),
        "svg" => drawn(path, room),
        ending if FILMS.contains(&ending) => film(path, room).map(Likeness::Picture),
        _ => picture(bounded(path, LARGEST)?),
    }
}

impl Browser {
    pub(in crate::editor) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| line_input(window, cx));
        cx.subscribe_in(&input, window, |this, _, e: &InputEvent, window, cx| {
            if matches!(e, InputEvent::Change) {
                this.typed(window, cx);
            }
        })
        .detach();
        let length = cx.new(|cx| line_input(window, cx));
        cx.observe(&length, |_, _, cx| cx.notify()).detach();
        Self {
            input,
            length,
            sound: false,
            vast: false,
            text: String::new(),
            name: String::new(),
            wish: Wish {
                errand: Errand::Open,
                kind: String::new(),
                endings: vec![],
            },
            base: PathBuf::new(),
            folder: PathBuf::new(),
            listing: Listing::default(),
            trouble: None,
            shown: vec![],
            sieve: Sieve::default(),
            marked: None,
            goods: None,
            held: None,
            chosen: false,
            waiting: false,
            house: false,
            places: vec![],
            wall: Wall::new(SHAPE),
            open: Slide::rest(0.),
            arrived: None,
            pictures: Pictures::default(),
            reading: None,
            finding: None,
            weighing: None,
        }
    }

    pub(in crate::editor::view) fn begin(
        &mut self,
        wish: Wish,
        start: impl FnOnce() -> Start + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave(PathBuf::new());
        self.unload();
        self.write("", window, cx);
        self.sieve.all = wish.errand == Errand::Folder;
        self.sieve.endings = wish.endings.clone();
        let kind = wish.kind.clone();
        let places = apart(move || places::find(&kind));
        self.finding = Some(cx.spawn(async move |this, cx| {
            let places = places.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.places = places;
                cx.notify();
            });
        }));
        self.wish = wish;
        let start = apart(start);
        self.reading = Some(cx.spawn_in(window, async move |this, cx| {
            if let Some(start) = start.await {
                let _ = this.update_in(cx, |this, window, cx| this.land(start, window, cx));
            }
        }));
        cx.notify();
    }

    fn unload(&mut self) {
        (self.goods, self.weighing, self.held) = (None, None, None);
    }

    pub(in crate::editor::view) fn weigh(
        &mut self,
        plan: impl FnOnce() -> Result<Goods, String> + Send + 'static,
        held: Option<PipeWriter>,
        cx: &mut Context<Self>,
    ) {
        self.held = held;
        let plan = apart(plan);
        self.weighing = Some(cx.spawn(async move |this, cx| {
            let goods = plan.await;
            let _ = this.update(cx, |this, cx| {
                let goods =
                    goods.unwrap_or_else(|| Err("Gemma could not read the project.".into()));
                this.goods = Some(goods);
                cx.notify();
            });
        }));
    }

    pub(in crate::editor::view) fn goods(&self) -> Option<Goods> {
        let goods = self.goods.as_ref()?.as_ref().ok();
        goods.filter(|_| self.ships()).cloned()
    }

    fn ships(&self) -> bool {
        matches!(self.wish.errand, Errand::Show | Errand::Page)
    }

    fn beside(&self) -> f32 {
        if self.ships() { goods::WIDTH } else { 0. }
    }

    fn saves(&self) -> bool {
        self.wish.errand.saves()
    }

    fn films(&self) -> bool {
        self.wish.errand == Errand::Film
    }

    fn title(&self) -> &'static str {
        match self.wish.errand {
            Errand::Open => "Open",
            Errand::Save | Errand::Target => "Save As",
            Errand::File => "Choose file",
            Errand::Folder => "Choose folder",
            Errand::Package => "Choose package",
            Errand::Picture => "Save picture",
            Errand::Film => "Save film",
            Errand::Show => "Export program",
            Errand::Page => "Export web page",
        }
    }

    fn taken(&self) -> Option<Taken> {
        if !self.saves() || !self.listing.whole || self.name.is_empty() {
            return None;
        }
        let ending = self.wish.errand.suffix();
        let stem = self.name.strip_suffix(&*ending);
        let file = match self.wish.errand {
            Errand::Target => self.name.clone(),
            _ => format!("{}{ending}", stem.unwrap_or(&self.name)),
        };
        let house = self.house && self.wish.errand == Errand::Save;
        let title = stem.unwrap_or(&self.name).to_lowercase();
        let own = |entry: &folder::Entry| match entry.kind {
            Kind::Project { folder: true } if house => {
                (entry.text.to_lowercase() == title).then_some(Taken::Project)
            }
            Kind::File | Kind::Project { folder: false } if !house || stem.is_some() => {
                (entry.text == file).then_some(Taken::File)
            }
            _ => None,
        };
        self.listing.entries.iter().find_map(own)
    }

    fn flaw(&self) -> Option<String> {
        let strict = cfg!(windows) || self.wish.errand == Errand::Save;
        let fresh = strict && self.saves() && self.taken().is_none();
        fresh.then(|| flaw(&self.name))?
    }

    fn head_height(&self) -> f32 {
        HEAD + if self.films() { MORE } else { 0. }
    }

    pub(in crate::editor::view) fn seconds(&self, cx: &gpui::App) -> Option<f64> {
        names::seconds(&self.length.read(cx).value())
    }

    fn stretch(&mut self, longer: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut lengths = LENGTHS.into_iter();
        let next = match (self.seconds(cx), longer) {
            (None, _) => Some(10.),
            (Some(now), true) => lengths.find(|length| *length > now),
            (Some(now), false) => lengths.rfind(|length| *length < now),
        };
        if let Some(next) = next {
            let text = names::length(next);
            self.length
                .update(cx, |field, cx| field.set_value(text, window, cx));
        }
    }

    fn change_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let length = self.length.focus_handle(cx).is_focused(window);
        let field = if length { &self.input } else { &self.length };
        field.update(cx, |field, cx| {
            field.focus(window, cx);
            field.select_all(window, cx);
        });
    }

    fn seeks(&self) -> bool {
        match self.wish.errand {
            Errand::Open | Errand::File => true,
            Errand::Folder | Errand::Package => !self.sieve.query.is_empty(),
            _ => false,
        }
    }

    fn write(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.text = text.to_owned();
        self.name = text.to_owned();
        let query = if self.saves() { "" } else { text };
        self.sieve.query = query.to_lowercase();
        let ending = match self.wish.errand {
            Errand::Target => {
                let own = Path::new(text).extension().and_then(|own| own.to_str());
                own.map_or_else(String::new, |own| format!(".{own}"))
            }
            errand => errand.suffix(),
        };
        let stem = self
            .saves()
            .then(|| text.strip_suffix(&*ending).unwrap_or(text).len());
        self.input.update(cx, |input, cx| {
            input.set_value(text.to_owned(), window, cx);
            if let Some(stem) = stem {
                input.set_selected_range(0..stem, cx);
            }
        });
    }

    fn land(&mut self, start: Start, window: &mut Window, cx: &mut Context<Self>) {
        let Start {
            folder,
            name,
            length,
            sound,
            vast,
        } = start;
        (self.sound, self.vast) = (sound, vast);
        self.length
            .update(cx, |field, cx| field.set_value(length, window, cx));
        if self.saves() {
            self.write(&name, window, cx);
        }
        self.base = folder.clone();
        self.visit(folder, window, cx);
        self.marked = (!self.saves()).then(|| name.into());
    }

    fn leave(&mut self, folder: PathBuf) {
        self.folder = folder;
        self.listing = Listing::default();
        self.trouble = None;
        self.shown.clear();
        self.marked = None;
        self.chosen = false;
        self.waiting = false;
        self.arrived = None;
        self.pictures.give_up();
        self.wall.scroll.rest(0.);
    }

    fn visit(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(folder.clone());
        self.house = home::folder().is_some_and(|home| folder.starts_with(home));
        let projects = matches!(self.wish.errand, Errand::Open | Errand::Save);
        let (tell, mut news) = mpsc::unbounded();
        drop(apart(move || {
            let mut watch = Watch::new(folder.clone());
            let mut first = true;
            while !tell.is_closed() {
                if watch.changed(SystemTime::now()) {
                    let send = |listing: Listing| {
                        !first && !listing.whole || tell.unbounded_send(Ok(listing)).is_ok()
                    };
                    let read = read(&folder, projects, send, || !tell.is_closed());
                    if let Err(error) = read {
                        let _ = tell.unbounded_send(Err(refusal(error)));
                    }
                    first = false;
                }
                std::thread::sleep(LOOK);
            }
        }));
        self.reading = Some(cx.spawn_in(window, async move |this, cx| {
            while let Some(news) = news.next().await {
                let _ = this.update_in(cx, |this, window, cx| this.hear(news, window, cx));
            }
        }));
        cx.notify();
    }

    fn hear(&mut self, news: Result<Listing, String>, window: &mut Window, cx: &mut Context<Self>) {
        match news {
            Ok(listing) => {
                let (known, at) = (self.listing.whole, self.at());
                self.trouble = None;
                self.listing = listing;
                if known {
                    self.renew(at.unwrap_or(0));
                } else {
                    self.arrange();
                }
            }
            Err(trouble) => {
                self.listing = Listing::default();
                self.shown.clear();
                self.trouble = Some(trouble);
            }
        }
        let now = Instant::now();
        self.arrived
            .get_or_insert(Slide::new(0., 1., motion::span(QUICK), now));
        if std::mem::take(&mut self.waiting) {
            self.submit(window, cx);
        }
        cx.notify();
    }

    fn typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value();
        if self.text == *text {
            return;
        }
        self.text = text.to_string();
        let typed = names::typed(&text, &self.base, user_folder().as_deref());
        let (folder, name) = typed.unwrap_or_else(|| (self.base.clone(), self.text.clone()));
        self.name = name.trim().to_owned();
        if !self.saves() {
            self.sieve.query = self.name.to_lowercase();
        }
        self.chosen = false;
        self.waiting = false;
        if folder == self.folder {
            self.wall.scroll.rest(0.);
            self.marked = None;
            self.arrange();
        } else {
            self.visit(folder, window, cx);
        }
        cx.notify();
    }

    fn go(
        &mut self,
        folder: PathBuf,
        mark: Option<OsString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = if self.saves() {
            std::mem::take(&mut self.name)
        } else {
            String::new()
        };
        self.write(&name, window, cx);
        self.base = folder.clone();
        self.visit(folder, window, cx);
        self.marked = mark;
        self.focus(window, cx);
    }

    fn up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(above) = self.folder.parent().map(Path::to_owned) {
            let own = self.folder.file_name().map(OsString::from);
            self.go(above, own, window, cx);
        }
    }

    pub(in crate::editor::view) fn focus(&self, window: &mut Window, cx: &mut gpui::App) {
        window.focus(&self.input.focus_handle(cx), cx);
    }

    fn at(&self) -> Option<usize> {
        let marked = self.marked.as_ref()?;
        let mut shown = self.shown.iter();
        shown.position(|&at| self.listing.entries[at as usize].name == *marked)
    }

    fn entry(&self, at: usize) -> Option<&folder::Entry> {
        self.listing.entries.get(*self.shown.get(at)? as usize)
    }

    fn arrange(&mut self) {
        self.shown = self.listing.sift(&self.sieve);
        let kept = self.at();
        let wanted = self.marked.is_some() && !self.listing.whole;
        if kept.is_none() && !wanted {
            let best = self.sieve.best(&self.listing, &self.shown);
            let best = self.entry(best).filter(|_| self.seeks());
            self.marked = best.map(|entry| entry.name.clone());
        }
        let at = self.at().unwrap_or(0);
        let wall = &mut self.wall;
        let offset = wall.scroll.end();
        let offset = wall.grid.reveal(at, offset, wall.room, self.shown.len());
        wall.scroll.rest(offset);
        wall.marked = at;
    }

    fn renew(&mut self, near: usize) {
        self.shown = self.listing.sift(&self.sieve);
        if self.at().is_none() {
            let near = near.min(self.shown.len().saturating_sub(1));
            let near = self.entry(near).filter(|_| self.seeks());
            self.marked = near.map(|entry| entry.name.clone());
            self.chosen = false;
        }
        if let Some(at) = self.at() {
            self.wall.marked = at;
        }
    }

    fn mark(&mut self, at: usize) {
        if let Some(name) = self.entry(at).map(|entry| entry.name.clone()) {
            self.marked = Some(name);
            self.wall.marked = at;
        }
    }

    fn step(&mut self, way: Way, _: &mut Context<Self>) {
        let (wall, count) = (&self.wall, self.shown.len());
        let next = self
            .at()
            .map(|at| wall.grid.step(at, way, wall.room, count));
        let at = next.unwrap_or(0);
        self.mark(at);
        self.chosen = count > 0;
        self.wall.show(at, count);
    }

    fn open(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.entry(at) else { return };
        let path = self.folder.join(&entry.name);
        let text = entry.text.clone();
        match entry.kind {
            Kind::Lost | Kind::Silent => {}
            Kind::Folder => self.go(path, None, window, cx),
            Kind::Project { folder } if self.wish.errand == Errand::Package => {
                if folder {
                    self.go(path, None, window, cx);
                }
            }
            Kind::Project { folder: true } if self.saves() => {
                self.name = projects::USUAL.into();
                self.go(path, None, window, cx);
            }
            _ if self.saves() => {
                self.write(&text, window, cx);
                self.base = self.folder.clone();
                self.chosen = false;
            }
            _ if self.wish.errand == Errand::Folder => self.pick(self.folder.clone(), cx),
            Kind::Project { folder: true } => self.pick(path.join(projects::USUAL), cx),
            _ => self.pick(path, cx),
        }
        cx.notify();
    }

    fn choosable(&self) -> bool {
        let mut entries = self.listing.entries.iter();
        match self.wish.errand {
            Errand::Folder => true,
            Errand::Package => entries.any(|entry| entry.text == "package.json"),
            _ => false,
        }
    }

    fn pick(&self, path: PathBuf, cx: &mut Context<Self>) {
        if !matches!(self.wish.errand, Errand::Open | Errand::Save) {
            let folder = path.parent().unwrap_or(&path).to_owned();
            let kind = self.wish.kind.clone();
            drop(apart(move || projects::use_folder(&kind, &folder)));
        }
        cx.emit(BrowserEvent::Pick(path));
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.trouble.is_some() || self.ships() && self.goods().is_none() {
            return;
        }
        if !self.listing.whole {
            self.waiting = true;
            return;
        }
        if self.seeks() || self.chosen {
            if let Some(at) = self.at() {
                self.open(at, window, cx);
            }
            return;
        }
        if self.choosable() {
            return self.pick(self.folder.clone(), cx);
        }
        let ends = matches!(self.wish.errand, Errand::Picture | Errand::Film);
        let mut entries = self.listing.entries.iter().filter(|_| !ends);
        let folder = entries.any(|entry| entry.kind == Kind::Folder && entry.text == self.name);
        let path = self.folder.join(&self.name);
        if folder {
            self.name.clear();
            self.go(path, None, window, cx);
        } else if self.films() && self.seconds(cx).is_none() {
            if !self.length.focus_handle(cx).is_focused(window) {
                self.change_field(window, cx);
            }
        } else if !self.name.is_empty()
            && self.taken() != Some(Taken::Project)
            && self.flaw().is_none()
        {
            self.pick(path, cx);
        }
    }

    fn sift(&mut self, change: impl FnOnce(&mut Sieve), cx: &mut Context<Self>) {
        change(&mut self.sieve);
        self.arrange();
        cx.notify();
    }

    pub(in crate::editor::view) fn made(
        &mut self,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go(folder, None, window, cx);
    }

    pub(in crate::editor::view) fn key(
        &mut self,
        stroke: &gpui::Keystroke,
        held: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let command = stroke.modifiers.secondary(cx);
        let length = self.length.focus_handle(cx).is_focused(window);
        match stroke.key.as_str() {
            "enter" | "return" if held => {}
            "enter" | "return" => self.submit(window, cx),
            "escape" if !self.saves() => match Escape::of(&self.input, held, cx) {
                Escape::Stay => {}
                Escape::Clear => self.clear(window, cx),
                Escape::Close => return false,
            },
            "backspace" if self.text.is_empty() && !held && !length => self.up(window, cx),
            "up" if stroke.modifiers.alt => self.up(window, cx),
            "h" if command => self.sift(|sieve| sieve.hidden = !sieve.hidden, cx),
            _ => return false,
        }
        true
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(self.base.clone(), None, window, cx);
    }

    pub(in crate::editor) fn travel(&self, now: Instant) -> f32 {
        self.open.at(now)
    }

    pub(in crate::editor::view) fn advance(&mut self, stage: &Stage) -> bool {
        let now = stage.now;
        let open = f32::from(u8::from(stage.live));
        self.open.go(open, motion::span(QUICK), now);
        if !stage.live {
            self.reading = None;
        }
        if self.open.at(now) <= 0. && !stage.live {
            self.unload();
            return false;
        }
        let room = stage.view - gpui::size(px(self.beside()), px(0.));
        if self.wall.fit(pos(PLACES, self.head_height() + TRAIL), room) {
            self.arrange();
        }
        let count = self.shown.len();
        self.wall.turn(count, now);
        let arrives = self.wall.near(count, now).any(|at| {
            let shown = self.entry(at).map(|entry| self.shown_by(entry));
            let known = shown.and_then(|path| self.pictures.get(&path));
            known.is_some_and(|(_, since)| arriving(since, now))
        });
        let comes = self.arrived.is_some_and(|slide| slide.moving(now));
        arrives || comes || self.wall.moving(now) || self.open.moving(now)
    }

    pub(in crate::editor::view) fn layer(
        &mut self,
        stage: &Stage,
        state: Option<Div>,
        pixels: f32,
        width: &dyn Fn(&str) -> f32,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let now = stage.now;
        let t = self.open.at(now);
        if t <= 0. {
            return None;
        }
        let count = self.shown.len();
        let near = self.wall.near(count, now);
        self.order(near.clone(), pixels, &stage.faces, cx);
        let marked = self.at();
        let others = near.clone().filter(|at| Some(*at) != marked);
        let last = marked.filter(|at| near.contains(at));
        let tiles: Vec<_> = others
            .chain(last)
            .map(|at| self.tile(at, Some(at) == marked, pixels, stage, width, cx))
            .collect();
        let offset = self.wall.scroll.at(now);
        let wall = div()
            .absolute()
            .top(px(self.head_height() + TRAIL))
            .left(px(PLACES))
            .right(px(self.beside()))
            .bottom_0()
            .overflow_hidden()
            .on_scroll(cx.listener(Self::wheel))
            .opacity(self.arrived.map_or(1., |slide| slide.at(now)))
            .when(marked.is_some(), |s| s.child(self.wall.ring(pixels, now)))
            .children(tiles)
            .when(count == 0, |s| s.children(self.nothing(cx)))
            .when(offset > 0., |s| {
                s.child(
                    under_bar(None)
                        .top_0()
                        .left(px(SHAPE.edge))
                        .right(px(ADD_INSET)),
                )
            })
            .children(self.wall.bar(count).filter(|_| stage.live));
        let room = f32::from(stage.view.width) - LEFT - self.beside();
        let sheet = div()
            .absolute()
            .inset_0()
            .opacity(t)
            .text_color(rgb(CREAM))
            .child(paper::plain())
            .child(wall)
            .child(self.shelf(cx))
            .child(self.trail(room, width, cx))
            .children(self.ships().then(|| self.load(pixels, now, cx)))
            .child(self.head(stage, state, cx));
        if !stage.live {
            return Some(sheet);
        }
        let sheet = sheet
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.prevent_default();
            });
        let free = self.text.is_empty() || self.saves() && self.chosen;
        let films = self.films();
        let sheet = sheet.when(films, |s| {
            s.capture_action::<input::IndentInline>(cx.listener(|this, _, window, cx| {
                this.change_field(window, cx);
                cx.stop_propagation();
            }))
            .capture_action::<input::OutdentInline>(cx.listener(|this, _, window, cx| {
                this.change_field(window, cx);
                cx.stop_propagation();
            }))
        });
        Some(if stage.browsing {
            wall::keys(sheet, free, Self::step, cx)
        } else {
            sheet
        })
    }

    fn shown_by(&self, entry: &folder::Entry) -> PathBuf {
        let path = self.folder.join(&entry.name);
        match entry.kind {
            Kind::Project { folder: true } => path.join(projects::USUAL),
            _ => path,
        }
    }

    fn order(
        &mut self,
        near: std::ops::Range<usize>,
        pixels: f32,
        faces: &Arc<Faces>,
        cx: &mut Context<Self>,
    ) {
        let ahead = near.end..(near.end + self.wall.grid.columns).min(self.shown.len());
        let wanted = near.chain(ahead).filter_map(|at| self.entry(at));
        let wanted: Vec<_> = wanted
            .filter(|entry| pictured(entry))
            .map(|entry| (self.shown_by(entry), entry.changed))
            .collect();
        if self.listing.whole {
            let room = self.wall.extent(pixels);
            let pictures = &mut self.pictures;
            pictures.develop(&wanted, room, faces, load, Self::drawn, cx);
        }
    }

    fn drawn<'a>(
        this: &'a mut Self,
        cx: &mut Context<Self>,
    ) -> &'a mut Pictures<Option<SystemTime>> {
        cx.notify();
        &mut this.pictures
    }

    fn tile(
        &self,
        at: usize,
        marked: bool,
        pixels: f32,
        stage: &Stage,
        width: &dyn Fn(&str) -> f32,
        cx: &Context<Self>,
    ) -> Div {
        let now = stage.now;
        let entry = self.entry(at).expect("a file on the wall");
        let offset = (self.wall.scroll.at(now) * pixels).round() / pixels;
        let bounds = self.wall.grid.picture(at) - pos(0., offset);
        let known = self.pictures.get(&self.shown_by(entry));
        let known = known.or_else(|| (!pictured(entry)).then_some((None, now)));
        let middle = || row().absolute().inset_0().justify_center();
        let mapped = matches!(known, Some((Some(Likeness::Map(_)), _)));
        let bare = || {
            let word = match entry.kind {
                _ if mapped => return paper::scrap().into_any_element(),
                Kind::Project { .. } => return paper::scrap().into_any_element(),
                Kind::Folder => String::new(),
                Kind::Lost => "Leads nowhere".into(),
                Kind::Silent => "Does not answer".into(),
                Kind::File => entry.ending().to_uppercase(),
            };
            let word = one_line(bold(word, WORD)).max_w_full().px(px(8.));
            let word = word.text_color(rgb(MIST));
            middle().child(word).into_any_element()
        };
        let picture = Bounds::new(Pos::default(), bounds.size);
        let picture = if entry.kind == Kind::Folder {
            let folder = middle().child(paper_folder(f32::from(bounds.size.height) * 0.8));
            div().h(bounds.size.height).child(folder)
        } else {
            wall::print(known, picture, 1. / pixels, bare, now)
        };
        let opening = stage
            .opening
            .as_ref()
            .is_some_and(|open| open.starts_with(self.folder.join(&entry.name)));
        let name = if opening { "Opening" } else { &entry.text };
        let long = marked && width(name) > 1.8 * f32::from(bounds.size.width);
        let name = bold(name, WORD)
            .line_height(px(LINE))
            .text_color(rgb(CREAM))
            .line_clamp(if marked { 6 } else { 2 })
            .text_ellipsis();
        let tile = div()
            .absolute()
            .left(bounds.left())
            .top(bounds.top())
            .w(bounds.size.width)
            .child(picture.relative())
            .child(
                div()
                    .mt(px(8.))
                    .mx(px(-6.))
                    .px(px(6.))
                    .pb(px(4.))
                    .rounded(px(6.))
                    .when(long, |s| s.bg(rgb(PATCH)))
                    .child(name),
            );
        if !stage.browsing {
            return tile;
        }
        let area = div()
            .id(("file", at))
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(bounds.size.height + px(CAPTION))
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                let moved = std::mem::replace(&mut this.wall.pointer, e.position) != e.position;
                if moved && this.at() != Some(at) {
                    this.mark(at);
                    this.chosen = this.seeks();
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                if e.click_count() < 2 {
                    this.open(at, window, cx);
                }
            }));
        tile.child(area)
    }

    fn wheel(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let count = self.shown.len();
        self.wall.wheel(e, count);
        if let Some(at) = self.wall.under(count) {
            self.mark(at);
            self.chosen = self.seeks();
        }
        cx.notify();
    }

    fn shelf(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let own = around(&self.places, &self.folder);
        let places = self.places.iter().filter(|places| !places.is_empty());
        let groups = places.enumerate().map(|(group, places)| {
            let places = places.iter().enumerate().map(|(i, place)| {
                let here = own == Some(place);
                let path = place.path.clone();
                let line = row()
                    .h(px(26.))
                    .px(px(14.))
                    .rounded_full()
                    .cursor_pointer()
                    .text_color(rgb(if here { CREAM } else { MIST }))
                    .when(here, |s| s.bg(rgb(INK)))
                    .when(!here, |s| s.hover(|s| s.bg(paper::lit())))
                    .child(one_line(bold(place.name.clone(), WORD)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.go(path.clone(), None, window, cx);
                        }),
                    );
                let path = names::full(&place.path, user_folder().as_deref());
                tipped(line, format!("place {group} {i}"), &path)
            });
            column().children(places)
        });
        column()
            .id("places")
            .absolute()
            .top(px(self.head_height()))
            .bottom_0()
            .left_0()
            .w(px(PLACES))
            .pt(px(12.))
            .pl(px(ADD_INSET))
            .pr(px(24.))
            .pb(px(16.))
            .gap(px(16.))
            .overflow_y_scroll()
            .children(groups)
    }

    fn trail(&self, room: f32, width: &dyn Fn(&str) -> f32, cx: &Context<Self>) -> Div {
        const APART: f32 = 32.;
        let mut parts = names::trail(&self.folder, user_folder().as_deref());
        let mut left = room;
        let fit = parts.iter().rev().take_while(|(name, _)| {
            left -= width(name) + APART;
            left >= 0.
        });
        let first = parts.len().saturating_sub(fit.count().max(1));
        if first > 0 {
            parts.drain(..first - 1);
            parts[0].0 = "…".into();
        }
        let last = parts.len().saturating_sub(1);
        let parts = parts.into_iter().enumerate().map(|(at, (name, path))| {
            let part = row().h(px(26.)).px(px(8.)).min_w_0().rounded_full();
            let part = if at == last {
                part.child(one_line(bold(name, SAYING)))
            } else {
                part.child(one_line(div()).child(name))
                    .text_size(px(SAYING))
                    .text_color(rgb(MIST))
                    .flex_none()
                    .cursor_pointer()
                    .hover(|s| s.bg(paper::lit()))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.go(path.clone(), None, window, cx);
                        }),
                    )
            };
            row()
                .min_w_0()
                .when(at < last, |s| s.flex_none())
                .gap(px(4.))
                .when(at > 0, |s| s.child(symbol("collapsed.svg", px(6.), MIST)))
                .child(part)
        });
        row()
            .absolute()
            .top(px(self.head_height() + 12.))
            .left(px(LEFT - 8.))
            .right(px(ADD_INSET + self.beside()))
            .gap(px(2.))
            .children(parts)
    }

    fn tools(&self, cx: &Context<Self>) -> Div {
        let newest = switch(
            "Newest first",
            self.sieve.newest,
            cx,
            |this: &mut Self, _, cx| {
                this.sift(|sieve| sieve.newest = !sieve.newest, cx);
            },
        );
        let second = match self.wish.errand {
            Errand::Folder | Errand::Package => None,
            errand if errand.saves() => Some(quiet_button(
                "New folder",
                cx,
                |this: &mut Self, window, cx| {
                    let at = pos(LEFT, this.head_height() + APART);
                    let at = window.mouse_position().max(&at);
                    cx.emit(BrowserEvent::NewFolder(this.folder.clone(), at));
                },
            )),
            _ => Some(switch(
                "All files",
                self.sieve.all,
                cx,
                |this: &mut Self, _, cx| {
                    this.sift(|sieve| sieve.all = !sieve.all, cx);
                },
            )),
        };
        let hidden = switch("Hidden files", true, cx, |this: &mut Self, _, cx| {
            this.sift(|sieve| sieve.hidden = false, cx);
        });
        row()
            .flex_none()
            .gap(px(4.))
            .when(self.sieve.hidden, |s| s.child(hidden))
            .child(newest)
            .children(second)
    }

    fn head(&self, stage: &Stage, state: Option<Div>, cx: &Context<Self>) -> Div {
        let live = stage.browsing;
        let (taken, flaw) = (self.taken(), self.flaw());
        let field = if self.saves() {
            let warning = taken.map(|_| "Already exists".into()).or(flaw.clone());
            let warning = warning
                .map(|text: String| row().flex_none().gap(px(6.)).child(dot(ORANGE)).child(text));
            kit::field(&self.input, "Name", live, cx).children(warning)
        } else {
            let hint = "Search here, or go to a path";
            kit::search(&self.input, hint, live, Self::clear, cx)
        };
        let save = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            this.chosen = false;
            this.submit(window, cx);
        };
        let waits = self.ships() && self.goods().is_none();
        let word = if self.ships() { "Export" } else { "Save" };
        let done = match self.wish.errand {
            errand if errand.saves() => Some(match taken {
                Some(Taken::Project) => dead_button(word),
                _ if self.name.is_empty() || waits || flaw.is_some() => dead_button(word),
                Some(Taken::File) => button("Replace…", YELLOW, cx, save),
                None => button(word, YELLOW, cx, save),
            }),
            Errand::Folder | Errand::Package if self.trouble.is_none() => {
                let name = names::trail(&self.folder, user_folder().as_deref()).pop();
                let name = name.map_or("Choose".into(), |(name, _)| format!("Choose “{name}”"));
                let pick = |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                    this.pick(this.folder.clone(), cx);
                };
                let choose = match self.choosable() {
                    true => button(name, YELLOW, cx, pick),
                    false => dead_button(name),
                };
                Some(choose.max_w(px(CHOOSE)))
            }
            _ => None,
        };
        let done = done.map(|done| done.h(px(FIELD)).px(px(20.)));
        let leave = cross(INK, cx, |_: &mut Self, _, cx| cx.emit(BrowserEvent::Leave));
        let wide = stage.view.width >= px(WIDE);
        let title = row()
            .flex_none()
            .w(px(if wide { LEFT } else { 58. }))
            .pl(px(ADD_INSET))
            .gap(px(8.))
            .child(leave.size(px(26.)))
            .children(wide.then(|| headline(self.title())));
        let length = self.films().then(|| {
            let step = |text, longer| {
                button(text, CREASE, cx, move |this: &mut Self, window, cx| {
                    this.stretch(longer, window, cx);
                })
                .size(px(FIELD))
                .px_0()
            };
            let sound = self.sound.then(|| said("with sound").pl(px(4.)));
            let vast = "Many players can’t show a film this large";
            let vast = self.vast.then(|| said(vast).pl(px(4.)));
            let field = kit::field(&self.length, "10 s", live, cx);
            row()
                .absolute()
                .top(px(HEAD - 4.))
                .left(px(LEFT))
                .gap(px(8.))
                .child(said("Length"))
                .child(field.flex_none().w(px(96.)))
                .child(step("−", false))
                .child(step("+", true))
                .children(sound)
                .children(vast)
        });
        let first = row()
            .w_full()
            .when(self.films(), |s| s.h(px(TOP)))
            .pr(px(ADD_INSET))
            .gap(px(12.))
            .child(title.mr(px(-12.)))
            .child(field.max_w(px(SEARCH)))
            .children(if state.is_some() { state } else { done })
            .child(self.tools(cx).ml_auto());
        top_row(cx)
            .h(px(self.head_height()))
            .when(self.films(), |s| s.items_start())
            .child(first)
            .children(length)
    }

    fn nothing(&self, cx: &Context<Self>) -> Option<Div> {
        let say = |text: String| {
            let text = one_line(div()).text_size(px(SAYING)).child(text);
            wall::nothing(self.wall.room).child(text.max_w(px(SEARCH)))
        };
        if let Some(trouble) = &self.trouble {
            return Some(say(trouble.clone()));
        }
        if !self.listing.whole {
            let late = |text: Div, time| text.opacity(if time < 1. { 0. } else { 1. });
            let text = say("Reading the folder".into());
            let text = text.with_animation("reading", Animation::new(PATIENCE), late);
            return Some(div().absolute().inset_0().child(text));
        }
        if !self.sieve.query.is_empty() {
            return Some(say(format!("Nothing here is called “{}”.", self.name)));
        }
        if self.wish.errand == Errand::Package {
            return (!self.choosable()).then(|| say("No packages here.".into()));
        }
        let (hidden, others) = self.listing.left_out(&self.sieve);
        if others > 0 && !self.saves() {
            let text = format!("No {} here.", self.wish.kind.to_lowercase());
            let all = button("Show all files", YELLOW, cx, |this: &mut Self, _, cx| {
                this.sift(|sieve| sieve.all = true, cx);
            });
            return Some(say(text).child(all));
        }
        if others == 0 && hidden > 0 {
            let show = button("Show hidden files", CREASE, cx, |this: &mut Self, _, cx| {
                this.sift(|sieve| sieve.hidden = true, cx);
            });
            return Some(say("Only hidden files here.".into()).child(show));
        }
        let empty = if others > 0 {
            "No folders here."
        } else {
            "This folder is empty."
        };
        Some(say(empty.into()))
    }
}
