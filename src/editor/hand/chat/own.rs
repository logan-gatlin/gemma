use super::{Conversation, Id, Message, Seat, Tabs};
use crate::{
    editor::{
        hand::{GLANCE, Hand},
        projects,
    },
    mcp::{Content, Heard, NAME, Program, STARTS, Table as _, Why},
    settings,
};
use futures::{StreamExt as _, channel::mpsc::unbounded};
use gpui::{Context, Window};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

const TOLD: usize = 12_000;
const HANGS: Duration = Duration::from_secs(4);
const TAKES: Duration = Duration::from_secs(5);
const THINKS: Duration = Duration::from_secs(20);
const AGAIN: Duration = Duration::from_millis(500);

pub(in crate::editor) struct Own {
    program: Program,
    _stays: Rc<()>,
    home: Option<usize>,
    asked: Instant,
    turn: u64,
    pub starts: bool,
    pub tries: Option<Option<u64>>,
    pub plans: Option<(String, usize)>,
    works: bool,
    stops: bool,
    forgot: bool,
    says: Option<(usize, Id)>,
    talk: String,
}

impl Own {
    pub fn stops(&self) -> bool {
        self.stops
    }
}

fn goes_on(halt: Option<Instant>, sent: &[Option<Instant>], untold: bool) -> bool {
    match halt {
        Some(halt) => sent.iter().flatten().any(|sent| *sent > halt),
        None => untold || !sent.is_empty(),
    }
}

fn takes(listens: bool, plays: bool, called: Duration, waits: Duration) -> bool {
    plays || called < THINKS || listens && waits < TAKES
}

impl Conversation {
    fn waiting(&mut self) -> impl Iterator<Item = &mut Message> {
        let messages = self.messages.iter_mut();
        messages.filter(|message| message.pending && message.sending.is_none())
    }
}

impl Hand {
    fn said_all(&mut self, guest: usize) {
        let own = self.own.get_mut(&guest);
        let Some((room, id)) = own.and_then(|own| own.says.take()) else {
            return;
        };
        let Some(chat) = self.chats.get_mut(&room) else {
            return;
        };
        let Some(at) = chat.messages.iter().rposition(|message| message.id == id) else {
            return;
        };
        if chat.messages[at].text.trim().is_empty() {
            chat.messages.remove(at);
        } else if let Some(place) = &chat.place {
            place.keep(&chat.messages[at]);
        }
    }

    pub(in crate::editor::hand) fn left_own(&mut self, room: usize, stays: Option<usize>) {
        let own: Vec<_> = self.own.keys().copied().collect();
        for guest in own {
            let Some(own) = self.own.get_mut(&guest) else {
                continue;
            };
            let home = own.home;
            if home == Some(room) && stays == Some(guest) {
                own.home = None;
            } else if home == Some(room) {
                self.said_all(guest);
                self.own.remove(&guest);
                self.seats.retain(|seat| seat.id != guest);
            } else if let Some(seat) = self.seats.iter_mut().find(|seat| seat.id == guest)
                && seat.room == Some(room)
                && stays != Some(guest)
            {
                self.said_all(guest);
                if let Some(seat) = self.seat_mut(guest) {
                    seat.room = home;
                }
            }
        }
    }
}

impl Tabs {
    pub(in crate::editor) fn present(&self, seat: &Seat) -> bool {
        !self.hand.own.contains_key(&seat.id) || seat.room == Some(self.here())
    }

    fn resident(&self, room: usize) -> Option<usize> {
        let mut own = self.hand.own.iter();
        own.find(|(_, own)| own.home == Some(room))
            .map(|(guest, _)| *guest)
    }

    pub(super) fn visits(&self, guest: usize) -> bool {
        let room = self.hand.seat(guest).and_then(|seat| seat.room);
        let home = self.hand.own.get(&guest).map(|own| own.home);
        home.is_some_and(|home| home != room)
            && room.is_some_and(|room| self.resident(room).is_some())
    }

    pub(in crate::editor) fn ask_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut messages = self.chat().messages.iter_mut().rev();
        if let Some(message) = messages.find(|message| message.user && !message.old) {
            message.pending = true;
            message.sent = Some(Instant::now());
        }
        self.answer_chat(self.here(), window, cx);
    }

    pub(super) fn answer_chat(&mut self, room: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.hand.chats.get_mut(&room) else {
            return;
        };
        chat.refused = None;
        chat.waits = None;
        let (reads, sending) = (chat.reading, chat.messages.iter());
        let sending = sending.clone().any(|message| message.sending.is_some());
        let sent = chat.waiting().filter_map(|message| message.sent).max();
        let names: Vec<_> = chat.waiting().map(|message| message.name.clone()).collect();
        if names.is_empty() && !sending {
            return;
        }
        let hears = |seat: &&Seat| names.iter().any(|name| self.hears(seat, name));
        let seats = || self.hand.seats.iter();
        let mut inside = seats().filter(|seat| self.hand.own.contains_key(&seat.id));
        if inside.any(|seat| seat.room == Some(room) && !self.visits(seat.id) && hears(&seat)) {
            return self.ask_own(cx);
        }
        let waits = sent.map_or(Duration::ZERO, |sent| sent.elapsed());
        let mut outside = seats().filter(|seat| !self.hand.own.contains_key(&seat.id));
        let taken = room == self.here()
            && outside.any(|seat| {
                let plays = self.hand.queue.all(seat.id).next().is_some();
                hears(&seat) && takes(seat.listens, plays, seat.called.elapsed(), waits)
            });
        if reads || sending || taken {
            let soon = if reads { GLANCE } else { AGAIN };
            let waits = cx.spawn_in(window, async move |tabs, cx| {
                cx.background_executor().timer(soon).await;
                let _ = tabs.update_in(cx, |tabs, window, cx| tabs.answer_chat(room, window, cx));
            });
            if let Some(chat) = self.hand.chats.get_mut(&room) {
                chat.waits = Some(waits);
            }
            return;
        }
        if !STARTS {
            return;
        }
        if let Some(chat) = self.hand.chats.get_mut(&room) {
            for message in chat.waiting() {
                message.name = NAME.into();
            }
            chat.speak_to(NAME);
        }
        if self.resident(room).is_none() {
            self.start_own(room, window, cx);
        }
        self.ask_own(cx);
    }

    fn start_own(&mut self, room: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.hand.chats.get_mut(&room) else {
            return;
        };
        if !settings::allow_ai() {
            chat.refused = Some(Why::Off);
            return cx.notify();
        }
        let talk = chat.talk.clone();
        let Some(folder) = projects::memory("ai") else {
            chat.refused = Some(Why::Failed("Gemma has no folder of its own.".into()));
            return cx.notify();
        };
        let (guest, mark, stays) = self.hand.doors.invite(NAME);
        let (tell, mut heard) = unbounded();
        let own = Own {
            program: Program::start(folder, mark, talk.clone(), move |heard| {
                let _ = tell.unbounded_send(heard);
            }),
            _stays: stays,
            home: Some(room),
            asked: Instant::now(),
            turn: 0,
            starts: true,
            tries: None,
            plans: None,
            works: false,
            stops: false,
            forgot: talk.is_none(),
            says: None,
            talk: talk.map_or_else(String::new, |talk| talk.id),
        };
        let id = guest.id;
        self.hand.own.insert(id, own);
        self.meet(&guest, window, cx);
        if let Some(seat) = self.hand.seat_mut(id) {
            seat.room = Some(room);
            seat.listens = true;
        }
        cx.spawn_in(window, async move |tabs, cx| {
            while let Some(heard) = heard.next().await {
                let heard =
                    tabs.update_in(cx, |tabs, window, cx| tabs.hear_own(id, heard, window, cx));
                if heard.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    pub(super) fn stop_own(&mut self, guest: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(own) = self.hand.own.get_mut(&guest) else {
            return;
        };
        if !own.works || own.stops {
            return;
        }
        own.stops = true;
        own.program.stop();
        let (turn, home, halt) = (own.turn, own.home, Instant::now());
        cx.spawn_in(window, async move |tabs, cx| {
            cx.background_executor().timer(HANGS).await;
            let _ = tabs.update_in(cx, |tabs, window, cx| {
                let own = tabs.hand.own.get(&guest);
                if !own.is_some_and(|own| own.stops && own.turn == turn) {
                    return;
                }
                tabs.end_own(guest, window, cx);
                let Some(room) = home else { return };
                let Some(chat) = tabs.hand.chats.get_mut(&room) else {
                    return;
                };
                let sent: Vec<_> = chat.waiting().map(|message| message.sent).collect();
                if goes_on(Some(halt), &sent, false) {
                    tabs.answer_chat(room, window, cx);
                }
            });
        })
        .detach();
    }

    fn come_home(&mut self, guest: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(seat) = self.hand.seat(guest) else {
            return;
        };
        let Some(own) = self.hand.own.get(&guest) else {
            return;
        };
        let (room, home) = (seat.room, own.home);
        let waits = seat.halt.is_none() && self.hand.queue.untold(guest);
        if room == home || waits || self.hand.queue.all(guest).next().is_some() {
            return;
        }
        let Some(home) = home else {
            return self.end_own(guest, window, cx);
        };
        let alone = room.filter(|room| home == 0 && self.resident(*room).is_none());
        let (talk, asked) = (own.talk.clone(), own.asked);
        let chats = &mut self.hand.chats;
        let mut settles = None;
        if let Some(chat) = room.and_then(|room| chats.get_mut(&room)) {
            if alone.is_some() && !chat.reading && chat.talk.is_none() && !talk.is_empty() {
                chat.remember_talk(Some(talk));
                settles = alone;
            } else {
                chat.visited.get_or_insert(asked);
            }
        }
        if settles.is_some()
            && let Some(chat) = chats.get_mut(&home)
        {
            chat.remember_talk(None);
        }
        if let Some(own) = self.hand.own.get_mut(&guest)
            && settles.is_some()
        {
            own.home = settles;
        } else if let Some(seat) = self.hand.seat_mut(guest) {
            seat.room = Some(home);
        }
        self.show_controls(cx);
    }

    pub(in crate::editor) fn ask_own(&mut self, cx: &mut Context<Self>) {
        let idle = self.hand.own.iter().filter(|(_, own)| !own.works);
        let idle: Vec<_> = idle.map(|(guest, _)| *guest).collect();
        for guest in idle {
            let Some(seat) = self.hand.seat(guest) else {
                continue;
            };
            let (room, halt) = (seat.room, seat.halt.as_ref().map(|halt| halt.at));
            let sent = self.inbox(guest);
            if !goes_on(halt, &sent, self.hand.queue.untold(guest)) {
                continue;
            }
            let mut parts = vec![];
            if let Some(own) = self.hand.own.get_mut(&guest) {
                own.works = true;
                own.turn += 1;
                own.asked = sent
                    .into_iter()
                    .flatten()
                    .min()
                    .unwrap_or_else(Instant::now);
                if let Some(chat) = room.and_then(|room| self.hand.chats.get_mut(&room))
                    && own.home == room
                {
                    let since = chat.visited.take();
                    let messages = chat.messages.iter();
                    let messages = messages.filter(|message| {
                        own.forgot || since.is_some_and(|since| message.sent >= Some(since))
                    });
                    parts.extend(told(messages).map(Content::Text));
                }
            }
            if let Some(Ok(news)) = self.news(guest, cx) {
                parts.extend(news);
            }
            let turn = self.hand.own[&guest].turn;
            parts.extend(self.messages(guest, (0, guest as u64 | turn << 32), cx));
            if let Some(seat) = self.hand.seat_mut(guest) {
                seat.listens = false;
            }
            self.hand.own[&guest].program.turn(parts);
            cx.notify();
        }
    }

    fn hear_own(
        &mut self,
        guest: usize,
        heard: Heard,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (here, open) = (self.here(), self.hand.panel.open);
        let Some(seat) = self.hand.seat(guest) else {
            return;
        };
        let (name, color, room) = (seat.name.clone(), seat.color, seat.room);
        let Some(own) = self.hand.own.get_mut(&guest) else {
            return;
        };
        let home = own.home;
        let room = room.or(home).unwrap_or(here);
        let call = guest as u64 | own.turn << 32;
        match heard {
            Heard::Begun(id) => {
                own.starts = false;
                if own.talk != id {
                    own.talk.clone_from(&id);
                    if let Some(chat) = home.and_then(|home| self.hand.chats.get_mut(&home)) {
                        chat.remember_talk(Some(id));
                    }
                }
            }
            Heard::Tries(status) => own.tries = Some(status),
            Heard::Reads => {
                own.forgot = false;
                own.works = true;
                own.tries = None;
                if let Some(seat) = self.hand.seat_mut(guest) {
                    seat.listens = false;
                }
                self.received(0, Some(call), true, cx);
            }
            Heard::Opens => {
                let message = Message {
                    id: super::fresh(),
                    sent: Some(Instant::now()),
                    name,
                    color,
                    ..Default::default()
                };
                own.says = Some((room, message.id));
                self.hand
                    .chats
                    .entry(room)
                    .or_default()
                    .messages
                    .push(message);
            }
            Heard::Words(words) => {
                if let Some((room, id)) = own.says
                    && let Some(chat) = self.hand.chats.get_mut(&room)
                    && let Some(message) = chat.find_mut(id)
                {
                    message.text.push_str(&words);
                    chat.mark(room != here || !open);
                }
            }
            Heard::Plans(task, steps) => own.plans = Some((task, steps)),
            Heard::Closes => {
                own.plans = None;
                self.hand.said_all(guest);
            }
            Heard::Rests(Ok(())) => {
                (own.works, own.stops, own.tries) = (false, false, None);
                own.plans = None;
                self.received(0, Some(call), true, cx);
                self.hand.said_all(guest);
                if let Some(seat) = self.hand.seat_mut(guest) {
                    seat.listens = true;
                    seat.state.clear();
                }
                self.come_home(guest, window, cx);
                self.ask_own(cx);
            }
            Heard::Rests(Err(Why::Forgot)) | Heard::Gone(Why::Forgot) if !own.talk.is_empty() => {
                self.end_own(guest, window, cx);
                if let Some(home) = home {
                    if let Some(chat) = self.hand.chats.get_mut(&home) {
                        chat.remember_talk(None);
                    }
                    self.answer_chat(home, window, cx);
                }
            }
            Heard::Rests(Err(why)) | Heard::Gone(why) => {
                self.hand.chats.entry(room).or_default().refused = Some(why);
                self.end_own(guest, window, cx);
            }
        }
        cx.notify();
    }

    pub(in crate::editor) fn send_away(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let guests: Vec<_> = self.hand.seats.iter().map(|seat| seat.id).collect();
        for guest in guests {
            if self.hand.own.contains_key(&guest) {
                self.end_own(guest, window, cx);
            } else {
                self.part(guest, window, cx);
            }
        }
    }

    fn end_own(&mut self, guest: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.hand.said_all(guest);
        let Some(own) = self.hand.own.remove(&guest) else {
            return;
        };
        let call = guest as u64 | own.turn << 32;
        self.received(0, Some(call), false, cx);
        self.part(guest, window, cx);
    }

    pub(super) fn words_moved(&mut self, from: usize, to: usize) {
        for own in self.hand.own.values_mut() {
            if let Some((room, _)) = &mut own.says
                && *room == from
            {
                *room = to;
            }
        }
    }
}

fn told<'a>(messages: impl DoubleEndedIterator<Item = &'a Message>) -> Option<String> {
    let old = messages.filter(|message| !message.pending && !message.old);
    let mut lines = vec![];
    let mut room = TOLD;
    for message in old.rev() {
        let who = if message.user { "User" } else { &message.name };
        let line = match &message.work {
            Some(work) => format!(
                "{who} did {} of {} steps: {}",
                work.done,
                work.steps.len(),
                message.text
            ),
            None => format!("{who}: {}", message.text),
        };
        let Some(left) = room.checked_sub(line.len()) else {
            break;
        };
        room = left;
        lines.push(line);
    }
    lines.reverse();
    (!lines.is_empty()).then(|| format!("Written in this chat before:\n{}", lines.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_stop_only_a_message_sent_later_starts_a_turn() {
        let before = Instant::now();
        let halt = before + Duration::from_secs(1);
        let after = halt + Duration::from_secs(1);
        assert!(goes_on(None, &[Some(before)], false));
        assert!(!goes_on(Some(halt), &[Some(before), None], true));
        assert!(goes_on(Some(halt), &[Some(before), Some(after)], false));
    }

    #[test]
    fn a_message_does_not_wait_for_an_ai_that_went_quiet() {
        let secs = Duration::from_secs;
        assert!(takes(true, false, secs(600), secs(1)));
        assert!(takes(false, true, secs(600), secs(60)));
        assert!(takes(false, false, secs(3), secs(60)));
        assert!(!takes(true, false, secs(600), secs(6)));
        assert!(!takes(false, false, secs(600), secs(0)));
    }
}
