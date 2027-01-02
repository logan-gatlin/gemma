mod arrange;
mod canvas;
mod files;
mod projects;

use super::{
    super::{
        BAR, Drag, Editor, Pos, Socket, WireSource,
        controls::Target,
        history::Way,
        placement, pos,
        projects::Target as Folder,
        tabs::Tabs,
        view::{Asks, Petal, Sought},
    },
    Seat,
    grasp::{Aim, Grasp, Handle, Hold, pushed, same},
    names::Side,
    project::Choice,
    proof::Sign,
    scene::Facts,
    slots::Slot,
    step::{Beside, Deed, Menu, Of, Spot, Whom, file_path, told},
    wrist::{Beat, How, Stroke, Wrist, slow},
};
use crate::{editor::motion, settings};
use futures::{channel::oneshot, future::select};
use gemma::{Aimed, Connection, Endpoint};
use gpui::{
    AsyncWindowContext, Bounds, Context, KeyUpEvent, Keystroke, Modifiers, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, WeakEntity, Window, px,
};
use serde_json::Value;
use std::{
    sync::mpsc::{Receiver, TryRecvError},
    time::{Duration, Instant},
};

const LATE: Duration = Duration::from_millis(60);
const HOLD: u64 = 60;
const PAPER: f32 = 60.;
const PETAL: f32 = 40.;
const TILE: f32 = 60.;
const SOCKET: f32 = 14.;
const CABLE: f32 = 12.;
const SIGN: f32 = 30.;
const HEADER: f32 = 24.;
const MOVES: usize = 60;
const NEARER: f64 = 0.995;
const TREMBLE: f64 = 3.5;
const STAY: u64 = 230;
const AGAIN: u64 = 90;
const STRIDE: Duration = Duration::from_millis(50);
const RESTS: Duration = Duration::from_millis(140);
const SOON: Duration = Duration::from_secs(5);
const LONG: Duration = Duration::from_secs(20);
pub(super) const GLIDES: Duration = Duration::from_millis(400);
const MOVING: Duration = Duration::from_millis(1500);

pub enum Stop {
    Halt,
    Resized,
    Fails(String),
    Late(&'static str),
    Slipped,
}

const SLIPPED: &str = "It moved away or was replaced before I could press it. Nothing was pressed.";

#[derive(Clone)]
pub(in crate::editor) enum MenuOf {
    Of(Of),
    Project(Folder),
}

#[derive(Clone)]
enum Mark {
    Card(String),
    Slotted(String),
    Part(String, Grasp),
    Socket(Socket),
    Cable(Connection),
    Tile(String),
    Copy(String),
    Petal(MenuOf, String),
    Project(Folder),
    Folder(usize),
    Tab(usize, Option<Choice>),
}

type Does<T> = Result<T, Stop>;

fn fails<T>(why: impl Into<String>) -> Does<T> {
    Err(Stop::Fails(why.into()))
}

#[derive(Clone, Copy)]
pub enum Term {
    Turn(usize),
    Round(usize),
}

pub struct Player {
    tabs: WeakEntity<Tabs>,
    waiting_frame: std::rc::Rc<std::cell::Cell<Option<Instant>>>,
    cx: AsyncWindowContext,
    guest: usize,
    term: Term,
    step: Option<String>,
    slow: f32,
    clicks: usize,
    shift: bool,
    light: bool,
    aiming: Option<gpui::Size<Pixels>>,
    mark: Option<Mark>,
    menu: Option<MenuOf>,
}

pub fn reading(text: &str) -> u64 {
    (1200 + 55 * text.chars().count() as u64).min(7000)
}

impl Player {
    pub fn new(tabs: WeakEntity<Tabs>, cx: &AsyncWindowContext, guest: usize, term: Term) -> Self {
        Self {
            waiting_frame: tabs
                .read_with(cx, |tabs, _| tabs.hand.waiting_frame.clone())
                .unwrap_or_default(),
            tabs,
            cx: cx.clone(),
            guest,
            term,
            step: None,
            slow: 1.,
            clicks: 1,
            shift: false,
            light: false,
            aiming: None,
            mark: None,
            menu: None,
        }
    }

    pub async fn run(mut self) {
        let guest = self.guest;
        let mut pace = 1.;
        for played in 0.. {
            let next = self.with(|tabs, cx| {
                let step = tabs.next_step(cx)?;
                Some((step, tabs.hand.queue.steps(tabs.owner(guest)).count()))
            });
            let Ok(Some((step, left))) = next else { break };
            self.step = Some(step.id);
            pace = slow(pace, played, left);
            self.slow = pace * settings::ai_hand_speed().slower();
            let done = match step.proof {
                Some(_) => self.proven().await,
                None => self.turn_to(&step.deed).await,
            };
            let _ = self.desk(|editor, window, cx| editor.stop_typing_path(window, cx));
            let id = self.step.take();
            let failed = match done {
                Ok(()) => continue,
                Err(Stop::Fails(why)) => id.zip(Some((why, false))),
                Err(Stop::Slipped) => id.zip(Some((SLIPPED.into(), false))),
                Err(Stop::Late(_)) if self.hidden() => id.zip(Some((
                    "The window is hidden and the control did not appear.".into(),
                    true,
                ))),
                Err(Stop::Late(why)) => id.zip(Some((why.into(), true))),
                Err(Stop::Halt | Stop::Resized) => None,
            };
            let reverting = matches!(self.desk(|editor, _, _| editor.worker.setting()), Ok(true));
            if self.free().and_then(|()| self.let_go()).is_err() {
                return;
            }
            if reverting
                && let Deed::Set { what, .. } = &step.deed
                && let Some(card) = &what.card.id
            {
                let _ = self
                    .engine(|editor, _| editor.worker.confirmed(card).then_some(()))
                    .await;
            }
            if let Some((step, (why, late))) = failed {
                let _ = self.tell(|tabs| tabs.hand.queue.fall(&step, &why, late));
            }
        }
        let rest = |tabs: &mut Tabs, window: &mut Window, cx: &mut Context<Tabs>| {
            tabs.rest(window, cx);
        };
        let _ = self
            .stands()
            .map(|()| self.tabs.update_in(&mut self.cx, rest));
    }

    fn plays(&self) -> bool {
        matches!(self.term, Term::Turn(_))
    }

    fn with<T>(&mut self, does: impl FnOnce(&mut Tabs, &mut Context<Tabs>) -> T) -> Does<T> {
        self.stands()?;
        let done = self.tabs.update(&mut self.cx, does);
        done.map_err(|_| Stop::Halt)
    }

    fn tell(&mut self, tell: impl FnOnce(&mut Tabs)) -> Does<()> {
        self.with(|tabs, cx| {
            tell(tabs);
            cx.notify();
        })
    }

    fn seat(&mut self, does: impl FnOnce(&mut Seat)) -> Does<()> {
        let guest = self.guest;
        self.tell(|tabs| tabs.hand.seat_mut(guest).map_or((), does))
    }

    fn land(&mut self, told: String) -> Does<()> {
        self.stands()?;
        match self.step.take() {
            Some(step) => self.with(|tabs, cx| tabs.landed(&step, told, cx)),
            None => Ok(()),
        }
    }

    fn pass(&mut self, sign: Sign) -> Does<()> {
        let step = self.step.clone().unwrap_or_default();
        self.with(|tabs, _| tabs.hand.queue.pass(&step, sign))
    }

    async fn proven(&mut self) -> Does<()> {
        let late = Instant::now() + LONG;
        while let Some(step) = self.step.clone() {
            self.frame().await?;
            let (proof, stays, waiting) = self.with(|tabs, cx| {
                let proof = tabs.prove(&step, cx);
                let queued = tabs.hand.queue.step_mut(&step);
                let stays = queued.is_some();
                (
                    proof,
                    stays,
                    queued.is_some_and(|step| {
                        let worker = &tabs.front.read(cx).worker;
                        step.writing().is_some() || worker.carries_out() || matches!(&step.deed, Deed::Set { what, .. }
                            if !worker.stopped() && what.card.id.as_deref().is_some_and(|id| !worker.confirmed(id)))
                    }),
                )
            })?;
            if !stays {
                self.step = None;
            }
            match proof {
                Some(proof) => return proof.map_err(Stop::Fails),
                None if !waiting && Instant::now() > late => {
                    return Err(Stop::Late("It took too long."));
                }
                None => {}
            }
        }
        Ok(())
    }

    async fn answer<T>(&mut self, answer: &Receiver<T>) -> Does<T> {
        loop {
            self.frame().await?;
            match answer.try_recv() {
                Ok(reply) => return Ok(reply),
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    return fails("The engine stopped before it could answer.");
                }
            }
        }
    }

    async fn check_values(&mut self) -> Does<()> {
        let step = self.step.clone().ok_or(Stop::Halt)?;
        let answer = self.with(|tabs, cx| {
            let (batch, _) = tabs.hand.queue.seat(&step)?;
            let batch = &tabs.hand.queue.batches[batch];
            if !batch.done.is_empty() || batch.steps.len() < 2 {
                return None;
            }
            let editor = tabs.front.read(cx);
            let mut checks = vec![];
            let deeds: Vec<_> = batch.steps.iter().map(|step| &step.deed).collect();
            for (at, queued) in batch.steps.iter().enumerate() {
                let Deed::Set { what, to } = &queued.deed else {
                    continue;
                };
                let Some(end) = what.end() else { continue };
                if what.key() == super::step::CODE
                    || tabs
                        .sight(batch.owner, &deeds[..at], cx)
                        .rewriting(&what.card)
                {
                    continue;
                }
                let goal = editor.goal(&end.node, &end.port, to);
                checks.push((at + 1, end, goal));
            }
            if checks.is_empty() {
                return None;
            }
            Some(editor.worker.ask(move |live| {
                for (at, end, goal) in checks {
                    let to = goal.map_err(|why| format!("Step {at}: {why}"))?;
                    let check = serde_json::json!({"to":to, "handles":[]});
                    let result = live
                        .aim(&end.node, &end.port, &check, None)
                        .map_err(|why| format!("Step {at}: {why}"))?;
                    if let Some(why) = result.refused {
                        return Err(format!("Step {at}: {why}"));
                    }
                }
                Ok(())
            }))
        })?;
        let Some(answer) = answer else { return Ok(()) };
        if let Err(why) = self.answer(&answer).await? {
            self.tell(|tabs| tabs.hand.queue.reject(&step, &why))?;
            return Err(Stop::Halt);
        }
        Ok(())
    }

    async fn turn_to(&mut self, deed: &Deed) -> Does<()> {
        self.check_values().await?;
        self.beat(Beat::Next).await?;
        self.tidy().await?;
        let _step = crate::touch::during(crate::touch::STEP);
        self.play(deed).await
    }

    fn free(&mut self) -> Does<()> {
        self.desk(|editor, window, cx| editor.hands_free(false, window, cx))
    }

    async fn dismiss(&mut self) -> Does<()> {
        self.hush()?;
        let sign = self.desk(|editor, _, cx| editor.close_sign(cx))?;
        let Some((at, button)) = sign else {
            return self.stroke("escape");
        };
        self.sweep(at).await?;
        if at.y <= px(BAR) || self.desk(|editor, _, cx| editor.close_sign(cx))? != sign {
            return self.stroke("escape");
        }
        self.down(button).await?;
        self.release()
    }

    async fn tidy(&mut self) -> Does<()> {
        const TRIES: usize = 3;
        for _ in 0..TRIES {
            let open = self.desk(|editor, _, cx| editor.open_things(cx))?;
            if open.is_none() {
                return Ok(());
            }
            self.dismiss().await?;
            let shut = Instant::now() + SOON;
            while Instant::now() < shut
                && self.desk(|editor, _, cx| editor.open_things(cx) == open)?
            {
                self.frame().await?;
            }
        }
        self.free()?;
        match self.desk(|editor, _, cx| editor.open_things(cx))? {
            Some(open) => fails(format!("Open is {open}, and it doesn't close.")),
            None => Ok(()),
        }
    }

    async fn play(&mut self, deed: &Deed) -> Does<()> {
        match deed {
            Deed::Project(project) => self.project(project).await,
            Deed::Go(card) => {
                let Some(id) = card.id.as_deref() else {
                    return fails("The card is not there.");
                };
                self.desk(|editor, window, cx| {
                    let view = editor.canvas_size(window);
                    editor.go_to(id, view);
                    let goal = editor.frame_for(&Of::Cards(vec![card.clone()]), window)?;
                    editor.move_view(goal);
                    editor.redraw(cx);
                    cx.notify();
                    Ok(())
                })?
                .map_err(Stop::Fails)?;
                self.settled().await?;
                let seen = self.desk(|editor, window, cx| {
                    let view = placement::window(editor.canvas_size(window));
                    editor.here(id)
                        && editor.card_seen(id).is_some_and(|bounds| {
                            bounds.intersects(&view)
                                && editor.canvas_at(bounds.intersect(&view).center(), window, cx)
                        })
                })?;
                if !seen {
                    return fails(format!("{} is still out of sight.", card.name));
                }
                self.land(format!("Went to {}.", card.name))
            }
            Deed::View(of) => {
                self.fit(of).await?;
                let view = self.desk(|editor, window, _| editor.canvas_size(window))?;
                let told = self.with(|tabs, cx| {
                    let names = tabs.hand.names(tabs.front.entity_id());
                    tabs.front.read(cx).view_result(of, names, view)
                })?;
                self.land(told)
            }
            Deed::Place {
                kind,
                base,
                beside,
                into,
                ..
            } => {
                let beside = beside.as_ref();
                let beside = beside.and_then(|(side, card)| Some((*side, card.id.as_deref()?)));
                self.place(kind, base, beside, into.as_ref()).await
            }
            Deed::Move { card, into, beside } => {
                self.move_card(card, into.as_ref(), beside.as_ref()).await
            }
            Deed::Drop { card, into } => self.drop_card(card, into.as_ref()).await,
            Deed::Connect { from, to } => self.connect(from, to).await,
            Deed::Set { what, to } => self.set(what, to).await,
            Deed::Press { card, button } => self.push(card, button).await,
            Deed::Drag { what, along } => self.drag(what, along).await,
            Deed::Point { at, say } => {
                self.point(at, say.as_deref()).await?;
                let hold = say.as_deref().map_or(400, reading);
                self.pause(hold).await?;
                self.land(format!("Pointed at {}.", at.name()))
            }
            Deed::Menu(menu) => self.choose(menu).await,
            Deed::Travel { way, .. } => self.travel(*way).await,
        }
    }

    fn stands(&mut self) -> Does<()> {
        let (guest, term, step) = (self.guest, self.term, self.step.as_deref());
        let stands = self.tabs.read_with(&self.cx, |tabs, _| match term {
            Term::Turn(turn) => {
                let queued = step.is_none_or(|id| {
                    let first = tabs.hand.queue.next(tabs.owner(guest));
                    first.is_some_and(|step| step.id == id)
                        || tabs.hand.changing_project() == Some(id)
                });
                tabs.hand.turn == turn && queued
            }
            Term::Round(round) => {
                let seat = tabs.hand.seat(guest);
                seat.is_some_and(|seat| seat.round == round)
            }
        });
        match stands {
            Ok(true) => Ok(()),
            _ => Err(Stop::Halt),
        }
    }

    fn hidden(&mut self) -> bool {
        self.waiting_frame
            .get()
            .is_some_and(|at| at.elapsed() >= Duration::from_millis(350))
            || self
                .cx
                .update(|window, _| !window.is_visible())
                .unwrap_or_default()
    }

    fn layout(&mut self) -> Does<()> {
        self.stands()?;
        self.tabs
            .update_in(&mut self.cx, |tabs, window, cx| {
                if tabs.ways.open() || tabs.ways.moving() {
                    tabs.stand_still(window, cx);
                    cx.notify();
                }
                tabs.front.update(cx, |editor, cx| {
                    editor.rouse(cx);
                    if !editor.shifts.idle() {
                        editor.give_way();
                        editor.redraw(cx);
                        cx.notify();
                    }
                    editor.finish_edits(cx);
                });
            })
            .map_err(|_| Stop::Halt)?;
        self.cx
            .update(|window, cx| {
                if window.is_dirty() {
                    motion::offscreen(|| window.draw(cx).clear(cx));
                }
            })
            .map_err(|_| Stop::Halt)
    }

    async fn frame(&mut self) -> Does<()> {
        if self.hidden() {
            self.layout()?;
            self.cx
                .background_executor()
                .timer(Duration::from_millis(4))
                .await;
        } else {
            let (tell, told) = oneshot::channel::<()>();
            let waiting = self.waiting_frame.clone();
            self.cx
                .update(|window, _| {
                    if waiting.get().is_none() {
                        waiting.set(Some(Instant::now()));
                    }
                    window.on_next_frame(move |_, _| {
                        waiting.set(None);
                        let _ = tell.send(());
                    });
                })
                .map_err(|_| Stop::Halt)?;
            let late = self.cx.background_executor().timer(LATE);
            select(told, Box::pin(late)).await;
        }
        self.stands()?;
        if let Some(size) = self.aiming
            && self
                .cx
                .update(|window, _| window.viewport_size() != size)
                .map_err(|_| Stop::Halt)?
        {
            return Err(Stop::Resized);
        }
        Ok(())
    }

    async fn pause(&mut self, milliseconds: u64) -> Does<()> {
        let end = Instant::now() + Duration::from_millis(milliseconds);
        self.stands()?;
        while Instant::now() < end && !self.hidden() {
            self.frame().await?;
        }
        Ok(())
    }

    fn desk<T>(
        &mut self,
        work: impl FnOnce(&mut Editor, &mut Window, &mut Context<Editor>) -> T,
    ) -> Does<T> {
        self.stands()?;
        let front = self.tabs.read_with(&self.cx, |tabs, _| tabs.front.clone());
        let front = front.map_err(|_| Stop::Halt)?;
        let hidden = self.hidden();
        let done = self.cx.update(|window, cx| {
            let run = || front.update(cx, |editor, cx| work(editor, window, cx));
            if hidden {
                motion::offscreen(run)
            } else {
                run()
            }
        });
        done.map_err(|_| Stop::Halt)
    }

    async fn until<T>(
        &mut self,
        limit: Duration,
        why: &'static str,
        mut seek: impl FnMut(&mut Editor, &mut Window, &mut Context<Editor>) -> Option<T>,
    ) -> Does<T> {
        let end = Instant::now() + limit;
        loop {
            self.frame().await?;
            if let Some(found) = self.desk(&mut seek)? {
                return Ok(found);
            }
            if Instant::now() > end {
                return Err(Stop::Late(why));
            }
        }
    }

    async fn engine<T>(
        &mut self,
        mut seek: impl FnMut(&mut Editor, &mut Context<Editor>) -> Option<T>,
    ) -> Does<T> {
        loop {
            self.frame().await?;
            let (answer, stopped) =
                self.desk(|editor, _, cx| (seek(editor, cx), editor.worker.stopped()))?;
            if let Some(answer) = answer {
                return Ok(answer);
            }
            if stopped {
                return fails("The engine stopped before finishing the edit.");
            }
        }
    }

    async fn still(
        &mut self,
        mut seek: impl FnMut(&mut Editor, &mut Context<Editor>) -> Option<Pos>,
    ) -> Does<Pos> {
        let rests = if self.hidden() {
            Duration::ZERO
        } else {
            RESTS.mul_f32(self.slow)
        };
        let mut last: Option<(Pos, Instant)> = None;
        let mut seen: Option<Instant> = None;
        self.until(SOON, "It isn't in sight.", |editor, _, cx| {
            let now = seek(editor, cx);
            let same = last.zip(now);
            let same = same.filter(|((last, _), now)| (*last - *now).magnitude() < 0.5);
            let since = same.map_or_else(Instant::now, |((_, since), _)| since);
            last = now.map(|now| (now, since));
            seen = now.and(seen.or_else(|| Some(Instant::now())));
            now.filter(|_| {
                since.elapsed() > rests || seen.is_some_and(|seen| seen.elapsed() > MOVING)
            })
        })
        .await
    }

    fn wrist<T>(&mut self, does: impl FnOnce(&mut Wrist) -> T) -> Does<T> {
        let guest = self.guest;
        let done = self.with(|tabs, _| Some(does(&mut tabs.hand.seat_mut(guest)?.wrist)));
        done?.ok_or(Stop::Halt)
    }

    async fn beat(&mut self, beat: Beat) -> Does<()> {
        if self.hidden() {
            self.layout()?;
            return self.stands();
        }
        let slow = self.slow;
        let long = self.wrist(|wrist| wrist.beat(beat, slow))?;
        self.pause(long.as_millis() as u64).await
    }

    fn modifiers(&self) -> Modifiers {
        Modifiers {
            shift: self.shift,
            ..Modifiers::default()
        }
    }

    fn event(&mut self, event: PlatformInput) -> Does<()> {
        if !self.plays() {
            return Ok(());
        }
        self.stands()?;
        let visible = !self.hidden();
        let sent = self.cx.update(|window, cx| {
            let send = || crate::touch::by_guest(|| window.dispatch_event(event, cx));
            if visible {
                send();
            } else {
                motion::offscreen(send);
            }
        });
        sent.map_err(|_| Stop::Halt)
    }

    fn at(&mut self) -> Does<Pos> {
        let guest = self.guest;
        let at = self.with(|tabs, _| Some(tabs.hand.seat(guest)?.pointer.at));
        at?.ok_or(Stop::Halt)
    }

    fn holds(&mut self) -> Does<Option<MouseButton>> {
        let guest = self.guest;
        self.with(|tabs, _| tabs.hand.seat(guest)?.pointer.holds)
    }

    fn move_to(&mut self, at: Pos) -> Does<()> {
        self.seat(|seat| {
            seat.pointer.at = at;
            seat.pointer.on = None;
        })?;
        match self.light {
            true => Ok(()),
            false => self.mouse(at),
        }
    }

    fn mouse(&mut self, position: Pos) -> Does<()> {
        let (pressed_button, modifiers) = (self.holds()?, self.modifiers());
        self.event(PlatformInput::MouseMove(MouseMoveEvent {
            position,
            pressed_button,
            modifiers,
        }))
    }

    async fn glide(
        &mut self,
        size: f32,
        how: How,
        mut goal: impl FnMut(&mut Editor, &mut Context<Editor>) -> Option<Pos>,
    ) -> Does<()> {
        self.hush()?;
        self.mark = None;
        let (from, slow) = (self.at()?, self.slow);
        let mut reach = None;
        let mut time = Duration::ZERO;
        let mut last = Instant::now();
        loop {
            let Some(to) = self.desk(|editor, _, cx| goal(editor, cx))? else {
                return fails("It went out of sight.");
            };
            if self.hidden() {
                if how == How::Pull {
                    self.check_pull(to)?;
                }
                return self.move_to(to);
            }
            if reach.is_none() {
                reach = Some((
                    to,
                    self.wrist(|wrist| wrist.reach(from, to, size, how, slow))?,
                ));
            }
            let (first, reach) = reach.as_ref().expect("a way");
            time += last.elapsed().min(STRIDE);
            last = Instant::now();
            let at = if reach.done(time) && how != How::Press {
                to
            } else {
                reach.at(time) + (to - *first) * reach.share(time)
            };
            if how == How::Pull {
                self.check_pull(at)?;
            }
            self.move_to(at)?;
            if reach.done(time) {
                return Ok(());
            }
            self.frame().await?;
        }
    }

    fn hush(&mut self) -> Does<()> {
        self.seat(|seat| {
            seat.pointer.says = None;
            seat.pointer.home = false;
        })
    }

    pub async fn home(mut self, wait: u64) {
        let nest = self
            .tabs
            .update_in(&mut self.cx, |tabs, window, _| tabs.nest(window));
        if let Ok(nest) = nest
            && self.pause(wait).await.is_ok()
            && self
                .glide(PAPER, How::Show, |_, _| Some(nest))
                .await
                .is_ok()
        {
            let _ = self.seat(|seat| seat.pointer.home = true);
        }
    }

    async fn press(&mut self, button: MouseButton) -> Does<()> {
        self.beat(Beat::Aim).await?;
        self.down(button).await
    }

    async fn down(&mut self, button: MouseButton) -> Does<()> {
        self.begin_press(button)?;
        self.beat(Beat::Press).await
    }

    fn begin_press(&mut self, button: MouseButton) -> Does<()> {
        let position = self.at()?;
        let within = self.desk(|_, window, _| {
            Bounds::new(Pos::default(), window.viewport_size()).contains(&position)
        })?;
        if !within {
            return fails("That is outside the window.");
        }
        let mark = self.mark.clone();
        if let Some(mark) = &mark {
            self.seek(mark, position, button)?;
        }
        self.seat(|seat| seat.pointer.holds = Some(button))?;
        let (modifiers, click_count) = (self.modifiers(), self.clicks);
        let pressed = self.event(PlatformInput::MouseDown(MouseDownEvent {
            button,
            position,
            modifiers,
            click_count,
            first_mouse: false,
        }));
        let met = match mark {
            Some(Mark::Project(_) | Mark::Folder(_)) => self.seek_project(None),
            Some(Mark::Tab(..)) => self.with(|tabs, _| tabs.hand.sought = None).map(|()| true),
            _ => Ok(true),
        };
        pressed?;
        match met? {
            true => Ok(()),
            false => {
                self.release()?;
                Err(Stop::Slipped)
            }
        }
    }

    fn seek_project(&mut self, sought: Option<Sought>) -> Does<bool> {
        self.with(|tabs, cx| {
            let gallery = tabs.gallery(cx)?;
            Some(gallery.update(cx, |gallery, _| gallery.seek(sought)))
        })?
        .ok_or(Stop::Slipped)
    }

    fn seek(&mut self, mark: &Mark, at: Pos, button: MouseButton) -> Does<()> {
        let there = match mark {
            Mark::Project(target) => self.seek_project(Some(Sought::Project(target.clone())))?,
            Mark::Folder(which) => self.seek_project(Some(Sought::Folder(*which)))?,
            Mark::Tab(id, target) => self
                .tabs
                .update_in(&mut self.cx, |tabs, window, cx| {
                    if let Some(target) = target {
                        target.check(tabs, cx)?;
                    }
                    tabs.hand.sought = Some(*id);
                    Ok(tabs.tab_at(at, window, cx) == Some((*id, false)))
                })
                .map_err(|_| Stop::Halt)?
                .map_err(Stop::Fails)?,
            _ => self.desk(|editor, window, cx| editor.meets(mark, at, button, window, cx))?,
        };
        match there {
            true => Ok(()),
            false => {
                self.with(|tabs, _| tabs.hand.sought = None)?;
                Err(Stop::Slipped)
            }
        }
    }

    fn release(&mut self) -> Does<()> {
        let position = self.at()?;
        if let Some(button) = self.holds()? {
            self.up(button, position)?;
        }
        Ok(())
    }

    fn up(&mut self, button: MouseButton, position: Pos) -> Does<()> {
        let (modifiers, click_count) = (self.modifiers(), self.clicks);
        self.seat(|seat| seat.pointer.holds = None)?;
        self.event(PlatformInput::MouseUp(MouseUpEvent {
            button,
            position,
            modifiers,
            click_count,
        }))
    }

    fn let_go(&mut self) -> Does<()> {
        (self.shift, self.clicks) = (false, 1);
        self.release()
    }

    async fn click(&mut self) -> Does<()> {
        self.press(MouseButton::Left).await?;
        self.release()
    }

    async fn decide(&mut self, sign: Sign) -> Does<()> {
        self.beat(Beat::Aim).await?;
        self.pass(sign)?;
        self.down(MouseButton::Left).await?;
        self.release()
    }

    async fn decide_twice(&mut self, sign: Sign) -> Does<()> {
        self.click().await?;
        self.pause(AGAIN).await?;
        self.clicks = 2;
        self.decide(sign).await?;
        self.clicks = 1;
        Ok(())
    }

    fn stroke(&mut self, key: &str) -> Does<()> {
        self.key(Keystroke {
            key: key.into(),
            ..Keystroke::default()
        })
    }

    fn key(&mut self, stroke: Keystroke) -> Does<()> {
        self.stands()?;
        let typed = self.cx.update(|window, cx| {
            crate::touch::by_guest(|| {
                window.dispatch_keystroke(stroke.clone(), cx);
                window.dispatch_event(
                    PlatformInput::KeyUp(KeyUpEvent {
                        keystroke: stroke,
                        code: None,
                    }),
                    cx,
                );
            })
        });
        typed.map_err(|_| Stop::Halt)
    }

    async fn write(&mut self, text: &str) -> Does<()> {
        let slow = self.slow;
        let strokes = if self.hidden() {
            text.chars()
                .map(|letter| (Stroke::Letter(letter), Duration::ZERO))
                .collect()
        } else {
            self.wrist(|wrist| wrist.types(text, slow))?
        };
        let mut late = Instant::now();
        for (stroke, pace) in strokes {
            let takes = self.desk(|editor, _, cx| {
                editor.file_bar.read(cx).filing()
                    || editor.picker.is_some()
                    || editor.controls.entry.is_some()
                    || editor.asks_words()
            })?;
            if !takes {
                return fails("The field closed while it was typed in.");
            }
            let (key, key_char) = match stroke {
                Stroke::Back => ("backspace".into(), None),
                Stroke::Letter(' ') => ("space".into(), Some(" ".into())),
                Stroke::Letter(letter) => {
                    (letter.to_lowercase().to_string(), Some(letter.to_string()))
                }
            };
            self.key(Keystroke {
                key,
                key_char,
                ..Keystroke::default()
            })?;
            late += pace;
            while Instant::now() < late {
                self.frame().await?;
            }
        }
        Ok(())
    }

    async fn place(
        &mut self,
        kind: &str,
        base: &str,
        beside: Option<(Beside, &str)>,
        into: Option<&Slot>,
    ) -> Does<()> {
        let planned = if beside.is_none() && into.is_none() {
            self.planned().await?
        } else {
            None
        };
        let (goal, room) = self.desk(|editor, window, _| {
            let goal = planned
                .unwrap_or_else(|| editor.seat_beside(kind, beside, editor.canvas_size(window)));
            let (_, footprint) = editor.shape_of(kind, None);
            let host = into.and_then(|slot| editor.card_extent(slot.host.id.as_deref()?));
            (goal, host.unwrap_or(footprint + goal))
        })?;
        self.on_canvas(room, async |hand| {
            let middle = hand.desk(|editor, _, _| editor.camera.project(room.center()))?;
            hand.unfold_paper(middle).await?;
            hand.follow(&["New node".into()]).await?;
            hand.click().await?;
            hand.seek_tile(kind, base).await?;
            hand.press(MouseButton::Left).await
        })
        .await?;
        self.drag_to(room, |editor| {
            if let Some(slot) = into {
                return slot.seat(editor);
            }
            let (header, _) = editor.shape_of(kind, None);
            Some(editor.camera.project(goal + header.center()))
        })
        .await?;
        self.check_drop(into, None)?;
        let before = self.desk(|editor, _, _| {
            if !matches!(&editor.drag, Some(Drag::Create {kind: own, ..}) if own == kind) {
                return fails(format!("I couldn't take hold of {base}."));
            }
            Ok(editor.cards_there())
        })??;
        self.pass(Sign::Placed(before, kind.to_owned()))?;
        self.release()?;
        self.proven().await
    }

    async fn seek_tile(&mut self, kind: &str, base: &str) -> Does<()> {
        self.until(SOON, "The list of nodes didn't open.", |editor, _, _| {
            editor.library_open().then_some(())
        })
        .await?;
        self.beat(Beat::Seen).await?;
        self.write(base).await?;
        self.reach_tile(kind).await
    }

    async fn reach_tile(&mut self, kind: &str) -> Does<()> {
        let roll = self
            .until(SOON, "The node didn't show in the list.", |editor, _, _| {
                editor.scroll_to_tile(kind)
            })
            .await?;
        self.roll(roll).await?;
        self.still(|editor, _| editor.tile_seat(kind)).await?;
        self.beat(Beat::Seen).await?;
        self.glide(TILE, How::Press, |editor, _| editor.tile_seat(kind))
            .await?;
        self.mark = Some(Mark::Tile(kind.to_owned()));
        Ok(())
    }

    async fn click_paper(&mut self, near: Pos, button: MouseButton) -> Does<()> {
        let switch = self.with(|tabs, _| tabs.hand.marks.get().dilate(px(24.)))?;
        let paper = self.desk(|editor, window, cx| {
            let view = placement::window(editor.canvas_size(window));
            free_paper(view, near, 0.2 * PAPER, |at| {
                view.contains(at) && !switch.contains(at) && editor.bare_at(*at, window, cx)
            })
        })?;
        let Some(paper) = paper else {
            return fails("There is no free paper in sight.");
        };
        self.glide(PAPER, How::Press, |_, _| Some(paper)).await?;
        self.beat(Beat::Aim).await?;
        let at = self.at()?;
        if !self.desk(|editor, window, cx| editor.bare_at(at, window, cx))? {
            return fails("The canvas is covered there.");
        }
        self.down(button).await?;
        self.release()
    }

    async fn unfold_paper(&mut self, near: Pos) -> Does<()> {
        self.click_paper(near, MouseButton::Right).await?;
        self.unfolded(MenuOf::Of(Of::Paper)).await
    }

    async fn unfolded(&mut self, meant: MenuOf) -> Does<()> {
        self.until(SOON, "The menu didn't open.", |editor, _, _| {
            (editor.flower_depth() == Some(0)).then_some(())
        })
        .await?;
        if !self.desk(|editor, _, _| editor.menu_is(&meant))? {
            self.dismiss().await?;
            return Err(Stop::Slipped);
        }
        self.menu = Some(meant);
        Ok(())
    }

    async fn unfold(&mut self, of: &Of) -> Does<()> {
        let mut stay = false;
        match of {
            Of::Paper => {
                let near = self.at()?;
                return self.unfold_paper(near).await;
            }
            Of::Library => {
                let room = self.desk(|editor, window, _| {
                    let goal = editor.seat_beside("", None, editor.canvas_size(window));
                    editor.shape_of("", None).1 + goal
                })?;
                self.on_canvas(room, async |hand| {
                    let near = hand.desk(|editor, _, _| editor.camera.project(room.center()))?;
                    hand.unfold_paper(near).await
                })
                .await?;
                self.follow(&["New node".into()]).await?;
                self.click().await?;
                self.until(SOON, "The library didn't open.", |editor, _, _| {
                    editor.library_open().then_some(())
                })
                .await?;
                self.glide(12., How::Press, |editor, _| Some(editor.library_margin()))
                    .await?;
            }
            Of::Cards(cards) => {
                let ids: Option<Vec<_>> = cards.iter().map(|card| card.id.clone()).collect();
                let Some(ids) = ids else {
                    return fails("The card is not there.");
                };
                self.reach_cards(&ids).await?;
            }
            Of::Socket(spot) => {
                self.reach_socket(spot).await?;
                stay = true;
            }
            Of::Cable(from, to) => {
                self.reach_cable(from, to).await?;
                stay = true;
            }
            Of::Project | Of::Gemma => {
                let project = *of == Of::Project;
                let sign = self
                    .tabs
                    .update_in(&mut self.cx, |tabs, window, cx| match project {
                        true => tabs.tab_sign(window, cx),
                        false => Some(Tabs::home_sign(window)),
                    });
                let Ok(Some(sign)) = sign else {
                    return fails(format!("The sign of {} is not in sight.", of.name()));
                };
                self.glide(SIGN, How::Press, |_, _| Some(sign)).await?;
                if project {
                    let id = self.with(|tabs, _| {
                        let tab = tabs.open.iter().find(|tab| tabs.shows(tab));
                        tab.map(|tab| tab.id)
                    })?;
                    self.mark = id.map(|id| Mark::Tab(id, None));
                }
            }
        }
        self.press(MouseButton::Right).await?;
        if stay {
            self.pause(STAY).await?;
        }
        self.release()?;
        self.unfolded(MenuOf::Of(of.clone())).await
    }

    async fn reach_card(&mut self, id: &str) -> Does<()> {
        let grip = self.desk(|editor, window, cx| editor.card_grip(id, window, cx))?;
        let Some(grip) = grip else {
            return fails("Other cards cover it.");
        };
        self.glide(HEADER, How::Press, |_, _| Some(grip)).await?;
        self.mark = Some(Mark::Card(id.to_owned()));
        Ok(())
    }

    async fn reach_cards(&mut self, ids: &[String]) -> Does<()> {
        self.show(|editor| editor.extent(ids.iter().map(String::as_str)))
            .await?;
        let chosen = self.desk(|editor, _, _| editor.groupable())?;
        let same = chosen.len() == ids.len() && ids.iter().all(|id| chosen.contains(id));
        let first = ids.first().expect("a card");
        if !same && chosen.contains(first) {
            let near = self.at()?;
            self.click_paper(near, MouseButton::Left).await?;
        }
        if !same && ids.len() > 1 {
            for (count, id) in ids.iter().enumerate() {
                self.reach_card(id).await?;
                self.shift = count > 0;
                self.click().await?;
                self.shift = false;
            }
            return Ok(());
        }
        self.reach_card(first).await
    }

    async fn reach_socket(&mut self, spot: &Spot) -> Does<()> {
        let end = spot.there().map_err(Stop::Fails)?;
        let input = matches!(spot.part, Some((Side::Input, ..)));
        self.show(|editor| editor.extent([end.node.as_str()]))
            .await?;
        let size = SOCKET * self.desk(|editor, _, _| editor.camera.scale())?;
        self.glide(size, How::Press, |editor, _| {
            editor.socket_seen(&end, input)
        })
        .await?;
        let at = self.at()?;
        let own = Socket {
            endpoint: end,
            input,
        };
        let free = self.desk(|editor, window, cx| {
            let under = editor.target_at(at, Some(MouseButton::Right));
            editor.canvas_at(at, window, cx)
                && under.is_some_and(|(_, socket)| socket.is_some_and(|socket| socket == own))
        })?;
        self.mark = Some(Mark::Socket(own));
        match free {
            true => Ok(()),
            false => fails(format!("Something covers {}.", spot.name())),
        }
    }

    async fn reach_cable(&mut self, from: &Spot, to: &Spot) -> Does<()> {
        let start = from.there().map_err(Stop::Fails)?;
        let end = to.there().map_err(Stop::Fails)?;
        let cards = [&start, &end].map(|end| end.node.clone());
        self.show(|editor| editor.extent(cards.iter().map(String::as_str)))
            .await?;
        let spot = self.desk(|editor, window, cx| {
            let mut wires = editor.worker.snapshot.graph.connections.iter();
            let wire = wires.find(|wire| wire.from == start && wire.to == end)?;
            Some((wire.clone(), editor.cable_grip(wire, window, cx)))
        })?;
        let Some((wire, spot)) = spot else {
            return fails("The cable is not there.");
        };
        let Some(spot) = spot else {
            return fails("Something covers the cable.");
        };
        let size = CABLE * self.desk(|editor, _, _| editor.camera.scale())?;
        self.glide(size, How::Press, |_, _| Some(spot)).await?;
        self.mark = Some(Mark::Cable(wire));
        Ok(())
    }

    async fn follow(&mut self, path: &[String]) -> Does<()> {
        for (depth, word) in path.iter().enumerate() {
            loop {
                let mut more = false;
                self.still(|editor, cx| {
                    let (at, on) = editor.petal_seat(word, cx)?;
                    more = on;
                    Some(at)
                })
                .await?;
                self.beat(Beat::Seen).await?;
                self.glide(PETAL, How::Press, |editor, cx| {
                    Some(editor.petal_seat(word, cx)?.0)
                })
                .await?;
                let menu = self.menu.clone();
                self.mark = menu.map(|menu| Mark::Petal(menu, word.clone()));
                if !more && depth + 1 == path.len() {
                    return Ok(());
                }
                let level = self.desk(|editor, _, _| editor.flower_depth())?;
                self.click().await?;
                self.until(
                    SOON,
                    "The next part of the menu didn't open.",
                    |editor, _, _| (editor.flower_depth() > level).then_some(()),
                )
                .await?;
                if !more {
                    break;
                }
            }
        }
        Ok(())
    }

    fn facts(&mut self) -> Does<Facts> {
        let facts = self.with(|tabs, cx| tabs.facts_now(cx));
        facts?.map_err(Stop::Fails)
    }

    async fn choose(&mut self, menu: &Menu) -> Does<()> {
        let (of, word) = (menu.of.name(), menu.petal());
        if let Of::Cards(cards) = &menu.of
            && menu
                .choose
                .last()
                .is_some_and(|name| name.eq_ignore_ascii_case("Ungroup"))
            && self.desk(|editor, _, _| {
                cards.iter().any(|card| {
                    card.id
                        .as_ref()
                        .and_then(|id| editor.worker.snapshot.graph.group(id))
                        .is_some_and(|group| group.variants.is_some())
                })
            })?
        {
            return fails(crate::editor::document::SHARED);
        }
        let before = self.facts()?;
        self.unfold(&menu.of).await?;
        if menu.choose.is_empty()
            && let Some(say) = &menu.say
        {
            self.glide(PETAL, How::Show, |editor, cx| {
                Some(editor.close_sign(cx)?.0)
            })
            .await?;
            self.say(say).await?;
            return self.land(format!("Showed the menu of {of}. The menu is still open."));
        }
        let found = self.desk(|editor, _, cx| {
            let petals = editor.open_petals(cx)?;
            let petal = Petal::find(&petals, &menu.choose).filter(|petal| petal.there)?;
            Some((petal.path.clone(), petal.asks))
        })?;
        let Some((path, asks)) = found else {
            return fails(format!("“{word}” isn't in the menu of {of} now."));
        };
        if asks == Asks::Copy {
            let Of::Cards(cards) = &menu.of else {
                return Err(Stop::Slipped);
            };
            let card = cards
                .first()
                .and_then(|card| card.id.as_deref())
                .ok_or(Stop::Slipped)?;
            self.follow(&path[..path.len() - 1]).await?;
            self.open_page().await?;
            self.still(|editor, cx| editor.authoring.copy_sign(card, cx))
                .await?;
            self.glide(SIGN, How::Press, |editor, cx| {
                editor.authoring.copy_sign(card, cx)
            })
            .await?;
            self.mark = Some(Mark::Copy(card.to_owned()));
        } else {
            self.follow(&path).await?;
        }
        if let Some(say) = &menu.say {
            self.say(say).await?;
            return self.land(format!(
                "Pointed at {word} in the menu of {of}. The menu is still open."
            ));
        }
        if let (Asks::File(errand), Some(path)) = (asks, &menu.with) {
            let path = file_path(path).map_err(Stop::Fails)?;
            self.choose_path(errand, &path, before).await?;
            return self.proven().await;
        }
        let sign = if path.last().is_some_and(|name| name == "Untangle") {
            self.desk(|editor, _, _| {
                let cards = editor
                    .canvas_cards()
                    .filter_map(|id| Some((id.to_owned(), *editor.positions.get(id)?)));
                Sign::Untangled(cards.collect())
            })?
        } else {
            Sign::Chosen(before, asks == Asks::Words)
        };
        match (asks, &menu.with) {
            (Asks::Code, Some(text)) => {
                self.open_page().await?;
                self.submit_page(None, text, Sign::Creating).await?;
            }
            (Asks::Node, Some(with)) => {
                self.click().await?;
                let kind = self.desk(|editor, _, _| editor.kind_called(with))?;
                let (kind, base) = kind.map_err(Stop::Fails)?;
                self.seek_tile(&kind, &base).await?;
                self.decide_twice(sign).await?;
                self.until(SOON, "The list of nodes didn't close.", |editor, _, _| {
                    editor.picker.is_none().then_some(())
                })
                .await?;
            }
            (Asks::Line(_) | Asks::Words | Asks::Copy, with) => {
                self.click().await?;
                self.name(with.as_deref(), Some(sign)).await?;
            }
            _ => self.decide(sign).await?,
        }
        self.proven().await?;
        if let Some(say) = &menu.leave
            && self.with(|tabs, cx| tabs.open_things(cx).is_some())?
        {
            self.say(say).await?;
        }
        Ok(())
    }

    async fn say(&mut self, say: &str) -> Does<()> {
        self.seat(|seat| seat.pointer.says = Some(say.to_owned()))?;
        self.pause(reading(say)).await
    }

    async fn line(&mut self, open: bool) -> Does<()> {
        let why = match open {
            true => "The line for the name didn't open.",
            false => "The line for the name didn't close.",
        };
        let answer = self.until(SOON, why, |editor, _, _| {
            let refused = editor.remark.as_ref().and_then(|remark| remark.refusal());
            let there = (editor.asks_words() == open).then_some(Ok(()));
            refused.map(|why| Err(why.to_owned())).or(there)
        });
        answer.await?.map_err(Stop::Fails)
    }

    async fn name(&mut self, name: Option<&str>, sign: Option<Sign>) -> Does<()> {
        self.line(true).await?;
        self.beat(Beat::Seen).await?;
        match name {
            Some("") => self.stroke("backspace")?,
            Some(name) => self.write(name).await?,
            None => {}
        }
        self.beat(Beat::Glance).await?;
        if let Some(sign) = sign {
            self.pass(sign)?;
        }
        self.stroke("enter")?;
        self.line(false).await
    }

    async fn travel(&mut self, way: Way) -> Does<()> {
        let near = self.at()?;
        self.unfold_paper(near).await?;
        let mut there = false;
        while self.step.is_some() {
            let next = self.desk(|editor, _, _| editor.history.entries(way, 2))?;
            let left = self.left()?;
            let Some(entry) = next.first() else {
                return fails(way.nothing());
            };
            if !there {
                self.follow(&[way.name().into()]).await?;
                there = true;
            }
            let before = self.facts()?;
            self.decide(Sign::Travelled(*entry, before)).await?;
            if left < 2 || next.len() < 2 {
                self.dismiss().await?;
            }
            self.proven().await?;
        }
        Ok(())
    }

    fn left(&mut self) -> Does<usize> {
        let step = self.step.clone().ok_or(Stop::Halt)?;
        self.with(|tabs, _| match tabs.hand.queue.step_mut(&step) {
            Some(step) => match &step.deed {
                Deed::Travel { times, .. } => times.saturating_sub(step.parts.len()),
                _ => 0,
            },
            None => 0,
        })
    }

    async fn drag_to(
        &mut self,
        room: Bounds<Pixels>,
        goal: impl Fn(&Editor) -> Option<Pos>,
    ) -> Does<()> {
        self.on_canvas(room, async |hand| {
            hand.glide(PAPER, How::Drag, |editor, _| goal(editor))
                .await?;
            hand.beat(Beat::Aim).await
        })
        .await
    }

    fn check_drop(&mut self, slot: Option<&Slot>, group: Option<(&str, bool)>) -> Does<()> {
        let at = self.at()?;
        self.desk(|editor, window, _| {
            if editor.pointer != at || !placement::window(editor.canvas_size(window)).contains(&at)
            {
                return fails("The drop is outside the canvas.");
            }
            let next = editor.next_dock();
            for dock in [editor.dock.as_ref(), next.as_ref()] {
                match (slot, dock) {
                    (Some(slot), Some(dock)) if slot.matches(editor, dock) => {
                        if let Some(why) = &dock.error {
                            return fails(format!("{}: {why}", slot.name()));
                        }
                    }
                    (Some(slot), _) => return fails(format!("I can't reach {}.", slot.name())),
                    (None, Some(_)) => return fails("A slot is in the way."),
                    (None, None) => {}
                }
            }
            if let Some(Drag::Move(carry)) = &editor.drag
                && slot.is_none()
            {
                let there = editor
                    .group_under(carry)
                    .map(|(group, into)| (group.id.as_str(), into));
                if group != there {
                    return fails("The card would land in the wrong group.");
                }
            }
            Ok(())
        })?
    }

    async fn hold_card(&mut self, id: &str) -> Does<()> {
        if self.desk(|editor, _, _| editor.worker.snapshot.parents.contains_key(id))? {
            self.still(|editor, _| editor.slot_grip(id)).await?;
            self.glide(HEADER, How::Show, |editor, _| editor.slot_grip(id))
                .await?;
            self.mark = Some(Mark::Slotted(id.to_owned()));
        } else {
            self.reach_cards(&[id.into()]).await?;
        }
        self.press(MouseButton::Left).await?;
        if !self.desk(|editor, _, _| matches!(&editor.drag, Some(Drag::Move(carry)) if carry.grip() == id && carry.cards().count() == 1))? {
            return fails("I couldn't take hold of the card.");
        }
        Ok(())
    }

    async fn move_card(
        &mut self,
        card: &Whom,
        into: Option<&Slot>,
        beside: Option<&(Beside, Whom)>,
    ) -> Does<()> {
        let Some(id) = card.id.as_deref() else {
            return fails("The card is gone.");
        };
        let (room, paper, before) = self
            .desk(|editor, _, _| {
                let parent = editor.worker.snapshot.parents.get(id).map(String::as_str);
                let host = into.and_then(|s| s.host.id.as_deref());
                let room = editor.extent([id].into_iter().chain(parent).chain(host))?;
                let paper = if into.is_none() {
                    let layout = editor.shown(id)?;
                    let (side, near) = match beside {
                        Some((side, other)) => (*side, editor.beside_bounds(other.id.as_deref()?)?),
                        None => (Beside::Right, room),
                    };
                    let to = editor.block_beside(layout.footprint(), near, side);
                    Some((layout.bounds + to, to))
                } else {
                    None
                };
                let before = editor
                    .positions
                    .get(id)
                    .copied()
                    .filter(|_| parent.is_none());
                Some((room, paper, before))
            })?
            .ok_or_else(|| Stop::Fails("The card isn't in sight.".into()))?;
        let room = paper.map_or(room, |(other, _)| room.union(&other));
        self.on_canvas(room, async |hand| hand.hold_card(id).await)
            .await?;
        self.drag_to(room, |editor| {
            if let Some(slot) = into {
                return slot.seat(editor);
            }
            let Some(Drag::Move(carry)) = &editor.drag else {
                return None;
            };
            Some(editor.camera.project(paper?.1 + carry.offset()))
        })
        .await?;
        self.check_drop(into, None)?;
        self.pass(Sign::Moved(before))?;
        self.release()?;
        self.proven().await
    }

    async fn drop_card(&mut self, card: &Whom, into: Option<&Whom>) -> Does<()> {
        let Some(id) = card.id.as_deref() else {
            return fails("The card is gone.");
        };
        let target = self.desk(|editor, _, _| {
            let snapshot = &editor.worker.snapshot;
            match into {
                Some(group) => {
                    let id = group.id.as_ref()?;
                    Some((id.clone(), id.clone(), Some(id.clone())))
                }
                None => {
                    let group = snapshot.graph.group(editor.open_group()?)?;
                    let ends = [group.inlet(), group.outlet()];
                    let at = editor.card_seen(id)?.center();
                    let near = ends
                        .into_iter()
                        .filter_map(|end| {
                            let way = editor.card_seen(&end)?.center() - at;
                            Some((way.magnitude() as usize, end))
                        })
                        .min()?;
                    Some((
                        near.1,
                        group.id.clone(),
                        snapshot.routes.home(&group.id).map(str::to_owned),
                    ))
                }
            }
        })?;
        let Some((target, group, home)) = target else {
            return fails("The group is gone.");
        };
        let room = self
            .desk(|editor, _, _| editor.extent([id, &target]))?
            .ok_or_else(|| Stop::Fails("The group is gone.".into()))?;
        self.on_canvas(room, async |hand| hand.hold_card(id).await)
            .await?;
        self.drag_to(room, |editor| Some(editor.card_seen(&target)?.center()))
            .await?;
        self.check_drop(None, Some((&group, into.is_some())))?;
        self.pass(Sign::Dropped(home))?;
        self.release()?;
        self.proven().await
    }

    async fn aim_socket(&mut self, spot: &Spot, end: &Endpoint, input: bool) -> Does<()> {
        let size = SOCKET
            * self.desk(|editor, _, _| editor.camera.scale() * editor.card_scale(&end.node))?;
        let how = if input { How::Drag } else { How::Press };
        self.glide(size, how, |editor, _| editor.socket_seen(end, input))
            .await?;
        for attempt in 0..2 {
            self.beat(Beat::Aim).await?;
            let at = self.at()?;
            if self.desk(|editor, window, _| {
                placement::window(editor.canvas_size(window)).contains(&at)
                    && editor.hits_socket(at, end, input)
            })? {
                return Ok(());
            }
            if attempt == 0 {
                let free = self.desk(|editor, window, _| {
                    let view = placement::window(editor.canvas_size(window));
                    let center = editor.socket_seen(end, input)?;
                    let directions = [0., -0.7, 0.7];
                    directions
                        .into_iter()
                        .flat_map(|x| directions.map(|y| center + pos(x, y) * size))
                        .find(|p| view.contains(p) && editor.hits_socket(*p, end, input))
                })?;
                let Some(free) = free else { break };
                self.glide(size, if input { How::Drag } else { How::Show }, |_, _| {
                    Some(free)
                })
                .await?;
            }
        }
        fails(format!(
            "I can't reach {}. Something covers its socket.",
            spot.name()
        ))
    }

    async fn connect(&mut self, from: &Spot, to: &Spot) -> Does<()> {
        let start = from.there().map_err(Stop::Fails)?;
        let end = to.there().map_err(Stop::Fails)?;
        let before = self.desk(|editor, _, _| editor.worker.snapshot.graph.connections.clone())?;
        if before
            .iter()
            .any(|wire| wire.from == start && wire.to == end)
        {
            return self.land(format!(
                "{} -> {} was there already.",
                from.name(),
                to.name()
            ));
        }
        let room = self
            .desk(|editor, _, _| {
                let (_, a) = editor.port_on_card(&start, false)?;
                let (_, b) = editor.port_on_card(&end, true)?;
                Some(a.union(&b))
            })?
            .ok_or_else(|| Stop::Fails("The socket isn't there.".into()))?;
        self.on_canvas(room, async |hand| {
            hand.aim_socket(from, &start, false).await?;
            let at = hand.at()?;
            hand.down(MouseButton::Left).await?;
            let exit = hand.desk(|editor, _, _| {
                if let Some(Drag::Clip(slide)) = &editor.drag
                    && slide.head
                    && !slide.clip.input
                    && slide.clip.child == start.node
                {
                    let direction = editor.port_seat(&start, false)?.way;
                    return Some(at + direction.place(pos(24., 0.)));
                }
                None
            })?;
            if let Some(exit) = exit {
                hand.glide(SOCKET, How::Drag, |_, _| Some(exit)).await?;
            }
            Ok(())
        })
        .await?;
        let held = |editor: &Editor| {
            matches!(&editor.wire_source, Some(WireSource::Output(own)) if *own == start)
                && matches!(editor.drag, Some(Drag::Wire { .. }))
        };
        if !self.desk(|editor, _, _| held(editor))? {
            return fails(format!("I couldn't pull a cable from {}.", from.name()));
        }
        self.on_canvas(room, async |hand| hand.aim_socket(to, &end, true).await)
            .await?;
        if !self.desk(|editor, _, _| held(editor))? {
            return fails(format!("I lost hold of the cable from {}.", from.name()));
        }
        self.pass(Sign::Joined(before))?;
        self.release()?;
        self.proven().await
    }

    async fn set(&mut self, what: &Spot, to: &Value) -> Does<()> {
        let Endpoint {
            node: card,
            port: key,
        } = what.there().map_err(Stop::Fails)?;
        if key == super::step::CODE {
            let old = self
                .desk(|editor, _, _| editor.setting(what))?
                .ok_or_else(|| Stop::Fails("There is no editable file for this card.".into()))?;
            if old == *to {
                return self.land(format!("{} was the same already.", what.name()));
            }
            self.unfold(&Of::Cards(vec![what.card.clone()])).await?;
            let path = self
                .desk(|editor, _, cx| {
                    let petals = editor.open_petals(cx)?;
                    let edit = Petal::find(&petals, &["Edit code".into()])?;
                    edit.there.then(|| edit.path.clone())
                })?
                .ok_or_else(|| Stop::Fails("There is no Edit code in this card's menu.".into()))?;
            self.follow(&path).await?;
            self.open_page().await?;
            self.write_page(what, &old, to).await?;
            return self.proven().await;
        }
        let to = &self
            .desk(|editor, _, _| editor.goal(&card, &key, to))?
            .map_err(Stop::Fails)?;
        let grasp = self
            .engine(|editor, _| {
                let grasp = editor.way_to_set(&card, &key, to);
                (grasp.is_ok() || editor.worker.confirmed(&card)).then_some(grasp)
            })
            .await?
            .map_err(Stop::Fails)?;
        let to = &match &grasp {
            Some(Grasp::File { folder, .. }) => {
                let root = self.desk(|editor, _, _| editor.worker.snapshot.project.root.clone())?;
                let path = to
                    .as_str()
                    .and_then(super::super::workspace::local)
                    .ok_or_else(|| Stop::Fails("Choose a local path.".into()))?;
                let path = super::step::expand(&path).map_err(Stop::Fails)?;
                let stored =
                    self.cx
                        .background_executor()
                        .spawn(async move {
                            super::super::projects::home::within(&root, &root.join(path))
                        })
                        .await
                        .map_err(|error| Stop::Fails(error.to_string()))?;
                Value::String(gemma::address::file(&stored, *folder))
            }
            _ => to.clone(),
        };
        let old = self
            .desk(|editor, _, _| editor.setting(what))?
            .ok_or_else(|| Stop::Fails(format!("{} is gone.", what.name())))?;
        if same(&old, to) {
            return self.land(format!("{} was {} already.", what.name(), told(to)));
        }
        self.show(|editor| editor.extent([card.as_str()])).await?;
        self.desk(|editor, _, cx| editor.mark_card(Some(&card), cx))?;
        if let Some(page @ Grasp::Page(..)) = &grasp {
            self.reach_part(&card, page).await?;
            self.open_page().await?;
            self.desk(|editor, _, cx| editor.mark_card(None, cx))?;
            self.write_page(what, &old, to).await?;
            return self.proven().await;
        }
        let sign = Sign::Set(old, to.clone());
        if !matches!(grasp, Some(Grasp::File { .. })) {
            self.desk(|editor, _, _| editor.worker.begin_setting(&card))?;
        }
        match &grasp {
            Some(opener @ Grasp::Open(_)) => {
                self.reach_part(&card, opener).await?;
                self.click().await?;
                let field = self
                    .until(SOON, "The setting didn't open.", |editor, _, _| {
                        let popup = editor
                            .worker
                            .previews
                            .displays
                            .get(&card)?
                            .popup
                            .as_ref()?
                            .surface
                            .as_ref()?;
                        let mut field = None;
                        popup.root.visit(&mut |part| {
                            if let Some(grasp) = Grasp::of(part)
                                .find(|g| matches!(g,Grasp::Field {key: own,..} if own == &key))
                            {
                                field = Some(grasp);
                            }
                        });
                        Some(field)
                    })
                    .await?;
                self.bring(&card, &key, to, field.as_ref()).await?;
                if self.desk(|editor, _, _| editor.popup.is_some())? {
                    self.stroke("escape")?;
                }
            }
            Some(button @ Grasp::Button { .. }) => {
                self.reach_part(&card, button).await?;
                self.click().await?;
                self.follow(&["System default".into()]).await?;
                self.click().await?;
            }
            Some(file @ Grasp::File { folder, .. }) => {
                self.file(what, file, to, *folder, &sign).await?
            }
            Some(field @ Grasp::Field { .. }) if to.is_array() => {
                self.press_setting(&card, field, to).await?
            }
            Some(choice @ Grasp::Choice(..)) => self.press_setting(&card, choice, to).await?,
            field => self.bring(&card, &key, to, field.as_ref()).await?,
        }
        self.desk(|editor, _, cx| editor.mark_card(None, cx))?;
        if !matches!(grasp, Some(Grasp::File { .. })) {
            self.pass(sign)?;
        }
        self.proven().await
    }

    async fn open_page(&mut self) -> Does<()> {
        if !self.desk(|editor, _, _| editor.authoring.start_page())? {
            return fails("Another page is open.");
        }
        self.click().await
    }

    async fn write_page(&mut self, what: &Spot, old: &Value, to: &Value) -> Does<()> {
        let card = what.card.id.as_deref().ok_or(Stop::Halt)?;
        let target = Target::new(card, what.key());
        let text = to
            .as_str()
            .ok_or_else(|| Stop::Fails("The page takes text.".into()))?;
        self.submit_page(
            Some((&target, old.as_str().unwrap_or_default())),
            text,
            Sign::Set(old.clone(), to.clone()),
        )
        .await
    }

    async fn submit_page(
        &mut self,
        existing: Option<(&Target, &str)>,
        text: &str,
        sign: Sign,
    ) -> Does<()> {
        self.beat(Beat::Seen).await?;
        self.pass(sign)?;
        let id = self
            .until(SOON, "The page wasn't ready.", |editor, window, cx| {
                editor.authoring.write_page(existing, text, window, cx)
            })
            .await?
            .map_err(Stop::Fails)?;
        let result = self
            .engine(|editor, cx| editor.authoring.page_result(id, cx))
            .await?;
        result.map_err(Stop::Fails)
    }

    async fn reach_face(
        &mut self,
        id: &str,
        mut aim: impl AsyncFnMut(&mut Self) -> Does<()>,
    ) -> Does<()> {
        let room = self
            .desk(|editor, _, _| editor.card_extent(id))?
            .ok_or_else(|| Stop::Fails("The card is not there.".into()))?;
        self.on_canvas(room, async |hand| {
            hand.desk(|editor, _, cx| editor.mark_card(Some(id), cx))?;
            aim(hand).await?;
            hand.beat(Beat::Aim).await
        })
        .await
    }

    async fn push(&mut self, card: &Whom, button: &str) -> Does<()> {
        let Some(id) = card.id.as_deref() else {
            return fails("The card is not there.");
        };
        let found = self.desk(|editor, _, _| editor.button(id, &card.name, button))?;
        let (label, grasp) = found.map_err(Stop::Fails)?;
        let old = self.desk(|editor, _, _| editor.settings(id))?;
        self.reach_face(id, async |hand| hand.reach_part(id, &grasp).await)
            .await?;
        let line = format!("Pressed {}", pushed(&card.name, &label));
        self.press_button(id, &grasp, Sign::Touched(line, old))
            .await?;
        self.desk(|editor, _, cx| editor.mark_card(None, cx))?;
        self.proven().await
    }

    async fn drag(&mut self, what: &Spot, along: &[[f32; 2]]) -> Does<()> {
        let Some(id) = what.card.id.as_deref() else {
            return fails("The card is not there.");
        };
        let place = |face: Bounds<Pixels>, [x, y]: [f32; 2]| {
            face.origin + gpui::point(face.size.width * x, face.size.height * y)
        };
        let start = |editor: &Editor| Some(place(editor.card_picture(id)?, along[0]));
        self.reach_face(id, async |hand| {
            hand.still(|editor, _| start(editor)).await?;
            hand.reach_exact(SOCKET, start).await
        })
        .await?;
        let tried = Instant::now();
        let found = loop {
            let at = self.at()?;
            let found = self.desk(|editor, window, cx| {
                let face = editor.card_picture(id)?;
                if !editor.face_at(id, at, MouseButton::Left, window, cx)
                    || place(face, along[0]) != at
                {
                    return None;
                }
                editor.drag_at(id, at).filter(|g| g.drags_part(what))?;
                Some((face, editor.settings(id), window.viewport_size()))
            })?;
            if found.is_some() || tried.elapsed() > GLIDES {
                break found;
            }
            self.frame().await?;
            if let Some(at) = self.desk(|editor, _, _| start(editor))? {
                self.move_to(at)?;
            }
        };
        let Some((face, old, view)) = found else {
            return fails(self.desk(|editor, _, _| editor.missed_drag(id, what))?);
        };
        let path = along[1..]
            .iter()
            .map(|point| place(face, *point))
            .collect::<Vec<_>>();
        if path.iter().any(|at| {
            [at.x, at.y]
                .iter()
                .any(|n| f32::from(*n).abs() > i32::MAX as f32)
        }) {
            return fails(
                "A point in `along` is too far away. Give fractions of the card picture.",
            );
        }
        self.begin_press(MouseButton::Left)?;
        if !self.desk(|editor, _, _| editor.dragging_on(id))? {
            return fails("The control didn't receive the drag.");
        }
        let step = self.step.clone().ok_or(Stop::Halt)?;
        self.with(|tabs, _| {
            if let Some(step) = tabs.hand.queue.step_mut(&step) {
                step.stroke = Some(old.clone());
            }
        })?;
        self.aiming = Some(view);
        let done = self.trace(id, &path).await;
        self.aiming = None;
        let why = match done {
            Ok(()) => None,
            Err(Stop::Resized) => Some("The window changed size during the drag.".to_owned()),
            Err(Stop::Fails(why)) => Some(why),
            Err(stop) => return Err(stop),
        };
        if let Some(why) = why {
            self.free()?;
            self.let_go()?;
            self.pass(Sign::Broken(why, old))?;
            return self.proven().await;
        }
        self.pass(Sign::Touched(format!("Dragged on {}", what.name()), old))?;
        self.desk(|editor, _, cx| editor.mark_card(None, cx))?;
        self.proven().await
    }

    async fn trace(&mut self, id: &str, path: &[Pos]) -> Does<()> {
        self.slow = 1.;
        self.beat(Beat::Press).await?;
        for &to in path {
            self.glide(SOCKET, How::Drag, |editor, _| {
                editor.dragging_on(id).then_some(to)
            })
            .await?;
        }
        self.beat(Beat::Aim).await?;
        if !self.desk(|editor, _, _| editor.dragging_on(id))? {
            return fails("The card let go during the drag.");
        }
        self.release()
    }

    async fn file(
        &mut self,
        what: &Spot,
        grasp: &Grasp,
        to: &Value,
        folder: bool,
        sign: &Sign,
    ) -> Does<()> {
        let card = what.card.id.as_deref().ok_or(Stop::Halt)?;
        let target = Target::new(card, what.key());
        let path = to
            .as_str()
            .and_then(super::super::workspace::local)
            .ok_or_else(|| Stop::Fails("Choose a local path.".into()))?;
        let wanted = self.desk(|editor, _, _| editor.worker.snapshot.project.root.join(path))?;
        self.reach_part(card, grasp).await?;
        self.click().await?;
        self.type_path(&wanted, folder, None).await?;
        let fits = self.desk(|editor, _, _| {
            let Sign::Set(old, _) = sign else {
                return false;
            };
            editor.controls.wanting.as_ref() == Some(&target)
                && editor.setting(what).as_ref() == Some(old)
                && editor
                    .way_to_set(card, what.key(), to)
                    .ok()
                    .flatten()
                    .as_ref()
                    == Some(grasp)
        })?;
        if !fits {
            self.stroke("escape")?;
            return fails(format!(
                "{} changed or is gone. No file was chosen.",
                what.name()
            ));
        }
        self.pass(sign.clone())?;
        self.stroke("enter")?;
        self.until(SOON, "The file window didn't close.", |editor, _, cx| {
            (!editor.file_bar.read(cx).filing() && !editor.controls.pathing.contains_key(&target))
                .then_some(())
        })
        .await
    }

    async fn bring(
        &mut self,
        card: &str,
        key: &str,
        to: &Value,
        field: Option<&Grasp>,
    ) -> Does<()> {
        let mut goal = to.clone();
        let mut last = f64::INFINITY;
        let mut typed = std::collections::HashSet::new();
        let mut pulls = 0;
        let most = MOVES.max(3 * to.as_array().map_or(0, Vec::len));
        while pulls < most {
            let landed = self.desk(|editor, _, _| {
                editor
                    .worker
                    .snapshot
                    .interfaces
                    .get(card)
                    .and_then(|spec| spec.written(key))
                    .is_some_and(|written| same(written, &goal))
            })?;
            if landed {
                return Ok(());
            }
            let (cell, grows) = self.desk(|editor, _, _| {
                let cell = editor.cell(card, key, &goal);
                let typed = matches!(cell, Some((Grasp::Field { .. }, _)));
                (cell, typed && editor.grows(card, key, &goal))
            })?;
            let tries = match grows {
                true => self.aim(card, key, &goal).await?,
                false => None,
            };
            let gains = tries.as_ref().is_some_and(|(aimed, _)| {
                let best = aimed.best.as_ref();
                best.is_some_and(|best| best.off < aimed.was * NEARER) && aimed.was < last
            });
            if let Some((cell, value)) = cell.filter(|_| !gains) {
                if matches!(cell, Grasp::Button { .. }) {
                    pulls += 1;
                }
                if let Grasp::Field { path, .. } = &cell
                    && !typed.insert(path.clone())
                {
                    return fails(format!("{key}{path} did not keep {}.", told(&value)));
                }
                self.press_setting(card, &cell, &value).await?;
                self.lands(card, key, &goal).await?;
                continue;
            }
            let tries = match tries {
                Some(tries) => Some(tries),
                None => self.aim(card, key, &goal).await?,
            };
            let (aimed, aim) = tries.unzip();
            if let Some(Aimed { was: 0., .. }) = aimed {
                return Ok(());
            }
            let best = aimed.as_ref().and_then(|aimed| aimed.best.as_ref());
            let there = best
                .zip(aimed.as_ref())
                .is_some_and(|(best, aimed)| best.reaches(aimed.was) && best.spill == 0.);
            let hold = best.zip(aim).and_then(|(best, aim)| aim.hold(best, there));
            if let Some(field) = field.filter(|_| !there) {
                return self.press_setting(card, field, to).await;
            }
            if let Some(aimed) = &aimed {
                goal = aimed.goal.clone();
            }
            let nearer = best.zip(aimed.as_ref());
            let nearer =
                nearer.filter(|(best, aimed)| best.off < aimed.was * NEARER && aimed.was < last);
            let Some((hold, (_, aimed))) = hold.zip(nearer) else {
                return match last.is_finite() {
                    true => Ok(()),
                    false => fails("Nothing on the card brings it there."),
                };
            };
            last = aimed.was;
            pulls += 1;
            self.pull(card, key, &goal, hold).await?;
            self.lands(card, key, &goal).await?;
        }
        Ok(())
    }

    async fn lands(&mut self, card: &str, key: &str, goal: &Value) -> Does<()> {
        let start = Instant::now();
        self.engine(|editor, _| {
            let reached = editor
                .value_of(card, key)
                .is_some_and(|now| same(now, goal));
            let landed = if reached {
                editor.worker.applied(card)
            } else {
                start.elapsed() > RESTS && editor.worker.confirmed(card)
            };
            landed.then_some(())
        })
        .await
    }

    async fn aim(&mut self, card: &str, key: &str, to: &Value) -> Does<Option<(Aimed, Aim)>> {
        self.still(|editor, _| {
            let sum = |sum: Pos, handle: Handle| {
                sum + handle.bounds.origin + handle.bounds.bottom_right()
            };
            let handles = editor.handles(card)?.into_iter();
            Some(handles.fold(Pos::default(), sum))
        })
        .await?;
        let aim = self.desk(|editor, window, _| editor.aim_hand(card, key, to, window))?;
        let Some(aim) = aim else {
            return Ok(None);
        };
        let aimed = self.answer(&aim.answer).await?.map_err(Stop::Fails)?;
        if let Some(why) = aimed.refused {
            return fails(why);
        }
        Ok(Some((aimed, aim)))
    }

    async fn reach_exact(
        &mut self,
        size: f32,
        target: impl Fn(&Editor) -> Option<Pos>,
    ) -> Does<()> {
        self.beat(Beat::Glance).await?;
        self.glide(size.min(SOCKET), How::Drag, |editor, _| target(editor))
            .await
    }

    async fn pull(&mut self, card: &str, key: &str, to: &Value, hold: Hold) -> Does<()> {
        self.reach_exact(hold.size, |_| Some(hold.press)).await?;
        if !hold.grasp.drags() {
            self.beat(Beat::Aim).await?;
            self.down(hold.grasp.mouse()).await?;
            return self.release();
        }
        let at = self.at()?;
        let Hold {
            way, fine, exact, ..
        } = hold;
        if !self.desk(|editor, _, _| {
            editor
                .grasp_seat(card, &hold.grasp)
                .is_some_and(|seat| seat.contains(&at))
        })? {
            return fails("It slipped out of the hand.");
        }
        self.mark = Some(Mark::Part(card.to_owned(), hold.grasp.clone()));
        self.press(MouseButton::Left).await?;
        let start = if way.magnitude() > 0. { way } else { fine };
        if start.magnitude() > 0. && start.magnitude() < TREMBLE {
            let far = start * (2. * TREMBLE / start.magnitude()) as f32;
            self.glide(SOCKET, How::Drag, |_, _| Some(at + far)).await?;
        }
        self.glide(SOCKET, How::Drag, |_, _| Some(at + way)).await?;
        if fine.magnitude() > 0. {
            self.beat(Beat::Glance).await?;
            self.shift = true;
            self.glide(SOCKET, How::Drag, |_, _| Some(at + way + fine))
                .await?;
        }
        self.beat(Beat::Aim).await?;
        let held =
            self.desk(|editor, _, _| editor.held_target().is_some_and(|held| held.node == card))?;
        self.release()?;
        self.shift = false;
        if held && exact {
            self.desk(|editor, _, _| editor.worker.drag_field(card, key, to.clone()))?;
        }
        Ok(())
    }

    async fn reach_part(&mut self, card: &str, grasp: &Grasp) -> Does<()> {
        let mut size = 0.;
        let mut seat = |editor: &Editor| {
            let bounds = editor.grasp_seat(card, grasp)?;
            size = f32::from(bounds.size.width.min(bounds.size.height));
            Some(bounds.center())
        };
        self.still(|editor, _| seat(editor)).await?;
        self.beat(Beat::Glance).await?;
        self.glide(size, How::Press, |editor, _| {
            Some(editor.grasp_seat(card, grasp)?.center())
        })
        .await?;
        self.mark = Some(Mark::Part(card.to_owned(), grasp.clone()));
        Ok(())
    }

    async fn press_button(&mut self, card: &str, grasp: &Grasp, sign: Sign) -> Does<()> {
        let at = self.at()?;
        let ready = self.desk(|editor, window, cx| {
            editor.face_at(card, at, grasp.mouse(), window, cx)
                && editor
                    .grasp_seat(card, grasp)
                    .is_some_and(|seat| seat.contains(&at))
        })?;
        if !ready {
            return fails("The button is covered or has moved.");
        }
        self.begin_press(grasp.mouse())?;
        if !self.desk(|editor, _, _| editor.aimed.pressed.as_ref() == Some(grasp))? {
            return fails("The button didn't receive the press.");
        }
        self.pass(sign)?;
        self.beat(Beat::Press).await?;
        self.pause(HOLD).await?;
        self.release()
    }

    async fn press_setting(&mut self, card: &str, grasp: &Grasp, to: &Value) -> Does<()> {
        self.reach_part(card, grasp).await?;
        if let Grasp::Field { key, path, .. } = grasp {
            self.click().await?;
            self.until(SOON, "The field didn't open.", |editor, _, _| {
                let entry = editor.controls.entry.as_ref()?;
                let super::super::controls::Input::Field(field) = &entry.target else {
                    return None;
                };
                (field.target.node == *card && field.target.key == *key && field.path == *path)
                    .then_some(())
            })
            .await?;
            self.beat(Beat::Glance).await?;
            let text = grasp.typed(to);
            match text.is_empty() {
                true => self.stroke("backspace")?,
                false => self.write(&text).await?,
            }
            self.beat(Beat::Glance).await?;
            if to.is_array() {
                self.desk(|editor, _, _| {
                    if let Some(entry) = &mut editor.controls.entry
                        && let super::super::controls::Input::Field(field) = &mut entry.target
                    {
                        field.exact = Some(Box::new(to.clone()));
                    }
                })?;
            }
            return self.stroke("enter");
        }
        self.beat(Beat::Aim).await?;
        self.click().await
    }

    pub async fn point(&mut self, at: &Spot, say: Option<&str>) -> Does<()> {
        if self.plays() {
            let card = at.card.id.clone().unwrap_or_default();
            self.show(|editor| editor.extent([card.as_str()])).await?;
        }
        self.mouse(pos(-1., -1.))?;
        self.light = true;
        let there = self
            .glide(SOCKET, How::Show, |editor, _| editor.spot_seen(at))
            .await;
        self.light = false;
        there?;
        let here = self.at()?;
        if !self.desk(|editor, window, cx| editor.canvas_at(here, window, cx))? {
            return fails(format!("Something covers {}.", at.name()));
        }
        self.seat(|seat| {
            seat.pointer.on = Some(at.clone());
            seat.pointer.since = Instant::now();
            seat.pointer.says = say.map(str::to_owned);
        })
    }
}

fn roomy(at: Pos, far: f32, free: impl Fn(&Pos) -> bool) -> bool {
    let around = [-far, 0., far];
    around
        .iter()
        .all(|x| around.iter().all(|y| free(&(at + pos(*x, *y)))))
}

impl Editor {
    fn dragging_on(&self, id: &str) -> bool {
        self.worker.snapshot.interfaces.contains_key(id)
            && self
                .drag
                .as_ref()
                .and_then(Drag::control)
                .is_some_and(|held| held.node == id)
    }

    fn meets(
        &self,
        mark: &Mark,
        at: Pos,
        button: MouseButton,
        window: &Window,
        cx: &gpui::App,
    ) -> bool {
        let near = |seat: Option<Pos>, size: f32| {
            seat.is_some_and(|seat| (seat - at).magnitude() < f64::from(size))
        };
        match mark {
            Mark::Card(id) => self.face_at(id, at, MouseButton::Right, window, cx),
            Mark::Slotted(id) => near(self.slot_grip(id), HEADER / 2.),
            Mark::Part(card, grasp) => {
                (self.popup.is_some() || self.face_at(card, at, button, window, cx))
                    && self
                        .grasp_seat(card, grasp)
                        .is_some_and(|seat| seat.contains(&at))
            }
            Mark::Socket(own) => {
                let under = self.target_at(at, Some(MouseButton::Right));
                self.canvas_at(at, window, cx)
                    && under.is_some_and(|(_, socket)| socket.as_ref() == Some(own))
            }
            Mark::Cable(wire) => {
                self.canvas_at(at, window, cx)
                    && self.target_at(at, Some(MouseButton::Right)).is_none()
                    && self.wire_at(at) == Some(wire)
            }
            Mark::Copy(card) => near(self.authoring.copy_sign(card, cx), SIGN / 2.),
            Mark::Tile(kind) => near(self.tile_seat(kind), TILE / 2.) || self.tile_waits(kind, at),
            Mark::Petal(menu, word) => {
                self.menu_is(menu) && near(self.petal_seat(word, cx).map(|seat| seat.0), PETAL / 2.)
            }
            Mark::Project(_) | Mark::Folder(_) | Mark::Tab(..) => false,
        }
    }

    fn face_at(
        &self,
        card: &str,
        at: Pos,
        button: MouseButton,
        window: &Window,
        cx: &gpui::App,
    ) -> bool {
        self.canvas_at(at, window, cx)
            && matches!(self.target_at(at, Some(button)), Some((id, None)) if id == card)
    }

    fn hits_socket(&self, at: Pos, end: &Endpoint, input: bool) -> bool {
        let hit = if input {
            self.node_at(at)
        } else if self.wire_source.is_none() {
            self.target_at(at, Some(MouseButton::Left))
        } else {
            return false;
        };
        matches!(hit, Some((_, Some(own))) if own.input == input && own.endpoint == *end)
    }

    pub(super) fn socket_seen(&self, end: &Endpoint, input: bool) -> Option<Pos> {
        let seat = if self.pose(&end.node)?.visible {
            self.socket_point(end, input)?
        } else {
            self.rail_port(end, input)?.0.at
        };
        Some(self.camera.project(seat))
    }

    pub(in crate::editor) fn spot_seen(&self, spot: &Spot) -> Option<Pos> {
        let card = spot.card.id.as_deref()?;
        let bounds = self.card_seen(card)?;
        let corner = bounds.bottom_right() - pos(18., 14.);
        match &spot.part {
            Some((side @ (Side::Input | Side::Output), ..)) => {
                let input = *side == Side::Input;
                let seat = spot.end().and_then(|end| self.socket_seen(&end, input));
                seat.or(Some(corner))
            }
            _ => Some(corner),
        }
    }

    pub(super) fn card_grip(&self, id: &str, window: &Window, cx: &gpui::App) -> Option<Pos> {
        const ALONG: [f32; 5] = [0.5, 0.35, 0.65, 0.2, 0.8];
        let view = placement::window(self.canvas_size(window));
        let card = self.card_seen(id)?;
        let head = self.screen_pose(id)?.bounds(self.shown(id)?.header);
        let on = |room: Bounds<Pixels>, x: f32, y: f32| {
            room.origin + gpui::point(room.size.width * x, room.size.height * y)
        };
        let own = |at: &Pos| {
            let under = self.target_at(*at, Some(MouseButton::Right));
            view.contains(at)
                && self.canvas_at(*at, window, cx)
                && under.is_some_and(|(card, socket)| card == id && socket.is_none())
        };
        let heads = ALONG.into_iter().map(|x| on(head, x, 0.5));
        let grid = (1..12).flat_map(|y| (1..12).map(move |x| (x as f32 / 12., y as f32 / 12.)));
        let mut spots = heads.chain(grid.map(|(x, y)| on(card, x, y)));
        spots.find(|at| roomy(*at, 0.2 * HEADER, own))
    }

    fn cable_grip(&self, wire: &Connection, window: &Window, cx: &gpui::App) -> Option<Pos> {
        let view = placement::window(self.canvas_size(window));
        let mut spots = self.wire_spots(wire).into_iter();
        spots.find(|at| {
            view.contains(at)
                && self.canvas_at(*at, window, cx)
                && self.target_at(*at, Some(MouseButton::Right)).is_none()
                && self.wire_at(*at) == Some(wire)
        })
    }

    pub(super) fn bare_at(&self, at: Pos, window: &Window, cx: &gpui::App) -> bool {
        self.target_at(at, Some(MouseButton::Right)).is_none()
            && self.wire_at(at).is_none()
            && self.canvas_at(at, window, cx)
    }
}

fn free_paper(
    area: Bounds<Pixels>,
    middle: Pos,
    margin: f32,
    free: impl Fn(&Pos) -> bool,
) -> Option<Pos> {
    let rings = (1..24).flat_map(|ring| {
        let far = 24. * ring as f32;
        (0..12).map(move |turn| {
            let way = turn as f32 * std::f32::consts::TAU / 12.;
            middle + pos(way.cos() * far, way.sin() * far)
        })
    });
    let across =
        |length: Pixels| (0..(f32::from(length) / 24.) as usize).map(|i| 12. + 24. * i as f32);
    let grid = across(area.size.height)
        .flat_map(|y| across(area.size.width).map(move |x| area.origin + pos(x, y)));
    std::iter::once(middle)
        .chain(rings)
        .chain(grid)
        .find(|at| roomy(*at, margin, &free))
}
