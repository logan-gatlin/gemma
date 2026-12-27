use std::collections::{HashMap, HashSet};

use gemma::{
    Broadcasts, Channel, Connection, Endpoint, Graph, Interfaces, Node, RECEIVER, TRANSMITTER,
    on_air,
};

use super::{
    Document, GROUP_GONE, NODE_GONE, Refusal, Target, fresh_id,
    groups::{free_name, new_port, port, tidy},
};
use crate::editor::{Pos, stash::Note};

const CHANNEL_GONE: &str = "That channel is gone.";
const PLAIN: [&str; 4] = ["Value", "Result", "Output", ""];

pub enum Radio {
    New(Target),
    Tune(Target, String),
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

fn named(specs: &Interfaces, heard: &Broadcasts, name: &str) -> String {
    let tuned = specs.values().flat_map(|spec| spec.tuned());
    let taken: Vec<_> = tuned
        .map(|(_, _, name)| name)
        .chain(heard.keys().map(|name| name.into()))
        .collect();
    let name = tidy(name);
    free_name(if name.is_empty() { "Channel" } else { &name }, &taken)
}

pub fn channel_name(
    graph: &Graph,
    specs: &Interfaces,
    heard: &Broadcasts,
    old: &str,
    wish: &str,
) -> Result<String, String> {
    let name = tidy(wish);
    if name.is_empty() {
        return Err("A channel needs a name.".into());
    }
    let sender = graph.sender(specs, old).map(|node| &node.id);
    let written = heard.get(&name).is_some_and(|(by, _)| Some(by) != sender);
    if name != old && (written || graph.sender(specs, &name).is_some()) {
        return Err(format!("There is already a channel {name}."));
    }
    Ok(name)
}

fn retune(node: &mut Node, specs: &Interfaces, old: &str, new: &str, send_only: bool) {
    if let Some(spec) = specs.get(&node.id) {
        for (key, send, name) in spec.addressed() {
            if name == old && (send || !send_only) {
                node.config.insert(key.to_owned(), new.into());
            }
        }
    }
}

impl Document {
    pub(super) fn part_channels(
        &mut self,
        graph: &mut Graph,
        new: &HashSet<&String>,
    ) -> Result<(), String> {
        if !self
            .live
            .interfaces()
            .values()
            .any(|spec| spec.tuned().any(|(_, send, _)| send))
        {
            return Ok(());
        }
        let next = self.live.prepare(graph).map_err(|e| e.to_string())?;
        let specs = next.interfaces();
        let mut taken: Vec<_> = self.live.broadcasts.keys().cloned().collect();
        let mut here = HashSet::new();
        let mut come = HashSet::new();
        for (id, spec) in specs {
            for (_, send, name) in spec.tuned() {
                if send {
                    let sent = if new.contains(id) {
                        &mut come
                    } else {
                        &mut here
                    };
                    sent.insert(name.clone());
                }
                taken.push(name.into_owned());
            }
        }
        for name in come.intersection(&here) {
            let fresh = free_name(name, &taken);
            let address = Channel::address(&fresh);
            for node in graph.nodes.iter_mut().filter(|node| new.contains(&node.id)) {
                retune(node, specs, name, &address, false);
            }
            taken.push(fresh);
        }
        Ok(())
    }

    fn sends(&self, target: &Target) -> Result<bool, String> {
        let spec = self.live.interfaces().get(&target.node).ok_or(NODE_GONE)?;
        spec.channels
            .get(&target.key)
            .copied()
            .ok_or_else(|| "That setting has no channel.".into())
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

    pub fn new_channel(&mut self, target: &Target) -> Result<String, Refusal> {
        if !self.sends(target)? {
            return Err("Only a transmitter can open a channel.".into());
        }
        let mut graph = self.graph.clone();
        let node = graph
            .nodes
            .iter_mut()
            .find(|node| node.id == target.node)
            .ok_or(NODE_GONE)?;
        let name = (node.kind == TRANSMITTER)
            .then(|| on_air(&node.id))
            .and_then(|end| graph.connections.iter().find(|wire| wire.to == end))
            .map(|wire| self.called_after(&wire.from))
            .unwrap_or_default();
        let name = named(self.live.interfaces(), &self.live.broadcasts, &name);
        node.config
            .insert(target.key.clone(), Channel::address(&name).into());
        self.commit(graph)?;
        Ok(name)
    }

    pub fn tune(&mut self, target: &Target, channel: &str) -> Result<(), Refusal> {
        let send = self.sends(target)?;
        let specs = self.live.interfaces();
        let before = self.graph.sender(specs, channel);
        if before.is_none() && !self.live.broadcasts.contains_key(channel) {
            return Err(CHANNEL_GONE.into());
        }
        let before = before.filter(|before| send && before.id != target.node);
        let lost = before.map(|before| Note {
            cards: vec![before.id.clone()],
            ..format!("{channel} has a new transmitter. The old one is off the air.").into()
        });
        let mut graph = self.graph.clone();
        for node in &mut graph.nodes {
            if node.id == target.node {
                node.config
                    .insert(target.key.clone(), Channel::address(channel).into());
            } else if send {
                retune(node, specs, channel, "", true);
            }
        }
        let wires = graph.connections.iter();
        let wires =
            wires.filter(|wire| wire.from.node == target.node || wire.to.node == target.node);
        let ends: Vec<_> = wires.map(|wire| wire.to.clone()).collect();
        self.commit_wires(graph, &ends)?;
        self.note = lost;
        Ok(())
    }

    pub fn tell_channel(&mut self, old: &str, channel: Channel) -> Result<(), Refusal> {
        let specs = self.live.interfaces();
        let name = channel_name(
            &self.graph,
            specs,
            &self.live.broadcasts,
            old,
            &channel.name,
        )?;
        let sender = self.graph.sender(specs, old).ok_or(CHANNEL_GONE)?;
        let mut graph = self.graph.clone();
        let address = Channel::address(&name);
        for node in &mut graph.nodes {
            if node.id == sender.id {
                channel.tell(&mut node.config, &specs[&node.id]);
            }
            if old != name {
                retune(node, specs, old, &address, false);
            }
        }
        self.commit(graph)
    }

    pub fn drop_channel(&mut self, id: &str) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        for node in &mut graph.nodes {
            retune(node, self.live.interfaces(), id, "", false);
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
        let mut radio = |kind: &str| {
            let spec = self
                .live
                .resolve(kind, &gemma::Values::new())
                .map_err(|e| e.to_string())?;
            spec.wave()
                .map(|(key, _)| key.to_owned())
                .ok_or(CHANNEL_GONE.to_owned())
        };
        let transmit = radio(&air.sender.0)?;
        let receive = radio(&air.receiver)?;
        let mut add = |graph: &mut Graph, kind: &str, at, key: &str, channel: &str| {
            let id = fresh_id(graph, kind, &mut next);
            let mut node = Node::new(&id, kind);
            node.config
                .insert(key.to_owned(), Channel::address(channel).into());
            graph.nodes.push(node);
            if let Some(home) = &home {
                let mut groups = graph.groups.iter_mut();
                let group = groups.find(|group| group.id == *home);
                group.expect("a known canvas").members.push(id.clone());
            }
            added.push((id.clone(), at));
            id
        };
        let mut channels = graph.channels(self.live.interfaces());
        let sent = channels.find(|channel| {
            let sender = graph.sender(self.live.interfaces(), &channel.name);
            sender.and_then(|sender| graph.feed(sender)) == Some(&from)
        });
        drop(channels);
        let channel = match sent.map(|channel| channel.name) {
            Some(channel) => channel,
            None => {
                let (kind, at) = &air.sender;
                let channel = named(
                    self.live.interfaces(),
                    &self.live.broadcasts,
                    &self.called_after(&from),
                );
                let sender = add(&mut graph, kind, *at, &transmit, &channel);
                graph
                    .connections
                    .push(Connection::new(from, on_air(&sender)));
                channel
            }
        };
        for (card, at) in &air.ends {
            let receiver = add(&mut graph, &air.receiver, *at, &receive, &channel);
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
            .sender(self.live.interfaces(), id)
            .ok_or("Nobody sends on this channel.")?;
        let from = self.graph.feed(sender);
        let from = from.ok_or("Its transmitter has no cable.")?;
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
            .receivers(self.live.interfaces(), id)
            .map(|node| {
                (node.kind == RECEIVER)
                    .then(|| node.id.clone())
                    .ok_or("Only radio cards can turn into cables.")
            })
            .collect::<Result<_, _>>()?;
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
    async fn tuning_a_receiver_leaves_the_same_cards_transmitter_alone() {
        let mut doc = Document::demo().await.unwrap();
        doc.live
            .register(
                "both",
                "export default { settings: {
            transmits: setting(address('channel:', {save: true}), 'channel:Out'),
            receives: setting(address('channel:'))
        } }",
            )
            .await
            .unwrap();
        let id = doc.add("both").unwrap();
        doc.live
            .broadcasts
            .insert("In".into(), ("other".into(), gemma::Shape::Number));
        doc.tune(&Target::new(&id, "receives"), "In").unwrap();
        let config = &doc.live.interfaces()[&id].config;
        assert_eq!(config["transmits"], "channel:Out");
        assert_eq!(config["receives"], "channel:In");
    }

    #[tokio::test]
    async fn a_channel_follows_its_declared_setting_through_a_rename() {
        let mut doc = Document::demo().await.unwrap();
        doc.live
            .register(
                "desk",
                "export default { settings: {
            bus: setting(address('channel:', {save: true})),
            monitor: setting(address('channel:')),
            transmits: setting(string(), 'channel:Channel')
        } }",
            )
            .await
            .unwrap();
        let id = doc.add("desk").unwrap();
        let target = Target::new(&id, "bus");
        let name = doc.new_channel(&target).unwrap();
        doc.tune(&Target::new(&id, "monitor"), &name).unwrap();
        doc.tell_channel(
            &name,
            Channel {
                name: "Air?".into(),
                ..Channel::default()
            },
        )
        .unwrap();
        let config = &doc.live.interfaces()[&id].config;
        assert_eq!(config["bus"], "channel:Air%3F");
        assert_eq!(config["monitor"], "channel:Air%3F");
        assert_eq!(config["transmits"], "channel:Channel");
    }

    #[tokio::test]
    async fn a_channel_lives_as_long_as_a_card_sends_on_it_and_a_receiver_waits_for_the_next() {
        let mut doc = Document::demo().await.unwrap();
        for (kind, node) in [
            (
                TRANSMITTER,
                "settings: { transmits: setting(address('channel:', {save: true})), description: setting(string()) }, inputs: { value: union(any(), array(any())) }",
            ),
            (
                RECEIVER,
                "settings: { receives: setting(address('channel:')) }, outputs: { value: any() }",
            ),
        ] {
            let node =
                format!("export default {{ name: '{kind}', {node}, execute: () => ({{}}) }};");
            doc.live.register(kind, &node).await.unwrap();
        }
        let color = doc.add("color").unwrap();
        let [sender, other] = [(); 2].map(|()| doc.add(TRANSMITTER).unwrap());
        let receiver = doc.add(RECEIVER).unwrap();
        let taker = doc.add("hold").unwrap();
        doc.connect(port(&color, "color"), on_air(&sender)).unwrap();
        let listen = Target::new(&receiver, "receives");
        let open = Target::new(&other, "transmits");
        assert!(doc.new_channel(&listen).is_err());
        let channel = doc.new_channel(&open).unwrap();
        doc.tune(&Target::new(&sender, "transmits"), &channel)
            .unwrap();
        doc.tune(&listen, &channel).unwrap();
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
        assert_eq!(doc.graph.channel(doc.live.interfaces(), &channel), None);
        assert_eq!(
            doc.graph.receivers(doc.live.interfaces(), &channel).count(),
            1
        );
        doc.paste(clip, None, vec![]).unwrap();
        assert_eq!(
            doc.graph.channel(doc.live.interfaces(), &channel),
            Some(told)
        );
        doc.commit(known).unwrap();
        doc.wire_channel(&channel).unwrap();
        assert!(doc.graph.place(&sender).is_none());
        assert_eq!(doc.graph.channels(doc.live.interfaces()).count(), 0);
        doc.delete(&HashSet::from([taker])).unwrap();
        let channel = doc.new_channel(&open).unwrap();
        doc.drop_channel(&channel).unwrap();
        let left = doc.graph.nodes.iter().find(|node| node.id == other);
        assert_eq!(left.unwrap().config["transmits"], "");
    }
}
