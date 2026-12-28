use super::{
    instruments::{DETAIL_RADIUS, IVORY, MINT, RED, ramp},
    marks::{Outline, Pen, Shape, stroke},
    *,
};
use crate::editor::catalog::{Library, NodeKind};
use gpui::RenderImage;
use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
    sync::{Arc, LazyLock, Weak},
};
use svgtypes::SimplePathSegment as Segment;

const BADGE: f32 = 56.;
pub(super) const LEAST_BADGE: f32 = 5.;
const GROUP: f32 = 167.;
const DOOR: f32 = 47.;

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

struct Revision {
    kind: Weak<NodeKind>,
    size: gpui::Size<Pixels>,
}

impl Hash for Revision {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.kind.as_ptr().hash(state);
        self.size.hash(state);
    }
}

#[derive(Hash)]
pub(in crate::editor) struct Revisions(BTreeMap<String, Option<Revision>>);

impl Revisions {
    pub(super) fn current(&self, faces: &Faces) -> bool {
        self.0.iter().all(|(name, old)| {
            let old = old.as_ref().map(|r| (r.kind.as_ptr(), r.size));
            let now = faces.0.get(name).map(|f| (Arc::as_ptr(&f.kind), f.size));
            old == now
        })
    }
}

impl Faces {
    pub fn revisions(&self, graph: &gemma::Graph) -> Revisions {
        let mut used = BTreeMap::new();
        for node in &graph.nodes {
            used.entry(node.kind.clone()).or_insert_with(|| {
                self.0.get(&node.kind).map(|face| Revision {
                    kind: Arc::downgrade(&face.kind),
                    size: face.size,
                })
            });
        }
        Revisions(used)
    }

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
