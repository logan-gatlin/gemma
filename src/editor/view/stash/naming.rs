use super::{
    palette::{ASH, CREAM, CREASE, FADED, FIELD, INK, SMALL_WORD, WORD, YELLOW},
    *,
};
use crate::editor::disk::apart;
use crate::editor::document::{channel_name, tidy};
use crate::editor::packages::{module_path, module_stands};
use crate::editor::stash::{
    Draft, Refusal, Setup, alike,
    nodes::{self, Own, Twins},
    rename, save, title,
};
use crate::editor::tabs::TabEvent;
use crate::editor::view::{
    files::{self, NameSeat, UNREADABLE},
    popup::Face,
    radio::Ask,
};
use gpui::{Entity, EntityId};
use gpui_component::input::{Input, InputState};
use std::{fs, io::ErrorKind};

const ROWS: f32 = 5.5;
const ROW: f32 = 26.;
const LONG: Duration = Duration::from_millis(600);

enum Goal {
    Save {
        cards: Vec<String>,
        mains: Vec<String>,
        at: usize,
    },
    Rename(Thing),
    Folder(PathBuf),
    Package(Want, String, Option<String>),
    Channel(Ask, String),
    Take(String),
}

enum Made {
    Name(Option<String>),
    Folder(PathBuf),
    Saved(String, Box<Note>),
}

type Work = (String, Task<Result<Made, Refusal>>);

pub(in crate::editor::view) struct Naming {
    goal: Goal,
    hover: Option<usize>,
    field: Entity<InputState>,
    tried: String,
    notes: Vec<String>,
    old: Option<String>,
    waits: bool,
    scroll: ScrollHandle,
    hint: &'static str,
    over: Option<NameSeat>,
}

impl Naming {
    pub fn in_place(&self) -> bool {
        self.over.is_some()
    }

    pub fn stands(&self, snapshot: &Snapshot) -> bool {
        match &self.goal {
            Goal::Save { cards, .. } => cards.iter().all(|id| snapshot.interfaces.contains_key(id)),
            Goal::Channel(_, id) => snapshot.declared_channel(id).is_some(),
            Goal::Take(id) => snapshot.interfaces.contains_key(id),
            _ => true,
        }
    }
}

fn free(name: &str, end: &str, taken: impl Fn(&str) -> bool) -> Option<String> {
    let mut names = (1..).map(|n| match n {
        1 => format!("{name}{end}"),
        _ => format!("{name}-{n}{end}"),
    });
    names.find(|name| !taken(name))
}

impl Editor {
    pub(super) fn mains(&self, cards: &[String]) -> Vec<String> {
        let graph = &self.worker.snapshot.graph;
        let inside = cards.iter().flat_map(|id| graph.contents(id));
        let ids: HashSet<_> = cards.iter().map(String::as_str).chain(inside).collect();
        let nodes = graph.nodes.iter().filter(|node| ids.contains(&*node.id));
        let nodes = nodes.filter(|node| {
            let kind = self.worker.library.get(&node.kind);
            let rejected = kind.map(|kind| kind.rejected.as_ref());
            rejected.is_some_and(|rejected| !rejected.is_some_and(|r| r.placeholder))
        });
        let nodes: Vec<_> = nodes.map(|node| &*node.id).collect();
        let routes = &self.worker.snapshot.routes;
        let wires = graph.connections.iter();
        let feeds = wires.map(|wire| {
            let source = routes.source(&wire.from).unwrap_or(&wire.from);
            (&*source.node, &*wire.to.node)
        });
        let nodes = by_sense(&nodes, &feeds.collect::<Vec<_>>());
        let group = cards.first().filter(|_| cards.len() == 1);
        let group = group.filter(|id| graph.group(id).is_some()).cloned();
        group.into_iter().chain(nodes).collect()
    }

    fn own_name(&self, id: &str) -> Option<&str> {
        match self.worker.snapshot.graph.place(id)? {
            Place::Node(node) => node.name.as_deref(),
            Place::Group(group) => Some(&group.name),
            Place::Inlet(_) | Place::Outlet(_) => None,
        }
    }

    pub(in crate::editor::view) fn name_saved(
        &mut self,
        cards: Vec<String>,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mains = self.mains(&cards);
        let Some(first) = mains.first() else { return };
        let known = self.own_name(first).map(str::to_owned);
        let name = known.or_else(|| {
            let node = &self.definition(first)?.metadata.name;
            let mut names = (1..).map(|n| format!("{node} {n}"));
            names.find(|name| self.twin(first, name).is_none())
        });
        let goal = Goal::Save {
            cards,
            mains,
            at: 0,
        };
        self.open_naming(goal, name.unwrap_or_default(), at, window, cx);
    }

    pub(in crate::editor::view) fn rename_thing(
        &mut self,
        thing: Thing,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((name, _)) = self.named_thing(&thing) else {
            return;
        };
        let over = match &thing {
            Thing::Project(path) => {
                let gallery = self.gallery.as_ref();
                gallery.and_then(|gallery| gallery.read(cx).name_seat(path))
            }
            _ => None,
        };
        let at = over.map_or(at, |over| over.bounds.origin);
        self.open_naming(Goal::Rename(thing), name, at, window, cx);
        if let Some(naming) = self.naming() {
            naming.over = over;
        }
    }

    pub(in crate::editor::view) fn name_folder(
        &mut self,
        above: PathBuf,
        name: &str,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_naming(Goal::Folder(above), name.to_owned(), at, window, cx);
    }

    pub(in crate::editor::view) fn name_package(
        &mut self,
        want: Want,
        owner: String,
        card: Option<String>,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project = &self.worker.snapshot.project;
        let known = |name: &str| {
            project.packages.contains_key(name)
                || project.workspaces.contains_key(name)
                || project.dependencies.contains_key(name)
        };
        let made = |name: &str| {
            let path = module_path(project, &owner, name);
            path.is_ok_and(|path| module_stands(project, &path))
        };
        let name = match want {
            Want::Package => free("my-tools", "", known),
            Want::Copy => {
                let last = owner.rsplit('/').next().unwrap_or(&owner);
                free(&format!("my-{last}"), "", known)
            }
            Want::File => free("helpers", ".ts", made),
            Want::Version => project.packages.get(&owner).and_then(|package| {
                let (rest, last) = package.version.rsplit_once('.')?;
                Some(format!("{rest}.{}", last.parse::<u64>().ok()? + 1))
            }),
            Want::Dependency => None,
        };
        let name = name.unwrap_or_default();
        self.open_naming(Goal::Package(want, owner, card), name, at, window, cx);
    }

    pub(in crate::editor::view) fn name_channel(
        &mut self,
        ask: Ask,
        id: &str,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(channel) = self.worker.snapshot.declared_channel(id) {
            let text = match ask {
                Ask::Name => &channel.name,
                Ask::About => &channel.description,
                _ => &channel.category,
            };
            let goal = Goal::Channel(ask, id.to_owned());
            self.open_naming(goal, text.clone(), at, window, cx);
        }
    }

    pub(in crate::editor::view) fn name_length(
        &mut self,
        id: String,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let length = files::length(self.film_length());
        self.open_naming(Goal::Take(id), length, at, window, cx);
    }

    pub(in crate::editor::view) fn names_length(&self) -> bool {
        self.plain_popup().is_some_and(
            |popup| matches!(&popup.face, Face::Naming(naming) if matches!(naming.goal, Goal::Take(_))),
        )
    }

    fn stretch_take(&mut self, longer: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(naming) = self.naming() {
            naming
                .field
                .update(cx, |field, cx| files::stretch(field, longer, window, cx));
        }
    }

    fn open_naming(
        &mut self,
        goal: Goal,
        name: String,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hint = match &goal {
            Goal::Package(want, ..) => want.hint(),
            Goal::Channel(Ask::About, _) => "Description",
            Goal::Channel(Ask::Category, _) => "New category",
            Goal::Take(_) => "10 s",
            _ => "Name",
        };
        let field = cx.new(|cx| line_input(window, cx).default_value(name.clone()));
        field.update(cx, |field, cx| {
            field.focus(window, cx);
            field.select_all(window, cx);
        });
        cx.observe(&field, |_, _, cx| cx.notify()).detach();
        on_change(&field, window, cx, |this, _, cx| this.foresee(false, cx));
        let notes = match &goal {
            Goal::Package(Want::Dependency, ..) => {
                vec!["Its code runs on this computer. Add only what you trust.".into()]
            }
            _ => vec![],
        };
        let naming = Naming {
            goal,
            hover: None,
            field,
            tried: name,
            notes,
            old: None,
            waits: false,
            scroll: ScrollHandle::new(),
            hint,
            over: None,
        };
        self.open_popup(at, Face::Naming(naming));
        self.foresee(true, cx);
        cx.notify();
    }

    pub(super) fn foresee(&mut self, all: bool, cx: &gpui::App) {
        let Some(Face::Naming(naming)) = self.plain_popup().map(|popup| &popup.face) else {
            return;
        };
        let Goal::Save { cards, mains, at } = &naming.goal else {
            return;
        };
        let name = title(&naming.field.read(cx).value());
        let twin = name.ok().and_then(|name| self.twin(&mains[*at], &name));
        let old = twin.map(|twin| twin.name.clone());
        let notes = all.then(|| self.notes(cards, &mains[*at]));
        if let Some(naming) = self.naming() {
            naming.old = old;
            naming.notes = notes.unwrap_or_else(|| std::mem::take(&mut naming.notes));
        }
    }

    fn naming(&mut self) -> Option<&mut Naming> {
        match &mut self.plain_popup_mut()?.face {
            Face::Naming(naming) => Some(naming),
            _ => None,
        }
    }

    pub(in crate::editor::view) fn name_path(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(Face::Naming(naming)) = self.controls.aside.as_ref().map(|popup| &popup.face) {
            let Some(path) = path.to_str().map(str::to_owned) else {
                return self.refuse(UNREADABLE);
            };
            naming
                .field
                .update(cx, |field, cx| field.set_value(path, window, cx));
        }
    }

    pub(in crate::editor::view) fn resume_naming(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let bar = self.file_bar.read(cx);
        if bar.choosing_package() {
            return false;
        }
        let rests = bar.resting();
        self.popup = match self.controls.aside.take() {
            Some(popup) if rests => Some(popup),
            _ => return false,
        };
        if let Some(naming) = self.naming() {
            let field = naming.field.clone();
            field.update(cx, |field, cx| {
                field.focus(window, cx);
                cx.on_next_frame(window, |_, window, cx| {
                    cx.on_next_frame(window, |field, _, cx| {
                        let end = field.value().len();
                        field.set_selected_range(end..end, cx);
                    });
                    cx.notify();
                });
            });
        }
        true
    }

    pub(in crate::editor::view) fn renames_in_place(&self) -> Option<&Path> {
        let Face::Naming(naming) = &self.popup.as_ref()?.face else {
            return None;
        };
        match &naming.goal {
            Goal::Rename(Thing::Project(path)) if naming.over.is_some() => Some(path),
            _ => None,
        }
    }

    pub(in crate::editor::view) fn trust(&self, naming: &Naming, cx: &mut Context<Self>) {
        if naming.waits
            && let Goal::Rename(Thing::Project(project)) = &naming.goal
            && let (Some(gallery), Ok(name)) = (&self.gallery, title(&naming.tried))
        {
            let promise = (project.clone(), name, naming.field.entity_id());
            gallery.update(cx, |gallery, cx| gallery.trust(promise, cx));
        }
    }

    pub(in crate::editor::view) fn naming_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let busy = self.naming().is_some_and(|naming| naming.waits);
        let first = !self.held_key.repeats;
        match key {
            "escape" => self.shut_popup(window, cx),
            "enter" | "return" if first && !busy => self.submit_name(window, cx),
            "enter" | "return" => {}
            "up" | "down" if !busy => {
                let Some(naming) = self.naming() else {
                    return false;
                };
                if let Goal::Take(_) = naming.goal {
                    self.stretch_take(key == "up", window, cx);
                } else if let Goal::Save { mains, at, .. } = &mut naming.goal {
                    let n = mains.len();
                    *at = (*at + if key == "up" { n - 1 } else { 1 }) % n;
                    naming.hover = None;
                    naming.scroll.scroll_to_item(*at);
                    self.foresee(true, cx);
                }
            }
            _ => return false,
        }
        true
    }

    fn twin(&self, main: &str, name: &str) -> Option<&Arc<Saved>> {
        let mut same = self
            .stash
            .list
            .iter()
            .filter(|other| !other.shipped && alike(&other.name, name));
        if self.worker.snapshot.graph.group(main).is_some() {
            return same.find(|other| other.is_group());
        }
        let kind = self.node_kind(main)?;
        let kinds = self.kinds();
        same.find(|other| !other.is_group() && kinds.home(other) == Some(kind))
    }

    fn own_nodes(&self, graph: &gemma::Graph) -> Vec<(Own, Option<bool>)> {
        let project = &self.worker.snapshot.project;
        let twins = Twins::of(&self.worker.library);
        let kinds: HashSet<_> = graph.nodes.iter().map(|node| &*node.kind).collect();
        let kinds = kinds
            .into_iter()
            .filter_map(|kind| self.worker.library.get(kind));
        let mut own: Vec<_> = kinds
            .filter_map(|kind| {
                let same = twins.of_kind(kind).map(|twin| twin.same);
                Some((Own::of(kind, project)?, same))
            })
            .collect();
        own.sort_by(|(a, _), (b, _)| a.id.cmp(&b.id));
        own
    }

    fn draft(&self, cards: &[String], main: &str, name: String) -> Option<Draft> {
        let project = &self.worker.snapshot.project;
        let node = match self.worker.snapshot.graph.group(main) {
            Some(_) => None,
            None => Some(self.definition(main)?.metadata.name.clone()),
        };
        let (graph, _) = self.cut(cards, false);
        let ids = graph.nodes.iter().map(|node| node.id.clone());
        let ids = ids.chain(graph.groups.iter().map(|group| group.id.clone()));
        let picture = self.portrait(ids.collect(), main.to_owned());
        let nodes = self.own_nodes(&graph).into_iter().map(|(own, _)| own);
        Some(Draft {
            name,
            node,
            setup: Setup {
                main: main.to_owned(),
                description: String::new(),
                tags: vec![],
                workspace: self.capture(&graph),
            },
            nodes: nodes.collect(),
            project: project.clone(),
            picture: Box::new(picture),
        })
    }

    pub(in crate::editor::view) fn leave_name(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let naming = self.naming();
        let new = naming.is_some_and(|naming| {
            let name = naming.field.read(cx).value();
            let foreign = matches!(
                naming.goal,
                Goal::Package(Want::Dependency, ..) | Goal::Take(_)
            );
            let about = matches!(naming.goal, Goal::Channel(Ask::About | Ask::Category, _));
            let new = naming.old.is_none() && !foreign;
            let new = new && !naming.waits;
            new && (about || !name.trim().is_empty()) && *name != *naming.tried
        });
        if new {
            self.submit_name(window, cx);
        }
        new
    }

    fn name_work(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Option<Work>, String> {
        let Some(naming) = self.naming() else {
            return Ok(None);
        };
        naming.tried = naming.field.read(cx).value().to_string();
        let (text, name) = (naming.tried.trim().to_owned(), title(&naming.tried));
        let work: Work = match &naming.goal {
            Goal::Package(want, owner, card) => {
                let (want, owner, card) = (*want, owner.clone(), card.clone());
                if !text.is_empty() {
                    self.package_named(want, owner, card, text, window, cx);
                }
                return Ok(None);
            }
            Goal::Channel(ask, id) => {
                let (ask, id) = (*ask, id.clone());
                let now = &self.worker.snapshot;
                let text = match ask {
                    Ask::Name => {
                        channel_name(&now.graph, &now.interfaces, &now.broadcasts, &id, &text)?
                    }
                    Ask::Category => tidy(&text),
                    _ => text,
                };
                self.tell_channel(&id, |channel| match ask {
                    Ask::Name => channel.name = text,
                    Ask::About => channel.description = text,
                    _ => channel.category = text,
                });
                self.shut_popup(window, cx);
                return Ok(None);
            }
            Goal::Take(id) => {
                let id = id.clone();
                let seconds = files::seconds(&text);
                let seconds = seconds.ok_or("Give a length, such as 10 s or 1:30.")?;
                self.shut_popup(window, cx);
                self.save_take(id, seconds, cx);
                return Ok(None);
            }
            Goal::Rename(thing) => {
                let (name, thing) = (name?, thing.clone());
                if let Thing::Project(project) = &thing {
                    if name == projects::title(project) {
                        self.shut_popup(window, cx);
                    } else {
                        let project = project.clone();
                        if let Some(field) = self.await_name(window, cx) {
                            cx.emit(TabEvent::Renames(project, name, field));
                        }
                    }
                    return Ok(None);
                }
                let Some((old, path)) = self.named_thing(&thing) else {
                    self.shut_popup(window, cx);
                    return Ok(None);
                };
                let new = name.clone();
                let work = cx.background_spawn(async move {
                    let said = match thing {
                        Thing::Node(_) => nodes::rename(&path, &old, &new)?,
                        Thing::Saved(_) => rename(&path, &new).map(|_| None)?,
                        Thing::Project(_) => None,
                    };
                    Ok(Made::Name(said))
                });
                (name, work)
            }
            Goal::Folder(above) => {
                let name = name?;
                let folder = above.join(&name);
                if !folder.is_absolute() {
                    return Err("Choose a folder first.".into());
                }
                let work = apart(move || {
                    fs::create_dir(&folder).map_err(|error| {
                        let why = match error.kind() {
                            ErrorKind::AlreadyExists => "This name is taken.".into(),
                            ErrorKind::PermissionDenied => {
                                "You may not make anything in this folder.".into()
                            }
                            _ => error.to_string(),
                        };
                        Refusal::Other(format!("Could not make {}. {why}", folder.display()))
                    })?;
                    Ok(Made::Folder(folder))
                });
                let failed = || Err(Refusal::Other("The folder was not made.".into()));
                let work = async move { work.await.unwrap_or_else(failed) };
                (name, cx.background_spawn(work))
            }
            Goal::Save { cards, mains, at } => {
                let (name, cards, main) = (name?, cards.clone(), mains[*at].clone());
                let replace = naming.old.is_some();
                let folder = folder(&self.worker.snapshot.project.root);
                let Some((draft, folder)) = self.draft(&cards, &main, name.clone()).zip(folder)
                else {
                    self.shut_popup(window, cx);
                    return Ok(None);
                };
                let text = if replace {
                    format!("Replaced {name}.")
                } else {
                    let shelf = draft.node.as_deref().unwrap_or(library::OWN);
                    format!("Saved {name}. Find it in the library under {shelf}.")
                };
                let work = cx.background_spawn(async move {
                    let (_, trashed) = save(&folder, draft, replace)?;
                    Ok(Made::Saved(
                        main,
                        Box::new(Note {
                            trashed,
                            ..text.into()
                        }),
                    ))
                });
                (name, work)
            }
        };
        Ok(Some(work))
    }

    fn submit_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let (name, work) = match self.name_work(window, cx) {
            Ok(Some(work)) => work,
            Ok(None) => return,
            Err(trouble) => return self.refuse(trouble),
        };
        let at = self.popup.as_ref().map(|popup| popup.at);
        let field = self.await_name(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let done = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let here = field.is_some_and(|field| this.names_in(field));
                this.named(done, name, here, at, window, cx);
            });
        })
        .detach();
    }

    fn names_in(&mut self, field: EntityId) -> bool {
        self.naming()
            .is_some_and(|naming| naming.field.entity_id() == field)
    }

    fn await_name(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<EntityId> {
        let naming = self.naming()?;
        naming.waits = true;
        let field = naming.field.entity_id();
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(LONG).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.names_in(field) && this.naming().is_some_and(|naming| naming.waits) {
                    this.shut_popup(window, cx);
                }
            });
        })
        .detach();
        Some(field)
    }

    pub(in crate::editor) fn project_named(
        &mut self,
        result: &Result<PathBuf, Refusal>,
        field: EntityId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(gallery) = &self.gallery {
            gallery.update(cx, |gallery, cx| gallery.forget_name(field, cx));
        }
        let here = self.names_in(field);
        if here {
            let done = result
                .as_ref()
                .map(|_| Made::Name(None))
                .map_err(Clone::clone);
            self.named(done, String::new(), true, None, window, cx);
        } else {
            self.look_again(cx);
        }
        here
    }

    fn named(
        &mut self,
        done: Result<Made, Refusal>,
        name: String,
        here: bool,
        at: Option<Pos>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.look_again(cx);
        if let Some(naming) = self.naming().filter(|_| here) {
            naming.waits = false;
            if done.is_ok() {
                self.shut_popup(window, cx);
            }
        }
        match done {
            Ok(Made::Name(said)) => said.into_iter().for_each(|said| self.warn(said.into())),
            Ok(Made::Folder(folder)) if here => self
                .browser
                .update(cx, |browser, cx| browser.made(folder, window, cx)),
            Ok(Made::Folder(_)) => {}
            Ok(Made::Saved(main, note)) => {
                if self.own_name(&main) != Some(&name) {
                    self.worker.queue(Edit::Rename(main, name));
                }
                self.say(at, *note, cx);
            }
            Err(refusal) if here => self.refuse(refusal.text()),
            Err(refusal) => self.refuse_at(None, refusal.text()),
        }
        cx.notify();
    }

    pub(in crate::editor::view) fn ring(&self, naming: &Naming) -> Option<Div> {
        let Goal::Save { mains, at, .. } = &naming.goal else {
            return None;
        };
        let main = mains.get(naming.hover.unwrap_or(*at));
        let main = main.filter(|_| mains.len() > 1)?;
        let routes = &self.worker.snapshot.routes;
        let mut card = main.as_str();
        while !self.here(card) {
            card = routes.home(card)?;
        }
        self.layouts.get(card)?;
        let bounds = self.card_bounds(card).dilate(px(9.));
        let ring = div().rounded(px(12.)).border_3().border_color(rgb(CREAM));
        Some(cards::place(ring, bounds))
    }

    fn notes(&self, cards: &[String], main: &str) -> Vec<String> {
        let (graph, _) = self.cut(cards, false);
        let mut home = main;
        let routes = &self.worker.snapshot.routes;
        while !cards.iter().any(|card| card == home) {
            let Some(up) = routes.home(home) else { break };
            home = up;
        }
        let others = cards.iter().filter(|id| *id != home);
        let names = others.map(|id| match self.definition(id) {
            Some(kind) => kind.metadata.name.clone(),
            None => {
                let group = self.worker.snapshot.graph.group(id);
                group.map_or("a group".into(), |group| group.name.clone())
            }
        });
        let mut notes = vec![];
        if home != main {
            let count = graph.nodes.len() - 1;
            if count > 0 {
                let nodes = words::count(count, "more node");
                notes.push(format!("Brings its group with {nodes}."));
            }
        }
        if let Some(names) = words::all(names, 5) {
            notes.push(format!("Brings {names} along."));
        }
        let (known, new): (Vec<_>, Vec<_>) = self
            .own_nodes(&graph)
            .into_iter()
            .filter(|(_, same)| *same != Some(true))
            .partition(|(_, same)| same.is_some());
        let names = |own: Vec<(Own, _)>| words::all(own.into_iter().map(|(own, _)| own.name), 3);
        if let Some(names) = names(new) {
            notes.push(format!("Puts {names} in the library too."));
        }
        if let Some(names) = names(known) {
            notes.push(format!("Other projects use {names} as the library has it."));
        }
        notes
    }

    pub(in crate::editor::view) fn naming_slip(
        &self,
        naming: &Naming,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let busy = naming.waits;
        if let Some(over) = naming.over {
            let high = over.bounds.size.height;
            let look = |line: Input| {
                let line = line.p_0().text_size(px(over.size));
                line.line_height(high).min_h(high).text_color(rgb(INK))
            };
            let line = written_line(&naming.field, look);
            return div()
                .relative()
                .flex_none()
                .w(over.bounds.size.width)
                .h(high)
                .rounded(px((f32::from(high) / 5.).clamp(4., 10.)))
                .bg(rgb(over.tint))
                .text_color(rgb(INK))
                .font_family(fonts::SLAB)
                .font_weight(fonts::NAME)
                .child(line.absolute().top_0().left(over.inset).right_0())
                .id("naming")
                .into_any_element();
        }
        let name = |id: &str| {
            let kind = self.definition(id);
            kind.map_or(String::new(), |kind| kind.metadata.name.clone())
        };
        let take = match &naming.goal {
            Goal::Take(id) => self.take_for(id),
            _ => None,
        };
        let (heading, choice) = match &naming.goal {
            Goal::Take(_) => (take.as_ref().map(|(title, _)| (*title).to_owned()), None),
            Goal::Rename(_) | Goal::Channel(Ask::Name | Ask::About, _) => (None, None),
            Goal::Channel(_, id) => (None, Some(self.category_list(id, naming, cx))),
            Goal::Folder(_) => (Some("New folder".into()), None),
            Goal::Package(want, owner, _) => (Some(want.title(owner)), None),
            Goal::Save { mains, at, .. } => {
                let group = mains
                    .first()
                    .filter(|id| self.worker.snapshot.graph.group(id).is_some());
                if let [main] = &mains[..] {
                    let heading = match group {
                        Some(_) => "Save group".to_owned(),
                        None => format!("Save as variant of {}", name(main)),
                    };
                    (Some(heading), None)
                } else {
                    let names: Vec<_> = mains.iter().map(|id| name(id)).collect();
                    let numbered = |i: usize| {
                        let mut same = (0..names.len()).filter(|&j| names[j] == names[i]);
                        match same.clone().count() {
                            1 => names[i].clone(),
                            _ => {
                                let place = same.position(|j| j == i).unwrap_or(0) + 1;
                                format!("{} {place}", names[i])
                            }
                        }
                    };
                    let row = |(i, id): (usize, &String)| {
                        let text = match group {
                            Some(_) if self.definition(id).is_none() => "As a group".into(),
                            Some(_) => format!("As variant of {}", numbered(i)),
                            None => numbered(i),
                        };
                        self.main_row(i, id, text, i == *at, group, cx)
                    };
                    let rows: Vec<_> = mains.iter().enumerate().map(row).collect();
                    let list = column()
                        .id("mains")
                        .max_h(px(ROWS * ROW))
                        .overflow_y_scroll()
                        .track_scroll(&naming.scroll)
                        .children(rows);
                    let heading = match group {
                        Some(_) => "Save group",
                        None => "Save as variant of",
                    };
                    (Some(heading.to_owned()), Some(list))
                }
            }
        };
        let taken = naming.old.clone().map(|old| Refusal::Taken(old).text());
        let verb = match &naming.goal {
            _ if busy => "Saving",
            Goal::Rename(_) => "Rename",
            Goal::Channel(Ask::Name, _) => "Rename",
            Goal::Channel(..) | Goal::Take(_) => "Save",
            Goal::Folder(_) => "Make",
            Goal::Package(want, ..) => want.verb(),
            Goal::Save { .. } if naming.old.is_some() => "Replace",
            Goal::Save { .. } => "Save",
        };
        let submit = if busy {
            dead_button(verb)
        } else {
            button(verb, YELLOW, cx, Self::submit_name)
        };
        let browses = matches!(naming.goal, Goal::Package(Want::Dependency, ..));
        let field = field(&naming.field, naming.hint, true, cx).children(browses.then(|| {
            let browse = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                if let Some(naming) = this.naming() {
                    let current = naming.field.read(cx).value().to_string();
                    this.choose_package(current, window, cx);
                }
            };
            icon_button("folder.svg", 14., INK, cx, browse).mr(px(-7.))
        }));
        let submit = submit.h(px(FIELD));
        let steps = [("−", false), ("+", true)].map(|(text, longer)| {
            let press = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.stretch_take(longer, window, cx);
            };
            button(text, CREASE, cx, press).size(px(FIELD)).px_0()
        });
        let steps = take.is_some().then_some(steps).into_iter().flatten();
        let file = take.map(|(_, file)| match file.is_absolute() {
            true => files::full(&file, files::user_folder().as_deref()),
            false => "The cable at File names the file.".into(),
        });
        wide_slip(320.)
            .p(px(12.))
            .children(heading.map(|heading: String| headline(heading).px(px(6.))))
            .children(choice)
            .children(file.map(|file| said(file).px(px(6.))))
            .child(row().gap(px(8.)).child(field).children(steps).child(submit))
            .children(naming.notes.iter().map(|text| said(text).px(px(6.))))
            .children(taken.map(|text| warning(text).px(px(6.))))
            .id("naming")
            .into_any_element()
    }

    fn category_list(
        &self,
        channel: &str,
        naming: &Naming,
        cx: &mut Context<Self>,
    ) -> Part<gpui::Stateful<gpui::Div>> {
        let rows = self.categories().into_iter().enumerate().map(|(at, name)| {
            let (id, category) = (channel.to_owned(), name.clone());
            row()
                .id(at)
                .flex_none()
                .h(px(ROW))
                .px(px(12.))
                .rounded_full()
                .cursor_pointer()
                .hover(|s| s.bg(rgb(CREASE)))
                .child(one_line(bold(name, WORD)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.tell_channel(&id, |channel| channel.category.clone_from(&category));
                        this.shut_popup(window, cx);
                        cx.notify();
                    }),
                )
        });
        let rows: Vec<_> = rows.collect();
        column()
            .id("categories")
            .max_h(px(ROWS * ROW))
            .overflow_y_scroll()
            .track_scroll(&naming.scroll)
            .children(rows)
    }

    fn main_row(
        &self,
        at: usize,
        id: &str,
        text: String,
        chosen: bool,
        whole: Option<&String>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let routes = &self.worker.snapshot.routes;
        let home = routes
            .home(id)
            .filter(|home| Some(*home) != self.open_group())
            .filter(|home| whole.is_none_or(|whole| whole != home));
        let group = home.and_then(|home| self.worker.snapshot.graph.group(home));
        row()
            .id(at)
            .flex_none()
            .h(px(ROW))
            .px(px(12.))
            .gap(px(10.))
            .rounded_full()
            .cursor_pointer()
            .when(!chosen, |s| s.hover(|s| s.bg(rgb(CREASE))))
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                if let Some(naming) = this.naming()
                    && (*over || naming.hover == Some(at))
                {
                    naming.hover = over.then_some(at);
                    cx.notify();
                }
            }))
            .when(chosen, |s| s.bg(rgb(INK)).text_color(rgb(CREAM)))
            .child(one_line(bold(text, WORD)).flex_1())
            .children(group.map(|group| {
                let name = one_line(div().child(group.name.clone())).max_w(px(120.));
                name.text_size(px(SMALL_WORD))
                    .text_color(rgb(if chosen { ASH } else { FADED }))
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(naming) = this.naming()
                        && !naming.waits
                        && let Goal::Save { at: old, .. } = &mut naming.goal
                    {
                        *old = at;
                        this.foresee(true, cx);
                    }
                    cx.notify();
                }),
            )
    }
}

fn by_sense(nodes: &[&str], feeds: &[(&str, &str)]) -> Vec<String> {
    let above = |node: &str| {
        let mut seen: Vec<&str> = vec![node];
        let mut at = 0;
        while let Some(&id) = seen.get(at) {
            for (from, to) in feeds {
                if *to == id && nodes.contains(from) && !seen.contains(from) {
                    seen.push(from);
                }
            }
            at += 1;
        }
        seen.len()
    };
    let mut order: Vec<_> = nodes.iter().map(|id| (above(id), *id)).collect();
    order.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    order.into_iter().map(|(_, id)| id.to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_node_that_the_others_feed_comes_first() {
        let feeds = [("image", "mix"), ("color", "mix"), ("mix", "shader")];
        let order = |nodes: &[&str]| by_sense(nodes, &feeds);
        assert_eq!(
            order(&["color", "mix", "shader", "image"]),
            ["shader", "mix", "color", "image"]
        );
        assert_eq!(order(&["image", "shader"]), ["image", "shader"]);
        let round = [("a", "b"), ("b", "a")];
        assert_eq!(by_sense(&["a", "b"], &round), ["a", "b"]);
    }
}
