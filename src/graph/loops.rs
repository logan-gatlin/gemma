use std::collections::{HashMap, HashSet};

use super::{Endpoint, Graph, NodeGroup, on_air};

struct Link {
    rank: u8,
    from: usize,
    to: usize,
    end: Endpoint,
}

fn around<'a>(links: &[&'a Link], spots: usize) -> Vec<&'a Link> {
    let mut links = links.to_vec();
    for backward in [false, true] {
        let ends = |link: &&Link| match backward {
            true => (link.to, link.from),
            false => (link.from, link.to),
        };
        let (mut leaving, mut waiting) = (vec![vec![]; spots], vec![0; spots]);
        for (from, to) in links.iter().map(ends) {
            leaving[from].push(to);
            waiting[to] += 1;
        }
        let mut free: Vec<_> = (0..spots).filter(|&spot| waiting[spot] == 0).collect();
        while let Some(spot) = free.pop() {
            for &to in &leaving[spot] {
                waiting[to] -= 1;
                if waiting[to] == 0 {
                    free.push(to);
                }
            }
        }
        links.retain(|link| waiting[link.from] > 0 && waiting[link.to] > 0);
    }
    links
}

fn leads(ways: &[Vec<usize>], from: usize, to: usize) -> bool {
    let (mut seen, mut next) = (HashSet::from([from]), vec![from]);
    while let Some(spot) = next.pop() {
        if spot == to {
            return true;
        }
        next.extend(ways[spot].iter().filter(|&&way| seen.insert(way)));
    }
    false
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
        let heard = heard.into_iter().filter_map(|(channel, id)| {
            let sender = *sent.get(channel)?;
            Some((1, (sender, ""), (id, ""), on_air(id)))
        });
        let cables = self.connections.iter().map(|wire| {
            let to = starts.get(&wire.to.node).unwrap_or(&wire.to.node);
            let from = (&*wire.from.node, &*wire.from.port);
            (
                2 * u8::from(wire.late),
                from,
                (&**to, &*wire.to.port),
                wire.to.clone(),
            )
        });
        let mut links: Vec<_> = cables.chain(heard).collect();
        links.sort_by_key(|(rank, ..)| *rank);
        let links = links.into_iter().map(|(rank, from, to, end)| Link {
            rank,
            from: spot(from.0, from.1),
            to: spot(to.0, to.1),
            end,
        });
        let links: Vec<_> = links.collect();

        let mut late = HashSet::new();
        let mut laid: Vec<&Link> = vec![];
        for new in links.chunk_by(|a, b| a.rank == b.rank) {
            laid.extend(new);
            let ring = around(&laid, spots.len());
            let newest = ring.iter().rfind(|link| link.rank == new[0].rank);
            if let Some(newest) = newest {
                let others = ring.iter().filter(|link| link.end != newest.end);
                if around(&others.copied().collect::<Vec<_>>(), spots.len()).is_empty() {
                    late.insert(newest.end.clone());
                    laid.retain(|link| link.end != newest.end);
                    continue;
                }
            }
            let mut ways = vec![vec![]; spots.len()];
            for &link in &ring {
                if link.rank == new[0].rank && leads(&ways, link.to, link.from) {
                    late.insert(link.end.clone());
                } else {
                    ways[link.from].push(link.to);
                }
            }
            laid.retain(|link| !late.contains(&link.end));
        }
        late
    }
}
