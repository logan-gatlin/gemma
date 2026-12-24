use super::{super::super::controls::Target, *};

impl Editor {
    pub(in crate::editor::view) fn choose_file(
        &mut self,
        target: Target,
        title: &str,
        filters: &[(String, Vec<String>)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.worker.snapshot.project.root.clone();
        let folder = folder(&root, self.path_setting(&target).unwrap_or_default());
        let choice = chooser::pick(title, filters, &folder, window, cx);
        self.controls.choosing = Some(cx.spawn_in(window, async move |this, cx| {
            let choice = choice.await;
            let _ = this.update(cx, |this, cx| {
                let still = this.path_setting(&target).is_some();
                match choice {
                    Ok(Some(path)) if still => {
                        let path = home::within(&root, &path);
                        this.worker
                            .set_field(&target.node, &target.key, path.into());
                    }
                    Err(reason) if still => this.action_error = Some((this.pointer, reason)),
                    _ => {}
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn path_setting(&self, target: &Target) -> Option<&str> {
        let config = &self.worker.snapshot.interfaces.get(&target.node)?.config;
        config.get(&target.key)?.as_str()
    }
}

fn folder(root: &Path, current: &str) -> PathBuf {
    let present = root.join(current);
    let near = present.parent().filter(|dir| dir.is_dir());
    near.filter(|_| !current.is_empty())
        .unwrap_or(root)
        .to_owned()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_dialog_starts_at_the_present_file_or_in_the_project() {
        let project = tempfile::tempdir().unwrap();
        let root = project.path();
        std::fs::create_dir(root.join("assets")).unwrap();
        assert_eq!(folder(root, "assets/gone.png"), root.join("assets"));
        assert_eq!(folder(root, "/no such folder/a.png"), root);
        assert_eq!(folder(root, ""), root);
    }
}
