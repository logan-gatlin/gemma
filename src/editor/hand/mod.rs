mod grasp;
mod meant;
mod names;
mod play;
mod proof;
mod queue;
mod scene;
mod step;
mod wrist;

pub(super) use grasp::{Grasp, Handle, same};
pub(super) use names::{Side, alike, shown};
pub(super) use queue::Batch;
pub(super) use step::{Beside, Of, Spot};

use super::{Editor, Pos, motion::Glide, projects, tabs::Tabs, view};
use crate::mcp::{Answer, Content, Does, Guest, Stage, Table, Tool};
use gpui::{
    App, Bounds, Context, Entity, EntityId, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels,
    PlatformInput, Task, TouchPhase, Window,
};
use names::Names;
use play::{Player, Stop, Term, reading};
use queue::{Owner, Queue, Step};
use scene::{Facts, changes};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use step::{Coming, Deed, Removed, Sight, coming, menu, moves};
use wrist::Wrist;
pub(super) use wrist::drift;

const COLORS: [u32; 6] = [0xff932e, 0x8a5ff2, 0x12a06b, 0xffb0c6, 0x8bd7f3, 0xffc52e];
const LONGEST: usize = 60;
const STEPS: usize = 40;
const WATCHING: &str = "This tab is only for watching a show.";
const NO_PROJECT: &str = "No project is open. The start page is shown.";
const USER_HAS: &str = "The user has control.";
const GLANCE: Duration = Duration::from_millis(30);
const LANDS: Duration = Duration::from_millis(1500);
const ANSWERS: Duration = Duration::from_secs(8);
const THINKS: Duration = Duration::from_secs(60);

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
    pub held: bool,
    silent: bool,
    heard: Instant,
    round: usize,
    clipboard: super::clipboard::Clipboard,
    wrist: Wrist,
    rests: Option<Task<()>>,
    news: Option<News>,
}

#[derive(Default)]
struct Memory {
    changed: Vec<String>,
    knows: Option<Facts>,
    given: Vec<(String, String)>,
}

#[derive(Clone, Copy, PartialEq)]
enum News {
    Got,
    Stopped,
    Lost,
    Left,
}

impl Seat {
    pub fn present(&self) -> bool {
        self.listens || self.heard.elapsed() < THINKS
    }

    fn anew(&mut self) -> usize {
        self.rests = None;
        self.round += 1;
        self.round
    }
}

pub(super) struct Hand {
    pub seats: Vec<Seat>,
    pub holder: Option<usize>,
    pub choice: Option<Owner>,
    pub turn: usize,
    pub queue: Queue,
    pub listed: bool,
    pub list: view::HandList,
    pub beat: Option<Instant>,
    pub over: bool,
    pub switch: view::Gap,
    pub chip: view::Gap,
    pub nest: view::Gap,
    pub knob: Glide,
    since: Instant,
    reviewed: bool,
    under: Option<String>,
    plays: Option<Task<()>>,
    memory: HashMap<Owner, Memory>,
    names: HashMap<EntityId, Names>,
}

impl Default for Hand {
    fn default() -> Self {
        Self {
            seats: vec![],
            holder: None,
            choice: None,
            turn: 0,
            queue: Queue::default(),
            listed: false,
            list: view::HandList::new(),
            beat: None,
            over: false,
            switch: view::Gap::default(),
            chip: view::Gap::default(),
            nest: view::Gap::default(),
            knob: Glide::rest(0.),
            since: Instant::now(),
            reviewed: false,
            under: None,
            plays: None,
            memory: HashMap::new(),
            names: HashMap::new(),
        }
    }
}

impl Hand {
    pub fn seat(&self, guest: usize) -> Option<&Seat> {
        self.seats.iter().find(|seat| seat.id == guest)
    }

    pub fn seat_mut(&mut self, guest: usize) -> Option<&mut Seat> {
        self.seats.iter_mut().find(|seat| seat.id == guest)
    }

    pub fn closed(&mut self, desk: EntityId) {
        self.queue
            .stop(|owner| owner.desk == desk, "The project closed.");
        self.memory.retain(|owner, _| owner.desk != desk);
        self.names.remove(&desk);
        self.choice.take_if(|owner| owner.desk == desk);
    }

    pub fn names(&self, desk: EntityId) -> &Names {
        self.names.get(&desk).expect("names of the open project")
    }

    pub fn next(&self, desk: EntityId) -> Option<&Seat> {
        self.queue
            .batches
            .iter()
            .filter(|batch| batch.owner.desk == desk)
            .filter_map(|batch| self.seat(batch.owner.guest))
            .min_by_key(|seat| {
                let owner = Owner {
                    desk,
                    guest: seat.id,
                };
                (self.choice != Some(owner), seat.silent)
            })
            .or(self.seats.first())
    }

    pub fn waiting(&self, besides: usize, desk: EntityId) -> Option<(usize, usize)> {
        let mut count = 0;
        let next = self
            .seats
            .iter()
            .map(|seat| seat.id)
            .filter(|&guest| guest != besides && self.queue.next(Owner { desk, guest }).is_some())
            .inspect(|_| count += 1)
            .min_by_key(|&id| (id < besides, id))?;
        Some((count, next))
    }

    fn owns(&self, guest: usize) -> bool {
        let held = self.seat(guest).is_none_or(|seat| seat.held);
        self.holder == Some(guest) && self.reviewed && !held
    }

    fn news(&mut self, guest: usize, news: News) {
        if let Some(seat) = self.seat_mut(guest) {
            seat.news = Some(news);
        }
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
            "point" | "give_back" => Does::Shows,
            "queue" | "go" => Does::Changes,
            _ => Does::Reads,
        },
    };
    vec![
        tool(
            "look",
            "What the user sees now, as text: the cards with their names, arguments, local values, sockets and cables, what lies out of sight, which menu or page is open, who has control and your queue. With `at`, everything about one thing and what its menu has. A part of a card is written Card.Part, like Counter.Trigger; use these names everywhere.",
            object(
                json!({"at": {"type": "string", "description": "A card like \"Counter\", a socket like \"Counter.Trigger\", a cable like \"Button.Pressed -> Counter.Trigger\", \"canvas\", \"project\" or \"Gemma\"."}}),
                &[],
            ),
        ),
        tool(
            "find",
            "Search the library for nodes by name or by what they do. Tells what each one is for, its arguments, inputs and outputs.",
            object(
                json!({"what": {"type": "string", "description": "Words, e.g. \"count\" or \"glow\"."}}),
                &["what"],
            ),
        ),
        tool(
            "point",
            "Point at a card or a part of one that is in sight and say one sentence beside your pointer. Needs no control, moves and opens nothing.",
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
                "Work in the project as a hand would: place, connect, set and press, drop cards into or out of groups, choose from the menu of anything, undo, or point. The steps are played one after the other before the user's eyes; Gemma finds the way through menus and the library by itself. Copy, Cut and Paste use your own clipboard. While the user has control the steps wait in your queue. All steps are checked first: if one can't work, none is taken and you hear why. The answer tells what changed, so you needn't look again.",
                object(
                    json!({
                        "task": {"type": "string", "description": "What this is for, short, so that it goes on after your name: \"Claude wants to …\". E.g. \"count the button presses\"."},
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
            "go",
            "Your queue is still right as `queue` showed it last, marked changes included: play it on. Only needed when Gemma said that the queue waits.",
            object(json!({}), &[]),
        ),
        tool(
            "give_back",
            "You are done, or need the user: they get control back. What is still queued stays queued.",
            object(
                json!({"say": {"type": "string", "description": "One last sentence beside your pointer."}}),
                &[],
            ),
        ),
    ]
}

impl Tabs {
    pub(super) fn show_controls(&self, cx: &mut Context<Self>) {
        let listening = !self.hand.seats.is_empty();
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
        match self.at_home() || front.opening() {
            true => Err(NO_PROJECT.into()),
            false => Ok(self.front.entity_id()),
        }
    }

    fn know(&mut self, cx: &App) -> Result<EntityId, String> {
        let desk = self.desk(cx)?;
        let bases = self.front.read(cx).bases();
        self.hand.names.entry(desk).or_default().renew(bases);
        Ok(desk)
    }

    fn editor_of(&self, desk: EntityId) -> Option<Entity<Editor>> {
        let front = Some(&self.front).filter(|front| front.entity_id() == desk);
        let found = front.or_else(|| self.open.iter().find_map(|tab| tab.desk(desk)));
        found.cloned()
    }

    fn sight<'a>(
        &'a self,
        owner: Owner,
        coming: Vec<Coming<'a>>,
        [first, moves]: [bool; 2],
        cx: &'a App,
    ) -> Sight<'a> {
        Sight {
            editor: self.front.read(cx),
            names: self.hand.names(owner.desk),
            newer: self.offer.read(cx).newer(),
            copied: self
                .hand
                .seat(owner.guest)
                .is_some_and(|seat| seat.clipboard.borrow().is_some()),
            given: self
                .hand
                .memory
                .get(&owner)
                .map_or(&[], |known| &known.given),
            coming,
            first,
            moves,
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

    fn look(&mut self, guest: usize, at: Option<&str>, window: &Window, cx: &App) -> Answer {
        let who = match self.hand.holder {
            Some(holder) if holder == guest => "You have control.",
            Some(_) => "Another AI has control.",
            None => USER_HAS,
        };
        let queued = self.hand.queue.size(guest);
        let Ok(desk) = self.know(cx) else {
            return said(format!("{NO_PROJECT} {who}"));
        };
        self.learnt(Owner { desk, guest }, cx);
        let editor = self.front.read(cx);
        let names = self.hand.names(desk);
        let sight = self.sight(Owner { desk, guest }, vec![], [true, false], cx);
        if let Some(at) = at {
            let of = match (sight.of(at), sight.spot(at, &[Side::Setting])) {
                (Err(_), Ok(spot)) => Of::Cards(vec![spot.card]),
                (of, _) => of?,
            };
            let id = match &of {
                Of::Cards(cards) => cards.first().and_then(|card| card.id.as_deref()),
                Of::Socket(spot) => spot.card.id.as_deref(),
                _ => None,
            };
            let card = id.and_then(|id| Some(editor.closely(id, names.of(id)?, names, cx)));
            let petals = sight.petals(&of);
            let petals = petals.ok_or_else(|| format!("{} isn't there.", of.name()))?;
            let petals = menu(&petals).unwrap_or_else(|| "nothing".into());
            let card = card.unwrap_or_default();
            return said(format!("{card}menu of {}: {petals}", of.name()));
        }
        let scene = editor.scene(&sight, window.viewport_size());
        let place = match editor.open_group().and_then(|id| editor.worker.thing(id)) {
            Some(group) => format!("inside the group {group}"),
            None => "the canvas".into(),
        };
        let project = self.title();
        let open = self.open_things(cx);
        let open = open.map_or(String::new(), |open| format!("Open: {open}\n"));
        said(format!(
            "Project “{project}”, {place}. {who} {queued}\n{open}{}",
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
        for (count, step) in steps.iter().enumerate() {
            let deed = {
                let queued = self
                    .hand
                    .queue
                    .of(owner)
                    .take_while(|own| own.id != batch.id);
                let queued = queued.flat_map(|own| &own.steps);
                let before = batch.steps[..after + count].iter();
                let before: Vec<_> = queued.chain(before).map(|step| &step.deed).collect();
                let coming = before.iter().filter_map(|deed| coming(deed)).collect();
                let moved = before.iter().any(|deed| moves(deed));
                let mut sight = self.sight(owner, coming, [before.is_empty(), moved], cx);
                sight.copied |= before.iter().any(|deed| deed.copies());
                sight.read(step).and_then(|deed| {
                    sight.check(&deed)?;
                    if let Deed::Set { what, .. } = &deed
                        && let Some(card) = what.card.id.as_deref()
                        && before.iter().any(|prior| matches!(prior, Deed::Connect { to, .. } if to.card.id == what.card.id && sight.editor.fed_by(card, what.key(), to.key())))
                    {
                        return Err(format!("A preceding step connects a cable that sets {}.", what.name()));
                    }
                    Ok(deed)
                })
            };
            let deed =
                deed.map_err(|why| format!("Step {}: {why}\nNo step was taken over.", count + 1))?;
            batch.add(after + count, deed);
        }
        Ok(batch)
    }

    fn check_removals(&self, owner: Owner, cx: &App) -> Result<(), String> {
        let graph = &self.front.read(cx).worker.snapshot.graph;
        let mut removed = Removed::default();
        for batch in self.hand.queue.of(owner) {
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
        self.hand.queue.renew(owner, &self.hand.names[&owner.desk]);
        let mut marks = vec![];
        let mut before = vec![];
        let mut removed = Removed::default();
        let graph = &self.front.read(cx).worker.snapshot.graph;
        for step in self.hand.queue.steps(owner) {
            let present = removed.check(&step.deed, graph);
            if step.proof.is_none() {
                let coming = before.iter().copied().filter_map(coming).collect();
                let mut sight = self.sight(
                    owner,
                    coming,
                    [before.is_empty(), before.iter().copied().any(moves)],
                    cx,
                );
                sight.copied |= before.iter().copied().any(Deed::copies);
                let trouble = present.and_then(|()| sight.check(&step.deed)).err();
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

    pub(super) fn give(&mut self, guest: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.front.read(cx).visit.is_some()
            || self.hand.holder == Some(guest)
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
        self.hand.choice = None;
        self.hand.holder = Some(guest);
        if let Some(host) = &self.front.read(cx).host
            && let Some(seat) = self.hand.seat(guest)
        {
            host.control(Some((seat.name.to_string(), seat.color)));
        }
        self.hand.turn += 1;
        self.hand.reviewed = false;
        self.hand.since = Instant::now();
        self.hand.listed = false;
        self.hand.beat = None;
        let tabs = cx.weak_entity();
        window.keep_input(Some(
            move |event: &PlatformInput, window: &mut Window, cx: &mut App| {
                view::beyond(event, window, cx)
                    || tabs
                        .update(cx, |tabs, cx| tabs.kept(event, window, cx))
                        .unwrap_or(true)
            },
        ));
        if let Some(seat) = self.hand.seat_mut(guest) {
            seat.pointer.on = None;
            seat.pointer.says = None;
        }
        cx.notify();
        let turn = self.hand.turn;
        cx.spawn_in(window, async move |tabs, cx| {
            let late = Instant::now() + LANDS;
            let settled = |tabs: &mut Self, cx: &mut Context<Self>| {
                !tabs.hand.queue.passed(tabs.owner(guest)) && tabs.front.read(cx).worker.settled()
            };
            while Instant::now() < late && matches!(tabs.update(cx, settled), Ok(false)) {
                cx.background_executor().timer(GLANCE).await;
            }
            let _ = tabs.update_in(cx, |tabs, window, cx| tabs.review(turn, window, cx));
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let watched = tabs.update_in(cx, |tabs, window, cx| tabs.watch(turn, window, cx));
                if !watched.unwrap_or_default() {
                    return;
                }
            }
        })
        .detach();
    }

    fn review(&mut self, turn: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(guest) = self.hand.holder.filter(|_| self.hand.turn == turn) else {
            return;
        };
        let fits = match self.know(cx) {
            Ok(desk) => {
                let owner = Owner { desk, guest };
                let changed = self.learnt(owner, cx);
                self.hand
                    .memory
                    .entry(owner)
                    .or_default()
                    .changed
                    .extend(changed);
                self.mark(owner, cx)
            }
            Err(_) => self.hand.queue.next(self.owner(guest)).is_none(),
        };
        self.hand.reviewed = true;
        if let Some(seat) = self.hand.seat_mut(guest) {
            seat.held = !fits;
        }
        self.hand.news(guest, News::Got);
        self.play(window, cx);
        cx.notify();
    }

    fn watch(&mut self, turn: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.hand.turn != turn {
            return false;
        }
        let since = self.hand.since;
        let left = |seat: &Seat| {
            let patience = if seat.heard > since { THINKS } else { ANSWERS };
            !seat.listens && seat.heard.max(since).elapsed() > patience
        };
        let holder = self.hand.holder.and_then(|guest| self.hand.seat(guest));
        let Some(guest) = holder.filter(|seat| left(seat)).map(|seat| seat.id) else {
            return true;
        };
        if self.hand.plays.is_some() {
            return true;
        }
        self.take(window, cx);
        self.hand.news(guest, News::Left);
        if let Some(seat) = self.hand.seat_mut(guest) {
            seat.silent = true;
        }
        false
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
            if step.proof.is_some() {
                self.hand.under = Some(step.id.clone());
                return Some(step);
            }
            let desk = self.know(cx);
            let checked = desk.and_then(|desk| {
                let sight = self.sight(Owner { desk, guest }, vec![], [true, false], cx);
                sight.check(&step.deed)?;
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
                self.hand.under = Some(step.id.clone());
                return Some(step);
            }
            self.hand.seat_mut(guest)?.held = true;
            self.hand.news(guest, News::Stopped);
            return None;
        }
    }

    pub(super) fn rest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hand.plays = None;
        self.hand.under = None;
        self.hand.since = Instant::now();
        self.play(window, cx);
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
        self.hand.queue.land(step, told);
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
        self.hand.since = Instant::now();
        cx.notify();
    }

    pub(super) fn take(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(guest) = self.hand.holder else {
            return;
        };
        let played = self.hand.plays.take().is_some();
        let under = self.hand.under.clone();
        let holding = self
            .hand
            .seat(guest)
            .is_some_and(|seat| seat.pointer.holds.is_some());
        if !holding && let Some(step) = &under {
            self.prove(step, cx);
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
        self.front
            .update(cx, |editor, _| editor.aimed.clipboard = None);
        self.hand.holder = None;
        if let Some(host) = &self.front.read(cx).host {
            host.control(None);
        }
        self.hand.under = None;
        self.hand.turn += 1;
        self.hand.over = false;
        self.hand.beat = None;
        window.keep_input(None::<fn(&PlatformInput, &mut Window, &mut App) -> bool>);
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
        let mut held = None;
        if let Some(seat) = self.hand.seat_mut(guest) {
            seat.held = false;
            held = seat.pointer.holds.take().zip(Some(seat.pointer.at));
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
        self.rest_pointer(guest, 700, window, cx);
        window.defer(cx, move |window, cx| {
            if let Some((button, position)) = held {
                let up = MouseUpEvent {
                    button,
                    position,
                    click_count: 1,
                    ..MouseUpEvent::default()
                };
                window.dispatch_event(PlatformInput::MouseUp(up), cx);
            }
            let position = window.mouse_position();
            let modifiers = window.modifiers();
            let back = MouseMoveEvent {
                position,
                pressed_button: None,
                modifiers,
            };
            window.dispatch_event(PlatformInput::MouseMove(back), cx);
        });
        cx.notify();
    }

    fn kept(&mut self, event: &PlatformInput, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.hand.listed && self.hand.list.takes(event) {
            if std::mem::take(&mut self.hand.over) {
                cx.notify();
            }
            return true;
        }
        let on = |place: &view::Gap, at: Pos| place.get().contains(&at);
        let pressed = match event {
            PlatformInput::MouseDown(e) => (e.button == MouseButton::Left).then_some(e.position),
            PlatformInput::Touch(e) => (e.phase == TouchPhase::Started).then_some(e.position),
            _ => None,
        };
        if let Some(at) = pressed {
            if on(&self.hand.chip, at) {
                self.hand.listed = !self.hand.listed;
            } else if on(&self.hand.switch, at) {
                self.took_back(window, cx);
            } else {
                self.hand.beat = Some(Instant::now());
            }
            cx.notify();
            return false;
        }
        match event {
            PlatformInput::MouseMove(e) => {
                let over = on(&self.hand.switch, e.position);
                if std::mem::replace(&mut self.hand.over, over) != over {
                    cx.notify();
                }
            }
            PlatformInput::MouseDown(_) | PlatformInput::KeyDown(_) | PlatformInput::Scroll(_) => {
                self.hand.beat = Some(Instant::now());
                cx.notify();
            }
            _ => {}
        }
        false
    }

    fn took_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(guest) = self.hand.holder else {
            return;
        };
        self.take(window, cx);
        self.hand.news(guest, News::Lost);
    }

    pub(super) fn switch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = self
            .hand
            .next(self.front.entity_id())
            .filter(|_| self.hand.holder.is_none());
        if let Some(guest) = next.map(|seat| seat.id) {
            self.give(guest, window, cx);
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
        if self.hand.queue.next(owner).is_none()
            && let Some(seat) = self.hand.seat_mut(guest)
        {
            seat.held = false;
        }
        if active {
            self.mark(owner, cx);
            self.play(window, cx);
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

    fn go(&mut self, guest: usize, window: &mut Window, cx: &mut Context<Self>) -> Answer {
        let owner = Owner {
            desk: self.know(cx)?,
            guest,
        };
        self.mark(owner, cx);
        if !self.hand.queue.agree(owner) {
            return Err(self.hand.queue.show(owner));
        }
        if self.hand.holder != Some(guest) {
            return said(format!(
                "{USER_HAS} Your queue plays when they hand it over."
            ));
        }
        if let Some(seat) = self.hand.seat_mut(guest) {
            seat.held = false;
        }
        self.play(window, cx);
        said(match self.hand.queue.next(owner) {
            Some(_) => "It plays. `wait` tells you when it is done.",
            None => "Your queue is empty.",
        })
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
                Err(Stop::Halt) => Err("Your pointer went on to something newer.".into()),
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
            .sight(Owner { desk, guest }, vec![], [true, false], cx)
            .read(&step)?;
        let Deed::Point { at, say } = deed else {
            return Err("There is nothing to point at.".into());
        };
        let editor = self.front.read(cx);
        let seen = editor.spot_seen(&at);
        let window = super::placement::window(window.viewport_size());
        if !seen.is_some_and(|at| window.contains(&at)) || !editor.shows_cards(cx) {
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
            heard: Instant::now(),
            held: false,
            silent: false,
            news: None,
        });
        self.show_controls(cx);
        self.rest_pointer(guest.id, 1600, window, cx);
    }

    fn part(&mut self, guest: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.hand.holder == Some(guest) {
            self.take(window, cx);
        }
        self.hand
            .queue
            .stop(|owner| owner.guest == guest, "It was called back.");
        self.hand.memory.retain(|owner, _| owner.guest != guest);
        self.hand.choice.take_if(|owner| owner.guest == guest);
        self.hand.seats.retain(|seat| seat.id != guest);
        self.show_controls(cx);
        if self.hand.seats.is_empty() {
            self.hand.listed = false;
        }
        cx.notify();
    }

    fn call(
        &mut self,
        guest: usize,
        tool: &str,
        with: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<Answer> {
        if let Some(seat) = self.hand.seat_mut(guest) {
            seat.heard = Instant::now();
            seat.silent = false;
        }
        if self.front.read(cx).visit.is_some() {
            return Task::ready(Err(WATCHING.into()));
        }
        Task::ready(match tool {
            "look" => self.look(guest, text(&with, "at").as_deref(), window, cx),
            "find" => match text(&with, "what") {
                Some(what) => said(self.front.read(cx).found(&what)),
                None => Err("Say `what` to look for.".into()),
            },
            "point" => return self.point_out(guest, &with, window, cx),
            "queue" => self.edit_queue(guest, with, window, cx),
            "go" => self.go(guest, window, cx),
            "give_back" => {
                let had = self.hand.holder == Some(guest);
                if had {
                    self.take(window, cx);
                }
                if let Some(say) = text(&with, "say") {
                    let wait = 3000 + 2 * reading(&say);
                    if let Some(seat) = self.hand.seat_mut(guest) {
                        seat.pointer.says = Some(say);
                        seat.pointer.home = false;
                    }
                    self.rest_pointer(guest, wait, window, cx);
                }
                match had {
                    true => said(format!("{USER_HAS} {}", self.hand.queue.size(guest))),
                    false => said(USER_HAS),
                }
            }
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
        let order: Order = serde_json::from_value(with).map_err(|error| error.to_string())?;
        let task = order.task.trim().trim_end_matches('.');
        let long = task.chars().count();
        if !(3..=LONGEST).contains(&long) {
            return Err(format!(
                "`task` goes on after “{} wants to”: write 3 to {LONGEST} letters, this has {long}.",
                self.hand.seat(guest).map_or("Claude", |seat| &seat.name)
            ));
        }
        if order.steps.is_empty() || order.steps.len() > STEPS {
            return Err(format!("Send 1 to {STEPS} steps at once."));
        }
        let task = task.to_owned();
        let owner = Owner {
            desk: self.know(cx)?,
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
        self.mark(owner, cx);
        if let Some(seat) = self.hand.seat_mut(guest) {
            seat.heard = Instant::now();
            seat.silent = false;
        }
        if !self.hand.memory.contains_key(&owner) {
            self.learnt(owner, cx);
        }
        self.play(window, cx);
        cx.notify();
        Ok(())
    }

    fn recall(&mut self, batch: &str, cx: &mut Context<Self>) {
        self.hand.queue.recall(batch);
        cx.notify();
    }

    fn idle(&self, guest: usize) -> bool {
        self.hand.holder != Some(guest) && self.hand.queue.all(guest).next().is_none()
    }

    fn stage(&mut self, batch: &str, _: &mut Context<Self>) -> Option<Stage> {
        if let Some(answer) = self.hand.queue.ended(batch) {
            return Some(Stage::Ended(answer));
        }
        let own = self.hand.queue.batches.iter().find(|own| own.id == batch)?;
        if own.owner.desk != self.front.entity_id() || self.at_home() {
            return Some(Stage::Waits("Its project is not in front.".into()));
        }
        let seat = self.hand.seat(own.owner.guest)?;
        Some(match self.hand.holder {
            Some(holder) if holder == own.owner.guest && !seat.held => {
                Stage::Plays(self.hand.queue.progress(batch)?)
            }
            Some(holder) if holder == own.owner.guest => {
                Stage::Waits("You have control; put the queue right, then say `go`.".into())
            }
            Some(_) => Stage::Waits("Another AI has control.".into()),
            None => Stage::Waits(USER_HAS.into()),
        })
    }

    fn news(&mut self, guest: usize, _: &mut Context<Self>) -> Option<Answer> {
        let holds = self.hand.holder == Some(guest);
        let seat = self.hand.seat(guest)?;
        let (news, held) = (seat.news, seat.held);
        let queued = self.hand.queue.next(self.owner(guest)).is_some();
        let waits = match holds {
            true => queued && !held,
            false => self.hand.queue.passed(self.owner(guest)),
        };
        if waits || news.is_none() && !self.hand.queue.untold(guest) {
            return None;
        }
        let mut lines = self.hand.queue.results(guest);
        let seat = self.hand.seat_mut(guest)?;
        seat.news = None;
        if news == Some(News::Got) {
            let owner = self.owner(guest);
            let changed = std::mem::take(&mut self.hand.memory.entry(owner).or_default().changed);
            let changed = match changed.is_empty() {
                true => "Nothing changed since you last looked.".into(),
                false => format!("Changed since you last looked: {}.", changed.join("; ")),
            };
            lines.insert(0, format!("You have control. {changed}"));
        } else if news.is_some() {
            lines.extend(self.hand.queue.begun(guest));
        }
        match news {
            Some(News::Got | News::Stopped) if held => lines.push(format!(
                "Your queue waits, because something it was meant for has changed. Put it right with `queue`, or leave it as it is, then say `go`.\n{}",
                self.hand.queue.show(self.owner(guest))
            )),
            Some(News::Lost) => lines.push(format!(
                "The user took control back. {} Ask them before you go on.",
                self.hand.queue.size(guest)
            )),
            Some(News::Left) => lines.push(format!(
                "The user has control again, because nothing came from you for a while. {}",
                self.hand.queue.size(guest)
            )),
            _ if holds && !queued => {
                lines.push("Your queue is empty. Go on, or `give_back` control.".into());
            }
            _ => {}
        }
        Some(said(lines.join("\n\n")))
    }

    fn stands(&mut self, guest: usize, _: &mut Context<Self>) -> String {
        let queued = self.hand.queue.size(guest);
        let who = match self.hand.holder {
            Some(holder) if holder == guest => "You have control.",
            Some(_) => "Another AI has control.",
            None => USER_HAS,
        };
        format!("{who} {queued}")
    }

    fn listens(&mut self, guest: usize, listens: bool, cx: &mut Context<Self>) {
        if let Some(seat) = self.hand.seat_mut(guest) {
            seat.listens = listens;
            seat.silent = false;
            seat.heard = Instant::now();
            cx.notify();
        }
    }

    fn place(&self, name: &str, _: &Window, cx: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let desk = self.desk(cx).ok()?;
        self.front.read(cx).shows_cards(cx).then_some(())?;
        let names = self.hand.names.get(&desk)?;
        let card = name.split('.').next().unwrap_or(name);
        let id = names.find(name).or_else(|| names.find(card))?;
        self.front.read(cx).card_seen(id)
    }
}
