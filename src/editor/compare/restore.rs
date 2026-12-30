use super::*;
use crate::editor::{
    catalog::{Catalog, Library},
    document::{Document, Refusal},
    workspace::Layout,
};

#[derive(Clone)]
pub(in crate::editor) enum Action {
    Move(Pos),
    Paper(String, u8),
    Partial(Box<Workspace>, usize),
    SetPlug(Socket, bool),
    Set(String, gemma::Deed),
    Name(String, String),
    Port(Endpoint, String),
    Wire(Endpoint, Option<Box<Connection>>),
    Delete(String),
    Paste(Box<Deleted>),
}

#[derive(Clone)]
pub(in crate::editor) struct Deleted {
    cards: Vec<String>,
    canvas: Option<String>,
    clip: Graph,
    links: Vec<Connection>,
    brought: BTreeMap<String, String>,
}

impl Action {
    pub fn companions(&self) -> usize {
        match self {
            Self::Partial(_, count) => *count,
            Self::Paste(gone) => gone.cards.len() - 1,
            _ => 0,
        }
    }
}

fn kind<'a>(library: &'a Library, stem: &str) -> Result<&'a str, String> {
    library
        .iter()
        .find(|(_, entry)| entry.stem == stem && entry.listed && entry.rejected.is_none())
        .map(|(key, _)| key.as_str())
        .ok_or_else(|| format!("Missing implementation · {stem}"))
}

struct Context<'a> {
    before: &'a Workspace,
    now: &'a worker::Snapshot,
    extras: &'a Extras,
    library: &'a Library,
    old: Index<'a>,
    new: Index<'a>,
}

impl Context<'_> {
    fn safe(&self, id: &str) -> Result<(), String> {
        let root = id.split('/').next().unwrap();
        let (old, new) = (&self.old, &self.new);
        if self.extras.ambiguous.contains(root) {
            return Err("Uncertain match".into());
        }
        if old.has(root) && new.has(root) && old.homes.get(root) != new.homes.get(root) {
            return Err("Moved between groups".into());
        }
        let mut parent = old.homes.get(root).or_else(|| new.homes.get(root));
        while let Some(&id) = parent {
            let (Some(a), Some(b)) = (old.groups.get(id), new.groups.get(id)) else {
                return Err("Group membership changed".into());
            };
            let active = |g: &NodeGroup| g.variants.as_ref().map(|v| v.active.clone());
            if active(a) != active(b)
                || old.homes.get(id) != new.homes.get(id)
                || self.extras.ambiguous.contains(id)
            {
                return Err("Different group or variant".into());
            }
            parent = old.homes.get(id);
        }
        if let Some(prior) = old.nodes.get(root).or_else(|| new.nodes.get(root)) {
            let stem = &prior.kind;
            if new.has(root) && new.nodes.get(root).is_none_or(|node| node.kind != *stem)
                || old.has(root) && !old.nodes.contains_key(root)
                || self.extras.code.contains(stem)
                || self.extras.packages && stem.contains('#')
            {
                return Err("Different node code".into());
            }
            if self.extras.update.is_none() || stash::Kinds::of(self.library).key(stem).is_none() {
                kind(self.library, stem)?;
            }
        }
        Ok(())
    }

    fn missing(&self, id: &str) -> Result<Action, String> {
        let old = &self.before.graph;
        let here = &self.now.graph;
        let mut cards = BTreeSet::new();
        let mut pending = vec![id.to_owned()];
        let taken: HashSet<_> = here.project().map(|p| p.id).collect();
        let mut incoming = HashMap::<&str, Vec<_>>::new();
        for wire in &old.connections {
            incoming
                .entry(&wire.to.node)
                .or_default()
                .push(&wire.from.node);
        }
        let home = self.old.homes.get(id).copied();
        while let Some(card) = pending.pop() {
            if !cards.insert(card.clone()) {
                continue;
            }
            self.safe(&card)?;
            if taken.contains(&*card)
                || !(self.old.nodes.contains_key(&*card)
                    || self.extras.update.is_some() && self.old.groups.contains_key(&*card))
                || self.old.homes.get(&*card).copied() != home
            {
                return Err("Card belongs to another group or variant".into());
            }
            if self.extras.files.contains_key(&card) {
                return Err("Different project files".into());
            }
            for &source in incoming.get(&*card).into_iter().flatten() {
                if !self.new.has(source) {
                    pending.push(source.clone());
                }
            }
            if let Some(owner) = self.before.brought.get(&card)
                && !self.new.has(owner)
            {
                pending.push(owner.clone());
            }
            for (helper, owner) in &self.before.brought {
                if owner == &card && !self.new.has(helper) {
                    pending.push(helper.clone());
                }
            }
        }
        let mut brought = BTreeMap::new();
        for (helper, owner) in &self.before.brought {
            if cards.contains(helper) || cards.contains(owner) {
                if !cards.contains(helper) {
                    return Err("An existing helper would change ownership".into());
                }
                self.safe(owner)?;
                brought.insert(helper.clone(), owner.clone());
            }
        }
        let mut links = vec![];
        for wire in &old.connections {
            let (from, to) = (&wire.from, &wire.to);
            let (a, b) = (cards.contains(&from.node), cards.contains(&to.node));
            if a == b {
                continue;
            }
            if a && (from.node != id || !self.new.has(&to.node)) {
                continue;
            }
            let existing = if a { to } else { from };
            self.safe(&existing.node)?;
            let known = self.now.interfaces.get(&existing.node).is_some_and(|spec| {
                if a {
                    spec.inputs.contains_key(&existing.port)
                } else {
                    spec.outputs.contains_key(&existing.port)
                }
            });
            if !known || self.now.routes.home(&existing.node) != home {
                return Err(format!("Missing socket · {existing}"));
            }
            if self.new.inputs.contains_key(&(&to.node, &to.port)) {
                return Err(format!("Already connected · {to}"));
            }
            links.push(wire.clone());
        }
        let cards: Vec<_> = cards.into_iter().collect();
        let (mut clip, _) = document::excerpt(old, &Default::default(), &cards, false);
        if let Some(update) = &self.extras.update {
            if clip.project().any(|p| {
                taken.contains(p.id) || p.kind.is_some_and(|k| self.extras.code.contains(k))
            }) {
                return Err("Different node code or group".into());
            }
            let mut page = update.original.clone();
            if let Some(home) = home {
                let group = page
                    .graph
                    .groups
                    .iter_mut()
                    .find(|g| g.id == home)
                    .ok_or("Group missing")?;
                group.members.extend(cards.clone());
            }
            let mut layout = self.before.layout.clone();
            layout.complete(&clip);
            page.layout.replace_inside("", &HashSet::new(), layout);
            page.brought.extend(brought);
            for (id, owner) in &self.before.brought {
                if clip.place(id).is_some() && clip.place(owner).is_some() {
                    page.brought.insert(id.clone(), owner.clone());
                }
            }
            for node in &clip.nodes {
                if let Some(fields) = self.before.resources.get(&node.id) {
                    page.resources.insert(node.id.clone(), fields.clone());
                }
            }
            for channel in &old.channels {
                if page.graph.stored(&channel.name).is_none()
                    && clip.project().any(|p| {
                        p.resources
                            .or_else(|| page.resources.get(p.id))
                            .is_some_and(|r| {
                                r.channels.values().any(|(_, name)| name == &channel.name)
                            })
                    })
                {
                    page.graph.channels.push(channel.clone());
                }
            }
            page.graph.nodes.extend(clip.nodes);
            page.graph.groups.extend(clip.groups);
            page.graph.connections.extend(clip.connections);
            page.graph.connections.extend(links);
            return Ok(Action::Partial(Box::new(page), cards.len() - 1));
        }
        for node in &mut clip.nodes {
            node.kind = kind(self.library, &node.kind)?.to_owned();
        }
        Ok(Action::Paste(Box::new(Deleted {
            cards,
            clip,
            canvas: home.map(str::to_owned),
            links,
            brought,
        })))
    }
}

impl Difference {
    pub fn action(
        &self,
        before: &Workspace,
        now: &worker::Snapshot,
        extras: &Extras,
        library: &Library,
    ) -> Result<Action, String> {
        use self::Change::*;
        let read_only = || {
            if extras.update.is_some() {
                "View only".to_string()
            } else {
                String::new()
            }
        };
        let id = self.card.as_deref().ok_or_else(read_only)?;
        if matches!(self.change, Kind | Group | Home | Ports | Other | Rate) {
            return Err(read_only());
        }
        let ctx = Context {
            before,
            now,
            extras,
            library,
            old: Index::of(&before.graph),
            new: Index::of(&now.graph),
        };
        ctx.safe(id)?;
        let prior = ctx.old.nodes.get(id);
        let group = ctx.old.groups.get(id);
        let endpoint = |port: &String| Endpoint {
            node: id.to_owned(),
            port: port.clone(),
        };
        match &self.change {
            Added
                if (ctx.new.nodes.contains_key(id)
                    || extras.update.is_some() && ctx.new.groups.contains_key(id))
                    && !before.graph.project().any(|p| p.id == id) =>
            {
                Ok(Action::Delete(id.into()))
            }
            Gone if prior.is_some() || group.is_some() && extras.update.is_some() => {
                ctx.missing(id)
            }
            Variant(name) => Err(format!("View only · Select {name} to edit")),
            Paper => Ok(Action::Paper(id.into(), group.ok_or_else(read_only)?.paper)),
            Setting(key) => {
                let node = prior.ok_or_else(read_only)?;
                if extras.external
                    && before
                        .resources
                        .get(id)
                        .is_some_and(|r| r.files.iter().any(|slot| slot.key == *key))
                {
                    return Err("Project file".into());
                }
                if !now.interfaces.get(id).is_some_and(|spec| {
                    spec.config.contains_key(key) || spec.inputs.contains_key(key)
                }) && ctx.new.nodes[id].saved(key).is_none()
                {
                    return Err("Setting missing".into());
                }
                let mut values = gemma::Values::new();
                let mut free = vec![];
                if let Some(v) = node.saved(key) {
                    let class = &library[kind(library, &node.kind)?];
                    if class.metadata.args.contains_key(key) != node.args.contains_key(key) {
                        let place = if node.args.contains_key(key) {
                            "argument"
                        } else {
                            "input"
                        };
                        return Err(format!(
                            "Restore the class that declares {key} as an {place}"
                        ));
                    }
                    values.insert(key.clone(), v.clone());
                } else {
                    free.push(key.clone());
                }
                Ok(Action::Set(
                    id.into(),
                    gemma::Deed {
                        values,
                        free,
                        play: None,
                    },
                ))
            }
            Name => Ok(Action::Name(
                id.into(),
                group
                    .map(|g| g.name.clone())
                    .or_else(|| prior.and_then(|n| n.name.clone()))
                    .unwrap_or_default(),
            )),
            RenamePort { input, old, new } => {
                let g = group.ok_or_else(read_only)?;
                Ok(Action::Port(
                    Endpoint {
                        node: if *input { g.inlet() } else { g.outlet() },
                        port: new.clone(),
                    },
                    old.clone(),
                ))
            }
            Closed { input, port } => {
                let end = endpoint(port);
                let known = now.interfaces.get(id).is_some_and(|spec| {
                    if *input {
                        spec.inputs.contains_key(port)
                    } else {
                        spec.outputs.contains_key(port)
                    }
                });
                if !known {
                    return Err("Socket missing".into());
                }
                let socket = Socket {
                    input: *input,
                    endpoint: end,
                };
                let closed = before.layout.plugs.contains(&socket);
                Ok(Action::SetPlug(socket, closed))
            }
            Moved => before
                .layout
                .places()
                .get(id)
                .copied()
                .map(Action::Move)
                .ok_or_else(read_only),
            Cable(port, wire) => {
                let to = endpoint(port);
                if let Some(w) = ctx.new.inputs.get(&(id, port)) {
                    ctx.safe(&w.from.node)?;
                }
                if let Some(w) = wire {
                    ctx.safe(&w.from.node)?;
                    if !now
                        .interfaces
                        .get(&w.from.node)
                        .is_some_and(|i| i.outputs.contains_key(&w.from.port))
                        || !now
                            .interfaces
                            .get(id)
                            .is_some_and(|i| i.inputs.contains_key(port))
                        || now.routes.home(id) != now.routes.home(&w.from.node)
                    {
                        return Err("Restore the missing endpoint first".into());
                    }
                    if ctx
                        .new
                        .inputs
                        .get(&(id, port))
                        .is_some_and(|other| other.from == w.from)
                    {
                        return Err("Feedback order changed".into());
                    }
                }
                Ok(Action::Wire(to, wire.clone()))
            }
            _ => Err(read_only()),
        }
    }
}

pub(in crate::editor) struct Restore {
    pub expected: Graph,
    pub action: Action,
    pub layout: Layout,
}

pub(in crate::editor) struct Check {
    library: Library,
    wires: Vec<Connection>,
    allowed: Option<HashSet<Endpoint>>,
    reviewed: bool,
    layout: Layout,
    brought: BTreeMap<String, String>,
}

impl Check {
    pub(super) fn refresh(
        library: &Library,
        page: &Workspace,
        doc: &Document,
        reviewed: bool,
    ) -> Self {
        Self {
            reviewed,
            library: if reviewed {
                Default::default()
            } else {
                library.clone()
            },
            wires: page.graph.connections.to_vec(),
            allowed: Some(
                doc.graph
                    .astray(&doc.routes(), doc.live.interfaces())
                    .into_keys()
                    .collect(),
            ),
            layout: page.layout.clone(),
            brought: page.brought.clone(),
        }
    }

    pub fn validate(
        &self,
        graph: &Graph,
        interfaces: &gemma::Interfaces,
    ) -> Result<(), gemma::Error> {
        if let Some(allowed) = &self.allowed
            && graph
                .astray(&graph.routes()?, interfaces)
                .keys()
                .any(|to| !allowed.contains(to))
        {
            return Err(gemma::Error::Execution(
                "A cable no longer fits. Compare again.".into(),
            ));
        }
        if !self.wires.is_empty() {
            let index = Index::of(graph);
            if self.wires.iter().any(|wire| {
                index.inputs.get(&(&wire.to.node, &wire.to.port)).copied() != Some(wire)
            }) {
                return Err(gemma::Error::Execution(
                    "The saved cables no longer fit.".into(),
                ));
            }
        }
        if self.reviewed {
            return Ok(());
        }
        let mut layout = self.layout.clone();
        layout.complete(graph);
        let mut page = Workspace::capture(
            graph,
            &self.library,
            interfaces,
            &Default::default(),
            layout,
        );
        page.brought = self
            .brought
            .iter()
            .filter(|(k, v)| graph.place(k).is_some() && graph.place(v).is_some())
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        page.checked()
            .map_err(|e| gemma::Error::Execution(e.to_string()))?;
        Ok(())
    }
}

impl Restore {
    pub fn apply(
        self,
        doc: &mut Document,
        catalog: &Catalog,
    ) -> Result<(Vec<String>, Option<Box<Layout>>), Refusal> {
        if doc.graph != self.expected {
            return Err("Compare again before taking back a change.".into());
        }
        let mut brought = doc.untouched();
        if let Action::Paste(ref saved) = self.action {
            for node in &saved.clip.nodes {
                catalog.ensure(doc, &node.kind)?;
            }
            brought.extend(saved.brought.clone());
        }
        doc.checking = Some(Box::new(Check {
            library: catalog.entries.clone(),
            reviewed: false,
            allowed: None,
            wires: match &self.action {
                Action::Wire(_, Some(wire)) => vec![wire.as_ref().clone()],
                Action::Paste(saved) => saved
                    .clip
                    .connections
                    .iter()
                    .chain(&saved.links)
                    .cloned()
                    .collect(),
                _ => vec![],
            },
            layout: self.layout.clone(),
            brought,
        }));
        let mut changed = vec![];
        let mut switched = None;
        let result = match self.action {
            Action::Set(id, deed) => doc.change(&id, deed, None).map(|ids| changed = ids),
            Action::Paper(id, paper) => doc.repaper(&id, paper),
            Action::Name(id, name) => doc.rename(&id, &name),
            Action::Port(port, name) => doc.rename_port(&port, &name),
            Action::Wire(to, Some(wire)) => doc.join(WireSource::Output(wire.from), to),
            Action::Wire(to, None) => doc.disconnect(&to, true),
            Action::Delete(id) => doc.delete(&HashSet::from([id])),
            Action::Paste(saved) => {
                let Deleted {
                    clip,
                    canvas,
                    links,
                    brought,
                    ..
                } = *saved;
                doc.paste_saved(clip, canvas.as_deref(), links).map(|()| {
                    let mut links = doc.untouched();
                    links.extend(brought);
                    doc.recall(links);
                    let mut layout = self.layout;
                    layout.complete(&doc.graph);
                    switched = Some(Box::new(layout));
                })
            }
            _ => unreachable!(),
        };
        doc.checking = None;
        result.map(|()| (changed, switched))
    }
}

impl Action {
    pub fn layout(&self, before: &Layout, mut layout: Layout) -> Layout {
        if let Action::Paste(saved) = self {
            for id in &saved.cards {
                layout.move_from(before, id);
                layout.plugs.extend(
                    before
                        .plugs
                        .iter()
                        .filter(|p| &p.endpoint.node == id)
                        .cloned(),
                );
            }
        }
        layout
    }
}
