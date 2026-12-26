use super::*;
use crate::editor::{
    catalog::{Library, NodeKind},
    clipboard::Aim,
    controls::Target,
    disk::{PATIENCE, each},
    document::Refusal,
    projects::USUAL,
    surface::Press,
    tabs::TabEvent,
    workspace::{MISSING, NO_PROJECT, Workspace, visit_presses},
};
use gemma::words;
use gpui::{DragMoveEvent, ExternalPaths, FileDropEvent};
use serde_json::json;
use std::path::PathBuf;
use url::Url;

const ABREAST: usize = 4;
const CUT_SHORT: &str = "Not all files arrived. Drop fewer at once, or their folder.";

#[derive(Default)]
pub(in crate::editor) struct Haul {
    paths: Vec<PathBuf>,
    files: Vec<Item>,
    project: Option<PathBuf>,
    missing: bool,
    card: Option<String>,
}

struct Item {
    path: PathBuf,
    folder: bool,
}

impl Haul {
    fn of(paths: Vec<PathBuf>) -> Self {
        let look = |path: &PathBuf| path.metadata().map(|found| found.is_dir()).ok();
        let seen = each(paths.clone(), PATIENCE, look, || true);
        let known = paths.iter().cloned().zip(seen);
        let files: Vec<_> = known.map(|(path, seen)| Some((path, seen??))).collect();
        let missing = files.iter().any(Option::is_none);
        let files = files.into_iter().flatten();
        let files: Vec<_> = files.map(|(path, folder)| Item { path, folder }).collect();
        Self {
            paths,
            project: files.iter().find_map(Item::project),
            files,
            missing,
            card: None,
        }
    }

    pub fn written(text: &str) -> Option<Self> {
        let haul = Self::of(listed(text)?);
        (!haul.files.is_empty()).then_some(haul)
    }

    fn loss(&self) -> Option<&'static str> {
        let text = if self.files.is_empty() {
            MISSING
        } else {
            CUT_SHORT
        };
        self.missing.then_some(text)
    }
}

fn presses(kind: &NodeKind) -> Vec<Press> {
    let mut found = vec![];
    visit_presses(&kind.display.widgets, &mut |press| {
        if let Press::File { .. } | Press::Folder { .. } = press {
            found.push(press.clone());
        }
    });
    found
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

fn listed(text: &str) -> Option<Vec<PathBuf>> {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let paths = lines.map(|line| match line.strip_prefix("file:") {
        Some(_) => Url::parse(line).ok()?.to_file_path().ok(),
        None => Some(PathBuf::from(line)).filter(|path| path.is_absolute()),
    });
    let paths: Vec<_> = paths.collect::<Option<_>>()?;
    (!paths.is_empty()).then_some(paths)
}

impl Item {
    fn project(&self) -> Option<PathBuf> {
        if self.folder {
            let within = self.path.join(USUAL);
            return within.is_file().then_some(within);
        }
        let ending = self.path.extension()?;
        (ending == "json").then(|| self.path.clone())
    }

    fn key(&self, kind: &NodeKind) -> Option<(usize, String)> {
        let presses = presses(kind);
        let keys = presses.iter().filter_map(|press| {
            let place = press.wish_for(&self.path, self.folder)?;
            Some((place, press.binding()?.to_owned()))
        });
        keys.min_by_key(|(place, _)| *place)
    }

    fn taker<'a>(&self, library: &'a Library) -> Option<(&'a String, &'a NodeKind, String)> {
        let kinds = library
            .iter()
            .filter(|(_, kind)| kind.listed && kind.rejected.is_none());
        let takers = kinds.filter_map(|(id, kind)| {
            let (place, key) = self.key(kind)?;
            Some((place, (id, &**kind, key)))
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
                cx.listener(|this, e: &DragMoveEvent<ExternalPaths>, _, cx| {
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
                this.keep_haul(dropped.0.to_vec());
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

    fn keep_haul(&mut self, paths: Vec<PathBuf>) -> bool {
        let known = self.haul.as_ref();
        let anew = known.is_none_or(|haul| haul.paths != paths);
        if anew {
            self.haul = Some(Haul::of(paths));
        }
        anew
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
            && self.raised(Instant::now(), cx) == 0.
    }

    pub(in crate::editor) fn brings_project(&self) -> bool {
        let haul = self.haul.as_ref();
        self.at_home() && haul.is_some_and(|haul| haul.project.is_some())
    }

    fn haul_over(&mut self, paths: Vec<PathBuf>, at: Pos, cx: &mut Context<Self>) {
        if self.at_home() {
            if self.keep_haul(paths) {
                cx.notify();
            }
            return;
        }
        if !self.takes_files(cx) {
            return;
        }
        self.keep_haul(paths);
        self.pointer = at;
        let found = self.slot_at(at);
        let (card, refusal) = match found {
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

    fn slot_at(&self, at: Pos) -> Result<Option<Target>, Refusal> {
        let Some(haul) = &self.haul else {
            return Ok(None);
        };
        if haul.files.is_empty() {
            return Err(MISSING.into());
        }
        let card = self.node_under(at);
        match card.filter(|id| !self.is_end(id)) {
            Some(id) => self.slot(id, &haul.files).map(Some),
            None if self.panel_up() => Ok(None),
            None => {
                let library = &self.worker.library;
                let mut files = haul.files.iter();
                if files.any(|file| file.taker(library).is_some()) {
                    return Ok(None);
                }
                Err(unwanted(&haul.files).unwrap_or_default().into())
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
        let found = self.slot_at(at);
        let Some(mut haul) = self.haul.take() else {
            return;
        };
        cx.notify();
        if self.at_home() {
            match haul.project {
                Some(path) => cx.emit(TabEvent::Goes(path)),
                None => self.refuse_at(at, NO_PROJECT),
            }
            return;
        }
        if !self.takes_files(cx) {
            return;
        }
        self.drop_all();
        self.act_at(at);
        self.begin_step();
        self.focus.focus(window, cx);
        match found {
            Err(refusal) => self.refuse(refusal),
            Ok(Some(target)) => self.set_path(target, haul.files.remove(0).path, cx),
            Ok(None) if self.panel_up() => {}
            Ok(None) => self.add_files(haul, Some(at), window.viewport_size()),
        }
    }

    pub(in crate::editor) fn add_files(
        &mut self,
        haul: Haul,
        aim: Option<Pos>,
        view: gpui::Size<Pixels>,
    ) {
        let library = &self.worker.library;
        let (mut nodes, mut positions) = (vec![], serde_json::Map::new());
        let mut left = vec![];
        let wide = (haul.files.len() as f32).sqrt().ceil() as usize;
        let wide = wide.max(ABREAST);
        let (mut at, mut foot) = (Pos::default(), px(0.));
        for file in &haul.files {
            let Some((id, kind, key)) = file.taker(library) else {
                left.push(file);
                continue;
            };
            if nodes.len() % wide == 0 {
                (at.x, at.y) = (px(0.), foot);
            }
            let room = self.library_layouts.get(id).map(CardLayout::footprint);
            let room = room.unwrap_or_default();
            let name = nodes.len().to_string();
            let place = at - room.origin;
            positions.insert(
                name.clone(),
                json!([f32::from(place.x), f32::from(place.y)]),
            );
            let path = file.path.to_string_lossy();
            nodes.push(json!({"id": name, "kind": kind.stem, "config": {key: path}}));
            at.x += room.size.width + px(GRID);
            foot = foot.max(at.y + room.size.height + px(GRID));
        }
        let refusal = unwanted(left).or_else(|| haul.loss().map(str::to_owned));
        if !nodes.is_empty() {
            let name = if nodes.len() == 1 {
                "add file"
            } else {
                "add files"
            };
            let clip = json!({"graph": {"nodes": nodes}, "layout": {"positions": positions}});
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
