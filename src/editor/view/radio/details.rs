use super::{
    super::palette::SAYING,
    draft::{Blank, Draft},
    *,
};
use crate::editor::document::{channel_name, tidy};
use gemma::Freight;
use gpui::{Entity, Focusable, ScrollHandle};
use gpui_component::input::{InputEvent, InputState};
use std::cell::Cell;

const FACE: f32 = 72.;
const CELL: f32 = 44.;
const END: f32 = 36.;

const BLANKS: [Blank; 3] = [Blank::Name, Blank::About, Blank::Category];

pub(super) struct Open {
    pub draft: Draft,
    fields: [Entity<InputState>; 3],
    spots: Rc<Cell<[Bounds<Pixels>; 3]>>,
    icons: bool,
    fresh: bool,
    scroll: ScrollHandle,
}

impl Open {
    pub fn new(window: &mut Window, cx: &mut Context<Editor>) -> Self {
        let fields = BLANKS.map(|blank| {
            let field = cx.new(|cx| line_input(window, cx));
            let line = field.downgrade();
            on_change(&field, window, cx, move |this, _, cx| {
                let Some(line) = line.upgrade() else {
                    return;
                };
                let text = line.read(cx).value();
                if let Some(list) = this.channels_mut() {
                    list.open.draft.write(blank, &text);
                }
                cx.notify();
            });
            cx.subscribe_in(&field, window, |this, _, event, _, cx| {
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    this.keep_channel();
                }
                cx.notify();
            })
            .detach();
            field
        });
        Self {
            draft: Draft::default(),
            fields,
            spots: Rc::default(),
            icons: false,
            fresh: false,
            scroll: ScrollHandle::new(),
        }
    }

    fn field(&self, blank: Blank) -> &Entity<InputState> {
        &self.fields[blank as usize]
    }

    fn shown(&self, blank: Blank, hint: &'static str, cx: &gpui::App) -> Div {
        let spots = self.spots.clone();
        let note = move |bounds, _: &mut Window, _: &mut gpui::App| {
            let mut now = spots.get();
            now[blank as usize] = bounds;
            spots.set(now);
        };
        let mark = canvas(note, |_, (), _, _| {}).absolute().inset_0();
        let line = field(self.field(blank), hint, true, cx);
        line.relative().flex_none().child(mark)
    }

    pub fn types_at(&self, at: Pos, window: &Window, cx: &gpui::App) -> bool {
        BLANKS.into_iter().any(|blank| {
            let typed = self.draft.typed(blank).is_some();
            let field = self.field(blank).focus_handle(cx);
            let spot = self.spots.get()[blank as usize];
            typed && field.is_focused(window) && spot.contains(&at)
        })
    }

    fn fill(&mut self, window: &mut Window, cx: &mut gpui::App) {
        let fresh = std::mem::take(&mut self.fresh);
        for blank in BLANKS {
            let field = self.field(blank);
            let text = self.draft.settled(blank);
            if let Some(text) = text.filter(|text| fresh || field.read(cx).value() != *text) {
                field.update(cx, |field, cx| field.set_value(text, window, cx));
            }
        }
    }
}

impl Editor {
    pub(super) fn open_channel(&mut self, name: Option<&str>, cx: &mut Context<Self>) {
        self.keep_channel();
        let told = name.and_then(|name| self.worker.snapshot.channel(name));
        let Some(list) = self.channels_mut() else {
            return;
        };
        let open = &mut list.open;
        open.icons = false;
        let before = open.draft.told().map(|told| told.name.as_str());
        if name.is_none() || name != before {
            open.draft = Draft::new(told);
            open.fresh = true;
            open.scroll = ScrollHandle::new();
        }
        cx.notify();
    }

    fn wished_name(&self, draft: &Draft) -> Result<String, String> {
        let now = &self.worker.snapshot;
        let told = draft.told().map_or("", |told| told.name.as_str());
        let wish = draft.typed(Blank::Name).unwrap_or(told);
        if wish == told || tidy(wish) == told {
            return Ok(told.to_owned());
        }
        let old = draft.name().unwrap_or_default();
        channel_name(&now.graph, &now.interfaces, &now.broadcasts, old, wish)
    }

    pub(in crate::editor) fn types_channel(&self) -> bool {
        let list = self.channels();
        list.is_some_and(|list| list.open.draft.unkept())
    }

    pub(in crate::editor) fn keep_channel(&mut self) {
        let list = self.channels().filter(|_| self.types_channel());
        let Some(name) = list.map(|list| self.wished_name(&list.open.draft)) else {
            return;
        };
        let kept = self
            .channels_mut()
            .and_then(|list| list.open.draft.keep(name));
        if let Some(edit) = kept {
            self.worker.queue_apart(Edit::Radio(edit));
        }
    }

    fn tell_channel(&mut self, change: impl FnOnce(&mut Channel)) {
        let list = self.channels_mut();
        if let Some(edit) = list.and_then(|list| list.open.draft.change(change)) {
            self.worker.queue(Edit::Radio(edit));
        }
    }

    pub(in crate::editor::view) fn follow_channel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let new = self.unnamed.take();
        let Some(known) = self.channels().map(|list| self.known_channels(list, cx)) else {
            return;
        };
        if let Some(popup) = self.plain_popup_mut()
            && let popup::Face::Channels(list) = &mut popup.face
        {
            list.turn(known, popup.at, window, cx);
        }
        if new.is_some() {
            self.open_channel(new.as_deref(), cx);
        } else {
            self.follow_open(cx);
        }
        let Some(list) = self.channels_mut() else {
            return;
        };
        list.open.fill(window, cx);
        if new.is_some() {
            let name = list.open.field(Blank::Name).clone();
            name.update(cx, |name, cx| {
                name.focus(window, cx);
                name.select_all(window, cx);
            });
        }
    }

    fn follow_open(&mut self, cx: &mut Context<Self>) {
        let waits = !self.worker.shows_every_edit();
        let Some(list) = self.channels() else { return };
        let (draft, snapshot) = (&list.open.draft, &self.worker.snapshot);
        let told = draft.told().map(|told| told.name.as_str());
        let mut names = told.into_iter().chain(draft.name());
        if let Some(now) = names.find_map(|name| snapshot.channel(name)) {
            if let Some(list) = self.channels_mut() {
                list.open.draft.follow(now, waits);
            }
            return;
        }
        let first = list.first().map(str::to_owned);
        if told.is_some() || first.is_some() {
            self.open_channel(first.as_deref(), cx);
        }
    }

    pub(super) fn shut_icons(&mut self) -> bool {
        let open = self.channels_mut().map(|list| &mut list.open.icons);
        open.is_some_and(std::mem::take)
    }

    pub(in crate::editor::view) fn next_channel_field(
        &self,
        back: bool,
        window: &mut Window,
        cx: &mut gpui::App,
    ) {
        let Some(list) = self.channels() else { return };
        let open = &list.open;
        let mut fields = vec![&list.search];
        if open.draft.told().is_some() {
            let shown = if open.icons { 2 } else { 3 };
            fields.extend(&open.fields[..shown]);
        }
        let focused = |field: &&Entity<InputState>| field.focus_handle(cx).is_focused(window);
        let at = fields.iter().position(focused).unwrap_or(0);
        let step = if back { fields.len() - 1 } else { 1 };
        let next = fields[(at + step) % fields.len()].clone();
        next.update(cx, |field, cx| field.focus(window, cx));
    }

    fn icon_grid(&self, told: &Channel, color: u32, cx: &mut Context<Self>) -> Div {
        let now = self.icon_of(told).filter(|_| !told.icon.is_empty());
        let kinds = self.worker.library.values().filter(|kind| kind.listed);
        let mut kinds: Vec<_> = kinds.collect();
        kinds.sort_by_key(|kind| &kind.stem);
        let cells = kinds.into_iter().map(|kind| {
            let icon = &kind.metadata.icon;
            let chosen = now == Some(icon);
            let new = if chosen { String::new() } else { icon.clone() };
            row()
                .size(px(CELL))
                .justify_center()
                .rounded(px(CONTROL_RADIUS))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(CREASE)))
                .child(if chosen {
                    disc(Some(icon), color, 34.)
                } else {
                    div().children(badge(icon, INK).map(|icon| image(&icon).size(px(21.))))
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.tell_channel(|told| told.icon.clone_from(&new));
                        this.shut_icons();
                        cx.notify();
                    }),
                )
        });
        div().flex().flex_wrap().children(cells.collect::<Vec<_>>())
    }

    fn freights(&self, told: &Channel, cx: &mut Context<Self>) -> Div {
        let kinds = std::iter::once(None).chain(Freight::ALL.map(Some));
        let chips = kinds.map(|kind| {
            let shape = kind.map_or(Shape::Any, Freight::shape);
            let on = told.carries == kind;
            let mut word = gemma::words::kind(&shape);
            word[..1].make_ascii_uppercase();
            row()
                .flex_none()
                .h(px(PRESS))
                .px(px(FORM_GAP))
                .gap(px(SMALL_GAP))
                .rounded(px(kit::CONTROL_RADIUS))
                .bg(rgb(if on { INK } else { CREASE }))
                .text_color(rgb(if on { CREAM } else { INK }))
                .cursor_pointer()
                .when(!on, |s| s.hover(|s| s.bg(rgb(CARDBOARD))))
                .children(kind.map(|_| dot(tone(&shape))))
                .child(bold(word, WORD))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.tell_channel(|told| told.carries = kind);
                        cx.notify();
                    }),
                )
        });
        let chips: Vec<_> = chips.collect();
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .gap(px(SMALL_GAP))
            .children(chips)
    }

    fn end_row(&self, id: &str, sends: bool, value: Option<String>, cx: &mut Context<Self>) -> Div {
        let (sign, end) = (end_sign(sends), id.to_owned());
        row()
            .flex_none()
            .h(px(END))
            .px(px(FORM_GAP))
            .gap(px(PAD))
            .rounded(px(CONTROL_RADIUS))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(CREASE)))
            .child(symbol(sign, px(15.), INK))
            .child(
                one_line(div())
                    .flex_1()
                    .text_size(px(SAYING))
                    .child(self.whereabouts(id)),
            )
            .children(value.map(|value| {
                let value = one_line(div()).child(value);
                value.flex_none().max_w(px(160.)).text_size(px(WORD))
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.shut_popup(window, cx);
                    this.visit(&end, window.viewport_size());
                    cx.notify();
                }),
            )
    }

    fn end_offer(&self, id: &str, sends: bool, cx: &mut Context<Self>) -> Option<Div> {
        let kind = match sends {
            true => self.transmitter(),
            false => self.receiver(),
        };
        let (id, kind) = (id.to_owned(), kind?.to_owned());
        let word = self.worker.library[&kind].metadata.name.clone();
        Some(
            row()
                .flex_none()
                .h(px(END))
                .px(px(FORM_GAP))
                .gap(px(PAD))
                .rounded(px(CONTROL_RADIUS))
                .cursor_pointer()
                .text_color(rgb(FADED))
                .hover(|s| s.bg(rgb(CREASE)))
                .child(symbol(end_sign(sends), px(15.), FADED))
                .child(div().text_size(px(SAYING)).child(format!("Add a {word}")))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.pull_card(&id, Some(&kind), e.position, window, cx);
                        cx.notify();
                    }),
                ),
        )
    }

    pub(super) fn channel_details(
        &self,
        open: &Open,
        categories: &[String],
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let told = open.draft.told()?;
        let (id, snapshot) = (open.draft.name()?, &self.worker.snapshot);
        let color = on_cream(self.tone_of(id));
        let pencil = row()
            .absolute()
            .right(px(-2.))
            .bottom(px(-2.))
            .size(px(26.))
            .justify_center()
            .rounded_full()
            .bg(rgb(CREAM))
            .child(symbol("pencil.svg", px(13.), INK));
        let icon = self.icon_of(told);
        let face = div()
            .relative()
            .flex_none()
            .rounded_full()
            .cursor_pointer()
            .child(disc(icon, color, FACE))
            .child(pencil)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    if let Some(list) = this.channels_mut() {
                        list.open.icons = !list.open.icons;
                    }
                    this.focus_channels(window, cx);
                    cx.notify();
                }),
            );
        let name = open.shown(Blank::Name, "Name", cx);
        let about = open.shown(Blank::About, "Description", cx);
        let words = column()
            .flex_1()
            .min_w_0()
            .gap(px(SPACE))
            .child(name)
            .child(about);
        let head = row().flex_none().gap(px(18.)).child(face).child(words);
        let error = self.wished_name(&open.draft).err();
        let page = column()
            .p(px(INSET))
            .gap(px(INSET))
            .child(head)
            .children(error.map(|text| warning(text).flex_none()));
        if open.icons {
            let grid = div()
                .id("icons")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(self.icon_grid(told, color, cx));
            return Some(page.child(grid));
        }
        let others = categories.iter().filter(|name| **name != told.category);
        let others = others.take(6).map(|name| {
            let name = name.clone();
            quiet_button(name.clone(), cx, move |this: &mut Self, _, _| {
                this.tell_channel(|told| told.category.clone_from(&name));
            })
        });
        let others: Vec<_> = others.collect();
        let category = column()
            .flex_none()
            .gap(px(TIGHT))
            .child(open.shown(Blank::Category, "Category", cx))
            .when(!others.is_empty(), |s| {
                s.child(div().flex().flex_wrap().children(others))
            });
        let sender = snapshot.sender(id);
        let value = self.worker.previews.channels.get(id).cloned();
        let sends = match sender {
            Some(sender) => Some(self.end_row(&sender.id, true, value, cx)),
            None => self.end_offer(id, true, cx),
        };
        let ends: Vec<_> = snapshot
            .receivers(id)
            .map(|node| self.end_row(&node.id, false, None, cx))
            .collect();
        let radios = snapshot.receivers(id).all(|node| node.kind == RECEIVER);
        let wired = snapshot.sent(id).is_some() && radios && !ends.is_empty();
        let ends = column()
            .flex_none()
            .children(sends)
            .children(ends)
            .children(self.end_offer(id, false, cx));
        let act = |text: &str, radio: fn(String) -> Radio, cx: &mut Context<Self>| {
            quiet_button(text, cx, move |this: &mut Self, _, _| {
                let told = this.channels().and_then(|list| list.open.draft.told());
                if let Some(name) = told.map(|told| told.name.clone()) {
                    this.worker.queue(Edit::Radio(radio(name)));
                }
            })
        };
        let owned = snapshot.declared_channel(id).is_some();
        let wire = wired.then(|| act("Use cables instead", Radio::Wire, cx));
        let remove = owned.then(|| act("Remove channel", Radio::Drop, cx));
        let foot = row().flex_none().flex_wrap().justify_between();
        let foot = foot.child(div().children(wire)).children(remove);
        let rest = column()
            .id("details")
            .flex_1()
            .min_h_0()
            .gap(px(INSET))
            .overflow_y_scroll()
            .track_scroll(&open.scroll)
            .child(self.freights(told, cx))
            .child(category)
            .child(ends);
        Some(page.child(rest).child(foot))
    }
}

fn end_sign(sends: bool) -> &'static str {
    if sends {
        "transmitter.svg"
    } else {
        "receiver.svg"
    }
}
