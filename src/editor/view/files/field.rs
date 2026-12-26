use super::{super::super::controls::Target, *};
use crate::editor::disk::{SILENT, is_folder, read};

pub(in crate::editor::view) use home::UNREADABLE;

impl Editor {
    pub(in crate::editor::view) fn choose_file(
        &mut self,
        target: Target,
        filters: &[(String, Vec<String>)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kind = filters.first().map_or("files", |(kind, _)| kind).to_owned();
        let endings = filters.iter().flat_map(|(_, endings)| endings);
        let wish = Wish {
            errand: Errand::File,
            kind,
            endings: endings.map(|ending| ending.to_lowercase()).collect(),
        };
        self.choose_for(target, wish, window, cx);
    }

    pub(in crate::editor::view) fn choose_folder(
        &mut self,
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let wish = Wish {
            errand: Errand::Folder,
            kind: "Folders".into(),
            endings: vec![],
        };
        self.choose_for(target, wish, window, cx);
    }

    pub(in crate::editor::view) fn choose_target(
        &mut self,
        target: Target,
        endings: &[String],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let wish = Wish {
            errand: Errand::Target,
            kind: "Targets".into(),
            endings: endings.to_vec(),
        };
        self.choose_for(target, wish, window, cx);
    }

    fn choose_for(
        &mut self,
        target: Target,
        wish: Wish,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(current) = self.path_setting(&target).map(str::to_owned) else {
            return;
        };
        let root = self.worker.snapshot.project.root.clone();
        let (errand, kind) = (wish.errand, wish.kind.clone());
        let usual = wish.endings.first().map(|ending| format!("take.{ending}"));
        self.drop_all();
        self.controls.wanting = Some(target);
        self.file_bar
            .update(cx, |bar, cx| bar.choose(errand, window, cx));
        let start = move || {
            let known = projects::folders(&kind);
            match errand {
                Errand::Folder => Start::at(inside(&root, &current, known), String::new()),
                Errand::Target => {
                    let name = names::name(Path::new(&current));
                    let name = usual.filter(|_| name.is_empty()).unwrap_or(name);
                    Start::at(aimed(&root, &current, known), name)
                }
                _ => {
                    let (folder, name) = beside(&root, &current, known);
                    Start::at(folder, name)
                }
            }
        };
        self.browse_files(wish, start, window, cx);
    }

    pub(in crate::editor::view) fn choose_package(
        &mut self,
        current: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let wish = Wish {
            errand: Errand::Package,
            kind: "Packages".into(),
            endings: vec!["tgz".into()],
        };
        self.controls.aside = self.popup.take();
        self.file_bar
            .update(cx, |bar, cx| bar.choose(Errand::Package, window, cx));
        let start = move || {
            let known = projects::folders("Packages");
            let home = dirs::home_dir().unwrap_or("/".into());
            let (folder, name) = beside(&home, &current, known);
            Start::at(folder, name)
        };
        self.browse_files(wish, start, window, cx);
    }

    pub(super) fn set_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if let Some(target) = self.controls.wanting.take() {
            self.set_path(target, path, cx);
        }
    }

    pub(in crate::editor::view) fn set_path(
        &mut self,
        target: Target,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) {
        let root = self.worker.snapshot.project.root.clone();
        let answer = read(cx.background_executor(), move || {
            let text = home::within(&root, &path);
            (root, path, text)
        });
        let before = self.path_setting(&target).map(str::to_owned);
        let own = target.clone();
        let task = cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let _ = this.update(cx, |this, cx| {
                this.controls.pathing.remove(&target);
                if this.path_setting(&target) != before.as_deref() {
                    return;
                }
                match answer {
                    Some((root, path, _)) if this.worker.snapshot.project.root != root => {
                        this.set_path(target, path, cx)
                    }
                    Some((_, _, Ok(text))) if before.is_some() => {
                        this.worker
                            .set_field(&target.node, &target.key, text.into())
                    }
                    None => this.refuse(SILENT),
                    _ => this.refuse(UNREADABLE),
                }
                cx.notify();
            });
        });
        self.controls.pathing.insert(own, task);
    }

    fn path_setting(&self, target: &Target) -> Option<&str> {
        let config = &self.worker.snapshot.interfaces.get(&target.node)?.config;
        config.get(&target.key)?.as_str()
    }
}

fn beside(root: &Path, current: &str, known: Vec<PathBuf>) -> (PathBuf, String) {
    let present = root.join(current);
    let near = present.parent().filter(|_| !current.is_empty());
    let near = near.filter(|dir| *dir != root || present.is_file());
    let known = known.iter().map(PathBuf::as_path);
    let mut folders = near.into_iter().chain(known).chain([root]);
    let folder = folders.find(|dir| is_folder(dir)).unwrap_or(root);
    (folder.to_owned(), names::name(Path::new(current)))
}

fn aimed(root: &Path, current: &str, known: Vec<PathBuf>) -> PathBuf {
    let present = (!current.is_empty()).then(|| root.join(current));
    let near = present.iter().filter_map(|path| path.parent());
    let mut folders = near.chain(known.iter().map(PathBuf::as_path));
    let folder = folders.find(|dir| is_folder(dir));
    folder.unwrap_or(root).to_owned()
}

fn inside(root: &Path, current: &str, known: Vec<PathBuf>) -> PathBuf {
    let present = (!current.is_empty()).then(|| root.join(current));
    let mut folders = present.into_iter().chain(known);
    let folder = folders.find(|dir| is_folder(dir));
    folder.unwrap_or_else(|| root.to_owned())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_looked_for_beside_the_present_one_a_folder_inside_it_then_where_the_last_one_was()
    {
        let project = tempfile::tempdir().unwrap();
        let root = project.path();
        let [assets, last] = ["assets", "last"].map(|name| root.join(name));
        std::fs::create_dir(&assets).unwrap();
        std::fs::create_dir(&last).unwrap();
        let known = [root.join("gone"), last.clone()];
        let folder = |current| beside(root, current, known.to_vec()).0;
        assert_eq!(folder("assets/gone.png"), assets);
        assert_eq!(folder("/no such folder/a.png"), last);
        assert_eq!(
            [folder("gone.png"), folder("")],
            [last.clone(), last.clone()]
        );
        assert_eq!(beside(root, "", vec![]).0, root);
        let folder = |current| inside(root, current, known.to_vec());
        assert_eq!(
            [folder("assets"), folder("gone")],
            [assets.clone(), last.clone()]
        );
        assert_eq!(inside(root, "", vec![]), root);
        let folder = |current| aimed(root, current, known.to_vec());
        assert_eq!(folder("assets/new.png"), assets);
        assert_eq!([folder("new.png"), folder("")], [root.to_owned(), last]);
    }
}
