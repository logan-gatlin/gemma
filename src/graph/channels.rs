use indexmap::IndexSet;
use serde_json::Value;
use std::borrow::Cow;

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
        for (key, text) in [
            ("description", &self.description),
            ("icon", &self.icon),
            ("category", &self.category),
        ] {
            if !spec.config.contains_key(key) || spec.channels.contains_key(key) {
                continue;
            }
            if text.is_empty() {
                settings.shift_remove(key);
            } else {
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

    pub fn tuned(&self) -> impl Iterator<Item = (&str, bool, Cow<'_, str>)> {
        self.channels.iter().filter_map(|(key, &send)| {
            let address = self.config.get(key)?.as_str()?;
            Some((key.as_str(), send, Channel::from_address(address)?))
        })
    }
}

impl Node {
    pub fn transmits(&self) -> Option<Cow<'_, str>> {
        (self.kind == TRANSMITTER).then_some(())?;
        Channel::from_address(self.config.get("transmits")?.as_str()?)
    }

    pub(super) fn receives(&self) -> Option<Cow<'_, str>> {
        (self.kind == RECEIVER).then_some(())?;
        Channel::from_address(self.config.get("receives")?.as_str()?)
    }

    pub fn broadcast(&self, name: &str) -> Channel {
        let settings = &self.config;
        let word = |key: &str| {
            let word = settings.get(key).and_then(Value::as_str);
            word.unwrap_or_default().to_owned()
        };
        Channel {
            name: name.to_owned(),
            description: word("description"),
            icon: word("icon"),
            category: word("category"),
        }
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
        Some(self.sender(specs, name)?.broadcast(name))
    }

    pub fn sender(&self, specs: &Interfaces, name: &str) -> Option<&Node> {
        self.nodes.iter().rfind(|node| {
            specs
                .get(&node.id)
                .is_some_and(|spec| spec.tuned().any(|(_, send, own)| send && own == name))
        })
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

    pub fn feed(&self, channel: &str) -> Option<&Endpoint> {
        let end = on_air(&self.transmitter(channel)?.id);
        let mut wires = self.connections.iter();
        wires.find(|wire| wire.to == end).map(|wire| &wire.from)
    }

    pub(super) fn transmitter(&self, name: &str) -> Option<&Node> {
        self.nodes
            .iter()
            .rfind(|node| node.transmits().as_deref() == Some(name))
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
