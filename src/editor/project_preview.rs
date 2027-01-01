mod cards;
mod store;

use super::{
    Editor,
    catalog::{Kinds, Library},
    stash::Setup,
    tabs::TabEvent,
    view::{
        Faces, pictures,
        sketch::{Matter, Plan},
    },
    worker::Snapshot,
    workspace::Workspace,
};
pub(super) use cards::{Cards, Named, last};
#[cfg(test)]
pub(super) use cards::{pack, unpack};
use gemma::{Picture, PreviewFrame, Shape};
use gemma_shared::Real as _;
use gpui::{AppContext as _, AsyncApp, Context, Task, WeakEntity};
use image::{ExtendedColorType, ImageEncoder as _, RgbaImage, codecs::png, imageops};
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash as _, Hasher as _},
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, RecvTimeoutError},
    },
    time::{Duration, Instant},
};
use store::Store;
pub(super) use store::bounded;

const LARGEST: u64 = 8 << 20;
const ROOM: (u32, u32) = (960, 600);
const MOST: usize = 8;
const TRIES: u32 = 4;
const PATIENCE: Duration = Duration::from_secs(3);
const REST: Duration = Duration::from_millis(1500);

pub(super) fn preview(project: &Path) -> Option<Vec<u8>> {
    Store::open()?.load(project)
}

pub(super) fn extent(project: &Path) -> Option<(u32, u32)> {
    let head = Store::open()?.start(project)?;
    let side = |at: usize| Some(u32::from_be_bytes(head.get(at..at + 4)?.try_into().ok()?));
    let (w, h) = (side(16)?, side(20)?);
    ((1..=ROOM.0).contains(&w) && (1..=ROOM.1).contains(&h)).then_some((w, h))
}

fn stores() -> impl Iterator<Item = Store> {
    [Store::open(), Store::cards()].into_iter().flatten()
}

pub(super) fn copy_preview(from: &Path, to: &Path) {
    for store in stores() {
        let _ = store.save(to, store.load(from).as_deref());
    }
}

pub(super) fn forget_preview(project: &Path) {
    for store in stores() {
        let _ = store.save(project, None);
    }
}

pub(super) fn readable(project: &Path) -> bool {
    bounded(project, LARGEST).is_some_and(|bytes| Workspace::parse(&bytes).is_ok())
}

pub(super) fn plan(project: &Path, faces: &Faces) -> Option<Arc<Plan>> {
    let bytes = bounded(project, LARGEST)?;
    let workspace = Workspace::parse(&bytes).ok()?;
    let mut mark = DefaultHasher::new();
    bytes.hash(&mut mark);
    let kept = cards::kept(project);
    let cards = kept
        .as_ref()
        .and_then(|kept| cards::unpack(kept, &workspace.graph));
    if cards.is_none() {
        let graph = &workspace.graph;
        let configured = graph
            .nodes
            .iter()
            .any(|node| !node.config.is_empty() || !node.args.is_empty());
        if configured || !graph.connections.is_empty() {
            return None;
        }
        return shipped(workspace, mark, faces, false);
    }
    kept.hash(&mut mark);
    sketched(workspace, (Library::new(), cards), mark, faces, false)
}

pub(super) fn group(folder: &Path, faces: &Faces) -> Option<Arc<Plan>> {
    let setup = Setup::read(folder).ok()?;
    let mut mark = DefaultHasher::new();
    setup.text().hash(&mut mark);
    shipped(setup.workspace, mark, faces, true)
}

fn shipped(
    workspace: Workspace,
    mark: DefaultHasher,
    faces: &Faces,
    whole: bool,
) -> Option<Arc<Plan>> {
    let library = faces.shipped(&workspace.graph)?;
    sketched(workspace, (library, None), mark, faces, whole)
}

fn sketched(
    workspace: Workspace,
    (library, cards): (Library, Option<Cards>),
    mut mark: DefaultHasher,
    faces: &Faces,
    whole: bool,
) -> Option<Arc<Plan>> {
    let kinds = Kinds {
        library,
        port_cap: Arc::default(),
        project: Arc::default(),
        cards: cards.map(Arc::new),
    };
    let revisions = faces.revisions(&workspace.graph);
    revisions.hash(&mut mark);
    whole.hash(&mut mark);
    Plan::of(mark.finish(), revisions, whole, || {
        Matter::of(workspace, kinds, faces)
    })
}

fn pictured(shape: &Shape) -> bool {
    match shape {
        Shape::Texture => true,
        _ => shape.item().is_some_and(pictured),
    }
}

pub(super) struct Feeds(Vec<Vec<usize>>);

impl Feeds {
    pub fn of(snapshot: &Snapshot, cards: &[&str]) -> Self {
        let places: HashMap<_, _> = cards.iter().copied().zip(0..).collect();
        let place = |id: &str| {
            let mut around = std::iter::successors(Some(id), |id| snapshot.routes.home(id));
            around.find_map(|id| places.get(id).copied())
        };
        let wires = snapshot.graph.connections.iter().filter_map(|wire| {
            let from = snapshot.routes.source(&wire.from)?;
            Some([&*from.node, &*wire.to.node])
        });
        let mut feeds = vec![vec![]; cards.len()];
        for [from, to] in wires.chain(snapshot.graph.calls(&snapshot.interfaces)) {
            if let Some((from, to)) = place(from).zip(place(to)) {
                feeds[to].push(from);
            }
        }
        Self(feeds)
    }

    pub fn behind(&self, card: usize) -> usize {
        let mut found = vec![false; self.0.len()];
        let (mut count, mut next) = (0, vec![card]);
        while let Some(card) = next.pop() {
            if !std::mem::replace(&mut found[card], true) {
                count += 1;
                next.extend(&self.0[card]);
            }
        }
        count
    }
}

fn results(snapshot: &Snapshot) -> Vec<&str> {
    let nodes = &snapshot.graph.nodes;
    let ids: Vec<_> = nodes.iter().map(|node| &*node.id).collect();
    let feeds = Feeds::of(snapshot, &ids);
    let drawn = |at: &usize| {
        let interface = snapshot.interfaces.get(ids[*at]);
        let mut outputs = interface.into_iter().flat_map(|face| face.outputs.values());
        outputs.any(pictured)
    };
    let mut drawn: Vec<_> = (0..ids.len()).filter(drawn).collect();
    drawn.sort_by_cached_key(|at| Reverse(feeds.behind(*at)));
    drawn.into_iter().map(|at| ids[at]).collect()
}

fn encode(picture: Picture) -> Option<(Vec<u8>, RgbaImage)> {
    let mut picture = RgbaImage::from_raw(picture.width, picture.height, picture.pixels)?;
    let (width, height) = picture.dimensions();
    let scale = (ROOM.0 as f32 / width as f32).min(ROOM.1 as f32 / height as f32);
    if scale < 1. {
        let [width, height] = [width, height].map(|v| ((v as f32 * scale).round() as u32).max(1));
        picture = imageops::thumbnail(&picture, width, height);
    }
    let mut png = vec![];
    let quick = png::CompressionType::Fast;
    png::PngEncoder::new_with_quality(&mut png, quick, png::FilterType::Adaptive)
        .write_image(
            &picture,
            picture.width(),
            picture.height(),
            ExtendedColorType::Rgba8,
        )
        .ok()?;
    Some((png, picture))
}

fn joined(pages: &Receiver<PreviewFrame>) -> Option<PreviewFrame> {
    let mut page = pages.recv_timeout(PATIENCE).ok()?;
    loop {
        match pages.recv_timeout(PATIENCE) {
            Ok(next) => page.join(next),
            Err(RecvTimeoutError::Disconnected) => return Some(page),
            Err(RecvTimeoutError::Timeout) => return None,
        }
    }
}

#[derive(Default)]
pub(super) struct Camera {
    changed: Option<Instant>,
    task: Option<Task<()>>,
}

impl Editor {
    fn develop(
        &self,
        nodes: Vec<&str>,
    ) -> impl FnOnce() -> Option<(Vec<u8>, RgbaImage)> + Send + use<> {
        let nodes: Vec<_> = nodes.into_iter().take(MOST).map(str::to_owned).collect();
        let picture = (!nodes.is_empty()).then(|| self.worker.picture(nodes));
        move || encode(picture?.recv_timeout(PATIENCE).ok()??)
    }

    pub(super) fn portrait(
        &self,
        cards: HashSet<String>,
        main: String,
    ) -> impl FnOnce() -> Option<Vec<u8>> + Send + use<> {
        let main = [main];
        let beyond = self
            .worker
            .snapshot
            .graph
            .behind(&self.worker.snapshot.interfaces, &main);
        let results = results(&self.worker.snapshot);
        let (own, others): (Vec<_>, Vec<_>) =
            results.into_iter().partition(|id| cards.contains(*id));
        let next = others.into_iter().rev().filter(|id| beyond.contains(id));
        let make = self.develop(own.into_iter().chain(next).collect());
        move || Some(make()?.0)
    }

    fn kept_file(&self) -> Option<PathBuf> {
        let worker = &self.worker;
        let ready = worker.sound() && worker.quiet() && !worker.never_loaded() && !worker.unsaved();
        worker.file().filter(|_| ready).map(Path::to_owned)
    }

    pub(super) fn surveys(&self) -> cards::Surveys {
        let layouts = self.layouts.iter();
        let surveys = layouts.filter_map(|(id, own)| Some((id.clone(), own.survey.clone()?)));
        surveys.collect()
    }

    fn keep_cards(&self) -> Option<impl FnOnce() + Send + use<>> {
        let file = self.kept_file()?;
        let interfaces = self.worker.snapshot.interfaces.clone();
        let (written, kinds) = (self.worker.written(), self.worker.named());
        let surveys = self.surveys();
        let pages = self.worker.cards();
        Some(move || {
            if let Ok(file) = file.real()
                && let Some(frame) = joined(&pages)
                && let Some(page) = cards::pack(&written, kinds, &interfaces, &surveys, &frame)
            {
                cards::keep(&file, &page);
            }
        })
    }

    fn keep_picture(&self, store: Store, cx: &mut Context<Self>) -> Option<Task<bool>> {
        let worker = &self.worker;
        let file = self.kept_file()?;
        let cards = self.keep_cards();
        let results = results(&worker.snapshot);
        let blank = results.is_empty();
        let picture = self.develop(results);
        let (send, ready) = futures::channel::oneshot::channel();
        cx.spawn(async move |editor, cx| {
            if let Ok((path, picture)) = ready.await {
                let _ = editor.update(cx, |_, cx| cx.emit(TabEvent::Preview(path, picture)));
            }
        })
        .detach();
        Some(cx.background_spawn(async move {
            let Ok(file) = file.real() else {
                return true;
            };
            let picture = picture();
            let kept = blank || picture.is_some();
            if let Some((bytes, pixels)) = picture {
                let _ = store.save(&file, Some(&bytes));
                let size = pixels.dimensions();
                let mut picture = pictures::developed(pixels.into(), size);
                picture.lessen();
                let _ = send.send((file, picture));
            } else if blank {
                let _ = store.save(&file, None);
            }
            cards.into_iter().for_each(|keep| keep());
            kept
        }))
    }

    pub(super) fn part_with_picture(&mut self, cx: &mut Context<Self>) {
        let due = std::mem::take(&mut self.album).task.is_some();
        let store = Store::open();
        if let Some(keep) = store
            .filter(|_| due)
            .and_then(|store| self.keep_picture(store, cx))
        {
            keep.detach();
        } else if let Some(keep) = self.keep_cards() {
            cx.background_spawn(async { keep() }).detach();
        }
    }

    pub(super) fn picture_later(&mut self, cx: &mut Context<Self>) {
        self.album.changed = Some(Instant::now());
        if self.album.task.is_some() || self.worker.file().is_none() {
            return;
        }
        let Some(store) = Store::open() else { return };
        let work = async move |editor: WeakEntity<Self>, cx: &mut AsyncApp| {
            let mut tries = 0;
            while tries < TRIES {
                cx.background_executor()
                    .timer(REST * 2_u32.pow(tries))
                    .await;
                let keep = editor.update(cx, |editor, cx| {
                    let changed = editor.album.changed.as_ref();
                    let early = changed.is_some_and(|at| at.elapsed() < REST);
                    if early || editor.controls.busy() || editor.drag.is_some() {
                        return Some(None);
                    }
                    editor.album.changed = None;
                    editor.keep_picture(store.clone(), cx).map(Some)
                });
                let Ok(Some(keep)) = keep else { break };
                let Some(keep) = keep else { continue };
                let kept = keep.await;
                let changed = editor.update(cx, |editor, cx| {
                    cx.notify();
                    editor.album.changed.is_some()
                });
                match changed {
                    Err(_) => return,
                    Ok(true) => tries = 0,
                    Ok(false) if kept => break,
                    Ok(false) => tries += 1,
                }
            }
            let _ = editor.update(cx, |editor, _| editor.album.task = None);
        };
        self.album.task = Some(cx.spawn(work));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gemma::Interface;
    use serde_json::json;

    #[test]
    fn a_card_counts_what_leads_to_it_through_groups_and_channels() {
        let workspace = json!({"nodes": {
            "source": {"kind": "own"},
            "group": {
                "inputs": {"a": "source.out"},
                "outputs": {"b": "inner.out"},
                "nodes": {"inner": {"kind": "own", "inputs": {"in": "in.a"}}},
            },
            "shown": {"kind": "own", "inputs": {"in": "group.b"}},
            "sender": {"kind": "own"},
        }});
        let graph = Workspace::parse(workspace.to_string().as_bytes())
            .unwrap()
            .graph;
        let spec = |id: &str| {
            let (key, sends) = if id == "sender" {
                ("out", true)
            } else {
                ("inbox", false)
            };
            let channels = matches!(id, "sender" | "shown").then(|| (key.to_owned(), sends));
            let ports = |port: &str| [(port.to_owned(), Shape::Any)].into();
            Interface {
                channels: channels.into_iter().collect(),
                config: [(key.to_owned(), json!("channel:Wall"))].into(),
                inputs: ports("in"),
                outputs: ports("out"),
                ..Interface::default()
            }
        };
        let nodes = graph.nodes.iter();
        let nodes = nodes
            .map(|node| (node.id.clone(), Arc::new(spec(&node.id))))
            .collect();
        let snapshot = Snapshot::of(graph, nodes, Arc::default(), Arc::default())
            .ok()
            .unwrap();
        let cards = ["source", "group", "shown", "sender"];
        let feeds = Feeds::of(&snapshot, &cards);
        assert_eq!([0, 1, 2, 3].map(|card| feeds.behind(card)), [1, 2, 4, 1]);
    }
}
