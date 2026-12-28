use super::{
    picture,
    table::{Answer, Content, Does, Guest, Stage, Table},
    wire,
};
use crate::editor::Tabs;
use base64::{Engine as _, prelude::BASE64_STANDARD};
use futures::{
    StreamExt as _,
    channel::mpsc::{UnboundedReceiver, unbounded},
};
use gpui::{AsyncWindowContext, Context, Task, WeakEntity, Window};
use serde_json::{Value, json};
use socket2::Socket;
use std::{
    cell::RefCell,
    collections::{HashMap, hash_map::RandomState},
    hash::BuildHasher as _,
    rc::Rc,
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};

const WAKES: Duration = Duration::from_secs(15);
const GLANCE: Duration = Duration::from_millis(100);
const SAYS: Duration = Duration::from_secs(5);
const RECEIPT: Duration = Duration::from_secs(2);
const ROUND: Duration = Duration::from_secs(60);
const SILENT: Duration = Duration::from_secs(1800);
const LIMIT: u64 = 50;
const CLOSING: &str = "Gemma is closing.";

struct Request {
    batch: u64,
    fingerprint: u64,
}

struct Member {
    guest: Guest,
    mark: String,
    door: Option<usize>,
    waits: usize,
    heard: Instant,
}

#[derive(Default)]
struct Book {
    last: u64,
    owners: HashMap<String, usize>,
    requests: HashMap<(usize, String), Request>,
    members: Vec<Member>,
}

type Shared = Rc<RefCell<Book>>;

struct Work {
    batch: Option<String>,
    _task: Task<()>,
}

type Works = Rc<RefCell<HashMap<u64, Work>>>;

#[derive(Clone)]
struct Voice(mpsc::Sender<Value>);

impl Voice {
    fn new(socket: Arc<Socket>) -> Self {
        let (say, said) = mpsc::channel();
        thread::spawn(move || {
            said.iter()
                .take_while(|line| wire::say(&socket, line).is_ok())
                .for_each(drop);
        });
        Self(say)
    }

    fn say(&self, said: Value) {
        let _ = self.0.send(said);
    }

    fn answer(&self, call: u64, answer: Answer) {
        let content = |content| match content {
            Content::Text(text) => json!({ "text": text }),
            Content::Picture(bytes) => json!({ "picture": BASE64_STANDARD.encode(bytes) }),
        };
        self.say(match answer {
            Ok(said) => {
                let said: Vec<_> = said.into_iter().map(content).collect();
                json!({ "call": call, "said": said })
            }
            Err(why) => json!({ "call": call, "failed": why }),
        });
    }
}

struct Door {
    at: usize,
    voice: Voice,
    tabs: WeakEntity<Tabs>,
    book: Shared,
    works: Works,
}

pub fn open(window: &mut Window, cx: &mut Context<Tabs>) {
    let (tell, mut doors) = unbounded();
    wire::listen(move |socket| {
        let _ = tell.unbounded_send(Arc::new(socket));
    });
    let book = Shared::default();
    let own = book.clone();
    cx.spawn_in(window, async move |tabs, cx| {
        let mut count = 0;
        while let Some(socket) = doors.next().await {
            count += 1;
            let (tell, said) = unbounded();
            let hears = socket.clone();
            thread::spawn(move || {
                wire::lines(&hears, |said| {
                    let _ = tell.unbounded_send(said);
                });
            });
            let door = Door {
                at: count,
                voice: Voice::new(socket),
                tabs: tabs.clone(),
                book: own.clone(),
                works: Works::default(),
            };
            cx.spawn(async move |cx| door.serve(said, cx).await)
                .detach();
        }
    })
    .detach();
    cx.spawn_in(window, async move |tabs, cx| {
        loop {
            cx.background_executor().timer(ROUND).await;
            let done = tabs.update_in(cx, |tabs, window, cx| {
                for guest in silent(&book, tabs) {
                    tabs.part(guest, window, cx);
                }
            });
            if done.is_err() {
                return;
            }
        }
    })
    .detach();
}

fn silent(book: &Shared, tabs: &Tabs) -> Vec<usize> {
    let mut book = book.borrow_mut();
    let quiet = book.members.iter_mut().filter(|member| {
        let here = member.door.is_some() && member.waits == 0;
        here && member.heard.elapsed() > SILENT && tabs.idle(member.guest.id)
    });
    let quiet = quiet.map(|member| {
        member.door = None;
        member.guest.id
    });
    quiet.collect()
}

fn fresh(name: &str) -> String {
    let word = name.chars().filter(char::is_ascii_alphanumeric).take(12);
    let word: String = word.collect::<String>().to_lowercase();
    let chance = RandomState::new().hash_one(name) & 0xf_ffff;
    match word.is_empty() {
        true => format!("ai-{chance:05x}"),
        false => format!("{word}-{chance:05x}"),
    }
}

impl Book {
    fn free(&self, id: usize, wanted: &str) -> String {
        let taken = |name: &str| {
            let mut here = self.members.iter().filter(|other| other.door.is_some());
            here.any(|other| other.guest.id != id && other.guest.name == name)
        };
        let mut names = (1..).map(|count| match count {
            1 => wanted.to_owned(),
            count => format!("{wanted} {count}"),
        });
        let free = names.find(|name| !taken(name));
        free.unwrap_or_else(|| wanted.to_owned())
    }

    fn member(&mut self, guest: usize) -> Option<&mut Member> {
        self.members
            .iter_mut()
            .find(|member| member.guest.id == guest)
    }
}

fn told(batch: &str, stage: Stage) -> Answer {
    let said = |text| Ok(vec![Content::Text(text)]);
    match stage {
        Stage::Waits(why) => said(format!(
            "{batch} is queued. {why} It stays queued, don't send it again."
        )),
        Stage::Plays(why) => said(format!("{batch} is being played. {why}")),
        Stage::Ended(answer) => answer,
    }
}

struct Listening {
    guest: usize,
    tabs: WeakEntity<Tabs>,
    book: Shared,
    cx: AsyncWindowContext,
}

impl Listening {
    fn new(guest: usize, door: &Door, cx: &AsyncWindowContext) -> Self {
        let mut listening = Self {
            guest,
            tabs: door.tabs.clone(),
            book: door.book.clone(),
            cx: cx.clone(),
        };
        listening.count(|waits| waits + 1);
        listening
    }

    fn count(&mut self, change: fn(usize) -> usize) {
        let mut book = self.book.borrow_mut();
        let Some(member) = book.member(self.guest) else {
            return;
        };
        let before = member.waits > 0;
        member.waits = change(member.waits);
        member.heard = Instant::now();
        let now = member.waits > 0;
        drop(book);
        if before != now {
            let _ = self.tabs.update(&mut self.cx, |tabs, cx| {
                tabs.listens(self.guest, now, cx);
            });
        }
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.count(|waits| waits - 1);
    }
}

impl Door {
    async fn serve(self, mut said: UnboundedReceiver<Value>, cx: &mut AsyncWindowContext) {
        let late = Instant::now() + WAKES;
        while Instant::now() < late
            && let Ok(false) = self.tabs.read_with(cx, |tabs, cx| tabs.ready(cx))
        {
            cx.background_executor().timer(GLANCE).await;
        }
        while let Some(said) = said.next().await {
            if let Some(call) = said["back"].as_u64() {
                self.back(call, cx);
            }
            if let (Some(call), Some(tool)) = (said["call"].as_u64(), said["tool"].as_str())
                && let Err(why) = self.begin(call, tool, &said, cx)
            {
                self.voice.answer(call, Err(why));
            }
        }
        self.works.take();
        let mut gone = vec![];
        for member in &mut self.book.borrow_mut().members {
            if member.door == Some(self.at) {
                member.door = None;
                gone.push(member.guest.id);
            }
        }
        let _ = self.tabs.update_in(cx, |tabs, window, cx| {
            for guest in gone {
                tabs.part(guest, window, cx);
            }
        });
    }

    fn back(&self, call: u64, cx: &mut AsyncWindowContext) {
        let work = self.works.borrow_mut().remove(&call);
        if let Some(batch) = work.and_then(|work| work.batch) {
            let _ = self.tabs.update(cx, |tabs, cx| tabs.recall(&batch, cx));
        }
    }

    fn work(
        &self,
        call: u64,
        batch: Option<String>,
        does: impl AsyncFnOnce(&mut AsyncWindowContext) -> Answer + 'static,
        cx: &mut AsyncWindowContext,
    ) {
        let (voice, works) = (self.voice.clone(), self.works.clone());
        let task = cx.spawn(async move |cx| {
            voice.answer(call, does(cx).await);
            works.borrow_mut().remove(&call);
        });
        let work = Work { batch, _task: task };
        self.works.borrow_mut().insert(call, work);
    }

    fn begin(
        &self,
        call: u64,
        tool: &str,
        said: &Value,
        cx: &mut AsyncWindowContext,
    ) -> Result<(), String> {
        let with = said["with"].clone();
        let tabs = self.tabs.clone();
        match tool {
            "picture" => {
                let does = async move |cx: &mut _| picture::picture(&tabs, &with, cx).await;
                self.work(call, None, does, cx);
                return Ok(());
            }
            "film" => {
                let does = async move |cx: &mut _| picture::film(&tabs, &with, cx).await;
                self.work(call, None, does, cx);
                return Ok(());
            }
            "call_me" => {
                self.voice.answer(call, self.call_me(said, cx));
                return Ok(());
            }
            _ => {}
        }
        let guest = self.guest(said["as"].as_str().unwrap_or_default(), cx)?;
        let queues = |own: &super::Tool| own.does == Does::Queues && own.name == tool;
        if tool == "wait" {
            let batch = with["batch"].as_str().map(str::to_owned);
            if let Some(batch) = &batch
                && self.book.borrow().owners.get(batch) != Some(&guest)
            {
                return Err(format!("There is no batch {batch} of yours."));
            }
            let waiting = Waiting {
                call,
                guest,
                batch,
                patience: Duration::from_secs(said["patience"].as_u64().unwrap_or(LIMIT)),
                voice: self.voice.clone(),
                listening: Listening::new(guest, self, cx),
            };
            self.work(call, None, async move |cx| waiting.ends(cx).await, cx);
        } else if Tabs::tools().iter().any(queues) {
            let (batch, new) = self.propose(guest, with, cx)?;
            let recalled = new.then(|| batch.clone());
            let receipt = async move |cx: &mut _| receipt(&tabs, &batch, cx).await;
            self.work(call, recalled, receipt, cx);
        } else {
            let task = self.tabs.update_in(cx, |tabs, window, cx| {
                tabs.call(guest, tool, with, window, cx)
            });
            let task = task.map_err(|_| CLOSING)?;
            self.work(call, None, async move |_| task.await, cx);
        }
        Ok(())
    }

    fn call_me(&self, said: &Value, cx: &mut AsyncWindowContext) -> Answer {
        let wanted = said["with"]["name"].as_str().unwrap_or("AI");
        let id = match said["as"].as_str() {
            Some(mark) => self.guest(mark, cx)?,
            None => {
                let mut book = self.book.borrow_mut();
                let id = book.members.len() + 1;
                let mut marks = std::iter::repeat_with(|| fresh(wanted));
                let free = |mark: &String| book.members.iter().all(|other| other.mark != *mark);
                let mark = marks.find(free).unwrap_or_default();
                book.members.push(Member {
                    guest: Guest {
                        id,
                        name: String::new(),
                    },
                    mark,
                    door: None,
                    waits: 0,
                    heard: Instant::now(),
                });
                id
            }
        };
        self.seat(id, Some(wanted), cx)?;
        let mut book = self.book.borrow_mut();
        let member = book.member(id).ok_or(CLOSING)?;
        let (name, mark) = (&member.guest.name, &member.mark);
        Ok(vec![Content::Text(format!(
            "Your pointer is called {name}. Your mark is {mark}: give it as `as` in every call. It holds your queue and your control, so keep it for this conversation alone."
        ))])
    }

    fn guest(&self, mark: &str, cx: &mut AsyncWindowContext) -> Result<usize, String> {
        let book = self.book.borrow();
        let known = book.members.iter().find(|member| member.mark == mark);
        let id = known.map(|member| member.guest.id).ok_or_else(|| {
            format!(
                "Gemma doesn't know the mark {mark}. If you had it from `call_me`, Gemma was opened anew since, and your queue is gone: ask `call_me` for a new one and `look` at what is there before you do anything again."
            )
        })?;
        drop(book);
        self.seat(id, None, cx)?;
        Ok(id)
    }

    fn seat(
        &self,
        id: usize,
        wanted: Option<&str>,
        cx: &mut AsyncWindowContext,
    ) -> Result<(), String> {
        let mut book = self.book.borrow_mut();
        let member = book.member(id).ok_or(CLOSING)?;
        let away = member.door.replace(self.at).is_none();
        member.heard = Instant::now();
        let before = member.guest.name.clone();
        if !away && wanted.is_none() {
            return Ok(());
        }
        let name = book.free(id, wanted.unwrap_or(&before));
        let member = book.member(id).ok_or(CLOSING)?;
        member.guest.name.clone_from(&name);
        let guest = member.guest.clone();
        drop(book);
        if away || name != before {
            let met = self
                .tabs
                .update_in(cx, |tabs, window, cx| tabs.meet(&guest, window, cx));
            met.map_err(|_| CLOSING)?;
        }
        Ok(())
    }

    fn propose(
        &self,
        guest: usize,
        with: Value,
        cx: &mut AsyncWindowContext,
    ) -> Result<(String, bool), String> {
        let book = self.book.borrow();
        let request = with["request"].as_str().map(|name| {
            let key = (guest, name.to_owned());
            let fingerprint = book.requests.hasher().hash_one(&with);
            (key, fingerprint)
        });
        if let Some((key, fingerprint)) = &request
            && let Some(known) = book.requests.get(key)
        {
            let id = format!("q{}", known.batch);
            return match known.fingerprint == *fingerprint {
                true => Ok((id, false)),
                false => Err(format!(
                    "{id} has the same `request` and other steps. Give this one another name."
                )),
            };
        }
        let batch = book.last + 1;
        drop(book);
        let id = format!("q{batch}");
        let done = self.tabs.update_in(cx, |tabs, window, cx| {
            tabs.propose(guest, &id, with, window, cx)
        });
        done.map_err(|_| CLOSING)??;
        let mut book = self.book.borrow_mut();
        book.last = batch;
        book.owners.insert(id.clone(), guest);
        if let Some((key, fingerprint)) = request {
            book.requests.insert(key, Request { batch, fingerprint });
        }
        Ok((id, true))
    }
}

fn stage(
    tabs: &WeakEntity<Tabs>,
    batch: &str,
    cx: &mut AsyncWindowContext,
) -> Result<Stage, String> {
    let stage = tabs.update(cx, |tabs, cx| tabs.stage(batch, cx));
    stage.map_err(|_| CLOSING)?.ok_or_else(|| {
        format!(
            "{batch} is over since long. `look` at what is there; new work needs a new `request`."
        )
    })
}

async fn receipt(tabs: &WeakEntity<Tabs>, batch: &str, cx: &mut AsyncWindowContext) -> Answer {
    let start = Instant::now();
    loop {
        let stage = stage(tabs, batch, cx)?;
        if matches!(stage, Stage::Ended(_)) || start.elapsed() > RECEIPT {
            return told(batch, stage);
        }
        cx.background_executor().timer(GLANCE).await;
    }
}

struct Waiting {
    call: u64,
    guest: usize,
    batch: Option<String>,
    patience: Duration,
    voice: Voice,
    listening: Listening,
}

impl Waiting {
    async fn ends(self, cx: &mut AsyncWindowContext) -> Answer {
        let (guest, tabs) = (self.guest, &self.listening.tabs);
        let start = Instant::now();
        let (mut before, mut spoke) = (String::new(), start);
        loop {
            let heard = tabs.update(cx, |tabs, cx| {
                (tabs.news(guest, cx), tabs.stands(guest, cx))
            });
            let (news, stands) = heard.map_err(|_| CLOSING)?;
            if let Some(news) = news {
                return news;
            }
            if let Some(batch) = &self.batch
                && let Stage::Ended(answer) = stage(tabs, batch, cx)?
            {
                return answer;
            }
            if start.elapsed() > self.patience {
                return Ok(vec![Content::Text(format!("Nothing new. {stands}"))]);
            }
            if stands != before || spoke.elapsed() > SAYS {
                self.voice
                    .say(json!({ "call": self.call, "waits": stands }));
                (before, spoke) = (stands, Instant::now());
            }
            cx.background_executor().timer(GLANCE).await;
        }
    }
}
