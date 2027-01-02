use super::{Hand, Tabs, projects, step::Deed};
use gpui::App;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub(super) const GUIDE: &str = "Send one `project` step with action `new`, `start page`, `open`, `close`, `rename`, `save as`, `duplicate` or `trash`. Give a title or number as `name`. For rename give the new title as `to`. Save as with a new title as `to` copies the project with its own nodes and libraries into the projects folder and opens the copy. With the path of a .json file in a project’s folder it writes only that file, which keeps using the nodes of the project it came from. Trash closes one named project and moves it to the computer’s trash.";

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    New,
    #[serde(rename = "start page")]
    Start,
    Open,
    Close,
    Rename,
    #[serde(rename = "save as")]
    SaveAs,
    Duplicate,
    Trash,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Open,
    Close,
    Rename(String),
    SaveAs(PathBuf),
    Duplicate,
    Trash,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub tab: Option<usize>,
    pub path: PathBuf,
    pub real: PathBuf,
    pub stamp: Option<std::sync::Arc<projects::Identity>>,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Project {
    New(Option<String>),
    Start,
    File(PathBuf),
    Chosen(Choice, Job),
}

impl Choice {
    fn card(card: &projects::Project, tab: Option<usize>) -> Self {
        Self {
            tab,
            path: card.path.clone(),
            real: card.real.clone(),
            stamp: card.stamp.clone(),
            name: label(&card.path, &card.title, card.origin.is_some()),
        }
    }

    pub fn target(&self) -> projects::Target {
        projects::Target {
            path: self.path.clone(),
            stamp: self.stamp.clone(),
        }
    }

    pub fn matches(&self, path: &Path) -> bool {
        path == self.path || path == self.real
    }

    pub fn check_card(&self, tabs: &Tabs, cx: &App) -> Result<(), String> {
        let gallery = tabs.gallery(cx);
        let found = gallery.as_ref().and_then(|g| g.read(cx).known(&self.path));
        if !found.is_some_and(|now| {
            now.path == self.path
                && now.real == self.real
                && self
                    .stamp
                    .as_ref()
                    .is_none_or(|old| now.stamp.as_ref().is_some_and(|stamp| stamp.same_file(old)))
        }) {
            return Err(format!(
                "{} changed or left the start page. Use `look`.",
                self.name
            ));
        }
        Ok(())
    }

    pub fn check(&self, tabs: &Tabs, cx: &App) -> Result<(), String> {
        let Some(id) = self.tab else {
            return self.check_card(tabs, cx);
        };
        let tab = tabs.open.iter().find(|tab| tab.id == id);
        if !tab.is_some_and(|tab| !tab.watch && self.matches(&tab.path)) {
            return Err(format!(
                "Tab {id} {} changed or closed. Use `look`.",
                self.name
            ));
        }
        Ok(())
    }
}

impl Project {
    pub fn line(&self) -> String {
        match self {
            Self::New(None) => "Start a new project".into(),
            Self::New(Some(name)) => format!("Start a new project called “{name}”"),
            Self::Start => "Go to the start page".into(),
            Self::File(path) => format!("Open “{}”", path.display()),
            Self::Chosen(target, job) => {
                let mut name = target.name.clone();
                if let Some(id) = target.tab {
                    name = format!("tab {id} {name}");
                }
                match job {
                    Job::Open => format!("Open {name}"),
                    Job::Close => format!("Close {name}"),
                    Job::Rename(to) => format!("Rename {name} to “{to}”"),
                    Job::SaveAs(to) => match copied(to) {
                        Some(title) => format!("Copy {name} to a new project “{title}”"),
                        None => format!("Save {name} as “{}”", to.display()),
                    },
                    Job::Duplicate => format!("Duplicate {name}"),
                    Job::Trash => format!("Move {name} to the trash"),
                }
            }
        }
    }

    pub fn check_name(&self) -> Result<(), String> {
        let name = match self {
            Self::New(name) => name.as_deref(),
            Self::Chosen(_, Job::SaveAs(to)) => copied(to),
            _ => None,
        };
        match name {
            Some(name) if projects::home::holds(name) => Err(format!(
                "There is already a project called “{name}”. Nothing was made."
            )),
            _ => Ok(()),
        }
    }

    pub fn check(&self, tabs: &Tabs, cx: &App) -> Result<(), String> {
        if let Self::Chosen(target, job) = self {
            target.check(tabs, cx)?;
            if matches!(job, Job::Duplicate | Job::Rename(_) | Job::Trash)
                && projects::home::own(&target.path).is_none()
            {
                return Err(format!("{} isn't in your projects folder.", target.name));
            }
            if *job == Job::Trash && target.path != target.real {
                return Err(
                    "This project is a link. Choose the original project on the start page.".into(),
                );
            }
            if matches!(job, Job::Trash | Job::Duplicate)
                && tabs
                    .home
                    .as_ref()
                    .and_then(|home| home.read(cx).stash.project.as_ref())
                    .is_some_and(|work| work.get().is_none())
            {
                return Err("Wait for Gemma to finish working on the other project.".into());
            }
            if matches!(job, Job::Trash | Job::Duplicate)
                && let Some(tab) = tabs.open.iter().find(|tab| target.matches(&tab.path))
            {
                if Some(tab.id) != target.tab || tab.watch {
                    return Err("The open tabs changed. Use `look`.".into());
                }
                if let Some(editor) = tab.editor.as_ref().map(|e| e.read(cx))
                    && editor.file_bar.read(cx).writing().is_some()
                {
                    return Err(format!(
                        "Wait until Gemma has finished writing the copy of {}.",
                        target.name
                    ));
                }
            }
        }
        Ok(())
    }
}

impl Hand {
    fn current_project(&self) -> Option<(&str, &Project)> {
        let id = self.under.as_deref()?;
        let (batch, at) = self.queue.seat(id)?;
        match &self.queue.batches[batch].steps[at].deed {
            Deed::Project(project) => Some((id, project)),
            _ => None,
        }
    }

    pub(in crate::editor) fn trashing(&self, tab: usize) -> bool {
        matches!(self.current_project(), Some((_, Project::Chosen(target, Job::Trash))) if target.tab == Some(tab))
    }

    pub(in crate::editor) fn changing_project(&self) -> Option<&str> {
        Some(self.current_project()?.0)
    }
}

fn copied(to: &Path) -> Option<&str> {
    let home = projects::home::known()?;
    (to.parent() == Some(&home) && !projects::home::ending(to))
        .then(|| to.file_name()?.to_str())
        .flatten()
}

fn place(to: &str) -> Result<PathBuf, String> {
    let file = super::step::file_path(to)?;
    if file.components().count() > 1 || projects::home::ending(&file) {
        return Ok(file);
    }
    let title = crate::editor::stash::title(to)?;
    Ok(projects::home::folder().map_or(file, |home| home.join(title)))
}

fn label(path: &Path, title: &str, twins: bool) -> String {
    if !twins {
        return format!("“{title}”");
    }
    let folder = if path.file_name().is_some_and(|name| name == projects::USUAL) {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    format!("“{title}” ({})", folder.display())
}

impl Tabs {
    fn tab_name(&self, path: &Path, cx: &App) -> String {
        let title = projects::title(path);
        let twins = self
            .open
            .iter()
            .any(|tab| tab.path != path && projects::title(&tab.path) == title)
            || self
                .gallery(cx)
                .is_some_and(|g| g.read(cx).known(path).is_some_and(|p| p.origin.is_some()));
        label(path, &title, twins)
    }

    pub(super) fn project_step(
        &self,
        action: Action,
        name: Option<&str>,
        to: Option<&str>,
        cx: &App,
    ) -> Result<Project, String> {
        use crate::editor::stash::title;
        if to.is_some() && !matches!(action, Action::Rename | Action::SaveAs) {
            return Err("Only rename and save as take `to`. For a copy under another name, use save as with the new title as `to`.".into());
        }
        let job = match action {
            Action::Start if name.is_some() => {
                return Err("Leave `name` out for the start page.".into());
            }
            Action::Start => return Ok(Project::Start),
            Action::New => return Ok(Project::New(name.map(title).transpose()?)),
            Action::Open => {
                if let Some(name) = name
                    && (Path::new(name).is_absolute()
                        || Path::new(name).starts_with("~")
                        || name
                            .get(..7)
                            .is_some_and(|s| s.eq_ignore_ascii_case("file://")))
                {
                    return super::step::file_path(name).map(Project::File);
                }
                Job::Open
            }
            Action::Close => Job::Close,
            Action::Rename => Job::Rename(title(to.ok_or("Give the new title as `to`.")?)?),
            Action::SaveAs => Job::SaveAs(place(
                to.ok_or("Give a new title or a file path as `to`.")?,
            )?),
            Action::Duplicate => Job::Duplicate,
            Action::Trash => Job::Trash,
        };
        let tab_only = matches!(job, Job::Close | Job::SaveAs(_));
        let current = tab_only || matches!(job, Job::Rename(_));
        let gallery = self.gallery(cx);
        let gallery = gallery.as_ref().map(|g| g.read(cx));
        let mut found = vec![];
        for tab in self.open.iter().filter(|tab| !tab.watch) {
            let number = name == Some(&format!("tab {}", tab.id));
            let front = name.is_none() && current && self.shows(tab);
            if !number && !front && name != Some(&projects::title(&tab.path)) {
                continue;
            }
            let mut target = match gallery.and_then(|g| g.known(&tab.path)) {
                Some(card) => Choice::card(card, Some(tab.id)),
                None => Choice {
                    tab: Some(tab.id),
                    path: tab.path.clone(),
                    real: tab.path.clone(),
                    stamp: None,
                    name: String::new(),
                },
            };
            target.name = self.tab_name(&tab.path, cx);
            if number || front {
                return Ok(Project::Chosen(target, job));
            }
            found.push(target);
        }
        let Some(name) = name else {
            return Err(
                "Give one project as `name`, e.g. “tab 2” or “project 3” from `look`.".into(),
            );
        };
        if let Some(gallery) = gallery {
            for project in gallery.shown_projects() {
                let tab = self
                    .open
                    .iter()
                    .find(|tab| tab.path == project.real || tab.path == project.path);
                if self
                    .hand
                    .projects
                    .get(&project.real)
                    .is_some_and(|id| name == format!("project {id}"))
                {
                    if tab_only && tab.is_none() {
                        return Err(format!("“{}” isn't open. Open it first.", project.title));
                    }
                    return Ok(Project::Chosen(
                        Choice::card(project, tab.map(|t| t.id)),
                        job,
                    ));
                }
                if !tab_only && project.title == name && tab.is_none() {
                    found.push(Choice::card(project, None));
                }
            }
        }
        match found.len() {
            1 => Ok(Project::Chosen(found.remove(0), job)),
            0 if tab_only => Err(format!("There is no tab called “{name}”. Use `look`.")),
            0 => Err(format!(
                "I can't see “{name}”. Use `look` on the start page."
            )),
            _ => Err(format!(
                "Several projects are called “{name}”. Give the tab or project number from `look`."
            )),
        }
    }

    pub(super) fn tab_list(&self, cx: &App) -> String {
        let tabs = self
            .open
            .iter()
            .map(|tab| {
                let state = if tab.watch {
                    " (watching)"
                } else if self.shows(tab) {
                    " (in front)"
                } else {
                    ""
                };
                let root = tab.editor.as_ref().map(|editor| {
                    let editor = editor.read(cx);
                    editor.worker.snapshot.project.root.as_path()
                });
                let nodes = match root.filter(|root| !tab.path.starts_with(root)) {
                    Some(root) => format!(", with the nodes of {}", root.display()),
                    None => String::new(),
                };
                let name = self.tab_name(&tab.path, cx);
                format!("tab {} {name}{state}{nodes}", tab.id)
            })
            .collect::<Vec<_>>();
        if tabs.is_empty() {
            "No open tabs.".into()
        } else {
            format!("Open tabs: {}.", tabs.join(", "))
        }
    }

    pub(super) fn start_page(&mut self, cx: &App) -> String {
        let mut text = String::from("Start page. New project, Open a file.");
        let Some(gallery) = self.gallery(cx) else {
            return text;
        };
        let gallery = gallery.read(cx);
        if let Some(query) = gallery.filter_text() {
            text += &format!(" Filtered by “{query}”.");
        }
        let mut projects = gallery.shown_projects().peekable();
        if projects.peek().is_none() {
            text += " No projects shown.";
        }
        for project in projects {
            let next = self.hand.projects.len() + 1;
            let id = self
                .hand
                .projects
                .entry(project.real.clone())
                .or_insert(next);
            let name = label(&project.path, &project.title, project.origin.is_some());
            text += &format!("\nproject {id} {name}");
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::projects::home::tests::shared;

    #[test]
    fn a_title_to_save_as_means_a_project_of_its_own() {
        let home = shared();
        let copy = place("Above  the River").unwrap();
        assert_eq!(copy, home.join("Above the River"));
        assert_eq!(copied(&copy), Some("Above the River"));
        for file in ["draft.json", "drafts/night"] {
            assert_eq!(place(file).unwrap(), Path::new(file));
            assert_eq!(copied(Path::new(file)), None);
        }
        assert!(place(".hidden").is_err());
    }
}
