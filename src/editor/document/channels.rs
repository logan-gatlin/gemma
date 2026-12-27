use std::collections::{HashMap, HashSet};

use gemma::{Channel, Connection, Endpoint, Graph, Node, RECEIVES, TRANSMITS, on_air};

use super::{
    Document, GROUP_GONE, NODE_GONE, Refusal, fresh_id,
    groups::{free_name, new_port, port, tidy},
};
use crate::editor::{Pos, stash::Note};

const CHANNEL_GONE: &str = "That channel is gone.";
const PLAIN: [&str; 4] = ["Value", "Result", "Output", ""];

pub enum Radio {
    New(String),
    Tune(String, String),
    Tell(String, Box<Channel>),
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

fn named(graph: &Graph, name: &str) -> String {
    let taken: Vec<_> = graph.nodes.iter().filter_map(Node::channel).collect();
    let name = tidy(name);
    free_name(if name.is_empty() { "Channel" } else { &name }, &taken)
}

pub fn channel_name(graph: &Graph, old: &str, wish: &str) -> Result<String, String> {
    let name = tidy(wish);
    if name.is_empty() {
        return Err("A channel needs a name.".into());
    }
    if name != old && graph.channel(&name).is_some() {
        return Err(format!("There is already a channel {name}."));
    }
    Ok(name)
}

fn tune(graph: &mut Graph, id: &str, key: &str, channel: &str) -> Result<(), String> {
    for node in &mut graph.nodes {
        if key == TRANSMITS && node.transmits().as_deref() == Some(channel) {
            node.retune(|_| None);
        }
    }
    let mut nodes = graph.nodes.iter_mut();
    let node = nodes.find(|node| node.id == id).ok_or(NODE_GONE)?;
    node.config
        .insert(key.to_owned(), Channel::address(channel).into());
    Ok(())
}

pub(super) fn part_channels(graph: &mut Graph, new: &HashSet<&String>) {
    let sent = |new: &dyn Fn(&&Node) -> bool| -> HashSet<_> {
        let nodes = graph.nodes.iter().filter(new);
        nodes
            .filter_map(|node| node.transmits().map(|name| name.into_owned()))
            .collect()
    };
    let come = sent(&|node| new.contains(&node.id));
    let here = sent(&|node| !new.contains(&node.id));
    for name in come.intersection(&here) {
        let fresh = named(graph, name);
        for node in &mut graph.nodes {
            if new.contains(&node.id) {
                node.retune(|own| Some(if own == name { &fresh } else { own }.to_owned()));
            }
        }
    }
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

    pub fn new_channel(&mut self, card: &str) -> Result<String, Refusal> {
        if !self.transmits(card) {
            return Err("Only a transmitter can open a channel.".into());
        }
        let mut graph = self.graph.clone();
        let end = on_air(card);
        let mut wires = graph.connections.iter();
        let fed = wires.find(|wire| wire.to == end);
        let name = fed.map(|wire| self.called_after(&wire.from));
        let name = named(&graph, &name.unwrap_or_default());
        tune(&mut graph, card, TRANSMITS, &name)?;
        self.commit(graph)?;
        Ok(name)
    }

    pub fn tune(&mut self, card: &str, channel: &str) -> Result<(), Refusal> {
        let wave = self.wave(card)?;
        let before = self.graph.sender(channel);
        if before.is_none() && !self.live.broadcasts.contains_key(channel) {
            return Err(CHANNEL_GONE.into());
        }
        let before = before.filter(|before| wave == TRANSMITS && before.id != card);
        let lost = before.map(|before| Note {
            cards: vec![before.id.clone()],
            ..format!("{channel} has a new transmitter. The old one is off the air.").into()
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

    pub fn tell_channel(&mut self, old: &str, channel: Channel) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        let name = channel_name(&graph, old, &channel.name)?;
        let told = Channel {
            description: channel.description.trim().to_owned(),
            category: tidy(&channel.category),
            ..channel
        };
        let mut nodes = graph.nodes.iter_mut();
        let sender = nodes.rfind(|node| node.transmits().as_deref() == Some(old));
        told.tell(&mut sender.ok_or(CHANNEL_GONE)?.config);
        for node in &mut graph.nodes {
            node.retune(|channel| Some(if channel == old { &name } else { channel }.to_owned()));
        }
        self.commit(graph)
    }

    pub fn transmits(&self, card: &str) -> bool {
        self.wave(card) == Ok(TRANSMITS)
    }

    pub fn drop_channel(&mut self, id: &str) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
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
            let id = fresh_id(graph, kind, &mut next);
            graph.nodes.push(Node::new(&id, kind));
            if let Some(home) = &home {
                let mut groups = graph.groups.iter_mut();
                let group = groups.find(|group| group.id == *home);
                group.expect("a known canvas").members.push(id.clone());
            }
            added.push((id.clone(), at));
            id
        };
        let mut channels = graph.channels();
        let sent = channels.find(|channel| graph.feed(&channel.name) == Some(&from));
        drop(channels);
        let channel = match sent.map(|channel| channel.name) {
            Some(channel) => channel,
            None => {
                let (kind, at) = &air.sender;
                let sender = add(&mut graph, kind, *at);
                let channel = named(&graph, &self.called_after(&from));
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
    use crate::editor::document::excerpt;

    #[tokio::test]
    async fn a_channel_lives_as_long_as_a_card_sends_on_it_and_a_receiver_waits_for_the_next() {
        let mut doc = Document::demo().await.unwrap();
        for (kind, node) in [
            (
                "transmitter",
                "settings: { transmits: setting(address('channel:', {save: true})) }, inputs: { value: union(any(), array(any())) }",
            ),
            (
                "receiver",
                "settings: { receives: setting(address('channel:')) }, outputs: { value: any() }",
            ),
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
        assert!(doc.new_channel(&receiver).is_err());
        let channel = doc.new_channel(&other).unwrap();
        doc.tune(&sender, &channel).unwrap();
        doc.tune(&receiver, &channel).unwrap();
        let told = Channel {
            name: channel.clone(),
            description: "remember".into(),
            ..Channel::default()
        };
        doc.tell_channel(&channel, told.clone()).unwrap();
        let clip = excerpt(&doc.graph, std::slice::from_ref(&sender), false).0;
        doc.connect(on_air(&receiver), on_air(&taker)).unwrap();
        let known = doc.graph.clone();
        doc.delete(&HashSet::from([sender.clone()])).unwrap();
        assert_eq!(doc.graph.channel(&channel), None);
        assert_eq!(doc.graph.receivers(&channel).count(), 1);
        doc.paste(clip, None, vec![]).unwrap();
        assert_eq!(doc.graph.channel(&channel), Some(told));
        doc.commit(known).unwrap();
        doc.wire_channel(&channel).unwrap();
        assert!(doc.graph.place(&sender).is_none());
        assert_eq!(doc.graph.channels().count(), 0);
        doc.delete(&HashSet::from([taker])).unwrap();
        let channel = doc.new_channel(&other).unwrap();
        doc.drop_channel(&channel).unwrap();
        let left = doc.graph.nodes.iter().find(|node| node.id == other);
        assert_eq!(left.unwrap().channel(), None);
    }
}
