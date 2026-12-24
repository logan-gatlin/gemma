use super::{super::kit::answered, names};
pub(super) use crate::editor::files::Failure;
use gpui::{App, EntityId, Keystroke};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    New,
    Open,
    Save,
    SaveAs,
}

impl Command {
    pub const ALL: [Self; 4] = [Self::New, Self::Open, Self::Save, Self::SaveAs];

    pub fn name(self) -> &'static str {
        match self {
            Self::New => "New project",
            Self::Open => "Open…",
            Self::Save => "Save",
            Self::SaveAs => "Save As…",
        }
    }

    pub fn keys(self) -> &'static str {
        match self {
            Self::New => "Ctrl+N",
            Self::Open => "Ctrl+O",
            Self::Save => "Ctrl+S",
            Self::SaveAs => "Ctrl+Shift+S",
        }
    }

    pub fn pressed(stroke: &Keystroke, cx: &App) -> Option<Self> {
        Self::called(stroke, stroke.modifiers.secondary(cx))
    }

    fn called(stroke: &Keystroke, secondary: bool) -> Option<Self> {
        let held = stroke.modifiers;
        if !secondary || held.number_of_modifiers() != 1 + u8::from(held.shift) {
            return None;
        }
        match (stroke.key.to_ascii_lowercase().as_str(), held.shift) {
            ("n", false) => Some(Self::New),
            ("o", false) => Some(Self::Open),
            ("s", false) => Some(Self::Save),
            ("s", true) => Some(Self::SaveAs),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Open { path: PathBuf, discard: bool },
    Stop,
    Save,
    SaveAs { path: PathBuf, replace: bool },
    Export { path: PathBuf, replace: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Errand {
    Open,
    Save,
    File,
    Folder,
    Picture,
    Film,
}

impl Errand {
    pub fn saves(self) -> bool {
        matches!(self, Self::Save | Self::Picture | Self::Film)
    }

    pub fn exports(self) -> bool {
        matches!(self, Self::Picture | Self::Film)
    }

    pub fn ending(self) -> &'static str {
        match self {
            Self::Picture => "png",
            Self::Film => "mp4",
            _ => "json",
        }
    }

    fn finish(self, mut path: PathBuf) -> PathBuf {
        let ending = self.ending();
        let given = path.extension();
        if given.is_none_or(|given| !given.eq_ignore_ascii_case(ending)) {
            path.as_mut_os_string().push(format!(".{ending}"));
        }
        path
    }
}

pub type Code = Vec<(EntityId, usize)>;

#[derive(Clone, Debug, Default)]
pub struct Risk {
    pub code: Code,
    pub unsaved: bool,
    pub blocked: Option<(String, Command)>,
    pub refused: Option<String>,
    pub film: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Exit {
    pub given: Code,
    pub failed: Option<(Request, String)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Question {
    Replace(PathBuf),
    Discard {
        path: PathBuf,
        reason: String,
        rescue: Option<Command>,
    },
    Close {
        lost: Option<(String, Command)>,
        refused: Option<String>,
        code: bool,
        given: Code,
    },
    Hurry {
        request: Request,
        code: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Cancel,
    Keep(Command),
    Agree,
}

impl Question {
    pub fn is_empty(&self) -> bool {
        matches!(
            self,
            Self::Close {
                lost: None,
                refused: None,
                code: false,
                ..
            }
        )
    }

    pub fn ways(&self) -> Vec<Way> {
        let rescue = match self {
            Self::Close { lost, .. } => lost.as_ref().map(|(_, rescue)| *rescue),
            Self::Discard { rescue, .. } => *rescue,
            _ => None,
        };
        let ways = [Some(Way::Cancel), rescue.map(Way::Keep), Some(Way::Agree)];
        ways.into_iter().flatten().collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Step {
    #[default]
    Rest,
    Browsing,
    Making,
    Choosing(Errand),
    Asking(Question, Way),
    Running(Request),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub title: String,
    pub reason: String,
    pub ways: &'static [Command],
}

impl Trouble {
    fn new(request: &Request, reason: String, present: &Path) -> Self {
        let (verb, path, ways) = match request {
            Request::Open { path, .. } => ("open", path.as_path(), &[Command::Open][..]),
            Request::SaveAs { path, .. } => ("save", path.as_path(), SAVE_AS),
            Request::Export { path, .. } => ("save", path.as_path(), &[][..]),
            Request::Save | Request::Stop => ("save", present, SAVE),
        };
        Self {
            title: format!("Could not {verb} {}", names::known(path)),
            reason,
            ways,
        }
    }
}

pub const FOREIGN: &str = "Something else has changed this file, and it does not load.";

pub const SAVE: &[Command] = &[Command::Save, Command::SaveAs];
pub const SAVE_AS: &[Command] = &[Command::SaveAs];

#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    Nothing,
    Browse,
    Make,
    Choose(Errand),
    Send(Request),
    Written,
    AskCode,
    Exit(Exit),
    CloseWindow,
}

#[derive(Clone, Debug, PartialEq)]
enum Then {
    Open(PathBuf),
    Close(Code),
}

#[derive(Default)]
pub struct Flow {
    pub step: Step,
    pub trouble: Option<Trouble>,
    then: Option<Then>,
    gallery: bool,
    errand: Option<Errand>,
    pub film: Option<String>,
    pub homeless: bool,
}

impl Flow {
    pub fn busy(&self) -> bool {
        matches!(self.step, Step::Making | Step::Running(_))
    }

    pub fn opening(&self) -> bool {
        matches!(self.step, Step::Running(Request::Open { .. }))
    }

    pub fn gallery(&self) -> bool {
        self.gallery
    }

    pub fn errand(&self) -> Option<Errand> {
        self.errand
    }

    pub fn opened(&self) -> Option<&Path> {
        match &self.step {
            Step::Running(Request::Open { path, .. }) => Some(path),
            _ => None,
        }
    }

    fn home(&self) -> Step {
        if let Some(errand) = self.errand {
            Step::Choosing(errand)
        } else if self.gallery {
            Step::Browsing
        } else {
            Step::Rest
        }
    }

    pub fn leaving(&self) -> bool {
        matches!(self.step, Step::Running(_)) && matches!(self.then, Some(Then::Close(_)))
    }

    pub fn open(&self) -> bool {
        matches!(self.step, Step::Asking(..))
    }

    pub fn begin(&mut self, command: Command) -> Next {
        let saves = matches!(command, Command::Save | Command::SaveAs);
        if self.busy() || self.homeless && saves {
            return Next::Nothing;
        }
        match (&self.step, command) {
            (Step::Browsing, Command::New) => {
                self.trouble = None;
                return self.start(command);
            }
            (Step::Browsing, Command::Open) => return self.choose(Errand::Open),
            _ => {}
        }
        self.gallery = false;
        self.errand = None;
        self.cancel();
        self.trouble = None;
        self.start(command)
    }

    pub fn choose(&mut self, errand: Errand) -> Next {
        self.trouble = None;
        self.errand = Some(errand);
        self.step = Step::Choosing(errand);
        Next::Choose(errand)
    }

    pub fn made(&mut self, made: Result<PathBuf, String>) -> Next {
        if self.step != Step::Making {
            return Next::Nothing;
        }
        match made {
            Ok(path) => self.open_now(path, false),
            Err(reason) => {
                self.trouble = Some(Trouble {
                    title: "Could not make a new project".into(),
                    reason,
                    ways: &[Command::New],
                });
                self.step = self.home();
                Next::Nothing
            }
        }
    }

    pub fn wants(&self, project: &Path) -> bool {
        let next = match (&self.step, &self.then) {
            (Step::Running(Request::Open { path, .. }), _)
            | (Step::Asking(Question::Discard { path, .. }, _), _)
            | (_, Some(Then::Open(path))) => Some(path),
            _ => None,
        };
        next.is_some_and(|path| path == project)
    }

    fn start(&mut self, command: Command) -> Next {
        match command {
            Command::Save => self.send(Request::Save),
            Command::New => {
                self.step = Step::Making;
                Next::Make
            }
            Command::Open => {
                self.gallery = true;
                self.step = Step::Browsing;
                Next::Browse
            }
            Command::SaveAs => self.choose(Errand::Save),
        }
    }

    fn send(&mut self, request: Request) -> Next {
        self.step = Step::Running(request.clone());
        Next::Send(request)
    }

    fn open_now(&mut self, path: PathBuf, discard: bool) -> Next {
        self.send(Request::Open { path, discard })
    }

    pub fn cancel(&mut self) -> Next {
        let next = match &self.step {
            Step::Running(Request::Open { .. }) => Next::Send(Request::Stop),
            Step::Running(_) => {
                self.then = None;
                return Next::Nothing;
            }
            Step::Browsing => {
                self.gallery = self.homeless;
                self.trouble = None;
                Next::Nothing
            }
            Step::Choosing(_) => {
                self.errand = None;
                self.trouble = None;
                Next::Nothing
            }
            _ => Next::Nothing,
        };
        self.step = self.home();
        self.then = None;
        next
    }

    pub fn picked(&mut self, path: PathBuf) -> Next {
        let replace = false;
        let request = match self.step {
            Step::Browsing | Step::Choosing(Errand::Open) => Request::Open {
                path,
                discard: false,
            },
            Step::Choosing(Errand::Save) => Request::SaveAs { path, replace },
            Step::Choosing(errand) if errand.exports() => Request::Export {
                path: errand.finish(path),
                replace,
            },
            _ => return Next::Nothing,
        };
        self.trouble = None;
        self.send(request)
    }

    fn ask(&mut self, question: Question) -> Next {
        self.step = Step::Asking(question, Way::Cancel);
        Next::Nothing
    }

    pub fn closing(&mut self, risk: Risk, exit: Exit, present: &Path) -> Next {
        let Exit { given, failed } = exit;
        let code = !risk.code.is_empty() && risk.code != given;
        let safe = !risk.unsaved && risk.blocked.is_none();
        self.gallery = false;
        self.errand = None;
        self.film = risk.film;
        match &self.step {
            Step::Running(request) if !self.opening() => {
                if matches!(self.then, Some(Then::Close(_))) {
                    let request = request.clone();
                    return self.ask(Question::Hurry { request, code });
                }
                self.then = Some(Then::Close(given));
                return Next::Nothing;
            }
            Step::Asking(Question::Hurry { .. }, _) => return Next::Nothing,
            _ => {
                self.step = Step::Rest;
                self.then = None;
            }
        }
        let lost = match failed {
            failed @ Some((Request::SaveAs { .. } | Request::Export { .. }, _)) if safe => {
                self.stay(Exit { given, failed }, present);
                return Next::Nothing;
            }
            Some((request @ Request::SaveAs { .. }, reason)) => {
                let trouble = Trouble::new(&request, reason, present);
                let reason = format!("{}. {}", trouble.title, trouble.reason);
                Some((reason, Command::SaveAs))
            }
            Some((_, reason)) if !safe => Some((reason, Command::SaveAs)),
            _ => risk.blocked,
        };
        if lost.is_none() && risk.unsaved {
            self.then = Some(Then::Close(given));
            self.send(Request::Save)
        } else if lost.is_some() || risk.refused.is_some() {
            self.ask(Question::Close {
                lost,
                refused: risk.refused,
                code,
                given,
            })
        } else if code {
            Next::AskCode
        } else if self.film.is_some() {
            self.ask(Question::Close {
                lost: None,
                refused: None,
                code: false,
                given,
            })
        } else {
            Next::CloseWindow
        }
    }

    pub fn film_over(&mut self) {
        self.film = None;
        if let Step::Asking(question, _) = &self.step
            && question.is_empty()
        {
            self.cancel();
        }
    }

    pub fn stay(&mut self, exit: Exit, present: &Path) {
        if let Some((request, reason)) = exit.failed {
            self.trouble = Some(Trouble::new(&request, reason, present));
        }
    }

    pub fn answered(
        &mut self,
        answer: Result<(), Failure>,
        present: &Path,
        rescue: Option<Command>,
    ) -> Next {
        let request = match std::mem::take(&mut self.step) {
            Step::Running(request) | Step::Asking(Question::Hurry { request, .. }, _) => request,
            step => {
                self.step = step;
                return Next::Nothing;
            }
        };
        let closing = matches!(self.then, Some(Then::Close(_)));
        let reason = match (answer, &request) {
            (Ok(()), Request::Open { .. }) => {
                self.gallery = false;
                self.errand = None;
                return Next::Nothing;
            }
            (Ok(()), _) => {
                let exported = matches!(request, Request::Export { .. });
                self.errand = None;
                return match self.then.take() {
                    Some(Then::Open(path)) => self.open_now(path, false),
                    Some(Then::Close(given)) => Next::Exit(Exit {
                        given,
                        failed: None,
                    }),
                    None if exported => Next::Nothing,
                    None => Next::Written,
                };
            }
            (Err(Failure::Exists(_)), Request::Save) if closing => FOREIGN.into(),
            (Err(Failure::Exists(path)), _) => return self.ask(Question::Replace(path)),
            (Err(Failure::Unsaved(reason)), Request::Open { path, .. }) => {
                return self.ask(Question::Discard {
                    path: path.clone(),
                    reason,
                    rescue,
                });
            }
            (Err(Failure::Unsaved(reason) | Failure::Other(reason)), _) => reason,
        };
        if let Some(Then::Close(given)) = self.then.take() {
            let failed = Some((request, reason));
            return Next::Exit(Exit { given, failed });
        }
        self.trouble = Some(Trouble::new(&request, reason, present));
        self.step = self.home();
        Next::Nothing
    }

    pub fn decide(&mut self, way: Way) -> Next {
        let Step::Asking(question, _) = std::mem::take(&mut self.step) else {
            return Next::Nothing;
        };
        match (way, question) {
            (Way::Cancel, Question::Hurry { request, .. }) => {
                self.step = Step::Running(request);
                self.then = None;
                Next::Nothing
            }
            (Way::Cancel, Question::Replace(_)) if self.errand.is_some() => {
                self.step = self.home();
                Next::Nothing
            }
            (Way::Cancel, _) => self.cancel(),
            (Way::Agree, Question::Replace(path)) => {
                let replace = true;
                self.send(match self.errand {
                    Some(errand) if errand.exports() => Request::Export { path, replace },
                    _ => Request::SaveAs { path, replace },
                })
            }
            (Way::Agree, Question::Discard { path, .. }) => self.open_now(path, true),
            (Way::Agree, Question::Close { .. } | Question::Hurry { .. }) => Next::CloseWindow,
            (Way::Keep(command), question) => {
                self.then = match question {
                    Question::Discard { path, .. } => Some(Then::Open(path)),
                    Question::Close { given, .. } => Some(Then::Close(given)),
                    _ => return self.cancel(),
                };
                self.start(command)
            }
        }
    }

    pub fn press(&mut self, key: &str) -> Option<Way> {
        let Step::Asking(question, at) = &mut self.step else {
            return None;
        };
        let ways = question.ways();
        let mut here = ways.iter().position(|way| way == at).unwrap_or(0);
        let chosen = answered(key, &mut here, ways.len());
        *at = ways[here];
        chosen.map(|chosen| ways[chosen])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(path: &str, discard: bool) -> Next {
        let path = path.into();
        Next::Send(Request::Open { path, discard })
    }

    fn save_as(path: &str, replace: bool) -> Next {
        let path = path.into();
        Next::Send(Request::SaveAs { path, replace })
    }

    fn answer(flow: &mut Flow, answer: Result<(), Failure>) -> Next {
        flow.answered(answer, Path::new(SONG), Some(Command::SaveAs))
    }

    fn failed(reason: &str) -> Result<(), Failure> {
        Err(Failure::Other(reason.into()))
    }

    const SONG: &str = "/w/song.json";
    const COPY: &str = "/w/copy.json";

    #[test]
    fn shortcuts_need_their_exact_modifiers() {
        let pressed = |stroke: &'static str| {
            let stroke = Keystroke::parse(stroke).unwrap();
            Command::called(&stroke, stroke.modifiers.control)
        };
        assert_eq!(pressed("ctrl-o"), Some(Command::Open));
        assert_eq!(pressed("ctrl-s"), Some(Command::Save));
        assert_eq!(pressed("ctrl-shift-s"), Some(Command::SaveAs));
        for other in [
            "o",
            "s",
            "shift-s",
            "alt-s",
            "ctrl-alt-s",
            "ctrl-shift-o",
            "ctrl-w",
        ] {
            assert_eq!(pressed(other), None, "{other}");
        }
    }

    #[test]
    fn one_command_runs_at_a_time_and_a_cancelled_browser_asks_for_nothing() {
        let mut flow = Flow::default();
        for errand in [Errand::File, Errand::Save] {
            flow.choose(errand);
            assert_eq!(flow.begin(Command::Open), Next::Browse);
            assert_eq!((flow.errand(), &flow.step), (None, &Step::Browsing));
        }
        assert_eq!(flow.begin(Command::SaveAs), Next::Choose(Errand::Save));
        assert_eq!(flow.step, Step::Choosing(Errand::Save));
        assert_eq!(flow.cancel(), Next::Nothing);
        assert_eq!(flow.errand(), None);
        assert_eq!(flow.step, Step::Rest);

        assert_eq!(flow.begin(Command::Save), Next::Send(Request::Save));
        assert_eq!(flow.begin(Command::Open), Next::Nothing);
        assert_eq!(flow.cancel(), Next::Nothing);
        assert_eq!(flow.step, Step::Running(Request::Save));
        assert_eq!(answer(&mut flow, Ok(())), Next::Written);
        assert_eq!(flow.step, Step::Rest);
    }

    #[test]
    fn opening_can_be_stopped_and_its_late_answer_changes_nothing() {
        let mut flow = Flow::default();
        flow.begin(Command::Open);
        let sent = flow.picked("/w/a.json".into());
        assert_eq!(sent, open("/w/a.json", false));
        assert_eq!(flow.cancel(), Next::Send(Request::Stop));
        assert_eq!(flow.step, Step::Browsing);
        let late = Err(Failure::Other("too late".into()));
        assert_eq!(answer(&mut flow, late), Next::Nothing);
        assert_eq!((&flow.step, &flow.trouble), (&Step::Browsing, &None));
    }

    #[test]
    fn every_way_out_or_failure_leads_one_step_back() {
        let mut flow = Flow::default();
        assert_eq!(flow.begin(Command::Open), Next::Browse);
        assert_eq!(flow.begin(Command::Open), Next::Choose(Errand::Open));
        flow.picked("/w/gone.json".into());
        assert_eq!(answer(&mut flow, failed("No such file")), Next::Nothing);
        assert_eq!(flow.step, Step::Choosing(Errand::Open));
        assert!(flow.trouble.is_some());
        flow.picked("/w/slow.json".into());
        assert_eq!(flow.cancel(), Next::Send(Request::Stop));
        assert_eq!(flow.step, Step::Choosing(Errand::Open));
        flow.cancel();
        assert_eq!((&flow.step, flow.gallery()), (&Step::Browsing, true));

        flow.picked("/w/gone.json".into());
        assert_eq!(answer(&mut flow, failed("No such file")), Next::Nothing);
        assert_eq!((&flow.step, flow.gallery()), (&Step::Browsing, true));
        assert!(flow.trouble.is_some());
        let sent = flow.picked("/w/a.json".into());
        assert_eq!(sent, open("/w/a.json", false));
        assert!(flow.trouble.is_none());
        assert_eq!(answer(&mut flow, Ok(())), Next::Nothing);
        assert_eq!((&flow.step, flow.gallery()), (&Step::Rest, false));

        flow.begin(Command::Open);
        flow.picked("/w/gone.json".into());
        let _ = answer(&mut flow, failed("No such file"));
        flow.cancel();
        assert_eq!((&flow.step, &flow.trouble), (&Step::Rest, &None));
        flow.begin(Command::Open);
        assert_eq!(flow.begin(Command::Save), Next::Send(Request::Save));
        assert!(!flow.gallery());
        assert_eq!(answer(&mut flow, Ok(())), Next::Written);
        assert_eq!(flow.step, Step::Rest);
    }

    #[test]
    fn a_new_project_opens_at_once_and_is_wanted_until_its_question_is_answered() {
        let new = || PathBuf::from("/w/Untitled/workspace.json");
        for command in [None, Some(Command::Open)] {
            let mut flow = Flow::default();
            command.map(|command| flow.begin(command));
            let (home, gallery) = (flow.step.clone(), flow.gallery());
            assert_eq!(flow.begin(Command::New), Next::Make);
            assert_eq!(flow.begin(Command::New), Next::Nothing);
            assert_eq!(
                flow.made(Ok(new())),
                open("/w/Untitled/workspace.json", false)
            );
            let blocked = Err(Failure::Unsaved("Disk full".into()));
            assert_eq!(answer(&mut flow, blocked), Next::Nothing);
            assert!(flow.wants(&new()));
            flow.decide(Way::Cancel);
            assert!(!flow.wants(&new()));
            assert_eq!((&flow.step, flow.gallery()), (&home, gallery));

            flow.begin(Command::New);
            assert_eq!(flow.made(Err("Disk full".into())), Next::Nothing);
            assert_eq!((&flow.step, flow.gallery()), (&home, gallery));
            assert_eq!(flow.trouble.unwrap().ways, [Command::New]);
        }
        assert_eq!(Flow::default().made(Ok(new())), Next::Nothing);
    }

    #[test]
    fn nothing_is_replaced_before_someone_agrees() {
        let exists = || Err(Failure::Exists("/w/beat.json".into()));
        let mut flow = Flow::default();
        flow.begin(Command::SaveAs);
        let sent = flow.picked("/w/beat".into());
        assert_eq!(sent, save_as("/w/beat", false));
        assert_eq!(answer(&mut flow, exists()), Next::Nothing);
        let asked = Step::Asking(Question::Replace("/w/beat.json".into()), Way::Cancel);
        assert_eq!(flow.step, asked);
        assert_eq!(flow.decide(Way::Cancel), Next::Nothing);
        assert_eq!(flow.step, Step::Choosing(Errand::Save));
        flow.cancel();
        assert_eq!(flow.step, Step::Rest);

        flow.begin(Command::Save);
        assert_eq!(answer(&mut flow, exists()), Next::Nothing);
        assert_eq!(flow.step, asked);
        assert_eq!(flow.decide(Way::Agree), save_as("/w/beat.json", true));
        assert_eq!(answer(&mut flow, Ok(())), Next::Written);

        let film = |replace| {
            let path = "/w/beat.mp4".into();
            Next::Send(Request::Export { path, replace })
        };
        flow.choose(Errand::Film);
        assert_eq!(flow.picked("/w/beat.mp4".into()), film(false));
        let exists = Err(Failure::Exists("/w/beat.mp4".into()));
        assert_eq!(answer(&mut flow, exists), Next::Nothing);
        assert_eq!(flow.decide(Way::Agree), film(true));
        assert_eq!(answer(&mut flow, Ok(())), Next::Nothing);
        assert_eq!((&flow.step, flow.errand()), (&Step::Rest, None));
    }

    #[test]
    fn unsaved_changes_can_be_kept_lost_or_moved_to_another_file() {
        const NEXT: &str = "/w/next.json";
        let ask = |flow: &mut Flow| {
            flow.begin(Command::Open);
            flow.picked(NEXT.into());
            let blocked = Err(Failure::Unsaved("Read-only folder".into()));
            assert_eq!(answer(flow, blocked), Next::Nothing);
            let question = Question::Discard {
                path: NEXT.into(),
                reason: "Read-only folder".into(),
                rescue: Some(Command::SaveAs),
            };
            assert_eq!(flow.step, Step::Asking(question, Way::Cancel));
        };
        let mut flow = Flow::default();
        ask(&mut flow);
        assert_eq!(flow.decide(Way::Cancel), Next::Nothing);
        assert_eq!(flow.step, Step::Browsing);

        ask(&mut flow);
        assert_eq!(flow.decide(Way::Agree), open(NEXT, true));
        assert_eq!(answer(&mut flow, Ok(())), Next::Nothing);

        ask(&mut flow);
        let kept = flow.decide(Way::Keep(Command::SaveAs));
        assert_eq!(kept, Next::Choose(Errand::Save));
        flow.picked("/w/copy.json".into());
        assert_eq!(answer(&mut flow, Ok(())), open(NEXT, false));
        assert_eq!(answer(&mut flow, Ok(())), Next::Nothing);

        ask(&mut flow);
        flow.decide(Way::Keep(Command::SaveAs));
        flow.cancel();
        flow.begin(Command::Save);
        assert_eq!(answer(&mut flow, Ok(())), Next::Written);
    }

    #[test]
    fn opening_offers_another_file_only_for_what_a_file_can_hold() {
        let mut flow = Flow::default();
        flow.begin(Command::Open);
        flow.picked("/w/next.json".into());
        let code = Err(Failure::Unsaved("The code is not applied.".into()));
        flow.answered(code, Path::new(SONG), None);
        let Step::Asking(question, _) = &flow.step else {
            panic!("{:?}", flow.step)
        };
        assert_eq!(question.ways(), [Way::Cancel, Way::Agree]);
    }

    #[derive(Default)]
    struct Desk {
        flow: Flow,
        risk: Risk,
        disk: Option<Failure>,
        slow: bool,
        closed: bool,
        asks_code: bool,
        asked: usize,
        saves: usize,
    }

    fn full() -> Option<Failure> {
        Some(Failure::Other("Disk full".into()))
    }

    impl Desk {
        fn new(code: usize, unsaved: bool, disk: Option<Failure>) -> Self {
            let mut desk = Self {
                disk,
                ..Self::default()
            };
            desk.risk.unsaved = unsaved;
            desk.edit_code(code);
            desk
        }

        fn edit_code(&mut self, edits: usize) {
            self.risk.code = match edits {
                0 => vec![],
                n => vec![(1.into(), n)],
            };
        }

        fn follow(&mut self, next: Next) {
            match next {
                Next::Exit(exit) => return self.exit(exit),
                Next::CloseWindow => self.closed = true,
                Next::AskCode => {
                    assert_eq!(self.flow.step, Step::Rest, "a panel hides the question");
                    self.asks_code = true;
                }
                Next::Send(Request::Save) => {
                    self.saves += 1;
                    assert!(self.saves < 10, "saves for ever");
                    if !self.slow {
                        return self.answer(self.disk.clone().map_or(Ok(()), Err));
                    }
                }
                Next::Nothing
                | Next::Browse
                | Next::Make
                | Next::Send(_)
                | Next::Choose(_)
                | Next::Written => {}
            }
            let asks = matches!(self.flow.step, Step::Asking(..));
            if asks {
                self.risk.refused = None;
            }
            assert!(!(asks && self.asks_code), "two questions at once");
            self.asked += usize::from(asks || self.asks_code);
        }

        fn exit(&mut self, exit: Exit) {
            assert!(!self.closed);
            self.asks_code = false;
            let next = self.flow.closing(self.risk.clone(), exit, Path::new(SONG));
            self.follow(next);
        }

        fn press_close(&mut self) {
            self.exit(Exit::default());
        }

        fn discard_code(&mut self) {
            assert!(self.asks_code);
            let given = self.risk.code.clone();
            self.exit(Exit {
                given,
                failed: None,
            });
        }

        fn decide(&mut self, way: Way) {
            let next = self.flow.decide(way);
            self.follow(next);
        }

        fn answer(&mut self, answer: Result<(), Failure>) {
            if answer.is_ok() {
                self.risk.unsaved = false;
                self.risk.blocked = None;
            }
            let rescue = self.risk.unsaved.then_some(Command::SaveAs);
            let next = self.flow.answered(answer, Path::new(SONG), rescue);
            self.follow(next);
        }

        fn question(&self) -> (&str, bool) {
            match &self.flow.step {
                Step::Asking(Question::Close { lost, code, .. }, Way::Cancel) => {
                    (lost.as_ref().map_or("", |(reason, _)| reason), *code)
                }
                step => panic!("{step:?}"),
            }
        }

        fn save_copy(&mut self) {
            self.decide(Way::Keep(Command::SaveAs));
            assert_eq!(self.flow.step, Step::Choosing(Errand::Save));
            let next = self.flow.picked(COPY.into());
            self.follow(next);
        }

        fn stays(&self) -> bool {
            !self.closed && !self.asks_code && self.flow.step == Step::Rest
        }
    }

    #[test]
    fn a_window_with_nothing_to_lose_closes_at_once() {
        let mut desk = Desk::new(0, false, full());
        desk.flow.begin(Command::Open);
        let gone = "/w/gone.json".into();
        desk.flow.picked(gone);
        desk.answer(failed("No such file"));
        assert!(desk.flow.trouble.is_some());
        desk.press_close();
        assert_eq!((desk.closed, desk.asked, desk.saves), (true, 0, 0));
    }

    #[test]
    fn a_film_in_the_making_keeps_the_window_until_someone_decides_or_it_is_done() {
        let rolling = || {
            let mut desk = Desk::new(0, true, None);
            desk.risk.film = Some("beat.mp4".into());
            desk.press_close();
            assert_eq!((desk.question(), desk.saves), (("", false), 1));
            desk
        };
        let mut desk = rolling();
        desk.decide(Way::Agree);
        assert_eq!((desk.closed, desk.asked), (true, 1));

        let mut desk = rolling();
        desk.decide(Way::Cancel);
        assert!(desk.stays());

        let mut desk = rolling();
        desk.risk.film = None;
        desk.flow.film_over();
        assert!(desk.stays());
        desk.press_close();
        assert_eq!((desk.closed, desk.asked), (true, 1));
    }

    #[test]
    fn the_last_changes_are_written_before_the_window_goes() {
        let mut desk = Desk::new(0, true, None);
        desk.press_close();
        assert_eq!((desk.closed, desk.asked, desk.saves), (true, 0, 1));

        let mut desk = Desk::new(0, true, None);
        desk.slow = true;
        desk.press_close();
        assert!(!desk.closed);
        let next = desk.flow.answered(Ok(()), Path::new(SONG), None);
        desk.follow(next);
        assert_eq!((desk.closed, desk.saves), (false, 2));
        desk.answer(Ok(()));
        assert_eq!((desk.closed, desk.asked), (true, 0));
    }

    #[test]
    fn changes_that_cannot_be_saved_keep_the_window_until_someone_decides() {
        for (disk, reason) in [
            (full(), "Disk full"),
            (Some(Failure::Exists(SONG.into())), FOREIGN),
        ] {
            let mut desk = Desk::new(0, true, disk);
            desk.press_close();
            assert_eq!(desk.question(), (reason, false));
            desk.decide(Way::Cancel);
            assert!(desk.stays());
            desk.press_close();
            desk.decide(Way::Agree);
            assert_eq!((desk.closed, desk.asked, desk.saves), (true, 2, 2));
        }
        let mut desk = Desk::new(0, true, full());
        desk.press_close();
        desk.save_copy();
        desk.answer(Ok(()));
        assert_eq!((desk.closed, desk.asked), (true, 1));

        let mut desk = Desk::new(0, false, None);
        desk.risk.blocked = Some(("Bad JSON".into(), Command::SaveAs));
        desk.press_close();
        assert_eq!(desk.question(), ("Bad JSON", false));
        assert_eq!(desk.saves, 0);
    }

    #[test]
    fn code_and_workspace_that_can_both_get_lost_are_one_question() {
        let both = || {
            let mut desk = Desk::new(3, true, full());
            desk.press_close();
            assert_eq!(desk.question(), ("Disk full", true));
            desk
        };
        let mut desk = both();
        desk.decide(Way::Agree);
        assert_eq!((desk.closed, desk.asked), (true, 1));

        let mut desk = both();
        desk.decide(Way::Cancel);
        assert!(desk.stays());
        desk.press_close();
        assert_eq!(desk.question(), ("Disk full", true));

        let mut desk = both();
        desk.save_copy();
        assert!(!desk.closed);
        desk.answer(Ok(()));
        assert!(desk.asks_code && !desk.closed);
        desk.discard_code();
        assert_eq!((desk.closed, desk.asked), (true, 2));

        let mut desk = Desk::new(3, true, None);
        desk.press_close();
        assert!(desk.asks_code && !desk.closed);
    }

    #[test]
    fn discarding_code_does_not_discard_a_workspace_that_fails_meanwhile() {
        let discarded = || {
            let mut desk = Desk::new(3, false, full());
            desk.press_close();
            assert!(desk.asks_code);
            desk.risk.unsaved = true;
            desk.discard_code();
            assert_eq!(desk.question(), ("Disk full", false));
            desk
        };
        let mut desk = discarded();
        desk.save_copy();
        desk.answer(Ok(()));
        assert_eq!((desk.closed, desk.asked), (true, 2));

        let mut desk = discarded();
        desk.decide(Way::Cancel);
        desk.risk.unsaved = false;
        desk.press_close();
        assert!(desk.asks_code && !desk.closed);
    }

    #[test]
    fn code_that_was_edited_after_the_consent_is_asked_about_again() {
        let mut desk = Desk::new(3, false, full());
        desk.press_close();
        desk.risk.unsaved = true;
        desk.discard_code();
        desk.save_copy();
        desk.edit_code(4);
        desk.answer(Ok(()));
        assert!(desk.asks_code && !desk.closed);
    }

    #[test]
    fn a_copy_that_fails_leaves_the_question_open_with_the_reason() {
        let mut desk = Desk::new(3, true, full());
        desk.press_close();
        desk.save_copy();
        desk.answer(failed("Read-only folder"));
        let reason = "Could not save copy.json. Read-only folder";
        assert_eq!(desk.question(), (reason, true));
        assert_eq!(desk.saves, 1);
        desk.save_copy();
        desk.answer(Err(Failure::Exists(COPY.into())));
        assert_eq!(desk.flow.decide(Way::Agree), save_as(COPY, true));
        desk.answer(Ok(()));
        assert!(desk.asks_code && !desk.closed);

        for in_dialog in [true, false] {
            let mut desk = Desk::new(0, true, full());
            desk.press_close();
            if in_dialog {
                desk.decide(Way::Keep(Command::SaveAs));
                assert_eq!(desk.flow.cancel(), Next::Nothing);
            } else {
                desk.decide(Way::Cancel);
            }
            desk.flow.begin(Command::Save);
            assert_eq!(answer(&mut desk.flow, Ok(())), Next::Written);
        }
    }

    #[test]
    fn closing_waits_for_a_file_that_is_being_written_unless_asked_twice() {
        let saving = |code| {
            let mut desk = Desk::new(code, true, None);
            desk.slow = true;
            desk.flow.begin(Command::Save);
            desk.press_close();
            assert_eq!(desk.flow.step, Step::Running(Request::Save));
            assert_eq!(desk.saves, 0);
            desk
        };
        let mut desk = saving(0);
        desk.answer(Ok(()));
        assert_eq!((desk.closed, desk.asked), (true, 0));

        let hurry = |code| {
            let mut desk = saving(code);
            for _ in 0..2 {
                desk.press_close();
                let question = Question::Hurry {
                    request: Request::Save,
                    code: code > 0,
                };
                assert_eq!(desk.flow.step, Step::Asking(question, Way::Cancel));
                assert!(!desk.closed);
            }
            desk
        };
        let mut desk = hurry(3);
        desk.decide(Way::Agree);
        assert!(desk.closed);
        let mut desk = hurry(0);
        desk.answer(Ok(()));
        assert!(desk.closed);
        let mut desk = hurry(3);
        desk.answer(Ok(()));
        assert!(desk.asks_code && !desk.closed);
        let mut desk = hurry(3);
        desk.answer(failed("Disk full"));
        assert_eq!(desk.question(), ("Disk full", true));
        let mut desk = hurry(3);
        desk.decide(Way::Cancel);
        assert_eq!(desk.flow.step, Step::Running(Request::Save));
        assert_eq!(answer(&mut desk.flow, Ok(())), Next::Written);
    }

    #[test]
    fn an_edit_that_is_refused_on_the_way_out_is_not_lost_in_silence() {
        let refused = |code, disk: Option<Failure>| {
            let mut desk = Desk::new(code, true, None);
            desk.slow = true;
            desk.press_close();
            desk.risk.refused = Some("Timed out".into());
            desk.answer(disk.map_or(Ok(()), Err));
            let Step::Asking(question, _) = &desk.flow.step else {
                panic!("{:?}", desk.flow.step)
            };
            let Question::Close { refused, .. } = question else {
                panic!("{question:?}")
            };
            assert_eq!(refused.as_deref(), Some("Timed out"));
            assert!(!desk.closed);
            desk
        };
        let mut desk = refused(0, None);
        let Step::Asking(question, _) = &desk.flow.step else {
            panic!()
        };
        assert_eq!(question.ways(), [Way::Cancel, Way::Agree]);
        desk.decide(Way::Agree);
        assert_eq!((desk.closed, desk.asked), (true, 1));
        let mut desk = refused(0, None);
        desk.decide(Way::Cancel);
        assert!(desk.stays());
        desk.press_close();
        assert_eq!((desk.closed, desk.asked), (true, 1));

        let mut desk = refused(3, None);
        assert_eq!(desk.question(), ("", true));
        desk.decide(Way::Agree);
        assert_eq!((desk.closed, desk.asked), (true, 1));
        let mut desk = refused(3, full());
        assert_eq!(desk.question(), ("Disk full", true));
        desk.save_copy();
        desk.answer(Ok(()));
        assert!(desk.asks_code && !desk.closed);
    }

    #[test]
    fn closing_can_be_taken_back_while_the_file_is_being_written() {
        let mut desk = Desk::new(3, true, None);
        desk.slow = true;
        desk.press_close();
        assert!(desk.flow.leaving());
        assert_eq!(desk.flow.cancel(), Next::Nothing);
        assert!(!desk.flow.leaving());
        assert_eq!(desk.flow.step, Step::Running(Request::Save));
        assert_eq!(answer(&mut desk.flow, Ok(())), Next::Written);

        desk.flow.begin(Command::Save);
        assert!(!desk.flow.leaving());
        desk.press_close();
        assert!(desk.flow.leaving());
        desk.press_close();
        assert!(desk.flow.open() && !desk.flow.leaving());
    }

    #[test]
    fn a_window_that_has_to_stay_still_tells_what_failed() {
        let mut desk = Desk::new(3, true, full());
        desk.press_close();
        desk.save_copy();
        let Next::Exit(exit) = answer(&mut desk.flow, failed("Read-only folder")) else {
            panic!("{:?}", desk.flow.step)
        };
        desk.flow.stay(exit, Path::new(SONG));
        assert!(desk.stays());
        let trouble = desk.flow.trouble.as_ref().unwrap();
        assert_eq!(trouble.title, "Could not save copy.json");
        assert_eq!(trouble.reason, "Read-only folder");
        desk.flow.stay(Exit::default(), Path::new(SONG));
        assert!(desk.flow.trouble.is_some());
    }

    #[test]
    fn a_copy_of_a_safe_workspace_that_fails_says_so_and_asks_nothing() {
        let mut desk = Desk::new(0, false, None);
        desk.flow.begin(Command::SaveAs);
        desk.flow.picked(COPY.into());
        desk.press_close();
        desk.answer(failed("Read-only folder"));
        assert!(desk.stays());
        let trouble = desk.flow.trouble.as_ref().unwrap();
        assert_eq!(trouble.title, "Could not save copy.json");
        assert_eq!(trouble.reason, "Read-only folder");
        desk.press_close();
        assert!(desk.closed);
    }

    #[test]
    fn an_unanswered_dialog_cannot_block_close_or_act_afterwards() {
        for command in [Command::Open, Command::SaveAs] {
            let mut desk = Desk::new(0, true, full());
            desk.flow.begin(command);
            desk.flow.begin(Command::Open);
            desk.press_close();
            assert_eq!((desk.closed, desk.asked, desk.saves), (false, 1, 1));
            let question = desk.flow.step.clone();
            assert_eq!(desk.flow.picked(COPY.into()), Next::Nothing);
            assert_eq!(desk.flow.step, question);
            desk.decide(Way::Cancel);
            assert!(desk.stays());
            desk.risk.unsaved = false;
            desk.flow.begin(command);
            desk.press_close();
            assert!(desk.closed);
        }
    }

    #[test]
    fn a_cancelled_picker_cannot_redirect_the_next_command() {
        for command in [Command::Open, Command::SaveAs] {
            let mut flow = Flow::default();
            flow.begin(command);
            flow.begin(Command::Open);
            flow.cancel();
            assert_eq!(flow.begin(Command::Save), Next::Send(Request::Save));
            assert_eq!(flow.picked(COPY.into()), Next::Nothing);
            assert_eq!(answer(&mut flow, Ok(())), Next::Written);
        }
    }

    #[test]
    fn a_late_answer_does_not_shut_what_someone_reads() {
        let mut flow = Flow {
            step: Step::Asking(Question::Replace(COPY.into()), Way::Agree),
            ..Flow::default()
        };
        let before = flow.step.clone();
        assert_eq!(answer(&mut flow, Ok(())), Next::Nothing);
        assert_eq!(flow.step, before);
    }

    #[test]
    fn a_failure_names_the_file_and_offers_a_way_on() {
        let mut flow = Flow::default();
        let mut trouble = |command, path: &str| {
            flow.begin(command);
            if command != Command::Save {
                flow.picked(path.into());
            }
            let failed = Err(Failure::Other("No such file".into()));
            assert_eq!(answer(&mut flow, failed), Next::Nothing);
            assert!(!flow.busy());
            let trouble = flow.trouble.take().unwrap();
            assert_eq!(trouble.reason, "No such file");
            (trouble.title, trouble.ways)
        };
        assert_eq!(
            trouble(Command::Open, "/w/a.json"),
            ("Could not open a.json".into(), &[Command::Open][..])
        );
        assert_eq!(
            trouble(Command::SaveAs, "/w/b.json"),
            ("Could not save b.json".into(), &[Command::SaveAs][..])
        );
        assert_eq!(
            trouble(Command::Save, ""),
            ("Could not save song.json".into(), SAVE)
        );
        flow.begin(Command::Save);
        let _ = answer(&mut flow, Err(Failure::Other("Disk full".into())));
        assert!(flow.trouble.is_some());
        flow.begin(Command::Save);
        assert!(flow.trouble.is_none());
    }

    #[test]
    fn arrows_go_round_the_answers_and_enter_takes_the_marked_one() {
        let mut flow = Flow {
            step: Step::Asking(Question::Replace("/w/a".into()), Way::Cancel),
            ..Flow::default()
        };
        assert_eq!(flow.press("enter"), Some(Way::Cancel));
        for (key, way) in [
            ("right", Way::Agree),
            ("down", Way::Cancel),
            ("up", Way::Agree),
        ] {
            assert_eq!(flow.press(key), None);
            assert_eq!(flow.press("space"), Some(way));
        }
        assert_eq!(flow.press("escape"), Some(Way::Cancel));
    }
}
