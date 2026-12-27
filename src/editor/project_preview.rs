mod cards;
mod store;

use super::{Editor, tabs::TabEvent, view::pictures, worker::Snapshot, workspace::Workspace};
pub(super) use cards::{Cards, last};
#[cfg(test)]
pub(super) use cards::{pack, unpack};
use gemma::{Node, Picture, Shape};
use gemma_shared::Real as _;
use gpui::{AppContext as _, AsyncApp, Context, Task, WeakEntity};
use image::{ExtendedColorType, ImageEncoder as _, RgbaImage, codecs::png, imageops};
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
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

pub(super) fn contents(project: &Path) -> Option<Workspace> {
    Workspace::parse(&bounded(project, LARGEST)?).ok()
}

fn pictured(shape: &Shape) -> bool {
    match shape {
        Shape::Texture => true,
        _ => shape.item().is_some_and(pictured),
    }
}

fn results(snapshot: &Snapshot) -> Vec<&str> {
    let mut feeds: HashMap<&str, Vec<&str>> = HashMap::new();
    for wire in &snapshot.graph.connections {
        if let Some(from) = snapshot.routes.source(&wire.from) {
            feeds.entry(&wire.to.node).or_default().push(&from.node);
        }
    }
    let behind = |id: &&str| {
        let mut found = HashSet::from([*id]);
        let mut next = vec![*id];
        while let Some(id) = next.pop() {
            let feeds = feeds.get(id).into_iter().flatten();
            next.extend(feeds.filter(|id| found.insert(id)));
        }
        Reverse(found.len())
    };
    let drawn = |node: &&Node| {
        let interface = snapshot.interfaces.get(&node.id);
        let mut outputs = interface.into_iter().flat_map(|face| face.outputs.values());
        outputs.any(pictured)
    };
    let nodes = snapshot.graph.nodes.iter().filter(drawn);
    let mut nodes: Vec<_> = nodes.map(|node| &*node.id).collect();
    nodes.sort_by_cached_key(behind);
    nodes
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

#[derive(Default)]
pub(super) struct Camera {
    changed: Option<Instant>,
    task: Option<Task<()>>,
    edition: u64,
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

    fn keep_cards(&self) -> Option<impl FnOnce() + Send + use<>> {
        let file = self.kept_file()?;
        let interfaces = self.worker.snapshot.interfaces.clone();
        let written = self.worker.written();
        let frame = self.worker.cards();
        Some(move || {
            if let Ok(file) = file.real()
                && let Ok(frame) = frame.recv_timeout(PATIENCE)
            {
                cards::keep(&file, &written, &interfaces, &frame);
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

    pub(super) fn edition(&self) -> u64 {
        self.album.edition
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
                    editor.album.edition += u64::from(kept);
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
