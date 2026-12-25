mod beams;
mod icons;
mod list;

use super::{
    art::Art,
    flower::HUB,
    instruments::{CONTROL_RADIUS, shadow},
    menu::{Choice, Whose},
    palette::{
        ASH, CARDBOARD, CORNER, CREAM, CREASE, FADED, GREEN, INK, LOW, MIST, ORANGE, PINK, PRESS,
        RED, ROYAL, SKY, SMALL_WORD, VIOLET, WORD, YELLOW, blend, ink,
    },
    *,
};
use crate::editor::{
    controls::Target,
    document::{Air, Radio},
    placement::Spot,
    worker::{Edit, Snapshot},
};
use gemma::{Channel, Connection, Node, ON_AIR, RECEIVES, Shape, TRANSMITS};
use gpui::RenderImage;
use std::{cell::RefCell, sync::Arc};

pub(super) use beams::{Beam, Beams};
pub(super) use icons::{Ask, Icons};
pub(super) use list::Channels;

const DEAD: u32 = 0x4a5058;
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

fn tone(shape: &Shape) -> u32 {
    match shape {
        Shape::Number => YELLOW,
        Shape::Boolean => GREEN,
        Shape::String => CREAM,
        Shape::Sound => SKY,
        Shape::Texture { .. } => RED,
        Shape::Mesh { .. } => VIOLET,
        Shape::Array { points: true, .. } => ROYAL,
        Shape::Array {
            name: Some(name), ..
        }
        | Shape::Record {
            name: Some(name), ..
        } => match name.as_str() {
            "color" => PINK,
            "path" | "drawing" => ROYAL,
            _ => ORANGE,
        },
        Shape::Array { items, .. } => tone(items),
        Shape::Optional { optional } => tone(optional),
        Shape::Union { union } => {
            let mut tones = union
                .iter()
                .filter(|shape| **shape != Shape::NULL)
                .map(tone);
            let first = tones.next().unwrap_or(ORANGE);
            if tones.all(|tone| tone == first) {
                first
            } else {
                ORANGE
            }
        }
        Shape::Literal { literal } => match literal {
            gemma::Literal::Number(_) => YELLOW,
            gemma::Literal::Boolean(_) => GREEN,
            gemma::Literal::String(_) => CREAM,
            gemma::Literal::Null => DEAD,
        },
        Shape::Any | Shape::One | Shape::Record { .. } | Shape::Tuple { .. } => ORANGE,
    }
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

#[derive(Clone)]
pub(super) struct Sign {
    name: String,
    icon: Option<String>,
    color: u32,
    lost: bool,
}

impl Sign {
    fn choose() -> Self {
        Self {
            name: "Choose channel".into(),
            icon: None,
            color: DEAD,
            lost: false,
        }
    }

    pub fn draw(&self, scale: f32) -> Div {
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

fn beside(node: &str) -> Endpoint {
    Endpoint {
        node: node.to_owned(),
        port: ON_AIR.to_owned(),
    }
}

impl Snapshot {
    fn sent(&self, channel: &str) -> Option<&Endpoint> {
        let end = beside(&self.graph.sender(channel)?.id);
        let mut wires = self.graph.connections.iter();
        let wire = wires.find(|wire| wire.to == end)?;
        self.routes.source(&wire.from)
    }

    fn given(&self, from: &Endpoint) -> Option<&Shape> {
        self.interfaces.get(&from.node)?.outputs.get(&from.port)
    }
}

impl Editor {
    fn icon_of(&self, channel: &Channel) -> Option<&str> {
        let snapshot = &self.worker.snapshot;
        let mut kinds = self.worker.library.values();
        let kind = if channel.icon.is_empty() {
            let from = snapshot.sent(&channel.id)?;
            self.worker.library.get(&snapshot.node(&from.node)?.kind)
        } else {
            kinds.find(|kind| kind.stem == channel.icon)
        };
        Some(&kind?.metadata.icon)
    }

    fn tone_of(&self, channel: &str) -> u32 {
        let snapshot = &self.worker.snapshot;
        let from = snapshot.sent(channel);
        from.and_then(|from| snapshot.given(from))
            .map_or(DEAD, tone)
    }

    fn sign_of(&self, channel: &Channel) -> Sign {
        Sign {
            name: channel.name.clone(),
            icon: self.icon_of(channel).map(str::to_owned),
            color: self.tone_of(&channel.id),
            lost: false,
        }
    }

    pub(super) fn sign(&self, id: &str, spec: &gemma::Interface) -> Option<Sign> {
        let keys = [TRANSMITS, RECEIVES].into_iter();
        let (key, tuned) = keys
            .filter_map(|key| Some((key, spec.config.get(key)?)))
            .next()?;
        if let Some(sign) = &self.stash.sign {
            return Some(sign.clone());
        }
        let graph = &self.worker.snapshot.graph;
        let Some(channel) = tuned.as_str().and_then(|channel| graph.channel(channel)) else {
            return Some(Sign::choose());
        };
        let mut sign = self.sign_of(channel);
        if key == TRANSMITS && channel.sender.as_deref() != Some(id) {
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
        self.open_channels(Some(target.node), self.pointer, window, cx);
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
        let mut place = |kind: &str, port: Option<Pos>, way: f32| {
            let (_, footprint) = self.shape_of(kind, None);
            let aside = way * (footprint.size.width / 2. + px(ASIDE));
            let aim = port.unwrap_or_default() + point(aside, px(0.));
            let seen = Bounds::new(Pos::default(), view).contains(&self.camera.project(aim));
            let at = self.room_near(footprint, &taken, aim, seen.then_some(view));
            taken.push(footprint + at);
            at
        };
        let at = place(&sender, self.outlet_point(&first.from), 1.);
        let mut ends: Vec<(String, Pos)> = vec![];
        for Connection { to, .. } in &wires {
            if ends.iter().all(|(card, _)| *card != to.node) {
                let at = place(&receiver, self.anchor_point(to, true), -1.);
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

    fn name_of(&self, id: &str) -> String {
        let snapshot = &self.worker.snapshot;
        let kind = snapshot
            .node(id)
            .and_then(|node| self.worker.library.get(&node.kind));
        let title = snapshot
            .interfaces
            .get(id)
            .and_then(|spec| spec.labels.title.clone());
        let name = title.or_else(|| Some(kind?.metadata.name.clone()));
        name.unwrap_or_default()
    }
}
