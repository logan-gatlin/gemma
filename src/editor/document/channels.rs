use std::collections::{HashMap, HashSet};

use gemma::{Broadcasts, Channel, Connection, Endpoint, Graph, Interfaces, Node, RECEIVER, on_air};

use super::{
    Document, GROUP_GONE, NODE_GONE, Refusal, Target, fresh_id,
    groups::{free_name, new_port, port, tidy},
};
use crate::editor::{Pos, stash::Note};

const CHANNEL_GONE: &str = "That channel is gone.";
const PLAIN: [&str; 4] = ["Value", "Result", "Output", ""];

pub enum Radio {
    New(Option<Target>),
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

fn named(graph: &Graph, specs: &Interfaces, heard: &Broadcasts, name: &str) -> String {
    let tuned = specs.values().flat_map(|spec| spec.tuned());
    let taken: Vec<_> = tuned
        .map(|(_, _, name)| name)
        .chain(heard.keys().map(|name| name.into()))
        .chain(graph.channels.iter().map(|channel| (&channel.name).into()))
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
    if wish == old || name == old {
        return Ok(old.to_owned());
    }
    if name.is_empty() {
        return Err("A channel needs a name.".into());
    }
    let coded = heard.get(old).is_some_and(|(by, _)| {
        let mut own = specs.get(by).into_iter().flat_map(|spec| spec.addressed());
        !own.any(|(_, send, name)| send && name == old)
    });
    if coded {
        return Err(format!("The code of a node sends on {old}."));
    }
    let sender = graph.sender(specs, old).map(|node| &node.id);
    let written = heard.get(&name).is_some_and(|(by, _)| Some(by) != sender);
    if written || graph.channel(specs, &name).is_some() {
        return Err(format!("There is already a channel {name}."));
    }
    Ok(name)
}

fn retune(
    node: gemma::ProjectNode<'_>,
    live: &gemma::LiveGraph,
    specs: &Interfaces,
    old: &str,
    new: &str,
    send_only: bool,
) {
    let spec = specs.get(node.id);
    let kind = live.metadata(node.kind);
    let mut replace = |key: &str| {
        let argument =
            node.args.contains_key(key) || kind.is_some_and(|k| k.args.contains_key(key));
        let map = if argument {
            &mut *node.args
        } else {
            &mut *node.config
        };
        map.insert(key.to_owned(), new.into());
    };
    if let Some(resources) = node.resources {
        resources.channels.retain(|key, (send, name)| {
            if name != old || send_only && !*send {
                return true;
            }
            replace(key);
            let Some(next) = Channel::from_address(new) else {
                return false;
            };
            *name = next.into_owned();
            true
        });
        return;
    }
    let Some(spec) = spec else { return };
    for (key, send, name) in spec.addressed() {
        if name == old && (send || !send_only) {
            replace(key);
        }
    }
    if !send_only {
        let dormant = node
            .args
            .iter_mut()
            .filter(|(key, _)| kind.is_some_and(|k| !k.args.contains_key(*key)));
        let stray = node
            .config
            .iter_mut()
            .filter(|(key, _)| spec.stray.contains(*key));
        for (key, value) in dormant.chain(stray) {
            let name = value.as_str().and_then(Channel::from_address);
            if name.is_some_and(|name| name == old) && !spec.channels.contains_key(key) {
                *value = new.into();
            }
        }
    }
}

impl Document {
    pub(super) fn join_channels(
        &mut self,
        graph: &mut Graph,
        new: &HashSet<&str>,
        brought: impl IntoIterator<Item = Channel>,
        ours: bool,
    ) -> Result<(), String> {
        let next = self.live.prepare(graph).map_err(|e| e.to_string())?;
        let specs = next.interfaces();
        let live = self.live.broadcasts.iter();
        let live =
            live.filter(|(_, (by, _))| !new.contains(by.as_str()) && graph.place(by).is_some());
        let mut here: HashSet<_> = live.map(|(name, _)| name.clone()).collect();
        let (mut heard, mut sent, mut tuned) = (HashSet::new(), HashSet::new(), HashSet::new());
        for entry in graph.project() {
            let mut record = |send: bool, name: String| {
                let names = match (new.contains(entry.id), send) {
                    (true, true) => &mut sent,
                    (true, false) => &mut tuned,
                    (false, true) => &mut here,
                    (false, false) => &mut heard,
                };
                names.insert(name);
            };
            if let Some(resources) = entry.resources {
                for (send, name) in resources.channels.values() {
                    record(*send, name.clone());
                }
            } else if let Some(spec) = specs.get(entry.id) {
                for (_, send, name) in spec.tuned() {
                    record(send, name.into_owned());
                }
            }
        }
        let before = self.live.interfaces().values();
        let before = before.flat_map(|spec| spec.tuned());
        let before: HashSet<_> = before
            .filter(|(_, send, _)| *send)
            .map(|(.., name)| name.into_owned())
            .collect();
        let known = graph.channels.iter().map(|channel| &channel.name);
        let taken = known.chain(&here).chain(&heard).chain(&sent).chain(&tuned);
        let mut taken: Vec<_> = taken.cloned().collect();
        taken.extend(self.live.broadcasts.keys().cloned());
        let mut brought: HashMap<_, _> = brought
            .into_iter()
            .map(|channel| (channel.name.clone(), channel))
            .collect();
        for name in sent {
            let own = brought.remove(&name);
            let own = own.unwrap_or_else(|| Channel::called(&name));
            let kept = graph.stored(&name);
            let idle = !heard.contains(&name) && kept.is_none_or(|kept| *kept == own);
            let free = ours || before.contains(&name) || idle;
            if !here.contains(&name) && free {
                if kept.is_none() {
                    graph.channels.push(own);
                }
                continue;
            }
            let fresh = free_name(&name, &taken);
            let address = Channel::address(&fresh);
            graph.update_project(|node| {
                if new.contains(node.id) {
                    retune(node, &self.live, specs, &name, &address, false);
                }
            });
            taken.push(fresh.clone());
            graph.channels.push(Channel { name: fresh, ..own });
        }
        let known: HashSet<_> = graph.channels.iter().map(|it| it.name.clone()).collect();
        let come = tuned.iter().filter(|name| !known.contains(*name));
        graph
            .channels
            .extend(come.filter_map(|name| brought.remove(name)));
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

    pub fn new_channel(&mut self, target: Option<&Target>) -> Result<String, Refusal> {
        let mut graph = self.graph.clone();
        let fed = target.and_then(|target| {
            let node = graph.nodes.iter().find(|node| node.id == target.node)?;
            graph.feed(node).map(|from| self.called_after(from))
        });
        let (specs, heard) = (self.live.interfaces(), &self.live.broadcasts);
        let name = named(&graph, specs, heard, &fed.unwrap_or_default());
        graph.channels.push(Channel::called(&name));
        if let Some(target) = target {
            self.sends(target)?;
            let mut nodes = graph.nodes.iter_mut();
            let node = nodes.find(|node| node.id == target.node).ok_or(NODE_GONE)?;
            let address = Channel::address(&name).into();
            let argument = self
                .live
                .metadata(&node.kind)
                .is_some_and(|m| m.args.contains_key(&target.key));
            super::overrides(node, argument).insert(target.key.clone(), address);
        }
        self.commit(graph)?;
        Ok(name)
    }

    pub fn tune(&mut self, target: &Target, channel: &str) -> Result<(), Refusal> {
        let send = self.sends(target)?;
        let specs = self.live.interfaces();
        let before = self.graph.sender(specs, channel);
        let known = before.is_some() || self.graph.stored(channel).is_some();
        if !known && !self.live.broadcasts.contains_key(channel) {
            return Err(CHANNEL_GONE.into());
        }
        let before = before.filter(|before| send && before.id != target.node);
        let lost = before.map(|before| Note {
            cards: vec![before.id.clone()],
            ..format!("{channel} has a new transmitter. The old one is off the air.").into()
        });
        let mut graph = self.graph.clone();
        graph.update_project(|node| {
            if node.id == target.node {
                let argument = self
                    .live
                    .metadata(node.kind)
                    .is_some_and(|m| m.args.contains_key(&target.key));
                let map = if argument { node.args } else { node.config };
                map.insert(target.key.clone(), Channel::address(channel).into());
            } else if send && node.resources.is_none() {
                retune(node, &self.live, specs, channel, "", true);
            }
        });
        self.commit_wires(graph, &[])?;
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
        if self.graph.channel(specs, old).is_none() && !self.live.broadcasts.contains_key(old) {
            return Err(CHANNEL_GONE.into());
        }
        let mut graph = self.graph.clone();
        if old != name {
            let address = Channel::address(&name);
            graph.update_project(|node| retune(node, &self.live, specs, old, &address, false));
        }
        graph.channels.retain(|channel| channel.name != old);
        graph.channels.push(Channel { name, ..channel });
        self.commit(graph)
    }

    pub fn drop_channel(&mut self, id: &str) -> Result<(), Refusal> {
        let mut graph = self.graph.clone();
        graph
            .update_project(|node| retune(node, &self.live, self.live.interfaces(), id, "", false));
        graph.channels.retain(|channel| channel.name != id);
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
            let argument = self
                .live
                .metadata(kind)
                .is_some_and(|m| m.args.contains_key(key));
            super::overrides(&mut node, argument)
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
                    &graph,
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
    use crate::fixture::Fixture;
    use gemma::{Freight, TRANSMITTER};

    fn cut(doc: &Document, card: &String) -> Graph {
        let cards = std::slice::from_ref(card);
        excerpt(&doc.graph, doc.live.interfaces(), cards, false).0
    }

    #[tokio::test]
    async fn a_pasted_channel_keeps_its_own_words_and_a_plain_string_brings_none() {
        const SENDER: &str = "export default class {
            static test = 'args out:save(channel:); fields note:string; in note';
            constructor(out = '') { this.out = out; }
            note = '';
        }";
        let mut desks = vec![];
        for word in ["theirs", "ours"] {
            let mut doc = Document::demo().await.unwrap();
            doc.live.fixture("sender", SENDER).unwrap();
            let id = doc.add("sender").unwrap();
            let beat = Channel::address("Beat");
            doc.set(&id, [("out".into(), beat.into())].into()).unwrap();
            let told = Channel {
                description: word.into(),
                ..Channel::called("Beat")
            };
            doc.tell_channel("Beat", told).unwrap();
            desks.push((doc, id));
        }
        let [(mut here, own), (mut there, id)] = desks.try_into().ok().unwrap();
        here.bring(cut(&there, &id), None).unwrap();
        let words = |doc: &Document| -> Vec<_> {
            let channels = doc.graph.channels.iter();
            let words = channels.map(|told| (told.name.clone(), told.description.clone()));
            words.collect()
        };
        let pair = |name: &str, word: &str| (name.to_owned(), word.to_owned());
        assert_eq!(
            words(&here),
            [pair("Beat", "theirs"), pair("Beat 2", "ours")]
        );
        assert_eq!(cut(&here, &own).channels.len(), 1);

        let plain = [
            ("out".into(), "".into()),
            ("note".into(), "channel:Beat".into()),
        ];
        there.set(&id, plain.into()).unwrap();
        assert_eq!(there.graph.channels.len(), 1);
        assert!(cut(&there, &id).channels.is_empty());
    }

    async fn radio(names: &[(&str, bool)], words: &str) -> Document {
        let mut doc = Document::demo().await.unwrap();
        for (kind, mode) in [("sender", "save"), ("listener", "address")] {
            let node = format!(
                "export default class {{
                    static test = 'args on:{mode}(channel:)';
                    constructor(on = '') {{ this.on = on; }}
                }}"
            );
            doc.live.fixture(kind, &node).unwrap();
        }
        for (name, sends) in names {
            let id = doc.add(if *sends { "sender" } else { "listener" }).unwrap();
            let to = Channel::address(name);
            doc.set(&id, [("on".into(), to.into())].into()).unwrap();
        }
        doc.graph.channels = vec![Channel {
            description: words.into(),
            ..Channel::called("Beat")
        }]
        .into();
        doc
    }

    fn tuning(doc: &Document) -> Vec<String> {
        let nodes = doc.graph.nodes.iter();
        let tuned = nodes.filter_map(|node| Some(node.args.get("on")?.as_str()?.to_owned()));
        tuned.collect()
    }

    #[tokio::test]
    async fn what_listens_joins_a_channel_and_what_sends_brings_its_own() {
        const BEAT: &str = "channel:Beat";
        const OWN: &str = "channel:Beat 2";
        let (sends, listens) = (("Beat", true), ("Beat", false));
        for (here, come, ours, tuned) in [
            (vec![sends], vec![listens], false, vec![BEAT, BEAT]),
            (vec![sends], vec![listens], true, vec![BEAT, BEAT]),
            (
                vec![listens],
                vec![sends, listens],
                false,
                vec![BEAT, OWN, OWN],
            ),
            (vec![listens], vec![sends], true, vec![BEAT, BEAT]),
            (
                vec![sends],
                vec![sends, listens],
                true,
                vec![BEAT, OWN, OWN],
            ),
            (vec![], vec![sends], false, vec![OWN]),
            (vec![], vec![sends], true, vec![BEAT]),
        ] {
            let mut doc = radio(&here, "ours").await;
            let other = radio(&come, "theirs").await;
            let nodes = other.graph.nodes.iter().map(|node| node.id.clone());
            let cards: Vec<_> = nodes.skip(3).collect();
            let clip = excerpt(&other.graph, other.live.interfaces(), &cards, false).0;
            match ours {
                true => doc.paste(clip, None, vec![]).unwrap(),
                false => doc.bring(clip, None).unwrap(),
            };
            assert_eq!(tuning(&doc), tuned, "{here:?} {come:?} {ours}");
            let told = |name| Some(&*doc.graph.stored(name)?.description);
            assert_eq!(told("Beat"), Some("ours"));
            let own = tuned.contains(&OWN);
            assert_eq!(told("Beat 2"), own.then_some("theirs"));
        }
    }

    #[tokio::test]
    async fn an_argument_that_is_gone_for_now_follows_its_channel() {
        let mut doc = radio(&[("Beat", true)], "").await;
        let bare = "export default class { note = 'channel:Beat'; static test = 'fields note:string; in note'; }";
        doc.live.fixture("bare", bare).unwrap();
        doc.graph.nodes[3].kind = "bare".into();
        doc.commit(doc.graph.clone()).unwrap();
        assert_eq!(tuning(&doc), ["channel:Beat"]);
        doc.tell_channel("Beat", Channel::called("Pulse")).unwrap();
        assert_eq!(tuning(&doc), ["channel:Pulse"]);
        doc.drop_channel("Pulse").unwrap();
        assert_eq!(tuning(&doc), [""]);
    }

    #[tokio::test]
    async fn a_channel_that_only_code_sends_on_takes_words_but_no_name() {
        let mut doc = Document::demo().await.unwrap();
        let shape = gemma::Shape::Number;
        let sent = ("mix-3".to_owned(), shape);
        doc.live.broadcasts.insert("Beat".into(), sent);
        let told = Channel {
            description: "By hand".into(),
            ..Channel::called("Beat")
        };
        doc.tell_channel("Beat", told.clone()).unwrap();
        assert_eq!(doc.graph.channels.as_slice(), std::slice::from_ref(&told));
        let new = Channel::called("Pulse");
        assert!(doc.tell_channel("Beat", new).is_err());
        assert_eq!(doc.graph.channels[..], [told]);
    }

    #[tokio::test]
    async fn tuning_a_receiver_leaves_the_same_cards_transmitter_alone() {
        let mut doc = Document::demo().await.unwrap();
        doc.live
            .fixture(
                "both",
                "export default class {
                    static test = 'args transmits:save(channel:) receives:address(channel:)';
                    constructor(transmits = 'channel:Out', receives = '') {
                        this.transmits = transmits;
                        this.receives = receives;
                    }
                }",
            )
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
    async fn a_channel_follows_its_declared_argument_through_a_rename() {
        let mut doc = Document::demo().await.unwrap();
        doc.live
            .fixture(
                "desk",
                "export default class {
                    static test = 'args bus:save(channel:) monitor:address(channel:); fields transmits:string; in transmits';
                    constructor(bus = '', monitor = '') {
                        this.bus = bus;
                        this.monitor = monitor;
                    }
                    transmits = 'channel:Channel';
                }",
            )
            .unwrap();
        let id = doc.add("desk").unwrap();
        let target = Target::new(&id, "bus");
        let name = doc.new_channel(Some(&target)).unwrap();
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
    async fn a_channel_lives_until_it_is_removed() {
        let mut doc = Document::demo().await.unwrap();
        for (kind, node) in [
            (
                TRANSMITTER,
                "static test = 'args transmits?:save(channel:); in value:unknown';",
            ),
            (
                RECEIVER,
                "static test = 'args receives?:address(channel:); out value:unknown'; execute() { return [{ value: null }]; }",
            ),
        ] {
            let node =
                format!("export default class {{ static meta = {{ name: '{kind}' }}; {node} }}");
            doc.live.fixture(kind, &node).unwrap();
        }
        let color = doc.add("color").unwrap();
        let [sender, other] = [(); 2].map(|()| doc.add(TRANSMITTER).unwrap());
        let receiver = doc.add(RECEIVER).unwrap();
        let taker = doc.add("hold").unwrap();
        doc.connect(port(&color, "color"), on_air(&sender)).unwrap();
        let listen = Target::new(&receiver, "receives");
        let open = Target::new(&other, "transmits");
        let channel = doc.new_channel(None).unwrap();
        doc.tune(&listen, &channel).unwrap();
        assert_eq!(doc.graph.sender(doc.live.interfaces(), &channel), None);
        doc.tune(&open, &channel).unwrap();
        doc.tune(&Target::new(&sender, "transmits"), &channel)
            .unwrap();
        doc.tune(&listen, &channel).unwrap();
        let told = Channel {
            name: channel.clone(),
            description: "remember".into(),
            carries: Some(Freight::Color),
            ..Channel::default()
        };
        doc.tell_channel(&channel, told.clone()).unwrap();
        let clip = cut(&doc, &sender);
        doc.connect(on_air(&receiver), on_air(&taker)).unwrap();
        let known = doc.graph.clone();
        doc.delete(&HashSet::from([sender.clone()])).unwrap();
        assert_eq!(doc.graph.stored(&channel), Some(&told));
        assert_eq!(
            doc.graph.receivers(doc.live.interfaces(), &channel).count(),
            1
        );
        doc.paste(clip, None, vec![]).unwrap();
        assert_eq!(
            doc.graph.channel(doc.live.interfaces(), &channel),
            Some(told.clone())
        );
        doc.commit(known).unwrap();
        doc.wire_channel(&channel).unwrap();
        assert!(doc.graph.place(&sender).is_none());
        assert_eq!(doc.graph.channels[..], [told]);
        doc.drop_channel(&channel).unwrap();
        doc.delete(&HashSet::from([taker])).unwrap();
        let channel = doc.new_channel(Some(&open)).unwrap();
        doc.drop_channel(&channel).unwrap();
        let left = doc.graph.nodes.iter().find(|node| node.id == other);
        assert_eq!(left.unwrap().args["transmits"], "");
        assert!(doc.graph.channels.is_empty());
    }
}
