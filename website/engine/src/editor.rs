use gemma::{Graph, Interface, Interfaces, Role, Routes, TRANSMITS, ui_metrics::PORT_RADIUS};
use gpui::{Bounds, Pixels, Point, point, px, size};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;

#[path = "boxes.rs"]
mod boxes;
#[path = "../../../src/editor/cable/plug.rs"]
mod cable;
#[path = "../../../src/editor/view/colors.rs"]
mod colors;
#[path = "../../../src/editor/layout/mod.rs"]
mod layout;
#[path = "panel.rs"]
mod panel;
#[path = "../../../src/editor/wires/path.rs"]
mod path;
#[path = "../../../src/editor/ports.rs"]
mod ports;
#[path = "../../../src/editor/pull.rs"]
mod pull;
#[path = "surface.rs"]
mod surface;
#[path = "../../../src/editor/view/tone.rs"]
mod tone;
#[path = "../../../src/editor/widget.rs"]
mod widget;

use layout::{Asked, CardLayout, Found, Pushes, Type, WidgetLayout};
pub use panel::PanelView;
use path::{Lane, Look, WirePath};
use ports::*;
use pull::{Draw, Flick, Grip, Scrub, Slide};
pub use surface::{Parts, Primitive};
use tone::{CHOOSE, DEAD, tone};
use widget::Widget;

type Pos = Point<Pixels>;

const ARROW: &str = include_str!("../../../assets/icons/expanded.svg");
const GROUP: &str = include_str!("../../../assets/icons/group.svg");

fn pos(x: f32, y: f32) -> Pos {
    point(px(x), px(y))
}

#[link(wasm_import_module = "page")]
unsafe extern "C" {
    #[link_name = "width"]
    fn wide(at: *const u8, long: usize, size: f32, weight: f32, family: u32) -> f32;
}

fn width(text: &str, size: f32, weight: f32, family: u32) -> f32 {
    unsafe { wide(text.as_ptr(), text.len(), size, weight, family) }
}

fn advance(text: &str, role: Type) -> Pixels {
    let text = widget::single_line(text);
    let wide = match role {
        Type::Title => width(&text, 16., 700., 1),
        _ => width(&text, 10.5, 400., 0),
    };
    px(wide.ceil())
}

fn told(bounds: Bounds<Pixels>) -> [f32; 4] {
    [
        bounds.origin.x,
        bounds.origin.y,
        bounds.size.width,
        bounds.size.height,
    ]
    .map(f32::from)
}

fn sides(tell: &dyn Fn(bool) -> f32) -> [f32; 2] {
    [true, false].map(tell)
}

fn tree(spec: &Interface, widget: &Widget, item: &WidgetLayout) -> Value {
    let inner = widget.content();
    let children = match inner {
        Widget::Row { children, .. } | Widget::Column { children, .. } => &children[..],
        _ => &[],
    };
    let children = children.iter().zip(&item.children);
    let children: Vec<_> = children
        .map(|(widget, item)| tree(spec, widget, item))
        .collect();
    json!({ "at": told(item.bounds), "unused": widget.unused(spec), "children": children })
}

pub fn signs(graph: &Graph, routes: &Routes, specs: &Interfaces) -> Value {
    let hex = |color: u32| format!("#{color:06x}");
    let sign = |(id, spec): (&String, &std::sync::Arc<Interface>)| {
        let wave = spec.wave()?;
        let Some(name) = spec.config[wave]
            .as_str()
            .and_then(gemma::Channel::from_address)
        else {
            let (color, ink) = (hex(DEAD), hex(colors::CREAM));
            return Some((
                id.clone(),
                json!({ "name": CHOOSE, "arrow": ARROW, "color": color, "ink": ink }),
            ));
        };
        let name = name.as_ref();
        let from = graph.feed(name).and_then(|end| routes.source(end));
        let kind = |id: &str| graph.nodes.iter().find(|node| node.id == id);
        let kind = from.and_then(|from| Some(&kind(&from.node)?.kind));
        let shape = from.and_then(|from| specs.get(&from.node)?.outputs.get(&from.port));
        let sender = graph.sender(name);
        let lost = sender.is_none_or(|sender| wave == TRANSMITS && sender.id != *id);
        let icon = graph.channel(name).map(|channel| channel.icon);
        let color = shape.filter(|_| !lost).map_or(DEAD, tone);
        let ink = if color == DEAD {
            colors::CREAM
        } else {
            colors::ink(color)
        };
        let sign = json!({
            "name": name, "icon": icon.unwrap_or_default(), "kind": kind, "lost": lost,
            "color": hex(color), "ink": hex(ink), "arrow": ARROW,
        });
        Some((id.clone(), sign))
    };
    Value::Object(specs.iter().filter_map(sign).collect())
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Shown {
    widgets: Vec<Widget>,
}

#[derive(Default, Deserialize)]
pub struct Measured {
    size: [f32; 2],
    rects: HashMap<String, [f32; 4]>,
}

impl From<Measured> for Found {
    fn from(measured: Measured) -> Self {
        let [w, h] = measured.size;
        let rects = measured.rects.into_iter();
        let rects =
            rects.map(|(path, [x, y, w, h])| (path, Bounds::new(pos(x, y), size(px(w), px(h)))));
        Self {
            size: size(px(w), px(h)),
            rects: rects.collect(),
        }
    }
}

pub fn card(
    spec: &Interface,
    display: &str,
    parts: &Parts,
    title: &str,
    measured: Option<Vec<Measured>>,
) -> Result<Value, String> {
    let Shown { widgets } = surface::read(display, parts)?;
    let title = spec.title(title);
    let mut layout = CardLayout::measured(spec, &widgets, title, &advance);
    if let [Widget::Card { root, face }] = &widgets[..] {
        return Ok(plate(spec, title, layout, root, face.as_deref()));
    }
    let mut asks = layout.needs_measurement();
    if let Some(measured) = measured {
        let mut measured = measured.into_iter();
        layout.resolve_nested(spec, &advance, |_| {
            measured.next().unwrap_or_default().into()
        });
        asks = false;
    }
    let trees = widgets.iter().zip(&layout.widgets);
    let trees = trees.map(|(widget, item)| tree(spec, widget, item));
    let mut told = laid(spec, title, &layout);
    told["asks"] = json!(asks);
    told["widgets"] = trees.collect();
    Ok(told)
}

fn boxed(root: &Primitive, room: gpui::Size<Pixels>) -> Value {
    boxed_at(root, room, "", &Pushes::default())
}

fn boxed_at(root: &Primitive, room: gpui::Size<Pixels>, path: &str, pushes: &Pushes) -> Value {
    let asked = Asked {
        root,
        face: None,
        room: Some(room),
        pushes,
        title: ("", px(0.)),
        words: &|_| vec![],
    };
    boxes::tell_at(&asked, &HashMap::new(), path)
}

fn plate(
    spec: &Interface,
    title: &str,
    mut layout: CardLayout,
    root: &Primitive,
    face: Option<&Primitive>,
) -> Value {
    layout.resolve_nested(spec, &advance, |asked| boxes::measure(&asked));
    if layout.empty {
        let mut card = laid(spec, title, &layout);
        card["widgets"] = json!([]);
        card["error"] = json!("The card needs a width and a height.");
        return card;
    }
    let short = layout.short_title.as_deref().unwrap_or(title);
    let whole = Asked {
        root,
        face: None,
        room: Some(layout.bounds.size),
        pushes: &Pushes::default(),
        title: (short, advance(short, Type::Title)),
        words: &|shows| {
            let legend = shows.legend(spec, &layout.legends);
            legend.map_or_else(Vec::new, |legend| legend.lines.clone())
        },
    };
    let mut pieces = vec![];
    if let Some(face) = face {
        face.parts("~", &mut |part, path| {
            let bounds = layout.widgets[0].children[pieces.len()].bounds;
            let made = boxed_at(part, bounds.size, path, &layout.pushes);
            pieces.push(json!({ "path": path, "at": told(bounds), "made": made }));
        });
    }
    let mut told = laid(spec, title, &layout);
    told["root"] = boxes::tell(&whole, &layout.riders);
    told["pieces"] = json!(pieces);
    told
}

pub fn terminals(spec: &Interface, title: &str, window: [f32; 2]) -> Value {
    let [w, h] = window;
    let window = Some(size(px(w), px(h)));
    let layout = CardLayout::terminals(spec, title, window, None, &advance);
    let mut told = laid(spec, title, &layout);
    told["window"] = json!(self::told(layout.window()));
    told["facts"] = json!({ "icon": GROUP, "accent": gemma::ui_metrics::IVORY });
    told
}

fn laid(spec: &Interface, title: &str, layout: &CardLayout) -> Value {
    let ports = [(true, &spec.inputs), (false, &spec.outputs)].map(|(input, ports)| {
        let port = |(index, name): (usize, &String)| {
            let Berth { at, way, bare } = layout.ports.seat(input, index)?;
            let toward = match way {
                Way::Left => "left",
                Way::Right => "right",
                Way::Up => "up",
                Way::Down => "down",
            };
            Some(json!({
                "name": name, "at": [f32::from(at.x), f32::from(at.y)], "bare": bare, "toward": toward, "hidden": layout.ports.is_left_out(input, index),
                "role": input.then(|| spec.role(name)),
                "unused": input && spec.unused.contains(name),
            }))
        };
        let spare = |(index, name): (usize, &String)| {
            let at = layout.ports.offset(input, ports.len() + index);
            json!({ "name": name, "at": [f32::from(at.x), f32::from(at.y)], "spare": true })
        };
        let more = spec.groups.keys().filter(|_| input).enumerate();
        let ports = ports.keys().enumerate().filter_map(port);
        ports.chain(more.map(spare)).collect::<Vec<_>>()
    });
    let legends = layout.legends.iter().map(|legend| {
        json!({
            "input": legend.input, "index": legend.index, "lines": legend.lines,
            "clipped": legend.clipped, "at": told(layout.legend_bounds(legend)),
        })
    });
    json!({
        "size": [f32::from(layout.bounds.size.width), f32::from(layout.bounds.size.height)],
        "title": layout.short_title.as_deref().unwrap_or(title), "whole": title,
        "inner": sides(&|input| layout.inner(input).into()),
        "rails": sides(&|input| layout.rail(input)), "hubs": sides(&|input| layout.hub(input)),
        "inputs": ports[0], "outputs": ports[1],
        "legends": legends.collect::<Vec<_>>(),
    })
}

fn area([x, y, w, h]: [f32; 4]) -> Bounds<Pixels> {
    Bounds::new(pos(x, y), size(px(w), px(h)))
}

fn drawn(draw: impl FnOnce(&mut dyn FnMut(cable::Part))) -> Value {
    let hex = |color: u32| format!("#{color:06x}");
    let spot = |at: &Pos| [f32::from(at.x), f32::from(at.y)];
    let mut parts = vec![];
    draw(&mut |part| {
        parts.push(match part {
            cable::Part::Shadow {
                radius,
                depth,
                blur,
                color,
            } => json!({ "shadow": [radius, depth, blur], "color": format!("#{color:08x}") }),
            cable::Part::Disk { radius, ramp } => {
                json!({ "disk": radius, "ramp": ramp.map(hex) })
            }
            cable::Part::Sleeve { edge, ramp } => {
                json!({ "sleeve": edge.iter().map(spot).collect::<Vec<_>>(), "ramp": ramp.map(hex) })
            }
            cable::Part::Lines { ends, width, color } => {
                let ends = ends.iter().map(|ends| ends.each_ref().map(spot));
                json!({ "lines": ends.collect::<Vec<_>>(), "width": width, "color": hex(color) })
            }
        });
    });
    Value::Array(parts)
}

pub fn fittings() -> Value {
    let boot = |way| drawn(|paint| cable::boot(pos(way, 0.), cable::BODY, paint));
    let ring = |role| drawn(|paint| cable::ring(cable::collar(role), false, paint));
    json!({
        "socket": drawn(cable::socket), "cap": drawn(|paint| cable::cap(0., 1., paint)),
        "boots": { "input": boot(-1.), "output": boot(1.) },
        "rings": {
            "required": ring(Some(Role::Required)), "override": ring(Some(Role::Override)),
            "optional": ring(Some(Role::Optional)), "output": ring(None),
        },
    })
}

#[derive(Deserialize)]
pub struct Hold {
    how: String,
    at: [f32; 2],
    part: [f32; 4],
    frame: Option<[f32; 4]>,
    scale: f32,
}

enum Gesture {
    Flick(Flick),
    Slide(Slide),
    Action(Grip),
    Hand(Grip),
    Scrub(Scrub),
    Draw(Draw),
}

pub struct Held {
    gesture: Gesture,
    part: Bounds<Pixels>,
    frame: Option<Bounds<Pixels>>,
}

impl Held {
    pub fn new(hold: Hold) -> Result<Self, String> {
        let [x, y] = hold.at;
        let at = pos(x, y);
        let gesture = match hold.how.as_str() {
            "flick" => Gesture::Flick(Flick::at(at)),
            "slide" => Gesture::Slide(Slide::new(hold.scale)),
            "hand" => Gesture::Hand(Grip::new(hold.scale)),
            "action" => Gesture::Action(Grip::new(hold.scale)),
            "scrub" => Gesture::Scrub(Scrub::at(at)),
            "draw" => Gesture::Draw(Draw::at(at)),
            other => return Err(format!("no hand can {other}")),
        };
        Ok(Self {
            gesture,
            part: area(hold.part),
            frame: hold.frame.map(area),
        })
    }

    pub fn to(&mut self, [x, y]: [f32; 2], shift: bool) -> Value {
        let (at, part, frame) = (pos(x, y), self.part, self.frame);
        let mut told = Value::Null;
        let tell = |event| {
            told = json!({ "event": event });
            true
        };
        match &mut self.gesture {
            Gesture::Flick(flick) => return json!({ "on": flick.to(at, part) }),
            Gesture::Hand(grip) => return json!({ "event": grip.hand(at, part, shift, true) }),
            Gesture::Action(grip) => return json!({ "event": grip.to(at, part, frame, shift) }),
            Gesture::Slide(slide) => slide.to(at, part, shift, tell),
            Gesture::Scrub(scrub) => scrub.to(at, part, 1., shift, tell),
            Gesture::Draw(draw) => draw.to(at, part, 1., shift, |event, anew| {
                told = json!({ "event": event, "anew": anew });
                true
            }),
        }
        told
    }

    pub fn end(mut self, [x, y]: [f32; 2], on: Option<bool>, shift: bool) -> Value {
        match &mut self.gesture {
            Gesture::Hand(grip) => {
                json!({ "event": grip.hand(pos(x, y), self.part, shift, false) })
            }
            Gesture::Flick(flick) => json!({ "on": flick.end(pos(x, y), self.part, on) }),
            Gesture::Draw(draw) => json!({ "clicks": draw.clicks() }),
            _ => Value::Null,
        }
    }
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Lead {
    from: [f32; 2],
    to: [f32; 2],
    outlet: Way,
    inlet: Way,
    cards: Option<[[f32; 4]; 2]>,
    live: bool,
    misfit: bool,
    selected: bool,
    hovered: bool,
    strands: bool,
}

impl Default for Lead {
    fn default() -> Self {
        Self {
            from: [0.; 2],
            to: [0.; 2],
            outlet: Way::Right,
            inlet: Way::Left,
            cards: None,
            live: true,
            misfit: false,
            selected: false,
            hovered: false,
            strands: false,
        }
    }
}

pub fn lead(lead: &Lead) -> Value {
    let seat = |[x, y]: [f32; 2], way| Berth {
        at: pos(x, y),
        way,
        bare: false,
    };
    let (from, to) = (seat(lead.from, lead.outlet), seat(lead.to, lead.inlet));
    let lane = lead.cards.and_then(|cards| {
        let [a, b] = cards.map(area);
        Lane::between(from, to, a, b)
    });
    let path = WirePath::to_head(from, cable::Head::seated(to), lane, 1., 1.);
    let look = Look {
        live: lead.live,
        misfit: lead.misfit,
        selected: lead.selected,
        hovered: lead.hovered,
        strands: lead.strands,
    };
    let spine = path.spine();
    let coats = look.coats(1.).into_iter().map(|coat| {
        let edges = path.edges(&spine, &coat);
        let draw = |edge: &[lyon_geom::Point<f32>], start: &str| {
            let mut line = format!("{start}{:.2} {:.2}", edge[0].x, edge[0].y);
            for pair in edge[1..].chunks(2) {
                let points = pair.iter().map(|at| format!("{:.2} {:.2}", at.x, at.y));
                line += if pair.len() == 2 { "Q" } else { "L" };
                line += &points.collect::<Vec<_>>().join(" ");
            }
            line
        };
        let line = draw(&edges[0], "M") + &draw(&edges[1], "L") + "Z";
        json!({ "d": line, "color": format!("#{:06x}", coat.color), "opacity": coat.opacity })
    });
    let points = path.points.iter().map(|at| [at.x, at.y]);
    json!({
        "coats": coats.collect::<Vec<_>>(), "points": points.collect::<Vec<_>>(),
        "outlet": path.outlet, "plug": path.plug,
    })
}
