use crate::editor::disk::blank;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

const MOST: u64 = 256 << 20;

pub fn bounded(path: &Path, most: u64) -> Option<Vec<u8>> {
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut bytes = vec![];
    let file = fs::File::open(path).ok()?;
    file.take(most + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= most).then_some(bytes)
}

#[derive(Clone)]
pub struct Store {
    dir: PathBuf,
    ending: &'static str,
    largest: u64,
}

impl Store {
    fn within(folder: &str, ending: &'static str, largest: u64) -> Option<Self> {
        let dir = dirs::cache_dir().filter(|_| !cfg!(test))?;
        Some(Self {
            dir: dir.join("gemma").join(folder),
            ending,
            largest,
        })
    }

    pub fn open() -> Option<Self> {
        Self::within("project-previews", ".png", 12 << 20)
    }

    pub fn cards() -> Option<Self> {
        Self::within("project-cards", "", 48 << 20)
    }

    fn file(&self, project: &Path) -> PathBuf {
        let hash = Sha256::digest(project.as_os_str().as_encoded_bytes());
        let name: String = hash[..16].iter().map(|b| format!("{b:02x}")).collect();
        self.dir.join(name + self.ending)
    }

    pub fn start(&self, project: &Path) -> Option<[u8; 24]> {
        let mut head = [0; 24];
        let mut file = fs::File::open(self.file(project)).ok()?;
        file.read_exact(&mut head).ok()?;
        Some(head)
    }

    pub fn load(&self, project: &Path) -> Option<Vec<u8>> {
        let file = self.file(project);
        let bytes = bounded(&file, self.largest)?;
        if let Ok(file) = fs::File::options().append(true).open(&file) {
            let _ = file.set_modified(SystemTime::now());
        }
        Some(bytes)
    }

    pub fn save(&self, project: &Path, bytes: Option<&[u8]>) -> io::Result<()> {
        let file = self.file(project);
        let Some(bytes) = bytes.filter(|bytes| bytes.len() as u64 <= self.largest) else {
            return fs::remove_file(file);
        };
        fs::create_dir_all(&self.dir)?;
        let mut draft = blank(&self.dir)?;
        draft.write_all(bytes)?;
        draft.persist(&file)?;
        self.prune(MOST)
    }

    fn prune(&self, most: u64) -> io::Result<()> {
        let mut kept = vec![];
        for entry in fs::read_dir(&self.dir)? {
            let entry = entry?;
            if let Ok(data) = entry.metadata() {
                kept.push((data.modified()?, data.len(), entry.path()));
            }
        }
        kept.sort();
        let mut bytes: u64 = kept.iter().map(|(_, size, _)| size).sum();
        for (_, size, path) in kept {
            if bytes <= most {
                break;
            }
            let _ = fs::remove_file(path);
            bytes -= size;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_has_one_picture_and_the_least_used_ones_go_first() {
        let folder = tempfile::tempdir_in("target").unwrap();
        let dir = folder.path().join("new");
        let store = Store {
            dir,
            ending: ".png",
            largest: 1000,
        };
        let [a, b, c] = ["a", "b", "c"].map(Path::new);
        assert_eq!(store.load(a), None);
        for project in [a, b, c, a] {
            store.save(project, Some(&[7; 100])).unwrap();
        }
        assert_eq!(fs::read_dir(&store.dir).unwrap().count(), 3);
        for (project, age) in [(a, 30), (b, 20), (c, 10)] {
            let file = fs::File::options().append(true).open(store.file(project));
            let time = SystemTime::now() - std::time::Duration::from_secs(age);
            file.unwrap().set_modified(time).unwrap();
        }
        assert_eq!(store.load(a), Some(vec![7; 100]));
        store.prune(250).unwrap();
        assert_eq!(
            [a, b, c].map(|p| store.load(p).is_some()),
            [true, false, true]
        );
        store.save(a, None).unwrap();
        assert_eq!(store.load(a), None);
    }
}
