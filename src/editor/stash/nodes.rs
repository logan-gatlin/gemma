use super::{
    Trashed, discard,
    store::{NODES, Refusal, title},
};
use crate::editor::{
    catalog::{Library, NodeKind},
    packages,
};
use gemma::{Project, project::module_file};
use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

pub const SHELF: &str = "~";

pub fn id(stem: &str) -> Option<&str> {
    stem.strip_prefix(SHELF)?.strip_prefix('#')
}

pub fn stem(id: &str) -> String {
    format!("{SHELF}#{id}")
}

pub fn files(folder: &Path) -> BTreeMap<String, PathBuf> {
    let entries = fs::read_dir(folder.join(NODES)).into_iter().flatten();
    let mut paths: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    paths.retain(|path| module_file(path) && path.is_file());
    paths.sort_unstable();
    let mut files = BTreeMap::new();
    for path in paths {
        let id = path.file_stem().unwrap_or_default().to_string_lossy();
        if !id.contains('#') && !id.trim().is_empty() {
            files.entry(stem(&id)).or_insert(path);
        }
    }
    files
}

pub struct Twin<'a> {
    pub key: &'a str,
    pub same: bool,
}

pub struct Twins<'a>(HashMap<&'a str, (&'a str, &'a NodeKind)>);

impl<'a> Twins<'a> {
    pub fn of(library: &'a Library) -> Self {
        let own = library
            .iter()
            .filter_map(|(key, kind)| Some((id(&kind.stem)?, (&**key, &**kind))));
        Self(own.collect())
    }

    pub fn find(&self, id: &str) -> Option<(&'a str, &'a NodeKind)> {
        self.0.get(id).copied()
    }

    pub fn all(&self) -> impl Iterator<Item = (&'a str, (&'a str, &'a NodeKind))> {
        self.0.iter().map(|(id, own)| (*id, *own))
    }

    pub fn of_kind(&self, kind: &NodeKind) -> Option<Twin<'a>> {
        let (key, own) = self.find(&kind.stem)?;
        let same = own.source == kind.source;
        Some(Twin { key, same })
    }
}

#[derive(Clone)]
pub struct Own {
    pub id: String,
    pub name: String,
    pub path: PathBuf,
    pub source: Arc<str>,
}

impl Own {
    pub fn of(kind: &NodeKind, project: &Project) -> Option<Self> {
        let path = project.nodes.get(&kind.stem)?.clone();
        (!kind.stem.contains('#')).then(|| Self {
            id: kind.stem.clone(),
            name: kind.metadata.name.clone(),
            path,
            source: kind.source.clone(),
        })
    }

    pub fn check(&self, project: &Project) -> Result<(), String> {
        let root = &project.root;
        let entry = (&*self.path, &*self.source, &**root);
        let mut imports =
            packages::imports(root, &[entry], false, project.libraries.as_deref())?.into_iter();
        let shipped = |path: &Path| (project.libraries.iter()).any(|dir| path.starts_with(dir));
        let bound =
            imports.find(|import| !import.builtin && !import.path.as_deref().is_some_and(shipped));
        bound.map_or(Ok(()), |import| {
            Err(format!(
                "{} imports {}, which only this project has. The library takes nodes that need nothing but Gemma.",
                self.name, import.specifier
            ))
        })
    }

    pub fn keep(&self, folder: &Path) -> io::Result<()> {
        match self.kept(folder) {
            Some(_) => Ok(()),
            None => self.write(folder),
        }
    }

    pub fn put(&self, folder: &Path) -> io::Result<Option<Trashed>> {
        let old = self.kept(folder);
        if let Some(old) = &old
            && fs::read_to_string(old)? == *self.source
        {
            return Ok(None);
        }
        let trashed = old.map(|old| discard(&old)).transpose()?.flatten();
        self.write(folder)?;
        let place = folder.join(NODES).join(self.file());
        Ok(trashed.map(|trashed| trashed.for_heir(place)))
    }

    fn kept(&self, folder: &Path) -> Option<PathBuf> {
        let alike =
            |stem: &str| id(stem).is_some_and(|id| id.to_lowercase() == self.id.to_lowercase());
        let mut files = files(folder).into_iter();
        files.find(|(stem, _)| alike(stem)).map(|(_, path)| path)
    }

    fn write(&self, folder: &Path) -> io::Result<()> {
        packages::write(
            &folder.join(NODES).join(self.file()),
            None,
            Some(&self.source),
        )
        .map(drop)
    }

    fn file(&self) -> String {
        let ending = self.path.extension().unwrap_or_default();
        format!("{}.{}", self.id, ending.to_string_lossy())
    }
}

pub fn take(own: &Path, copy: &Path) -> io::Result<Option<Trashed>> {
    let source = fs::read_to_string(own)?;
    let trashed = discard(copy)?;
    packages::write(copy, None, Some(&source))?;
    Ok(trashed.map(|trashed| trashed.for_heir(copy.to_owned())))
}

pub fn rename(
    path: &Path,
    old: &str,
    new: &str,
    inherits_meta: bool,
) -> Result<Option<String>, Refusal> {
    let new = title(new).map_err(Refusal::Other)?;
    let source = fs::read_to_string(path)?;
    let text = renamed(&source, old, &new, inherits_meta)
        .ok_or_else(|| Refusal::Other("Its code makes the name. Change it there.".into()))?;
    Ok(packages::write(path, Some(&source), Some(&text))?.beside)
}

enum Name {
    Literal(std::ops::Range<usize>, String),
    InMeta(usize),
    AfterSpread(usize, Option<std::ops::Range<usize>>),
    InClass(usize),
}

fn name_place(source: &str) -> Option<Name> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into())
        .ok()?;
    let tree = parser.parse(source, None)?;
    let root = tree.root_node();
    let text = |node: tree_sitter::Node| &source[node.byte_range()];
    let export = root.named_children(&mut root.walk()).find(|node| {
        node.kind() == "export_statement"
            && node
                .children(&mut node.walk())
                .any(|child| child.kind() == "default")
    })?;
    let class = export
        .child_by_field_name("declaration")
        .or_else(|| export.child_by_field_name("value"))?;
    let body = class
        .child_by_field_name("body")
        .filter(|node| node.kind() == "class_body")?;
    let meta = body.named_children(&mut body.walk()).find(|field| {
        field
            .child_by_field_name("name")
            .is_some_and(|name| text(name) == "meta")
            && field
                .children(&mut field.walk())
                .any(|child| child.kind() == "static")
    });
    let Some(meta) = meta else {
        return Some(Name::InClass(body.start_byte() + 1));
    };
    let value = meta
        .child_by_field_name("value")
        .filter(|node| node.kind() == "object")?;
    let parts: Vec<_> = value
        .named_children(&mut value.walk())
        .filter(|part| part.kind() != "comment")
        .collect();
    let spread = parts.iter().rfind(|part| part.kind() == "spread_element");
    let end = || parts.last().map(tree_sitter::Node::end_byte);
    for &part in &parts {
        let key = part.child_by_field_name("key").unwrap_or(part);
        if text(key).trim_matches(['\'', '"']) != "name" {
            continue;
        }
        let node = part.child_by_field_name("value")?;
        if !matches!(node.kind(), "string" | "template_string") {
            return None;
        }
        let name = text(node);
        let inner = name.get(1..name.len().checked_sub(1)?)?;
        if node.has_error() || node.kind() == "template_string" && inner.contains("${") {
            return None;
        }
        if spread.is_some_and(|spread| spread.start_byte() > part.start_byte()) {
            let comma = part.next_sibling().filter(|item| item.kind() == ",")?;
            return Some(Name::AfterSpread(
                end()?,
                Some(part.start_byte()..comma.end_byte()),
            ));
        }
        let plain = serde_json::from_str::<String>(name).unwrap_or_else(|_| inner.to_owned());
        return Some(Name::Literal(node.byte_range(), plain));
    }
    if spread.is_some() {
        return Some(Name::AfterSpread(end()?, None));
    }
    Some(Name::InMeta(value.start_byte() + 1))
}

pub(crate) fn declared_name(source: &str) -> Option<String> {
    match name_place(source)? {
        Name::Literal(_, name) => Some(name),
        _ => None,
    }
}

fn renamed(source: &str, old: &str, new: &str, inherits_meta: bool) -> Option<String> {
    let name = serde_json::to_string(new).ok()?;
    let mut text = source.to_owned();
    match name_place(source)? {
        Name::Literal(range, was) if was == old => text.replace_range(range, &name),
        Name::Literal(..) => return None,
        Name::InMeta(at) => text.insert_str(at, &format!("\n    name: {name},")),
        Name::AfterSpread(at, old) => {
            text.insert_str(at, &format!(", name: {name}"));
            if let Some(old) = old {
                text.replace_range(old, "");
            }
        }
        Name::InClass(at) => {
            let base = if inherits_meta { "...super.meta, " } else { "" };
            text.insert_str(at, &format!("\n  static meta = {{ {base}name: {name} }};"));
        }
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_name_goes_where_the_code_has_the_old_one() {
        let new = |source: &str| renamed(source, "Gauge", "My \"dial\"", false);
        let code = "export default class A { options = { name: 'Gauge' }; static meta = { name: 'Gauge' } }";
        assert_eq!(
            new(code).unwrap(),
            "export default class A { options = { name: 'Gauge' }; static meta = { name: \"My \\\"dial\\\"\" } }"
        );
        for code in [
            "export default class {}",
            "export default class A { static meta = {} }",
        ] {
            assert_eq!(
                declared_name(&new(code).unwrap()).as_deref(),
                Some("My \"dial\"")
            );
        }
        let code = "export default class extends Base {}";
        assert!(!new(code).unwrap().contains("super.meta"));
        let subclass = renamed(code, "Gauge", "Dial", true).unwrap();
        assert!(subclass.contains("{ ...super.meta, name: "));
        let spread = new(
            "export default class extends Base { static meta = { name: 'Gauge', ...super.meta, } }",
        )
        .unwrap();
        assert!(spread.contains("...super.meta, name: "));
        assert!(!spread.contains("Gauge"));
        assert_eq!(
            new("export default class A { static meta = { name: title() } }"),
            None
        );
        assert_eq!(new("const node = {}; export default node;"), None);
    }
}
