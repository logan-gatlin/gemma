use super::store::Store;
use crate::editor::{
    display::Display,
    layout::{Kept, Survey},
    parts::Displays,
    sources::program,
};
use gemma::{Graph, Interfaces, Metadata, PreviewFrame};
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
    pub surveys: Surveys,
}

pub type Surveys = HashMap<String, Arc<Survey>>;

#[derive(Serialize, Deserialize)]
struct Page {
    program: String,
    written: [u8; 32],
    kinds: Named,
    cards: Interfaces,
    displays: BTreeMap<String, Arc<RawValue>>,
    parts: HashMap<u64, Arc<RawValue>>,
    prints: Vec<(u64, usize)>,
    surveys: HashMap<String, Kept>,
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
    surveys: &Surveys,
    frame: &PreviewFrame,
) -> Option<Vec<u8>> {
    let mut nodes = written.nodes.iter();
    if !nodes.all(|node| frame.displays.contains_key(&node.id)) {
        return None;
    }
    let (parts, prints) = (frame.parts.clone(), frame.prints.clone());
    let displays = Displays::default().decode(frame.displays.clone(), parts, prints);
    let fits = |(id, survey): &(&String, &Arc<Survey>)| {
        let card = displays.get(*id).and_then(|own| own.card.as_ref());
        card.is_some_and(|card| survey.reads(card))
    };
    let surveys = surveys.iter().filter(fits);
    let page = Page {
        program: program().into(),
        written: digest(written)?,
        kinds,
        cards: interfaces.clone(),
        displays: frame.displays.clone(),
        parts: frame.parts.iter().map(|(n, p)| (*n, p.clone())).collect(),
        prints: frame.prints.iter().map(|(n, p)| (*n, p.len())).collect(),
        surveys: surveys.map(|(id, own)| (id.clone(), own.kept())).collect(),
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
    let displays = Displays::default().decode(page.displays, page.parts.into(), prints.into());
    let surveys = page.surveys.into_iter().filter_map(|(id, kept)| {
        let card = displays.get(&id)?.card.clone()?;
        Some((id, Arc::new(Survey::of(card, kept))))
    });
    let cards = Cards {
        kinds: page.kinds,
        interfaces: page.cards,
        surveys: surveys.collect(),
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
