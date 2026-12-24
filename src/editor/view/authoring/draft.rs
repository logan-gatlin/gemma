mod ime;
mod imports;
pub(super) use imports::Origin;
mod panel;
mod search;
mod wgsl;
use crate::editor::display::Validation;

use super::{
    buffer::{Buffer, LineEdit, Selection},
    surface::Surface,
    *,
};
use gpui::{App, ClipboardItem, EventEmitter, FocusHandle, RenderImage};
use gpui_component::input::RopeExt;
use search::{Search, Tool};
use std::{
    fs, io,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

const LINE_CLIPBOARD: &str = "gemma.whole-line";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Editing,
    Checking,
    Stopping,
    Discard { close_window: bool },
    Remove,
    Changed,
}

impl Mode {
    fn answers(self) -> &'static [&'static str] {
        match self {
            Self::Editing | Self::Checking | Self::Stopping => &[],
            Self::Discard { .. } => &["Keep editing", "Discard"],
            Self::Remove => &["Keep editing", "Move"],
            Self::Changed => &["Keep editing", "Load the file", "Replace the file"],
        }
    }

    fn asks(self) -> bool {
        !self.answers().is_empty()
    }
}

#[derive(Debug, PartialEq)]
enum Disk {
    Same,
    Changed(Arc<str>),
    Gone,
}

pub(super) fn on_disk(path: &Path) -> io::Result<Option<Arc<str>>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text.into())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn compare(buffer: &mut Buffer, expected: &mut Option<Arc<str>>, found: Option<Arc<str>>) -> Disk {
    if found == *expected {
        return Disk::Same;
    }
    let Some(text) = found else {
        return Disk::Gone;
    };
    if buffer.dirty() && buffer.text != *text {
        return Disk::Changed(text);
    }
    buffer.load(&text);
    *expected = Some(text);
    Disk::Same
}

pub(super) enum DraftEvent {
    Open(std::path::PathBuf),
    Install { owner: String, spec: String },
    Publish(Destination),
    Stop,
    Close,
    Quit,
}

pub(super) struct Title {
    pub name: String,
    pub field: Option<String>,
    pub icon: Option<Arc<RenderImage>>,
}

pub(super) struct Diagnostic {
    summary: String,
    full: String,
    pub offset: Option<usize>,
}

fn source_position(message: &str) -> Option<(usize, usize)> {
    message
        .split("gemma:///node-")
        .skip(1)
        .chain(message.split("?gemma=").skip(1))
        .find_map(|tail| {
            let (id, location) = tail.split_once(':')?;
            id.strip_suffix(".js").unwrap_or(id).parse::<usize>().ok()?;
            let (line, rest) = location.split_once(':')?;
            let col = rest.split(|c: char| !c.is_ascii_digit()).next()?;
            Some((
                line.parse::<usize>().ok()?.checked_sub(1)?,
                col.parse::<usize>().ok()?.checked_sub(1)?,
            ))
        })
}

impl Diagnostic {
    fn new(full: String, source: bool, buffer: &Buffer) -> Self {
        let mut summary = full.lines().next().unwrap_or_default().trim();
        if source
            && summary.starts_with("node kind \"node-")
            && let Some((_, reason)) = summary.split_once("\": ")
        {
            summary = reason;
        }
        if summary.starts_with("node \"")
            && let Some((_, reason)) = summary.split_once("): ")
        {
            summary = reason;
        }
        summary = summary.strip_prefix("Uncaught ").unwrap_or(summary);
        let location = if source {
            source_position(&full)
        } else if buffer.language == Language::Json && summary.starts_with("SyntaxError:") {
            summary
                .rsplit_once(" in JSON at position ")
                .and_then(|(reason, position)| {
                    let (_, location) = position.strip_suffix(')')?.split_once(" (line ")?;
                    let (line, col) = location.split_once(" column ")?;
                    let pos = (
                        line.parse::<usize>().ok()?.checked_sub(1)?,
                        col.parse::<usize>().ok()?.checked_sub(1)?,
                    );
                    summary = reason;
                    Some(pos)
                })
        } else {
            None
        };
        let offset = location
            .filter(|(row, _)| *row < buffer.text.lines_len())
            .map(|(row, col)| {
                let line = buffer.line(row);
                let start = buffer.text.offset_to_offset_utf16(line.start);
                buffer
                    .text
                    .offset_utf16_to_offset(start.saturating_add(col))
                    .min(line.end)
            });
        Self {
            summary: summary.to_owned(),
            full,
            offset,
        }
    }
}

struct DragSelection {
    original: Selection,
    clicks: usize,
    _scroll: gpui::Task<()>,
}

pub(super) struct Draft {
    pub destination: Destination,
    pub origin: Option<Origin>,
    pub nested: bool,
    imports: Option<Result<Vec<crate::editor::packages::Import>, String>>,
    pub installing: bool,
    title: Title,
    pub buffer: Buffer,
    pub focus: FocusHandle,
    pub cursor_visible: bool,
    blink: Instant,
    mode: Mode,
    answer: usize,
    disk: Disk,
    pub error: Option<Diagnostic>,
    validation: Option<Arc<Validation>>,
    checking_wgsl: Option<gpui::Task<()>>,
    pub marked: Option<Range<usize>>,
    pub matches: Vec<Range<usize>>,
    tool: Option<Search>,
    find_origin: Selection,
    last_find: String,
    surface: Surface,
    drag: Option<DragSelection>,
}

impl EventEmitter<DraftEvent> for Draft {}

impl Draft {
    pub fn new(
        destination: Destination,
        title: Title,
        language: Language,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let buffer = if matches!(destination, Destination::New | Destination::NewIn(_)) {
            Self::starter(text)
        } else {
            Buffer::new(text, language)
        };
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(550))
                    .await;
                if this
                    .update(cx, |this, cx| {
                        if this.blink.elapsed() >= Duration::from_millis(500) && this.can_edit() {
                            this.cursor_visible = !this.cursor_visible;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            destination,
            origin: None,
            imports: None,
            nested: false,
            installing: false,
            title,
            buffer,
            focus,
            cursor_visible: true,
            blink: Instant::now(),
            mode: Mode::Editing,
            answer: 0,
            disk: Disk::Same,
            error: None,
            validation: None,
            checking_wgsl: None,
            marked: None,
            matches: vec![],
            tool: None,
            find_origin: Selection::default(),
            last_find: String::new(),
            surface: Surface::new(language.code(), cx),
            drag: None,
        }
    }

    fn starter(text: &str) -> Buffer {
        let mut buffer = Buffer::new(text, Language::JavaScript);
        let start = text.find("New node").expect("starter needs a name");
        buffer.select(start..start + "New node".len());
        buffer
    }

    fn can_switch_starter(&self) -> bool {
        matches!(self.destination, Destination::New | Destination::NewIn(_))
            && self.can_edit()
            && self.tool.is_none()
            && self.marked.is_none()
            && !self.buffer.dirty()
    }

    pub fn can_edit(&self) -> bool {
        self.mode == Mode::Editing
    }

    pub fn writable(&self) -> bool {
        self.origin.as_ref().is_none_or(|o| o.editable)
    }

    pub fn lock(&mut self, error: String, cx: &mut Context<Self>) {
        self.origin.iter_mut().for_each(|o| o.editable = false);
        self.reject(error, cx);
    }

    pub fn follow(&mut self, cx: &mut Context<Self>) {
        let Destination::File { path, expected } = &mut self.destination else {
            return;
        };
        let Ok(found) = on_disk(path) else {
            return;
        };
        let revision = self.buffer.revision;
        self.disk = compare(&mut self.buffer, expected, found);
        if self.buffer.revision != revision {
            self.changed(cx);
            self.surface.reveal = false;
        }
        cx.notify();
    }

    fn take_disk(&mut self) -> Option<Arc<str>> {
        let Disk::Changed(text) = std::mem::replace(&mut self.disk, Disk::Same) else {
            return None;
        };
        if let Destination::File { expected, .. } = &mut self.destination {
            *expected = Some(text.clone());
        }
        Some(text)
    }

    pub fn stopped(&mut self, cx: &mut Context<Self>) {
        self.mode = Mode::Editing;
        self.interact(false, cx);
    }

    pub fn reject(&mut self, message: String, cx: &mut Context<Self>) {
        self.mode = Mode::Editing;
        let source = !matches!(self.destination, Destination::Text(_));
        if self.writable()
            && (message.contains("Cannot find module")
                || message.contains("Cannot find package")
                || message.contains("ModuleNotFound"))
        {
            self.scan_imports(cx);
        }
        let error = Diagnostic::new(message, source, &self.buffer);
        if let Some(offset) = error.offset {
            self.buffer.move_to(offset, false);
        }
        self.error = Some(error);
        self.interact(false, cx);
    }

    pub fn checking(&self) -> bool {
        matches!(self.mode, Mode::Checking | Mode::Stopping)
    }

    pub fn ask_before_closing(&mut self, ask: bool, window: &mut Window, cx: &mut Context<Self>) {
        const ASKING: Mode = Mode::Discard { close_window: true };
        if ask {
            self.confirm(ASKING, window, cx);
        } else if self.mode == ASKING {
            self.confirm(Mode::Editing, window, cx);
        }
    }

    fn confirm(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tool(window, cx);
        self.drag = None;
        self.marked = None;
        self.mode = mode;
        self.answer = 0;
        cx.notify();
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.mode {
            Mode::Checking => {
                self.mode = Mode::Stopping;
                cx.emit(DraftEvent::Stop);
                cx.notify();
            }
            Mode::Stopping => {}
            Mode::Editing if self.buffer.dirty() => self.confirm(
                Mode::Discard {
                    close_window: false,
                },
                window,
                cx,
            ),
            Mode::Editing => cx.emit(DraftEvent::Close),
            _ => self.confirm(Mode::Editing, window, cx),
        }
    }

    fn submit(&mut self, remove: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.checking() {
            return;
        }
        if !self.writable() || self.installing {
            return;
        }
        if remove && self.mode != Mode::Remove {
            self.confirm(Mode::Remove, window, cx);
            return;
        }
        if !remove {
            self.follow(cx);
            if matches!(self.disk, Disk::Changed(_)) {
                self.confirm(Mode::Changed, window, cx);
                return;
            }
        }
        if !remove && self.buffer.language == Language::Wgsl {
            self.checking_wgsl = None;
            if let Some(error) =
                wgsl::check(&self.buffer.text.to_string(), self.validation.as_deref())
            {
                if let Some(offset) = error.offset {
                    self.buffer.move_to(offset, false);
                }
                self.error = Some(error);
                self.interact(false, cx);
                return;
            }
        }
        self.confirm(Mode::Checking, window, cx);
        self.error = None;
        let mut dest = self.destination.clone();
        if let Destination::File { path, expected } = &mut dest {
            if remove {
                dest = Destination::Remove(std::mem::take(path));
            } else if self.disk == Disk::Gone {
                *expected = None;
            }
        }
        cx.emit(DraftEvent::Publish(dest));
    }

    fn accept(&mut self, answer: usize, window: &mut Window, cx: &mut Context<Self>) {
        match self.mode {
            _ if answer == 0 => self.cancel(window, cx),
            Mode::Remove => self.submit(true, window, cx),
            Mode::Discard { close_window: true } => cx.emit(DraftEvent::Quit),
            Mode::Discard { .. } => cx.emit(DraftEvent::Close),
            Mode::Changed => {
                let text = self.take_disk();
                if answer > 1 {
                    text.iter().for_each(|text| self.buffer.start_from(text));
                    return self.submit(false, window, cx);
                }
                self.confirm(Mode::Editing, window, cx);
                if let Some(text) = text {
                    self.buffer.load(&text);
                    self.changed(cx);
                }
            }
            _ => {}
        }
    }

    fn interact(&mut self, vertical: bool, cx: &mut Context<Self>) {
        self.blink = Instant::now();
        self.cursor_visible = true;
        self.surface.reveal = true;
        if !vertical {
            self.surface.preferred_x = None;
        }
        cx.notify();
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.imports = None;
        self.error = None;
        self.check_wgsl(cx);
        self.drag = None;
        self.refresh_matches();
        self.interact(false, cx);
    }

    fn tab(&mut self, reverse: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode.asks() {
            let count = self.mode.answers().len();
            let step = if reverse { count - 1 } else { 1 };
            self.answer = (self.answer + step) % count;
            cx.notify();
            return;
        }
        if !self.can_edit() {
            return;
        }
        if let Some(tool) = &self.tool
            && tool.focused(window, cx).is_some()
        {
            if !tool.tab(reverse, window, cx) {
                self.focus.focus(window, cx);
            }
            self.interact(false, cx);
        } else if self.writable() {
            self.marked = None;
            self.buffer.tab(reverse);
            self.changed(cx);
        }
    }

    fn clipboard(&mut self, cut: bool, cx: &mut Context<Self>) {
        let mut range = self.buffer.selection.range();
        let whole_line = range.is_empty() && self.buffer.language.code();
        if whole_line {
            range = self.buffer.line_with_break(self.buffer.row(range.start));
        }
        if range.is_empty() {
            return;
        }
        let text = self.buffer.text.slice(range.clone()).to_string();
        cx.write_to_clipboard(if whole_line {
            ClipboardItem::new_string_with_metadata(text, LINE_CLIPBOARD.into())
        } else {
            ClipboardItem::new_string(text)
        });
        if cut {
            if whole_line {
                self.buffer.lines(LineEdit::Delete);
            } else {
                self.buffer.replace(range, "");
            }
        }
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = e.keystroke.key.as_str();
        let mods = e.keystroke.modifiers;
        let cmd = mods.platform || (mods.control && !mods.alt);
        let shift = mods.shift;
        let word = if cfg!(target_os = "macos") {
            mods.alt
        } else {
            mods.control
        };
        let query = self.tool.as_ref().and_then(|t| t.focused(window, cx));
        let code = self.buffer.language.code();
        let revision = self.buffer.revision;
        let mut vertical = false;
        if query.is_none()
            && matches!(
                key,
                "up" | "down" | "pageup" | "pagedown" | "home" | "end" | "left" | "right"
            )
        {
            self.surface.ensure_layout(&self.buffer, window);
        }
        match key {
            "escape" if self.imports.is_some() => self.imports = None,
            "escape" if self.tool.is_some() => self.close_tool(window, cx),
            "escape" if self.marked.is_some() => self.marked = None,
            "escape" => self.cancel(window, cx),
            "s" if cmd && self.mode != Mode::Remove => self.submit(false, window, cx),
            "w" if cmd && self.can_edit() => self.cancel(window, cx),
            _ if self.mode.asks() => match key {
                "tab" => self.tab(shift, window, cx),
                "left" => self.answer = self.answer.saturating_sub(1),
                "right" => self.answer = (self.answer + 1).min(self.mode.answers().len() - 1),
                "enter" | "return" => self.accept(self.answer, window, cx),
                _ => {}
            },
            _ if !self.can_edit() => {}
            "b" if cmd && self.origin.is_some() => self.toggle_imports(cx),
            _ if !self.writable()
                && query.is_none()
                && !matches!(
                    key,
                    "up" | "down"
                        | "left"
                        | "right"
                        | "home"
                        | "end"
                        | "pageup"
                        | "pagedown"
                        | "f3"
                )
                && !(cmd
                    && matches!(
                        key,
                        "a" | "c" | "f" | "g" | "l" | "insert" | "=" | "+" | "-" | "0"
                    )) => {}
            "h" if mods.control => self.open_tool(Tool::Replace, window, cx),
            "f" if mods.platform && mods.alt => self.open_tool(Tool::Replace, window, cx),
            "f" if cmd => self.open_tool(Tool::Find, window, cx),
            "g" if cmd => self.open_tool(Tool::GoTo, window, cx),
            "f3" => self.next_result(shift, window, cx),
            "enter" | "return" if query == Some(Tool::Replace) => self.replace_match(false, cx),
            "enter" | "return" if query.is_some() => self.next_result(shift, window, cx),
            _ if query.is_some() => return,
            "enter" | "return" if cmd => self.submit(false, window, cx),
            "enter" | "return" => self.buffer.newline(),
            "tab" => self.tab(shift, window, cx),
            "a" if cmd => self.buffer.select(0..self.buffer.text.len()),
            "l" if cmd => self.buffer.select(
                self.buffer
                    .line_with_break(self.buffer.row(self.buffer.selection.head)),
            ),
            "c" | "insert" if cmd => self.clipboard(false, cx),
            "x" if cmd => self.clipboard(true, cx),
            "delete" if shift && !cmd && !self.buffer.selection.empty() => self.clipboard(true, cx),
            "v" | "insert" if cmd || (key == "insert" && shift) => {
                if let Some(item) = cx.read_from_clipboard()
                    && let Some(value) = item.text()
                {
                    self.buffer
                        .paste(&value, item.metadata().is_some_and(|m| m == LINE_CLIPBOARD));
                }
            }
            "z" if cmd => self.buffer.undo(shift),
            "y" if cmd => self.buffer.undo(true),
            "z" if mods.alt && code => self.surface.toggle_wrap(),
            "=" | "+" | "-" | "0" if cmd => {
                let delta = match key {
                    "-" => -1,
                    "0" => 0,
                    _ => 1,
                };
                self.surface.change_size(code, delta);
            }
            "[" | "]" if cmd => self.buffer.lines(if key == "[" {
                LineEdit::Outdent
            } else {
                LineEdit::Indent
            }),
            "/" if cmd
                && matches!(
                    self.buffer.language,
                    Language::JavaScript | Language::TypeScript | Language::Wgsl
                ) =>
            {
                self.buffer.lines(LineEdit::Comment)
            }
            "k" if cmd && shift => self.buffer.lines(LineEdit::Delete),
            "d" if cmd && shift => self.buffer.lines(LineEdit::Duplicate),
            "up" | "down" if mods.alt && !cfg!(target_os = "macos") => {
                self.buffer.lines(if key == "up" {
                    LineEdit::MoveUp
                } else {
                    LineEdit::MoveDown
                });
            }
            "up" | "down" if mods.platform => {
                self.buffer.move_to(
                    if key == "up" {
                        0
                    } else {
                        self.buffer.text.len()
                    },
                    shift,
                );
            }
            "up" | "down" | "pageup" | "pagedown" => {
                self.surface.vertical(
                    &mut self.buffer,
                    key.ends_with("down"),
                    key.starts_with("page"),
                    shift,
                    window,
                );
                vertical = true;
            }
            "home" | "end" if cmd => {
                self.buffer.move_to(
                    if key == "home" {
                        0
                    } else {
                        self.buffer.text.len()
                    },
                    shift,
                );
            }
            "home" | "end" => self
                .surface
                .line_edge(&mut self.buffer, key == "end", shift),
            "left" | "right" if mods.platform => {
                self.surface
                    .line_edge(&mut self.buffer, key == "right", shift)
            }
            "left" | "right" => self.buffer.horizontal(key == "right", shift, word),
            "backspace" | "delete" => self.buffer.delete(key == "delete", word),
            _ => return,
        }
        window.prevent_default();
        cx.stop_propagation();
        self.marked = None;
        if self.buffer.revision != revision {
            self.changed(cx);
        } else {
            self.interact(vertical, cx);
        }
    }

    fn selection_at(&self, offset: usize, clicks: usize) -> Selection {
        match clicks {
            1 => Selection::at(offset),
            2 => self.buffer.word(offset).into(),
            _ => self.buffer.line_with_break(self.buffer.row(offset)).into(),
        }
    }

    fn press(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_edit() {
            return;
        }
        self.focus.focus(window, cx);
        self.marked = None;
        self.surface.ensure_layout(&self.buffer, window);
        let gutter = self.buffer.language.code()
            && e.position.x < self.surface.bounds.left() + self.surface.gutter - px(5.);
        let clicks = if gutter { 3 } else { e.click_count };
        let offset = self.surface.hit(&self.buffer, e.position, clicks == 2);
        let mut selection = self.selection_at(offset, clicks);
        if e.modifiers.shift {
            selection.anchor = self.buffer.selection.anchor;
        }
        self.buffer.select(selection);
        self.drag = Some(DragSelection {
            original: selection,
            clicks,
            _scroll: cx.spawn_in(window, async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(35))
                        .await;
                    if this
                        .update_in(cx, |this, window, cx| {
                            let position = window.mouse_position();
                            if this.surface.drag_scroll(position, &this.buffer, window) {
                                this.drag_to(position, cx);
                                cx.notify();
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }),
        });
        self.interact(false, cx);
        self.surface.reveal = false;
        cx.stop_propagation();
    }

    fn drag_to(&mut self, position: Pos, cx: &mut Context<Self>) {
        let Some(drag) = &self.drag else { return };
        let offset = self.surface.hit(&self.buffer, position, drag.clicks == 2);
        let target = self.selection_at(offset, drag.clicks);
        let selection = if target.anchor < drag.original.anchor && drag.clicks > 1 {
            Selection {
                anchor: drag.original.head,
                head: target.anchor,
            }
        } else {
            Selection {
                anchor: drag.original.anchor,
                head: target.head,
            }
        };
        if selection != self.buffer.selection {
            self.buffer.select(selection);
            self.interact(false, cx);
            self.surface.reveal = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_takes_over_a_changed_file_until_someone_types() {
        let text = |text: &str| Some(Arc::<str>::from(text));
        let mut expected = text("one\ntwo\nthree\n");
        let mut b = Buffer::new(expected.as_deref().unwrap(), Language::JavaScript);
        b.move_to(b.go_to("3:3").unwrap(), false);
        let disk = compare(&mut b, &mut expected, text("one\n// new\ntwo\nthree\n"));
        assert_eq!(disk, Disk::Same);
        assert_eq!(b.position(b.selection.head), (4, 3));
        assert!(!b.dirty());

        b.type_text("x");
        let typed = b.text.to_string();
        let found = text("other");
        let disk = compare(&mut b, &mut expected, found.clone());
        assert_eq!(disk, Disk::Changed("other".into()));
        assert_eq!(compare(&mut b, &mut expected, None), Disk::Gone);
        assert_eq!(b.text.to_string(), typed);
        assert_ne!(expected, found);

        let disk = compare(&mut b, &mut expected, text(&typed));
        assert_eq!((disk, b.dirty()), (Disk::Same, false));
        b.load("other");
        b.undo(false);
        assert_eq!(b.text.to_string(), typed);
        assert!(b.dirty());
    }

    #[tokio::test]
    async fn a_bun_module_error_points_at_the_bad_token_after_a_surrogate_pair() {
        let source = "export default {\n  name: '🪟', value: = 12,\n};";
        let mut engine = gemma::Engine::new().unwrap();
        let message = engine
            .register("node-27", source)
            .await
            .unwrap_err()
            .to_string();
        let b = Buffer::new(source, Language::JavaScript);
        let error = Diagnostic::new(message.clone(), true, &b);
        assert_eq!(error.offset, source.find('='), "{message}");
        assert!(
            error.summary.starts_with("SyntaxError:"),
            "{}",
            error.summary
        );
        assert_eq!(error.full, message);
        let config_error = Diagnostic::new(message, false, &b);
        assert_eq!(config_error.offset, None);
    }

    #[test]
    fn only_an_explicit_json_parse_location_points_inside_a_config_string() {
        let b = Buffer::new("{\n  \"size\": 12\n  \"weight\": 500\n}", Language::Json);
        let message = r#"node "node-4-5" (node-4): SyntaxError: Expected ',' or '}' after property value in JSON at position 17 (line 3 column 3)"#;
        let error = Diagnostic::new(message.into(), false, &b);
        assert_eq!(error.offset, b.go_to("3:3"));
        assert_eq!(
            error.summary,
            "SyntaxError: Expected ',' or '}' after property value"
        );
        let validation = "node \"node-4-5\" (node-4): TypeError: Expected a positive size\n at gemma:///node-12.js:1:2";
        let error = Diagnostic::new(validation.into(), false, &b);
        assert_eq!(error.offset, None);
        assert_eq!(error.summary, "TypeError: Expected a positive size");
    }
}
