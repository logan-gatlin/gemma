use super::details::Open;
use super::*;
use crate::editor::{stash::Saved, view::popup::Face};
use gpui::{Entity, Focusable};
use gpui_component::input::InputState;

const WIDE: f32 = 1000.;
const TALL: f32 = 640.;
const LIST: f32 = 384.;
const NARROW: f32 = 680.;
const LINE: f32 = 46.;
const HEAD: f32 = 30.;
const LOOSE: &str = "Without category";
const ABOUT: &str = "A channel carries a value to any number of receivers, without cables.";

pub(in crate::editor::view) struct Channels {
    pub(super) target: Option<Target>,
    pub(super) search: Entity<InputState>,
    scroll: wall::Scroll,
    room: f32,
    offset: f32,
    pub(super) open: Open,
    pub(super) known: Known,
    press: Option<(String, Pos)>,
}

#[derive(Default)]
pub(super) struct Known {
    seen: (String, u64, usize),
    any: bool,
    rows: Vec<Row>,
    tops: Vec<f32>,
    categories: Vec<String>,
}

impl Channels {
    pub fn card(&self) -> Option<&String> {
        self.target.as_ref().map(|target| &target.node)
    }

    pub(super) fn first(&self) -> Option<&str> {
        let line = self.known.rows.iter().find_map(Row::channel)?;
        Some(&line.name)
    }

    fn empty(&self) -> bool {
        !self.known.any
    }

    pub(in crate::editor::view) fn width(&self, at: Pos, view: gpui::Size<Pixels>) -> f32 {
        let side = f32::from(at.x.max(view.width - at.x)) - FIELD / 2. - INSET;
        side.min(if self.empty() { PANEL_WIDTH } else { WIDE })
    }

    fn height(view: gpui::Size<Pixels>) -> f32 {
        f32::from(view.height - px(120.)).min(TALL)
    }

    fn most(&self) -> f32 {
        (self.known.tops.last().copied().unwrap_or_default() - self.room).max(0.)
    }

    fn offset_for(&self, row: usize) -> f32 {
        let tops = &self.known.tops;
        self.scroll
            .end()
            .max(tops[row + 1] - self.room)
            .min(tops[row])
    }

    pub(super) fn turn(
        &mut self,
        known: Option<Known>,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Editor>,
    ) {
        let tall = Self::height(window.viewport_size());
        let narrow = self.width(at, window.viewport_size()) < NARROW;
        let header = if narrow { 2. * FIELD + SPACE } else { FIELD };
        self.room = (tall - 2. * INSET - FORM_GAP - header).max(0.);
        if let Some(known) = known {
            let searched = known.seen.0 != self.known.seen.0;
            self.known = known;
            if searched {
                let selected = self.open.draft.name().and_then(|name| {
                    self.known
                        .rows
                        .iter()
                        .position(|row| row.channel().is_some_and(|line| line.name == name))
                });
                self.scroll
                    .rest(selected.map_or(0., |row| self.offset_for(row)));
            }
        }
        let now = Instant::now();
        self.scroll.turn(self.most(), self.room, now);
        self.offset = self.scroll.at(now);
        if self.scroll.moving(now) {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
    }

    fn visible(&self) -> (f32, &[Row]) {
        let Known { rows, tops, .. } = &self.known;
        if rows.is_empty() {
            return (0., &[]);
        }
        let first = tops[1..].partition_point(|&end| end <= self.offset);
        let last = tops[..rows.len()].partition_point(|&top| top < self.offset + self.room);
        (tops[first] - self.offset, &rows[first..last])
    }

    fn now<'a>(&'a self, id: &'a str) -> &'a str {
        self.open.draft.now(id).map_or(id, |told| &told.name)
    }
}

struct Line {
    name: String,
    about: String,
    category: String,
    word: String,
    icon: Option<String>,
    color: u32,
    from: Option<String>,
}

enum Row {
    Head(String),
    Channel(Line),
}

impl Row {
    fn tall(&self) -> f32 {
        match self {
            Self::Head(_) => HEAD,
            Self::Channel(_) => LINE,
        }
    }

    fn channel(&self) -> Option<&Line> {
        match self {
            Self::Head(_) => None,
            Self::Channel(line) => Some(line),
        }
    }
}

impl Editor {
    pub(in crate::editor::view) fn channels(&self) -> Option<&Channels> {
        match &self.plain_popup()?.face {
            Face::Channels(list) => Some(list),
            _ => None,
        }
    }

    pub(super) fn channels_mut(&mut self) -> Option<&mut Channels> {
        match &mut self.plain_popup_mut()?.face {
            Face::Channels(list) => Some(list),
            _ => None,
        }
    }

    pub(in crate::editor::view) fn open_channels(
        &mut self,
        target: Option<Target>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.drop_all();
        let search = cx.new(|cx| line_input(window, cx));
        search.update(cx, |search, cx| search.focus(window, cx));
        on_change(&search, window, cx, |_, _, cx| cx.notify());
        let tuned = target.as_ref().and_then(|target| self.channel_at(target));
        let list = Channels {
            target,
            search,
            scroll: wall::Scroll::new(),
            room: 0.,
            offset: 0.,
            open: Open::new(window, cx),
            known: Known::default(),
            press: None,
        };
        self.open_popup(window.mouse_position(), Face::Channels(Box::new(list)));
        let known = |name: &String| self.worker.snapshot.channel(name).is_some();
        if let Some(tuned) = tuned.filter(known) {
            self.open_channel(Some(&tuned), cx);
        }
        cx.notify();
    }

    fn channel_at(&self, target: &Target) -> Option<String> {
        let name = Channel::from_address(self.address_setting(target)?)?;
        Some(name.into_owned())
    }

    pub(super) fn whereabouts(&self, id: &str) -> String {
        let snapshot = &self.worker.snapshot;
        let name = self.node_title(id).unwrap_or_default();
        let home = snapshot.routes.home(id);
        match home.and_then(|home| snapshot.graph.group(home)) {
            Some(group) => format!("{name}, in {}", group.name),
            None => name,
        }
    }

    fn line(&self, channel: &Channel) -> Line {
        let snapshot = &self.worker.snapshot;
        let source = snapshot.sent(&channel.name);
        let from = snapshot.sender(&channel.name);
        let from = from.map(|sender| self.whereabouts(&sender.id));
        let shape = snapshot.carried(&channel.name);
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
            name: channel.name.clone(),
            about: channel.description.clone(),
            category,
            word: shape.as_ref().map(gemma::words::kind).unwrap_or_default(),
            icon: self.icon_of(channel).map(str::to_owned),
            color: shape.as_ref().map_or(DEAD, tone),
            from,
        }
    }

    pub(super) fn known_channels(&self, list: &Channels, cx: &gpui::App) -> Option<Known> {
        let query = list.search.read(cx).value().to_lowercase();
        let edits = self.worker.snapshot.edits();
        let seen = (query, edits, self.showroom.version());
        if list.known.seen == seen {
            return None;
        }
        let query = &seen.0;
        let channels = self.worker.snapshot.channels();
        let lines: Vec<_> = channels.map(|channel| self.line(&channel)).collect();
        let any = !lines.is_empty();
        let named = lines.iter().filter(|line| !line.category.is_empty());
        let mut categories: Vec<_> = named.map(|line| line.category.clone()).collect();
        categories.sort_by_key(|name| name.to_lowercase());
        categories.dedup();
        let found = lines.into_iter().filter(|line| {
            let from = line.from.as_deref().unwrap_or_default();
            let names = [&line.name, &line.about, &line.category, &line.word, from];
            crate::editor::projects::has_words(query, &names.map(str::to_lowercase))
        });
        let mut found: Vec<_> = found.collect();
        found.sort_by_cached_key(|line| {
            let category = line.category.to_lowercase();
            (category.is_empty(), category, line.name.to_lowercase())
        });
        let mut rows = vec![];
        let mut before = None;
        let plain = found.iter().all(|line| line.category.is_empty());
        for line in found {
            if !plain && before.as_ref() != Some(&line.category) {
                rows.push(Row::Head(line.category.clone()));
                before = Some(line.category.clone());
            }
            rows.push(Row::Channel(line));
        }
        let mut tops = vec![0.];
        for row in &rows {
            tops.push(tops[tops.len() - 1] + row.tall());
        }
        Some(Known {
            tops,
            seen,
            any,
            rows,
            categories,
        })
    }

    pub(in crate::editor::view) fn on_air(&self) -> Vec<String> {
        let Some(list) = self.channels() else {
            return vec![];
        };
        let mut seen: Vec<_> = list
            .open
            .draft
            .name()
            .map(str::to_owned)
            .into_iter()
            .collect();
        for row in list.visible().1 {
            if let Row::Channel(line) = row
                && !seen.contains(&line.name)
            {
                seen.push(line.name.clone());
            }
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
        let target = self.channels().and_then(|list| list.target.clone());
        let Some(target) = target else {
            return self.open_channel(Some(id), cx);
        };
        self.shut_popup(window, cx);
        self.worker
            .queue(Edit::Radio(Radio::Tune(target, id.to_owned())));
    }

    pub(super) fn pull_card(
        &mut self,
        id: &str,
        kind: Option<&str>,
        press: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(kind) = kind.map(str::to_owned) else {
            return;
        };
        let told = self.channels().and_then(|list| list.open.draft.now(id));
        let told = told.cloned().or_else(|| self.worker.snapshot.channel(id));
        let Some(saved) = told.and_then(|channel| self.tuned(&channel, &kind)) else {
            return;
        };
        self.shut_popup(window, cx);
        self.pull_out(&kind, Arc::new(saved), press, window, cx);
    }

    fn radio_kind(&self, stem: &str) -> Option<&str> {
        let mut kinds = self.worker.library.iter();
        let kind = kinds
            .find(|(_, kind)| kind.listed && kind.stem == stem && kind.interface.wave().is_some());
        kind.map(|(key, _)| key.as_str())
    }

    pub(in crate::editor::view) fn transmitter(&self) -> Option<&str> {
        self.radio_kind(TRANSMITTER)
    }

    pub(in crate::editor::view) fn receiver(&self) -> Option<&str> {
        self.radio_kind(RECEIVER)
    }

    fn tuned(&self, channel: &Channel, kind: &str) -> Option<Saved> {
        Saved::tuned(channel, &self.worker.library[kind])
    }

    pub(in crate::editor::view) fn receivers(&self) -> Vec<Arc<Saved>> {
        let snapshot = &self.worker.snapshot;
        let want = self.wanted().filter(|_| self.laid.is_some());
        let fits = |channel: &Channel| {
            want.as_ref().is_none_or(|want| {
                let sent = || {
                    let from = snapshot.sent(&channel.name)?;
                    Some((snapshot.interfaces.get(&from.node)?, from))
                };
                match sent() {
                    Some((spec, from)) => want.takes(spec, &from.port),
                    None => snapshot
                        .carried(&channel.name)
                        .is_some_and(|given| want.suits(&given)),
                }
            })
        };
        let channels = snapshot.channels().filter(fits);
        let tuned = channels.filter_map(|channel| self.tuned(&channel, self.receiver()?));
        tuned.map(Arc::new).collect()
    }

    pub(in crate::editor::view) fn sent_to(&self, saved: &Saved) -> Option<Shape> {
        let channel = saved.channel.as_ref()?;
        self.worker.snapshot.carried(&channel.name)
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
        let first = !self.held_key.repeats;
        let Some(list) = self.channels_mut() else {
            return false;
        };
        if key == "escape" {
            if !self.shut_icons() {
                self.shut_popup(window, cx);
            }
            cx.notify();
            return true;
        }
        if !list.search.focus_handle(cx).is_focused(window) {
            return false;
        }
        let rows = list.known.rows.iter().enumerate();
        let lines: Vec<_> = rows
            .filter_map(|(item, row)| Some((item, row.channel()?.name.as_str())))
            .collect();
        let open = list.open.draft.name();
        let at = open.and_then(|open| lines.iter().position(|(_, name)| *name == open));
        match key {
            "enter" | "return" if first => {
                if let Some((_, name)) = lines.get(at.unwrap_or(0)) {
                    let name = list.now(name).to_owned();
                    self.take_channel(&name, window, cx);
                }
            }
            "up" | "down" if !lines.is_empty() => {
                let next = match (at, key) {
                    (None, "down") => 0,
                    (None, _) => lines.len() - 1,
                    (Some(at), "down") => (at + 1) % lines.len(),
                    (Some(at), _) => (at + lines.len() - 1) % lines.len(),
                };
                let (item, name) = lines[next];
                let name = name.to_owned();
                list.scroll.go(list.offset_for(item), list.most());
                self.open_channel(Some(&name), cx);
            }
            "enter" | "return" | "up" | "down" => {}
            _ => return false,
        }
        cx.notify();
        true
    }

    fn line_row(&self, line: &Line, list: &Channels, cx: &mut Context<Self>) -> gpui::AnyElement {
        let id = line.name.clone();
        let open = list.open.draft.name() == Some(&line.name);
        let target = list.target.as_ref();
        let chosen = match target {
            Some(target) => self.channel_at(target).as_ref() == Some(&line.name),
            None => open,
        };
        let (ground, words, side) = match chosen {
            true => (INK, CREAM, ASH),
            false => (CREAM, INK, FADED),
        };
        let near = if chosen {
            blend(INK, CREAM, 0.15)
        } else {
            CREASE
        };
        let faint = |s: Div| s.text_size(px(SMALL_WORD)).text_color(rgb(side));
        let color = on_cream(line.color);
        let [press, pull, take, edit] = [(); 4].map(|()| id.clone());
        let value = self.worker.previews.channels.get(&id);
        let value = match &line.from {
            Some(_) => value.cloned().unwrap_or_else(|| "—".into()),
            None => String::new(),
        };
        let name = column()
            .flex_1()
            .min_w_0()
            .child(one_line(bold(&line.name, WORD)))
            .when(!line.about.is_empty(), |s| {
                s.child(faint(one_line(div())).child(line.about.clone()))
            });
        let pencil = target.map(|_| {
            icon_button(
                "pencil.svg",
                13.,
                words,
                cx,
                move |this: &mut Self, _, cx| this.open_channel(Some(&edit), cx),
            )
        });
        row()
            .id(gpui::SharedString::from(id))
            .flex_none()
            .h(px(LINE))
            .px(px(FORM_GAP))
            .gap(px(PAD))
            .rounded(px(CORNER))
            .bg(rgb(if open { near } else { ground }))
            .when(chosen, |s| s.bg(rgb(INK)))
            .text_color(rgb(words))
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(near)))
            .child(disc(line.icon.as_deref(), color, 28.))
            .child(name)
            .child(
                one_line(div())
                    .flex_none()
                    .max_w(px(110.))
                    .text_right()
                    .text_size(px(WORD))
                    .child(value),
            )
            .children(pencil)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(list) = this.channels_mut() {
                        list.press = Some((list.now(&press).to_owned(), e.position));
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, window, cx| {
                let list = this.channels().filter(|_| e.dragging());
                let press = list.and_then(|list| {
                    let press = list.press.as_ref();
                    press.filter(|(held, _)| held == list.now(&pull))
                });
                let Some((_, from)) = press.cloned() else {
                    return;
                };
                if (e.position - from).magnitude() > 6. {
                    let kind = this.receiver().map(str::to_owned);
                    this.pull_card(&pull, kind.as_deref(), from, window, cx);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    let held = this.channels_mut().and_then(|list| {
                        let (held, _) = list.press.take()?;
                        (held == list.now(&take)).then_some(held)
                    });
                    if let Some(held) = held {
                        cx.stop_propagation();
                        this.take_channel(&held, window, cx);
                        cx.notify();
                    }
                }),
            )
            .into_any_element()
    }

    pub(in crate::editor::view) fn channels_slip(
        &self,
        list: &Channels,
        wide: f32,
        view: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let (top, rows) = list.visible();
        let rows = rows.iter().map(|line| match line {
            Row::Channel(line) => self.line_row(line, list, cx),
            Row::Head(category) => {
                let name = match category.is_empty() {
                    true => LOOSE.to_owned(),
                    false => category.clone(),
                };
                let head = row().flex_none().h(px(HEAD)).px(px(FORM_GAP));
                head.child(heading(name, palette::HEADING))
                    .into_any_element()
            }
        });
        let rows: Vec<_> = rows.collect();
        let none = list.known.rows.is_empty();
        let none = none.then(|| said("No channel is called that.").p(px(FORM_GAP)));
        let target = list.target.clone();
        let new = action_button(
            "New channel",
            YELLOW,
            cx,
            move |this: &mut Self, window, _| {
                if let Some(popup) = this.plain_popup_mut()
                    && matches!(&popup.face, Face::Channels(list) if list.empty())
                {
                    popup.at = window.mouse_position();
                }
                this.worker.queue(Edit::Radio(Radio::New(target.clone())));
            },
        );
        if list.empty() {
            return wide_slip(wide)
                .track_focus(&list.search.focus_handle(cx))
                .child(headline("Channels"))
                .child(said(ABOUT))
                .child(new.self_start())
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .into_any_element();
        }
        let clear = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            if let Some(list) = this.channels() {
                let search = list.search.clone();
                search.update(cx, |search, cx| search.set_value("", window, cx));
            }
        };
        let field = search(&list.search, "Search channels", true, clear, cx);
        let page = div().flex().size_full();
        let page = {
            let narrow = wide < NARROW;
            let head = if narrow { column() } else { row() };
            let field = field.when(narrow, |s| s.flex_none().w_full());
            let left = column()
                .flex_none()
                .w(px(LIST.min(wide * 0.46)))
                .h_full()
                .p(px(INSET))
                .gap(px(FORM_GAP))
                .child(head.flex_none().gap(px(SPACE)).child(field).child(new))
                .children(none)
                .child(
                    column()
                        .id("channels")
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                            cx.stop_propagation();
                            if let Some(list) = this.channels_mut() {
                                list.scroll.wheel(e, list.most());
                                cx.notify();
                            }
                        }))
                        .child(column().absolute().top(px(top)).w_full().children(rows))
                        .children(list.scroll.bar(list.most())),
                );
            let line = div().flex_none().w(px(1.)).h_full().bg(rgb(palette::RULE));
            let right = self.channel_details(&list.open, &list.known.categories, cx);
            let right = right.map(|right| right.flex_1().min_w_0().h_full());
            page.child(left).child(line).children(right)
        };
        let tall = Channels::height(view);
        slip()
            .w(px(wide))
            .h(px(tall))
            .overflow_hidden()
            .capture_any_mouse_down(cx.listener(|this, e: &MouseDownEvent, window, cx| {
                let list = this.channels();
                if !list.is_some_and(|list| list.open.types_at(e.position, window, cx)) {
                    this.keep_channel();
                }
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(page)
            .into_any_element()
    }
}
