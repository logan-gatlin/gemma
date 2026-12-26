use std::collections::{HashMap, HashSet};

use gemma::{Channel, Connection, Endpoint, Graph, RECEIVES, TRANSMITS, on_air};

use super::{
    Document, GROUP_GONE, NODE_GONE, Refusal,
    groups::{free_name, new_port, port, tidy},
    variants::setup,
};
use crate::editor::{Pos, stash::Note};

const CHANNEL_GONE: &str = "That channel is gone.";
const PLAIN: [&str; 4] = ["Value", "Result", "Output", ""];

pub enum Radio {
    New(Option<String>),
    Tune(String, String),
    Tell(Box<Channel>),
    Drop(String),
    Air(Box<Air>),
    Wire(String),
}

pub struct Air {
    pub wires: Vec<Connection>,
    pub sender: (String, Pos),
    pub receiver: String,
    pub ends: Vec<(String, Pos)>,
}

fn named(graph: &Graph, name: &str, besides: &str) -> String {
    let others = graph.channels.iter().filter(|other| other.id != besides);
    let taken: Vec<_> = others.map(|other| &other.name).collect();
    let name = tidy(name);
    free_name(if name.is_empty() { "Channel" } else { &name }, &taken)
}

pub fn channel_name(graph: &Graph, id: &str, wish: &str) -> Result<String, String> {
    let name = tidy(wish);
    if name.is_empty() {
        return Err("A channel needs a name.".into());
    }
    let mut others = graph.channels.iter().filter(|other| other.id != id);
    if others.any(|other| other.name == name) {
        return Err(format!("There is already a channel {name}."));
    }
    Ok(name)
}

fn tune(graph: &mut Graph, id: &str, key: &str, channel: &str) -> Result<(), String> {
    let mut nodes = graph.nodes.iter_mut();
    let node = nodes.find(|node| node.id == id).ok_or(NODE_GONE)?;
    node.config.insert(key.to_owned(), channel.into());
    for other in &mut graph.channels {
        if other.sender.as_deref() == Some(id) {
            other.sender = None;
        }
        if key == TRANSMITS && channel == other.id {
            other.sender = Some(id.to_owned());
        }
    }
    Ok(())
}

pub(super) fn bring_channels(
    graph: &mut Graph,
    clip: Vec<Channel>,
    ids: &HashMap<String, String>,
    mut fresh: impl FnMut() -> String,
) -> HashMap<String, String> {
    let mut there = HashMap::new();
    for mut channel in clip {
        let sender = channel.sender.take();
        let sender = sender.and_then(|sender| ids.get(&sender).cloned());
        let same = graph
            .channels
            .iter()
            .position(|known| known.name == channel.name);
        let old = channel.id.clone();
        let free = |at: &usize| sender.is_none() || graph.sender(&graph.channels[*at].id).is_none();
        if let Some(at) = same.filter(free) {
            let known = &mut graph.channels[at];
            known.sender = sender.or(known.sender.take());
            there.insert(old, known.id.clone());
            continue;
        }
        channel.id = fresh();
        channel.name = named(graph, &channel.name, "");
        channel.sender = sender;
        there.insert(old, channel.id.clone());
        graph.channels.push(channel);
    }
    there
}

impl Document {
    fn wave(&self, id: &str) -> Result<&'static str, String> {
        let spec = self.live.interfaces().get(id).ok_or(NODE_GONE)?;
        spec.wave()
            .ok_or_else(|| "That node has no channel.".into())
    }

    fn called_after(&self, from: &Endpoint) -> String {
        let routes = self.routes();
        let from = routes.source(from).unwrap_or(from);
        let spec = self.live.interfaces().get(&from.node);
        let name = spec.map_or(String::new(), |spec| spec.name(false, &from.port));
        match PLAIN.contains(&&*name) {
            true => self.title(&self.graph, &from.node),
            false => name,
        }
    }

    fn open_channel(&self, graph: &mut Graph, wish: &str) -> String {
        let id = format!("channel-{}", self.next_id);
        graph.channels.push(Channel {
            id: id.clone(),
            name: named(graph, wish, ""),
            ..Channel::default()
        });
        id
    }

    pub fn new_channel(&mut self, card: Option<&str>) -> Result<String, Refusal> {
        let mut graph = self.graph.clone();
        let wave = card.map(|card| self.wave(card)).transpose()?;
        let end = card.map(on_air);
        let mut wires = graph.connections.iter();
        let fed = wires.find(|wire| Some(&wire.to) == end.as_ref());
        let name = fed.map(|wire| self.called_after(&wire.from));
        let id = self.open_channel(&mut graph, &name.unwrap_or_default());
        if let Some((card, wave)) = card.zip(wave) {
            tune(&mut graph, card, wave, &id)?;
        }
        self.commit(graph)?;
        self.next_id += 1;
        Ok(id)
    }

    pub fn tune(&mut self, card: &str, channel: &str) -> Result<(), Refusal> {
        let wave = self.wave(card)?;
        let name = &self.graph.channel(channel).ok_or(CHANNEL_GONE)?.name;
        let before = self.graph.sender(channel);
        let before = before.filter(|before| wave == TRANSMITS && before.id != card);
        let lost = before.map(|before| Note {
            cards: vec![before.id.clone()],
            ..format!("{name} has a new transmitter. The old one is off the air.").into()
        });
        let mut graph = self.graph.clone();
        tune(&mut graph, card, wave, channel)?;
        let wires = graph.connections.iter();
        let wires = wires.filter(|wire| wire.from.node == card || wire.to.node == card);
        let ends: Vec<_> = wires.map(|wire| wire.to.clone()).collect();
        self.commit_wires(graph, &ends)?;
        self.note = lost;
        Ok(())
    }

    pub fn tell_channel(&mut self, channel: Channel) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        let name = channel_name(&graph, &channel.id, &channel.name)?;
        let mut channels = graph.channels.iter_mut();
        let known = channels.find(|known| known.id == channel.id);
        let known = known.ok_or(CHANNEL_GONE)?;
        *known = Channel {
            name,
            description: channel.description.trim().to_owned(),
            category: tidy(&channel.category),
            sender: known.sender.take(),
            ..channel
        };
        self.commit(graph)
    }

    pub fn transmits(&self, card: &str) -> bool {
        self.wave(card) == Ok(TRANSMITS)
    }

    pub fn drop_channel(&mut self, id: &str) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        graph.channels.retain(|channel| channel.id != id);
        for node in &mut graph.nodes {
            node.retune(|channel| (channel != id).then(|| channel.to_owned()));
        }
        self.commit(graph)
    }

    pub fn make_wireless(&mut self, air: Air) -> Result<Vec<(String, Pos)>, Refusal> {
        const CHANGED: &str = "That connection changed in the meantime.";
        let mut graph = self.graph.clone();
        let from = air.wires.first().ok_or(CHANGED)?.from.clone();
        let there = |wire: &Connection| wire.from == from && graph.connections.contains(wire);
        if !air.wires.iter().all(there) {
            return Err(CHANGED.into());
        }
        let home = self.routes().home(&from.node).map(str::to_owned);
        let mut next = self.next_id;
        let mut added = vec![];
        let mut add = |graph: &mut Graph, kind: &str, at| {
            let id = format!("{kind}-{next}");
            next += 1;
            graph.nodes.push(setup(&id, kind));
            if let Some(home) = &home {
                let mut groups = graph.groups.iter_mut();
                let group = groups.find(|group| group.id == *home);
                group.expect("a known canvas").members.push(id.clone());
            }
            added.push((id.clone(), at));
            id
        };
        let mut channels = graph.channels.iter();
        let sent = channels.find(|channel| graph.feed(&channel.id) == Some(&from));
        let channel = match sent.map(|channel| channel.id.clone()) {
            Some(channel) => channel,
            None => {
                let (kind, at) = &air.sender;
                let sender = add(&mut graph, kind, *at);
                let channel = self.open_channel(&mut graph, &self.called_after(&from));
                tune(&mut graph, &sender, TRANSMITS, &channel)?;
                graph
                    .connections
                    .push(Connection::new(from, on_air(&sender)));
                channel
            }
        };
        for (card, at) in &air.ends {
            let receiver = add(&mut graph, &air.receiver, *at);
            tune(&mut graph, &receiver, RECEIVES, &channel)?;
            for wire in &mut graph.connections {
                if wire.to.node == *card && air.wires.contains(wire) {
                    wire.from = on_air(&receiver);
                }
            }
        }
        self.commit(graph)?;
        self.next_id = next;
        Ok(added)
    }

    pub fn wire_channel(&mut self, id: &str) -> Result<(), Refusal> {
        let sender = self
            .graph
            .sender(id)
            .ok_or("Nobody sends on this channel.")?;
        let from = self.graph.feed(id).ok_or("Its transmitter has no cable.")?;
        let (routes, late) = (self.routes(), self.graph.late());
        let way = |node: &str| -> Vec<String> {
            let up = std::iter::successors(routes.home(node), |home| routes.home(home));
            let mut way: Vec<_> = up.map(str::to_owned).collect();
            way.reverse();
            way
        };
        let mut graph = self.graph.clone();
        let mut known = HashMap::from([(way(&from.node), from.clone())]);
        let receivers: Vec<_> = self
            .graph
            .receivers(id)
            .map(|node| node.id.clone())
            .collect();
        for receiver in &receivers {
            let leaves = |wire: &Connection| wire.from.node == *receiver;
            if !graph.connections.iter().any(leaves) {
                continue;
            }
            let here = lead(&mut graph, &mut known, &way(&from.node), &way(receiver))?;
            let late = [&sender.id, receiver].map(|id| late.contains(&on_air(id)));
            for wire in &mut graph.connections {
                if leaves(wire) {
                    wire.from.clone_from(&here);
                    wire.late |= late.contains(&true);
                }
            }
        }
        let gone: HashSet<_> = receivers.into_iter().chain([sender.id.clone()]).collect();
        graph.nodes.retain(|node| !gone.contains(&node.id));
        for group in &mut graph.groups {
            group.members.retain(|member| !gone.contains(member));
        }
        graph
            .connections
            .retain(|wire| !gone.contains(&wire.to.node));
        for channel in &mut graph.channels {
            channel.sender.take_if(|sender| gone.contains(sender));
        }
        self.commit(graph)
    }
}

fn lead(
    graph: &mut Graph,
    known: &mut HashMap<Vec<String>, Endpoint>,
    from: &[String],
    to: &[String],
) -> Result<Endpoint, String> {
    if let Some(here) = known.get(to) {
        return Ok(here.clone());
    }
    let inward = !from.starts_with(to);
    let (before, wall) = if inward {
        (&to[..to.len() - 1], &to[to.len() - 1])
    } else {
        (&from[..to.len() + 1], &from[to.len()])
    };
    let start = lead(graph, known, from, before)?;
    let group = graph.group(wall).ok_or(GROUP_GONE)?;
    let end = if inward {
        group.inlet()
    } else {
        group.outlet()
    };
    let end = new_port(graph, &end, Some(&start.port))?;
    let outside = port(wall, &end.port);
    let (into, here) = if inward {
        (outside, end)
    } else {
        (end, outside)
    };
    graph.connections.push(Connection::new(start, into));
    known.insert(to.to_vec(), here.clone());
    Ok(here)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_channel_goes_only_by_its_own_delete_and_leaves_no_card_tuned_to_it() {
        let mut doc = Document::demo().await.unwrap();
        for (kind, node) in [
            (
                "transmitter",
                "channel: 'transmits', inputs: { value: any() }",
            ),
            ("receiver", "channel: 'receives', outputs: { value: any() }"),
        ] {
            let node =
                format!("export default {{ name: '{kind}', {node}, execute: () => ({{}}) }};");
            doc.live.register(kind, &node).await.unwrap();
        }
        let color = doc.add("color").unwrap();
        let [sender, other] = [(); 2].map(|()| doc.add("transmitter").unwrap());
        let receiver = doc.add("receiver").unwrap();
        let taker = doc.add("hold").unwrap();
        doc.connect(port(&color, "color"), on_air(&sender)).unwrap();
        let channel = doc.new_channel(Some(&other)).unwrap();
        doc.tune(&sender, &channel).unwrap();
        doc.tune(&receiver, &channel).unwrap();
        doc.connect(on_air(&receiver), on_air(&taker)).unwrap();
        doc.wire_channel(&channel).unwrap();
        assert!(doc.graph.place(&sender).is_none());
        assert_eq!(doc.graph.channel(&channel).unwrap().sender, None);
        doc.delete(&HashSet::from([taker])).unwrap();
        doc.drop_channel(&channel).unwrap();
        let left = doc.graph.nodes.iter().find(|node| node.id == other);
        assert_eq!(left.unwrap().channel(), None);
    }
}
