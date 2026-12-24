mod draft;
mod packages;
mod surface;

use super::*;
use crate::editor::{
    buffer,
    catalog::{Destination, NodeKind},
    controls::Target,
    display::{Language, Page},
    layout::{PREVIEW_FOOTER, PREVIEW_LINE_HEIGHT, PREVIEW_PADDING, PREVIEW_ROWS, SHEET_STACK},
};
use draft::{Draft, DraftEvent, Title};
use gpui::{App, Entity, Focusable};
use gpui_component::ActiveTheme;
use gpui_component::input::{self, Input, InputEvent, InputState};
use gpui_component::scroll::{Scrollbar, ScrollbarHandle, ScrollbarShow};
use std::{collections::BTreeMap, ops::Range};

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
  display: [ui.plot(ui.output("value"))],
};
"#,
    ),
];

pub(in crate::editor) struct Authoring {
    packages: packages::Panel,
    draft: Option<Entity<Draft>>,
    history: Vec<Entity<Draft>>,
    restore: bool,
}

impl Authoring {
    pub(in crate::editor) fn new(window: &mut Window, cx: &mut Context<Editor>) -> Self {
        Self {
            packages: packages::Panel::new(window, cx),
            draft: None,
            history: vec![],
            restore: false,
        }
    }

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

    pub(super) fn packages_open(&self) -> bool {
        self.packages.open
    }

    pub(super) fn refocus(&mut self) {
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

fn button(text: &str, primary: bool) -> Div {
    button_frame(primary).child(text.to_owned())
}

fn button_frame(primary: bool) -> Div {
    let style = if primary {
        ButtonStyle::PRIMARY
    } else {
        ButtonStyle::SECONDARY
    };
    style.apply(
        row()
            .flex_none()
            .h(px(32.))
            .px(px(13.))
            .rounded(px(6.))
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM),
    )
}

fn panel() -> Div {
    column()
        .absolute()
        .occlude()
        .rounded(px(12.))
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(0x414854))
        .shadow_lg()
        .overflow_hidden()
}

fn field_preview(value: &str, language: Language) -> Option<String> {
    if language.multiline_preview() {
        let mut lines = value.lines().skip_while(|line| line.trim().is_empty());
        let mut preview = String::new();
        for (index, line) in lines.by_ref().take(PREVIEW_ROWS).enumerate() {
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
            if bar.has_input() {
                return;
            }
            if bar.browsing() {
                self.gallery.read(cx).focus(window, cx);
                return;
            }
            if bar.covers() {
                self.focus.focus(window);
            } else if let Some(draft) = &self.authoring.draft {
                window.focus(&draft.read(cx).focus);
            } else if self.picker.is_some() && !self.authoring.packages.open {
                self.focus_search(window, cx);
            } else {
                self.focus.focus(window);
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
                        this.close(exit, window, cx);
                    }
                    DraftEvent::Open(path) => this.open_import(path, window, cx),
                    DraftEvent::Install { owner, spec } => {
                        if !this.worker.managing() {
                            draft.update(cx, |d, cx| {
                                d.installing = true;
                                cx.notify();
                            });
                            this.worker.package_message = None;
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
                    DraftEvent::Remove | DraftEvent::Apply => {
                        let current = draft.read(cx);
                        let mut dest = current.destination.clone();
                        if let Destination::Kind(key) = &dest {
                            let target = current
                                .origin
                                .as_ref()
                                .and_then(|origin| {
                                    this.worker.library.iter().find(|(_, entry)| {
                                        entry.listed
                                            && this.worker.snapshot.project.nodes.get(&entry.stem)
                                                == Some(&origin.path)
                                    })
                                })
                                .or_else(|| this.worker.library.get_key_value(key));
                            let Some((kind, _)) = target.filter(|(_, entry)| {
                                entry.listed && current.buffer.started_with(&entry.source)
                            }) else {
                                draft.update(cx, |d, cx| {
                                    d.reject(
                                        "The node changed on disk. Reopen it before saving.".into(),
                                        cx,
                                    )
                                });
                                return;
                            };
                            dest = if matches!(action, DraftEvent::Remove) {
                                Destination::Remove(kind.clone())
                            } else {
                                Destination::Kind(kind.clone())
                            };
                        }
                        this.worker
                            .queue(Edit::Publish(dest, current.buffer.text.to_string()));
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
        self.worker
            .snapshot
            .graph
            .nodes
            .iter()
            .find(|node| node.id == id)
            .map(|node| node.kind.as_str())
    }

    pub(super) fn node_definition(&self, id: &str) -> Option<&NodeKind> {
        self.worker
            .library
            .get(self.node_kind(id)?)
            .map(AsRef::as_ref)
    }

    pub(super) fn edit_source(
        &mut self,
        dest: Destination,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.file_bar.read(cx).opening() {
            return;
        }
        let definition = match &dest {
            Destination::New | Destination::NewIn(_) => None,
            Destination::Kind(key) => self.worker.library.get(key).map(AsRef::as_ref),
            _ => return,
        };
        if definition.is_none() && !matches!(dest, Destination::New | Destination::NewIn(_)) {
            return;
        }
        let title = Title {
            name: definition.map_or_else(|| "New node".into(), |t| t.metadata.name.clone()),
            icon: definition.map(|t| t.icon.clone()),
            field: None,
        };
        let text = definition.map_or(STARTERS[0].1, |t| &*t.source);
        let language = definition
            .and_then(|entry| self.worker.snapshot.project.nodes.get(&entry.stem))
            .map_or(Language::JavaScript, |path| Language::module(path));
        let draft = cx.new(|cx| Draft::new(dest, title, language, text, window, cx));
        self.begin_edit(draft, window, cx);
    }

    fn edit_text(
        &mut self,
        id: &str,
        click: Option<Pos>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.worker.config_locked(id) || self.file_bar.read(cx).opening() {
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
            name: definition.metadata.name.clone(),
            field: (!field.name.eq_ignore_ascii_case(&definition.metadata.name))
                .then(|| field.name.clone()),
            icon: Some(definition.icon.clone()),
        };
        let dest = Destination::Text(Target::new(id, &field.key));
        let draft = cx.new(|cx| {
            Draft::new(dest, title, field.language, text, window, cx)
                .with_validation(field.validation.clone(), cx)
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
        let preview = value.and_then(|text| field_preview(text, language));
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
                        .font_family(cx.theme().mono_font_family.clone())
                        .when(preview.is_none(), |s| s.text_color(rgb(0x5c645d)))
                        .truncate()
                        .child(preview.unwrap_or_else(|| "Edit code…".into())),
                ),
            )
        } else {
            field
                .py(u(PREVIEW_PADDING))
                .children((1..=PREVIEW_ROWS).map(|n| {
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
                        .when(page.monospace, |s| {
                            s.font_family(cx.theme().mono_font_family.clone())
                        })
                        .when_some(page.size, |s, size| s.text_size(u(size)))
                        .when(!page.wrap, |s| s.whitespace_nowrap())
                        .children(preview.or_else(|| value.map(|_| page.hint.clone()))),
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
        controls::claimed(content, cx)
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

    pub(super) fn source_button(&self, kind: String, cx: &mut Context<Self>) -> Div {
        row()
            .flex_none()
            .justify_center()
            .group("source")
            .cursor_pointer()
            .child(
                symbol("code.svg", px(19.), library::FAINT)
                    .group_hover("source", |s| s.text_color(rgb(instruments::AXES[2]))),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.edit_source(Destination::Kind(kind.clone()), window, cx);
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
        let code = self.authoring.editing() && !self.file_bar.read(cx).covers();
        if code {
            return;
        } else if self.file_key(e, window, cx) {
        } else if self.file_bar.read(cx).gallery() {
            if !self.gallery_key(key, window, cx) {
                return;
            }
        } else if self.authoring.editing() || self.file_bar.read(cx).has_input() {
            return;
        } else if self.variants.is_open() {
            if !self.popup_key(e, window, cx) {
                return;
            }
        } else if self.picker.is_none() && self.menu_key(e, window, cx) {
        } else if self.menu.is_open() {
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
            && matches!(key, "enter" | "return" | "f2")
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
            field_preview("\n\nChapter 1\nHeading", Language::Text).as_deref(),
            Some("Chapter 1\nHeading")
        );
        assert_eq!(
            field_preview("{\n  \"size\": 24,\n  \"color\": 0\n}", Language::Json).as_deref(),
            Some("{ \"size\": 24…")
        );
        assert_eq!(field_preview(" \n ", Language::Text), None);
        assert_eq!(
            field_preview("Résumé\r\n\r\n  café\n\tend", Language::Text).as_deref(),
            Some("Résumé\n\n  café\n  end")
        );
        assert_eq!(
            field_preview("one\ntwo\nthree\nfour\nfive\nsix", Language::Text).as_deref(),
            Some("one\ntwo\nthree\nfour\nfive…")
        );
    }
}
