use std::collections::{HashMap, HashSet};

use super::{Endpoint, Graph, NodeGroup, depth_first, on_air};

struct Link {
    from: usize,
    to: usize,
    end: Endpoint,
}

fn closing(links: Vec<Link>, spots: usize) -> impl Iterator<Item = Endpoint> {
    let mut ways = vec![vec![]; spots];
    for link in &links {
        ways[link.from].push(link.to);
    }
    let starts = links.iter().rev().map(|link| link.to).chain(0..spots);
    let mut order = depth_first(&ways, starts);
    order.reverse();
    let mut places = vec![0; spots];
    for (place, &spot) in order.iter().enumerate() {
        places[spot] = place;
    }
    ways.iter_mut().for_each(Vec::clear);
    links.into_iter().filter_map(move |Link { from, to, end }| {
        let (first, last) = (places[to], places[from]);
        if first <= last {
            let (mut seen, mut next) = (HashSet::from([to]), vec![to]);
            while let Some(spot) = next.pop() {
                let near = ways[spot].iter().filter(|&&way| places[way] <= last);
                next.extend(near.filter(|&&way| seen.insert(way)));
            }
            if seen.contains(&from) {
                return Some(end);
            }
            let between = order[first..=last].iter();
            let (after, before): (Vec<_>, Vec<_>) = between.partition(|spot| seen.contains(spot));
            for (place, spot) in (first..).zip(before.into_iter().chain(after)) {
                order[place] = spot;
                places[spot] = place;
            }
        }
        ways[from].push(to);
        None
    })
}

impl Graph {
    pub fn late(&self) -> HashSet<Endpoint> {
        let starts = self.groups.iter().flat_map(NodeGroup::sides);
        let starts: HashMap<_, _> = starts.map(|(_, end, start)| (end, start)).collect();
        let ports: HashSet<_> = starts.values().map(String::as_str).collect();
        let mut spots = HashMap::new();
        let mut spot = |node, port| {
            let port = ports.contains(node).then_some(port);
            let next = spots.len();
            *spots.entry((node, port)).or_insert(next)
        };

        let on: HashSet<_> = self
            .channels
            .iter()
            .filter_map(|c| c.sender.as_deref())
            .collect();
        let sent = self.nodes.iter().filter(|node| on.contains(&*node.id));
        let sent: HashMap<_, _> = sent
            .filter_map(|n| Some((n.transmits()?, &*n.id)))
            .collect();
        let mut heard: Vec<_> = self
            .nodes
            .iter()
            .filter_map(|node| Some((node.receives()?, &*node.id)))
            .collect();
        heard.sort_unstable();
        let (late, cables): (Vec<_>, Vec<_>) = self.connections.iter().partition(|wire| wire.late);
        let mut links = Vec::with_capacity(cables.len() + heard.len());
        for wire in cables {
            let to = starts.get(&wire.to.node).unwrap_or(&wire.to.node);
            links.push(Link {
                from: spot(&*wire.from.node, &*wire.from.port),
                to: spot(to, &*wire.to.port),
                end: wire.to.clone(),
            });
        }
        for (channel, id) in heard {
            if let Some(sender) = sent.get(channel) {
                links.push(Link {
                    from: spot(sender, ""),
                    to: spot(id, ""),
                    end: on_air(id),
                });
            }
        }
        let late = late.into_iter().map(|wire| wire.to.clone());
        late.chain(closing(links, spots.len())).collect()
    }
}
