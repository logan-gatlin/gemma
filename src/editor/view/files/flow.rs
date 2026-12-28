use super::{super::kit::answered, names};
pub(super) use crate::editor::files::{Failure, Put, Ware};
use crate::editor::{Pos, worker::FOREIGN, workspace::UNLOADED};
use gpui::{App, EntityId, Keystroke};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    New,
    Open,
    Save,
    SaveAs,
    Export,
    Close,
    StartPage,
    NextTab,
    Again,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rescue {
    New,
    Save,
    SaveAs,
    Again,
}

impl Rescue {
    pub fn word(self) -> &'static str {
        match self {
            Self::New => "New project",
            Self::Save => "Save",
            Self::SaveAs => "Save as",
            Self::Again => "Open again",
        }
    }

    pub fn command(self) -> Command {
        match self {
            Self::New => Command::New,
            Self::Save => Command::Save,
            Self::SaveAs => Command::SaveAs,
            Self::Again => Command::Again,
        }
    }
}

impl Command {
    pub fn pressed(stroke: &Keystroke, cx: &App) -> Option<Self> {
        Self::called(stroke, stroke.modifiers.secondary(cx))
    }

    fn called(stroke: &Keystroke, secondary: bool) -> Option<Self> {
        let held = stroke.modifiers;
        if stroke.key == "tab" && held.control && held.number_of_modifiers() == 1 {
            return Some(Self::NextTab);
        }
        if !secondary || held.number_of_modifiers() != 1 + u8::from(held.shift) {
            return None;
        }
        match (stroke.key.to_ascii_lowercase().as_str(), held.shift) {
            ("n", false) => Some(Self::New),
            ("o", false) => Some(Self::Open),
            ("s", false) => Some(Self::Save),
            ("s", true) => Some(Self::SaveAs),
            ("w", false) => Some(Self::Close),
            ("t", false) => Some(Self::StartPage),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Open(PathBuf),
    Stop,
    Save,
    Put(Put),
    Rename,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Errand {
    Open,
    Compare,
    Save,
    File,
    Folder,
    Package,
    Target,
    Picture,
    Film,
    Show,
    Page,
}

impl Errand {
    pub fn saves(self) -> bool {
        matches!(self, Self::Save | Self::Target) || self.exports()
    }

    pub fn exports(self) -> bool {
        matches!(self, Self::Picture | Self::Film | Self::Show | Self::Page)
    }

    pub fn ending(self) -> &'static str {
        match self {
            Self::Picture => "png",
            Self::Film => "mp4",
            Self::Show => std::env::consts::EXE_EXTENSION,
            _ => "json",
        }
    }

    pub fn suffix(self) -> String {
        match self.ending() {
            "" => String::new(),
            ending => format!(".{ending}"),
        }
    }

    pub(super) fn free(self, folder: &Path, title: &str) -> String {
        let title = if title.is_empty() { "Untitled" } else { title };
        let path = self.finish(title.into());
        let mut names = gemma_shared::numbered(&path, !self.ending().is_empty());
        let name = names.find(|name| folder.join(name).symlink_metadata().is_err());
        name.expect("endless names").into_string().unwrap()
    }

    pub fn finish(self, mut path: PathBuf) -> PathBuf {
        let ending = self.ending();
        let given = path.extension();
        let given = given.is_some_and(|given| given.eq_ignore_ascii_case(ending));
        if self != Self::Target && !given {
            path.as_mut_os_string().push(self.suffix());
        } else if self == Self::Page {
            path.set_extension(ending);
        }
        path
    }
}

pub type Code = Vec<(EntityId, usize)>;

#[derive(Clone, Debug, Default)]
pub struct Risk {
    pub code: Code,
    pub unsaved: bool,
    pub blocked: Option<(String, Rescue)>,
    pub refused: Option<String>,
    pub exports: Vec<Arc<PathBuf>>,
    pub renames: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stakes {
    pub work: Option<u64>,
    pub code: Code,
    pub entry: bool,
    pub running: Option<Request>,
    pub exports: Vec<Arc<PathBuf>>,
    pub refused: Option<String>,
}

impl Stakes {
    pub fn covered(&self, given: &Self) -> bool {
        fn holds<T: Default + PartialEq>(now: &T, then: &T) -> bool {
            *now == T::default() || now == then
        }
        holds(&self.work, &given.work)
            && holds(&self.code, &given.code)
            && holds(&self.entry, &given.entry)
            && holds(&self.running, &given.running)
            && self
                .exports
                .iter()
                .all(|job| given.exports.iter().any(|seen| Arc::ptr_eq(job, seen)))
            && holds(&self.refused, &given.refused)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Exit {
    pub given: Code,
    pub failed: Option<(Request, Trouble)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Question {
    Replace {
        put: Put,
        again: bool,
    },
    Close {
        lost: Option<(String, Rescue)>,
        refused: Option<String>,
        code: bool,
        given: Code,
    },
    Hurry {
        request: Request,
        code: bool,
    },
    Again {
        code: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Cancel,
    Keep(Rescue),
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
    Making(u64),
    Choosing,
    Recording(String, Pos),
    Asking(Question, Way),
    Running(Request),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    pub title: String,
    pub reason: String,
    pub recovery: Recovery,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Recovery {
    None,
    New,
    Retry,
    Copy,
    Again,
    Changed(bool),
    Restore,
}

impl Recovery {
    pub fn options(self) -> (&'static [Rescue], Option<Rescue>) {
        use Rescue::{Again, New, Save, SaveAs};
        match self {
            Self::None => (&[], None),
            Self::New => (&[New], None),
            Self::Retry => (&[Save, SaveAs], Some(SaveAs)),
            Self::Copy => (&[SaveAs], Some(SaveAs)),
            Self::Again => (&[Again], None),
            Self::Changed(true) => (&[Save, SaveAs, Again], Some(SaveAs)),
            Self::Changed(false) => (&[SaveAs, Again], Some(SaveAs)),
            Self::Restore => (&[Save], Some(Save)),
        }
    }
}

impl Trouble {
    fn new(request: &Request, reason: String, present: &Path, unloaded: bool) -> Self {
        let (verb, path, recovery) = match request {
            Request::Open(path) => ("open", path.as_path(), Recovery::None),
            Request::Put(put) if put.ware == Ware::Project => {
                ("save", put.path.as_path(), Recovery::Copy)
            }
            Request::Put(put) => ("save", put.path.as_path(), Recovery::None),
            _ if unloaded => ("save", present, Recovery::Copy),
            _ => ("save", present, Recovery::Retry),
        };
        Self {
            title: format!("Could not {verb} {}", names::known(path)),
            reason,
            recovery,
        }
    }
    pub fn ways(&self) -> &'static [Rescue] {
        self.recovery.options().0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    Nothing,
    Browse,
    Make(u64),
    Choose(Errand),
    Send(Request),
    Written,
    Failed(Trouble),
    AskCode,
    Shell(Command),
    Exit(Exit),
    Close,
}

#[derive(Default)]
pub struct Flow {
    pub step: Step,
    closing: Option<Code>,
    errand: Option<Errand>,
    pub exports: Vec<Arc<PathBuf>>,
    pub homeless: bool,
    orders: u64,
}

impl Flow {
    pub fn busy(&self) -> bool {
        matches!(self.step, Step::Making(_) | Step::Running(_))
    }

    pub fn making(&self) -> bool {
        matches!(self.step, Step::Making(_))
    }

    pub fn opening(&self) -> bool {
        matches!(self.step, Step::Running(Request::Open(_)))
    }

    pub fn putting(&self) -> bool {
        matches!(self.step, Step::Running(Request::Put(_)))
    }

    pub fn running(&self) -> Option<&Request> {
        match &self.step {
            Step::Running(Request::Open(_)) => None,
            Step::Running(request) | Step::Asking(Question::Hurry { request, .. }, _) => {
                Some(request)
            }
            _ => None,
        }
    }

    pub fn errand(&self) -> Option<Errand> {
        self.errand
    }

    pub fn browsing(&self) -> bool {
        let opens = self.homeless && self.errand.is_none() && self.opening();
        opens || matches!(self.step, Step::Browsing | Step::Making(_))
    }

    pub fn opened(&self) -> Option<&Path> {
        match &self.step {
            Step::Running(Request::Open(path)) => Some(path),
            _ => None,
        }
    }

    fn home(&self) -> Step {
        if self.errand.is_some() {
            Step::Choosing
        } else if self.homeless {
            Step::Browsing
        } else {
            Step::Rest
        }
    }

    pub fn leaving(&self) -> bool {
        matches!(self.step, Step::Running(_)) && self.closing.is_some()
    }

    pub fn open(&self) -> bool {
        matches!(self.step, Step::Asking(..))
    }

    pub fn begin(&mut self, command: Command) -> Next {
        let shell = match command {
            Command::New | Command::Open => !self.homeless,
            Command::Save | Command::SaveAs | Command::Export => false,
            Command::Close | Command::StartPage | Command::NextTab | Command::Again => true,
        };
        if shell {
            return Next::Shell(command);
        }
        if self.making() && command == Command::Open || self.homeless && self.opening() {
            self.step = self.home();
        }
        let saves = matches!(command, Command::Save | Command::SaveAs | Command::Export);
        if self.busy() || self.homeless && saves {
            return Next::Nothing;
        }
        match (&self.step, command) {
            (Step::Browsing, Command::New) => return self.start(command),
            (Step::Browsing, Command::Open) => return Next::Choose(Errand::Open),
            _ => {}
        }
        self.cancel();
        if self.busy() {
            return Next::Nothing;
        }
        self.errand = None;
        self.start(command)
    }

    pub fn choose(&mut self, errand: Errand, take: Option<(String, Pos)>) -> bool {
        if !matches!(self.step, Step::Rest | Step::Browsing) {
            return false;
        }
        self.errand = Some(errand);
        self.step = match take {
            Some((id, at)) => Step::Recording(id, at),
            None => Step::Choosing,
        };
        true
    }

    pub fn made(&mut self, order: u64, made: Result<PathBuf, String>) -> Next {
        if self.step != Step::Making(order) {
            return Next::Nothing;
        }
        match made {
            Ok(path) => self.send(Request::Open(path)),
            Err(reason) => {
                self.step = self.home();
                Next::Failed(Trouble {
                    title: "Could not make a new project".into(),
                    reason,
                    recovery: Recovery::New,
                })
            }
        }
    }

    pub fn open_at_once(&mut self, path: PathBuf) -> Next {
        self.send(Request::Open(path))
    }

    fn start(&mut self, command: Command) -> Next {
        match command {
            Command::Save => self.send(Request::Save),
            Command::New => {
                self.orders += 1;
                self.step = Step::Making(self.orders);
                Next::Make(self.orders)
            }
            Command::Open => {
                self.step = Step::Browsing;
                Next::Browse
            }
            Command::SaveAs => Next::Choose(Errand::Save),
            Command::Export => Next::Choose(Errand::Show),
            command => Next::Shell(command),
        }
    }

    fn send(&mut self, request: Request) -> Next {
        self.step = Step::Running(request.clone());
        Next::Send(request)
    }

    pub fn cancel(&mut self) -> Next {
        let next = match &self.step {
            Step::Running(Request::Open(_)) => Next::Send(Request::Stop),
            Step::Running(Request::Put(put)) => {
                put.leash.let_go();
                Next::Nothing
            }
            Step::Asking(Question::Hurry { request, .. }, _) => {
                self.step = Step::Running(request.clone());
                self.closing = None;
                return Next::Nothing;
            }
            Step::Running(_) => {
                self.closing = None;
                return Next::Nothing;
            }
            Step::Choosing | Step::Recording(..) => {
                self.errand = None;
                Next::Nothing
            }
            _ => Next::Nothing,
        };
        self.step = self.home();
        self.closing = None;
        next
    }

    pub fn picked(&mut self, path: PathBuf) -> Next {
        match self.step {
            Step::Choosing if self.errand == Some(Errand::Open) => self.send(Request::Open(path)),
            Step::Browsing | Step::Making(_) => self.send(Request::Open(path)),
            Step::Running(Request::Open(_)) if self.homeless => self.send(Request::Open(path)),
            _ => Next::Nothing,
        }
    }

    pub fn put(&mut self, put: Put) -> Next {
        match self.step {
            Step::Choosing if self.errand.is_some_and(Errand::saves) => {
                self.send(Request::Put(put))
            }
            _ => Next::Nothing,
        }
    }

    fn ask(&mut self, question: Question) -> Next {
        self.step = Step::Asking(question, Way::Cancel);
        Next::Nothing
    }

    pub fn closing(&mut self, risk: Risk, exit: Exit) -> Next {
        let Exit { given, failed } = exit;
        let code = !risk.code.is_empty() && risk.code != given;
        let safe = !risk.unsaved && risk.blocked.is_none();
        self.exports = risk.exports;
        if risk.renames && self.running().is_none() {
            self.step = Step::Running(Request::Rename);
        }
        match &self.step {
            Step::Running(request) if !self.opening() => {
                if self.closing.is_some() {
                    let request = request.clone();
                    return self.ask(Question::Hurry { request, code });
                }
                self.closing = Some(given);
                return Next::Nothing;
            }
            Step::Asking(Question::Hurry { .. }, _) => return Next::Nothing,
            _ => {
                self.errand = None;
                self.step = Step::Rest;
                self.closing = None;
            }
        }
        let lost = match failed {
            failed @ Some((Request::Put(_), _)) if safe => {
                return self.stay(Exit { given, failed });
            }
            Some((Request::Put(_), trouble)) => {
                let reason = format!("{}. {}", trouble.title, trouble.reason);
                Some((reason, Rescue::SaveAs))
            }
            Some((_, trouble)) if !safe => Some((trouble.reason, Rescue::SaveAs)),
            _ => risk.blocked,
        };
        if lost.is_none() && risk.unsaved {
            self.closing = Some(given);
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
        } else if !self.exports.is_empty() {
            self.ask(Question::Close {
                lost: None,
                refused: None,
                code: false,
                given,
            })
        } else {
            Next::Close
        }
    }

    pub fn again(&mut self, code: bool) -> Next {
        if self.busy() {
            return Next::Nothing;
        }
        self.errand = None;
        self.closing = None;
        self.ask(Question::Again { code })
    }

    pub fn finished(&mut self, file: &Arc<PathBuf>) {
        self.exports.retain(|job| !Arc::ptr_eq(job, file));
        if self.exports.is_empty()
            && let Step::Asking(question, _) = &self.step
            && question.is_empty()
        {
            self.cancel();
        }
    }

    pub fn stay(&self, exit: Exit) -> Next {
        exit.failed
            .map_or(Next::Nothing, |(_, trouble)| Next::Failed(trouble))
    }

    pub fn answered(&mut self, answer: Result<(), Failure>, present: &Path) -> Next {
        let request = match std::mem::take(&mut self.step) {
            Step::Running(request) | Step::Asking(Question::Hurry { request, .. }, _) => request,
            step => {
                self.step = step;
                return Next::Nothing;
            }
        };
        let closing = self.closing.is_some();
        let unloaded = matches!(answer, Err(Failure::Unloaded));
        let reason = match (answer, &request) {
            (Ok(()), Request::Open(_)) => {
                self.errand = self.errand.filter(|_| self.homeless);
                self.step = self.home();
                return Next::Nothing;
            }
            (Ok(()), _) => {
                let quiet = match &request {
                    Request::Put(put) => put.ware != Ware::Project,
                    request => *request == Request::Rename,
                };
                self.errand = None;
                return match self.closing.take() {
                    Some(given) => Next::Exit(Exit {
                        given,
                        failed: None,
                    }),
                    None if quiet => Next::Nothing,
                    None => Next::Written,
                };
            }
            (Err(_), Request::Rename) => {
                self.closing = None;
                self.step = self.home();
                return Next::Nothing;
            }
            (Err(Failure::Exists(..)), Request::Save) if closing => FOREIGN.into(),
            (Err(Failure::Exists(agreed)), _) => {
                let put = match request {
                    Request::Put(put) => put,
                    _ => Put::new(Ware::Project, present.to_owned()),
                };
                let again = !put.agreed.is_empty();
                let put = Put { agreed, ..put };
                return self.ask(Question::Replace { put, again });
            }
            (Err(Failure::Unloaded), _) => UNLOADED.into(),
            (Err(Failure::Other(reason)), _) => reason,
        };
        let trouble = Trouble::new(&request, reason, present, unloaded);
        if let Some(given) = self.closing.take() {
            let failed = Some((request, trouble));
            return Next::Exit(Exit { given, failed });
        }
        self.step = self.home();
        Next::Failed(trouble)
    }

    pub fn decide(&mut self, way: Way) -> Next {
        let Step::Asking(question, _) = std::mem::take(&mut self.step) else {
            return Next::Nothing;
        };
        match (way, question) {
            (Way::Cancel, question) => {
                self.ask(question);
                self.cancel()
            }
            (Way::Agree, Question::Replace { put, .. }) => self.send(Request::Put(put)),
            (Way::Agree, question) => {
                if let Question::Hurry {
                    request: Request::Put(put),
                    ..
                } = question
                {
                    put.leash.let_go();
                }
                Next::Close
            }
            (Way::Keep(rescue), question) => {
                let Question::Close { given, .. } = question else {
                    return self.cancel();
                };
                self.closing = Some(given);
                self.start(rescue.command())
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

    fn home() -> Flow {
        Flow {
            homeless: true,
            ..Flow::default()
        }
    }

    fn open(path: &str) -> Next {
        Next::Send(Request::Open(path.into()))
    }

    fn there(path: &str) -> crate::editor::files::There {
        vec![(
            path.into(),
            gemma_shared::Stamp::of(Path::new(".")).unwrap(),
        )]
    }

    fn project(path: &str, agreed: bool) -> Put {
        let mut put = Put::new(Ware::Project, path.into());
        if agreed {
            put.agreed = there(path);
        }
        put
    }

    fn replace(path: &str) -> Question {
        Question::Replace {
            put: project(path, true),
            again: false,
        }
    }

    fn save_as(path: &str, replace: bool) -> Next {
        Next::Send(Request::Put(project(path, replace)))
    }

    fn answer(flow: &mut Flow, answer: Result<(), Failure>) -> Next {
        flow.answered(answer, Path::new(SONG))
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
            "ctrl-shift-w",
        ] {
            assert_eq!(pressed(other), None, "{other}");
        }
    }

    #[test]
    fn one_command_runs_at_a_time_and_a_cancelled_browser_asks_for_nothing() {
        let mut flow = Flow::default();
        flow.choose(Errand::File, None);
        assert_eq!(flow.begin(Command::SaveAs), Next::Choose(Errand::Save));
        assert!(flow.choose(Errand::Save, None));
        assert_eq!(flow.step, Step::Choosing);
        assert_eq!(flow.cancel(), Next::Nothing);
        assert_eq!(flow.errand(), None);
        assert_eq!(flow.step, Step::Rest);

        assert_eq!(flow.begin(Command::Save), Next::Send(Request::Save));
        assert_eq!(flow.begin(Command::SaveAs), Next::Nothing);
        assert!(!flow.choose(Errand::Package, None));
        assert_eq!(flow.cancel(), Next::Nothing);
        assert_eq!(flow.step, Step::Running(Request::Save));
        assert_eq!(answer(&mut flow, Ok(())), Next::Written);
        assert_eq!(flow.step, Step::Rest);
    }

    #[test]
    fn opening_can_be_stopped_and_its_late_answer_changes_nothing() {
        let mut flow = Flow::default();
        assert_eq!(flow.open_at_once("/w/a.json".into()), open("/w/a.json"));
        assert!(flow.opening());
        assert_eq!(flow.cancel(), Next::Send(Request::Stop));
        assert_eq!(flow.step, Step::Rest);
        assert_eq!(answer(&mut flow, failed("too late")), Next::Nothing);
        assert_eq!(flow.step, Step::Rest);
    }

    #[test]
    fn home_hands_every_project_over_and_stays_as_it_is() {
        let mut flow = home();
        assert_eq!(flow.begin(Command::Open), Next::Browse);
        assert_eq!(flow.picked("/w/a.json".into()), open("/w/a.json"));
        assert!(flow.opening());
        assert_eq!(answer(&mut flow, Ok(())), Next::Nothing);
        assert_eq!(flow.step, Step::Browsing);
        assert_eq!(flow.begin(Command::Open), Next::Choose(Errand::Open));
        assert!(flow.choose(Errand::Open, None));
        assert_eq!(flow.picked("/w/a.json".into()), open("/w/a.json"));
        assert!(flow.opening());
        assert_eq!(answer(&mut flow, Ok(())), Next::Nothing);
        assert_eq!(flow.step, Step::Choosing);
        assert_eq!(flow.cancel(), Next::Nothing);
        assert_eq!(flow.step, Step::Browsing);
    }

    #[test]
    fn a_new_project_opens_as_soon_as_it_is_made() {
        let new = || PathBuf::from("/w/Untitled/workspace.json");
        let mut flow = home();
        flow.begin(Command::Open);
        assert_eq!(flow.begin(Command::New), Next::Make(1));
        assert_eq!(flow.begin(Command::New), Next::Nothing);
        assert_eq!(flow.made(1, Ok(new())), open("/w/Untitled/workspace.json"));
        assert_eq!(answer(&mut flow, Ok(())), Next::Nothing);
        assert_eq!(flow.step, Step::Browsing);

        flow.begin(Command::New);
        let Next::Failed(trouble) = flow.made(2, Err("Disk full".into())) else {
            panic!("{:?}", flow.step)
        };
        assert_eq!(flow.step, Step::Browsing);
        assert_eq!(trouble.ways(), [Rescue::New]);
        flow.begin(Command::New);
        assert_eq!(flow.picked("/w/a.json".into()), open("/w/a.json"));
        assert_eq!(flow.made(3, Ok(new())), Next::Nothing);
    }

    #[test]
    fn a_new_project_that_was_given_up_does_not_answer_for_the_next() {
        let new = || PathBuf::from("/w/Untitled/workspace.json");
        let mut flow = home();
        flow.begin(Command::New);
        flow.cancel();
        assert_eq!(flow.begin(Command::New), Next::Make(2));
        assert_eq!(flow.made(1, Err("Disk full".into())), Next::Nothing);
        assert_eq!(flow.made(1, Ok(new())), Next::Nothing);
        assert_eq!(flow.made(2, Ok(new())), open("/w/Untitled/workspace.json"));
    }

    #[test]
    fn a_project_leaves_other_projects_and_the_start_page_to_the_tabs() {
        let mut flow = Flow::default();
        for command in [Command::New, Command::Open, Command::Close] {
            assert_eq!(flow.begin(command), Next::Shell(command));
            assert_eq!(flow.step, Step::Rest);
        }
        assert_eq!(home().begin(Command::Save), Next::Nothing);
    }

    #[test]
    fn a_name_gets_the_ending_that_it_does_not_have() {
        for (errand, name, whole) in [
            (Errand::Save, "v1.2 beat", "v1.2 beat.json"),
            (Errand::Save, "LOUD.JSON", "LOUD.JSON"),
            (Errand::Film, "beat.json", "beat.json.mp4"),
            (Errand::Target, "beat", "beat"),
        ] {
            assert_eq!(errand.finish(name.into()), Path::new(whole));
        }
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path();
        for errand in [Errand::Show, Errand::Film, Errand::Picture] {
            let name = errand.finish("Demo.v2".into());
            std::fs::write(place.join(&name), "").unwrap();
            let next = errand.finish("Demo.v2 2".into());
            assert_eq!(Path::new(&errand.free(place, "Demo.v2")), next);
        }
    }

    fn film(seconds: f64) -> Ware {
        use std::sync::{Arc, LazyLock};
        Ware::Film(
            Arc::new(crate::editor::shoot::Shot {
                root: "/w".into(),
                from: gemma::Endpoint {
                    node: "a".into(),
                    port: "image".into(),
                },
                work: Arc::new(LazyLock::new(Box::new(|| Err(String::new())))),
            }),
            seconds,
            gemma::Exposure::default(),
        )
    }

    #[test]
    fn closing_during_a_collision_check_keeps_the_film_and_its_length() {
        let mut flow = Flow::default();
        flow.choose(Errand::Film, None);
        let path = "/w/film.mp4";
        let mut put = Put::new(film(19.), path.into());
        flow.put(put.clone());
        assert_eq!(
            flow.closing(Risk::default(), Exit::default()),
            Next::Nothing
        );
        put.agreed = there(path);
        answer(&mut flow, Err(Failure::Exists(put.agreed.clone())));
        assert_eq!(
            flow.decide(Way::Agree),
            Next::Send(Request::Put(put.clone()))
        );
        flow.cancel();
        assert!(put.leash.held().is_err());
    }

    #[test]
    fn nothing_is_replaced_before_someone_agrees() {
        let exists = || Err(Failure::Exists(there("/w/beat.json")));
        let mut flow = Flow::default();
        assert!(flow.choose(Errand::Save, None));
        let sent = flow.put(project("/w/beat.json", false));
        assert_eq!(sent, save_as("/w/beat.json", false));
        assert_eq!(answer(&mut flow, exists()), Next::Nothing);
        let asked = Step::Asking(replace("/w/beat.json"), Way::Cancel);
        assert_eq!(flow.step, asked);
        assert_eq!(flow.decide(Way::Cancel), Next::Nothing);
        assert_eq!(flow.step, Step::Choosing);
        flow.cancel();
        assert_eq!(flow.step, Step::Rest);

        flow.begin(Command::Save);
        assert_eq!(
            flow.answered(exists(), Path::new("/w/beat.json")),
            Next::Nothing
        );
        assert_eq!(flow.step, asked);
        assert_eq!(flow.decide(Way::Agree), save_as("/w/beat.json", true));
        assert_eq!(answer(&mut flow, Ok(())), Next::Written);

        let plan = film(14.);
        let film = |replace: bool| {
            let put = Put {
                ware: plan.clone(),
                ..project("/w/beat.mp4", replace)
            };
            Next::Send(Request::Put(put))
        };
        flow.choose(Errand::Film, None);
        assert_eq!(
            flow.put(Put::new(plan.clone(), "/w/beat.mp4".into())),
            film(false)
        );
        for anew in [false, true] {
            let exists = Err(Failure::Exists(there("/w/beat.mp4")));
            assert_eq!(answer(&mut flow, exists), Next::Nothing);
            let asks = |step: &Step| match step {
                Step::Asking(Question::Replace { again, .. }, _) => Some(*again),
                _ => None,
            };
            assert_eq!(asks(&flow.step), Some(anew));
            assert_eq!(flow.decide(Way::Agree), film(true));
        }
        assert_eq!(answer(&mut flow, Ok(())), Next::Nothing);
        assert_eq!((&flow.step, flow.errand()), (&Step::Rest, None));
    }

    #[derive(Default)]
    struct Desk {
        flow: Flow,
        risk: Risk,
        disk: Option<Failure>,
        slow: bool,
        trouble: Option<Trouble>,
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
                Next::Close => self.closed = true,
                Next::Failed(trouble) => self.trouble = Some(trouble),
                Next::AskCode => {
                    assert_eq!(self.flow.step, Step::Rest, "a slip hides the question");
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
                | Next::Make(_)
                | Next::Shell(_)
                | Next::Send(_)
                | Next::Written => {}
                Next::Choose(errand) => assert!(self.flow.choose(errand, None)),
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
            let next = self.flow.closing(self.risk.clone(), exit);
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
            let next = self.flow.answered(answer, Path::new(SONG));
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
            self.decide(Way::Keep(Rescue::SaveAs));
            assert_eq!(self.flow.step, Step::Choosing);
            let next = self.flow.put(project(COPY, false));
            self.follow(next);
        }

        fn stays(&self) -> bool {
            !self.closed && !self.asks_code && self.flow.step == Step::Rest
        }
    }

    #[test]
    fn an_answer_counts_only_while_the_project_is_as_it_was() {
        let given = Stakes {
            work: Some(3),
            code: vec![(1.into(), 2)],
            running: Some(Request::Save),
            ..Stakes::default()
        };
        let still = |change: fn(&mut Stakes)| {
            let mut now = given.clone();
            change(&mut now);
            now.covered(&given)
        };
        assert!(still(|_| {}));
        assert!(still(|now| *now = Stakes::default()));
        assert!(still(|now| now.work = None));
        for change in [
            |now: &mut Stakes| now.work = Some(4),
            |now: &mut Stakes| now.code[0].1 = 3,
            |now: &mut Stakes| now.entry = true,
            |now: &mut Stakes| now.running = Some(Request::Rename),
            |now: &mut Stakes| now.exports.push(Arc::new("beat.mp4".into())),
            |now: &mut Stakes| now.refused = Some("Timed out".into()),
        ] {
            assert!(!still(change));
        }
        assert!(!given.covered(&Stakes::default()));
    }

    #[test]
    fn a_window_with_nothing_to_lose_closes_at_once() {
        let mut desk = Desk::new(0, false, full());
        desk.press_close();
        assert_eq!((desk.closed, desk.asked, desk.saves), (true, 0, 0));
    }

    #[test]
    fn a_film_in_the_making_keeps_the_window_until_someone_decides_or_it_is_done() {
        let rolling = || {
            let mut desk = Desk::new(0, true, None);
            desk.risk.exports = ["beat.mp4", "show"].map(|s| Arc::new(s.into())).to_vec();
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
        desk.flow.finished(&desk.risk.exports.pop().unwrap());
        assert!(desk.flow.open());
        assert_eq!(desk.flow.exports, desk.risk.exports);
        desk.flow.finished(&desk.risk.exports.pop().unwrap());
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
        let next = desk.flow.answered(Ok(()), Path::new(SONG));
        desk.follow(next);
        assert_eq!((desk.closed, desk.saves), (false, 2));
        desk.answer(Ok(()));
        assert_eq!((desk.closed, desk.asked), (true, 0));
    }

    #[test]
    fn changes_that_cannot_be_saved_keep_the_window_until_someone_decides() {
        for (disk, reason) in [
            (full(), "Disk full"),
            (Some(Failure::Exists(there(SONG))), FOREIGN),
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
        desk.risk.blocked = Some(("Bad JSON".into(), Rescue::SaveAs));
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
        desk.answer(Err(Failure::Exists(there(COPY))));
        assert_eq!(desk.flow.decide(Way::Agree), save_as(COPY, true));
        desk.answer(Ok(()));
        assert!(desk.asks_code && !desk.closed);

        for in_dialog in [true, false] {
            let mut desk = Desk::new(0, true, full());
            desk.press_close();
            if in_dialog {
                desk.decide(Way::Keep(Rescue::SaveAs));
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
        let next = desk.flow.stay(exit);
        desk.follow(next);
        assert!(desk.stays());
        let trouble = desk.trouble.unwrap();
        assert_eq!(trouble.title, "Could not save copy.json");
        assert_eq!(trouble.reason, "Read-only folder");
        let next = desk.flow.stay(Exit::default());
        assert_eq!(next, Next::Nothing);
    }

    #[test]
    fn a_copy_of_a_safe_workspace_that_fails_says_so_and_asks_nothing() {
        let mut desk = Desk::new(0, false, None);
        assert!(desk.flow.choose(Errand::Save, None));
        desk.flow.put(project(COPY, false));
        desk.press_close();
        desk.answer(failed("Read-only folder"));
        assert!(desk.stays());
        let trouble = desk.trouble.take().unwrap();
        assert_eq!(trouble.title, "Could not save copy.json");
        assert_eq!(trouble.reason, "Read-only folder");
        desk.press_close();
        assert!(desk.closed);
    }

    #[test]
    fn an_unanswered_dialog_cannot_block_close_or_act_afterwards() {
        let mut desk = Desk::new(0, true, full());
        assert!(desk.flow.choose(Errand::Save, None));
        desk.press_close();
        assert_eq!((desk.closed, desk.asked, desk.saves), (false, 1, 1));
        let question = desk.flow.step.clone();
        assert_eq!(desk.flow.put(project(COPY, false)), Next::Nothing);
        assert_eq!(desk.flow.step, question);
        desk.decide(Way::Cancel);
        assert!(desk.stays());
        desk.risk.unsaved = false;
        assert!(desk.flow.choose(Errand::Save, None));
        desk.press_close();
        assert!(desk.closed);
    }

    #[test]
    fn a_cancelled_picker_cannot_redirect_the_next_command() {
        let mut flow = Flow::default();
        assert!(flow.choose(Errand::Save, None));
        flow.cancel();
        assert_eq!(flow.begin(Command::Save), Next::Send(Request::Save));
        assert_eq!(flow.put(project(COPY, false)), Next::Nothing);
        assert_eq!(answer(&mut flow, Ok(())), Next::Written);
    }

    #[test]
    fn a_late_answer_does_not_shut_what_someone_reads() {
        let mut flow = Flow {
            step: Step::Asking(replace(COPY), Way::Agree),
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
            if command == Command::Open {
                flow.open_at_once(path.into());
            } else {
                flow.begin(command);
            }
            if command == Command::SaveAs {
                assert!(flow.choose(Errand::Save, None));
                flow.put(project(path, false));
            }
            let failed = Err(Failure::Other("No such file".into()));
            let Next::Failed(trouble) = answer(&mut flow, failed) else {
                panic!("{:?}", flow.step)
            };
            assert!(!flow.busy());
            assert_eq!(trouble.reason, "No such file");
            (trouble.title, trouble.recovery.options().0)
        };
        assert_eq!(
            trouble(Command::Open, "/w/a.json"),
            ("Could not open a.json".into(), &[][..])
        );
        assert_eq!(
            trouble(Command::SaveAs, "/w/b.json"),
            ("Could not save b.json".into(), &[Rescue::SaveAs][..])
        );
        assert_eq!(
            trouble(Command::Save, ""),
            (
                "Could not save song.json".into(),
                &[Rescue::Save, Rescue::SaveAs][..]
            )
        );
    }

    #[test]
    fn arrows_go_round_the_answers_and_enter_takes_the_marked_one() {
        let mut flow = Flow {
            step: Step::Asking(replace(COPY), Way::Cancel),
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
