use super::{
    cover::Cover,
    palette::{CREAM, CREASE, MIST, PRESS, SAYING, SMALL_WORD, YELLOW},
    wall::{self, Escape, Shape, Wall, Way, arriving},
    *,
};
use crate::editor::{
    motion::{self, QUICK, Slide},
    project_preview::{contents, preview},
    projects::{self, Project},
    tabs,
    view::pictures::{Likeness, Pictures, likeness},
};
use gpui::{App, Focusable};
use gpui_component::input::InputEvent;

const HEAD: f32 = BAR + palette::TOP;
const CAPTION: f32 = 48.;
const UNDER: f32 = 10.;
const SPARE: f32 = 0.2;
const FIRST: Duration = Duration::from_millis(40);
const SHAPE: Shape = Shape {
    edge: 40.,
    gap: 28.,
    least: 340.,
    columns: 4,
    caption: CAPTION,
    rows: 24.,
};
pub(in crate::editor) enum GalleryEvent {
    Pick(PathBuf),
    Menu(PathBuf, Pos),
    Ground(Pos),
    Name(Pos),
    New,
    Open,
}

pub(in crate::editor::view) struct Stage {
    pub view: gpui::Size<Pixels>,
    pub now: Instant,
    pub live: bool,
    pub browsing: bool,
    pub renaming: bool,
    pub open: Vec<PathBuf>,
    pub opening: Option<PathBuf>,
    pub covered: bool,
    pub asks: bool,
    pub faces: Arc<Faces>,
}

pub(in crate::editor) struct Gallery {
    search: Entity<InputState>,
    query: String,
    projects: Vec<Project>,
    shown: Vec<usize>,
    marked: Option<PathBuf>,
    chosen: bool,
    wall: Wall,
    open: Slide,
    dim: Slide,
    pictures: Pictures<usize>,
    visit: usize,
    looking: Option<Task<()>>,
    looked: bool,
    pub(super) cover: Cover,
}

impl EventEmitter<GalleryEvent> for Gallery {}

fn load(project: &Path, faces: &Faces, room: (u32, u32)) -> Option<Likeness> {
    likeness(preview(project), || contents(project), faces, room, SPARE)
}

impl Gallery {
    pub(in crate::editor) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| line_input(window, cx));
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
            wall: Wall::new(SHAPE),
            open: rest,
            dim: rest,
            pictures: Pictures::default(),
            visit: 0,
            looking: None,
            looked: false,
            cover: Cover::default(),
        }
    }

    pub(in crate::editor::view) fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.query.clear();
        self.chosen = false;
        self.visit += 1;
        self.wall.scroll.rest(0.);
        self.open = Slide::rest(1.);
        self.arrange(false);
        self.look(cx);
    }

    pub(in crate::editor::view) fn rest(&mut self) {
        self.pictures = Pictures::default();
    }

    pub(in crate::editor::view) fn look_anew(&mut self, cx: &mut Context<Self>) {
        self.visit += 1;
        self.look(cx);
    }

    pub(in crate::editor::view) fn look(&mut self, cx: &mut Context<Self>) {
        let open = tabs::opened(cx).last().cloned();
        let found = cx.background_spawn(async move {
            projects::find(open.as_deref(), &crate::editor::project_root())
        });
        let wait = if self.looked { Duration::ZERO } else { FIRST };
        let found = match cx.foreground_executor().block_with_timeout(wait, found) {
            Ok(found) => return self.found(found, cx),
            Err(found) => found,
        };
        self.looking = Some(cx.spawn(async move |this, cx| {
            let found = found.await;
            let _ = this.update(cx, |this, cx| this.found(found, cx));
        }));
    }

    fn found(&mut self, found: Vec<Project>, cx: &mut Context<Self>) {
        self.looking = None;
        self.looked = true;
        if self.projects != found {
            self.projects = found;
            self.arrange(false);
        }
        cx.notify();
    }

    pub(in crate::editor::view) fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.search.focus_handle(cx), cx);
    }

    fn searched(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value().trim().to_owned();
        if self.query != query {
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
            0
        };
        self.marked = self.project(at).map(|project| project.path.clone());
        let wall = &mut self.wall;
        let start = if searched { 0. } else { wall.scroll.end() };
        let after = wall.grid.reveal(at, start, wall.room, self.shown.len());
        wall.scroll.rest(after);
        wall.marked = at;
    }

    fn mark(&mut self, at: usize) {
        let Some(path) = self.project(at).map(|project| project.path.clone()) else {
            return;
        };
        self.chosen = true;
        self.wall.marked = at;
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
            self.wall.grid.picture(at).origin + pos(24., HEAD + 24. - self.wall.scroll.end());
        Some((self.project(at)?.path.clone(), corner))
    }

    pub(in crate::editor::view) fn shares(&self, folder: &Path, project: &Path) -> bool {
        let mut paths = self.projects.iter().map(|other| &other.path);
        paths.any(|path| path != project && path.starts_with(folder))
    }

    pub(in crate::editor) fn bare(&self) -> bool {
        self.projects.is_empty() && self.looked
    }

    pub(in crate::editor::view) fn travel(&self, now: Instant) -> f32 {
        self.open.at(now)
    }

    pub(in crate::editor::view) fn advance(&mut self, stage: &Stage) -> bool {
        let now = stage.now;
        let open = f32::from(u8::from(stage.live));
        let span = if stage.covered { 0 } else { QUICK };
        self.open.go(open, motion::span(span), now);
        let dim = f32::from(u8::from(stage.opening.is_some()));
        self.dim.go(dim, motion::span(QUICK), now);
        if self.open.at(now) <= 0. && !stage.live {
            return false;
        }
        if self.wall.fit(pos(0., HEAD), stage.view) {
            self.arrange(false);
        }
        self.wall.turn(self.shown.len(), now);
        let arrives = self.shown.iter().any(|&at| {
            let known = self.pictures.get(&self.projects[at].path);
            known.is_some_and(|(_, since)| arriving(since, now))
        });
        let moves = arrives || self.wall.moving(now) || self.cover.moving(now);
        moves || self.open.moving(now) || self.dim.moving(now)
    }

    pub(in crate::editor::view) fn layer(
        &mut self,
        stage: &Stage,
        aside: Div,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let now = stage.now;
        let t = self.open.at(now);
        if t <= 0. {
            return None;
        }
        if self.bare() {
            let live = stage
                .live
                .then_some(stage.opening.is_none() && !stage.asks)?;
            return self.cover.layer(stage.view, now, live, window, cx);
        }
        let pixels = window.scale_factor();
        let offset = self.wall.scroll.at(now);
        let whole = |v: f32| (v * pixels).round() / pixels;
        let count = self.shown.len();
        let near = self.wall.near(count, now);
        self.order(near.clone(), pixels, &stage.faces, cx);

        let dim = self.dim.at(now);
        let mut wall = vec![];
        let shift = pos(0., -whole(offset));
        for at in near {
            let bounds = self.wall.grid.picture(at) + shift;
            let project = self.project(at).expect("a picture on the wall");
            let opening = stage.opening.as_ref() == Some(&project.path);
            let faint = if opening { 1. } else { 1. - 0.65 * dim };
            let print = wall::print(
                self.pictures.get(&project.path),
                bounds,
                1. / pixels,
                || paper::scrap().into_any_element(),
                now,
            );
            wall.push(print.opacity(faint));
            let caption = self.caption(project, stage);
            wall.push(
                caption
                    .absolute()
                    .left(bounds.left())
                    .top(bounds.bottom() + px(UNDER))
                    .w(bounds.size.width)
                    .opacity(faint),
            );
            if stage.live {
                wall.push(self.cover(at, bounds, cx));
            }
        }
        let bar = self.wall.bar(count).filter(|_| stage.live);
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
            .children(bar);
        let gallery = div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .opacity(t)
            .child(paper::plain())
            .child(wall)
            .child(self.head(stage, aside, cx));
        if !stage.live {
            return Some(gallery);
        }
        let gallery = gallery
            .occlude()
            .on_scroll(cx.listener(Self::wheel))
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.prevent_default();
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, _, cx| {
                    if this.dim.end() == 0. {
                        cx.emit(GalleryEvent::Ground(e.position));
                    }
                }),
            );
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

    fn caption(&self, project: &Project, stage: &Stage) -> Div {
        let marked = self.marked.as_ref() == Some(&project.path);
        let opening = stage.opening.as_ref() == Some(&project.path);
        let usual = project.path.file_name() == Some("workspace.json".as_ref());
        let place = if usual {
            project.path.parent().unwrap_or(&project.path)
        } else {
            &project.path
        };
        let side = |text: &str| {
            let text = one_line(div()).child(text.to_owned());
            text.text_size(px(SMALL_WORD)).text_color(rgb(MIST))
        };
        let title = bold(project.title.clone(), SAYING).flex_none();
        let title = one_line(title).max_w_full().text_color(rgb(CREAM));
        let origin = project.origin.as_ref().map(|name| side(name).flex_1());
        let open = stage.open.contains(&project.path);
        column()
            .child(
                row()
                    .h(px(20.))
                    .gap(px(8.))
                    .child(title)
                    .child(row().flex_1().min_w_0().children(origin))
                    .when(open, |s| s.child(side("Open").flex_none())),
            )
            .when(marked && !stage.renaming, |s| {
                let (above, end) = if opening {
                    (String::new(), "Opening".into())
                } else {
                    names::halves(&names::full(place, user_folder().as_deref()))
                };
                s.child(
                    row()
                        .h(px(18.))
                        .child(side(&above))
                        .child(side(&end).flex_none().max_w_full()),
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
        let (first, last) = self.wall.grid.edges();
        let search = kit::search(
            &self.search,
            "Search projects",
            stage.browsing,
            Self::clear,
            cx,
        );
        let search = search.flex_none().w(px(self.wall.grid.width));
        top_row(cx)
            .pl(first)
            .pr(stage.view.width - last)
            .child(search)
            .child(div().flex_1())
            .child(aside)
    }

    pub(super) fn escape(&self, held: bool, cx: &gpui::App) -> Escape {
        Escape::of(&self.search, held, cx)
    }

    pub(super) fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        self.searched(cx);
    }

    fn nothing(&self, cx: &Context<Self>) -> Div {
        let room = wall::nothing(self.wall.room);
        if self.query.is_empty() {
            return room;
        }
        let text = one_line(div()).max_w(px(SEARCH));
        let text = text.child(format!("No project matches “{}”", self.query));
        let clear = button("Clear search", YELLOW, cx, Self::clear);
        room.child(text.text_color(rgb(CREAM))).child(clear)
    }

    pub(super) fn new_face(&self) -> u32 {
        if self.shown.is_empty() {
            CREASE
        } else {
            YELLOW
        }
    }

    pub(in crate::editor::view) fn name_place(&self, project: &Path) -> Option<Bounds<Pixels>> {
        let picture = self.wall.grid.picture(self.place(project)?);
        let top = HEAD - self.wall.scroll.end() + UNDER - 4.;
        let place = picture.bottom_left() + pos(-8., top);
        Some(Bounds::new(
            place,
            size(picture.size.width + px(16.), px(PRESS)),
        ))
    }

    pub(in crate::editor::view) fn renamed(&mut self, former: &Path, project: &Path) {
        let mut projects = self.projects.iter_mut();
        if let Some(own) = projects.find(|own| own.path == former) {
            own.path = project.to_owned();
            own.title = projects::title(project);
        }
        self.keep_mark(project.to_owned());
        self.arrange(false);
    }
}
