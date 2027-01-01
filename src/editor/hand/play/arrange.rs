use super::*;
use crate::editor::hand::queue::Step;
use crate::editor::{
    row_of, snap_to_grid,
    untangle::{
        Drawing,
        layers::{Card, Wire},
    },
};
use gpui::AppContext as _;
use std::collections::{HashMap, HashSet};

impl Player {
    pub(super) async fn planned(&mut self) -> Does<Option<Pos>> {
        let step = self.step.clone().ok_or(Stop::Halt)?;
        let task = self.with(|tabs, cx| {
            let (batch, start) = tabs.hand.queue.seat(&step)?;
            let steps = &tabs.hand.queue.batches[batch].steps[start..];
            let (drawing, origin) = tabs.front.read(cx).planned(steps)?;
            Some(cx.background_spawn(async move {
                let card = drawing.arrange()[0];
                let at = snap_to_grid(pos(card.x, card.y) - origin);
                placement::within(std::iter::once(Pos::default()), at)
            }))
        })?;
        Ok(match task {
            Some(task) => Some(task.await),
            None => None,
        })
    }
}

impl Editor {
    fn planned(&self, steps: &[Step]) -> Option<(Drawing, Pos)> {
        let Deed::Place { name, kind, .. } = &steps.first()?.deed else {
            return None;
        };
        let mut links = HashMap::<&str, Vec<&str>>::new();
        let mut connections = vec![];
        for step in steps {
            if let Deed::Connect { from, to } = &step.deed {
                connections.push((from, to));
                for (a, b) in [(from, to), (to, from)] {
                    if a.card.id.is_none() {
                        links.entry(&a.card.name).or_default().push(&b.card.name);
                    }
                }
            }
        }
        if !links.contains_key(name.as_str()) {
            return None;
        }
        let mut names = HashSet::new();
        let mut open = vec![name.as_str()];
        while let Some(next) = open.pop() {
            if names.insert(next)
                && let Some(others) = links.get(next)
            {
                open.extend(others);
            }
        }
        let center = self
            .destination()
            .unproject(placement::window(self.viewport.size()?).center());
        let mut upcoming = vec![];
        let mut placed = HashMap::new();
        for step in steps {
            if let Deed::Place {
                name,
                kind,
                beside,
                into: None,
                ..
            } = &step.deed
            {
                let fixed = beside.as_ref().and_then(|(side, other)| {
                    let anchor = match &other.id {
                        Some(id) => self.beside_bounds(id)?,
                        None => *placed.get(&other.name)?,
                    };
                    let (_, room) = self.shape_of(kind, None);
                    Some(room + self.block_beside(room, anchor, *side))
                });
                if let Some(room) = fixed {
                    placed.insert(name, room);
                }
                if names.contains(name.as_str()) {
                    upcoming.push((name, kind, fixed));
                }
            }
        }
        upcoming.sort_by_key(|(_, _, fixed)| fixed.is_some());
        let moving = upcoming
            .iter()
            .take_while(|(_, _, fixed)| fixed.is_none())
            .count();
        let mut cards = vec![];
        let mut future = HashMap::new();
        for (name, kind, fixed) in upcoming {
            let layout = self.library_layouts.get(kind)?;
            let room = layout.footprint();
            let card = Card::from(fixed.unwrap_or_else(|| room + (center - room.center())));
            future.insert(
                name,
                (
                    cards.len(),
                    layout,
                    &self.worker.library.get(kind)?.interface,
                ),
            );
            cards.push(card);
        }
        let start = cards.len();
        let mut drawing = self.diagram(Some(&[]), cards);
        let diagram = &mut drawing.graph;
        diagram.moving = moving;
        let fixed: HashMap<_, _> = drawing
            .ids
            .iter()
            .enumerate()
            .map(|(i, id)| (id.as_str(), i + start))
            .collect();
        let socket = |spot: &Spot, input| {
            if let Some(end) = spot.end() {
                let host = self
                    .worker
                    .snapshot
                    .ancestors(&end.node)
                    .last()
                    .unwrap_or(&end.node);
                let i = *fixed.get(host)?;
                let y = self.socket_point(&end, input)?.y
                    - self.seen_at(host)?.y
                    - self.layouts[host].footprint().top();
                Some((i, f32::from(y)))
            } else {
                let &(i, layout, spec) = future.get(&spot.card.name)?;
                let seat =
                    row_of(spec, spot.key(), input).and_then(|row| layout.ports.seat(input, row));
                let y = seat.map_or(diagram.cards[i].h * 0.5, |seat| {
                    f32::from(seat.at.y - layout.footprint().top())
                });
                Some((i, y))
            }
        };
        for (a, b) in connections {
            if let (Some((from, out)), Some((to, input))) = (socket(a, false), socket(b, true))
                && from != to
                && from.min(to) < diagram.moving
            {
                diagram.wires.push(Wire {
                    from,
                    to,
                    out,
                    input,
                    late: false,
                    wireless: false,
                });
            }
        }
        if !diagram.wires.iter().any(|w| w.from == 0 || w.to == 0) {
            return None;
        }
        let origin = self.library_layouts.get(kind)?.footprint().origin;
        Some((drawing, origin))
    }
}
