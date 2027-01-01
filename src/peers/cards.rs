use super::{lend::Order, pump::Bell, wire};
use gemma::RemoteCards;
use quinn::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use smol::{Timer, channel::bounded, future};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

const EVERY: Duration = Duration::from_millis(160);
const CHECKS: usize = 64;
const LIMIT: usize = RemoteCards::LIMIT;
const CHUNK: usize = 16 << 10;
const RANGE: u64 = 1 << 32;
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Default, Deserialize, PartialEq, Serialize)]
struct View {
    screen: gemma::PreviewView,
    visible: Vec<String>,
    inside: BTreeSet<String>,
    inspect: Option<gemma::Connection>,
}

impl View {
    fn portion(&self, page: usize) -> Self {
        Self {
            screen: self.screen.clone(),
            visible: self.visible.clone(),
            inside: self
                .inside
                .iter()
                .skip(page * CHECKS)
                .take(CHECKS)
                .cloned()
                .collect(),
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
    Gesture(u64, Value),
}

#[derive(Deserialize, Serialize)]
enum Reply {
    Draw(u64, u64, usize, usize),
    Gesture(u64, Result<Value, String>),
}

struct Gesture {
    request: Option<Value>,
    reply: std::sync::mpsc::SyncSender<Result<Value, String>>,
}

#[derive(Default)]
struct State {
    request: Request,
    cards: RemoteCards,
    next: u64,
    pending: BTreeMap<u64, Gesture>,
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

    pub fn gesture(&self, request: Value) -> Result<Value, String> {
        let (reply, receive) = std::sync::mpsc::sync_channel(1);
        let key = {
            let mut state = self.state();
            state.next += 1;
            let key = state.next;
            state.pending.insert(
                key,
                Gesture {
                    request: Some(request),
                    reply,
                },
            );
            key
        };
        self.changed.ring();
        receive
            .recv_timeout(Duration::from_secs(2))
            .unwrap_or_else(|_| {
                self.state().pending.remove(&key);
                Err("The other computer did not answer.".into())
            })
    }

    pub fn look(
        &self,
        visible: Vec<String>,
        inside: BTreeSet<String>,
        inspect: Option<gemma::Connection>,
        screen: &gemma::PreviewView,
        cards: &mut RemoteCards,
    ) {
        if visible.is_empty() && inside.is_empty() && inspect.is_none() {
            self.hide();
            return;
        }
        let mut state = self.state();
        let old = &state.request.view;
        let mut screen = screen.clone();
        screen.faces = Value::Object(
            visible
                .iter()
                .filter_map(|id| Some((id.clone(), screen.faces.get(id)?.clone())))
                .collect(),
        )
        .into();
        let view = View {
            screen,
            visible,
            inside,
            inspect,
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

    pub async fn changed(&self) {
        self.changed.wait().await;
    }

    pub fn page(&self, revision: &mut Option<u64>) -> Vec<String> {
        let mut state = self.state();
        let mut messages = Vec::new();
        if revision.is_none() {
            state.request.base = NEXT.fetch_add(1, Ordering::Relaxed) * RANGE;
            state.cards = RemoteCards::default();
        }
        let request = &state.request;
        if revision.replace(request.revision) != Some(request.revision) {
            let view = &request.view;
            let mut screen = serde_json::to_value(&view.screen).unwrap();
            screen["peer"] = request.base.into();
            screen["pixels"] = ((LIMIT - 2 * RemoteCards::BUDGET) / 4).into();
            screen["rate"] = Value::Null;
            messages.push(serde_json::json!({
                "watch":request.revision, "screen": screen, "visible":view.visible, "inside":view.inside,
                "inspect":view.inspect
            }).to_string());
        }
        for (key, pending) in &mut state.pending {
            if let Some(mut request) = pending.request.take() {
                if let Some(place) = request.get_mut(4) {
                    *place = Value::Null;
                }
                messages.push(serde_json::json!({"gesture": key, "request": request}).to_string());
            }
        }
        messages
    }

    pub fn answer(&self, key: u64, result: Result<Value, String>) {
        if let Some(gesture) = self.state().pending.remove(&key) {
            let _ = gesture.reply.try_send(result);
        }
    }

    pub fn pictured(&self, revision: u64, bytes: &[u8]) -> bool {
        let mut state = self.state();
        if state.request.revision != revision {
            return false;
        }
        let State { request, cards, .. } = &mut *state;
        let view = &request.view;
        cards
            .apply(bytes, &view.visible, &view.inside, view.inspect.as_ref())
            .is_some()
    }

    pub async fn watch(&self, line: &Connection, tell: impl Fn()) -> Option<()> {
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
                let gestures: Vec<_> = self
                    .state()
                    .pending
                    .iter_mut()
                    .filter_map(|(&key, gesture)| {
                        Some(Message::Gesture(key, gesture.request.take()?))
                    })
                    .collect();
                for gesture in gestures {
                    wire::say(&mut send, &gesture).await?;
                }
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
                let (revision, serial, size, raw) = match wire::read(&mut read, LIMIT).await? {
                    Reply::Gesture(key, result) => {
                        if let Some(gesture) = self.state().pending.remove(&key) {
                            let _ = gesture.reply.try_send(result);
                        }
                        continue;
                    }
                    Reply::Draw(revision, serial, size, raw) => (revision, serial, size, raw),
                };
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
                    state.request.revision += 1;
                }
                state.request.received = serial;
                drop(state);
                tell();
                self.changed.ring();
            }
        };
        let result = future::or(asks, replies).await;
        self.state().pending.clear();
        result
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
        let mut turn = 0;
        let mut page = 0;
        let mut next_draw = Instant::now();
        loop {
            let request = if current.view.empty() || serial != current.received {
                Some(news.recv().await.ok()?)
            } else {
                future::or(async { news.recv().await.ok() }, async {
                    Timer::at(next_draw).await;
                    None
                })
                .await
            };
            if let Some(message) = request {
                match message {
                    Message::Gesture(key, request) => {
                        let (reply, answer) = bounded(1);
                        tell(Order::Look(Box::new(move |live| {
                            let _ = reply.try_send(live.card_gesture(request));
                        })));
                        wire::say(&mut send, &Reply::Gesture(key, answer.recv().await.ok()?))
                            .await?;
                        next_draw = Instant::now();
                    }
                    Message::Seen(received) => current.received = received,
                    Message::Watch(request) => {
                        if request.applied != serial || request.revision != current.revision + 1 {
                            before = RemoteCards::default();
                        } else {
                            let view = &request.view;
                            before.retain(&view.visible, &view.inside, view.inspect.as_ref());
                        }
                        current = *request;
                        next_draw = Instant::now();
                    }
                }
                continue;
            }
            let pages = current.view.inside.len().div_ceil(CHECKS).max(1);
            page %= pages;
            let view = current.view.portion(page);
            let checked = view.inside.clone();
            page += 1;
            let base = current.base;
            let (post, answer) = bounded(1);
            tell(Order::Look(Box::new(move |live| {
                let cards = live.send_cards(
                    &view.visible,
                    &view.inside,
                    view.inspect.as_ref(),
                    base,
                    view.screen,
                );
                let _ = post.try_send(cards);
            })));
            next_draw = Instant::now() + EVERY / pages.min(8) as u32;
            if let Ok(Some(mut next)) = answer.recv().await {
                next.complete(&before, &checked);
                next.fit(&before, &mut turn, RemoteCards::BUDGET, LIMIT);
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
                    wire::say(
                        &mut send,
                        &Reply::Draw(current.revision, serial, data.len(), raw),
                    )
                    .await?;
                    for chunk in data.chunks(CHUNK) {
                        send.write_all(chunk).await.ok()?;
                        if chunk.len() == CHUNK {
                            Timer::after(Duration::from_millis(32)).await;
                        }
                    }
                    before = next;
                }
            }
        }
    };
    future::or(reads, writes).await
}
