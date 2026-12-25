use super::{shelves::PILE, *};
use crate::editor::{
    stash::{Card, Cast},
    view::stash::Thing,
};

const TILE: gpui::Size<f32> = gpui::Size {
    width: 360.,
    height: 225.,
};
const FRAME: f32 = 0.028;

pub(super) fn pile_caption(Pile { count, open }: Pile) -> String {
    let variants = if count == 1 { "variant" } else { "variants" };
    let keys = match (cfg!(target_os = "macos"), open) {
        (true, false) => "⌘↓",
        (true, true) => "⌘↑",
        (false, false) => "Ctrl+↓",
        (false, true) => "Ctrl+↑",
    };
    format!("{count} {variants} ({keys})")
}

impl Editor {
    pub(super) fn rack(&self, scale: f32) -> Rack {
        let kinds = self.kinds();
        let mut rack = Rack {
            open: self.tray.unfolded.clone(),
            tile: TILE.map(|v| px(v * scale)),
            ..Rack::default()
        };
        for saved in self.all_saved() {
            let ware = Ware {
                saved: saved.clone(),
                trouble: kinds.trouble(saved),
            };
            match kinds.home(saved) {
                _ if saved.is_group() => rack.groups.push(ware),
                Some(key) => {
                    let key = kinds.tile(key).to_owned();
                    rack.kinds.entry(key).or_default().push(ware);
                }
                None => rack.lost.push(ware),
            }
        }
        if let Some(key) = self.receiver() {
            let tuned = self.receivers().into_iter().map(|saved| Ware {
                saved,
                trouble: None,
            });
            rack.kinds.entry(key.to_owned()).or_default().extend(tuned);
        }
        rack
    }

    pub(super) fn unfold_lifted(&mut self, open: bool, cx: &mut Context<Self>) {
        if let Some(kind) = self.tray.spot().map(|spot| spot.kind.clone()) {
            self.unfold(&kind, open, cx);
        }
    }

    pub(super) fn unfold(&mut self, kind: &str, open: bool, cx: &mut Context<Self>) {
        let kinds = self.kinds();
        let known = |saved: &Arc<Saved>| kinds.home(saved).map(|key| kinds.tile(key)) == Some(kind);
        let tuned = self.receiver() == Some(kind) && !self.receivers().is_empty();
        let next = open && (tuned || self.all_saved().iter().any(known));
        let next = next.then(|| kind.to_owned());
        if next == self.tray.unfolded || !open && self.tray.unfolded.as_deref() != Some(kind) {
            return;
        }
        self.tray.unfolded = next;
        if self.tray.plan.find(kind).is_some() {
            self.tray.lead = Some(kind.to_owned());
        }
        self.restock(cx);
        self.redraw(cx);
    }

    pub(in crate::editor::view) fn browse_variants(
        &mut self,
        kind: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.drop_all();
        let kind = self.kinds().tile(&kind).to_owned();
        self.tray.lead = Some(kind.clone());
        self.tray.unfolded = Some(kind);
        self.tray.outdate();
        let aim = Some(self.pointer);
        self.picker.get_or_insert(Picker::Add { aim });
        self.focus_picker(window, cx);
        self.rescan_stash(cx);
    }

    pub(super) fn thing(spot: &Spot) -> Thing {
        match &spot.ware {
            Some(ware) => Thing::Saved(ware.saved.clone()),
            None => Thing::Node(spot.kind.clone()),
        }
    }

    pub(super) fn lifted_own(&self) -> Option<(Thing, Pos)> {
        let spot = self.tray.spot()?;
        let thing = Some(Self::thing(spot)).filter(|thing| self.owns_thing(thing))?;
        let bounds = self.tray.drawn.get(&spot.key);
        let at = bounds.map_or(self.pointer, |bounds| bounds.bottom_left() + pos(8., 4.));
        Some((thing, at))
    }

    pub(in crate::editor::view) fn photo_room(&self, window: &Window) -> (u32, u32) {
        let scale = self.tray.space.scale.max(0.41) * (1. + GROWTH) * window.scale_factor();
        let [width, height] = [TILE.width, TILE.height].map(|v| (v * scale).ceil() as u32);
        (width, height)
    }

    pub(super) fn tile(&self, saved: &Saved, extent: gpui::Size<Pixels>) -> Div {
        if let Some(sign) = self.channel_sign(saved) {
            let tall = extent.height.min(extent.width * 0.24);
            let sign = sign.draw(f32::from(tall) / 34.).h(tall);
            return column().justify_center().child(sign);
        }
        let edge = extent.width * FRAME;
        let inner = extent.map(|v| v - edge * 2.);
        div()
            .p(edge)
            .rounded(px(3.))
            .overflow_hidden()
            .bg(instruments::ramp(0xaab3b6, 0x59646a))
            .child(self.photo(saved, inner).rounded(px(1.5)))
    }

    pub(super) fn pile_button(&self, kind: &str, pile: Pile, cx: &mut Context<Self>) -> Div {
        let kind = kind.to_owned();
        let arrow = if pile.open {
            "expanded.svg"
        } else {
            "collapsed.svg"
        };
        row()
            .justify_center()
            .cursor_pointer()
            .child(
                row()
                    .justify_center()
                    .w(px(PILE - 4.))
                    .h(px(17.))
                    .gap(px(3.))
                    .rounded(px(3.))
                    .border_1()
                    .border_color(rgb(0x7f8f94))
                    .bg(rgb(cabinet::SLIP.0))
                    .hover(|s| s.bg(rgb(cabinet::SLIP.1)))
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(instruments::INK))
                    .child(pile.count.to_string())
                    .child(symbol(arrow, px(6.), instruments::INK)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.focus_search(window, cx);
                    this.unfold(&kind, !pile.open, cx);
                }),
            )
    }

    pub(super) fn tile_button(&self, thing: Thing, cx: &mut Context<Self>) -> Div {
        row()
            .justify_center()
            .cursor_pointer()
            .child(symbol("more.svg", px(14.), FAINT))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_choices(Whose::Thing(thing.clone()), e.position, window, cx);
                }),
            )
    }

    pub(super) fn ware_caption(&self, saved: &Saved) -> String {
        if !saved.about.is_empty() {
            return saved.about.clone();
        }
        if saved.is_group() {
            let insides = self.insides(saved);
            return insides.map_or("An empty group.".into(), |names| format!("With {names}."));
        }
        let grouped = saved
            .cards
            .iter()
            .any(|card| card.main && card.kind.is_none());
        if saved.channel.is_some() {
            return "Tuned to this channel.".into();
        }
        match (self.company(saved), grouped) {
            (Some(names), false) => format!("Comes with {names}, connected as they were."),
            (Some(names), true) => {
                format!("Comes in its group and with {names}, connected as they were.")
            }
            (None, true) => "Comes in its group, with everything in it.".into(),
            (None, false) => "Settings of this node, without other nodes.".into(),
        }
    }

    pub(super) fn bare_caption(&self, Ware { saved, trouble }: &Ware) -> Div {
        let origin = match &saved.node {
            Some(node) if saved.channel.is_some() => node.clone(),
            Some(node) => format!("Variant of {node}"),
            None => "Group".into(),
        };
        let color = if trouble.is_some() { AMBER } else { TEXT };
        let text = trouble.clone().unwrap_or_else(|| self.ware_caption(saved));
        column()
            .flex_1()
            .min_w_0()
            .gap(px(4.))
            .child(
                row()
                    .items_baseline()
                    .gap(px(10.))
                    .child(one_line(heavy(&saved.name).text_size(px(16.))))
                    .child(muted(origin).flex_none()),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .text_color(rgb(color))
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(text),
            )
    }

    pub(super) fn block_position(
        &self,
        saved: &Saved,
        kind: &str,
        aim: Pos,
        view: gpui::Size<Pixels>,
    ) -> Pos {
        let kinds = self.kinds();
        let extent = |card: &Card| {
            let own = card.kind.as_deref().and_then(|stem| kinds.key(stem));
            self.shape_of(own.unwrap_or_default(), None).1 + card.offset
        };
        let cast = self.cast(saved).and_then(Cast::block);
        let block = cast.or_else(|| {
            let cards = saved.cards.iter().map(extent);
            cards.reduce(|a, b| a.union(&b))
        });
        match block {
            Some(block) => self.block_near(block, aim, view),
            None => self.initial_position(kind, aim, view),
        }
    }
}
