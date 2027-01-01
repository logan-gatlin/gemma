pub(super) mod layers;

use super::*;
use gpui::AppContext as _;
use layers::{Card, Diagram, Wire};

impl From<Bounds<Pixels>> for Card {
    fn from(bounds: Bounds<Pixels>) -> Self {
        Self {
            x: bounds.left().into(),
            y: bounds.top().into(),
            w: bounds.size.width.into(),
            h: bounds.size.height.into(),
        }
    }
}

struct Many {
    connections: gemma::SharedList<gemma::Connection>,
    hosts: HashMap<String, usize>,
}

pub(super) struct Drawing {
    pub ids: Vec<String>,
    pub graph: Diagram,
    many: Option<Many>,
}

impl Drawing {
    pub fn arrange(mut self) -> Vec<Card> {
        if let Some(many) = self.many {
            let cards = &self.graph.cards;
            self.graph
                .wires
                .extend(many.connections.iter().filter_map(|wire| {
                    let from = *many.hosts.get(&wire.from.node)?;
                    let to = *many.hosts.get(&wire.to.node)?;
                    (from != to).then_some(Wire {
                        from,
                        to,
                        out: cards[from].h * 0.5,
                        input: cards[to].h * 0.5,
                        late: wire.late,
                        wireless: false,
                    })
                }));
        }
        self.graph.arrange();
        self.graph.cards
    }
}

impl Editor {
    pub(super) fn diagram(&self, selected: Option<&[String]>, mut cards: Vec<Card>) -> Drawing {
        let start = cards.len();
        let snapshot = &self.worker.snapshot;
        let canvas = self
            .canvas_cards()
            .filter(|id| self.positions.contains_key(*id) && self.layouts.contains_key(*id));
        let (mut ids, fixed): (Vec<_>, Vec<_>) = canvas
            .map(str::to_owned)
            .partition(|id| selected.is_none_or(|cards| cards.contains(id)));
        let moving = ids.len() + start;
        ids.extend(fixed);
        let index: HashMap<_, _> = ids
            .iter()
            .enumerate()
            .map(|(i, id)| (id.as_str(), i + start))
            .collect();
        let find = |id: &str| {
            index
                .get(snapshot.ancestors(id).last().unwrap_or(id))
                .copied()
        };
        cards.extend(
            ids.iter()
                .map(|id| Card::from(self.footprint_of(id).unwrap())),
        );
        let socket = |end: &Endpoint, input| {
            let i = find(&end.node)?;
            let id = &ids[i - start];
            let y = self.socket_point(end, input)?.y - self.seen_at(id)?.y + self.positions[id].y;
            Some((i, f32::from(y) - cards[i].y))
        };
        let wired = snapshot.graph.connections.iter().filter_map(|wire| {
            let (from, out) = socket(&wire.from, false)?;
            let (to, input) = socket(&wire.to, true)?;
            (from != to).then_some(Wire {
                from,
                to,
                out,
                input,
                late: wire.late,
                wireless: false,
            })
        });
        let calls = snapshot.graph.calls(&snapshot.interfaces);
        let wireless = calls.into_iter().filter_map(|[sender, receiver]| {
            let from = find(self.holder(sender))?;
            let to = find(self.holder(receiver))?;
            (from != to).then_some(Wire {
                from,
                to,
                out: cards[from].h * 0.5,
                input: cards[to].h * 0.5,
                late: false,
                wireless: true,
            })
        });
        let many = (snapshot.graph.connections.len() > layers::DETAIL).then(|| {
            let mut hosts = ids
                .iter()
                .cloned()
                .enumerate()
                .map(|(i, id)| (id, i + start))
                .collect::<HashMap<_, _>>();
            for id in snapshot.parents.keys() {
                if let Some(i) = find(id) {
                    hosts.insert(id.clone(), i);
                }
            }
            Many {
                connections: snapshot.graph.connections.clone(),
                hosts,
            }
        });
        let wires = if many.is_some() {
            wireless.collect()
        } else {
            wired.chain(wireless).collect()
        };
        Drawing {
            ids,
            graph: Diagram {
                cards,
                wires,
                moving,
            },
            many,
        }
    }

    pub(super) fn untangle(&mut self, selected: Option<Vec<String>>, cx: &mut Context<Self>) {
        let drawing = self.diagram(selected.as_deref(), vec![]);
        let n = drawing.graph.moving;
        if n == 0 {
            return;
        }
        let file = self.file().map(std::path::Path::to_owned);
        let group = self.open_group().map(str::to_owned);
        let revision = |editor: &Self| {
            (
                editor.positions.edits(),
                editor.layouts.edits(),
                editor.worker.graph_edits,
            )
        };
        let before = revision(self);
        let places = drawing
            .ids
            .iter()
            .take(n)
            .map(|id| {
                let at = self.positions[id];
                let origin = self.layouts[id].footprint().origin;
                (id.clone(), at, origin)
            })
            .collect::<Vec<_>>();
        let task = cx.background_spawn(async move {
            let targets = places
                .into_iter()
                .zip(drawing.arrange())
                .map(|((id, at, origin), card)| (id, at, pos(card.x, card.y) - origin))
                .collect::<Vec<_>>();
            let by = placement::within(targets.iter().map(|t| t.2), Pos::default());
            targets
                .into_iter()
                .filter_map(|(id, at, target)| {
                    let limit = px(gemma::Sheet::REACH as f32);
                    let target = (target + by).map(|v| v.clamp(-limit, limit));
                    ((target - at).magnitude() > 0.01).then_some((id, target))
                })
                .collect::<Vec<_>>()
        });
        self.untangling = Some(cx.spawn(async move |this, cx| {
            let moves = task.await;
            while this
                .read_with(cx, |editor, _| {
                    editor.drag.is_some() || editor.wire_source.is_some()
                })
                .unwrap_or(false)
            {
                cx.background_executor().timer(ways::FRAME).await;
            }
            let _ = this.update(cx, |editor, cx| {
                editor.untangling = None;
                if file.as_deref() != editor.file() || group.as_deref() != editor.open_group() {
                    return;
                }
                if before != revision(editor) {
                    editor.untangle(selected, cx);
                    return;
                }
                if moves.is_empty() {
                    return;
                }
                editor.record_step("untangle");
                let camera = editor.destination();
                let view = editor.viewport.size();
                let mut seen = editor.cards_seen();
                let partial = seen.is_empty();
                if partial && let Some(view) = view {
                    let area = camera.unproject_bounds(placement::window(view));
                    seen = editor
                        .canvas_cards()
                        .filter(|id| {
                            editor
                                .card_extent(id)
                                .is_some_and(|room| room.intersects(&area))
                        })
                        .map(str::to_owned)
                        .collect();
                    if seen.is_empty() {
                        seen.extend(moves.iter().map(|(id, _)| id.clone()));
                    }
                }
                for (id, target) in moves {
                    let at = editor.positions.get_mut(&id).unwrap();
                    editor.afloat.entry(id).or_insert_with(|| Flight::from(*at));
                    *at = target;
                }
                let rooms = seen
                    .iter()
                    .filter_map(|id| {
                        Some(editor.layouts.get(id)?.bounds + *editor.positions.get(id)?)
                    })
                    .collect::<Vec<_>>();
                if let Some(view) = view
                    && (!partial || !camera.sees_enough(&rooms, view))
                    && let Some(cards) = rooms.into_iter().reduce(|a, b| a.union(&b))
                {
                    editor.reveal(cards, view);
                    editor
                        .history
                        .looked(editor.worker.step(), camera, editor.destination());
                }
                editor.save_workspace(cx);
                cx.notify();
            });
        }));
    }
}
