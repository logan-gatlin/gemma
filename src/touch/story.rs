use super::{CODE, HANGS, LIMITS, PROJECT, STEP};
use gemma::touch::{Beat, Did, Name, What};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

const MEMORY: Duration = Duration::from_secs(30);
const PATIENCE: Duration = Duration::from_secs(20);
const RECENT: usize = 64;
const SURE: f64 = 1000.;
const QUIET: Duration = Duration::from_millis(300);
const BLIND: Duration = Duration::from_secs(1);
const BRIEF: Duration = Duration::from_millis(20);
const FLIGHT: Duration = Duration::from_millis(100);
const ENDLESS: Duration = Duration::from_secs(60);

const IDLE: &str = "main thread idle";
const SCREEN: &str = "waiting for the screen";
const UNNAMED: &str = "main thread: work without a name";
const BETWEEN: &str = "between two rounds to the engine";
const ELSEWHERE: &str = "the engine starts, loads and compiles";
const UNEXPLAINED: &str = "unexplained";
const CARD: &str = "waiting for the graphics card";
const REST: &str = "the engine thread between its rounds";
const WAY: &str = "the picture on its way to the screen";
const ARRIVES: &str = "the event on its way";

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub part: String,
    pub ms: f64,
    pub times: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ran {
    pub stage: String,
    pub node: String,
    pub ms: f64,
    pub times: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Use,
    Start,
    Lost,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slow {
    #[serde(skip, default = "Instant::now")]
    pub start: Instant,
    #[serde(skip, default = "Instant::now")]
    pub at: Instant,
    pub gesture: String,
    pub verb: String,
    pub node: String,
    pub control: String,
    pub held: String,
    pub guest: bool,
    pub kind: Kind,
    pub finished: bool,
    pub lit: bool,
    pub hand: Option<f64>,
    pub picture: Option<f64>,
    pub whole: Option<f64>,
    pub chain: Vec<Part>,
    pub ran: Vec<Ran>,
}

impl Slow {
    pub fn said(&self, title: impl Fn(&str) -> String) -> String {
        let mut said = match (&*self.verb, &*self.gesture) {
            ("", "wheel") => "turned the wheel",
            ("", "key") => "pressed a key",
            ("", "press") => "pressed",
            ("", "release") => "let go",
            ("", "move") => "dragged",
            ("", "pinch") => "pinched",
            ("", "hover") => "moved the pointer",
            ("", gesture) => gesture,
            (verb, _) => verb,
        }
        .to_owned();
        if self.whole.is_some() && !self.control.is_empty() {
            said = format!("{said} during “{}”", self.control);
            if !self.node.is_empty() {
                said.push_str(" on");
            }
        } else if !self.control.is_empty() {
            said = format!("{said} {}", self.control);
            if !self.node.is_empty() {
                said.push_str(" on");
            }
        }
        if !self.node.is_empty() {
            said = format!("{said} {}", title(&self.node));
        }
        if self.guest && self.verb != STEP {
            said.push_str(", by an AI");
        }
        if !self.held.is_empty() {
            said = format!("{said}, held up by {}", title(&self.held));
        }
        said
    }

    fn holder(&self) -> String {
        let most = self.ran.first();
        most.filter(|most| most.ms > self.longest() / 2.)
            .map(|most| most.node.clone())
            .unwrap_or_default()
    }

    pub fn longest(&self) -> f64 {
        if self.kind == Kind::Lost {
            return 0.;
        }
        let times = [self.hand, self.picture, self.whole];
        times.into_iter().flatten().fold(0., f64::max)
    }
}

pub enum Happening {
    Touch(Slow),
    Stuck(Slow),
    Gap(Slow),
    Tick(Slow),
    Job(Slow),
    Lost(Slow),
}

impl Happening {
    pub fn slow(&self) -> &Slow {
        match self {
            Self::Touch(slow)
            | Self::Stuck(slow)
            | Self::Gap(slow)
            | Self::Tick(slow)
            | Self::Job(slow)
            | Self::Lost(slow) => slow,
        }
    }
}

#[derive(Default)]
struct Lane(VecDeque<(Instant, &'static str)>);

impl Lane {
    fn set(&mut self, at: Instant, part: &'static str) {
        let at = match self.0.back() {
            Some((_, last)) if *last == part => return,
            Some((last, _)) => at.max(*last),
            None => at,
        };
        self.0.push_back((at, part));
    }

    fn forget(&mut self, before: Instant) {
        while self.0.get(1).is_some_and(|(at, _)| *at < before) {
            self.0.pop_front();
        }
    }

    fn between(
        &self,
        from: Instant,
        to: Instant,
    ) -> impl Iterator<Item = (&'static str, Duration)> {
        let first = self.0.partition_point(|(at, _)| *at <= from).max(1) - 1;
        let early = self.0.get(first).map_or(to, |(at, _)| *at).min(to);
        let before = early.saturating_duration_since(from);
        let parts = (first..self.0.len()).map_while(move |i| {
            let (at, part) = self.0[i];
            let end = self.0.get(i + 1).map_or(to, |(at, _)| *at).min(to);
            (at < to).then(|| (part, end.saturating_duration_since(at.max(from))))
        });
        [(UNEXPLAINED, before)]
            .into_iter()
            .chain(parts)
            .filter(|(_, time)| !time.is_zero())
    }
}

#[derive(Default)]
struct Chain(Vec<Part>);

impl Chain {
    fn add(&mut self, part: &str, time: Duration) {
        if let Some(known) = self.0.iter_mut().find(|known| known.part == part) {
            known.ms += ms(time);
            known.times += 1;
        } else {
            self.0.push(Part {
                part: part.into(),
                ms: ms(time),
                times: 1,
            });
        }
    }

    fn lane(&mut self, lane: &Lane, from: Instant, to: Instant) {
        for (part, time) in lane.between(from, to) {
            self.add(part, time);
        }
    }
}

#[derive(Clone)]
struct Open {
    touch: u64,
    gesture: &'static str,
    guest: bool,
    start: Instant,
    heard: Instant,
    handled: bool,
    dirty: bool,
    queued: Option<Instant>,
    did: Option<Did>,
    own: Option<Instant>,
    whole: Option<Instant>,
    framed: [bool; 2],
    hand: Option<Instant>,
    frame: u64,
    lit: Option<Instant>,
    told: bool,
}

struct Flight {
    frame: u64,
    at: Instant,
    done: Vec<Open>,
}

struct Job {
    name: &'static str,
    since: Instant,
    fronts: usize,
    ended: Option<Instant>,
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Sent,
    Engine,
    Handed,
    Painter,
    Answered,
}

#[derive(Default)]
pub struct Story {
    now: Option<Instant>,
    main: Lane,
    tale: Lane,
    stack: Vec<&'static str>,
    busy: Option<Instant>,
    dirty: bool,
    round: Option<(u64, Place)>,
    taken: Option<&'static str>,
    ask: Option<(Instant, &'static str)>,
    rested: Duration,
    open: VecDeque<Open>,
    recent: VecDeque<Open>,
    ran: VecDeque<(Instant, &'static str, Name, Duration)>,
    presented: Option<(Instant, bool)>,
    moving: bool,
    jobs: Vec<Job>,
    work: Lane,
    holds: Option<(Instant, &'static str, Name)>,
    flights: VecDeque<Flight>,
    blind: [bool; 3],
    wants: Option<Instant>,
    sees: Option<Instant>,
    drew: bool,
    told: [Option<Instant>; 2],
    pub happened: Vec<Happening>,
}

impl Story {
    fn begin(&mut self, at: Instant, part: &'static str) {
        if self.stack.is_empty() {
            self.busy = Some(at);
        }
        self.stack.push(part);
    }

    fn end(&mut self, at: Instant) {
        self.stack.pop();
        if self.stack.is_empty()
            && let Some(since) = self.busy.take()
            && ms(at - since.min(at)) > LIMITS.gap
        {
            self.tell(at);
            let stuck = self.moment("window did not answer", since, at);
            self.report(Happening::Stuck(stuck));
        }
    }

    fn report(&mut self, happening: Happening) {
        if !self.blind.contains(&true) {
            self.happened.push(happening);
        }
    }

    fn starts(&self) -> bool {
        !self.drew || self.jobs.iter().any(|job| job.name == PROJECT)
    }

    fn seen(&self, since: Instant) -> Instant {
        self.sees.map_or(since, |sees| sees.max(since))
    }

    pub fn see(&mut self, at: Instant, which: usize, sees: bool) {
        if self.blind[which] != sees {
            return;
        }
        self.blind[which] = !sees;
        self.wake(at);
    }

    fn returns(&mut self, at: Instant) {
        if self.blind[2] {
            self.blind[2] = false;
            self.sees = Some(at);
            self.presented = None;
        }
    }

    pub fn wake(&mut self, at: Instant) {
        self.sees = Some(at);
        self.open.clear();
        self.flights.clear();
        self.presented = None;
        self.told = [None; 2];
        self.wants = None;
    }

    fn moment(&self, verb: &str, from: Instant, to: Instant) -> Slow {
        let from = self.seen(from);
        let mut chain = Chain::default();
        chain.lane(&self.main, from, to);
        let last = self.open.back().or(self.recent.back());
        let last = last.filter(|open| open.start + PATIENCE / 20 > from);
        let did = last.and_then(|open| open.did);
        Slow {
            start: from,
            at: to,
            gesture: last.map_or("", |open| open.gesture).into(),
            verb: verb.into(),
            node: did.map(|did| did.node.to_string()).unwrap_or_default(),
            control: did.map(|did| did.verb.to_owned()).unwrap_or_default(),
            held: String::new(),
            guest: last.is_some_and(|open| open.guest),
            kind: if self.starts() {
                Kind::Start
            } else {
                Kind::Use
            },
            finished: true,
            lit: false,
            hand: None,
            picture: None,
            whole: Some(ms(to - from.min(to))),
            chain: chain.0,
            ran: self.ran(from, to),
        }
    }

    fn ran(&self, from: Instant, to: Instant) -> Vec<Ran> {
        let mut all: Vec<Ran> = vec![];
        let held = self
            .holds
            .iter()
            .map(|(since, stage, node)| (to, *stage, *node, to.saturating_duration_since(*since)));
        for (at, stage, node, time) in self.ran.iter().copied().chain(held) {
            if at < from || at > to {
                continue;
            }
            let same = |ran: &&mut Ran| ran.stage == stage && ran.node == node.as_str();
            if let Some(known) = all.iter_mut().find(same) {
                known.ms += ms(time);
                known.times += 1;
            } else {
                all.push(Ran {
                    stage: stage.into(),
                    node: node.to_string(),
                    ms: ms(time),
                    times: 1,
                });
            }
        }
        all.sort_by(|a, b| b.ms.total_cmp(&a.ms));
        all.truncate(12);
        all
    }

    fn engine(&self) -> Option<&'static str> {
        self.ask.map(|(_, what)| what).or(self.taken)
    }

    fn tell(&mut self, at: Instant) {
        let idle = if self.dirty { SCREEN } else { IDLE };
        let main = self.stack.last().copied().unwrap_or(idle);
        self.main.set(at, main);
        let tale = match self.round {
            Some((_, Place::Sent)) => self.engine().unwrap_or(UNEXPLAINED),
            Some((_, Place::Engine)) => self.engine().unwrap_or("engine thread"),
            Some((_, Place::Handed)) => "waiting for the previous cards",
            Some((_, Place::Painter)) => "copying the cards",
            _ if main == IDLE => BETWEEN,
            Some((_, Place::Answered)) if self.stack.is_empty() => "the answer on its way",
            _ => main,
        };
        self.tale.set(at, tale);
        self.work.set(at, self.engine().unwrap_or(REST));
    }

    fn find(&mut self, touch: u64) -> Option<&mut Open> {
        self.open.iter_mut().rev().find(|open| open.touch == touch)
    }

    pub fn hear(&mut self, Beat { at, what }: Beat) {
        let at = self.now.map_or(at, |now| at.max(now));
        self.now = Some(at);
        match what {
            What::Hand {
                touch,
                gesture,
                age,
                guest,
            } => {
                self.begin(at, "main thread: input");
                self.returns(at);
                if touch > 0 {
                    self.open.push_back(Open {
                        touch,
                        gesture,
                        guest,
                        start: at.checked_sub(age).unwrap_or(at),
                        heard: at,
                        handled: false,
                        dirty: false,
                        queued: None,
                        did: None,
                        own: None,
                        whole: None,
                        framed: [false; 2],
                        hand: None,
                        frame: 0,
                        lit: None,
                        told: false,
                    });
                }
            }
            What::Handled(dirty) => {
                self.dirty |= dirty;
                self.end(at);
                if let Some(open) = self.open.iter_mut().rev().find(|open| !open.handled) {
                    open.handled = true;
                    open.dirty = dirty;
                    if !dirty && open.queued.is_none() {
                        let touch = open.touch;
                        self.close(touch);
                    }
                }
            }
            What::Does(did) => {
                for open in &mut self.open {
                    open.did.get_or_insert(did);
                }
            }
            What::Reply(name) => self.begin(at, name),
            What::Done => {
                if self.round.is_some_and(|(_, at)| at == Place::Answered) {
                    self.round = None;
                }
                self.end(at);
            }
            What::Drawing => {
                if let Some((since, part)) = self.main.0.back_mut()
                    && *part == IDLE
                    && at.saturating_duration_since(*since) < QUIET / 3
                {
                    *part = SCREEN;
                }
                self.begin(at, "main thread: build the frame");
                self.wants = None;
                self.returns(at);
                for open in self.open.iter_mut().filter(|open| open.handled) {
                    let own = open.queued.is_none() || open.own.is_some();
                    open.framed[0] |= own && (open.dirty || open.queued.is_some());
                    open.framed[1] |= open.whole.is_some();
                }
            }
            What::Built(moving) => {
                self.dirty = false;
                self.moving = moving;
                self.end(at);
            }
            What::Presenting => self.begin(at, "main thread: hand the frame over"),
            What::Presented(frame, waits) => {
                self.end(at);
                self.presented(at, frame, waits);
            }
            What::Lit(frame, lit) => self.land(frame, Some(lit)),
            What::Seen(sees) => self.see(at, 0, sees),
            What::Front => {
                self.open.retain(|open| open.queued.is_none());
                (self.round, self.ask, self.taken, self.holds) = (None, None, None, None);
                self.presented = None;
                self.jobs.retain_mut(|job| {
                    job.fronts += 1;
                    job.fronts < 2
                });
            }
            What::Holds(stage, name) => {
                if self.ask.is_some()
                    && self
                        .holds
                        .is_none_or(|(_, was, old)| (was, old) != (stage, name))
                {
                    self.holds = Some((at, stage, name));
                }
            }
            What::Unchanged => {
                self.end(at);
                self.open
                    .retain(|open| !(open.framed[1] || open.framed[0] && open.queued.is_none()));
            }
            What::Failed => self.end(at),
            What::Alive(asked, dirty) => self.alive(asked, at, dirty),
            What::Queued(touch, did) => {
                if self.find(touch).is_none()
                    && let Some(at) = self.recent.iter().rposition(|open| open.touch == touch)
                    && let Some(open) = self.recent.remove(at)
                {
                    self.open.push_back(open);
                }
                if let Some(open) = self.find(touch) {
                    open.queued.get_or_insert(at);
                    open.did = Some(did);
                }
            }
            What::Sent(round, _) => self.round = Some((round, Place::Sent)),
            What::Shown { touch, own, whole } => {
                for open in &mut self.open {
                    if open.queued.is_some() && open.touch <= touch {
                        if own || whole {
                            open.own.get_or_insert(at);
                        }
                        if whole {
                            open.whole.get_or_insert(at);
                        }
                    }
                }
            }
            What::Taken(round, what) => {
                self.taken = Some(what);
                self.place(round, Place::Engine);
            }
            What::Handed(round) => {
                self.taken = None;
                self.place(round, Place::Handed);
            }
            What::Painting(round) => self.place(round, Place::Painter),
            What::Answered(round) => {
                if self
                    .round
                    .is_some_and(|(now, at)| now == round && at == Place::Engine)
                {
                    self.taken = None;
                }
                self.place(round, Place::Answered);
            }
            What::Idle => self.taken = None,
            What::Ask(what) => {
                self.ask = Some((at, what));
                self.rested = Duration::ZERO;
            }
            What::Rested(time) => self.rested += time,
            What::Ran { stage, node, time } => {
                self.holds.take_if(|(_, _, held)| *held == node);
                self.ran.push_back((at, stage, node, time));
            }
            What::Told => {
                if let Some((since, what)) = self.ask.take() {
                    if self.told[1].take() == Some(since) {
                        let hung = self.hung(since, at, what);
                        self.report(Happening::Stuck(hung));
                    }
                    let from = at.checked_sub(self.rested).unwrap_or(since).max(since);
                    for lane in [&mut self.tale, &mut self.work] {
                        if !self.rested.is_zero()
                            && lane.0.back().is_some_and(|(_, part)| *part == what)
                        {
                            lane.set(from, CARD);
                        }
                    }
                }
                if let Some((since, stage, node)) = self.holds.take() {
                    let time = at.saturating_duration_since(since);
                    self.ran.push_back((at, stage, node, time));
                }
            }
            What::Tick(late) => {
                let from = self.seen(at.checked_sub(late).unwrap_or(at));
                if ms(at.saturating_duration_since(from)) > LIMITS.gap && !self.starts() {
                    let mut tick = self.moment("a tick came late", from, at);
                    let mut chain = Chain::default();
                    chain.lane(&self.work, from, at);
                    tick.chain = chain.0;
                    tick.held = tick.holder();
                    self.report(Happening::Tick(tick));
                }
            }
            What::Begin(name) => {
                self.jobs.retain(|job| job.name != name);
                self.jobs.push(Job {
                    name,
                    since: at,
                    fronts: 0,
                    ended: None,
                });
            }
            What::Forget(name) => self.jobs.retain(|job| job.name != name),
            What::Finish(name) => {
                if let Some(job) = self.jobs.iter_mut().find(|job| job.name == name) {
                    job.ended = Some(at);
                    if name != PROJECT {
                        self.finish(name, at, true);
                    }
                }
            }
        }
        self.tell(at);
    }

    fn finish(&mut self, name: &'static str, at: Instant, finished: bool) {
        let Some(i) = self.jobs.iter().position(|job| job.name == name) else {
            return;
        };
        let since = self.seen(self.jobs[i].since);
        let mut slow = self.moment(name, since, at);
        let mut chain = Chain::default();
        chain.lane(&self.tale, since, at);
        slow.chain = chain.0;
        for part in &mut slow.chain {
            if part.part == BETWEEN && name != STEP {
                part.part = ELSEWHERE.into();
            }
        }
        if matches!(name, PROJECT | CODE) {
            (slow.node, slow.control) = Default::default();
        }
        slow.finished = finished;
        self.jobs.swap_remove(i);
        self.report(Happening::Job(slow));
    }

    fn hung(&self, since: Instant, at: Instant, what: &str) -> Slow {
        let mut hung = self.moment(HANGS, since, at);
        hung.held = self
            .holds
            .map_or_else(
                || hung.ran.first().map(|ran| ran.node.clone()),
                |(_, _, node)| Some(node.to_string()),
            )
            .unwrap_or_default();
        hung.chain = vec![Part {
            part: what.into(),
            ms: hung.longest(),
            times: 1,
        }];
        hung
    }

    fn land(&mut self, frame: u64, lit: Option<Instant>) {
        let soon =
            |since: Instant| lit.filter(|lit| lit.saturating_duration_since(since) <= FLIGHT);
        let hit = |open: &mut Open| {
            if let Some(hand) = open.hand
                && open.frame <= frame
                && open.lit.is_none()
            {
                open.lit = soon(hand);
            }
        };
        self.open.iter_mut().for_each(hit);
        while let Some(mut flight) = self.flights.pop_front_if(|flight| flight.frame <= frame) {
            flight.done.iter_mut().for_each(hit);
            for open in flight.done {
                let slow = self.finished(&open, flight.at, soon(flight.at));
                self.report(Happening::Touch(slow));
            }
        }
    }

    fn place(&mut self, round: u64, to: Place) {
        if let Some((now, place)) = &mut self.round
            && *now == round
        {
            *place = to;
        }
    }

    fn close(&mut self, touch: u64) -> Option<Open> {
        let at = self.open.iter().rposition(|open| open.touch == touch)?;
        let open = self.open.remove(at)?;
        if self.recent.len() == RECENT {
            self.recent.pop_front();
        }
        self.recent.push_back(open.clone());
        Some(open)
    }

    fn presented(&mut self, at: Instant, frame: u64, waits: bool) {
        self.tell(at);
        let ended = |job: &Job| job.name == PROJECT && job.ended.is_some();
        if self.jobs.iter().any(ended) {
            self.finish(PROJECT, at, true);
        }
        self.drew = true;
        if let Some((last, true)) = self.presented {
            let mut worked = Duration::ZERO;
            let (mut from, mut end) = (last, last);
            for (part, time) in self.main.between(last, at) {
                end += time;
                if part == IDLE && time > BRIEF {
                    (from, worked) = (end, Duration::ZERO);
                } else if part != SCREEN && part != IDLE {
                    worked += time;
                }
            }
            if ms(worked) > LIMITS.gap && !self.starts() {
                let gap = self.moment("a gap between two pictures", from, at);
                self.report(Happening::Gap(gap));
            }
        }
        let mut moving = self.moving;
        let mut done = vec![];
        for open in &mut self.open {
            if open.framed[0] {
                if open.hand.is_none() {
                    (open.hand, open.frame) = (Some(at), frame);
                }
                moving |= open.gesture == "move";
            }
            if open.framed[0] && open.queued.is_none() || open.framed[1] {
                done.push(open.touch);
            }
        }
        self.presented = Some((at, moving));
        let done: Vec<_> = done
            .into_iter()
            .filter_map(|touch| self.close(touch))
            .collect();
        if waits {
            self.flights.push_back(Flight { frame, at, done });
        } else {
            for open in done {
                let slow = self.finished(&open, at, None);
                self.report(Happening::Touch(slow));
            }
        }
    }

    fn finished(&self, open: &Open, end: Instant, lit: Option<Instant>) -> Slow {
        let mut chain = Chain::default();
        for (part, time) in self.main.between(open.start, open.heard) {
            chain.add(if part == IDLE { ARRIVES } else { part }, time);
        }
        let queued = open.queued.unwrap_or(end).max(open.heard);
        let shown = open.whole.unwrap_or(end).max(queued);
        chain.lane(&self.main, open.heard, queued);
        chain.lane(&self.tale, queued, shown);
        chain.lane(&self.main, shown, end);
        let lit = lit.map(|lit| lit.max(end));
        if let Some(lit) = lit {
            chain.add(WAY, lit - end);
        }
        let since = |at: Instant| ms(at.saturating_duration_since(open.start));
        let did = open.did.unwrap_or(Did::new("", "", ""));
        let mut slow = Slow {
            start: open.start,
            at: end,
            gesture: open.gesture.into(),
            verb: did.verb.into(),
            node: did.node.to_string(),
            control: did.part.to_string(),
            held: String::new(),
            guest: open.guest,
            kind: if self.starts() {
                Kind::Start
            } else {
                Kind::Use
            },
            finished: true,
            lit: lit.is_some(),
            hand: open
                .hand
                .map(|hand| since(open.lit.unwrap_or(hand).max(hand))),
            picture: open.queued.map(|_| since(lit.unwrap_or(end))),
            whole: None,
            chain: chain.0,
            ran: self.ran(open.start, end),
        };
        slow.held = slow.holder();
        slow
    }

    fn alive(&mut self, asked: Instant, at: Instant, dirty: bool) {
        if self.stack.is_empty() {
            self.dirty = dirty;
        }
        if dirty {
            let wants = *self.wants.get_or_insert(at);
            if at.saturating_duration_since(wants) > BLIND {
                self.see(at, 2, false);
            }
        } else {
            self.wants = None;
            let old = |since: Option<Instant>| {
                since.is_some_and(|since| at.saturating_duration_since(since) > QUIET)
            };
            self.open.retain(|open| {
                let over = if open.queued.is_some() {
                    old(open.whole)
                } else {
                    open.handled && old(Some(open.heard))
                };
                !over
            });
        }
        let asked = self.seen(asked);
        if ms(at.saturating_duration_since(asked)) <= LIMITS.gap {
            return;
        }
        let quiet = |part| part == IDLE || part == SCREEN;
        let parts = self.main.between(asked, at);
        let hidden: Duration = parts
            .filter(|(part, _)| quiet(*part))
            .map(|(_, time)| time)
            .sum();
        if ms(hidden) > LIMITS.gap {
            let mut stuck = self.moment("window did not answer", asked, at);
            for part in &mut stuck.chain {
                if part.part == IDLE || part.part == SCREEN {
                    part.part = UNNAMED.into();
                }
            }
            self.report(Happening::Stuck(stuck));
        }
    }

    pub fn pass(&mut self, now: Instant, lost: u64) {
        if lost > 0 {
            *self = Self {
                happened: std::mem::take(&mut self.happened),
                blind: self.blind,
                drew: self.drew,
                ..Self::default()
            };
            return;
        }
        self.hangs(now);
        let late = |flight: &mut Flight| now.saturating_duration_since(flight.at) > FLIGHT;
        if let Some(flight) = self.flights.front_mut()
            && late(flight)
        {
            let frame = flight.frame;
            self.land(frame, None);
        }
        let over = self.jobs.iter().find(|job| {
            let wait = job.ended.map_or(ENDLESS, |_| QUIET);
            now.saturating_duration_since(job.ended.unwrap_or(job.since)) > wait
        });
        if let Some((name, ended)) = over.map(|job| (job.name, job.ended)) {
            self.finish(name, ended.unwrap_or(now), ended.is_some());
        }
        while let Some(open) = self
            .open
            .pop_front_if(|open| now.saturating_duration_since(open.start) > PATIENCE)
        {
            if open.queued.is_some() {
                let mut slow = self.finished(&open, now, None);
                (slow.kind, slow.finished, slow.picture) = (Kind::Lost, false, None);
                self.report(Happening::Lost(slow));
            }
        }
        if let Some(before) = now.checked_sub(MEMORY) {
            self.main.forget(before);
            self.tale.forget(before);
            self.work.forget(before);
            while self.ran.front().is_some_and(|(at, ..)| *at < before) {
                self.ran.pop_front();
            }
        }
    }

    fn hangs(&mut self, now: Instant) {
        self.tell(now);
        let long = |since: Instant, most: f64| ms(now.saturating_duration_since(since)) > most;
        if let Some(since) = self.busy
            && long(self.seen(since), SURE)
            && self.told[0] != Some(since)
        {
            self.told[0] = Some(since);
            let mut stuck = self.moment("window did not answer", since, now);
            stuck.finished = false;
            self.report(Happening::Stuck(stuck));
        }
        if let Some((since, what)) = self.ask
            && matches!(what, "engine: tick" | "engine: cards" | "engine: control")
            && long(self.seen(since), LIMITS.silent)
            && self.told[1] != Some(since)
        {
            self.told[1] = Some(since);
            let mut hung = self.hung(since, now, what);
            hung.finished = false;
            self.report(Happening::Stuck(hung));
        }
        let works = self.ask.is_some() || self.busy.is_some() || self.taken.is_some();
        let waits: Vec<_> = self
            .open
            .iter_mut()
            .filter(|open| works && open.queued.is_some() && !open.told && long(open.start, SURE))
            .map(|open| {
                open.told = true;
                open.clone()
            })
            .collect();
        if let Some(open) = waits.first() {
            let mut slow = self.finished(open, now, None);
            slow.finished = false;
            if let Some((_, _, node)) = self.holds {
                slow.held = node.to_string();
            }
            self.report(Happening::Touch(slow));
        }
    }

    pub fn waits(&self) -> usize {
        let open = self.open.iter().filter(|open| open.queued.is_some());
        let done = self.flights.iter().map(|flight| flight.done.len());
        open.count() + done.sum::<usize>()
    }

    pub fn rests(&self) -> bool {
        self.stack.is_empty()
            && (!self.dirty || self.blind.contains(&true))
            && self.flights.is_empty()
            && self.jobs.is_empty()
            && self.open.is_empty()
            && self.ask.is_none()
            && self.round.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_knob_counts_until_its_last_picture_and_the_chain_has_no_hole() {
        let start = Instant::now();
        let did = Did::new("turned", "cube", "rotation");
        let mut story = Story::default();
        let beats = [
            (
                0,
                What::Hand {
                    touch: 1,
                    gesture: "move",
                    age: Duration::from_millis(4),
                    guest: false,
                },
            ),
            (1, What::Queued(1, did)),
            (1, What::Sent(1, "change")),
            (2, What::Handled(true)),
            (3, What::Taken(1, "engine thread: change")),
            (4, What::Ask("engine: cards")),
            (60, What::Rested(Duration::from_millis(30))),
            (60, What::Told),
            (61, What::Handed(1)),
            (62, What::Painting(1)),
            (70, What::Answered(1)),
            (71, What::Reply("main thread: take in the cards")),
            (
                72,
                What::Shown {
                    touch: 1,
                    own: true,
                    whole: false,
                },
            ),
            (73, What::Done),
            (74, What::Drawing),
            (76, What::Built(false)),
            (76, What::Presenting),
            (78, What::Presented(0, false)),
            (
                90,
                What::Shown {
                    touch: 1,
                    own: true,
                    whole: true,
                },
            ),
            (91, What::Drawing),
            (92, What::Built(false)),
            (92, What::Presenting),
            (96, What::Presented(0, false)),
        ];
        for (at, what) in beats {
            let at = start + Duration::from_millis(at);
            story.hear(Beat { at, what });
        }
        let [Happening::Touch(slow)] = &story.happened[..] else {
            panic!("{} things happened", story.happened.len())
        };
        assert_eq!((slow.hand, slow.picture), (Some(82.), Some(100.)));
        let whole: f64 = slow.chain.iter().map(|part| part.ms).sum();
        assert!((whole - 100.).abs() < 0.01, "{:?}", slow.chain);
        let card = slow.chain.iter().find(|part| part.part == CARD);
        assert_eq!(card.map(|part| part.ms), Some(30.));
    }
}
