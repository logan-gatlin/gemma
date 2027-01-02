pub(super) mod draft;
pub(super) mod packages;
mod surface;

use super::{
    writing::{Writing, Written},
    *,
};
use crate::editor::{
    buffer,
    catalog::{Destination, NodeKind, node_at},
    controls::{Entry, Field, Input, Target},
    display::{Blank, CodeError, Language, LongText, Page, Paper, Piece},
    layout::{PREVIEW_FOOTER, PREVIEW_LINE_HEIGHT, PREVIEW_PADDING, SHEET_STACK, TextField},
    sources::path_of,
};
use draft::{Draft, DraftEvent, Title, on_disk};
use gpui::{App, Entity, Focusable, StyledText};
use gpui_component::input::{self, InputState};
use gpui_component::scroll::{Scrollbar, ScrollbarHandle, ScrollbarMode};
use std::{
    cell::Cell,
    collections::BTreeMap,
    iter,
    ops::Range,
    path::{Path, PathBuf},
    rc::Rc,
};
use surface::Shown;
pub(in crate::editor) use surface::Surface as Leaf;
pub(super) use surface::change_font_size;

const WRONG: u32 = 0xb92a1a;

const STARTERS: [(&str, &str); 3] = [
    (
        "Source",
        r#"type Row = { value: number };

export default class {
  static meta = { name: "New node" };

  value = 1;

  execute({ value }: Row): Row {
    return { value };
  }
}
"#,
    ),
    (
        "Transform",
        r#"type Row = { value: number; factor: number };
type Result = { result: number };

export default class {
  static meta = { name: "New node" };

  factor = 2;

  execute({ value, factor }: Row): Result {
    return { result: value * factor };
  }
}
"#,
    ),
    (
        "Animated",
        r#"type Result = { value: number };

export default class {
  static meta = { name: "New node" };

  execute(): Result {
    const seconds = performance.now() / 1000;
    return { value: Math.sin(seconds) };
  }
}
"#,
    ),
];

#[derive(Default)]
pub(in crate::editor) struct Authoring {
    opening: Option<gpui::Task<()>>,
    hand_opening: bool,
    pub(in crate::editor) created: Option<String>,
    abandoned: bool,
    packages: packages::State,
    draft: Option<Entity<Draft>>,
    history: Vec<Entity<Draft>>,
    restore: bool,
}

impl Authoring {
    pub(super) fn close_sign(&self, cx: &App) -> Option<Pos> {
        let close = self.draft.as_ref()?.read(cx).close.get();
        (!close.is_empty()).then(|| close.center())
    }

    pub(in crate::editor) fn copy_sign(&self, card: &str, cx: &App) -> Option<Pos> {
        let draft = self.draft.as_ref()?.read(cx);
        let button = draft.copy.get();
        (draft.card.as_deref() == Some(card) && !draft.writable() && !button.is_empty())
            .then(|| button.center())
    }

    pub(in crate::editor) fn editing(&self) -> bool {
        self.draft.is_some()
    }

    pub(in crate::editor) fn start_page(&mut self) -> bool {
        if self.draft.is_some() || self.opening.is_some() || self.abandoned {
            return false;
        }
        self.created = None;
        self.hand_opening = true;
        true
    }

    pub(in crate::editor) fn write_page(
        &self,
        existing: Option<(&Target, &str)>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Editor>,
    ) -> Option<Result<gpui::EntityId, String>> {
        let page = self.draft.as_ref()?;
        let draft = page.read(cx);
        let matches = match (&draft.destination, existing) {
            (Destination::New, None) => true,
            (Destination::Text(own), Some((target, _))) => own == target,
            (Destination::File { expected: None, .. }, _) => {
                return Some(Err("The node file is missing.".into()));
            }
            (Destination::File { .. }, Some((target, _))) => {
                draft.card.as_ref() == Some(&target.node)
            }
            _ => false,
        };
        if draft.hand.is_none()
            || !matches
            || !draft.writable()
            || !draft.can_edit()
            || draft.buffer.dirty()
            || existing.is_some_and(|(_, old)| draft.buffer.text != old)
        {
            return Some(Err("The page changed. Use `look` before writing it.".into()));
        }
        page.update(cx, |draft, cx| draft.replace_all(text, window, cx));
        Some(Ok(page.entity_id()))
    }

    pub(in crate::editor) fn page_result(
        &self,
        id: gpui::EntityId,
        cx: &mut Context<Editor>,
    ) -> Option<Result<(), String>> {
        let Some(page) = &self.draft else {
            return Some(Ok(()));
        };
        if page.entity_id() != id {
            return Some(Err("Another page opened.".into()));
        }
        if page.read(cx).checking() {
            return None;
        }
        Some(Err(page.update(cx, |draft, cx| draft.refused(cx))))
    }

    pub(in crate::editor) fn follow_files(&self, cx: &mut Context<Editor>) {
        for draft in self.history.iter().chain(&self.draft) {
            draft.update(cx, |draft, cx| draft.follow(cx));
        }
    }

    pub(super) fn report(&self) -> Option<&String> {
        self.packages.report.as_ref()
    }

    pub(super) fn drop_report(&mut self) -> bool {
        self.packages.report.take().is_some()
    }

    pub(in crate::editor) fn refocus(&mut self) {
        self.restore = true;
    }

    pub(super) fn checking(&self, cx: &gpui::App) -> bool {
        self.draft.as_ref().is_some_and(|d| d.read(cx).checking())
    }

    pub(super) fn unapplied(&self, cx: &gpui::App) -> Vec<(gpui::EntityId, usize)> {
        let drafts = self.history.iter().chain(&self.draft);
        drafts
            .filter(|draft| draft.read(cx).buffer.dirty())
            .map(|draft| (draft.entity_id(), draft.read(cx).buffer.revision))
            .collect()
    }

    pub(super) fn ask_before_closing(
        &self,
        ask: bool,
        window: &mut Window,
        cx: &mut Context<Editor>,
    ) {
        if let Some(draft) = &self.draft {
            draft.update(cx, |draft, cx| draft.ask_before_closing(ask, window, cx));
        }
    }
}

fn filled(pieces: &[Piece]) -> AnyElement {
    let mut text = String::new();
    let mut marks = Vec::new();
    for piece in pieces {
        let start = text.len();
        text.push_str(&piece.text.replace('\t', "  "));
        let color = match piece.blank {
            Some(Blank::Filled) => 0x1c5da6,
            Some(Blank::Open) => 0x99703a,
            None => continue,
        };
        marks.push((start..text.len(), rgb(color).into()));
    }
    words(text, marks)
}

type Place = (usize, usize);

fn letter_offset(line: &str, column: usize) -> usize {
    line.char_indices()
        .nth(column.saturating_sub(1))
        .map_or(line.len(), |(at, _)| at)
}

struct Excerpt {
    text: String,
    mark: Option<Range<usize>>,
}

fn excerpt(value: &str, page: &Page, rows: usize, place: Option<Place>) -> Option<Excerpt> {
    let clean = |text: &str| text.replace('\t', "  ");
    let blank = value.lines().take_while(|line| line.trim().is_empty());
    let (line, column) = place.unwrap_or_default();
    let first = blank.count();
    let first = match line > first + rows {
        true => line - rows / 2 - 1,
        false => first,
    };
    let mut lines = value.lines().enumerate().skip(first);
    let (mut text, mut mark) = (String::new(), None);
    for (index, own) in lines.by_ref().take(rows) {
        if index != first {
            text.push('\n');
        }
        let mut rest = own;
        if index + 1 == line && !own.is_empty() {
            let at = letter_offset(own, column).min(own.len() - 1);
            let (before, after) = own.split_at(own.floor_char_boundary(at));
            let letter = |c: char| c.is_alphanumeric() || c == '_';
            let one = after.chars().next().map_or(0, char::len_utf8);
            let word = after.find(|c| !letter(c)).unwrap_or(after.len()).max(one);
            let before = clean(before);
            let word: String = clean(&after[..word]).chars().take(256).collect();
            let reach = before.chars().count() + word.chars().count();
            match reach.saturating_sub(page.columns()) {
                0 => text.push_str(&before),
                over => text.extend(iter::once('…').chain(before.chars().skip(over + 1))),
            }
            mark = Some(text.len()..text.len() + word.len());
            rest = after;
        }
        text.extend(clean(rest).chars().take(256));
    }
    if lines.next().is_some() {
        text.push('…');
    }
    (!text.is_empty()).then_some(Excerpt { text, mark })
}

fn field_preview(value: &str, language: Language) -> Option<String> {
    let mut lines = value.lines().map(str::trim).filter(|s| !s.is_empty());
    let first = lines.next()?;
    if language == Language::Json
        && matches!(first, "{" | "[")
        && let Some(next) = lines.next()
    {
        let snippet: String = next.trim_end_matches(',').chars().take(128).collect();
        return Some(format!("{first} {snippet}…"));
    }
    Some(first.chars().take(128).collect())
}

impl Editor {
    pub(in crate::editor) fn abandon_page(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.authoring.hand_opening) {
            self.authoring.opening = None;
        }
        let Some(page) = &self.authoring.draft else {
            return;
        };
        let Some(revision) = page.read(cx).hand else {
            return;
        };
        self.authoring.abandoned = self.worker.cancel_submission();
        let keep = page.update(cx, |draft, cx| {
            draft.cancel_hand(cx);
            draft.buffer.revision != revision
        });
        if !keep {
            self.authoring.draft = self.authoring.history.pop();
        }
        self.authoring.restore = true;
        cx.notify();
    }

    pub(super) fn restore_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.hidden {
            return;
        }
        self.show_published(window, cx);
        self.meet_copy(window, cx);
        if std::mem::take(&mut self.authoring.restore) {
            self.focus_view(window, cx);
        }
    }

    pub(super) fn focus_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let bar = self.file_bar.read(cx);
        if bar.choosing() {
            self.focus_browser(window, cx);
        } else if bar.browsing() {
            self.focus_gallery(window, cx);
        } else if bar.covers() {
            self.focus.focus(window, cx);
        } else if self.authoring.editing() {
            self.focus_draft(window, cx);
        } else if self.picker.is_some() {
            self.focus_search(window, cx);
        } else {
            self.focus.focus(window, cx);
        }
    }

    fn begin_edit(&mut self, draft: Entity<Draft>, window: &mut Window, cx: &mut Context<Self>) {
        self.authoring.opening = None;
        self.cancel_wire();
        self.controls.entry = None;
        self.hovered_port = None;
        self.end_drag();
        let origin = self.draft_origin(&draft.read(cx).destination);
        draft.update(cx, |d, _| {
            if std::mem::take(&mut self.authoring.hand_opening) {
                d.hand = Some(d.buffer.revision);
            }
            d.origin = origin;
            d.nested = self.authoring.draft.is_some();
        });
        if let Some(parent) = self.authoring.draft.take() {
            self.authoring.history.push(parent);
        }
        cx.subscribe_in(
            &draft,
            window,
            |this, draft, action: &DraftEvent, window, cx| {
                if this.authoring.draft.as_ref() != Some(draft) {
                    return;
                }
                match action {
                    DraftEvent::Close => {
                        this.authoring.draft = this.authoring.history.pop();
                        this.authoring.restore = true;
                    }
                    DraftEvent::Quit => {
                        let given = this.authoring.unapplied(cx);
                        this.leave_code(given, window, cx);
                    }
                    DraftEvent::Menu(at) => {
                        this.open_writing(Writing::Code, *at, window, cx);
                    }
                    DraftEvent::Open(path) => this.open_import(path, window, cx),
                    DraftEvent::Install { owner, spec } => {
                        if !this.worker.managing() {
                            draft.update(cx, |d, cx| {
                                d.installing = true;
                                cx.notify();
                            });
                            this.worker.queue(Edit::Package(
                                crate::editor::packages::Action::Install {
                                    owner: owner.clone(),
                                    spec: spec.clone(),
                                },
                            ));
                        }
                    }
                    DraftEvent::Copy(owner, at) => {
                        let card = draft.read(cx).card.clone();
                        let want = packages::Want::Copy;
                        this.name_package(want, owner.clone(), card, *at, window, cx);
                    }
                    DraftEvent::Stop => {
                        if !this.worker.cancel_submission() {
                            this.resume_draft(cx);
                        }
                    }
                    DraftEvent::Publish(dest) => {
                        if !draft.read(cx).checking() {
                            return;
                        }
                        let text = draft.read(cx).buffer.text.to_string();
                        let edit =
                            if draft.read(cx).hand.is_some() && matches!(dest, Destination::New) {
                                let group = this.open_group().map(str::to_owned);
                                Edit::Create(text, group)
                            } else {
                                Edit::Publish(dest.clone(), text)
                            };
                        this.worker.queue(edit);
                    }
                }
                cx.notify();
            },
        )
        .detach();
        self.authoring.draft = Some(draft);
        cx.notify();
    }

    pub(super) fn node_kind(&self, id: &str) -> Option<&str> {
        Some(&self.worker.snapshot.node(id)?.kind)
    }

    pub(super) fn node_title(&self, id: &str) -> Option<String> {
        let snapshot = &self.worker.snapshot;
        Some(self.worker.title(snapshot.node(id)?).to_owned())
    }

    pub(super) fn node_definition(&self, id: &str) -> Option<&NodeKind> {
        self.worker
            .library
            .get(self.node_kind(id)?)
            .map(AsRef::as_ref)
    }

    pub(super) fn new_node(
        &mut self,
        dest: Destination,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.file_bar.read(cx).opening() {
            return;
        }
        let title = Title {
            name: "New node".into(),
            icon: None,
            field: None,
        };
        let text = STARTERS[0].1;
        let draft = cx.new(|cx| Draft::new(dest, title, Language::TypeScript, text, window, cx));
        self.begin_edit(draft, window, cx);
    }

    pub(super) fn edit_node(
        &mut self,
        kind: &str,
        card: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let node = self.worker.library.get(kind);
        let Some(node) = node.filter(|node| node.listed) else {
            return self.refuse("The file of this node is gone.");
        };
        let path = path_of(&self.worker.snapshot.project, &node.stem);
        self.read_code(path, card, None, false, window, cx);
    }

    pub(in crate::editor) fn move_drafts(
        &mut self,
        from: &Path,
        to: &Path,
        cx: &mut Context<Self>,
    ) {
        for draft in self.authoring.draft.iter().chain(&self.authoring.history) {
            draft.update(cx, |draft, cx| draft.move_to(from, to, cx));
        }
    }

    pub(super) fn edit_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.read_code(path, None, None, false, window, cx);
    }

    fn read_code(
        &mut self,
        path: PathBuf,
        card: Option<String>,
        trace: Option<String>,
        existing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.file_bar.read(cx).opening() {
            return;
        }
        let root = self.worker.snapshot.project.root.clone();
        let parent = self.authoring.draft.as_ref().map(Entity::entity_id);
        let read = crate::editor::disk::read(cx.background_executor(), move || {
            let found = on_disk(&path);
            (path, found)
        });
        self.authoring.opening = Some(cx.spawn_in(window, async move |this, cx| {
            let found = read.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.authoring.opening.is_none()
                    || this.hidden
                    || this.worker.snapshot.project.root != root
                    || this.authoring.draft.as_ref().map(Entity::entity_id) != parent
                {
                    return;
                }
                this.authoring.opening = None;
                let Some((path, found)) = found else {
                    return this.refuse(crate::editor::disk::SILENT);
                };
                if existing && matches!(found, Ok(None)) {
                    let error = "This file has moved.";
                    if let Some(draft) = &this.authoring.draft {
                        draft.update(cx, |d, cx| d.reject(error.into(), cx));
                    } else {
                        this.refuse(error);
                    }
                    return;
                }
                let project = &this.worker.snapshot.project;
                let node = node_at(&this.worker.library, project, &path).map(|(_, node)| node);
                let (expected, trouble) = match found {
                    Ok(text) => (text, None),
                    Err(error) => (None, Some(error.to_string())),
                };
                let rejected = node.and_then(|node| node.rejected.as_ref());
                let rejected = rejected.map(|rejected| rejected.trace.to_string());
                let spare = node.map_or("export {};\n", |node| &node.source);
                let text = expected.as_deref().unwrap_or(spare);
                let file = path.file_name().unwrap_or_default().to_string_lossy();
                let title = Title {
                    name: node.map_or_else(|| file.into(), |node| node.metadata.name.clone()),
                    icon: node.map(|node| node.icon.clone()),
                    field: None,
                };
                let language = Language::module(&path);
                let dest = Destination::File {
                    path,
                    expected: expected.clone(),
                };
                let draft = cx.new(|cx| Draft::new(dest, title, language, text, window, cx));
                this.begin_edit(draft.clone(), window, cx);
                draft.update(cx, |draft, _| draft.card = card);
                if let Some(error) = trouble {
                    draft.update(cx, |draft, cx| draft.lock(error, cx));
                } else if let Some(trace) = trace.or(rejected) {
                    draft.update(cx, |draft, cx| draft.reject(trace, cx));
                }
            });
        }));
    }

    pub(super) fn open_trace(
        &mut self,
        file: PathBuf,
        trace: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let own = |id: &String| {
            let node = self.node_definition(id);
            node.is_some_and(|node| path_of(&self.worker.snapshot.project, &node.stem) == file)
        };
        let card = self.inspector.clone().filter(own);
        self.read_code(file, card, Some(trace), true, window, cx);
    }

    pub(super) fn enter_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(group) = self.selected_group() {
            let id = group.id.clone();
            self.enter_group(&id, window.viewport_size());
            return true;
        }
        let mut cards = self.selected.iter();
        let (Some(id), None) = (cards.next().cloned(), cards.next()) else {
            return false;
        };
        let Some((field, text)) = self.text_at(&id, None) else {
            return false;
        };
        match field.paper.filter(|paper| paper.holds(&text, cx)) {
            Some(paper) => {
                let target = Target::new(&id, &field.key);
                self.type_here(target, paper, &text, None, window, cx);
            }
            None => self.edit_text(&id, None, window, cx),
        }
        true
    }

    fn text_at(&self, id: &str, key: Option<&str>) -> Option<(&TextField, String)> {
        let display = self.worker.previews.displays.get(id);
        let field = self.layouts[id].text_fields.iter().find(|field| {
            !display.is_some_and(|display| display.driven.contains_key(&field.key))
                && key.is_none_or(|key| field.key == key)
        })?;
        let typed = Field::new(Target::new(id, &field.key), String::new(), None);
        let typed = self.controls.written(&Input::Field(typed));
        let kept = || {
            let spec = self.worker.snapshot.interfaces.get(id)?;
            match spec.written(&field.key)? {
                serde_json::Value::Null => Some(String::new()),
                value => Some(value.as_str()?.to_owned()),
            }
        };
        let typed = typed.map(|(entry, _)| entry.buffer.text.to_string());
        Some((field, typed.or_else(kept)?))
    }

    fn type_here(
        &mut self,
        target: Target,
        paper: Paper,
        text: &str,
        seat: Option<(Pos, Bounds<Pixels>, f32)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field = Input::Field(Field::written(target, paper));
        let mut entry = Entry::new(field, text.to_owned());
        if let Some((at, bounds, scale)) = seat
            && let Some(leaf) = entry.leaf.clone()
        {
            leaf.borrow_mut().fit(paper.size * scale, scale);
            leaf.borrow_mut().layout(bounds, &entry.buffer, window);
            entry.press(at, 1, false);
        }
        self.controls.entry = Some(entry);
        self.focus.focus(window, cx);
        self.follow_sweep(window, cx);
        cx.notify();
    }

    fn leaf(
        field: Input,
        paper: Option<Paper>,
        scale: f32,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let size = paper.map_or(13., |paper| paper.size) * scale;
        let (editor, own) = (cx.entity(), field.clone());
        let laying = editor.clone();
        let lay = move |bounds, window: &mut Window, cx: &mut App| {
            laying.update(cx, |this, _| {
                let written = this.controls.written(&own);
                if let Some((entry, Some(leaf))) = written.map(|(entry, _)| (entry, &entry.leaf)) {
                    leaf.borrow_mut().fit(size, scale);
                    leaf.borrow_mut().layout(bounds, &entry.buffer, window);
                }
            });
        };
        let paint = move |_, (), window: &mut Window, cx: &mut App| {
            let sweeps = editor.update(cx, |this, cx| {
                let (entry, live) = this.controls.written(&field)?;
                let shown = Shown {
                    buffer: &entry.buffer,
                    matches: &[],
                    fault: None,
                    caret: live,
                };
                entry.leaf.as_ref()?.borrow().paint(&shown, window, cx);
                (live && entry.sweep.is_some()).then_some(())
            });
            if sweeps.is_some() {
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                    if phase.capture() {
                        editor.update(cx, |this, cx| this.sweep_entry(e, cx));
                    }
                });
            }
        };
        canvas(lay, paint).absolute().inset_0()
    }

    pub(in crate::editor) fn restart_previews(&self, cx: &mut Context<Self>) {
        for draft in self.authoring.history.iter().chain(&self.authoring.draft) {
            draft.update(cx, |draft, cx| {
                if draft.preview.is_some()
                    && let Destination::Text(target) = &draft.destination
                    && let Some(kind) = self.node_kind(&target.node)
                {
                    draft.preview = Some(self.worker.compiler(kind.to_owned()));
                    draft.preview(cx);
                }
            });
        }
    }

    fn edit_text(
        &mut self,
        id: &str,
        key: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.file_bar.read(cx).opening() {
            return;
        }
        let Some(definition) = self.node_definition(id) else {
            return;
        };
        let Some((field, text)) = self.text_at(id, key) else {
            return;
        };
        let target = Target::new(id, &field.key);
        let title = Title {
            name: self.node_title(id).unwrap_or_default(),
            field: (!field.name.eq_ignore_ascii_case(&definition.metadata.name))
                .then(|| field.name.clone()),
            icon: Some(definition.icon.clone()),
        };
        let dest = Destination::Text(target);
        let display = self.worker.previews.displays.get(id);
        let fault = display.and_then(|display| display.code_error.as_ref());
        let preview = (definition.metadata.compiles_wgsl && field.key == "source")
            .then(|| self.worker.compiler(self.node_kind(id).unwrap().to_owned()));
        let draft = cx.new(|cx| {
            let mut draft = Draft::new(dest, title, field.language, &text, window, cx);
            draft.teach(field.help.clone(), window);
            draft.preview = preview;
            draft.annotate(fault.filter(|_| field.language.code()));
            draft.preview(cx);
            draft
        });
        self.begin_edit(draft, window, cx);
    }

    pub(super) fn text_field(
        &self,
        (target, scale): (Target, f32),
        words: &LongText,
        (value, fault): (Option<&str>, Option<&CodeError>),
        cx: &mut Context<Self>,
    ) -> Div {
        let (name, language, page) = (words.label.as_deref(), words.language, &words.page);
        let ground = words.paper();
        let input = ground.map(|paper| Input::Field(Field::written(target.clone(), paper)));
        let written = input.as_ref();
        let written = written.and_then(|input| self.controls.written(input));
        let typed = written.map(|(entry, _)| entry.buffer.text.to_string());
        let value = typed.as_deref().or(value);
        let rect = Rc::new(Cell::new(Bounds::default()));
        let laid = rect.clone();
        let frame = canvas(move |bounds, _, _| laid.set(bounds), |_, _, _, _| {});
        let frame = (!printing()).then(|| frame.absolute().inset_0());
        let u = |n| px(n * scale);
        let code = !language.multiline_preview();
        let sheet = page.sheet && !code;
        let lines = value.unwrap_or_default().split('\n').count();
        let strong = |text: String| {
            one_line(div())
                .font_weight(FontWeight::SEMIBOLD)
                .child(text)
        };
        let kind = if language == Language::Json {
            "JSON"
        } else {
            "JS"
        };
        let place = fault.and_then(|fault| fault.place);
        let count = match (fault, place) {
            (Some(_), place) => place.map(|(line, _)| format!("Line {line}")),
            (None, _) => (lines > 1).then(|| format!("{lines} lines")),
        };
        let live = written.is_some_and(|(_, live)| live);
        let count = count.filter(|_| !(sheet && live)).map(|count| {
            let count = strong(count).flex_none();
            count.when(sheet, |s| s.group_hover("text-field", |s| s.opacity(0.)))
        });
        let message = fault.and_then(|fault| fault.message.lines().next());
        let footer = page.footer || fault.is_some();
        let ink = match fault {
            Some(_) => rgb(WRONG),
            None => rgb(instruments::INK),
        };
        let info = row()
            .gap(u(5.))
            .text_size(u(11.))
            .text_color(match fault {
                Some(_) => ink,
                None => rgb(instruments::LEGEND),
            })
            .child(
                strong(message.or(name).unwrap_or_default().to_owned())
                    .flex_1()
                    .text_size(u(12.)),
            )
            .children(count)
            .when(code, |s| s.child(kind));
        let paper = |el: Div| {
            el.bg(instruments::ramp(0xf0eddd, 0xfbf9ef))
                .border(u(0.8))
                .border_t_0()
                .border_color(rgb(0xa9a691))
        };
        let field = if sheet {
            paper(column())
        } else {
            column()
                .rounded(u(5.))
                .bg(instruments::ramp(0xe6e4cf, 0xf9f8e9))
                .border(u(1.))
                .border_color(rgb(0x898f8c))
        };
        let field = field
            .min_h_0()
            .px(u(9.))
            .relative()
            .text_color(ink)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(u(if sheet { 9. } else { 6. }))
                    .when(!sheet, |s| s.rounded_t(u(4.)))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(rgba(if sheet { 0x2e301c70 } else { 0x2e301c3d }), 0.),
                        linear_color_stop(rgba(0x2e301c00), 1.),
                    )),
            )
            .group_hover("text-field", |s| s.border_color(rgb(instruments::NEAR)));
        let content = if code {
            let preview = value.and_then(|text| field_preview(text, language));
            column().gap(u(5.)).child(info).child(
                field.flex_1().justify_center().child(
                    div()
                        .font_family(fonts::CODE)
                        .when(preview.is_none(), |s| s.text_color(rgb(0x5c645d)))
                        .truncate()
                        .child(preview.unwrap_or_else(|| page.hint.clone())),
                ),
            )
        } else {
            let rows = page.rows - usize::from(footer && !page.footer);
            let preview = value.and_then(|text| excerpt(text, page, rows, place));
            let leaf = input.as_ref().filter(|_| written.is_some());
            let leaf = leaf.map(|field| Self::leaf(field.clone(), ground, scale, cx));
            let bare = leaf.is_none();
            field
                .py(u(PREVIEW_PADDING))
                .children((1..=page.rows).map(|n| {
                    div()
                        .absolute()
                        .left(u(if sheet { 0. } else { 8. }))
                        .right(u(if sheet { 0. } else { 8. }))
                        .top(u(PREVIEW_PADDING + n as f32 * PREVIEW_LINE_HEIGHT))
                        .h(u(0.8))
                        .bg(rgba(0x4d695a32))
                }))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .line_height(u(PREVIEW_LINE_HEIGHT))
                        .when(preview.is_none(), |s| s.text_color(rgb(0x5c645d)))
                        .when(page.monospace, |s| s.font_family(fonts::CODE))
                        .when_some(page.size, |s, size| s.text_size(u(size)))
                        .when(!page.wrap, |s| s.whitespace_nowrap())
                        .children(frame)
                        .children(leaf)
                        .when(bare, |s| match (&page.shows[..], preview) {
                            (pieces @ [_, ..], _) if fault.is_none() => s.child(filled(pieces)),
                            (_, Some(Excerpt { text, mark: None })) => s.child(text),
                            (_, Some(Excerpt { text, mark })) => {
                                let line = gpui::HighlightStyle {
                                    underline: Some(gpui::UnderlineStyle {
                                        thickness: u(2.),
                                        ..Default::default()
                                    }),
                                    ..Default::default()
                                };
                                let marks = mark.map(|mark| (mark, line));
                                s.child(StyledText::new(text).with_highlights(marks))
                            }
                            (_, None) => s.children(value.map(|_| page.hint.clone())),
                        }),
                )
                .when(footer, |s| {
                    let info = info.h(u(PREVIEW_FOOTER)).flex_none();
                    s.child(info.when(!sheet, |s| s.pr(u(24.))))
                })
                .when(!sheet && !footer && bare, |s| {
                    let last = PREVIEW_PADDING + (page.rows as f32 - 1.) * PREVIEW_LINE_HEIGHT;
                    let fade = div().absolute().right(u(8.)).top(u(last + 1.)).w(u(34.));
                    s.child(fade.h(u(PREVIEW_LINE_HEIGHT - 1.)).bg(linear_gradient(
                        90.,
                        linear_color_stop(rgba(0xf5f4e400), 0.),
                        linear_color_stop(rgb(0xf5f4e4), 0.3),
                    )))
                })
                .child({
                    let target = target.clone();
                    let key = row()
                        .absolute()
                        .right(u(5.))
                        .bottom(u(5.))
                        .w(u(24.))
                        .h(u(18.))
                        .justify_center()
                        .rounded(u(4.))
                        .bg(instruments::ramp(0xfffef8, 0xcfcfc7))
                        .border(u(1.))
                        .border_color(rgb(0x20272a))
                        .cursor_pointer()
                        .child(symbol("pencil.svg", u(11.), instruments::INK));
                    let key = key.when(
                        language == Language::Text && self.aimed.is(&target.node),
                        |key| {
                            key.child(self.aimed.mark(
                                crate::editor::hand::Grasp::Page(target.key.clone(), language),
                                None,
                            ))
                        },
                    );
                    key.when(sheet && !live, |s| {
                        s.opacity(0.).group_hover("text-field", |s| s.opacity(1.))
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            this.commit_entry();
                            this.edit_text(&target.node, Some(&target.key), window, cx);
                        }),
                    )
                })
        };
        let content = if sheet {
            let place = |el: Div, n: f32| {
                el.absolute()
                    .top_0()
                    .left(u(3. + n))
                    .right(u(5. - n))
                    .bottom(u(SHEET_STACK - 2. * n))
            };
            let shadow = instruments::shadow(scale, 2., 3., 0x11141a90);
            div()
                .relative()
                .child(place(paper(div()), 2.).shadow(vec![shadow]))
                .child(place(paper(div()), 1.))
                .child(place(content, 0.))
        } else {
            content
        };
        let content = content.cursor(CursorStyle::IBeam).group("text-field");
        if let Some((entry, true)) = written {
            return Self::select_register(content, entry, cx);
        }
        let text = value.unwrap_or_default().to_owned();
        content.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                let here = ground.filter(|paper| paper.holds(&text, cx));
                let Some(paper) = here else {
                    return this.edit_text(&target.node, Some(&target.key), window, cx);
                };
                let seat = (e.position, rect.get(), scale);
                this.type_here(target.clone(), paper, &text, Some(seat), window, cx);
            }),
        )
    }

    pub(in crate::editor) fn resume_draft(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.authoring.abandoned) {
            return;
        }
        if let Some(draft) = &self.authoring.draft {
            draft.update(cx, |draft, cx| draft.stopped(cx));
            self.authoring.restore = true;
        }
    }

    pub(in crate::editor) fn finish_submission(
        &mut self,
        result: Result<(), String>,
        published: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if std::mem::take(&mut self.authoring.abandoned) {
            return;
        }
        let Some(draft) = &self.authoring.draft else {
            return;
        };
        if let Err(error) = result {
            draft.update(cx, |draft, cx| draft.reject(error, cx));
        } else {
            if draft.read(cx).hand.is_some() && self.authoring.created.is_some() {
                self.leave_picker();
            }
            self.authoring.draft = self.authoring.history.pop();
            if self.authoring.draft.is_none() && self.picker.is_some() {
                self.showroom.publish(published);
            }
        }
        self.authoring.restore = true;
    }

    pub(super) fn authoring_key(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let code =
            self.authoring.editing() && self.popup.is_none() && !self.file_bar.read(cx).covers();
        if code {
            return;
        } else if self.remark_key(&e.keystroke, cx)
            || self.popup_key(e, window, cx)
            || self.file_key(e, window, cx)
        {
        } else if self.popup.is_some() {
            return;
        } else if self.file_bar.read(cx).filing() {
            if !self.browser_key(&e.keystroke, window, cx) {
                return;
            }
        } else if self.at_home() {
            if !self.gallery_key(&e.keystroke, window, cx) {
                return;
            }
        } else if self.authoring.editing() {
            return;
        } else if self.picker.is_some() {
            if !self.library_key(&e.keystroke, window, cx) {
                return;
            }
        } else {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn focus_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.authoring.restore = false;
        if let Some(draft) = &self.authoring.draft {
            let focus = draft.read(cx).focus.clone();
            focus.focus(window, cx);
        }
    }

    pub(super) fn code_written(&self, cx: &App) -> Option<Written> {
        let draft = self.authoring.draft.as_ref()?.read(cx);
        Some(Written::new(&draft.buffer, draft.writable()))
    }

    pub(super) fn code_comments(&self, cx: &App) -> bool {
        let draft = self.authoring.draft.as_ref();
        draft.is_some_and(|draft| draft.read(cx).buffer.language.comments())
    }

    pub(super) fn strike_code(
        &mut self,
        edit: keys::Edit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(draft) = self.authoring.draft.clone() {
            draft.update(cx, |draft, cx| draft.strike(edit, window, cx));
        }
    }

    pub(super) fn edit_line(
        &mut self,
        edit: buffer::LineEdit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.with_draft(window, cx, |draft, cx| draft.edit_line(edit, cx));
    }

    fn with_draft(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut Draft, &mut Context<Draft>),
    ) {
        if let Some(draft) = self.authoring.draft.clone() {
            draft.update(cx, act);
        }
        if !self.shows_choices() {
            self.focus_draft(window, cx);
        }
    }

    pub(super) fn draft_view(&self) -> Option<gpui::AnyView> {
        self.authoring.draft.clone().map(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn starters_run_with_defaults_and_keep_a_selectable_name() {
        use gemma_shared::Real as _;
        use serde_json::json;
        let mut engine = gemma::Engine::new().unwrap();
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().real().unwrap();
        let checker = gemma::checker::Checker::default();
        for (kind, source) in STARTERS {
            assert!(source.contains("New node"));
            let path = root.join(format!("{kind}.ts"));
            let checked = checker.check(&root, [(path.as_path(), source)].into_iter(), None);
            let signature = checked.signature(&path).unwrap().unwrap();
            engine
                .register_signed_at(kind, source, Some(&path), Some(&signature))
                .unwrap();
            let empty = gemma::Values::new();
            let values = engine.execute(kind, &empty, &empty).unwrap();
            match kind {
                "Source" => assert_eq!(values["value"], json!(1)),
                "Animated" => assert_eq!(values["value"], json!(0)),
                "Transform" => {
                    assert!(!values.contains_key("result"));
                    let inputs = gemma::Values::from([("value".into(), 3.into())]);
                    let scaled = engine.execute(kind, &empty, &inputs).unwrap();
                    assert_eq!(scaled["result"], json!(6));
                }
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn field_previews_show_content_even_after_blank_lines_and_json_braces() {
        let plain = |value| Some(excerpt(value, &Page::default(), 5, None)?.text);
        assert_eq!(
            plain("\n\nChapter 1\nHeading").as_deref(),
            Some("Chapter 1\nHeading")
        );
        assert_eq!(
            field_preview("{\n  \"size\": 24,\n  \"color\": 0\n}", Language::Json).as_deref(),
            Some("{ \"size\": 24…")
        );
        assert_eq!(plain(" \n "), None);
        assert_eq!(
            plain("Résumé\r\n\r\n  café\n\tend").as_deref(),
            Some("Résumé\n\n  café\n  end")
        );
        assert_eq!(
            plain("one\ntwo\nthree\nfour\nfive\nsix").as_deref(),
            Some("one\ntwo\nthree\nfour\nfive…")
        );
    }

    #[test]
    fn a_field_marks_the_word_that_a_message_is_about() {
        let page = Page {
            width: Some(100.),
            monospace: true,
            wrap: false,
            ..Page::default()
        };
        let marked = |value: &str, place| {
            let Excerpt { text, mark } = excerpt(value, &page, 3, Some(place)).unwrap();
            (text[mark.unwrap()].to_owned(), text)
        };
        let says = |word: &str, text: &str| (word.to_owned(), text.to_owned());
        assert_eq!(
            marked("a\n\tb = gain;", (2, 6)),
            says("gain", "a\n  b = gain;")
        );
        assert_eq!(marked("é = ü;", (1, 3)), says("=", "é = ü;"));
        assert_eq!(marked("fn a(", (1, 6)), says("(", "fn a("));
        assert_eq!(marked("界界界bad", (1, 4)).0, "bad");
        assert_eq!(
            marked(&format!("{}\n}}", "w".repeat(500)), (1, 1)).0,
            "w".repeat(256)
        );
        let long = "1\n2\n3\n4\n5\nsix\n7\n8";
        assert_eq!(marked(long, (6, 1)), says("six", "5\nsix\n7…"));
        let wide = "return one * two;";
        assert_eq!(marked(wide, (1, 14)), says("two", "…one * two;"));
        assert!(excerpt("one", &page, 3, Some((9, 9))).is_none());
    }
}
