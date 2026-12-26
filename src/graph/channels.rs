use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::{
    Endpoint, Graph, GraphError, Node,
    groups::{Feed, Place},
};
use crate::Interface;

pub const TRANSMITS: &str = "transmits";
pub const RECEIVES: &str = "receives";
const ON_AIR: &str = "value";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub category: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sender: Option<String>,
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
}

impl Graph {
    pub fn channel(&self, id: &str) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.id == id)
    }

    pub fn sender(&self, channel: &str) -> Option<&Node> {
        let sender = self.channel(channel)?.sender.as_ref()?;
        let mut nodes = self.nodes.iter();
        nodes.find(|node| node.id == *sender && node.transmits() == Some(channel))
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
        let sent = self.channels.iter();
        let sent = sent.filter(move |channel| channel.sender.as_deref() == Some(node));
        let sent = sent.filter(|channel| self.sender(&channel.id).is_some());
        sent.flat_map(|channel| self.receivers(&channel.id))
    }

    pub(super) fn heard(
        &self,
        places: &HashMap<String, Place<'_>>,
        arriving: &HashMap<&Endpoint, &Endpoint>,
        late: &HashSet<Endpoint>,
    ) -> Result<HashMap<Endpoint, Feed>, GraphError> {
        let mut sent = HashMap::with_capacity(self.channels.len());
        for channel in &self.channels {
            if channel.id.trim().is_empty() {
                return Err(GraphError::EmptyId);
            }
            let sender = channel.sender.as_ref().and_then(|id| places.get(id));
            let from = match sender {
                Some(Place::Node(node)) if node.transmits() == Some(&channel.id) => {
                    let end = on_air(&node.id);
                    Feed {
                        from: arriving.get(&end).copied().cloned(),
                        late: late.contains(&end),
                    }
                }
                _ => Feed::default(),
            };
            if sent.insert(channel.id.as_str(), from).is_some() {
                return Err(GraphError::DuplicateId(channel.id.clone()));
            }
        }
        let mut heard = HashMap::new();
        for node in &self.nodes {
            let Some(channel) = node.receives() else {
                continue;
            };
            let end = on_air(&node.id);
            if arriving.contains_key(&end) {
                return Err(GraphError::UnknownInput(end));
            }
            let mut feed = sent.get(channel).cloned().unwrap_or_default();
            feed.late |= late.contains(&end);
            heard.insert(end, feed);
        }
        Ok(heard)
    }
}
