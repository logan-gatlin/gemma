use super::{
    Trashed, discard,
    store::{NODES, Refusal, title},
};
use crate::editor::{
    catalog::{Library, NodeKind},
    packages,
};
use gemma::{Project, project::module_file};
use regex::Regex;
use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock},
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

pub fn rename(path: &Path, old: &str, new: &str) -> Result<Option<String>, Refusal> {
    let new = title(new).map_err(Refusal::Other)?;
    let source = fs::read_to_string(path)?;
    let text = renamed(&source, old, &new)
        .ok_or_else(|| Refusal::Other("Its code makes the name. Change it there.".into()))?;
    Ok(packages::write(path, Some(&source), Some(&text))?.beside)
}

fn renamed(source: &str, old: &str, new: &str) -> Option<String> {
    static NAME: LazyLock<Regex> = LazyLock::new(|| {
        let text = r#""(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'|`[^`\\$]*`"#;
        Regex::new(&format!(r"\bname\s*:\s*({text})")).expect("a pattern")
    });
    static ANY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\bname\s*[:,(}]").expect("a pattern"));
    static START: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\bexport\s+default\s*(?:node\s*\(\s*)?\{").expect("a pattern")
    });
    let name = serde_json::to_string(new).ok()?;
    let start = START.find(source).map_or(0, |found| found.end());
    let mut places = NAME
        .captures_iter(&source[start..])
        .filter_map(|found| found.get(1));
    let place = places.find(|place| {
        let text = place.as_str();
        let plain = &text[1..text.len() - 1];
        plain == old || serde_json::from_str::<String>(text).is_ok_and(|text| text == old)
    });
    let range = match place {
        Some(place) => start + place.start()..start + place.end(),
        None if start > 0 && !ANY.is_match(&source[start..]) => {
            let text = format!("\n  name: {name},");
            return Some(format!("{}{text}{}", &source[..start], &source[start..]));
        }
        None => return None,
    };
    let mut text = source.to_owned();
    text.replace_range(range, &name);
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_name_goes_where_the_code_has_the_old_one() {
        let new = |source: &str| renamed(source, "Gauge", "My \"dial\"");
        let code = "const units = { name: 'Gauge' };\nexport default {\n  name: 'Gauge',\n};";
        assert_eq!(
            new(code).unwrap(),
            "const units = { name: 'Gauge' };\nexport default {\n  name: \"My \\\"dial\\\"\",\n};"
        );
        assert_eq!(
            new("export default {};").unwrap(),
            "export default {\n  name: \"My \\\"dial\\\"\",};"
        );
        assert_eq!(
            new("export default node({});").unwrap(),
            "export default node({\n  name: \"My \\\"dial\\\"\",});"
        );
        assert_eq!(new("export default { name: title() };"), None);
        assert_eq!(new("const node = {}; export default node;"), None);
    }
}
