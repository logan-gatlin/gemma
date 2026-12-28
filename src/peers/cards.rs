use super::{lend::Order, pump::Bell, wire};
use gemma::{LiveGraph, RemoteCards};
use quinn::Connection;
use serde::{Deserialize, Serialize};
use smol::{Timer, channel::bounded, future};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

const EVERY: Duration = Duration::from_millis(160);
const SLICE: usize = 4;
const CHECKS: usize = 64;
const LIMIT: usize = 2 << 20;
const CHUNK: usize = 16 << 10;
const RANGE: u64 = 1 << 32;

#[derive(Clone, Default, Deserialize, PartialEq, Serialize)]
struct View {
    visible: Vec<String>,
    inside: BTreeSet<String>,
    picks: Vec<usize>,
    inspect: Option<gemma::Connection>,
    asks: BTreeMap<String, BTreeSet<String>>,
}

impl View {
    fn portion(&self, page: usize) -> Self {
        let visible = self
            .visible
            .iter()
            .skip(page * SLICE)
            .take(SLICE)
            .cloned()
            .collect::<Vec<_>>();
        let asks = visible
            .iter()
            .filter_map(|id| self.asks.get(id).map(|names| (id.clone(), names.clone())))
            .collect();
        Self {
            visible,
            asks,
            inside: self
                .inside
                .iter()
                .skip(page * CHECKS)
                .take(CHECKS)
                .cloned()
                .collect(),
            picks: self.picks.clone(),
            inspect: self.inspect.clone(),
        }
    }

    fn empty(&self) -> bool {
        self.visible.is_empty() && self.inside.is_empty() && self.inspect.is_none()
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct Request {
    revision: u64,
    view: View,
    received: u64,
    applied: u64,
    base: u64,
}

#[derive(Deserialize, Serialize)]
enum Message {
    Watch(Box<Request>),
    Seen(u64),
}

#[derive(Default)]
struct State {
    request: Request,
    cards: RemoteCards,
}

#[derive(Default)]
pub struct Lens {
    state: Mutex<State>,
    changed: Bell,
}

impl Lens {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn hide(&self) {
        let mut state = self.state();
        if !state.request.view.empty() {
            state.request.view = View::default();
            state.cards = RemoteCards::default();
            state.request.revision += 1;
            self.changed.ring();
        }
    }

    pub fn look(
        &self,
        live: &LiveGraph,
        visible: Vec<String>,
        inside: BTreeSet<String>,
        inspect: Option<gemma::Connection>,
        picks: &[usize],
        cards: &mut RemoteCards,
    ) {
        if visible.is_empty() && inside.is_empty() && inspect.is_none() {
            self.hide();
            return;
        }
        let mut state = self.state();
        let old = &state.request.view;
        let mut asks = old.asks.clone();
        asks.retain(|id, _| visible.contains(id));
        for (id, names) in live.card_requests() {
            if visible.contains(&id) {
                asks.entry(id).or_default().extend(names);
            }
        }
        let view = View {
            visible,
            inside,
            inspect,
            picks: picks.to_vec(),
            asks,
        };
        if old != &view {
            state
                .cards
                .retain(&view.visible, &view.inside, view.inspect.as_ref());
            state.request.view = view;
            state.request.revision += 1;
            self.changed.ring();
        }
        cards.extend(&state.cards);
    }

    pub async fn watch(&self, line: &Connection, tell: impl Fn()) -> Option<()> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let (mut send, mut read) = line.open_bi().await.ok()?;
        {
            let mut state = self.state();
            state.request.base = NEXT.fetch_add(1, Ordering::Relaxed) * RANGE;
            state.request.received = 0;
            state.request.applied = 0;
            state.cards = RemoteCards::default();
            if !state.request.view.empty() {
                self.changed.ring();
            }
        }
        let asks = async {
            let mut revision = None;
            loop {
                self.changed.wait().await;
                let message = {
                    let state = self.state();
                    let request = &state.request;
                    if revision.replace(request.revision) == Some(request.revision) {
                        Message::Seen(request.received)
                    } else {
                        Message::Watch(Box::new(request.clone()))
                    }
                };
                wire::say(&mut send, &message).await?;
            }
        };
        let replies = async {
            loop {
                let (revision, serial, size, raw): (u64, u64, usize, usize) =
                    wire::read(&mut read, 128).await?;
                if size > LIMIT || raw > LIMIT || raw < size {
                    return None;
                }
                let mut data = wire::take(&mut read, size).await?;
                if size != raw {
                    data = smol::unblock(move || zstd::bulk::decompress(&data, raw))
                        .await
                        .ok()?;
                    if data.len() != raw {
                        return None;
                    }
                }
                let (mut next, view) = {
                    let state = self.state();
                    (state.cards.clone(), state.request.view.clone())
                };
                let applied = next.apply(&data, &view.visible, &view.inside, view.inspect.as_ref());
                let mut state = self.state();
                if state.request.revision == revision {
                    applied?;
                    state.cards = next;
                    state.request.applied = serial;
                } else {
                    state.cards = RemoteCards::default();
                    state.request.revision += 1;
                }
                state.request.received = serial;
                drop(state);
                tell();
                self.changed.ring();
            }
        };
        future::or(asks, replies).await
    }
}

pub async fn send(line: &Connection, tell: impl Fn(Order)) -> Option<()> {
    let (mut send, mut read) = line.accept_bi().await.ok()?;
    send.set_priority(-2).ok()?;
    let (updates, news) = bounded(1);
    let reads = async {
        while let Some(request) = wire::read::<Message>(&mut read, 1 << 20).await {
            updates.send(request).await.ok()?;
        }
        None
    };
    let writes = async {
        let mut before = RemoteCards::default();
        let mut current = Request::default();
        let mut serial = 0;
        let mut last = 0;
        let mut turn = 0;
        let mut page = 0;
        loop {
            let request = if current.view.empty() || serial != current.received {
                Some(news.recv().await.ok()?)
            } else {
                news.try_recv().ok()
            };
            if let Some(message) = request {
                match message {
                    Message::Seen(received) => current.received = received,
                    Message::Watch(request) => {
                        if request.applied != serial || request.revision != current.revision + 1 {
                            before = RemoteCards::default();
                        } else {
                            let view = &request.view;
                            before.retain(&view.visible, &view.inside, view.inspect.as_ref());
                        }
                        current = *request;
                    }
                }
                continue;
            }
            let pages = current
                .view
                .visible
                .len()
                .div_ceil(SLICE)
                .max(current.view.inside.len().div_ceil(CHECKS))
                .max(1);
            page %= pages;
            let view = current.view.portion(page);
            let checked = view.inside.clone();
            page += 1;
            last = last.max(current.base);
            let (post, answer) = bounded(1);
            tell(Order::Look(Box::new(move |live| {
                live.pick(view.picks);
                let asks = view
                    .asks
                    .into_iter()
                    .map(|(id, names)| (id, names.into_iter().collect()))
                    .collect();
                let cards = live.send_cards(
                    &view.visible,
                    &view.inside,
                    view.inspect.as_ref(),
                    asks,
                    last,
                );
                let _ = post.try_send(cards);
            })));
            let timer = Timer::after(EVERY / pages.min(8) as u32);
            if let Ok(Some(mut next)) = answer.recv().await {
                last = last.max(next.last());
                next.complete(&before, &checked);
                next.fit(&before, &mut turn, 96 << 10, LIMIT);
                if let Some(data) = next.changes(&before).filter(|data| data.len() <= LIMIT) {
                    serial += 1;
                    let raw = data.len();
                    let data = if raw > CHUNK {
                        smol::unblock(move || {
                            zstd::bulk::compress(&data, 1)
                                .ok()
                                .filter(|packed| packed.len() < raw)
                                .unwrap_or(data)
                        })
                        .await
                    } else {
                        data
                    };
                    wire::say(&mut send, &(current.revision, serial, data.len(), raw)).await?;
                    for chunk in data.chunks(CHUNK) {
                        send.write_all(chunk).await.ok()?;
                        if chunk.len() == CHUNK {
                            Timer::after(Duration::from_millis(32)).await;
                        }
                    }
                    before = next;
                }
            }
            timer.await;
        }
    };
    future::or(reads, writes).await
}
