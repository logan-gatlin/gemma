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

pub(super) struct Placed {
    pub card: usize,
    pub extent: Bounds<Pixels>,
    pub footprint: Bounds<Pixels>,
}

pub(super) struct Strung {
    pub wire: usize,
    pub reach: Bounds<Pixels>,
    ends: OnceCell<[End; 2]>,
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
            self.worker.snapshot.edits,
        ];
        let mut kept = self.canvas.plan().borrow_mut();
        let open = self.open_group();
        if kept.source.edits != edits || kept.source.open.as_deref() != open {
            let open = open.map(str::to_owned);
            *kept = Rc::new(self.survey(Source { edits, open }));
        }
        kept.clone()
    }

    fn survey(&self, source: Source) -> Plan {
        let cards = self.order.iter().enumerate();
        let cards = cards.filter(|(_, id)| self.here(id)).filter_map(|(i, id)| {
            let (layout, at) = (self.shown(id)?, self.seen_at(id)?);
            Some(Placed {
                card: i,
                extent: layout.bounds + at,
                footprint: layout.footprint() + at,
            })
        });
        let cables = self.worker.snapshot.graph.connections.iter().enumerate();
        let cables = cables.filter(|(_, wire)| self.here(&wire.to.node));
        let cables = cables.filter_map(|(i, wire)| {
            let extent =
                |end: &Endpoint| Some(self.shown(&end.node)?.bounds + self.seen_at(&end.node)?);
            let [from, to] = [&wire.from, &wire.to].map(extent);
            Some(Strung {
                wire: i,
                reach: from?.union(&to?),
                ends: OnceCell::new(),
            })
        });
        Plan {
            cards: cards.collect(),
            cables: cables.collect(),
            source,
        }
    }
}
