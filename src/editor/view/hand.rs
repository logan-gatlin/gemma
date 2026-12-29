use super::{
    frame::{keys_width, on_rim},
    library::stock,
    menu::{Choice, Choices, Item, Page, Whose},
    palette::{ASH, CREAM, CREASE, FADED, INK, SAYING, WORD, blend, ink},
    popup::Face,
    *,
};
use crate::editor::{
    Socket, Tabs,
    controls::Input,
    hand::{Batch, Grasp, Handle, Of, Seat, Side, Spot, alike, drift},
    motion,
    surface::Area,
    tabs::Deed,
};
use gpui::{App, PathBuilder, PlatformInput};
use gpui_component::scroll::ScrollbarMode;
use std::cell::RefCell;

const TRACK: (f32, f32) = (32., 19.);
const TURNS: f32 = 160.;
const BEATS: Duration = Duration::from_millis(420);
const CALLS: Duration = Duration::from_millis(2600);
const BOTTOM: f32 = INSET + FIELD + FORM_GAP;
const WIDE: f32 = 330.;
const SAYS: f32 = 270.;
const ARROW: [(f32, f32); 4] = [(0., 0.), (5.4, 17.), (8.9, 9.9), (16., 6.4)];

pub(in crate::editor) struct HandList {
    passage: Passage,
    scroll: wall::Scroll,
    panel: Gap,
    content: Gap,
    dragging: bool,
}

impl HandList {
    pub fn new() -> Self {
        Self {
            passage: Passage::slips(),
            scroll: wall::Scroll::new(),
            panel: Gap::default(),
            content: Gap::default(),
            dragging: false,
        }
    }

    fn most(&self) -> f32 {
        f32::from(self.content.get().size.height - self.panel.get().size.height).max(0.)
    }

    pub fn takes(&mut self, event: &PlatformInput) -> bool {
        let on = |at| self.panel.get().contains(&at);
        match event {
            PlatformInput::Scroll(e) => on(e.position),
            PlatformInput::MouseDown(e) if e.button == MouseButton::Left => {
                self.dragging = on(e.position);
                self.dragging
            }
            PlatformInput::MouseMove(e) => self.dragging || on(e.position),
            PlatformInput::MouseUp(e) if e.button == MouseButton::Left => {
                std::mem::take(&mut self.dragging) || on(e.position)
            }
            _ => false,
        }
    }
}

#[derive(Default)]
pub(in crate::editor) struct Aimed {
    pub(in crate::editor) listening: bool,
    card: Option<String>,
    seats: Rc<RefCell<Vec<Handle>>>,
    pub(in crate::editor) clipboard: Option<crate::editor::clipboard::Clipboard>,
}

impl Aimed {
    pub(super) fn card(&self) -> Option<&str> {
        self.card.as_deref()
    }

    pub fn is(&self, card: &str) -> bool {
        self.card.as_deref() == Some(card)
    }

    pub fn handles(&self, card: &str) -> Vec<Handle> {
        match self.is(card) {
            true => self.seats.borrow().clone(),
            false => vec![],
        }
    }

    pub fn mark(&self, grasp: Grasp, area: Option<&Area>) -> gpui::Canvas<()> {
        let (seats, area) = (self.seats.clone(), area.cloned());
        let place = move |bounds, _: &mut Window, _: &mut App| {
            let mut seats = seats.borrow_mut();
            seats.retain(|own| own.grasp != grasp);
            seats.push(Handle {
                grasp: grasp.clone(),
                bounds,
                area: area.clone(),
            });
        };
        canvas(place, |_, (), _, _| {}).absolute().inset_0()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::editor) enum Asks {
    Nothing,
    Words,
    Line(&'static str),
    Node,
}

pub(in crate::editor) struct Petal {
    pub path: Vec<String>,
    pub side: Option<String>,
    pub there: bool,
    pub leads: bool,
    pub asks: Asks,
    pub makes: Option<String>,
    pub copies: bool,
    pub renames: bool,
    selects: bool,
}

impl Petal {
    pub fn told(&self) -> String {
        let path = self.path.join(" > ");
        match &self.side {
            Some(side) => format!("{path} “{side}”"),
            None => path,
        }
    }

    fn answers(&self, wanted: &[String]) -> bool {
        if self.selects && self.path.last() != wanted.last() {
            return false;
        }
        let whole: Vec<_> = self.path.iter().chain(&self.side).collect();
        [self.path.len(), whole.len()].into_iter().any(|end| {
            let from = end.checked_sub(wanted.len());
            let last = from.map(|from| &whole[from..end]);
            last.is_some_and(|last| last.iter().zip(wanted).all(|(own, word)| alike(own, word)))
        })
    }

    pub fn find<'a>(petals: &'a [Self], wanted: &[String]) -> Option<&'a Self> {
        let mut all = petals.iter().filter(|petal| petal.answers(wanted));
        let first = all.clone().next();
        all.find(|petal| petal.there).or(first)
    }
}

impl Item {
    fn asks(&self) -> Asks {
        match self {
            Self::Address(_) => Asks::Line("an address"),
            Self::Variant(_, gemma::Change::New(_) | gemma::Change::Rename(_))
            | Self::Name(_)
            | Self::Rename(_)
            | Self::Tab(_, Deed::Rename) => Asks::Line("a name"),
            Self::Save(_) | Self::Ask(..) => Asks::Words,
            Self::AddNode | Self::Replace | Self::Insert(_) => Asks::Node,
            _ => Asks::Nothing,
        }
    }
}

pub(in crate::editor) fn beyond(event: &PlatformInput, window: &Window, cx: &App) -> bool {
    let at = match event {
        PlatformInput::MouseMove(e) => e.position,
        PlatformInput::MouseDown(e) => e.position,
        PlatformInput::MouseUp(e) => e.position,
        _ => return false,
    };
    let keys = window.is_bare()
        && at.y < px(BAR)
        && at.x > window.viewport_size().width - px(keys_width(window, cx));
    keys || on_rim(at, window)
}

impl Editor {
    pub(in crate::editor) fn shows_cards(&self, cx: &App) -> bool {
        self.canvas_shown(cx)
    }

    pub(in crate::editor) fn seek(&self, query: &str) -> Vec<String> {
        let labels = &self.worker.snapshot.project.labels;
        let rack = stock::Rack::default();
        let found = stock::stock(&self.worker.library, labels, &rack, stock::Wish::Any, query);
        let rows = found.shelves.into_iter().flat_map(|shelf| shelf.rows);
        rows.flat_map(|row| row.items)
            .map(|item| item.kind)
            .collect()
    }

    pub(in crate::editor) fn library_open(&self) -> bool {
        let open = self.picker.is_some() && self.library_travel(Instant::now()) >= 1.;
        open && !self.flowers.folds()
    }

    pub(in crate::editor) fn petals(
        &self,
        of: &Of,
        copied: bool,
        newer: bool,
        cx: &App,
    ) -> Option<Vec<Petal>> {
        let whose = match of {
            Of::Paper => Whose::Canvas,
            Of::Cards(cards) => {
                let ids: Option<Vec<_>> = cards.iter().map(|card| card.id.clone()).collect();
                let ids = ids?.into_iter().filter(|id| !self.is_end(id));
                Whose::Cards(ids.collect())
            }
            Of::Socket(spot) => Whose::Port(Socket {
                endpoint: spot.end()?,
                input: matches!(spot.part, Some((Side::Input, ..))),
            }),
            Of::Cable(from, to) => {
                let (from, to) = (from.end()?, to.end()?);
                let mut wires = self.worker.snapshot.graph.connections.iter();
                let wire = wires.find(|wire| wire.from == from && wire.to == to)?;
                Whose::Cable(wire.clone())
            }
            Of::Project => {
                let path = self.file()?.to_owned();
                Whose::Tab(AskedTab {
                    id: 0,
                    path,
                    front: true,
                    ships: self.ships(cx),
                })
            }
            Of::Gemma => Whose::Gemma(newer),
        };
        let choices = self.menu_choices(whose, Pos::default(), Some(copied), cx);
        Some(self.petals_in(&choices, cx))
    }

    pub(in crate::editor) fn open_petals(&self, cx: &App) -> Option<Vec<Petal>> {
        Some(self.petals_in(self.choices()?, cx))
    }

    fn petals_in(&self, choices: &Choices, cx: &App) -> Vec<Petal> {
        let mut petals = vec![];
        self.collect_petals(choices, Page::First, &[], cx, &mut petals);
        petals
    }

    fn collect_petals(
        &self,
        choices: &Choices,
        page: Page,
        above: &[String],
        cx: &App,
        petals: &mut Vec<Petal>,
    ) {
        for choice in self.offered(choices, page, cx) {
            if matches!(
                choice.item,
                Item::Share | Item::Turn(Page::Watch) | Item::Watch(_)
            ) {
                continue;
            }
            let within = match choice.item {
                Item::Turn(page) => Some(page),
                _ => None,
            };
            let path: Vec<_> = above.iter().chain([&choice.text]).cloned().collect();
            let leads = choice.item.leads();
            let opens = within.filter(|_| leads || !choice.there());
            petals.push(self.petal(choices, choice, path.clone(), leads));
            if let Some(page) = opens {
                self.collect_petals(choices, page, &path, cx, petals);
            }
        }
    }

    fn petal(&self, choices: &Choices, choice: Choice, path: Vec<String>, leads: bool) -> Petal {
        let makes = match (&choice.item, &choices.whose) {
            (Item::Group, _) => Some("Group".into()),
            (Item::Duplicate, Whose::Cards(cards)) => match &cards[..] {
                [card] => self.worker.thing(card),
                _ => None,
            },
            _ => None,
        };
        Petal {
            path,
            there: choice.there(),
            asks: choice.item.asks(),
            copies: matches!(choice.item, Item::Duplicate),
            renames: matches!(choice.item, Item::Name(_)),
            selects: matches!(choice.item, Item::Variant(_, gemma::Change::Pick(_))),
            side: match choice.item {
                Item::Variant(..) | Item::Turn(Page::Variants | Page::Setups) => None,
                _ => choice.side,
            },
            leads,
            makes,
        }
    }

    pub(in crate::editor) fn flower_depth(&self) -> Option<usize> {
        Some(self.choices()?.stem.len())
    }

    pub(in crate::editor) fn petal_seat(&self, word: &str, cx: &App) -> Option<(Pos, bool)> {
        let choices = self.choices()?;
        let nine = self.nine(choices, cx);
        let seat = |wanted: &dyn Fn(&Choice) -> bool| {
            (0..9).find(|seat| nine[*seat].as_ref().is_some_and(wanted))
        };
        let own = seat(&|own| own.text == word);
        let more = own.is_none();
        let seat = own.or_else(|| seat(&|own| matches!(own.item, Item::More)))?;
        let bloom = &choices.now.bloom;
        (!bloom.left(seat)).then(|| (bloom.spot(seat), more))
    }

    pub(in crate::editor) fn asks_words(&self) -> bool {
        let entry = self.controls.entry.as_ref();
        let line = entry.is_some_and(|entry| matches!(entry.target, Input::Name(_)));
        let popup = self.popup.as_ref();
        line || popup.is_some_and(|popup| matches!(popup.face, Face::Naming(_)))
    }

    pub(in crate::editor) fn open_things(&self, cx: &App) -> Option<String> {
        let files = self.file_bar.read(cx);
        if let Some(popup) = &self.popup {
            return Some(match &popup.face {
                Face::Choices(choices) => {
                    let nine = self.nine(choices, cx);
                    let petals = (0..9).filter_map(|seat| Some(nine[seat].as_ref()?.text.clone()));
                    let petals = gemma::words::list(petals, 9).unwrap_or_default();
                    format!("a menu with {petals}")
                }
                Face::Naming(_) => "a line for a name".into(),
                Face::Question(..) => "a question for the user".into(),
                Face::Opened(target, _) => format!("the choice of {}", target.key),
                Face::Channels(_) => "the list of channels".into(),
            });
        }
        if self.authoring.editing() {
            return Some("the page where a node is written".into());
        }
        if files.filing() {
            return Some("the window for files".into());
        }
        self.picker.as_ref().map(|_| "the library".into())
    }

    pub(in crate::editor) fn hands_free(
        &mut self,
        keeps: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hands_off(cx);
        self.drop_held(cx);
        self.worker.finish_setting(false);
        if !keeps {
            self.leave_entry();
        }
        self.fold_strip();
        self.inspector = None;
        if self.drag.is_some() || self.wire_source.is_some() || self.hand.is_some() {
            self.escape(cx);
        }
        self.drop_all();
        if self.picker.is_some() {
            self.shut_library(window, cx);
        }
        self.mark_card(None, cx);
        self.redraw(cx);
        cx.notify();
    }

    pub(in crate::editor) fn mark_card(&mut self, card: Option<&str>, cx: &mut Context<Self>) {
        let old = std::mem::replace(&mut self.aimed.card, card.map(str::to_owned));
        self.aimed.seats.borrow_mut().clear();
        let cards = old.into_iter().chain(card.map(str::to_owned));
        self.canvas.owe(cards);
        self.redraw(cx);
    }

    pub(in crate::editor) fn handles(&self, card: &str) -> Option<Vec<Handle>> {
        Some(self.aimed.handles(card)).filter(|handles| !handles.is_empty())
    }

    pub(in crate::editor) fn grasp_seat(
        &self,
        card: &str,
        grasp: &Grasp,
    ) -> Option<Bounds<Pixels>> {
        let mut handles = self.aimed.handles(card).into_iter();
        let own = handles.find(|handle| handle.grasp == *grasp)?;
        Some(own.bounds)
    }
}

fn arrow(color: u32, scale: f32) -> gpui::Canvas<()> {
    let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
        let points = ARROW.map(|(x, y)| bounds.origin + pos(x * scale, y * scale));
        for (path, color) in [
            (PathBuilder::stroke(px(4. * scale)), CREAM),
            (PathBuilder::stroke(px(1.6 * scale)), color),
            (PathBuilder::fill(), color),
        ] {
            let mut path = path;
            path.add_polygon(&points, true);
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(color));
            }
        }
    };
    let size = |at: f32| px(at * scale);
    canvas(|_, _, _| (), paint).w(size(16.)).h(size(17.))
}

fn sentence(text: String) -> Div {
    div()
        .text_size(px(SAYING))
        .font_weight(FontWeight::MEDIUM)
        .child(text)
}

impl Tabs {
    fn spot(&self, on: &Spot, cx: &App) -> Option<Pos> {
        let front = self.front.read(cx);
        front.shows_cards(cx).then(|| front.spot_seen(on)).flatten()
    }

    pub(in crate::editor) fn nest(&self, window: &Window) -> Pos {
        let nest = self.hand.nest.get();
        match nest.is_empty() {
            false => nest.origin,
            true => {
                let view = window.viewport_size();
                point(view.width, view.height) - pos(120., INSET + FIELD / 2.)
            }
        }
    }

    pub(in crate::editor) fn hand_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.front.read(cx).visit.is_some() {
            return vec![];
        }
        let Some(next) = self.hand.next(self.front.entity_id()).map(|seat| seat.id) else {
            return vec![];
        };
        let shows = self.hand.holder.unwrap_or(next);
        let mut sways = false;
        for at in 0..self.hand.seats.len() {
            let seat = &mut self.hand.seats[at];
            let working = self.hand.holder == Some(seat.id) && seat.pointer.on.is_none();
            let editor = working.then(|| self.front.read(cx));
            let style = working
                .then(|| window.cursor_style())
                .flatten()
                .unwrap_or(CursorStyle::Arrow);
            sways |= seat.glove.pose(style, seat.pointer.holds, editor);
            let on = self.hand.seats[at].pointer.on.clone();
            let seen = on.and_then(|on| self.spot(&on, cx));
            let since = self.hand.seats[at].pointer.since;
            let seen = seen.map(|seen| seen + drift(since.elapsed()));
            sways |= seen.is_some();
            let nest = self.hand.seats[at].pointer.home;
            let nest = nest.then(|| self.nest(window));
            if let Some(seen) = seen.or(nest) {
                self.hand.seats[at].pointer.at = seen;
            }
        }
        let now = Instant::now();
        let on = f32::from(self.hand.holder.is_some());
        if self.hand.knob.end() != on {
            let span = motion::span(TURNS as u64);
            self.hand.knob.go(on, span, now);
        }
        let beats = self.hand.beat.is_some_and(|beat| beat.elapsed() < BEATS);
        if self.hand.knob.moving(now) || (beats || sways) && motion::enabled() {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        let view = window.viewport_size();
        let out = self.hand.seats.iter_mut().filter(|seat| !seat.pointer.home);
        let pointers: Vec<_> = out.map(|seat| Self::hand_pointer(seat, view)).collect();
        let list = self
            .hand_list(shows, now, window, cx)
            .map(|list| ("queue", list));
        let mut layers: Vec<_> = self
            .hand
            .list
            .passage
            .show(list, now, window, cx)
            .into_iter()
            .map(IntoElement::into_any_element)
            .collect();
        layers.extend(self.hand_pill(shows, now, cx));
        layers.extend(pointers);
        layers
    }

    fn hand_pointer(seat: &mut Seat, view: gpui::Size<Pixels>) -> AnyElement {
        let edge = point(view.width, view.height);
        let at = seat.pointer.at.clamp(&Pos::default(), &edge);
        let name = row()
            .h(px(21.))
            .px(px(8.))
            .rounded_full()
            .bg(rgb(seat.color))
            .text_color(rgb(ink(seat.color)))
            .shadow(ring())
            .child(bold(&*seat.name, WORD));
        let says = seat.pointer.says.clone().map(|says| {
            slip()
                .max_w(px(SAYS))
                .px(px(13.))
                .py(px(9.))
                .text_size(px(14.))
                .child(says)
        });
        let words = column().items_start().gap(px(6.)).child(name);
        let words = gpui::anchored()
            .position(at + pos(12., 19.))
            .snap_to_window_with_margin(px(8.))
            .child(words.children(says));
        let tip = seat.glove.draw(seat.color, at);
        let both = div().absolute().inset_0().child(tip).child(words);
        both.into_any_element()
    }

    fn hand_pill(&self, shows: usize, now: Instant, cx: &mut Context<Self>) -> Option<AnyElement> {
        let hand = &self.hand;
        let seat = hand.seat(shows)?;
        let name = &seat.name;
        let holds = hand.holder.is_some();
        let task = hand
            .queue
            .of(self.owner(shows))
            .next()
            .map(|batch| &batch.task);
        let count = hand.queue.steps(self.owner(shows)).count();
        let called = hand.beat.is_some_and(|beat| beat.elapsed() < CALLS);
        let says = match (holds, task) {
            (true, _) if called => format!("{name} has control. Press here to take it back"),
            (true, _) if hand.over => "Take control back".into(),
            (true, Some(_)) if seat.held => format!("{name} is looking at its list"),
            (true, _) => format!("{name} has control"),
            (false, Some(task)) => format!("{name} wants to {task}"),
            (false, None) => name.clone(),
        };
        let deaf = !holds && task.is_some() && !seat.present();
        let knob = hand.knob.at(now).clamp(0., 1.);
        let switch = sign(Some(seat.color), knob);
        let beat = hand.beat.map_or(1., |beat| {
            (beat.elapsed().as_secs_f32() / BEATS.as_secs_f32()).min(1.)
        });
        let swell = match motion::enabled() {
            true => (beat * std::f32::consts::PI).sin(),
            false => 0.,
        };
        let others = hand.waiting(shows, self.front.entity_id());
        let others = others.map(|(count, guest)| {
            let label = said(format!("{count} more"));
            if holds {
                return label;
            }
            let press = move |this: &mut Self,
                              _: &MouseDownEvent,
                              _: &mut Window,
                              cx: &mut Context<Self>| {
                cx.stop_propagation();
                this.hand.choice = Some(this.owner(guest));
                this.hand.list.scroll.rest(0.);
                cx.notify();
            };
            label
                .py(px(5.))
                .underline()
                .hover(|s| s.text_color(rgb(INK)))
                .on_mouse_down(MouseButton::Left, cx.listener(press))
        });
        let chip = (count > 0).then(|| {
            let press =
                |this: &mut Self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>| {
                    cx.stop_propagation();
                    this.hand.listed = !this.hand.listed;
                    cx.notify();
                };
            row()
                .relative()
                .justify_center()
                .h(px(22.))
                .min_w(px(22.))
                .px(px(7.))
                .rounded_full()
                .bg(rgb(if hand.listed { INK } else { CREASE }))
                .text_color(rgb(if hand.listed { CREAM } else { INK }))
                .cursor_pointer()
                .child(bold(count.to_string(), WORD))
                .child(bar::measured(hand.chip.clone()))
                .on_mouse_down(MouseButton::Left, cx.listener(press))
        });
        if chip.is_none() {
            hand.chip.set(Bounds::default());
        }
        let mark = div()
            .relative()
            .child(arrow(seat.color, 0.8))
            .child(bar::measured(hand.nest.clone()));
        let press =
            |this: &mut Self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>| {
                cx.stop_propagation();
                this.switch(window, cx);
            };
        let pill = row()
            .absolute()
            .bottom(px(INSET - 3. * swell))
            .right(px(INSET - 5. * swell))
            .h(px(FIELD + 6. * swell))
            .pl(px(14. + 5. * swell))
            .pr(px(9. + 5. * swell))
            .gap(px(10.))
            .rounded_full()
            .bg(rgb(CREAM))
            .text_color(rgb(if deaf { FADED } else { INK }))
            .shadow(rim())
            .occlude()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(blend(CREAM, CREASE, 0.5))))
            .on_mouse_down(MouseButton::Left, cx.listener(press))
            .child(mark)
            .child(sentence(says))
            .children(others)
            .children(chip)
            .child(switch)
            .child(bar::measured(hand.switch.clone()));
        Some(pill.into_any_element())
    }

    fn hand_list(
        &mut self,
        shows: usize,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let owner = self.owner(shows);
        let hand = &mut self.hand;
        if !hand.listed || hand.queue.next(owner).is_none() {
            hand.listed = false;
            hand.list.dragging = false;
            hand.list.scroll.rest(0.);
            return None;
        }
        let batch = |batch: &Batch| {
            let lines = batch.steps.iter().map(|step| {
                let reasons = [step.trouble.as_deref(), step.news.as_deref()];
                let reasons = reasons.into_iter().flatten().map(complaint);
                let line = div().child(step.deed.line());
                let words = column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(line)
                    .children(reasons);
                let mark = div().flex_none().pt(px(8.));
                let mark = mark.child(dot(CREASE).size(px(5.)));
                row()
                    .flex_none()
                    .items_start()
                    .gap(px(9.))
                    .child(mark)
                    .child(words)
            });
            column()
                .flex_none()
                .gap(px(5.))
                .child(headline(gemma::words::capital(&batch.task)))
                .children(lines)
        };
        let batches = hand.queue.of(owner).map(batch);
        let seat = hand.seat(shows)?;
        let deaf = !seat.present() && hand.holder.is_none();
        let deaf = deaf.then(|| said(format!("{} isn't listening right now.", seat.name)));
        let list = &mut hand.list;
        let most = list.most();
        let room = f32::from(list.panel.get().size.height);
        list.scroll.turn(most, room, now);
        if list.scroll.moving(now) {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        let content = column()
            .relative()
            .flex_none()
            .top(px(-list.scroll.at(now)))
            .gap(px(12.))
            .px(px(18.))
            .py(px(16.))
            .children(batches)
            .children(deaf)
            .child(bar::measured(list.content.clone()));
        let away =
            |this: &mut Self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>| {
                if !window.keeps_input() && !this.hand.switch.get().contains(&e.position) {
                    this.hand.listed = false;
                    cx.notify();
                }
            };
        let wheel = |this: &mut Self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>| {
            cx.stop_propagation();
            let list = &mut this.hand.list;
            list.scroll.wheel(e, list.most());
            cx.notify();
        };
        let view = window.viewport_size();
        let list = slip()
            .absolute()
            .right(px(INSET))
            .bottom(px(BOTTOM))
            .w(px(WIDE).min(view.width - px(2. * INSET)))
            .max_h((view.height - px(BAR + INSET + BOTTOM)).max(px(FIELD)))
            .overflow_hidden()
            .accept_kept_input()
            .on_scroll(cx.listener(wheel))
            .on_mouse_down_out(cx.listener(away))
            .child(content)
            .child(bar::measured(list.panel.clone()))
            .children(list.scroll.bar_with(most, ScrollbarMode::Always));
        Some(list.into_any_element())
    }
}

fn ring() -> Vec<gpui::BoxShadow> {
    vec![gpui::BoxShadow::new(px(0.), px(0.), rgb(CREAM).into()).spread_radius(px(1.5))]
}

pub(super) fn sign(color: Option<u32>, knob: f32) -> Div {
    let track = blend(ASH, color.unwrap_or(ASH), knob);
    let (wide, high) = TRACK;
    let round = high - 5.;
    let knob = div()
        .absolute()
        .top(px(2.5))
        .left(px(2.5 + knob * (wide - high)))
        .size(px(round))
        .rounded_full()
        .bg(rgb(CREAM));
    div()
        .relative()
        .flex_none()
        .w(px(wide))
        .h(px(high))
        .rounded_full()
        .bg(rgb(track))
        .child(knob)
}
