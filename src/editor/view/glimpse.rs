use super::{
    instruments::{DETAIL_RADIUS, IVORY, MINT, RED, ramp},
    marks::{Outline, Pen, Shape, stroke},
    *,
};
use crate::editor::{
    catalog::{Library, NodeKind},
    workspace::Workspace,
};
use gpui::RenderImage;
use std::sync::{Arc, LazyLock};
use svgtypes::SimplePathSegment as Segment;

const SHEET: (f32, f32) = (400., 250.);
const MARGIN: f32 = 24.;
const LARGEST: f32 = 0.7;
const DEEPEST: usize = 8;
const BADGE: f32 = 56.;
pub(super) const LEAST_BADGE: f32 = 5.;
const UNKNOWN: u32 = 0x85bfff;
const GROUP: f32 = 167.;
const DOOR: f32 = 47.;

static DIAMOND: LazyLock<Option<Arc<RenderImage>>> = LazyLock::new(|| {
    let icon = r#"<svg viewBox="0 0 18 18"><path d="M9 2 16 9 9 16 2 9Z" fill="none" stroke="currentColor" stroke-width="1.5"/></svg>"#;
    crate::icons::node(icon, UNKNOWN).ok()
});

pub(super) static BRACKETS: LazyLock<Option<Arc<RenderImage>>> = LazyLock::new(|| {
    let icon = crate::icons::Icons::get("group.svg")?.data;
    crate::icons::node(std::str::from_utf8(&icon).ok()?, IVORY).ok()
});

#[derive(Clone)]
struct Face {
    size: gpui::Size<Pixels>,
    kind: Arc<NodeKind>,
}

impl PartialEq for Face {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size && Arc::ptr_eq(&self.kind, &other.kind)
    }
}

#[derive(Clone, Default)]
pub(in crate::editor) struct Faces(HashMap<String, Face>);

impl Faces {
    pub fn known(&self) -> bool {
        !self.0.is_empty()
    }

    pub fn shipped(&self, graph: &gemma::Graph) -> Option<Library> {
        let kinds = graph.nodes.iter().map(|node| &node.kind);
        let kinds = kinds.filter(|kind| kind.contains('#'));
        let known = kinds.filter_map(|kind| Some((kind.clone(), self.0.get(kind)?.kind.clone())));
        self.known().then(|| known.collect())
    }

    pub fn extent(
        &self,
        graph: &gemma::Graph,
        (id, kind): (&str, Option<&str>),
    ) -> gpui::Size<Pixels> {
        if let Some(face) = kind.and_then(|kind| self.0.get(kind)) {
            return face.size;
        }
        let height = graph.group(id).map_or(140., |group| {
            let doors = group.inputs.iter();
            let doors = doors.filter(|input| !graph.fed(group, input).is_empty());
            let ports = group.inputs.len().max(group.outputs.len());
            (layout::PORT_STEP * ports as f32).max(GROUP) + DOOR * doors.count() as f32
        });
        size(px(FALLBACK_WIDTH), px(height))
    }

    pub fn learn(self: &mut Arc<Self>, more: &Self) -> bool {
        let new = |(kind, face): &(&String, &Face)| self.0.get(*kind) != Some(*face);
        let new: Vec<_> = more.0.iter().filter(new).collect();
        let learns = !new.is_empty();
        if learns {
            let new = new
                .into_iter()
                .map(|(kind, face)| (kind.clone(), face.clone()));
            Arc::make_mut(self).0.extend(new);
        }
        learns
    }
}

pub(super) struct Plate {
    pub bounds: Bounds<Pixels>,
    pub band: Option<u32>,
    pub icon: Option<Arc<RenderImage>>,
    pub trouble: Option<u32>,
}

pub(super) struct Thread {
    pub from: Pos,
    pub to: Pos,
    pub ink: u32,
    pub strands: bool,
}

pub(super) const DULL: u32 = 0x71828a;

pub(in crate::editor) struct Glimpse {
    pub(super) plates: Vec<Plate>,
    pub(super) threads: Vec<Thread>,
}

impl Glimpse {
    pub fn of(workspace: Workspace, faces: &Faces) -> Option<Self> {
        let Workspace {
            graph, mut layout, ..
        } = workspace;
        layout.complete(&graph);
        let places = layout.places();
        let routes = graph.routes().ok()?;
        let nodes = graph
            .nodes
            .iter()
            .map(|node| (&*node.id, Some(&*node.kind)));
        let groups = graph.groups.iter().map(|group| (&*group.id, None));
        let all: Vec<_> = nodes.chain(groups).collect();
        let mut home = None;
        let mut cards = vec![];
        for _ in 0..DEEPEST {
            let inside = all.iter().filter(|(id, _)| routes.home(id) == home);
            let inside: Vec<_> = inside.copied().collect();
            if inside.is_empty() {
                break;
            }
            cards = inside;
            match cards[..] {
                [(group, None)] => home = Some(group),
                _ => break,
            }
        }
        let extent = |card: &(&str, Option<&str>)| {
            let at = places.get(card.0).copied().unwrap_or_default();
            Bounds::new(at, faces.extent(&graph, *card))
        };
        let extents: Vec<_> = cards.iter().map(extent).collect();
        let sheet = Bounds::new(Pos::default(), size(px(SHEET.0), px(SHEET.1)));
        let all = extents.iter().copied().reduce(|a, b| a.union(&b))?;
        let view = Camera::framing(all, sheet.inset(px(MARGIN)), LARGEST);
        let plates: Vec<_> = cards
            .iter()
            .zip(&extents)
            .map(|((_, kind), extent)| {
                let (band, icon) = match kind.map(|kind| faces.0.get(kind)) {
                    Some(Some(face)) => (face.kind.metadata.accent, Some(face.kind.icon.clone())),
                    Some(None) => (UNKNOWN, DIAMOND.clone()),
                    None => (IVORY, BRACKETS.clone()),
                };
                Plate {
                    bounds: Bounds::new(
                        view.project(extent.origin),
                        view.project_size(extent.size),
                    ),
                    band: Some(band),
                    icon,
                    trouble: None,
                }
            })
            .collect();

        let numbers: HashMap<&str, usize> = cards.iter().map(|(id, _)| *id).zip(0..).collect();
        let number = |end: &Endpoint| numbers.get(&*end.node).copied();
        let wires = graph.connections.iter();
        let wires = wires.filter_map(|w| {
            Some((
                (number(&w.from)?, &*w.from.port),
                (number(&w.to)?, &*w.to.port),
            ))
        });
        let wires: Vec<_> = wires.collect();
        let mut sides: HashMap<(usize, bool), Vec<(&str, Pixels)>> = HashMap::new();
        for (from, to) in &wires {
            for (own, other, input) in [(from, to, false), (to, from, true)] {
                let side = sides.entry((own.0, input)).or_default();
                if side.iter().all(|(port, _)| *port != own.1) {
                    side.push((own.1, plates[other.0].bounds.center().y));
                }
            }
        }
        for side in sides.values_mut() {
            side.sort_by_key(|(_, height)| *height);
        }
        let socket = |(card, port): &(usize, &str), input| {
            let side = &sides[&(*card, input)];
            let row = side.iter().take_while(|(other, _)| other != port).count();
            let bounds = plates[*card].bounds;
            let share = (row + 1) as f32 / (side.len() + 1) as f32;
            let x = if input { bounds.left() } else { bounds.right() };
            point(x, bounds.top() + bounds.size.height * share)
        };
        let threads: Vec<_> = wires
            .iter()
            .map(|(from, to)| Thread {
                from: socket(from, false),
                to: socket(to, true),
                ink: DULL,
                strands: false,
            })
            .collect();
        Some(Self { plates, threads })
    }

    pub(super) fn paint(&self, origin: Pos, scale: f32, least_badge: f32, pen: &mut Pen) {
        for ink in [DULL, MINT, RED] {
            for (strands, width, places) in [(false, 1.6, &[0.][..]), (true, 0.8, &[-1.4, 0., 1.4])]
            {
                let mut outline = vec![];
                let threads = self.threads.iter();
                for thread in threads.filter(|t| (t.ink, t.strands) == (ink, strands)) {
                    let bend = ((thread.to.x - thread.from.x) * 0.5).max(px(5.));
                    for &place in places {
                        let at = |p: Pos, x| (p + point(x, px(place))).map(f64::from);
                        let (from, to) = (at(thread.from, px(0.)), at(thread.to, px(0.)));
                        let (out, home) = (at(thread.from, bend), at(thread.to, -bend));
                        outline.push(Segment::MoveTo {
                            x: from.x,
                            y: from.y,
                        });
                        outline.push(Segment::CurveTo {
                            x1: out.x,
                            y1: out.y,
                            x2: home.x,
                            y2: home.y,
                            x: to.x,
                            y: to.y,
                        });
                    }
                }
                if outline.is_empty() {
                    continue;
                }
                let shape = Shape {
                    outline: Outline::Drawn(outline.into(), [scale, scale]),
                    stroke: Some(stroke(width * scale)),
                    nonzero: false,
                    color: rgb(ink).into(),
                };
                pen.shape(origin, shape);
            }
        }
        for plate in &self.plates {
            plate.paint(origin, scale, least_badge, pen);
        }
    }

    pub(super) fn show(self: &Arc<Self>) -> Part<gpui::Canvas<()>> {
        let map = self.clone();
        drawing(1., move |bounds, _, pen| map.fill(bounds, pen))
    }

    pub(super) fn fill(&self, bounds: Bounds<Pixels>, pen: &mut Pen) {
        let scale = (bounds.size.width / px(SHEET.0)).min(bounds.size.height / px(SHEET.1));
        let corner = bounds.center() - pos(SHEET.0, SHEET.1) * (scale / 2.);
        self.paint(corner, scale, LEAST_BADGE / scale, pen);
    }
}

impl Editor {
    pub(in crate::editor) fn meet_faces(&mut self) {
        let kinds = self.worker.library.iter();
        let faces = kinds.filter_map(|(key, kind)| {
            let face = Face {
                size: self.library_layouts.get(key)?.bounds.size,
                kind: kind.clone(),
            };
            Some((kind.stem.clone(), face))
        });
        self.faces = Arc::new(Faces(faces.collect()));
        self.shows_faces = true;
    }
}

impl Plate {
    fn paint(&self, origin: Pos, scale: f32, least_badge: f32, pen: &mut Pen) {
        let at = |bounds: Bounds<Pixels>| {
            Bounds::new(
                origin + bounds.origin * scale,
                bounds.size.map(|v| v * scale),
            )
        };
        let short = self.bounds.size.width.min(self.bounds.size.height);
        let radius = px(DETAIL_RADIUS).min(short * 0.25) * scale;
        if let Some(color) = self.trouble {
            let ring = at(self.bounds.dilate(px(1.6)));
            pen.quad(fill(ring, rgb(color)).corner_radii(radius + px(1.6 * scale)));
        }
        let shade = self.bounds + pos(0., 1.);
        pen.quad(fill(at(shade), rgba(0x070b0da0)).corner_radii(radius));
        let face = if self.band.is_some() {
            ramp(0xf0f1ee, 0xb3babb)
        } else {
            ramp(0x8f9a9e, 0x6c777b)
        };
        pen.quad(fill(at(self.bounds), face).corner_radii(radius));
        let mut band = self.bounds;
        band.size.height = (band.size.height * 0.28).max(px(1.8)).min(px(4.));
        if let Some(color) = self.band {
            let corners = gpui::Corners {
                top_left: radius,
                top_right: radius,
                ..Default::default()
            };
            pen.quad(fill(at(band), rgb(color)).corner_radii(corners));
        }
        if let Some(icon) = &self.icon {
            let mut room = self.bounds;
            room.origin.y = band.bottom();
            room.size.height -= band.size.height;
            let side = (room.size.width.min(room.size.height) * 0.72).min(px(BADGE));
            if side >= px(least_badge) {
                let square = |side| at(Bounds::centered_at(room.center(), size(side, side)));
                let badge = fill(square(side), rgb(0x1c2a2f)).corner_radii(side * (0.2 * scale));
                pen.quad(badge);
                pen.image(square(side * 0.7), icon.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glimpse(workspace: serde_json::Value) -> Option<Glimpse> {
        let workspace = Workspace::parse(workspace.to_string().as_bytes()).unwrap();
        Glimpse::of(workspace, &Faces::default())
    }

    #[test]
    fn a_map_shows_the_cards_of_any_file_and_goes_into_a_group_that_is_alone() {
        let kind = "nowhere#to-be-found";
        let a = serde_json::json!({"kind": kind, "at": [0, 0]});
        let b = serde_json::json!({"kind": kind, "at": [900, 40], "inputs": {"y": "a.x"}});
        let c = serde_json::json!({"kind": kind, "at": [40000, 600]});
        let map = |nodes| glimpse(serde_json::json!({"nodes": nodes})).unwrap();
        let sheet = Bounds::new(Pos::default(), size(px(SHEET.0), px(SHEET.1)));
        let all = map(serde_json::json!({"a": a, "b": b, "c": c}));
        assert_eq!(all.plates.len(), 3);
        for plate in &all.plates {
            assert!(sheet.contains(&plate.bounds.origin));
            assert!(sheet.contains(&plate.bounds.bottom_right()));
            assert!(plate.icon.is_some());
        }
        let whole = serde_json::json!({"g": {"nodes": {"a": a, "b": b, "c": c}}});
        assert_eq!(map(whole).plates.len(), 3);
        let beside = serde_json::json!({"g": {"nodes": {"a": a, "b": b}}, "c": c});
        assert_eq!(map(beside).plates.len(), 2);
        let empty = serde_json::json!({"nodes":{}});
        assert!(glimpse(empty).is_none());
    }
}
