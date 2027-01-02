mod imports;
mod preview;
pub(super) use imports::Origin;
mod render;
mod search;

use super::{
    buffer::{Buffer, LineEdit, Selection},
    surface::{Shown, Surface},
    *,
};
use crate::editor::worker::Compiler;
use gemma::project::moved;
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
    Reading,
    Checking,
    Stopping,
    Discard { close_window: bool },
    Changed,
}

impl Mode {
    fn answers(self) -> &'static [&'static str] {
        match self {
            Self::Editing | Self::Reading | Self::Checking | Self::Stopping => &[],
            Self::Discard { .. } => &["Keep editing", "Discard"],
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
    Copy(String, Pos),
    Publish(Destination),
    Stop,
    Close,
    Quit,
    Menu(Pos),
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

impl Diagnostic {
    fn new(full: String, file: Option<&Path>, buffer: &Buffer) -> Self {
        let own = file.and_then(|file| trace::places(&full).find(|place| place.is_in(file)));
        let own = own.filter(|place| (1..=buffer.text.lines_len()).contains(&place.line));
        let offset = own.map(|place| {
            let line = buffer.line(place.line - 1);
            let start = buffer.text.offset_to_offset_utf16(line.start);
            let at = start.saturating_add(place.column.saturating_sub(1));
            buffer.text.offset_utf16_to_offset(at).min(line.end)
        });
        let summary = match file.and_then(Path::parent) {
            Some(home) if offset.is_none() => trace::brief(&full, home),
            _ => trace::message(&full).to_owned(),
        };
        Self {
            summary,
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
    pub close: Gap,
    pub copy: Gap,
    pub destination: Destination,
    pub origin: Option<Origin>,
    pub nested: bool,
    pub card: Option<String>,
    pub hand: Option<usize>,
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
    reading: Option<gpui::Task<()>>,
    pub error: Option<Diagnostic>,
    pub preview: Option<Compiler>,
    running: Option<gpui::Task<()>>,
    pub matches: Vec<Range<usize>>,
    tool: Option<Search>,
    find_origin: Selection,
    last_find: String,
    surface: Surface,
    drag: Option<DragSelection>,
    help: Vec<(String, String)>,
    helping: bool,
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
            close: Gap::default(),
            copy: Gap::default(),
            destination,
            origin: None,
            imports: None,
            nested: false,
            card: None,
            hand: None,
            installing: false,
            title,
            buffer,
            focus,
            cursor_visible: true,
            blink: Instant::now(),
            mode: Mode::Editing,
            answer: 0,
            disk: Disk::Same,
            reading: None,
            error: None,
            preview: None,
            running: None,
            matches: vec![],
            tool: None,
            find_origin: Selection::default(),
            last_find: String::new(),
            surface: Surface::new(language.code()),
            drag: None,
            help: vec![],
            helping: false,
        }
    }

    pub fn teach(&mut self, help: Vec<(String, String)>, window: &Window) {
        self.helping = !help.is_empty() && window.viewport_size().width > px(900.);
        self.help = help;
    }

    fn starter(text: &str) -> Buffer {
        let mut buffer = Buffer::new(text, Language::TypeScript);
        let start = text.find("New node").expect("starter needs a name");
        buffer.select(start..start + "New node".len());
        buffer
    }

    fn can_switch_starter(&self) -> bool {
        matches!(self.destination, Destination::New | Destination::NewIn(_))
            && self.can_edit()
            && self.tool.is_none()
            && self.buffer.marked.is_none()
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

    pub fn move_to(&mut self, from: &Path, to: &Path, cx: &mut Context<Self>) {
        if let Some(origin) = &mut self.origin {
            origin.path = moved(&origin.path, from, to);
            origin.root = moved(&origin.root, from, to);
        }
        if let Destination::File { path, .. } = &mut self.destination {
            *path = moved(path, from, to);
        }
        self.reading = None;
        if self.mode == Mode::Reading {
            self.refresh(true, cx);
        } else {
            self.follow(cx);
        }
    }

    pub fn follow(&mut self, cx: &mut Context<Self>) {
        if !self.checking() {
            self.refresh(false, cx);
        }
    }

    fn refresh(&mut self, save: bool, cx: &mut Context<Self>) {
        let Destination::File { path, .. } = &self.destination else {
            return;
        };
        let path = path.clone();
        let read = crate::editor::disk::read(cx.background_executor(), move || {
            let found = on_disk(&path);
            (path, found)
        });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let found = read.await;
            let _ = this.update(cx, |this, cx| {
                let Destination::File { path, expected } = &mut this.destination else {
                    return;
                };
                let Some((file, found)) = found else {
                    if save {
                        this.reject(crate::editor::disk::SILENT.into(), cx);
                    }
                    return;
                };
                if *path != file {
                    return;
                }
                let found = match found {
                    Ok(found) => found,
                    Err(error) => {
                        if save {
                            this.reject(error.to_string(), cx);
                        }
                        return;
                    }
                };
                let revision = this.buffer.revision;
                this.disk = compare(&mut this.buffer, expected, found);
                if this.buffer.revision != revision {
                    this.changed(cx);
                    this.surface.reveal = false;
                }
                if save && this.mode == Mode::Reading {
                    if matches!(this.disk, Disk::Changed(_)) {
                        this.mode = Mode::Changed;
                        this.answer = 0;
                    } else {
                        this.publish(cx);
                    }
                }
                cx.notify();
            });
        }));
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
        if self.writable()
            && (message.contains("Cannot find module")
                || message.contains("Cannot find package")
                || message.contains("ModuleNotFound"))
        {
            self.scan_imports(cx);
        }
        let whose = format!("{}: ", self.title.name);
        let message = message.strip_prefix(&whose).unwrap_or(&message).to_owned();
        let file = self.origin.as_ref().map(|origin| &*origin.path);
        let error = Diagnostic::new(message, file, &self.buffer);
        if let Some(offset) = error.offset {
            self.buffer.move_to(offset, false);
        }
        self.error = Some(error);
        self.interact(false, cx);
    }

    pub fn checking(&self) -> bool {
        matches!(self.mode, Mode::Reading | Mode::Checking | Mode::Stopping)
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
        self.buffer.marked = None;
        self.mode = mode;
        self.answer = 0;
        cx.notify();
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.mode {
            Mode::Reading => {
                self.reading = None;
                self.confirm(Mode::Editing, window, cx);
            }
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

    pub(super) fn cancel_hand(&mut self, cx: &mut Context<Self>) {
        self.hand = None;
        self.running = None;
        self.reading = None;
        self.stopped(cx);
    }

    pub(super) fn replace_all(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.buffer.select(0..self.buffer.text.len());
        self.buffer.paste(text, false);
        self.hand = Some(self.buffer.revision);
        self.changed(cx);
        self.submit(window, cx);
    }

    pub(super) fn refused(&self, cx: &mut Context<Self>) -> String {
        cx.emit(DraftEvent::Close);
        let Some(error) = &self.error else {
            return "The file changed while the page was open. Use `look` before writing it."
                .into();
        };
        let Some(offset) = error.offset else {
            return error.full.clone();
        };
        let line = self.buffer.row(offset);
        let start = self.buffer.line(line).start;
        let column = self
            .buffer
            .text
            .slice(start..offset)
            .to_string()
            .chars()
            .count()
            + 1;
        format!("Line {}, column {column}: {}", line + 1, error.full)
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.checking() {
            return;
        }
        if !self.writable() || self.installing {
            return;
        }
        if self.preview.is_some() && self.running.is_none() && self.error.is_some() {
            return;
        }
        self.confirm(Mode::Reading, window, cx);
        if self.running.is_some() {
            return;
        }
        if matches!(self.destination, Destination::File { .. }) {
            self.refresh(true, cx);
        } else {
            self.publish(cx);
        }
    }

    fn publish(&mut self, cx: &mut Context<Self>) {
        self.mode = Mode::Checking;
        self.running = None;
        self.error = None;
        let mut dest = self.destination.clone();
        if let Destination::File { expected, .. } = &mut dest
            && self.disk == Disk::Gone
        {
            if self.hand.is_some() {
                return self.reject("The node file was deleted.".into(), cx);
            }
            *expected = None;
        }
        cx.emit(DraftEvent::Publish(dest));
    }

    fn accept(&mut self, answer: usize, window: &mut Window, cx: &mut Context<Self>) {
        match self.mode {
            _ if answer == 0 => self.cancel(window, cx),
            Mode::Discard { close_window: true } => cx.emit(DraftEvent::Quit),
            Mode::Discard { .. } => cx.emit(DraftEvent::Close),
            Mode::Changed => {
                let text = self.take_disk();
                if answer > 1 {
                    text.iter().for_each(|text| self.buffer.start_from(text));
                    return self.submit(window, cx);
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
        self.preview(cx);
        self.drag = None;
        self.refresh_matches();
        self.interact(false, cx);
    }

    fn tab(&mut self, reverse: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode.asks() {
            let key = if reverse { "left" } else { "right" };
            answered(key, &mut self.answer, self.mode.answers().len());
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

    pub fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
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
        let revision = self.buffer.revision;
        let stroke = &e.keystroke;
        let (tabs, command) = (keys::tabs(stroke), keys::code(stroke));
        let marks = !self.buffer.selection.empty();
        let edit = keys::edit(stroke).filter(|_| marks || key != "delete");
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
            "escape" if self.buffer.marked.is_some() => {}
            "escape" => self.cancel(window, cx),
            _ if tabs == Some(keys::Tabs::Save) => self.submit(window, cx),
            _ if tabs == Some(keys::Tabs::Close) && self.can_edit() => self.cancel(window, cx),
            "tab" if self.mode.asks() => self.tab(shift, window, cx),
            _ if self.mode.asks() => {
                let chosen = answered(key, &mut self.answer, self.mode.answers().len());
                if let Some(chosen) = chosen.filter(|_| !e.is_held) {
                    self.accept(chosen, window, cx);
                }
            }
            _ if tabs.is_some() => return,
            _ if !self.can_edit() => {}
            _ if edit.is_some() || command.is_some() => {
                let done = edit.is_some_and(|edit| self.edit(edit, window, cx));
                if !done && !command.is_some_and(|command| self.command(command, window, cx)) {
                    return;
                }
            }
            _ if !self.writable()
                && query.is_none()
                && !matches!(
                    key,
                    "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown"
                ) => {}
            "enter" | "return" if query == Some(Tool::Replace) => self.replace_match(false, cx),
            "enter" | "return" if query.is_some() => self.next_result(shift, window, cx),
            _ if query.is_some() => return,
            "enter" | "return" => self.buffer.newline(),
            "tab" => self.tab(shift, window, cx),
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
        self.settle(revision, vertical, cx);
    }

    fn settle(&mut self, revision: usize, vertical: bool, cx: &mut Context<Self>) {
        self.buffer.marked = None;
        if self.buffer.revision != revision {
            self.changed(cx);
        } else {
            self.interact(vertical, cx);
        }
    }

    pub fn strike(&mut self, edit: keys::Edit, window: &mut Window, cx: &mut Context<Self>) {
        if self.can_edit() {
            let revision = self.buffer.revision;
            self.edit(edit, window, cx);
            self.settle(revision, false, cx);
        }
    }

    fn searches(&self, window: &Window, cx: &App) -> bool {
        let tool = self.tool.as_ref();
        tool.is_some_and(|tool| tool.focused(window, cx).is_some())
    }

    fn edit(&mut self, edit: keys::Edit, window: &mut Window, cx: &mut Context<Self>) -> bool {
        use keys::Edit;
        let writes = self.writable();
        match edit {
            Edit::Find => self.open_tool(Tool::Find, window, cx),
            _ if self.searches(window, cx) => return false,
            Edit::SelectAll => self.buffer.select(0..self.buffer.text.len()),
            Edit::Copy => self.clipboard(false, cx),
            _ if !writes => {}
            Edit::Cut => self.clipboard(true, cx),
            Edit::Undo => self.buffer.undo(false),
            Edit::Redo => self.buffer.undo(true),
            Edit::Paste => {
                if let Some(item) = cx.read_from_clipboard()
                    && let Some(value) = item.text()
                {
                    self.buffer
                        .paste(&value, item.metadata().is_some_and(|m| m == LINE_CLIPBOARD));
                }
            }
        }
        true
    }

    fn command(
        &mut self,
        command: keys::Code,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        use keys::Code;
        let writes = self.writable();
        match command {
            Code::Increase => change_font_size(1, cx),
            Code::Decrease => change_font_size(-1, cx),
            Code::Reset => change_font_size(0, cx),
            Code::Next => self.next_result(false, window, cx),
            Code::Previous => self.next_result(true, window, cx),
            Code::Replace => self.open_tool(Tool::Replace, window, cx),
            Code::Imports if self.origin.is_some() => self.toggle_imports(cx),
            Code::Imports => {}
            _ if self.searches(window, cx) => return false,
            Code::Line => self.buffer.select(
                self.buffer
                    .line_with_break(self.buffer.row(self.buffer.selection.head)),
            ),
            Code::Wrap if self.buffer.language.code() => {
                settings::set("wrap_lines", !settings::wrap_lines(), cx);
            }
            Code::Wrap => {}
            _ if !writes => {}
            Code::Save => self.submit(window, cx),
            Code::Comment if self.buffer.language.comments() => {
                self.buffer.lines(LineEdit::Comment);
            }
            Code::Comment => {}
            Code::Indent => self.buffer.lines(LineEdit::Indent),
            Code::Outdent => self.buffer.lines(LineEdit::Outdent),
            Code::Rise => self.buffer.lines(LineEdit::MoveUp),
            Code::Sink => self.buffer.lines(LineEdit::MoveDown),
            Code::Double => self.buffer.lines(LineEdit::Duplicate),
            Code::Remove => self.buffer.lines(LineEdit::Delete),
        }
        true
    }

    pub fn edit_line(&mut self, edit: LineEdit, cx: &mut Context<Self>) {
        if self.can_edit() && self.writable() {
            self.buffer.lines(edit);
            self.buffer.marked = None;
            self.changed(cx);
        }
    }

    fn point(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if !self.can_edit() {
            return;
        }
        self.surface.ensure_layout(&self.buffer, window);
        let offset = self.surface.hit(&self.buffer, e.position, false);
        if self.buffer.point(offset) {
            self.interact(false, cx);
        }
        cx.emit(DraftEvent::Menu(e.position));
    }

    fn press(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_edit() {
            return;
        }
        self.focus.focus(window, cx);
        self.surface.ensure_layout(&self.buffer, window);
        let gutter = self.buffer.language.code()
            && e.position.x < self.surface.bounds.left() + self.surface.gutter - px(5.);
        let clicks = if gutter { 3 } else { e.click_count };
        let offset = self.surface.hit(&self.buffer, e.position, clicks == 2);
        let mut selection = self.buffer.unit(offset, clicks);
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
        if self.buffer.drag(drag.original, offset, drag.clicks) {
            self.interact(false, cx);
            self.surface.reveal = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::Fixture;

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
        let source = "export default class {\n  static test = ''; title = '🪟'; value = = 12;\n}";
        let mut engine = gemma::Engine::new().unwrap();
        let message = engine.fixture("node-27", source).unwrap_err().to_string();
        let b = Buffer::new(source, Language::JavaScript);
        let own = Path::new("/node-1.ts");
        let error = Diagnostic::new(message.clone(), Some(own), &b);
        assert_eq!(error.offset, source.rfind('='), "{message}");
        assert_eq!(error.summary, trace::message(&message));
        let elsewhere = Diagnostic::new(message.clone(), Some(Path::new("/x/b.js")), &b);
        assert_eq!(elsewhere.offset, None);
        assert!(elsewhere.summary.ends_with("(node-1.ts, line 2)"));
        assert_eq!(Diagnostic::new(message, None, &b).offset, None);
    }
}
