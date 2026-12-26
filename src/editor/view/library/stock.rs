use crate::editor::{
    catalog::{Library, NodeKind, Search, SearchRank},
    plugs::{Grade, Seat, Want},
    sources::split,
    stash::{Kinds, Saved, nodes::SHELF},
};
use gemma::{Interface, Metadata, project::Label};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
};

const ORDER: [&str; 9] = [
    "@gemma/basics",
    "@gemma/data",
    "@gemma/math",
    "@gemma/signals",
    "@gemma/motion",
    "@gemma/devices",
    "@gemma/graphics",
    "@gemma/scene",
    "@gemma/sound",
];

pub const LOST: &str = "?";
pub const LIKELY: &str = "!";
const FEW: usize = 9;
const ALIKE: f32 = 0.5;
pub const OWN: &str = "Own";
pub const PROJECT: &str = "Project";

pub type Labels = BTreeMap<String, Label>;

#[derive(Clone, Debug, PartialEq)]
pub struct Sign {
    pub package: String,
    pub name: String,
    pub about: String,
    pub twin: bool,
}

#[derive(Clone)]
pub struct Ware {
    pub saved: Arc<Saved>,
    pub trouble: Option<String>,
    pub ends: Option<Arc<Interface>>,
}

#[derive(Default)]
pub struct Rack {
    pub kinds: HashMap<String, Vec<Ware>>,
    pub groups: Vec<Ware>,
    pub lost: Vec<Ware>,
}

#[derive(Clone)]
pub struct Item {
    pub key: String,
    pub kind: String,
    pub name: String,
    pub ware: Option<Ware>,
    pub origin: Option<String>,
}

pub struct Row {
    pub name: Option<String>,
    pub items: Vec<Item>,
}

pub struct Shelf {
    pub sign: Option<Sign>,
    pub rows: Vec<Row>,
}

impl Sign {
    pub fn new(package: &str, labels: &Labels) -> Self {
        let (name, about) = match (labels.get(package), package) {
            (Some(label), _) => (&*label.name, &*label.description),
            (None, SHELF) => (OWN, "In every project"),
            (None, "") => (PROJECT, "Only in this project"),
            (None, LOST) => ("Not here", "What this project cannot use"),
            (None, LIKELY) => ("Likely", ""),
            (None, _) => (package, ""),
        };
        Self {
            package: package.into(),
            name: name.into(),
            about: about.into(),
            twin: false,
        }
    }

    fn place(&self) -> (usize, String, String) {
        let mut order = [LIKELY].iter().chain(&ORDER);
        let place = order.position(|package| *package == self.package);
        let after = match &*self.package {
            SHELF => 1,
            "" => 2,
            LOST => 3,
            _ => 0,
        };
        (
            place.unwrap_or(ORDER.len() + 1 + after),
            self.name.to_lowercase(),
            self.package.clone(),
        )
    }
}

impl Item {
    pub fn node(key: &str, node: &NodeKind) -> Self {
        Self {
            key: key.into(),
            kind: key.into(),
            name: node.metadata.name.clone(),
            ware: None,
            origin: None,
        }
    }

    pub fn key(kind: &str, saved: &Saved) -> String {
        format!("{kind}\n{}", saved.path.display())
    }

    pub fn saved(ware: &Ware, kind: &str) -> Self {
        let saved = &ware.saved;
        Self {
            key: Self::key(kind, saved),
            kind: kind.into(),
            name: saved.name.clone(),
            ware: Some(ware.clone()),
            origin: None,
        }
    }
}

impl Rack {
    pub fn find(&self, key: &str, library: &Library) -> Option<Item> {
        let Some((kind, path)) = key.split_once('\n') else {
            return Some(Item::node(key, library.get(key)?));
        };
        let kept = self.kinds.get(kind).into_iter().flatten();
        let mut wares = kept.chain(&self.groups).chain(&self.lost);
        let ware = wares.find(|ware| ware.saved.path.as_os_str() == path)?;
        Some(Item::saved(ware, kind))
    }
}

#[derive(Clone, Copy)]
pub enum Wish<'a> {
    Any,
    Seat(&'a Want),
}

impl Wish<'_> {
    fn seat(&self, ends: &Interface) -> Option<Seat> {
        match self {
            Self::Seat(want) => want.seats(ends).first().map(|(seat, _)| *seat),
            Self::Any => Some((Grade::Any, 0, 0)),
        }
    }

    fn is_met(&self, ends: &Interface) -> Option<bool> {
        let Self::Seat(want) = self else {
            return None;
        };
        let Some((grade, near)) = want.near(ends) else {
            return Some(false);
        };
        let named = !matches!(grade, Grade::Any | Grade::Form);
        named.then_some(!near.strange && near.place == 0)
    }

    fn likely(
        &self,
        library: &Library,
        labels: &Labels,
        rack: &Rack,
        listed: impl Fn(&str) -> bool,
    ) -> Vec<String> {
        let Self::Seat(want) = self else {
            return vec![];
        };
        let better = |ends: &Interface, node: &Interface| {
            let grade = |ends| self.seat(ends).map(|(grade, ..)| grade);
            grade(ends).is_some_and(|new| grade(node).is_none_or(|old| new < old))
        };
        let nodes = shelved(library, labels).into_iter();
        let nodes = nodes.filter(|(key, _)| listed(key));
        let nodes = nodes.flat_map(|(key, node)| {
            let wares = rack.kinds.get(key).into_iter().flatten();
            let wares = wares.filter_map(|ware| Some((&ware.saved, ware.ends.as_deref()?)));
            let wares = wares.filter(|(_, ends)| better(ends, &node.interface));
            let wares = wares.map(|(saved, ends)| {
                let set = saved.cards.len() > 1;
                (Item::key(key, saved), ends, set)
            });
            let plain = (key.to_owned(), &node.interface, false);
            [plain].into_iter().chain(wares)
        });
        let groups = rack.groups.iter();
        let nodes = nodes.chain(groups.filter_map(|ware| {
            let ends = ware.ends.as_deref()?;
            Some((Item::key("", &ware.saved), ends, false))
        }));
        let mut nodes: Vec<_> = nodes
            .filter_map(|(key, node, set)| {
                let saves = library.get(&key).is_some_and(|kind| kind.metadata.saves);
                if saves && want.is_map() {
                    return None;
                }
                let (grade, near) = want.near(node).filter(|(grade, _)| grade.likely())?;
                let bare = want.is_bare_beside(node);
                let aside = grade == Grade::Same && near.place > 0;
                let shows = !aside && (grade.sure() || !want.is_media());
                let last = match shows && want.is_media() && saves {
                    true => 1,
                    false if shows && want.is_shown_by(node) => 0,
                    false => 2,
                };
                let made = !grade.sure() && key.contains('\n');
                let place = ((near.strange, last), near.class, set, made, near);
                Some((place, bare, grade == Grade::Form, key))
            })
            .collect();
        nodes.sort_by_key(|(place, ..)| *place);
        let part = |key: &str, loose: bool| {
            let kind = key.split('\n').next()?;
            let (home, id) = split(&library.get(kind)?.stem);
            let groups = labels.get(home).map_or(&[][..], |label| &label.groups);
            Some((home, (!loose).then(|| seat_in(groups, id).0)))
        };
        let mut turns = HashMap::new();
        let ranked = nodes.into_iter().map(|(place, bare, loose, key)| {
            let (first, class, set, made, _) = place;
            let part = part(&key, loose);
            let home = part.map(|(home, _)| home);
            let turn = turns.entry((first, class, set, part)).or_insert(0);
            *turn += 1;
            ((first, class, set, *turn, made), bare, home, key)
        });
        let mut nodes: Vec<_> = ranked.collect();
        nodes.sort_by_key(|(rank, ..)| *rank);
        if let Some((sure, [last, rest @ ..])) = nodes.split_at_mut_checked(FEW - 1) {
            let held = |home| sure.iter().any(|(_, _, other, _)| *other == home);
            let mut equal = rest.iter_mut().take_while(|(rank, ..)| *rank == last.0);
            if held(last.2)
                && let Some(new) = equal.find(|(_, _, home, _)| !held(*home))
            {
                std::mem::swap(last, new);
            }
        }
        nodes.truncate(FEW);
        nodes.sort_by_key(|((last, ..), bare, ..)| (*last, *bare));
        let radio = library.iter().filter(|(key, node)| {
            node.interface.wave().is_some() && listed(key) && self.seat(&node.interface).is_some()
        });
        let mut nodes: Vec<_> = nodes.into_iter().map(|(.., key)| key).collect();
        let made = nodes.iter().flat_map(|key| {
            let wares = rack.kinds.get(key).into_iter().flatten();
            let wares = wares.filter(|ware| ware.trouble.is_none());
            let wares = wares.filter(|ware| {
                let ends = ware.ends.as_ref();
                ends.is_none_or(|ends| self.seat(ends).is_some())
            });
            wares.map(|ware| Item::key(key, &ware.saved))
        });
        let made = made.filter(|key| !nodes.contains(key));
        let made: Vec<_> = made.take(FEW - nodes.len()).collect();
        nodes.extend(made);
        nodes.extend(radio.map(|(key, _)| key.clone()));
        nodes
    }
}

pub fn listed(library: &Library, kinds: &Kinds, key: &str) -> bool {
    library.get(key).is_some_and(|node| node.listed) && kinds.tile(key) == key
}

pub fn fitting(library: &Library, wish: Wish) -> usize {
    let kinds = Kinds::of(library);
    let nodes = library
        .iter()
        .filter(|(key, _)| listed(library, &kinds, key));
    nodes
        .filter(|(_, node)| wish.seat(&node.interface).is_some())
        .count()
}

type Place = (SearchRank, usize, usize, String, String, usize);
type Pairs = HashSet<(char, char)>;

struct Heap {
    sign: Sign,
    items: Vec<(Place, Item)>,
}

fn seat_in(groups: &[(String, Vec<String>)], id: &str) -> (usize, usize) {
    let mut rows = groups.iter().enumerate();
    let place = rows.find_map(|(row, (_, ids))| Some((row, ids.iter().position(|it| it == id)?)));
    place.unwrap_or((groups.len(), 0))
}

pub fn shelved<'a>(library: &'a Library, labels: &Labels) -> Vec<(&'a str, &'a NodeKind)> {
    let nodes = library.iter().map(|(key, node)| (&**key, &**node));
    let mut nodes: Vec<_> = nodes.collect();
    nodes.sort_by_cached_key(|(_, node)| {
        let (home, id) = split(&node.stem);
        let groups = labels.get(home).map_or(&[][..], |label| &label.groups);
        let name = node.metadata.name.to_lowercase();
        (Sign::new(home, labels).place(), seat_in(groups, id), name)
    });
    nodes
}

pub fn stock(
    library: &Library,
    labels: &Labels,
    rack: &Rack,
    wish: Wish,
    query: &str,
) -> Vec<Shelf> {
    let query = Search::new(query);
    let kinds = Kinds::of(library);
    let listed = |key: &str| listed(library, &kinds, key);
    let likely = match query.blank() {
        true => wish.likely(library, labels, rack, listed),
        false => vec![],
    };
    let better = !query.blank()
        && library.iter().any(|(key, node)| {
            query.opens(&node.metadata.name)
                && listed(key)
                && wish.seat(&node.interface).is_some()
                && wish.is_met(&node.interface) == Some(true)
        });
    let plain = query.blank() && matches!(wish, Wish::Any);
    let heap = |package: &str| Heap {
        sign: Sign::new(package, labels),
        items: vec![],
    };
    let mut heaps: BTreeMap<&str, Heap> = BTreeMap::new();
    for (key, node) in library {
        if kinds.tile(key) != key {
            continue;
        }
        let name = node.metadata.name.to_lowercase();
        let fits = wish.seat(&node.interface).is_some();
        let kept = rack.kinds.get(key).into_iter().flatten();
        let kept = kept.filter(|ware| match &ware.ends {
            Some(ends) => wish.seat(ends).is_some(),
            None => fits,
        });
        for ware in kept.clone() {
            let item = Item::saved(ware, key);
            if let Some(at) = likely.iter().position(|likely| *likely == item.key) {
                let place = (
                    SearchRank::default(),
                    0,
                    at,
                    name.clone(),
                    node.stem.clone(),
                    0,
                );
                let heap = heaps.entry(LIKELY).or_insert_with(|| heap(LIKELY));
                heap.items.push((place, item));
            }
        }
        let (home, id) = split(&node.stem);
        let first = likely.iter().position(|likely| likely == key);
        let package = first.map_or(home, |_| LIKELY);
        let heap = heaps.entry(package).or_insert_with(|| heap(package));
        let groups = labels.get(home).map_or(&[][..], |label| &label.groups);
        let (row, at) = first.map_or_else(|| seat_in(groups, id), |at| (0, at));
        let place = |rank, i| (rank, row, at, name.clone(), node.stem.clone(), i);
        let mut rank = query.rank(node, &heap.sign.name).filter(|_| listed(key));
        let yields =
            || query.names(&node.metadata.name) && wish.is_met(&node.interface) == Some(false);
        if let Some(rank) = rank.as_mut().filter(|_| better && yields()) {
            [rank.0[2], rank.0[4]] = [true, true];
        }
        if let Some(rank) = rank.filter(|_| fits) {
            heap.items.push((place(rank, 0), Item::node(key, node)));
        }
        let kept = kept.enumerate().filter_map(|(i, ware)| {
            let rank = if query.blank() {
                let tuned = ware.saved.channel.is_some() && matches!(wish, Wish::Seat(_));
                rank.filter(|_| tuned)?
            } else {
                query.rank_saved(&ware.saved, &node.metadata.name, false)?
            };
            let item = Item::saved(ware, key);
            Some((place(rank, i + 1), item))
        });
        heap.items.extend(kept);
    }
    let loose = |ware: &Ware, by: &str| {
        let saved = &ware.saved;
        let rank = query.rank_saved(saved, by, true)?;
        let place = (rank, 1, 0, saved.name.to_lowercase(), String::new(), 0);
        Some((place, Item::saved(ware, "")))
    };
    let by = format!("{OWN} group");
    for ware in &rack.groups {
        let seat = |ends: &Arc<Interface>| wish.seat(ends).is_some();
        if !matches!(wish, Wish::Any) && !ware.ends.as_ref().is_some_and(seat) {
            continue;
        }
        let Some((mut place, item)) = loose(ware, &by) else {
            continue;
        };
        let first = likely.iter().position(|likely| *likely == item.key);
        if let Some(at) = first {
            place = (SearchRank::default(), 0, at, place.3, place.4, 0);
        }
        let package = first.map_or(SHELF, |_| LIKELY);
        let heap = heaps.entry(package).or_insert_with(|| heap(package));
        heap.items.push((place, item));
    }
    if !query.blank() && matches!(wish, Wish::Any) {
        let lost = rack.lost.iter().filter_map(|ware| {
            let node = ware.saved.node.as_deref();
            loose(ware, node.unwrap_or_default())
        });
        let lost = lost.collect();
        heaps.insert(
            LOST,
            Heap {
                items: lost,
                ..heap(LOST)
            },
        );
    }
    let near = |(place, _): &(Place, Item)| [place.0.0[0], place.0.0[1]];
    let found = heaps.values().flat_map(|heap| &heap.items);
    if let Some(nearest) = found.map(near).min() {
        for heap in heaps.values_mut() {
            heap.items.retain(|item| near(item) == nearest);
        }
    }
    let mut heaps: Vec<_> = heaps.into_values().collect();
    heaps.retain(|heap| !heap.items.is_empty());
    for heap in &mut heaps {
        heap.items.sort_by(|(a, _), (b, _)| a.cmp(b));
    }
    heaps.sort_by_cached_key(|heap| {
        let best = heap.items.first().map(|(place, _)| place.0);
        (best.filter(|_| !query.blank()), heap.sign.place())
    });
    mark_twins(heaps.iter_mut().map(|heap| &mut heap.sign));
    let shelf = |Heap { sign, mut items }: Heap| {
        tell_apart(items.iter_mut().map(|(_, item)| item));
        let groups = labels.get(&sign.package);
        let groups = groups.map_or(&[][..], |label| &label.groups);
        let mut rows: Vec<Row> = vec![];
        let mut last = None;
        for ((_, row, ..), item) in items {
            if rows.is_empty() || plain && last != Some(row) {
                let name = match groups.get(row) {
                    Some((name, _)) => Some(name.clone()),
                    None if !groups.is_empty() => Some("More".into()),
                    None if !rows.is_empty() => Some("Groups".into()),
                    None => None,
                };
                rows.push(Row {
                    name: name.filter(|_| plain),
                    items: vec![],
                });
                last = Some(row);
            }
            rows.last_mut().expect("a row").items.push(item);
        }
        Shelf {
            sign: Some(sign),
            rows,
        }
    };
    heaps.into_iter().map(shelf).collect()
}

fn mark_twins<'a>(signs: impl Iterator<Item = &'a mut Sign>) {
    let signs: Vec<_> = signs.collect();
    let names: Vec<_> = signs.iter().map(|sign| sign.name.to_lowercase()).collect();
    for (sign, name) in signs.into_iter().zip(&names) {
        sign.twin = names.iter().filter(|other| *other == name).count() > 1;
    }
}

fn tell_apart<'a>(items: impl Iterator<Item = &'a mut Item>) {
    let items: Vec<_> = items.filter(|item| item.ware.is_none()).collect();
    let mut names: HashMap<String, usize> = HashMap::new();
    for item in &items {
        *names.entry(item.name.clone()).or_default() += 1;
    }
    for item in items {
        if names[&item.name] > 1 {
            item.origin = Some(split(&item.kind).1.to_owned());
        }
    }
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    let words = text.split(|c: char| !c.is_alphanumeric());
    words.filter(|word| !word.is_empty()).map(str::to_lowercase)
}

fn pairs(word: &str) -> Pairs {
    let letters: Vec<_> = [' '].into_iter().chain(word.chars()).collect();
    let apart = |by: usize| letters.iter().zip(letters.iter().skip(by));
    apart(1).chain(apart(2)).map(|(a, b)| (*a, *b)).collect()
}

fn alike(a: &Pairs, b: &Pairs) -> f32 {
    let alike = a.intersection(b).count() as f32 / a.len().max(b.len()) as f32;
    if alike < ALIKE { 0. } else { alike }
}

fn told(node: &NodeKind) -> Vec<(Pairs, f32)> {
    let Metadata {
        name,
        tags,
        description,
        ..
    } = &node.metadata;
    let texts = [(name, 1.), (&tags.join(" "), 0.7), (description, 0.4)];
    let mut told = vec![];
    for (text, weight) in texts {
        told.extend(words(text).map(|word| (pairs(&word), weight)));
    }
    told
}

pub fn near(library: &Library, wish: Wish, query: &str) -> Vec<Item> {
    let kinds = Kinds::of(library);
    let nodes = library
        .iter()
        .filter(|(key, node)| listed(library, &kinds, key) && wish.seat(&node.interface).is_some());
    let nodes = nodes.map(|(key, node)| (0_f32, told(node), Item::node(key, node)));
    let mut nodes: Vec<_> = nodes.collect();
    for asked in words(query).map(|word| pairs(&word)) {
        let hit = |told: &[(Pairs, f32)]| {
            let hits = told
                .iter()
                .map(|(word, weight)| alike(&asked, word) * weight);
            hits.fold(0., f32::max)
        };
        let hits: Vec<_> = nodes.iter().map(|(_, told, _)| hit(told)).collect();
        let few = hits.iter().filter(|hit| **hit > 0.).count().max(1);
        let rare = (1. + hits.len() as f32 / few as f32).ln();
        for ((score, ..), hit) in nodes.iter_mut().zip(hits) {
            *score += rare * hit;
        }
    }
    nodes.sort_by(|(a, ..), (b, ..)| b.total_cmp(a));
    let best = nodes.first().map_or(0., |(score, ..)| *score);
    nodes.retain(|(score, ..)| *score > best / 2.);
    nodes.into_iter().map(|(.., item)| item).collect()
}

pub fn kin(library: &Library, labels: &Labels, wish: Wish, key: &str) -> Vec<Item> {
    let Some(own) = library.get(key) else {
        return vec![];
    };
    let kinds = Kinds::of(library);
    let words = |tag: &String| -> Vec<String> {
        let words = words(tag);
        words.filter(|word| word.chars().count() > 2).collect()
    };
    let tags = |node: &NodeKind| -> Vec<_> { node.metadata.tags.iter().map(words).collect() };
    let known = |tags: &[Vec<String>], others: &[Vec<String>]| {
        let known = |word: &String| others.iter().flatten().any(|other| other == word);
        tags.iter().filter(|tag| tag.iter().any(known)).count()
    };
    let mine = tags(own);
    let (package, id) = split(&own.stem);
    let groups = labels.get(package).map_or(&[][..], |label| &label.groups);
    let row = seat_in(groups, id).0;
    let mut nodes: Vec<_> = library
        .iter()
        .filter(|(other, node)| {
            *other != key && listed(library, &kinds, other) && wish.seat(&node.interface).is_some()
        })
        .filter_map(|(other, node)| {
            let (home, id) = split(&node.stem);
            let near = home == package;
            let seat = seat_in(groups, id);
            let mate = near && row < groups.len() && seat.0 == row;
            let theirs = tags(node);
            let shared = known(&theirs, &mine).min(known(&mine, &theirs));
            if !mate && shared < 2 {
                return None;
            }
            let close = shared as f32 / (theirs.len() as f32 + 2.).sqrt();
            let close = close + if near { 0.6 } else { 0. };
            let place = if mate { seat.1 } else { usize::MAX };
            Some((place, close, Item::node(other, node)))
        })
        .collect();
    nodes.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    nodes.into_iter().map(|(.., item)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::{WireSource, catalog::Catalog, sources::Paths, stash};
    use gemma::{Endpoint, Interfaces};
    use serde_json::{from_value, json};
    use std::{fs, os::unix::fs::symlink, path::Path};

    fn shop() -> (Library, Labels) {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().canonicalize().unwrap();
        let write = |path: String, text: String| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let package = |key: &str, gemma: serde_json::Value, nodes: &[&str]| {
            let mut manifest = json!({ "name": key, "gemma": gemma });
            for id in nodes {
                manifest["gemma"]["nodes"][id] = format!("./{id}.js").into();
                let node = format!("export default {{ name: {:?} }}", id.replace('-', " "));
                write(format!("node_modules/{key}/{id}.js"), node);
            }
            write(
                format!("node_modules/{key}/package.json"),
                manifest.to_string(),
            );
        };
        package(
            "@gemma/math",
            json!({ "displayName": "Math", "groups": { "Decide": ["same", "above"], "Count": ["sum"] } }),
            &["sum", "above", "same", "rest"],
        );
        package(
            "colors",
            json!({ "displayName": "Colors" }),
            &["shade", "tint"],
        );
        write(
            "nodes/own.js".into(),
            "export default { name: 'Own sum' }".into(),
        );
        let needs = json!({ "@gemma/math": "1", "colors": "1" });
        write(
            "package.json".into(),
            json!({ "dependencies": needs }).to_string(),
        );
        let (_, catalog) = Catalog::open(Paths { root }.read().unwrap()).unwrap();
        (catalog.entries, catalog.sources.project.labels.clone())
    }

    fn told(shelves: &[Shelf]) -> Vec<String> {
        let rows = |shelf: &Shelf| {
            let rows = shelf.rows.iter().map(|row| {
                let items: Vec<_> = row.items.iter().map(|item| &*item.name).collect();
                format!(
                    "{}: {}",
                    row.name.as_deref().unwrap_or("-"),
                    items.join(", ")
                )
            });
            rows.collect::<Vec<_>>().join("; ")
        };
        let name = |shelf: &Shelf| shelf.sign.as_ref().map_or("", |sign| &sign.name).to_owned();
        let shelves = shelves.iter();
        shelves
            .map(|shelf| format!("{} | {}", name(shelf), rows(shelf)))
            .collect()
    }

    #[test]
    fn a_package_stands_in_its_groups_and_a_search_puts_the_best_first() {
        let (library, labels) = shop();
        let rack = Rack::default();
        let mine = |shelves: Vec<Shelf>| {
            let known = ["Math", "Colors", "Project"];
            let named = |shelf: &Shelf| {
                shelf
                    .sign
                    .as_ref()
                    .is_some_and(|it| known.contains(&&*it.name))
            };
            told(&shelves.into_iter().filter(named).collect::<Vec<_>>())
        };
        assert_eq!(
            mine(stock(&library, &labels, &rack, Wish::Any, "")),
            [
                "Math | Decide: same, above; Count: sum; More: rest",
                "Colors | -: shade, tint",
                "Project | -: Own sum",
            ]
        );
        assert_eq!(
            mine(stock(&library, &labels, &rack, Wish::Any, "sum")),
            ["Math | -: sum", "Project | -: Own sum"]
        );
        let near = near(&library, Wish::Any, "shaed");
        assert_eq!(near.first().map(|item| &*item.name), Some("shade"));
        let kin = kin(&library, &labels, Wish::Any, "@gemma/math#same");
        assert_eq!(kin.first().map(|item| &*item.name), Some("above"));
    }

    #[test]
    fn what_comes_next_in_a_project_stands_in_likely() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().canonicalize().unwrap();
        let shipped = Path::new(env!("CARGO_MANIFEST_DIR")).join("node_modules/@gemma");
        fs::create_dir(root.join("node_modules")).unwrap();
        symlink(shipped, root.join("node_modules/@gemma")).unwrap();
        let needs = ORDER.iter().map(|package| (*package, "*"));
        let needs: BTreeMap<_, _> = needs.collect();
        let manifest = json!({ "dependencies": needs }).to_string();
        fs::write(root.join("package.json"), manifest).unwrap();
        let (_, catalog) = Catalog::open(Paths { root }.read().unwrap()).unwrap();
        let (library, labels) = (&catalog.entries, &catalog.sources.project.labels);
        let specs = library.iter();
        let specs = specs.map(|(key, node)| (key.clone(), Arc::new(node.interface.clone())));
        let specs: Interfaces = specs.collect();
        let scene = Path::new(env!("CARGO_MANIFEST_DIR")).join("libraries/scene");
        let kinds = Kinds::of(library);
        let mut rack = Rack::default();
        for saved in stash::list(&scene.join("none"), &[scene], &[]) {
            let key = kinds.home(&saved).unwrap().to_owned();
            let ware = Ware {
                saved,
                trouble: None,
                ends: None,
            };
            rack.kinds.entry(key).or_default().push(ware);
        }
        let want = |place: &str| {
            let (side, end) = place.split_once(' ').unwrap();
            let (node, port) = end.split_once('.').unwrap();
            let node = format!("@gemma/{node}");
            assert!(library.contains_key(&node), "{node}");
            let port = port.to_owned();
            let end = Endpoint { node, port };
            let mut specs = specs.clone();
            if side == "each" {
                let spec = Arc::make_mut(specs.get_mut(&end.node).unwrap());
                let shape = spec.outputs.get_mut(&end.port).unwrap();
                *shape = from_value(json!({ "length": "*", "items": shape })).unwrap();
            }
            let wire = match side {
                "before" => WireSource::EmptyInput(end),
                _ => WireSource::Output(end),
            };
            Want::of(&wire, &specs).unwrap()
        };
        let shelves = |place: &str, query: &str| {
            let want = want(place);
            let shelves = stock(library, labels, &rack, Wish::Seat(&want), query);
            let items = shelves[0].rows.iter().flat_map(|row| &row.items);
            items.map(|item| item.name.clone()).collect::<Vec<_>>()
        };
        for (place, wanted, unwanted) in [
            ("after data#table.data", "Pick", ""),
            ("after data#parse.data", "Pick", ""),
            ("after basics#number-series.numbers", "Total, Sort", ""),
            (
                "after basics#split-text.parts",
                "Join Text, Text Layout",
                "",
            ),
            (
                "after basics#button.pressed",
                "Counter, Envelope",
                "Mask, Video, Lamp, Sun, Notes Out",
            ),
            (
                "after data#folder.files",
                "Image, Video, Sound, Model",
                "Save",
            ),
            (
                "after graphics#cel.image",
                "Screen, Composite, Blur, Levels",
                "",
            ),
            (
                "before graphics#motion-blur.motion",
                "Find Motion, Motion Map",
                "",
            ),
            ("after scene#distribute.places", "Instance, Render", ""),
            ("after scene#mesh.mesh", "Render, Object", ""),
            (
                "each scene#transform-3d.position",
                "Connect, Trail, Object, Pose, Instance",
                "Path, Lights",
            ),
            ("before signals#switch.case", "Number, Color, Sound", ""),
            (
                "before scene#instance.places",
                "Distribute",
                "Number, Clock, Notes",
            ),
            (
                "before scene#particles.forces",
                "Force, Gravity, Wind, Swirl, Turbulence",
                "Surface Shader",
            ),
        ] {
            let found = shelves(place, "");
            let named = |name: &&str| found.iter().any(|found| found == name);
            let missing: Vec<_> = wanted.split(", ").filter(|name| !named(name)).collect();
            let odd: Vec<_> = unwanted.split(", ").filter(named).collect();
            assert!(missing.is_empty() && odd.is_empty(), "{place}: {found:?}");
        }
        for (place, query, first) in [
            ("before scene#object.transform", "transform", "Transform 3D"),
            ("after graphics#cel.image", "previous", "Previous"),
        ] {
            assert_eq!(shelves(place, query)[0], first);
        }
        for (from, to, step) in [
            (
                "after graphics#paint.drawing",
                "graphics#composite.foreground",
                "@gemma/graphics#cel",
            ),
            (
                "after scene#object.object",
                "graphics#composite.foreground",
                "@gemma/scene#render",
            ),
            (
                "after basics#number.value",
                "graphics#composite.foreground",
                "",
            ),
        ] {
            let nodes = library.iter().filter(|(_, node)| node.listed);
            let nodes = nodes.map(|(key, node)| (&**key, &node.interface));
            let found = want(from).step(&want(&format!("before {to}")), nodes);
            assert_eq!(found.unwrap_or_default(), step, "{from}");
        }
    }
}
