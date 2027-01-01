use crate::editor::{
    display::{Display, Source},
    hand::texts,
    project_preview::Cards,
    surface::{Drag, Press, Primitive},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

type Displays = BTreeMap<String, Arc<Display>>;

struct Hand {
    name: String,
    words: String,
}

enum Now {
    Kept,
    Known(Arc<Display>),
    Shown,
}

struct Last {
    hands: HashMap<String, Hand>,
    now: Now,
}

pub struct Waiting {
    pub id: String,
    pub name: String,
    pub event: Value,
    pub source: Source,
    pub step: u64,
}

pub enum Answer {
    Now(String),
    Later,
    Never,
}

#[derive(Default)]
pub struct Early {
    cards: HashMap<String, Last>,
    drags: HashMap<(String, String), Option<String>>,
    waiting: Vec<Waiting>,
}

fn place(name: &str) -> Option<&str> {
    Some(name.strip_prefix("$gemma.hand ")?.rsplit_once(' ')?.0)
}

fn words(part: &Primitive) -> String {
    let mut words = String::new();
    part.visit(&mut |part| {
        for text in texts(part) {
            words.extend(text.chars().filter(|sign| sign.is_alphabetic()));
            words.push(' ');
        }
    });
    words
}

fn hands(display: &Display) -> HashMap<String, Hand> {
    let mut hands = HashMap::new();
    display.visit_controls(&mut |part| {
        let presses = [&part.press, &part.right_press, &part.scroll];
        let presses = presses
            .into_iter()
            .flatten()
            .filter_map(|press| match press {
                Press::Hand { name, .. } => Some(name),
                _ => None,
            });
        let drag = part.drag.iter().filter_map(|drag| match drag {
            Drag::Hand { name, .. } => Some(name),
            _ => None,
        });
        let typed = part.edit.iter().filter_map(|edit| edit.action.as_ref());
        for name in presses.chain(drag).chain(typed) {
            if let Some(place) = place(name) {
                let hand = || Hand {
                    name: name.clone(),
                    words: words(part),
                };
                hands.entry(place.to_owned()).or_insert_with(hand);
            }
        }
    });
    hands
}

impl Early {
    pub fn keep(&mut self, cards: &Cards) {
        let last = |display: &Arc<Display>| Last {
            hands: hands(display),
            now: Now::Kept,
        };
        let displays = cards.displays.iter();
        self.cards = displays.map(|(id, own)| (id.clone(), last(own))).collect();
    }

    pub fn knows(&mut self, id: &str, next: Arc<Display>) {
        if let Some(last) = self.cards.get_mut(id) {
            last.now = Now::Known(next);
        }
    }

    pub fn shows<'a>(&mut self, ids: impl Iterator<Item = &'a String>) {
        if self.cards.is_empty() {
            return;
        }
        for id in ids {
            if let Some(last) = self.cards.get_mut(id) {
                last.now = Now::Shown;
            }
        }
    }

    pub fn answer(&mut self, id: &str, name: &str, event: &Value, shown: &Displays) -> Answer {
        if self.cards.is_empty() {
            return Answer::Now(name.to_owned());
        }
        if self.waiting.iter().any(|waiting| waiting.id == id) {
            return Answer::Later;
        }
        let key = (id.to_owned(), name.to_owned());
        let goes_on = event["gesture"] == "drag" && event["begin"] != true;
        let found = match self.drags.get(&key).filter(|_| goes_on) {
            Some(found) => found.clone(),
            None => {
                let hand = self.cards.get(id).and_then(|last| {
                    let hand = last.hands.get(place(name)?)?;
                    (hand.name == name).then_some((hand, &last.now))
                });
                let Some((hand, now)) = hand else {
                    return Answer::Now(name.to_owned());
                };
                let display = match now {
                    Now::Kept => return Answer::Later,
                    Now::Known(display) => Some(display),
                    Now::Shown => shown.get(id),
                };
                let mut next = display.map(|display| hands(display)).unwrap_or_default();
                let next = place(name).and_then(|place| next.remove(place));
                next.filter(|next| next.words == hand.words)
                    .map(|next| next.name)
            }
        };
        if event["gesture"] == "drag" && event["held"] != false {
            self.drags.insert(key, found.clone());
        } else {
            self.drags.remove(&key);
        }
        found.map_or(Answer::Never, Answer::Now)
    }

    pub fn wait(&mut self, most: usize, waiting: Waiting) -> bool {
        let room = self.waiting.len() < most || waiting.event["held"] == false;
        if room {
            self.waiting.push(waiting);
        }
        room
    }

    pub fn take(&mut self) -> Vec<Waiting> {
        std::mem::take(&mut self.waiting)
    }
}
