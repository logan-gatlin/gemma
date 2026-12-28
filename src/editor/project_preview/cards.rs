use super::store::Store;
use crate::editor::{display::Display, parts::Displays, sources::program};
use gemma::{Graph, Interface, Interfaces, Metadata, Ports, PreviewFrame};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
    sync::Arc,
};

pub type Named = BTreeMap<String, Metadata>;

pub struct Cards {
    pub kinds: Named,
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
    kinds: Named,
    cards: BTreeMap<String, Card>,
    displays: BTreeMap<String, Arc<RawValue>>,
    parts: HashMap<u32, Arc<RawValue>>,
    prints: Vec<(u32, usize)>,
}

fn digest(graph: &Graph) -> Option<[u8; 32]> {
    Some(Sha256::digest(serde_json::to_vec(graph).ok()?).into())
}

pub fn keep(project: &Path, page: &[u8]) {
    if let Some(store) = Store::cards() {
        let _ = store.save(project, Some(page));
    }
}

pub fn pack(
    written: &Graph,
    kinds: Named,
    interfaces: &Interfaces,
    frame: &PreviewFrame,
) -> Option<Vec<u8>> {
    let card = |(id, interface): (&String, &Arc<Interface>)| {
        let card = Card {
            kept: interface.kept.clone(),
            spread: interface.spread.clone(),
            interface: Interface::clone(interface),
        };
        (id.clone(), card)
    };
    let page = Page {
        program: program().into(),
        written: digest(written)?,
        kinds,
        cards: interfaces.iter().map(card).collect(),
        displays: frame.displays.clone(),
        parts: frame.parts.iter().map(|(n, p)| (*n, p.clone())).collect(),
        prints: frame.prints.iter().map(|(n, p)| (*n, p.len())).collect(),
    };
    let page = serde_json::to_vec(&page).ok()?;
    let mut bytes = (page.len() as u64).to_le_bytes().to_vec();
    bytes.extend(page);
    for (_, print) in frame.prints.iter() {
        bytes.extend(&**print);
    }
    Some(bytes)
}

pub fn kept(project: &Path) -> Option<Vec<u8>> {
    Store::cards()?.load(project)
}

pub fn last(project: &Path, written: &Graph) -> Option<Cards> {
    unpack(&kept(project)?, written)
}

pub fn unpack(bytes: &[u8], written: &Graph) -> Option<Cards> {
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
        kinds: page.kinds,
        interfaces: interfaces.collect(),
        displays,
    };
    let known = |id| cards.interfaces.contains_key(id) && cards.displays.contains_key(id);
    let whole = written.nodes.iter().all(|node| known(&node.id));
    let mut groups = written.groups.iter();
    let framed = groups.all(|group| {
        let ends = [&group.id, &group.inlet(), &group.outlet()];
        ends.iter().all(|id| cards.interfaces.contains_key(*id))
    });
    (whole && framed).then_some(cards)
}
