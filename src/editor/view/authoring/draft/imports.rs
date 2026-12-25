use super::{
    super::super::palette::{CREASE, ORANGE, PRESS, WORD, YELLOW},
    *,
};
use crate::editor::{
    packages::{Import, imports},
    stash::nodes::SHELF,
};
use std::path::PathBuf;

#[derive(Clone)]
pub(in crate::editor::view::authoring) struct Origin {
    pub path: PathBuf,
    pub root: PathBuf,
    pub owner: String,
    pub editable: bool,
}

impl Draft {
    pub(super) fn scan_imports(&mut self, cx: &mut Context<Self>) {
        let Some(origin) = self.origin.clone() else {
            return;
        };
        let source = self.buffer.text.to_string();
        let revision = self.buffer.revision;
        self.imports = Some(Err("Resolving imports…".into()));
        let task = cx.background_spawn(async move {
            imports(
                &origin.root,
                &[(&origin.path, &source, &origin.root)],
                false,
                gemma::project::libraries(),
            )
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.imports.is_some() && this.buffer.revision == revision {
                    this.imports = Some(result);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn toggle_imports(&mut self, cx: &mut Context<Self>) {
        if self.imports.take().is_none() {
            self.scan_imports(cx);
        }
        cx.notify();
    }

    pub(in crate::editor::view::authoring) fn install_result(
        &mut self,
        result: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        self.installing = false;
        match result {
            Ok(_) => {
                self.error = None;
                self.scan_imports(cx);
            }
            Err(e) => self.reject(e, cx),
        }
    }

    pub(super) fn import_panel(
        &self,
        result: &Result<Vec<Import>, String>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let head = if self.installing {
            "Installing…"
        } else {
            "Imports"
        };
        let lines = match result {
            Err(error) => vec![said(error)],
            Ok(entries) if entries.is_empty() => vec![said("Nothing is imported here.")],
            Ok(entries) => {
                let entries = entries.iter();
                entries.map(|import| self.import(import, cx)).collect()
            }
        };
        slip()
            .w(px(440.))
            .max_h(px(360.))
            .p(px(16.))
            .gap(px(8.))
            .child(headline(head))
            .children(lines)
            .id("draft-imports")
            .overflow_y_scroll()
    }

    fn import(&self, import: &Import, cx: &Context<Self>) -> Div {
        let name = bold(import.specifier.clone(), WORD)
            .flex_none()
            .max_w(px(180.));
        let line = row()
            .flex_none()
            .h(px(PRESS))
            .gap(px(10.))
            .child(one_line(name));
        if import.builtin {
            return line.child(said("Built in"));
        }
        if let Some(file) = &import.path {
            let path = file.clone();
            let name = file.file_name().unwrap_or_default();
            let folder = file.parent().and_then(Path::file_name);
            let place = Path::new(folder.unwrap_or_default()).join(name);
            let open = button("Open", CREASE, cx, move |_: &mut Self, _, cx| {
                cx.emit(DraftEvent::Open(path.clone()));
            });
            let place = one_line(said(place.display().to_string()));
            return line.child(place.flex_1()).child(open);
        }
        let owner = self.origin.as_ref().map_or(SHELF, |origin| &origin.owner);
        let installs = self.writable() && !self.installing && owner != SHELF;
        let spec = import.name.clone().filter(|name| {
            let valid = gemma::project::package_name(name);
            valid && installs
        });
        let owner = owner.to_owned();
        let install = spec.map(|spec| {
            button("Install", YELLOW, cx, move |_: &mut Self, _, cx| {
                cx.emit(DraftEvent::Install {
                    owner: owner.clone(),
                    spec: spec.clone(),
                });
            })
        });
        let missing = row()
            .flex_1()
            .gap(px(8.))
            .child(dot(ORANGE))
            .child("Not found");
        line.child(missing).children(install)
    }
}
