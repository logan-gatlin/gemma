mod files;
pub(super) use files::digest as file_digest;
mod refresh;
pub(super) use refresh::{Refresh, Review};
mod restore;
pub(super) use restore::{Action, Check, Restore};
mod variants;

use super::{workspace::Workspace, *};
use gemma::{Graph, Node, NodeGroup, Project};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Change {
    Added,
    Gone,
    Setting(String),
    Name,
    Kind,
    Ports,
    Closed {
        input: bool,
        port: String,
    },
    RenamePort {
        input: bool,
        old: String,
        new: String,
    },
    Group,
    Variant(String),
    Paper,
    Home,
    Cable(String, Option<Box<Connection>>),
    Moved,
    Rate,
    Other,
}

#[derive(Clone, Debug)]
pub(super) struct Difference {
    pub card: Option<String>,
    pub change: Change,
    pub text: String,
}

#[derive(Default)]
pub(super) struct Extras {
    pub update: Option<Box<refresh::Update>>,
    pub code: BTreeSet<String>,
    pub edited: BTreeSet<PathBuf>,
    pub notices: Vec<String>,
    pub files: BTreeMap<String, BTreeSet<PathBuf>>,
    pub ambiguous: HashSet<String>,
    pub packages: bool,
    pub external: bool,
}

pub(super) struct Before {
    pub group: Option<String>,
    pub title: String,
    pub workspace: Workspace,
    pub extras: Extras,
    pub cards: Option<project_preview::Cards>,
}

fn local_files(project: &Project) -> BTreeMap<&str, &Path> {
    let local = project.nodes.iter().filter(|(name, path)| {
        !name.contains('#')
            || path.starts_with(&project.root)
                && !path.starts_with(project.root.join("node_modules"))
    });
    local
        .map(|(key, path)| (key.as_str(), path.as_path()))
        .collect()
}

fn contents(file: &Path) -> Result<Vec<u8>, String> {
    fs::read(file).map_err(|e| format!("{} · {e}", file.display()))
}

impl Before {
    pub fn imports(mut self, project: &Project) -> Result<Self, String> {
        if !self.extras.edited.is_empty() {
            for (kind, files) in files::Files::default().sources(project)? {
                if !files.is_disjoint(&self.extras.edited) {
                    self.extras.code.insert(kind.to_owned());
                }
            }
        }
        Ok(self)
    }

    pub fn folder(
        path: PathBuf,
        current: &Project,
        now: &Workspace,
        library: &catalog::Library,
    ) -> Result<Self, String> {
        let (file, paths, mut workspace) = Workspace::project(path, None)?;
        let old = Project::open(paths.root)?;
        let mut extras = Extras {
            external: true,
            ..Default::default()
        };
        let mut files = files::Files::default();
        let left = files.sources(&old)?;
        let right = files.sources(current)?;
        for kind in keys(&left, &right) {
            if files.fingerprints(&old.root, left.get(kind).into_iter().flatten())?
                != files.fingerprints(&current.root, right.get(kind).into_iter().flatten())?
            {
                extras.code.insert(kind.to_owned());
            }
        }
        let versions = |project: &Project| {
            project
                .packages
                .iter()
                .filter(|(key, _)| project.dependencies.contains_key(*key))
                .map(|(key, pkg)| (key.clone(), pkg.version.clone()))
                .collect::<BTreeMap<_, _>>()
        };
        let mut shared = |project: &Project| {
            let modules = project.modules.iter().chain(
                project
                    .packages
                    .values()
                    .filter(|p| p.editable)
                    .flat_map(|p| p.modules.iter()),
            );
            files.fingerprints(
                &project.root,
                modules.filter(|path| path.starts_with(&project.root)),
            )
        };
        let read = |project: &Project, name: &str| {
            let path = project.root.join(name);
            (path.is_file() && !types::made(&path))
                .then(|| contents(&path))
                .transpose()
        };
        if old.dependencies != current.dependencies
            || versions(&old) != versions(current)
            || read(&old, "bun.lock")? != read(current, "bun.lock")?
        {
            extras.packages = true;
            extras.notices.push("Packages differ".into());
        }
        if shared(&old)? != shared(current)? {
            extras.notices.push("Shared code differs".into());
        }
        for name in ["package.json", "bunfig.toml", "tsconfig.json"] {
            let parse = |project: &Project| -> Result<Option<Value>, String> {
                Ok(read(project, name)?.map(|bytes| {
                    let raw = String::from_utf8_lossy(&bytes);
                    let parsed = if name.ends_with(".toml") {
                        toml::from_str::<toml::Value>(&raw)
                            .ok()
                            .and_then(|v| serde_json::to_value(v).ok())
                    } else {
                        serde_json::from_slice::<Value>(&bytes).ok()
                    };
                    parsed.unwrap_or_else(|| Value::String(raw.into_owned()))
                }))
            };
            if !same(parse(&old)?.as_ref(), parse(current)?.as_ref()) {
                extras
                    .notices
                    .push(format!("Project settings differ · {name}"));
            }
        }
        let mut cards = project_preview::last(&file, &workspace.graph);
        files.resources(
            &mut workspace,
            now,
            library,
            &mut extras,
            [&old.root, &current.root],
            cards.as_ref(),
        );
        if let Some(cards) = &mut cards {
            for node in &workspace.graph.nodes {
                if !extras.compatible(node) {
                    cards.displays.remove(&node.id);
                    cards.interfaces.remove(&node.id);
                }
            }
        }
        Ok(Self {
            group: None,
            title: projects::stem(&file),
            workspace,
            extras,
            cards,
        })
    }
}

pub(super) struct Index<'a> {
    pub nodes: BTreeMap<&'a str, &'a Node>,
    pub groups: BTreeMap<&'a str, &'a NodeGroup>,
    pub inputs: BTreeMap<(&'a str, &'a str), &'a Connection>,
    pub homes: HashMap<&'a str, &'a str>,
}

impl<'a> Index<'a> {
    pub fn of(graph: &'a Graph) -> Self {
        Self {
            nodes: graph.nodes.iter().map(|n| (&*n.id, n)).collect(),
            groups: graph.groups.iter().map(|g| (&*g.id, g)).collect(),
            inputs: graph
                .connections
                .iter()
                .map(|w| ((&*w.to.node, &*w.to.port), w))
                .collect(),
            homes: graph
                .groups
                .iter()
                .flat_map(|g| g.members.iter().map(move |id| (&**id, &*g.id)))
                .collect(),
        }
    }

    fn has(&self, id: &str) -> bool {
        self.nodes.contains_key(id) || self.groups.contains_key(id.split('/').next().unwrap())
    }

    fn covered(&self, id: &str, other: &Self) -> bool {
        self.homes
            .get(id)
            .is_some_and(|parent| !other.groups.contains_key(parent))
            && !other.has(id)
    }
}

pub(super) fn value(value: Option<&Value>) -> String {
    match value {
        None => "default".into(),
        Some(Value::Bool(true)) => "on".into(),
        Some(Value::Bool(false)) => "off".into(),
        Some(Value::String(s)) => format!("“{s}”"),
        Some(value) => value.to_string(),
    }
}

fn keys<K: Copy + Ord, V>(a: &BTreeMap<K, V>, b: &BTreeMap<K, V>) -> BTreeSet<K> {
    a.keys().chain(b.keys()).copied().collect()
}

pub(super) fn moved_setting(key: &str, left: &Node, right: &Node) -> bool {
    left.args.contains_key(key) && right.config.contains_key(key)
        || left.config.contains_key(key) && right.args.contains_key(key)
}

fn same(left: Option<&Value>, right: Option<&Value>) -> bool {
    match (left, right) {
        (Some(x), Some(y)) => hand::same(x, y),
        _ => left.is_none() && right.is_none(),
    }
}

fn inactive(before: &Workspace, now: &Workspace, id: &str, name: &str) -> Vec<String> {
    let show = |page: &Workspace| {
        let sheet = page
            .sheet()
            .selections(vec![(id.into(), name.into())])
            .ok()?;
        Some(Workspace::from(sheet))
    };
    let (Some(mut saved), Some(here)) = (show(before), show(now)) else {
        return vec![];
    };
    let ambiguous = variants::align(&mut saved, &here, id, None);
    let inside: HashSet<_> = here
        .graph
        .contents(id)
        .into_iter()
        .chain(saved.graph.contents(id))
        .collect();
    compare(
        &here,
        &saved,
        &Extras {
            ambiguous,
            ..Default::default()
        },
    )
    .into_iter()
    .filter_map(|d| {
        let card = d.card?;
        let root = card.split('/').next()?;
        if !inside.contains(root) && !(root == id && card != id) {
            return None;
        }
        Some(format!("{card} · {}", d.text))
    })
    .collect()
}

pub(super) fn compare(before: &Workspace, now: &Workspace, extras: &Extras) -> Vec<Difference> {
    use self::Change::*;
    let (old, new) = (&before.graph, &now.graph);
    let b = Index::of(new);
    let mut changes = vec![];
    let mut add = |id: &str, change, text: String| {
        changes.push(Difference {
            card: (!id.is_empty()).then(|| id.to_owned()),
            change,
            text,
        });
    };
    let mut old = std::borrow::Cow::Borrowed(old);
    for group in &before.graph.groups {
        let Some(next) = b.groups.get(group.id.as_str()) else {
            continue;
        };
        for (input, prev, now, end) in [
            (true, &group.inputs, &next.inputs, group.inlet()),
            (false, &group.outputs, &next.outputs, group.outlet()),
        ] {
            if prev.len() != now.len() {
                continue;
            }
            let mut renames = prev.iter().zip(now).filter(|(p, q)| p != q);
            let Some((from, to)) = renames.next() else {
                continue;
            };
            if renames.next().is_some() {
                continue;
            }
            let port = Endpoint {
                node: end,
                port: from.clone(),
            };
            if document::Document::rename_in(old.to_mut(), &port, to).is_ok() {
                let side = if input { "Input" } else { "Output" };
                add(
                    &group.id,
                    RenamePort {
                        input,
                        old: from.clone(),
                        new: to.clone(),
                    },
                    format!("{side}   {}", extras.transition(from, to)),
                );
            }
        }
    }
    let a = Index::of(&old);
    let mut code = extras.code.clone();
    let separate = |id: &&str| !a.covered(id, &b) && !b.covered(id, &a);
    for id in keys(&a.nodes, &b.nodes).into_iter().filter(separate) {
        let pair = (a.nodes.get(id), b.nodes.get(id));
        let kind = &pair.1.or(pair.0).unwrap().kind;
        if let Some(paths) = extras.files.get(id) {
            for path in paths {
                add(id, Other, format!("File differs · {}", path.display()));
            }
        }
        if extras.code.contains(kind) {
            code.remove(kind);
            add(id, Other, format!("Code changed · {kind}"));
        }
        match pair {
            (None, Some(_)) => add(id, Added, "Added".into()),
            (Some(_), None) => add(id, Gone, "Removed".into()),
            (Some(x), Some(y)) if x.kind != y.kind => {
                add(id, Kind, extras.transition(&x.kind, &y.kind))
            }
            (Some(x), Some(y)) => {
                if x.name != y.name {
                    let name = |node: &Node| node.name.clone().unwrap_or_else(|| node.kind.clone());
                    add(id, Name, extras.transition(name(x), name(y)));
                }
                if x.open.symmetric_difference(&y.open).any(|port| {
                    !a.inputs.contains_key(&(id, port)) && !b.inputs.contains_key(&(id, port))
                }) {
                    add(id, Ports, "Open sockets changed".into());
                }
                let all: BTreeSet<_> = x
                    .args
                    .keys()
                    .chain(y.args.keys())
                    .chain(x.config.keys())
                    .chain(y.config.keys())
                    .collect();
                for key in all {
                    let (left, right) = (x.saved(key), y.saved(key));
                    let moved = moved_setting(key, x, y);
                    if moved || !same(left, right) {
                        let show = |node: &Node, saved| {
                            let value = value(saved);
                            if !moved {
                                value
                            } else if node.args.contains_key(key) {
                                format!("Argument {value}")
                            } else {
                                format!("Input {value}")
                            }
                        };
                        let text = format!(
                            "{key}   {}",
                            extras.transition(show(x, left), show(y, right))
                        );
                        add(id, Setting(key.clone()), text);
                    }
                }
            }
            _ => unreachable!(),
        }
    }
    for id in keys(&a.groups, &b.groups).into_iter().filter(separate) {
        match (a.groups.get(id), b.groups.get(id)) {
            (None, Some(_)) => add(id, Added, "Group added".into()),
            (Some(_), None) => add(id, Gone, "Group removed".into()),
            (Some(x), Some(y)) => {
                if x.name != y.name {
                    add(id, Name, extras.transition(&x.name, &y.name));
                }
                if x.inputs != y.inputs || x.outputs != y.outputs {
                    let text = if extras.update.is_some() {
                        let mut changes = vec![];
                        for (side, saved, here) in [
                            ("Inputs", &x.inputs, &y.inputs),
                            ("Outputs", &x.outputs, &y.outputs),
                        ] {
                            if saved != here {
                                let ports = |names: &[String]| {
                                    if names.is_empty() {
                                        "none".into()
                                    } else {
                                        names.join(", ")
                                    }
                                };
                                changes.push(format!(
                                    "{side}   {} → {}",
                                    ports(here),
                                    ports(saved)
                                ));
                            }
                        }
                        changes.join("   ·   ")
                    } else {
                        "Group sockets changed".into()
                    };
                    add(id, Ports, text);
                }
                if x.paper != y.paper {
                    add(id, Paper, "Paper color changed".into());
                }
                if x.independent != y.independent || x.identity != y.identity {
                    add(id, Group, "Machine changed".into());
                }
                if x.variants != y.variants {
                    let names = |g: &NodeGroup| {
                        g.variants
                            .as_ref()
                            .map_or_else(|| "Original".into(), |v| v.active.clone())
                    };
                    if names(x) != names(y) {
                        add(
                            id,
                            Group,
                            format!("Variant   {}", extras.transition(names(x), names(y))),
                        );
                    }
                    let [left, right] = [x, y]
                        .map(|group| serde_json::to_value(&group.variants).unwrap_or_default());
                    for (field, what) in [("others", "Variant"), ("choices", "Setup")] {
                        let names = |v: &Value| {
                            v[field]
                                .as_object()
                                .into_iter()
                                .flat_map(|obj| obj.keys().cloned())
                                .collect::<BTreeSet<_>>()
                        };
                        for name in names(&left).union(&names(&right)) {
                            if !same(left[field].get(name), right[field].get(name)) {
                                let change = if field == "others" && extras.update.is_some() {
                                    if left[field].get(name).is_none()
                                        || right[field].get(name).is_none()
                                    {
                                        let side = if left[field].get(name).is_some() {
                                            "Only in the saved group"
                                        } else {
                                            "Only here"
                                        };
                                        add(id, Group, format!("{side} · Variant {name}"));
                                        continue;
                                    }
                                    let changes = inactive(before, now, id, name);
                                    if !changes.is_empty() {
                                        for text in changes {
                                            add(
                                                id,
                                                Variant(name.clone()),
                                                format!("{name} · {text}"),
                                            );
                                        }
                                        continue;
                                    }
                                    Variant(name.clone())
                                } else {
                                    Group
                                };
                                add(id, change, format!("{what} changed · {name}"));
                            }
                        }
                    }
                    if ["inputs", "outputs", "roles"]
                        .iter()
                        .any(|&key| left[key] != right[key])
                        || (x.variants.is_none() != y.variants.is_none())
                    {
                        add(id, Group, "Variant sockets changed".into());
                    }
                }
            }
            _ => unreachable!(),
        }
    }
    for (id, paths) in extras.files.iter().filter(|(id, _)| !a.has(id)) {
        for path in paths {
            add(
                "",
                Other,
                format!("File differs · {id} · {}", path.display()),
            );
        }
    }
    for &id in a.nodes.keys().chain(a.groups.keys()) {
        if b.has(id) && before.brought.get(id) != now.brought.get(id) {
            let owner =
                |page: &Workspace| page.brought.get(id).map_or("none".to_owned(), Clone::clone);
            add(
                id,
                Other,
                format!(
                    "Brought by   {}",
                    extras.transition(owner(before), owner(now))
                ),
            );
        }
        if b.has(id) && a.homes.get(id) != b.homes.get(id) {
            let home = |map: &Index| {
                map.homes
                    .get(id)
                    .and_then(|group| map.groups.get(group))
                    .map_or("Canvas".into(), |g| g.name.clone())
            };
            add(
                id,
                Home,
                format!("Group   {}", extras.transition(home(&a), home(&b))),
            );
        }
    }
    let (left, right) = (&before.layout.plugs, &now.layout.plugs);
    let mut sockets: Vec<_> = left
        .iter()
        .chain(right)
        .filter(|s| left.contains(s) != right.contains(s))
        .collect();
    sockets.sort_by_key(|s| (&s.endpoint.node, s.input, &s.endpoint.port));
    sockets.dedup();
    for s in sockets {
        let Endpoint { node: id, port } = &s.endpoint;
        if a.has(id) && b.has(id) {
            let direction = if s.input { "Input" } else { "Output" };
            let was_closed = left.contains(s);
            let change = if was_closed != extras.update.is_some() {
                "closed → open"
            } else {
                "open → closed"
            };
            add(
                id,
                Closed {
                    input: s.input,
                    port: port.clone(),
                },
                format!("{direction} {port}   {change}"),
            );
        }
    }
    for key @ (id, port) in keys(&a.inputs, &b.inputs) {
        let (left, right) = (a.inputs.get(&key), b.inputs.get(&key));
        if left == right || !a.has(id) || !b.has(id) {
            continue;
        }
        let source = |wire: Option<&&Connection>| match wire {
            Some(w) => format!("{}{}", w.from, if w.late { " (delayed)" } else { "" }),
            None => "unplugged".into(),
        };
        add(
            id,
            Cable(port.into(), left.map(|wire| Box::new((*wire).clone()))),
            format!(
                "{port}   {}",
                extras.transition(source(left), source(right))
            ),
        );
    }
    if old.ticks != new.ticks {
        add(
            "",
            Rate,
            format!("Simulation   {} → {} Hz", old.ticks, new.ticks),
        );
    }
    if old.channels != new.channels {
        add("", Other, "Channels differ".into());
    }
    if old.setups != new.setups {
        let names = |g: &Graph| {
            g.setups
                .iter()
                .map(|s| s.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        add(
            "",
            Other,
            format!("Setups   {} → {}", names(&old), names(new)),
        );
    }
    if before.layout.exposure != now.layout.exposure {
        add("", Other, "Film settings differ".into());
    }
    for kind in code {
        add("", Other, format!("Code changed · {kind}"));
    }
    for text in &extras.notices {
        add("", Other, text.clone());
    }
    if changes.is_empty() || extras.update.is_some() {
        let (places, here) = (before.layout.places(), now.layout.places());
        for (id, at) in places {
            if let Some(to) = here.get(&id)
                && at != *to
            {
                changes.push(Difference {
                    card: Some(id),
                    change: Moved,
                    text: "Moved".into(),
                });
            }
        }
        changes.sort_by(|x, y| x.card.cmp(&y.card));
    }
    for d in &mut changes {
        if d.card
            .as_ref()
            .is_some_and(|id| extras.ambiguous.contains(id))
        {
            d.text.push_str(" · Uncertain match");
        }
    }
    changes
}

impl Extras {
    pub fn transition(
        &self,
        saved: impl std::fmt::Display,
        here: impl std::fmt::Display,
    ) -> String {
        if self.update.is_some() {
            format!("{here} → {saved}")
        } else {
            format!("{saved} → {here}")
        }
    }

    fn compatible(&self, node: &Node) -> bool {
        !self.code.contains(&node.kind)
            && !self.files.contains_key(&node.id)
            && !(self.packages && node.kind.contains('#'))
    }
}

impl Before {
    pub fn preview_graph(&self) -> Graph {
        let mut graph = self.workspace.graph.clone();
        graph.nodes.retain(|node| self.extras.compatible(node));
        graph
    }
}

pub(super) fn preview(
    mut graph: Graph,
    doc: &mut document::Document,
    catalog: &catalog::Catalog,
) -> Option<project_preview::Cards> {
    use serde::Deserialize as _;
    let kinds = stash::Kinds::of(&catalog.entries);
    graph.nodes.retain_mut(|node| {
        let Some(key) = kinds.key(&node.kind) else {
            return false;
        };
        let Some(entry) = catalog.entries.get(key) else {
            return false;
        };
        if entry.stem != node.kind
            || !entry.listed
            || entry.rejected.is_some()
            || catalog.ensure(doc, key).is_err()
        {
            return false;
        }
        node.kind = key.into();
        true
    });
    let mut cards = project_preview::Cards {
        kinds: BTreeMap::new(),
        interfaces: Default::default(),
        displays: Default::default(),
        surveys: Default::default(),
    };
    let mut batches = vec![graph];
    while let Some(mut graph) = batches.pop() {
        if graph.nodes.is_empty() {
            continue;
        }
        let valid: HashSet<_> = graph.nodes.iter().map(|n| &n.id).collect();
        graph
            .connections
            .retain(|w| valid.contains(&w.to.node) && valid.contains(&w.from.node));
        graph.groups.clear();
        if let Ok((nodes, shown)) = doc.live.rehearse(&graph, true) {
            cards.interfaces.extend(nodes);
            for (id, value) in shown {
                if let Ok(display) = display::Display::deserialize(value) {
                    cards.displays.insert(id, Arc::new(display));
                }
            }
        } else if graph.nodes.len() > 1 {
            let nodes = graph.nodes.split_off(graph.nodes.len() / 2);
            batches.push(Graph {
                nodes,
                ..graph.clone()
            });
            batches.push(graph);
        }
    }
    Some(cards)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_compare_served_files_separately_from_imports() {
        let (_a, left) = sources::Paths::bare();
        let (_b, right) = sources::Paths::bare();
        let text = r#"{"nodes":{"s":{"kind":"serve","values":{"folder":"site"}}}}"#;
        for root in [&left.root, &right.root] {
            fs::write(root.join("workspace.json"), text).unwrap();
            fs::write(
                root.join("nodes/serve.js"),
                r#"import "../helper.js"; export default class { poster = "./poster.png"; folder = ""; static test = 'fields poster:string folder:address(/); in folder'; }"#,
            )
            .unwrap();
            fs::write(root.join("helper.js"), "import './shared.js';").unwrap();
            fs::write(root.join("shared.js"), "export default 1;").unwrap();
            fs::create_dir(root.join("site")).unwrap();
        }
        let mut now = Workspace::parse(text.as_bytes()).unwrap();
        let slot =
            serde_json::json!({"key":"folder","role":"folder","at":"","endings":[],"fed":false});
        now.resources.insert(
            "s".into(),
            gemma::Resources {
                files: vec![serde_json::from_value(slot).unwrap()],
                ..Default::default()
            },
        );
        let project = Project::open(right.root.clone()).unwrap();
        let check = || {
            Before::folder(left.root.clone(), &project, &now, &Default::default())
                .unwrap()
                .extras
        };
        for (root, value) in [(&left.root, "old"), (&right.root, "new")] {
            fs::write(root.join("nodes/poster.png"), value).unwrap();
            fs::write(root.join("site/index.html"), value).unwrap();
        }
        let diff = check();
        assert!(diff.files.contains_key("s"));
        assert!(diff.code.is_empty());
        fs::write(left.root.join("site/index.html"), "new").unwrap();
        fs::write(left.root.join("site/.hidden"), "old").unwrap();
        fs::write(left.root.join("shared.js"), "export default 2;").unwrap();
        let diff = check();
        assert!(diff.files.is_empty());
        assert!(diff.code.contains("serve"));
    }

    #[test]
    fn paper_alone_can_be_restored() {
        let old = Workspace::parse(br#"{"nodes":{"g":{"paper":2,"nodes":{}}}}"#).unwrap();
        let mut now = old.clone();
        now.graph.groups[0].paper = 3;
        let extras = Extras::default();
        let changes = compare(&old, &now, &extras);
        assert_eq!(changes.len(), 1);
        let snapshot = worker::Snapshot::of(
            now.graph,
            Default::default(),
            Default::default(),
            Default::default(),
        )
        .unwrap();
        assert!(
            matches!(changes[0].action(&old, &snapshot, &extras, &Default::default()), Ok(Action::Paper(id, 2)) if id == "g")
        );
    }

    #[test]
    fn an_entire_group_is_one_step() {
        let empty = Workspace::parse(br#"{"nodes":{}}"#).unwrap();
        let full =
            Workspace::parse(br#"{"nodes":{"g":{"nodes":{"h":{"nodes":{"d":{"kind":"dial"}}}}}}}"#)
                .unwrap();
        for (from, to) in [(&empty, &full), (&full, &empty)] {
            let changes = compare(from, to, &Extras::default());
            assert_eq!(changes.len(), 1);
            assert_eq!(changes[0].card.as_deref(), Some("g"));
        }
    }

    #[test]
    fn saving_preserves_the_comparison_and_motion_is_secondary() {
        let mut page = Workspace::parse(
            br#"{"nodes":{"a":{"kind":"dial","at":[12.25,8],"values":{"angle":3,"rate":12}}}}"#,
        )
        .unwrap();
        let saved = Workspace::parse(page.text().as_bytes()).unwrap();
        let changes = |page: &Workspace| compare(&saved, page, &Extras::default());
        page.graph.nodes[0]
            .config
            .insert("angle".into(), 3.0.into());
        assert!(changes(&page).is_empty());
        page.layout = workspace::Layout::new(
            &HashMap::from([("a".into(), pos(15., 8.))]),
            &["a".into()],
            &[],
            None,
        );
        assert_eq!(changes(&page)[0].change, Change::Moved);
        page.graph.nodes[0].config.insert("angle".into(), 7.into());
        let differences = changes(&page);
        assert_eq!(differences.len(), 1);
        assert!(differences[0].text.contains("3 → 7"));
    }

    #[test]
    fn a_parked_card_cannot_be_brought_into_the_active_variant() {
        let old = Workspace::parse(br#"{"nodes":{"g":{"nodes":{"d":{"kind":"dial"}},"variants":{"active":"A","others":{"B":{"nodes":{}}}}}}}"#).unwrap();
        let now = Workspace::from(
            old.sheet()
                .vary(
                    "g",
                    gemma::Change::Pick("B".into()),
                    &gemma::Interface::default(),
                    &mut |_| unreachable!(),
                    || unreachable!(),
                )
                .unwrap(),
        );
        let snapshot = worker::Snapshot::of(
            now.graph.clone(),
            Default::default(),
            Default::default(),
            Default::default(),
        )
        .unwrap();
        let extras = Extras::default();
        let changes = compare(&old, &now, &extras);
        let card = changes.iter().find(|d| d.change == Change::Gone).unwrap();
        assert!(
            matches!(card.action(&old,&snapshot,&extras,&Default::default()),Err(why) if why.contains("variant"))
        );
    }
}
