use super::*;
use crate::editor::{
    catalog::Catalog,
    document::{Document, Refusal},
    stash::{Kinds, Saved},
    workspace::Layout,
};
use gemma::{Interface, Interfaces, Ports};

pub(in crate::editor) struct Review {
    pub now: Workspace,
    pub interfaces: Interfaces,
    pub id: String,
    pub saved: Arc<Saved>,
}

pub(in crate::editor) struct Update {
    pub original: Workspace,
    pub proof: stash::Proof,
    pub saved: Arc<Saved>,
    pub edited: bool,
    pub lost: Vec<Connection>,
    pub others: Option<Batch>,
}

#[derive(Clone)]
pub(in crate::editor) struct Batch {
    pub page: Workspace,
    pub ids: Vec<String>,
    pub lost: Vec<Connection>,
}

pub(in crate::editor) struct Refresh {
    pub expected: Graph,
    pub proof: stash::Proof,
    pub saved: Arc<Saved>,
    pub page: Workspace,
    pub ids: Vec<String>,
}

struct Replacement {
    arguments: HashMap<String, HashSet<String>>,
    clip: Workspace,
    main: String,
    interface: Arc<Interface>,
}

impl Saved {
    pub fn updates(&self, group: &NodeGroup) -> bool {
        self.origin
            .as_ref()
            .zip(group.origin.as_ref())
            .is_some_and(|(new, old)| new.source == old.source && new.saved != old.saved)
    }
}

fn ports(
    graph: &Graph,
    id: &str,
    old: &Ports,
    new: &Ports,
    input: bool,
) -> HashMap<String, String> {
    let mut matches = HashMap::new();
    let mut choices = vec![];
    let mut names = vec![];
    let wired: HashSet<_> = graph
        .connections
        .iter()
        .map(|wire| if input { &wire.to } else { &wire.from })
        .filter(|end| end.node == id)
        .map(|end| &end.port)
        .collect();
    let mut candidates: Vec<_> = old.iter().enumerate().collect();
    candidates.sort_by_key(|(_, (port, _))| !wired.contains(port));
    for (at, (name, shape)) in candidates {
        if new.contains_key(name) {
            matches.insert(name.clone(), name.clone());
            continue;
        }
        let mut options: Vec<_> = new
            .iter()
            .enumerate()
            .filter_map(|(index, (key, next))| {
                if old.contains_key(key) {
                    return None;
                }
                let (wanted, given) = if input { (next, shape) } else { (shape, next) };
                (wanted.connects(given) || wanted.is_open() || given.is_open()).then_some((
                    (shape != next, wanted.rewrites(given), index.abs_diff(at)),
                    index,
                ))
            })
            .collect();
        options.sort();
        choices.push(options.into_iter().map(|(_, i)| i).collect());
        names.push(name);
    }
    for (i, slot) in document::match_inputs(&choices, new.len())
        .into_iter()
        .enumerate()
    {
        if let Some(at) = slot {
            matches.insert(names[at].clone(), new.get_index(i).unwrap().0.clone());
        }
    }
    matches
}

fn reconnect(
    page: &mut Workspace,
    id: &str,
    inputs: &HashMap<String, String>,
    outputs: &HashMap<String, String>,
    lost: &mut Vec<Connection>,
) {
    page.graph.connections.retain_mut(|wire| {
        let from = (wire.from.node == id).then(|| outputs.get(&wire.from.port));
        let to = (wire.to.node == id).then(|| inputs.get(&wire.to.port));
        if from == Some(None) || to == Some(None) {
            lost.push(wire.clone());
            return false;
        }
        if let Some(Some(name)) = from {
            wire.from.port.clone_from(name);
        }
        if let Some(Some(name)) = to {
            wire.to.port.clone_from(name);
        }
        true
    });
    page.layout.plugs.retain_mut(|plug| {
        let end = &mut plug.endpoint;
        if end.node != id {
            return true;
        }
        let names = if plug.input { inputs } else { outputs };
        let Some(name) = names.get(&end.port) else {
            return false;
        };
        end.port.clone_from(name);
        true
    });
}

impl Update {
    pub fn warning(&self, worker: &Worker) -> Option<String> {
        let end = |e: &Endpoint, input| {
            let card = worker.thing(&e.node).unwrap_or_else(|| e.node.clone());
            let port = worker
                .snapshot
                .interfaces
                .get(&e.node)
                .map_or_else(|| e.port.clone(), |spec| spec.name(input, &e.port));
            format!("{card} › {port}")
        };
        let list = |lost: &[Connection]| {
            lost.iter()
                .map(|wire| format!("{} → {}", end(&wire.from, false), end(&wire.to, true)))
                .collect::<Vec<_>>()
                .join("   ·   ")
        };
        let mut lines = vec![];
        if !self.lost.is_empty() {
            lines.push(format!("Disconnects   {}", list(&self.lost)));
        }
        if let Some(batch) = &self.others {
            let other = if self.edited {
                &batch.lost[..]
            } else {
                &batch.lost[self.lost.len()..]
            };
            if !other.is_empty() {
                lines.push(format!("Updating all disconnects   {}", list(other)));
            }
        }
        (!lines.is_empty()).then(|| lines.join("   ·   "))
    }

    pub fn sockets(
        &self,
        before: &Workspace,
        now: &worker::Snapshot,
        saved: &worker::Snapshot,
        id: &str,
    ) -> Option<Workspace> {
        let old = now.interfaces.get(id)?;
        let new = saved.interfaces.get(id)?;
        let inputs = ports(&now.graph, id, &old.inputs, &new.inputs, true);
        let outputs = ports(&now.graph, id, &old.outputs, &new.outputs, false);
        let mut page = self.original.clone();
        let old = page.graph.group(id)?;
        if self.edited && (old.inputs.len() != inputs.len() || old.outputs.len() != outputs.len()) {
            return None;
        }
        let inlet = old.inlet();
        let outlet = old.outlet();
        page.graph.connections.retain_mut(|wire| {
            for (end, node, mapping) in [
                (&mut wire.from, &inlet, &inputs),
                (&mut wire.to, &outlet, &outputs),
            ] {
                if end.node == *node {
                    let Some(name) = mapping.get(&end.port) else {
                        return false;
                    };
                    end.port.clone_from(name);
                }
            }
            true
        });
        let to = before.graph.group(id)?;
        let group = page.graph.groups.iter_mut().find(|g| g.id == id)?;
        if let Some(variants) = &mut group.variants {
            for (input, names, mapping) in [
                (true, &group.inputs, &inputs),
                (false, &group.outputs, &outputs),
            ] {
                for name in names {
                    let other = mapping.get(name);
                    if other != Some(name) {
                        Arc::make_mut(variants).port(input, name, other.map(String::as_str));
                    }
                }
            }
        }
        group.inputs.clone_from(&to.inputs);
        group.outputs.clone_from(&to.outputs);
        reconnect(&mut page, id, &inputs, &outputs, &mut vec![]);
        Some(page)
    }
}

impl Replacement {
    fn prepare(saved: &Saved, doc: &mut Document, catalog: &Catalog) -> Result<Self, String> {
        let kinds = Kinds::of(&catalog.entries);
        if let Some(trouble) = kinds.trouble(saved) {
            return Err(trouble);
        }
        let (mut clip, main) = saved.open()?;
        let channels = std::mem::take(&mut clip.graph.channels);
        clip.graph = document::excerpt(
            &clip.graph,
            &Default::default(),
            std::slice::from_ref(&main),
            false,
        )
        .0;
        clip.graph.channels = channels;
        clip.brought.retain(|helper, owner| {
            clip.graph.place(helper).is_some() && clip.graph.place(owner).is_some()
        });
        clip.layout.complete(&clip.graph);
        let portable = clip
            .graph
            .nodes
            .iter()
            .map(|n| n.kind.clone())
            .collect::<Vec<_>>();
        for node in &mut clip.graph.nodes {
            let key = kinds
                .key(&node.kind)
                .ok_or("The group needs a missing node.")?;
            catalog.ensure(doc, key)?;
            node.kind = key.into();
        }
        let (nodes, _) = doc
            .live
            .rehearse(&clip.graph, false)
            .map_err(|e| e.to_string())?;
        clip.find_files(&catalog.entries, &nodes);
        let routes = clip.graph.routes().map_err(|e| e.to_string())?;
        clip.graph
            .check_variants(&routes, &nodes)
            .map_err(|e| e.to_string())?;
        let interface = clip
            .graph
            .interfaces(&routes, &nodes)
            .remove(&main)
            .ok_or("The saved group is missing.")?;
        for (node, stem) in clip.graph.nodes.iter_mut().zip(portable) {
            node.kind = stem;
        }
        let arguments = saved
            .stems()
            .filter_map(|stem| {
                let kind = &catalog.entries[kinds.key(stem)?];
                Some((
                    stem.to_owned(),
                    kind.metadata.args.keys().cloned().collect(),
                ))
            })
            .collect();
        Ok(Self {
            arguments,
            clip,
            main,
            interface,
        })
    }

    fn replace(
        &self,
        page: &mut Workspace,
        id: &str,
        spec: &Interface,
        lost: &mut Vec<Connection>,
    ) -> Result<(HashSet<String>, Vec<String>), String> {
        let mut clip = self.clip.clone();
        let old = page.graph.group(id).ok_or("The group is gone.")?;
        if let Some(active) = old.variants.as_ref().map(|v| &v.active)
            && let Some(variants) = clip
                .graph
                .group(&self.main)
                .and_then(|g| g.variants.as_ref())
            && *active != variants.active
            && variants.names().any(|v| v == active)
        {
            let picked = clip.sheet().vary(
                &self.main,
                gemma::Change::Pick(active.clone()),
                spec,
                &mut |_| unreachable!(),
                crate::peers::group_identity,
            )?;
            clip = Workspace::from(picked);
            clip.layout.complete(&clip.graph);
        }
        let ambiguous = variants::align(&mut clip, page, id, Some(&self.main));
        let inputs = ports(&page.graph, id, &spec.inputs, &self.interface.inputs, true);
        let outputs = ports(
            &page.graph,
            id,
            &spec.outputs,
            &self.interface.outputs,
            false,
        );
        let group = clip
            .graph
            .groups
            .iter_mut()
            .find(|g| g.id == id)
            .ok_or("The saved group is missing.")?;
        group.name.clone_from(&old.name);
        group.paper = old.paper;
        group.identity.clone_from(&old.identity);
        group.independent = old.independent;
        group.origin.clone_from(&old.origin);
        let group = clip.graph.group(id).unwrap();
        let mut warnings = vec![];
        if let Some(variants) = &old.variants {
            if group
                .variants
                .as_ref()
                .is_none_or(|v| v.active != variants.active)
            {
                warnings.push(format!("Active variant · {}", variants.active));
            }
            let saved = group
                .variants
                .as_ref()
                .map(|v| v.controls())
                .unwrap_or_default();
            for (name, controls) in variants.controls() {
                if saved.get(&name) != Some(&controls) {
                    warnings.push(format!("{name} · Keep {}", controls.join(", ")));
                }
            }
        }
        let mut controls = vec![];
        for from in &old.inputs {
            let was = page.graph.fed(old, from);
            let next = inputs
                .get(from)
                .map(|to| clip.graph.fed(group, to))
                .unwrap_or_default();
            for end in &was {
                let Some(value) = page
                    .graph
                    .nodes
                    .iter()
                    .find(|n| n.id == end.node)
                    .and_then(|n| n.config.get(&end.port))
                else {
                    continue;
                };
                let matched = clip.graph.nodes.iter().any(|n| n.id == end.node);
                let destinations = if next.contains(end) || matched && next.is_empty() {
                    vec![*end]
                } else if was.len() == 1 && next.len() == 1 {
                    next.clone()
                } else {
                    vec![]
                };
                if destinations.is_empty() || ambiguous.contains(&end.node) {
                    warnings.push(format!(
                        "Keep {from} · {} › {} = {}",
                        end.node,
                        end.port,
                        super::value(Some(value))
                    ));
                }
                for dest in destinations {
                    controls.push((dest.clone(), value.clone()));
                }
            }
        }
        for (end, value) in controls {
            if let Some(new) = clip.graph.nodes.iter_mut().find(|n| n.id == end.node) {
                new.config.insert(end.port, value);
            }
        }
        channels(page, &mut clip, &self.arguments);
        let mut inside: HashSet<String> = page
            .graph
            .contents(id)
            .into_iter()
            .map(str::to_owned)
            .collect();
        let ends: Vec<_> = page
            .graph
            .groups
            .iter()
            .filter(|g| g.id == id || inside.contains(&g.id))
            .flat_map(|g| [g.inlet(), g.outlet()])
            .collect();
        inside.extend(ends);
        page.graph
            .connections
            .retain(|wire| !inside.contains(&wire.from.node) && !inside.contains(&wire.to.node));
        reconnect(page, id, &inputs, &outputs, lost);
        page.graph.nodes.retain(|n| !inside.contains(&n.id));
        page.graph
            .groups
            .retain(|g| g.id != id && !inside.contains(&g.id));
        page.brought
            .retain(|key, owner| !inside.contains(key) && !inside.contains(owner));
        page.resources.retain(|key, _| !inside.contains(key));
        page.brought.extend(clip.brought);
        page.resources.extend(clip.resources);
        page.graph.nodes.extend(clip.graph.nodes);
        page.graph.groups.extend(clip.graph.groups);
        page.graph.connections.extend(clip.graph.connections);
        page.layout.replace_inside(id, &inside, clip.layout);
        page.graph.routes().map_err(|e| e.to_string())?;
        Ok((ambiguous, warnings))
    }
}

fn channels(
    page: &mut Workspace,
    clip: &mut Workspace,
    arguments: &HashMap<String, HashSet<String>>,
) {
    let links = |w: &Workspace| {
        let mut found = BTreeMap::new();
        for p in w.graph.project() {
            if let Some(resources) = p.resources.or_else(|| w.resources.get(p.id)) {
                for (key, (send, name)) in &resources.channels {
                    found.insert((p.id.to_string(), key.clone()), (*send, name.clone()));
                }
            }
        }
        found
    };
    let fresh = links(clip);
    if fresh.is_empty() {
        return;
    }
    let current = links(page);
    let mut taken: Vec<_> = page
        .graph
        .channels
        .iter()
        .map(|c| c.name.clone())
        .chain(current.values().map(|(_, n)| n.clone()))
        .collect();
    let mut names = BTreeMap::new();
    for (key, (send, name)) in &fresh {
        if *send && let Some((true, here)) = current.get(key) {
            names.insert(name.clone(), here.clone());
        }
    }
    for (send, name) in fresh.values() {
        if *send && !names.contains_key(name) {
            let target = document::free_name(name, &taken);
            taken.push(target.clone());
            names.insert(name.clone(), target);
        }
    }
    for (send, name) in fresh.values() {
        let target = names.get(name).unwrap_or(name);
        if page.graph.stored(target).is_none() && (*send || clip.graph.stored(name).is_some()) {
            let mut channel = clip
                .graph
                .stored(name)
                .cloned()
                .unwrap_or_else(|| gemma::Channel::called(name));
            channel.name.clone_from(target);
            page.graph.channels.push(channel);
        }
    }
    clip.graph.update_project(|node| {
        if let Some(resources) = node.resources.or_else(|| clip.resources.get_mut(node.id)) {
            for (key, (_, name)) in &mut resources.channels {
                if let Some(new) = names.get(name)
                    && new != name
                {
                    let argument = node.args.contains_key(key)
                        || arguments
                            .get(node.kind)
                            .is_some_and(|args| args.contains(key));
                    let map = if argument {
                        &mut *node.args
                    } else {
                        &mut *node.config
                    };
                    map.insert(key.clone(), gemma::Channel::address(new).into());
                    name.clone_from(new);
                }
            }
        }
    });
}

fn rehearse(page: &Workspace, doc: &mut Document, catalog: &Catalog) -> Result<Interfaces, String> {
    let kinds = Kinds::of(&catalog.entries);
    let mut graph = page.graph.clone();
    for node in &mut graph.nodes {
        let key = kinds
            .key(&node.kind)
            .ok_or_else(|| format!("Missing node {}", node.kind))?;
        catalog.ensure(doc, key)?;
        node.kind = key.into();
    }
    let (nodes, _) = doc
        .live
        .rehearse(&graph, false)
        .map_err(|e| e.to_string())?;
    Ok(nodes)
}

fn check_cables(
    batch: &mut Batch,
    original: &Workspace,
    current: &Interfaces,
    doc: &mut Document,
    catalog: &Catalog,
) -> Result<(), String> {
    let old = original.graph.astray(
        &original.graph.routes().map_err(|e| e.to_string())?,
        current,
    );
    let page = &mut batch.page;
    loop {
        let nodes = rehearse(page, doc, catalog)?;
        let graph = &page.graph;
        let routes = graph.routes().map_err(|e| e.to_string())?;
        let bad = graph.astray(&routes, &nodes);
        let mut remove = HashSet::new();
        for wire in &graph.connections {
            if !bad.contains_key(&wire.to) || old.contains_key(&wire.to) {
                continue;
            }
            if batch.ids.contains(&wire.from.node) || batch.ids.contains(&wire.to.node) {
                remove.insert(wire.to.clone());
            }
            for port in routes.passed(&wire.from) {
                if let Some(id) = port.node.strip_suffix("/in")
                    && batch.ids.iter().any(|s| s == id)
                {
                    remove.insert(Endpoint {
                        node: id.to_owned(),
                        port: port.port.clone(),
                    });
                }
            }
        }
        let all = graph.interfaces(&routes, &nodes);
        for wire in &graph.connections {
            if !batch.ids.contains(&wire.from.node) && !batch.ids.contains(&wire.to.node) {
                continue;
            }
            if let Some(input) = all
                .get(&wire.to.node)
                .and_then(|spec| spec.inputs.get(&wire.to.port))
                && let Some(output) = all
                    .get(&wire.from.node)
                    .and_then(|spec| spec.outputs.get(&wire.from.port))
                && !input.is_open()
                && !output.is_open()
                && !input.connects(output)
                && !old.contains_key(&wire.to)
            {
                remove.insert(wire.to.clone());
            }
        }
        let count = batch.lost.len();
        page.graph.connections.retain(|wire| {
            if !remove.contains(&wire.to) {
                return true;
            }
            let original = original.graph.connections.iter().find(|w| {
                w.to.node == wire.to.node
                    && w.from.node == wire.from.node
                    && (w.to.port == wire.to.port || w.from.port == wire.from.port)
            });
            batch.lost.push(original.unwrap_or(wire).clone());
            false
        });
        if count == batch.lost.len() {
            page.graph
                .check_variants(&routes, &nodes)
                .map_err(|e| e.to_string())?;
            return Ok(());
        }
    }
}

impl Batch {
    fn finish(
        &mut self,
        saved: &Saved,
        project: &Project,
        proof: &mut stash::Proof,
    ) -> Result<(), String> {
        let Some(origin) = &saved.origin else {
            return Ok(());
        };
        let mut origins = self.page.origins(&self.ids, project, proof, origin);
        self.page.graph.set_origins(&mut origins);
        self.page.checked().map_err(|e| e.to_string())?;
        Ok(())
    }
}

impl Review {
    pub fn prepare(self, doc: &mut Document, catalog: &Catalog) -> Result<Before, String> {
        let Self {
            now,
            id,
            saved,
            interfaces,
        } = self;
        saved.check()?;
        let source = saved.origin.as_ref().ok_or("The group is unavailable.")?;
        let replacement = Replacement::prepare(&saved, doc, catalog)?;
        let group = now
            .graph
            .group(&id)
            .filter(|g| saved.updates(g))
            .ok_or("The group changed.")?;
        let mut candidates: Vec<_> = now
            .graph
            .groups
            .iter()
            .filter_map(|g| Some((g.id.clone(), g.origin.clone()?)))
            .collect();
        candidates.extend(
            now.graph
                .project()
                .filter_map(|p| Some((p.id.to_owned(), p.parked?.origin.clone()?))),
        );
        candidates.retain(|(_, o)| o.source == source.source && o.saved != source.saved);
        let ids: Vec<_> = candidates.iter().map(|(id, _)| id.clone()).collect();
        let mut proof = stash::Proof::default();
        let current = now.fingerprints(&ids, &catalog.sources.project, &mut proof);
        let mut extras = Extras {
            external: true,
            ..Default::default()
        };
        let twins = stash::nodes::Twins::of(&catalog.entries);
        for stem in saved.stems() {
            if let Some((_, own)) = twins.find(stem) {
                let file = catalog.sources.path(&own.stem);
                let library = proof.get(file);
                if library.as_deref() != Some(&stash::digest(own.source.as_bytes()))
                    || catalog
                        .sources
                        .project
                        .nodes
                        .get(stem)
                        .is_some_and(|file| proof.get(file.clone()) != library)
                {
                    extras.code.insert(stem.to_owned());
                }
            }
        }
        let mut first = Batch {
            page: now.clone(),
            ids: vec![id.clone()],
            lost: vec![],
        };
        let (ambiguous, warnings) =
            replacement.replace(&mut first.page, &id, &interfaces[&id], &mut first.lost)?;
        extras.ambiguous = ambiguous;
        extras.notices = warnings;
        check_cables(&mut first, &now, &interfaces, doc, catalog)?;
        differences(
            &id,
            &mut first.page,
            &now,
            &saved,
            &catalog.sources.project,
            &mut proof,
            &mut extras,
        );
        let edited = current.get(&id) != Some(&group.origin.as_ref().unwrap().placed)
            || !extras.notices.is_empty()
            || !extras.code.is_empty()
            || !extras.ambiguous.is_empty();
        if !edited {
            first.finish(&saved, &catalog.sources.project, &mut proof)?;
        }
        let mut batch = if edited {
            Batch {
                page: now.clone(),
                ids: vec![],
                lost: vec![],
            }
        } else {
            first.clone()
        };
        let start = batch.ids.len();
        if extras.code.is_empty() {
            for (other, origin) in candidates {
                if other == id || current.get(&other) != Some(&origin.placed) {
                    continue;
                }
                let mut steps = vec![];
                let mut page = if batch.page.graph.group(&other).is_some() {
                    batch.page.clone()
                } else {
                    let Ok(shown) = batch.page.sheet().reveal(&other, &mut steps) else {
                        continue;
                    };
                    Workspace::from(shown)
                };
                let mut lost = vec![];
                let mut specs = None;
                let spec = if let Some(spec) = interfaces.get(&other) {
                    spec.clone()
                } else {
                    let nodes = rehearse(&page, doc, catalog)?;
                    let routes = page.graph.routes().map_err(|e| e.to_string())?;
                    let spec = page.graph.interfaces(&routes, &nodes)[&other].clone();
                    specs = Some(nodes);
                    spec
                };
                let old = specs.map(|s| (page.clone(), s));
                let (uncertain, problems) =
                    replacement.replace(&mut page, &other, &spec, &mut lost)?;
                if !uncertain.is_empty() || !problems.is_empty() {
                    continue;
                }
                if let Some((original, specs)) = old {
                    let mut part = Batch {
                        page,
                        ids: vec![other.clone()],
                        lost,
                    };
                    check_cables(&mut part, &original, &specs, doc, catalog)?;
                    lost = part.lost;
                    page = Workspace::from(part.page.sheet().selections(steps)?);
                }
                batch.page = page;
                batch.ids.push(other);
                batch.lost.extend(lost);
            }
        }
        let others = if batch.ids.len() != start {
            check_cables(&mut batch, &now, &interfaces, doc, catalog)?;
            batch.finish(&saved, &catalog.sources.project, &mut proof)?;
            Some(batch)
        } else {
            None
        };
        extras.update = Some(Box::new(Update {
            original: now,
            saved: saved.clone(),
            edited,
            lost: first.lost,
            others,
            proof,
        }));
        Ok(Before {
            title: saved.name.clone(),
            workspace: first.page,
            group: Some(id),
            cards: None,
            extras,
        })
    }
}

fn differences(
    id: &str,
    page: &mut Workspace,
    now: &Workspace,
    saved: &Saved,
    project: &Project,
    proof: &mut stash::Proof,
    extras: &mut Extras,
) {
    if saved.bundle.is_empty() {
        return;
    }
    let mut inside = HashSet::new();
    now.sheet().group_bodies(&[id].into(), |node, _| {
        inside.insert(node.to_owned());
    });
    let mut here = HashMap::new();
    let _ = now.clone().each_file::<()>(|config, pick| {
        if inside.contains(&pick.node)
            && let Some((text, path)) = pick.setting(config)
        {
            here.insert(
                (
                    pick.node.clone(),
                    pick.slot.key.clone(),
                    pick.slot.at.clone(),
                ),
                (text.clone(), path),
            );
        }
        Ok(())
    });
    let _ = page.each_file::<()>(|config, pick| {
        if let Some((text, path)) = pick.setting(config)
            && path.starts_with("files")
            && let Some((old, local)) = here.get(&(
                pick.node.clone(),
                pick.slot.key.clone(),
                pick.slot.at.clone(),
            ))
        {
            let current = proof.get(project.root.join(local));
            if current.is_some() && current == proof.get(saved.path.join(&path)) {
                text.clone_from(old);
            } else {
                extras
                    .files
                    .entry(pick.node.clone())
                    .or_default()
                    .insert(local.clone());
            }
        }
        Ok(())
    });
}

impl Refresh {
    pub fn apply(
        mut self,
        doc: &mut Document,
        catalog: &mut Catalog,
    ) -> Result<Box<Layout>, Refusal> {
        if self.expected != doc.graph {
            return Err("Compare again before updating.".into());
        }
        self.saved.check()?;
        self.proof.check()?;
        let mut copies = vec![];
        let result = self.install(doc, catalog, &mut copies);
        if result.is_err() {
            for path in copies {
                let _ = std::fs::remove_file(path);
            }
        }
        result
    }

    fn install(
        &mut self,
        doc: &mut Document,
        catalog: &mut Catalog,
        copies: &mut Vec<PathBuf>,
    ) -> Result<Box<Layout>, Refusal> {
        let page = &mut self.page;
        let known: HashSet<_> = self.expected.project().map(|p| p.id).collect();
        let mut imported: HashSet<String> = page
            .graph
            .project()
            .filter(|p| !known.contains(p.id))
            .map(|p| p.id.into())
            .collect();
        for id in &self.ids {
            imported.extend(page.graph.contents(id).into_iter().map(str::to_owned));
        }
        if !self.saved.bundle.is_empty() {
            page.sheet()
                .group_bodies(&self.ids.iter().map(String::as_str).collect(), |id, _| {
                    imported.insert(id.to_owned());
                });
            stash::import_files(&self.saved.path, page, catalog, copies, |id| {
                imported.contains(id)
            })?;
        }
        let twins = stash::nodes::Twins::of(&catalog.entries);
        let local: BTreeSet<_> = page
            .graph
            .project()
            .filter(|p| imported.contains(p.id))
            .filter_map(|p| twins.find(p.kind?))
            .map(|(key, _)| key.to_owned())
            .collect();
        let reviewed = !self.ids.is_empty() && local.is_empty() && self.saved.bundle.is_empty();
        for key in local {
            catalog.take(doc, &key)?;
        }
        let next = page.resolve(doc, catalog)?;
        for node in &page.graph.nodes {
            catalog.ensure(doc, &node.kind)?;
        }
        self.saved.check()?;
        self.proof.check()?;
        doc.checking = Some(Box::new(Check::refresh(
            &catalog.entries,
            page,
            doc,
            reviewed,
        )));
        let result = doc.admit(std::mem::take(&mut page.graph));
        doc.checking = None;
        result?;
        doc.next_id = doc.next_id.max(next);
        doc.recall(std::mem::take(&mut page.brought));
        if !reviewed {
            self.saved.remember(doc, catalog, &page.layout, &self.ids);
        }
        Ok(Box::new(std::mem::take(&mut page.layout)))
    }
}
