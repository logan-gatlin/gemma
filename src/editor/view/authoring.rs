mod draft;
pub(super) mod packages;
mod surface;

use super::{
    art::Art,
    menu::{Choice, Item, Whose},
    palette::{CREAM, GREEN, ORANGE, PINK, ROYAL, SKY, YELLOW},
    *,
};
use crate::editor::{
    buffer,
    catalog::{Destination, NodeKind, node_at},
    controls::Target,
    display::{Blank, Language, Page, Piece},
    layout::{PREVIEW_FOOTER, PREVIEW_LINE_HEIGHT, PREVIEW_PADDING, SHEET_STACK},
    sources::path_of,
    tabs::TabEvent,
};
use draft::{Draft, DraftEvent, Title, on_disk};
use gpui::{App, Entity, Focusable, StyledText};
use gpui_component::input::{self, Input, InputEvent, InputState};
use gpui_component::scroll::{Scrollbar, ScrollbarHandle, ScrollbarMode};
use std::{
    collections::BTreeMap,
    ops::Range,
    path::{Path, PathBuf},
};

const STARTERS: [(&str, &str); 3] = [
    (
        "Source",
        r#"import { input, number } from "@gemma/core";

export default {
  name: "New node",
  inputs: { value: input(number(), 1) },
  outputs: { value: number() },
  execute: ({ inputs }) => ({ value: inputs.value }),
};
"#,
    ),
    (
        "Transform",
        r#"import { input, number } from "@gemma/core";

export default {
  name: "New node",
  inputs: { value: number(), factor: input(number(), 2) },
  outputs: { result: number() },
  execute({ inputs }) {
    if (inputs.value === null || inputs.factor === null) return null;
    return { result: inputs.value * inputs.factor };
  },
};
"#,
    ),
    (
        "Animated",
        r#"import { number, ui } from "@gemma/core";

export default {
  name: "New node",
  outputs: { value: number() },
  execute() {
    return { value: Math.sin(performance.now() / 1000) };
  },
  display: [ui.readout(ui.output("value"))],
};
"#,
    ),
];

#[derive(Default)]
pub(in crate::editor) struct Authoring {
    packages: packages::Panel,
    draft: Option<Entity<Draft>>,
    history: Vec<Entity<Draft>>,
    restore: bool,
}

impl Authoring {
    pub(in crate::editor) fn editing(&self) -> bool {
        self.draft.is_some()
    }

    pub(in crate::editor) fn unsaved(&self, cx: &App) -> bool {
        let mut drafts = self.history.iter().chain(&self.draft);
        drafts.any(|draft| draft.read(cx).buffer.dirty())
    }

    pub(in crate::editor) fn leave(&mut self) {
        self.packages.open = false;
        self.draft = None;
        self.history.clear();
    }

    pub(in crate::editor) fn follow_files(&self, cx: &mut Context<Editor>) {
        for draft in self.history.iter().chain(&self.draft) {
            draft.update(cx, |draft, cx| draft.follow(cx));
        }
    }

    pub(super) fn packages_open(&self) -> bool {
        self.packages.open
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

    pub(super) fn close_packages(&mut self) {
        self.packages.open = false;
    }
}

fn filled(pieces: &[Piece]) -> StyledText {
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
        marks.push((start..text.len(), gpui::Hsla::from(rgb(color)).into()));
    }
    StyledText::new(text).with_highlights(marks)
}

fn field_preview(value: &str, language: Language, rows: usize) -> Option<String> {
    if language.multiline_preview() {
        let mut lines = value.lines().skip_while(|line| line.trim().is_empty());
        let mut preview = String::new();
        for (index, line) in lines.by_ref().take(rows).enumerate() {
            if index != 0 {
                preview.push('\n');
            }
            preview.extend(line.chars().take(256));
        }
        if lines.next().is_some() {
            preview.push('…');
        }
        return (!preview.is_empty()).then(|| preview.replace('\t', "  "));
    }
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
    pub(super) fn restore_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_published(window, cx);
        if std::mem::take(&mut self.authoring.restore) {
            let bar = self.file_bar.read(cx);
            if bar.choosing() {
                self.browser
                    .update(cx, |browser, cx| browser.focus(window, cx));
                return;
            }
            if bar.browsing() {
                self.gallery
                    .update(cx, |gallery, cx| gallery.focus(window, cx));
                return;
            }
            if bar.covers() {
                self.focus.focus(window, cx);
            } else if let Some(draft) = &self.authoring.draft {
                let focus = draft.read(cx).focus.clone();
                focus.focus(window, cx);
            } else if self.picker.is_some() && !self.authoring.packages.open {
                self.focus_search(window, cx);
            } else {
                self.focus.focus(window, cx);
            }
        }
    }

    fn begin_edit(&mut self, draft: Entity<Draft>, window: &mut Window, cx: &mut Context<Self>) {
        self.cancel_wire();
        self.controls.entry = None;
        self.hovered_port = None;
        self.end_drag();
        let origin = self.draft_origin(&draft.read(cx).destination);
        draft.update(cx, |d, _| {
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
                match action {
                    DraftEvent::Close => {
                        this.authoring.draft = this.authoring.history.pop();
                        this.authoring.restore = true;
                    }
                    DraftEvent::Quit => {
                        let given = this.authoring.unapplied(cx);
                        let exit = Exit {
                            given,
                            ..Default::default()
                        };
                        if this.asked_to_close(exit, window, cx) {
                            cx.emit(TabEvent::Gone);
                        }
                    }
                    DraftEvent::Menu(at) => {
                        this.open_choices(Whose::Code, *at, window, cx);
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
                    DraftEvent::Stop => {
                        if !this.worker.cancel_submission() {
                            this.resume_draft(cx);
                        }
                    }
                    DraftEvent::Publish(dest) => {
                        let text = draft.read(cx).buffer.text.to_string();
                        this.worker.queue(Edit::Publish(dest.clone(), text));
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
        let spec = self.worker.snapshot.interfaces.get(id);
        let own = spec.and_then(|spec| spec.labels.title.clone());
        own.or_else(|| Some(self.node_definition(id)?.metadata.name.clone()))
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
        let draft = cx.new(|cx| Draft::new(dest, title, Language::JavaScript, text, window, cx));
        self.begin_edit(draft, window, cx);
    }

    pub(super) fn edit_node(&mut self, kind: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(node) = self.worker.library.get(kind) {
            let path = path_of(&self.worker.snapshot.project, &node.stem);
            self.edit_file(path, window, cx);
        }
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
        if self.file_bar.read(cx).opening() {
            return;
        }
        let project = &self.worker.snapshot.project;
        let node = node_at(&self.worker.library, project, &path).map(|(_, node)| node);
        let found = on_disk(&path);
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
        self.begin_edit(draft.clone(), window, cx);
        if let Some(error) = trouble {
            draft.update(cx, |draft, cx| draft.lock(error, cx));
        } else if let Some(trace) = rejected {
            draft.update(cx, |draft, cx| draft.reject(trace, cx));
        }
    }

    pub(super) fn open_trace(
        &mut self,
        file: PathBuf,
        trace: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit_file(file, window, cx);
        if let Some(draft) = &self.authoring.draft {
            draft.update(cx, |draft, cx| draft.reject(trace, cx));
        }
    }

    fn edit_text(
        &mut self,
        id: &str,
        click: Option<Pos>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.file_bar.read(cx).opening() {
            return;
        }
        let Some(definition) = self.node_definition(id) else {
            return;
        };
        let origin = self.positions[id];
        let Some(field) = self.layouts[id].text_fields.iter().find(|field| {
            !self
                .worker
                .previews
                .displays
                .get(id)
                .is_some_and(|d| d.driven.contains_key(&field.key))
                && click.is_none_or(|p| field.bounds.contains(&(self.camera.unproject(p) - origin)))
        }) else {
            return;
        };
        let Some(text) = self.worker.snapshot.interfaces[id]
            .config
            .get(&field.key)
            .and_then(|v| v.as_str())
        else {
            return;
        };
        let title = Title {
            name: self.node_title(id).unwrap_or_default(),
            field: (!field.name.eq_ignore_ascii_case(&definition.metadata.name))
                .then(|| field.name.clone()),
            icon: Some(definition.icon.clone()),
        };
        let dest = Destination::Text(Target::new(id, &field.key));
        let draft = cx.new(|cx| {
            let ask = self.worker.checker(Target::new(id, &field.key));
            let mut draft = Draft::new(dest, title, field.language, text, window, cx);
            draft.teach(field.help.clone(), window);
            match field.language {
                Language::Wgsl => draft.with_checker(ask, cx),
                _ => draft,
            }
        });
        self.begin_edit(draft, window, cx);
    }

    pub(super) fn text_field(
        &self,
        target: Target,
        name: Option<&str>,
        value: Option<&str>,
        language: Language,
        page: &Page,
        cx: &mut Context<Self>,
    ) -> Div {
        let u = |n| px(n * self.camera.scale());
        let code = !language.multiline_preview();
        let sheet = page.sheet && !code;
        let preview = value.and_then(|text| field_preview(text, language, page.rows));
        let lines = value.unwrap_or_default().split('\n').count();
        let info = row()
            .gap(u(5.))
            .child(
                label(name.unwrap_or_default())
                    .text_color(rgb(instruments::LEGEND))
                    .flex_1()
                    .min_w_0()
                    .text_size(u(12.))
                    .truncate(),
            )
            .when(lines > 1, |s| {
                s.child(
                    label(format!("{lines} lines"))
                        .text_color(rgb(instruments::LEGEND))
                        .text_size(u(11.)),
                )
            })
            .when(code, |s| {
                s.child(
                    muted(if language == Language::Json {
                        "JSON"
                    } else {
                        "JS"
                    })
                    .text_color(rgb(instruments::LEGEND))
                    .text_size(u(11.)),
                )
            });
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
            .text_color(rgb(instruments::INK))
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
            .group_hover("text-field", |s| s.border_color(rgb(BLUE)));
        let content = if code {
            column().gap(u(5.)).child(info).child(
                field.flex_1().justify_center().child(
                    div()
                        .font_family(fonts::CODE)
                        .when(preview.is_none(), |s| s.text_color(rgb(0x5c645d)))
                        .truncate()
                        .child(preview.unwrap_or_else(|| "Edit code…".into())),
                ),
            )
        } else {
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
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .line_height(u(PREVIEW_LINE_HEIGHT))
                        .when(preview.is_none(), |s| s.text_color(rgb(0x5c645d)))
                        .when(page.monospace, |s| s.font_family(fonts::CODE))
                        .when_some(page.size, |s, size| s.text_size(u(size)))
                        .when(!page.wrap, |s| s.whitespace_nowrap())
                        .map(|s| match (&page.shows[..], preview) {
                            ([], Some(text)) => s.child(text),
                            ([], None) => s.children(value.map(|_| page.hint.clone())),
                            (pieces, _) => s.child(filled(pieces)),
                        }),
                )
                .when(page.footer, |s| {
                    s.child(info.h(u(PREVIEW_FOOTER)).flex_none())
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
            let shadow = instruments::shadow(self.camera.scale(), 2., 3., 0x11141a90);
            div()
                .relative()
                .child(place(paper(div()), 2.).shadow(vec![shadow]))
                .child(place(paper(div()), 1.))
                .child(place(content, 0.))
        } else {
            content
        };
        content
            .cursor(CursorStyle::IBeam)
            .group("text-field")
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.edit_text(&target.node, Some(e.position), window, cx);
                }),
            )
    }

    pub(in crate::editor) fn resume_draft(&mut self, cx: &mut Context<Self>) {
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
        let Some(draft) = &self.authoring.draft else {
            return;
        };
        if let Err(error) = result {
            draft.update(cx, |draft, cx| draft.reject(error, cx));
        } else {
            self.authoring.draft = self.authoring.history.pop();
            if self.authoring.draft.is_none()
                && self.picker.is_some()
                && !self.authoring.packages.open
            {
                self.tray.publish(published);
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
        let key = e.keystroke.key.as_str();
        let cmd = e.keystroke.modifiers.control || e.keystroke.modifiers.platform;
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
        } else if self.file_bar.read(cx).gallery() {
            if !self.gallery_key(key, window, cx) {
                return;
            }
        } else if self.authoring.editing() {
            return;
        } else if self.picker.is_some() && self.authoring.packages.open {
            if !self.package_key(key, window, cx) {
                return;
            }
        } else if self.picker.is_some() {
            if !self.library_key(key, cmd, window, cx) {
                return;
            }
        } else if self.files.late_key(&e.keystroke) {
        } else if self.controls.entry.is_none()
            && self.selected.len() == 1
            && !cmd
            && matches!(key, "enter" | "return")
        {
            let id = self.selected.iter().next().unwrap().clone();
            if self.layouts[&id].text_fields.is_empty() {
                return;
            }
            self.edit_text(&id, None, window, cx);
        } else {
            return;
        }
        window.prevent_default();
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn code_choices(&self, cx: &App) -> Vec<Choice> {
        let Some(draft) = &self.authoring.draft else {
            return vec![];
        };
        let draft = draft.read(cx);
        let (buffer, writes) = (&draft.buffer, draft.writable());
        let marked = !buffer.selection.empty();
        let pastes = || {
            let held = cx.read_from_clipboard();
            writes && held.is_some_and(|item| item.text().is_some())
        };
        let key = |key, text: &str, art, color, seat, able| {
            let choice = Choice::new(Item::Strike(key), text);
            choice.placed(art, color, seat).able(able)
        };
        let undoes = |redo| writes && buffer.undoes(redo);
        vec![
            key("z", "Undo", Art::Undo, PINK, 0, undoes(false)),
            key("c", "Copy", Art::Copy, SKY, 1, marked),
            key("y", "Redo", Art::Redo, PINK, 2, undoes(true)),
            key("x", "Cut", Art::Cut, ORANGE, 3, writes && marked),
            key("v", "Paste", Art::Paste, GREEN, 5, pastes()),
            key("f", "Find", Art::Find, YELLOW, 6, true),
            key("/", "Comment", Art::Code, ROYAL, 7, writes),
            key("a", "Select all", Art::Dots, CREAM, 8, true),
        ]
    }

    pub(super) fn strike(
        &mut self,
        key: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.authoring.restore = false;
        if let Some(draft) = self.authoring.draft.clone() {
            draft.update(cx, |draft, cx| draft.strike(key, window, cx));
        }
    }

    pub(super) fn draft_panel(&self) -> Option<gpui::AnyView> {
        self.authoring.draft.clone().map(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn starters_run_with_defaults_and_keep_a_selectable_name() {
        let mut engine = gemma::Engine::new().unwrap();
        for (kind, source) in STARTERS {
            assert!(source.contains("New node"));
            engine.register(kind, source).await.unwrap();
            let empty = gemma::Values::new();
            let values = engine.execute(kind, &empty, &empty).unwrap();
            match kind {
                "Source" => assert_eq!(values["value"], 1),
                "Animated" => assert_eq!(values["value"].as_f64(), Some(0.)),
                "Transform" => {
                    assert!(values["result"].is_null());
                    let inputs = gemma::Values::from([("value".into(), 3.into())]);
                    assert_eq!(engine.execute(kind, &empty, &inputs).unwrap()["result"], 6);
                }
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn field_previews_show_content_even_after_blank_lines_and_json_braces() {
        assert_eq!(
            field_preview("\n\nChapter 1\nHeading", Language::Text, 5).as_deref(),
            Some("Chapter 1\nHeading")
        );
        assert_eq!(
            field_preview("{\n  \"size\": 24,\n  \"color\": 0\n}", Language::Json, 5).as_deref(),
            Some("{ \"size\": 24…")
        );
        assert_eq!(field_preview(" \n ", Language::Text, 5), None);
        assert_eq!(
            field_preview("Résumé\r\n\r\n  café\n\tend", Language::Text, 5).as_deref(),
            Some("Résumé\n\n  café\n  end")
        );
        assert_eq!(
            field_preview("one\ntwo\nthree\nfour\nfive\nsix", Language::Text, 5).as_deref(),
            Some("one\ntwo\nthree\nfour\nfive…")
        );
    }
}
