use super::*;
use crate::editor::{
    stash::Saved,
    view::{popup::Face, surface::Tree},
};
use gpui::{Entity, ScrollHandle};
use gpui_component::input::{InputEvent, InputState};

const WIDTH: f32 = 700.;
const TALL: f32 = 430.;
const LINE: f32 = 46.;
const HEAD: f32 = 30.;
const FACE: gpui::Size<f32> = gpui::Size {
    width: 168.,
    height: 76.,
};
const GLASS: f32 = 34.;
const SMALL: f32 = 0.64;
const LOOSE: &str = "Without category";

pub(in crate::editor::view) struct Channels {
    card: Option<String>,
    search: Entity<InputState>,
    scroll: ScrollHandle,
    mark: Option<String>,
    press: Option<(String, Pos)>,
}

struct Line {
    id: String,
    name: String,
    about: String,
    category: String,
    word: String,
    icon: Option<String>,
    color: u32,
    sender: Option<String>,
    from: Option<String>,
    count: usize,
}

impl Editor {
    pub(in crate::editor::view) fn channels(&self) -> Option<&Channels> {
        let popup = self.popup.as_ref()?;
        let list = |face: &'_ Face| matches!(face, Face::Channels(_));
        let below = popup.under.as_deref().filter(|under| list(&under.face));
        match &below.unwrap_or(popup).face {
            Face::Channels(list) => Some(list),
            _ => None,
        }
    }

    fn channels_mut(&mut self) -> Option<&mut Channels> {
        match &mut self.popup.as_mut()?.face {
            Face::Channels(list) => Some(list),
            _ => None,
        }
    }

    pub(in crate::editor::view) fn open_channels(
        &mut self,
        card: Option<String>,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.drop_all();
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search channels"));
        search.update(cx, |search, cx| search.focus(window, cx));
        cx.subscribe(&search, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                if let Some(list) = this.channels_mut() {
                    list.mark = None;
                }
                cx.notify();
            }
        })
        .detach();
        let list = Channels {
            card,
            search,
            scroll: ScrollHandle::new(),
            mark: None,
            press: None,
        };
        self.open_popup(at, Face::Channels(Box::new(list)));
        cx.notify();
    }

    fn line(&self, channel: &Channel) -> Line {
        let snapshot = &self.worker.snapshot;
        let sender = snapshot
            .graph
            .sender(&channel.id)
            .map(|node| node.id.clone());
        let source = snapshot.sent(&channel.id);
        let from = source.map(|from| {
            let name = self.name_of(&from.node);
            let home = snapshot.routes.home(&from.node);
            match home.and_then(|home| snapshot.graph.group(home)) {
                Some(group) => format!("{name}, in {}", group.name),
                None => name,
            }
        });
        let shape = source.and_then(|from| snapshot.given(from));
        let category = || {
            let kind = &snapshot.node(&source?.node)?.kind;
            let stem = &self.worker.library.get(kind)?.stem;
            let labels = &snapshot.project.labels;
            let label = labels.get(crate::editor::sources::split(stem).0)?;
            Some(label.name.clone())
        };
        let category = match channel.category.is_empty() {
            true => category().unwrap_or_default(),
            false => channel.category.clone(),
        };
        Line {
            id: channel.id.clone(),
            name: channel.name.clone(),
            about: channel.description.clone(),
            category,
            word: shape.map(gemma::words::kind).unwrap_or_default(),
            icon: self.icon_of(channel).map(str::to_owned),
            color: shape.map_or(DEAD, tone),
            sender,
            from,
            count: snapshot.graph.receivers(&channel.id).count(),
        }
    }

    pub(in crate::editor::view) fn categories(&self) -> Vec<String> {
        let channels = self.worker.snapshot.graph.channels.iter();
        let mut names: Vec<_> = channels
            .map(|channel| self.line(channel).category)
            .collect();
        names.retain(|name| !name.is_empty());
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        names
    }

    fn lines(&self, list: &Channels, cx: &gpui::App) -> Vec<Line> {
        let query = list.search.read(cx).value().to_lowercase();
        let channels = self.worker.snapshot.graph.channels.iter();
        let lines = channels.map(|channel| self.line(channel));
        let found = lines.filter(|line| {
            let from = line.from.as_deref().unwrap_or_default();
            let text = [&line.name, &line.about, &line.category, &line.word, from].join("\n");
            let text = text.to_lowercase();
            query.split_whitespace().all(|word| text.contains(word))
        });
        let mut found: Vec<_> = found.collect();
        found.sort_by_cached_key(|line| {
            let category = line.category.to_lowercase();
            (category.is_empty(), category, line.name.to_lowercase())
        });
        found
    }

    pub(in crate::editor::view) fn on_air(&self, cx: &gpui::App) -> Vec<String> {
        let Some(list) = self.channels() else {
            return vec![];
        };
        let from = -f32::from(list.scroll.offset().y);
        let (mut top, mut before) = (0., None);
        let mut seen = vec![];
        for line in self.lines(list, cx) {
            if before.as_ref() != Some(&line.category) {
                top += HEAD;
                before = Some(line.category);
            }
            if top + LINE > from && top < from + TALL {
                seen.extend(line.sender);
            }
            top += LINE;
        }
        seen
    }

    pub(in crate::editor::view) fn focus_channels(&self, window: &mut Window, cx: &mut gpui::App) {
        if let Some(list) = self.channels() {
            list.search
                .update(cx, |search, cx| search.focus(window, cx));
        }
    }

    fn take_channel(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let card = self.channels().and_then(|list| list.card.clone());
        self.shut_popup(window, cx);
        if let Some(card) = card {
            return self
                .worker
                .queue(Edit::Radio(Radio::Tune(card, id.to_owned())));
        }
        let graph = &self.worker.snapshot.graph;
        let end = graph.sender(id).or_else(|| graph.receivers(id).next());
        if let Some(end) = end.map(|node| node.id.clone()) {
            self.visit(&end, window.viewport_size());
        }
    }

    fn next_receiver(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let graph = &self.worker.snapshot.graph;
        let ends: Vec<_> = graph.receivers(id).map(|node| node.id.clone()).collect();
        let last = ends.iter().rposition(|end| self.selected.contains(end));
        let next = last.map_or(0, |last| (last + 1) % ends.len());
        if let Some(end) = ends.get(next) {
            self.shut_popup(window, cx);
            self.visit(end, window.viewport_size());
        }
    }

    fn pull_receiver(&mut self, id: &str, press: Pos, window: &mut Window, cx: &mut Context<Self>) {
        let Some(saved) = self.tuned(id) else { return };
        self.shut_popup(window, cx);
        self.pull_out(Arc::new(saved), press, window, cx);
    }

    fn radio_kind(&self, key: &str) -> Option<&str> {
        let mut kinds = self.worker.library.iter();
        let kind = kinds.find(|(_, kind)| kind.listed && kind.interface.config.contains_key(key));
        kind.map(|(key, _)| key.as_str())
    }

    pub(in crate::editor::view) fn transmitter(&self) -> Option<&str> {
        self.radio_kind(TRANSMITS)
    }

    pub(in crate::editor::view) fn receiver(&self) -> Option<&str> {
        self.radio_kind(RECEIVES)
    }

    fn tuned(&self, channel: &str) -> Option<Saved> {
        let kind = &self.worker.library[self.receiver()?];
        let channel = self.worker.snapshot.graph.channel(channel)?;
        Some(Saved::tuned(channel, kind))
    }

    pub(in crate::editor::view) fn receivers(&self) -> Vec<Arc<Saved>> {
        let snapshot = &self.worker.snapshot;
        let want = self.wanted().filter(|_| self.laid.is_some());
        let fits = |channel: &&Channel| {
            want.as_ref().is_none_or(|want| {
                let from = snapshot.sent(&channel.id);
                let given = from.and_then(|from| snapshot.given(from));
                given.is_some_and(|given| want.takes(given))
            })
        };
        let channels = snapshot.graph.channels.iter().filter(fits);
        let tuned = channels.filter_map(|channel| self.tuned(&channel.id));
        tuned.map(Arc::new).collect()
    }

    pub(in crate::editor::view) fn sent_to(&self, saved: &Saved) -> Option<&Shape> {
        let snapshot = &self.worker.snapshot;
        snapshot.given(snapshot.sent(&saved.channel.as_ref()?.id)?)
    }

    pub(in crate::editor::view) fn channel_sign(&self, saved: &Saved) -> Option<Sign> {
        saved.channel.as_ref().map(|channel| self.sign_of(channel))
    }

    pub(in crate::editor::view) fn list_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(list) = self.channels() else {
            return false;
        };
        let lines = self.lines(list, cx);
        let mark = list.mark.as_ref();
        let at = mark.and_then(|mark| lines.iter().position(|line| line.id == *mark));
        match key {
            "escape" => self.shut_popup(window, cx),
            "enter" | "return" if !self.held_key.repeats => {
                if let Some(line) = lines.get(at.unwrap_or(0)) {
                    self.take_channel(&line.id, window, cx);
                }
            }
            "up" | "down" if !lines.is_empty() => {
                let next = match (at, key) {
                    (None, "down") => 0,
                    (None, _) => lines.len() - 1,
                    (Some(at), "down") => (at + 1) % lines.len(),
                    (Some(at), _) => (at + lines.len() - 1) % lines.len(),
                };
                let heads = lines[..next + 1].chunk_by(|a, b| a.category == b.category);
                let item = next + heads.count();
                let id = lines[next].id.clone();
                if let Some(list) = self.channels_mut() {
                    list.scroll.scroll_to_item(item);
                    list.mark = Some(id);
                }
            }
            "enter" | "return" | "up" | "down" => {}
            _ => return false,
        }
        cx.notify();
        true
    }

    fn value_face(&self, sender: &str, cx: &mut Context<Self>) -> Option<Div> {
        let display = self.worker.previews.displays.get(sender)?;
        let tree = Tree {
            node: sender,
            display,
            scale: SMALL,
            measuring: None,
            armed: false,
            controls: None,
            sent: None,
            sign: None,
        };
        let mut face = None;
        for widget in &display.widgets {
            widget.visit_surfaces(&mut |part| {
                face.get_or_insert_with(|| tree.root(part, sender, cx));
            });
        }
        let [width, height, glass] = [FACE.width, FACE.height, GLASS].map(|v| px(v * SMALL));
        let face = face?.w(width).h(height);
        let glass = div().w(width).h(glass).overflow_hidden();
        Some(glass.child(face))
    }

    fn line_row(&self, line: &Line, list: &Channels, cx: &mut Context<Self>) -> gpui::AnyElement {
        let id = line.id.clone();
        let faint = |s: Div| s.text_color(rgb(MUTED));
        let own = list.card.as_deref();
        let own = own.and_then(|card| self.worker.snapshot.node(card));
        let chosen = own.and_then(Node::channel) == Some(&line.id);
        let marked = list.mark.as_ref() == Some(&line.id);
        let (press, pull, take) = (id.clone(), id.clone(), id.clone());
        let (menu, next) = (id.clone(), id.clone());
        let face = line.sender.as_ref().filter(|_| line.from.is_some());
        let face = face.and_then(|sender| self.value_face(sender, cx));
        let face = face.unwrap_or_else(|| faint(div().text_right()).child("—"));
        let from = match &line.from {
            Some(from) => one_line(div()).child(from.clone()),
            None => faint(div()).child("Nobody"),
        };
        let icon = line
            .icon
            .as_ref()
            .and_then(|icon| badge(icon, ink(line.color)));
        let name = column()
            .flex_1()
            .min_w_0()
            .child(one_line(label(&line.name)).text_size(px(14.)))
            .when(!line.about.is_empty(), |s| {
                s.child(one_line(muted(line.about.clone())))
            });
        let count = row()
            .flex_none()
            .w(px(56.))
            .h_full()
            .justify_end()
            .pr(px(4.))
            .gap(px(6.))
            .child(symbol("receiver.svg", px(13.), MUTED))
            .child(div().min_w(px(16.)).child(line.count.to_string()))
            .when(line.count > 0, |s| {
                s.cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.next_receiver(&next, window, cx);
                            cx.notify();
                        }),
                    )
            });
        row()
            .id(gpui::SharedString::from(id))
            .flex_none()
            .h(px(LINE))
            .px(px(10.))
            .gap(px(12.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(|s| s.bg(paper::lit()))
            .when(marked || chosen, |s| s.bg(paper::lit()))
            .child(disc(icon, line.color, 28.))
            .child(name)
            .child(faint(one_line(div()).w(px(88.)).flex_none()).child(line.word.clone()))
            .child(row().flex_none().w(px(108.)).justify_end().child(face))
            .child(
                row()
                    .flex_none()
                    .w(px(124.))
                    .gap(px(7.))
                    .child(symbol("transmitter.svg", px(13.), MUTED))
                    .child(from),
            )
            .child(count)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(list) = this.channels_mut() {
                        list.press = Some((press.clone(), e.position));
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, window, cx| {
                let list = this.channels_mut();
                let press = list.and_then(|list| list.press.clone());
                let Some((held, from)) = press.filter(|_| e.dragging()) else {
                    return;
                };
                if held == pull && (e.position - from).magnitude() > 6. {
                    this.pull_receiver(&held, from, window, cx);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    let press = this.channels_mut().and_then(|list| list.press.take());
                    if press.is_some_and(|(held, _)| held == take) {
                        cx.stop_propagation();
                        this.take_channel(&take, window, cx);
                        cx.notify();
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.raise_choices(Whose::Channel(menu.clone()), e.position, window, cx);
                }),
            )
            .into_any_element()
    }

    pub(in crate::editor::view) fn channels_panel(
        &self,
        list: &Channels,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let mut rows = vec![];
        let mut before = None;
        for line in self.lines(list, cx) {
            if before.as_ref() != Some(&line.category) {
                let name = if line.category.is_empty() {
                    LOOSE
                } else {
                    &line.category
                };
                let head = row()
                    .flex_none()
                    .h(px(HEAD))
                    .px(px(10.))
                    .gap(px(12.))
                    .child(label(name).text_size(px(12.)).text_color(rgb(SKY)))
                    .child(div().flex_1().h(px(1.)).bg(paper::line()));
                rows.push(head.into_any_element());
                before = Some(line.category.clone());
            }
            rows.push(self.line_row(&line, list, cx));
        }
        let none = rows.is_empty().then(|| {
            let words = match self.worker.snapshot.graph.channels.is_empty() {
                true => "A channel carries a value to any number of receivers, without cables.",
                false => "No channel is called that.",
            };
            muted(words).p(px(12.))
        });
        let new = row()
            .flex_none()
            .h(px(34.))
            .px(px(14.))
            .rounded(px(8.))
            .bg(rgb(RED))
            .text_color(rgb(CREAM))
            .font_weight(FontWeight::BOLD)
            .cursor_pointer()
            .hover(|s| s.opacity(0.9))
            .child("New channel")
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    let card = this.channels().and_then(|list| list.card.clone());
                    if card.is_some() {
                        this.shut_popup(window, cx);
                    }
                    this.worker.queue(Edit::Radio(Radio::New(card)));
                    cx.notify();
                }),
            );
        let field = gpui_component::input::Input::new(&list.search);
        let field = row()
            .flex_1()
            .h(px(34.))
            .px(px(8.))
            .gap(px(4.))
            .rounded(px(8.))
            .border_1()
            .border_color(paper::line())
            .child(symbol("search.svg", px(14.), MUTED))
            .child(field.appearance(false).text_size(px(14.)));
        paper::patch(sheet())
            .w(px(WIDTH))
            .p(px(12.))
            .gap(px(8.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(row().gap(px(10.)).child(field).child(new))
            .children(none)
            .child(
                column()
                    .id("channels")
                    .max_h(px(TALL))
                    .overflow_y_scroll()
                    .track_scroll(&list.scroll)
                    .children(rows),
            )
            .into_any_element()
    }
}
