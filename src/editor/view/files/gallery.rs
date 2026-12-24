mod grid;

use super::*;
use crate::editor::{
    motion::{self, Slide},
    project_preview::{contents, preview},
    projects::{self, Project},
    view::{
        library::{Reel, Turn, blend, fade},
        pictures::{Likeness, Picture, Pictures, likeness},
    },
};
use gpui::{App, Focusable};
use gpui_component::{
    input::{self, InputEvent},
    scroll::{Scrollbar, ScrollbarMode},
};
use grid::{CAPTION, Grid};
use std::collections::HashMap;

const HEAD: f32 = 72.;
const SEARCH: f32 = 460.;
const SIDE: f32 = 190.;
const RADIUS: f32 = 5.;
const FRAME: f32 = 6.;
const FRAME_COLOR: u32 = 0xffb45c;
const PLATE: u32 = 0x171b21;
const QUIET: u32 = 0xc3cad6;

const OPEN: u64 = 260;
const SHUT: u64 = 240;
const STEP: u64 = 160;
const SCROLL: u64 = 260;
const SHUFFLE: u64 = 240;
const ARRIVE: u64 = 140;
const DIM: u64 = 160;

pub(in crate::editor) enum GalleryEvent {
    Pick(PathBuf),
    Menu(PathBuf, Pos),
    New,
}

pub(in crate::editor::view) struct Stage {
    pub view: gpui::Size<Pixels>,
    pub now: Instant,
    pub live: bool,
    pub browsing: bool,
    pub current: PathBuf,
    pub opening: Option<PathBuf>,
    pub faces: Arc<Faces>,
}

struct Shuffle {
    from: HashMap<PathBuf, (Pos, f32)>,
    slide: Slide,
}

pub(in crate::editor) struct Gallery {
    search: Entity<InputState>,
    query: String,
    projects: Vec<Project>,
    shown: Vec<usize>,
    marked: Option<PathBuf>,
    chosen: bool,
    own: bool,
    grid: Grid,
    room: f32,
    open: Slide,
    dim: Slide,
    frame: [Slide; 2],
    travel: Slide,
    reel: Reel,
    shuffle: Option<Shuffle>,
    pictures: Pictures<usize>,
    visit: usize,
    pointer: Pos,
    looking: Option<Task<()>>,
}

impl EventEmitter<GalleryEvent> for Gallery {}

fn load(project: &Path, faces: &Faces, room: (u32, u32)) -> Option<Likeness> {
    likeness(preview(project), || contents(project), faces, room)
}

fn lerp(from: Bounds<Pixels>, to: Bounds<Pixels>, t: f32) -> Bounds<Pixels> {
    let part = |a: Pixels, b: Pixels| a + (b - a) * t;
    Bounds::new(
        point(
            part(from.origin.x, to.origin.x),
            part(from.origin.y, to.origin.y),
        ),
        size(
            part(from.size.width, to.size.width),
            part(from.size.height, to.size.height),
        ),
    )
}

impl Gallery {
    pub(in crate::editor) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe(&search, |this, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                this.searched(cx);
            }
        })
        .detach();
        let rest = Slide::rest(0.);
        Self {
            search,
            query: String::new(),
            projects: vec![],
            shown: vec![],
            marked: None,
            chosen: false,
            own: false,
            grid: Grid::new(0.),
            room: 0.,
            open: rest,
            dim: rest,
            frame: [rest; 2],
            travel: rest,
            reel: Reel::default(),
            shuffle: None,
            pictures: Pictures::default(),
            visit: 0,
            pointer: Pos::default(),
            looking: None,
        }
    }

    pub(in crate::editor::view) fn begin(
        &mut self,
        current: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.search
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.query.clear();
        self.chosen = false;
        self.visit += 1;
        self.travel = Slide::rest(0.);
        self.own = current.is_some();
        if let Some(current) = &current {
            let known = self.projects.iter().position(|p| p.path == *current);
            let own = match known {
                Some(at) => self.projects.remove(at),
                None => Project {
                    title: projects::title(current),
                    path: current.clone(),
                    origin: None,
                },
            };
            self.projects.insert(0, own);
        } else {
            self.open = Slide::rest(1.);
        }
        self.shuffle = None;
        self.arrange(false);
        self.look(current, cx);
    }

    pub(in crate::editor::view) fn look(
        &mut self,
        current: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let found = cx.background_spawn(async move {
            projects::find(current.as_deref(), &crate::editor::project_root())
        });
        self.looking = Some(cx.spawn(async move |this, cx| {
            let found = found.await;
            let _ = this.update(cx, |this, cx| {
                this.looking = None;
                if this.projects != found {
                    let known = this.projects.len() > usize::from(this.own);
                    this.keep_places(known);
                    this.projects = found;
                    this.arrange(false);
                }
                cx.notify();
            });
        }));
    }

    pub(in crate::editor::view) fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.search.focus_handle(cx), cx);
    }

    fn searched(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value().trim().to_owned();
        if self.query != query {
            self.keep_places(true);
            self.query = query;
            self.arrange(true);
        }
        cx.notify();
    }

    fn project(&self, at: usize) -> Option<&Project> {
        self.projects.get(*self.shown.get(at)?)
    }

    fn place(&self, path: &Path) -> Option<usize> {
        let mut shown = self.shown.iter();
        shown.position(|&at| self.projects[at].path == path)
    }

    fn at(&self) -> usize {
        let marked = self.marked.as_ref();
        marked.and_then(|path| self.place(path)).unwrap_or(0)
    }

    fn keep_places(&mut self, moves: bool) {
        let now = Instant::now();
        if !moves || self.open.at(now) == 0. {
            self.shuffle = None;
            return;
        }
        let places = (0..self.shown.len()).map(|at| {
            let path = self.projects[self.shown[at]].path.clone();
            let (place, opacity) = self.trace(at, now);
            (path, (place - pos(0., self.travel.at(now)), opacity))
        });
        let from = places.collect();
        self.shuffle = Some(Shuffle {
            from,
            slide: Slide::new(0., 1., motion::span(SHUFFLE), now),
        });
    }

    fn arrange(&mut self, searched: bool) {
        let fits = |project: &Project| projects::matches(project, &self.query);
        let all = 0..self.projects.len();
        self.shown = all.filter(|&at| fits(&self.projects[at])).collect();
        let kept = self.marked.as_ref().and_then(|path| self.place(path));
        let word = self.query.to_lowercase();
        let best = || {
            let mut shown = self.shown.iter();
            let titled = |&at: &usize| self.projects[at].title.to_lowercase().starts_with(&word);
            shown.position(titled).unwrap_or(0)
        };
        let at = if searched && !word.is_empty() {
            best()
        } else if self.chosen {
            kept.unwrap_or(0)
        } else {
            usize::from(self.own && self.shown.len() > 1 && word.is_empty())
        };
        self.marked = self.project(at).map(|project| project.path.clone());
        let before = self.travel.at(Instant::now());
        let start = if searched { 0. } else { self.travel.end() };
        let after = self.grid.reveal(at, start, self.room, self.shown.len());
        self.travel = Slide::rest(after);
        let goal = self.grid.picture(at).origin;
        let (now, span) = (Instant::now(), motion::span(SHUFFLE));
        if self.shuffle.is_some() {
            let [x, y] = self.frame.map(|slide| slide.at(now));
            self.frame = [
                Slide::new(x, goal.x.into(), span, now),
                Slide::new(y + after - before, goal.y.into(), span, now),
            ];
        } else {
            self.frame = [Slide::rest(goal.x.into()), Slide::rest(goal.y.into())];
        }
    }

    fn trace(&self, at: usize, now: Instant) -> (Pos, f32) {
        let goal = self.grid.picture(at).origin;
        let Some(shuffle) = &self.shuffle else {
            return (goal, 1.);
        };
        let project = self.project(at).expect("a picture on the wall");
        match shuffle.from.get(&project.path) {
            Some((from, opacity)) => {
                let t = shuffle.slide.at(now);
                let from = *from + pos(0., self.travel.at(now));
                (from + (goal - from) * t, opacity + (1. - opacity) * t)
            }
            None => {
                let time = shuffle.slide.progress(now);
                (goal, ((time - 0.35) / 0.65).clamp(0., 1.))
            }
        }
    }

    fn mark(&mut self, at: usize) {
        let Some(path) = self.project(at).map(|project| project.path.clone()) else {
            return;
        };
        self.chosen = true;
        let goal = self.grid.picture(at).origin;
        let (now, span) = (Instant::now(), motion::span(STEP));
        self.frame[0].go(goal.x.into(), span, now);
        self.frame[1].go(goal.y.into(), span, now);
        self.marked = Some(path);
    }

    fn scroll(&mut self, offset: f32, span: Duration) {
        let offset = self.grid.limit(offset, self.shown.len(), self.room);
        self.travel.go(offset, span, Instant::now());
    }

    fn go(&mut self, way: grid::Way) {
        let count = self.shown.len();
        let at = self.grid.step(self.at(), way, count);
        self.mark(at);
        let goal = self.grid.reveal(at, self.travel.end(), self.room, count);
        self.scroll(goal, motion::span(SCROLL));
    }

    fn follow(&mut self) {
        let offset = self.travel.end();
        let local = self.pointer - pos(0., HEAD - offset);
        let mut near = self.grid.visible(offset, self.room, self.shown.len());
        let under = near.find(|&at| {
            let mut bounds = self.grid.picture(at);
            bounds.size.height += px(CAPTION);
            bounds.contains(&local)
        });
        if let Some(at) = under.filter(|_| self.pointer.y > px(HEAD)) {
            self.mark(at);
        }
    }

    pub(in crate::editor::view) fn pick(&mut self, cx: &mut Context<Self>) {
        if let Some(project) = self.project(self.at()) {
            cx.emit(GalleryEvent::Pick(project.path.clone()));
        } else if self.bare() {
            cx.emit(GalleryEvent::New);
        }
    }

    pub(in crate::editor::view) fn keep_mark(&mut self, project: PathBuf) {
        self.chosen = true;
        self.marked = Some(project);
    }

    pub(in crate::editor::view) fn chosen(&self) -> Option<(PathBuf, Pos)> {
        let at = self.at();
        let corner = self.grid.picture(at).origin + pos(24., HEAD + 24. - self.travel.end());
        Some((self.project(at)?.path.clone(), corner))
    }

    pub(in crate::editor::view) fn shares(&self, folder: &Path, project: &Path) -> bool {
        let mut paths = self.projects.iter().map(|other| &other.path);
        paths.any(|path| path != project && path.starts_with(folder))
    }

    fn bare(&self) -> bool {
        self.projects.is_empty() && self.looking.is_none()
    }

    pub(in crate::editor::view) fn travel(&self, now: Instant) -> f32 {
        self.open.at(now)
    }

    pub(in crate::editor::view) fn advance(&mut self, stage: &Stage) -> bool {
        let now = stage.now;
        let (open, span) = if stage.live { (1., OPEN) } else { (0., SHUT) };
        self.open.go(open, motion::span(span), now);
        let dim = f32::from(u8::from(stage.opening.is_some()));
        self.dim.go(dim, motion::span(DIM), now);
        if self.open.at(now) <= 0. && !stage.live {
            return false;
        }
        let grid = Grid::new(stage.view.width.into());
        self.room = (f32::from(stage.view.height) - HEAD).max(0.);
        if self.grid != grid {
            self.grid = grid;
            self.shuffle = None;
            self.arrange(false);
        }
        let turn = self.reel.0.get();
        let offset = if turn.pulled {
            turn.offset
        } else {
            self.travel.end()
        };
        let limited = self.grid.limit(offset, self.shown.len(), self.room);
        if turn.pulled || limited != offset {
            self.travel = Slide::rest(limited);
        }
        self.reel.0.set(Turn {
            offset: self.travel.at(now),
            height: self.grid.total(self.shown.len()),
            pulled: false,
        });
        let over = |shuffle: &Shuffle| !shuffle.slide.moving(now);
        if self.shuffle.as_ref().is_some_and(over) {
            self.shuffle = None;
        }
        let arriving = self.shown.iter().any(|&at| {
            let known = self.pictures.get(&self.projects[at].path);
            known.is_some_and(|(_, since)| now < since + motion::span(ARRIVE))
        });
        let slides = [&self.open, &self.dim, &self.travel];
        let mut slides = slides.into_iter().chain(&self.frame);
        arriving || self.shuffle.is_some() || slides.any(|slide| slide.moving(now))
    }

    pub(in crate::editor::view) fn layer(
        &mut self,
        stage: &Stage,
        aside: Div,
        pixels: f32,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let now = stage.now;
        let t = self.open.at(now);
        if t <= 0. {
            return None;
        }
        let offset = self.travel.at(now);
        let whole = |v: f32| (v * pixels).round() / pixels;
        let count = self.shown.len();
        let near = self.grid.visible(offset, self.room, count);
        self.order(near.clone(), pixels, &stage.faces, cx);

        let hero = self.open.moving(now);
        let hero = hero.then(|| self.place(&stage.current)).flatten();
        let hero = hero.filter(|at| near.contains(at));

        let dim = self.dim.at(now);
        let mut wall = vec![];
        if let Some(shuffle) = &self.shuffle {
            let left = 1. - shuffle.slide.progress(now) / 0.4;
            for project in &self.projects {
                if let Some((place, opacity)) = shuffle.from.get(&project.path)
                    && self.place(&project.path).is_none()
                    && left > 0.
                {
                    let place = Bounds::new(*place, self.grid.picture(0).size);
                    let print = self.print(&project.path, place, pixels, now);
                    wall.push(print.opacity(opacity * left));
                }
            }
        }
        let shift = pos(0., -whole(offset));
        let drawn = if self.shuffle.is_some() {
            0..count
        } else {
            near
        };
        for at in drawn {
            let (place, opacity) = self.trace(at, now);
            let bounds = Bounds::new(place + shift, self.grid.picture(at).size);
            if bounds.top() > px(self.room) || bounds.bottom() + px(CAPTION) < px(0.) {
                continue;
            }
            let project = self.project(at).expect("a picture on the wall");
            let opening = stage.opening.as_ref() == Some(&project.path);
            let faint = if opening { 1. } else { 1. - 0.65 * dim };
            if hero != Some(at) {
                let print = self.print(&project.path, bounds, pixels, now);
                wall.push(print.opacity(opacity * faint));
            }
            let caption = self.caption(project, stage);
            wall.push(
                caption
                    .absolute()
                    .left(bounds.left())
                    .top(bounds.bottom() + px(10.))
                    .w(bounds.size.width)
                    .opacity(opacity * faint),
            );
            if stage.live {
                wall.push(self.cover(at, bounds, cx));
            }
        }
        let [x, y] = self.frame.map(|slide| slide.at(now));
        let frame = Bounds::new(pos(whole(x), whole(y)) + shift, self.grid.picture(0).size);
        let hidden = self.grid.limit(f32::MAX, count, self.room);
        let shade = |strength: f32| ((strength / 24.).clamp(0., 1.) * 255.) as u32;
        let wall = div()
            .absolute()
            .top(px(HEAD))
            .left_0()
            .right_0()
            .bottom_0()
            .overflow_hidden()
            .children(wall)
            .when(count > 0, |s| s.child(ring(frame)))
            .when(count == 0, |s| s.child(self.nothing(cx)))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(18.))
                    .bg(fade(180., BG << 8 | shade(offset), BG << 8)),
            )
            .when(hidden > 0. && stage.live, |s| {
                s.child(
                    div()
                        .absolute()
                        .top(px(4.))
                        .bottom(px(4.))
                        .right(px(2.))
                        .w(px(14.))
                        .child(
                            Scrollbar::vertical(&self.reel)
                                .mode(ScrollbarMode::Hover)
                                .viewport_from_layout(),
                        ),
                )
            });
        let sheet = div()
            .absolute()
            .inset_0()
            .opacity(t)
            .bg(rgb(BG))
            .child(wall)
            .child(self.head(stage, aside, cx));
        let hero = hero.map(|at| {
            let rest = self.grid.picture(at) + pos(0., HEAD - whole(offset));
            let path = &self.project(at).expect("a picture on the wall").path;
            let window = Bounds::new(Pos::default(), stage.view);
            let print = self.print(path, lerp(window, rest, t), pixels, now);
            print.opacity((1.6 * t).min(1.))
        });
        let gallery = div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .child(sheet)
            .children(hero);
        if !stage.live {
            return Some(gallery);
        }
        let gallery = gallery
            .occlude()
            .on_scroll(cx.listener(Self::wheel))
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.prevent_default();
            });
        Some(self.keys(gallery, stage.browsing, cx))
    }

    fn order(
        &mut self,
        near: std::ops::Range<usize>,
        pixels: f32,
        faces: &Arc<Faces>,
        cx: &mut Context<Self>,
    ) {
        let ahead = near.end..(near.end + self.grid.columns).min(self.shown.len());
        let marked = self.at();
        let mut wanted: Vec<_> = near.chain(ahead).collect();
        wanted.sort_by_key(|&at| at != marked);
        let paths = wanted.iter().filter_map(|&at| self.project(at));
        let paths: Vec<_> = paths
            .map(|project| (project.path.clone(), self.visit))
            .collect();
        let extent = |v: f32| (v * pixels).round().max(1.) as u32;
        let room = (extent(self.grid.width), extent(self.grid.height));
        let pictures = &mut self.pictures;
        pictures.develop(&paths, room, faces, load, Self::arrived, cx);
    }

    fn arrived<'a>(this: &'a mut Self, cx: &mut Context<Self>) -> &'a mut Pictures<usize> {
        cx.notify();
        &mut this.pictures
    }

    fn print(&self, path: &Path, bounds: Bounds<Pixels>, pixels: f32, now: Instant) -> Div {
        let known = self.pictures.get(path);
        let likeness = known.and_then(|(likeness, since)| Some((likeness?, since)));
        let mat = likeness.and_then(|(likeness, _)| likeness.mat());
        let drawn = matches!(likeness, Some((Likeness::Picture(_), _)));
        let growth = bounds.size.width / px(self.grid.width);
        let print = |picture: &Picture| {
            let extent = |v: u32| px(v as f32 / pixels * growth);
            let (width, height) = (extent(picture.extent.0), extent(picture.extent.1));
            let slack = |room: Pixels, own: Pixels| {
                let half = f32::from(room - own) / 2.;
                px((half * pixels).floor().max(0.) / pixels)
            };
            let (x, y) = (
                slack(bounds.size.width, width),
                slack(bounds.size.height, height),
            );
            image(&picture.image)
                .absolute()
                .left(x)
                .top(y)
                .w(width)
                .h(height)
                .when(x == px(0.) && y == px(0.), |s| s.rounded(px(RADIUS)))
        };
        let shown = |(likeness, since): (&Likeness, Instant)| {
            let shown = match likeness {
                Likeness::Picture(picture) => print(picture).into_any_element(),
                Likeness::Map(map) => map.show().size_full().into_any_element(),
            };
            div()
                .absolute()
                .inset_0()
                .overflow_hidden()
                .opacity(Slide::new(0., 1., motion::span(ARRIVE), since).at(now))
                .child(shown)
        };
        div()
            .absolute()
            .left(bounds.left())
            .top(bounds.top())
            .w(bounds.size.width)
            .h(bounds.size.height)
            .rounded(px(RADIUS))
            .bg(rgb(mat.unwrap_or(PLATE)))
            .when(known.is_some() && !drawn, |s| s.child(dots()))
            .children(likeness.map(shown))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(rgba(0xffffff12)),
            )
    }

    fn caption(&self, project: &Project, stage: &Stage) -> Div {
        let marked = self.marked.as_ref() == Some(&project.path);
        let opening = stage.opening.as_ref() == Some(&project.path);
        let usual = project.path.file_name() == Some("workspace.json".as_ref());
        let place = if usual {
            project.path.parent().unwrap_or(&project.path)
        } else {
            &project.path
        };
        let title = library::one_line(div())
            .flex_none()
            .max_w_full()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(if marked { TEXT } else { QUIET }))
            .child(project.title.clone());
        let origin = project.origin.as_ref();
        let origin = origin.map(|name| library::one_line(muted(name.clone())).flex_1());
        let current = stage.current == project.path;
        column()
            .gap(px(1.))
            .child(
                row()
                    .h(px(20.))
                    .gap(px(8.))
                    .text_size(px(14.))
                    .child(title)
                    .child(row().flex_1().min_w_0().children(origin))
                    .when(current, |s| s.child(muted("Current").flex_none())),
            )
            .when(marked, |s| {
                let (above, end) = if opening {
                    (String::new(), "Opening".into())
                } else {
                    names::halves(&names::full(place, user_folder().as_deref()))
                };
                let end = library::one_line(muted(end)).flex_none().max_w_full();
                s.child(
                    row()
                        .h(px(18.))
                        .child(library::one_line(muted(above)).min_w_0())
                        .child(end),
                )
            })
    }

    fn cover(&self, at: usize, bounds: Bounds<Pixels>, cx: &Context<Self>) -> Div {
        let path = self.projects[self.shown[at]].path.clone();
        let own = path.clone();
        let area = div()
            .id(("project", at))
            .size_full()
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                let moved = std::mem::replace(&mut this.pointer, e.position) != e.position;
                if moved && this.marked.as_ref() != Some(&path) && this.dim.end() == 0. {
                    this.mark(at);
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if this.dim.end() == 0. {
                        this.mark(at);
                        cx.emit(GalleryEvent::Menu(own.clone(), e.position));
                        cx.notify();
                    }
                }),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.dim.end() == 0. {
                    this.mark(at);
                    this.pick(cx);
                    cx.notify();
                }
            }));
        div()
            .absolute()
            .left(bounds.left())
            .top(bounds.top())
            .w(bounds.size.width)
            .h(bounds.size.height + px(CAPTION))
            .child(area)
    }

    fn wheel(&mut self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.pointer = e.position;
        let delta = f32::from(e.delta.pixel_delta(px(36.)).y);
        let span = if e.delta.precise() {
            Duration::ZERO
        } else {
            motion::span(SCROLL)
        };
        self.scroll(self.travel.end() - delta, span);
        if self.dim.end() == 0. {
            self.follow();
        }
        cx.notify();
    }

    fn keys(&self, gallery: Div, browsing: bool, cx: &Context<Self>) -> Div {
        use grid::Way;
        fn go<A: 'static>(
            cx: &Context<Gallery>,
            way: impl Fn(&Gallery) -> Way + 'static,
        ) -> impl Fn(&A, &mut Window, &mut App) + 'static {
            cx.listener(move |this, _, _, cx| {
                let way = way(this);
                this.go(way);
                cx.stop_propagation();
                cx.notify();
            })
        }
        if !browsing {
            return gallery;
        }
        let free = self.search.read(cx).value().is_empty();
        gallery
            .capture_action::<input::MoveUp>(go(cx, |_| Way::Up(1)))
            .capture_action::<input::MoveDown>(go(cx, |_| Way::Down(1)))
            .capture_action::<input::IndentInline>(go(cx, |_| Way::On))
            .capture_action::<input::OutdentInline>(go(cx, |_| Way::Back))
            .capture_action::<input::MovePageUp>(go(cx, |g| Way::Up(g.grid.page(g.room))))
            .capture_action::<input::MovePageDown>(go(cx, |g| Way::Down(g.grid.page(g.room))))
            .when(free, |s| {
                s.capture_action::<input::MoveLeft>(go(cx, |_| Way::Back))
                    .capture_action::<input::MoveRight>(go(cx, |_| Way::On))
                    .capture_action::<input::MoveHome>(go(cx, |_| Way::First))
                    .capture_action::<input::MoveEnd>(go(cx, |_| Way::Last))
            })
    }

    fn head(&self, stage: &Stage, aside: Div, cx: &Context<Self>) -> Div {
        row()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(HEAD))
            .px(px(SIDE))
            .justify_center()
            .child(self.field(stage.browsing, cx).w_full().max_w(px(SEARCH)))
            .child(
                row()
                    .absolute()
                    .right(px(ADD_INSET))
                    .top(px(ADD_INSET))
                    .h(px(ADD_SIZE))
                    .max_w(px(SIDE - ADD_INSET - 8.))
                    .child(aside),
            )
    }

    fn field(&self, live: bool, cx: &Context<Self>) -> Div {
        let query = self.search.read(cx).value();
        let empty = query.is_empty();
        let hint = row()
            .absolute()
            .inset_0()
            .text_color(rgb(0x92a3a6))
            .child("Search projects");
        let text = div().relative().flex_1().min_w_0();
        let text = text.when(empty, |s| s.child(hint)).map(|s| {
            if live {
                let input = Input::new(&self.search).appearance(false);
                s.child(input.pl_0().text_size(px(14.)))
            } else {
                s.child(row().h(px(34.)).truncate().child(query))
            }
        });
        let clear = row()
            .flex_none()
            .justify_center()
            .size(px(28.))
            .mr(px(3.))
            .rounded(px(5.))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(0x2b3c40)))
            .child(symbol("close.svg", px(10.), 0xa9babc))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::clear));
        row()
            .min_w_0()
            .h(px(36.))
            .pl(px(12.))
            .gap(px(9.))
            .rounded(px(6.))
            .bg(instruments::ramp(0x0d1517, 0x142326))
            .border_1()
            .border_color(rgb(0x4a6066))
            .text_size(px(14.))
            .child(symbol("search.svg", px(17.), 0xa9babc))
            .child(text)
            .when(!empty && live, |s| s.child(clear))
    }

    fn clear(&mut self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.search.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.searched(cx);
    }

    fn nothing(&self, cx: &Context<Self>) -> Div {
        let empty = self.query.is_empty();
        column()
            .absolute()
            .top(px(self.room * 0.3))
            .left_0()
            .right_0()
            .items_center()
            .gap(px(14.))
            .when(empty && self.bare(), |s| {
                let new = cx.listener(|_, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(GalleryEvent::New);
                });
                s.child(muted("No projects yet"))
                    .child(small("New project…", true).on_mouse_down(MouseButton::Left, new))
            })
            .when(!empty, |s| {
                s.child(
                    library::one_line(div())
                        .max_w(px(SEARCH))
                        .text_color(rgb(MUTED))
                        .child(format!("No project matches “{}”", self.query)),
                )
                .child(
                    small("Clear search", false)
                        .on_mouse_down(MouseButton::Left, cx.listener(Self::clear)),
                )
            })
    }
}

fn ring(bounds: Bounds<Pixels>) -> Div {
    let line = |inset: f32, width: f32, color: u32| {
        div()
            .absolute()
            .inset(px(inset))
            .rounded(px(RADIUS + FRAME - inset))
            .border(px(width))
            .border_color(rgb(color))
    };
    div()
        .absolute()
        .left(bounds.left() - px(FRAME))
        .top(bounds.top() - px(FRAME))
        .w(bounds.size.width + px(2. * FRAME))
        .h(bounds.size.height + px(2. * FRAME))
        .child(line(0., 4., blend(BG, FRAME_COLOR, 0.28)))
        .child(line(0.8, 2.4, FRAME_COLOR))
}

fn dots() -> impl IntoElement {
    canvas(
        |_, _, _| (),
        |bounds, _, window, _| {
            const APART: f32 = 14.;
            let inside = bounds.size.map(|v| f32::from(v) - APART);
            window.paint_layer(|window| {
                let mut y = APART;
                while y <= inside.height {
                    let mut x = APART;
                    while x <= inside.width {
                        let place = bounds.origin + pos(x, y);
                        let dot = Bounds::new(place, size(px(1.), px(1.)));
                        window.paint_quad(fill(dot, rgb(0x343a45)));
                        x += APART;
                    }
                    y += APART;
                }
            });
        },
    )
    .absolute()
    .inset_0()
}
