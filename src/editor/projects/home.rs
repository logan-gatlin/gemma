use super::{USUAL, apart, tints, title};
use crate::{
    editor::{
        disk,
        project_preview::{copy_preview, forget_preview},
        sources::Code,
        stash::{self, Refusal, Trashed, discard},
        workspace::{EMPTY, Workspace},
    },
    naming::flaw,
    release::version_in,
};
use gemma::project::{SHARED, libraries};
use gemma_shared::{Real as _, Stamp, publish_folder, system};
use std::{
    collections::HashSet,
    fs,
    io::{self, Write as _},
    path::{Component, Path, PathBuf},
    sync::{Mutex, PoisonError},
    thread,
};

const MARKS: [&str; 3] = ["package.json", "nodes", USUAL];
const UNTITLED: &str = "Untitled";
const ENTRIES: usize = 20_000;
const BYTES: u64 = 4 << 30;

static KNOWN: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn folder() -> Option<PathBuf> {
    #[cfg(test)]
    let folder = tests::FOLDER.get().cloned();
    #[cfg(not(test))]
    let folder = match std::env::var_os("GEMMA_PROJECTS").filter(|dir| !dir.is_empty()) {
        Some(dir) => std::path::absolute(dir).ok(),
        None => dirs::document_dir()
            .or_else(|| Some(dirs::home_dir()?.join("Documents")))
            .map(|dir| dir.join("Gemma").join("Projects")),
    };
    let folder = folder.map(|dir| dir.real().unwrap_or(dir));
    (KNOWN.lock().unwrap_or_else(PoisonError::into_inner)).clone_from(&folder);
    folder
}

pub fn known() -> Option<PathBuf> {
    if cfg!(test) {
        return folder();
    }
    let known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    known.clone()
}

pub fn beside(name: &str) -> Option<PathBuf> {
    let own = folder()?.with_file_name(name);
    fs::create_dir_all(&own).ok()?;
    Some(own)
}

pub fn share() {
    if cfg!(test) {
        return;
    }
    thread::spawn(|| {
        let folder = folder().filter(|folder| folder.is_dir())?;
        link_at(&folder.with_file_name(SHARED), libraries()?).ok()
    });
}

pub fn unshare(gemma: &Path) {
    let link = folder().map(|folder| folder.with_file_name(SHARED));
    let _ = link.map(|link| unlink_at(&link, gemma));
}

fn unlink_at(link: &Path, gemma: &Path) -> io::Result<()> {
    if fs::read_link(link)?.starts_with(gemma.real()?) {
        system::unlink_folder(link)?;
        link.parent().map_or(Ok(()), fs::remove_dir)?;
    }
    Ok(())
}

fn link_at(link: &Path, libraries: &Path) -> io::Result<()> {
    let gemmas = |old: &Path| {
        let near = old.parent().is_some_and(|version| {
            version
                .file_name()
                .and_then(|v| v.to_str())
                .is_some_and(|name| version_in(name).is_some())
                && version.parent() == libraries.parent().and_then(Path::parent)
        });
        old.ends_with("libraries") && (near || old.join("core/package.json").is_file())
    };
    match fs::read_link(link) {
        Ok(old) if old == libraries || !gemmas(&old) => return Ok(()),
        Ok(_) => system::unlink_folder(link)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            link.parent().map_or(Ok(()), fs::create_dir_all)?;
        }
        Err(error) => return Err(error),
    }
    system::link_folder(libraries, link)
}

pub fn root(file: &Path) -> Option<PathBuf> {
    let folder = folder()?;
    let parent = file.parent()?;
    let real = parent.real().ok()?;
    if !real.starts_with(&folder) {
        return None;
    }
    let mut around = real.ancestors().take_while(|dir| **dir != folder);
    let found = around.find(|dir| MARKS.iter().any(|mark| dir.join(mark).exists()));
    Some(found.unwrap_or(&real).to_owned())
}

pub fn suggest(file: &Path) -> Option<PathBuf> {
    let folder = folder()?;
    let stands = file.parent().is_some_and(Path::is_dir);
    if stands && !file.starts_with(&folder) {
        return None;
    }
    free(&folder, &title(file)).ok()
}

fn free(folder: &Path, name: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let entries = fs::read_dir(folder)?.flatten();
    let taken: HashSet<_> = entries
        .map(|entry| {
            let path = entry.path();
            title(&if path.is_dir() {
                path.join(USUAL)
            } else {
                path
            })
            .to_lowercase()
        })
        .collect();
    let mut names = (0..).map(|n| match n {
        0 => name.to_owned(),
        n if name == UNTITLED => format!("{name} {}", n + 1),
        1 => format!("{name} copy"),
        n => format!("{name} copy {n}"),
    });
    let free = |name: &String| !taken.contains(&title(&Path::new(name).join(USUAL)).to_lowercase());
    Ok(folder.join(names.find(free).expect("endless names")))
}

fn untitled(name: &str) -> bool {
    name.strip_prefix(UNTITLED).is_some_and(|rest| {
        let number = rest.strip_prefix(' ');
        rest.is_empty() || number.is_some_and(|n| n.parse::<u32>().is_ok())
    })
}

pub fn begin() -> io::Result<PathBuf> {
    let folder = folder().ok_or_else(|| io::Error::other("There is no folder for projects."))?;
    create(&free(&folder, UNTITLED)?, EMPTY.as_bytes())
}

pub fn unnamed(project: &Path, home: Option<&Path>) -> bool {
    let place = project.parent().unwrap_or(project);
    let name = place.file_name().unwrap_or_default();
    untitled(&name.to_string_lossy())
        && project.ends_with(USUAL)
        && home.is_some()
        && place.parent() == home
}

pub fn sweep(project: &Path) {
    if !unnamed(project, folder().as_deref()) {
        return;
    }
    let folder = project.parent().unwrap_or(project);
    let bare = |entry: fs::DirEntry| match entry.file_name() {
        name if name == USUAL => true,
        name if name == "nodes" => {
            fs::read_dir(entry.path()).is_ok_and(|mut nodes| nodes.next().is_none())
        }
        _ => false,
    };
    let bare = fs::read_dir(folder).is_ok_and(|mut entries| entries.all(|e| e.is_ok_and(bare)));
    let Ok(there) = Stamp::entry(project) else {
        return;
    };
    let empty = || Workspace::read(project).is_ok_and(|workspace| workspace.graph.is_empty());
    if bare && empty() && Stamp::entry(project).is_ok_and(|now| now == there) {
        let _ = fs::remove_file(project);
        let _ = fs::remove_dir(folder.join("nodes"));
        let _ = fs::remove_dir(folder);
    }
}

fn ending(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ending| ending.eq_ignore_ascii_case("json"))
}

fn named(chosen: &Path) -> io::Result<(PathBuf, PathBuf)> {
    let name = if ending(chosen) {
        chosen.file_stem()
    } else {
        chosen.file_name()
    };
    let name = name.ok_or_else(|| io::Error::other("Choose a name for the project."))?;
    if let Some(flaw) = flaw(&name.to_string_lossy()) {
        return Err(io::Error::other(flaw));
    }
    Ok((chosen.with_file_name(name), USUAL.into()))
}

pub fn claimed(chosen: &Path) -> io::Result<Option<(PathBuf, PathBuf)>> {
    let Some(home) = folder() else {
        return Ok(None);
    };
    let Some(parent) = chosen.parent().and_then(|dir| dir.real().ok()) else {
        return Ok(None);
    };
    if chosen.is_file() || !parent.starts_with(&home) {
        return Ok(None);
    }
    if parent == home {
        return named(chosen).map(Some);
    }
    let project = |dir: &Path| {
        let marked = MARKS.iter().any(|mark| dir.join(mark).exists());
        let files = fs::read_dir(dir).into_iter().flatten().flatten();
        let mut files = files.map(|entry| entry.path());
        marked || files.any(|path| ending(&path) && super::worth_showing(&path))
    };
    if (parent.ancestors().take_while(|dir| **dir != home)).any(project) {
        return Ok(None);
    }
    if fs::read_dir(&parent)?.next().is_some() {
        return named(chosen).map(Some);
    }
    let mut name = PathBuf::from(chosen.file_name().unwrap_or_default());
    if !ending(&name) {
        name.as_mut_os_string().push(".json");
    }
    Ok(Some((parent, name)))
}

fn taken() -> io::Error {
    let reason = "There is already a project with this name. Choose another one.";
    io::Error::new(io::ErrorKind::AlreadyExists, reason)
}

pub fn make(folder: &Path, fill: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
    let present = match fs::symlink_metadata(folder) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => false,
        Err(e) => return Err(e),
        Ok(data) if data.is_dir() && fs::read_dir(folder)?.next().is_none() => true,
        Ok(_) => return Err(taken()),
    };
    let around = if present {
        folder
    } else {
        folder.parent().unwrap_or(folder)
    };
    fs::create_dir_all(around)?;
    let stage = disk::stage(around)?;
    fill(stage.path())?;
    fs::create_dir_all(stage.path().join("nodes"))?;
    let put = if present {
        system::settle(stage.path()).and_then(|()| unpack(stage.path(), folder))
    } else {
        publish_folder(stage, folder)
    };
    put.map_err(|error| match error.kind() {
        io::ErrorKind::AlreadyExists => taken(),
        _ => error,
    })
}

fn unpack(stage: &Path, folder: &Path) -> io::Result<()> {
    let names = |dir: &Path| -> io::Result<Vec<_>> {
        let entries = fs::read_dir(dir)?;
        entries.map(|entry| Ok(entry?.file_name())).collect()
    };
    if names(folder)?.iter().any(|name| !stage.ends_with(name)) {
        return Err(taken());
    }
    let mut names = names(stage)?;
    names.sort_by_key(|name| (!stage.join(name).is_dir(), ending(Path::new(name))));
    let mut names = names.iter();
    names.try_for_each(|name| system::put(&stage.join(name), &folder.join(name)))
}

fn write(path: &Path, text: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(text)?;
    file.sync_all()
}

pub fn create(chosen: &Path, workspace: &[u8]) -> io::Result<PathBuf> {
    let (folder, file) = match claimed(chosen)? {
        Some(place) => place,
        None => named(chosen)?,
    };
    make(&folder, |stage| write(&stage.join(&file), workspace))?;
    let project = folder.join(file).real()?;
    forget_preview(&project);
    tints::free(&project);
    Ok(project)
}

pub fn portable(root: &Path) -> bool {
    let root = root.real();
    !folder().is_some_and(|home| root.is_ok_and(|root| home.starts_with(root)))
}

pub const UNREADABLE: &str = "This name has letters that Gemma cannot read. Rename it first.";

pub fn within(root: &Path, path: &Path) -> io::Result<String> {
    let real = path.real().ok();
    let inside = path
        .strip_prefix(root)
        .ok()
        .or_else(|| real.as_ref()?.strip_prefix(root).ok());
    if let Some(inside) = inside {
        if inside.as_os_str().is_empty() {
            return Ok(".".into());
        }
        if let Some(parts) = inside
            .iter()
            .map(|part| part.to_str())
            .collect::<Option<Vec<_>>>()
        {
            return Ok(parts.join("/"));
        }
    }
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| io::Error::other(UNREADABLE))
}

pub type Carry<'a> = dyn FnMut(&str, bool) -> io::Result<String> + 'a;

pub fn copy(
    root: &Path,
    (folder, file): (&Path, &Path),
    code: &Code,
    workspace: impl FnOnce(&mut Carry) -> io::Result<String>,
) -> io::Result<(PathBuf, String)> {
    let mut text = String::new();
    make(folder, |stage| {
        let mut copy = Copy::new(root);
        if !root.is_dir() {
            copy.recall(code, stage)?;
        } else {
            copy.all(stage)?;
        }
        let mut file = fs::File::create_new(stage.join(file))?;
        text = workspace(&mut |path, wanted| copy.carry(path, wanted, stage))?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    })?;
    let project = folder.join(file).real()?;
    forget_preview(&project);
    tints::free(&project);
    Ok((project, text))
}

fn plain(path: &Path) -> bool {
    path.components().all(|part| match part {
        Component::CurDir => true,
        Component::Normal(name) => !apart(&name.to_string_lossy()),
        _ => false,
    })
}

fn inner(root: &Path, path: &Path) -> Option<PathBuf> {
    if !plain(path) {
        return None;
    }
    let real = root.join(path).real().ok()?;
    (plain(real.strip_prefix(root).ok()?) && real.is_file()).then_some(real)
}

#[cfg(unix)]
fn limit(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    let from = fs::metadata(from)?.permissions().mode();
    let now = fs::metadata(to)?.permissions().mode();
    let mode = now & (from | 0o7700);
    if mode != now {
        fs::set_permissions(to, fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}

struct Copy {
    root: PathBuf,
    entries: usize,
    bytes: u64,
}

impl Copy {
    fn new(root: &Path) -> Self {
        Self {
            root: root.real().unwrap_or(root.into()),
            entries: ENTRIES,
            bytes: BYTES,
        }
    }

    fn recall(&self, code: &Code, to: &Path) -> io::Result<()> {
        for (path, text) in code {
            if let Ok(path) = path.strip_prefix(&self.root)
                && plain(path)
            {
                let to = to.join(path);
                fs::create_dir_all(to.parent().unwrap_or(&to))?;
                write(&to, text)?;
            }
        }
        Ok(())
    }

    fn all(&mut self, to: &Path) -> io::Result<()> {
        self.folder(&self.root.clone(), to)
    }

    fn carry(&mut self, path: &str, wanted: bool, stage: &Path) -> io::Result<String> {
        let (from, to) = (self.root.join(path), stage.join(path));
        let kept = Path::new(path).is_absolute() || !from.exists();
        if kept || (plain(Path::new(path)) && to.exists()) {
            return Ok(path.to_owned());
        }
        match inner(&self.root, Path::new(path)).filter(|_| wanted) {
            Some(real) => {
                fs::create_dir_all(to.parent().unwrap_or(stage))?;
                self.file(&real, &to)?;
                Ok(path.to_owned())
            }
            None => Ok(from.real()?.to_str().unwrap_or(path).to_owned()),
        }
    }

    fn folder(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        fs::create_dir_all(to)?;
        #[cfg(unix)]
        limit(from, to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            let (path, name) = (entry.path(), entry.file_name());
            let (to, kind) = (to.join(&name), entry.file_type()?);
            let name = name.to_string_lossy();
            let other = || name.ends_with(".json") && super::another(&path);
            let workspace = from == self.root && (name == USUAL || other());
            if apart(&name) || workspace {
                continue;
            }
            let left = self.entries.checked_sub(1);
            self.entries = left.ok_or_else(too_large)?;
            if kind.is_symlink() {
                self.link(&path, &to)?;
            } else if kind.is_dir() {
                self.folder(&path, &to)?;
            } else if kind.is_file() {
                self.file(&path, &to)?;
            }
        }
        Ok(())
    }

    fn file(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        let left = self.bytes.checked_sub(fs::metadata(from)?.len());
        self.bytes = left.ok_or_else(too_large)?;
        fs::copy(from, to)?;
        gemma_shared::system::let_write(to)
    }

    #[cfg(unix)]
    fn link(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        let target = fs::read_link(from)?;
        let real = from.real().ok();
        let inside = |real: &PathBuf| target.is_relative() && real.starts_with(&self.root);
        let target = real.filter(|real| !inside(real)).unwrap_or(target);
        std::os::unix::fs::symlink(target, to)
    }

    #[cfg(not(unix))]
    fn link(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        let path = from.strip_prefix(&self.root).unwrap_or(from);
        match inner(&self.root, path) {
            Some(real) => self.file(&real, to),
            None => Err(io::Error::other(format!(
                "{} is a link that Gemma cannot copy.",
                from.display()
            ))),
        }
    }
}

fn held(project: &Path, folder: PathBuf, home: Option<PathBuf>) -> Option<PathBuf> {
    if project.file_name().is_some_and(|name| name != USUAL) {
        return Some(project.to_owned());
    }
    let home = home?;
    (folder != home && folder.starts_with(home)).then_some(folder)
}

pub fn own(project: &Path) -> Option<PathBuf> {
    held(project, project.parent()?.to_owned(), known())
}

fn owned(project: &Path) -> io::Result<PathBuf> {
    let around = project
        .parent()
        .ok_or(io::ErrorKind::InvalidInput)?
        .real()?;
    let entry = around.join(project.file_name().ok_or(io::ErrorKind::InvalidInput)?);
    let own = held(&entry, around, folder());
    own.ok_or_else(|| io::Error::other("It is not in your projects folder."))
}

pub fn rename(project: &Path, name: &str) -> Result<PathBuf, Refusal> {
    let name = stash::title(name).map_err(Refusal::Other)?;
    if name == title(project) {
        return Ok(project.to_owned());
    }
    let (from, old) = (owned(project)?, project.real()?);
    let (to, new) = if from.is_dir() {
        let to = from.with_file_name(name);
        (to.clone(), to.join(USUAL))
    } else {
        let to = from.with_file_name(name + ".json");
        (to.clone(), to)
    };
    disk::closed(project, Some(project), Some(&from), None)?;
    stash::relocate(&from, &to)?;
    if let Some(list) = super::memory(super::PROJECTS) {
        let _ = super::follow(&list, &from, &to);
    }
    let new = new.real()?;
    if new != old {
        copy_preview(&old, &new);
        forget_preview(&old);
    }
    Ok(new)
}

pub fn duplicate(project: &Path) -> io::Result<()> {
    let (from, old) = (owned(project)?, project.real()?);
    let text = fs::read_to_string(project)?;
    let whole = from.is_dir();
    let name = if whole {
        from.file_name()
    } else {
        from.file_stem()
    };
    let name = name.unwrap_or_default().to_string_lossy();
    let ending = if whole { "" } else { ".json" };
    let names = (1..).map(|n| match n {
        1 => format!("{name} copy{ending}"),
        n => format!("{name} copy {n}{ending}"),
    });
    let mut places = names.map(|name| from.with_file_name(name));
    let to = places.find(|to| !to.exists()).ok_or_else(taken)?;
    let new = if whole {
        copy(&from, (&to, Path::new(USUAL)), &Code::new(), |_| Ok(text))?.0
    } else {
        write(&to, text.as_bytes())?;
        to.real()?
    };
    copy_preview(&old, &new);
    Ok(())
}

pub fn remove(project: &Path) -> io::Result<Option<Trashed>> {
    let from = owned(project)?;
    disk::closed(project, None, Some(&from), None)?;
    discard(&from)
}

fn too_large() -> io::Error {
    io::Error::other("The project is too large to copy. Copy its folder yourself.")
}

#[cfg(test)]
pub(in crate::editor) mod tests {
    use super::*;
    use std::sync::OnceLock;

    pub static FOLDER: OnceLock<PathBuf> = OnceLock::new();

    pub fn shared() -> &'static Path {
        FOLDER.get_or_init(|| {
            let folder = PathBuf::from(format!("target/test-projects-{}", std::process::id()));
            fs::create_dir_all(&folder).unwrap();
            folder.real().unwrap()
        })
    }

    fn put(path: PathBuf, text: &str) -> PathBuf {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    fn graph(ids: &[&str]) -> String {
        let node = serde_json::json!({"kind": "k"});
        let nodes = ids.iter().map(|id| (id.to_string(), node.clone()));
        let nodes: serde_json::Map<_, _> = nodes.collect();
        serde_json::json!({"nodes": nodes}).to_string()
    }

    #[test]
    #[cfg(unix)]
    fn files_of_the_project_have_relative_paths() {
        let root = Path::new("/p/night");
        let within = |path| within(root, Path::new(path)).unwrap();
        assert_eq!(within("/p/night/assets/a b.jpg"), "assets/a b.jpg");
        assert_eq!(within("/p/night-2/a.jpg"), "/p/night-2/a.jpg");
        assert_eq!(within("/p/night"), ".");
    }

    #[test]
    fn the_link_for_code_editors_follows_gemma_and_spares_what_is_not_hers() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let top = folder.path().real().unwrap();
        let [old, new, other] =
            ["v1.0.0-a/libraries", "new/libraries", "other/libraries"].map(|dir| top.join(dir));
        for dir in [&old, &new] {
            put(dir.join("core/package.json"), "{}");
        }
        let link = top.join(SHARED);
        let leads = || fs::read_link(&link).ok();
        link_at(&link, &old).unwrap();
        assert_eq!(leads(), Some(old.clone()));
        fs::remove_dir_all(old.parent().unwrap()).unwrap();
        link_at(&link, &new).unwrap();
        assert_eq!(leads(), Some(new.clone()));
        assert_eq!(
            gemma::project::linked(&top.join("Projects/song")),
            Some(new.clone())
        );

        unlink_at(&link, &top.join("new")).unwrap();
        assert!(!link.parent().unwrap().exists());
        link_at(&link, &other).unwrap();
        link_at(&link, &new).unwrap();
        unlink_at(&link, &top.join("new")).unwrap();
        assert_eq!(leads(), Some(other));
        system::unlink_folder(&link).unwrap();
        fs::create_dir(&link).unwrap();
        assert!(link_at(&link, &new).is_err() && link.is_dir() && leads().is_none());
    }

    #[test]
    fn a_name_in_the_projects_folder_stands_for_a_project_folder() {
        let home = shared();
        let new = home.join("Night v1.5.json");
        let file = create(&new, b"one").unwrap();
        assert_eq!(file, home.join("Night v1.5").join(USUAL));
        assert_eq!(root(&file).as_deref(), file.parent());
        assert!(create(&home.join("Night v1.5"), b"two").is_err());
        assert_eq!(fs::read(&file).unwrap(), b"one");
        assert_eq!(claimed(&file.with_file_name("dawn.json")).unwrap(), None);
        let moved = home.join("Dawn");
        fs::rename(file.parent().unwrap(), &moved).unwrap();
        assert_eq!(root(&moved.join(USUAL)), Some(moved.clone()));

        assert_eq!(suggest(&moved.join(USUAL)), Some(home.join("Dawn copy")));
        create(&home.join("Dawn copy"), b"").unwrap();
        assert_eq!(suggest(&moved.join(USUAL)), Some(home.join("Dawn copy 2")));
        assert_eq!(suggest(Path::new("/night.json")), None);
        assert_eq!(
            suggest(Path::new("/gone/night.json")),
            Some(home.join("Night"))
        );
    }

    #[test]
    fn a_new_project_takes_the_next_free_name_and_goes_again_only_while_it_is_bare() {
        let top = shared();
        let new = || begin().unwrap();
        let name = |file: &Path| {
            let folder = file.parent().unwrap().strip_prefix(top).unwrap();
            folder.to_str().unwrap().to_owned()
        };
        fs::create_dir(top.join("untitled 2")).unwrap();
        let (one, three) = (new(), new());
        assert_eq!([name(&one), name(&three)], ["Untitled", "Untitled 3"]);
        sweep(&one);
        assert!(!one.parent().unwrap().exists() && three.is_file());
        assert_eq!(new(), one);

        put(one.with_file_name("nodes/a.js"), "");
        sweep(&one);
        for kept in [r#"{"nodes":{},"channels":{"Beat":{}}}"#, &graph(&["a"])] {
            put(three.clone(), kept);
            sweep(&three);
            assert!(three.is_file());
        }
        let named = create(&top.join("Untitled song"), EMPTY.as_bytes()).unwrap();
        sweep(&named);
        assert!(one.is_file() && three.is_file() && named.is_file());
        fs::remove_dir(top.join("untitled 2")).unwrap();
    }

    #[test]
    fn a_copy_has_the_files_of_the_project_and_no_other_workspaces() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let top = folder.path().real().unwrap();
        let old = top.join("old");
        for file in [
            "nodes/a.js",
            "assets/a.png",
            "package.json",
            "node_modules/b/b.js",
            "other/dist/b.js",
        ] {
            put(old.join(file), "{}");
        }
        for file in [USUAL, "night.json", "other/workspace.json"] {
            put(old.join(file), &graph(&["a"]));
        }
        put(old.join("data.json"), r#"{"nodes":{"vertex":42}}"#);
        put(old.join("other/cover.png"), "cover");
        put(top.join("outside.png"), "outside");
        let new = top.join("new");
        let place = (&*new, Path::new(USUAL));
        let names = copy(&old, place, &Code::new(), |carry| {
            let paths = [
                "assets/a.png",
                "other/cover.png",
                "../outside.png",
                "gone.png",
            ];
            let paths: io::Result<Vec<_>> = paths.iter().map(|path| carry(path, true)).collect();
            Ok(paths?.join("\n"))
        });
        let (file, text) = names.unwrap();
        assert_eq!(file, new.join(USUAL));
        let outside = top.join("outside.png");
        let expected = [
            "assets/a.png",
            "other/cover.png",
            outside.to_str().unwrap(),
            "gone.png",
        ];
        assert_eq!(text, expected.join("\n"));
        assert_eq!(fs::read(new.join("other/cover.png")).unwrap(), b"cover");
        assert!(new.join("other/dist/b.js").is_file());
        assert!(new.join("other").join(USUAL).is_file());
        let mut names: Vec<_> = fs::read_dir(&new).unwrap().flatten().collect();
        names.sort_by_key(|entry| entry.file_name());
        let names: Vec<_> = names.iter().map(|entry| entry.file_name()).collect();
        let own = [
            "assets",
            "data.json",
            "nodes",
            "other",
            "package.json",
            USUAL,
        ];
        assert_eq!(names, own);
        assert_eq!(fs::read(new.join(USUAL)).unwrap(), text.as_bytes());

        copy(
            &old,
            (&top.join("newer"), Path::new(USUAL)),
            &Code::new(),
            |carry| {
                for path in [
                    "assets/a.png",
                    #[cfg(unix)]
                    "night.json/..",
                    "gone.png",
                    USUAL,
                    "",
                ] {
                    assert_eq!(carry(path, true)?, path);
                }
                Ok("new".into())
            },
        )
        .unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn only_plain_paths_that_stay_in_the_project_name_a_file() {
        use std::os::unix::fs::symlink;
        let folder = tempfile::tempdir_in("target").unwrap();
        let top = folder.path().real().unwrap();
        let root = top.join("project");
        put(top.join("outside/a.png"), "private");
        for file in ["assets/a.png", ".env", "node_modules/a.png", ".git/a.png"] {
            put(root.join(file), "");
        }
        for (target, link) in [
            ("a.png", "own.png"),
            ("../.env", "hidden.png"),
            ("../node_modules/a.png", "installed.png"),
            ("../../outside/a.png", "away.png"),
            ("../../outside", "away"),
        ] {
            symlink(target, root.join("assets").join(link)).unwrap();
        }
        let real = Some(root.join("assets/a.png"));
        for path in ["assets/a.png", "./assets/a.png", "assets/own.png"] {
            assert_eq!(inner(&root, Path::new(path)), real, "{path}");
        }
        for path in [
            "",
            "assets",
            ".env",
            "node_modules/a.png",
            ".git/a.png",
            "../outside/a.png",
            "assets/../assets/a.png",
            "assets/hidden.png",
            "assets/installed.png",
            "assets/away.png",
            "assets/away/a.png",
            root.join("assets/a.png").to_str().unwrap(),
        ] {
            assert_eq!(inner(&root, Path::new(path)), None, "{path}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_empty_folder_stays_the_same_one_with_the_same_rights() {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        let state = |path: &Path| {
            let data = fs::metadata(path).unwrap();
            (data.ino(), data.mode() & 0o7777)
        };
        let names = |path: &Path| {
            let entries = fs::read_dir(path).unwrap().flatten();
            let mut names: Vec<_> = entries.map(|entry| entry.file_name()).collect();
            names.sort();
            names
        };
        let folder = tempfile::tempdir_in("target").unwrap();
        let top = folder.path().real().unwrap();
        let empty = |name: &str, mode| {
            let path = top.join(name);
            fs::create_dir(&path).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
            path
        };
        for (name, mode) in [("private", 0o700), ("group", 0o2770), ("open", 0o755)] {
            let path = empty(name, mode);
            let before = state(&path);
            assert_eq!(create(&path, b"new").unwrap(), path.join(USUAL));
            assert_eq!(state(&path), before);
            assert_eq!(names(&path), ["nodes", USUAL]);
        }

        let path = empty("failed", 0o700);
        let before = state(&path);
        let failed = make(&path, |stage| {
            assert!(stage.starts_with(&path));
            write(&stage.join("a"), b"")?;
            Err(io::Error::other("full"))
        });
        assert!(failed.is_err() && names(&path).is_empty());
        let late = make(&path, |stage| {
            write(&stage.join("a"), b"new")?;
            write(&path.join("a"), b"mine")
        });
        assert_eq!(late.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(names(&path), ["a"]);
        assert_eq!(fs::read(path.join("a")).unwrap(), b"mine");
        assert_eq!(state(&path), before);

        let old = empty("old", 0o700);
        put(old.join("nodes/a.js"), "");
        fs::set_permissions(old.join("nodes"), fs::Permissions::from_mode(0o750)).unwrap();
        let new = top.join("new");
        let place = (&*new, Path::new(USUAL));
        copy(&old, place, &Code::new(), |_| Ok("new".into())).unwrap();
        assert_eq!(state(&new).1, 0o700);
        assert_eq!(
            state(&new.join("nodes")).1 & 0o027,
            state(&old.join("nodes")).1 & 0o027 & state(&top.join("open/nodes")).1
        );
    }

    #[test]
    fn a_folder_of_projects_takes_new_ones_and_a_project_takes_files() {
        let home = shared();
        let group = home.join("Series");
        put(group.join("cover.txt"), "");
        put(group.join("one/workspace.json"), &graph(&["a"]));
        fs::create_dir_all(group.join("one/drafts")).unwrap();
        fs::create_dir(group.join("two")).unwrap();
        let claim = |path: &str| claimed(&group.join(path)).unwrap();
        let new = |folder: &str, file: &str| Some((group.join(folder), file.into()));
        assert_eq!(claim("three.json"), new("three", USUAL));
        assert_eq!(claim("two/night"), new("two", "night.json"));
        assert_eq!(claim("one/night.json"), None);
        assert_eq!(claim("one/drafts/night.json"), None);
        put(home.join("Loose/dawn.json"), &graph(&["a"]));
        assert_eq!(claimed(&home.join("Loose/night.json")).unwrap(), None);
    }

    #[test]
    fn a_project_is_renamed_copied_and_removed_with_its_folder() {
        let top = shared().join("Shelf");
        let old = put(top.join("trim-path/workspace.json"), &graph(&["a"]));
        put(top.join("trim-path/nodes/a.js"), "");
        put(top.join("Taken/workspace.json"), &graph(&["a"]));
        assert_eq!(rename(&old, "taken"), Err(Refusal::Taken("Taken".into())));
        rename(&old, "Trim path").unwrap();
        assert!(old.is_file());
        rename(&old, "Night").unwrap();
        let new = top.join("Night/workspace.json");
        assert!(!old.exists() && new.is_file());
        duplicate(&new).unwrap();
        let copy = top.join("Night copy");
        assert!(copy.join(USUAL).is_file() && copy.join("nodes/a.js").is_file());
        let trashed = remove(&copy.join(USUAL)).unwrap().unwrap();
        assert!(!copy.exists() && new.is_file());
        trashed.restore().unwrap();
        assert!(copy.join("nodes/a.js").is_file());

        let folder = tempfile::tempdir_in("target").unwrap();
        let own = put(folder.path().join(USUAL), "{}");
        assert!(remove(&own).is_err() && rename(&own, "Dawn").is_err());
        let single = put(folder.path().join("dusk.json"), "{}");
        duplicate(&single).unwrap();
        rename(&single, "Dawn").unwrap();
        remove(&single.with_file_name("dusk copy.json")).unwrap();
        let mut names: Vec<_> = fs::read_dir(folder.path()).unwrap().flatten().collect();
        names.sort_by_key(|entry| entry.file_name());
        let names: Vec<_> = names.iter().map(|entry| entry.file_name()).collect();
        assert_eq!(names, ["Dawn.json", USUAL]);
    }

    #[test]
    fn a_project_around_the_projects_folder_is_not_copied_into_it() {
        let around = shared().parent().unwrap();
        assert!(!portable(around));
        assert!(portable(&around.join("debug")));
    }
}
