mod beams;
mod details;
mod draft;
mod list;

use super::{
    instruments::{CONTROL_RADIUS, shadow},
    palette::{
        ASH, CARDBOARD, CORNER, CREAM, CREASE, FADED, INK, LOW, MIST, PRESS, SMALL_WORD, WORD,
        YELLOW, blend, ink,
    },
    tone::{CHOOSE, DEAD, tone},
    *,
};
use crate::editor::{
    controls::Target,
    document::{Air, Radio},
    placement::Spot,
    worker::{Edit, Snapshot},
};
use gemma::{Channel, Connection, Node, RECEIVER, Shape, TRANSMITTER};
use gpui::RenderImage;
use std::{cell::RefCell, sync::Arc};

pub(super) use beams::{Beam, Beams};
pub(super) use list::Channels;

const DISC: f32 = 22.;
const ASIDE: f32 = 56.;

type Badges = HashMap<(String, u32), Option<Arc<RenderImage>>>;

thread_local! {
    static BADGES: RefCell<Badges> = RefCell::default();
}

fn badge(icon: &str, color: u32) -> Option<Arc<RenderImage>> {
    BADGES.with_borrow_mut(|badges| {
        let known = badges.entry((icon.to_owned(), color));
        let drawn = known.or_insert_with(|| crate::icons::stencil(icon, color).ok());
        drawn.clone()
    })
}

fn on_cream(tone: u32) -> u32 {
    if tone == CREAM { CARDBOARD } else { tone }
}

fn disc(icon: Option<&str>, color: u32, size: f32) -> Div {
    let ink = if color == DEAD { CREAM } else { INK };
    let icon = icon.and_then(|icon| badge(icon, ink));
    let blank = icon.is_none().then(|| {
        let mark = div().text_color(rgb(if color == DEAD { CREAM } else { DEAD }));
        let mark = mark.text_size(px(size * 0.6)).line_height(px(size));
        mark.font_weight(FontWeight::BOLD).child("?")
    });
    row()
        .flex_none()
        .justify_center()
        .size(px(size))
        .rounded_full()
        .bg(rgb(color))
        .children(icon.map(|icon| image(&icon).size(px(size * 0.62))))
        .children(blank)
}

#[derive(Clone, PartialEq)]
pub(in crate::editor) struct Sign {
    name: String,
    icon: Option<String>,
    color: u32,
    lost: bool,
}

impl Sign {
    fn choose() -> Self {
        Self {
            name: CHOOSE.into(),
            icon: None,
            color: DEAD,
            lost: false,
        }
    }

    pub(super) fn draw(&self, scale: f32) -> Div {
        let u = |n: f32| px(n * scale);
        let (paper, ink) = (self.color, ink(self.color));
        let dead = paper == DEAD;
        let ink = if dead { CREAM } else { ink };
        row()
            .size_full()
            .px(u(6.))
            .gap(u(7.))
            .rounded(u(CONTROL_RADIUS))
            .bg(rgb(paper))
            .shadow(vec![shadow(scale, 1., 1., 0x00000060)])
            .text_color(rgb(ink))
            .child(disc(self.icon.as_deref(), CREAM, DISC * scale))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(u(13.5))
                    .font_weight(FontWeight::BOLD)
                    .when(self.lost, |s| s.line_through())
                    .child(self.name.clone()),
            )
            .child(symbol("expanded.svg", u(9.), ink))
    }
}

impl Snapshot {
    fn sender(&self, channel: &str) -> Option<&Node> {
        self.broadcasts
            .get(channel)
            .and_then(|(id, _)| self.node(id))
            .or_else(|| self.graph.sender(&self.interfaces, channel))
    }

    pub(super) fn declared_channel(&self, name: &str) -> Option<Channel> {
        self.graph.channel(&self.interfaces, name)
    }

    fn backed(&self, channel: Channel) -> Channel {
        let spec = self.sender(&channel.name);
        let spec = spec.and_then(|sender| self.interfaces.get(&sender.id));
        channel.backed(spec.map(|spec| &**spec))
    }

    fn receivers(&self, name: &str) -> impl Iterator<Item = &Node> {
        self.graph.receivers(&self.interfaces, name)
    }

    fn channel(&self, name: &str) -> Option<Channel> {
        let heard = || Some(Channel::called(self.broadcasts.get_key_value(name)?.0));
        let channel = self.declared_channel(name).or_else(heard);
        channel.map(|channel| self.backed(channel))
    }

    pub(super) fn channels(&self) -> impl Iterator<Item = Channel> {
        let declared = self.graph.channels(&self.interfaces);
        let heard = self.broadcasts.keys();
        let heard = heard.filter(|name| self.declared_channel(name).is_none());
        let all = declared.chain(heard.map(|name| Channel::called(name)));
        all.map(|channel| self.backed(channel))
    }

    fn sent(&self, channel: &str) -> Option<&Endpoint> {
        self.routes.source(self.graph.feed(self.sender(channel)?)?)
    }

    fn carried(&self, channel: &str) -> Option<Shape> {
        let said = self.graph.stored(channel).and_then(|told| told.carries);
        if let Some(said) = said {
            return Some(said.shape());
        }
        let given = self.sent(channel).and_then(|from| self.given(from));
        let given = given.or_else(|| Some(&self.broadcasts.get(channel)?.1));
        given.cloned()
    }

    fn given(&self, from: &Endpoint) -> Option<&Shape> {
        self.interfaces.get(&from.node)?.outputs.get(&from.port)
    }
}

impl Editor {
    fn icon_of<'a>(&'a self, channel: &'a Channel) -> Option<&'a str> {
        if channel.icon.starts_with('<') {
            return Some(&channel.icon);
        }
        let snapshot = &self.worker.snapshot;
        let mut kinds = self.worker.library.values();
        let kind = if channel.icon.is_empty() {
            let sender = snapshot.sender(&channel.name)?;
            self.worker.library.get(&sender.kind)
        } else {
            kinds.find(|kind| kind.stem == channel.icon)
        };
        Some(&kind?.metadata.icon)
    }

    fn tone_of(&self, channel: &str) -> u32 {
        let shape = self.worker.snapshot.carried(channel);
        shape.as_ref().map_or(DEAD, tone)
    }

    fn sign_of(&self, channel: &Channel) -> Sign {
        Sign {
            name: channel.name.clone(),
            icon: self.icon_of(channel).map(str::to_owned),
            color: self.tone_of(&channel.name),
            lost: false,
        }
    }

    pub(super) fn sign(&self, id: &str, spec: &gemma::Interface) -> Option<Sign> {
        let (wave, sends) = spec.wave()?;
        let Some(name) = spec
            .config
            .get(wave)?
            .as_str()
            .and_then(Channel::from_address)
        else {
            return Some(Sign::choose());
        };
        let snapshot = &self.worker.snapshot;
        let name = name.as_ref();
        let channel = snapshot.channel(name);
        let gone = channel.is_none();
        let channel = channel.unwrap_or_else(|| Channel::called(name));
        let mut sign = self.sign_of(&channel);
        let sender = snapshot.sender(name);
        if gone || sends && sender.is_none_or(|sender| sender.id != id) {
            sign.lost = true;
            sign.color = DEAD;
        }
        Some(sign)
    }

    pub(super) fn choose_channel(
        &mut self,
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_channels(Some(target), window, cx);
    }

    pub(super) fn make_wireless(&mut self, wires: Vec<Connection>, view: gpui::Size<Pixels>) {
        let kind = |kind: Option<&str>| kind.map(str::to_owned);
        let kinds = kind(self.transmitter()).zip(kind(self.receiver()));
        let Some((first, (sender, receiver))) = wires.first().zip(kinds) else {
            return;
        };
        let canvas = self.worker.snapshot.routes.home(&first.from.node);
        let cards = self.others(canvas, |_| false);
        let mut taken: Vec<_> = cards.iter().map(Spot::room).collect();
        let mut place = |kind: &str, port: Berth| {
            let (_, footprint) = self.shape_of(kind, None);
            let half = port.way.ahead(footprint.size.center()).x.abs();
            let aim = port.out(f32::from(half) + ASIDE).at;
            let seen = Bounds::new(Pos::default(), view).contains(&self.camera.project(aim));
            let at = self.room_near(footprint, &taken, aim, seen.then_some(view));
            taken.push(footprint + at);
            at
        };
        let at = place(&sender, self.socket_seat(&first.from, false));
        let mut ends: Vec<(String, Pos)> = vec![];
        for Connection { to, .. } in &wires {
            if ends.iter().all(|(card, _)| *card != to.node) {
                let at = place(&receiver, self.socket_seat(to, true));
                ends.push((to.node.clone(), at));
            }
        }
        let air = Air {
            sender: (sender, at),
            receiver,
            ends,
            wires,
        };
        self.worker.queue(Edit::Radio(Radio::Air(Box::new(air))));
    }

    pub(super) fn visit(&mut self, id: &str, view: gpui::Size<Pixels>) {
        self.go_to(id, view);
        self.look_at(&HashSet::from([id.to_owned()]));
    }
}
