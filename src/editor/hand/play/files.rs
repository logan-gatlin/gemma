use super::*;
use crate::editor::{hand::step::file_path, view::files::Errand};
use std::path::{Path, PathBuf};

impl Player {
    fn shortcut(&mut self, key: &str) -> Does<()> {
        self.key(Keystroke {
            key: key.into(),
            modifiers: Modifiers {
                control: !cfg!(target_os = "macos"),
                platform: cfg!(target_os = "macos"),
                ..Default::default()
            },
            ..Default::default()
        })
    }

    pub(super) async fn type_path(
        &mut self,
        wanted: &Path,
        folder: bool,
        errand: Option<Errand>,
    ) -> Does<PathBuf> {
        self.desk(|editor, _, _| editor.aimed.typing_path = true)?;
        let mut text = wanted.to_string_lossy().into_owned();
        if folder && !text.ends_with(std::path::is_separator) {
            text.push(std::path::MAIN_SEPARATOR);
        }
        let ready = |editor: &Editor, window: &Window, cx: &gpui::App| {
            editor.file_bar.read(cx).choosing()
                && editor.browser.read(cx).ready_for_path(errand, window, cx)
        };
        self.until(
            SOON,
            "The file window didn't open.",
            |editor, window, cx| ready(editor, window, cx).then_some(()),
        )
        .await?;
        self.beat(Beat::Seen).await?;
        self.shortcut("a")?;
        self.write(&text).await?;
        let offered = self
            .until(
                LONG,
                "The file window didn't find the path.",
                |editor, _, cx| editor.browser.read(cx).offers_path(&text, wanted, cx),
            )
            .await?
            .map_err(Stop::Fails)?;
        self.beat(Beat::Seen).await?;
        if !self.desk(|editor, window, cx| {
            ready(editor, window, cx)
                && editor
                    .browser
                    .read(cx)
                    .offers_path(&text, wanted, cx)
                    .is_some_and(|path| path.is_ok_and(|path| path == offered))
        })? {
            return fails("The file window changed. No file was chosen.");
        }
        Ok(offered)
    }

    pub(super) async fn open_path(&mut self, path: &Path) -> Does<()> {
        self.desk(|editor, _, _| editor.aimed.typing_path = true)?;
        let open = |editor: &mut Editor, cx: &mut Context<Editor>| {
            editor.gallery.as_ref()?.read(cx).folder_sign(0)
        };
        self.still(open).await?;
        self.glide(SIGN, How::Show, open).await?;
        self.mark = Some(Mark::Folder(0));
        self.click().await?;
        self.await_project(|tabs| tabs.at_home() && tabs.ways.browser)
            .await?;
        self.type_path(path, false, Some(Errand::Open)).await?;
        self.stroke("enter")
    }

    pub(super) async fn choose_path(
        &mut self,
        errand: Errand,
        path: &str,
        before: Facts,
    ) -> Does<()> {
        let path = file_path(path).map_err(Stop::Fails)?;
        let wanted = self.desk(|editor, _, _| editor.worker.snapshot.project.root.join(path))?;
        self.click().await?;
        let offered = self.type_path(&wanted, false, Some(errand)).await?;
        let sign = if errand == Errand::Save || errand.exports() {
            let progress = if errand == Errand::Save {
                "Writing the project.".into()
            } else {
                format!("Writing “{}”.", offered.display())
            };
            let writing =
                self.desk(|editor, _, cx| editor.file_bar.update(cx, |bar, _| bar.watch_write()))?;
            Sign::Writing(before, progress, writing)
        } else {
            Sign::File(before, offered)
        };
        self.pass(sign)?;
        self.stroke("enter")
    }
}
