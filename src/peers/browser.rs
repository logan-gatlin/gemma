mod receive;
mod socket;
use super::{
    cards::Lens,
    ferry::Ferry,
    key::{self, Key},
    lead::{Home, Lamp, within},
    pump::{Audio, Bell, Port},
    wire::{Item, LARGEST},
};
use crate::page::browser::{Bundle, Draft};
use serde::{Deserialize, Serialize};
use smol::{
    channel::{Sender, bounded},
    future,
    io::AsyncWriteExt as _,
    net::{TcpListener, TcpStream},
};
use socket::{Message, Request, Socket};
use std::{
    collections::BTreeMap,
    net::{Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

const HTML: &str = r#"<!doctype html><meta name="viewport" content="width=device-width,initial-scale=1"><title>Gemma</title><link rel="icon" href="data:,"><style>html,body,canvas{margin:0;width:100%;height:100%;display:block;background:black;object-fit:contain;touch-action:none;overflow:hidden}output{position:fixed;bottom:6%;left:50%;transform:translateX(-50%);font:14px system-ui;color:#ddd;background:#111c;border-radius:10px;padding:7px 12px;pointer-events:none}output:empty{display:none}</style><canvas></canvas><output role="status">Waiting for Gemma…</output><script type="module">for(;;){try{await import("./gemma.js?"+Date.now());break}catch{await new Promise(done=>setTimeout(done,500))}}</script>"#;
type Tell = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Address {
    token: Key,
    pub network: bool,
}

impl Address {
    pub fn new(network: bool) -> Self {
        Self {
            token: Key(key::random()),
            network,
        }
    }

    pub fn local() -> Option<Ipv4Addr> {
        gemma::network::near()
            .into_iter()
            .map(|network| network.address)
            .find(|ip| ip.is_private() || ip.is_link_local())
    }

    fn open(self) -> Result<(TcpListener, String), String> {
        let ip = if self.network {
            Self::local().ok_or("No local network is connected.")?
        } else {
            Ipv4Addr::LOCALHOST
        };
        let start = u16::from_be_bytes([self.token.0[0], self.token.0[1]]);
        let listener = (0..64)
            .find_map(|offset| {
                let address = SocketAddr::from((ip, 16000 + start.wrapping_add(offset) % 30000));
                let socket =
                    socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None)
                        .ok()?;
                #[cfg(unix)]
                socket.set_reuse_address(true).ok()?;
                socket.bind(&address.into()).ok()?;
                socket.listen(32).ok()?;
                Some(std::net::TcpListener::from(socket))
            })
            .ok_or("Could not open the browser link.")?;
        let url = format!(
            "http://{}/{}/",
            listener.local_addr().map_err(|e| e.to_string())?,
            self.token
        );
        let listener = smol::Async::new(listener).map_err(|e| e.to_string())?;
        Ok((TcpListener::from(listener), url))
    }

    fn file<'a>(&self, request: &'a Request, here: SocketAddr) -> Option<&'a str> {
        let headers = request.headers();
        if headers.get("host")? != here.to_string().as_str()
            || headers.get_all("host").iter().count() != 1
        {
            return None;
        }
        let file = request
            .uri()
            .path()
            .strip_prefix(&format!("/{}/", self.token))?;
        let site = headers.get("sec-fetch-site");
        if site.is_some_and(|v| v != "same-origin" && v != "none") {
            return None;
        }
        let origin = format!("http://{here}");
        let mut origins = headers.get_all("origin").iter();
        if let Some(sent) = origins.next() {
            if sent != origin.as_str() || origins.next().is_some() {
                return None;
            }
        } else if file == "cable" {
            return None;
        }
        Some(file)
    }
}

pub struct Browser {
    pub address: Address,
    pub port: Arc<Port>,
    room: Arc<Room>,
    url: Result<String, String>,
    stop: Sender<()>,
    _listener: Option<smol::Task<()>>,
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.stop.close();
    }
}

#[derive(Default)]
struct Visitor {
    name: String,
    bell: Arc<Bell>,
    ready: bool,
    seen: u64,
    delay: Option<Duration>,
    trouble: Option<String>,
    items: BTreeMap<String, Item>,
    sounds: Audio,
}

#[derive(Default)]
struct State {
    next: u64,
    used: u64,
    visitors: BTreeMap<u64, Visitor>,
    draft: Option<Draft>,
    building: bool,
    stopped: bool,
    edited: u64,
    revision: u64,
    compiled: u64,
    bundle: Option<Arc<Bundle>>,
    trouble: Option<String>,
    run: u64,
    held: BTreeMap<String, Item>,
}

pub struct Room {
    lens: Arc<Lens>,
    port: Arc<Port>,
    state: Mutex<State>,
    ferry: Ferry,
    tell: Tell,
}

impl State {
    fn changed(&mut self) {
        self.revision += 1;
        for visitor in self.visitors.values() {
            visitor.bell.ring();
        }
    }

    fn leader(&self) -> Option<u64> {
        self.visitors
            .iter()
            .filter(|(_, visitor)| visitor.ready)
            .max_by_key(|(_, visitor)| (visitor.trouble.is_none(), visitor.seen))
            .map(|(&id, _)| id)
    }

    fn focus(&mut self, id: u64) {
        if let Some(visitor) = self.visitors.get_mut(&id) {
            self.used += 1;
            visitor.seen = self.used;
        }
        for visitor in self.visitors.values() {
            visitor.bell.ring();
        }
    }
}

impl Browser {
    pub fn new(address: Address, ferry: Ferry, tell: Tell) -> Self {
        let room = Arc::new_cyclic(|weak| Room {
            lens: Arc::default(),
            port: Arc::new(Port::browser(weak.clone())),
            state: Mutex::default(),
            ferry,
            tell,
        });
        let port = room.port.clone();
        let (stop, closed) = bounded(1);
        let mut task = None;
        let url = address.open().map(|(listener, url)| {
            let room = room.clone();
            task = Some(smol::spawn(async move {
                while let Ok((socket, _)) = listener.accept().await {
                    let room = room.clone();
                    let closed = closed.clone();
                    smol::spawn(async move {
                        future::race(
                            async {
                                let _ = closed.recv().await;
                            },
                            async {
                                let _ = room.serve(socket, address).await;
                            },
                        )
                        .await;
                    })
                    .detach();
                }
            }));
            url
        });
        Self {
            address,
            port,
            room,
            url,
            stop,
            _listener: task,
        }
    }

    pub fn lens(&self) -> &Arc<Lens> {
        &self.room.lens
    }

    pub fn faults(&self, cards: &mut gemma::RemoteCards) {
        if let Some(bundle) = self.room.state().bundle.as_ref() {
            cards.faults(&bundle.faults);
        }
    }

    pub fn link(&self) -> Option<(String, bool)> {
        Some((self.url.as_ref().ok()?.clone(), self.address.network))
    }

    pub fn status(&self, home: &mut Home) {
        let state = self.room.state();
        home.name = Some("Browser".into());
        let working = state
            .visitors
            .values()
            .any(|v| v.ready && v.trouble.is_none());
        let mut issue = state
            .visitors
            .values()
            .find_map(|v| Some(format!("{}: {}", v.name, v.trouble.as_ref()?)));
        if working {
            home.pictures = issue.take();
        }
        home.trouble = self
            .url
            .as_ref()
            .err()
            .cloned()
            .or_else(|| state.trouble.clone())
            .or_else(|| state.bundle.as_ref()?.faults.values().next().cloned())
            .or(issue);
        home.late = state.leader().and_then(|id| state.visitors[&id].delay);
        home.lamp = if state.building {
            Lamp::Loads
        } else if state.visitors.values().any(|visitor| visitor.ready) {
            Lamp::On
        } else {
            Lamp::Off
        };
    }

    pub fn load(&self, draft: Result<Draft, String>, edited: std::time::SystemTime) {
        let mut state = self.room.state();
        state.edited = edited
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let draft = match draft {
            Ok(draft) => draft,
            Err(error) => {
                state.trouble = Some(error);
                state.stopped = true;
                state.draft = None;
                state.bundle = None;
                state.held.clear();
                state.changed();
                drop(state);
                (self.room.tell)();
                return;
            }
        };
        if !state.building
            && state.trouble.is_none()
            && let Some(bundle) = &mut state.bundle
            && let Some(changed) = draft.refresh(bundle)
        {
            if changed {
                state.changed();
            }
            return;
        }
        state.stopped = false;
        state.draft = Some(draft);
        if std::mem::replace(&mut state.building, true) {
            return;
        }
        let weak = Arc::downgrade(&self.room);
        smol::spawn(async move {
            while let Some(room) = weak.upgrade() {
                let draft = {
                    let mut state = room.state();
                    let Some(draft) = state.draft.take() else {
                        state.building = false;
                        break;
                    };
                    draft
                };
                let mut result = smol::unblock(move || draft.build().map(Arc::new)).await;
                {
                    let ferry = room.ferry.state();
                    let groups = room.port.groups();
                    let mut state = room.state();
                    if state.stopped {
                        state.building = false;
                        break;
                    }
                    if let Some(next) = state.draft.as_ref() {
                        if result
                            .as_mut()
                            .ok()
                            .and_then(|bundle| next.refresh(bundle))
                            .is_none()
                        {
                            continue;
                        }
                        state.draft = None;
                    }
                    state.building = false;
                    match result {
                        Ok(bundle) => {
                            let wanted = |item: &Item| ferry.mesh.wanted(&groups, item);
                            state.held.retain(|_, item| wanted(item));
                            for visitor in state.visitors.values_mut() {
                                visitor.items.retain(|_, item| wanted(item));
                                visitor.sounds.retain(wanted);
                            }
                            state.trouble = None;
                            state.bundle = Some(bundle);
                            state.compiled += 1;
                            state.changed();
                        }
                        Err(error) => state.trouble = Some(error),
                    }
                }
                (room.tell)();
                break;
            }
        })
        .detach();
    }
}

impl Room {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn put(&self, run: u64, items: Vec<Item>) {
        let mut state = self.state();
        if state.run > run {
            return;
        }
        let reset = state.run != run;
        state.run = run;
        if reset {
            state.held.clear();
        }
        for item in &items {
            if !item.heard {
                if item.origin.clear {
                    state.held.remove(&item.id);
                } else {
                    state.held.insert(item.id.clone(), item.clone());
                }
            }
        }
        for visitor in state.visitors.values_mut() {
            if reset {
                visitor.items.clear();
                visitor.sounds = Audio::default();
            }
            for item in &items {
                if item.heard {
                    visitor.sounds.push(item.clone());
                } else {
                    visitor.items.insert(item.id.clone(), item.clone());
                }
            }
            visitor.bell.ring();
        }
    }

    async fn serve(&self, mut socket: TcpStream, address: Address) -> Option<()> {
        let here = socket.local_addr().ok()?;
        socket.set_nodelay(true).ok()?;
        let request = within(Duration::from_secs(5), socket::request(&mut socket)).await??;
        let Some(file) = address.file(&request, here) else {
            return socket
                .write_all(b"HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n")
                .await
                .ok();
        };
        if file == "cable" {
            let line = Socket::upgrade(socket, &request).await?;
            let (id, bell) = {
                let mut state = self.state();
                state.next += 1;
                let id = state.next;
                let items = state.held.clone();
                let visitor = state.visitors.entry(id).or_default();
                let agent = request
                    .headers()
                    .get("user-agent")
                    .and_then(|h| h.to_str().ok())
                    .unwrap_or("");
                let browser = if agent.contains("Firefox/") || agent.contains("FxiOS/") {
                    "Firefox"
                } else if agent.contains("Chrome/") || agent.contains("CriOS/") {
                    "Chromium"
                } else if agent.contains("Safari/") {
                    "Safari"
                } else {
                    "Browser"
                };
                visitor.name = format!("{browser} {id}");
                visitor.items = items;
                let bell = visitor.bell.clone();
                (id, bell)
            };
            (self.tell)();
            self.talk(id, bell, line, request.uri().query() == Some("feel"))
                .await;
            let last = {
                let mut state = self.state();
                state.visitors.remove(&id);
                state.focus(id);
                state.leader().is_none()
            };
            if last {
                self.release();
            }
            (self.tell)();
            return Some(());
        }
        let data = if file.is_empty() {
            Some(Arc::new(HTML.as_bytes().to_vec()))
        } else {
            let state = self.state();
            let name = url::form_urlencoded::parse(file.as_bytes())
                .next()
                .map(|(name, _)| name.into_owned())?;
            state
                .bundle
                .as_ref()
                .and_then(|bundle| bundle.files.get(&name))
                .cloned()
        };
        let Some(data) = data else {
            return socket.write_all(b"HTTP/1.1 503 Service Unavailable\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n").await.ok();
        };
        let mime = if file.is_empty() {
            "text/html; charset=utf-8"
        } else if file.ends_with(".js") {
            "text/javascript"
        } else if file.ends_with(".json") {
            "application/json"
        } else {
            "application/octet-stream"
        };
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nCross-Origin-Resource-Policy: same-origin\r\nContent-Security-Policy: frame-ancestors 'none'; base-uri 'none'\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
            data.len()
        );
        socket.write_all(head.as_bytes()).await.ok()?;
        socket.write_all(data.as_slice()).await.ok()
    }

    fn release(&self) {
        self.lens.hide();
        let packet = self.state().bundle.as_ref().and_then(|b| b.release.clone());
        if let Some(packet) = packet {
            self.receive(&packet);
        }
    }

    async fn talk(
        &self,
        id: u64,
        bell: Arc<Bell>,
        mut line: Socket,
        mut measure: bool,
    ) -> Option<()> {
        let mut revision = 0;
        let mut measured = 0;
        let mut compiled = None;
        let mut rebuilt = false;
        let mut waiting = false;
        let mut loading = false;
        let mut watch = None;
        let mut lead = None;
        let mut ping = Instant::now();
        let mut due = ping;

        loop {
            let (plan, items, active, edited) = {
                let mut state = self.state();
                if state.stopped {
                    return None;
                }
                let plan = if !loading && state.revision != revision {
                    revision = state.revision;
                    state.bundle.clone().map(|bundle| (bundle, state.compiled))
                } else {
                    None
                };
                let building = state.building;
                let visitor = state.visitors.get_mut(&id)?;
                if plan.is_some() {
                    loading = true;
                    visitor.trouble = None;
                }
                let items = if visitor.ready && !waiting && !loading && !building {
                    let mut items = visitor.sounds.take(1 << 20);
                    let mut left =
                        LARGEST - items.iter().map(|item| item.data.len()).sum::<usize>();
                    while let Some((_, next)) = visitor.items.first_key_value() {
                        if !items.is_empty() && next.data.len() > left {
                            break;
                        }
                        left = left.saturating_sub(next.data.len());
                        items.push(visitor.items.pop_first()?.1);
                    }
                    items
                } else {
                    Vec::new()
                };
                (plan, items, state.leader() == Some(id), state.edited)
            };
            if measure && measured != edited && (!items.is_empty() || plan.is_some()) {
                if measured != 0 {
                    line.text(&format!("edit {edited}")).await?;
                }
                measured = edited;
            }
            if let Some((plan, build)) = plan {
                let data = if compiled.replace(build) == Some(build) {
                    serde_json::to_string(&plan.plan["live"]).ok()?
                } else {
                    rebuilt = true;
                    serde_json::to_string(&plan.plan).ok()?
                };
                line.text(&data).await?;
            }
            if lead != Some(active) {
                lead = Some(active);
                watch = None;
                line.text(if active { "lead" } else { "watch" }).await?;
            }
            if active {
                for message in self.lens.page(&mut watch) {
                    line.text(&message).await?;
                }
            }
            if Instant::now() >= due {
                ping = Instant::now();
                due = ping + Duration::from_secs(2);
                line.send(9, &[]).await?;
            }
            if !items.is_empty() {
                let entries = items
                    .iter()
                    .map(|item| {
                        (
                            &item.id,
                            item.heard,
                            item.origin.generation,
                            item.origin.order,
                            item.data.len(),
                        )
                    })
                    .collect::<Vec<_>>();
                let head = serde_json::to_vec(&entries).ok()?;
                let start = (head.len() + 4).next_multiple_of(8);
                let mut bytes = Vec::with_capacity(
                    start + items.iter().map(|item| item.data.len()).sum::<usize>(),
                );
                bytes.extend((head.len() as u32).to_le_bytes());
                bytes.extend(head);
                bytes.resize(start, 0);
                for item in &items {
                    bytes.extend(item.data.as_slice());
                }
                line.send(2, &bytes).await?;
                waiting = true;
            }
            let Some(message) = future::race(async { Some(line.next().await) }, async {
                future::or(bell.wait(), async {
                    let timer = async {
                        smol::Timer::at(due).await;
                    };
                    if active {
                        future::or(timer, self.lens.changed()).await;
                    } else {
                        timer.await;
                    }
                })
                .await;
                None
            })
            .await
            else {
                continue;
            };
            match message? {
                Message::Text(text) if text == "ready" => {
                    loading = false;
                    let first = {
                        let mut state = self.state();
                        let visitor = state.visitors.get_mut(&id)?;
                        let first = !std::mem::replace(&mut visitor.ready, true);
                        if visitor.seen == 0 {
                            state.focus(id);
                        }
                        first
                    };
                    if rebuilt {
                        rebuilt = false;
                        lead = None;
                        self.ferry.renew();
                    }
                    if first {
                        (self.tell)();
                    }
                }
                Message::Text(text) if text == "received" => waiting = false,
                Message::Text(text) if text == "feel" => {
                    measure = true;
                    measured = self.state().edited;
                }
                Message::Text(text) if text == "clear" => {
                    {
                        let mut state = self.state();
                        state.visitors.get_mut(&id)?.trouble = None;
                        for other in state.visitors.values() {
                            other.bell.ring();
                        }
                    }
                    (self.tell)();
                }
                Message::Text(text) if text == "use" => self.state().focus(id),
                Message::Text(text) => {
                    let data: serde_json::Value = serde_json::from_str(&text).ok()?;
                    if let Some(key) = data["answer"].as_u64() {
                        if self.state().leader() == Some(id) {
                            let result = data["error"]
                                .as_str()
                                .map_or_else(|| Ok(data["value"].clone()), |e| Err(e.to_owned()));
                            self.lens.answer(key, result);
                        }
                    } else {
                        let fault = data["fault"].as_str();
                        let trouble = fault.or_else(|| data["trouble"].as_str())?;
                        {
                            let mut state = self.state();
                            let visitor = state.visitors.get_mut(&id)?;
                            visitor.trouble = Some(trouble.chars().take(512).collect());
                            if fault.is_some() {
                                loading = false;
                                compiled = None;
                                visitor.ready = false;
                            }
                            for other in state.visitors.values() {
                                other.bell.ring();
                            }
                        }
                        if fault.is_some() && self.state().leader().is_none() {
                            self.release();
                        }
                        (self.tell)();
                    }
                }
                Message::Pong => {
                    self.state().visitors.get_mut(&id)?.delay = Some(ping.elapsed() / 2);
                    (self.tell)();
                }
                Message::Binary(bytes) if bytes.starts_with(&[255; 4]) => {
                    let watch = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?);
                    if self.state().leader() == Some(id)
                        && bytes.len() <= gemma::RemoteCards::LIMIT + 8
                        && self.lens.pictured(watch.into(), &bytes[8..])
                    {
                        (self.tell)();
                    }
                    line.text("seen").await?;
                }
                Message::Binary(bytes) => {
                    if self.state().leader() == Some(id) {
                        self.receive(&bytes)?;
                    }
                    line.text("received").await?;
                }
                Message::Ping(data) => line.send(10, &data).await?,
                Message::Close => {
                    line.send(8, &[]).await?;
                    break;
                }
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_needs_its_own_link_and_origin() {
        let address = Address::new(false);
        let (listener, link) = address.open().unwrap();
        let here = listener.local_addr().unwrap();
        assert!(here.ip().is_loopback());
        let host = here.to_string();
        let origin = format!("http://{host}");
        let allowed = |path: &str, host: &str, origin: Option<&str>, site: &str| {
            let mut request = Request::get(path)
                .header("Host", host)
                .header("Sec-Fetch-Site", site);
            if let Some(website) = origin {
                request = request.header("Origin", website);
            }
            address.file(&request.body(()).unwrap(), here).is_some()
        };
        let page = link.strip_prefix(&origin).unwrap();
        let cable = format!("{page}cable");
        assert!(allowed(page, &host, None, "none"));
        assert!(allowed(&cable, &host, Some(&origin), "same-origin"));
        assert!(!allowed(&cable, &host, None, "none"));
        assert!(!allowed(
            &cable,
            &host,
            Some("http://elsewhere.test"),
            "same-origin"
        ));
        assert!(!allowed(
            &cable,
            "elsewhere.test",
            Some(&origin),
            "same-origin"
        ));
        assert!(!allowed("/cable", &host, Some(&origin), "same-origin"));
        assert!(!allowed(page, &host, None, "cross-site"));
    }

    #[test]
    fn sending_a_group_to_a_page_reports_the_unavailable_camera() {
        use gemma::{Engine, Graph, Interrupt, Project};
        let root =
            tempfile::tempdir_in(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target"))
                .unwrap();
        let project = Arc::new(Project::open(root.path()).unwrap());
        let mut engine = Engine::under(&Interrupt::default(), root.path()).unwrap();
        let kind = "@gemma/graphics#video-input";
        project.register(&mut engine, kind).unwrap();
        let graph: Graph = serde_json::from_value(serde_json::json!({"nodes":{"stage":{
            "independent":true, "nodes":{"camera":{"kind":kind,"args":{"device":"camera:0"}}}
        }}}))
        .unwrap();
        let graph = engine.settled(graph);
        let mut live = engine.live(&graph).unwrap();
        let ferry = Ferry::default();
        let browser = Browser::new(Address::new(false), ferry.clone(), Arc::new(|| {}));
        ferry.assign(
            BTreeMap::from([("stage".into(), browser.port.clone())]),
            vec![browser.port.clone()],
        );
        assert!(ferry.divide(&graph, &mut live).unwrap());
        assert!(!live.runs("camera"));
        let page = Draft::capture("stage", &graph, &live, &project, |kind| {
            project.nodes[kind].clone()
        })
        .unwrap()
        .build()
        .unwrap();
        assert!(page.faults["camera"].contains("a camera"));
        ferry.assign(BTreeMap::new(), vec![]);
        assert!(ferry.divide(&graph, &mut live).unwrap());
        assert!(live.runs("camera"));
    }

    #[test]
    fn a_browser_group_names_the_file_types_it_cannot_read() {
        use gemma::{Engine, Graph, Interrupt, Project};
        for (kind, name, why) in [
            ("@gemma/graphics#image", "one.qoi", "this kind of picture"),
            ("@gemma/data#load", "one.xlsx", "Excel"),
        ] {
            let root = tempfile::tempdir_in(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target"),
            )
            .unwrap();
            let file = root.path().join(name);
            if name.ends_with(".qoi") {
                image::RgbImage::new(4, 4).save(file).unwrap();
            } else {
                std::fs::write(file, b"PK\x03\x04").unwrap();
            }
            let project = Arc::new(Project::open(root.path()).unwrap());
            let mut engine = Engine::under(&Interrupt::default(), root.path()).unwrap();
            project.register(&mut engine, kind).unwrap();
            let graph: Graph = serde_json::from_value(serde_json::json!({"nodes":{"stage":{
                "independent":true, "nodes":{"reader":{"kind":kind,"values":{"file":name}}}
            }}}))
            .unwrap();
            let graph = engine.settled(graph);
            let live = engine.live(&graph).unwrap();
            let page = Draft::capture("stage", &graph, &live, &project, |kind| {
                project.nodes[kind].clone()
            })
            .unwrap()
            .build()
            .unwrap();
            assert!(
                page.faults
                    .get("reader")
                    .is_some_and(|msg| msg.contains(why)),
                "{:?}",
                page.faults
            );
        }
    }

    #[test]
    fn browser_cables_preserve_picture_bytes_and_values_in_both_directions() {
        let check = r#"
            import assert from "node:assert/strict";
            import { serialize, deserialize, largest } from "./src/parcel.ts";
            import { arrivals, batch, cable } from "./page/cable.ts";
            assert.equal(largest, Number(process.env.MAX_PARCEL));
            assert.deepEqual(deserialize(serialize([, , 1])), [undefined, undefined, 1]);
            const data = new Uint8Array(900*900*4);
            data.set([1,2,3,255],data.length-4);
            const value = { image: {width:900, height:900, data}, list:[20, NaN, -0, undefined], mesh:new Float32Array([0,1,2]) };
            const block = serialize(value);
            const [,items,blocks] = arrivals(batch([["out",false,1,2,block.length]],[block]));
            assert.deepEqual(items,[["out",false,1,2]]);
            assert.deepEqual(deserialize(blocks[0]),value);
            const replies = [];
            const page = cable(packet => replies.push(packet));
            const send = n => page.give([["out",[""],false,"stage",false,true,0]],[serialize({...value,n})]);
            page.lead(true);
            send(0); send(1); send(2);
            assert.equal(replies.length,1);
            page.received();
            assert.equal(replies.length,2);
            const reply = replies[1], count = new DataView(reply).getUint32(0,true);
            assert.deepEqual(deserialize(new Uint8Array(reply,Math.ceil((4+count)/8)*8)),{...value,n:2});
        "#;
        assert!(
            gemma::bun_command()
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .env("MAX_PARCEL", LARGEST.to_string())
                .args(["-e", check])
                .status()
                .unwrap()
                .success()
        );
    }
}
