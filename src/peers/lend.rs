use super::{
    book::{admit, guests},
    ferry::Ferry,
    find,
    goods::{Depot, depot, receive},
    key::{Key, Own},
    lead::within,
    pair::{Guard, Meeting, Side, spoken},
    pump::Port,
    wire::{Beat, Owners, Refusal, Report, Word, build, greeting, hear, name, plain, say, stamp},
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
    pub owners: Owners,
    pub groups: BTreeSet<String>,
    pub screens: BTreeSet<String>,
    pub beat: Beat,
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
    Show {
        by: String,
        file: PathBuf,
        text: String,
        anew: bool,
        update: Update,
    },
    Refused,
    Fault(String),
    Lost(String),
    Back(String),
    End(Sender<()>),
}

struct Lease {
    key: Key,
    title: String,
    project: String,
    active: bool,
    ending: bool,
    line: Connection,
    fresh: bool,
}

struct Shared {
    endpoint: Endpoint,
    own: &'static Own,
    name: String,
    ferry: Ferry,
    guard: Mutex<Guard>,
    lease: Mutex<Option<Lease>>,
    depot: Mutex<Depot>,
    setup: Option<String>,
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
            endpoint: endpoint.clone(),
            own,
            name: name(),
            ferry,
            guard: Mutex::default(),
            lease: Mutex::default(),
            depot: Mutex::new(depot),
            setup,
            report: Mutex::default(),
            tell: Box::new(tell),
        }));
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
                    .map(|lease| (lease.key, lease.line.stable_id()));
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
            name,
            project,
            title,
            meets,
        } = hello
        else {
            return None;
        };
        let name = plain(&name);
        if theirs != build() {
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
        if let Some(last) = &*lease
            && (last.active || last.ending || last.key != key || last.project != project)
        {
            return Err(last.title.clone());
        }
        let again = lease.is_some();
        if !again {
            self.0.ferry.leave();
            *lock(&self.0.report) = Report::default();
        }
        *lease = Some(Lease {
            key,
            title,
            project,
            active: true,
            ending: false,
            line: line.clone(),
            fresh: lease.as_ref().is_none_or(|last| last.fresh),
        });
        Ok(again)
    }

    async fn end(&self, id: usize, revoked: bool) -> bool {
        let pending = {
            let mut current = lock(&self.0.lease);
            let Some(lease) = current.as_mut() else {
                return false;
            };
            if lease.line.stable_id() != id || std::mem::replace(&mut lease.ending, true) {
                return false;
            }
            if revoked {
                lease.line.close(0u32.into(), b"");
            }
            let (done, pending) = bounded(1);
            (self.0.tell)(Order::End(done));
            pending
        };
        let _ = pending.recv().await;
        self.0.ferry.leave();
        *lock(&self.0.lease) = None;
        true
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
        };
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
            let hears = self.obey(key, &name, &mut hears, &words, &delivered);
            let asks = async {
                self.ask(&line).await;
                false
            };
            let pumps = async {
                port.pump(&self.0.ferry, &line, |stream| self.take(stream, &files))
                    .await;
                false
            };
            let cards = async {
                super::cards::send(&line, |order| (self.0.tell)(order)).await;
                future::pending().await
            };
            let stop = async {
                port.stop.wait().await;
                true
            };
            future::or(
                future::or(talks, future::or(hears, stop)),
                future::or(asks, future::or(pumps, cards)),
            )
            .await
        } else {
            false
        };
        self.0
            .ferry
            .introduce(&self.0.endpoint, self.0.own, [0; 32], vec![]);
        if ended && self.end(line.stable_id(), false).await {
            let _ = say(&mut says, &Word::Ended).await;
            finish(&line, says).await;
            return;
        }
        line.close(0u32.into(), b"");
        let mut current = lock(&self.0.lease);
        if let Some(lease) = current
            .as_mut()
            .filter(|lease| lease.line.stable_id() == line.stable_id() && !lease.ending)
        {
            if lease.fresh {
                self.0.ferry.leave();
                *current = None;
            } else {
                lease.active = false;
                (self.0.tell)(Order::Lost(name));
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
            report.traffic = self
                .0
                .ferry
                .state()
                .sending
                .values()
                .flat_map(|(from, targets)| {
                    targets.iter().map(move |to| (from.clone(), to.clone()))
                })
                .collect();
            report.pictures = port.rates();
            for link in self.0.ferry.state().mesh.ports() {
                report.pictures.extend(link.rates());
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
    ) -> bool {
        let mut reopen = false;
        loop {
            let word = hear(hears).await;
            if !guests().contains_key(&key) {
                return false;
            }
            match word {
                Some(Word::Graph {
                    owners,
                    beat,
                    title,
                    file,
                    text,
                    groups,
                    screens,
                    list,
                }) => {
                    let wanted = {
                        let mut depot = lock(&self.0.depot);
                        match depot.show(file, text, self.0.setup.as_deref()) {
                            None => return false,
                            Some(Err(reason)) => {
                                drop(depot);
                                (self.0.tell)(Order::Refused);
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
                    let (file, text, changed) = match laid {
                        Ok(Some(laid)) => laid,
                        Ok(None) => return false,
                        Err(error) => {
                            (self.0.tell)(Order::Fault(format!(
                                "The files could not be kept. {error}"
                            )));
                            return false;
                        }
                    };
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
                        let anew = std::mem::replace(&mut lease.fresh, false) || changed || reopen;
                        reopen = false;
                        self.report(|report| report.runs = false);
                        (self.0.tell)(Order::Show {
                            by: name.to_owned(),
                            file,
                            text,
                            anew,
                            update: Update {
                                owners,
                                applied,
                                groups,
                                screens,
                                beat,
                            },
                        });
                    }
                    match ready.recv().await {
                        Ok(Ok(())) => self.answer(words, Word::Applied),
                        Ok(Err(message)) => {
                            self.answer(words, Word::Failed(message));
                            reopen = true;
                        }
                        Err(_) => return false,
                    }
                }
                Some(Word::Peers {
                    session,
                    peers,
                    owners,
                }) => {
                    self.0.ferry.state().install(owners);
                    self.0.ferry.renew();
                    self.0
                        .ferry
                        .introduce(&self.0.endpoint, self.0.own, session, peers)
                }
                Some(Word::Quality(levels)) => {
                    let mut state = self.0.ferry.state();
                    state.downstream = levels;
                    state.nudge();
                }
                Some(Word::Play(press)) => (self.0.tell)(Order::Play(press)),
                Some(Word::Beat(beat)) => self.0.ferry.beat(beat),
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
        self.0.ferry.state().offset.anew();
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
