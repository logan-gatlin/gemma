use super::{
    Ferry, Key, Order,
    book::{Book, Handoff, guests},
    ferry::generation,
    find,
    key::Own,
    lead::{locate, reach, within},
    pump::Bell,
    wire::{self, Word, name, plain, say},
};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use quinn::{Connection, Endpoint, RecvStream, SendStream};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::value::RawValue;
use smol::{
    Timer,
    channel::{Receiver, Sender, bounded},
    future,
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    net::SocketAddr,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

const LIMIT: usize = 12 << 20;
const WAIT: Duration = Duration::from_secs(5);
const EVERY: Duration = Duration::from_millis(160);
pub const IDLE: &str = "Waiting for the editor to start this show again.";
pub const ENDED: &str = "Sharing has ended.";
const LARGE: &str = "This show is too large to watch.";
const LOST: &str = "Cannot reach this computer. Trying again…";
const DENIED: &str = "This computer has not allowed you to watch.";
type Look = Arc<dyn Fn(Order) + Send + Sync>;
type Notice = Arc<dyn Fn() + Send + Sync>;
pub type Holder = Option<(String, u32)>;
pub type Target = (Key, SocketAddr);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn pack(value: &impl Serialize) -> Option<String> {
    let raw = serde_json::to_vec(value).ok()?;
    if raw.len() > LIMIT {
        return None;
    }
    let packed = zstd::bulk::compress(&raw, 1).ok()?;
    (packed.len() <= (8 << 20)).then(|| BASE64_STANDARD.encode(packed))
}

fn unpack<T: DeserializeOwned>(text: &str) -> Option<T> {
    let packed = BASE64_STANDARD.decode(text).ok()?;
    serde_json::from_slice(&zstd::bulk::decompress(&packed, LIMIT).ok()?).ok()
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Visit {
    Show(Option<u64>),
    Cards,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub number: u64,
    pub target: Option<Target>,
}

impl Route {
    pub fn from(handoff: &Handoff) -> Self {
        let target = handoff.home.and_then(|key| {
            Book::read()
                .ok()?
                .machines
                .get(&key)
                .map(|machine| (key, machine.place))
        });
        Self {
            number: handoff.number.saturating_sub(u64::from(handoff.pending())),
            target,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Invitation {
    pub id: u64,
    pub route: Route,
    allowed: BTreeMap<Key, String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Show {
    pub invite: Invitation,
    pub revision: u64,
    pub title: String,
    pub holder: Holder,
    graph: Option<Arc<str>>,
    owners: BTreeMap<String, String>,
}

#[derive(Default)]
pub struct Station {
    movies: Arc<super::video::Movies>,
    show: Mutex<Option<Arc<Show>>>,
    active: std::sync::atomic::AtomicBool,
    ended: Mutex<Option<u64>>,
    viewers: Mutex<BTreeMap<usize, String>>,
    look: Mutex<Option<Look>>,
}

impl Station {
    pub fn latest(&self) -> Option<Arc<Show>> {
        lock(&self.show).clone()
    }

    pub fn set(&self, show: Option<Arc<Show>>) {
        if show.is_none() {
            self.movies.clear();
        }
        self.active
            .store(show.is_some(), std::sync::atomic::Ordering::Release);
        *lock(&self.show) = show
    }

    pub fn route(&self, route: Route) -> bool {
        let mut current = lock(&self.show);
        let Some(show) = current.as_mut() else {
            return false;
        };
        if show.invite.route == route || show.invite.route.number > route.number {
            return false;
        }
        let show = Arc::make_mut(show);
        show.invite.route = route;
        if show.revision != 0 {
            show.revision = generation();
        }
        true
    }

    pub fn retire(&self, route: Route) {
        if let Some(show) = self.latest() {
            let mut invite = show.invite.clone();
            invite.route = route;
            let _ = Book::change(|book| book.redirect = Some(invite));
        }
    }

    pub async fn redirect(
        &self,
        send: &mut SendStream,
        key: Key,
        id: Option<u64>,
        reason: &str,
    ) -> Option<()> {
        let invite = Book::read().ok()?.redirect;
        if let Some(invite) = invite.filter(|i| Some(i.id) == id && i.allowed.contains_key(&key)) {
            say(send, &Answer::Redirect(invite.route)).await?;
            send.finish().ok()?;
            let _ = within(Duration::from_secs(1), send.stopped()).await;
            return Some(());
        }
        stop(send, reason).await
    }

    pub fn ended(&self, invite: &Invitation) -> bool {
        *lock(&self.ended) == Some(invite.id)
    }

    pub fn bind(&self, look: impl Fn(Order) + Send + Sync + 'static) {
        *lock(&self.look) = Some(Arc::new(look));
    }

    pub(super) fn control(&self, holder: Holder) -> bool {
        let mut now = lock(&self.show);
        let Some(show) = now.as_mut() else {
            return false;
        };
        if show.holder == holder {
            return false;
        }
        Arc::make_mut(show).holder = holder;
        true
    }

    pub fn names(&self) -> Vec<String> {
        lock(&self.viewers).values().cloned().collect()
    }

    pub fn active(&self) -> bool {
        self.active.load(std::sync::atomic::Ordering::Acquire)
    }
}

pub struct Host {
    station: Arc<Station>,
    next: Arc<Mutex<Option<Draft>>>,
    changed: Arc<Bell>,
    wake: Notice,
    endpoint: Endpoint,
    _server: smol::Task<()>,
    _send: smol::Task<()>,
}

type Draft = Box<dyn FnOnce() -> (Option<String>, BTreeMap<String, String>) + Send>;

impl Drop for Host {
    fn drop(&mut self) {
        if let Some(show) = self.station.latest()
            && show.invite.route.target.is_some()
            && let Ok(bye) = serde_json::to_vec(&(show.invite.id, show.invite.route))
        {
            self.endpoint.close(1u32.into(), &bye);
        } else {
            self.endpoint.close(1u32.into(), b"ended");
        }
    }
}

impl Host {
    pub fn stop(self) {
        if let Some(show) = self.station.latest() {
            *lock(&self.station.ended) = Some(show.invite.id);
        }
        self.station.set(None);
        (self.wake)();
    }

    pub fn start(
        station: Arc<Station>,
        ferry: Ferry,
        title: String,
        offer: Option<Invitation>,
        wake: Notice,
        tell: Notice,
    ) -> Result<Self, String> {
        let own = Own::get()?;
        let mut invite = offer.unwrap_or_else(|| Invitation {
            id: generation(),
            route: Route::from(&ferry.state().handoff),
            allowed: guests(),
        });
        let allowed = guests();
        invite.allowed.retain(|key, _| allowed.contains_key(key));
        if invite.allowed.is_empty() {
            return Err("Pair a computer with gemma lend before sharing.".into());
        }
        let on = ([0, 0, 0, 0], find::PORT).into();
        let endpoint = Endpoint::server(own.answers().map_err(|e| e.to_string())?, on)
            .map_err(|_| "Another show or lender is already using this computer.")?;
        let door = endpoint.clone();
        let source = station.clone();
        let server = smol::spawn(async move {
            let listen = async {
                while let Some(incoming) = door.accept().await {
                    if door.open_connections() >= 8 {
                        incoming.refuse();
                        continue;
                    }
                    let (station, ferry, tell) = (source.clone(), ferry.clone(), tell.clone());
                    smol::spawn(async move {
                        let line = within(WAIT, incoming.into_future()).await?.ok()?;
                        let key = Key::of(&line)?;
                        let (mut send, mut read) = within(WAIT, line.accept_bi()).await?.ok()?;
                        let hello = within(WAIT, wire::greeting(&mut read)).await??;
                        let Word::Hello {
                            build,
                            watch: Some(Visit::Show(id)),
                            ..
                        } = hello
                        else {
                            return None;
                        };
                        if let Some(message) = wire::other_build(&build) {
                            return stop(&mut send, message).await;
                        }
                        Source {
                            station,
                            ferry,
                            tell,
                        }
                        .serve(&line, send, read, key, id)
                        .await
                    })
                    .detach();
                }
            };
            let found = find::answer(on, own.key, name(), |key| guests().contains_key(&key));
            future::zip(listen, found).await;
        });
        let changed = Arc::<Bell>::default();
        let next = Arc::new(Mutex::new(None::<Draft>));
        let (bell, pending, source, notify) =
            (changed.clone(), next.clone(), station.clone(), wake.clone());
        let identity = invite.id;
        let send = smol::spawn(async move {
            loop {
                future::or(bell.wait(), async {
                    Timer::after(Duration::from_secs(1)).await;
                })
                .await;
                let allowed = guests();
                let revoked = {
                    let mut current = lock(&source.show);
                    let Some(show) = current.as_mut() else { break };
                    if show
                        .invite
                        .allowed
                        .keys()
                        .any(|key| !allowed.contains_key(key))
                    {
                        Arc::make_mut(show)
                            .invite
                            .allowed
                            .retain(|key, _| allowed.contains_key(key));
                        true
                    } else {
                        false
                    }
                };
                if revoked {
                    notify();
                }

                let draft = lock(&pending).take();
                let Some(draft) = draft else { continue };
                let (graph, owners) = smol::unblock(draft).await;
                let graph = graph.map(Arc::from);
                {
                    let mut current = lock(&source.show);
                    let Some(show) = current.as_mut() else { break };
                    if show.invite.id != identity {
                        break;
                    }
                    if show.revision != 0 && show.graph == graph {
                        continue;
                    }
                    let show = Arc::make_mut(show);
                    show.revision = generation();
                    show.graph = graph;
                    show.owners = owners;
                }
                notify();
            }
        });
        station.set(Some(Arc::new(Show {
            invite,
            revision: 0,
            title,
            holder: None,
            graph: None,
            owners: Default::default(),
        })));
        Ok(Self {
            station,
            next,
            changed,
            wake,
            endpoint,
            _server: server,
            _send: send,
        })
    }

    pub fn publish<T: Serialize>(
        &self,
        draft: impl FnOnce() -> (T, BTreeMap<String, String>) + Send + 'static,
    ) {
        *lock(&self.next) = Some(Box::new(move || {
            let (data, owners) = draft();
            if let Some(graph) = pack(&data)
                && serde_json::to_vec(&owners).is_ok_and(|b| b.len() <= 4 << 20)
            {
                (Some(graph), owners)
            } else {
                (None, Default::default())
            }
        }));
        self.changed.ring();
    }

    pub fn control(&self, holder: Holder) {
        if self.station.control(holder) {
            (self.wake)();
        }
    }

    pub fn names(&self) -> Vec<String> {
        self.station.names()
    }
}

#[derive(Serialize, Deserialize)]
struct Ask {
    bits: u32,
    seen: u64,
    ids: Vec<String>,
}

#[derive(Serialize, Deserialize)]
enum Answer {
    End(String),
    Redirect(Route),
    Live {
        id: u64,
        revision: u64,
        title: String,
        machine: String,
        holder: Holder,
        route: Route,
        graph: Option<Arc<str>>,
        frames: Vec<String>,
        missing: bool,
    },
}

pub async fn stop(send: &mut SendStream, reason: &str) -> Option<()> {
    say(send, &Answer::End(reason.into())).await?;
    send.finish().ok()?;
    let _ = within(Duration::from_secs(1), send.stopped()).await;
    Some(())
}

#[derive(Default, Serialize, Deserialize)]
pub struct Frame {
    clips: HashMap<u64, Clip>,
    pub displays: BTreeMap<String, Arc<RawValue>>,
    pub parts: HashMap<u64, Arc<RawValue>>,
    pub prints: HashMap<u64, String>,
    pub errors: BTreeMap<String, String>,
    pub flowing: Arc<HashSet<gemma::Endpoint>>,
    pub channels: BTreeMap<String, String>,
}

#[derive(Default)]
struct Paint {
    previous: Vec<String>,
    port: u64,
    still: bool,
    presenter: gemma::Presenter,
    before: BTreeMap<String, Arc<RawValue>>,
}

#[derive(Serialize, Deserialize)]
struct Clip {
    id: String,
    order: u64,
    bytes: usize,
    packet: String,
}

fn shapes(raw: &RawValue, sizes: &mut HashMap<u64, (u32, u32)>) {
    use serde_json::Value;
    fn visit(value: &Value, sizes: &mut HashMap<u64, (u32, u32)>) {
        let number = |field: &str| value.get(field)?.as_u64()?.try_into().ok();
        match value {
            Value::Object(fields) => {
                if let (Some(n), Some(w), Some(h)) = (
                    value.get("pixels").and_then(Value::as_u64),
                    number("columns"),
                    number("rows"),
                ) {
                    if value.get("video").and_then(Value::as_bool) == Some(true) {
                        sizes.insert(n, (w, h));
                    }
                } else {
                    for field in fields.values() {
                        visit(field, sizes);
                    }
                }
            }
            Value::Array(items) => {
                for item in items {
                    visit(item, sizes);
                }
            }
            _ => (),
        }
    }
    if raw.get().contains("\"pixels\"")
        && let Ok(value) = serde_json::from_str(raw.get())
    {
        visit(&value, sizes);
    }
}

impl Frame {
    async fn open(&mut self, readers: &super::video::Readers) -> Option<()> {
        let mut left = LIMIT;
        for (n, clip) in std::mem::take(&mut self.clips) {
            left = left.checked_sub(clip.bytes)?;
            let data = BASE64_STANDARD.decode(clip.packet).ok()?;
            let mut raw = readers
                .picture(&clip.id, 0, clip.order, data, clip.bytes + 12)
                .await
                .ok()??;
            for pixel in raw[12..].as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            self.prints.insert(n, BASE64_STANDARD.encode(&raw[12..]));
        }
        Some(())
    }
}

impl Paint {
    fn pictures(
        &mut self,
        data: &mut Frame,
        prints: &gemma::Numbered<Arc<Vec<u8>>>,
        movies: &super::video::Movies,
        bits: u32,
    ) {
        let mut sizes = HashMap::new();
        if bits > 0 {
            for part in data.parts.values().chain(self.before.values()) {
                shapes(part, &mut sizes);
            }
        }
        let mut ordered: Vec<_> = prints.iter().collect();
        ordered.sort_unstable_by_key(|(n, _)| **n);
        let mut previous = Vec::new();
        let targets = sizes.len().max(1) as u32;
        let allowance = (bits / targets / 8 / 10) as usize;
        let scope = self.before.keys().collect::<Vec<_>>();
        for (index, (&n, p)) in ordered.into_iter().enumerate() {
            let stamp = wire::hash(p);
            let changed = !self.previous.is_empty() && self.previous.get(index) != Some(&stamp);
            previous.push(stamp);
            if changed
                && p.len() >= wire::TOGETHER
                && p.len() > allowance
                && let Some(&size) = sizes.get(&n)
                && zstd::bulk::compress(p, 1).is_ok_and(|exact| exact.len() > allowance)
            {
                let id = format!("{scope:?}/{index}");
                let to = super::video::Destination {
                    port: self.port,
                    previous: 0,
                    bits: bits / targets,
                };
                if let Some((order, packet)) = movies.preview(&id, size, p, &previous[index], to) {
                    data.clips.insert(
                        n,
                        Clip {
                            id,
                            order,
                            bytes: p.len(),
                            packet: BASE64_STANDARD.encode(packet.as_slice()),
                        },
                    );
                    continue;
                }
            }
            data.prints.insert(n, BASE64_STANDARD.encode(p.as_slice()));
        }
        self.previous = previous;
        self.still = !data.clips.is_empty();
    }
}

type Picture = Result<String, ()>;

async fn sample(
    station: &Station,
    paint: &Arc<Mutex<Paint>>,
    ids: Vec<String>,
    bits: u32,
) -> Option<Picture> {
    let look = lock(&station.look).clone()?;
    let (tx, rx) = bounded(1);
    look(Order::Look(Box::new(move |live| {
        let ids = ids
            .into_iter()
            .filter(|id| live.runs(id) && live.interfaces().contains_key(id))
            .collect::<Vec<_>>();
        let _ = tx.try_send(live.prepare_frame(&ids, None, false));
    })));
    let draw = within(WAIT, rx.recv()).await?.ok()?;
    let movies = station.movies.clone();
    let paint = paint.clone();
    smol::unblock(move || {
        let mut paint = lock(&paint);
        if paint.port == 0 {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
            paint.port = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        let mut frame = draw(&mut paint.presenter).ok()?;
        let mut displays = frame.displays.clone();
        if !paint.still {
            displays.retain(|id, raw| paint.before.get(id).is_none_or(|p| !Arc::ptr_eq(p, raw)));
        }
        paint.before = frame.displays;
        let mut data = Frame::default();
        if !displays.is_empty() {
            data.displays = displays;
            data.parts = frame.parts.iter().map(|(n, p)| (*n, p.clone())).collect();
            paint.pictures(&mut data, &frame.prints, &movies, bits);
        }
        Arc::make_mut(&mut frame.flowing).retain(|end| paint.before.contains_key(&end.node));
        data.flowing = frame.flowing;
        frame.errors.retain(|id, _| paint.before.contains_key(id));
        data.errors = frame.errors;
        data.channels = frame.channels;
        Some(pack(&data).ok_or(()))
    })
    .await
}

struct Relay {
    _line: Connection,
    send: SendStream,
    read: RecvStream,
}

impl Relay {
    async fn open((key, place): Target) -> Option<Self> {
        let line = reach(place, Some(key)).await?;
        let (mut send, read) = line.open_bi().await.ok()?;
        say(&mut send, &hello(Visit::Cards)).await?;
        Some(Self {
            _line: line,
            send,
            read,
        })
    }

    async fn get(&mut self, ids: Vec<String>, bits: u32) -> Option<Picture> {
        say(&mut self.send, &(ids, bits)).await?;
        wire::read::<Picture>(&mut self.read, LIMIT).await
    }
}

pub async fn cards(
    station: &Station,
    mut send: SendStream,
    mut read: RecvStream,
    allowed: impl Fn() -> bool,
) -> Option<()> {
    let paint = Arc::default();
    send.set_priority(-2).ok()?;
    while let Some((ids, bits)) = wire::read::<(Vec<String>, u32)>(&mut read, 1 << 20).await {
        if !allowed() {
            return None;
        }
        let frame = sample(station, &paint, ids, bits).await?;
        say(&mut send, &frame).await?;
    }
    Some(())
}

pub struct Source {
    pub station: Arc<Station>,
    pub ferry: Ferry,
    pub tell: Notice,
}

impl Source {
    pub async fn serve(
        &self,
        line: &Connection,
        mut send: SendStream,
        mut read: RecvStream,
        key: Key,
        requested: Option<u64>,
    ) -> Option<()> {
        let Some(show) = self.station.latest() else {
            return self
                .station
                .redirect(&mut send, key, requested, ENDED)
                .await;
        };
        let id = show.invite.id;
        if requested.is_some_and(|last| last != id) {
            return self
                .station
                .redirect(&mut send, key, requested, ENDED)
                .await;
        }
        let Some(remote) = show.invite.allowed.get(&key).cloned() else {
            return stop(&mut send, DENIED).await;
        };
        drop(show);
        super::key::confirmed(line);
        let who = line.stable_id();
        lock(&self.station.viewers).insert(who, plain(&remote));
        (self.tell)();
        let run = async {
            let paint = Arc::default();
            let mut relays = BTreeMap::<Target, Relay>::new();
            send.set_priority(-2).ok()?;
            loop {
                let ask = wire::read::<Ask>(&mut read, 1 << 20).await?;
                let Some(show) = self.station.latest().filter(|s| s.invite.id == id) else {
                    return self.station.redirect(&mut send, key, Some(id), ENDED).await;
                };
                if !show.invite.allowed.contains_key(&key) {
                    return stop(&mut send, DENIED).await;
                }
                if show.revision == 0 {
                    return None;
                }
                if show.graph.is_none() {
                    return stop(&mut send, LARGE).await;
                }
                let graph = (show.revision != ask.seen)
                    .then(|| show.graph.clone())
                    .flatten();
                let mut frames = vec![];
                let mut missing = false;
                if graph.is_none() && !ask.ids.is_empty() {
                    let peers = self.ferry.parts();
                    let local = !self.ferry.follows();
                    let mut groups = BTreeMap::<Option<Target>, Vec<String>>::new();
                    for node in ask.ids {
                        let Some(owner) = show.owners.get(&node) else {
                            continue;
                        };
                        let target = if local && owner.is_empty() {
                            show.invite.route.target
                        } else {
                            peers.get(owner).copied()
                        };
                        groups.entry(target).or_default().push(node);
                    }
                    let here = groups.remove(&None);
                    relays.retain(|k, _| groups.contains_key(&Some(*k)));
                    let away = groups
                        .into_iter()
                        .filter_map(|(target, ids)| Some((target?, ids)));
                    let there = async {
                        let mut pending = vec![];
                        for (target, ids) in away {
                            let relay = relays.remove(&target);
                            pending.push(async move {
                                let mut relay = match relay {
                                    Some(r) => r,
                                    None => Relay::open(target).await?,
                                };
                                let frame = within(WAIT, relay.get(ids, ask.bits)).await??;
                                Some((target, relay, frame))
                            });
                        }
                        futures::future::join_all(pending).await
                    };
                    let needed = here.is_some();
                    let local = async { sample(&self.station, &paint, here?, ask.bits).await };
                    let (mine, others) = future::zip(local, there).await;
                    missing = needed && mine.is_none();
                    let away = others.into_iter().map(|other| {
                        let (target, relay, frame) = other?;
                        relays.insert(target, relay);
                        Some(frame)
                    });
                    for result in mine.into_iter().map(Some).chain(away) {
                        match result {
                            Some(Ok(frame)) => frames.push(frame),
                            Some(Err(())) => return stop(&mut send, LARGE).await,
                            None => missing = true,
                        }
                    }
                    if frames.iter().map(String::len).sum::<usize>() > LIMIT {
                        return stop(&mut send, LARGE).await;
                    }
                }
                let update = Answer::Live {
                    id,
                    revision: show.revision,
                    title: show.title.clone(),
                    machine: name(),
                    holder: show.holder.clone(),
                    route: show.invite.route,
                    graph,
                    frames,
                    missing,
                };
                say(&mut send, &update).await?;
            }
        };
        let result = run.await;
        let mut viewers = lock(&self.station.viewers);
        viewers.remove(&who);
        if viewers.is_empty() {
            self.station.movies.clear();
        }
        drop(viewers);
        (self.tell)();
        result
    }
}

fn hello(visit: Visit) -> Word {
    Word::Hello {
        build: wire::build().into(),
        watch: Some(visit),
        name: name(),
        project: String::new(),
        title: String::new(),
        meets: None,
    }
}

pub struct Page<T> {
    pub title: String,
    pub holder: Holder,
    pub graph: Option<T>,
    pub frames: Vec<Frame>,
    pub message: Option<String>,
}

pub struct Watch {
    view: Arc<Mutex<Option<Arc<[String]>>>>,
    changed: Arc<Bell>,
    _task: smol::Task<()>,
}

impl Watch {
    pub fn see(&self, ids: Option<Arc<[String]>>) {
        let mut view = lock(&self.view);
        if *view != ids {
            *view = ids;
            self.changed.ring();
        }
    }

    pub fn start<T: DeserializeOwned + Send + 'static>(
        key: Key,
    ) -> (Self, Receiver<Result<Page<T>, String>>) {
        let (send, rx) = bounded(1);
        let changed = Arc::<Bell>::default();
        let view = Arc::new(Mutex::new(Some(Arc::<[String]>::default())));
        let client = Client {
            view: view.clone(),
            changed: changed.clone(),
            send,
            key,
            id: None,
            route: Route::default(),
        };
        let task = smol::spawn(client.run());
        (
            Self {
                view,
                changed,
                _task: task,
            },
            rx,
        )
    }
}

struct Client<T> {
    view: Arc<Mutex<Option<Arc<[String]>>>>,
    changed: Arc<Bell>,
    send: Sender<Result<Page<T>, String>>,
    key: Key,
    id: Option<u64>,
    route: Route,
}

impl<T: DeserializeOwned + Send + 'static> Client<T> {
    async fn run(mut self) {
        loop {
            while lock(&self.view).is_none() {
                self.changed.wait().await
            }
            let book = match Book::read() {
                Ok(book) => book,
                Err(error) => {
                    let _ = self.send.send(Err(error)).await;
                    return;
                }
            };
            let home = book
                .machines
                .get(&self.key)
                .map(|machine| (self.key, machine.place));
            let Some(home) = home else {
                let _ = self
                    .send
                    .send(Err("This computer is no longer paired.".into()))
                    .await;
                return;
            };
            let mut next = Some(home);
            let mut message = LOST;
            while let Some((key, addr)) = next.take() {
                if lock(&self.view).is_none() {
                    break;
                }
                let line = locate(addr, key).await;
                let reason = match &line {
                    Some(line) if key != self.key => {
                        let check = async {
                            loop {
                                Timer::after(Duration::from_secs(1)).await;
                                if let Some(editor) = reach(home.1, Some(home.0)).await {
                                    editor.close(0u32.into(), b"");
                                    return Some(IDLE.to_string());
                                }
                            }
                        };
                        future::or(self.follow(line), check).await
                    }
                    Some(line) => self.follow(line).await,
                    None => None,
                };
                if key == self.key {
                    if let Some(quinn::ConnectionError::ApplicationClosed(why)) =
                        line.as_ref().and_then(Connection::close_reason)
                        && let Ok((id, route)) = serde_json::from_slice::<(u64, Route)>(&why.reason)
                        && self.id.is_none_or(|own| own == id)
                        && route.number >= self.route.number
                    {
                        self.id = Some(id);
                        self.route = route;
                    }
                    next = self.route.target;
                }
                let Some(line) = line else { continue };
                message = LOST;
                if let Some(reason) = reason {
                    if reason == IDLE {
                        if key != self.key {
                            next = Some(
                                self.route
                                    .target
                                    .filter(|(target, _)| *target != key)
                                    .unwrap_or(home),
                            );
                        }
                        message = IDLE;
                        continue;
                    }
                    if reason == ENDED {
                        if key != self.key {
                            self.route.target = None;
                            next = Some(home);
                        }
                        message = ENDED;
                        continue;
                    }
                    let _ = self.send.send(Err(reason)).await;
                    return;
                }
                if let Some(quinn::ConnectionError::ApplicationClosed(why)) = line.close_reason()
                    && why.reason.as_ref() == b"ended"
                {
                    message = ENDED;
                    break;
                }
            }
            if message != ENDED && lock(&self.view).is_none() {
                continue;
            }
            if self.send.send(Err(message.into())).await.is_err() || message == ENDED {
                return;
            }
            Timer::after(Duration::from_secs(1)).await;
        }
    }

    async fn follow(&mut self, line: &Connection) -> Option<String> {
        let (mut send, mut read) = line.open_bi().await.ok()?;
        say(&mut send, &hello(Visit::Show(self.id))).await?;
        let mut seen = 0;
        let readers = super::video::Readers::default();
        let mut bits = 0;
        let mut failed = false;
        loop {
            let ids = loop {
                if let Some(ids) = lock(&self.view).clone() {
                    break ids;
                }
                future::or(self.changed.wait(), async {
                    line.closed().await;
                })
                .await;
                if line.close_reason().is_some() {
                    return None;
                }
            };
            let started = Instant::now();
            let ask = Ask {
                bits,
                seen,
                ids: if seen == 0 { vec![] } else { ids.to_vec() },
            };
            within(WAIT, say(&mut send, &ask)).await??;
            let reply = within(WAIT, wire::read::<Answer>(&mut read, 16 << 20)).await??;
            let Answer::Live {
                id,
                revision,
                title,
                machine,
                holder,
                route,
                graph,
                frames,
                missing,
            } = reply
            else {
                return match reply {
                    Answer::Redirect(route) if route.number >= self.route.number => {
                        self.route = route;
                        Some(IDLE.to_string())
                    }
                    Answer::End(reason) => Some(reason),
                    _ => None,
                };
            };
            if self.id.is_some_and(|last| last != id) {
                return Some(ENDED.into());
            }
            self.id = Some(id);
            if route.number >= self.route.number {
                self.route = route;
            }
            let elapsed = started.elapsed();
            let size: usize = frames.iter().map(String::len).sum();
            if !failed && size > wire::TOGETHER && elapsed > EVERY / 2 {
                bits = (size as f64 * 6.4 / elapsed.as_secs_f64()) as u32;
            } else if bits > 0 && size > 0 && elapsed < EVERY / 4 {
                bits = bits.saturating_add(bits / 4);
            }
            let result = smol::unblock(move || {
                let graph = match graph {
                    Some(text) => Some(unpack(&text)?),
                    None => None,
                };
                let frames = frames
                    .iter()
                    .map(|f| unpack(f))
                    .collect::<Option<Vec<_>>>()?;
                Some(Page {
                    title: format!("{} · {}", plain(&title), plain(&machine)),
                    holder,
                    graph,
                    frames,
                    message: missing
                        .then(|| "Waiting for a computer running part of this show.".into()),
                })
            })
            .await;
            let Some(mut page) = result else {
                return Some("Gemma could not read this show.".into());
            };
            let mut moving = false;
            for frame in &mut page.frames {
                moving |= !frame.clips.is_empty();
                if frame.open(&readers).await.is_none() {
                    failed = true;
                    bits = 0;
                    *frame = Frame::default();
                }
            }
            self.send.send(Ok(page)).await.ok()?;
            seen = revision;
            let interval = if moving { EVERY / 2 } else { EVERY };
            Timer::after(interval.saturating_sub(started.elapsed())).await;
        }
    }
}

pub fn audience() -> Option<String> {
    let names = guests().into_values().collect::<Vec<_>>();
    (!names.is_empty()).then(|| {
        format!(
            "Allow {} to watch, including after moving the show.",
            names.join(", ")
        )
    })
}
