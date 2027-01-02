mod attachments;
mod format;
use super::{
    hand::arrow,
    palette::{BLUE, CREAM, CREASE, FADED, FOCUS, INK, IVORY, PALE, RULE, SKY},
    *,
};
use crate::editor::{
    buffer::Buffer,
    display::Language,
    hand::{
        Seat,
        chat::{Attachment, Halt, Id, Message},
    },
    motion::{self, Glide},
};
use crate::{
    habits,
    mcp::{STARTS, Why, found},
    settings::{
        self,
        keys::{self, Edit},
    },
};
use gpui::{
    App, ClipboardItem, FollowMode, HighlightStyle, ListAlignment, ListState, PlatformInput,
    ScrollHandle, Size, StyledText,
};
use std::path::{Path, PathBuf};

const GET: &str = "https://claude.com/claude-code";

struct Draft {
    buffer: Buffer,
    list: ListState,
    first: Option<Id>,
    scroll: ScrollHandle,
    seen: (usize, usize),
    actions: Option<Id>,
    notice: Option<String>,
    attachments: Vec<Attachment>,
    loading: usize,
}

impl Default for Draft {
    fn default() -> Self {
        let list = ListState::new(0, ListAlignment::Bottom, px(40.));
        list.set_follow_mode(FollowMode::Tail);
        Self {
            buffer: Buffer::new("", Language::Text),
            list,
            first: None,
            scroll: ScrollHandle::new(),
            seen: (0, 0),
            actions: None,
            notice: None,
            attachments: vec![],
            loading: 0,
        }
    }
}

pub(in crate::editor) struct Chat {
    pub open: bool,
    slide: Glide,
    width: f32,
    resizing: bool,
    drafts: HashMap<usize, Draft>,
    left: HashMap<PathBuf, Draft>,
    panel: Gap,
    typing: bool,
    selecting: bool,
    text: Option<gpui::TextLayout>,
    found: Option<bool>,
    others: bool,
}

impl Default for Chat {
    fn default() -> Self {
        Self {
            open: false,
            slide: Glide::rest(0.),
            width: habits::known(|habits| habits.chat).unwrap_or(340.),
            resizing: false,
            drafts: HashMap::new(),
            left: HashMap::new(),
            panel: Gap::default(),
            typing: false,
            selecting: false,
            text: None,
            found: None,
            others: false,
        }
    }
}

impl Chat {
    pub(in crate::editor) fn left(&mut self, room: usize, path: &Path) {
        if let Some(draft) = self.drafts.remove(&room)
            && !(draft.buffer.text.len() == 0 && draft.attachments.is_empty())
        {
            self.left.insert(path.to_owned(), draft);
        }
    }

    pub(in crate::editor) fn take_up(&mut self, room: usize, path: &Path) {
        if let Some(draft) = self.left.remove(path) {
            self.drafts.entry(room).or_insert(draft);
        }
    }

    pub(super) fn rest(&mut self) {
        self.typing = false;
    }

    pub(in crate::editor) fn write(&mut self) {
        self.typing = self.open;
    }

    fn width(&self, window: &Window) -> f32 {
        self.width
            .max(300.)
            .min(f32::from(window.viewport_size().width) * 0.75)
    }
}

fn notice(said: String) -> Div {
    column()
        .flex_none()
        .mx(px(12.))
        .mb(px(8.))
        .p(px(12.))
        .gap(px(8.))
        .rounded(px(12.))
        .bg(rgb(PALE))
        .text_size(px(13.))
        .line_height(px(18.))
        .child(said)
}

fn tried(status: Option<u64>) -> String {
    match status {
        None => "Claude can’t reach Anthropic and is trying again. Is this computer online?".into(),
        Some(status) => {
            format!("Anthropic does not answer now ({status}). Claude is trying again.")
        }
    }
}

fn refusal(why: &Why, cx: &Context<Tabs>) -> Div {
    let shut = *why == Why::Off && !settings::allow_ai();
    let said = match why {
        Why::Off if shut => {
            "AI is not allowed to work in Gemma. You turned it off in the settings.".into()
        }
        Why::Off => "AI is allowed to work in Gemma again.".into(),
        Why::Missing => {
            "Claude is not installed here. Get Claude Code, sign in to it and try again.".into()
        }
        Why::SignedOut => {
            "Claude is not signed in. Type claude in a terminal, sign in there and try again.".into()
        }
        Why::Limit(Some(at)) => {
            format!("Your Claude usage limit is reached. Try again when it resets: {at}.")
        }
        Why::Limit(None) => "Your Claude usage limit is reached. Try again later.".into(),
        Why::Unsafe => {
            "Claude brought tools that can do more than work in Gemma, so Gemma closed it. Update Claude Code and try again.".into()
        }
        Why::Old => "This Claude Code is too old for Gemma. Update it and try again.".into(),
        Why::NoNode => {
            "Claude Code needs Node.js, and Gemma did not find it. Install Node.js and try again.".into()
        }
        Why::Forgot => "Claude could not open this conversation. Try again.".into(),
        Why::Failed(said) => format!("Claude could not answer. {said}"),
    };
    let button = match shut {
        true => quiet_button("Settings", cx, Tabs::toggle_settings),
        false => quiet_button("Try again", cx, Tabs::ask_again),
    };
    let get = (*why == Why::Missing).then(|| {
        let get = quiet_button("Get Claude Code", cx, |_, _, cx| cx.open_url(GET));
        get.bg(rgb(CREAM))
    });
    let buttons = row().gap(px(6.)).children(get);
    notice(said).child(buttons.child(button.bg(rgb(CREAM))))
}

fn copy(text: String, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
}

impl Tabs {
    pub(in crate::editor) fn toggle_chat(&mut self, guest: Option<usize>, cx: &mut Context<Self>) {
        self.load_chat(cx);
        let name = guest
            .and_then(|id| self.hand.seats.iter().find(|s| s.id == id))
            .map(|s| s.name.clone());
        let last = self.speaking_to().map(|seat| &seat.name);
        let change = name.as_ref().is_some_and(|n| Some(n) != last);
        let room = self.here();
        let chat = self.hand.chats.entry(room).or_default();
        let panel = &mut self.hand.panel;
        panel.open = !panel.open || change;
        panel.typing = panel.open;
        panel.others = false;
        if let Some(name) = name {
            chat.speak_to(&name);
        }
        panel
            .slide
            .go(f32::from(panel.open), motion::TRAVEL, Instant::now());
        if panel.open {
            let finds = cx
                .background_executor()
                .spawn(async { STARTS && found().is_some() });
            cx.spawn(async move |tabs, cx| {
                let found = finds.await;
                let _ = tabs.update(cx, |tabs, cx| {
                    tabs.hand.panel.found = Some(found);
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }

    pub(in crate::editor) fn size_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.hand.chats.contains_key(&self.here()) {
            self.load_chat(cx)
        }
        let now = Instant::now();
        let panel = &self.hand.panel;
        if panel.slide.moving(now) {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        let wide = self.chat_width(window, cx);
        for editor in [Some(self.front.clone()), self.home.clone()]
            .into_iter()
            .flatten()
        {
            if editor.read(cx).aimed.chat != wide {
                editor.update(cx, |editor, cx| {
                    editor.aimed.chat = wide;
                    editor.redraw(cx);
                    cx.notify();
                });
            }
        }
    }

    fn chat_width(&self, window: &Window, cx: &App) -> Pixels {
        if self.front.read(cx).visit.is_some() {
            return px(0.);
        }
        let panel = &self.hand.panel;
        px(panel.width(window) * panel.slide.at(Instant::now()).clamp(0., 1.))
    }

    pub(in crate::editor) fn beside_chat(&self, window: &Window, cx: &App) -> Size<Pixels> {
        let mut view = window.viewport_size();
        view.width -= self.chat_width(window, cx);
        view
    }

    fn speaking_to(&self) -> Option<&Seat> {
        let chat = self.hand.chats.get(&self.here());
        let last = chat.map_or("", |chat| &chat.last);
        let seats = || self.hand.seats.iter().filter(|seat| self.present(seat));
        let listens = seats().find(|seat| seat.listens);
        let named = seats().find(|seat| seat.name == last);
        named
            .filter(|seat| !seat.away || listens.is_none())
            .or(listens)
            .or_else(|| seats().next())
    }

    fn visit_card(
        &mut self,
        name: &str,
        id: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Ok(desk) = self.know(cx) else { return };
        let names = self.hand.names(desk);
        let Some(id) = id
            .map(|id| names.of(id).map(|_| id))
            .unwrap_or_else(|| names.find(name))
            .map(str::to_owned)
        else {
            let room = self.here();
            self.hand.panel.drafts.entry(room).or_default().notice =
                Some(format!("{name} is no longer here."));
            cx.notify();
            return;
        };
        self.user_act(window, cx);
        self.front.update(cx, |editor, cx| {
            let view = editor.canvas_size(window);
            editor.go_to(&id, view);
            editor.frame_cards(true, view);
            editor.redraw(cx);
            cx.notify();
        });
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self
            .speaking_to()
            .map(|s| s.name.clone())
            .unwrap_or_default();
        let room = self.here();
        let draft = self.hand.panel.drafts.entry(room).or_default();
        let text = draft.buffer.text.to_string();
        if draft.loading > 0 || (text.trim().is_empty() && draft.attachments.is_empty()) {
            return;
        }
        draft.notice = None;
        draft.actions = None;
        draft.buffer = Buffer::new("", Language::Text);
        draft.list.set_follow_mode(FollowMode::Tail);
        let attachments = std::mem::take(&mut draft.attachments);
        self.send_message(name, text, attachments, window, cx);
    }

    pub(in crate::editor) fn chat_input(
        &mut self,
        event: &PlatformInput,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<bool> {
        let room = self.here();
        let panel = &mut self.hand.panel;
        let bounds = panel.panel.get();
        if panel.open
            && self.hand.pressing
            && let PlatformInput::MouseUp(e) = event
            && bounds.contains(&e.position)
            && let Some(Drag::Move(carry)) = &self.front.read(cx).drag
            && carry.moved
        {
            let ids = carry.cards().cloned().collect();
            self.front.update(cx, |editor, cx| {
                editor.drag = None;
                editor.dock(None);
                editor.redraw(cx);
                cx.notify();
            });
            self.attach_cards(ids, cx);
            return None;
        }
        if let PlatformInput::FileDrop(drop) = event {
            use gpui::FileDropEvent::*;
            match drop {
                Entered { position, .. } | Pending { position } | Submit { position }
                    if bounds.contains(position) =>
                {
                    return Some(true);
                }
                Ended | Exited => return Some(true),
                _ => {}
            }
        }
        if panel.open
            && let PlatformInput::MouseDown(e) = event
            && e.button == MouseButton::Left
            && bounds.contains(&e.position)
            && e.position.x - bounds.left() < px(7.)
        {
            panel.resizing = true;
            return Some(false);
        }
        if panel.resizing {
            match event {
                PlatformInput::MouseUp(_) => {
                    panel.resizing = false;
                    let width = panel.width;
                    habits::learn(move |habits| habits.chat = Some(width));
                    return Some(false);
                }
                PlatformInput::MouseMove(e) if e.pressed_button == Some(MouseButton::Left) => {
                    panel.width = (window.viewport_size().width - e.position.x).into();
                    cx.notify();
                    return Some(false);
                }
                PlatformInput::MouseMove(_) => panel.resizing = false,
                _ => {}
            }
        }
        if panel.selecting {
            match event {
                PlatformInput::MouseUp(_) => panel.selecting = false,
                PlatformInput::MouseMove(e) if e.pressed_button == Some(MouseButton::Left) => {
                    if let Some(layout) = &panel.text {
                        let b = &mut panel.drafts.entry(room).or_default().buffer;
                        let i = layout.index_for_position(e.position).unwrap_or_else(|i| i);
                        b.move_to(i.min(b.text.len()), true);
                        cx.notify();
                    }
                    return Some(false);
                }
                PlatformInput::MouseMove(_) => panel.selecting = false,
                _ => {}
            }
        }
        let over = |p: Pos| panel.panel.get().contains(&p) || self.hand.marks.get().contains(&p);
        match event {
            PlatformInput::MouseDown(e) if over(e.position) => {
                if self.hand.holder.is_none() && panel.panel.get().contains(&e.position) {
                    self.front
                        .update(cx, |editor, cx| editor.press_beside(window, cx));
                }
                return Some(true);
            }
            PlatformInput::MouseDown(_) => {
                if std::mem::take(&mut panel.typing) {
                    cx.notify()
                }
            }
            PlatformInput::MouseMove(e) if over(e.position) => return Some(true),
            PlatformInput::MouseUp(e) if !self.hand.pressing && over(e.position) => {
                return Some(true);
            }
            PlatformInput::Scroll(e) if over(e.position) => return Some(true),
            PlatformInput::Touch(e) if !self.hand.pressing && over(e.position) => {
                return Some(true);
            }
            PlatformInput::KeyUp(e)
                if panel.typing && e.code.is_none_or(|key| !self.hand.keys.contains(&key)) =>
            {
                return Some(false);
            }
            PlatformInput::KeyDown(e) if panel.open && panel.typing => {
                let key = &e.keystroke;
                let ctrl = key.modifiers.control || key.modifiers.platform;
                let shift = key.modifiers.shift;
                let b = &mut panel.drafts.entry(room).or_default().buffer;
                let marks = !b.selection.empty();
                let edit = keys::edit(key).filter(|_| marks || key.key != "delete");
                match key.key.as_str() {
                    _ if keys::tabs(key) == Some(keys::Tabs::Settings) => {
                        if !e.is_held {
                            self.toggle_settings(window, cx);
                        }
                    }
                    _ if let Some(edit) = edit => match edit {
                        Edit::Undo | Edit::Redo => b.undo(edit == Edit::Redo),
                        Edit::Cut | Edit::Copy => {
                            copy(b.selected(), cx);
                            if edit == Edit::Cut {
                                b.replace(b.selection.range(), "");
                            }
                        }
                        Edit::Paste => self.paste_chat(cx),
                        Edit::SelectAll => b.select(0..b.text.len()),
                        Edit::Find => {}
                    },
                    "escape" => self.toggle_chat(None, cx),
                    "enter" if shift => b.newline(),
                    "enter" if !e.is_held => self.submit(window, cx),
                    "backspace" | "delete" => b.delete(key.key == "delete", ctrl),
                    "left" | "right" => b.horizontal(key.key == "right", shift, ctrl),
                    "up" | "down" => {
                        if let Some(layout) = &panel.text
                            && let Some(cursor) = layout.position_for_index(b.selection.head)
                        {
                            let offset = if key.key == "up" { -12. } else { 30. };
                            let at = layout
                                .index_for_position(cursor + pos(0., offset))
                                .unwrap_or_else(|i| i);
                            b.move_to(at.min(b.text.len()), shift);
                        }
                    }
                    "home" | "end" => {
                        let line = if ctrl {
                            0..b.text.len()
                        } else {
                            b.line(b.row(b.selection.head))
                        };
                        b.move_to(
                            if key.key == "end" {
                                line.end
                            } else {
                                line.start
                            },
                            shift,
                        );
                    }
                    _ if !ctrl && let Some(text) = &key.key_char => b.type_text(text),
                    _ => {}
                }
                cx.notify();
                return Some(false);
            }
            _ => {}
        }
        None
    }

    fn chat_status(&self, seat: &Seat, cx: &App) -> String {
        let room = self.here();
        let chat = self.hand.chats.get(&room);
        if seat.halt.as_ref().is_some_and(Halt::holds) {
            return "Stopped".into();
        }
        if self
            .hand
            .question(self.front.entity_id())
            .is_some_and(|q| q.guest == seat.id)
        {
            return "Waiting for your answer".into();
        }
        if self.hand.own.get(&seat.id).is_some_and(|own| own.starts) {
            return "Starting…".into();
        }
        let plans = self
            .hand
            .own
            .get(&seat.id)
            .and_then(|own| own.plans.as_ref());
        if let Some(batch) = self.hand.queue.of(self.owner(seat.id)).next() {
            if self.hand.holder != Some(seat.id) {
                if let Some(open) = self.occupied(cx) {
                    return format!("Waiting while {open}");
                }
                return if self.hand.pressing || self.hand.delay().as_millis() > 800 {
                    "Waiting for you".into()
                } else {
                    "Resuming…".into()
                };
            }
            return self
                .hand
                .queue
                .progress(&batch.id)
                .unwrap_or_else(|| "Working".into());
        }
        if let Some((task, steps)) = plans {
            return match steps {
                0 => format!("Planning: {task}"),
                steps => format!("Planning {}: {task}", gemma::words::count(*steps, "step")),
            };
        }
        if seat.room.is_some_and(|id| id != room) && self.hand.queue.all(seat.id).next().is_some() {
            return "Waiting in another tab".into();
        }
        if seat.away {
            return "Not listening".into();
        }
        if !seat.state.is_empty() {
            return seat.state.clone();
        }
        if chat
            .and_then(|c| c.messages.last())
            .is_some_and(|m| !m.choices.is_empty() && m.name == seat.name)
        {
            return "Waiting for an answer".into();
        }
        if chat.is_some_and(|c| {
            c.messages
                .last()
                .is_some_and(|m| m.pending && m.sending.is_some())
        }) {
            "Reading"
        } else if seat.listens {
            "Listening"
        } else {
            "Thinking"
        }
        .into()
    }

    fn chat_row(&mut self, room: usize, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(chat) = self.hand.chats.get(&room) else {
            return div().into_any_element();
        };
        let Some(message) = chat.messages.get(index) else {
            return div().into_any_element();
        };
        let id = message.id;
        let mut block = column().w_full().px(px(18.)).py(px(8.)).gap(px(6.));
        let old = message.old;
        if old {
            block = block.opacity(0.6);
            if index == 0 || !chat.messages[index - 1].old {
                let told = div()
                    .self_center()
                    .text_color(rgb(FADED))
                    .text_size(px(12.));
                block = block.child(told.child("An old chat that came with this project"));
            }
        }
        if let Some(work) = &message.work {
            let hue = if work.error.is_some() {
                0xa82f1b
            } else {
                FADED
            };
            let icon = if work.expanded {
                "expanded.svg"
            } else {
                "collapsed.svg"
            };
            let title = row()
                .gap(px(7.))
                .w_full()
                .cursor_pointer()
                .text_color(rgb(hue))
                .hover(|s| s.text_color(rgb(INK)))
                .child(symbol(icon, px(10.), hue))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .child(message.text.clone()),
                )
                .child(bold(format!("{} / {}", work.done, work.steps.len()), 11.).flex_none())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(work) = this
                            .hand
                            .chats
                            .get_mut(&room)
                            .and_then(|chat| chat.find_mut(id))
                            .and_then(|m| m.work.as_mut())
                        {
                            work.expanded = !work.expanded;
                            cx.notify();
                        }
                    }),
                );
            block = block.child(title);
            if work.expanded {
                for (i, line) in work.steps.iter().enumerate() {
                    let mark = if i < work.done {
                        "✓"
                    } else if i == work.done && work.finished {
                        "×"
                    } else if i == work.done {
                        "›"
                    } else {
                        "·"
                    };
                    block = block.child(
                        row()
                            .items_start()
                            .pl(px(14.))
                            .gap(px(6.))
                            .text_color(rgb(if i == work.done { hue } else { FADED }))
                            .text_size(px(12.))
                            .child(div().w(px(14.)).child(mark))
                            .child(div().flex_1().child(line.clone())),
                    );
                }
                if let Some(why) = &work.error {
                    block = block.child(
                        div()
                            .pl(px(14.))
                            .text_size(px(12.))
                            .text_color(rgb(hue))
                            .child(why.clone()),
                    );
                }
            }
            return block.into_any_element();
        }
        let Message {
            name,
            color,
            text,
            user,
            pending,
            ..
        } = message;
        let draft = self.hand.panel.drafts.entry(room).or_default();
        let actions = draft.actions == Some(id);
        if *user {
            block = block.items_end().pl(px(40.));
            if *pending {
                block = block.child(
                    div()
                        .text_color(rgb(FADED))
                        .text_size(px(11.))
                        .child("Unread"),
                );
            }
        } else if chat.messages[..index]
            .iter()
            .rev()
            .find(|m| !m.user && m.work.is_none())
            .is_some_and(|m| m.name != *name)
        {
            block = block.child(
                row()
                    .gap(px(6.))
                    .child(arrow(*color, 0.72))
                    .child(bold(name.clone(), WORD)),
            );
        }
        let body = div().text_size(px(15.)).line_height(px(21.)).on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                let draft = this.hand.panel.drafts.entry(room).or_default();
                draft.actions = (!actions).then_some(id);
                draft.notice = None;
                cx.notify();
            }),
        );
        if *user {
            block = block.child(
                body.flex()
                    .flex_col()
                    .gap(px(7.))
                    .bg(rgb(if *pending { CREASE } else { PALE }))
                    .px(px(13.))
                    .py(px(10.))
                    .rounded(px(12.))
                    .when(!message.attachments.is_empty(), |s| {
                        s.child(attachments::show(
                            &message.attachments,
                            Some(&chat.folder().unwrap_or_default()),
                            room,
                            &self.front,
                            cx,
                        ))
                    })
                    .when(!text.is_empty(), |s| s.child(text.clone())),
            );
        } else {
            block = block.child(body.child(format::formatted(text, id, cx)));
        }
        if actions {
            let text = text.clone();
            let mut menu = row().flex_wrap().gap(px(2.)).child(quiet_button(
                "Copy",
                cx,
                move |this, _, cx| {
                    copy(text.clone(), cx);
                    this.hand.panel.drafts.entry(room).or_default().actions = None;
                    cx.notify();
                },
            ));
            if *user && !old {
                let text = message.text.clone();
                let items = message.attachments.clone();
                menu = menu
                    .child(quiet_button("Try again", cx, move |this, window, cx| {
                        let name = this
                            .speaking_to()
                            .map(|s| s.name.clone())
                            .unwrap_or_default();
                        this.hand.panel.drafts.entry(room).or_default().actions = None;
                        this.send_message(name, text.clone(), items.clone(), window, cx);
                    }))
                    .child(quiet_button("Undo request", cx, move |this, _, cx| {
                        let result = this.undo_request(id, cx);
                        let draft = this.hand.panel.drafts.entry(room).or_default();
                        draft.actions = None;
                        draft.notice = Some(result.err().unwrap_or("Request undone.").into());
                        cx.notify();
                    }));
            }
            block = block.child(menu);
        }
        if index + 1 == chat.messages.len() {
            for answer in &message.choices {
                let name = name.clone();
                let answer = answer.clone();
                block = block.child(
                    quiet_button(answer.clone(), cx, move |this, window, cx| {
                        this.send_message(name.clone(), answer.clone(), vec![], window, cx);
                    })
                    .bg(rgb(IVORY))
                    .justify_start(),
                );
            }
        }
        block.into_any_element()
    }

    fn composer(&mut self, room: usize, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let panel = &mut self.hand.panel;
        let draft = panel.drafts.entry(room).or_default();
        let b = &draft.buffer;
        let text = b.text.to_string();
        let empty = text.is_empty();
        let hot = panel.typing;
        let selection = b.selection;
        let shown = if empty {
            "Write a message…".to_owned()
        } else {
            format!("{text} ")
        };
        let highlight = HighlightStyle {
            background_color: Some(rgb(SKY).into()),
            ..Default::default()
        };
        let styled = StyledText::new(shown).with_highlights([(selection.range(), highlight)]);
        let layout = styled.layout().clone();
        panel.text = Some(layout.clone());
        let click = layout.clone();
        let caret = layout.clone();
        let tall = (window.viewport_size().height * 0.4).max(px(160.));
        let scroll = draft.scroll.clone();
        let now = (selection.head, b.revision);
        let follows = std::mem::replace(&mut draft.seen, now) != now;
        let keep = scroll.clone();
        let writing = div()
            .relative()
            .flex_none()
            .min_h(px(50.))
            .text_size(px(15.))
            .line_height(px(21.))
            .text_color(rgb(if empty { FADED } else { INK }))
            .cursor_text()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.paste_chat(cx);
                }),
            )
            .child(styled)
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, (), window, _| {
                        let (room, now) = (keep.bounds(), keep.offset());
                        if let Some(at) = caret.position_for_index(selection.head)
                            && follows
                        {
                            let top = (room.top() - at.y).max(px(0.));
                            let bottom = (at.y + px(21.) - room.bottom()).max(px(0.));
                            if top > px(0.) || bottom > px(0.) {
                                keep.set_offset(now + pos(0., f32::from(top - bottom)));
                                window.request_animation_frame();
                            }
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .when(hot && selection.empty(), |s| {
                s.child(
                    canvas(
                        |_, _, _| (),
                        move |_, (), window, _| {
                            if let Some(at) = layout.position_for_index(selection.head) {
                                window.paint_quad(fill(
                                    Bounds::new(at + pos(0., 1.), size(px(1.5), px(19.))),
                                    rgb(FOCUS),
                                ));
                            }
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.hand.panel.typing = true;
                    this.hand.panel.selecting = true;
                    let b = &mut this.hand.panel.drafts.entry(room).or_default().buffer;
                    let at = click
                        .index_for_position(e.position)
                        .unwrap_or_else(|i| i)
                        .min(b.text.len());
                    if e.click_count > 1 {
                        b.select(b.unit(at, e.click_count));
                    } else {
                        b.move_to(at, e.modifiers.shift);
                    }
                    cx.notify();
                }),
            );
        let field = div()
            .id("chat-field")
            .max_h(tall)
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .child(writing);
        let has_selection = !self.front.read(cx).selected.is_empty();
        let mut actions = row()
            .gap(px(4.))
            .when(has_selection, |s| {
                s.child(
                    quiet_button("Add selection", cx, |this, _, cx| {
                        let ids = this.front.read(cx).selected.iter().cloned().collect();
                        this.attach_cards(ids, cx);
                    })
                    .text_color(rgb(FADED))
                    .text_size(px(12.)),
                )
            })
            .child(div().flex_1());
        let items = (!draft.attachments.is_empty())
            .then(|| attachments::show(&draft.attachments, None, room, &self.front, cx));
        let loading = draft.loading > 0;
        let notice = draft
            .notice
            .clone()
            .or_else(|| Some(self.hand.chats.get(&room)?.trouble()?.into()));
        if self.hand.seats.iter().any(|seat| self.works_here(seat)) {
            actions =
                actions.child(quiet_button("Stop", cx, Self::stop_chat).text_color(rgb(0xa82f1b)));
        }
        let send = button("Send", BLUE, cx, |this, window, cx| this.submit(window, cx))
            .text_color(rgb(IVORY));
        column()
            .flex_none()
            .mx(px(12.))
            .mb(px(14.))
            .p(px(12.))
            .gap(px(8.))
            .bg(rgb(IVORY))
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(if hot { BLUE } else { RULE }))
            .when_some(notice, |s, t| {
                s.child(div().text_color(rgb(FADED)).text_size(px(12.)).child(t))
            })
            .children(items)
            .when(loading, |s| {
                s.child(
                    div()
                        .text_color(rgb(FADED))
                        .text_size(px(12.))
                        .child("Opening picture…"),
                )
            })
            .child(field)
            .child(actions.child(send))
    }

    fn permission_question(&self, cx: &Context<Self>) -> Option<Div> {
        let question = self.hand.question(self.front.entity_id())?;
        let (scope, allow) = if question.once() {
            ("Allow this one step?", "Allow once")
        } else {
            (
                "Allow all AIs in this project to write code, open and save files outside the project, use the network, camera, and microphone?",
                "Allow in this project",
            )
        };
        let answer = |label, yes| {
            let step = question.step.clone();
            quiet_button(label, cx, move |this: &mut Self, window, cx| {
                this.answer_permission(&step, yes, window, cx);
            })
            .bg(rgb(IVORY))
            .justify_start()
        };
        Some(
            notice(question.text.clone())
                .child(scope)
                .child(answer(allow, true))
                .child(answer("Don't allow", false)),
        )
    }

    pub(in crate::editor) fn chat_panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let wide = self.front.read(cx).aimed.chat;
        if wide <= px(0.) {
            self.hand.panel.panel.set(Bounds::default());
            return None;
        }
        let room = self.here();
        let chat = self.hand.chats.entry(room).or_default();
        chat.mark(false);
        let first = chat.messages.first().map(|message| message.id);
        let count = chat.messages.len();
        let shut = !settings::allow_ai();
        let mut header = row()
            .px(px(18.))
            .py(px(14.))
            .gap(px(8.))
            .border_b_1()
            .border_color(rgb(RULE));
        let mut panel = column()
            .absolute()
            .top(px(BAR))
            .bottom_0()
            .right(wide - px(self.hand.panel.width(window)))
            .w(px(self.hand.panel.width(window)))
            .on_drop(cx.listener(|this, paths: &gpui::ExternalPaths, _, cx| {
                cx.stop_propagation();
                this.drop_pictures(paths, cx);
            }))
            .accept_kept_input()
            .occlude()
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .font_family(fonts::TEXT)
            .child(bar::measured(self.hand.panel.panel.clone()));
        if let Some(seat) = self.speaking_to() {
            let status = self.chat_status(seat, cx);
            let name = column()
                .min_w_0()
                .flex_1()
                .gap(px(2.))
                .child(bold(seat.name.clone(), 16.))
                .child(one_line(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(FADED))
                        .child(status),
                ));
            header = header.child(arrow(seat.color, 1.1)).child(name);
        } else {
            header = header.child(bold("Chat", 16.).flex_1()).child(
                div().text_color(rgb(FADED)).text_size(px(12.)).child(
                    match self.hand.panel.found {
                        _ if shut => "AI is off",
                        Some(true) => "Claude starts when you write",
                        Some(false) => "No AI connected",
                        None => "",
                    },
                ),
            );
        }
        panel = panel.child(header.child(cross(INK, cx, |this, _, cx| this.toggle_chat(None, cx))));
        let chat = self.hand.chats.get(&room);
        let refused = match shut {
            true => Some(Why::Off),
            false => chat.and_then(|chat| chat.refused.clone()),
        };
        let alone = self.speaking_to().is_none();
        let mut own = self.hand.own.iter();
        let own = own.find(|(guest, _)| {
            let seat = self.hand.seat(**guest);
            seat.is_some_and(|seat| seat.room == Some(room))
        });
        let tries = own.and_then(|(_, own)| own.tries);
        let (found, others) = (self.hand.panel.found, self.hand.panel.others);
        if alone && found == Some(true) && !others && refused.is_none() && count == 0 {
            let connect = quiet_button("Connect another AI", cx, |this, _, cx| {
                this.hand.panel.others = true;
                cx.notify();
            });
            let connect = connect.text_color(rgb(FADED)).text_size(px(12.));
            panel = panel.child(row().p(px(14.)).child(connect));
        } else if alone && !shut && (found == Some(false) || others || refused.is_some()) {
            let mut help = column()
                .p(px(14.))
                .gap(px(6.))
                .text_size(px(13.))
                .child("Copy a command to connect an AI");
            for command in [
                "codex mcp add gemma -- gemma mcp",
                "claude mcp add gemma -- gemma mcp",
            ] {
                help = help.child(
                    quiet_button(command, cx, move |_, _, cx| copy(command.into(), cx))
                        .text_size(px(12.))
                        .bg(rgb(IVORY)),
                );
            }
            panel = panel.child(help);
        }
        let draft = self.hand.panel.drafts.entry(room).or_default();
        let list = draft.list.clone();
        let old = list.item_count();
        if std::mem::replace(&mut draft.first, first) != first {
            list.reset(count)
        } else if count > old {
            list.splice(old..old, count - old)
        } else if count < old {
            list.reset(count)
        }
        let tabs = cx.weak_entity();
        let rows = gpui::list(list, move |index, _, cx| {
            tabs.update(cx, |this, cx| this.chat_row(room, index, cx))
                .unwrap_or_else(|_| div().into_any_element())
        })
        .flex_1()
        .min_h_0()
        .w_full();
        Some(
            panel
                .child(rows)
                .child(div().h(px(8.)))
                .children(tries.map(|status| notice(tried(status))))
                .children(refused.map(|why| refusal(&why, cx)))
                .children(self.permission_question(cx))
                .child(self.composer(room, window, cx))
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left_0()
                        .w(px(7.))
                        .cursor(gpui::CursorStyle::ResizeLeftRight),
                )
                .into_any_element(),
        )
    }
}
