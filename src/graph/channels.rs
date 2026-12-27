use indexmap::IndexSet;
use serde_json::Value;

use super::{Endpoint, Graph, Node, Settings};
use crate::Interface;

pub const TRANSMITS: &str = "transmits";
pub const RECEIVES: &str = "receives";
const ON_AIR: &str = "value";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Channel {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub category: String,
}

impl Channel {
    pub fn tell(&self, settings: &mut Settings) {
        for (key, text) in [
            ("description", &self.description),
            ("icon", &self.icon),
            ("category", &self.category),
        ] {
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
    pub fn wave(&self) -> Option<&'static str> {
        let mut waves = [TRANSMITS, RECEIVES].into_iter();
        waves.find(|wave| self.config.contains_key(*wave))
    }
}

impl Node {
    pub fn transmits(&self) -> Option<&str> {
        self.config.get(TRANSMITS)?.as_str()
    }

    pub fn receives(&self) -> Option<&str> {
        self.config.get(RECEIVES)?.as_str()
    }

    pub fn channel(&self) -> Option<&str> {
        self.transmits().or_else(|| self.receives())
    }

    pub fn retune(&mut self, tune: impl Fn(&str) -> Option<String>) {
        for wave in [TRANSMITS, RECEIVES] {
            if let Some(channel) = self.config.get_mut(wave) {
                *channel = channel.as_str().and_then(&tune).into();
            }
        }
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
    pub fn channels(&self) -> impl Iterator<Item = Channel> {
        let names: IndexSet<_> = self.nodes.iter().filter_map(Node::transmits).collect();
        names.into_iter().filter_map(|name| self.channel(name))
    }

    pub fn channel(&self, name: &str) -> Option<Channel> {
        Some(self.sender(name)?.broadcast(name))
    }

    pub fn sender(&self, channel: &str) -> Option<&Node> {
        let mut nodes = self.nodes.iter();
        nodes.rfind(|node| node.transmits() == Some(channel))
    }

    pub fn receivers<'a>(&'a self, channel: &'a str) -> impl Iterator<Item = &'a Node> {
        let nodes = self.nodes.iter();
        nodes.filter(move |node| node.receives() == Some(channel))
    }

    pub fn feed(&self, channel: &str) -> Option<&Endpoint> {
        let end = on_air(&self.sender(channel)?.id);
        let mut wires = self.connections.iter();
        wires.find(|wire| wire.to == end).map(|wire| &wire.from)
    }

    pub(super) fn listeners<'a>(&'a self, node: &'a str) -> impl Iterator<Item = &'a Node> {
        let own = self.nodes.iter().filter(move |own| own.id == node);
        let sent = own.filter_map(|own| Some((own, own.transmits()?)));
        let sent = sent.filter(|(own, name)| self.sender(name) == Some(own));
        sent.flat_map(|(_, name)| self.receivers(name))
    }
}
