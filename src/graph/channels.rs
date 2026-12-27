use indexmap::IndexSet;
use serde_json::Value;
use std::{borrow::Cow, collections::HashMap};

use super::{Endpoint, Graph, Node, Settings};
use crate::{Interface, Interfaces};

pub const TRANSMITTER: &str = "@gemma/signals#transmitter";
pub const RECEIVER: &str = "@gemma/signals#receiver";
const ON_AIR: &str = "value";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Channel {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub category: String,
}

impl Channel {
    pub fn address(name: &str) -> String {
        super::address::of("channel:", name)
    }

    pub fn from_address(address: &str) -> Option<Cow<'_, str>> {
        let name = address.strip_prefix("channel:")?;
        (!name.is_empty()).then(|| super::address::unescape(name))
    }

    pub fn tell(&self, settings: &mut Settings, spec: &Interface) {
        let before = spec.broadcast(&self.name);
        for (key, old, text) in [
            ("description", before.description, &self.description),
            ("icon", before.icon, &self.icon),
            ("category", before.category, &self.category),
        ] {
            if spec.describes(key) && old != *text {
                settings.insert(key.to_owned(), text.as_str().into());
            }
        }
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

    pub fn describes(&self, key: &str) -> bool {
        self.texts.iter().any(|text| text == key) && !self.unused.contains(key)
    }

    pub fn broadcast(&self, name: &str) -> Channel {
        let word = |key: &str| {
            let word = self.config.get(key).filter(|_| self.describes(key));
            word.and_then(Value::as_str).unwrap_or_default().to_owned()
        };
        Channel {
            name: name.to_owned(),
            description: word("description"),
            icon: word("icon"),
            category: word("category"),
        }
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
        let names: IndexSet<_> = specs
            .values()
            .flat_map(|spec| spec.tuned())
            .filter_map(|(_, send, name)| send.then_some(name))
            .collect();
        names
            .into_iter()
            .filter_map(|name| self.channel(specs, &name))
    }

    pub fn channel(&self, specs: &Interfaces, name: &str) -> Option<Channel> {
        Some(specs[&self.sender(specs, name)?.id].broadcast(name))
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
