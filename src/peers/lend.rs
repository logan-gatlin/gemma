mod restart;

use super::{
    book::{admit, guests},
    ferry::Ferry,
    find,
    goods::{Depot, Package, depot, receive},
    key::{Key, Own},
    lead::within,
    pair::{Guard, Meeting, Side, spoken},
    pump::Port,
    watch::{self, Station, Visit},
    wire::{
        Beat, Memories, Owners, Refusal, Report, Version, Word, build, greeting, hear, name, plain,
        say, stamp,
    },
};
use quinn::{Connection, Endpoint, Incoming, RecvStream, SendStream};
use smol::{
    Timer,
    channel::{Receiver, Sender, bounded},
    future,
};
use std::{
    collections::BTreeSet,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

const PATIENCE: Duration = Duration::from_secs(5);
const ANSWER: Duration = Duration::from_secs(60);
const LAST: Duration = Duration::from_secs(1);
const PINGS: (u32, Duration, Duration) =
    (16, Duration::from_millis(50), Duration::from_millis(250));

pub struct Update {
    pub memories: Memories,
    pub owners: Owners,
    pub groups: BTreeSet<String>,
    pub screens: BTreeSet<String>,
    pub beat: Option<Beat>,
    pub applied: Sender<Result<(), String>>,
}

pub enum Order {
    Play(super::Play),
    Look(Box<dyn FnOnce(&mut gemma::LiveGraph) + Send>),
    Ask {
        name: String,
        digits: String,
        answer: Sender<bool>,
    },
    Nevermind,
    Prepare {
        file: PathBuf,
        text: String,
        ready: Sender<Result<(), String>>,
    },
    Cancel,
    Show {
        by: String,
        file: PathBuf,
        text: String,
        anew: bool,
        update: Update,
    },
    Freeze(Box<dyn FnOnce(&mut gemma::LiveGraph) -> bool + Send>),
    Fault(String),
    Lost(String),
    Back(String),
    End(Sender<()>),
}

struct Lease {
    key: Key,
    title: String,
    project: String,
    running: Option<(Version, Package)>,
    saved: Option<Version>,
    ending: bool,
    line: Option<Connection>,
}

impl Lease {
    fn version(&self) -> Option<&Version> {
        self.running
            .as_ref()
            .map(|(v, _)| v)
            .or(self.saved.as_ref())
    }

    fn installed(&self) -> Option<&Version> {
        let (version, _) = self.running.as_ref()?;
        self.saved.as_ref().filter(|saved| *saved == version)
    }
}

struct Applying {
    ready: Receiver<Result<(), String>>,
    version: Version,
    package: Package,
}

#[derive(Default)]
struct Exchange {
    applying: Option<Applying>,
    switched: bool,
    stop: Option<(u64, watch::Route)>,
}

struct Shared {
    station: Arc<Station>,
    endpoint: Endpoint,
    own: &'static Own,
    name: String,
    ferry: Ferry,
    guard: Mutex<Guard>,
    lease: Mutex<Option<Lease>>,
    depot: Mutex<Depot>,
    setup: Option<String>,
    resume: bool,
    report: Mutex<Report>,
    tell: Box<dyn Fn(Order) + Send + Sync>,
}

#[derive(Clone)]
pub struct Lender(Arc<Shared>);

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn refuse(line: &Connection, mut says: SendStream, refusal: Refusal) {
    let _ = say(&mut says, &Word::Refuse(refusal)).await;
    finish(line, says).await;
}

async fn finish(line: &Connection, mut says: SendStream) {
    let _ = says.finish();
    let _ = within(LAST, says.stopped()).await;
    line.close(0u32.into(), b"");
}

impl Lender {
    pub fn open(
        on: SocketAddr,
        setup: Option<String>,
        resume: bool,
        ferry: Ferry,
        tell: impl Fn(Order) + Send + Sync + 'static,
    ) -> Result<(Self, SocketAddr), String> {
        let own = Own::get()?;
        let folder = depot().ok_or("There is no folder for lent projects.")?;
        let depot = Depot::open(folder).map_err(|error| error.to_string())?;
        let answers = own.answers().map_err(|error| error.to_string())?;
        let taken = |error: std::io::Error| match error.kind() {
            std::io::ErrorKind::AddrInUse => "This computer is lent already.".to_owned(),
            _ => error.to_string(),
        };
        let endpoint = Endpoint::server(answers, on).map_err(taken)?;
        let on = endpoint.local_addr().map_err(taken)?;
        let lender = Self(Arc::new(Shared {
            station: Default::default(),
            endpoint: endpoint.clone(),
            own,
            name: name(),
            ferry,
            guard: Mutex::default(),
            lease: Mutex::default(),
            depot: Mutex::new(depot),
            setup,
            resume,
            report: Mutex::default(),
            tell: Box::new(tell),
        }));
        let weak = Arc::downgrade(&lender.0);
        lender.0.station.bind(move |order| {
            if let Some(shared) = weak.upgrade() {
                (shared.tell)(order)
            }
        });
        if let Err(error) = lender.resume() {
            (lender.0.tell)(Order::Fault(format!(
                "The show could not be restored. {error}"
            )));
        }
        let door = lender.clone();
        smol::spawn(async move {
            while let Some(comer) = endpoint.accept().await {
                if endpoint.open_connections() >= 8 {
                    comer.refuse();
                    continue;
                }
                let lender = door.clone();
                smol::spawn(async move { lender.greet(comer).await }).detach();
            }
        })
        .detach();
        let monitor = lender.clone();
        smol::spawn(async move {
            loop {
                Timer::after(Duration::from_millis(25)).await;
                let current = lock(&monitor.0.lease)
                    .as_ref()
                    .map(|lease| (lease.key, lease.line.as_ref().map(Connection::stable_id)));
                if let Some((key, id)) = current
                    && !guests().contains_key(&key)
                {
                    monitor.end(id, true).await;
                }
            }
        })
        .detach();
        let ear = lender.clone();
        smol::spawn(async move {
            let admits =
                |key: Key| !lock(&ear.0.guard).deaf(Instant::now()) || guests().contains_key(&key);
            find::answer(on, own.key, ear.0.name.clone(), admits).await;
        })
        .detach();
        Ok((lender, on))
    }

    pub fn name(&self) -> &str {
        &self.0.name
    }

    pub fn report(&self, change: impl FnOnce(&mut Report)) {
        let mut report = lock(&self.0.report);
        let before = report.clone();
        change(&mut report);
        if *report != before
            && let Some(port) = self.0.ferry.state().homes.values().next()
        {
            port.told.ring();
        }
    }

    async fn greet(&self, comer: Incoming) -> Option<()> {
        let line = within(PATIENCE, comer.into_future()).await?.ok()?;
        let key = Key::of(&line)?;
        let known = guests().contains_key(&key);
        if !known && lock(&self.0.guard).deaf(Instant::now()) {
            line.close(0u32.into(), b"");
            return None;
        }
        let (says, mut hears) = within(PATIENCE, line.accept_bi()).await?.ok()?;
        let hello = within(PATIENCE, greeting(&mut hears)).await??;
        if matches!(hello, Word::Across { .. }) {
            return self
                .0
                .ferry
                .answer(self.0.own.key, hello, line, says, hears)
                .await;
        }
        let Word::Hello {
            build: theirs,
            watch,
            name,
            project,
            title,
            meets,
        } = hello
        else {
            return None;
        };
        let name = plain(&name);
        if let Some(visit) = watch {
            let mut says = says;
            if let Some(message) = super::wire::other_build(&theirs) {
                return watch::stop(&mut says, message).await;
            }
            return match visit {
                Visit::Cards => {
                    watch::cards(&self.0.station, says, hears, || {
                        let allowed = lock(&self.0.lease)
                            .as_ref()
                            .is_some_and(|lease| !lease.ending && lease.key == key);
                        allowed && guests().contains_key(&key)
                            || self
                                .0
                                .ferry
                                .parts()
                                .get("")
                                .is_some_and(|(owner, _)| *owner == key)
                    })
                    .await
                }
                Visit::Show(id) => {
                    if !self.groups().contains("") || !self.0.ferry.state().keep {
                        let why = match (id, self.0.station.latest()) {
                            (Some(id), Some(show)) if show.invite.id == id => watch::IDLE,
                            (Some(_), _) => watch::ENDED,
                            _ => "This computer is not sharing a show.",
                        };
                        return self.0.station.redirect(&mut says, key, id, why).await;
                    }
                    let lender = self.clone();
                    let tell = Arc::new(move || {
                        let names = lender.0.station.names();
                        lender.report(|r| r.watching = names);
                    });
                    let source = watch::Source {
                        station: self.0.station.clone(),
                        ferry: self.0.ferry.clone(),
                        tell,
                    };
                    source.serve(&line, says, hears, key, id).await
                }
            };
        }
        if super::wire::other_build(&theirs).is_some() {
            refuse(&line, says, Refusal::Build(build().into())).await;
        } else if let Some(seal) = meets {
            self.meet(&line, key, &name, seal, says, hears).await;
        } else if !known {
            let stopping = lock(&self.0.lease)
                .as_ref()
                .is_some_and(|lease| lease.key == key);
            if stopping {
                line.close(0u32.into(), b"");
            } else {
                refuse(&line, says, Refusal::Stranger).await;
            }
        } else {
            let title = plain(&title);
            let again = match self.lease(&line, key, title, project) {
                Ok(again) => again,
                Err(by) => {
                    refuse(&line, says, Refusal::Taken(by)).await;
                    return None;
                }
            };
            self.work(line, key, name, again, says, hears).await;
        }
        Some(())
    }

    async fn meet(
        &self,
        line: &Connection,
        key: Key,
        name: &str,
        seal: [u8; 32],
        mut says: SendStream,
        mut hears: RecvStream,
    ) {
        let admitted = lock(&self.0.guard).admit(Instant::now());
        if let Err(wait) = admitted {
            let refusal = wait.map_or(Refusal::Meets, |wait| Refusal::Later(wait.as_secs() + 1));
            return refuse(line, says, refusal).await;
        }
        let met = self
            .compare(line, key, name, seal, &mut says, &mut hears)
            .await;
        lock(&self.0.guard).over(met, Instant::now());
        match met {
            Some(true) => finish(line, says).await,
            _ => refuse(line, says, Refusal::No).await,
        }
    }

    async fn compare(
        &self,
        line: &Connection,
        key: Key,
        name: &str,
        seal: [u8; 32],
        says: &mut SendStream,
        hears: &mut RecvStream,
    ) -> Option<bool> {
        let meeting = Meeting::new(Side::Lender, key, self.0.own.key);
        let meet = Word::Meet {
            name: self.0.name.clone(),
            seal: meeting.seal(),
        };
        say(says, &meet).await?;
        let Word::Open(theirs) = within(PATIENCE, greeting(hears)).await?? else {
            return None;
        };
        let Some(digits) = meeting.digits(&seal, &theirs) else {
            return Some(false);
        };
        if say(says, &Word::Open(meeting.secret)).await.is_none() {
            return Some(false);
        }
        let (answer, answered) = bounded(1);
        (self.0.tell)(Order::Ask {
            name: name.to_owned(),
            digits: spoken(digits),
            answer,
        });
        let answers = async { answered.recv().await.ok() };
        let gone = async {
            line.closed().await;
            None
        };
        let said = within(ANSWER, future::or(answers, gone)).await.flatten();
        if said.is_none() {
            (self.0.tell)(Order::Nevermind);
        }
        if said != Some(true) || !admit(key, name) {
            return Some(false);
        }
        let welcome = Word::Welcome {
            name: self.0.name.clone(),
            playing: None,
            version: None,
        };
        let _ = say(says, &welcome).await;
        Some(true)
    }

    fn lease(
        &self,
        line: &Connection,
        key: Key,
        title: String,
        project: String,
    ) -> Result<bool, String> {
        let mut lease = lock(&self.0.lease);
        if let Some(last) = lease.as_mut() {
            if last.line.is_some() || last.ending || last.key != key || last.project != project {
                return Err(last.title.clone());
            }
            last.title = title;
            last.line = Some(line.clone());
            return Ok(true);
        }
        self.0.ferry.leave();
        *lock(&self.0.report) = Report::default();
        *lease = Some(Lease {
            key,
            title,
            project,
            running: None,
            saved: None,
            ending: false,
            line: Some(line.clone()),
        });
        Ok(false)
    }

    async fn end(&self, id: Option<usize>, revoked: bool) -> bool {
        let pending = {
            let mut current = lock(&self.0.lease);
            let Some(lease) = current.as_mut() else {
                return false;
            };
            if lease.line.as_ref().map(Connection::stable_id) != id
                || std::mem::replace(&mut lease.ending, true)
            {
                return false;
            }
            if revoked && let Some(line) = &lease.line {
                line.close(0u32.into(), b"");
            }
            if lease.saved.is_some()
                && let Err(error) = restart::clear()
            {
                (self.0.tell)(Order::Fault(format!(
                    "Could not cancel the restart. {error}"
                )));
                if !revoked {
                    lease.ending = false;
                    return false;
                }
            }
            let (done, pending) = bounded(1);
            (self.0.tell)(Order::End(done));
            pending
        };
        let _ = pending.recv().await;
        self.0.station.set(None);
        self.0.ferry.leave();
        self.retain(None);
        *lock(&self.0.lease) = None;
        true
    }

    fn retain(&self, package: Option<&Package>) {
        if let Err(error) = lock(&self.0.depot).retain(package) {
            (self.0.tell)(Order::Fault(format!(
                "Could not clean up the old files. {error}"
            )));
        }
    }

    async fn mirror(&self, line: &Connection, key: Key) -> Option<()> {
        let (mut send, mut read) = line.open_bi().await.ok()?;
        let invite = self.0.station.latest().map(|s| s.invite.clone());
        say(&mut send, &invite).await?;
        while let Some(next) =
            super::wire::read::<Option<Arc<watch::Show>>>(&mut read, 16 << 20).await
        {
            if !guests().contains_key(&key) {
                return None;
            }
            let revision = next.as_ref().map_or(0, |s| s.revision);
            if self.groups().contains("") {
                self.0.station.set(next);
                if !self.checkpoint() {
                    return None;
                }
                say(&mut send, &revision).await?;
            } else {
                say(&mut send, &0u64).await?;
            }
        }
        Some(())
    }

    async fn work(
        &self,
        line: Connection,
        key: Key,
        name: String,
        again: bool,
        mut says: SendStream,
        mut hears: RecvStream,
    ) {
        let welcome = Word::Welcome {
            name: self.0.name.clone(),
            playing: self.0.ferry.playing(),
            version: lock(&self.0.lease)
                .as_ref()
                .and_then(Lease::installed)
                .cloned(),
        };
        let mut exchange = Exchange::default();
        let ended = if guests().contains_key(&key) && say(&mut says, &welcome).await.is_some() {
            super::key::confirmed(&line);
            if again {
                (self.0.tell)(Order::Back(name.clone()));
            }
            let port = Arc::new(Port::default());
            self.0.ferry.hold(port.clone());
            let (words, spoken) = bounded(4);
            let (files, delivered) = bounded(4);
            let talks = async {
                self.talk(&port, &mut says, &spoken).await;
                false
            };
            let hears = self.obey(key, &name, &mut hears, &words, &delivered, &mut exchange);
            let asks = async {
                self.ask(&line).await;
                false
            };
            let pumps = async {
                port.pump(&self.0.ferry, &line, |stream| self.take(stream, &files))
                    .await;
                false
            };
            let mirror = async {
                self.mirror(&line, key).await;
                future::pending().await
            };
            let cards = async {
                super::cards::send(&line, |order| (self.0.tell)(order)).await;
                future::pending().await
            };
            future::or(
                future::or(talks, hears),
                future::or(asks, future::or(pumps, future::or(cards, mirror))),
            )
            .await
        } else {
            false
        };
        if exchange.applying.is_some() {
            self.accept(&mut exchange).await;
        } else if exchange.switched
            && let Err(error) = lock(&self.0.depot).restore()
        {
            (self.0.tell)(Order::Fault(error.to_string()));
        }
        self.0.ferry.detach();
        if !self.0.ferry.state().keep {
            self.0
                .ferry
                .introduce(&self.0.endpoint, self.0.own, [0; 32], vec![]);
        }
        if ended && let Some((number, route)) = exchange.stop {
            self.0.station.retire(route);
            match self.returned(number, true).await {
                Ok((path, receipt)) if self.end(Some(line.stable_id()), false).await => {
                    let _ = say(&mut says, &Word::Ended(receipt.number, receipt.memories)).await;
                    if matches!(within(PATIENCE,hear(&mut hears)).await,Some(Some(Word::Received(id))) if id == number)
                    {
                        let _lease = lock(&self.0.lease);
                        if restart::Receipt::read(&path).is_ok_and(|r| r.number == number) {
                            let _ = restart::Receipt {
                                number,
                                memories: None,
                            }
                            .save(path);
                        }
                    }
                    finish(&line, says).await;
                    return;
                }
                Err(error) => {
                    let _ = say(&mut says, &Word::Failed(error.clone())).await;
                    (self.0.tell)(Order::Fault(error));
                }
                _ => {}
            }
        }
        line.close(0u32.into(), b"");
        let id = Some(line.stable_id());
        {
            let mut current = lock(&self.0.lease);
            let Some(lease) = current.as_mut().filter(|lease| {
                lease.line.as_ref().map(Connection::stable_id) == id && !lease.ending
            }) else {
                return;
            };
            if lease.version().is_some() {
                (self.0.tell)(Order::Cancel);
                lease.line = None;
                self.0.station.control(None);
                (self.0.tell)(Order::Lost(name));
                return;
            }
        }
        self.end(id, false).await;
    }

    async fn returned(
        &self,
        number: u64,
        stop: bool,
    ) -> Result<(PathBuf, restart::Receipt), String> {
        let (path, current) = {
            let lease = lock(&self.0.lease);
            let lease = lease.as_ref().ok_or("The lease has ended.")?;
            let path = restart::receipt(lease.key, &lease.project).map_err(|e| e.to_string())?;
            (path, lease.version().map_or(0, |v| v.number))
        };
        let prior = restart::Receipt::read(&path).map_err(|e| e.to_string())?;
        if let Some(prior) = prior.retry(number, current)? {
            return Ok((path, prior));
        }
        if !self.groups().contains("") {
            let receipt = restart::Receipt {
                number,
                memories: None,
            };
            if stop {
                receipt.save(path.clone()).map_err(|e| e.to_string())?;
            }
            return Ok((path, receipt));
        }
        let (done, pending) = bounded(1);
        let file = path.clone();
        let deadline = Instant::now() + Duration::from_secs(8);
        (self.0.tell)(Order::Freeze(Box::new(move |live| {
            let freeze = || -> Result<_, String> {
                let nodes = live
                    .interfaces()
                    .keys()
                    .filter(|id| live.runs(id))
                    .cloned()
                    .collect();
                let memories = live.memories(&nodes).map_err(|e| e.to_string())?;
                if Instant::now() >= deadline || done.is_closed() {
                    return Err("Could not finish taking the show back in time.".into());
                }
                let receipt = restart::Receipt {
                    number,
                    memories: Some(memories),
                };
                if stop {
                    receipt.save(file).map_err(|e| e.to_string())?;
                    let _ = live.pass_notes(receipt.memories.as_ref().unwrap());
                }
                Ok(receipt)
            };
            let result = freeze();
            let over = stop && result.is_ok();
            let _ = done.try_send(result);
            over
        })));
        let receipt = within(Duration::from_secs(10), pending.recv())
            .await
            .and_then(Result::ok)
            .ok_or("No final state arrived. The show has not been taken back.")??;
        Ok((path, receipt))
    }

    fn confirm(&self, lease: &mut Lease) -> Word {
        let (version, package) = lease.running.as_ref().unwrap();
        let number = version.number;
        if lease.installed().is_none() {
            if !self.save(lease) {
                return Word::Failed("The new show could not be saved.".into());
            }
            lease.saved = Some(version.clone());
            self.report(|r| {
                r.applied = number;
                r.restart = self.0.resume;
                r.trouble = None;
            });
            self.retain(Some(package));
        }
        Word::Applied(number)
    }

    async fn accept(&self, exchange: &mut Exchange) -> Word {
        let applying = exchange.applying.as_ref().unwrap();
        let result = applying.ready.recv().await;
        let Applying {
            version, package, ..
        } = exchange.applying.take().unwrap();
        let mut current = lock(&self.0.lease);
        let Some(lease) = current.as_mut().filter(|lease| !lease.ending) else {
            return Word::Failed("The lease has ended.".into());
        };
        match result {
            Ok(Ok(())) => {
                lease.running = Some((version, package));
                self.confirm(lease)
            }
            failure => {
                if exchange.switched
                    && let Err(error) = lock(&self.0.depot).restore()
                {
                    return Word::Failed(format!("Could not restore the previous files. {error}"));
                }
                Word::Failed(
                    failure
                        .ok()
                        .and_then(Result::err)
                        .unwrap_or_else(|| "The show stopped while applying the change.".into()),
                )
            }
        }
    }

    async fn talk(&self, port: &Port, says: &mut SendStream, words: &Receiver<Word>) -> Option<()> {
        let mut last = None;
        loop {
            while let Ok(word) = words.try_recv() {
                say(says, &word).await?;
            }
            let mut report = lock(&self.0.report).clone();
            report.pictures = port.rates();
            {
                let state = self.0.ferry.state();
                if state.keep {
                    report.kept = state.mesh.ready();
                }
                report.sound_delays.clone_from(&state.sound_delays);
                report.traffic = state
                    .sending
                    .values()
                    .flat_map(|(from, targets)| {
                        targets.iter().map(move |to| (from.clone(), to.clone()))
                    })
                    .collect();
                for link in state.mesh.ports() {
                    report.pictures.extend(link.rates());
                }
            }
            if port.choked() && report.trouble.is_none() {
                report.trouble = Some("The line is too slow to keep up.".into());
            }
            if last.as_ref() != Some(&report) {
                say(says, &Word::Report(report.clone())).await?;
                last = Some(report);
            }
            future::or(port.told.wait(), async {
                Timer::after(Duration::from_millis(500)).await;
            })
            .await;
        }
    }

    fn answer(&self, words: &Sender<Word>, word: Word) {
        let _ = words.try_send(word);
        if let Some(port) = self.0.ferry.state().homes.values().next() {
            port.told.ring();
        }
    }

    async fn obey(
        &self,
        key: Key,
        name: &str,
        hears: &mut RecvStream,
        words: &Sender<Word>,
        files: &Receiver<String>,
        exchange: &mut Exchange,
    ) -> bool {
        let mut reopen = false;
        loop {
            let word = hear(hears).await;
            if !guests().contains_key(&key) {
                return false;
            }
            match word {
                Some(Word::Start { number, .. }) => {
                    let mut current = lock(&self.0.lease);
                    let Some(lease) = current.as_mut().filter(|lease| {
                        !lease.ending
                            && lease
                                .running
                                .as_ref()
                                .is_some_and(|(v, _)| v.number == number)
                    }) else {
                        return false;
                    };
                    self.answer(words, self.confirm(lease));
                }
                Some(Word::Recall(number)) => {
                    let answer = match self.returned(number, false).await {
                        Ok((_, receipt)) => Word::Snapshot(number, receipt.memories),
                        Err(error) => Word::Failed(error),
                    };
                    self.answer(words, answer);
                }
                Some(Word::Stop(number, route)) => {
                    exchange.stop = Some((number, route));
                    return true;
                }
                Some(Word::Graph {
                    version,
                    title,
                    file,
                    text,
                    groups,
                    screens,
                    list,
                }) => {
                    let checked =
                        Version::of(version.number, &file, &text, &list, &groups, &screens);
                    if checked != version {
                        return false;
                    }
                    {
                        let mut current = lock(&self.0.lease);
                        let Some(lease) = current.as_mut().filter(|lease| !lease.ending) else {
                            return false;
                        };
                        if let Some(prior) = lease.version()
                            && version.number <= prior.number
                        {
                            if &version == prior && lease.running.is_some() {
                                self.answer(words, self.confirm(lease));
                                continue;
                            }
                            return false;
                        }
                        let Ok(path) = restart::receipt(key, &lease.project) else {
                            return false;
                        };
                        if !restart::Receipt::read(&path).is_ok_and(|v| v.number < version.number) {
                            return false;
                        }
                    }
                    let wanted = {
                        let mut depot = lock(&self.0.depot);
                        match depot.show(file, text, self.0.setup.as_deref()) {
                            None => return false,
                            Some(Err(reason)) => {
                                drop(depot);
                                self.answer(words, Word::Failed(reason));
                                reopen = true;
                                continue;
                            }
                            Some(Ok(())) => {}
                        }
                        let Some(wanted) = depot.expect(list) else {
                            return false;
                        };
                        wanted
                    };
                    let count = wanted.len();
                    self.answer(words, Word::Want(wanted));
                    for _ in 0..count {
                        let Ok(hash) = files.recv().await else {
                            return false;
                        };
                        lock(&self.0.depot).landed(&hash);
                    }
                    let lender = self.clone();
                    let laid = smol::unblock(move || lock(&lender.0.depot).lay()).await;
                    let package = match laid {
                        Ok(package) => package,
                        Err(error) => {
                            self.answer(
                                words,
                                Word::Failed(format!("The files could not be kept. {error}")),
                            );
                            continue;
                        }
                    };
                    let (fresh, changed) = {
                        let current = lock(&self.0.lease);
                        let Some(lease) = current.as_ref() else {
                            return false;
                        };
                        (
                            lease.running.is_none(),
                            lease.running.as_ref().is_none_or(|(_, last)| {
                                last.file != package.file || last.list != package.list
                            }),
                        )
                    };
                    let mut file = lock(&self.0.depot).live(&package);
                    if fresh && let Err(e) = lock(&self.0.depot).activate(&package) {
                        self.answer(words, Word::Failed(e.to_string()));
                        continue;
                    }
                    exchange.switched = fresh;
                    if groups.contains("") && fresh {
                        let (ready, loaded) = bounded(1);
                        (self.0.tell)(Order::Prepare {
                            file: file.clone(),
                            text: package.text.clone(),
                            ready,
                        });
                        match loaded.recv().await {
                            Ok(Ok(())) => {}
                            Ok(Err(message)) => {
                                if let Err(error) = lock(&self.0.depot).restore() {
                                    (self.0.tell)(Order::Fault(error.to_string()));
                                    return false;
                                }
                                exchange.switched = false;
                                self.answer(words, Word::Failed(message));
                                continue;
                            }
                            Err(_) => return false,
                        }
                    }
                    self.answer(words, Word::Prepared(version.number));
                    let Some(Word::Start {
                        number,
                        keep,
                        session,
                        owners,
                        beat,
                        memories,
                    }) = hear(hears).await
                    else {
                        return false;
                    };
                    if version.number != number {
                        return false;
                    }
                    if !fresh && changed {
                        file = match lock(&self.0.depot).activate(&package) {
                            Ok(file) => file,
                            Err(e) => {
                                self.answer(words, Word::Failed(e.to_string()));
                                continue;
                            }
                        };
                    }
                    exchange.switched = changed;
                    let (applied, ready) = bounded(1);
                    {
                        let mut current = lock(&self.0.lease);
                        let Some(lease) = current
                            .as_mut()
                            .filter(|lease| !lease.ending && guests().contains_key(&key))
                        else {
                            return false;
                        };
                        lease.title = plain(&title);
                        if !groups.contains("") {
                            self.0.station.set(None)
                        }
                        let anew = changed || reopen;
                        {
                            let mut state = self.0.ferry.state();
                            state.keep = keep;
                            state.session = session;
                        }
                        self.report(|report| {
                            report.runs = false;
                            report.applied = 0;
                            if anew {
                                report.presented.clear();
                            }
                        });
                        exchange.applying = Some(Applying {
                            ready,
                            version,
                            package: package.clone(),
                        });
                        (self.0.tell)(Order::Show {
                            by: name.to_owned(),
                            file,
                            text: package.text,
                            anew,
                            update: Update {
                                memories,
                                owners,
                                applied,
                                groups,
                                screens,
                                beat: Some(beat),
                            },
                        });
                    }
                    let response = self.accept(exchange).await;
                    exchange.switched = false;
                    reopen = matches!(response, Word::Failed(_));
                    self.answer(words, response);
                }
                Some(Word::Peers {
                    keep,
                    session,
                    peers,
                    owners,
                }) => {
                    {
                        let mut state = self.0.ferry.state();
                        state.keep = keep;
                        state.session = session;
                        state.install(owners);
                    }
                    self.0.ferry.renew();
                    self.0
                        .ferry
                        .introduce(&self.0.endpoint, self.0.own, session, peers);
                    self.checkpoint();
                }
                Some(Word::Retry(ids)) => {
                    let mut state = self.0.ferry.state();
                    state.retry.extend(ids);
                    state.nudge();
                }
                Some(Word::Quality(levels)) => {
                    let mut state = self.0.ferry.state();
                    state.downstream = levels;
                    state.nudge();
                }
                Some(Word::Play(press)) => (self.0.tell)(Order::Play(press)),
                Some(Word::Beat(beat)) => {
                    self.0.ferry.beat(beat);
                    self.checkpoint();
                }
                _ => return false,
            }
        }
    }

    async fn take(&self, mut stream: RecvStream, files: &Sender<String>) -> Option<()> {
        let coming = |hash: &str| lock(&self.0.depot).requested(hash);
        let hash = receive(&mut stream, coming).await?;
        files.send(hash).await.ok()
    }

    async fn ask(&self, line: &Connection) {
        let asks = async {
            let (many, soon, later) = PINGS;
            let mut asked = 0;
            loop {
                let _ = line.send_datagram(stamp(Instant::now()).to_le_bytes().to_vec().into());
                asked += 1;
                Timer::after(if asked < many { soon } else { later }).await;
            }
        };
        let hears = async {
            while let Ok(answer) = line.read_datagram().await {
                let now = stamp(Instant::now());
                let ([asked, theirs], []) = answer.as_chunks::<8>() else {
                    continue;
                };
                let [asked, theirs] = [asked, theirs].map(|bytes| i64::from_le_bytes(*bytes));
                let mut state = self.0.ferry.state();
                let first = state.offset.get().is_none();
                state.offset.hear(asked, theirs, now);
                if first {
                    state.nudge();
                }
            }
        };
        future::or(asks, hears).await;
    }

    pub fn groups(&self) -> BTreeSet<String> {
        self.0.ferry.state().own.clone()
    }
}
