mod journal;
mod own;

use super::{Answer, Content, Seat, Tabs, said};
use crate::{
    editor::projects::{self, home},
    mcp::{Talk, Why},
};
use gpui::{Context, Task, Window};
pub(in crate::editor) use journal::finish;
use journal::{Line, Past, Place};
pub(crate) use journal::{picture, sign};
pub(in crate::editor) use own::Own;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    hash::{BuildHasher as _, RandomState},
    path::PathBuf,
    sync::Arc,
    time::Instant,
};

pub(crate) const FROM_USER: &str = "User in Gemma:";

pub(in crate::editor) type Id = u64;
type Receipt = (usize, u64);

pub(in crate::editor) fn fresh() -> Id {
    RandomState::new().hash_one(Instant::now())
}

#[derive(Default)]
pub(in crate::editor) struct Conversation {
    pub messages: Vec<Message>,
    pub last: String,
    pub unread: bool,
    pub refused: Option<Why>,
    talk: Option<Talk>,
    visited: Option<Instant>,
    waits: Option<Task<()>>,
    place: Option<Place>,
    reading: bool,
    lost: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(in crate::editor) struct Message {
    pub id: Id,
    pub name: String,
    pub color: u32,
    pub text: String,
    pub choices: Vec<String>,
    pub attachments: Vec<Attachment>,
    pub work: Option<Work>,
    pub user: bool,
    pub pending: bool,
    #[serde(skip)]
    pub old: bool,
    #[serde(skip)]
    pub undo: Option<Request>,
    #[serde(skip)]
    pub sending: Option<Receipt>,
    #[serde(skip)]
    sent: Option<Instant>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(in crate::editor) enum Attachment {
    Card {
        id: String,
        name: String,
    },
    Image {
        file: String,
        #[serde(skip)]
        image: Option<Arc<gpui::Image>>,
    },
}

#[derive(Clone, Serialize, Deserialize)]
pub(in crate::editor) struct Work {
    pub batch: String,
    pub steps: Vec<String>,
    pub done: usize,
    pub finished: bool,
    pub error: Option<String>,
    #[serde(skip)]
    pub request: Option<Id>,
    #[serde(skip)]
    pub expanded: bool,
}

pub(in crate::editor) struct Halt {
    at: Instant,
    told: bool,
    telling: Option<Receipt>,
    over: Option<Receipt>,
}

impl Halt {
    pub fn holds(&self) -> bool {
        self.over.is_none()
    }

    fn untold(&self) -> bool {
        !self.told && self.telling.is_none()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    text: Option<String>,
    state: Option<String>,
    choices: Option<Vec<String>>,
}

impl Conversation {
    pub fn find(&self, id: Id) -> Option<&Message> {
        self.messages.iter().rfind(|message| message.id == id)
    }

    pub fn find_mut(&mut self, id: Id) -> Option<&mut Message> {
        self.messages.iter_mut().rfind(|message| message.id == id)
    }

    fn work(&mut self, id: Id) -> Option<&mut Work> {
        self.find_mut(id)?.work.as_mut()
    }

    pub fn finish(&mut self, id: Id) {
        if let Some(work) = self.work(id) {
            let all = work.steps.len();
            self.note(&Line::End(id, all, None));
        }
    }

    fn note(&self, line: &Line) {
        if let Some(place) = &self.place {
            place.note(line);
        }
    }

    fn add(&mut self, mut message: Message) -> Id {
        message.id = fresh();
        message.sent = Some(Instant::now());
        if let Some(place) = &self.place {
            place.keep(&message);
        }
        self.messages.push(message);
        self.messages[self.messages.len() - 1].id
    }

    pub fn speak_to(&mut self, name: &str) {
        if self.last != name {
            self.last = name.to_owned();
            self.note(&Line::Last(name.to_owned()));
        }
    }

    pub fn mark(&mut self, unread: bool) {
        if self.unread != unread {
            self.unread = unread;
            self.note(&Line::Unread(unread));
        }
    }

    fn remember_talk(&mut self, id: Option<String>) {
        if let Some(place) = &self.place {
            self.note(&Line::Talk(id.clone(), place.path()));
        }
        self.talk = id.map(|id| Talk { id, copied: false });
    }

    pub fn folder(&self) -> Option<PathBuf> {
        Some(self.place.as_ref()?.path())
    }

    pub fn trouble(&self) -> Option<&'static str> {
        if self.place.as_ref().is_some_and(Place::fails) {
            Some("This chat can’t be saved now. Gemma keeps trying.")
        } else {
            self.lost
                .then_some("The earlier messages could not be opened.")
        }
    }

    fn remember(&mut self, past: Past) {
        self.reading = false;
        self.lost = past.lost;
        self.unread |= past.unread;
        if self.talk.is_none() {
            self.talk = past.talk;
        }
        if self.last.is_empty() {
            self.last = past.last;
        }
        let new = std::mem::replace(&mut self.messages, past.messages);
        self.messages.extend(new);
    }
}

impl Tabs {
    pub(in crate::editor) fn here(&self) -> usize {
        let front = self.front.entity_id();
        let tab = self.open.iter().find(|tab| tab.of(front));
        tab.map_or(0, |tab| tab.id)
    }

    fn chat(&mut self) -> &mut Conversation {
        self.hand.chats.entry(self.here()).or_default()
    }

    pub(super) fn say(&mut self, guest: usize, with: Value, cx: &mut Context<Self>) -> Answer {
        let Reply {
            text,
            state,
            choices,
        } = serde_json::from_value(with).map_err(|e| e.to_string())?;
        let text = text.unwrap_or_default();
        let state = state.unwrap_or_default();
        if state.chars().count() > 60 || state.trim().is_empty() && text.trim().is_empty() {
            return Err("Give text or a short state (up to 60 letters).".into());
        }
        if let Some(choices) = &choices
            && (text.trim().is_empty()
                || !(2..=4).contains(&choices.len())
                || choices
                    .iter()
                    .any(|word| word.trim().is_empty() || word.chars().count() > 80))
        {
            return Err("Give a question and two to four short answers.".into());
        }
        let here = self.here();
        let seat = self.hand.seat_mut(guest).ok_or("You have left.")?;
        let room = seat.room.unwrap_or(here);
        let (name, color) = (seat.name.clone(), seat.color);
        seat.state = state;
        if !text.trim().is_empty() {
            let hidden = room != here || !self.hand.panel.open;
            let chat = self.hand.chats.entry(room).or_default();
            chat.add(Message {
                name,
                color,
                text,
                choices: choices.unwrap_or_default(),
                ..Default::default()
            });
            chat.mark(hidden);
        }
        cx.notify();
        said("Sent.")
    }

    pub(in crate::editor) fn send_message(
        &mut self,
        name: String,
        text: String,
        attachments: Vec<Attachment>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if crate::touch::guest() || text.trim().is_empty() && attachments.is_empty() {
            return;
        }
        self.new_message(cx);
        let chat = self.chat();
        chat.speak_to(&name);
        chat.add(Message {
            text,
            name,
            attachments,
            user: true,
            pending: true,
            ..Default::default()
        });
        self.answer_chat(self.here(), window, cx);
        self.resume(window, cx);
        self.hand.queue.wake();
        cx.notify();
    }

    pub(in crate::editor) fn works_here(&self, seat: &Seat) -> bool {
        let thinks = !(seat.listens || seat.away);
        let here = seat.room.is_none_or(|room| room == self.here());
        seat.halt.is_none()
            && (thinks && here || self.hand.queue.next(self.owner(seat.id)).is_some())
    }

    pub(in crate::editor) fn stop_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let desk = self.front.entity_id();
        let working = self.hand.seats.iter().filter(|seat| self.works_here(seat));
        let working: Vec<_> = working.map(|seat| seat.id).collect();
        self.take(window, cx);
        self.hand.queue.stop(
            |batch| batch.owner.desk == desk && !batch.finishing_creation(),
            "The user stopped work.",
        );
        for guest in working {
            if let Some(seat) = self.hand.seat_mut(guest) {
                seat.halt = Some(Halt {
                    at: Instant::now(),
                    told: false,
                    telling: None,
                    over: None,
                });
                seat.state.clear();
                seat.anew();
                seat.pointer.home = true;
                seat.pointer.on = None;
            }
            self.stop_own(guest, window, cx);
        }
        self.chat().waits = None;
        self.hand.panel.write();
        self.hand.queue.wake();
        self.resume(window, cx);
        cx.notify();
    }

    pub(super) fn started_work(&mut self) {
        let Some(batch) = self.hand.queue.batches.last() else {
            return;
        };
        let Some(seat) = self.hand.seat(batch.owner.guest) else {
            return;
        };
        let message = Message {
            name: seat.name.clone(),
            color: seat.color,
            text: batch.task.clone(),
            work: Some(Work {
                batch: batch.id.clone(),
                steps: batch.steps.iter().map(|step| step.deed.line()).collect(),
                done: 0,
                finished: false,
                error: None,
                expanded: false,
                request: seat.request,
            }),
            ..Default::default()
        };
        let (batch, room) = (batch.id.clone(), self.here());
        let id = self.chat().add(message);
        self.hand.running.insert(batch, (room, id));
    }

    pub(in crate::editor) fn update_work(&mut self) {
        let hand = &mut self.hand;
        hand.running.retain(|name, (room, id)| {
            let Some(chat) = hand.chats.get_mut(room) else {
                return false;
            };
            let Some(work) = chat.work(*id) else {
                return false;
            };
            if let Some(batch) = hand.queue.batches.iter().find(|batch| &batch.id == name) {
                let done = batch.done.len();
                let advanced = std::mem::replace(&mut work.done, done) != done;
                let coming = batch.steps.iter().map(|step| step.deed.line());
                let changed = !coming.clone().eq(work.steps.iter().skip(done).cloned());
                if changed {
                    work.steps.truncate(done);
                    work.steps.extend(coming);
                }
                let steps = changed.then(|| work.steps.clone());
                if let Some(steps) = steps {
                    chat.note(&Line::Steps(*id, steps));
                }
                if advanced {
                    chat.note(&Line::Done(*id, done));
                }
                return true;
            }
            work.finished = true;
            work.error = hand.queue.failure(name);
            if work.error.is_none() {
                work.done = work.steps.len();
            }
            let end = Line::End(*id, work.done, work.error.clone());
            chat.note(&end);
            false
        });
    }

    pub(in crate::editor) fn hears(&self, seat: &Seat, name: &str) -> bool {
        if name.is_empty() || name == seat.name {
            return true;
        }
        let named = self.hand.seats.iter().find(|other| other.name == name);
        named.is_none_or(|named| named.away && seat.listens)
    }

    fn room_of(&self, guest: usize) -> usize {
        let own = self.hand.own.contains_key(&guest);
        let room = self.hand.seat(guest).and_then(|seat| seat.room);
        room.filter(|_| own).unwrap_or_else(|| self.here())
    }

    fn inbox(&self, guest: usize) -> Vec<Option<Instant>> {
        let Some(seat) = self.hand.seat(guest) else {
            return vec![];
        };
        if self.hand.own.get(&guest).is_some_and(Own::stops) || self.visits(guest) {
            return vec![];
        }
        let chat = self.hand.chats.get(&self.room_of(guest));
        let messages = chat
            .map(|chat| &chat.messages[..])
            .unwrap_or_default()
            .iter();
        let waiting = messages.filter(|m| m.pending && m.sending.is_none());
        let heard = waiting.filter(|m| self.hears(seat, &m.name));
        heard.map(|m| m.sent).collect()
    }

    pub(crate) fn messages_ready(&self, guest: usize) -> bool {
        let seat = self.hand.seat(guest);
        let halted = seat.and_then(|seat| seat.halt.as_ref());
        !self.inbox(guest).is_empty() || halted.is_some_and(Halt::untold)
    }

    pub(crate) fn messages(
        &mut self,
        guest: usize,
        receipt: Receipt,
        cx: &mut Context<Self>,
    ) -> Vec<Content> {
        let mut parts = vec![];
        let room = self.room_of(guest);
        let Some(seat) = self.hand.seat(guest) else {
            return parts;
        };
        if self.hand.own.get(&guest).is_some_and(Own::stops) {
            return parts;
        }
        let visits = self.visits(guest);
        let mut halt = seat.halt.as_ref().map(|halt| (halt.at, halt.untold()));
        let mut over = false;
        let mut request = None;
        let heard: Vec<_> = match self.hand.chats.get(&room) {
            Some(chat) if !visits => {
                let waiting = chat.messages.iter().filter(|m| m.pending);
                let waiting = waiting.filter(|m| m.sending.is_none() && self.hears(seat, &m.name));
                waiting.map(|m| m.id).collect()
            }
            _ => vec![],
        };
        if !heard.is_empty() {
            let _ = self.know(cx);
        }
        let names = self.hand.names.get(&self.front.entity_id());
        if let Some(chat) = self.hand.chats.get_mut(&room) {
            let folder = chat.folder();
            for message in &mut chat.messages {
                if !heard.contains(&message.id) {
                    continue;
                }
                if let Some((at, untold)) = &mut halt
                    && message.sent.is_some_and(|sent| sent > *at)
                {
                    over = true;
                    if std::mem::take(untold) {
                        parts.push(Content::Text(
                            "The user pressed Stop, so your waiting steps are gone. After that they wrote:".into(),
                        ));
                    }
                }
                request = Some(message.id);
                message.sending = Some(receipt);
                let mut text = format!("{FROM_USER}\n{}", message.text);
                for item in &message.attachments {
                    if let Attachment::Card { id, name } = item {
                        text.push_str(&match names.and_then(|names| names.of(id)) {
                            Some(now) => format!("\nCard: “{now}”"),
                            None => format!("\nCard: “{name}” (no longer here)"),
                        });
                    }
                }
                parts.push(Content::Text(text));
                for item in &message.attachments {
                    if let Attachment::Image { file, image } = item {
                        parts.extend(match (image, &folder) {
                            (Some(image), _) => Some(Content::Image(image.clone())),
                            (None, Some(folder)) => Some(Content::File(folder.join(file))),
                            (None, None) => None,
                        });
                    }
                }
            }
        }
        let tell = halt.is_some_and(|(_, untold)| untold);
        if tell {
            parts.push(Content::Text(
                "The user pressed Stop. Your waiting steps are gone. Wait for a new message before working again.".into(),
            ));
        }
        if let Some(seat) = self.hand.seat_mut(guest) {
            if request.is_some() {
                seat.room = Some(room);
                seat.left = None;
                seat.request = request;
                seat.state.clear();
                cx.notify();
            }
            if let Some(halt) = &mut seat.halt {
                if halt.untold() && (tell || over) {
                    halt.telling = Some(receipt);
                }
                if over {
                    halt.over = Some(receipt);
                }
            }
        }
        self.answered(guest, cx);
        for (owner, memory) in &mut self.hand.memory {
            if owner.guest == guest && !memory.changed.is_empty() {
                parts.push(Content::Text(format!(
                    "Changed while you waited: {}.",
                    std::mem::take(&mut memory.changed).join("; ")
                )));
            }
        }
        parts
    }

    fn answered(&mut self, guest: usize, cx: &mut Context<Self>) {
        if let Some(seat) = self.hand.seat_mut(guest) {
            seat.called = Instant::now();
        }
        if self.hand.own.contains_key(&guest) {
            return;
        }
        let room = self.hand.seat(guest).and_then(|seat| seat.room);
        let room = room.unwrap_or_else(|| self.here());
        let asked = self.hand.chats.get(&room).is_some_and(|chat| {
            let mut words = chat.messages.iter().rev().filter(|m| m.work.is_none());
            words
                .next()
                .is_some_and(|m| m.user && (!m.pending || m.sending.is_some()))
        });
        let quiet = std::time::Duration::from_secs(if asked { 600 } else { 60 });
        let Some(seat) = self.hand.seat_mut(guest) else {
            return;
        };
        seat.away = false;
        seat.quiet = Some(cx.spawn(async move |tabs, cx| {
            cx.background_executor().timer(quiet).await;
            let _ = tabs.update(cx, |tabs, cx| {
                if let Some(seat) = tabs.hand.seat_mut(guest) {
                    seat.away = !seat.listens;
                    cx.notify();
                }
            });
        }));
    }

    pub(crate) fn received(
        &mut self,
        door: usize,
        call: Option<u64>,
        read: bool,
        cx: &mut Context<Self>,
    ) {
        let mine = |receipt: Receipt| receipt.0 == door && call.is_none_or(|id| id == receipt.1);
        for chat in self.hand.chats.values_mut() {
            let mut known = vec![];
            for message in &mut chat.messages {
                if message.sending.is_some_and(mine) {
                    message.pending = !read;
                    message.sending = None;
                    known.push(message.id);
                }
            }
            if !known.is_empty() {
                cx.notify();
            }
            for id in known.into_iter().filter(|_| read) {
                chat.note(&Line::Read(id));
            }
        }
        for seat in &mut self.hand.seats {
            let Some(halt) = &mut seat.halt else { continue };
            if halt.telling.is_some_and(mine) {
                halt.told = read;
                halt.telling = None;
            }
            if halt.over.is_some_and(mine) {
                halt.over = None;
                if read {
                    seat.halt = None;
                }
            }
        }
        if !read {
            self.hand.queue.wake();
        }
    }
}

impl Tabs {
    pub(in crate::editor) fn load_chat(&mut self, cx: &mut Context<Self>) {
        let room = self.here();
        let folder = if self.at_home() {
            projects::memory("chat")
        } else {
            let mut tabs = self.open.iter().filter(|tab| !tab.watch);
            let tab = tabs.find(|tab| tab.id == room);
            tab.map(|tab| home::chat(&tab.path))
        };
        let Some(folder) = folder else { return };
        let known = self.hand.chats.get(&room);
        if known.is_none_or(|chat| chat.place.is_none()) {
            self.open_chat(room, folder, cx);
        }
    }

    fn open_chat(&mut self, room: usize, folder: PathBuf, cx: &mut Context<Self>) {
        let tab = self.open.iter().find(|tab| tab.id == room);
        if let Some(tab) = tab {
            self.hand.panel.take_up(room, &tab.path);
        }
        let place = Place::at(folder);
        let told = place.read();
        let chat = self.hand.chats.entry(room).or_default();
        chat.place = Some(place.clone());
        chat.reading = true;
        for message in &chat.messages {
            place.keep(message);
        }
        if !chat.last.is_empty() {
            place.note(&Line::Last(chat.last.clone()));
        }
        cx.spawn(async move |tabs, cx| {
            let Ok(past) = told.await else { return };
            let _ = tabs.update(cx, |tabs, cx| {
                let mut chats = tabs.hand.chats.values_mut();
                let own = chats.find(|chat| chat.place.as_ref().is_some_and(|own| own.is(&place)));
                if let Some(chat) = own {
                    chat.remember(past);
                    tabs.hand.queue.wake();
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(in crate::editor) fn chats_follow(&mut self, copied: &[usize], cx: &mut Context<Self>) {
        let tabs = self.open.iter().filter(|tab| !tab.watch);
        let tabs: Vec<_> = tabs.map(|tab| (tab.id, home::chat(&tab.path))).collect();
        for (room, folder) in tabs {
            let chat = self.hand.chats.get(&room);
            let Some(place) = chat.and_then(|chat| chat.place.as_ref()) else {
                continue;
            };
            if !copied.contains(&room) {
                place.go(folder);
            } else if place.path() != folder {
                self.part_chat(room, folder, cx);
            }
        }
    }

    fn part_chat(&mut self, room: usize, folder: PathBuf, cx: &mut Context<Self>) {
        let copying = self.hand.changing_project();
        let copying = copying.and_then(|step| self.hand.queue.seat(step));
        let copying = copying.map(|(batch, _)| self.hand.queue.batches[batch].id.clone());
        let Some(mut old) = self.hand.chats.remove(&room) else {
            return;
        };
        let mut going = vec![];
        self.hand.running.retain(|batch, (own, id)| {
            if *own != room {
                return true;
            }
            if Some(batch) != copying.as_ref() {
                going.push(*id);
                return true;
            }
            old.finish(*id);
            false
        });
        let (gone, _): (Vec<_>, Vec<_>) = old
            .messages
            .drain(..)
            .partition(|m| m.user && m.pending || going.contains(&m.id));
        for message in &gone {
            old.note(&Line::Gone(message.id));
        }
        let new = Conversation {
            messages: gone,
            last: old.last,
            ..Default::default()
        };
        self.hand.chats.insert(room, new);
        self.open_chat(room, folder, cx);
    }

    pub(in crate::editor) fn talked(&self, room: usize) -> bool {
        let chat = self.hand.chats.get(&room);
        chat.is_some_and(|chat| !chat.messages.is_empty())
    }
}

#[derive(Clone, Default)]
pub(in crate::editor) struct Request {
    before: Option<u64>,
    last: Option<u64>,
    other: bool,
}

impl Tabs {
    pub(super) fn begin_request(&mut self, step: &str, cx: &gpui::App) {
        let Some((batch, _)) = self.hand.queue.seat(step) else {
            return;
        };
        let batch = &self.hand.queue.batches[batch];
        let Some(&(room, id)) = self.hand.running.get(&batch.id) else {
            return;
        };
        let Some(chat) = self.hand.chats.get_mut(&room) else {
            return;
        };
        let Some(asked) = chat.work(id).and_then(|work| work.request) else {
            return;
        };
        let last = self.front.read(cx).history.position()[0];
        let Some(message) = chat.find_mut(asked) else {
            return;
        };
        let request = message.undo.get_or_insert(Request {
            before: last,
            last,
            other: false,
        });
        request.other |= last != request.last;
        self.hand.recording = Some((room, asked));
    }

    pub(super) fn end_request(&mut self, cx: &gpui::App) {
        if let Some((room, id)) = self.hand.recording.take()
            && room == self.here()
            && let Some(chat) = self.hand.chats.get_mut(&room)
            && let Some(request) = chat.find_mut(id).and_then(|asked| asked.undo.as_mut())
        {
            request.last = self.front.read(cx).history.position()[0];
        }
    }

    pub(in crate::editor) fn undo_request(
        &mut self,
        id: Id,
        cx: &mut Context<Self>,
    ) -> Result<(), &'static str> {
        let desk = self.front.entity_id();
        if self.hand.queue.batches.iter().any(|b| b.owner.desk == desk)
            || !self.front.read(cx).worker.settled()
        {
            return Err("Wait for this work to finish or stop it first.");
        }
        let request = self
            .hand
            .chats
            .get(&self.here())
            .and_then(|chat| chat.find(id))
            .and_then(|m| m.undo.as_ref())
            .ok_or("There are no edits for this request in the undo history.")?;
        if request.other {
            return Err("Someone else changed the project during this request.");
        }
        self.front.update(cx, |editor, cx| {
            editor.history.group_request(request.before, request.last)?;
            editor.travel(crate::editor::history::Way::Undo, cx);
            editor.redraw(cx);
            cx.notify();
            Ok(())
        })
    }
}

impl Tabs {
    pub(in crate::editor) fn bring_chat(&mut self, cx: &mut Context<Self>) {
        let batch = self
            .hand
            .changing_project()
            .and_then(|step| self.hand.queue.seat(step));
        if let Some((batch, _)) = batch {
            self.follow_project(self.hand.queue.batches[batch].owner, cx);
        }
    }

    pub(super) fn follow_project(&mut self, owner: super::Owner, cx: &mut Context<Self>) {
        let here = self.here();
        let followed = |seat: &Seat| seat.room == Some(here);
        if owner.desk == self.front.entity_id() || self.hand.seat(owner.guest).is_some_and(followed)
        {
            return;
        }
        self.load_chat(cx);
        let home = self.home.as_ref().map(gpui::Entity::entity_id);
        let moved = home == Some(owner.desk) && here != 0 && self.move_home_chat(here);
        for seat in &mut self.hand.seats {
            let own = self.hand.own.contains_key(&seat.id);
            if seat.id == owner.guest || moved && !own && seat.room == Some(0) {
                seat.room = Some(here);
                seat.left = None;
            }
        }
    }

    fn move_home_chat(&mut self, here: usize) -> bool {
        let Some(mut start) = self.hand.chats.remove(&0) else {
            return false;
        };
        if start.reading || !self.hand.chats.contains_key(&here) {
            self.hand.chats.insert(0, start);
            return false;
        }
        for message in &mut start.messages {
            message.undo = None;
        }
        let chat = self.hand.chats.entry(here).or_default();
        if let (Some(from), Some(to)) = (&start.place, &chat.place) {
            to.take_over(from, &start.messages);
        }
        chat.messages.append(&mut start.messages);
        if !start.last.is_empty() {
            chat.speak_to(&std::mem::take(&mut start.last));
        }
        chat.mark(chat.unread || start.unread);
        start.unread = false;
        self.hand.chats.insert(0, start);
        self.words_moved(0, here);
        for (room, _) in self.hand.running.values_mut() {
            if *room == 0 {
                *room = here;
            }
        }
        true
    }
}
