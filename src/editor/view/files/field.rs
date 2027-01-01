use super::*;
use crate::editor::disk::{SILENT, read};
use crate::editor::{controls::Target, surface::Press};
use crate::settings;

pub(in crate::editor::view) use home::UNREADABLE;

impl Editor {
    pub(in crate::editor::view) fn choose_for(
        &mut self,
        target: Target,
        action: &Press,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let wish = match action {
            Press::File { filters, .. } => Wish {
                errand: Errand::File,
                filter: filters.first().map(|(name, _)| name.clone()),
                endings: filters
                    .iter()
                    .flat_map(|(_, ext)| ext)
                    .map(|e| e.to_lowercase())
                    .collect(),
            },
            Press::Folder { .. } => Wish::new(Errand::Folder),
            Press::Target { endings, .. } => Wish {
                endings: endings.clone(),
                ..Wish::new(Errand::Target)
            },
            _ => unreachable!(),
        };
        let Some(address) = self.address_setting(&target) else {
            return;
        };
        let current = crate::editor::workspace::local(address).unwrap_or_default();
        if self.browse_files(
            wish,
            current.to_string_lossy().into_owned(),
            None,
            window,
            cx,
        ) {
            self.controls.wanting = Some(target);
            self.controls.placing = None;
        }
    }

    pub(in crate::editor::view) fn choose_package(
        &mut self,
        current: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let wish = Wish::new(Errand::Package);
        self.browse_files(wish, current, None, window, cx);
    }

    pub(in crate::editor::view) fn choose_place(
        &mut self,
        key: &'static str,
        current: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let wish = Wish::new(Errand::Folder);
        let opens = self.browse_files(wish, current, None, window, cx);
        self.controls.placing = opens.then_some(key);
        opens
    }

    pub(super) fn set_file(&mut self, path: PathBuf, folder: bool, cx: &mut Context<Self>) {
        if let Some(key) = self.controls.placing.take() {
            return settings::set(key, path.to_string_lossy().into_owned(), cx);
        }
        if let Some(target) = self.controls.wanting.take() {
            self.set_path(target, path, folder, cx);
        }
    }

    pub(in crate::editor::view) fn set_path(
        &mut self,
        target: Target,
        path: PathBuf,
        folder: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(before) = self.address_setting(&target).map(str::to_owned) else {
            return self.refuse("The file field is gone.");
        };
        let root = self.worker.snapshot.project.root.clone();
        let answer = read(cx.background_executor(), move || {
            let text = home::within(&root, &path).map(|path| gemma::address::file(&path, folder));
            (root, path, text)
        });
        let own = target.clone();
        let task = cx.spawn(async move |this, cx| {
            let answer = answer.await;
            let _ = this.update(cx, |this, cx| {
                this.controls.pathing.remove(&target);
                if this.address_setting(&target) != Some(before.as_str()) {
                    return;
                }
                match answer {
                    Some((root, path, _)) if this.worker.snapshot.project.root != root => {
                        this.set_path(target, path, folder, cx)
                    }
                    Some((_, _, Ok(text))) => {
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
        let known = vec![root.join("gone"), "last".into()];
        let on = |known: &[PathBuf]| Ground {
            file: root.join("workspace.json"),
            project: root.to_owned(),
            known: known.to_vec(),
        };
        let find = |errand, current: &str, ground: Ground| {
            Start::find(errand, "Files", current, &ground).folder
        };
        let folder = |current| find(Errand::File, current, on(&known));
        assert_eq!(folder("assets/gone.png"), assets);
        assert_eq!(folder("/no such folder/a.png"), last);
        assert_eq!(
            [folder("gone.png"), folder("")],
            [last.clone(), last.clone()]
        );
        assert_ne!(find(Errand::File, "", on(&[])), root);
        let folder = |current| find(Errand::Folder, current, on(&known));
        assert_eq!(
            [folder("assets"), folder("gone")],
            [assets.clone(), last.clone()]
        );
        let folder = |current| find(Errand::Target, current, on(&known));
        assert_eq!(folder("assets/new.png"), assets);
        assert_eq!([folder("new.png"), folder("")], [root.to_owned(), last]);
        assert_eq!(find(Errand::Target, "", on(&[])), root);
    }
}
