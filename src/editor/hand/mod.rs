pub(super) mod chat;
mod grasp;
mod inspect;
mod meant;
mod names;
mod permission;
mod play;
mod project;
mod proof;
mod queue;
mod scene;
mod seek;
mod slots;
mod step;
mod wrist;

pub(super) use grasp::{Grasp, Handle, same, texts};
pub(super) use names::{Side, alike, shown};
pub(super) use play::MenuOf;
use queue::Batch;
pub(super) use step::{Beside, Of, Spot};

use super::{Editor, Pos, projects, tabs::Tabs, view};
use crate::mcp::{Answer, Content, Does, Guest, Stage, Table, Tool};
use gpui::{
    App, Bounds, Context, Entity, EntityId, MouseButton, MouseUpEvent, Pixels, PlatformInput, Task,
    TouchPhase, Window,
};
use names::Names;
use play::{Player, Stop, Term, reading};
use proof::{Proof, Sign};
use queue::{Owner, Queue, Step};
use scene::{Facts, changes};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use step::{Deed, Removed, Sight, coming, menu, moves};
use wrist::Wrist;
pub(super) use wrist::drift;

const COLORS: [u32; 6] = [0xff932e, 0x8a5ff2, 0x12a06b, 0xffb0c6, 0x8bd7f3, 0xffc52e];
const LONGEST: usize = 60;
const STEPS: usize = 40;
const WATCHING: &str = "This tab is only for watching a show.";
const UNANSWERED: &str = "This project comes from another computer and has not started. Ask the user to look at it and press Start in Gemma. Only they can.";
const NO_PROJECT: &str = "On the start page, use a project step to open or start a project.";
const REST: Duration = Duration::from_secs(3);
const GLANCE: Duration = Duration::from_millis(30);
const OPEN: Duration = Duration::from_millis(500);
const LANDS: Duration = Duration::from_millis(1500);
pub(super) struct Pointer {
    pub at: Pos,
    pub on: Option<Spot>,
    pub since: Instant,
    pub says: Option<String>,
    pub holds: Option<MouseButton>,
    pub home: bool,
}

pub(super) struct Seat {
    pub id: usize,
    pub name: String,
    pub color: u32,
    pub pointer: Pointer,
    pub glove: super::glove::GuestGlove,
    pub listens: bool,
    pub away: bool,
    quiet: Option<Task<()>>,
    called: Instant,
    pub state: String,
    pub room: Option<usize>,
    left: Option<PathBuf>,
    request: Option<chat::Id>,
    pub halt: Option<chat::Halt>,
    round: usize,
    pub(super) clipboard: super::clipboard::Clipboard,
    wrist: Wrist,
    rests: Option<Task<()>>,
}

#[derive(Default)]
struct Memory {
    changed: Vec<String>,
    knows: Option<Facts>,
    given: Vec<(String, String)>,
}

impl Seat {
    fn anew(&mut self) -> usize {
        self.rests = None;
        self.round += 1;
        self.round
    }
}

#[derive(Default)]
pub(super) struct Hand {
    pub own: HashMap<usize, chat::Own>,
    pub doors: crate::mcp::Doors,
    pub chats: HashMap<usize, chat::Conversation>,
    pub panel: view::Chat,
    home_refused: bool,
    recording: Option<(usize, chat::Id)>,
    running: HashMap<String, (usize, chat::Id)>,
    pub seats: Vec<Seat>,
    pub holder: Option<usize>,
    pub turn: usize,
    pub queue: Queue,
    pub marks: view::Gap,
    pub nest: view::Gap,
    pub touched: Option<Instant>,
    waiting_frame: std::rc::Rc<std::cell::Cell<Option<Instant>>>,
    pub pressing: bool,
    pub keys: std::collections::HashSet<u32>,
    own_things: bool,
    shown_wait: Option<&'static str>,
    waking: Option<Task<()>>,
    release: Option<MouseUpEvent>,
    reviewed: bool,
    pub sought: Option<usize>,
    under: Option<String>,
    plays: Option<Task<()>>,
    memory: HashMap<Owner, Memory>,
    names: HashMap<EntityId, Names>,
    projects: HashMap<PathBuf, usize>,
}

impl Hand {
    pub fn seat(&self, guest: usize) -> Option<&Seat> {
        self.seats.iter().find(|seat| seat.id == guest)
    }

    pub fn seat_mut(&mut self, guest: usize) -> Option<&mut Seat> {
        self.seats.iter_mut().find(|seat| seat.id == guest)
    }

    pub fn closed(&mut self, desk: EntityId) {
        let changing = self.changing_project().map(str::to_owned);
        self.queue.stop(
            |batch| {
                batch.owner.desk == desk
                    && !batch
                        .steps
                        .iter()
                        .any(|step| Some(&step.id) == changing.as_ref())
            },
            "The project closed.",
        );
        self.memory.retain(|owner, _| owner.desk != desk);
        self.names.remove(&desk);
    }

    pub fn left(&mut self, room: usize, path: &Path) {
        self.panel.left(room, path);
        if let Some(chat) = self.chats.get_mut(&room) {
            self.running.retain(|_, (own, id)| {
                let here = *own == room;
                if here {
                    chat.finish(*id);
                }
                !here
            });
        }
        let own = self
            .changing_project()
            .and_then(|step| self.queue.seat(step));
        let own = own.map(|(batch, _)| self.queue.batches[batch].owner.guest);
        self.left_own(room, own);
        for seat in &mut self.seats {
            if seat.room == Some(room) {
                seat.room = None;
                seat.left = (own != Some(seat.id)).then(|| path.to_owned());
            }
        }
        self.chats.remove(&room);
    }

    pub fn names(&self, desk: EntityId) -> &Names {
        self.names.get(&desk).expect("names of the open project")
    }

    fn next(&self, desk: EntityId) -> Option<usize> {
        self.queue
            .batches
            .iter()
            .find(|batch| batch.owner.desk == desk)
            .filter(|batch| batch.steps.first().is_some_and(|s| s.question.is_none()))
            .map(|batch| batch.owner.guest)
    }

    fn owns(&self, guest: usize) -> bool {
        self.holder == Some(guest) && self.reviewed
    }

    pub fn acts(&self) -> bool {
        self.pressing || !self.keys.is_empty() || !self.delay().is_zero()
    }

    pub fn delay(&self) -> Duration {
        self.touched
            .map_or(Duration::ZERO, |at| REST.saturating_sub(at.elapsed()))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Order {
    task: String,
    #[serde(rename = "request")]
    _request: Option<String>,
    steps: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    id: String,
    step: Value,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Edits {
    drop: Vec<String>,
    change: Vec<Change>,
    add: Vec<Value>,
    after: Option<String>,
    order: Vec<String>,
}

fn limited(mut text: String, bytes: usize) -> String {
    if text.len() > bytes {
        let suffix = "… (more omitted)";
        text.truncate(text.floor_char_boundary(bytes - suffix.len()));
        text.push_str(suffix);
    }
    text
}

fn said(text: impl Into<String>) -> Answer {
    Ok(vec![Content::Text(text.into())])
}

fn text(with: &Value, key: &str) -> Option<String> {
    with[key].as_str().map(str::to_owned)
}

fn tools() -> Vec<Tool> {
    let object = |fields: Value, required: &[&str]| {
        json!({
            "type": "object",
            "properties": fields,
            "required": required,
            "additionalProperties": false
        })
    };
    let step = step::schema();
    let ids =
        |told: &str| json!({"type": "array", "items": {"type": "string"}, "description": told});
    let tool = |name, description, schema| Tool {
        name,
        description,
        schema,
        does: match name {
            "point" | "say" => Does::Shows,
            "queue" => Does::Changes,
            _ => Does::Reads,
        },
    };
    vec![
        tool(
            "look",
            "See the start page or canvas, the file window, open tabs, who is working and your queue. On the canvas, see cards, settings, slots, sockets and cables. Give `at` for details and menu choices. A card includes state, console, errors, timing and up to 32 socket values. Card.Socket zooms in on a value, with counts, range and the first six items. Use Card.Source, Card.Node code or a text field to read its whole page. Works out of sight and while the user works.",
            object(
                json!({"at": {"type": "string", "description": "A card like \"Counter\", a slot like \"Map.Step\", a socket like \"Counter.Trigger\", a cable like \"Button.Pressed -> Counter.Trigger\", \"canvas\", \"library\", \"project\" or \"Gemma\". Use card:Library for a card with that name."}}),
                &[],
            ),
        ),
        tool(
            "find",
            "Search the library by purpose or name. Try the individual steps of an effect and connect the results. See arguments, slots, inputs and outputs.",
            object(
                json!({"what": {"type": "string", "description": "Words, e.g. \"count\" or \"glow\"."}}),
                &["what"],
            ),
        ),
        tool(
            "point",
            "Point at a card or a part of one that is in sight and say one sentence beside your pointer. Moves and opens nothing.",
            object(
                json!({
                    "at": {"type": "string", "description": "E.g. \"Counter.Total\"."},
                    "say": {"type": "string", "description": "One short sentence for the user."}
                }),
                &["at"],
            ),
        ),
        Tool {
            does: Does::Queues,
            ..tool(
                "do",
                "Send a single `project` step to create, open, close, rename, save as, duplicate or trash a project, or visit the start page. Use `go` to reach a card inside or outside a group. Use `view` to fit cards or the entire canvas in the window. Place, drop, connect, set, press, drag, point or choose menu items. Gemma checks your steps, plays them in order and reports what changed. Steps start automatically and pause while the user works. A message can return early while steps continue. Use `queue` to revise them and `wait` for the result. Stay connected until the batch ends. You have your own clipboard.",
                object(
                    json!({
                        "task": {"type": "string", "description": "Short description of the work for the chat, e.g. \"Count the button presses\"."},
                        "request": {"type": "string", "description": "A name of your own for this batch. The same name with the same steps again gives the same batch, not a second one."},
                        "steps": {"type": "array", "minItems": 1, "maxItems": STEPS, "items": step}
                    }),
                    &["task", "steps"],
                ),
            )
        },
        tool(
            "queue",
            "Your queue, with a mark at every step that no longer fits or that was meant for something else than is there now. Without anything else it only shows it. Every step has an id like q3.2.",
            object(
                json!({
                    "drop": ids("Ids of steps to take out."),
                    "change": {"type": "array", "description": "Steps to replace.", "items": object(json!({"id": {"type": "string"}, "step": step}), &["id", "step"])},
                    "add": {"type": "array", "description": "New steps.", "items": step},
                    "after": {"type": "string", "description": "The id of the step the new ones follow. Left out, they go to the end."},
                    "order": ids("All ids of one batch in their new order.")
                }),
                &[],
            ),
        ),
        tool(
            "say",
            "Answer in the project chat. Use **bold**, lists, backticks, web links, or [[Card]] to refer to a card. For a question offer two to four short choices. Send state alone for a temporary activity label.",
            object(
                json!({
                    "text":{"type":"string"},
                    "choices":{"type":"array","items":{"type":"string"},"minItems":2,"maxItems":4},
                    "state":{"type":"string","maxLength":60}
                }),
                &[],
            ),
        ),
    ]
}

impl Tabs {
    fn title_of(&self, room: usize) -> Option<String> {
        let tab = self.open.iter().find(|tab| tab.id == room);
        tab.map(|tab| projects::title(&tab.path))
    }

    fn elsewhere(&self, guest: usize) -> Option<String> {
        let room = self.hand.seat(guest)?.room?;
        if room == self.here() {
            return None;
        }
        let title = self.title_of(room);
        let title = title.unwrap_or_else(|| "The start page".into());
        Some(format!(
            "You are working in “{title}”, which is not in front now. Wait for the user to return to it. Only if they asked you to work in the project in front, open that one with a `project` step."
        ))
    }

    fn homeless(&self, guest: usize, order: &Order) -> Option<String> {
        let left = self.hand.seat(guest)?.left.as_ref()?;
        let room = self.here();
        let mut tabs = self.open.iter();
        let back = tabs.any(|tab| tab.id == room && tab.path == *left);
        let reaches = matches!(&order.steps[..], [step] if step["do"] == "project");
        (!back && !reaches).then(|| {
            format!(
                "The project “{}” you were working in was closed. Wait for the user, or open a project with a `project` step.",
                projects::title(left)
            )
        })
    }

    fn rejoins(&self, steps: &[Value], cx: &App) -> bool {
        let [step] = steps else { return false };
        if step["do"] != "project" || step["action"] != "open" {
            return false;
        }
        let found = self.project_step(project::Action::Open, step["name"].as_str(), None, cx);
        let room = self.here();
        match found {
            Ok(project::Project::Chosen(target, _)) => target.tab == Some(room),
            Ok(project::Project::File(path)) => {
                let mut tabs = self.open.iter();
                tabs.any(|tab| tab.id == room && tab.path == path)
            }
            _ => false,
        }
    }

    pub(super) fn show_controls(&self, cx: &mut Context<Self>) {
        let listening = self.hand.seats.iter().any(|seat| self.present(seat));
        if self.front.read(cx).aimed.listening != listening {
            self.front.update(cx, |editor, cx| {
                editor.aimed.listening = listening;
                editor.redraw(cx);
                cx.notify();
            });
        }
    }

    pub(super) fn owner(&self, guest: usize) -> Owner {
        Owner {
            desk: self.front.entity_id(),
            guest,
        }
    }

    fn desk(&self, cx: &App) -> Result<EntityId, String> {
        let front = self.front.read(cx);
        if front.visit.is_some() {
            return Err(WATCHING.into());
        }
        if front.worker.waiting() {
            return Err(UNANSWERED.into());
        }
        match front.opening() {
            true => Err("The project is opening. Look again in a moment.".into()),
            false => Ok(self.front.entity_id()),
        }
    }

    pub(in crate::editor) fn know(&mut self, cx: &App) -> Result<EntityId, String> {
        let desk = self.desk(cx)?;
        self.name_cards(cx);
        Ok(desk)
    }

    fn name_cards(&mut self, cx: &App) {
        let bases = self.front.read(cx).bases();
        let names = self.hand.names.entry(self.front.entity_id());
        names.or_default().renew(bases);
    }

    fn desk_for(&mut self, leaves: bool, cx: &App) -> Result<EntityId, String> {
        match self.know(cx) {
            Err(_) if leaves && self.front.read(cx).worker.waiting() => {
                self.name_cards(cx);
                Ok(self.front.entity_id())
            }
            desk => desk,
        }
    }

    fn editor_of(&self, desk: EntityId) -> Option<Entity<Editor>> {
        let front = Some(&self.front).filter(|front| front.entity_id() == desk);
        let found = front.or_else(|| self.open.iter().find_map(|tab| tab.desk(desk)));
        found.cloned()
    }

    fn sight<'a>(&'a self, owner: Owner, before: &'a [&'a Deed], cx: &'a App) -> Sight<'a> {
        Sight {
            editor: self.front.read(cx),
            names: self.hand.names(owner.desk),
            newer: self.offer.read(cx).newer(),
            copied: self
                .hand
                .seat(owner.guest)
                .is_some_and(|seat| seat.clipboard.borrow().is_some())
                || before.iter().copied().any(Deed::copies),
            given: self
                .hand
                .memory
                .get(&owner)
                .map_or(&[], |known| &known.given),
            before,
            coming: before.iter().copied().filter_map(coming).collect(),
            first: before.is_empty(),
            moves: before.iter().copied().any(moves),
            cx,
        }
    }

    pub(super) fn arrived(
        &mut self,
        guest: usize,
        editor: &Entity<Editor>,
        id: &str,
        name: &str,
        cx: &App,
    ) -> String {
        let names = self.hand.names.entry(editor.entity_id()).or_default();
        if let Some(base) = editor.read(cx).worker.thing(id) {
            names.give(id, name, &base);
        }
        let closely = names
            .of(id)
            .map(|name| editor.read(cx).closely(id, name, names, cx));
        let owner = Owner {
            desk: editor.entity_id(),
            guest,
        };
        if let Some(alias) = self.hand.queue.alias(owner, name) {
            self.hand
                .memory
                .entry(owner)
                .or_default()
                .given
                .push((alias, id.to_owned()));
        }
        self.hand.queue.arrive(owner, name, id);
        closely.unwrap_or_default().trim_end().to_owned()
    }

    pub(super) fn facts(&mut self, editor: &Entity<Editor>, cx: &App) -> Facts {
        let names = self.hand.names.entry(editor.entity_id()).or_default();
        names.renew(editor.read(cx).bases());
        editor.read(cx).facts(names, cx)
    }

    pub(super) fn facts_now(&mut self, cx: &App) -> Result<Facts, String> {
        self.know(cx)?;
        Ok(self.facts(&self.front.clone(), cx))
    }

    fn learnt(&mut self, owner: Owner, cx: &App) -> Vec<String> {
        let now = self.front.read(cx).facts(self.hand.names(owner.desk), cx);
        let memory = self.hand.memory.entry(owner).or_default();
        let changed = memory.knows.as_ref().map(|before| changes(before, &now));
        memory.knows = Some(now);
        changed.unwrap_or_default()
    }

    pub(crate) fn listen(&self) -> futures::channel::oneshot::Receiver<()> {
        self.hand.queue.listen()
    }

    fn activity(&self, guest: usize, cx: &App) -> String {
        if let Some(why) = self.waiting_for_permission(guest) {
            return why;
        }
        match self.hand.holder {
            Some(id) if id == guest => "Working.".into(),
            Some(_) => "Another AI is working.".into(),
            None => {
                if let Some(open) = self.occupied(cx) {
                    format!("On the user’s screen {open}. Your steps start once it is gone.")
                } else if self.hand.acts() {
                    "Waiting for the user’s hands to rest.".into()
                } else {
                    "Ready.".into()
                }
            }
        }
    }

    fn look(
        &mut self,
        guest: usize,
        at: Option<&str>,
        window: &Window,
        cx: &App,
    ) -> Result<Task<Answer>, String> {
        let ready = |text: String| Ok(Task::ready(said(limited(text, 32768))));
        let who = self.activity(guest, cx);
        let queued = self.hand.queue.size(guest);
        let tabs = self.tab_list(cx);
        let open = self
            .open_things(cx)
            .map_or(String::new(), |open| format!("\nOpen: {open}"));
        if self.at_home() {
            if self.front.read(cx).file_bar.read(cx).filing() {
                return ready(format!(
                    "{tabs} {who} {queued}{open}\nUse `project` with action `open` and the absolute path as `name`."
                ));
            }
            return ready(format!(
                "{}\n{tabs} {who} {queued}{open}\n{}",
                self.start_page(cx),
                project::GUIDE
            ));
        }
        let desk = match self.know(cx) {
            Ok(desk) => desk,
            Err(why) => return ready(format!("{why} {who} {queued}\n{tabs}")),
        };
        self.learnt(Owner { desk, guest }, cx);
        let editor = self.front.read(cx);
        let names = self.hand.names(desk);
        let sight = self.sight(Owner { desk, guest }, &[], cx);
        if let Some(at) = at {
            let field = sight.spot(at, &[Side::Setting]);
            if let Ok(spot) = &field
                && let Some(id) = spot.card.id.as_deref()
                && spot.part.is_some()
                && (spot.key() == step::CODE
                    || editor.grasps(id).is_some_and(|grasps| {
                        grasps.iter().any(|grasp| match grasp {
                            Grasp::Page(key, _) => key == spot.key(),
                            Grasp::Field {
                                key,
                                path,
                                numeric: false,
                                ..
                            } => key == spot.key() && path.is_empty(),
                            _ => false,
                        })
                    }))
                && let Some(Value::String(text)) = editor.setting(spot)
            {
                return Ok(Task::ready(said(format!("{} = “{text}”", spot.name()))));
            }
            let of = match (sight.of(at), field) {
                (Err(_), Ok(spot)) => Of::Cards(vec![spot.card]),
                (Err(why), Err(_)) => Of::Cards(vec![sight.slot(at).map_err(|_| why)?.host]),
                (of, _) => of?,
            };
            let id = match &of {
                Of::Cards(cards) => cards.first().and_then(|card| card.id.as_deref()),
                Of::Socket(spot) => spot.card.id.as_deref(),
                _ => None,
            };
            let focus = match &of {
                Of::Socket(spot) => spot.part.as_ref(),
                _ => None,
            };
            let petals = sight.petals(&of);
            let petals = petals.ok_or_else(|| format!("{} isn't there.", of.name()))?;
            let petals = menu(&petals).unwrap_or_else(|| "nothing".into());
            let menu = format!("menu of {}: {petals}{open}", of.name());
            if matches!(of, Of::Project | Of::Gemma) {
                return ready(format!("{menu}\n{}", project::GUIDE));
            }
            let Some(id) = id else { return ready(menu) };
            let name = names.of(id).unwrap_or(id);
            let card = match focus {
                Some(_) => format!("{}\n", of.name()),
                None => editor.closely(id, name, names, cx),
            };
            let card = limited(card.trim_end().to_owned(), 8192);
            let Some(reader) = editor.inspection(id, focus, None, cx) else {
                return ready(format!("{card}\n{menu}"));
            };
            return Ok(cx.background_executor().spawn(async move {
                let details = match reader.read().await {
                    Ok(gemma::Inspection::Text(text)) => text,
                    Ok(_) => return Err("Expected socket values.".into()),
                    Err(why) => format!("Values unavailable: {why}"),
                };
                let details = limited(details, 6400);
                said(limited(format!("{card}\n{details}\n{menu}"), 16384))
            }));
        }
        let scene = editor.scene(&sight, window);
        let place = match editor.open_group().and_then(|id| editor.worker.thing(id)) {
            Some(group) => format!("inside the group {group}"),
            None => "the canvas".into(),
        };
        let project = self.title();
        ready(format!(
            "Project “{project}”, {place}. {who} {queued}\n{tabs}{open}\n{}",
            scene.trim_end()
        ))
    }

    pub(super) fn open_things(&self, cx: &App) -> Option<String> {
        if self.offer.read(cx).is_open() {
            return Some("a slip about Gemma".into());
        }
        self.front.read(cx).open_things(cx)
    }

    fn title(&self) -> String {
        let front = self.front.entity_id();
        let open = self.open.iter().find(|tab| tab.of(front));
        let name = open.map(|tab| projects::title(&tab.path));
        name.unwrap_or_else(|| "Untitled".into())
    }

    fn read_steps(
        &mut self,
        mut batch: Batch,
        steps: &[Value],
        after: usize,
        cx: &App,
    ) -> Result<Batch, String> {
        let owner = batch.owner;
        let mut at = after;
        for (count, step) in steps.iter().enumerate() {
            let deed = {
                let queued = self
                    .hand
                    .queue
                    .of(owner)
                    .take_while(|own| own.id != batch.id);
                let queued = queued.flat_map(|own| &own.steps);
                let before = batch.steps[..at].iter();
                let before: Vec<_> = queued.chain(before).map(|step| &step.deed).collect();
                let sight = self.sight(owner, &before, cx);
                sight.read(step, self).and_then(|deed| {
                    sight.check(&deed, self)?;
                    if let Deed::Set { what, .. } = &deed
                        && let Some(card) = what.card.id.as_deref()
                        && before.iter().any(|prior| matches!(prior, Deed::Connect { to, .. } if to.card.id == what.card.id && sight.editor.fed_by(card, what.key(), to.key())))
                    {
                        return Err(format!("A preceding step connects a cable that sets {}.", what.name()));
                    }
                    let setting = sight.hidden_setting(&deed);
                    Ok((deed, setting))
                })
            };
            let (deed, setting) =
                deed.map_err(|why| format!("Step {}: {why}\nNo step was taken over.", count + 1))?;
            at = batch.stage(after, at, deed, setting);
        }
        Ok(batch)
    }

    fn check_removals(&self, owner: Owner, cx: &App) -> Result<(), String> {
        let graph = &self.front.read(cx).worker.snapshot.graph;
        let mut removed = Removed::default();
        let mut switched = false;
        for batch in self.hand.queue.of(owner) {
            if switched {
                return Err(
                    "Wait for the project step to finish before sending more steps.".into(),
                );
            }
            switched = batch
                .steps
                .iter()
                .any(|step| matches!(step.deed, Deed::Project(_)));
            if switched && batch.steps.len() > 1 {
                return Err("Send a project step on its own, then look in the new tab.".into());
            }
            for (at, step) in batch.steps.iter().enumerate() {
                removed.check(&step.deed, graph).map_err(|why| {
                    format!(
                        "Step {} of {}: {why}\nNo step was taken over.",
                        at + 1,
                        batch.id
                    )
                })?;
            }
        }
        Ok(())
    }

    fn mark(&mut self, owner: Owner, cx: &App) -> bool {
        self.mark_after(owner, self.hand.owns(owner.guest), cx)
    }

    fn mark_after(&mut self, owner: Owner, own: bool, cx: &App) -> bool {
        self.hand
            .queue
            .renew(owner, &self.hand.names[&owner.desk], self.front.read(cx));
        let mut marks = vec![];
        let mut before = vec![];
        let mut removed = Removed::default();
        let graph = &self.front.read(cx).worker.snapshot.graph;
        for step in self.hand.queue.steps(owner) {
            let present = removed.check(&step.deed, graph);
            if step.proof.is_none() {
                let sight = self.sight(owner, &before, cx);
                let trouble = present.and_then(|()| sight.check(&step.deed, self)).err();
                let now = sight.meant(&step.deed, step.parts.len());
                marks.push((step.id.clone(), trouble, now));
            }
            before.push(&step.deed);
        }
        for (id, trouble, now) in marks {
            let step = self.hand.queue.step_mut(&id).expect("a queued step");
            step.weigh(now, trouble, own);
        }
        self.hand.queue.fits(owner)
    }

    pub(super) fn resume(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.update_work();
        self.ask_own(cx);
        self.hand.waking = None;
        if self.hand.holder.is_some()
            || self.hand.pressing
            || !self.hand.keys.is_empty()
            || self.hand.next(self.front.entity_id()).is_none()
        {
            return;
        }
        let delay = self.hand.delay();
        self.hand.waking = Some(cx.spawn_in(window, async move |tabs, cx| {
            let soon = Duration::from_millis(800);
            if delay > soon {
                cx.background_executor().timer(delay - soon).await;
                let _ = tabs.update(cx, |_, cx| cx.notify());
            }
            cx.background_executor().timer(delay.min(soon)).await;
            let _ = tabs.update_in(cx, |tabs, window, cx| {
                if !tabs.hand.delay().is_zero() {
                    tabs.resume(window, cx);
                } else if tabs.occupied(cx).is_some() {
                    tabs.look_again(window, cx);
                } else if let Some(guest) = tabs.hand.next(tabs.front.entity_id()) {
                    tabs.give(guest, window, cx);
                }
            });
        }));
    }

    fn look_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let waits = self.occupied(cx);
        if std::mem::replace(&mut self.hand.shown_wait, waits) != waits {
            self.hand.queue.wake();
            cx.notify();
        }
        self.hand.waking = Some(cx.spawn_in(window, async move |tabs, cx| {
            cx.background_executor().timer(OPEN).await;
            let _ = tabs.update_in(cx, |tabs, window, cx| tabs.resume(window, cx));
        }));
    }

    pub(super) fn occupied(&self, cx: &App) -> Option<&'static str> {
        if self.hand.holder.is_some() || self.hand.own_things {
            return None;
        }
        if self.offer.read(cx).is_open() {
            return Some("a slip is open");
        }
        self.front.read(cx).engages(cx)
    }

    fn give(&mut self, guest: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.front.read(cx).visit.is_some()
            || self.hand.holder.is_some()
            || self.hand.acts()
            || self.occupied(cx).is_some()
            || self.hand.seat(guest).is_none()
        {
            return;
        }
        let clipboard = self.hand.seat(guest).map(|seat| seat.clipboard.clone());
        self.front.update(cx, |editor, cx| {
            editor.hands_free(true, window, cx);
            editor.aimed.clipboard = clipboard;
        });
        window.defer(cx, |window, cx| window.let_go_of_touches(cx));
        self.hand.holder = Some(guest);
        if let Some(host) = &self.front.read(cx).host
            && let Some(seat) = self.hand.seat(guest)
        {
            host.control(Some((seat.name.to_string(), seat.color)));
        }
        self.hand.turn += 1;
        self.hand.reviewed = false;
        window.keep_input(Some(|_: &PlatformInput, _: &mut Window, _: &mut App| true));
        if let Some(seat) = self.hand.seat_mut(guest) {
            seat.pointer.on = None;
            seat.pointer.says = None;
        }
        cx.notify();
        let turn = self.hand.turn;
        cx.spawn_in(window, async move |tabs, cx| {
            let late = Instant::now() + LANDS;
            let settled = |tabs: &mut Self, cx: &mut Context<Self>| {
                !tabs.hand.queue.passed(tabs.owner(guest)) && tabs.front.read(cx).worker.caught_up()
            };
            while Instant::now() < late && matches!(tabs.update(cx, settled), Ok(false)) {
                cx.background_executor().timer(GLANCE).await;
            }
            let _ = tabs.update_in(cx, |tabs, window, cx| tabs.review(turn, window, cx));
        })
        .detach();
    }

    fn review(&mut self, turn: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(guest) = self.hand.holder.filter(|_| self.hand.turn == turn) else {
            return;
        };
        if let Ok(desk) = self.know(cx) {
            let owner = Owner { desk, guest };
            let changed = self.learnt(owner, cx);
            self.hand
                .memory
                .entry(owner)
                .or_default()
                .changed
                .extend(changed);
            self.mark(owner, cx);
        }
        self.hand.reviewed = true;
        if self.hand.queue.next(self.owner(guest)).is_none() {
            self.rest(window, cx);
        } else {
            self.play(window, cx);
        }
        cx.notify();
    }

    fn play(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(guest) = self.hand.holder else {
            return;
        };
        let idle = !self.hand.owns(guest) || self.hand.queue.next(self.owner(guest)).is_none();
        if self.hand.plays.is_some() || idle {
            return;
        }
        let turn = self.hand.turn;
        if let Some(seat) = self.hand.seat_mut(guest) {
            seat.anew();
        }
        self.hand.plays = Some(cx.spawn_in(window, async move |tabs, cx| {
            Player::new(tabs, cx, guest, Term::Turn(turn)).run().await;
        }));
    }

    pub(super) fn next_step(&mut self, cx: &mut Context<Self>) -> Option<Step> {
        self.hand.under = None;
        let guest = self.hand.holder.filter(|guest| self.hand.owns(*guest))?;
        loop {
            let step = self.hand.queue.next(self.owner(guest))?.clone();
            self.end_request(cx);
            self.begin_request(&step.id, cx);
            if step.proof.is_some() {
                self.hand.under = Some(step.id.clone());
                return Some(step);
            }
            let desk = self.desk_for(matches!(step.deed, Deed::Project(_)), cx);
            let checked = desk.and_then(|desk| {
                let sight = self.sight(Owner { desk, guest }, &[], cx);
                sight.check(&step.deed, self)?;
                Ok(sight.meant(&step.deed, step.parts.len()))
            });
            let own = self.hand.queue.step_mut(&step.id)?;
            match checked {
                Ok(now) => own.weigh(now, None, false),
                Err(why) => {
                    self.hand.queue.fail(&step.id, &why);
                    continue;
                }
            }
            if own.news.is_none() {
                if !self.permitted(self.owner(guest), &step, cx) {
                    return None;
                }
                self.hand.under = Some(step.id.clone());
                return Some(step);
            }
            let why = own.news.clone().unwrap_or_default();
            self.hand.queue.fail(&step.id, &why);
            self.update_work();
        }
    }

    pub(super) fn rest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hand.plays = None;
        self.hand.under = None;
        self.take(window, cx);
        self.resume(window, cx);
        cx.notify();
    }

    fn land_later(&mut self, step: String, cx: &mut Context<Self>) {
        cx.spawn(async move |tabs, cx| {
            let waits = |tabs: &mut Self, cx: &mut Context<Self>| {
                let again = tabs.hand.under.as_ref() == Some(&step);
                !again && tabs.prove(&step, cx).is_none() && tabs.hand.queue.seat(&step).is_some()
            };
            while tabs.update(cx, waits).unwrap_or_default() {
                cx.background_executor().timer(GLANCE).await;
            }
        })
        .detach();
    }

    fn rest_pointer(
        &mut self,
        guest: usize,
        wait: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(seat) = self.hand.seat_mut(guest) else {
            return;
        };
        let term = Term::Round(seat.anew());
        seat.rests = Some(cx.spawn_in(window, async move |tabs, cx| {
            Player::new(tabs, cx, guest, term).home(wait).await;
        }));
    }

    pub(super) fn landed(&mut self, step: &str, told: String, cx: &mut Context<Self>) {
        let batch = self.hand.queue.seat(step);
        let batch = batch.map(|(batch, at)| {
            let batch = &self.hand.queue.batches[batch];
            let interrupted = batch.steps[at]
                .proof
                .as_ref()
                .and_then(|proof| proof.interrupted.clone());
            (batch.owner, interrupted)
        });
        self.end_request(cx);
        if let Some((owner, _)) = &batch
            && self.hand.changing_project() == Some(step)
        {
            self.follow_project(*owner, cx);
        }
        self.hand.queue.land(step, told);
        self.update_work();
        if let (Some((owner, interrupted)), Ok(desk)) = (batch, self.know(cx))
            && owner.desk == desk
        {
            let own = match interrupted {
                Some(then) => then == self.front.read(cx).hand_checkpoint(),
                None => self.hand.owns(owner.guest),
            };
            if own {
                self.learnt(owner, cx);
            }
            self.mark_after(owner, own, cx);
        }
        cx.notify();
    }

    pub(super) fn take(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(guest) = self.hand.holder else {
            return;
        };
        self.end_request(cx);
        let played = self.hand.plays.take().is_some();
        self.front.update(cx, |editor, cx| {
            editor.abandon_page(cx);
            editor.stop_typing_path(window, cx);
        });
        if let Some(step) = self.hand.changing_project().map(str::to_owned) {
            let tabs = self.tab_list(cx);
            self.hand
                .queue
                .reject(&step, &format!("Project step interrupted. {tabs}"));
        }
        let under = self.hand.under.clone();
        let holding = self
            .hand
            .seat(guest)
            .is_some_and(|seat| seat.pointer.holds.is_some());
        if let Some(step) = &under {
            if !holding {
                self.prove(step, cx);
            } else if let Some(own) = self.hand.queue.step_mut(step)
                && let Some(old) = own.stroke.take()
            {
                let why = "The user took over during the drag.";
                own.proof = Some(Proof::new(Sign::Broken(why.into(), old)));
            }
        }
        if self.front.read(cx).worker.setting() {
            if let Some(step) = under.as_ref().and_then(|id| self.hand.queue.step_mut(id)) {
                step.proof = None;
            }
        } else if !self.hand.queue.passed(self.owner(guest))
            && let Ok(desk) = self.know(cx)
        {
            if self.hand.owns(guest) {
                self.learnt(Owner { desk, guest }, cx);
            }
            self.mark(Owner { desk, guest }, cx);
        }
        self.front.update(cx, |editor, _| {
            editor.aimed.clipboard = None;
            editor.stop_navigation();
        });
        self.hand.holder = None;
        self.hand.shown_wait = None;
        if let Some(host) = &self.front.read(cx).host {
            host.control(None);
        }
        self.hand.under = None;
        self.hand.turn += 1;
        let busy = under
            .as_ref()
            .is_some_and(|id| self.hand.queue.seat(id).is_some());
        if played && busy
            || self.front.read(cx).worker.setting()
            || self.front.read(cx).open_things(cx).is_none()
        {
            self.front
                .update(cx, |editor, cx| editor.hands_free(false, window, cx));
        }
        if let Some(step) = under.filter(|_| self.hand.queue.passed(self.owner(guest))) {
            if let Some(own) = self.hand.queue.step_mut(&step)
                && let Some(proof) = &mut own.proof
            {
                proof
                    .interrupted
                    .get_or_insert_with(|| self.front.read(cx).hand_checkpoint());
            }
            self.land_later(step, cx);
        }
        self.hand.own_things = self.front.read(cx).engages(cx).is_some();
        self.release_pointer(guest, window, cx);
    }

    fn release_pointer(&mut self, guest: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(seat) = self.hand.seat_mut(guest) else {
            return;
        };
        let held = seat.pointer.holds.take();
        let position = seat.pointer.at;
        self.rest_pointer(guest, 700, window, cx);
        window.keep_input(None::<fn(&PlatformInput, &mut Window, &mut App) -> bool>);
        window.release_pointer();
        if let Some(button) = held.filter(|button| *button != MouseButton::Middle) {
            self.hand.release = Some(MouseUpEvent {
                button,
                position,
                click_count: 1,
                ..Default::default()
            });
            let tabs = cx.weak_entity();
            window.defer(cx, move |window, cx| {
                let up = tabs
                    .update(cx, |tabs, _| tabs.hand.release.take())
                    .ok()
                    .flatten();
                if let Some(up) = up {
                    crate::touch::by_guest(|| {
                        window.dispatch_event(PlatformInput::MouseUp(up), cx)
                    });
                }
            });
        }
        let front = self.front.downgrade();
        window.defer(cx, move |window, cx| {
            let _ = front.update(cx, |editor, cx| editor.pointer_back(window, cx));
        });
        cx.notify();
    }

    fn forget_guest(&mut self, guest: usize, cx: &mut Context<Self>) {
        self.hand.memory.retain(|owner, _| owner.guest != guest);
        self.hand.seats.retain(|seat| seat.id != guest);
        self.hand.queue.wake();
        self.show_controls(cx);
        cx.notify();
    }

    pub(super) fn watch_input(window: &mut Window, cx: &Context<Self>) {
        let tabs = cx.weak_entity();
        cx.observe_window_activation(window, |tabs, window, cx| {
            if !window.is_window_active() {
                tabs.hand.keys.clear();
                tabs.hand.pressing = false;
                tabs.resume(window, cx);
            }
        })
        .detach();
        window.before_input(move |event, window, cx| {
            if !matches!(event, PlatformInput::MouseUp(_)) && view::beyond(event, window, cx) {
                return true;
            }
            let Ok((pass, up)) = tabs.update(cx, |tabs, cx| {
                let pass = tabs.user_input(event, window, cx);
                (pass, tabs.hand.release.take())
            }) else {
                return true;
            };
            if let Some(up) = up {
                crate::touch::by_guest(|| window.dispatch_event(PlatformInput::MouseUp(up), cx));
            }
            pass
        });
    }

    fn user_input(
        &mut self,
        event: &PlatformInput,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(pass) = self.chat_input(event, window, cx) {
            return pass;
        }
        match event {
            PlatformInput::MouseDown(e) => {
                self.hand.pressing = true;
                let held = self.hand.holder.is_some();
                if held && self.front.read(cx).in_the_way(e.position, window) {
                    self.user_act(window, cx);
                    self.front
                        .update(cx, |editor, cx| editor.step_aside(e.position, window, cx));
                    let press = event.clone();
                    window.defer(cx, move |window, cx| {
                        window.draw(cx).clear(cx);
                        window.dispatch_event(press, cx);
                    });
                    return false;
                }
            }
            PlatformInput::MouseUp(_) if self.hand.pressing => self.hand.pressing = false,
            PlatformInput::Touch(e) => {
                self.hand.pressing = matches!(e.phase, TouchPhase::Started | TouchPhase::Moved)
            }
            PlatformInput::KeyDown(e) => {
                let lost = cfg!(target_os = "macos") && e.keystroke.modifiers.platform;
                self.hand.keys.extend(e.code.filter(|_| !lost));
            }
            PlatformInput::KeyUp(e) if e.code.is_some_and(|key| self.hand.keys.remove(&key)) => {}
            PlatformInput::Scroll(_) | PlatformInput::Pinch(_) | PlatformInput::FileDrop(_) => {}
            _ => return self.hand.holder.is_none(),
        }
        self.user_act(window, cx);
        true
    }

    pub(in crate::editor) fn user_act(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hand.touched = Some(Instant::now());
        self.take(window, cx);
        self.hand.own_things = false;
        self.resume(window, cx);
        if !self.hand.queue.batches.is_empty() {
            cx.notify();
        }
    }

    fn edit_queue(
        &mut self,
        guest: usize,
        with: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Answer {
        let edits: Edits = serde_json::from_value(with).map_err(|error| error.to_string())?;
        let owner = self.owner(guest);
        let active = self.know(cx).is_ok();
        let kept = self.hand.queue.clone();
        let done = self.edit(owner, active, edits, cx);
        if let Err(why) = done {
            self.hand.queue = kept;
            return Err(why);
        }
        self.hand.queue.sweep();
        self.update_work();
        if self.hand.holder == Some(guest)
            && self.hand.under.as_ref().is_some_and(|id| {
                self.hand
                    .queue
                    .next(owner)
                    .is_none_or(|step| &step.id != id)
            })
        {
            self.take(window, cx);
        }
        if active {
            self.mark(owner, cx);
            self.resume(window, cx);
        }
        cx.notify();
        said(self.hand.queue.show(owner))
    }

    fn edit(&mut self, owner: Owner, active: bool, edits: Edits, cx: &App) -> Result<(), String> {
        let own = |tabs: &Self, id: &str| {
            let seat = tabs.hand.queue.seat(id);
            let seat = seat
                .filter(|(batch, _)| tabs.hand.queue.batches[*batch].owner.guest == owner.guest);
            seat.ok_or_else(|| format!("There is no step {id} in your queue."))
        };
        let open = |tabs: &Self, id: &str| {
            let (batch, at) = own(tabs, id)?;
            match tabs.hand.queue.batches[batch].steps[at].proof {
                None => Ok((batch, at)),
                Some(_) => Err(format!(
                    "{id} is done already, only its result is still to come. Undo it instead."
                )),
            }
        };
        for id in &edits.drop {
            let (batch, at) = open(self, id)?;
            self.hand.queue.batches[batch].drop(at);
        }
        if edits.change.is_empty() && edits.add.is_empty() && edits.order.is_empty() {
            return Ok(());
        }
        let here = |tabs: &Self, batch: usize| {
            if !active || tabs.hand.queue.batches[batch].owner != owner {
                return Err("Bring that project to the front before editing its queue.".to_owned());
            }
            Ok(())
        };
        for Change { id, step } in edits.change {
            let (batch, at) = open(self, &id)?;
            here(self, batch)?;
            let mut whole = self.hand.queue.batches[batch].clone();
            whole.drop(at);
            let whole = self.read_steps(whole, &[step], at, cx)?;
            self.hand.queue.batches[batch] = whole;
        }
        if !edits.add.is_empty() {
            let (batch, at) = match &edits.after {
                Some(id) => {
                    let (batch, at) = own(self, id)?;
                    here(self, batch)?;
                    (batch, at + 1)
                }
                None => {
                    let batches = &self.hand.queue.batches;
                    let last = batches
                        .iter()
                        .rposition(|batch| active && batch.owner == owner);
                    let last = last.ok_or("Your queue is empty, use `do`.")?;
                    (last, batches[last].steps.len())
                }
            };
            let whole = self.hand.queue.batches[batch].clone();
            let whole = self.read_steps(whole, &edits.add, at, cx)?;
            self.hand.queue.batches[batch] = whole;
        }
        if let Some(first) = edits.order.first() {
            let (batch, _) = own(self, first)?;
            here(self, batch)?;
            let steps = &mut self.hand.queue.batches[batch].steps;
            let place = |id: &str| edits.order.iter().position(|own| own == id);
            let whole = steps.len() == edits.order.len();
            if !whole || steps.iter().any(|step| place(&step.id).is_none()) {
                return Err("`order` needs every id of the batch once.".into());
            }
            if steps
                .iter()
                .enumerate()
                .any(|(at, step)| step.proof.is_some() && place(&step.id) != Some(at))
            {
                return Err("Only steps that are still waiting can move.".into());
            }
            steps.sort_by_key(|step| place(&step.id));
        }
        self.check_removals(owner, cx)
    }

    fn point_out(
        &mut self,
        guest: usize,
        with: &Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<Answer> {
        let ready = self.pointable(guest, with, window, cx);
        let (spot, say) = match ready {
            Ok(ready) => ready,
            Err(why) => return Task::ready(Err(why)),
        };
        let Some(seat) = self.hand.seat_mut(guest) else {
            return Task::ready(Err("You have left.".into()));
        };
        let term = Term::Round(seat.anew());
        cx.spawn_in(window, async move |tabs, cx| {
            let mut player = Player::new(tabs.clone(), cx, guest, term);
            let done = player.point(&spot, say.as_deref()).await;
            if !matches!(done, Err(Stop::Halt)) {
                let wait = 9000 + 2 * reading(say.as_deref().unwrap_or_default());
                let _ = tabs.update_in(cx, |tabs, window, cx| {
                    tabs.rest_pointer(guest, wait, window, cx);
                });
            }
            match done {
                Ok(()) => said(format!("Your pointer is at {}.", spot.name())),
                Err(Stop::Fails(why)) => Err(why),
                Err(Stop::Late(why)) => Err(why.into()),
                Err(Stop::Halt | Stop::Resized | Stop::Slipped) => {
                    Err("Your pointer went on to something newer.".into())
                }
            }
        })
    }

    fn pointable(
        &mut self,
        guest: usize,
        with: &Value,
        window: &Window,
        cx: &App,
    ) -> Result<(Spot, Option<String>), String> {
        if self.hand.holder == Some(guest) && self.hand.plays.is_some() {
            return Err("Your steps are being played: add a point step to them.".into());
        }
        let desk = self.know(cx)?;
        let step = json!({"do": "point", "at": with["at"], "say": with["say"]});
        let deed = self
            .sight(Owner { desk, guest }, &[], cx)
            .read(&step, self)?;
        let Deed::Point { at, say } = deed else {
            return Err("There is nothing to point at.".into());
        };
        let editor = self.front.read(cx);
        let seen = editor.spot_seen(&at);
        let room = super::placement::window(editor.canvas_size(window));
        if !seen.is_some_and(|at| room.contains(&at) && editor.canvas_at(at, window, cx)) {
            return Err(format!(
                "{} is not in sight now. Ask the user to go there, or queue a point step.",
                at.name()
            ));
        }
        Ok((at, say))
    }
}

impl Table for Tabs {
    fn tools() -> Vec<Tool> {
        tools()
    }

    fn meet(&mut self, guest: &Guest, window: &mut Window, cx: &mut Context<Self>) {
        self.load_chat(cx);
        cx.notify();
        if let Some(seat) = self.hand.seat_mut(guest.id) {
            seat.name.clone_from(&guest.name);
            return;
        }
        let used: Vec<_> = self.hand.seats.iter().map(|seat| seat.color).collect();
        let free = COLORS.iter().find(|color| !used.contains(color));
        self.hand.seats.push(Seat {
            id: guest.id,
            name: guest.name.clone(),
            color: *free.unwrap_or(&COLORS[guest.id % COLORS.len()]),
            glove: Default::default(),
            pointer: Pointer {
                at: Bounds::new(Pos::default(), window.viewport_size()).center(),
                on: None,
                since: Instant::now(),
                says: None,
                holds: None,
                home: false,
            },
            round: 0,
            clipboard: Default::default(),
            wrist: Wrist::of(guest.id),
            rests: None,
            listens: false,
            away: false,
            quiet: None,
            called: Instant::now(),
            state: String::new(),
            room: None,
            left: None,
            request: None,
            halt: None,
        });
        self.show_controls(cx);
        self.rest_pointer(guest.id, 1600, window, cx);
    }

    fn part(&mut self, guest: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.hand.holder == Some(guest) {
            self.take(window, cx);
        }
        self.hand.queue.stop(
            |batch| batch.owner.guest == guest,
            "Your connection closed, so Gemma dropped the waiting steps.",
        );
        if !self.hand.own.contains_key(&guest) {
            self.hand.doors.leave(guest);
            self.forget_guest(guest, cx);
        }
        self.resume(window, cx);
    }

    fn call(
        &mut self,
        guest: usize,
        tool: &str,
        with: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<Answer> {
        if self.front.read(cx).visit.is_some() {
            return Task::ready(Err(WATCHING.into()));
        }
        if matches!(tool, "look" | "queue" | "point")
            && let Some(why) = self.elsewhere(guest)
        {
            return Task::ready(Err(why));
        }
        Task::ready(match tool {
            "look" => {
                return self
                    .look(guest, text(&with, "at").as_deref(), window, cx)
                    .unwrap_or_else(|why| Task::ready(Err(limited(why, 8192))));
            }
            "find" => match text(&with, "what") {
                Some(what) => said(self.front.read(cx).found(&what)),
                None => Err("Say `what` to look for.".into()),
            },
            "point" => return self.point_out(guest, &with, window, cx),
            "queue" => self.edit_queue(guest, with, window, cx),
            "say" => self.say(guest, with, cx),
            _ => Err(format!("There is no tool called {tool}.")),
        })
    }

    fn propose(
        &mut self,
        guest: usize,
        batch: &str,
        with: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let room = self.here();
        let halted = self.hand.seat(guest).and_then(|seat| seat.halt.as_ref());
        if halted.is_some_and(chat::Halt::holds) {
            return Err(
                "No step was taken over, because the user pressed Stop. Read what they write next before you send steps.".into(),
            );
        }
        let order: Order = serde_json::from_value(with).map_err(|error| error.to_string())?;
        if !self.rejoins(&order.steps, cx) {
            let away = self
                .elsewhere(guest)
                .or_else(|| self.homeless(guest, &order));
            if let Some(why) = away {
                return Err(why);
            }
        }
        let task = order.task.trim().trim_end_matches('.');
        let long = task.chars().count();
        if !(3..=LONGEST).contains(&long) {
            return Err(format!(
                "`task` needs 3 to {LONGEST} letters, this has {long}."
            ));
        }
        if order.steps.is_empty() || order.steps.len() > STEPS {
            return Err(format!("Send 1 to {STEPS} steps at once."));
        }
        let task = task.to_owned();
        let leaves = order.steps.iter().all(|step| step["do"] == "project");
        let owner = Owner {
            desk: self.desk_for(leaves, cx)?,
            guest,
        };
        let batch = Batch {
            id: batch.into(),
            owner,
            task,
            steps: vec![],
            done: vec![],
            count: 0,
        };
        let batch = self.read_steps(batch, &order.steps, 0, cx)?;
        self.hand.queue.batches.push(batch);
        if let Err(why) = self.check_removals(owner, cx) {
            self.hand.queue.batches.pop();
            return Err(why);
        }
        if let Some(seat) = self.hand.seat_mut(guest) {
            seat.room = Some(room);
            seat.left = None;
        }
        self.started_work();
        self.mark(owner, cx);
        if !self.hand.memory.contains_key(&owner) {
            self.learnt(owner, cx);
        }
        self.resume(window, cx);
        cx.notify();
        Ok(())
    }

    fn recall(&mut self, batch: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.hand.queue.recall(batch);
        if self
            .hand
            .under
            .as_ref()
            .is_some_and(|id| self.hand.queue.seat(id).is_none())
        {
            self.take(window, cx);
        }
        self.resume(window, cx);
        cx.notify();
    }

    fn idle(&self, guest: usize) -> bool {
        self.hand.holder != Some(guest) && self.hand.queue.all(guest).next().is_none()
    }

    fn stage(&mut self, batch: &str, cx: &mut Context<Self>) -> Option<Stage> {
        if let Some(answer) = self.hand.queue.ended(batch) {
            return Some(Stage::Ended(answer));
        }
        let own = self.hand.queue.batches.iter().find(|own| own.id == batch)?;
        if let Some(why) = self.waiting_for_permission(own.owner.guest) {
            return Some(Stage::Asks(why));
        }
        if own.owner.desk != self.front.entity_id()
            && !own
                .steps
                .iter()
                .any(|step| self.hand.changing_project() == Some(&step.id))
        {
            return Some(Stage::Waits("Its project is not in front.".into()));
        }
        let guest = own.owner.guest;
        Some(if self.hand.holder == Some(guest) {
            Stage::Plays(self.hand.queue.progress(batch)?)
        } else {
            Stage::Waits(self.activity(guest, cx))
        })
    }

    fn news(&mut self, guest: usize, _: &mut Context<Self>) -> Option<Answer> {
        self.hand
            .queue
            .untold(guest)
            .then(|| said(self.hand.queue.results(guest).join("\n\n")))
    }

    fn stands(&mut self, guest: usize, cx: &mut Context<Self>) -> String {
        format!(
            "{} {}",
            self.activity(guest, cx),
            self.hand.queue.size(guest)
        )
    }

    fn listens(&mut self, guest: usize, listens: bool, cx: &mut Context<Self>) {
        if self.hand.own.contains_key(&guest) {
            return;
        }
        let idle = self.hand.queue.all(guest).next().is_none();
        if let Some(seat) = self.hand.seat_mut(guest) {
            seat.listens = listens;
            seat.called = Instant::now();
            if listens && idle {
                seat.room = None;
                seat.left = None;
            }
            if listens {
                seat.away = false;
                seat.state.clear();
            }
            cx.notify();
        }
    }

    fn place(&self, name: &str, _: &Window, cx: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let desk = self.desk(cx).ok()?;
        self.front.read(cx).shows_cards(cx).then_some(())?;
        let names = self.hand.names.get(&desk)?;
        let card = name.split('.').next().unwrap_or(name);
        let id = names.find(name).or_else(|| names.find(card))?;
        self.front.read(cx).card_picture(id)
    }
}
