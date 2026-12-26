use super::*;
use crate::editor::disk::{SILENT, read};
use crate::editor::{controls::Target, surface::Press};

pub(in crate::editor::view) use home::UNREADABLE;

impl Editor {
    pub(in crate::editor::view) fn choose_for(
        &mut self,
        target: Target,
        action: &Press,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (errand, kind, endings) = match action {
            Press::File { filters, .. } => {
                let kind = filters.first().map_or("files", |(kind, _)| kind);
                let endings = filters
                    .iter()
                    .flat_map(|(_, ext)| ext)
                    .map(|e| e.to_lowercase());
                (Errand::File, kind, endings.collect())
            }
            Press::Folder { .. } => (Errand::Folder, "Folders", vec![]),
            Press::Target { endings, .. } => (Errand::Target, "Targets", endings.clone()),
            _ => unreachable!(),
        };
        let wish = Wish {
            errand,
            kind: kind.into(),
            endings,
        };
        if let Some(current) = self.path_setting(&target).map(str::to_owned)
            && self.browse_files(wish, current, None, window, cx)
        {
            self.controls.wanting = Some(target);
        }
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
        self.browse_files(wish, current, None, window, cx);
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
        let locate = |errand, current| Start::find(errand, root, current, known.to_vec()).folder;
        let folder = |current| locate(Errand::File, current);
        assert_eq!(folder("assets/gone.png"), assets);
        assert_eq!(folder("/no such folder/a.png"), last);
        assert_eq!(
            [folder("gone.png"), folder("")],
            [last.clone(), last.clone()]
        );
        assert_eq!(Start::find(Errand::File, root, "", vec![]).folder, root);
        let folder = |current| locate(Errand::Folder, current);
        assert_eq!(
            [folder("assets"), folder("gone")],
            [assets.clone(), last.clone()]
        );
        assert_eq!(Start::find(Errand::Folder, root, "", vec![]).folder, root);
        let folder = |current| locate(Errand::Target, current);
        assert_eq!(folder("assets/new.png"), assets);
        assert_eq!([folder("new.png"), folder("")], [root.to_owned(), last]);
    }
}
