use super::super::palette::PACKAGES;
use super::search::{Rank, Ranked, Search, Told, words};
use crate::editor::{
    catalog::{Library, NodeKind},
    plugs::{Grade, Seat, Want},
    sources::split,
    stash::{Kinds, Saved, nodes::SHELF},
};
use gemma::{Interface, project::Label};
use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

pub const LOST: &str = "?";
pub const LIKELY: &str = "!";
pub const NONE: &str = "-";
const FEW: usize = 9;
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
    pub broken: Option<String>,
    pub ends: Option<Arc<Interface>>,
}

#[derive(Default)]
pub struct Rack {
    pub kinds: HashMap<String, Vec<Ware>>,
    pub groups: Vec<Ware>,
    pub lost: Vec<Ware>,
    pub chosen: HashMap<String, Arc<Saved>>,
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

pub struct Found {
    pub shelves: Vec<Shelf>,
    pub fits: bool,
    pub sure: bool,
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
        let mut order = std::iter::once(LIKELY).chain(PACKAGES.map(|(package, _)| package));
        let place = order.position(|package| package == self.package);
        let after = match &*self.package {
            SHELF => 1,
            "" => 2,
            LOST => 3,
            _ => 0,
        };
        (
            place.unwrap_or(PACKAGES.len() + 1 + after),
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

    fn key(kind: &str, saved: &Saved) -> String {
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

pub fn kind_of(key: &str) -> &str {
    key.split('\n').next().unwrap_or(key)
}

impl Rack {
    pub fn find(&self, key: &str, library: &Library) -> Option<Item> {
        let Some((kind, path)) = key.split_once('\n') else {
            let node = library.get(key).filter(|node| node.listed);
            return Some(Item::node(key, node?));
        };
        let kept = self.kinds.get(kind).into_iter().flatten();
        let mut wares = kept.chain(&self.groups).chain(&self.lost);
        let ware = wares.find(|ware| ware.saved.path.as_os_str() == path)?;
        Some(Item::saved(ware, kind))
    }

    pub fn state<'a>(&'a self, item: &'a Item) -> Option<&'a Arc<Saved>> {
        match &item.ware {
            Some(ware) => Some(&ware.saved),
            None => self.chosen.get(&item.kind),
        }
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

    fn fits(&self, ends: &Interface) -> [bool; 2] {
        let grade = self.seat(ends).map(|(grade, ..)| grade);
        [grade.is_some(), grade == Some(Grade::Turns)]
    }

    fn is_met(&self, ends: &Interface) -> Option<bool> {
        let Self::Seat(want) = self else {
            return None;
        };
        let Some((grade, near)) = want.near(ends) else {
            return Some(false);
        };
        let named = !matches!(grade, Grade::Any | Grade::Form | Grade::Could);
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
            let main = &node.interface;
            let wares = wares.filter(|(_, ends, set)| !set || want.is_met_by(main, ends));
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
            let (home, id) = split(&library.get(kind_of(key))?.stem);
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
            matches!(node.stem.as_str(), gemma::TRANSMITTER | gemma::RECEIVER)
                && listed(key)
                && self.seat(&node.interface).is_some()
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
        .filter(|(_, node)| wish.fits(&node.interface) == [true, false])
        .count()
}

type Place = (usize, usize, String, String, usize);

struct Heap {
    sign: Sign,
    items: Vec<((Rank, Place), Item)>,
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

fn told<'a>(node: &'a NodeKind, labels: &Labels) -> Told<'a> {
    let (meta, ends) = (&node.metadata, &node.interface);
    let names = ends
        .labels
        .inputs
        .values()
        .chain(ends.labels.outputs.values());
    let words = ends
        .words
        .inputs
        .values()
        .chain(ends.words.outputs.values());
    Told {
        name: &meta.name,
        tags: &meta.tags,
        about: &meta.description,
        shelf: Sign::new(split(&node.stem).0, labels).name,
        stem: &node.stem,
        choices: meta.choices.keys().map(String::as_str).collect(),
        aside: names.chain(words).map(String::as_str).collect(),
        ..Told::default()
    }
}

fn told_by<'a>(saved: &'a Saved, by: &'a str) -> Told<'a> {
    Told {
        name: &saved.name,
        tags: &saved.tags,
        about: &saved.about,
        aside: vec![by],
        made: true,
        ..Told::default()
    }
}

impl Found {
    pub fn packages(&self) -> Vec<(Sign, Vec<Item>)> {
        self.shelves
            .iter()
            .filter_map(|shelf| {
                let sign = shelf.sign.clone()?;
                let items = shelf.rows.iter().flat_map(|row| row.items.iter().cloned());
                Some((sign, items.collect()))
            })
            .collect()
    }
}

pub fn stock(library: &Library, labels: &Labels, rack: &Rack, wish: Wish, query: &str) -> Found {
    let query = Search::new(query);
    let kinds = Kinds::of(library);
    let listed = |key: &str| listed(library, &kinds, key);
    let likely = match query.blank() {
        true => wish.likely(library, labels, rack, listed),
        false => vec![],
    };
    let better = !query.blank()
        && library.iter().any(|(key, node)| {
            query.within(&node.metadata.name)
                && listed(key)
                && wish.is_met(&node.interface) == Some(true)
        });
    let plain = query.blank() && matches!(wish, Wish::Any);
    let mut offers: Vec<(&str, Place, Item, Told)> = vec![];
    for (key, node) in library {
        if kinds.tile(key) != key {
            continue;
        }
        let name = node.metadata.name.to_lowercase();
        let place = |row, at, i| (row, at, name.clone(), node.stem.clone(), i);
        let fits = wish.fits(&node.interface);
        let seats = |ends: &Arc<Interface>| wish.fits(ends);
        let kept = rack.kinds.get(key).into_iter().flatten();
        let kept = kept.map(|ware| (ware, ware.ends.as_ref().map_or(fits, seats)));
        for (ware, [fits, turned]) in kept.clone() {
            let item = Item::saved(ware, key);
            if let Some(at) = likely.iter().position(|likely| *likely == item.key) {
                let told = Told {
                    fits,
                    turned,
                    ..Told::default()
                };
                offers.push((LIKELY, place(0, at, 0), item, told));
            }
        }
        let (home, id) = split(&node.stem);
        let first = likely.iter().position(|likely| likely == key);
        let package = first.map_or(home, |_| LIKELY);
        let groups = labels.get(home).map_or(&[][..], |label| &label.groups);
        let (row, at) = first.map_or_else(|| seat_in(groups, id), |at| (0, at));
        if listed(key) {
            let yields = better
                && query.names(&node.metadata.name)
                && wish.is_met(&node.interface) != Some(true);
            let [fits, turned] = fits;
            let told = Told {
                fits,
                turned,
                yields,
                ..told(node, labels)
            };
            offers.push((package, place(row, at, 0), Item::node(key, node), told));
        }
        let tuned = matches!(wish, Wish::Seat(_)) && listed(key);
        let kept = kept
            .filter(|(ware, _)| !query.blank() || tuned && ware.saved.channel.is_some())
            .enumerate();
        offers.extend(kept.map(|(i, (ware, [fits, turned]))| {
            let told = Told {
                fits,
                turned,
                ..told_by(&ware.saved, &node.metadata.name)
            };
            (package, place(row, at, i + 1), Item::saved(ware, key), told)
        }));
    }
    let place = |ware: &Ware, row| (row, 0, ware.saved.name.to_lowercase(), String::new(), 0);
    for ware in &rack.groups {
        let home = ware.saved.package.as_deref().unwrap_or(SHELF);
        let any = matches!(wish, Wish::Any);
        let seats = |ends: &Arc<Interface>| wish.fits(ends);
        let [fits, turned] = ware.ends.as_ref().map_or([any, false], seats);
        let told = Told {
            fits,
            turned,
            shelf: Sign::new(home, labels).name,
            ..told_by(&ware.saved, "group")
        };
        let item = Item::saved(ware, "");
        let first = likely.iter().position(|likely| *likely == item.key);
        let (package, place) = match first {
            Some(at) => (LIKELY, (0, at, String::new(), String::new(), 0)),
            None => {
                let row = labels.get(home).map_or(1, |label| label.groups.len() + 1);
                (home, place(ware, row))
            }
        };
        offers.push((package, place, item, told));
    }
    if query.blank() {
        offers.retain(|(.., told)| told.fits && !told.turned);
    } else {
        offers.extend(rack.lost.iter().map(|ware| {
            let node = ware.saved.node.as_deref().unwrap_or_default();
            let told = Told {
                fits: matches!(wish, Wish::Any),
                ..told_by(&ware.saved, node)
            };
            (LOST, place(ware, 1), Item::saved(ware, ""), told)
        }));
    }
    let (goods, told): (Vec<_>, Vec<_>) = offers
        .into_iter()
        .map(|(package, place, item, told)| ((package, place, item), told))
        .unzip();
    let Ranked { places, fits, sure } = match query.blank() {
        true => Ranked {
            places: vec![Some(Rank::default()); told.len()],
            fits: true,
            sure: true,
        },
        false => query.rank(&told),
    };
    let signed = fits && sure;
    let mut heaps: BTreeMap<&str, Heap> = BTreeMap::new();
    for ((package, place, item), rank) in goods.into_iter().zip(places) {
        let Some(rank) = rank else {
            continue;
        };
        let package = if signed { package } else { "" };
        let heap = heaps.entry(package).or_insert_with(|| Heap {
            sign: Sign::new(package, labels),
            items: vec![],
        });
        heap.items.push(((rank, place), item));
    }
    let mut heaps: Vec<_> = heaps.into_values().collect();
    for heap in &mut heaps {
        heap.items.sort_by(|(a, _), (b, _)| a.cmp(b));
    }
    heaps.sort_by_cached_key(|heap| {
        let best = heap.items.first().map(|((rank, _), _)| *rank);
        (best, heap.sign.place())
    });
    mark_twins(heaps.iter_mut().map(|heap| &mut heap.sign));
    let shelf = |Heap { sign, mut items }: Heap| {
        tell_apart(items.iter_mut().map(|(_, item)| item));
        let groups = labels.get(&sign.package);
        let groups = groups.map_or(&[][..], |label| &label.groups);
        let mut rows: Vec<Row> = vec![];
        let mut last = None;
        for ((_, (row, ..)), item) in items {
            if rows.is_empty() || plain && last != Some(row) {
                let name = match groups.get(row) {
                    Some((name, _)) => Some(name.clone()),
                    None if row == groups.len() && !groups.is_empty() => Some("More".into()),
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
            sign: signed.then_some(sign),
            rows,
        }
    };
    let shelves = heaps.into_iter().map(shelf).collect();
    Found {
        shelves,
        fits,
        sure,
    }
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

pub fn kin(library: &Library, labels: &Labels, wish: Wish, key: &str) -> Vec<Item> {
    let Some(own) = library.get(key) else {
        return vec![];
    };
    let kinds = Kinds::of(library);
    let words = |tag: &String| -> Vec<String> {
        let mut words = words(tag);
        words.retain(|word| word.chars().count() > 2);
        words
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
    use crate::editor::{catalog::Catalog, sources::Paths};
    use gemma_shared::Real as _;
    use serde_json::json;
    use std::fs;

    fn shop() -> (Library, Labels) {
        let folder = tempfile::tempdir_in("target").unwrap();
        let root = folder.path().real().unwrap();
        let write = |path: String, text: String| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let package = |key: &str, gemma: serde_json::Value, nodes: &[&str]| {
            let mut manifest = json!({ "name": key, "gemma": gemma });
            for id in nodes {
                manifest["gemma"]["nodes"][id] = format!("./{id}.js").into();
                let node = format!(
                    "export default class {{ static meta = {{ name: {:?} }} }}",
                    id.replace('-', " ")
                );
                write(format!("node_modules/{key}/{id}.js"), node);
            }
            write(
                format!("node_modules/{key}/package.json"),
                manifest.to_string(),
            );
        };
        package(
            "@gemma/math",
            json!({ "name": "Math", "groups": { "Decide": ["same", "above"], "Count": ["sum"] } }),
            &["sum", "above", "same", "rest"],
        );
        package("colors", json!({ "name": "Colors" }), &["shade", "tint"]);
        write(
            "nodes/own.js".into(),
            "export default class { static meta = { name: 'Own sum' } }".into(),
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
        let (mut library, labels) = shop();
        let mut rack = Rack::default();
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
        let stock = |query| stock(&library, &labels, &rack, Wish::Any, query).shelves;
        assert_eq!(
            mine(stock("")),
            [
                "Math | Decide: same, above; Count: sum; More: rest",
                "Colors | -: shade, tint",
                "Project | -: Own sum",
            ]
        );
        assert_eq!(
            mine(stock("sum")),
            ["Math | -: sum", "Project | -: Own sum"]
        );
        assert_eq!(mine(stock("shaed")), ["Colors | -: shade"]);
        let kin = kin(&library, &labels, Wish::Any, "@gemma/math#same");
        assert_eq!(kin.first().map(|item| &*item.name), Some("above"));

        let mut saved = Saved::default();
        saved.name = "Sky".into();
        saved.package = Some("landscapes".into());
        rack.groups.push(Ware {
            saved: Arc::new(saved),
            trouble: None,
            broken: None,
            ends: None,
        });
        let tint = Arc::make_mut(library.get_mut("colors#tint").unwrap());
        tint.metadata.name = "shade".into();
        let pages = self::stock(&library, &labels, &rack, Wish::Any, "").packages();
        let page = |name: &str| {
            &pages
                .iter()
                .find(|(sign, _)| sign.package == name)
                .unwrap()
                .1
        };
        assert_eq!(page("landscapes")[0].name, "Sky");
        let labels = page("colors")
            .iter()
            .filter_map(|item| item.origin.as_deref());
        assert!(labels.eq(["shade", "tint"]));
    }
}
