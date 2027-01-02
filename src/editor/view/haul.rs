use super::files::folder::{self, Kind};
use super::*;
use crate::editor::{
    catalog::{Library, NodeKind},
    clipboard::Aim,
    controls::Target,
    disk::{PATIENCE, SILENT, apart, each, guard},
    document::Refusal,
    projects::{self, USUAL},
    surface::Press,
    tabs::TabEvent,
    workspace::{MISSING, NO_PROJECT, Workspace},
};
use futures::{
    FutureExt as _,
    future::{LocalBoxFuture, Shared},
};
use gemma::words;
use gpui::{DragMoveEvent, ExternalPaths, FileDropEvent, Task};
use serde_json::json;
use std::{
    io::Read as _,
    path::{Path, PathBuf},
    process::Stdio,
};
use url::Url;

const ABREAST: usize = 4;
const CUT_SHORT: &str = "Not all files arrived. Drop fewer at once, or their folder.";

pub(in crate::editor) struct Haul {
    paths: Vec<PathBuf>,
    found: Shared<LocalBoxFuture<'static, Rc<Found>>>,
    _hover: Task<()>,
    card: Option<String>,
}

impl Haul {
    pub(super) fn card(&self) -> Option<&str> {
        self.card.as_deref()
    }
}

#[derive(Default)]
pub(in crate::editor) struct Found {
    files: Vec<Item>,
    loss: Option<&'static str>,
}

struct Item {
    path: PathBuf,
    folder: bool,
    project: Option<projects::Target>,
    group: Option<&'static str>,
    detected: Option<PathBuf>,
}

impl Found {
    fn of(paths: Vec<PathBuf>) -> Self {
        let count = paths.len();
        let answers = each(paths, PATIENCE, Item::of);
        let silent = answers.iter().any(Option::is_none);
        let files: Vec<_> = answers.into_iter().flatten().flatten().collect();
        let loss = (files.len() < count).then_some(match (files.is_empty(), silent) {
            (true, true) => SILENT,
            (true, false) => MISSING,
            (false, _) => CUT_SHORT,
        });
        Self { files, loss }
    }

    pub async fn look(paths: Vec<PathBuf>) -> Self {
        apart(|| Self::of(paths)).await.unwrap_or_default()
    }

    fn project(&self) -> Option<&projects::Target> {
        self.files.iter().find_map(|file| file.project.as_ref())
    }
}

fn presses(kind: &NodeKind) -> Vec<Press> {
    let mut found = vec![];
    kind.display.visit(&mut |part| {
        if let Some(press @ (Press::File { .. } | Press::Folder { .. })) = &part.press {
            found.push(press.clone());
        }
    });
    found
}

fn media(path: &Path) -> Option<&'static str> {
    let mut child = gemma::helper("gemma-film")
        .arg("identify")
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let _alive = guard(child).ok()?;
    let mut kind = String::new();
    out.read_to_string(&mut kind).ok()?;
    match kind.trim() {
        "film" => Some("Films"),
        "sound" => Some("Sounds"),
        "image" => Some("Images"),
        _ => None,
    }
}

fn wishes(presses: &[Press]) -> Option<String> {
    let mut names = vec![];
    for press in presses {
        match press {
            Press::File { filters, .. } if filters.is_empty() => names.push("files".into()),
            Press::File { filters, .. } => {
                names.extend(filters.iter().map(|(name, _)| name.to_lowercase()));
            }
            _ => names.push("a folder".into()),
        }
    }
    names.dedup();
    words::list(names, 3)
}

pub(in crate::editor) fn listed(text: &str) -> Option<Vec<PathBuf>> {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let paths = lines.map(|line| match line.strip_prefix("file:") {
        Some(_) => Url::parse(line).ok()?.to_file_path().ok(),
        None => Some(PathBuf::from(line)).filter(|path| path.is_absolute()),
    });
    let paths: Vec<_> = paths.collect::<Option<_>>()?;
    (!paths.is_empty()).then_some(paths)
}

impl Item {
    fn of(path: &Path) -> Option<Self> {
        let kind = folder::look(path, true)?.kind;
        let folder = kind.is_folder();
        let project = match kind {
            Kind::Project { folder: true } => Some(path.join(USUAL)),
            Kind::Project { folder: false } => Some(path.to_owned()),
            Kind::Lost | Kind::Silent => return None,
            _ => None,
        };
        let content = if !folder && matches!(kind, Kind::File) {
            crate::file_kinds::detect(path, media)
        } else {
            None
        };
        Some(Self {
            path: path.to_owned(),
            folder,
            project: project.and_then(projects::Target::read),
            group: content.and_then(|(_, group)| group),
            detected: content.map(|(ending, _)| path.with_extension(ending)),
        })
    }

    fn key(&self, kind: &NodeKind) -> Option<(usize, String)> {
        let presses = presses(kind);
        let keys = presses.iter().filter_map(|press| {
            let place =
                press.wish_for(self.detected.as_deref().unwrap_or(&self.path), self.folder)?;
            Some((place, press.binding()?.to_owned()))
        });
        keys.min_by_key(|(place, _)| *place)
    }

    fn taker<'a>(&self, library: &'a Library) -> Option<(&'a String, &'a NodeKind, String)> {
        let kinds = library
            .iter()
            .filter(|(_, kind)| kind.listed && kind.rejected.is_none());
        let takers = kinds.filter_map(|(id, kind)| {
            if let Some(group @ ("Images" | "Films" | "Sounds")) = self.group {
                for press in presses(kind) {
                    if let Press::File { ref filters, .. } = press
                        && filters.iter().any(|(name, _)| name == group)
                    {
                        return Some(((false, 0), (id, &**kind, press.binding()?.to_owned())));
                    }
                }
            }
            let (place, key) = self.key(kind)?;
            let amiss = match self.group {
                Some(group @ ("Scans" | "Models")) => {
                    let models = presses(kind).iter().any(|press| matches!(press,
                        Press::File { filters, .. } if filters.iter().any(|(name, _)| name == "Models")
                    ));
                    models != (group == "Models")
                }
                _ => true,
            };
            Some(((amiss, place), (id, &**kind, key)))
        });
        takers
            .min_by_key(|(place, _)| *place)
            .map(|(_, taker)| taker)
    }

    fn name(&self) -> String {
        let name = self.path.file_name().unwrap_or(self.path.as_os_str());
        format!("“{}”", name.to_string_lossy())
    }
}

fn unwanted<'a>(files: impl IntoIterator<Item = &'a Item>) -> Option<String> {
    let names = words::list(files.into_iter().map(Item::name), 3)?;
    Some(format!("No node takes {names}."))
}

impl Editor {
    pub(super) fn haulage(cx: &mut Context<Self>) -> impl IntoElement + use<> {
        gpui::div()
            .absolute()
            .size_full()
            .on_drag_move(
                cx.listener(|this, e: &DragMoveEvent<ExternalPaths>, window, cx| {
                    if e.event.position.x >= this.canvas_size(window).width {
                        return this.let_haul_go(cx);
                    }
                    if !this.hidden && !ways::lead(cx) {
                        let paths = e.drag(cx).0.to_vec();
                        this.haul_over(paths, e.event.position, cx);
                    }
                }),
            )
            .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                if ways::lead(cx) {
                    return this.let_haul_go(cx);
                }
                this.keep_haul(dropped.0.to_vec(), cx);
                this.drop_haul(window, cx);
            }))
            .on_file_drop_exit(cx.listener(|this, _: &FileDropEvent, _, cx| {
                this.let_haul_go(cx);
            }))
    }

    fn let_haul_go(&mut self, cx: &mut Context<Self>) {
        if self.haul.take().is_some() {
            self.drop_remark();
            cx.notify();
        }
    }

    fn keep_haul(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let known = self.haul.as_ref();
        if known.is_some_and(|haul| haul.paths == paths) {
            return;
        }
        let found = Found::look(paths.clone())
            .map(Rc::new)
            .boxed_local()
            .shared();
        let hover = found.clone();
        let task = cx.spawn(async move |this, cx| {
            hover.await;
            let _ = this.update(cx, |this, cx| {
                this.aim_haul(cx);
                cx.notify();
            });
        });
        self.haul = Some(Haul {
            paths,
            found,
            _hover: task,
            card: None,
        });
    }

    pub(super) fn hauls_to(&self, id: &str) -> bool {
        let haul = self.haul.as_ref();
        haul.is_some_and(|haul| haul.card.as_deref() == Some(id))
    }

    fn takes_files(&self, cx: &gpui::App) -> bool {
        self.canvas_shown(cx)
            && self.drag.is_none()
            && self.wire_source.is_none()
            && self.film.is_none()
            && self.raised(cx) == 0.
    }

    pub(in crate::editor) fn brings_project(&self) -> bool {
        let found = self.haul.as_ref().and_then(|haul| haul.found.peek());
        self.at_home() && found.is_some_and(|found| found.project().is_some())
    }

    fn haul_over(&mut self, paths: Vec<PathBuf>, at: Pos, cx: &mut Context<Self>) {
        if self.at_home() {
            return self.keep_haul(paths, cx);
        }
        if !self.takes_files(cx) {
            return;
        }
        self.keep_haul(paths, cx);
        self.pointer = at;
        self.aim_haul(cx);
    }

    fn aim_haul(&mut self, cx: &mut Context<Self>) {
        let found = self.haul.as_ref().and_then(|haul| haul.found.peek());
        let Some(found) = found.filter(|_| self.takes_files(cx)) else {
            return;
        };
        let at = self.pointer;
        let (card, refusal) = match self.slot_at(found, at) {
            Ok(target) => (target.map(|target| target.node), None),
            Err(refusal) => (None, Some(refusal)),
        };
        let told = self.drop_remark();
        let Some(haul) = &mut self.haul else { return };
        let moved = haul.card != card;
        haul.card = card;
        if moved || told || refusal.is_some() {
            cx.notify();
        }
        if let Some(refusal) = refusal {
            self.refuse_at(at, refusal);
        }
    }

    fn slot_at(&self, found: &Found, at: Pos) -> Result<Option<Target>, Refusal> {
        if found.files.is_empty() {
            return Err(found.loss.unwrap_or(MISSING).into());
        }
        let card = self.node_at(at).map(|(id, _)| id);
        match card.filter(|id| !self.is_end(id)) {
            Some(id) => self.slot(id, &found.files).map(Some),
            None => {
                let library = &self.worker.library;
                let mut files = found.files.iter();
                if files.any(|file| file.taker(library).is_some()) {
                    return Ok(None);
                }
                Err(unwanted(&found.files).unwrap_or_default().into())
            }
        }
    }

    fn slot(&self, id: &str, files: &[Item]) -> Result<Target, Refusal> {
        let refuse = |text: String| Refusal {
            text,
            cards: vec![id.into()],
        };
        let Some(kind) = self.node_definition(id) else {
            let group = self.worker.snapshot.graph.group(id);
            let name = group.map_or("This", |group| group.name.as_str());
            return Err(refuse(format!("{name} takes no files.")));
        };
        let name = &kind.metadata.name;
        let presses = presses(kind);
        let Some(wishes) = wishes(&presses) else {
            return Err(refuse(format!("{name} takes no files.")));
        };
        let Some((_, key)) = files.first().and_then(|file| file.key(kind)) else {
            return Err(refuse(format!("{name} takes {wishes}.")));
        };
        if files.len() > 1 {
            let thing = if files[0].folder { "folder" } else { "file" };
            return Err(refuse(format!("{name} takes one {thing}.")));
        }
        let target = Target::new(id, &key);
        let socket = Socket {
            endpoint: Endpoint {
                node: id.into(),
                port: key.clone(),
            },
            input: true,
        };
        if socket.wired(&self.worker.snapshot) {
            let spec = self.worker.snapshot.interfaces.get(id);
            let port = spec.map_or(key, |spec| spec.name(true, &socket.endpoint.port));
            return Err(refuse(format!("{name} gets {port} from a cable.")));
        }
        Ok(target)
    }

    fn drop_haul(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = window.mouse_position();
        let Some(haul) = self.haul.take() else {
            return;
        };
        cx.notify();
        if let Some(found) = haul.found.peek() {
            return self.land_haul(found, at, window, cx);
        }
        cx.spawn_in(window, async move |this, cx| {
            let found = haul.found.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.land_haul(&found, at, window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn land_haul(&mut self, found: &Found, at: Pos, window: &mut Window, cx: &mut Context<Self>) {
        if self.hidden {
            return;
        }
        if self.at_home() {
            match found.project() {
                Some(path) => cx.emit(TabEvent::Goes(path.clone())),
                None => self.refuse_at(at, found.loss.unwrap_or(NO_PROJECT)),
            }
            return;
        }
        if !self.takes_files(cx) {
            return;
        }
        let slot = self.slot_at(found, at);
        self.drop_all();
        self.act_at(at);
        self.begin_step();
        self.focus.focus(window, cx);
        match slot {
            Err(refusal) => self.refuse(refusal),
            Ok(Some(target)) => self.set_path(
                target,
                found.files[0].path.clone(),
                found.files[0].folder,
                cx,
            ),
            Ok(None) => self.add_files(found, Some(at), window.viewport_size()),
        }
    }

    pub(super) fn open_media(&mut self, path: PathBuf, window: &Window, cx: &mut Context<Self>) {
        let view = window.viewport_size();
        cx.spawn(async move |this, cx| {
            let found = Found::look(vec![path]).await;
            let _ = this.update(cx, |this, cx| {
                this.add_files(&found, None, view);
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::editor) fn add_files(
        &mut self,
        found: &Found,
        aim: Option<Pos>,
        view: gpui::Size<Pixels>,
    ) {
        let library = &self.worker.library;
        let mut nodes = serde_json::Map::new();
        let mut left = vec![];
        let wide = (found.files.len() as f32).sqrt().ceil() as usize;
        let wide = wide.max(ABREAST);
        let (mut at, mut foot) = (Pos::default(), px(0.));
        for file in &found.files {
            let Some((id, kind, key)) = file.taker(library) else {
                left.push(file);
                continue;
            };
            if nodes.len().is_multiple_of(wide) {
                (at.x, at.y) = (px(0.), foot);
            }
            let room = self.library_layouts.get(id).map(CardLayout::footprint);
            let room = room.unwrap_or_default();
            let place = at - room.origin;
            let place = [f32::from(place.x), f32::from(place.y)];
            let Some(name) = file.path.to_str() else {
                left.push(file);
                continue;
            };
            let path = gemma::address::file(name, file.folder);
            let map = if kind.metadata.args.contains_key(&key) {
                "args"
            } else {
                "values"
            };
            nodes.insert(
                nodes.len().to_string(),
                json!({"kind": kind.stem, "at": place, map: {key: path}}),
            );
            at.x += room.size.width + px(GRID);
            foot = foot.max(at.y + room.size.height + px(GRID));
        }
        let refusal = unwanted(left).or_else(|| found.loss.map(str::to_owned));
        if !nodes.is_empty() {
            let name = if nodes.len() == 1 {
                "add file"
            } else {
                "add files"
            };
            let clip = json!({"nodes": nodes});
            match Workspace::parse(clip.to_string().as_bytes()) {
                Ok(clip) => self.bring(name, clip, vec![], Aim::At(self.aim(aim, view))),
                Err(error) => return self.refuse(error),
            }
        }
        if let Some(refusal) = refusal {
            self.refuse(refusal);
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::path::Path;

    #[test]
    fn a_clipboard_of_nothing_but_whole_paths_names_files() {
        let paths = |list: &[&str]| Some(list.iter().map(PathBuf::from).collect::<Vec<_>>());
        assert_eq!(
            listed("file:///a/one%20two.png\r\n/b/ü.csv\n"),
            paths(&["/a/one two.png", "/b/ü.csv"])
        );
        for text in ["", "a.png", "/a/one.png and more\nb", "https://a.org/a.png"] {
            assert_eq!(listed(text), None, "{text}");
        }
    }

    #[test]
    fn a_drop_keeps_data_files_and_finds_the_project_among_them() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("package.json");
        let project = root.path().join("Scene.JSON");
        std::fs::write(&data, "{}").unwrap();
        std::fs::write(&project, r#"{"nodes":{}}"#).unwrap();
        let found = Found::of(vec![data.clone(), project.clone()]);
        let dragged = found.project().unwrap();
        assert_eq!(dragged.path, project);
        dragged.check().unwrap();
        std::fs::rename(&project, root.path().join("old.json")).unwrap();
        std::fs::write(&project, r#"{"nodes":{}}"#).unwrap();
        assert!(dragged.check().is_err());
        assert_eq!(found.files[0].path, data);
    }

    #[test]
    fn a_file_goes_where_its_ending_is_named_first() {
        let press = |list: Value| -> Press {
            serde_json::from_value(json!({"type": "file", "binding": "path", "filters": list}))
                .unwrap()
        };
        let films = press(json!([["Films", ["mp4", "webm"]]]));
        let sounds = press(json!([["Texts", ["txt"]], ["Sounds", ["wav", "MP4"]]]));
        let any = press(json!([]));
        let folder = Press::Folder {
            binding: "path".into(),
        };
        let all = [&films, &sounds, &any, &folder];
        let places = |path, folder| all.map(|press| press.wish_for(Path::new(path), folder));
        assert_eq!(
            places("a.mp4", false),
            [Some(0), Some(1), Some(usize::MAX), None]
        );
        assert_eq!(
            places("README", false),
            [None, None, Some(usize::MAX), None]
        );
        assert_eq!(places("a.mp4", true), [None, None, None, Some(0)]);
    }
}
