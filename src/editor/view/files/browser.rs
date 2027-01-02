pub(in crate::editor::view) mod folder;
mod goods;
mod places;
mod sleeve;

use super::{
    cover::{Sleeve, WORDS},
    palette::{FIELD, FOLDER, INK, ORANGE, PALE, QUIET, SAYING, YELLOW},
    wall::{self, Escape, Shape, Wall, Way},
    *,
};
use crate::{
    editor::{
        disk::{SILENT, apart, ask, guard, read},
        files::{Put, Ware},
        motion::{Clock, Glide, QUICK, Slide, TRAVEL},
        project_preview::bounded,
        projects,
        view::pictures::{self, Likeness, Picture, Pictures, developed, drawing, picture},
        ways::{LONG as SPAN, Stood},
        web::{Leash, Web},
    },
    export::Format,
    file_kinds, habits,
    naming::flaw,
};
pub(crate) use folder::inspect;
use folder::{Kind, Left, Listing, Reader, Sieve};
use futures::{StreamExt as _, channel::mpsc};
use gemma_shared::Real as _;
pub(super) use goods::PRINT;
use gpui::{ClickEvent, Focusable as _};
use gpui_component::input;
pub(super) use places::Ground;
use places::{Place, around, twins};
pub(in crate::editor::view) use sleeve::Berth;
use sleeve::{Flap, HANG, Pulled, Room, toggle};
use std::{
    ffi::{OsStr, OsString},
    hash::{DefaultHasher, Hash as _, Hasher as _},
    process::Stdio,
    sync::{Arc, Mutex, PoisonError, Weak},
};

const MORE: f32 = 46.;
const FILM_WIDTH: f32 = 504.;
const FILM_PAD: f32 = 12.;
const CHOOSE: f32 = 390.;
const NARROW: f32 = 760.;
const NOTE: f32 = 26.;
const SEARCH: f32 = 460.;
const SHAPE: Shape = Shape {
    gap: 28.,
    least: 236.,
    columns: 12,
    caption: 36.,
    rows: 24.,
    short: 38.,
};
const NAMED: f32 = 15.;
const SILENCE: Duration = Duration::from_secs(4);
const LOOK: Duration = Duration::from_millis(500);
const SELDOM: Duration = Duration::from_secs(8);
const LARGEST: u64 = 128 << 20;
pub(super) const SHOWN: u32 = 4096;
fn series_stem(stem: &str) -> Option<&str> {
    let (base, number) = stem.rsplit_once(' ')?;
    (number == "%04d" || number.len() >= 4 && number.bytes().all(|b| b.is_ascii_digit()))
        .then_some(base)
}

fn film_label(format: Format) -> &'static str {
    match format {
        Format::Mp4 => "MP4",
        Format::Mov => "MOV with alpha",
        Format::Png => "PNG sequence",
        Format::Exr => "EXR sequence",
        Format::Picture(name) => name,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FilmChoice {
    Format,
    Rate,
    Shutter,
}

pub(in crate::editor) enum BrowserEvent {
    Pick(PathBuf),
    Put(Put),
    Record(f64, Option<gemma::Exposure>),
    NewFolder(PathBuf, String, Pos),
    See(String, String),
    Leave,
}

#[derive(Default)]
pub(super) struct Start {
    pub(super) folder: PathBuf,
    pub(super) name: String,
    places: Vec<Vec<Place>>,
    pub(super) length: String,
    pub(super) vast: bool,
}

#[derive(Clone)]
enum Deed {
    Nothing,
    Wrong(String),
    Length,
    Pick(PathBuf),
    Put(Put, bool),
}

pub(in crate::editor::view) struct Wish {
    pub errand: Errand,
    pub filter: Option<String>,
    pub endings: Vec<String>,
}

impl Wish {
    pub(in crate::editor::view) fn new(errand: Errand) -> Self {
        let endings = match errand {
            Errand::Film => Format::ALL.map(|format| format.ending().to_owned()).into(),
            Errand::Picture => file_kinds::writers("Images")
                .flat_map(|kind| kind.endings().map(str::to_owned))
                .collect(),
            Errand::Page => vec![errand.ending().into()],
            Errand::Package => vec!["tgz".into()],
            _ => vec![],
        };
        Self {
            errand,
            filter: None,
            endings,
        }
    }

    fn history(&self) -> &str {
        use Errand::*;
        match (self.errand, self.filter.as_deref()) {
            (Open | Compare | Save, _) => projects::KIND,
            (Show, _) => "Exports",
            (Page, _) => "Web pages",
            (Picture | Film | Target, _) => "Saved",
            (Package, _) => "Packages",
            (Folder, _) => "Folders",
            (File, filter) => filter.unwrap_or("Files"),
        }
    }
}

pub(in crate::editor) struct Browser {
    input: Entity<InputState>,
    length: Entity<InputState>,
    pub(super) exposure: Option<gemma::Exposure>,
    format: Format,
    choice: FilmChoice,
    picture_options: bool,
    pub(super) film_options: Glide,
    vast: bool,
    text: String,
    name: String,
    wish: Wish,
    project: PathBuf,
    base: PathBuf,
    folder: PathBuf,
    visited: PathBuf,
    visit: u64,
    listing: Listing,
    trouble: Option<String>,
    shown: Vec<u32>,
    near: Arc<Mutex<Vec<OsString>>>,
    left: Left,
    sieve: Sieve,
    marked: Option<OsString>,
    pub(super) goods: Option<Result<Ware, String>>,
    held: Option<Arc<Leash>>,
    chosen: bool,
    waiting: bool,
    slow: u8,
    house: bool,
    places: Vec<Vec<Place>>,
    wall: Wall,
    sleeve: Option<Rc<Sleeve>>,
    berth: Option<Berth>,
    clock: Clock,
    edge: Glide,
    risen: f32,
    over: Option<PathBuf>,
    lifts: Vec<(PathBuf, Glide)>,
    flaps: Rc<Vec<Flap>>,
    laid: Option<(PathBuf, [Pixels; 2])>,
    pulled: Option<Pulled>,
    arrived: Option<Slide>,
    pictures: Pictures<folder::Version>,
    starting: Option<Task<()>>,
    reading: Option<Task<()>>,
    patience: Option<Task<()>>,
    checking: Option<Task<()>>,
    weighing: Option<Task<()>>,
}

impl EventEmitter<BrowserEvent> for Browser {}

fn pictured(entry: &folder::Entry) -> bool {
    match entry.kind {
        Kind::Project { .. } => true,
        Kind::File => {
            entry.ending() == "json"
                || ["Images", "Films", "Drawings"]
                    .iter()
                    .any(|group| file_kinds::accepts(group, entry.ending()))
        }
        Kind::Folder | Kind::Lost | Kind::Silent | Kind::Odd => false,
    }
}

fn thumbnail(mode: &str, path: &Path, room: (u32, u32)) -> Option<Picture> {
    let made = gemma::helper("gemma-film")
        .arg(mode)
        .env("RAYON_NUM_THREADS", "2")
        .arg(path)
        .args([2 * room.0, 2 * room.1].map(|side| side.to_string()))
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn();
    let mut child = made.ok()?;
    let mut out = child.stdout.take()?;
    let _alive = guard(child).ok()?;
    let mut made = vec![];
    std::io::Read::read_to_end(&mut out, &mut made).ok()?;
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

fn load(
    path: &Path,
    (_, poster): &folder::Version,
    faces: &Faces,
    room: (u32, u32),
) -> Option<Likeness> {
    let ending = path.extension()?.to_string_lossy().to_lowercase();
    let picture = |bytes| picture(bytes, room).map(Likeness::Picture);
    match ending.as_str() {
        "json" if poster.is_some() => drawn(&path.with_extension("svg"), room),
        "json" => {
            let real = path.real().ok()?;
            pictures::project(&real, faces, room, 0.)
        }
        "svg" => drawn(path, room),
        ending if file_kinds::kind("Images", ending).is_some_and(|kind| kind.builtin) => {
            bounded(path, LARGEST)
                .and_then(picture)
                .or_else(|| thumbnail("image", path, room).map(Likeness::Picture))
        }
        ending if file_kinds::accepts("Images", ending) => {
            thumbnail("image", path, room).map(Likeness::Picture)
        }
        _ => thumbnail("still", path, room).map(Likeness::Picture),
    }
}

impl Browser {
    pub(in crate::editor) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| line_input(window, cx));
        on_change(&input, window, cx, Self::typed);
        let length = cx.new(|cx| line_input(window, cx));
        cx.observe(&length, |_, _, cx| cx.notify()).detach();
        Self {
            input,
            length,
            exposure: None,
            format: Format::Mp4,
            choice: FilmChoice::Rate,
            picture_options: false,
            film_options: Glide::rest(0.),
            vast: false,
            text: String::new(),
            name: String::new(),
            wish: Wish::new(Errand::Open),
            project: PathBuf::new(),
            base: PathBuf::new(),
            folder: PathBuf::new(),
            visited: PathBuf::new(),
            visit: 0,
            listing: Listing::default(),
            trouble: None,
            shown: vec![],
            near: Arc::default(),
            left: Left::default(),
            sieve: Sieve::default(),
            marked: None,
            goods: None,
            held: None,
            chosen: false,
            waiting: false,
            slow: 0,
            house: false,
            places: vec![],
            wall: Wall::new(SHAPE),
            sleeve: None,
            berth: None,
            clock: Clock::default(),
            edge: Glide::rest(0.),
            risen: 0.,
            over: None,
            lifts: vec![],
            flaps: Rc::default(),
            laid: None,
            pulled: None,
            arrived: None,
            pictures: Pictures::default(),
            starting: None,
            reading: None,
            patience: None,
            checking: None,
            weighing: None,
        }
    }

    pub(super) fn begin(
        &mut self,
        wish: Wish,
        project: PathBuf,
        start: impl FnOnce(&str, Vec<PathBuf>) -> Start + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave(PathBuf::new());
        self.places.clear();
        self.base = PathBuf::new();
        let kind = wish.history().to_owned();
        self.wish = wish;
        let film = habits::known(|habits| habits.film.clone()).unwrap_or_default();
        let film = Format::ALL
            .into_iter()
            .find(|format| format.ending() == film);
        self.format = film.unwrap_or(Format::Mp4);
        self.film_options = Glide::rest(0.);
        self.project = project;
        self.write("", window, cx);
        self.vast = false;
        self.length
            .update(cx, |field, cx| field.set_value("", window, cx));
        self.sieve.all = habits::known(|habits| habits.all.contains(&kind));
        self.sieve.newest = habits::known(|habits| habits.newest);
        self.sieve.every = matches!(self.wish.errand, Errand::Folder | Errand::Show);
        self.sieve.endings = self.wish.endings.clone();
        let drives = read(cx.background_executor(), places::drives);
        self.laid = None;
        let start = read(cx.background_executor(), move || {
            start(&kind, projects::folders(&kind))
        });
        self.starting = Some(cx.spawn_in(window, async move |this, cx| {
            let start = start.await;
            let _ = this.update_in(cx, |this, window, cx| match start {
                Some(start) => this.land(start, window, cx),
                None if !this.arrived() => this.hear(Err(SILENT.into()), window, cx),
                None => (),
            });
            if let Some(mut drives) = drives.await {
                let _ = this.update(cx, |this, cx| {
                    let known =
                        |drive: &Place| this.places.iter().flatten().any(|p| p.path == drive.path);
                    drives.retain(|drive| !known(drive));
                    this.places.push(drives);
                    cx.notify();
                });
            }
        }));
        cx.notify();
    }

    pub(super) fn record(
        &mut self,
        seconds: f64,
        exposure: Option<gemma::Exposure>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.rest();
        self.exposure = exposure;
        self.film_options = Glide::rest(0.);
        self.vast = false;
        self.length.update(cx, |field, cx| {
            field.set_value(names::length(seconds), window, cx);
            field.focus(window, cx);
            field.select_all(window, cx);
        });
    }

    pub(super) fn unload(&mut self) {
        (self.weighing, self.held, self.goods) = (None, None, None);
    }

    pub(in crate::editor::view) fn weigh(
        &mut self,
        plan: impl FnOnce(&Weak<Leash>) -> Result<Ware, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let held = Arc::<Leash>::default();
        let leash = Arc::downgrade(&held);
        self.held = Some(held);
        let plan = apart(move || plan(&leash));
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
            Errand::Open => WORDS[0],
            Errand::Compare => "Compare with",
            Errand::Save | Errand::Target => "Save as",
            Errand::File => "Choose a file",
            Errand::Folder => "Choose a folder",
            Errand::Package => "Choose a package",
            Errand::Picture => "Save picture",
            Errand::Film if self.film_format().sequence() => "Save sequence",
            Errand::Film => "Save silent film",
            Errand::Show => "Program",
            Errand::Page => "Web page",
        }
    }

    fn arrived(&self) -> bool {
        self.folder.is_absolute()
    }

    fn stands_fast(&self) -> bool {
        self.trouble.is_none() && self.arrived() && !folder::above(&self.folder)
    }

    fn deed(&self, cx: &gpui::App) -> Deed {
        let errand = self.wish.errand;
        if self.choosable() {
            return Deed::Pick(self.folder.clone());
        }
        if !errand.saves() || !self.stands_fast() || self.name.is_empty() {
            return Deed::Nothing;
        }
        let stem = if self.films() {
            self.film_stem()
        } else {
            self.name
                .strip_suffix(&*errand.suffix())
                .unwrap_or(&self.name)
        };
        let dots = !stem.is_empty() && stem.trim_matches('.').is_empty();
        if let Some(flaw) = flaw(stem).filter(|_| dots) {
            return Deed::Wrong(flaw);
        }
        let target = if self.films() {
            if stem.trim().is_empty() {
                return Deed::Nothing;
            }
            let format = self.film_format();
            if format.sequence() {
                let family = self.free_sequence(stem, format);
                self.folder
                    .join(format!("{family} %04d.{}", format.ending()))
            } else if Format::of(Path::new(&self.name)) == Some(format) {
                self.folder.join(&self.name)
            } else {
                self.folder.join(format!("{stem}.{}", format.ending()))
            }
        } else {
            errand.finish(self.folder.join(&self.name))
        };
        let mut entries = self.listing.entries.iter();
        let there = entries.find(|entry| Some(&*entry.name) == target.file_name());
        if self.films() && self.film_format().sequence() && there.is_some() {
            return Deed::Wrong("Choose a new name for the sequence.".into());
        }
        if there.is_some_and(|there| there.kind.is_folder()) {
            return Deed::Wrong("There is a folder with this name.".into());
        }
        let strict = cfg!(windows) || errand == Errand::Save;
        if there.is_none() && strict {
            let title = target.file_stem().unwrap_or_default().to_string_lossy();
            let title = title.to_lowercase();
            let mut entries = self.listing.entries.iter();
            let project = |entry: &folder::Entry| entry.kind.is_folder() && entry.key == title;
            if self.house && errand == Errand::Save && entries.any(project) {
                return Deed::Wrong("There is already a project with this name.".into());
            }
            if let Some(flaw) = flaw(&self.name) {
                return Deed::Wrong(flaw);
            }
        }
        let ware = match errand {
            Errand::Target => return Deed::Pick(target),
            Errand::Save => Ware::Project,
            _ => match &self.goods {
                Some(Ok(Ware::Film(plan, _, exposure))) => match self.seconds(cx) {
                    Some(seconds) => {
                        Ware::Film(plan.clone(), seconds, self.exposure.unwrap_or(*exposure))
                    }
                    None => return Deed::Length,
                },
                Some(Ok(goods)) => goods.clone(),
                _ => return Deed::Nothing,
            },
        };
        Deed::Put(Put::new(ware, target), there.is_some())
    }

    fn perform(&mut self, deed: Deed, window: &mut Window, cx: &mut Context<Self>) {
        match deed {
            Deed::Nothing | Deed::Wrong(_) => {}
            Deed::Length if self.length.focus_handle(cx).is_focused(window) => {}
            Deed::Length => self.change_field(window, cx),
            Deed::Pick(path) => self.pick(path, cx),
            Deed::Put(put, _) => {
                self.remember(&put.path);
                cx.emit(BrowserEvent::Put(put));
            }
        }
    }

    fn seconds(&self, cx: &gpui::App) -> Option<f64> {
        names::seconds(&self.length.read(cx).value())
    }

    fn stretch(&mut self, longer: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.length.update(cx, |field, cx| {
            if let Some(next) = names::next_length(&field.value(), longer) {
                field.set_value(next, window, cx);
            }
        });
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
            Errand::Open | Errand::Compare | Errand::File => true,
            Errand::Folder | Errand::Package => self.sieve.seeks(),
            _ => false,
        }
    }

    fn asks(&self) -> bool {
        self.seeks() && self.sieve.seeks()
    }

    fn write(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.text = text.to_owned();
        self.name = text.to_owned();
        self.waiting = false;
        let query = if self.saves() { "" } else { text };
        self.sieve.seek(query, false);
        let ending = match self.wish.errand {
            Errand::Target | Errand::Film | Errand::Picture => {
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
            vast,
            places,
        } = start;
        self.places = places;
        self.vast = vast;
        if self.length.read(cx).value().is_empty() {
            self.length
                .update(cx, |field, cx| field.set_value(length, window, cx));
        }
        let fresh = self.text.is_empty();
        if self.saves() && fresh {
            self.write(&name, window, cx);
        }
        if self.base.as_os_str().is_empty() {
            self.base.clone_from(&folder);
        }
        if self.arrived() {
            return cx.notify();
        }
        if fresh {
            self.visit(folder, window, cx);
            self.marked = (!self.saves()).then(|| name.into());
        } else {
            self.text.clear();
            self.typed(window, cx);
        }
    }

    fn leave(&mut self, folder: PathBuf) {
        self.visited.clone_from(&folder);
        self.folder = folder;
        self.visit += 1;
        (self.reading, self.patience) = (None, None);
        self.listing = Listing::default();
        self.checking = None;
        self.trouble = None;
        self.shown.clear();
        self.left = Left::default();
        self.marked = None;
        self.chosen = false;
        self.waiting = false;
        self.slow = 0;
        self.arrived = None;
        self.pictures.give_up();
        self.wall.scroll.rest(0.);
    }

    fn visit(&mut self, folder: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if !folder.is_absolute() {
            self.leave(PathBuf::new());
            return cx.notify();
        }
        self.leave(folder);
        self.watch(window, cx);
        cx.notify();
    }

    fn watch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (folder, visit) = (self.folder.clone(), self.visit);
        self.house = home::known().is_some_and(|home| folder.starts_with(home));
        let projects = matches!(
            self.wish.errand,
            Errand::Open | Errand::Compare | Errand::Save
        );
        let mut partial = !self.listing.whole;
        let near = self.near.clone();
        self.patience = Some(cx.spawn(async move |this, cx| {
            for (slow, time) in [(1, PATIENCE), (2, SILENCE)] {
                cx.background_executor().timer(time).await;
                let _ = this.update(cx, |this, cx| {
                    this.slow = slow;
                    cx.notify();
                });
            }
        }));
        self.reading = Some(cx.spawn_in(window, async move |this, cx| {
            let mut watch = None;
            loop {
                let begun = Instant::now();
                let (tell, mut news) = mpsc::unbounded();
                let (place, near) = (folder.clone(), near.clone());
                let looked = ask(&folder, move || {
                    let near = near.lock().unwrap_or_else(PoisonError::into_inner).clone();
                    let send = |news| tell.unbounded_send(news).is_ok();
                    let mut own = match watch {
                        Some(own) => own,
                        None => Reader::new(&place, projects).ok()?,
                    };
                    own.look(&near, partial, send).ok()?;
                    Some(own)
                });
                while let Some(news) = news.next().await {
                    partial = !news.as_ref().is_ok_and(|listing| listing.whole);
                    let _ = this.update_in(cx, |this, window, cx| {
                        if this.visit == visit {
                            this.hear(news, window, cx);
                        }
                    });
                }
                watch = looked.await.flatten();
                if watch.is_none() {
                    partial = true;
                    let _ = this.update_in(cx, |this, window, cx| {
                        if this.visit == visit {
                            this.hear(Err(SILENT.into()), window, cx);
                        }
                    });
                }
                let rest = if watch.is_some() {
                    (10 * begun.elapsed()).clamp(LOOK, SELDOM)
                } else {
                    LOOK
                };
                cx.background_executor().timer(rest).await;
            }
        }));
    }

    fn hear(&mut self, news: Result<Listing, String>, window: &mut Window, cx: &mut Context<Self>) {
        match news {
            Ok(listing) if self.listing.whole && !listing.whole => return,
            Ok(mut listing) => {
                if let Some(real) = listing.real.take() {
                    self.folder = real;
                }
                let (known, at) = (self.listing.whole, self.at());
                let seeks = self.marked.is_some() && at.is_none();
                self.trouble = None;
                self.listing = listing;
                if known || !seeks && !self.shown.is_empty() {
                    self.renew(at);
                } else {
                    self.arrange();
                }
            }
            Err(trouble) => {
                self.listing = Listing::default();
                self.shown.clear();
                self.left = Left::default();
                self.trouble = Some(trouble);
                self.waiting = false;
            }
        }
        let now = Instant::now();
        self.arrived.get_or_insert(Slide::appear(QUICK, now));
        if self.listing.whole && std::mem::take(&mut self.waiting) {
            self.submit(window, cx);
        }
        cx.notify();
    }

    fn typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value();
        if self.text == *text {
            return;
        }
        self.checking = None;
        self.text = text.to_string();
        let Ok(typed) = names::typed(&text, &self.base, user_folder().as_deref()) else {
            self.leave(PathBuf::new());
            self.trouble = Some(home::UNREADABLE.into());
            return cx.notify();
        };
        let exact = typed.is_some();
        let (folder, name) = typed.unwrap_or_else(|| {
            (
                self.base.clone(),
                if self.saves() {
                    text.to_string()
                } else {
                    text.trim().into()
                },
            )
        });
        self.name = name;
        if !self.saves() {
            self.sieve.seek(&self.name, exact);
        }
        self.chosen = false;
        self.waiting = false;
        if folder == self.visited {
            self.wall.scroll.rest(0.);
            self.marked = None;
            self.arrange();
        } else if folder.is_absolute() {
            self.visit(folder, window, cx);
        } else {
            self.leave(PathBuf::new());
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
        self.focus(false, window, cx);
    }

    fn up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(above) = self.folder.parent().map(Path::to_owned) {
            let own = self.folder.file_name().map(OsString::from);
            self.go(above, own, window, cx);
        }
    }

    pub(in crate::editor::view) fn focus(
        &self,
        recording: bool,
        window: &mut Window,
        cx: &mut gpui::App,
    ) {
        let field = if recording { &self.length } else { &self.input };
        window.focus(&field.focus_handle(cx), cx);
    }

    fn at(&self) -> Option<usize> {
        let marked = self.marked.as_ref()?;
        let mut shown = self.shown.iter();
        shown.position(|&at| self.listing.entries[at as usize].name == *marked)
    }

    fn entry(&self, at: usize) -> Option<&folder::Entry> {
        self.listing.entries.get(*self.shown.get(at)? as usize)
    }

    fn sort(&mut self) {
        self.shown = self.listing.sift(&self.sieve);
        let mut shown = self.shown.iter();
        let folder = |at: &u32| self.listing.entries[*at as usize].kind == Kind::Folder;
        let early = shown.position(|at| !folder(at));
        self.wall.grid.early = early.unwrap_or(self.shown.len());
        self.left = self.listing.left_out(&self.sieve);
        let noted = !self.shown.is_empty() && self.note().is_some();
        self.wall.grid.foot = if noted { NOTE } else { 0. };
    }

    fn best(&self) -> Option<OsString> {
        let best = self.sieve.best(&self.listing, &self.shown);
        let best = self.entry(best?).filter(|_| self.asks());
        best.map(|entry| entry.name.clone())
    }

    fn arrange(&mut self) {
        self.sort();
        let kept = self.at();
        let wanted = self.marked.is_some() && !self.listing.whole;
        if kept.is_none() && !wanted {
            self.marked = self.best();
        }
        if let Some(at) = self.at() {
            let wall = &mut self.wall;
            let offset = wall.scroll.end();
            let offset = wall.grid.reveal(at, offset, wall.room, self.shown.len());
            wall.scroll.rest(offset);
        }
    }

    fn renew(&mut self, near: Option<usize>) {
        self.sort();
        if self.asks() && !self.chosen {
            self.marked = self.best();
        } else if let Some(near) = near.filter(|_| self.at().is_none()) {
            let near = near.min(self.shown.len().saturating_sub(1));
            let near = self.entry(near).filter(|_| self.seeks());
            self.marked = near.map(|entry| entry.name.clone());
            self.chosen = false;
        }
    }

    fn mark(&mut self, at: usize) {
        if let Some(name) = self.entry(at).map(|entry| entry.name.clone()) {
            self.marked = Some(name);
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
        self.waiting = false;
        self.wall.show(at, count);
    }

    fn open(&mut self, name: &OsStr, window: &mut Window, cx: &mut Context<Self>) {
        let mut entries = self.listing.entries.iter();
        let Some(entry) = entries.find(|entry| entry.name == name) else {
            return;
        };
        self.waiting = false;
        self.checking = None;
        let path = self.folder.join(name);
        let (text, package) = (entry.text.clone(), entry.ending() == "tgz");
        match entry.kind {
            Kind::Lost | Kind::Silent | Kind::Odd => {}
            Kind::Folder => self.go(path, None, window, cx),
            Kind::Project { folder: true } if self.saves() => {
                self.name = projects::USUAL.into();
                self.go(path, None, window, cx);
            }
            Kind::Project { folder: true } if self.sieve.all => self.go(path, None, window, cx),
            _ if self.saves() => {
                let file = Path::new(&text);
                if self.films()
                    && let Some(format) = Format::of(file).filter(|format| format.sequence())
                {
                    let stem = file.file_stem().and_then(OsStr::to_str).unwrap_or(&text);
                    self.choose_format(series_stem(stem).unwrap_or(stem), format, window, cx);
                } else {
                    self.write(&text, window, cx);
                }
                self.base = self.folder.clone();
                self.chosen = false;
            }
            _ if self.wish.errand == Errand::Folder => self.pick(self.folder.clone(), cx),
            Kind::Project { folder: true } => self.pick(path.join(projects::USUAL), cx),
            _ if self.wish.errand == Errand::Package && !package => {}
            _ => self.pick(path, cx),
        }
        cx.notify();
    }

    fn choosable(&self) -> bool {
        match self.wish.errand {
            Errand::Folder => self.stands_fast(),
            Errand::Package => self.stands_fast() && self.listing.package,
            _ => false,
        }
    }

    fn remember(&self, path: &Path) {
        if !matches!(
            self.wish.errand,
            Errand::Open | Errand::Compare | Errand::Save
        ) {
            let folder = path.parent().unwrap_or(path).to_owned();
            let (kind, project) = (self.wish.history().to_owned(), self.project.clone());
            drop(apart(move || {
                let real = project.real().ok();
                let mut roots = [Some(project), real].into_iter().flatten();
                let inner = roots.find_map(|root| folder.strip_prefix(root).ok());
                projects::use_folder(&kind, inner.unwrap_or(&folder));
            }));
        }
    }

    fn pick(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !path.is_absolute() {
            return;
        }
        if self.wish.errand == Errand::Package {
            let check = read(cx.background_executor(), move || {
                let archive = path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("tgz"))
                    && path.is_file();
                (archive || path.join("package.json").is_file()).then_some(path)
            });
            self.checking = Some(cx.spawn(async move |this, cx| {
                let checked = check.await.flatten();
                let _ = this.update(cx, |this, cx| {
                    if let Some(path) = checked {
                        this.remember(&path);
                        cx.emit(BrowserEvent::Pick(path));
                    } else {
                        this.listing.package = false;
                        this.trouble = Some("Choose a package folder or a .tgz file.".into());
                        cx.notify();
                    }
                });
            }));
            return;
        }
        self.remember(&path);
        cx.emit(BrowserEvent::Pick(path));
    }

    fn submit_take(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(seconds) = self.seconds(cx) {
            cx.emit(BrowserEvent::Record(seconds, self.exposure));
        }
    }

    pub(super) fn describe(&self, recording: bool, cx: &gpui::App) -> String {
        if recording {
            return format!(
                "Recording. Waiting for a length, now “{}”.",
                self.length.read(cx).value()
            );
        }
        let mut text = format!("{}.", self.title());
        if self.arrived() {
            text += &format!(" Folder “{}”.", self.folder.display());
        }
        let field = if self.saves() {
            "Name"
        } else {
            "Search or path"
        };
        if !self.text.is_empty() {
            text += &format!(" {field} “{}”.", self.text);
        }
        if self.films() {
            text += &format!(
                " {}, length “{}”.",
                film_label(self.film_format()),
                self.length.read(cx).value()
            );
        }
        if let Some(why) = &self.trouble {
            return format!("{text} {why} Choose another path.");
        }
        if !self.listing.whole {
            return format!("{text} Reading the folder.");
        }
        if let Some(marked) = self.at().and_then(|at| self.entry(at)) {
            text += &format!(" Selected “{}”.", marked.text);
        }
        if let Some(Err(why)) = &self.goods {
            text += &format!(" {why}");
        } else if self.saves() {
            let next = match self.deed(cx) {
                Deed::Wrong(why) => why,
                Deed::Length => "Give a length.".into(),
                Deed::Nothing if self.name.is_empty() => "Give a file name.".into(),
                Deed::Nothing => "Preparing the export.".into(),
                Deed::Pick(path) => format!("Ready to choose “{}”.", path.display()),
                Deed::Put(put, false) if put.ware == Ware::Project => {
                    "Ready to save the project.".into()
                }
                Deed::Put(put, there) => {
                    let action = if there { "replace" } else { "save" };
                    format!("Ready to {action} “{}”.", put.path.display())
                }
            };
            text += &format!(" {next}");
        } else {
            text += match self.wish.errand {
                Errand::Folder => " Choose a folder.",
                Errand::Package => " Choose a package folder or a .tgz file.",
                Errand::Open | Errand::Compare => " Choose a project file or folder.",
                _ => " Choose a file.",
            };
        }
        let entries = self
            .shown
            .iter()
            .take(24)
            .map(|&at| {
                let entry = &self.listing.entries[at as usize];
                let suffix = if entry.kind.is_folder() { "/" } else { "" };
                format!("“{}{suffix}”", entry.text)
            })
            .collect::<Vec<_>>();
        if entries.is_empty() {
            text += " No entries shown.";
        } else {
            text += &format!(" Showing {}", entries.join(", "));
            if self.shown.len() > entries.len() {
                text += &format!(" and {} more", self.shown.len() - entries.len());
            }
            text.push('.');
        }
        text
    }

    pub(in crate::editor) fn ready_for_path(
        &self,
        errand: Option<Errand>,
        window: &Window,
        cx: &gpui::App,
    ) -> bool {
        let right = match errand {
            Some(errand) => self.wish.errand == errand,
            None => matches!(
                self.wish.errand,
                Errand::File | Errand::Folder | Errand::Target
            ),
        };
        right && !self.base.as_os_str().is_empty() && self.input.focus_handle(cx).is_focused(window)
    }

    pub(in crate::editor) fn offers_path(
        &self,
        text: &str,
        wanted: &Path,
        cx: &gpui::App,
    ) -> Option<Result<PathBuf, String>> {
        if self.text != text {
            return None;
        }
        if let Some(why) = &self.trouble {
            return Some(Err(why.clone()));
        }
        if !self.arrived() || !self.listing.whole {
            return None;
        }
        let missing = || Err(format!("Gemma's file window does not offer “{text}”."));
        if self.seeks() || self.chosen {
            let Some(entry) = self.at().and_then(|at| self.entry(at)) else {
                return Some(missing());
            };
            let file = matches!(entry.kind, Kind::Project { .. } | Kind::File);
            let exact = self.visited.join(&entry.name) == wanted;
            return Some(if file && exact && !self.saves() {
                Ok(self.shown_by(entry))
            } else {
                missing()
            });
        }
        if let Some(Err(why)) = &self.goods {
            return Some(Err(why.clone()));
        }
        let exact = self.visited.join(&self.name) == wanted;
        Some(match self.deed(cx) {
            Deed::Put(put, _) if exact => Ok(put.path),
            Deed::Pick(path) if exact => Ok(path),
            Deed::Wrong(why) => Err(why),
            Deed::Length => Err("Give a length for the film.".into()),
            Deed::Nothing if self.wish.errand.exports() && self.goods.is_none() => return None,
            _ => missing(),
        })
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.seeks() && !self.chosen {
            let deed = self.deed(cx);
            self.perform(deed, window, cx);
        } else if !self.listing.whole {
            self.waiting = self.trouble.is_none();
        } else if let Some(name) = self.marked.clone().filter(|_| self.at().is_some()) {
            self.open(&name, window, cx);
        }
    }

    fn sift(&mut self, change: impl FnOnce(&mut Sieve), cx: &mut Context<Self>) {
        self.waiting = false;
        self.checking = None;
        change(&mut self.sieve);
        let (newest, all) = (self.sieve.newest, self.sieve.all);
        let kind = self.wish.history().to_owned();
        habits::learn(move |habits| {
            habits.newest = newest;
            if all {
                habits.all.insert(kind.clone());
            } else {
                habits.all.remove(&kind);
            }
        });
        self.arrange();
        cx.notify();
    }

    pub(in crate::editor::view) fn made(
        &mut self,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if folder.parent() == Some(&*self.folder) {
            self.go(folder, None, window, cx);
        }
    }

    fn makes(&self) -> bool {
        self.saves() && self.stands_fast()
    }

    fn begin_folder(&mut self, at: Pos, cx: &mut Context<Self>) {
        self.waiting = false;
        if self.makes() {
            let name = self.listing.fresh();
            cx.emit(BrowserEvent::NewFolder(self.folder.clone(), name, at));
        }
    }

    pub(in crate::editor::view) fn key(
        &mut self,
        stroke: &gpui::Keystroke,
        held: bool,
        recording: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let command = keys::folder(stroke);
        let length = self.length.focus_handle(cx).is_focused(window);
        match stroke.key.as_str() {
            "enter" | "return" | "escape" if held => {}
            "enter" | "return" | "escape" if self.film_options.end() > 0. => {
                self.film_options.coast_to(0., TRAVEL, Instant::now());
                cx.notify();
            }
            "enter" | "return" if recording => self.submit_take(window, cx),
            "enter" | "return" => self.submit(window, cx),
            "up" | "down" if length => self.stretch(stroke.key == "up", window, cx),
            _ if recording => return false,
            "escape" if !self.saves() => match Escape::of(&self.input, held, cx) {
                Escape::Stay => {}
                Escape::Clear => self.clear(window, cx),
                Escape::Close => return false,
            },
            "backspace" if self.text.is_empty() && !held && !length => self.up(window, cx),
            _ => match command {
                None => return false,
                Some(keys::Folder::Up) => self.up(window, cx),
                Some(_) if held => {}
                Some(keys::Folder::Newest) => self.sift(|sieve| sieve.newest = !sieve.newest, cx),
                Some(keys::Folder::Hidden) => self.sift(|sieve| sieve.all = !sieve.all, cx),
                Some(keys::Folder::Make) => self.begin_folder(window.mouse_position(), cx),
            },
        }
        true
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.base.as_os_str().is_empty() {
            self.write("", window, cx);
            self.leave(PathBuf::new());
        } else {
            self.go(self.base.clone(), None, window, cx);
        }
        cx.notify();
    }

    pub(in crate::editor) fn risen(&self) -> f32 {
        self.risen
    }

    pub(in crate::editor::view) fn rest(&mut self) {
        (self.berth, self.risen) = (None, 0.);
        self.checking = None;
        self.starting = None;
        (self.reading, self.patience) = (None, None);
        self.unload();
    }

    pub(in crate::editor::view) fn stands(&self) -> Option<f32> {
        self.berth?;
        Some(self.edge.at(self.clock.time))
    }

    pub(in crate::editor::view) fn roof(&self, view: gpui::Size<Pixels>) -> Option<f32> {
        let plan = self.plan(view).filter(|_| self.risen >= 1.)?;
        Some(plan.edge)
    }

    pub(in crate::editor::view) fn advance(
        &mut self,
        stage: &Stage,
        berth: Berth,
        window: &Window,
    ) -> bool {
        let now = stage.now;
        let known = self.sleeve.clone();
        Sleeve::fit(&mut self.sleeve, stage.view, window.scale_factor());
        let same = matches!((&known, &self.sleeve), (Some(a), Some(b)) if Rc::ptr_eq(a, b));
        let Some(plan) = self.plan(stage.view) else {
            return false;
        };
        let time = self.clock.time;
        let lifts = self.lifts.iter().any(|(_, lift)| lift.moving(time));
        let slides = lifts || self.slides();
        self.clock.tick(now, slides || self.edge.moving(time));
        self.lay(&plan, self.berth.is_none() || !same, window);
        let slides = self.lift() || self.slides();
        if self.berth.is_none() {
            self.edge = Glide::rest(berth.edge);
        }
        let goal = if stage.live { plan.edge } else { berth.edge };
        if berth.tab.is_some() || self.berth.is_some() && !same {
            self.edge = Glide::rest(goal);
        } else if (self.edge.end() - goal).abs() > 0.5 {
            self.edge.go(goal, SPAN, self.clock.time);
        }
        let far = (berth.edge - plan.edge).max(1.);
        let edge = self.edge.at(self.clock.time);
        self.risen = ((berth.edge - edge) / far).clamp(0., 1.);
        self.berth = Some(berth);
        if !stage.live {
            (self.reading, self.patience) = (None, None);
        }
        let rises = self.edge.moving(self.clock.time);
        if !stage.live && !rises {
            self.rest();
            return false;
        }
        let early = self.wall.grid.early;
        if self.wall.fit(plan.wall, early) {
            self.arrange();
        }
        let count = self.shown.len();
        self.wall.turn(count, now);
        let comes = self.arrived.is_some_and(|slide| slide.moving(now));
        comes || rises || slides || self.wall.moving(now)
    }

    pub(in crate::editor::view) fn layer(
        &mut self,
        stage: &Stage,
        state: Option<Div>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        self.berth?;
        let plan = self.plan(stage.view)?;
        let (now, pixels) = (stage.now, window.scale_factor());
        let count = self.shown.len();
        let near = self.wall.near(count, now);
        self.order(near.clone(), pixels, &stage.faces, cx);
        let marked = self.at();
        let others = near.clone().filter(|at| Some(*at) != marked);
        let last = marked.filter(|at| near.contains(at));
        let tiles: Vec<_> = others
            .chain(last)
            .map(|at| self.tile(at, Some(at) == marked, pixels, stage, cx))
            .collect();
        let offset = self.wall.scroll.at(now);
        let line = div().absolute().top_0().left(px(HANG)).h(px(1.5));
        let line = line.right(px(plan.beyond)).bg(rgb(INK));
        let wall = div()
            .absolute()
            .top(plan.wall.top())
            .left(plan.wall.left() - px(HANG))
            .w(plan.wall.size.width + px(HANG + plan.beyond))
            .h(plan.wall.size.height)
            .overflow_hidden()
            .on_scroll(cx.listener(Self::wheel))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left(px(HANG))
                    .w(plan.wall.size.width)
                    .h_full()
                    .opacity(self.arrived.map_or(1., |slide| slide.at(now)))
                    .children(tiles)
                    .children(self.nothing(now, cx)),
            )
            .when(offset > 0., |s| s.child(line))
            .children(self.wall.bar(count).filter(|_| stage.live));
        let edge = self.edge.at(self.clock.time);
        let folder = self.folder(&plan, window);
        let body = div()
            .absolute()
            .top(px(plan.edge))
            .left_0()
            .right_0()
            .bottom_0()
            .occlude();
        let sheet = div()
            .absolute()
            .inset_0()
            .child(folder.absolute().inset_0())
            .child(body)
            .children(self.ears(&plan, cx))
            .child(wall)
            .child(self.shelf(&plan, cx))
            .children(self.ships().then(|| self.load(&plan, pixels, now, cx)))
            .child(self.head(&plan, stage, state, cx))
            .when(stage.live && !stage.browsing, |s| {
                s.child(div().absolute().inset_0().occlude())
            });
        let sheet = Stood {
            frozen: None,
            scale: 1.,
            child: sheet.into_any_element(),
            by: pos(0., ((edge - plan.edge) * pixels).round() / pixels),
            clip: Some(Bounds::new(Pos::default(), stage.view)),
            heard: stage.live,
        };
        let whole = div()
            .absolute()
            .inset_0()
            .text_color(rgb(INK))
            .when(self.berth.is_some_and(|b| b.tab.is_some()), |s| {
                s.bg(rgb(palette::CREAM))
            });
        if !stage.live {
            return Some(whole.child(sheet.into_any_element()));
        }
        let away = div()
            .absolute()
            .inset_0()
            .occlude()
            .when(stage.browsing, |s| {
                s.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _, _, cx| {
                        cx.stop_propagation();
                        cx.emit(BrowserEvent::Leave);
                    }),
                )
            });
        let whole = whole
            .child(away)
            .child(sheet.into_any_element())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.prevent_default();
            });
        let free = self.text.is_empty() || self.saves() && self.chosen;
        let whole = whole.when(self.films(), |s| {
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
            wall::keys(whole, free, Self::step, cx)
        } else {
            whole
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
        let names = near.clone().filter_map(|at| self.entry(at));
        let mut names: Vec<_> = names.map(|entry| entry.name.clone()).collect();
        if self.listing.package {
            names.push("package.json".into());
        }
        *self.near.lock().unwrap_or_else(PoisonError::into_inner) = names;
        let ahead = near.end..(near.end + self.wall.grid.columns).min(self.shown.len());
        let wanted = near.chain(ahead).filter_map(|at| self.entry(at));
        let room = self.wall.extent(pixels);
        let wanted: Vec<_> = wanted
            .filter(|entry| pictured(entry))
            .map(|entry| (self.shown_by(entry), entry.version(), room))
            .collect();
        if self.listing.whole {
            let pictures = &mut self.pictures;
            pictures.develop(&wanted, faces, load, Self::drawn, cx);
        }
    }

    fn drawn<'a>(this: &'a mut Self, cx: &mut Context<Self>) -> &'a mut Pictures<folder::Version> {
        cx.notify();
        &mut this.pictures
    }

    fn tile(&self, at: usize, marked: bool, pixels: f32, stage: &Stage, cx: &Context<Self>) -> Div {
        let now = stage.now;
        let entry = self.entry(at).expect("a file on the wall");
        let offset = (self.wall.scroll.at(now) * pixels).round() / pixels;
        let bounds = self.wall.grid.tile(at) - pos(0., offset);
        let name = div()
            .min_w_0()
            .mx(px(-HANG))
            .px(px(HANG))
            .py(px(2.))
            .rounded(px(CONTROL_RADIUS))
            .font_family(fonts::SLAB)
            .font_weight(fonts::LABEL)
            .text_size(px(NAMED))
            .line_height(px(20.))
            .when(!marked, |s| s.truncate())
            .when(marked, |s| s.line_clamp(5).bg(rgb(YELLOW)))
            .child(entry.text.clone());
        let tile = div()
            .absolute()
            .left(bounds.left())
            .top(bounds.top())
            .w(bounds.size.width);
        let tile = if entry.kind == Kind::Folder {
            let part = |x: f32, y: f32, wide: f32, high: f32| {
                let part = div().absolute().left(px(x)).top(px(y)).w(px(wide));
                part.h(px(high)).bg(rgb(FOLDER)).rounded(px(SHEET_RADIUS))
            };
            let sign = div().relative().flex_none().size(px(28.));
            let sign = sign
                .child(part(0., 4., 13., 10.))
                .child(part(0., 8., 28., 17.));
            tile.child(
                row()
                    .h(px(SHAPE.short))
                    .gap(px(15.))
                    .child(sign)
                    .child(name),
            )
        } else {
            let known = if pictured(entry) {
                self.pictures
                    .current(&self.shown_by(entry), &entry.version())
            } else {
                Some((None, now))
            };
            let mapped = matches!(known, Some((Some(Likeness::Drawn(_)), _)));
            let bare = || {
                let word = match entry.kind {
                    _ if mapped => return paper::scrap().into_any_element(),
                    Kind::Project { .. } => return paper::scrap().into_any_element(),
                    Kind::Folder => String::new(),
                    Kind::Lost => "Leads nowhere".into(),
                    Kind::Silent => "Does not answer".into(),
                    Kind::Odd => "Has no readable name".into(),
                    Kind::File => entry.ending().to_uppercase(),
                };
                let word = one_line(heading(word, 20.)).max_w_full().px(px(FORM_GAP));
                let word = word.text_color(rgb(QUIET));
                let middle = row().absolute().inset_0().justify_center();
                middle.child(word).into_any_element()
            };
            let room = self.wall.grid.picture(at).size;
            let picture = Bounds::new(Pos::default(), room);
            let picture = wall::print(known, picture, 1. / pixels, bare, now);
            tile.child(
                picture
                    .relative()
                    .rounded(px(SHEET_RADIUS))
                    .child(outline(SHEET_RADIUS, QUIET)),
            )
            .child(div().flex().mt(px(SMALL_GAP)).child(name))
        };
        if !stage.browsing {
            return tile;
        }
        let mut own = DefaultHasher::new();
        let (visit, kind, all) = (self.visit, entry.kind, self.sieve.all);
        (visit, &entry.name, kind, all).hash(&mut own);
        let (name, own_name) = (entry.name.clone(), entry.name.clone());
        let area = div()
            .id(("file", own.finish()))
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(bounds.size.height)
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                let moved = std::mem::replace(&mut this.wall.pointer, e.position) != e.position;
                if moved && this.marked.as_ref() != Some(&name) {
                    this.marked = Some(name.clone());
                    this.chosen = this.seeks();
                    this.waiting = false;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                if e.click_count() < 2
                    && this.visit == visit
                    && this.sieve.all == all
                    && this
                        .entry(at)
                        .is_some_and(|entry| entry.name == own_name && entry.kind == kind)
                {
                    this.open(&own_name, window, cx);
                }
            }));
        tile.child(area)
    }

    fn wheel(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let count = self.shown.len();
        self.wall.wheel(e, count);
        if self.at().is_none() {
            self.marked = None;
        }
        if let Some(at) = self.wall.under(count) {
            self.mark(at);
            self.chosen = self.seeks();
        }
        cx.notify();
    }

    fn shelf(&self, plan: &Room, cx: &Context<Self>) -> impl IntoElement + use<> {
        let own = around(&self.places, &self.folder);
        let places = self.places.iter().filter(|places| !places.is_empty());
        let groups = places.map(|places| {
            let places = places.iter().map(|place| {
                let here = own == Some(place);
                let path = place.path.clone();
                let tip = (plan.shelf < 150. || twins(&self.places, place)).then(|| {
                    let area = div().absolute().inset_0();
                    let text = place.path.display().to_string();
                    tipped(area, format!("place {text}"), &text)
                });
                row()
                    .relative()
                    .h(px(30.))
                    .cursor_pointer()
                    .text_color(rgb(if here { INK } else { QUIET }))
                    .hover(|s| s.text_color(rgb(INK)))
                    .child(one_line(bold(place.name.clone(), Text::BODY.size)))
                    .children(tip)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.go(path.clone(), None, window, cx);
                        }),
                    )
            });
            column().children(places)
        });
        column()
            .id("places")
            .absolute()
            .top(px(plan.row + FIELD + 14.))
            .bottom_0()
            .left(px(plan.margin))
            .w(px(plan.shelf))
            .pb(px(20.))
            .gap(px(18.))
            .overflow_y_scroll()
            .children(groups)
    }

    fn tools(&self, wide: f32, cx: &Context<Self>) -> Div {
        let newest = toggle(
            "Newest first",
            self.sieve.newest,
            cx,
            |this: &mut Self, _, cx| {
                this.sift(|sieve| sieve.newest = !sieve.newest, cx);
            },
        );
        let all = matches!(
            self.wish.errand,
            Errand::Open | Errand::Compare | Errand::File
        );
        let all = all || self.sieve.all || self.left.any();
        let all = all.then(|| {
            toggle("All files", self.sieve.all, cx, |this: &mut Self, _, cx| {
                this.sift(|sieve| sieve.all = !sieve.all, cx);
            })
        });
        let folder = self.makes().then(|| {
            toggle("New folder", false, cx, |this: &mut Self, window, cx| {
                this.begin_folder(window.mouse_position(), cx);
            })
        });
        let reads = self.slow > 0 && !self.listing.whole && !self.shown.is_empty();
        let reads = (reads && wide > NARROW).then(|| bold("Still reading", HEADING));
        row()
            .flex_none()
            .gap(px(if wide < 420. { SPACE } else { INSET }))
            .children(reads.map(|reads| reads.text_color(rgb(QUIET))))
            .child(newest)
            .children(all)
            .children(folder)
    }

    pub(super) fn recording(&self, title: &str, path: &Path, cx: &Context<Self>) -> Div {
        let file = if path.is_absolute() {
            names::full(path, user_folder().as_deref())
        } else {
            "The cable at File names the file.".into()
        };
        let save = action_button("Save", YELLOW, cx, Self::submit_take);
        let width = if self.exposure.is_some() {
            FILM_WIDTH
        } else {
            320.
        };
        wide_slip(width)
            .p(px(FILM_PAD))
            .child(headline(title.to_owned()))
            .child(said(file))
            .child(self.duration(true, Some(save), cx))
            .when(self.seconds(cx).is_none(), |s| {
                s.child(warning("Give a length, such as 10 s or 1:30."))
            })
    }

    fn film_format(&self) -> Format {
        Format::of(Path::new(&self.name)).unwrap_or(self.format)
    }

    fn film_stem(&self) -> &str {
        let path = Path::new(&self.name);
        let Some(format) = Format::of(path) else {
            return &self.name;
        };
        let stem = path
            .file_stem()
            .and_then(OsStr::to_str)
            .unwrap_or(&self.name);
        if format.sequence() {
            series_stem(stem).unwrap_or(stem)
        } else {
            stem
        }
    }

    fn free_sequence(&self, stem: &str, format: Format) -> String {
        let used: std::collections::HashSet<_> = self
            .listing
            .entries
            .iter()
            .filter(|entry| entry.ending().eq_ignore_ascii_case(format.ending()))
            .filter_map(|entry| series_stem(Path::new(&entry.text).file_stem()?.to_str()?))
            .filter(|base| base.starts_with(stem))
            .collect();
        gemma_shared::numbered(Path::new(stem), false)
            .filter_map(|name| name.into_string().ok())
            .find(|name| !used.contains(name.as_str()))
            .expect("endless names")
    }

    fn choose_format(
        &mut self,
        stem: &str,
        format: Format,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let stem = if stem.is_empty() { "Untitled" } else { stem };
        let name = if format.sequence() {
            format!("{} 0000", self.free_sequence(stem, format))
        } else {
            stem.to_owned()
        };
        self.format = format;
        habits::learn(move |habits| habits.film = Some(format.ending().to_owned()));
        self.write(&format!("{name}.{}", format.ending()), window, cx);
    }

    fn option_row(&self, exposure: gemma::Exposure, cx: &Context<Self>) -> Option<Div> {
        let now = Instant::now();
        let open = self.film_options.end() > 0.;
        if !open && !self.film_options.moving(now) {
            return None;
        }
        let show = self.film_options.at(now);
        let option = |label, value| {
            let face = if exposure == value { YELLOW } else { PALE };
            button(label, face, cx, move |this, _, _| {
                this.exposure = Some(value);
                this.film_options.coast_to(0., TRAVEL, Instant::now());
            })
            .px(px(if self.choice == FilmChoice::Rate {
                8.
            } else {
                14.
            }))
            .h(px(FIELD))
        };
        let choices = row().justify_between().h(px(FIELD));
        let choices = match self.choice {
            FilmChoice::Format => choices.children(Format::ALL.map(|format| {
                let face = if self.film_format() == format {
                    YELLOW
                } else {
                    PALE
                };
                button(film_label(format), face, cx, move |this, window, cx| {
                    let stem = this.film_stem().to_owned();
                    this.film_options.coast_to(0., TRAVEL, Instant::now());
                    this.choose_format(&stem, format, window, cx);
                    cx.notify();
                })
                .h(px(FIELD))
            })),
            FilmChoice::Rate => choices.children(
                gemma::FrameRate::CHOICES
                    .map(|fps| option(fps.label(), gemma::Exposure { fps, ..exposure })),
            ),
            FilmChoice::Shutter => choices.children(gemma::Exposure::ANGLES.map(|shutter| {
                let value = gemma::Exposure {
                    shutter,
                    ..exposure
                };
                option(value.label(), value)
            })),
        };
        let panel = wide_slip(FILM_WIDTH)
            .p(px(FILM_PAD))
            .opacity(show)
            .child(choices)
            .when(!open, |s| s.child(div().absolute().inset_0().occlude()));
        let width = FILM_WIDTH - 2. * FILM_PAD;
        let options = gpui::anchored()
            .position_mode(gpui::AnchoredPositionMode::Local)
            .attach(
                Bounds::new(Pos::default(), size(px(width), px(FIELD))),
                gpui::Anchor::BottomLeft,
            )
            .offset(pos(-FILM_PAD, 8. + 8. * show))
            .child(panel);
        Some(div().absolute().top_0().left_0().child(options))
    }

    fn duration(&self, live: bool, save: Option<Div>, cx: &Context<Self>) -> Div {
        let toggle = |choice, text| {
            let active = self.film_options.end() > 0. && self.choice == choice;
            let face = if active { YELLOW } else { PALE };
            button(text, face, cx, move |this, _, _| {
                this.choice = choice;
                this.film_options
                    .coast_to(f32::from(!active), TRAVEL, Instant::now());
            })
            .h(px(FIELD))
        };
        let rate = self
            .exposure
            .map(|film| toggle(FilmChoice::Rate, format!("{} fps", film.fps.label())));
        let shutter = self
            .exposure
            .map(|film| toggle(FilmChoice::Shutter, format!("Shutter {}", film.label())));
        let options = self.exposure.and_then(|film| self.option_row(film, cx));
        let step = |text, longer| {
            button(text, PALE, cx, move |this: &mut Self, window, cx| {
                this.stretch(longer, window, cx);
            })
            .size(px(FIELD))
            .px_0()
        };
        let said = |text: &str| bold(text, HEADING).text_color(rgb(QUIET));
        let vast = "Many players can’t show a film this large";
        let large = (save.is_none() && self.film_format() == Format::Mov)
            .then(|| said("MOV files can get large."));
        let format = save.is_none().then(|| {
            toggle(
                FilmChoice::Format,
                film_label(self.film_format()).to_owned(),
            )
        });
        let vast = (self.vast && !self.film_format().sequence()).then(|| said(vast).pl(px(TIGHT)));
        let field = kit::field(&self.length, "10 s", live, cx);
        row()
            .h(px(FIELD))
            .gap(px(SPACE))
            .when(save.is_none(), |s| s.child(said("Length")))
            .child(field.when(save.is_none(), |s| s.flex_none().w(px(96.))))
            .child(step("−", false))
            .child(step("+", true))
            .children(rate)
            .children(shutter)
            .children(format)
            .children(large)
            .children(vast)
            .children(save)
            .children(options)
    }

    fn picture_type(&self, cx: &Context<Self>) -> Option<Div> {
        if self.wish.errand != Errand::Picture {
            return None;
        }
        let format = file_kinds::picture(Path::new(&self.name)).map_or("png", |kind| kind.first());
        let key = button(format.to_uppercase(), PALE, cx, |this, _, cx| {
            this.picture_options = !this.picture_options;
            cx.notify();
        })
        .h(px(FIELD));
        if !self.picture_options {
            return Some(key);
        }
        let choices = file_kinds::writers("Images").map(|kind| {
            let ending = kind.first();
            let face = if ending == format { YELLOW } else { PALE };
            button(ending.to_uppercase(), face, cx, move |this, window, cx| {
                let path = Path::new(&this.name);
                let stem = if this.name.is_empty() {
                    "Untitled"
                } else if file_kinds::picture(path).is_some() {
                    path.file_stem()
                        .and_then(OsStr::to_str)
                        .unwrap_or(&this.name)
                } else {
                    &this.name
                };
                this.picture_options = false;
                this.write(&format!("{stem}.{ending}"), window, cx);
                cx.notify();
            })
            .w(px(100.))
            .h(px(FIELD))
        });
        let panel = wide_slip(424.)
            .p(px(FILM_PAD))
            .child(row().flex_wrap().children(choices))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.picture_options = false;
                cx.notify();
            }));
        let menu = gpui::anchored()
            .position_mode(gpui::AnchoredPositionMode::Local)
            .snap_to_window_with_margin(px(8.))
            .offset(pos(0., FIELD + 4.))
            .child(panel);
        Some(div().relative().child(key).child(gpui::deferred(menu)))
    }

    fn head(&self, plan: &Room, stage: &Stage, state: Option<Div>, cx: &Context<Self>) -> Div {
        let live = stage.browsing;
        let wide = f32::from(stage.view.width) - plan.left - plan.margin;
        let deed = self.deed(cx);
        let field = if self.saves() {
            kit::field(&self.input, "Name", live, cx)
        } else {
            let hint = "Search here, or go to a path";
            kit::search(&self.input, hint, live, Self::clear, cx)
        };
        let word = match self.wish.errand {
            Errand::Open | Errand::Compare | Errand::File => None,
            Errand::Folder | Errand::Package => {
                let mut name = names::trail(&self.folder, user_folder().as_deref(), 1);
                let name = name.pop().filter(|_| self.trouble.is_none());
                name.map(|(name, _)| format!("Choose “{name}”"))
            }
            Errand::Target => Some("Choose".into()),
            _ if matches!(deed, Deed::Put(_, true)) => Some("Replace…".into()),
            _ if self.ships() => Some("Export".into()),
            _ => Some("Save".into()),
        };
        let done = word.map(|word| {
            let done = match deed {
                Deed::Wrong(flaw) => {
                    let flaw = one_line(bold(flaw, HEADING));
                    row().gap(px(SPACE)).child(dot(ORANGE)).child(flaw)
                }
                Deed::Nothing => dead_button(word).h(px(FIELD)),
                deed => action_button(word, YELLOW, cx, move |this: &mut Self, window, cx| {
                    this.perform(deed.clone(), window, cx);
                }),
            };
            done.max_w(px(CHOOSE.min(0.45 * wide)))
        });
        let leave = cross(INK, cx, |_: &mut Self, _, cx| cx.emit(BrowserEvent::Leave));
        let length = self
            .films()
            .then(|| self.duration(live, None, cx).mt(px(MORE - FIELD)));
        let first = row()
            .w_full()
            .h(px(FIELD))
            .gap(px(SPACE))
            .child(field.flex_1().min_w_0().max_w(px(SEARCH)))
            .children(self.picture_type(cx))
            .children(match state {
                Some(state) => Some(gpui::deferred(state).into_any_element()),
                None => done.map(IntoElement::into_any_element),
            })
            .when(!plan.wrapped, |s| s.child(self.tools(wide, cx).ml_auto()))
            .child(
                leave
                    .when(plan.wrapped, |s| s.ml_auto())
                    .mr(px(-SPACE))
                    .size(px(PRESS))
                    .flex_none(),
            );
        column()
            .absolute()
            .top(px(plan.row))
            .left(px(plan.left))
            .right(px(plan.margin))
            .child(first)
            .when(plan.wrapped, |s| s.child(self.tools(wide, cx)))
            .children(length)
    }

    fn note(&self) -> Option<String> {
        let files = self.wall.grid.early < self.shown.len();
        if files || !self.listing.whole || self.sieve.seeks() {
            return None;
        }
        let kind = match self.wish.errand {
            Errand::Picture => "Pictures",
            Errand::Film => "Films or pictures",
            Errand::Target => "Files",
            _ => self.wish.history(),
        }
        .to_lowercase();
        match self.wish.errand {
            Errand::Package if self.choosable() => None,
            Errand::Package => Some("No packages here.".into()),
            _ if self.left.barred > 0 => Some(format!("No {kind} here.")),
            _ if !self.shown.is_empty() => None,
            _ if self.left.hidden > 0 => Some("Only hidden files here.".into()),
            _ => Some("This folder is empty.".into()),
        }
    }

    fn nothing(&self, now: Instant, cx: &Context<Self>) -> Option<Div> {
        if !self.shown.is_empty() {
            let top = self.wall.grid.begin() - self.wall.scroll.at(now);
            let note = heading(self.note()?, 16.).text_color(rgb(QUIET));
            return Some(note.absolute().top(px(top)).left_0());
        }
        let text = match &self.trouble {
            Some(trouble) => trouble.clone(),
            None if !self.listing.whole => match self.slow {
                0 => return None,
                1 => "Reading the folder".into(),
                _ => "The folder does not answer yet.".into(),
            },
            None if self.sieve.seeks() => format!("Nothing here is called “{}”.", self.name),
            None => self.note()?,
        };
        let more = self.left.any() && !self.sieve.seeks();
        let all = more.then(|| {
            action_button("Show all files", YELLOW, cx, |this: &mut Self, _, cx| {
                this.sift(|sieve| sieve.all = true, cx);
            })
        });
        let text = heading(text, 20.).line_height(px(26.)).max_w(px(640.));
        let whole = column().absolute().top(px(18.)).left_0().right_0();
        Some(whole.items_start().gap(px(18.)).child(text).children(all))
    }
}
