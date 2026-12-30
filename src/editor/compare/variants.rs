use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Shape<'a> {
    kind: &'a str,
    name: Option<&'a str>,
    settings: u64,
    cables: u64,
    at: [u32; 2],
}

struct Canvas<'a> {
    shapes: HashMap<&'a str, Shape<'a>>,
    links: HashMap<&'a str, Vec<(u64, &'a str)>>,
    index: Index<'a>,
}

fn digest(value: impl Hash) -> u64 {
    let mut hash = DefaultHasher::new();
    value.hash(&mut hash);
    hash.finish()
}

impl<'a> Canvas<'a> {
    fn new(workspace: &'a Workspace) -> Self {
        let graph = &workspace.graph;
        let index = Index::of(graph);
        let places = workspace.layout.places();
        let kind = |id: &str| index.nodes.get(id).map_or("", |n| &n.kind);
        let mut links = HashMap::<&str, Vec<(u64, &str)>>::new();
        let mut cables = HashMap::<&str, Vec<u64>>::new();
        for wire in &graph.connections {
            let (a, b) = (&wire.from, &wire.to);
            for (here, there, input) in [(a, b, false), (b, a, true)] {
                let signature = (input, &here.port, kind(&there.node), &there.port, wire.late);
                links
                    .entry(&here.node)
                    .or_default()
                    .push((digest(signature), &there.node));
                cables
                    .entry(&here.node)
                    .or_default()
                    .push(digest(signature));
            }
        }
        let nodes = graph.nodes.iter().map(|n| {
            (
                &*n.id,
                n.name.as_deref(),
                digest((
                    n.args.iter().collect::<Vec<_>>(),
                    n.config.iter().collect::<Vec<_>>(),
                )),
            )
        });
        let groups = graph
            .groups
            .iter()
            .map(|g| (&*g.id, Some(&*g.name), digest((&g.inputs, &g.outputs))));
        let shapes = nodes
            .chain(groups)
            .map(|(id, name, settings)| {
                let mut ports = cables.remove(id).unwrap_or_default();
                ports.sort_unstable();
                let p = places.get(id).copied().unwrap_or_default();
                let at = [p.x, p.y].map(|v| f32::from(v).to_bits());
                (
                    id,
                    Shape {
                        kind: kind(id),
                        name,
                        settings,
                        cables: digest(ports),
                        at,
                    },
                )
            })
            .collect();
        Self {
            shapes,
            index,
            links,
        }
    }

    fn match_group(
        &self,
        other: &Self,
        left: &str,
        right: &str,
        ids: &mut HashMap<String, String>,
        ambiguous: &mut HashSet<String>,
    ) {
        let (a, b) = (self.index.groups[left], other.index.groups[right]);
        let mut seats = HashMap::<_, Vec<_>>::new();
        let mut counts = HashMap::new();
        for id in &a.members {
            let s = self.shapes[id.as_str()];
            *counts.entry((s.kind, s.at)).or_insert(0) += 1;
        }
        for id in &b.members {
            let s = other.shapes[id.as_str()];
            seats.entry((s.kind, s.at)).or_default().push(id);
        }
        let mut available: BTreeMap<_, _> = b.members.iter().map(|id| (id.as_str(), id)).collect();
        let mut pairs = vec![];
        let mut rest = vec![];
        for id in &a.members {
            let x = self.shapes[id.as_str()];
            let key = (x.kind, x.at);
            if counts[&key] == 1
                && let Some(&[target]) = seats.get(&key).map(Vec::as_slice)
            {
                pairs.push((id, target));
                ids.insert(id.clone(), target.clone());
                available.remove(target.as_str());
            } else {
                rest.push((id, x));
            }
        }
        let ends = [(a.inlet(), b.inlet()), (a.outlet(), b.outlet())];
        ids.extend(ends.clone());
        let mut unpaired: HashMap<_, _> = rest.iter().map(|(id, _)| (id.as_str(), *id)).collect();
        let mut frontier: Vec<_> = pairs
            .iter()
            .copied()
            .chain(ends.iter().map(|(a, b)| (a, b)))
            .collect();
        let links = |canvas: &Self, id: &str| {
            let mut unique = BTreeMap::new();
            for &(tag, neighbor) in canvas.links.get(id).into_iter().flatten() {
                unique
                    .entry(tag)
                    .and_modify(|link| *link = None)
                    .or_insert(Some(neighbor));
            }
            unique
        };
        while !frontier.is_empty() && !unpaired.is_empty() && !available.is_empty() {
            let mut proposed = BTreeMap::<_, BTreeSet<_>>::new();
            let mut reserved = BTreeMap::<_, BTreeSet<_>>::new();
            for (from, to) in std::mem::take(&mut frontier) {
                let on_right = links(other, to);
                for (tag, neighbor) in links(self, from) {
                    let (Some(source), Some(Some(target))) = (neighbor, on_right.get(&tag)) else {
                        continue;
                    };
                    if let Some(&source) = unpaired.get(source)
                        && let Some(&target) = available.get(*target)
                        && self.shapes[source.as_str()].kind == other.shapes[target.as_str()].kind
                    {
                        proposed.entry(source).or_default().insert(target);
                        reserved.entry(target).or_default().insert(source);
                    }
                }
            }
            for (source, targets) in proposed {
                let target = *targets.first().unwrap();
                if targets.len() != 1 || reserved[target].len() != 1 {
                    ambiguous.insert(source.clone());
                    ambiguous.extend(targets.into_iter().cloned());
                    continue;
                }
                unpaired.remove(source.as_str());
                available.remove(target.as_str());
                ids.insert(source.clone(), target.clone());
                pairs.push((source, target));
                frontier.push((source, target));
            }
        }
        rest.retain(|(id, _)| unpaired.contains_key(id.as_str()));
        let mut bids = vec![];
        for (id, x) in rest {
            let known = self.links.get(id.as_str()).into_iter().flatten();
            let known: Vec<_> = known
                .filter_map(|(tag, other)| Some((*tag, ids.get(*other)?.as_str())))
                .collect();
            for &target in available.values() {
                let y = other.shapes[target.as_str()];
                if x.kind != y.kind {
                    continue;
                }
                let neighbors = other
                    .links
                    .get(target.as_str())
                    .into_iter()
                    .flatten()
                    .filter(|link| known.contains(link))
                    .count();
                let score = 6 * u8::from(x.name.is_some() && x.name == y.name)
                    + 4 * u8::from(x.cables == y.cables)
                    + 2 * u8::from(x.settings == y.settings)
                    + 3 * u8::from(x.at == y.at);
                let [ax, ay] = x.at.map(f32::from_bits);
                let [bx, by] = y.at.map(f32::from_bits);
                let distance = (ax - bx).powi(2) + (ay - by).powi(2);
                bids.push((
                    (neighbors, score, std::cmp::Reverse(distance.to_bits())),
                    id,
                    target,
                ));
            }
        }
        bids.sort_unstable_by(|a, b| b.cmp(a));
        let mut paired = HashSet::new();
        let mut bids = bids.as_slice();
        while let Some(&(score, _, _)) = bids.first() {
            let at = bids.partition_point(|x| x.0 == score);
            let mut left = HashMap::<_, Vec<_>>::new();
            let mut right = HashMap::<_, Vec<_>>::new();
            for &(_, source, target) in &bids[..at] {
                if !paired.contains(source) && available.contains_key(target.as_str()) {
                    left.entry(source).or_default().push(target);
                    right.entry(target).or_default().push(source);
                }
            }
            for &(_, source, target) in &bids[..at] {
                if let Some(to) = left.get(source)
                    && to.contains(&target)
                {
                    if to.len() > 1 || right[target].len() > 1 {
                        ambiguous.extend([source.clone(), target.clone()]);
                    }
                    if !paired.contains(source) && available.remove(target.as_str()).is_some() {
                        paired.insert(source);
                        ids.insert(source.clone(), target.clone());
                        pairs.push((source, target));
                    }
                }
            }
            bids = &bids[at..];
        }
        for (source, target) in pairs {
            if self.index.groups.contains_key(source.as_str()) {
                self.match_group(other, source, target, ids, ambiguous);
            }
        }
    }
}

pub(super) fn align(
    old: &mut Workspace,
    now: &Workspace,
    group: &str,
    source: Option<&str>,
) -> HashSet<String> {
    let mut ambiguous = HashSet::new();
    let mut ids = HashMap::new();
    if source.is_none() {
        ids.extend(old.layout.stack().iter().map(|id| (id.clone(), id.clone())));
    }
    let from = source.unwrap_or(group);
    ids.insert(from.to_owned(), group.to_owned());
    Canvas::new(old).match_group(&Canvas::new(now), from, group, &mut ids, &mut ambiguous);
    let taken: HashMap<_, _> = now
        .graph
        .project()
        .map(|entry| (entry.id, entry.parked.is_some()))
        .collect();
    let mut next = 1;
    let mut fresh = |kind: &str| {
        let stem = gemma::node_id(kind);
        loop {
            let id = format!("{stem}-{next}");
            next += 1;
            if !taken.contains_key(id.as_str()) {
                return id;
            }
        }
    };
    for entry in old.graph.project().filter(|e| e.parked.is_none()) {
        if !ids.contains_key(entry.id)
            || source.is_none() && ids[entry.id] == entry.id && taken.get(entry.id) == Some(&true)
        {
            let new = fresh(entry.kind.unwrap_or("group"));
            ids.insert(entry.id.to_owned(), new);
        }
    }
    for g in &old.graph.groups {
        let target = &ids[&g.id];
        let ends = [
            (g.inlet(), format!("{target}/in")),
            (g.outlet(), format!("{target}/out")),
        ];
        ids.extend(ends);
    }
    let rename = |id: &mut String| {
        if let Some(new) = ids.get(id) {
            id.clone_from(new);
        }
    };
    old.layout.rename(&ids);
    for node in &mut old.graph.nodes {
        rename(&mut node.id);
    }
    let current = Index::of(&now.graph);
    for g in &mut old.graph.groups {
        let copied = source.is_some() || taken.get(g.id.as_str()) == Some(&true);
        rename(&mut g.id);
        g.members.iter_mut().for_each(rename);
        if copied && g.independent {
            g.identity = current
                .groups
                .get(g.id.as_str())
                .and_then(|other| other.identity.clone())
                .or_else(|| Some(crate::peers::group_identity()));
        }
        if source.is_none() && g.id == group {
            g.variants
                .clone_from(&now.graph.group(group).unwrap().variants);
        } else if copied && let Some(variants) = &mut g.variants {
            let here = current
                .groups
                .get(g.id.as_str())
                .and_then(|g| g.variants.as_deref());
            Arc::make_mut(variants).align(here, &mut fresh, crate::peers::group_identity);
        }
    }
    for wire in &mut old.graph.connections {
        rename(&mut wire.from.node);
        rename(&mut wire.to.node);
    }
    old.brought = std::mem::take(&mut old.brought)
        .into_iter()
        .map(|(mut id, mut main)| {
            rename(&mut id);
            rename(&mut main);
            (id, main)
        })
        .collect();
    old.resources = std::mem::take(&mut old.resources)
        .into_iter()
        .map(|(mut id, fields)| {
            rename(&mut id);
            (id, fields)
        })
        .collect();
    ambiguous
        .into_iter()
        .map(|mut id| {
            rename(&mut id);
            id
        })
        .collect()
}

impl Before {
    pub fn variant(
        now: &Workspace,
        id: &str,
        name: String,
        spec: &gemma::Interface,
    ) -> Result<Self, String> {
        let mut sheet = now.sheet();
        sheet.resources.clone_from(&now.resources);
        let sheet = sheet.vary(
            id,
            gemma::Change::Pick(name.clone()),
            spec,
            &mut |_| unreachable!(),
            crate::peers::group_identity,
        )?;
        let mut workspace = Workspace::from(sheet);
        workspace.layout.complete(&workspace.graph);
        let ambiguous = align(&mut workspace, now, id, None);
        Ok(Self {
            title: name,
            workspace,
            extras: Extras {
                ambiguous,
                ..Default::default()
            },
            cards: None,
            group: Some(id.into()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_copy_has_no_changes_until_a_control_moves() {
        let original = Workspace::parse(br#"{"nodes":{"g":{"nodes":{"first":{"kind":"dial","at":[0,0],"values":{"angle":30}},"second":{"kind":"dial","at":[400,0],"values":{"angle":60}}}}}}"#).unwrap();
        let spec = gemma::Interface::default();
        let mut next = 0;
        let copied = original
            .sheet()
            .vary(
                "g",
                gemma::Change::New("Morning".into()),
                &spec,
                &mut |_| {
                    next += 1;
                    format!("new-{next}")
                },
                || unreachable!(),
            )
            .unwrap();
        let mut now = Workspace::from(copied);
        now.layout.complete(&now.graph);
        now.graph.nodes.reverse();
        let diff = |now: &Workspace| {
            let old = Before::variant(now, "g", "Original".into(), &spec).unwrap();
            compare(&old.workspace, now, &old.extras)
        };
        assert!(diff(&now).is_empty());
        now.graph.nodes[0].config.insert("angle".into(), 15.into());
        let changes = diff(&now);
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].card.as_ref(), Some(&now.graph.nodes[0].id));
        assert!(changes[0].text.contains("60 → 15"));
        now.graph.nodes[0].config.insert("angle".into(), 30.into());
        now.graph.nodes[1].config.insert("angle".into(), 60.into());
        let swapped = diff(&now);
        assert_eq!(swapped.len(), 2);
        assert!(
            swapped
                .iter()
                .all(|d| matches!(d.change, Change::Setting(_)))
        );
    }
}
