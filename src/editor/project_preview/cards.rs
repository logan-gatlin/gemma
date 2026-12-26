use super::store::Store;
use crate::editor::{display::Display, parts::Displays, sources::program};
use gemma::{Graph, Interface, Interfaces, Ports, PreviewFrame};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
    sync::Arc,
};

pub struct Cards {
    pub graph: Graph,
    pub interfaces: Interfaces,
    pub displays: BTreeMap<String, Arc<Display>>,
}

#[derive(Serialize, Deserialize)]
struct Card {
    interface: Interface,
    kept: Ports,
    spread: Vec<Vec<String>>,
}

#[derive(Serialize, Deserialize)]
struct Page {
    program: String,
    written: [u8; 32],
    graph: Graph,
    cards: BTreeMap<String, Card>,
    displays: BTreeMap<String, Arc<RawValue>>,
    parts: HashMap<u32, Arc<RawValue>>,
    prints: Vec<(u32, usize)>,
}

fn digest(graph: &Graph) -> Option<[u8; 32]> {
    Some(Sha256::digest(serde_json::to_vec(graph).ok()?).into())
}

pub fn keep(
    project: &Path,
    written: &Graph,
    graph: Graph,
    interfaces: &Interfaces,
    frame: PreviewFrame,
) {
    let card = |(id, interface): (&String, &Arc<Interface>)| {
        let card = Card {
            kept: interface.kept.clone(),
            spread: interface.spread.clone(),
            interface: Interface::clone(interface),
        };
        (id.clone(), card)
    };
    let kept = || {
        let page = Page {
            program: program().into(),
            written: digest(written)?,
            graph,
            cards: interfaces.iter().map(card).collect(),
            displays: frame.displays,
            parts: HashMap::clone(&frame.parts),
            prints: frame.prints.iter().map(|(n, p)| (*n, p.len())).collect(),
        };
        let page = serde_json::to_vec(&page).ok()?;
        let mut bytes = (page.len() as u64).to_le_bytes().to_vec();
        bytes.extend(page);
        frame
            .prints
            .values()
            .for_each(|print| bytes.extend(&**print));
        Store::cards()?.save(project, Some(&bytes)).ok()
    };
    kept();
}

pub fn last(project: &Path, written: &Graph) -> Option<Cards> {
    let bytes = Store::cards()?.load(project)?;
    let (length, rest) = bytes.split_first_chunk()?;
    let length = usize::try_from(u64::from_le_bytes(*length)).ok()?;
    let (page, mut rest) = rest.split_at_checked(length)?;
    let page: Page = serde_json::from_slice(page).ok()?;
    if page.program != program() || page.written != digest(written)? {
        return None;
    }
    let mut prints = HashMap::new();
    for (number, length) in page.prints {
        let (print, others) = rest.split_at_checked(length)?;
        prints.insert(number, Arc::new(print.to_vec()));
        rest = others;
    }
    let interfaces = page.cards.into_iter().map(|(id, card)| {
        let interface = Interface {
            kept: card.kept,
            spread: card.spread,
            ..card.interface
        };
        (id, Arc::new(interface))
    });
    let displays = Displays::default().decode(page.displays, page.parts.into(), prints.into());
    let cards = Cards {
        graph: page.graph,
        interfaces: interfaces.collect(),
        displays,
    };
    let known = |id| cards.interfaces.contains_key(id) && cards.displays.contains_key(id);
    let whole = cards.graph.nodes.iter().all(|node| known(&node.id));
    whole.then_some(cards)
}
