use super::*;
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
    ) -> impl IntoElement {
        let mut list = column()
            .gap(px(5.))
            .py(px(8.))
            .px(px(14.))
            .bg(rgb(0x1e232b))
            .text_size(px(13.))
            .flex_none();
        list = list.child(
            row()
                .child(
                    label(if self.installing {
                        "Installing…"
                    } else {
                        "Imports"
                    })
                    .flex_1(),
                )
                .child(muted("Close").cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.imports = None;
                        cx.notify();
                    }),
                )),
        );
        match result {
            Err(e) => list = list.child(muted(e)),
            Ok(entries) if entries.is_empty() => {
                list = list.child(muted("No static imports found"))
            }
            Ok(entries) => {
                for import in entries {
                    let mut line = row()
                        .gap(px(10.))
                        .flex_none()
                        .child(label(&import.specifier).min_w_0().truncate());
                    if import.builtin {
                        line = line.child(muted("Runtime"));
                    } else if let Some(file) = &import.path {
                        let path = file.clone();
                        let root = &self.origin.as_ref().unwrap().root;
                        line = line
                            .child(
                                muted(
                                    file.strip_prefix(root)
                                        .unwrap_or(file)
                                        .display()
                                        .to_string(),
                                )
                                .flex_1()
                                .truncate(),
                            )
                            .child(button("Open", false).on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |_, _, _, cx| {
                                    cx.emit(DraftEvent::Open(path.clone()))
                                }),
                            ));
                    } else {
                        line = line.child(muted("Unresolved").text_color(rgb(AMBER)).flex_1());
                        if let Some(spec) = import
                            .name
                            .clone()
                            .filter(|s| gemma::project::package_name(s))
                            && self.writable()
                            && !self.installing
                            && self.origin.as_ref().is_some_and(|o| o.owner != SHELF)
                        {
                            let owner = self.origin.as_ref().unwrap().owner.clone();
                            let target = if owner.is_empty() { "project" } else { &owner };
                            line = line.child(
                                button(&format!("Install {spec} into {target}"), false)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |_, _, _, cx| {
                                            cx.emit(DraftEvent::Install {
                                                owner: owner.clone(),
                                                spec: spec.clone(),
                                            });
                                        }),
                                    ),
                            );
                        }
                    }
                    list = list.child(line);
                }
            }
        }
        list.id("draft-imports").max_h(px(175.)).overflow_y_scroll()
    }
}
