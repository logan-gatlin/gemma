use super::*;
use crate::editor::{
    hand::{
        UNANSWERED,
        project::{Choice, Job, Project},
    },
    view::files::Errand,
};

const TRIES: usize = 6;

impl Player {
    pub(super) async fn await_project(&mut self, ready: impl Fn(&Tabs) -> bool) -> Does<()> {
        let late = Instant::now() + LONG;
        loop {
            self.frame().await?;
            let done = self
                .with(|tabs, cx| {
                    let editor = tabs.front.read(cx);
                    if let Some(why) = editor.remark.as_ref().and_then(|r| r.refusal()) {
                        return Err(why.to_owned());
                    }
                    if editor.leaving(cx) {
                        return Err("Gemma needs the user to answer before closing.".into());
                    }
                    Ok(ready(tabs)
                        && !tabs.ways.open()
                        && !tabs.ways.moving()
                        && (tabs.at_home() || !editor.starting()))
                })?
                .map_err(Stop::Fails)?;
            if done {
                return Ok(());
            }
            if Instant::now() > late {
                return fails("The project didn't change. Use `look` to check the window.");
            }
        }
    }

    async fn start_page(&mut self) -> Does<()> {
        if !self.with(|tabs, _| tabs.at_home())? {
            let at = self
                .cx
                .update(|window, _| Tabs::home_sign(window))
                .map_err(|_| Stop::Halt)?;
            self.glide(SIGN, How::Show, |_, _| Some(at)).await?;
            self.click().await?;
            self.await_project(Tabs::at_home).await?;
        }
        Ok(())
    }

    async fn reach_project(&mut self, target: Option<&Choice>) -> Does<()> {
        self.start_page().await?;
        let path = target.map(|t| t.path.as_path());
        if let Some(path) = path {
            let roll = self.with(|tabs, cx| tabs.gallery(cx)?.read(cx).scroll_to_project(path))?;
            if let Some(roll) = roll {
                self.roll(roll).await?;
            }
        }
        let sign = |editor: &mut Editor, cx: &mut Context<Editor>| {
            editor.gallery.as_ref()?.read(cx).project_sign(path)
        };
        self.still(sign).await?;
        self.glide(SIGN, How::Show, sign).await?;
        self.beat(Beat::Aim).await?;
        if let Some(target) = target {
            self.with(|tabs, cx| target.check_card(tabs, cx))?
                .map_err(Stop::Fails)?;
        }
        self.mark = Some(match target {
            Some(target) => Mark::Project(target.target()),
            None => Mark::Folder(1),
        });
        Ok(())
    }

    async fn press_project(&mut self, target: Option<&Choice>, button: MouseButton) -> Does<()> {
        for _ in 1..TRIES {
            match self.reach_project(target).await {
                Ok(()) => {}
                Err(Stop::Fails(_)) => {
                    if let Some(target) = target {
                        self.with(|tabs, cx| target.check_card(tabs, cx))?
                            .map_err(Stop::Fails)?;
                    }
                    continue;
                }
                Err(stop) => return Err(stop),
            }
            let pressed = async {
                self.down(button).await?;
                self.release()?;
                match target.filter(|_| button == MouseButton::Right) {
                    Some(target) => self.unfolded(MenuOf::Project(target.target())).await,
                    None => Ok(()),
                }
            };
            match pressed.await {
                Err(Stop::Slipped) => {}
                done => return done,
            }
        }
        fails("The start page kept changing under the pointer. Nothing was done.")
    }

    async fn use_tab(&mut self, target: &Choice, id: usize, close: bool) -> Does<()> {
        if self.with(|tabs, _| tabs.at_home())? {
            let filtered = self.with(|tabs, cx| {
                tabs.gallery(cx)
                    .is_some_and(|g| g.read(cx).filter_text().is_some())
            })?;
            if filtered {
                self.stroke("escape")?;
                self.frame().await?;
            }
            self.stroke("escape")?;
            self.await_project(|tabs| !tabs.at_home()).await?;
        }
        let roll = self
            .tabs
            .update_in(&mut self.cx, |tabs, window, cx| {
                tabs.scroll_to_tab(id, window, cx)
            })
            .map_err(|_| Stop::Halt)?;
        if let Some(roll) = roll {
            self.roll(roll).await?;
            self.await_project(|_| true).await?;
        }
        let sign = self
            .tabs
            .update_in(&mut self.cx, |tabs, window, cx| {
                tabs.sign_of_tab(id, window, cx)
            })
            .map_err(|_| Stop::Halt)?;
        let Some(at) = sign else {
            return fails("The tab isn't in sight.");
        };
        self.glide(SIGN, How::Show, |_, _| Some(at)).await?;
        self.beat(Beat::Aim).await?;
        self.mark = Some(Mark::Tab(id, Some(target.clone())));
        self.down(if close {
            MouseButton::Middle
        } else {
            MouseButton::Left
        })
        .await?;
        self.release()?;
        self.await_project(|tabs| {
            let tab = tabs.open.iter().find(|tab| tab.id == id);
            if close {
                tab.is_none() && tabs.parting.iter().all(|own| own.tab.id != id)
            } else {
                tab.is_some_and(|t| tabs.shows(t))
            }
        })
        .await?;
        Ok(())
    }

    async fn project_menu(&mut self, target: Option<&Choice>, word: &str) -> Does<()> {
        if let Some(target) = target {
            self.press_project(Some(target), MouseButton::Right).await?;
        } else if self.desk(|editor, _, _| editor.worker.waiting())? {
            return fails(UNANSWERED);
        } else {
            self.unfold(&Of::Project).await?;
        }
        let path = [word.to_owned()];
        let found = self.desk(|editor, _, cx| {
            let petals = editor.open_petals(cx)?;
            Petal::find(&petals, &path)
                .filter(|p| p.there)
                .map(|p| p.path.clone())
        })?;
        let Some(path) = found else {
            return fails(format!(
                "“{word}” isn't available for this project now. Use `look`."
            ));
        };
        self.follow(&path).await?;
        if let Some(target) = target {
            self.with(|tabs, cx| target.check_card(tabs, cx))?
                .map_err(Stop::Fails)?;
        }
        Ok(())
    }

    async fn rename_project(&mut self, target: Option<&Choice>, name: &str) -> Does<()> {
        self.project_menu(target, "Rename").await?;
        self.click().await?;
        self.name(Some(name), None).await?;
        self.await_project(|_| true).await
    }

    async fn work_on_project(&mut self, target: &Choice, trash: bool) -> Does<()> {
        let (word, progress) = if trash {
            ("Delete", "Moving the project to the trash.")
        } else {
            ("Duplicate", "Copying the project.")
        };
        let before = self.facts()?;
        self.project_menu(Some(target), word).await?;
        if !trash && let Some(id) = target.tab {
            let late = Instant::now() + LONG;
            while self
                .with(|tabs, cx| {
                    target.check(tabs, cx)?;
                    let tab = tabs.open.iter().find(|tab| tab.id == id);
                    Ok(tab
                        .and_then(|tab| tab.editor.as_ref())
                        .is_some_and(|editor| {
                            let editor = editor.read(cx);
                            editor.unsaved() || editor.file_bar.read(cx).busy()
                        }))
                })?
                .map_err(Stop::Fails)?
            {
                if Instant::now() > late {
                    return fails(format!(
                        "{} still has unsaved changes. No copy was made.",
                        target.name
                    ));
                }
                self.frame().await?;
            }
        }
        let previous = self.desk(|editor, _, _| editor.stash.project.clone())?;
        if previous.as_ref().is_some_and(|work| work.get().is_none()) {
            return fails("Wait for Gemma to finish working on the other project.");
        }
        self.click().await?;
        let writing = self.desk(|editor, _, _| editor.stash.project.clone())?;
        let Some(writing) = writing.filter(|work| {
            previous
                .as_ref()
                .is_none_or(|old| !std::rc::Rc::ptr_eq(old, work))
        }) else {
            return fails(format!("Gemma didn't start “{word}”. Use `look`."));
        };
        self.pass(Sign::Writing(before, progress.into(), writing))?;
        self.proven().await
    }

    pub(super) async fn project(&mut self, project: &Project) -> Does<()> {
        self.await_project(|_| true).await?;
        match project {
            Project::Start => self.start_page().await?,
            Project::File(path) => {
                self.start_page().await?;
                self.open_path(path).await?;
                self.await_project(|tabs| !tabs.at_home()).await?;
            }
            Project::New(name) => {
                self.press_project(None, MouseButton::Left).await?;
                self.await_project(|tabs| tabs.open.iter().any(|t| tabs.shows(t)))
                    .await?;
                if let Some(name) = name
                    && let Err(stop) = self.rename_project(None, name).await
                {
                    let Stop::Fails(why) = stop else {
                        return Err(stop);
                    };
                    let title = self.with(|tabs, _| tabs.title())?;
                    return fails(format!("{why} The new project is open as “{title}”."));
                }
            }
            Project::Chosen(target, job) => {
                let tab = target.tab;
                if let Some(id) = tab
                    && !matches!(job, Job::Duplicate)
                {
                    let close = matches!(job, Job::Close | Job::Trash);
                    if close
                        || !self
                            .with(|tabs, _| tabs.open.iter().any(|t| t.id == id && tabs.shows(t)))?
                    {
                        self.use_tab(target, id, close).await?;
                    }
                }
                match job {
                    Job::Open if tab.is_none() => {
                        self.press_project(Some(target), MouseButton::Left).await?;
                        self.await_project(|tabs| {
                            tabs.open
                                .iter()
                                .any(|t| tabs.shows(t) && target.matches(&t.path))
                        })
                        .await?;
                    }
                    Job::Open | Job::Close => {}
                    Job::Rename(name) => {
                        self.rename_project(tab.is_none().then_some(target), name)
                            .await?
                    }
                    Job::SaveAs(path) => {
                        let before = self.facts()?;
                        self.project_menu(None, "Save as").await?;
                        self.choose_path(Errand::Save, path, before).await?;
                        self.proven().await?;
                    }
                    Job::Duplicate | Job::Trash => {
                        self.work_on_project(target, *job == Job::Trash).await?
                    }
                }
            }
        }
        let guest = self.guest;
        if self.step.is_some() {
            let told = self.with(|tabs, cx| {
                let front = if tabs.at_home() {
                    tabs.start_page(cx)
                } else if tabs.front.read(cx).worker.waiting() {
                    format!("Project “{}”. {UNANSWERED}", tabs.title())
                } else {
                    format!("Project “{}”.", tabs.title())
                };
                format!("{front}\n{}", tabs.tab_list(cx))
            })?;
            self.land(told)?;
        }
        self.with(|tabs, cx| {
            let owner = tabs.owner(guest);
            if tabs.know(cx).is_ok() {
                tabs.mark_after(owner, false, cx);
            }
        })
    }
}
