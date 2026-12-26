use super::{Parts, boxed, layout, told, tree, widget::Widget};
use controls::Target;
use fit::Fit;
use gemma::{Graph, Interfaces, Zone};
use names::Name;
use panel::{Panel, Stroke};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use worker::{Previews, Snapshot, Worker};

#[path = "../../../src/editor/fit.rs"]
mod fit;
#[path = "../../../src/editor/names.rs"]
mod names;
#[path = "../../../src/editor/panel.rs"]
mod panel;

mod controls {
    pub struct Target {
        pub node: String,
        pub key: String,
    }
}

mod display {
    use crate::editor::widget::Widget;
    use serde::Deserialize;

    #[derive(Deserialize)]
    pub struct Control {
        pub key: String,
        pub name: Option<String>,
        pub sets: Vec<String>,
    }

    #[derive(Deserialize)]
    pub struct Face {
        pub key: String,
        pub room: f32,
        pub widget: Widget,
    }

    #[derive(Default, Deserialize)]
    #[serde(default)]
    pub struct Display {
        pub widgets: Vec<Widget>,
        pub parts: Vec<Control>,
        pub faces: Vec<Face>,
    }

    impl Display {
        pub fn own(&self) -> bool {
            matches!(self.widgets[..], [Widget::Card { .. }])
        }

        pub fn control(&self, key: &str) -> Option<&Control> {
            self.parts.iter().find(|part| part.key == key)
        }
    }
}

mod worker {
    use super::display::Display;
    use gemma::{Graph, Interfaces, Node};
    use std::collections::BTreeMap;

    pub struct Snapshot {
        pub graph: Graph,
        pub interfaces: Interfaces,
    }

    impl Snapshot {
        pub fn node(&self, id: &str) -> Option<&Node> {
            self.graph.nodes.iter().find(|node| node.id == id)
        }
    }

    pub struct Previews {
        pub displays: BTreeMap<String, Display>,
    }

    pub struct Worker {
        pub snapshot: Snapshot,
        pub previews: Previews,
        pub titles: BTreeMap<String, String>,
    }

    impl Worker {
        pub fn title<'a>(&'a self, snapshot: &'a Snapshot, node: &'a Node) -> &'a str {
            let name = self.titles.get(&node.id).unwrap_or(&node.kind);
            let spec = snapshot.interfaces.get(&node.id);
            spec.map_or(name, |spec| spec.title(name))
        }
    }
}

pub struct PanelView {
    panel: Panel,
    across: Option<f32>,
}

impl PanelView {
    pub fn of(panel: Vec<Zone>, across: Option<f32>, graph: &Graph) -> Result<Self, String> {
        let mut panel = Panel::from(panel);
        panel.validate().map_err(|flaw| flaw.why)?;
        panel.keep(|id| graph.nodes.iter().any(|node| node.id == id));
        Ok(Self { panel, across })
    }

    pub fn asks(&self) -> Value {
        let mut asks = BTreeMap::<&str, BTreeMap<_, Vec<_>>>::new();
        for control in self.panel.controls() {
            let ask = json!({"key": control.key, "room": fit::room(control.cell.w)});
            let own = asks.entry(&control.node).or_default();
            own.entry("parts").or_default().push(ask);
        }
        json!(asks)
    }

    pub fn seen(&self) -> impl Iterator<Item = &String> {
        self.panel.controls().map(|control| &control.node)
    }

    pub fn told(
        &self,
        graph: &Graph,
        interfaces: &Interfaces,
        titles: BTreeMap<String, String>,
        displays: BTreeMap<String, &str>,
        parts: &Parts,
    ) -> Result<Value, String> {
        let displays = displays.into_iter().map(|(id, display)| {
            let display = super::surface::read(display, parts)?;
            Ok((id, display))
        });
        let displays: BTreeMap<_, _> = displays.collect::<Result<_, String>>()?;
        let laid = |node: &str, key: &str, wide: u16| {
            let displays: &BTreeMap<String, display::Display> = &displays;
            let faces = &displays.get(node)?.faces;
            let room = fit::room(wide);
            let at = faces
                .iter()
                .position(|face| face.key == key && face.room == room)?;
            let spec = interfaces.get(node)?;
            let layout = layout::piece(spec, &faces[at].widget, room, None)?;
            Some((at, spec, &faces[at].widget, layout))
        };
        let [width, _] = self.panel.size();
        let flow = self
            .across
            .filter(|across| across / width < fit::LEAST_SMALL);
        let panel = match flow.map(fit::columns) {
            None => self.panel.clone(),
            Some(columns) => {
                let wide = self.panel.controls().filter(|control| control.cell.w > 2);
                let tall = wide.map(|control| {
                    let laid = laid(&control.node, &control.key, control.cell.w);
                    laid.map_or(control.cell.h.div_ceil(2), |(.., layout)| {
                        Fit::of(&layout).rows(2)
                    })
                });
                let tall: Vec<_> = tall.take_while(|_| columns < 2).collect();
                self.panel.flowed(columns, &tall)
            }
        };
        let targets = panel.controls().map(|control| Target {
            node: control.node.clone(),
            key: control.key.clone(),
        });
        let targets: Vec<_> = targets.collect();
        let given: Vec<_> = panel
            .controls()
            .map(|control| control.name.clone())
            .collect();
        let pieces = panel.controls().map(|control| {
            let ([x, y], [wide, high]) = (control.cell.spot(), control.cell.extent());
            let made = laid(&control.node, &control.key, control.cell.w);
            let made = made.map(|(at, spec, widget, layout)| {
                let fit = Fit::of(&layout);
                let mut item = tree(spec, widget, &layout);
                let own = displays
                    .get(&control.node)
                    .is_some_and(display::Display::own);
                if let Widget::Surface(surface) = widget
                    && own
                {
                    item["made"] = boxed(&surface.root, layout.bounds.size);
                }
                json!({
                    "face": at, "scale": fit.scale(control.cell),
                    "size": [fit.whole, fit.high], "item": item,
                })
            });
            json!({
                "node": control.node, "key": control.key, "at": [x, y, wide, high],
                "head": fit::HEAD, "made": made,
            })
        });
        let pieces: Vec<_> = pieces.collect();
        let titled = panel.zones.iter().enumerate().flat_map(|(zone, own)| {
            let name = own.name.as_deref().unwrap_or_default();
            own.titles.iter().map(move |cell| {
                let ([x, y], [wide, high]) = (cell.spot(), cell.extent());
                json!({ "zone": zone, "name": name, "at": [x, y, wide, high], "size": fit::HEADING })
            })
        });
        let titled: Vec<_> = titled.collect();
        let mut lines = String::new();
        for line in panel.lines() {
            let points: &[[f32; 2]] = match &line {
                Stroke::Line(from, to) => &[*from, *to],
                Stroke::Bend(from, bend, to) => &[*from, *bend, *to],
            };
            for ([x, y], sign) in
                points
                    .iter()
                    .zip(["M", if points.len() > 2 { "Q" } else { "L" }, " "])
            {
                lines.push_str(&format!("{sign}{x} {y}"));
            }
        }
        let worker = Worker {
            snapshot: Snapshot {
                graph: graph.clone(),
                interfaces: interfaces.clone(),
            },
            previews: Previews { displays },
            titles,
        };
        let names = targets
            .iter()
            .zip(given)
            .map(|(target, given)| match given {
                Some(text) => Name { text, thing: None },
                None => worker.control_name(target),
            });
        let names = names::told_apart(names.collect());
        Ok(json!({
            "size": panel.size(), "lines": lines, "titles": titled,
            "pieces": pieces, "names": names,
            "print": [fit::NAME_TOP, fit::NAME_HIGH, fit::NAME],
        }))
    }
}
