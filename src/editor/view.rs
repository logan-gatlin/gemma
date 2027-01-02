mod art;
mod authoring;
mod backdrop;
mod bar;
mod cables;
mod calm;
mod cards;
mod chat;
mod clips;
pub(super) mod colors;
mod comparison;
mod controls;
mod costs;
mod device;
mod diagnostics;
mod dials;
pub(super) mod ear;
mod envelope;
pub(super) mod files;
mod find;
mod flower;
pub(super) mod frame;
mod glimpse;
mod group;
mod hand;
mod hands;
mod haul;
mod inspection;
mod instruments;
mod kit;
mod lettering;
mod library;
mod loads;
pub(super) mod look;
mod machines;
mod marks;
mod menu;
mod nine;
mod note;
pub(super) mod offer;
mod origin;
mod palette;
pub(super) mod paper;
pub(super) mod passage;
pub(super) mod peek;
pub(super) mod pictures;
mod plant;
mod player;
pub(in crate::editor) mod plot;
mod popup;
mod print;
mod radio;
mod remark;
mod shift;
mod sights;
pub(super) mod sketch;
mod start;
mod stash;
mod strip;
mod surface;
mod targets;
mod told;
mod tone;
mod wall;
mod writing;
use super::{
    controls::{Input, Target},
    display::single_line,
    finger::touchable,
    typing::Typing,
    wires::{Flow, Light, Look},
    *,
};
use crate::{
    export, fonts,
    settings::{self, Tooltips},
};
pub(super) use authoring::{Authoring, Leaf};
pub(super) use backdrop::Cable;
use cables::{Face, Jack, Ports, Ring};
use calm::Strung;
use cards::Wire;
pub(super) use cards::{Canvas, Change};
pub(super) use chat::Chat;
pub(super) use dials::{Dials, Heeded};
pub(super) use envelope::Envelope;
pub(super) use files::{Browser, Command, FileBar, Gallery, Laid, Sought, Stakes};
use gemma::Place;
pub(super) use glimpse::Faces;
use gpui::{
    AnyElement, CursorStyle, FontWeight, KeyDownEvent, KeyUpEvent, ModifiersChangedEvent,
    MouseButton, ScrollEvent, canvas, fill, linear_color_stop, linear_gradient, prelude::*, rgb,
    rgba,
};
use group::scaled;
pub(super) use group::{ADD_INPUT, ADD_OUTPUT, clear_area};
pub(super) use hand::{Aimed, Asks, Effect, Petal, beyond};
pub(super) use hands::Hands;
pub(super) use haul::{Found, Haul, listed};
pub(super) use inspection::Inspection;
use kit::*;
pub(super) use library::{Showroom, facts};
pub(super) use marks::Pen;
pub(super) use menu::Tab as AskedTab;
pub(super) use nine::Flowers;
pub(super) use passage::Passage;
pub(super) use player::Player;
pub(super) use popup::Popup;
use print::{
    Div, Part, div, drawing, fitted, free, image, printing, scene, stepped, symbol, words,
};
pub(super) use radio::Sign;
pub(super) use remark::Remark;
pub(super) use stash::Stash;
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};
pub(super) use strip::Strip;
pub use told::Told;
pub(super) use writing::AskWriting;

fn written(part: Div, scale: f32) -> Div {
    part.text_size(px(13. * scale))
        .text_color(rgb(instruments::INK))
}

fn in_hand(card: Div) -> Div {
    let cover = div().absolute().inset_0();
    card.child(
        cover
            .block_mouse_except_scroll()
            .cursor(CursorStyle::ClosedHand),
    )
}

pub(super) struct Passages {
    library: Passage,
    player: Passage,
    popup: Passage,
    file: Passage,
    issue: Passage,
    loads: Passage,
    trouble: Passage,
    remark: Passage,
    draft: Passage,
}

impl Default for Passages {
    fn default() -> Self {
        Self {
            library: Passage::covers(),
            player: Passage::slips(),
            popup: Passage::slips(),
            file: Passage::slips(),
            issue: Passage::slips(),
            loads: Passage::slips(),
            trouble: Passage::slips(),
            remark: Passage::slips(),
            draft: Passage::covers(),
        }
    }
}

pub(super) type Gap = Rc<Cell<Bounds<Pixels>>>;

#[derive(Clone, Copy)]
enum Rim {
    Chosen,
    Of(gpui::Hsla),
}

fn outlines(
    scale: f32,
    corner: f32,
    rims: [Option<Rim>; 2],
) -> impl Iterator<Item = Part<gpui::Canvas<()>>> {
    const ROOM: f32 = 32.;
    let rims = rims.into_iter().flatten().enumerate();
    rims.map(move |(place, rim)| {
        let line = fitted(scale, move |bounds, scale| {
            let far = paper::far(scale);
            let mix = |near: f32, there: f32| near * scale + (there - near * scale) * far;
            let (wide, overlap) = (mix(2.5, 3.), mix(1., -1.));
            let inset = overlap - wide * (place + 1) as f32;
            let color = match rim {
                Rim::Chosen => paper::chosen(scale),
                Rim::Of(color) => color,
            };
            fill(bounds.dilate(px(-ROOM * scale - inset)), color.opacity(0.))
                .corner_radii(px(corner * scale - inset))
                .border_widths(px(wide))
                .border_color(color)
        });
        line.absolute().inset(px(-ROOM * scale))
    })
}

#[derive(Clone, Copy)]
pub(super) struct Pick<'a> {
    runs: &'a cards::Runs,
    run: usize,
    seen: &'a Cell<usize>,
}

impl Pick<'_> {
    fn takes(self) -> bool {
        self.runs.of(self.seen.replace(self.seen.get() + 1)) == self.run
    }
}

#[derive(Clone, Copy)]
enum Cut<'a> {
    Whole,
    Case,
    Face(Pick<'a>),
}

#[derive(Clone, Copy)]
enum Guise {
    Live,
    Case,
    Preview,
    Stocked,
}

impl Editor {
    fn card(&self, id: &str, cut: Cut<'_>, cx: &mut Context<Self>) -> Div {
        let data = self.card_data(id);
        match (self.place_of(id).expect("a card of the graph"), cut) {
            (Place::Node(node), Cut::Whole) => self.render_card(data, &node.kind, Guise::Live, cx),
            (Place::Node(node), Cut::Case) => self.render_card(data, &node.kind, Guise::Case, cx),
            (Place::Node(_), Cut::Face(pick)) => {
                let pick = Some(pick);
                self.face(CardData { pick, ..data }, cx)
            }
            (Place::Group(_), Cut::Face(pick)) => self.door_lines(
                CardData {
                    pick: Some(pick),
                    ..data
                },
                cx,
            ),
            (_, Cut::Face(_)) => div(),
            (Place::Group(group), Cut::Case) => self.group_card(data, group, cx),
            (Place::Group(group), Cut::Whole) => {
                let lines = self.door_lines(data, cx);
                self.group_card(data, group, cx).child(lines)
            }
            (Place::Inlet(_) | Place::Outlet(_), _) => self.end_card(data, cx),
        }
    }

    fn face(&self, data: CardData<'_>, cx: &mut Context<Self>) -> Div {
        written(self.body(data, cx), data.scale)
    }

    fn name(&self, data: CardData<'_>, kind: &str, cx: &mut Context<Self>) -> Div {
        let scale = data.scale;
        let unit = |n| px(n * scale);
        let definition = &self.worker.library[kind];
        let name = data.layout.title.as_str();
        let title = data.layout.short_title.as_deref();
        let line = |text: &str| match data.layout.own {
            true => div().truncate().child(single_line(text).into_owned()),
            false => instruments::title(text, scale),
        };
        if data.still {
            return line(title.unwrap_or(name));
        }
        let input = Input::Name(Target::new(data.id, ""));
        if let Some(field) = self.name_field(&input, 16., scale, cx) {
            return match data.layout.own {
                true => field.w_full().h(unit(23.)),
                false => field.flex_1().h(unit(23.)),
            };
        }
        let node = Some(&definition.metadata.name).filter(|node| *node != name);
        let hint = match (title, node) {
            (Some(_), Some(node)) => Some(format!("{name}, {node}")),
            (Some(_), None) => Some(name.to_owned()),
            (None, node) => node.cloned(),
        };
        let hint = hint.and_then(|hint| self.hint(data.id, &hint));
        let title = self.film_waits(data.id).or(title).unwrap_or(name);
        Self::renames(line(title).relative().children(hint), data.id, cx)
    }

    fn renames(title: Div, card: &str, cx: &mut Context<Self>) -> Div {
        let card = card.to_owned();
        let press =
            move |this: &mut Self, e: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>| {
                let plain = !e.modifiers.modified() && this.wire_source.is_none();
                if e.click_count == 2 && plain {
                    cx.stop_propagation();
                    this.select_card(&card, false);
                    this.begin_rename(&card);
                    cx.notify();
                }
            };
        title.on_mouse_down(MouseButton::Left, cx.listener(press))
    }

    fn state(
        &self,
        data: CardData<'_>,
        kind: &str,
        idle: impl FnOnce(&mut Context<Self>) -> Vec<AnyElement>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut state = Vec::new();
        let mut issues = vec![];
        if !data.still {
            let film = self.film_lamp(data.id, cx);
            state.extend(film.map(IntoElement::into_any_element));
            issues = self.issues(data.id, &self.worker.library[kind]);
        }
        if !issues.is_empty() {
            let button = self.issue_button(data.id, &issues, cx);
            let wide = px(2. * PORT_RADIUS * data.scale);
            state.push(button.min_w(wide).justify_center().into_any_element());
        } else if data.still || !self.films(data.id) {
            match data.display.is_some_and(|display| display.busy) {
                true => state.push(instruments::busy_lamp(data.scale).into_any_element()),
                false => state.extend(idle(cx)),
            }
        }
        state
    }

    fn render_card(
        &self,
        data: CardData<'_>,
        kind: &str,
        guise: Guise,
        cx: &mut Context<Self>,
    ) -> Div {
        let preview = !matches!(guise, Guise::Live | Guise::Case);
        let id = data.id;
        let data = CardData {
            still: preview,
            kind: Some(kind),
            ..data
        };
        let spec = data.spec;
        let scale = self.camera.scale();
        let chosen = match guise {
            Guise::Live | Guise::Case => self.chosen(data),
            Guise::Preview => true,
            Guise::Stocked => false,
        };
        let issues = if preview {
            vec![]
        } else {
            self.issues(id, &self.worker.library[kind])
        };
        let shell = self.shell(data.layout, cx);
        let shell = if data.layout.own {
            shell.children(self.plate(data, cx))
        } else {
            let icon = image(&self.worker.library[kind].icon).size(px(16. * scale));
            let grip = |_: &mut Context<Self>| vec![instruments::grip(scale).into_any_element()];
            let header = instruments::header(icon, self.name(data, kind, cx), data.layout, scale)
                .children(self.state(data, kind, grip, cx));
            shell.child(self.rails(data.layout)).child(header)
        };
        let mut card = shell
            .children(clips::pockets(data))
            .when(!matches!(guise, Guise::Case), |s| {
                let face = self.face(data, cx);
                s.child(face.id(gpui::SharedString::from(if preview {
                    format!("preview:{kind}")
                } else {
                    format!("card:{id}")
                })))
            })
            .children(outlines(
                scale,
                data.layout.corner,
                [
                    self.hauls_to(id)
                        .then_some(Rim::Chosen)
                        .or_else(|| self.trouble(id, &issues).map(Rim::Of))
                        .or_else(|| Some(Rim::Of(rgb(self.canvas.beams.lights(id)?).into()))),
                    chosen.then_some(Rim::Chosen),
                ],
            ))
            .when(!data.layout.own, |s| {
                s.children(self.port_labels(data, false, cx))
            });
        let ports = &data.layout.ports;
        let spares = (0..spec.groups.len()).map(|i| spec.inputs.len() + i);
        for slot in spares.filter(|slot| self.visit.is_none() && ports.on_rail(true, *slot)) {
            card = card.child(self.spare_row(data, true, slot));
        }
        if preview {
            card = self.with_jacks(card, data);
        }
        card.when(matches!(guise, Guise::Preview), in_hand)
    }

    fn with_jacks(&self, card: Div, data: CardData<'_>) -> Div {
        let jacks = self.sockets(data, None).into_iter();
        let jacks = jacks.chain(self.spares(data, None));
        card.children(jacks.map(|jack| jack.draw(self.camera.scale())))
    }

    fn stocked(&self, id: &str, cut: Cut<'_>, cx: &mut Context<Self>) -> Option<Div> {
        let data = self.card_data(id);
        let guise = match cut {
            Cut::Whole => Guise::Stocked,
            _ => Guise::Case,
        };
        match self.place_of(id)? {
            Place::Node(node) => Some(self.render_card(data, &node.kind, guise, cx)),
            Place::Group(group) => {
                let lines = self.door_lines(data, cx);
                let card = self.group_card(data, group, cx).child(lines);
                Some(self.with_jacks(card, data))
            }
            _ => None,
        }
    }

    fn held_card(
        &mut self,
        kind: &str,
        saved: Option<&Saved>,
        alone: bool,
        guise: Guise,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let Some(saved) = saved else {
            let data = self.library_card(kind)?;
            return Some(self.render_card(data, kind, guise, cx));
        };
        let sign = self.channel_sign(saved);
        self.among(saved, alone, |editor, id| {
            let data = CardData {
                sign: sign.as_ref(),
                ..editor.card_data(id)
            };
            let group = match editor.place_of(id)? {
                Place::Node(node) => {
                    return Some(editor.render_card(data, &node.kind, guise, cx));
                }
                Place::Group(group) => group,
                _ => return None,
            };
            let data = CardData {
                still: true,
                ..data
            };
            let lines = editor.door_lines(data, cx);
            let card = editor.group_card(data, group, cx).child(lines);
            Some(in_hand(editor.with_jacks(card, data)))
        })
    }

    fn ghosts(&mut self, cx: &mut Context<Self>) -> Vec<Div> {
        let adds = self.worker.pending_adds(self.open_group());
        let adds = adds.filter(|(kind, _, at)| !self.shows_pending(kind, *at));
        let adds = adds.map(|(kind, saved, at)| (kind.to_owned(), saved.cloned(), at));
        let adds: Vec<_> = adds.collect();
        let mut ghosts = vec![];
        for (kind, saved, at) in adds {
            let saved = saved.as_deref();
            let Some(layout) = self.held_layout(&kind, saved, false) else {
                continue;
            };
            let bounds = self.bounds_at(layout, at);
            let card = self.held_card(&kind, saved, false, Guise::Preview, cx);
            ghosts.extend(card.map(|card| cards::freely(card, bounds)));
        }
        ghosts
    }

    fn films(&self, id: &str) -> bool {
        self.film_share(id).is_some() || self.made_by(id).is_some()
    }

    fn film_lamp(&self, id: &str, cx: &mut Context<Self>) -> Option<Div> {
        if let Some((share, waits)) = self.film_share(id) {
            return Some(self.film_ring(id, share, waits, cx));
        }
        let file = self.made_by(id)?.to_owned();
        let hint = self.hover_tip(format!("made:{}", self.spot(id)), &export::name(&file));
        let show = move |_: &MouseDownEvent, _: &mut Window, cx: &mut gpui::App| {
            cx.stop_propagation();
            cx.reveal_path(&file);
        };
        let tick = instruments::tick(true, self.camera.scale()).relative();
        let tick = tick.cursor_pointer().children(hint);
        Some(tick.on_mouse_down(MouseButton::Left, show))
    }

    fn film_ring(&self, id: &str, share: f32, waits: bool, cx: &mut Context<Self>) -> Div {
        let stop = cx.listener(|this, _: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            this.stop_export(true, cx);
        });
        let hint = if waits {
            "Waits for free graphics memory. Click to stop the film"
        } else {
            "Stop the film"
        };
        instruments::ring(share, waits, self.camera.scale())
            .relative()
            .cursor_pointer()
            .children(self.hover_tip(format!("film:{}", self.spot(id)), hint))
            .on_mouse_down(MouseButton::Left, stop)
    }

    fn shell(&self, layout: &CardLayout, cx: &mut Context<Self>) -> Div {
        let scale = self.camera.scale();
        let case = if layout.own {
            column()
        } else {
            instruments::chassis(scale)
        };
        self.grabbable(case, cx)
    }

    fn grabbable(&self, case: Div, cx: &mut Context<Self>) -> Div {
        written(Self::part_of_canvas(case, cx), self.camera.scale())
            .cursor(CursorStyle::OpenHand)
            .capture_any_mouse_down(cx.listener(|this, e: &MouseDownEvent, window, cx| {
                if this.press_slot(e, cx) {
                    return;
                }
                let on_port = || {
                    matches!(
                        this.target_at(e.position, Some(e.button)),
                        Some((_, Some(_)))
                    )
                };
                match e.button {
                    MouseButton::Left if this.wire_source.is_some() || on_port() => {
                        this.start(e, window, cx);
                        cx.stop_propagation();
                    }
                    MouseButton::Right if on_port() => {
                        this.right_click(e, window, cx);
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            }))
    }

    fn rails(&self, layout: &CardLayout) -> impl IntoElement + use<> {
        instruments::grooves(
            self.camera.scale(),
            PORT_INSET,
            [true, false].map(|input| layout.rail(input)),
        )
    }

    fn part_of_canvas(element: Div, cx: &mut Context<Self>) -> Div {
        element
            .block_mouse_except_scroll()
            .on_mouse_down(MouseButton::Left, cx.listener(Self::start))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::start))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::right_click))
            .on_mouse_move(cx.listener(Self::hover))
    }

    fn hint(&self, id: &str, name: &str) -> Option<impl IntoElement + use<>> {
        self.hover_tip(format!("title:{}", self.spot(id)), name)
    }

    fn hover_tip(&self, id: String, text: &str) -> Option<impl IntoElement + use<>> {
        (self.popup.is_none() && self.drag.is_none() && self.wire_source.is_none())
            .then(|| tipped(div().absolute().inset_0(), id, text))
    }

    fn spot(&self, id: &str) -> String {
        let at = self.seen_at(id).map(|at| self.camera.project(at));
        format!("{id}:{at:?}:{}", self.camera.log_zoom)
    }

    fn hovers(&self, id: &str, name: &str, input: bool) -> bool {
        self.hovered_port.as_ref().is_some_and(|port| {
            port.input == input && port.endpoint.node == id && port.endpoint.port == name
        })
    }

    fn jacks(&self, id: &str, held: &Ports) -> Vec<Jack> {
        let data = self.card_data(id);
        let mut jacks = self.sockets(data, Some(held));
        if self.visit.is_some() {
            return jacks;
        }
        match self.place_of(id) {
            Some(Place::Node(_)) => jacks.extend(self.spares(data, Some(held))),
            Some(Place::Inlet(_)) => {
                let slot = data.spec.outputs.len();
                jacks.extend(self.spare(data, (false, NEW_PORT), slot, Some(held)));
            }
            Some(Place::Outlet(_)) => {
                let slot = data.spec.inputs.len();
                jacks.extend(self.spare(data, (true, NEW_PORT), slot, Some(held)));
            }
            _ => {}
        }
        jacks
    }

    fn sockets(&self, data: CardData<'_>, held: Option<&Ports>) -> Vec<Jack> {
        let mut jacks = Vec::new();
        for (input, ports) in [(true, &data.spec.inputs), (false, &data.spec.outputs)] {
            for (i, name) in ports.keys().enumerate() {
                let Some(seat) = data.layout.ports.seat(input, i) else {
                    continue;
                };
                let mount = held
                    .and_then(|held| held.get(input, name))
                    .unwrap_or_else(|| cable::Port::new(input, false).into());
                let lit = held.is_some() && self.hovers(data.id, name, input);
                let marked = |s: &Socket| s.matches(data.id, name, input);
                let plugs = if held.is_some() || data.marked.is_some() {
                    self.controls.plugs.as_slice()
                } else {
                    &[]
                };
                let closed = mount.open()
                    && (data.spec.covers(input, name)
                        || Socket::closed(plugs, data.id, name, input)
                            && !self.opens(data.id, name, input));
                let end = data
                    .kind
                    .is_none()
                    .then(|| self.place_of(data.id))
                    .flatten();
                let ring = if closed {
                    Ring::add(lit)
                } else if let Some(Place::Inlet(group)) = end {
                    Ring::input(self.worker.snapshot.interfaces[&group.id].role(name), lit)
                } else if matches!(end, Some(Place::Outlet(_))) {
                    Ring::output(lit)
                } else if input {
                    Ring::input(data.role(name), lit)
                } else {
                    Ring::output(lit)
                };
                let shut = if held.is_some() {
                    self.cables.shut(marked)
                } else {
                    0.
                };
                jacks.push(Jack {
                    dim: data.layout.ports.dim(input, name),
                    mount,
                    seat,
                    ring: ring.shuttered(shut),
                    face: if matches!(
                        end,
                        Some(Place::Group(_) | Place::Inlet(_) | Place::Outlet(_))
                    ) {
                        Face::Tag {
                            inside: !matches!(end, Some(Place::Group(_))),
                            spare: false,
                            closed,
                        }
                    } else if closed {
                        Face::Cap(self.worker.snapshot.port_cap.clone())
                    } else {
                        Face::Port
                    },
                });
            }
        }
        jacks
    }

    fn opens(&self, id: &str, name: &str, input: bool) -> bool {
        let mut coming = self.worker.pending_connections();
        coming.any(|(from, to)| from.from_input() != input && to.node == id && to.port == name)
            || self
                .target_port()
                .is_some_and(|port| port.matches(id, name, input) && !self.cables.bars(&port))
    }

    fn spares(&self, data: CardData<'_>, held: Option<&Ports>) -> impl Iterator<Item = Jack> {
        let names = data.spec.groups.keys().enumerate();
        let slot = data.spec.inputs.len();
        names.filter_map(move |(i, name)| self.spare(data, (true, name), slot + i, held))
    }

    fn spare(
        &self,
        data: CardData<'_>,
        (input, name): (bool, &str),
        slot: usize,
        held: Option<&Ports>,
    ) -> Option<Jack> {
        let seat = data.layout.ports.seat(input, slot)?;
        let mount = held.and_then(|held| held.get(input, name));
        let hovered = held.is_some() && self.hovers(data.id, name, input);
        let shut = held.map_or(0., |_| {
            self.cables.shut(|s| s.matches(data.id, name, input))
        });
        let tint = if hovered || self.offers(input) {
            instruments::NEAR
        } else {
            instruments::IDLE
        };
        Some(Jack {
            dim: 0.,
            face: if name == NEW_PORT {
                Face::Tag {
                    inside: true,
                    spare: true,
                    closed: false,
                }
            } else {
                Face::Spare(mount.is_none().then_some(tint))
            },
            mount: mount.unwrap_or_else(|| cable::Port::Open.into()),
            seat,
            ring: Ring::add(hovered).shuttered(shut),
        })
    }

    fn offers(&self, input: bool) -> bool {
        let wire = self.wire_source.as_ref();
        wire.is_some_and(|wire| wire.from_input() != input)
    }

    fn beckons(&self, id: &str) -> bool {
        let spec = &self.worker.snapshot.interfaces[id];
        let spare = |legend: &layout::Legend| {
            let ports = if legend.input {
                &spec.inputs
            } else {
                &spec.outputs
            };
            legend.index >= ports.len() && self.offers(legend.input)
        };
        self.wire_source.is_some() && self.layouts[id].legends.iter().any(spare)
    }

    fn spare_row(&self, data: CardData<'_>, input: bool, slot: usize) -> Div {
        let layout = &data.layout.ports;
        let jack = layout.offset(input, slot);
        let bounds = Bounds::from_corners(
            jack - pos(PORT_RADIUS, PORT_RADIUS),
            jack + pos(PORT_RADIUS, layout.foot(input, slot)),
        );
        cards::place(div(), scaled(bounds, self.camera.scale()))
            .cursor_pointer()
            .when(self.offers(input), |s| s.cursor(CursorStyle::Crosshair))
    }

    fn labelled<'a>(&self, spec: &'a gemma::Interface, legend: &layout::Legend) -> (&'a str, bool) {
        let ports = if legend.input {
            &spec.inputs
        } else {
            &spec.outputs
        };
        if let Some((name, _)) = ports.get_index(legend.index) {
            return (name, true);
        }
        let more = spec.groups.get_index(legend.index - ports.len());
        let more = more.filter(|_| legend.input);
        (more.map_or(NEW_PORT, |(name, _)| name), false)
    }

    fn points_at(&self, data: CardData<'_>, legend: &layout::Legend) -> bool {
        let (port, there) = self.labelled(data.spec, legend);
        !data.still
            && (self.hovers(data.id, port, legend.input) || !there && self.offers(legend.input))
    }

    fn dims(&self, label: Div, live: bool, dim: f32) -> Div {
        let fade = 1. - 0.52 * dim;
        let opacity = layout::PRINT.opacity(self.camera.scale());
        if live && print::printing() {
            label.legend().opacity(fade)
        } else {
            label.opacity(opacity * fade)
        }
    }

    fn wording(&self, data: CardData<'_>, legend: &layout::Legend, label: Div) -> Div {
        let scale = self.camera.scale();
        let print = &layout::PRINT;
        let live = !data.still;
        let (port, _) = self.labelled(data.spec, legend);
        let ink = if self.points_at(data, legend) {
            print.lit
        } else {
            print.ink
        };
        let line = |text: String| div().whitespace_nowrap().child(text);
        let lists = live.then_some(&self.worker.snapshot.lists);
        let count = lists.and_then(|lists| lists.length(data.id, legend.input, port, data.display));
        let tally = count.map(|count| {
            let list = symbol("list.svg", px(print.sign() * scale), ink);
            let brief = count.is_none_or(|count| count < 100);
            let number = count.map(|count| line(words::short(count)));
            let side = px((print.room * 0.5 + PORT_RADIUS - 3.) * scale);
            let above = -px(2. * PORT_RADIUS + 4.) * scale;
            row()
                .absolute()
                .top(above)
                .text_size(px(print.tally * scale))
                .map(|s| {
                    if legend.input {
                        s.left(side)
                    } else {
                        s.right(side)
                    }
                })
                .gap_x(px(layout::SIGN_GAP * scale))
                .children(brief.then_some(list))
                .children(number)
        });
        self.dims(label, live, data.layout.ports.dim(legend.input, port))
            .flex()
            .flex_col()
            .items_center()
            .relative()
            .children(legend.lines.iter().cloned().map(line))
            .children(tally)
            .when(legend.clipped && live, |s| {
                let id = format!("legend:{}:{}:{port}", self.spot(data.id), legend.input);
                s.children(self.hover_tip(id, data.spec.label(legend.input, port)))
            })
    }

    fn port_labels(&self, data: CardData<'_>, editable: bool, cx: &mut Context<Self>) -> Vec<Div> {
        let scale = self.camera.scale();
        let print = &layout::PRINT;
        if print.opacity(scale) == 0. && (data.still || !print::printing()) {
            return vec![];
        }
        let quiet = self.drag.is_none() && self.wire_source.is_none();
        let label = |legend: &layout::Legend| {
            let (port, there) = self.labelled(data.spec, legend);
            let bounds = data.layout.legend_bounds(legend);
            if there
                && editable
                && let target = Input::Name(Target::new(data.id, port))
                && let Some(field) = self.name_field(&target, print.size, scale, cx)
            {
                let width = px(190.);
                let left = if legend.input {
                    bounds.right() - width
                } else {
                    bounds.left()
                };
                let height = px(print.line + 2. * layout::TIGHT_GAP);
                let bounds = Bounds::new(
                    point(left, bounds.top() - px(layout::TIGHT_GAP)),
                    size(width, height),
                );
                return cards::place(div(), scaled(bounds, scale)).child(field.size_full());
            }
            let ink = if matches!(
                self.place_of(data.id),
                Some(Place::Group(_) | Place::Inlet(_) | Place::Outlet(_))
            ) {
                palette::INK
            } else if self.points_at(data, legend) {
                print.lit
            } else {
                print.ink
            };
            let label = div()
                .text_size(px(print.size * scale))
                .line_height(px(print.line * scale))
                .font_weight(FontWeight(print.weight))
                .text_color(rgb(ink));
            let label = self
                .wording(data, legend, label)
                .when(there && editable && quiet, |s| {
                    let port = Endpoint {
                        node: data.id.to_owned(),
                        port: port.to_owned(),
                    };
                    s.cursor(CursorStyle::IBeam).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.begin_port_name(&port);
                            cx.notify();
                        }),
                    )
                });
            cards::place(label, scaled(bounds, scale))
        };
        data.layout.legends.iter().map(label).collect()
    }

    fn closed(&self, id: &str, spec: &gemma::Interface, name: &str, input: bool) -> bool {
        let wired = || {
            self.worker.snapshot.graph.connections.iter().any(|wire| {
                let end = if input { &wire.to } else { &wire.from };
                end.node == id && end.port == name
            })
        };
        (spec.covers(input, name)
            || Socket::closed(&self.controls.plugs, id, name, input)
                && !self.opens(id, name, input))
            && !wired()
    }

    fn plate(&self, data: CardData<'_>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let display = data.display?;
        let root = &display.card.as_ref()?.root;
        let path = format!("{}.0", self.spot(data.id));
        let tree = surface::Tree {
            base: path.len(),
            ..self.tree(data, display)
        };
        Some(tree.root(root, &path, cx).into_any_element())
    }

    fn port_description(&self, socket: &Socket) -> Option<Div> {
        if self.plugged.as_ref() == Some(socket) {
            return None;
        }
        let port = &socket.endpoint;
        let interface = self.worker.snapshot.interfaces.get(&port.node)?;
        let side = if socket.input {
            &interface.inputs
        } else {
            &interface.outputs
        };
        let shape = side.get(&port.port)?;
        let snapshot = &self.worker.snapshot;
        let end = socket.input.then_some(port);
        let misfit = end.and_then(|end| snapshot.misfit(end));
        let open = !socket.input && snapshot.routes.source(port).is_none();
        let click = self.port_click(socket);
        let name = interface.name(socket.input, &port.port);
        let words = interface.words(socket.input, &port.port).map(str::to_owned);
        let kind = if open {
            Some("Nothing connected".into())
        } else {
            words::kind_of(&name, shape)
        };
        let fits = misfit.is_none();
        let required = || self.card_data(&port.node).role(&port.port) == gemma::Role::Required;
        let state = if self.unused(socket) {
            Some(aside("not in use"))
        } else if socket.input
            && fits
            && !socket.wired(snapshot)
            && !self.is_end(&port.node)
            && !self.shut(socket)
            && required()
        {
            let sign = dot(palette::ORANGE).size(px(7.));
            Some(row().gap(px(5.)).child(sign).child("needed"))
        } else {
            None
        };
        let head = row()
            .flex_wrap()
            .gap_x(px(8.))
            .child(bold(name, palette::WORD))
            .children(kind.filter(|_| fits).map(|kind| aside(kind).min_w_0()))
            .children(state);
        let does = click.map(|(does, _)| format!("Right-click to {does}"));
        Some(
            tip()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(head)
                .children(words.filter(|_| fits))
                .children(misfit.map(complaint))
                .children(does.map(|does| aside(does).text_size(px(palette::SMALL_WORD)))),
        )
    }

    fn port_tooltip(&self, view: gpui::Size<Pixels>) -> Option<impl IntoElement> {
        if let Some(clip) = &self.clamps.hot {
            let snapshot = &self.worker.snapshot;
            let (host, field, _) = snapshot.graph.mounted(&clip.child)?;
            let slot = snapshot.interfaces.get(host)?.slots.get(field)?;
            let body = if let Some(why) = slot.errors.get(&clip.child) {
                tip().child(complaint(why))
            } else {
                let item = slot.items.iter().find(|item| item.node == clip.child)?;
                let binding = if clip.input {
                    &item.inputs
                } else {
                    &item.outputs
                };
                let port = binding.get(&clip.name)?;
                let spec = snapshot.interfaces.get(&clip.child)?;
                let i = row_of(spec, port, clip.input)?;
                if !self.shown(&clip.child)?.ports.is_left_out(clip.input, i) {
                    return None;
                }
                tip().child(spec.name(clip.input, port))
            };
            return Some(
                gpui::anchored()
                    .position(self.pointer + pos(10., 12.))
                    .anchor(gpui::Anchor::TopLeft)
                    .snap_to_window_with_margin(px(8.))
                    .child(body.max_w(px(320.))),
            );
        }
        let (socket, body) = if let Some((end, why, _)) =
            self.cables.refusal().filter(|_| self.wire_source.is_some())
        {
            (end, tip().child(why.to_owned()))
        } else {
            let socket = self.hovered_port.as_ref()?;
            (socket, self.port_description(socket)?)
        };
        let seat = self.port_seat(&socket.endpoint, socket.input)?;
        let Berth { at: point, way, .. } = seat.project(self.camera);
        let scale = self.camera.scale();
        let leftward = way == Way::Left;
        let above = match way {
            Way::Up => false,
            Way::Down => true,
            _ => point.y > px(48. + PORT_RADIUS * scale),
        };
        let outward = if matches!(way, Way::Left | Way::Right) {
            PORT_INSET
        } else {
            0.
        };
        let x = px(6. + outward * scale);
        let y = px(5. + PORT_RADIUS * scale);
        let corner = match (leftward, above) {
            (true, true) => gpui::Anchor::BottomRight,
            (true, false) => gpui::Anchor::TopRight,
            (false, true) => gpui::Anchor::BottomLeft,
            (false, false) => gpui::Anchor::TopLeft,
        };
        Some(
            gpui::anchored()
                .position(
                    point + gpui::point(if leftward { -x } else { x }, if above { -y } else { y }),
                )
                .anchor(corner)
                .snap_to_window_with_margin(px(8.))
                .child(body.max_w(px(320.).min(view.width - px(16.)))),
        )
    }

    fn wire_tooltip(&self, wire: &Connection, view: gpui::Size<Pixels>) -> impl IntoElement {
        let output = &wire.from;
        let interface = &self.worker.snapshot.interfaces[&output.node];
        let shape = &interface.outputs[&output.port];
        let name = interface.name(false, &output.port);
        let kind = words::kind_of(&name, shape);
        let traced = self.worker.snapshot.traced(wire);
        let sample = self.worker.previews.sample.as_ref();
        let sample = sample.filter(|(sampled, _)| Some(sampled) == traced.as_ref());
        let sample = match traced {
            Some(_) => sample.map_or("…", |(_, value)| value.as_str()),
            None => "Nothing connected",
        };
        let misfit = self.worker.snapshot.misfit(&wire.to);
        let above = self.pointer.y > px(100.);
        gpui::anchored()
            .position(self.pointer + pos(14., if above { -14. } else { 18. }))
            .anchor(if above {
                gpui::Anchor::BottomLeft
            } else {
                gpui::Anchor::TopLeft
            })
            .snap_to_window_with_margin(px(8.))
            .child(
                tip()
                    .max_w(px(420.).min(view.width - px(16.)))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(bold(name, palette::WORD).truncate())
                            .children(kind.map(|kind| aside(kind).truncate())),
                    )
                    .children(match misfit {
                        Some(why) => Some(complaint(why)),
                        None => (!sample.is_empty()).then(|| {
                            div()
                                .text_size(px(14.))
                                .truncate()
                                .child(sample.to_string())
                        }),
                    }),
            )
    }

    fn lights(&self, lights: Vec<Light>, window: &Window, cx: &Context<Self>) -> impl IntoElement {
        let editor = cx.weak_entity();
        let pressed = editor.clone();
        let left = editor.clone();
        let covered = self.inspection.is_some();
        let ears = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                window.paint_floor();
                if covered {
                    return;
                }
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if phase.capture() {
                        let _ = editor.update(cx, |this, cx| {
                            if this.visit.is_some() && e.pressed_button.is_none() {
                                this.drag = None;
                            } else if !this.hidden {
                                this.motion(e, window, cx);
                            }
                        });
                    }
                });
                window.on_mouse_event(move |_: &gpui::MouseExitEvent, phase, _, cx| {
                    if phase.capture() {
                        let _ = left.update(cx, |this, cx| this.pointer_left(cx));
                    }
                });
                window.on_mouse_event(move |e: &MouseDownEvent, phase, _, cx| {
                    if phase.capture() {
                        let _ = pressed.update(cx, |this, cx| {
                            if this.hidden || this.visit.is_some() {
                                return;
                            }
                            this.act_at(e.position);
                            this.press_on(e);
                            this.begin_step();
                            this.dismiss_remark(cx);
                        });
                    }
                });
            },
        );
        self.shine(lights, window)
            .child(ears.absolute().size_full())
    }

    fn shine(&self, lights: Vec<Light>, window: &Window) -> gpui::Div {
        let pan = cards::whole(self.camera.pan, window);
        let lights = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                for lights in lights.chunk_by(|a, b| a.fade == b.fade) {
                    shift::faded(lights[0].fade, window, |window| {
                        Flow::paint(lights, bounds.origin + pan, window);
                    });
                }
            },
        );
        let layer = gpui::div().absolute().size_full();
        layer.child(lights.absolute().size_full())
    }

    fn workspace(
        &self,
        layers: Vec<AnyElement>,
        moving: cables::Moving,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .relative()
            .flex_1()
            .h_full()
            .overflow_hidden()
            .child(touchable())
            .when(self.hovered_port.is_some(), |s| {
                s.cursor(CursorStyle::OpenHand)
            })
            .when(self.aloft(), |s| s.cursor(CursorStyle::ClosedHand))
            .children(layers)
            .child(self.pulse())
            .child(self.held_layer(moving))
            .child(self.aimed.paper())
            .when_some(self.marquee(), |s, rect| {
                s.child(
                    div()
                        .absolute()
                        .left(rect.origin.x)
                        .top(rect.origin.y)
                        .w(rect.size.width)
                        .h(rect.size.height)
                        .bg(rgba((palette::CHALK << 8) | 0x18))
                        .border_1()
                        .border_color(rgb(palette::CHALK)),
                )
            })
            .on_mouse_down(MouseButton::Left, cx.listener(Self::start))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::start))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::right_click))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::set_down))
            .on_scroll(cx.listener(|this, e: &ScrollEvent, window, cx| {
                if this.authoring.editing() || !window.keeps_input() && this.turn_wheel(e) {
                    return;
                }
                this.wheel(e, window, cx);
                this.carry();
            }))
    }
}

impl Editor {
    pub(in crate::editor) fn wheel(
        &mut self,
        e: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pointer = e.position;
        let least = Camera::least_zoom(&self.canvas_bounds(), self.canvas_size(window));
        let held = [e.modifiers.shift, e.modifiers.secondary(cx)];
        self.scroll(e.delta, held, least);
        self.redraw(cx);
    }

    pub(super) fn canvas_focused(&self, cx: &gpui::App) -> bool {
        self.inspection.is_none() && self.popup.is_none() && self.canvas_shown(cx)
    }

    fn canvas_shown(&self, cx: &gpui::App) -> bool {
        self.project_shown(cx)
    }

    fn project_shown(&self, cx: &gpui::App) -> bool {
        let files = self.file_bar.read(cx);
        self.picker.is_none()
            && !self.authoring.editing()
            && !files.filing()
            && !self.at_home()
            && !self.opening()
    }

    fn raised(&self, cx: &gpui::App) -> f32 {
        if self.at_home() {
            1.
        } else {
            self.browser.read(cx).risen()
        }
    }

    pub(crate) fn bind_keys(cx: &mut gpui::App) {
        use controls::{NextField, PreviousField, TYPING_CONTEXT};
        use gpui::KeyBinding;
        use library::{CANVAS_CONTEXT, ShiftTab, Tab};
        let (canvas, typing) = (Some(CANVAS_CONTEXT), Some(TYPING_CONTEXT));
        cx.bind_keys([
            KeyBinding::new("tab", Tab, canvas),
            KeyBinding::new("shift-tab", ShiftTab, canvas),
            KeyBinding::new("tab", NextField, typing),
            KeyBinding::new("shift-tab", PreviousField, typing),
        ]);
        writing::bind_edits(cx);
    }

    fn stays(&self) -> bool {
        !self.at_home() && self.film.is_none()
    }

    fn catch_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_files(true, window, cx);
        self.use_new_card(window, cx);
        self.take_back_card(cx);
        self.follow_channel(window, cx);
        let beside = std::mem::take(&mut self.worker.beside);
        if !beside.is_empty() {
            self.warn(beside.join(" ").into());
        }
    }

    fn watch_canvas(&self, cx: &Context<Self>) -> Div {
        div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    if e.click_count > 1 && this.turns_at(e.position) {
                        return;
                    }
                    if this.turns_at(e.position) {
                        this.turn_flight();
                        cx.notify();
                        return;
                    }
                    this.settle_view();
                    if let Some((id, _)) = this.target_at(e.position, Some(e.button))
                        && this.worker.snapshot.graph.group(id).is_some()
                    {
                        let id = id.to_owned();
                        this.enter_group(&id, window.viewport_size());
                    } else {
                        this.drag = Some(Drag::Pan {
                            by: e.button,
                            offset: this.camera.unproject(e.position),
                            still: true,
                        });
                    }
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|this, e: &MouseDownEvent, _, _| {
                    this.settle_view();
                    this.drag = Some(Drag::Pan {
                        by: e.button,
                        offset: this.camera.unproject(e.position),
                        still: true,
                    });
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, _, cx| {
                    if this.open_group().is_some() {
                        this.leave_group();
                        cx.notify();
                    }
                }),
            )
            .on_scroll(cx.listener(Self::wheel))
    }

    fn editor_root(&self, cx: &mut Context<Self>) -> Div {
        let root = row()
            .relative()
            .size_full()
            .when_some(
                self.viewport.size().filter(|_| self.aimed.chat > px(0.)),
                |s, size| s.w(size.width).overflow_hidden(),
            )
            .track_focus(&self.focus)
            .bg(rgb(palette::INK))
            .text_color(rgb(palette::CHALK))
            .text_size(px(14.));
        if self.visit.is_some() || self.worker.waiting() {
            return root
                .on_mouse_move(cx.listener(Self::hover))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _, _, _| this.drag = None),
                )
                .on_mouse_up(
                    MouseButton::Middle,
                    cx.listener(|this, _, _, _| this.drag = None),
                )
                .capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    if let Some(command) = Command::pressed(&e.keystroke) {
                        this.command(command, window, cx)
                    } else if e.keystroke.key == "escape" && this.open_group().is_some() {
                        this.leave_group();
                        cx.notify();
                    }
                }));
        }
        if let Some(inspection) = &self.inspection {
            if let inspection::Study::Find(find) = &inspection.study {
                return self.find_input(root, find, cx);
            }
            return root.capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                cx.stop_propagation();
                window.prevent_default();
                if e.keystroke.key == "escape" {
                    this.close_inspection();
                    cx.notify();
                }
            }));
        }
        root.when(self.controls.entry.is_some(), |s| {
            let (focus, typing) = (self.focus.clone(), Typing(cx.entity()));
            let paint = move |_, (), window: &mut Window, cx: &mut gpui::App| {
                window.handle_input(&focus, typing, cx);
            };
            let ear = canvas(|_, _, _| (), paint).absolute().size_0();
            Self::typing_shortcuts(s, cx).child(ear)
        })
        .when(self.canvas_focused(cx) && self.canvas_free(), |s| {
            Self::library_shortcuts(s, cx)
        })
        .when(self.popup.is_some(), |s| Self::popup_shortcuts(s, cx))
        .on_action(cx.listener(Self::asked_to_write))
        .on_mouse_move(cx.listener(Self::hover))
        .on_mouse_up(MouseButton::Left, cx.listener(Self::finish))
        .on_mouse_up(MouseButton::Right, cx.listener(Self::let_go_of_tile))
        .on_mouse_up(MouseButton::Middle, cx.listener(Self::finish))
        .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish))
        .on_mouse_up_out(MouseButton::Middle, cx.listener(Self::finish))
        .child(Self::hands(cx))
        .capture_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
            this.press_key(&e.keystroke, e.is_held, cx);
        }))
        .capture_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
            this.held_key.press(&e.keystroke, e.is_held, Instant::now());
            this.act_at(this.pointer);
            this.begin_step();
            if e.keystroke.key != "escape" {
                this.dismiss_remark(cx);
            }
        }))
        .capture_key_up(cx.listener(|this, e: &KeyUpEvent, _, cx| {
            this.release_key(&e.keystroke, cx);
            this.held_key.release(&e.keystroke, Instant::now());
        }))
        .on_modifiers_changed(cx.listener(|this, e: &ModifiersChangedEvent, _, cx| {
            this.press_modifiers(e.modifiers, cx);
            this.held_key.modify(e.modifiers);
        }))
        .capture_key_down(cx.listener(Self::authoring_key))
        .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
            let edit = keys::edit(&e.keystroke);
            if edit == Some(keys::Edit::Find)
                && !this.held_key.repeats
                && this.popup.is_none()
                && this.canvas_free()
                && this.project_shown(cx)
            {
                this.find_in_project(window, cx);
                return;
            }
            if !this.canvas_focused(cx) && !this.has_opened() {
                return;
            }
            if this.edit_key(e, window, cx) {
                cx.notify();
            } else if this.canvas_key(&e.keystroke, window, cx) {
                window.prevent_default();
                cx.stop_propagation();
                cx.notify();
            } else if e.keystroke.key == "escape" {
                this.escape(cx);
                cx.notify();
            }
        }))
    }

    fn canvas_free(&self) -> bool {
        self.controls.entry.is_none()
            && self.drag.is_none()
            && self.wire_source.is_none()
            && self.film.is_none()
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut phases = profiling::Phases::begin();
        self.canvas.fill_purse(self.film.is_some(), cx);
        self.tell_drag();
        self.restore_focus(window, cx);
        let pixels = window.scale_factor();
        if std::mem::replace(&mut self.canvas.pixels, pixels) != pixels {
            self.give_way();
        }
        let now = Instant::now();
        self.pace.tick(now, true);
        self.advance_animation(now);
        let (mechanical, relayout) = self.cables.advance(now);
        if relayout {
            self.relayout();
        }
        if let Some(sample) = self.comparison_view() {
            if !self.hidden {
                self.catch_up(window, cx);
            }
            if self.comparison_view().is_some() {
                let view = window.viewport_size();
                self.sample(sample, cx);
                let layer = self
                    .editor_root(cx)
                    .children(self.show_inspection(view, window, cx));
                phases.built();
                return self.framed(layer, view);
            }
        }
        self.resolve_layout(window, cx);
        let glides = self.glide_cards();
        if self.part_cards() {
            let groups: Vec<_> = self.group_cards().map(str::to_owned).collect();
            self.canvas.owe(groups);
        }
        if !self.hidden {
            self.catch_up(window, cx);
        }
        let view = self.canvas_size(window);
        self.foresee_ends(cx);
        self.advance_library(view, now, window, cx);
        let browser = if self.folder_moving(cx) {
            None
        } else {
            self.browser_layer(view, now, window, cx)
        };
        let gallery = self.gallery_layer(view, now, window, cx);
        let files = self.browser.read(cx).risen() > 0.;
        let raised = self.raised(cx);
        if self.needs_faces() {
            self.ask_faces();
        }
        let hidden = self.at_home() || self.library_travel(now) >= 1.;
        let travels = self.advance_view(view);
        let opened = self.viewport.size().is_none();
        let opening = if opened {
            self.canvas_bounds()
        } else {
            Vec::new()
        };
        self.viewport.update(&mut self.camera, view, &opening);
        let settled = self.crowd.is_empty() && self.worker.knows_cards();
        let mut camera = self.camera;
        let mut viewport = std::mem::take(&mut self.viewport);
        let framed = settled && viewport.settle(&mut camera, || self.canvas_bounds());
        (self.camera, self.viewport) = (camera, viewport);
        self.follow_look(opened || framed, cx);
        let mut viewport = Bounds::new(Pos::default(), view);
        if let Some(roof) = self.browser.read(cx).roof(view) {
            viewport.size.height = viewport.size.height.min(px(roof));
        }
        let flies = self.fly() | self.move_clips() | self.advance_shifts();
        self.update_hover(cx);
        let stepped = self.step_in();
        let plan = self.plan();
        let world = self.camera.unproject_bounds(viewport);
        let shown = plan.cards.iter().filter(|_| !hidden);
        let shown = shown.filter(|card| card.extent.intersects(&world));
        let shown: Vec<_> = shown.collect();
        let inspecting = self.inspector.as_ref().is_some_and(|id| {
            let definition = self.node_definition(id);
            let mut named = shown.iter().map(|card| &self.order[card.card]);
            named.any(|own| own == id) && definition.is_some_and(|t| !self.issues(id, t).is_empty())
        });
        self.worker.channels = self.on_air();
        let aim = self.target_port();
        let touched = aim.clone().or_else(|| self.mismatched());
        let shutting = self.try_socket(touched.as_ref());
        let guiding = self.guide_head(touched.as_ref()) || shutting;
        let strung = self.restring(&plan, viewport, hidden);
        let Strung {
            mut wires,
            seen,
            mounts,
            moving,
            loose,
        } = strung.unwrap_or_else(|| self.string(&plan, viewport, hidden, aim.as_ref()));
        let visible = self.seen_nodes(&shown, seen);
        let visible = self.nodes_around(visible, viewport);
        if self.worker.fleet.used() && !self.worker.retired() {
            let snapshot = &self.worker.snapshot;
            let inside = shown
                .iter()
                .filter_map(|card| snapshot.insides.get(&self.order[card.card]))
                .flat_map(|group| &group.nodes)
                .map(|&at| snapshot.graph.nodes[at].id.clone());
            self.worker.fleet.see(&visible, inside.collect());
        }
        let mut tied = HashSet::new();
        let mut cards = plan.cards.iter();
        if !self.worker.snapshot.parents.is_empty()
            || !self.afloat.is_empty() && cards.any(|card| self.floats(&self.order[card.card]))
        {
            wires.sort_by_key(|wire| wire.afloat);
            let ends = wires.iter().filter(|wire| wire.afloat);
            let ends = ends.flat_map(|wire| wire.ends.iter().map(|end| end.node.clone()));
            tied.extend(ends);
        }
        if self.shifts.idle() {
            self.canvas.routes().retain(&self.worker);
        }
        let shifting = mechanical || guiding || travels || flies || glides;
        if shifting {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        let hovers =
            self.clamps.hot.is_some() || self.hovered_port.is_some() || self.hovered_wire.is_some();
        let refusal = self.cables.refusal();
        let refusal = refusal.filter(|_| self.wire_source.is_some());
        let label = match refusal {
            Some((_, _, since)) => Some((since, SOON)),
            None => hints_after(SOON)
                .filter(|_| hovers)
                .map(|wait| (self.hovered_since, wait)),
        };
        let label_due = label.and_then(|(since, wait)| wait.checked_sub(since.elapsed()));
        self.await_digits(now, cx);
        if self.value_trace().is_none() && wires.iter().any(|wire| wire.shines()) {
            self.animate_lights(cx);
        }
        let sights = self.sights(now, &world, &wires, window, cx);
        if self.canvas.sights.moving(now) {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        let beams = match self.value_trace() {
            Some(trace) => self.trace_beams(trace),
            None => self.beams(now, view),
        };
        let waits = [
            label_due,
            self.canvas.sights.wait(now),
            self.canvas.beams.wait(now),
        ];
        self.await_label(waits.into_iter().flatten().min(), cx);
        let [paper, cables, raised_cables, gathered_cables] =
            self.backdrop(&wires, (sights, beams), window, cx);
        let [lights, raised_lights, gathered_lights] = self.painted(&wires);
        let mut layers = vec![cables, self.lights(lights, window, cx).into_any_element()];
        let decks = self.cards(viewport, mounts, &tied, shifting, window, cx);
        self.plot_wires(&wires, window);
        layers.extend(decks.under);
        layers.push(gathered_cables);
        layers.push(self.shine(gathered_lights, window).into_any_element());
        layers.extend(decks.resting);
        if !hidden {
            layers.extend(self.clips(&plan, viewport, false, cx));
        }
        layers.push(Self::plotted(cx.weak_entity(), false).into_any_element());
        layers.push(raised_cables);
        layers.push(self.shine(raised_lights, window).into_any_element());
        layers.push(decks.plugs);
        layers.push(self.casts().into_any_element());
        layers.extend(decks.floating);
        if !hidden {
            layers.extend(self.clips(&plan, viewport, true, cx));
        }
        layers.extend(decks.above);
        layers.insert(0, paper);
        let inside = div().children(layers);
        let (under, opening, over) = self.turning_group(window, cx);
        let inside = match opening {
            Some(opening) => cards::cropped(inside, view, opening),
            None => inside.absolute().size_full(),
        };
        let mut layers = under;
        layers.push(inside.into_any_element());
        layers.extend(over.into_iter().map(IntoElement::into_any_element));
        layers.extend(loose.into_iter().map(IntoElement::into_any_element));
        let ghosts = self.ghosts(cx);
        let workspace = self.workspace(layers, moving, cx);
        let workspace = workspace
            .children(ghosts)
            .when(self.value_trace().is_none(), |s| {
                s.children(self.beam_tags(view, cx))
            })
            .when(self.visit.is_none(), |s| s.children(self.empty_note(cx)));
        self.sample(visible, cx);
        self.step_home(&stepped);
        if !inspecting {
            self.inspector = None;
        }
        if self.visit.is_some() {
            return self
                .editor_root(cx)
                .child(workspace)
                .child(self.watch_canvas(cx))
                .children(self.audience(cx))
                .map(|s| self.framed(s, view));
        }
        if !self.worker.waiting() {
            self.offered = None;
        } else {
            let folds = crate::editor::ways::lead(cx);
            if folds {
                cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
            }
            self.offered = (!folds).then(|| *self.offered.get_or_insert(now));
            let slip = (!folds).then(|| self.start_slip(view, cx));
            let slip = self.passages.loads.show(slip, now, window, cx);
            let file_slip = self.file_slip(window, cx);
            let file_slip = file_slip.map(|slip| ("file", slip.into_any_element()));
            let file_slip = self.passages.file.show(file_slip, now, window, cx);
            let remark = self.remark(view, cx);
            let remark = self.passages.remark.show(remark, now, window, cx);
            return self
                .editor_root(cx)
                .child(workspace)
                .child(self.watch_canvas(cx))
                .children(slip)
                .children(file_slip)
                .when(self.stays(), |s| s.children(self.leave_button(now, cx)))
                .when(self.opening(), |s| {
                    s.child(div().absolute().inset_0().occlude())
                })
                .children(remark)
                .child(Self::haulage(cx))
                .children(self.audience(cx))
                .map(|s| self.framed(s, view));
        }
        let library = self.library(now, window, cx);
        let library = library.map(|view| ("library", view.into_any_element()));
        let library = self.passages.library.show(library, now, window, cx);
        let player = self.player(view, now, window, cx);
        let player = player.map(|view| ("player", view.into_any_element()));
        let player = self.passages.player.show(player, now, window, cx);
        let leaves = self.player_leaves(now, cx);
        let flying = self.flying(cx);
        let draft = self.draft_view().filter(|_| !files);
        let draft = draft.map(|view| (format!("{}", view.entity_id()), view.into_any_element()));
        let draft = self.passages.draft.show(draft, now, window, cx);
        let covered = self.library_travel(now).max(self.passages.draft.at(now));
        let shut = 1. - covered.max(raised);
        let file_slip = self.file_slip(window, cx);
        let file_slip = file_slip.map(|slip| ("file", slip.into_any_element()));
        let file_slip = self.passages.file.show(file_slip, now, window, cx);
        let loads = (!self.authoring.editing() && raised <= 0.).then(|| self.load_slips(view, cx));
        let loads = loads.into_iter().flatten();
        let loads = loads.chain(self.encounter_slip(view, cx));
        let loads = self.passages.loads.show(loads, now, window, cx);
        let trouble = self.trouble_slip(cx);
        let trouble = self.passages.trouble.show(trouble, now, window, cx);
        let issue = self.issue_slip(view, cx);
        let issue = self.passages.issue.show(issue, now, window, cx);
        let remark = self.remark(view, cx);
        let remark = self.passages.remark.show(remark, now, window, cx);
        let folding = self.folding(window, cx);
        let popup = self.popup(view, now, window, cx);
        let above = self.authoring.editing() || raised > 0.;
        let (cover, file_slip) = if above {
            (file_slip, vec![])
        } else {
            (vec![], file_slip)
        };
        let (first, last) = phases.elements().unzip();
        self.editor_root(cx)
            .children(first)
            .child(workspace)
            .when(self.inspection.is_none() && !self.refused(), |s| {
                let due = label.is_some() && label_due.is_none();
                let wire = self.hovered_wire.as_ref().filter(|_| due);
                let port = !mechanical && due;
                s.children(port.then(|| self.port_tooltip(view)).flatten())
                    .children(wire.map(|wire| self.wire_tooltip(wire, view)))
            })
            .children(loads)
            .children(issue)
            .when(shut > 0., |s| {
                let slip = div().absolute().inset_0().opacity(shut);
                s.child(slip.children(player).children(leaves))
            })
            .when(shut > 0. && self.film.is_none(), |s| {
                let slip = div().absolute().inset_0().opacity(shut);
                s.child(slip.children(trouble).children(file_slip))
            })
            .children(library)
            .children(gallery)
            .children(browser)
            .when(self.stays() && !files, |s| {
                s.children(self.leave_button(now, cx))
            })
            .when(self.opening(), |s| {
                s.child(div().absolute().inset_0().occlude())
            })
            .children(flying)
            .children(remark)
            .child(Self::haulage(cx))
            .children(draft)
            .children(folding)
            .children(popup)
            .children(cover)
            .children(self.show_inspection(view, window, cx))
            .children(last)
            .children(self.audience(cx))
            .map(|s| {
                phases.built();
                self.framed(s, view)
            })
    }
}
