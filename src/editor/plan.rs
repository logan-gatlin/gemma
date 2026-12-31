use super::{gather::End, *};
use std::{
    cell::OnceCell,
    ops::{Deref, DerefMut},
    rc::Rc,
};

#[derive(Default)]
pub struct Tracked<T> {
    held: T,
    edits: u64,
}

impl<T> Tracked<T> {
    pub const fn edits(&self) -> u64 {
        self.edits
    }
}

impl<T> Tracked<T> {
    pub fn quietly(&mut self) -> &mut T {
        &mut self.held
    }
}

impl<V> Tracked<HashMap<String, V>> {
    pub fn keep(&mut self, stays: impl Fn(&String) -> bool) {
        if !self.held.keys().all(&stays) {
            self.retain(|id, _| stays(id));
        }
    }
}

impl Tracked<Vec<String>> {
    pub fn keep(&mut self, stays: impl Fn(&String) -> bool) {
        if !self.held.iter().all(&stays) {
            self.retain(stays);
        }
    }
}

impl<T> Deref for Tracked<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.held
    }
}

impl<T> DerefMut for Tracked<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.edits += 1;
        &mut self.held
    }
}

#[derive(Default, PartialEq)]
struct Source {
    edits: [u64; 6],
    open: Option<String>,
}

#[derive(Clone)]
pub(super) struct Placed {
    pub card: usize,
    pub at: Pos,
    pub extent: Bounds<Pixels>,
    pub footprint: Bounds<Pixels>,
}

#[derive(Clone)]
pub(super) struct Strung {
    pub wire: usize,
    pub cards: Option<[usize; 2]>,
    pub reach: Bounds<Pixels>,
    ends: OnceCell<[End; 2]>,
}

impl Placed {
    fn new(card: usize, layout: &CardLayout, pose: slots::Pose) -> Self {
        Self {
            card,
            at: pose.at,
            extent: pose.bounds(layout.bounds),
            footprint: pose.bounds(layout.footprint()),
        }
    }
}

impl Strung {
    pub fn ends(&self, editor: &Editor) -> [End; 2] {
        let wire = &editor.worker.snapshot.graph.connections[self.wire];
        *self.ends.get_or_init(|| editor.wire_ends(wire))
    }
}

#[derive(Default)]
pub(super) struct Plan {
    source: Source,
    pub cards: Vec<Placed>,
    pub cables: Vec<Strung>,
}

impl Plan {
    pub const MARGIN: Pixels = px(160.);
}

impl Editor {
    pub(super) fn plan(&self) -> Rc<Plan> {
        let edits = [
            self.positions.edits,
            self.afloat.edits,
            self.layouts.edits,
            self.glides.edits,
            self.order.edits,
            self.worker.graph_edits,
        ];
        let mut kept = self.canvas.plan().borrow_mut();
        let open = self.open_group();
        if kept.source.edits != edits || kept.source.open.as_deref() != open {
            let source = Source {
                edits,
                open: open.map(str::to_owned),
            };
            let moved = self.moved(&kept, &source);
            *kept = Rc::new(moved.unwrap_or_else(|| self.survey(source)));
        }
        kept.clone()
    }

    fn moved(&self, old: &Plan, source: &Source) -> Option<Plan> {
        if !self.worker.snapshot.parents.is_empty()
            || old.source.edits[2..] != source.edits[2..]
            || old.source.open != source.open
        {
            return None;
        }
        let cards = old.cards.iter().map(|card| {
            let id = &self.order[card.card];
            let at = self.seen_at(id)?;
            if at == card.at {
                return Some(card.clone());
            }
            Some(Placed::new(card.card, self.shown(id)?, self.pose(id)?))
        });
        let cards: Vec<_> = cards.collect::<Option<_>>()?;
        let cables = old.cables.iter().map(|cable| {
            let ends = cable.cards?;
            if ends.iter().all(|&end| cards[end].at == old.cards[end].at) {
                return Some(cable.clone());
            }
            let [from, to] = ends.map(|end| cards[end].extent);
            Some(Strung {
                wire: cable.wire,
                cards: cable.cards,
                reach: from.union(&to),
                ends: OnceCell::new(),
            })
        });
        Some(Plan {
            cables: cables.collect::<Option<_>>()?,
            cards,
            source: Source {
                edits: source.edits,
                open: source.open.clone(),
            },
        })
    }

    fn survey(&self, source: Source) -> Plan {
        let cards = self.order.iter().enumerate();
        let cards = cards.filter(|(_, id)| self.here(id)).filter_map(|(i, id)| {
            let pose = self.pose(id)?;
            pose.visible
                .then_some(Placed::new(i, self.shown(id)?, pose))
        });
        let mut cards: Vec<_> = cards.collect();
        let snapshot = &self.worker.snapshot;
        if !snapshot.parents.is_empty() {
            cards.sort_by_cached_key(|card| snapshot.ancestors(&self.order[card.card]).count());
        }
        let places = cards.iter().enumerate();
        let places = places.map(|(place, card)| (self.order[card.card].as_str(), place));
        let places: HashMap<_, _> = places.collect();
        let cables = self.worker.snapshot.graph.connections.iter().enumerate();
        let cables = cables.filter(|(_, wire)| self.here(&wire.to.node));
        let cables = cables.filter_map(|(i, wire)| {
            let extent =
                |end: &Endpoint| Some(self.pose(&end.node)?.bounds(self.shown(&end.node)?.bounds));
            let [from, to] = [&wire.from, &wire.to].map(extent);
            let cards = [&wire.from, &wire.to].map(|end| places.get(end.node.as_str()).copied());
            Some(Strung {
                wire: i,
                cards: cards[0].zip(cards[1]).map(<[usize; 2]>::from),
                reach: from?.union(&to?),
                ends: OnceCell::new(),
            })
        });
        Plan {
            cables: cables.collect(),
            cards,
            source,
        }
    }
}
