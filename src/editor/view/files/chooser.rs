use super::Command;
use gpui::{App, Window};
use std::{
    future::Future,
    path::{Path, PathBuf},
};

pub type Choice = Result<Option<PathBuf>, String>;

struct Dialog<'a> {
    title: &'a str,
    accept: &'a str,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    filters: Vec<(&'a str, Vec<String>)>,
    folder: &'a Path,
    save: Option<String>,
}

pub fn choose(
    command: Command,
    current: &Path,
    window: &Window,
    cx: &App,
) -> impl Future<Output = Choice> + use<> {
    let open = command == Command::Open;
    let (title, accept) = match command {
        Command::New => ("New project", "Create"),
        Command::Open => ("Open workspace", "Open"),
        _ => ("Save workspace as", "Save"),
    };
    Dialog {
        title,
        accept,
        filters: vec![("Workspaces", vec!["*.json".into()])],
        folder: current.parent().unwrap_or(Path::new("")),
        save: (!open).then(|| super::names::name(current)),
    }
    .ask(window, cx)
}

pub fn pick(
    title: &str,
    filters: &[(String, Vec<String>)],
    folder: &Path,
    window: &Window,
    cx: &App,
) -> impl Future<Output = Choice> + use<> {
    let patterns = |extensions: &Vec<String>| extensions.iter().map(|e| pattern(e)).collect();
    Dialog {
        title,
        accept: "Choose",
        filters: filters
            .iter()
            .map(|(name, extensions)| (name.as_str(), patterns(extensions)))
            .collect(),
        folder,
        save: None,
    }
    .ask(window, cx)
}

fn pattern(extension: &str) -> String {
    let either = |c: char| format!("[{}{}]", c.to_ascii_lowercase(), c.to_ascii_uppercase());
    let letters = extension.chars().map(|c| match c {
        c if c.is_ascii_alphabetic() => either(c),
        c => c.into(),
    });
    format!("*.{}", letters.collect::<String>())
}

impl Dialog<'_> {
    #[cfg(target_os = "linux")]
    fn ask(self, window: &Window, _: &App) -> impl Future<Output = Choice> + use<> {
        use ashpd::{
            Error, WindowIdentifier,
            desktop::{
                ResponseError,
                file_chooser::{FileFilter, OpenFileRequest, SaveFileRequest},
            },
        };
        use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
        use url::Url;

        let owner = (gpui::guess_compositor() == "Wayland").then(|| {
            let surface = HasWindowHandle::window_handle(window).ok()?.as_raw();
            Some((surface, window.display_handle().ok()?.as_raw()))
        });
        let folder = self.folder.to_owned();
        let (title, accept) = (self.title.to_owned(), self.accept.to_owned());
        let filters = self
            .filters
            .into_iter()
            .chain([("All files", vec!["*".into()])])
            .map(|(name, patterns)| {
                let filter = FileFilter::new(name);
                patterns
                    .iter()
                    .fold(filter, |filter, glob| filter.glob(glob))
            });
        let filters: Vec<_> = filters.collect();
        async move {
            let owner = match owner.flatten() {
                Some((surface, display)) => {
                    WindowIdentifier::from_raw_handle(&surface, Some(&display)).await
                }
                None => None,
            };
            let chosen = async {
                if let Some(name) = &self.save {
                    let request = SaveFileRequest::default()
                        .identifier(owner)
                        .title(title.as_str())
                        .accept_label(accept.as_str())
                        .modal(true)
                        .filters(filters)
                        .current_name(name.as_str())
                        .current_folder::<PathBuf>(folder)?;
                    request.send().await?.response()
                } else {
                    let request = OpenFileRequest::default()
                        .identifier(owner)
                        .title(title.as_str())
                        .accept_label(accept.as_str())
                        .modal(true)
                        .filters(filters)
                        .current_folder::<PathBuf>(folder)?;
                    request.send().await?.response()
                }
            };
            match chosen.await {
                Ok(files) => match files.uris().first() {
                    Some(uri) => Url::parse(uri.as_str())
                        .ok()
                        .and_then(|uri| uri.to_file_path().ok())
                        .map(Some)
                        .ok_or_else(|| "The file is not on this computer.".into()),
                    None => Ok(None),
                },
                Err(Error::Response(ResponseError::Cancelled | ResponseError::Other)) => Ok(None),
                Err(error) => {
                    eprintln!("Gemma could not open a file dialog: {error}");
                    Err("The desktop has no file dialog to offer.".into())
                }
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn ask(self, _: &Window, cx: &App) -> impl Future<Output = Choice> + use<> {
        let open = self.save.is_none().then(|| {
            cx.prompt_for_paths(gpui::PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some(self.accept.to_owned().into()),
            })
        });
        let save = self
            .save
            .map(|name| cx.prompt_for_new_path(self.folder, Some(&name)));
        async move {
            let path = if let Some(open) = open {
                let first = |paths: Option<Vec<PathBuf>>| paths.and_then(|p| p.into_iter().next());
                open.await.map(|paths| paths.map(first))
            } else {
                save.unwrap().await
            };
            path.unwrap_or(Ok(None)).map_err(|error| error.to_string())
        }
    }
}

#[cfg(test)]
#[test]
fn a_filter_matches_an_extension_in_any_case() {
    assert_eq!(pattern("jpg"), "*.[jJ][pP][gG]");
    assert_eq!(pattern("mp4"), "*.[mM][pP]4");
}
