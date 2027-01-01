use super::{
    BAR, Editor, Pos,
    disk::{self, Occupied, SILENT},
    finger::Finger,
    glove, hand, middle, motion, pos,
    projects::{self, home, tints},
    sources::Paths,
    stash::Refusal,
    view::{
        AskWriting, AskedTab, Command, Dials, Faces, Gallery, Gap, Heeded,
        colors::CREAM,
        ear::Ear,
        files::{Fold, Scene},
        frame::{on_rim, rims},
        offer::{Offer, Restart},
        peek::Peek,
        pictures::Picture,
        plot::Cover,
        sketch,
    },
    ways::{self, Fit, Pose, Stage, Stood, Ways},
    worker::Hushed,
};
use crate::{
    habits, release,
    settings::{self, keys},
};
use gpui::{
    AnyElement, App, AsyncWindowContext, Bounds, Context, Entity, EntityId, EventEmitter,
    FocusHandle, Global, IntoElement, KeyDownEvent, Keystroke, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Render, ScrollEvent, Task, WeakEntity, Window, canvas,
    div, prelude::*, px, rgb,
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Deed {
    Rename,
    SaveAs,
    Export,
}

pub(super) enum TabEvent {
    Watch(crate::peers::Key),
    Does(usize, Deed, Pos),
    Names,
    Chat,
    About(Pos),
    Version,
    Connect,
    Settings,
    Asks(Command),
    Goes(projects::Target),
    Preview(PathBuf, Picture),
    Stays,
    Exports(projects::Target),
    Fails(String),
    Renames(projects::Target, String, EntityId),
    Renamed(Result<PathBuf, Refusal>, EntityId),
    Calls,
    Back,
    Gone,
}

impl EventEmitter<TabEvent> for Editor {}

#[derive(Default, PartialEq)]
struct Opened(Arc<Occupied>, Vec<Option<WeakEntity<Editor>>>);

impl Global for Opened {}

struct Head(f32);

impl Global for Head {}

pub(super) fn head(cx: &App) -> f32 {
    cx.try_global::<Head>().map_or(0., |head| head.0)
}

pub(super) fn set_head(head: f32, cx: &mut App) {
    cx.set_global(Head(head));
}

pub(super) fn opened(cx: &App) -> &[PathBuf] {
    cx.try_global::<Opened>()
        .map_or(&[], |opened| &opened.0.open)
}

pub(super) fn is_open(path: &Path, cx: &App) -> bool {
    opened(cx).iter().any(|open| open == path)
}

fn has_goods(editor: Option<&Entity<Editor>>, cx: &App) -> bool {
    editor.is_none_or(|editor| {
        let editor = editor.read(cx);
        editor.starting() || editor.ships(cx)
    })
}

pub(super) fn may_rename(project: &Path, cx: &App) -> bool {
    let alone = |own: PathBuf| {
        let mut others = opened(cx).iter().filter(|open| *open != project);
        !others.any(|open| open.starts_with(&own))
    };
    home::own(project).is_some_and(alone)
}

pub(super) struct Tab {
    pub id: usize,
    pub path: PathBuf,
    pub calls: bool,
    pub watch: bool,
    pub(super) editor: Option<Entity<Editor>>,
    held: Option<EntityId>,
    origin: Option<usize>,
    moves: bool,
    due: Option<(projects::Target, String, EntityId)>,
}

impl Tab {
    pub fn of(&self, editor: EntityId) -> bool {
        let own = self.editor.as_ref().map(Entity::entity_id);
        own.or(self.held) == Some(editor)
    }

    pub fn desk(&self, id: EntityId) -> Option<&Entity<Editor>> {
        self.editor
            .as_ref()
            .filter(|editor| editor.entity_id() == id)
    }
}

pub(super) struct Parting {
    pub tab: Tab,
    at: usize,
    hushed: Hushed,
    _late: Task<()>,
}

pub(super) struct Pull {
    id: usize,
    press: Pixels,
    at: Pixels,
    from: f32,
    began: bool,
    held: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Aim {
    Close,
    Again(EntityId),
    Quit,
}

#[derive(Clone, PartialEq)]
enum Goal {
    Tab(usize),
    File(PathBuf),
}

struct Wanted {
    goal: Goal,
    deed: Option<(Deed, Pos)>,
}

pub struct Tabs {
    pub(super) home: Option<Entity<Editor>>,
    spare: Option<Entity<Editor>>,
    pub(super) open: Vec<Tab>,
    pub(super) ghosts: Vec<Tab>,
    pub(super) parting: Vec<Parting>,
    pub(super) front: Entity<Editor>,
    focus: FocusHandle,
    pub(super) ways: Ways,
    last: Option<Entity<Editor>>,
    coming: Option<usize>,
    leaving: Option<usize>,
    finding: Task<()>,
    aim: Aim,
    wanted: Option<Wanted>,
    over: Option<(usize, Task<()>)>,
    pull: Option<Pull>,
    pub(super) cut: Gap,
    pub(super) end: Gap,
    pub(super) rolled: f32,
    pub(super) swift: bool,
    pub(super) shown: [Option<usize>; 2],
    settled: bool,
    pub(super) pointed: bool,
    pub(super) under: Option<(usize, bool)>,
    pub(super) peek: Peek,
    pub(super) faces: Arc<Faces>,
    count: usize,
    kept: Option<projects::Bar>,
    pub(super) offer: Entity<Offer>,
    renews: bool,
    slow: Option<Task<()>>,
    pub(super) finger: Finger,
    moving: Vec<PathBuf>,
    waits: Option<Task<()>>,
    pub(super) hand: hand::Hand,
    pub(crate) snapshot: Option<crate::mcp::Snapshot>,
    pub(super) dials: Option<Entity<Dials>>,
    framed: Task<()>,
    pub(super) heeded: Heeded,
    pub(super) seeks: Option<gpui::Subscription>,
}

const SLACK: Pixels = px(4.);
const LEAST: [f32; 2] = [720., 500.];
const LINGER: Duration = Duration::from_millis(500);
const SECOND: Duration = Duration::from_secs(1);
const CALM: usize = 10;
const STUCK: usize = 30;
const HURRY: Duration = Duration::from_secs(3);
const LOOK: Duration = Duration::from_millis(100);
const SLOW: Duration = Duration::from_secs(5);
const LATE: Duration = Duration::from_secs(30);

fn magnified(window: &Window) -> f32 {
    let wanted = settings::interface_scale() as f32 / 100.;
    let whole = window.viewport_size().map(f32::from);
    let fits = (whole.width / LEAST[0]).min(whole.height / LEAST[1]);
    let fits = (fits * window.magnification() * 20.).floor() / 20.;
    wanted.min(fits.max(1.))
}

enum Way {
    Home,
    Step(isize),
    At(usize),
    Settings,
}

impl Way {
    fn pressed(stroke: &Keystroke) -> Option<Self> {
        use keys::Tabs;
        match keys::tabs(stroke)? {
            Tabs::Start => Some(Self::Home),
            Tabs::Next => Some(Self::Step(1)),
            Tabs::Previous => Some(Self::Step(-1)),
            Tabs::At => stroke.key.parse().ok().map(Self::At),
            Tabs::Settings => Some(Self::Settings),
            Tabs::New | Tabs::Open | Tabs::Save | Tabs::SaveAs | Tabs::Close => None,
        }
    }
}

impl Tabs {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::serve_profile(window, cx);
        Self::serve_touch(window, cx);
        motion::ask(cx);
        super::view::paper::prepare();
        window.set_magnification(magnified(window), cx);
        let tabs = cx.weak_entity();
        glove::put_on(tabs.clone(), cx);
        window.on_window_should_close(cx, move |window, cx| {
            habits::keep_frame(window, cx);
            let asked = tabs.update(cx, |tabs, cx| tabs.asked_to_quit(window, cx));
            asked.unwrap_or(true)
        });
        cx.observe_window_bounds(window, |this, window, cx| {
            this.framed = cx.spawn_in(window, async |_, cx| {
                cx.background_executor().timer(SECOND).await;
                let _ = cx.update(|window, cx| habits::keep_frame(window, cx));
            });
        })
        .detach();
        let asked = disk::read(cx.background_executor(), || {
            tints::recall();
            (!release::resumes())
                .then(Paths::asked_for)
                .flatten()
                .map(|(_, file)| file)
        });
        let left = disk::read(cx.background_executor(), || {
            tints::recall();
            projects::Bar::last()
        });
        let front = cx.new(|cx| Editor::home(window, cx));
        let offer = cx.new(Offer::new);
        cx.subscribe_in(&offer, window, |this, _, _: &Restart, window, cx| {
            this.aim_at(Aim::Quit, cx);
            this.renews = true;
            if this.may_quit(window, cx) {
                this.leave(window);
            }
        })
        .detach();
        if let Some(rung) = release::rung() {
            cx.spawn_in(window, async move |this, cx| {
                if rung.await.is_ok() {
                    let _ = this.update_in(cx, Self::quit);
                    let asked = Instant::now();
                    while asked.elapsed() < HURRY
                        || asked.elapsed() < LATE
                            && this.read_with(cx, Self::holds).unwrap_or_default()
                    {
                        cx.background_executor().timer(LOOK).await;
                    }
                    let _ = cx.update(|_, cx| cx.quit());
                }
            })
            .detach();
        }
        let mut tabs = Self {
            home: Some(front.clone()),
            spare: None,
            open: vec![],
            ghosts: vec![],
            parting: vec![],
            front: front.clone(),
            focus: cx.focus_handle(),
            ways: Ways::new(&front, cx),
            last: None,
            coming: None,
            leaving: None,
            finding: Task::ready(()),
            aim: Aim::Close,
            wanted: None,
            over: None,
            pull: None,
            cut: Gap::default(),
            end: Gap::default(),
            rolled: 0.,
            swift: false,
            shown: [None; 2],
            settled: false,
            pointed: false,
            under: None,
            peek: Peek::default(),
            faces: Arc::default(),
            count: 0,
            kept: None,
            offer,
            renews: false,
            slow: None,
            finger: Finger::default(),
            moving: vec![],
            waits: None,
            hand: hand::Hand::default(),
            snapshot: None,
            dials: None,
            framed: Task::ready(()),
            heeded: Heeded::default(),
            seeks: None,
        };
        Self::hear(&front, window, cx);
        front.update(cx, |front, cx| front.come_back(true, window, cx));
        tabs.prepare(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let mut asked = asked.await.flatten();
            let _ = this.update_in(cx, |this, window, cx| {
                if this.untouched(cx)
                    && let Some(path) = asked.take()
                {
                    this.add(path);
                    this.show_at(0, window, cx);
                }
            });
            let Some(saved) = left.await else { return };
            let mut history = saved.clone();
            let stays = asked.is_none()
                && !release::resumes()
                && settings::on_startup() == settings::Startup::Page;
            if let Some(path) = asked {
                history.front = Some(path.clone());
                history.open.insert(0, path);
            }
            let left =
                disk::with_tabs(cx.background_executor(), move |live| live.restore(history)).await;
            let _ = this.update_in(cx, |this, window, cx| {
                let restore = this.untouched(cx);
                let left = left.unwrap_or_else(|| projects::Bar {
                    waiting: saved.open.iter().chain(&saved.waiting).cloned().collect(),
                    ..Default::default()
                });
                this.kept = Some(saved);
                if let Some(gallery) = this.gallery(cx)
                    && !left.waiting.is_empty()
                {
                    gallery.update(cx, |gallery, cx| gallery.wait_for(left.waiting, cx));
                }
                for path in left.open {
                    this.add(path);
                }
                if restore
                    && !stays
                    && let Some(path) = left.front
                {
                    this.go_in(path, None, window, cx);
                }
                this.tell(cx);
                cx.notify();
            });
        })
        .detach();
        #[cfg(target_os = "linux")]
        tabs.feel(window, cx);
        Self::watch_input(window, cx);
        cx.on_app_quit(|_, _| {
            super::hand::chat::finish();
            async {}
        })
        .detach();
        crate::mcp::open(&tabs.hand.doors, window, cx);
        cx.spawn(async move |this, cx| {
            let (mut calm, mut bad) = (0, 0);
            while calm < CALM {
                cx.background_executor().timer(SECOND).await;
                let runs = this.read_with(cx, |this, cx| this.runs(cx)).ok()?;
                calm = if runs == Some(true) { calm + 1 } else { 0 };
                let doubted = bad >= STUCK;
                bad += match runs {
                    Some(true) => 0,
                    Some(false) => STUCK / 3,
                    None => 1,
                };
                if !doubted && bad >= STUCK {
                    release::judged(false);
                }
            }
            release::judged(true);
            Some(())
        })
        .detach();
        tabs
    }

    fn runs(&self, cx: &App) -> Option<bool> {
        let front = (!self.at_home()).then_some(&self.front);
        let mut engines = [self.spare.as_ref(), front].into_iter().flatten();
        if engines.clone().any(|engine| engine.read(cx).stopped()) {
            return Some(false);
        }
        let ready = self.kept.is_some() && self.spare.is_some();
        (ready && engines.all(|engine| !engine.read(cx).starting())).then_some(true)
    }

    pub fn ready(&self, cx: &App) -> bool {
        self.kept.is_some() && self.runs(cx).is_some()
    }

    fn untouched(&self, cx: &App) -> bool {
        let bar = self.front.read(cx).file_bar.read(cx);
        self.count == 0
            && self.moving.is_empty()
            && !bar.busy()
            && !bar.choosing()
            && self.at_home()
    }

    fn add(&mut self, path: PathBuf) {
        self.count += 1;
        self.open.push(Tab {
            id: self.count,
            path,
            calls: false,
            watch: false,
            editor: None,
            held: None,
            origin: None,
            moves: false,
            due: None,
        });
    }

    pub(super) fn on_paper(&self, tab: &Tab) -> bool {
        tab.editor.as_ref() == Some(self.paper())
    }

    pub(super) fn shows(&self, tab: &Tab) -> bool {
        tab.editor.as_ref() == Some(&self.front)
    }

    pub(super) fn paper(&self) -> &Entity<Editor> {
        if self.ways.stage() == Stage::Sheet
            && let Some(project) = self.ways.project()
        {
            return project;
        }
        &self.front
    }

    pub(super) fn at_home(&self) -> bool {
        self.home.as_ref() == Some(&self.front)
    }

    fn hear(editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        cx.subscribe_in(
            editor,
            window,
            |this, editor, event, window, cx| match event {
                TabEvent::Watch(key) => {
                    if this.hand.holder.is_some() {
                        return;
                    }
                    let folder = match super::watch::Visit::folder() {
                        Ok(folder) => folder,
                        Err(message) => {
                            editor.update(cx, |e, cx| {
                                e.refuse(message);
                                cx.notify()
                            });
                            return;
                        }
                    };
                    this.add(folder.path().join("workspace.json"));
                    let other = cx.new(|cx| Editor::watching(*key, folder, window, cx));
                    let tab = this.open.last_mut().unwrap();
                    tab.watch = true;
                    tab.editor = Some(other.clone());
                    Self::hear(&other, window, cx);
                    this.show(&other, window, cx);
                }
                TabEvent::Does(id, deed, at) => this.does(*id, *deed, *at, window, cx),
                TabEvent::Chat => this.toggle_chat(None, cx),
                TabEvent::Settings => this.toggle_settings(window, cx),
                TabEvent::Names => {
                    let front = this.open.iter().find(|tab| this.shows(tab));
                    if let Some(id) = front.map(|tab| tab.id) {
                        this.rename_tab(id, window, cx);
                    }
                }
                TabEvent::About(at) => this.ask_about(*at, window, cx),
                TabEvent::Version => this.offer.update(cx, |offer, cx| {
                    offer.show_version(window.mouse_position(), cx)
                }),
                TabEvent::Connect => this.offer.update(cx, |offer, cx| {
                    offer.show_connect(window.mouse_position(), cx)
                }),
                TabEvent::Asks(command) => this.obey(editor, *command, window, cx),
                TabEvent::Stays => this.stop_finding(window, cx),
                TabEvent::Goes(project) => this.go_to(project.clone(), None, window, cx),
                TabEvent::Preview(path, picture) => {
                    if let Some(gallery) = this.gallery(cx) {
                        gallery.update(cx, |gallery, cx| {
                            gallery.preview(path, picture, &this.faces);
                            cx.notify();
                        });
                    }
                }
                TabEvent::Exports(path) => {
                    let deed = Some((Deed::Export, middle(window)));
                    this.go_to(path.clone(), deed, window, cx);
                }
                TabEvent::Fails(text) => this.give_up(editor, text.clone(), window, cx),
                TabEvent::Renames(path, name, field) => {
                    let (name, field) = (name.clone(), *field);
                    let chosen = path.clone();
                    let find = this.find(
                        path.clone(),
                        window,
                        cx,
                        move |this, path, window, cx| match path {
                            Ok(path) if path == chosen.path => {
                                this.rename(chosen, name, field, window, cx)
                            }
                            Ok(_) => this.renamed(
                                Err(Refusal::Other(
                                    "This project is open under another name.".into(),
                                )),
                                field,
                                window,
                                cx,
                            ),
                            Err(error) => {
                                this.renamed(Err(Refusal::Other(error)), field, window, cx)
                            }
                        },
                    );
                    find.detach();
                }
                TabEvent::Renamed(result, field) => {
                    this.renamed(result.clone(), *field, window, cx);
                }
                TabEvent::Calls => {
                    this.call_back(editor, cx);
                    if this.stands(editor) {
                        this.show(editor, window, cx);
                    }
                }
                TabEvent::Back => this.go_back(window, cx),
                TabEvent::Gone if this.parts(editor).is_some() => this.part(editor, window, cx),
                TabEvent::Gone if this.aim == Aim::Quit => {
                    if this.may_quit(window, cx) {
                        this.leave(window);
                    }
                }
                TabEvent::Gone => this.go_on(editor, window, cx),
            },
        )
        .detach();
        cx.observe_in(editor, window, Self::settle).detach();
    }

    fn settle(&mut self, editor: Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        if editor.read(cx).visit.is_some() {
            cx.notify();
            return;
        }
        self.tell(cx);
        self.pay(window, cx);
        self.name_due(&editor, window, cx);
        let faces = editor.update(cx, |editor, _| editor.new_faces());
        if faces.is_some_and(|faces| self.faces.learn(&faces)) {
            self.show_faces(cx);
        }
        if self.wants(cx) {
            let ready = async move |this: WeakEntity<Self>, cx: &mut AsyncWindowContext| {
                cx.background_executor().timer(LINGER).await;
                while cx.update(|_, cx| ways::lead(cx)).unwrap_or_default() {
                    cx.background_executor().timer(ways::FRAME).await;
                }
                let _ = this.update_in(cx, |this, window, cx| {
                    this.waits = None;
                    if this.wants(cx) {
                        this.prepare(window, cx);
                    }
                });
            };
            self.waits.get_or_insert_with(|| cx.spawn_in(window, ready));
        }
    }

    fn wants(&self, cx: &App) -> bool {
        let mut editors = self.open.iter().filter_map(|tab| tab.editor.as_ref());
        let ready = editors.all(|editor| !editor.read(cx).starting());
        ready && (self.home.is_none() || self.spare.is_none())
    }

    fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.home(window, cx);
        if self.spare.is_none() {
            let spare = cx.new(|cx| Editor::warm(window, cx));
            let known = self.front.read(cx).measured();
            spare.update(cx, |spare, _| spare.know(known));
            Self::hear(&spare, window, cx);
            self.spare = Some(spare);
        }
    }

    fn show_faces(&self, cx: &mut Context<Self>) {
        if let Some(home) = &self.home {
            home.update(cx, |home, cx| {
                home.faces = self.faces.clone();
                cx.notify();
            });
        }
    }

    fn tell(&mut self, cx: &mut Context<Self>) {
        let (mut renamed, mut copied) = (vec![], vec![]);
        let gallery = self.gallery(cx);
        let mut waiting = gallery
            .as_ref()
            .map_or_else(Vec::new, |g| g.read(cx).waiting.clone());
        for tab in &mut self.open {
            let editor = tab.editor.as_ref().map(|editor| editor.read(cx));
            if let Some(path) = editor.and_then(Editor::file) {
                waiting.retain(|old| *old != tab.path && old != path);
                if tab.path != path {
                    let former = std::mem::replace(&mut tab.path, path.to_owned());
                    if editor.is_some_and(|editor| editor.worker.copied()) {
                        copied.push(tab.id);
                    } else {
                        renamed.push((former, path.to_owned()));
                    }
                }
            }
            let calls = editor.is_some_and(Editor::calls);
            if std::mem::replace(&mut tab.calls, calls) != calls {
                cx.notify();
            }
        }
        for (former, path) in renamed {
            self.path_renamed(&former, &path, cx);
        }
        self.chats_follow(&copied, cx);
        self.color(cx);
        let paths = |tabs: &[&Tab]| tabs.iter().map(|tab| tab.path.clone()).collect::<Vec<_>>();
        let files: Vec<_> = self.open.iter().filter(|tab| !tab.watch).collect();
        let here = self.parting.iter().map(|own| &own.tab);
        let here: Vec<_> = here.chain(files.iter().copied()).collect();
        let front = self.open.iter().find(|tab| self.shows(tab));
        let front = front.filter(|tab| !tab.watch).map(|tab| tab.path.clone());
        let editors = here.iter().map(|tab| tab.editor.as_ref());
        let editors = editors.map(|editor| editor.map(Entity::downgrade));
        let parting = self.parting.iter().map(|own| &own.tab);
        let writing = parting
            .chain(&self.open)
            .filter_map(|tab| tab.editor.as_ref()?.read(cx).file_bar.read(cx).writing())
            .collect();
        let snapshot = Occupied {
            open: paths(&here),
            moving: self.moving.clone(),
            writing,
        };
        let opened = Opened(Arc::new(snapshot), editors.collect());
        if cx.try_global::<Opened>() != Some(&opened) {
            let mut current = disk::tabs();
            if *current != opened.0 {
                *current = opened.0.clone();
            }
            drop(current);
            cx.set_global(opened);
            cx.notify();
        }
        if !copied.is_empty()
            && let Some(home) = &self.home
        {
            home.update(cx, |home, cx| home.look_for_projects(cx));
        }
        if let Some(gallery) = gallery
            && gallery.read(cx).waiting.len() != waiting.len()
        {
            gallery.update(cx, |gallery, cx| gallery.wait_for(waiting.clone(), cx));
        }
        let bar = projects::Bar {
            open: paths(&files),
            front,
            waiting,
        };
        if self.kept.is_some() && self.kept.as_ref() != Some(&bar) {
            self.kept = Some(bar.clone());
            bar.keep(false);
            cx.background_spawn(async { projects::Bar::settle() })
                .detach();
        }
    }

    fn color(&self, cx: &App) {
        let gallery = self.gallery(cx).map(|gallery| gallery.read(cx));
        let open: Vec<_> = self
            .open
            .iter()
            .filter(|tab| !tab.watch)
            .map(|tab| &*tab.path)
            .collect();
        let new = open.iter().copied();
        let new = new.filter(|path| gallery.is_none_or(|known| known.known(path).is_none()));
        if tints::give(&new.map(|path| [path; 2]).collect::<Vec<_>>(), &open) {
            cx.background_spawn(async { tints::keep() }).detach();
        }
    }

    fn path_renamed(&mut self, former: &Path, path: &Path, cx: &mut Context<Self>) {
        tints::follow(former, path);
        cx.background_spawn(async { tints::keep() }).detach();
        if let Some(gallery) = self.gallery(cx) {
            gallery.update(cx, |gallery, _| gallery.renamed(former, path));
        }
    }

    fn home(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Editor> {
        if let Some(home) = &self.home {
            return home.clone();
        }
        let home = cx.new(|cx| Editor::home(window, cx));
        Self::hear(&home, window, cx);
        self.home = Some(home.clone());
        self.show_faces(cx);
        home
    }

    fn find(
        &mut self,
        project: projects::Target,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Result<PathBuf, String>, &mut Window, &mut Context<Self>) + 'static,
    ) -> Task<()> {
        cx.spawn_in(window, async move |this, cx| {
            let own = disk::with_tabs(cx.background_executor(), move |snapshot| {
                project.check().map_err(|error| error.to_string())?;
                let path = project.path;
                snapshot
                    .find(&path, None, None, None)
                    .map(|found| found.unwrap_or(path))
            })
            .await
            .unwrap_or_else(|| Err(SILENT.into()));
            let _ = this.update_in(cx, |this, window, cx| then(this, own, window, cx));
        })
    }

    fn stop_finding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finding = Task::ready(());
        if let Some(home) = &self.home {
            let bar = home.read(cx).file_bar.clone();
            if bar.read(cx).opening() {
                bar.update(cx, |bar, cx| bar.answer(Ok(()), window, cx));
            }
        }
    }

    fn go_to(
        &mut self,
        path: projects::Target,
        deed: Option<(Deed, Pos)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chosen = path.path.clone();
        let go = move |this: &mut Self, path, window: &mut Window, cx: &mut Context<Self>| {
            this.stop_finding(window, cx);
            match path {
                Ok(path) => {
                    if chosen != path
                        && let Some(gallery) = this.gallery(cx)
                    {
                        gallery.update(cx, |gallery, cx| gallery.reached(&chosen, cx));
                    }
                    this.go_in(path, deed, window, cx);
                }
                Err(error) => this.front.update(cx, |editor, cx| {
                    editor.refuse_at(None, error);
                    cx.notify();
                }),
            }
        };
        self.finding = self.find(path, window, cx, go);
    }

    fn go_in(
        &mut self,
        path: PathBuf,
        deed: Option<(Deed, Pos)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.moving.contains(&path) {
            let goal = Goal::File(path);
            self.wanted = Some(Wanted { goal, deed });
            return;
        }
        let at = self.open.iter().position(|tab| tab.path == path);
        let at = at.or_else(|| self.recall(&path, window, cx));
        let at = at.unwrap_or_else(|| {
            self.add(path);
            self.coming = self.at_home().then_some(self.count);
            self.open.len() - 1
        });
        self.reach(at, deed, window, cx);
    }

    fn give_up(
        &mut self,
        editor: &Entity<Editor>,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.place(editor).filter(|at| self.lets_go(*at, cx)) else {
            return;
        };
        let home = self.home(window, cx);
        if self.front == *editor {
            self.show(&home, window, cx);
        }
        if let Some((_, _, field)) = self.open[at].due.take() {
            self.renamed(Err(Refusal::Other(text.clone())), field, window, cx);
        }
        self.remove(at);
        self.last.take_if(|last| last == editor);
        home.update(cx, |home, cx| {
            home.offer(text, vec![]);
            cx.notify();
        });
        self.tell(cx);
    }

    fn stands(&self, editor: &Entity<Editor>) -> bool {
        self.home.as_ref() == Some(editor) || self.place(editor).is_some()
    }

    pub(super) fn show(
        &mut self,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if *editor != self.front {
            self.stop_finding(window, cx);
        }
        self.wanted = None;
        if *editor == self.front {
            return;
        }
        if self.hand.changing_project().is_none() || editor.read(cx).visit.is_some() {
            self.take(window, cx);
        }
        let before = self.front.clone();
        before.update(cx, |before, cx| {
            before.aimed.listening = false;
            before.retire(window, cx);
        });
        let left = self.place(&before);
        let left = left.map(|at| (self.open[at].id, self.open[at].path.clone()));
        if left.is_some() {
            self.last = Some(before);
        }
        self.turn(editor, left, false, window, cx);
        self.tell(cx);
    }

    pub(super) fn gallery(&self, cx: &App) -> Option<Entity<Gallery>> {
        self.home.as_ref()?.read(cx).gallery.clone()
    }

    fn turn(
        &mut self,
        to: &Entity<Editor>,
        left: Option<(usize, PathBuf)>,
        swept: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = std::mem::replace(&mut self.front, to.clone());
        if let Some(seat) = self.hand.holder.and_then(|guest| self.hand.seat(guest)) {
            before.update(cx, |editor, _| {
                editor.aimed.clipboard = None;
                if let Some(host) = &editor.host {
                    host.control(None);
                }
            });
            to.update(cx, |editor, _| {
                editor.aimed.clipboard = Some(seat.clipboard.clone());
                if let Some(host) = &editor.host {
                    host.control(Some((seat.name.clone(), seat.color)));
                }
            });
        }
        let home = self.home(window, cx);
        if *to != home {
            self.stay(to, window, cx);
        }
        let anew = !self.ways.open();
        if to.read(cx).visit.is_none() {
            self.focus.focus(window, cx);
        }
        to.update(cx, |to, cx| to.come_back(anew, window, cx));
        self.load_chat(cx);
        self.bring_chat(cx);
        self.show_controls(cx);
        self.hand.queue.wake();
        self.resume(window, cx);
        self.fit(window, cx);
        if *to == home {
            self.fall(before, left, swept, window, cx);
        } else if before == home {
            self.rise(window, cx);
        } else {
            self.slide(left, window, cx);
        }
        window.refresh();
        cx.notify();
    }

    fn fit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Fit {
        let view = self.beside_chat(window, cx);
        let plan = self.gallery(cx).and_then(|gallery| {
            let faces = self.faces.clone();
            gallery.update(cx, |gallery, cx| {
                gallery.fit(view, &faces, window, cx);
                gallery.folders().map(|folders| folders.plan)
            })
        });
        self.ways.fit(window.viewport_size(), plan)
    }

    fn fall(
        &mut self,
        before: Entity<Editor>,
        left: Option<(usize, PathBuf)>,
        swept: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((gallery, (tab, path))) = self.gallery(cx).zip(left) else {
            return self.stand_still(window, cx);
        };
        if !self.ways.returns(tab) {
            if !swept {
                gallery.update(cx, |gallery, cx| {
                    gallery.show_all(window, cx);
                    gallery.raise(&path, cx);
                });
                self.fit(window, cx);
            }
            let Some(ground) = gallery.read(cx).ground() else {
                return self.stand_still(window, cx);
            };
            self.ways.settle_home(&ground, true);
            self.start_sheet(&before, tab, &path, swept, window, cx);
        }
        self.ways.go(true, cx);
    }

    pub(super) fn stand_still(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let front = (!self.at_home()).then_some(&self.front);
        self.ways.settle(front, cx);
        self.settled = false;
        self.arrive(window, cx);
    }

    fn start_sheet(
        &mut self,
        editor: &Entity<Editor>,
        tab: usize,
        path: &Path,
        swept: bool,
        window: &Window,
        cx: &App,
    ) {
        let Some(gallery) = self.gallery(cx).map(|gallery| gallery.read(cx)) else {
            return;
        };
        self.color(cx);
        let slot = self.open.iter().chain(&self.ghosts).find(|t| t.id == tab);
        let origin = slot.and_then(|t| t.origin);
        let folder = gallery.folder(path).filter(|_| !swept && origin.is_none());
        let fold = if let Some(folder) = folder {
            Fold::folder(folder)
        } else {
            let new = swept || home::unnamed(path, home::known().as_deref());
            Fold::stack(origin.unwrap_or(usize::from(new)))
        };
        self.ways.raise(tab, 1., Duration::ZERO);
        let dock = slot.and_then(|slot| {
            let seat = self.ways.seat(tab)?;
            let closes = Self::crossed(seat[1]).then_some(false);
            Some(self.flap(slot, seat, closes, window, cx))
        });
        self.ways.start(tab, editor, fold.docked(dock));
    }

    fn rise(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.place(&self.front);
        let Some(at) = at.filter(|_| self.gallery(cx).is_some()) else {
            return self.stand_still(window, cx);
        };
        let (tab, path) = (self.open[at].id, self.open[at].path.clone());
        if !self.ways.returns(tab) {
            self.sit(true, window, cx);
            if self.ways.browser {
                self.open[at].origin = Some(0);
                self.ways.browser = false;
                return self.stand_still(window, cx);
            }
            if self.coming == Some(tab) && home::unnamed(&path, home::known().as_deref()) {
                self.open[at].origin = Some(1);
            }
            self.start_sheet(&self.front.clone(), tab, &path, false, window, cx);
        }
        self.ways.go(false, cx);
    }

    fn slide(
        &mut self,
        left: Option<(usize, PathBuf)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.place(&self.front) else {
            return self.stand_still(window, cx);
        };
        self.sit(false, window, cx);
        let tab = self.open[at].id;
        let from = left.and_then(|(id, _)| self.ways.seat(id));
        let to = self.ways.seat(tab).unwrap_or_default();
        let side = if from.is_some_and(|from| to[0] < from[0]) {
            -1.
        } else {
            1.
        };
        let front = self.front.clone();
        self.ways.turn(&front, tab, side, cx);
    }

    fn sit(&mut self, at_once: bool, window: &Window, cx: &App) {
        let front = self.open.iter().find(|tab| self.shows(tab));
        let path = self.front.read(cx).renames_in_place();
        let named = self
            .open
            .iter()
            .find(|tab| Some(tab.path.as_path()) == path);
        let shown = [front.map(|tab| tab.id), named.map(|tab| tab.id)];
        let before = std::mem::replace(&mut self.shown, shown);
        for (tab, before) in shown.into_iter().zip(before) {
            if let Some(tab) = tab.filter(|_| tab != before) {
                self.reveal(tab, window, cx);
            }
        }
        let at_once = std::mem::take(&mut self.swift) && !self.ways.open() || at_once;
        let goals = self.goals(window, cx);
        let held = self.pull.as_ref().filter(|pull| pull.held && pull.began);
        let held = held.map(|pull| pull.id);
        for (tab, goal) in &goals {
            if held != Some(*tab) {
                self.ways.sit(*tab, *goal, at_once);
            }
        }
        let under = self.under.filter(|_| self.pull.is_none());
        let under = under.map(|(id, _)| id);
        for tab in &self.open {
            let (to, span) = match () {
                () if self.on_paper(tab) => (1., ways::SHORT),
                () if self.takes(tab.id) => (1., LINGER),
                () if under == Some(tab.id) => (0.45, Duration::from_millis(120)),
                () => (0., ways::SHORT),
            };
            self.ways.raise(tab.id, to, span);
        }
    }

    fn arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.coming = None;
        if self.at_home()
            && let Some(at) = self.last.as_ref().and_then(|editor| self.place(editor))
        {
            self.open[at].origin = None;
        }
        if let Some(tab) = self.leaving.take() {
            self.turn_away(tab, window, cx);
        }
        let front = self.open.iter().find(|tab| self.shows(tab));
        let Some((front, home)) = front.map(|tab| tab.path.clone()).zip(self.home.clone()) else {
            return;
        };
        home.update(cx, |home, cx| home.out_of_sight(window, cx));
        let shown = self.front.clone();
        shown.update(cx, |shown, cx| shown.pointer_back(window, cx));
        if let Some(gallery) = self.gallery(cx) {
            gallery.update(cx, |gallery, cx| gallery.raise(&front, cx));
        }
    }

    fn draw_sketches(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(home) = &self.home
            && !self.ways.moving()
            && sketch::wanted()
        {
            sketch::draw_some(home, window, cx);
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
    }

    fn step_ways(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Pose {
        if self.ways.stage() == Stage::Home {
            self.ways
                .browse(self.front.read(cx).file_bar.read(cx).filing(), cx);
        }
        self.ways.tick(Instant::now());
        let fit = self.fit(window, cx);
        if fit == Fit::Resized && self.ways.open() {
            self.stand_still(window, cx);
        } else if !self.ways.moving() && self.ways.end(cx) {
            self.arrive(window, cx);
        }
        let gallery = self.gallery(cx);
        if self.at_home() {
            if !self.ways.browsing()
                && self.ways.stage() == Stage::Home
                && let Some(gallery) = gallery.as_ref().map(|gallery| gallery.read(cx))
                && let Some(ground) = gallery.ground()
            {
                self.ways
                    .settle_home(&ground, fit != Fit::Same || !self.settled);
                self.settled = gallery.looked();
                let brings = self.front.read(cx).brings_project();
                self.ways.lift(gallery.risen().or(brings.then_some(0)));
            }
        } else {
            if !self.ways.moving() {
                self.tow(window, cx);
            }
            self.sit(fit == Fit::Resized, window, cx);
            if let Some(seat) = self.shown[1].and_then(|id| self.name_seat(id)) {
                self.front.update(cx, |front, cx| front.seat_name(seat, cx));
            }
            if !self.ways.moving() {
                self.point(window, cx);
            }
            if !ways::lead(cx) {
                self.front.update(cx, |front, cx| front.rouse(cx));
            }
        }
        let ways = &self.ways;
        let desks = ways.desks();
        self.ghosts.retain(|tab| {
            let stands = desks.iter().any(|desk| tab.of(desk.editor.entity_id()));
            stands || ways.seat(tab.id).is_some_and(|[_, wide]| wide > 0.5)
        });
        let known: HashSet<_> = self
            .open
            .iter()
            .chain(&self.ghosts)
            .map(|tab| tab.id)
            .collect();
        self.ways.clear(|tab| known.contains(&tab));
        if self.ways.stirs() {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        } else {
            self.pull.take_if(|pull| !pull.held);
        }
        let pose = self.ways.pose();
        let front = self.open.iter().find(|tab| self.on_paper(tab));
        let seat = front.and_then(|tab| self.ways.seat(tab.id));
        if let Some(gallery) = gallery {
            let stay = self.open.iter().filter(|tab| self.leaving != Some(tab.id));
            let open = stay.filter_map(|tab| {
                let known = gallery.read(cx).known(&tab.path)?;
                Some((known.path.clone(), tab.calls))
            });
            let open = open.collect();
            let scene = Scene {
                rests: pose.stage == Stage::Home && !self.ways.open(),
                fold: self.ways.fold.clone(),
                sheet: pose.sheet,
                stack: pose.stack,
                open,
            };
            gallery.update(cx, |gallery, _| gallery.stage(scene));
        }
        let seat = seat.map(|seat| Ear::seated(seat, 1.).bounds());
        self.cut.set(seat.unwrap_or_default());
        pose
    }

    pub(super) fn files(&self, cx: &App) -> bool {
        let home = self.home.as_ref().map(|home| home.read(cx));
        home.is_some_and(|home| home.file_bar.read(cx).choosing())
    }

    fn ear(cx: &Context<Self>) -> impl IntoElement + use<> {
        let tabs = cx.weak_entity();
        let paint = move |_, (), window: &mut Window, _: &mut App| {
            let [wheel, lifts] = [tabs.clone(), tabs.clone()];
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                if phase.capture() {
                    let _ = tabs.update(cx, |tabs, cx| tabs.press(e, window, cx));
                }
            });
            window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| {
                if phase.capture() && e.button == MouseButton::Middle {
                    let front = lifts.read_with(cx, |tabs, _| tabs.front.clone());
                    let _ = front.map(|front| {
                        front.update(cx, |front, cx| front.finish(e, window, cx));
                    });
                }
            });
            window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
                if phase.capture() {
                    let _ = wheel.update(cx, |tabs, cx| tabs.scroll_sheet(e, window, cx));
                }
            });
        };
        canvas(|_, _, _| (), paint).absolute().size_0()
    }

    fn scroll_sheet(&mut self, e: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ways.open() || self.ways.turns() && e.position.y < px(BAR) {
            return;
        }
        cx.stop_propagation();
        if let Some(front) = self.bared(e.position) {
            front.update(cx, |front, cx| front.wheel(e, window, cx));
        }
    }

    fn bared(&self, at: Pos) -> Option<Entity<Editor>> {
        let fold = self.ways.fold.as_ref()?;
        let sheet = at.y >= px(BAR) && !self.ways.turns() && !self.at_home();
        if !sheet || !fold.falls(self.ways.part()) {
            return None;
        }
        fold.wake();
        Some(self.front.clone())
    }

    fn press(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ways.open()
            || on_rim(e.position, window)
            || self.ways.turns() && e.position.y < px(BAR)
        {
            return;
        }
        cx.stop_propagation();
        window.prevent_default();
        if e.button == MouseButton::Middle
            && let Some(front) = self.bared(e.position)
        {
            front.update(cx, |front, cx| front.start(e, window, cx));
            return;
        }
        if self.ways.turns() || e.button != MouseButton::Left || e.modifiers.modified() {
            return;
        }
        if self.ways.browsing() {
            let bar = self.front.read(cx).file_bar.clone();
            bar.update(cx, |bar, cx| {
                if self.ways.browser {
                    bar.cancel(window, cx)
                } else {
                    bar.command(Command::Open, window, cx)
                }
            });
        } else if self.at_home() {
            let tab = self.ways.tab();
            let tab = tab.filter(|tab| self.open.iter().any(|own| own.id == *tab));
            let covered = tab.is_some() && self.folded(e.position, cx);
            let gallery = self.gallery(cx).filter(|_| !covered);
            if gallery.is_some_and(|gallery| {
                gallery.update(cx, |gallery, cx| gallery.press(e.position, cx))
            }) {
                return;
            }
            if let Some(tab) = tab {
                self.show_tab(tab, window, cx);
            }
        } else {
            self.show_home(window, cx);
        }
    }

    fn folded(&self, at: Pos, cx: &App) -> bool {
        let folders = self.gallery(cx).and_then(|g| g.read(cx).folders());
        let fold = self.ways.fold.as_ref().zip(folders);
        fold.is_some_and(|(fold, folders)| {
            fold.covers(&folders.plan, self.ways.pose().stack, self.ways.part(), at)
        })
    }

    pub(super) fn point(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = window.mouse_position();
        let own = self.pointed.then(|| self.tab_at(at, window, cx)).flatten();
        let before = std::mem::replace(&mut self.under, own);
        let id = own.map(|(id, _)| id);
        self.peek_at(id, window, cx);
        if before == own {
            return;
        }
        cx.notify();
        if before.map(|(id, _)| id) == id {
            return;
        }
        self.over = None;
        let Some(id) = id else { return };
        if self.front.read(cx).carries() && !self.open.iter().any(|t| t.id == id && t.watch) {
            let task = cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(LINGER).await;
                let _ = this.update_in(cx, |this, window, cx| {
                    this.pass_cards(id, window, cx);
                });
            });
            self.over = Some((id, task));
        }
    }

    pub(super) fn pulls(&self) -> bool {
        self.pull.is_some()
    }

    pub(super) fn takes(&self, id: usize) -> bool {
        self.over.as_ref().is_some_and(|(over, _)| *over == id)
    }

    fn pass_cards(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let front = self.front.clone();
        let Some(at) = self.open.iter().position(|tab| tab.id == id) else {
            return;
        };
        let to = self.open[at].editor.as_ref();
        let deaf = to.is_some_and(|to| front == *to || to.read(cx).stopped());
        if deaf || self.open[at].moves || self.open[at].watch {
            return;
        }
        if let Some(cards) = front.update(cx, |front, cx| front.hand_over(cx)) {
            let to = self.editor(at, window, cx);
            self.show(&to, window, cx);
            let pointer = window.mouse_position();
            to.update(cx, |to, _| to.take_in_hand(cards, pointer));
        }
    }

    pub(super) fn show_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = self.home(window, cx);
        let front = self.place(&self.front).map(|at| &self.open[at]);
        let front = front.filter(|tab| self.ways.returns(tab.id) && self.coming == Some(tab.id));
        if let Some(tab) = front.filter(|_| self.front.read(cx).untouched(cx)) {
            self.leaving = Some(tab.id);
            let left = Some(tab.path.clone());
            let left = left.filter(|left| self.front.read(cx).leaves_nothing(left));
            home.update(cx, |home, cx| home.leave_out(left, cx));
        }
        self.show(&home, window, cx);
    }

    pub(super) fn press_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.gallery(cx).filter(|_| self.at_home()) {
            Some(_) if self.files(cx) => {
                let bar = self.front.read(cx).file_bar.clone();
                bar.update(cx, |bar, cx| bar.cancel(window, cx));
            }
            Some(gallery) => gallery.update(cx, |gallery, cx| gallery.begin_anew(window, cx)),
            None => self.show_home(window, cx),
        }
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let last = self.last.as_ref();
        let last = last.and_then(|last| self.place(last));
        let last = last.unwrap_or(self.open.len().saturating_sub(1));
        self.show_at(last, window, cx);
    }

    fn place(&self, editor: &Entity<Editor>) -> Option<usize> {
        self.open
            .iter()
            .position(|tab| tab.editor.as_ref() == Some(editor))
    }

    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.open.len() as isize;
        let here = self.place(&self.front).map(|at| at as isize);
        let next = here.map_or(if by > 0 { 0 } else { count - 1 }, |at| at + by);
        if count > 0 {
            self.show_at(next.rem_euclid(count) as usize, window, cx);
        }
    }

    fn editor(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) -> Entity<Editor> {
        let tab = &mut self.open[at];
        let editor = tab.editor.get_or_insert_with(|| {
            let path = tab.path.clone();
            let editor = self
                .spare
                .take()
                .filter(|spare| !spare.read(cx).stopped())
                .unwrap_or_else(|| {
                    let editor = cx.new(|cx| Editor::cold(window, cx));
                    Self::hear(&editor, window, cx);
                    editor
                });
            editor.update(cx, |editor, cx| editor.open_soon(path, window, cx));
            editor
        });
        editor.clone()
    }

    fn show_at(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.reach(at, None, window, cx);
    }

    fn reach(
        &mut self,
        at: usize,
        deed: Option<(Deed, Pos)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.open.get(at) else { return };
        let (goal, moves) = (Goal::Tab(tab.id), tab.moves);
        if !moves {
            let editor = self.editor(at, window, cx);
            self.show(&editor, window, cx);
        }
        if moves || deed.is_some() {
            self.wanted = Some(Wanted { goal, deed });
        }
        self.pay(window, cx);
    }

    fn pay(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Wanted {
            goal: Goal::Tab(id),
            deed: Some((deed, at)),
        }) = self.wanted
        else {
            return;
        };
        let tab = self.open.iter().find(|tab| tab.id == id);
        if tab.is_some_and(|tab| tab.moves) {
            return;
        }
        if !tab.is_some_and(|tab| self.shows(tab)) {
            self.wanted = None;
            return;
        }
        let front = self.front.clone();
        let ready = match deed {
            Deed::Export => front.read(cx).may_export(cx),
            _ => !front.read(cx).starting(),
        };
        if ready {
            self.wanted = None;
            front.update(cx, |front, cx| match deed {
                Deed::Export => front.begin_exports(at, window, cx),
                _ => front.command(Command::SaveAs, window, cx),
            });
        }
    }

    pub(super) fn press_tab(
        &mut self,
        id: usize,
        at: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.peek.leave();
        self.show_tab(id, window, cx);
        self.pull = Some(Pull {
            id,
            press: at,
            at,
            from: self.ways.seat(id).map_or(0., |[left, _]| left),
            began: false,
            held: true,
        });
        cx.notify();
    }

    fn pull(&mut self, to: Pixels, window: &Window, cx: &mut Context<Self>) {
        let Some(pull) = self.pull.as_mut().filter(|pull| pull.held) else {
            return;
        };
        pull.at = to;
        pull.began |= (to - pull.press).abs() >= SLACK;
        self.tow(window, cx);
        cx.notify();
    }

    fn tow(&mut self, window: &Window, cx: &App) {
        let pull = self.pull.as_ref().filter(|pull| pull.held && pull.began);
        let Some(pull) = pull else { return };
        let (id, left) = (pull.id, pull.from + f32::from(pull.at - pull.press));
        let [from, till] = self.strip(window, cx);
        let goals = self.slots(window, cx);
        let Some(here) = goals.iter().position(|(tab, _)| *tab == id) else {
            return;
        };
        let wide = goals[here].1[1];
        let ends = goals.first().zip(goals.last());
        let (least, most) = ends.map_or((0., 0.), |(first, last)| {
            (
                first.1[0].max(from),
                (last.1[0] + last.1[1]).min(till) - wide,
            )
        });
        let left = left.clamp(least, most.max(least));
        let far = |[from, own]: [f32; 2]| (from + own / 2. - left - wide / 2.).abs();
        let there = (0..goals.len()).min_by(|a, b| far(goals[*a].1).total_cmp(&far(goals[*b].1)));
        if let Some(there) = there.filter(|there| *there != here) {
            let tab = self.open.remove(here);
            self.open.insert(there, tab);
        }
        if !self.ways.moving() {
            self.reveal(id, window, cx);
        }
        self.ways.hold(id, left);
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        let Some(pull) = self.pull.as_mut().filter(|pull| pull.held) else {
            return;
        };
        pull.held = false;
        self.tell(cx);
        cx.notify();
    }

    fn pulling(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let pull = self.pull.as_ref().filter(|pull| pull.held)?;
        let layer = div()
            .absolute()
            .inset_0()
            .occlude()
            .when(!pull.began, |s| s.cursor_pointer())
            .when(pull.began, |s| s.cursor_grabbing())
            .on_scroll(cx.listener(|this, e: &ScrollEvent, window, cx| {
                this.roll(e, window, cx);
            }))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, window, cx| {
                if e.dragging() {
                    this.pull(e.position.x, window, cx);
                } else {
                    this.let_go(cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.let_go(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.let_go(cx)),
            );
        Some(layer)
    }

    pub(super) fn show_tab(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(at) = self.open.iter().position(|tab| tab.id == id) {
            self.show_at(at, window, cx);
        }
    }

    pub(super) fn close_tab(&mut self, id: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.open.iter().position(|tab| tab.id == id) else {
            return;
        };
        if let Some(editor) = self.open[at].editor.clone() {
            return self.ask_to_close(&editor, window, cx);
        }
        self.remove(at);
        self.tell(cx);
        cx.notify();
    }

    fn remove(&mut self, at: usize) {
        let tab = self.lift(at);
        self.hand.left(tab.id, &tab.path);
    }

    fn lift(&mut self, at: usize) -> Tab {
        let tab = self.open.remove(at);
        let held = tab.editor.as_ref().map(Entity::entity_id);
        if let Some(desk) = held {
            self.hand.closed(desk);
        }
        self.update_work();
        self.ways.narrow(tab.id);
        self.ghosts.push(Tab {
            path: tab.path.clone(),
            editor: None,
            held,
            due: None,
            ..tab
        });
        tab
    }

    fn parts(&self, editor: &Entity<Editor>) -> Option<usize> {
        let mut parting = self.parting.iter();
        parting.position(|own| own.tab.editor.as_ref() == Some(editor))
    }

    fn begin_part(&mut self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.place(editor) else { return };
        if self.front == *editor && self.hand.changing_project().is_none() {
            self.take(window, cx);
        }
        let hushed = editor.update(cx, |editor, cx| {
            let hushed = editor.worker.hush();
            editor.retire(window, cx);
            hushed
        });
        self.last.take_if(|last| last == editor);
        let tab = self.lift(at);
        let (id, path, own) = (tab.id, tab.path.clone(), editor.downgrade());
        let late = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LATE).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(editor) = own.upgrade() {
                    this.call_back(&editor, cx);
                }
            });
        });
        self.parting.push(Parting {
            tab,
            at,
            hushed,
            _late: late,
        });
        self.step_aside(editor, at, (id, path), false, window, cx);
    }

    fn call_back(&mut self, editor: &Entity<Editor>, cx: &mut Context<Self>) -> Option<usize> {
        let Parting {
            tab, at, hushed, ..
        } = self.parting.remove(self.parts(editor)?);
        editor.update(cx, |editor, _| editor.worker.go_on(hushed));
        let at = at.min(self.open.len());
        self.ghosts.retain(|ghost| ghost.id != tab.id);
        self.open.insert(at, tab);
        self.tell(cx);
        cx.notify();
        Some(at)
    }

    fn recall(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let mut parting = self.parting.iter();
        let editor = parting
            .find(|own| own.tab.path == path)?
            .tab
            .editor
            .clone()?;
        let bar = editor.read(cx).file_bar.clone();
        bar.update(cx, |bar, cx| bar.cancel(window, cx));
        self.call_back(&editor, cx)
    }

    fn part(&mut self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        if self.agrees(editor, window, cx)
            && let Some(at) = self.parts(editor)
        {
            let Parting { tab, .. } = self.parting.remove(at);
            self.bury(tab, editor, window, cx);
            if self.aim == Aim::Quit && self.may_quit(window, cx) {
                self.leave(window);
            }
        }
    }

    fn obey(
        &mut self,
        editor: &Entity<Editor>,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match command {
            Command::Close => self.ask_to_close(editor, window, cx),
            Command::StartPage => self.show_home(window, cx),
            Command::NextTab => self.step(1, window, cx),
            Command::Again => self.open_again(editor, window, cx),
            Command::Settings => self.show_setting("projects_folder", window, cx),
            Command::New | Command::Open => {
                let home = self.home(window, cx);
                if command == Command::Open {
                    self.show(&home, window, cx);
                }
                home.update(cx, |home, cx| home.command(command, window, cx));
            }
            Command::Save | Command::SaveAs | Command::Export => {}
        }
    }

    fn ask_to_close(
        &mut self,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.aim_at(Aim::Close, cx);
        if self.place(editor).is_some() {
            self.go_on(editor, window, cx);
        } else if self.open.is_empty() && self.home.as_ref() == Some(editor) {
            self.quit(window, cx);
        }
    }

    fn aim_at(&mut self, aim: Aim, cx: &mut Context<Self>) {
        self.aim = aim;
        self.renews = false;
        for editor in self.open.iter().filter_map(|tab| tab.editor.as_ref()) {
            editor.update(cx, |editor, _| editor.forget_answers());
        }
    }

    fn go_on(&mut self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        let again = self.aim == Aim::Again(editor.entity_id());
        if editor.read(cx).visit.is_some() {
            self.close(editor, window, cx);
            return;
        }
        if self.place(editor).is_none() {
        } else if !self.agrees(editor, window, cx) {
            if !again && editor.read(cx).only_saves(cx) {
                self.begin_part(editor, window, cx);
            }
        } else if again {
            self.renew(editor, window, cx);
        } else {
            self.close(editor, window, cx);
        }
    }

    fn lets_go(&self, at: usize, cx: &App) -> bool {
        if self.open[at].watch {
            return true;
        }
        let editor = self.open[at].editor.as_ref();
        editor.is_none_or(|editor| editor.read(cx).may_go(cx))
    }

    #[allow(clippy::disallowed_methods)]
    fn leave(&mut self, window: &mut Window) {
        if self.renews {
            if let Some(bar) = self.kept.take() {
                bar.keep(true);
            }
            release::follow();
        }
        window.remove_window();
    }

    fn agrees(
        &mut self,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if editor.read(cx).visit.is_some() {
            return true;
        }
        let again = self.aim == Aim::Again(editor.entity_id());
        let (goes, waits) = editor.update(cx, |editor, cx| {
            let goes = if again {
                editor.asked_to_open_again(window, cx)
            } else {
                editor.asked_to_close(window, cx)
            };
            (goes, editor.leaving(cx))
        });
        if !goes && !waits {
            self.call_back(editor, cx);
            self.show(editor, window, cx);
        }
        goes
    }

    fn asked_to_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.aim_at(Aim::Quit, cx);
        self.may_quit(window, cx)
    }

    pub(super) fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.asked_to_quit(window, cx) {
            self.leave(window);
        }
    }

    fn may_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let others = self.open.iter().filter_map(|tab| tab.editor.as_ref());
        let others = others.filter(|editor| **editor != self.front);
        let all = std::iter::once(&self.front).chain(others);
        let all = all.filter(|editor| self.place(editor).is_some()).cloned();
        let all: Vec<_> = all.collect();
        let saves = |editor: &Entity<Editor>, cx: &App| editor.read(cx).leaving(cx);
        let mut all = all.iter();
        let goes = all.all(|editor| !saves(editor, cx) && self.agrees(editor, window, cx));
        if let Some(own) = self.parting.first() {
            let text = format!("Saving {}", projects::title(&own.tab.path));
            self.front.update(cx, |front, cx| front.say(None, text, cx));
        }
        if self.saving(cx).is_none() {
            self.slow = None;
        } else if self.slow.is_none() {
            self.slow = Some(cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(SLOW).await;
                let _ = this.update_in(cx, Self::ask_to_hurry);
            }));
        }
        goes && self.parting.is_empty()
    }

    fn saving(&self, cx: &App) -> Option<Entity<Editor>> {
        let parting = self.parting.iter().map(|own| &own.tab);
        let mut editors = parting
            .chain(&self.open)
            .filter_map(|tab| tab.editor.as_ref());
        editors.find(|editor| editor.read(cx).leaving(cx)).cloned()
    }

    fn ask_to_hurry(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.slow = None;
        if self.aim == Aim::Quit
            && let Some(editor) = self.saving(cx)
        {
            self.agrees(&editor, window, cx);
        }
    }

    fn holds(&self, cx: &App) -> bool {
        !self.parting.is_empty() || (0..self.open.len()).any(|at| !self.lets_go(at, cx))
    }

    fn close(&mut self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.place(editor) else { return };
        let id = self.open[at].id;
        if let Some((left, swept)) = self.drop_tab(id, window, cx) {
            self.step_aside(editor, at, (id, left), swept, window, cx);
        }
    }

    fn step_aside(
        &mut self,
        editor: &Entity<Editor>,
        at: usize,
        left: (usize, PathBuf),
        swept: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let home = self.home(window, cx);
        if self.front == *editor {
            let next = at.min(self.open.len().saturating_sub(1));
            let next = match self.open.get(next) {
                Some(tab) if !tab.moves => self.editor(next, window, cx),
                _ => home,
            };
            self.turn(&next, Some(left), swept, window, cx);
        }
        self.tell(cx);
        cx.notify();
    }

    fn drop_tab(
        &mut self,
        id: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(PathBuf, bool)> {
        let at = self.open.iter().position(|tab| tab.id == id)?;
        if !self.lets_go(at, cx) {
            return None;
        }
        let editor = self.open[at].editor.clone()?;
        if self.front == editor && self.hand.changing_project().is_none() {
            self.take(window, cx);
        }
        let tab = self.lift(at);
        Some(self.bury(tab, &editor, window, cx))
    }

    fn bury(
        &mut self,
        tab: Tab,
        editor: &Entity<Editor>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (PathBuf, bool) {
        let Tab {
            id,
            path: left,
            due,
            ..
        } = tab;
        let home = self.home(window, cx);
        let sweep = !self.hand.trashing(id);
        let swept = Some(left.clone())
            .filter(|left| sweep && !self.talked(id) && editor.read(cx).leaves_nothing(left));
        let sheds = swept.is_some();
        let done = editor.update(cx, |editor, cx| editor.part(&left, sweep, cx));
        self.last.take_if(|last| last == editor);
        let field = editor.read(cx).files.named_in();
        self.hand.left(id, &left);
        self.tell(cx);
        if let Some((project, name, field)) = due {
            self.rename(project, name, field, window, cx);
        } else if let Some(field) = field {
            let reason = "The project was closed before it had its new name.".into();
            self.renamed(Err(Refusal::Other(reason)), field, window, cx);
        }
        home.update(cx, |home, cx| {
            home.leave_out(swept, cx);
            home.mark_left(done, cx);
        });
        self.tell(cx);
        (left, sheds)
    }

    fn stay(&mut self, to: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.leaving.take() else {
            return;
        };
        let stays = self.place(to).is_some_and(|at| self.open[at].id == tab);
        if stays {
            self.leave_in(cx);
        } else {
            self.turn_away(tab, window, cx);
        }
    }

    fn turn_away(&mut self, tab: usize, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.open.iter().find(|open| open.id == tab);
        let editor = found.and_then(|tab| tab.editor.as_ref());
        if editor.is_some_and(|editor| editor.read(cx).untouched(cx)) {
            self.drop_tab(tab, window, cx);
        } else {
            self.leave_in(cx);
        }
    }

    fn leave_in(&self, cx: &mut Context<Self>) {
        if let Some(home) = &self.home {
            home.update(cx, |home, cx| home.leave_out(None, cx));
        }
    }

    fn menu_front(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<Editor>> {
        let front = &self.front;
        if front.read(cx).visit.is_some() {
            return None;
        }
        if front.read(cx).shows_choices() {
            front.update(cx, |front, cx| front.shut_choices(window, cx));
            return None;
        }
        Some(front.clone())
    }

    pub(super) fn ask_tab(
        &mut self,
        id: usize,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(front) = self.menu_front(window, cx) else {
            return;
        };
        let Some(asked) = self.asked(id, cx) else {
            return;
        };
        front.update(cx, |front, cx| front.open_tab_menu(asked, at, window, cx));
    }

    pub(super) fn ask_about(&mut self, at: Pos, window: &mut Window, cx: &mut Context<Self>) {
        let Some(front) = self.menu_front(window, cx) else {
            return;
        };
        let looks = settings::updates() != settings::Updates::Manual;
        let newer = self.offer.update(cx, |offer, cx| {
            if looks {
                offer.order(release::Order::Look, cx);
            }
            offer.newer()
        });
        front.update(cx, |front, cx| front.open_about(newer, at, window, cx));
    }

    fn stood(&self, editor: Entity<Editor>, by: Pos, clip: Option<Bounds<Pixels>>) -> AnyElement {
        let heard = editor == self.front && self.ways.stage() != Stage::Sheet;
        let child = div().absolute().inset_0().child(editor);
        let stood = Stood {
            frozen: None,
            scale: 1.,
            child: child.into_any_element(),
            by,
            clip,
            heard,
        };
        stood.into_any_element()
    }

    fn asked(&self, id: usize, cx: &App) -> Option<AskedTab> {
        let tab = self.open.iter().find(|tab| tab.id == id)?;
        if tab.watch || self.front.read(cx).visit.is_some() {
            return None;
        }
        Some(AskedTab {
            id,
            path: tab.path.clone(),
            front: self.shows(tab),
            ships: has_goods(tab.editor.as_ref(), cx),
        })
    }

    fn does(
        &mut self,
        id: usize,
        deed: Deed,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match deed {
            Deed::Rename => self.rename_tab(id, window, cx),
            Deed::SaveAs | Deed::Export => {
                if let Some(tab) = self.open.iter().position(|tab| tab.id == id) {
                    self.reach(tab, Some((deed, at)), window, cx);
                }
            }
        }
    }

    fn renamed(
        &mut self,
        result: Result<PathBuf, Refusal>,
        field: EntityId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(gallery) = self.gallery(cx) {
            gallery.update(cx, |gallery, cx| gallery.forget_name(field, cx));
        }
        let taken = self.front.update(cx, |front, cx| {
            front.project_named(&result, field, window, cx)
        });
        if let Err(refusal) = result
            && !taken
        {
            let front = self.front.clone();
            let front = Some(front).filter(|front| self.stands(front));
            let front = front.unwrap_or_else(|| self.home(window, cx));
            front.update(cx, |front, cx| {
                front.refuse_at(None, refusal.text());
                cx.notify();
            });
        }
    }

    fn rename(
        &mut self,
        project: projects::Target,
        name: String,
        field: EntityId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut tabs = self.open.iter_mut();
        let tab = tabs.find(|tab| tab.path == project.path);
        let editor = tab.as_ref().and_then(|tab| tab.editor.clone());
        if let Some(editor) = editor {
            let known = editor.read(cx);
            if known.file().is_none() {
                let due = Some((project, name, field));
                return tab.into_iter().for_each(|tab| tab.due.clone_from(&due));
            }
            if !known.stopped() || known.unsaved() {
                return editor.update(cx, |editor, cx| {
                    editor.rename_file(name, Some(field), cx);
                    editor.sync_files(false, window, cx);
                });
            }
        }
        let id = tab.map(|tab| {
            tab.moves = true;
            tab.id
        });
        let former = project.path.clone();
        if id.is_none() {
            self.moving.push(former.clone());
            self.tell(cx);
        }
        let named = cx.background_spawn(async move {
            project.check()?;
            home::rename(&project, &name)
        });
        cx.spawn_in(window, async move |this, cx| {
            let named = named.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let at = this.open.iter().position(|tab| Some(tab.id) == id);
                if let Some(at) = at {
                    this.open[at].moves = false;
                }
                match (&named, at) {
                    (Ok(path), Some(at)) => this.moved(at, path, window, cx),
                    (Ok(path), None) => this.path_renamed(&former, path, cx),
                    (Err(_), _) => {}
                }
                this.moving.retain(|own| *own != former);
                this.tell(cx);
                this.renamed(named.clone(), field, window, cx);
                let mine = match id {
                    Some(id) => Goal::Tab(id),
                    None => Goal::File(former),
                };
                let wanted = this.wanted.take_if(|wanted| wanted.goal == mine);
                match (wanted, id, named) {
                    (Some(Wanted { deed, .. }), Some(id), _) => {
                        if let Some(at) = this.open.iter().position(|tab| tab.id == id) {
                            this.reach(at, deed, window, cx);
                        }
                    }
                    (Some(Wanted { deed, .. }), None, Ok(path)) => {
                        this.go_to(projects::Target::new(path), deed, window, cx);
                    }
                    _ => {}
                }
            });
        })
        .detach();
    }

    fn moved(&mut self, at: usize, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let editor = self.open[at].editor.clone();
        if let Some(editor) = &editor {
            editor.update(cx, |editor, _| editor.forget_answers());
        }
        if let Some(editor) = editor.filter(|_| !self.lets_go(at, cx)) {
            editor.update(cx, |editor, _| editor.worker.went(path.to_owned()));
            return self.tell(cx);
        }
        let former = self.open[at].path.clone();
        self.path_renamed(&former, path, cx);
        self.replace(at, path.to_owned(), window, cx);
    }

    fn name_due(&mut self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        let at = self
            .place(editor)
            .filter(|_| editor.read(cx).file().is_some());
        if let Some((project, name, field)) = at.and_then(|at| self.open[at].due.take()) {
            self.rename(project, name, field, window, cx);
        }
    }

    fn open_again(&mut self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        self.aim_at(Aim::Again(editor.entity_id()), cx);
        self.go_on(editor, window, cx);
    }

    fn renew(&mut self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.place(editor).filter(|at| !self.open[*at].moves);
        let path = editor.read(cx).file().map(Path::to_owned);
        if let Some((at, path)) = at.zip(path) {
            self.replace(at, path, window, cx);
        }
    }

    fn replace(&mut self, at: usize, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if !self.lets_go(at, cx) {
            return;
        }
        if self.open[at].editor.as_ref() == Some(&self.front) {
            self.take(window, cx);
        }
        self.open[at].path.clone_from(&path);
        if let Some(old) = self.open[at].editor.take() {
            self.hand.closed(old.entity_id());
            old.update(cx, |old, cx| old.part(&path, false, cx))
                .detach();
            self.last.take_if(|last| *last == old);
            if self.front == old {
                let new = self.editor(at, window, cx);
                self.front = new.clone();
                self.show_controls(cx);
                new.update(cx, |new, cx| new.come_back(false, window, cx));
                self.ways.swap(&old, &new);
            }
        }
        self.tell(cx);
        cx.notify();
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.front.read(cx).inspection.is_some() {
            return;
        }
        let asks = self.front.read(cx).shows_choices();
        let goes = self.ways.open() && !self.ways.turns() && !self.at_home();
        if e.keystroke.key == "escape" && goes && !asks {
            cx.stop_propagation();
            window.prevent_default();
            return self.show_home(window, cx);
        }
        let Some(way) = Way::pressed(&e.keystroke) else {
            if self.focus.is_focused(window)
                && let Some(command) = Command::pressed(&e.keystroke)
                && !e.is_held
            {
                cx.stop_propagation();
                window.prevent_default();
                let front = self.front.clone();
                front.update(cx, |front, cx| front.command(command, window, cx));
            }
            return;
        };
        cx.stop_propagation();
        window.prevent_default();
        match way {
            Way::Step(by) => self.step(by, window, cx),
            _ if e.is_held => {}
            Way::Settings => self.toggle_settings(window, cx),
            Way::Home => self.show_home(window, cx),
            Way::At(9) => self.show_at(self.open.len().saturating_sub(1), window, cx),
            Way::At(digit) => self.show_at(digit - 1, window, cx),
        }
    }
}

impl Render for Tabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let larger = magnified(window);
        if larger != window.magnification() {
            window.defer(cx, move |window, cx| {
                window.set_magnification(larger, cx);
                if let Some(held) = window.held_button() {
                    let moved = MouseMoveEvent {
                        position: window.mouse_position(),
                        pressed_button: Some(held),
                        modifiers: window.modifiers(),
                    };
                    window.dispatch_event(gpui::PlatformInput::MouseMove(moved), cx);
                }
            });
        }
        self.heed_settings(window, cx);
        self.size_chat(window, cx);
        let pose = self.step_ways(window, cx);
        self.draw_sketches(window, cx);
        let home = matches!(pose.stage, Stage::Home | Stage::Sheet);
        let still = self.ways.browser && !self.ways.browsing();
        let bar = !home || pose.headed || still;
        set_head(if bar { BAR } else { 0. }, cx);
        let mut layers = vec![];
        let fold = self.ways.fold.clone();
        if home && let Some(home) = self.home.clone() {
            let frozen = fold.as_ref().map(|fold| fold.ground.clone());
            let mut ground = div().absolute().inset_0().bg(rgb(CREAM));
            if frozen.as_ref().is_none_or(|paint| !paint.ready()) {
                let bar = if pose.headed || still {
                    self.bar(true, window, cx)
                } else {
                    self.uncovered(true, window, cx)
                };
                ground = ground.child(home).child(bar);
            } else if self.at_home() && !self.focus.is_focused(window) {
                self.focus.focus(window, cx);
                home.update(cx, |home, _| home.wait_for_focus());
            }
            layers.push(
                Stood {
                    child: ground.into_any_element(),
                    frozen,
                    scale: 1.,
                    by: Pos::default(),
                    clip: None,
                    heard: !self.ways.open(),
                }
                .into_any_element(),
            );
        }
        let view = window.viewport_size();
        let preparing = pose.stage == Stage::Sheet && self.paper().read(cx).canvas.preparing();
        let inside = fold.as_ref().is_none_or(|fold| {
            let ready = !preparing && !self.paper().read(cx).opening();
            fold.needs_page(self.ways.part(), ready)
        });
        let cover = match pose.stage {
            Stage::Sheet if inside || fold.as_ref().is_some_and(|fold| fold.has_page()) => {
                Cover::Falls
            }
            Stage::Sheet => Cover::Shut,
            _ => Cover::Off,
        };
        let project = self.paper().clone();
        project.update(cx, |editor, _| editor.canvas.plot.cover = cover);
        let lines = (cover == Cover::Falls)
            .then(|| Editor::plotted(project.downgrade(), true).into_any_element());
        let mut paper = div().id("project-sheet").absolute().inset_0();
        match pose.stage {
            Stage::Home if self.ways.browsing() && inside => {
                let sheet = self.front.update(cx, |home, cx| {
                    let view = home.canvas_size(window);
                    home.browser_layer(view, Instant::now(), window, cx)
                });
                paper = paper
                    .bg(rgb(CREAM))
                    .children(sheet)
                    .child(self.bar(true, window, cx));
            }
            Stage::Home => {}
            Stage::Turn => {
                let room = Bounds::from_corners(pos(0., BAR), view.into());
                for seen in self.ways.desks() {
                    layers.push(self.stood(seen.editor, pos(seen.by, 0.), Some(room)));
                }
                layers.push(self.bar(false, window, cx));
            }
            Stage::Sheet | Stage::Work if inside => {
                let editor = self.paper().clone();
                paper = paper.child(self.stood(editor, Pos::default(), None));
                if pose.stage == Stage::Work {
                    paper = paper.child(self.bar(false, window, cx));
                }
            }
            Stage::Sheet if preparing => {
                let clip = Some(Bounds::default());
                layers.push(self.stood(self.paper().clone(), Pos::default(), clip));
            }
            _ => {}
        }
        if let Some(fold) = fold
            && let Some(folders) = self.gallery(cx).and_then(|g| g.read(cx).folders())
        {
            let part = self.ways.part();
            if pose.stage == Stage::Sheet {
                let bar = div().absolute().inset_0().opacity(fold.bar(part));
                layers.push(bar.child(self.bar(false, window, cx)).into_any_element());
            }
            fold.show(
                folders,
                pose.stack,
                part,
                inside.then(|| paper.into_any_element()),
                lines,
                &mut layers,
            );
        } else if pose.stage == Stage::Work {
            layers.push(paper.into_any_element());
        }
        div()
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::key))
            .on_action(cx.listener(|this, ask: &AskWriting, window, cx| {
                let front = this.front.clone();
                if front.read(cx).inspection.is_none() {
                    front.update(cx, |front, cx| front.asked_to_write(ask, window, cx));
                }
            }))
            .capture_any_mouse_down(cx.listener(|this, e: &MouseDownEvent, window, cx| {
                if e.position.y < px(BAR) && this.front.read(cx).inspection.is_some() {
                    cx.stop_propagation();
                    this.front.update(cx, |front, cx| {
                        front.close_inspection();
                        cx.notify();
                    });
                    return;
                }
                if e.button == MouseButton::Right && this.front.read(cx).shows_choices() {
                    cx.stop_propagation();
                    let front = this.front.clone();
                    front.update(cx, |front, cx| front.shut_choices(window, cx));
                }
            }))
            .child(Self::fingers(cx))
            .children(self.ways.open().then(|| Self::ear(cx)))
            .children(layers)
            .children(self.pulling(cx))
            .children(self.peek(window, cx))
            .children(self.settings_layer(window, cx))
            .children(self.chat_panel(window, cx))
            .children(self.hand_layer(window, cx))
            .children(rims(window))
            .children(
                self.snapshot
                    .take()
                    .map(|shot| shot.frame(cx.weak_entity())),
            )
    }
}
