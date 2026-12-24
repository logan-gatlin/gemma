use super::{
    wall::{self, Shape, Wall, Way, arriving, dots},
    *,
};
use crate::editor::{
    motion::{self, Slide},
    project_preview::{contents, preview},
    projects::{self, Project},
    view::{
        library::fade,
        pictures::{Likeness, Pictures, likeness},
    },
};
use gpui::{App, Focusable};
use gpui_component::input::InputEvent;
use std::collections::HashMap;

const CAPTION: f32 = 48.;
const SHAPE: Shape = Shape {
    edge: 40.,
    gap: 28.,
    least: 340.,
    columns: 4,
    caption: CAPTION,
    rows: 24.,
};
const QUIET: u32 = 0xc3cad6;

const OPEN: u64 = 260;
const SHUT: u64 = 240;
const SHUFFLE: u64 = 240;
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
    wall: Wall,
    open: Slide,
    dim: Slide,
    shuffle: Option<Shuffle>,
    pictures: Pictures<usize>,
    visit: usize,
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
            wall: Wall::new(SHAPE),
            open: rest,
            dim: rest,
            shuffle: None,
            pictures: Pictures::default(),
            visit: 0,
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
        self.wall.travel = Slide::rest(0.);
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
            (path, (place - pos(0., self.wall.travel.at(now)), opacity))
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
        let wall = &mut self.wall;
        let before = wall.travel.at(Instant::now());
        let start = if searched { 0. } else { wall.travel.end() };
        let after = wall.grid.reveal(at, start, wall.room, self.shown.len());
        wall.travel = Slide::rest(after);
        let goal = wall.grid.picture(at).origin;
        let (now, span) = (Instant::now(), motion::span(SHUFFLE));
        if self.shuffle.is_some() {
            let [x, y] = wall.frame.map(|slide| slide.at(now));
            wall.frame = [
                Slide::new(x, goal.x.into(), span, now),
                Slide::new(y + after - before, goal.y.into(), span, now),
            ];
        } else {
            wall.place(at);
        }
    }

    fn trace(&self, at: usize, now: Instant) -> (Pos, f32) {
        let goal = self.wall.grid.picture(at).origin;
        let Some(shuffle) = &self.shuffle else {
            return (goal, 1.);
        };
        let project = self.project(at).expect("a picture on the wall");
        match shuffle.from.get(&project.path) {
            Some((from, opacity)) => {
                let t = shuffle.slide.at(now);
                let from = *from + pos(0., self.wall.travel.at(now));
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
        self.wall.mark(at);
        self.marked = Some(path);
    }

    fn go(&mut self, way: Way, _: &mut Context<Self>) {
        let (wall, count) = (&self.wall, self.shown.len());
        let at = wall.grid.step(self.at(), way, wall.room, count);
        self.mark(at);
        self.wall.show(at, count);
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
        let corner =
            self.wall.grid.picture(at).origin + pos(24., HEAD + 24. - self.wall.travel.end());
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
        if self.wall.fit(pos(0., HEAD), stage.view) {
            self.shuffle = None;
            self.arrange(false);
        }
        self.wall.turn(self.shown.len(), now);
        let over = |shuffle: &Shuffle| !shuffle.slide.moving(now);
        if self.shuffle.as_ref().is_some_and(over) {
            self.shuffle = None;
        }
        let arrives = self.shown.iter().any(|&at| {
            let known = self.pictures.get(&self.projects[at].path);
            known.is_some_and(|(_, since)| arriving(since, now))
        });
        let shuffles = arrives || self.shuffle.is_some() || self.wall.moving(now);
        shuffles || self.open.moving(now) || self.dim.moving(now)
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
        let offset = self.wall.travel.at(now);
        let whole = |v: f32| (v * pixels).round() / pixels;
        let count = self.shown.len();
        let near = self.wall.near(count, now);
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
                    let place = Bounds::new(*place, self.wall.grid.picture(0).size);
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
            let bounds = Bounds::new(place + shift, self.wall.grid.picture(at).size);
            if bounds.top() > px(self.wall.room) || bounds.bottom() + px(CAPTION) < px(0.) {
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
        let bar = self.wall.bar(count).filter(|_| stage.live);
        let shade = |strength: f32| ((strength / 24.).clamp(0., 1.) * 255.) as u32;
        let wall = div()
            .absolute()
            .top(px(HEAD))
            .left_0()
            .right_0()
            .bottom_0()
            .overflow_hidden()
            .children(wall)
            .when(count > 0, |s| s.child(self.wall.ring(pixels, now)))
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
            .children(bar);
        let sheet = div()
            .absolute()
            .inset_0()
            .opacity(t)
            .bg(rgb(BG))
            .child(wall)
            .child(self.head(stage, aside, cx));
        let hero = hero.map(|at| {
            let rest = self.wall.grid.picture(at) + pos(0., HEAD - whole(offset));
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
        let free = self.search.read(cx).value().is_empty();
        Some(if stage.browsing {
            wall::keys(gallery, free, Self::go, cx)
        } else {
            gallery
        })
    }

    fn order(
        &mut self,
        near: std::ops::Range<usize>,
        pixels: f32,
        faces: &Arc<Faces>,
        cx: &mut Context<Self>,
    ) {
        let ahead = near.end..(near.end + self.wall.grid.columns).min(self.shown.len());
        let marked = self.at();
        let mut wanted: Vec<_> = near.chain(ahead).collect();
        wanted.sort_by_key(|&at| at != marked);
        let paths = wanted.iter().filter_map(|&at| self.project(at));
        let paths: Vec<_> = paths
            .map(|project| (project.path.clone(), self.visit))
            .collect();
        let room = self.wall.extent(pixels);
        let pictures = &mut self.pictures;
        pictures.develop(&paths, room, faces, load, Self::arrived, cx);
    }

    fn arrived<'a>(this: &'a mut Self, cx: &mut Context<Self>) -> &'a mut Pictures<usize> {
        cx.notify();
        &mut this.pictures
    }

    fn print(&self, path: &Path, bounds: Bounds<Pixels>, pixels: f32, now: Instant) -> Div {
        let scale = bounds.size.width / px(self.wall.grid.width) / pixels;
        wall::print(self.pictures.get(path), bounds, scale, dots, now)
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
                let moved = std::mem::replace(&mut this.wall.pointer, e.position) != e.position;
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
        let count = self.shown.len();
        self.wall.wheel(e, count);
        if self.dim.end() == 0.
            && let Some(at) = self.wall.under(count)
        {
            self.mark(at);
        }
        cx.notify();
    }

    fn head(&self, stage: &Stage, aside: Div, cx: &Context<Self>) -> Div {
        let (search, clear) = (Some("search.svg"), Some(Self::clear as _));
        row()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(HEAD))
            .px(px(SIDE))
            .justify_center()
            .child(
                wall::field(
                    &self.search,
                    search,
                    "Search projects",
                    stage.browsing,
                    clear,
                    cx,
                )
                .w_full()
                .max_w(px(SEARCH))
                .when(self.bare(), |s| s.opacity(0.)),
            )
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

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.searched(cx);
    }

    fn nothing(&self, cx: &Context<Self>) -> Div {
        let empty = self.query.is_empty();
        let clear = cx.listener(|this, _: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            this.clear(window, cx);
        });
        wall::nothing(self.wall.room)
            .when(empty && self.bare(), |s| s.child(muted("No projects yet")))
            .when(!empty, |s| {
                s.child(
                    library::one_line(div())
                        .max_w(px(SEARCH))
                        .text_color(rgb(MUTED))
                        .child(format!("No project matches “{}”", self.query)),
                )
                .child(small("Clear search", false).on_mouse_down(MouseButton::Left, clear))
            })
    }
}
