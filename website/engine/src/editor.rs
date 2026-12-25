use gemma::{Graph, Interface, Interfaces, Role, Routes, TRANSMITS, ui_metrics::PORT_RADIUS};
use gpui::{Bounds, Pixels, Point, point, px, size};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;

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
#[path = "surface.rs"]
mod surface;
#[path = "../../../src/editor/view/tone.rs"]
mod tone;
#[path = "../../../src/editor/widget.rs"]
mod widget;

use layout::{CardLayout, Type, WidgetLayout};
pub use panel::Panel;
use path::{Lane, Look, WirePath};
use ports::*;
use surface::Anchor;
use tone::{CHOOSE, DEAD, tone};
use widget::Widget;

type Pos = Point<Pixels>;

const ARROW: &str = include_str!("../../../assets/icons/expanded.svg");

fn pos(x: f32, y: f32) -> Pos {
    point(px(x), px(y))
}

#[link(wasm_import_module = "page")]
unsafe extern "C" {
    fn width(at: *const u8, size: usize, title: u32) -> f32;
}

fn advance(text: &str, role: Type) -> Pixels {
    let text = widget::single_line(text);
    let title = u32::from(matches!(role, Type::Title));
    px(unsafe { width(text.as_ptr(), text.len(), title) })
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
        let channel = spec.config[wave].as_str();
        let Some(channel) = channel.and_then(|channel| graph.channel(channel)) else {
            let (color, ink) = (hex(DEAD), hex(colors::CREAM));
            return Some((
                id.clone(),
                json!({ "name": CHOOSE, "arrow": ARROW, "color": color, "ink": ink }),
            ));
        };
        let from = graph.feed(&channel.id).and_then(|end| routes.source(end));
        let kind = |id: &str| graph.nodes.iter().find(|node| node.id == id);
        let kind = from.and_then(|from| Some(&kind(&from.node)?.kind));
        let shape = from.and_then(|from| specs.get(&from.node)?.outputs.get(&from.port));
        let lost = wave == TRANSMITS && channel.sender.as_deref() != Some(id);
        let color = shape.filter(|_| !lost).map_or(DEAD, tone);
        let ink = if color == DEAD {
            colors::CREAM
        } else {
            colors::ink(color)
        };
        let sign = json!({
            "name": channel.name, "icon": channel.icon, "kind": kind, "lost": lost,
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

pub fn card(
    spec: &Interface,
    display: &str,
    title: &str,
    measured: Option<Vec<Vec<(Anchor, f32)>>>,
) -> Result<Value, String> {
    let Shown { widgets } = serde_json::from_str(display).map_err(|error| error.to_string())?;
    let title = spec.title(title);
    let mut layout = CardLayout::measured(spec, &widgets, title, &advance);
    let mut asks = layout.needs_measurement();
    if let Some(measured) = measured {
        let mut measured = measured.into_iter();
        layout.resolve_nested(spec, |_, _| measured.next().unwrap_or_default());
        asks = false;
    }
    let ports = [(true, &spec.inputs), (false, &spec.outputs)].map(|(input, ports)| {
        let port = |(index, name): (usize, &String)| {
            let at = layout.ports.offset(input, index);
            json!({
                "name": name, "at": [f32::from(at.x), f32::from(at.y)],
                "role": input.then(|| spec.role(name)),
                "unused": input && spec.unused.contains(name),
            })
        };
        let spare = |(index, name): (usize, &String)| {
            let at = layout.ports.offset(input, ports.len() + index);
            json!({ "name": name, "at": [f32::from(at.x), f32::from(at.y)], "spare": true })
        };
        let more = spec.variadic.keys().filter(|_| input).enumerate();
        let ports = ports.keys().enumerate().map(port);
        ports.chain(more.map(spare)).collect::<Vec<_>>()
    });
    let legends = layout.legends.iter().map(|legend| {
        json!({
            "input": legend.input, "index": legend.index, "lines": legend.lines,
            "clipped": legend.clipped, "at": told(layout.legend_bounds(legend)),
        })
    });
    let trees = widgets.iter().zip(&layout.widgets);
    Ok(json!({
        "size": [f32::from(layout.bounds.size.width), f32::from(layout.bounds.size.height)],
        "title": layout.short_title.as_deref().unwrap_or(title), "whole": title,
        "inner": sides(&|input| layout.inner(input).into()),
        "rails": sides(&|input| layout.rail(input)), "hubs": sides(&|input| layout.hub(input)),
        "inputs": ports[0], "outputs": ports[1], "asks": asks,
        "legends": legends.collect::<Vec<_>>(),
        "widgets": trees.map(|(widget, item)| tree(spec, widget, item)).collect::<Vec<_>>(),
    }))
}

#[derive(Deserialize)]
#[serde(default)]
pub struct Lead {
    from: [f32; 2],
    to: [f32; 2],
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
    let [from, to] = [lead.from, lead.to].map(|[x, y]| pos(x, y));
    let lane = lead.cards.and_then(|cards| {
        let [a, b] = cards.map(|[x, y, w, h]| Bounds::new(pos(x, y), size(px(w), px(h))));
        Lane::between(from, to, a, b)
    });
    let path = WirePath::to_head(from, cable::Head::straight(to), lane, 1.);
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
