use super::{
    book::{Assignments, Book, Claim, Destination, Machine, Transfer},
    browser::{Address, Browser},
    cards::Lens,
    ferry::{Ferry, Return},
    find::{self, Found},
    goods::Goods,
    key::{Key, Own},
    pair::{Meeting, Side, spoken},
    pump::{Bell, Port},
    watch::{Host, Invitation, Route, Station},
    wire::{Refusal, Report, Version, Word, build, greeting, hash, hear, name, plain, say, stamp},
};
use quinn::{Connection, Endpoint, RecvStream, SendStream};
use smol::{
    Timer,
    channel::{Receiver, Sender, bounded},
    future,
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

const PATIENCE: Duration = Duration::from_secs(2);
const RETRY: Duration = Duration::from_millis(500);
const ANSWER: Duration = Duration::from_secs(90);
const PARTING: Duration = Duration::from_millis(800);
static LINES: Mutex<Vec<Weak<Line>>> = Mutex::new(vec![]);

type Tell = Arc<dyn Fn() + Send + Sync>;
pub type Plan = Box<dyn FnOnce() -> Result<Goods, String> + Send>;
pub type Buttons = BTreeMap<(String, String), bool>;

struct Delivery {
    ticket: u64,
    goods: Arc<Goods>,
    play: Option<super::Play>,
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

pub async fn within<T>(span: Duration, work: impl Future<Output = T>) -> Option<T> {
    let over = async {
        Timer::after(span).await;
        None
    };
    future::or(async { Some(work.await) }, over).await
}

fn endpoint(place: SocketAddr) -> Option<&'static Endpoint> {
    static V4: OnceLock<Option<Endpoint>> = OnceLock::new();
    static V6: OnceLock<Option<Endpoint>> = OnceLock::new();
    let (socket, bind) = match place {
        SocketAddr::V4(_) => (&V4, SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))),
        SocketAddr::V6(_) => (&V6, SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0))),
    };
    socket.get_or_init(|| Endpoint::client(bind).ok()).as_ref()
}

pub(super) async fn reach(place: SocketAddr, key: Option<Key>) -> Option<Connection> {
    let config = Own::get().ok()?.calls(key).ok()?;
    let calls = endpoint(place)?.connect_with(config, place, "gemma").ok()?;
    within(PATIENCE, calls).await?.ok()
}

async fn meet_again(key: Key) -> Option<Connection> {
    let own = Own::get().ok()?.key;
    let mut place = None;
    find::ask(own, |found| {
        if found.key == key {
            place = Some(found.place);
        }
        place.is_none()
    })
    .await;
    let place = place?;
    let line = reach(place, Some(key)).await?;
    if let Err(error) = Book::change(|book| {
        if let Some(machine) = book.machines.get_mut(&key) {
            machine.place = place;
        }
    }) {
        eprintln!("{error}");
    }
    Some(line)
}

async fn either<T>(
    a: impl Future<Output = Option<T>>,
    b: impl Future<Output = Option<T>>,
) -> Option<T> {
    use futures::future::{Either, select};
    match select(Box::pin(a), Box::pin(b)).await {
        Either::Left((None, rest)) => rest.await,
        Either::Right((None, rest)) => rest.await,
        Either::Left((found, _)) | Either::Right((found, _)) => found,
    }
}

pub(super) async fn locate(place: SocketAddr, key: Key) -> Option<Connection> {
    either(reach(place, Some(key)), meet_again(key)).await
}

fn told(refusal: &Refusal) -> String {
    match refusal {
        Refusal::Build(_) => "It has another version of Gemma.".into(),
        Refusal::Stranger => "It no longer knows this computer. Choose it again.".into(),
        Refusal::Meets => "Another computer is asking it just now.".into(),
        Refusal::Taken(by) => format!("In use by {by}."),
        Refusal::Later(seconds) => format!("It answers again in {seconds} s."),
        Refusal::No => "It said no.".into(),
    }
}

fn title(project: &str) -> String {
    let path = Path::new(project);
    let stem = if path.ends_with("workspace.json") {
        path.parent().and_then(Path::file_name)
    } else {
        path.file_stem()
    };
    plain(&stem.unwrap_or_default().to_string_lossy())
}

fn silent() -> String {
    "It does not answer.".into()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Lamp {
    #[default]
    Off,
    Loads,
    On,
}

#[derive(Default)]
struct Far {
    lamp: Lamp,
    trouble: Option<String>,
    stranger: bool,
    playing: Option<[u8; 32]>,
    installed: Option<Version>,
    transfer: Transfer,
    checking: bool,
    different: bool,
    sent: Option<Arc<Goods>>,
    lit: BTreeSet<String>,
    report: Report,
    screens: BTreeSet<String>,
    missing: BTreeMap<String, String>,
    unsaved: Option<String>,
    ends: bool,
    goods: Option<Delivery>,
    buttons: Buttons,
    plans: VecDeque<(u64, bool, Plan, Option<super::Play>)>,
    waiting: VecDeque<Delivery>,
    loads: bool,
    fault: Option<String>,
    started: Option<Instant>,
}

impl Far {
    fn ready(&self, group: &str, ticket: u64) -> bool {
        self.lamp == Lamp::On
            && self.report.runs
            && !self.loads
            && self.plans.is_empty()
            && self.waiting.is_empty()
            && self.lit == self.screens
            && self.screens.is_subset(&self.report.presented)
            && self.report.groups.contains(group)
            && self.report.applied != 0
            && self.report.applied == self.transfer.version.number
            && self.goods.as_ref().is_some_and(|d| {
                d.ticket == ticket && self.sent.as_ref().is_some_and(|s| Arc::ptr_eq(s, &d.goods))
            })
            && self.problem(group).is_none()
            && !self.different
    }

    fn problem(&self, group: &str) -> Option<String> {
        self.trouble
            .as_ref()
            .or(self.unsaved.as_ref())
            .or(self.report.trouble.as_ref())
            .or_else(|| self.report.screens.get(group))
            .or(self.fault.as_ref())
            .or_else(|| self.missing.get(group))
            .or_else(|| self.report.problems.get(group))
            .cloned()
    }
}

struct Line {
    station: Arc<Station>,
    publish: Bell,
    resume: Mutex<Option<Invitation>>,
    shared: AtomicU64,
    key: Key,
    project: Mutex<String>,
    identity: String,
    port: Arc<Port>,
    lens: Arc<Lens>,
    far: Mutex<Far>,
    detached: Bell,
    kept: AtomicBool,
}

struct Closes(Connection);

impl Drop for Closes {
    fn drop(&mut self) {
        self.0.close(0u32.into(), b"");
    }
}

impl Line {
    fn new(station: Arc<Station>, key: Key, project: &str, told: Claim, book: &Book) -> Arc<Self> {
        let port = Arc::new(Port::default());
        port.remember(told.clone());
        let identity = book.identity(project);
        let transfer = book
            .transfers
            .get(&key)
            .and_then(|t| t.get(&identity))
            .cloned()
            .unwrap_or_default();
        let far = Far {
            checking: !told.groups.is_empty()
                && !book
                    .handoffs
                    .get(&identity)
                    .is_some_and(|h| h.pending() && h.to == Some(key)),
            screens: book
                .handoffs
                .get(&identity)
                .filter(|h| h.home == Some(key))
                .map(|h| h.screens.clone())
                .unwrap_or_default(),
            transfer,
            ..Far::default()
        };
        let resume = book
            .handoffs
            .get(&identity)
            .filter(|h| h.to == Some(key) && !station.active())
            .and_then(|h| h.invitation.clone());
        Arc::new(Self {
            station,
            publish: Default::default(),
            resume: Mutex::new(resume),
            shared: Default::default(),
            key,
            project: Mutex::new(project.to_owned()),
            identity,
            port,
            lens: Arc::default(),
            far: Mutex::new(far),
            detached: Bell::default(),
            kept: AtomicBool::new(false),
        })
    }

    fn wanted(&self) -> BTreeSet<String> {
        match lock(&self.far).ends {
            true => BTreeSet::new(),
            false => self.port.groups(),
        }
    }

    fn confirm(&self, ferry: &Ferry) {
        let ticket = self.port.ticket();
        let mut far = lock(&self.far);
        if far.ready("", ticket) {
            if let Err(error) = ferry.started(Some((&self.port, ticket)), far.screens.clone()) {
                far.unsaved = Some(error);
            } else {
                let state = ferry.state();
                if state.handoff.home == Some(self.key)
                    && self
                        .station
                        .latest()
                        .is_some_and(|show| show.invite.route.number != state.handoff.number)
                    && self.station.route(Route::from(&state.handoff))
                {
                    self.publish.ring();
                }
            }
            return;
        }
        if far.started.is_some_and(|at| at.elapsed() >= PATIENCE)
            && far.report.applied == far.transfer.version.number
            && far.report.applied != 0
            && (far.problem("").is_some() || !far.screens.is_subset(&far.report.presented))
        {
            let mut state = ferry.state();
            if state.handoff.staging() && state.handoff.to == Some(self.key) {
                state.failed = Some(
                    far.problem("")
                        .unwrap_or_else(|| "The new screen did not open.".into()),
                );
                state.nudge();
            }
        }
    }

    fn end(&self) {
        self.lens.hide();
        {
            let mut far = lock(&self.far);
            far.ends = true;
            self.shared.store(0, Ordering::Release);
            far.missing.clear();
            far.goods = None;
            far.plans.clear();
            far.waiting.clear();
            self.port.invalidate();
        }

        self.port.told.ring();
    }

    fn commit(&self, ticket: u64, version: Version) -> Option<super::wire::Memories> {
        let mut far = lock(&self.far);
        if far.ends {
            return None;
        }
        let project = lock(&self.project).clone();
        let saved = self.port.commit(ticket, |claim, memories| {
            let mut transfer = Transfer {
                version,
                memories: far.transfer.memories.clone(),
            };
            transfer.memories.extend(memories.clone());
            transfer.memories.retain(|id, _| claim.nodes.contains(id));
            Book::change(|book| {
                if let Some(handoff) = book.handoffs.get_mut(&self.identity)
                    && handoff.home == Some(self.key)
                    && !handoff.pending()
                {
                    handoff.screens.clone_from(&far.screens);
                }
                book.transfers
                    .entry(self.key)
                    .or_default()
                    .insert(self.identity.clone(), transfer.clone());
                book.owed
                    .entry(self.key)
                    .or_default()
                    .insert(project, claim.clone());
            })?;
            far.transfer = transfer;
            Ok(())
        });
        far.unsaved = saved.err();
        far.unsaved.is_none().then(|| far.transfer.memories.clone())
    }

    fn applied(&self, ferry: &Ferry, ticket: u64, version: Version) {
        let mut far = lock(&self.far);
        if let Some(claim) = self.port.applied(ticket) {
            let project = lock(&self.project).clone();
            far.unsaved = Book::change(|book| {
                book.owed
                    .entry(self.key)
                    .or_default()
                    .insert(project, claim);
            })
            .err();
            ferry.replan();
        }
        if !far.transfer.memories.is_empty()
            || far.transfer.version != version
            || far.unsaved.is_some()
        {
            far.transfer = Transfer {
                version,
                ..Default::default()
            };
            far.unsaved = Book::change(|book| {
                book.transfers
                    .entry(self.key)
                    .or_default()
                    .insert(self.identity.clone(), far.transfer.clone());
            })
            .err();
        }
        far.started = Some(Instant::now());
        far.checking = false;
        far.different = false;
        far.trouble = None;
        if self.station.active() {
            self.publish.ring()
        }
    }

    fn keep(self: &Arc<Self>, ferry: Ferry, tell: Tell) {
        if self.kept.swap(true, Ordering::AcqRel) {
            return;
        }
        {
            let mut lines = lock(&LINES);
            lines.retain(|line| line.strong_count() > 0);
            lines.push(Arc::downgrade(self));
        }
        let line = self.clone();
        smol::spawn(async move {
            future::or(line.detached.wait(), line.maintain(ferry, tell)).await;
        })
        .detach();
    }

    async fn maintain(&self, ferry: Ferry, tell: Tell) {
        loop {
            let wait = {
                let far = lock(&self.far);
                let idle = far.ends || self.port.groups().is_empty();
                if idle && self.port.claim().groups.is_empty() {
                    if far.ends {
                        self.kept.store(false, Ordering::Release);
                        return;
                    }
                    true
                } else {
                    !far.ends && self.port.ticket() == 0
                }
            };
            if wait {
                self.port.told.wait().await;
                continue;
            }
            let done = self.attempt(&ferry, &tell).await;
            ferry.cancel(&self.port);
            let released = done.is_ok();
            if released {
                self.port.remember(Claim::default());
            }
            {
                let mut far = lock(&self.far);
                far.lamp = Lamp::Off;
                match done {
                    Ok(()) => {
                        far.trouble = None;
                    }
                    Err(trouble) => far.trouble = Some(trouble),
                }
            }

            if released {
                ferry.replan();
            } else {
                self.changed(&ferry).await;
            }
            tell();
            future::or(self.port.told.wait(), async {
                Timer::after(RETRY).await;
            })
            .await;
        }
    }

    async fn changed(&self, ferry: &Ferry) {
        let goods = lock(&self.far).goods.as_ref().map(|d| d.goods.clone());
        if let Some(goods) = goods
            && smol::unblock(move || goods.changed()).await
        {
            ferry.replan();
        }
    }

    async fn take_back(
        &self,
        ferry: &Ferry,
        says: &mut SendStream,
        replies: &Receiver<Word>,
    ) -> Option<()> {
        let number = {
            let far = lock(&self.far);
            far.transfer
                .version
                .number
                .max(far.installed.as_ref().map_or(0, |v| v.number))
                .checked_add(1)?
        };
        let taking = self.port.claim().groups.contains("");
        if taking {
            loop {
                {
                    let state = ferry.state();
                    if state.keeper != Some(self.port.id)
                        || !state.handoff.staging()
                        || state
                            .homes
                            .get("")
                            .is_some_and(|next| next.id != self.port.id && next.waiting())
                    {
                        break;
                    }
                }
                self.port.release.wait().await;
            }
        }
        if taking && ferry.state().keeper == Some(self.port.id) {
            let waiting = ferry
                .state()
                .returning
                .as_ref()
                .is_some_and(|r| r.port.id == self.port.id && r.number == number);
            if !waiting {
                say(says, &Word::Recall(number)).await?;
                loop {
                    match replies.recv().await.ok()? {
                        Word::Snapshot(id, memories) if id == number => {
                            let memories = memories
                                .unwrap_or_else(|| lock(&self.far).transfer.memories.clone());
                            let mut state = ferry.state();
                            if !state.handoff.pending() || state.keeper != Some(self.port.id) {
                                return None;
                            }
                            state.returning = Some(Return {
                                port: self.port.clone(),
                                number,
                                stepped: false,
                                since: Instant::now(),
                            });
                            state.returned.extend(memories);
                            break;
                        }
                        Word::Failed(_) => return None,
                        _ => {}
                    }
                }
                ferry.replan();
            }
            while ferry.state().keeper == Some(self.port.id) {
                {
                    let state = ferry.state();
                    if !state.handoff.pending() || state.returning.is_none() {
                        return None;
                    }
                }
                self.port.release.wait().await;
            }
        }
        if taking && ferry.state().handoff.to == Some(self.key) {
            return None;
        }
        let route = Route::from(&ferry.state().handoff);
        say(says, &Word::Stop(number, route)).await?;
        loop {
            let Word::Ended(id, memories) = replies.recv().await.ok()? else {
                continue;
            };
            if id != number {
                return None;
            }
            let receipt = {
                let mut far = lock(&self.far);
                let mut memories = memories.unwrap_or_else(|| far.transfer.memories.clone());
                let claim = self.port.claim();
                memories.retain(|id, _| claim.groups.contains("") && claim.nodes.contains(id));
                if taking {
                    memories.clear();
                }
                let receipt = Transfer {
                    version: Version {
                        number,
                        digest: String::new(),
                    },
                    memories,
                };
                let project = lock(&self.project).clone();
                let saved = Book::change(|book| {
                    book.owed.entry(self.key).or_default().remove(&project);
                    book.transfers.entry(self.key).or_default().insert(
                        self.identity.clone(),
                        Transfer {
                            version: receipt.version.clone(),
                            ..Default::default()
                        },
                    );
                    if !receipt.memories.is_empty() {
                        book.returned.insert(self.identity.clone(), receipt.clone());
                    }
                });
                far.unsaved = saved.err();
                if far.unsaved.is_some() {
                    return None;
                }
                far.transfer = Transfer {
                    version: receipt.version.clone(),
                    ..Default::default()
                };
                far.different = false;
                receipt
            };
            {
                let mut state = ferry.state();
                self.port.remember(Claim::default());
                if state
                    .returning
                    .as_ref()
                    .is_some_and(|r| r.port.id == self.port.id)
                {
                    state.returning = None;
                }
                if !receipt.memories.is_empty() {
                    state.receipt = Some((self.identity.clone(), number));
                    if !state.own.contains("") {
                        state.returned.extend(receipt.memories);
                    }
                }
            }
            let _ = say(says, &Word::Received(number)).await;
            let _ = says.finish();
            ferry.replan();
            let _ = within(PARTING, says.stopped()).await;
            return Some(());
        }
    }

    async fn mirror(&self, line: &Connection, tell: &Tell) -> Option<()> {
        let (mut send, mut read) = line.accept_bi().await.ok()?;
        send.set_priority(-3).ok()?;
        let prior = super::wire::read::<Option<Invitation>>(&mut read, 1 << 20).await?;
        let mut sharing = prior.is_some();
        if prior
            .as_ref()
            .is_some_and(|invite| !self.station.ended(invite))
            && !self.station.active()
        {
            *lock(&self.resume) = prior;
            tell();
        }
        if sharing || self.station.active() {
            self.publish.ring()
        }
        loop {
            self.publish.wait().await;
            if !self.wanted().contains("")
                || lock(&self.far).checking
                || lock(&self.resume).is_some()
            {
                continue;
            }
            let show = self.station.latest();
            if (!sharing && show.is_none()) || show.as_ref().is_some_and(|s| s.revision == 0) {
                continue;
            }
            sharing = show.is_some();
            say(&mut send, &show).await?;
            let revision = super::wire::read::<u64>(&mut read, 64).await?;
            self.shared.store(revision, Ordering::Release);
            if let Some(show) = show
                && revision != 0
                && show
                    .invite
                    .route
                    .target
                    .is_some_and(|(key, _)| key == self.key)
                && Book::read()
                    .ok()?
                    .handoffs
                    .get(&self.identity)
                    .is_some_and(|h| h.invitation.is_some())
            {
                let _ = Book::change(|book| {
                    if let Some(current) = book.handoffs.get_mut(&self.identity)
                        && current.number == show.invite.route.number
                    {
                        current.invitation = None;
                    }
                });
            }
            tell();
        }
    }

    async fn attempt(&self, ferry: &Ferry, tell: &Tell) -> Result<(), String> {
        let known = Book::read()?.machines.remove(&self.key);
        let Machine { place, .. } = known.ok_or("It is not known any more.")?;
        let line = locate(place, self.key).await;
        let line = Closes(line.ok_or_else(silent)?);
        let opened = within(PATIENCE, line.0.open_bi()).await;
        let (mut says, mut hears) = opened.and_then(Result::ok).ok_or_else(silent)?;
        let hello = Word::Hello {
            watch: None,
            build: build().into(),
            name: name(),
            project: self.identity.clone(),
            title: title(&lock(&self.project)),
            meets: None,
        };
        let _ = say(&mut says, &hello).await;
        match within(PATIENCE, hear(&mut hears)).await.flatten() {
            Some(Word::Welcome {
                playing, version, ..
            }) => {
                ferry.welcome(self.key, playing.as_deref(), line.0.rtt() / 2);
                let mut far = lock(&self.far);
                far.installed = version;
                far.sent = None;
                far.playing = playing.map(|playing| {
                    if self.port.claim().groups.contains("") && far.report == Report::default() {
                        far.screens = playing.screens;
                    }
                    playing.session
                });
            }
            Some(Word::Refuse(refusal)) => {
                lock(&self.far).stranger = matches!(refusal, Refusal::Stranger);
                return Err(told(&refusal));
            }
            _ => return Err(silent()),
        }
        {
            let mut state = lock(&self.far);
            (state.lamp, state.trouble, state.stranger) = (Lamp::Loads, None, false);
            state.report = Report::default();
        }
        tell();
        let (sent, replies) = bounded(2);
        let closing = AtomicBool::new(false);
        let talks = async {
            let release = async {
                while !self.wanted().is_empty() && !self.port.releasing() {
                    self.port.release.wait().await;
                }
                true
            };
            let exchange = async {
                self.talk(ferry, &line.0, &mut says, &replies, tell).await;
                false
            };
            if future::or(release, exchange).await {
                self.lens.hide();
                closing.store(true, Ordering::Release);
                if self.port.claim().groups.is_empty() {
                    return true;
                }
                let end = self.take_back(ferry, &mut says, &replies);
                return within(Duration::from_secs(12), end)
                    .await
                    .flatten()
                    .is_some();
            }
            false
        };
        let hears = self.hear(ferry, &mut hears, &sent, tell);
        let echoes = async {
            echo(&line.0).await;
            false
        };
        let pumps = async {
            self.port.pump(ferry, &line.0, |_| async { None }).await;
            if closing.load(Ordering::Acquire) {
                future::pending::<()>().await;
            }
            false
        };
        let changes = async {
            let mut rates = BTreeMap::new();
            loop {
                Timer::after(RETRY).await;
                self.changed(ferry).await;
                self.confirm(ferry);
                let next = self.port.rates();
                if rates != next {
                    rates = next;
                    tell();
                }
            }
        };
        let cards = async {
            self.lens.watch(&line.0, || tell()).await;
            future::pending().await
        };
        let mirror = async {
            self.mirror(&line.0, tell).await;
            future::pending().await
        };
        let done = future::or(
            future::or(talks, hears),
            future::or(
                changes,
                future::or(echoes, future::or(pumps, future::or(cards, mirror))),
            ),
        )
        .await;
        match done {
            true => Ok(()),
            false => Err("The connection is lost.".into()),
        }
    }

    async fn talk(
        &self,
        ferry: &Ferry,
        line: &Connection,
        says: &mut SendStream,
        replies: &Receiver<Word>,
        tell: &Tell,
    ) -> Option<()> {
        let mut joined = super::direct::Joined::new(ferry, &self.port, self.key, line);
        let mut continuing = lock(&self.far).playing.take();
        if let Some(session) = continuing {
            joined.resume(session);
        }
        let mut installed = lock(&self.far).installed.clone();
        let mut shown: Option<Delivery> = None;
        let mut lit = BTreeSet::new();
        let mut rejected = None;
        let mut beat = None;
        let mut quality = BTreeMap::new();
        loop {
            let ticket = self.port.ticket();
            let groups = self.wanted();
            if groups.is_empty() || self.port.releasing() {
                return future::pending().await;
            }
            let now = ferry.state().beat;
            let (next, queued, screens) = {
                let mut far = lock(&self.far);
                far.waiting.retain(|d| d.ticket == ticket);
                let queued = now.is_some() && !far.waiting.is_empty();
                let next = if queued {
                    far.waiting.pop_front().map(|d| (d.goods, d.play))
                } else {
                    let ready = now.is_some() && far.fault.is_none();
                    far.goods
                        .as_mut()
                        .filter(|d| d.ticket == ticket && ready)
                        .map(|d| (d.goods.clone(), d.play.take()))
                };
                (next, queued, far.screens.clone())
            };
            if let (Some((next, play)), Some(now)) = (next, now) {
                if lit != screens
                    || shown.as_ref().is_none_or(|last| {
                        last.ticket != ticket
                            || last.goods.file != next.file
                            || last.goods.text != next.text
                            || last.goods.missing != next.missing
                            || last.goods.list != next.list
                    })
                {
                    if rejected
                        .as_ref()
                        .is_some_and(|last| Arc::ptr_eq(last, &next))
                    {
                        if !queued {
                            self.port.told.wait().await;
                        }
                        continue;
                    }
                    let version = {
                        let far = lock(&self.far);
                        let last = far
                            .transfer
                            .version
                            .number
                            .max(installed.as_ref().map_or(0, |v| v.number));
                        Version::of(
                            last.checked_add(1)?,
                            &next.file,
                            &next.text,
                            &next.list,
                            &groups,
                            &screens,
                        )
                    };
                    let same = installed.as_ref().filter(|v| v.digest == version.digest);
                    let missing =
                        !next.missing.is_empty() && (groups.contains("") || installed.is_some());
                    let observe = installed.is_some()
                        && (missing || same.is_none() && lock(&self.far).checking);
                    if observe || missing {
                        if observe {
                            {
                                let mut far = lock(&self.far);
                                far.different = true;
                                far.checking = true;
                            }
                            joined.applied(&groups, false);
                            tell();
                        }
                        if !queued {
                            self.port.told.wait().await;
                        }
                        continue;
                    }
                    if continuing.is_some()
                        && let Some(current) = same
                        && current.number.checked_add(1) == Some(version.number)
                    {
                        self.applied(ferry, ticket, current.clone());
                        joined.applied(&groups, false);
                        continuing = None;
                        lit.clone_from(&screens);
                        beat = Some(now);
                    } else {
                        let word = Word::Graph {
                            version: version.clone(),
                            title: title(&lock(&self.project)),
                            file: next.file.clone(),
                            text: next.text.clone(),
                            list: next.list.clone(),
                            groups: groups.clone(),
                            screens: screens.clone(),
                        };
                        say(says, &word).await?;
                        let response = match replies.recv().await.ok()? {
                            Word::Want(wanted) => {
                                for hash in wanted {
                                    next.send(line, &hash).await?;
                                }
                                replies.recv().await.ok()?
                            }
                            response @ (Word::Failed(_) | Word::Applied(_)) => response,
                            _ => return None,
                        };
                        let response = if matches!(response, Word::Prepared(id) if id == version.number)
                        {
                            let staging = ferry.state().handoff.staging();
                            {
                                let far = lock(&self.far);
                                if far.ends || !self.port.reserve(ticket, staging) {
                                    return None;
                                }
                            }
                            if self.port.waiting() {
                                ferry.replan();
                                while self.port.waiting() {
                                    if self.port.ticket() != ticket {
                                        return None;
                                    }
                                    self.port.told.wait().await;
                                }
                            }
                            let replace = continuing.take().is_none()
                                && shown.as_ref().is_none_or(|last| {
                                    last.goods.list != next.list || last.goods.file != next.file
                                });
                            let memories = self.commit(ticket, version.clone())?;
                            let keep = ferry.state().routes.contains_key("");
                            let start = Word::Start {
                                number: version.number,
                                keep,
                                session: joined.session(),
                                memories,
                                owners: joined.prepare(&groups, replace),
                                beat: ferry.state().beat?,
                            };
                            say(says, &start).await?;
                            let response = replies.recv().await.ok()?;
                            if matches!(response, Word::Applied(id) if id == version.number) {
                                joined.applied(&groups, replace);
                            }
                            response
                        } else {
                            response
                        };
                        match response {
                            Word::Applied(id) if id == version.number => {
                                self.applied(ferry, ticket, version.clone());
                                installed = Some(version);
                                beat = Some(now);
                                rejected = None;
                                lock(&self.far).missing.clone_from(&next.missing);
                                tell();
                                lit = screens;
                            }
                            Word::Failed(error) => {
                                let mut state = ferry.state();
                                if state.handoff.staging() && state.handoff.to == Some(self.key) {
                                    state.failed = Some(error);
                                    state.nudge();
                                }
                                shown = None;
                                rejected = Some(next);
                                continue;
                            }
                            _ => return None,
                        }
                    }
                    shown = Some(Delivery {
                        ticket,
                        goods: next.clone(),
                        play: None,
                    });
                }
                if let Some(press) = play.filter(|press| press.run == now.run) {
                    if beat != Some(now) {
                        say(says, &Word::Beat(now)).await?;
                        beat = Some(now);
                    }
                    say(says, &Word::Play(press)).await?;
                }
                if queued {
                    continue;
                }
                {
                    let mut far = lock(&self.far);
                    let changed =
                        far.sent.as_ref().is_none_or(|s| !Arc::ptr_eq(s, &next)) || far.lit != lit;
                    far.sent = Some(next);
                    far.lit.clone_from(&lit);
                    drop(far);
                    if changed {
                        self.confirm(ferry);
                        tell();
                    }
                }
                if beat != Some(now) && !lock(&self.far).loads {
                    say(says, &Word::Beat(now)).await?;
                    beat = Some(now);
                }
            }
            if let Some(word) = joined.introduce() {
                say(says, &word).await?;
            }
            let retry = self.port.retries();
            if !retry.is_empty() {
                say(says, &Word::Retry(retry)).await?;
            }
            let next = ferry.downstream(&groups);
            if next != quality {
                quality = next;
                say(says, &Word::Quality(quality.clone())).await?;
            }
            future::or(self.port.told.wait(), async {
                Timer::after(RETRY).await;
            })
            .await;
        }
    }

    async fn hear(
        &self,
        ferry: &Ferry,
        hears: &mut RecvStream,
        sent: &Sender<Word>,
        tell: &Tell,
    ) -> bool {
        loop {
            match hear(hears).await {
                Some(
                    word @ (Word::Want(_)
                    | Word::Prepared(_)
                    | Word::Applied(_)
                    | Word::Snapshot(..)
                    | Word::Failed(_)
                    | Word::Ended(..)),
                ) => {
                    match &word {
                        Word::Failed(error) => {
                            lock(&self.far).trouble = Some(error.clone());
                            tell();
                        }
                        Word::Applied(_) => {
                            lock(&self.far).trouble = None;
                            tell();
                        }
                        _ => {}
                    }
                    if sent.try_send(word).is_err() {
                        return false;
                    }
                }
                Some(Word::Report(mut report)) => {
                    {
                        let mut state = ferry.state();
                        if state.traffic.get(&self.port.id) != Some(&report.traffic) {
                            state
                                .traffic
                                .insert(self.port.id, std::mem::take(&mut report.traffic));
                            state.notify();
                        }
                    }
                    {
                        let mut far = lock(&self.far);
                        far.lamp = match report.runs {
                            true => Lamp::On,
                            false => Lamp::Loads,
                        };
                        far.report = report;
                    }
                    self.confirm(ferry);
                    tell();
                }
                _ => return false,
            }
        }
    }
}

async fn echo(line: &Connection) {
    while let Ok(asked) = line.read_datagram().await {
        if asked.len() == 8 {
            let answer = [&asked[..], &stamp(Instant::now()).to_le_bytes()].concat();
            let _ = line.send_datagram(answer.into());
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Checking(Key),
    Keep(Key, Vec<String>),
    Different(Key, Option<String>),
    Moving(Option<String>),
    Kept(bool),
    Calls,
    Shows(String),
    Waits(String),
    Failed(String),
}

#[derive(Clone)]
pub struct Encounter {
    pub name: String,
    pub group: String,
    pub step: Step,
    number: usize,
    answer: Option<Sender<()>>,
}

#[derive(Default)]
struct Yard {
    retired: bool,
    inspecting: Option<usize>,
    hidden: bool,
    visible: BTreeSet<String>,
    inside: BTreeSet<String>,
    file: Option<String>,
    machines: BTreeMap<Key, Machine>,
    setup: String,
    assignments: Assignments,
    archived: Assignments,
    given: BTreeMap<String, Key>,
    browsers: BTreeMap<String, Arc<Browser>>,
    current: BTreeMap<String, String>,
    opening: bool,
    unsaved: BTreeMap<String, String>,
    lines: BTreeMap<Key, Arc<Line>>,
    encounter: Option<Encounter>,
    number: usize,
    found: Vec<Found>,
    seeks: bool,
}

impl Yard {
    fn book(&mut self) -> Option<Book> {
        Book::read()
            .map_err(|error| self.unsaved.insert(String::new(), error))
            .ok()
    }

    fn progress(&self) -> Step {
        if let Some(problem) = self.unsaved.get("") {
            return Step::Failed(problem.clone());
        }
        let Some(root) = self.given.get("") else {
            return Step::Failed("The show stays here.".into());
        };
        let others = self
            .given
            .values()
            .filter(|key| *key != root)
            .copied()
            .collect::<BTreeSet<_>>();
        if others.len() > super::direct::LINKS {
            return Step::Moving(Some(format!(
                "Keep the editor open. A show can connect directly to at most {} other computers.",
                super::direct::LINKS
            )));
        }
        let mut ready = true;
        for (group, key) in &self.given {
            let line = &self.lines[key];
            let far = lock(&line.far);
            if let Some(error) = far.problem(group) {
                return Step::Moving(Some(error));
            }
            ready &= far.ready(group, line.port.ticket())
                && !line.port.choked()
                && far.report.kept.as_ref().is_some_and(|links| {
                    if key == root {
                        others.is_subset(links)
                    } else {
                        links.contains(root)
                    }
                });
        }
        let line = &self.lines[root];
        if let Some(show) = line.station.latest() {
            ready &= show.revision != 0 && show.revision == line.shared.load(Ordering::Acquire);
        }
        if ready {
            Step::Kept(lock(&self.lines[root].far).report.restart)
        } else {
            Step::Moving(None)
        }
    }
}

struct Shared {
    station: Arc<Station>,
    ferry: Ferry,
    used: AtomicBool,
    view: AtomicU64,
    yard: Mutex<Yard>,
    tell: Mutex<Option<Tell>>,
}

#[derive(Clone)]
pub struct Fleet(Arc<Shared>);

impl PartialEq for Fleet {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, Debug)]
pub struct Home {
    pub key: Option<Key>,
    pub name: Option<String>,
    pub lamp: Lamp,
    pub trouble: Option<String>,
    pub left: Option<String>,
    pub late: Option<Duration>,
    pub pictures: Option<String>,
}

pub struct Known {
    pub key: Key,
    pub name: String,
    pub place: SocketAddr,
    pub there: bool,
    pub met: bool,
}

impl Fleet {
    pub fn new(ferry: Ferry) -> Self {
        Self(Arc::new(Shared {
            station: Default::default(),
            ferry,
            used: AtomicBool::new(false),
            view: AtomicU64::default(),
            yard: Mutex::default(),
            tell: Mutex::default(),
        }))
    }

    pub fn share(&self, title: String, invite: Option<Invitation>) -> Result<Host, String> {
        let fleet = self.clone();
        let wake = Arc::new(move || {
            let yard = lock(&fleet.0.yard);
            if let Some(line) = yard.given.get("").and_then(|key| yard.lines.get(key)) {
                lock(&line.resume).take();
                if !fleet.0.station.active() {
                    let _ = Book::change(|book| {
                        if let Some(handoff) = book.handoffs.get_mut(&line.identity) {
                            handoff.invitation = None;
                        }
                    });
                }
                line.publish.ring();
            }
        });
        Host::start(
            self.0.station.clone(),
            self.0.ferry.clone(),
            title,
            invite,
            wake,
            self.tell(),
        )
    }

    pub fn invitation(&self) -> Option<Invitation> {
        let yard = lock(&self.0.yard);
        let line = yard.lines.get(yard.given.get("")?)?;
        if lock(&line.far).checking {
            return None;
        }
        lock(&line.resume).take()
    }

    pub fn audience(&self) -> Vec<String> {
        let yard = lock(&self.0.yard);
        yard.given
            .get("")
            .and_then(|key| yard.lines.get(key))
            .map(|line| lock(&line.far).report.watching.clone())
            .unwrap_or_default()
    }

    pub fn station(&self) -> &Station {
        &self.0.station
    }

    pub fn ferry(&self) -> &Ferry {
        &self.0.ferry
    }

    pub fn on_change(&self, tell: impl Fn() + Send + Sync + 'static) {
        *lock(&self.0.tell) = Some(Arc::new(tell));
    }

    fn tell(&self) -> Tell {
        let tell = lock(&self.0.tell).clone();
        tell.unwrap_or_else(|| Arc::new(|| ()))
    }

    pub fn open(&self, file: &Path) {
        let file = file.to_string_lossy().into_owned();
        let mut yard = lock(&self.0.yard);
        let Some(book) = yard.book() else {
            yard.file = Some(file);
            self.0.used.store(true, Ordering::Release);
            return;
        };
        yard.machines.clone_from(&book.machines);
        yard.assignments = book.given.get(&file).cloned().unwrap_or_default();
        for (key, groups) in book.owes(&file) {
            let line = Line::new(self.0.station.clone(), key, &file, groups.clone(), &book);
            yard.lines.insert(key, line);
        }
        let identity = book.identity(&file);
        if let Some(receipt) = book.returned.get(&identity) {
            {
                let mut state = self.0.ferry.state();
                state.receipt = Some((identity, receipt.version.number));
                state.returned.extend(receipt.memories.clone());
            }
            self.0.ferry.replan();
        }
        yard.file = Some(file);
        yard.opening = true;
        self.0.used.store(
            !yard.assignments.is_empty() || !yard.lines.is_empty(),
            Ordering::Release,
        );
    }

    pub fn saved(&self, graph: &gemma::Graph) {
        let mut yard = lock(&self.0.yard);
        if yard.assignments.is_empty() && yard.archived.is_empty() {
            return;
        }
        let groups: BTreeSet<_> = graph
            .project()
            .filter_map(|n| n.identity)
            .chain([""])
            .collect();
        let setups: BTreeSet<_> = graph
            .setups
            .iter()
            .map(|s| s.id.as_str())
            .chain([graph.setup_id()])
            .collect();
        let exists = |setup: &str, id: &str| setups.contains(setup) && groups.contains(id);
        let changed = |given: &Assignments, present| {
            given
                .iter()
                .any(|(setup, choices)| choices.keys().any(|id| exists(setup, id) == present))
        };
        if !changed(&yard.assignments, false) && !changed(&yard.archived, true) {
            return;
        }
        let mut archived = yard.archived.clone();
        let changed = Self::patch(&mut yard, |given| {
            for (setup, choices) in &mut *given {
                choices.retain(|id, key| {
                    if exists(setup, id) {
                        return true;
                    }
                    archived
                        .entry(setup.clone())
                        .or_default()
                        .insert(id.clone(), *key);
                    false
                });
            }
            archived.retain(|setup, choices| {
                choices.retain(|id, key| {
                    if !exists(setup, id) {
                        return true;
                    }
                    given
                        .entry(setup.clone())
                        .or_default()
                        .entry(id.clone())
                        .or_insert(*key);
                    false
                });
                !choices.is_empty()
            });
        });
        if changed.is_ok() {
            yard.archived = archived;
            if !yard.opening {
                self.assign(&mut yard);
            }
        }
    }

    pub fn reconcile(&self, graph: &gemma::Graph) {
        let mut yard = lock(&self.0.yard);
        let current: BTreeMap<_, _> = graph
            .groups
            .iter()
            .filter(|group| group.independent)
            .filter_map(|group| Some((group.id.clone(), group.identity.clone()?)))
            .chain([(String::new(), String::new())])
            .collect();
        let switched = yard.setup != graph.setup_id();
        if (switched || yard.current != current)
            && let Some(file) = yard.file.clone()
        {
            let Some(mut book) = yard.book() else { return };
            yard.assignments = book.given.remove(&file).unwrap_or_default();
            yard.machines = book.machines;
        }
        if switched {
            yard.unsaved.clear();
            yard.setup = graph.setup_id().into();
            for line in yard.lines.values() {
                lock(&line.far).screens.clear();
            }
        }
        if let Some(meeting) = &yard.encounter
            && (switched || yard.current.get(&meeting.group) != current.get(&meeting.group))
        {
            yard.number += 1;
            yard.encounter = None;
        }
        yard.unsaved.retain(|id, _| current.contains_key(id));
        yard.current = current;
        self.assign(&mut yard);
    }

    fn assign(&self, yard: &mut Yard) {
        let chosen = yard.assignments.get(&yard.setup);
        let archived = yard.archived.get(&yard.setup);
        let keep = match chosen.and_then(|choices| choices.get("")) {
            Some(Destination::Computer(key)) => Some(*key),
            _ => None,
        };
        let mut pages = BTreeMap::new();
        let next = yard
            .current
            .iter()
            .filter_map(|(id, identity)| {
                let choice = chosen
                    .and_then(|choices| choices.get(identity))
                    .or_else(|| archived?.get(identity));
                match choice {
                    Some(Destination::Browser(address)) if !id.is_empty() => {
                        pages.insert(id.clone(), *address);
                        None
                    }
                    Some(Destination::Computer(key)) => Some((id.clone(), *key)),
                    _ => Some((id.clone(), keep?)),
                }
            })
            .collect();
        let opening = std::mem::take(&mut yard.opening);
        if (opening || yard.given.get("").copied() != keep)
            && let Some(file) = &yard.file
            && (keep.is_some() || !yard.lines.is_empty())
        {
            let mut project = String::new();
            let mut handoff = Default::default();
            let saved = Book::change(|book| {
                project = book.identity(file);
                let record = book.handoffs.entry(project.clone()).or_default();
                if record.to != keep {
                    record.select(keep);
                    record.invitation = self.0.station.latest().map(|show| show.invite.clone());
                }
                handoff = record.clone();
            });
            if let Err(error) = saved {
                yard.unsaved.insert(String::new(), error);
                return;
            }
            let keeper = handoff
                .home
                .and_then(|key| yard.lines.get(&key))
                .map(|line| line.port.id);
            let resume = handoff.home.filter(|_| opening);
            self.0.ferry.reconnect(resume);
            self.0.ferry.select(project, handoff, keeper);
        }
        let changed = yard.browsers.len() != pages.len()
            || yard
                .browsers
                .iter()
                .any(|(group, browser)| pages.get(group) != Some(&browser.address));
        if yard.given != next || changed || opening && !yard.lines.is_empty() {
            let Some(book) = yard.book() else { return };
            yard.browsers
                .retain(|group, browser| pages.get(group) == Some(&browser.address));
            for (id, address) in pages {
                yard.browsers.entry(id).or_insert_with(|| {
                    Arc::new(Browser::new(address, self.0.ferry.clone(), self.tell()))
                });
            }
            yard.given = next;
            self.arrange(yard, &book);
        }
    }

    fn patch(yard: &mut Yard, change: impl FnOnce(&mut Assignments)) -> Result<(), String> {
        let file = yard
            .file
            .as_ref()
            .ok_or("Save this project before choosing a computer.")?;
        let mut next = Assignments::new();
        let mut machines = BTreeMap::new();
        Book::change(|book| {
            machines.clone_from(&book.machines);
            let given = book.given.entry(file.clone()).or_default();
            change(given);
            given.retain(|_, choices| !choices.is_empty());
            next.clone_from(given);
        })?;
        yard.assignments = next;
        yard.machines = machines;
        Ok(())
    }

    fn arrange(&self, yard: &mut Yard, book: &Book) {
        self.0.used.store(true, Ordering::Release);
        let Some(file) = yard.file.clone() else {
            return;
        };
        let wanted: BTreeSet<_> = yard.given.values().copied().collect();
        for key in &wanted {
            let line = yard.lines.entry(*key);
            let line = line.or_insert_with(|| {
                Line::new(self.0.station.clone(), *key, &file, Claim::default(), book)
            });
            lock(&line.far).ends = false;
        }
        for (key, line) in &yard.lines {
            if !wanted.contains(key) {
                line.end();
            }
            line.keep(self.0.ferry.clone(), self.tell());
        }
        let homes = yard.given.iter();
        let homes = homes.map(|(group, choice)| (group.clone(), yard.lines[choice].port.clone()));
        let homes = homes.chain(
            yard.browsers
                .iter()
                .map(|(id, browser)| (id.clone(), browser.port.clone())),
        );
        let ports = yard
            .lines
            .values()
            .map(|line| line.port.clone())
            .chain(yard.browsers.values().map(|browser| browser.port.clone()))
            .collect();
        self.0.ferry.assign(homes.collect(), ports);
    }

    pub fn showing(&self, group: &str, nodes: &[String]) -> bool {
        let yard = lock(&self.0.yard);
        let Some(line) = yard.given.get(group).and_then(|key| yard.lines.get(key)) else {
            return false;
        };
        let far = lock(&line.far);
        nodes.iter().any(|node| far.screens.contains(node))
    }

    pub fn screens(&self, group: &str, nodes: Vec<String>, show: bool) {
        let yard = lock(&self.0.yard);
        let Some(line) = yard.given.get(group).and_then(|key| yard.lines.get(key)) else {
            return;
        };
        let mut far = lock(&line.far);
        if show {
            far.screens.extend(nodes);
        } else {
            far.screens.retain(|id| !nodes.contains(id));
        }
        drop(far);
        line.port.told.ring();
        drop(yard);
        self.tell()();
    }

    pub fn give(&self, group: &str, to: Option<Key>) {
        let mut yard = lock(&self.0.yard);
        self.offer(&mut yard, group, to);
        drop(yard);
        self.tell()();
    }

    fn offer(&self, yard: &mut Yard, group: &str, to: Option<Key>) {
        if group.is_empty()
            && let Some(key) = to
            && let Some(machine) = yard.machines.get(&key)
        {
            yard.hidden = false;
            if yard.given.get("") != Some(&key) {
                yard.number += 1;
                yard.encounter = Some(Encounter {
                    name: machine.name.clone(),
                    group: String::new(),
                    step: Step::Checking(key),
                    number: yard.number,
                    answer: None,
                });
            }
        } else {
            if group.is_empty() {
                yard.encounter = None;
            }
            self.choose(yard, group, to);
        }
    }

    pub fn network(&self, group: &str) -> Option<bool> {
        Some(lock(&self.0.yard).browsers.get(group)?.address.network)
    }

    pub fn can_share(&self) -> bool {
        Address::local().is_some()
    }

    pub fn browser(&self, group: &str, network: bool) {
        if group.is_empty() || network && !self.can_share() {
            return;
        }
        let mut yard = lock(&self.0.yard);
        if yard
            .browsers
            .get(group)
            .is_some_and(|browser| browser.address.network == network)
        {
            return;
        }
        self.place(
            &mut yard,
            group,
            Some(Destination::Browser(Address::new(network))),
        );
        drop(yard);
        self.tell()();
    }

    pub fn link(&self, group: &str) -> Option<(String, bool)> {
        lock(&self.0.yard).browsers.get(group)?.link()
    }

    pub fn pages(
        &self,
        mut draft: impl FnMut(&str) -> Result<crate::page::browser::Draft, String>,
    ) {
        let pages = lock(&self.0.yard).browsers.clone();
        for (id, page) in &pages {
            if page.port.wants().groups.contains(id) {
                let edited = std::time::SystemTime::now();
                page.load(draft(id), edited);
            }
        }
    }

    fn choose(&self, yard: &mut Yard, group: &str, to: Option<Key>) {
        self.place(yard, group, to.map(Destination::Computer));
    }

    fn place(&self, yard: &mut Yard, group: &str, to: Option<Destination>) {
        let Some(identity) = yard.current.get(group).cloned() else {
            return;
        };
        let setup = yard.setup.clone();
        self.0.used.store(true, Ordering::Release);
        match Self::patch(yard, |given| {
            let choices = given.entry(setup.clone()).or_default();
            if let Some(key) = to {
                choices.insert(identity.clone(), key);
            } else {
                choices.remove(&identity);
            }
        }) {
            Ok(()) => {
                if let Some(choices) = yard.archived.get_mut(&setup) {
                    choices.remove(&identity);
                }
                yard.unsaved.remove(group);
                self.assign(yard);
            }
            Err(error) => {
                yard.unsaved.insert(group.to_owned(), error);
            }
        }
    }

    pub fn check_move(&self) {
        let (to, home, error) = {
            let mut state = self.0.ferry.state();
            if !state.handoff.pending() && state.handoff.home.is_none() && self.0.station.active() {
                self.0.station.route(Route {
                    number: state.handoff.number,
                    target: None,
                });
            }
            if state.handoff.to.is_none()
                && state.handoff.pending()
                && state
                    .returning
                    .as_ref()
                    .is_some_and(|r| r.since.elapsed() > PATIENCE)
            {
                state.failed = Some("The show could not start here.".into());
            }
            let Some(error) = state.failed.take() else {
                return;
            };
            (state.handoff.to, state.handoff.home, error)
        };
        let mut yard = lock(&self.0.yard);
        if yard.given.get("").copied() == to {
            self.choose(&mut yard, "", home);
            yard.unsaved.insert(
                String::new(),
                format!("The show stayed where it was. {error}"),
            );
        }
    }

    pub fn close(&self) {
        if !self.0.used.load(Ordering::Acquire) {
            return;
        }
        let mut yard = lock(&self.0.yard);
        let home = {
            let mut state = self.0.ferry.state();
            state.handoff.to = state.handoff.home;
            state.handoff.home
        };
        let keep = home.is_some();
        for line in std::mem::take(&mut yard.lines).into_values() {
            let wanted = line.wanted();
            if home == Some(line.key)
                || keep && !wanted.is_empty() && !wanted.contains("") && !line.port.releasing()
            {
                line.detached.ring();
            } else {
                line.end();
            }
        }
        *yard = Yard::default();
        self.0.view.fetch_add(1, Ordering::Release);
        self.0.used.store(false, Ordering::Release);
        if !keep {
            self.0.ferry.reconnect(None);
            self.0.ferry.assign(BTreeMap::new(), vec![]);
        }
    }

    pub fn rename(&self, to: &Path, copied: bool) {
        let mut yard = lock(&self.0.yard);
        let next = to.to_string_lossy().into_owned();
        let Some(last) = yard.file.replace(next.clone()).filter(|last| *last != next) else {
            return;
        };
        let mut given = Assignments::new();
        for line in yard.lines.values() {
            *lock(&line.project) = next.clone();
            line.port.invalidate();
            let mut far = lock(&line.far);
            far.goods = None;
            far.plans.clear();
            far.waiting.clear();
        }
        if let Err(error) = Book::change(|book| {
            given = book.given.get(&last).cloned().unwrap_or_default();
            if given.is_empty() && yard.lines.is_empty() {
                return;
            }
            let identity = book.identity(&last);
            if copied {
                book.identities
                    .insert(last.clone(), hash(&super::key::random()));
            } else {
                book.given.remove(&last);
                book.identities.remove(&last);
            }
            for owed in book.owed.values_mut() {
                if let Some(groups) = owed.remove(&last) {
                    owed.insert(next.clone(), groups);
                }
            }
            book.identities.insert(next.clone(), identity);
            book.given.insert(next, given.clone());
        }) {
            for id in yard.given.keys().cloned().collect::<Vec<_>>() {
                yard.unsaved.insert(id, error.clone());
            }
        } else {
            yard.assignments = given;
            self.assign(&mut yard);
        }
        self.0.ferry.replan();
    }

    pub fn load(
        &self,
        play: Option<(String, i64)>,
        mut make: impl FnMut(PathBuf, BTreeSet<String>, BTreeSet<String>) -> (Buttons, Plan),
    ) {
        let (file, lines) = {
            let yard = lock(&self.0.yard);
            let Some(file) = &yard.file else { return };
            (
                PathBuf::from(file),
                yard.lines.values().cloned().collect::<Vec<_>>(),
            )
        };
        for line in lines {
            let ticket = line.port.ticket();
            let Claim { groups, nodes } = line.port.wants();
            {
                let mut far = lock(&line.far);
                if groups.is_empty() || far.ends {
                    continue;
                }
                far.screens.retain(|id| nodes.contains(id));
            }
            let play = play
                .as_ref()
                .filter(|(id, _)| nodes.contains(id))
                .map(|(id, value)| super::Play {
                    node: id.clone(),
                    value: *value,
                    run: self.0.ferry.state().run,
                });
            let (buttons, plan) = make(file.clone(), groups, nodes);
            let mut far = lock(&line.far);
            if far.ends || line.port.ticket() != ticket {
                continue;
            }
            let pressed = play.is_some() || buttons != far.buttons;
            far.buttons = buttons;
            if !pressed
                && let Some(last) = far.plans.back_mut()
                && last.3.is_none()
            {
                last.2 = plan;
                last.0 = ticket;
                continue;
            }
            if far.plans.len() + far.waiting.len() >= 128 {
                line.port.choke();
                far.plans.clear();
                far.waiting.clear();
            }
            far.plans.push_back((ticket, pressed, plan, play));
            if std::mem::replace(&mut far.loads, true) {
                continue;
            }
            drop(far);
            let tell = self.tell();
            smol::spawn(async move {
                loop {
                    let next = {
                        let mut far = lock(&line.far);
                        far.loads = !far.plans.is_empty();
                        if !far.loads {
                            line.port.told.ring();
                        }
                        far.plans.pop_front()
                    };
                    let Some((ticket, pressed, plan, play)) = next else {
                        return;
                    };
                    let made = smol::unblock(plan).await;
                    {
                        let mut far = lock(&line.far);
                        if far.ends || line.port.ticket() != ticket {
                            continue;
                        }
                        match made {
                            Ok(goods) => {
                                far.fault = None;
                                far.missing.clone_from(&goods.missing);
                                if (pressed || far.goods.as_ref().is_some_and(|d| d.play.is_some()))
                                    && let Some(last) =
                                        far.goods.take().filter(|d| d.ticket == ticket)
                                {
                                    far.waiting.push_back(last);
                                }
                                far.goods = Some(Delivery {
                                    ticket,
                                    goods: Arc::new(goods),
                                    play,
                                });
                            }
                            Err(fault) => far.fault = Some(fault),
                        }
                    }
                    line.port.told.ring();
                    tell();
                }
            })
            .detach();
        }
    }

    pub fn home(&self, group: &str) -> Option<Home> {
        if !self.0.used.load(Ordering::Acquire) {
            return None;
        }
        let yard = lock(&self.0.yard);
        let given = yard.given.get(group);
        let unsaved = yard.unsaved.get(group).cloned().or_else(|| {
            yard.lines.values().find_map(|line| {
                let far = lock(&line.far);
                let error = far.unsaved.as_ref()?;
                line.port
                    .claim()
                    .groups
                    .contains(group)
                    .then(|| error.clone())
            })
        });
        let left = yard
            .lines
            .values()
            .find(|line| Some(&line.key) != given && line.port.claim().groups.contains(group));
        let browser = yard.browsers.get(group);
        if given.is_none() && browser.is_none() && left.is_none() && unsaved.is_none() {
            return None;
        }
        let called = |key: &Key| {
            let machine = yard.machines.get(key);
            machine.map_or_else(
                || "A computer".to_owned(),
                |machine| {
                    if yard
                        .machines
                        .iter()
                        .any(|(other, m)| other != key && m.name == machine.name)
                    {
                        format!("{} ({})", machine.name, machine.place)
                    } else {
                        machine.name.clone()
                    }
                },
            )
        };
        let mut home = Home {
            key: given.copied(),
            name: given.map(called),
            lamp: Lamp::Off,
            trouble: None,
            left: left.map(|line| called(&line.key)),
            late: None,
            pictures: None,
        };
        if let Some(line) = given.and_then(|key| yard.lines.get(key)) {
            let local_delay = self.0.ferry.state().sound_delays.get(group).copied();
            let far = lock(&line.far);
            home.lamp = if far.lamp == Lamp::On && !far.ready(group, line.port.ticket()) {
                Lamp::Loads
            } else {
                far.lamp
            };
            home.trouble = far.problem(group);
            if line.port.choked() {
                let trouble = "The line is too slow to keep up.";
                home.trouble.get_or_insert_with(|| trouble.into());
            }
            if home.lamp == Lamp::On {
                home.pictures = line
                    .port
                    .rates()
                    .remove(group)
                    .or_else(|| far.report.pictures.get(group).cloned());
                let remote_delay = far.report.sound_delays.get(group).copied();
                if let Some(ms) = local_delay.max(remote_delay) {
                    let label = format!("Sound {ms} ms");
                    home.pictures = Some(match home.pictures {
                        Some(pictures) => format!("{pictures} · {label}"),
                        None => label,
                    });
                }
            }
            home.late = line.port.late().filter(|_| far.lamp == Lamp::On);
        }
        if let Some(browser) = browser {
            browser.status(&mut home);
        }
        home.trouble = unsaved.or(home.trouble);
        if group.is_empty() {
            let state = self.0.ferry.state();
            if state.handoff.pending() || left.is_some() {
                let name = state
                    .handoff
                    .home
                    .as_ref()
                    .map(called)
                    .unwrap_or_else(|| "This computer".into());
                home.trouble = Some(format!(
                    "{name} is running the show. Another copy may be running."
                ));
            }
        }
        Some(home)
    }

    pub fn used(&self) -> bool {
        self.0.used.load(Ordering::Acquire)
    }

    pub fn view(&self) -> u64 {
        self.0.view.load(Ordering::Acquire)
    }

    pub fn retire(&self) {
        let mut yard = lock(&self.0.yard);
        yard.retired = true;
        yard.visible.clear();
        yard.inside.clear();
        self.0.view.fetch_add(1, Ordering::Release);
        for line in yard.lines.values() {
            line.lens.hide();
        }
        for page in yard.browsers.values() {
            page.lens().hide();
        }
    }

    pub fn see(&self, visible: &[String], inside: BTreeSet<String>) {
        let mut yard = lock(&self.0.yard);
        let shown = visible.iter().cloned().collect();
        if !yard.retired && yard.visible == shown && yard.inside == inside {
            return;
        }
        yard.retired = false;
        self.0.view.fetch_add(1, Ordering::Release);
        yard.visible = shown;
        yard.inside = inside;
        if visible.is_empty() && yard.inside.is_empty() {
            for line in yard.lines.values() {
                line.lens.hide();
            }
            for page in yard.browsers.values() {
                page.lens().hide();
            }
        }
        if !yard.lines.is_empty() || !yard.browsers.is_empty() {
            self.tell()();
        }
    }

    pub fn look(
        &self,
        live: &mut gemma::LiveGraph,
        view: u64,
        ids: &[String],
        inspect: Option<&gemma::Connection>,
        screen: &gemma::PreviewView,
    ) {
        let mut cards = gemma::RemoteCards::default();
        let yard = lock(&self.0.yard);
        if yard.retired || view != self.view() {
            return;
        }
        let peers = yard.lines.values().filter_map(|line| {
            if lock(&line.far).ends || line.port.releasing() {
                line.lens.hide();
                return None;
            }
            Some((&line.port, &line.lens))
        });
        let pages = yard.browsers.values().map(|page| (&page.port, page.lens()));
        for (port, lens) in peers.chain(pages) {
            let claim = port.wants();
            let visible: Vec<_> = ids
                .iter()
                .filter(|id| yard.visible.contains(*id) && claim.nodes.contains(*id))
                .cloned()
                .collect();
            let wire = inspect
                .filter(|wire| claim.nodes.contains(&wire.from.node))
                .cloned();
            let inside = yard.inside.intersection(&claim.nodes).cloned().collect();
            let peer = Arc::downgrade(lens);
            cards.gestures(&visible, move |request| {
                peer.upgrade()
                    .ok_or("The other computer disconnected.")?
                    .gesture(request)
            });
            lens.look(visible, inside, wire, screen, &mut cards);
        }
        for page in yard.browsers.values() {
            page.faults(&mut cards);
        }
        live.borrow_cards(cards);
    }

    pub fn seek(&self) {
        let mut yard = lock(&self.0.yard);
        if std::mem::replace(&mut yard.seeks, true) {
            return;
        }
        yard.found.clear();
        if let Some(book) = yard.book() {
            yard.machines = book.machines;
        }
        let fleet = self.clone();
        smol::spawn(async move {
            if let Ok(own) = Own::get() {
                find::ask(own.key, |found| {
                    let mut yard = lock(&fleet.0.yard);
                    if yard.found.len() < 64
                        && yard.found.iter().all(|other| other.key != found.key)
                    {
                        yard.found.push(found);
                        drop(yard);
                        fleet.tell()();
                    }
                    true
                })
                .await;
            }
            lock(&fleet.0.yard).seeks = false;
            fleet.tell()();
        })
        .detach();
    }

    pub fn known(&self) -> Vec<Known> {
        let yard = lock(&self.0.yard);
        let machines = yard.machines.iter();
        let mut known: Vec<_> = machines
            .map(|(key, Machine { name, place })| {
                let found = yard.found.iter().find(|found| found.key == *key);
                let line = yard.lines.get(key);
                let runs = line.is_some_and(|line| lock(&line.far).lamp != Lamp::Off);
                let stranger = line.is_some_and(|line| lock(&line.far).stranger);
                Known {
                    key: *key,
                    name: name.clone(),
                    place: found.map_or(*place, |found| found.place),
                    there: found.is_some() || runs,
                    met: !stranger,
                }
            })
            .collect();
        known.sort_by(|a, b| a.name.cmp(&b.name));
        for found in &yard.found {
            if known.iter().all(|known| known.key != found.key) {
                known.push(Known {
                    key: found.key,
                    name: found.name.clone(),
                    place: found.place,
                    there: true,
                    met: false,
                });
            }
        }
        let mut labels = BTreeMap::new();
        for computer in &known {
            *labels.entry(computer.name.clone()).or_insert(0) += 1;
        }
        for computer in &mut known {
            if labels[&computer.name] > 1 {
                computer.name = format!("{} · {}", computer.place, computer.name);
            }
        }
        known
    }

    pub fn holding(&self) -> BTreeSet<String> {
        let yard = lock(&self.0.yard);
        let mut held = BTreeSet::new();
        for line in yard.lines.values() {
            let far = lock(&line.far);
            if !far.ends && line.port.planned().groups.contains("") {
                held.extend(far.screens.difference(&far.report.presented).cloned());
            }
        }
        held
    }

    pub fn inspect(&self) -> Option<usize> {
        let mut yard = lock(&self.0.yard);
        let encounter = yard.encounter.as_ref()?;
        if !matches!(encounter.step, Step::Checking(_)) || yard.inspecting == Some(encounter.number)
        {
            return None;
        }
        let number = encounter.number;
        yard.inspecting = Some(number);
        Some(number)
    }

    pub fn inspected(&self, number: usize, result: Result<Vec<String>, String>) {
        let mut yard = lock(&self.0.yard);
        if let Some(encounter) = &mut yard.encounter
            && encounter.number == number
            && let Step::Checking(key) = encounter.step
        {
            encounter.step = match result {
                Ok(ids) => Step::Keep(key, ids),
                Err(error) => Step::Failed(error),
            };
        }
        drop(yard);
        self.tell()();
    }

    pub fn encounter(&self) -> Option<Encounter> {
        let yard = lock(&self.0.yard);
        if !yard.hidden
            && let Some((key, line)) = yard
                .lines
                .iter()
                .find(|(_, line)| !line.wanted().is_empty() && lock(&line.far).different)
        {
            let far = lock(&line.far);
            return Some(Encounter {
                name: yard.machines.get(key)?.name.clone(),
                group: String::new(),
                number: yard.number,
                step: Step::Different(*key, far.missing.values().next().cloned()),
                answer: None,
            });
        }
        let mut encounter = yard.encounter.clone()?;
        if matches!(encounter.step, Step::Moving(_)) {
            encounter.step = yard.progress();
            if matches!(encounter.step, Step::Kept(_))
                && (self.0.ferry.state().handoff.pending()
                    || yard.lines.iter().any(|(key, line)| {
                        yard.given.get("") != Some(key) && line.port.claim().groups.contains("")
                    }))
            {
                encounter.step = Step::Moving(None);
            }
            if let Step::Moving(note) = &mut encounter.step {
                let state = self.0.ferry.state();
                let status = if state.handoff.pending() {
                    let home = state
                        .handoff
                        .home
                        .and_then(|key| yard.machines.get(&key))
                        .map_or("This computer", |m| m.name.as_str());
                    format!("{home} is still running the show. Another copy may be running.")
                } else {
                    format!("{} took over the show.", encounter.name)
                };
                *note = Some(match note {
                    Some(detail) => format!("{detail} {status}"),
                    None => format!("{status} Keep the project open until the move is complete."),
                });
            }
        }
        Some(encounter)
    }

    pub fn replace(&self, key: Key) {
        let mut yard = lock(&self.0.yard);
        if let Some(line) = yard.lines.get(&key) {
            let mut far = lock(&line.far);
            if !far.missing.is_empty() {
                return;
            }
            far.checking = false;
            far.different = false;
            line.port.told.ring();
        }
        yard.hidden = false;
        drop(yard);
        self.tell()();
    }

    pub fn agree(&self, screens: Vec<String>) {
        let mut yard = lock(&self.0.yard);
        if let Some(encounter) = &mut yard.encounter {
            match &encounter.step {
                Step::Shows(digits) => {
                    encounter.step = Step::Waits(digits.clone());
                    if let Some(answer) = &encounter.answer {
                        let _ = answer.try_send(());
                    }
                }
                Step::Keep(key, _) => {
                    let key = *key;
                    encounter.step = Step::Moving(None);
                    self.choose(&mut yard, "", Some(key));
                    if let Some(line) = yard.lines.get(&key) {
                        lock(&line.far).screens.extend(screens);
                        line.port.told.ring();
                    }
                }
                _ => {}
            }
        }
        drop(yard);
        self.tell()();
    }

    pub fn part(&self) {
        let mut yard = lock(&self.0.yard);
        yard.encounter = None;
        yard.hidden = true;
        yard.number += 1;
        drop(yard);
        self.tell()();
    }

    pub fn meet(&self, called: &str, place: SocketAddr, group: &str) {
        let (answer, answered) = bounded(1);
        let number = {
            let mut yard = lock(&self.0.yard);
            yard.number += 1;
            yard.encounter = Some(Encounter {
                name: plain(called),
                group: group.to_owned(),
                step: Step::Calls,
                number: yard.number,
                answer: Some(answer),
            });
            yard.number
        };
        self.tell()();
        let fleet = self.clone();
        smol::spawn(async move {
            let turn = |step: Step, name: Option<String>| {
                let mut yard = lock(&fleet.0.yard);
                let ours = yard.encounter.as_mut();
                let Some(ours) = ours.filter(|ours| ours.number == number) else {
                    return false;
                };
                ours.step = step;
                ours.name = name.unwrap_or(std::mem::take(&mut ours.name));
                drop(yard);
                fleet.tell()();
                true
            };
            let left = async {
                loop {
                    Timer::after(Duration::from_millis(100)).await;
                    if lock(&fleet.0.yard).number != number {
                        return Err(String::new());
                    }
                }
            };
            let compared = compare(place, &answered, &turn);
            match future::or(compared, left).await {
                Ok((key, machine)) => {
                    if let Err(error) = Book::change(|book| {
                        book.machines.insert(key, machine.clone());
                    }) {
                        turn(Step::Failed(error), None);
                        return;
                    }
                    {
                        let mut yard = lock(&fleet.0.yard);
                        let Some(ours) = yard.encounter.take_if(|ours| ours.number == number)
                        else {
                            return;
                        };
                        yard.machines.insert(key, machine);
                        fleet.offer(&mut yard, &ours.group, Some(key));
                    }
                    fleet.tell()();
                }
                Err(trouble) => {
                    turn(Step::Failed(trouble), None);
                }
            }
        })
        .detach();
    }
}

async fn compare(
    place: SocketAddr,
    answered: &smol::channel::Receiver<()>,
    turn: &impl Fn(Step, Option<String>) -> bool,
) -> Result<(Key, Machine), String> {
    let nobody = || "Nobody answers there.".to_owned();
    let own = Own::get()?;
    let line = Closes(reach(place, None).await.ok_or_else(nobody)?);
    let key = Key::of(&line.0).ok_or_else(nobody)?;
    let opened = within(PATIENCE, line.0.open_bi()).await;
    let (mut says, mut hears) = opened.and_then(Result::ok).ok_or_else(nobody)?;
    let meeting = Meeting::new(Side::Editor, own.key, key);
    let hello = Word::Hello {
        watch: None,
        build: build().into(),
        name: name(),
        project: String::new(),
        title: String::new(),
        meets: Some(meeting.seal()),
    };
    let _ = say(&mut says, &hello).await;
    let (called, seal) = match within(PATIENCE, greeting(&mut hears)).await.flatten() {
        Some(Word::Meet { name, seal }) => (plain(&name), seal),
        Some(Word::Refuse(refusal)) => return Err(told(&refusal)),
        _ => return Err(nobody()),
    };
    let _ = say(&mut says, &Word::Open(meeting.secret)).await;
    let theirs = match within(PATIENCE, greeting(&mut hears)).await.flatten() {
        Some(Word::Open(theirs)) => theirs,
        _ => return Err(silent()),
    };
    let digits = meeting.digits(&seal, &theirs);
    let digits = digits.ok_or("Something between the two computers changes what they say.")?;
    turn(Step::Shows(spoken(digits)), Some(called.clone()));
    let agreed = async { answered.recv().await.is_ok() };
    let welcomed = async {
        match within(ANSWER, greeting(&mut hears)).await.flatten() {
            Some(Word::Welcome { .. }) => Ok(()),
            Some(Word::Refuse(refusal)) => Err(told(&refusal)),
            _ => Err(silent()),
        }
    };
    let both = futures::future::try_join(welcomed, async {
        match agreed.await {
            true => Ok(()),
            false => Err(String::new()),
        }
    });
    both.await?;
    let machine = Machine {
        name: called,
        place,
    };
    Ok((key, machine))
}

pub fn place(text: &str) -> Option<SocketAddr> {
    use std::net::ToSocketAddrs as _;
    let text = text.trim();
    let whole = text.parse().ok();
    whole.or_else(|| {
        let found = match text.rsplit_once(':') {
            Some((host, port)) if !host.contains(':') => {
                (host, port.parse().ok()?).to_socket_addrs()
            }
            _ => (text, find::PORT).to_socket_addrs(),
        }
        .ok()?;
        found.min_by_key(SocketAddr::is_ipv6)
    })
}

pub fn part() {
    let end = Instant::now() + PARTING;
    let ends = || {
        let lines = lock(&LINES);
        lines.iter().filter_map(Weak::upgrade).any(|line| {
            let far = lock(&line.far);
            far.ends && far.lamp != Lamp::Off
        })
    };
    while ends() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
}
