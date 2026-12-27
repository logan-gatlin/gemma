use indexmap::IndexSet;
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, collections::HashMap};

use super::{Endpoint, Graph, Node};
use crate::{Interface, Interfaces, Ports, Shape};

pub const TRANSMITTER: &str = "@gemma/signals#transmitter";
pub const RECEIVER: &str = "@gemma/signals#receiver";
const ON_AIR: &str = "value";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, expecting = "an object")]
pub struct Channel {
    #[serde(skip)]
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub category: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carries: Option<Freight>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Freight {
    Number,
    Text,
    Boolean,
    Color,
    Image,
    Sound,
}

impl Freight {
    pub const ALL: [Self; 6] = [
        Self::Number,
        Self::Text,
        Self::Boolean,
        Self::Color,
        Self::Image,
        Self::Sound,
    ];

    pub fn shape(self) -> Shape {
        match self {
            Self::Number => Shape::Number,
            Self::Text => Shape::String,
            Self::Boolean => Shape::Boolean,
            Self::Color => Shape::Union {
                union: [3, 4]
                    .map(|length| Shape::vector(Some(length), Some("color".into())))
                    .into(),
            },
            Self::Image => Shape::Texture,
            Self::Sound => Shape::Sound,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Air {
    address: String,
    said: Option<Shape>,
}

impl Air {
    pub(crate) fn fill(&self, typed: &mut Ports, fed: Option<&Shape>) {
        let suits = |shape: &&Shape| {
            self.said.as_ref().is_none_or(|said| {
                let item = shape.item().is_some_and(|item| said.sure_of(item));
                **shape != Shape::NULL && (item || said.sure_of(shape))
            })
        };
        if let Some(shape) = fed.filter(suits).or(self.said.as_ref()) {
            typed.insert(self.address.clone(), shape.clone());
        }
    }
}

impl Channel {
    pub fn address(name: &str) -> String {
        super::address::of("channel:", name)
    }

    pub fn from_address(address: &str) -> Option<Cow<'_, str>> {
        let name = address.strip_prefix("channel:")?;
        (!name.is_empty()).then(|| super::address::unescape(name))
    }

    pub fn called(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..Self::default()
        }
    }

    fn words(&mut self) -> [(&'static str, &mut String); 3] {
        [
            ("description", &mut self.description),
            ("icon", &mut self.icon),
            ("category", &mut self.category),
        ]
    }

    pub fn backed(mut self, spec: Option<&Interface>) -> Self {
        for (key, word) in self.words() {
            if let Some(said) = spec.and_then(|spec| spec.text(key))
                && word.is_empty()
            {
                said.clone_into(word);
            }
        }
        self
    }

    pub fn unbacked(mut self, mut kept: Self, spec: Option<&Interface>) -> Self {
        for ((key, word), (_, kept)) in self.words().into_iter().zip(kept.words()) {
            let said = spec.and_then(|spec| spec.text(key));
            if kept.is_empty() && said == Some(word.as_str()) {
                word.clear();
            }
        }
        self
    }
}

pub fn on_air(node: &str) -> Endpoint {
    Endpoint {
        node: node.to_owned(),
        port: ON_AIR.to_owned(),
    }
}

impl Interface {
    pub fn wave(&self) -> Option<(&str, bool)> {
        let (key, &send) = self.channels.first().filter(|_| self.channels.len() == 1)?;
        Some((key, send))
    }

    fn text(&self, key: &str) -> Option<&str> {
        let told = self.texts.iter().any(|text| text == key) && !self.unused.contains(key);
        self.config.get(key).filter(|_| told)?.as_str()
    }

    pub fn tuned(&self) -> impl Iterator<Item = (&str, bool, Cow<'_, str>)> {
        self.addressed()
            .filter(|(key, ..)| !self.unused.contains(*key))
    }

    pub fn addressed(&self) -> impl Iterator<Item = (&str, bool, Cow<'_, str>)> {
        self.channels.iter().filter_map(|(key, &send)| {
            let address = self.config.get(key)?.as_str()?;
            Some((key.as_str(), send, Channel::from_address(address)?))
        })
    }
}

impl Node {
    fn transmits(&self) -> Option<Cow<'_, str>> {
        (self.kind == TRANSMITTER).then_some(())?;
        Channel::from_address(self.config.get("transmits")?.as_str()?)
    }

    pub(super) fn receives(&self) -> Option<Cow<'_, str>> {
        (self.kind == RECEIVER).then_some(())?;
        Channel::from_address(self.config.get("receives")?.as_str()?)
    }
}

impl Graph {
    pub fn channels<'a>(&'a self, specs: &'a Interfaces) -> impl Iterator<Item = Channel> {
        let sent = specs.values().flat_map(|spec| spec.tuned());
        let sent = sent.filter_map(|(_, send, name)| send.then_some(name));
        let sent: IndexSet<_> = sent.collect();
        let fresh = sent.into_iter().filter(|name| self.stored(name).is_none());
        let fresh = fresh.map(|name| Channel::called(&name));
        self.channels.iter().cloned().chain(fresh)
    }

    pub fn stored(&self, name: &str) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.name == name)
    }

    pub fn channel(&self, specs: &Interfaces, name: &str) -> Option<Channel> {
        let sent = || self.sender(specs, name).map(|_| Channel::called(name));
        self.stored(name).cloned().or_else(sent)
    }

    pub fn enroll(&mut self, specs: &Interfaces) {
        self.channels = self.channels(specs).collect();
        self.channels.sort_by(|a, b| a.name.cmp(&b.name));
    }

    pub(super) fn air(&self, node: &Node) -> Option<Air> {
        let said = |name: &str| Some(self.stored(name)?.carries?.shape());
        let heard = node.receives().map(|name| Air {
            address: Channel::address(&name),
            said: said(&name),
        });
        heard.or_else(|| {
            let name = node.transmits()?;
            Some(Air {
                address: Channel::address(&name),
                said: said(&name).or(Some(Shape::Any)),
            })
        })
    }

    pub fn sender(&self, specs: &Interfaces, name: &str) -> Option<&Node> {
        self.nodes.iter().rfind(|node| {
            specs
                .get(&node.id)
                .is_some_and(|spec| spec.tuned().any(|(_, send, own)| send && own == name))
        })
    }

    pub fn calls<'a>(&'a self, specs: &'a Interfaces) -> Vec<[&'a str; 2]> {
        let (mut senders, mut heard) = (HashMap::new(), vec![]);
        for node in &self.nodes {
            let spec = specs.get(&node.id);
            for (_, send, name) in spec.into_iter().flat_map(|spec| spec.tuned()) {
                if send {
                    senders.insert(name, &*node.id);
                } else {
                    heard.push((name, &*node.id));
                }
            }
        }
        let calls = heard.into_iter();
        let calls = calls.filter_map(|(name, id)| Some([*senders.get(&name)?, id]));
        calls.collect()
    }

    pub fn receivers<'a>(
        &'a self,
        specs: &'a Interfaces,
        name: &str,
    ) -> impl Iterator<Item = &'a Node> + use<'a> {
        let name = name.to_owned();
        self.nodes.iter().filter(move |node| {
            specs
                .get(&node.id)
                .is_some_and(|spec| spec.tuned().any(|(_, send, own)| !send && own == name))
        })
    }

    pub fn feed(&self, sender: &Node) -> Option<&Endpoint> {
        (sender.kind == TRANSMITTER).then_some(())?;
        let end = on_air(&sender.id);
        let mut wires = self.connections.iter();
        wires.find(|wire| wire.to == end).map(|wire| &wire.from)
    }

    pub(super) fn transmitter(&self, name: &str) -> Option<&Node> {
        self.nodes
            .iter()
            .rfind(|node| node.transmits().as_deref() == Some(name))
    }

    pub(super) fn sources<'a>(
        &'a self,
        specs: &'a Interfaces,
        node: &str,
    ) -> impl Iterator<Item = &'a Node> {
        let slots = specs.get(node).into_iter().flat_map(|spec| spec.tuned());
        let heard = slots.filter(|(_, send, _)| !send);
        heard.filter_map(|(_, _, name)| {
            let sender = self.sender(specs, &name);
            sender.or_else(|| {
                let mut nodes = self.nodes.iter();
                nodes.rfind(|node| {
                    !specs.contains_key(&node.id) && node.transmits().as_ref() == Some(&name)
                })
            })
        })
    }

    pub(super) fn listeners<'a>(
        &'a self,
        specs: &'a Interfaces,
        node: &'a str,
    ) -> impl Iterator<Item = &'a Node> {
        let slots = specs.get(node).into_iter().flat_map(|spec| spec.tuned());
        let sent = slots.filter(move |(_, send, name)| {
            *send && self.sender(specs, name).is_some_and(|own| own.id == node)
        });
        sent.flat_map(|(_, _, name)| self.receivers(specs, &name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn feeding_follows_only_channels_that_are_heard_and_surely_sent() {
        let node = |id: &str, key: &str| {
            let kind = if key == "transmits" {
                TRANSMITTER
            } else {
                "own"
            };
            let mut node = Node::new(id, kind);
            node.config.insert(key.into(), "channel:Wall".into());
            node
        };
        let sender = node("sender", "out");
        let transmitter = node("sender", "transmits");
        for (sender, works, hidden, found) in [
            (&sender, true, None, true),
            (&sender, true, Some("listener"), false),
            (&sender, true, Some("sender"), false),
            (&sender, false, None, false),
            (&transmitter, false, None, true),
        ] {
            let listener = node("listener", "inbox");
            let nodes = vec![listener, sender.clone()];
            let known = nodes.iter().filter(|node| works || node.id != "sender");
            let specs = known.map(|node| {
                let key = node.config.keys().next().unwrap();
                let spec = Interface {
                    channels: [(key.clone(), node.id == "sender")].into(),
                    config: node
                        .config
                        .iter()
                        .map(|(key, value)| (key.clone(), value.clone()))
                        .collect(),
                    unused: hidden
                        .filter(|id| *id == node.id)
                        .map(|_| key.clone())
                        .into_iter()
                        .collect(),
                    ..Interface::default()
                };
                (node.id.clone(), Arc::new(spec))
            });
            let specs = specs.collect::<Interfaces>();
            let graph = Graph {
                nodes,
                ..Graph::default()
            };
            let fed = graph.feeding(&specs, ["listener"]).unwrap();
            assert_eq!(
                fed.contains("sender"),
                found,
                "{} {works} {hidden:?}",
                sender.kind
            );
        }
    }
}
