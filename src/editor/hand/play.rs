use super::{
    super::{
        BAR, Editor, Pos, Socket,
        controls::Target,
        history::Way,
        placement, pos,
        tabs::Tabs,
        view::{Asks, Petal},
    },
    Seat,
    grasp::{Aim, Grasp, Handle, Hold, same},
    names::Side,
    proof::Sign,
    scene::Facts,
    step::{Beside, Deed, Menu, Of, Spot, Whom, told},
    wrist::{Beat, How, Stroke, Wrist},
};
use futures::{channel::oneshot, future::select};
use gemma::{Aimed, Connection, Endpoint};
use gpui::{
    AsyncWindowContext, Bounds, Context, KeyUpEvent, Keystroke, Modifiers, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, WeakEntity, Window, px,
};
use serde_json::Value;
use std::{
    sync::mpsc::TryRecvError,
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
const SLOW: &str = "Gemma was too busy.";

pub enum Stop {
    Halt,
    Fails(String),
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
    cx: AsyncWindowContext,
    guest: usize,
    term: Term,
    step: Option<String>,
    clicks: usize,
    shift: bool,
    light: bool,
}

pub fn reading(text: &str) -> u64 {
    (1200 + 55 * text.chars().count() as u64).min(7000)
}

impl Player {
    pub fn new(tabs: WeakEntity<Tabs>, cx: &AsyncWindowContext, guest: usize, term: Term) -> Self {
        Self {
            tabs,
            cx: cx.clone(),
            guest,
            term,
            step: None,
            clicks: 1,
            shift: false,
            light: false,
        }
    }

    pub async fn run(mut self) {
        while let Ok(Some(step)) = self.with(Tabs::next_step) {
            self.step = Some(step.id);
            let done = match step.proof {
                Some(_) => self.proven().await,
                None => self.turn_to(&step.deed).await,
            };
            let step = self.step.take();
            let failed = match done {
                Ok(()) => continue,
                Err(Stop::Fails(why)) => step.zip(Some(why)),
                Err(Stop::Halt) => None,
            };
            if self.free().and_then(|()| self.let_go()).is_err() {
                return;
            }
            if let Some((step, why)) = failed {
                let _ = self.tell(|tabs| tabs.hand.queue.fail(&step, &why));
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
            let (proof, stays) = self.with(|tabs, cx| {
                let proof = tabs.prove(&step, cx);
                (proof, tabs.hand.queue.seat(&step).is_some())
            })?;
            if !stays {
                self.step = None;
            }
            match proof {
                Some(proof) => return proof.map_err(Stop::Fails),
                None if Instant::now() > late => return fails(SLOW),
                None => {}
            }
        }
        Ok(())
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
            for (at, queued) in batch.steps.iter().enumerate() {
                let Deed::Set { what, to } = &queued.deed else {
                    continue;
                };
                let Some(end) = what.end() else { continue };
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
        if let Err(why) = self.until(LONG, |_, _, _| answer.try_recv().ok()).await? {
            self.tell(|tabs| tabs.hand.queue.reject(&step, &why))?;
            return Err(Stop::Halt);
        }
        Ok(())
    }

    async fn turn_to(&mut self, deed: &Deed) -> Does<()> {
        self.check_values().await?;
        self.beat(Beat::Next).await?;
        self.tidy().await?;
        self.play(deed).await
    }

    fn free(&mut self) -> Does<()> {
        self.desk(|editor, window, cx| editor.hands_free(false, window, cx))
    }

    async fn tidy(&mut self) -> Does<()> {
        const TRIES: usize = 3;
        for _ in 0..TRIES {
            let open = self.desk(|editor, _, cx| editor.open_things(cx).is_some())?;
            if !open {
                return Ok(());
            }
            self.hush()?;
            self.stroke("escape")?;
            self.pause(300).await?;
        }
        self.free()?;
        match self.desk(|editor, _, cx| editor.open_things(cx))? {
            Some(open) => fails(format!("Open is {open}, and it doesn't close.")),
            None => Ok(()),
        }
    }

    async fn play(&mut self, deed: &Deed) -> Does<()> {
        match deed {
            Deed::Place {
                kind, base, beside, ..
            } => {
                let beside = beside.as_ref();
                let beside = beside.and_then(|(side, card)| Some((*side, card.id.as_deref()?)));
                self.place(kind, base, beside).await
            }
            Deed::Drop { card, into } => self.drop_card(card, into.as_ref()).await,
            Deed::Connect { from, to } => self.connect(from, to).await,
            Deed::Set { what, to } => self.set(what, to).await,
            Deed::Press { card, button } => self.push(card, button).await,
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

    async fn frame(&mut self) -> Does<()> {
        let (tell, told) = oneshot::channel::<()>();
        let asked = self.cx.update(|window, _| {
            window.on_next_frame(move |_, _| {
                let _ = tell.send(());
            });
        });
        asked.map_err(|_| Stop::Halt)?;
        let late = self.cx.background_executor().timer(LATE);
        select(told, Box::pin(late)).await;
        self.stands()
    }

    async fn pause(&mut self, milliseconds: u64) -> Does<()> {
        let end = Instant::now() + Duration::from_millis(milliseconds);
        self.stands()?;
        while Instant::now() < end {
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
        let done = self
            .cx
            .update(|window, cx| front.update(cx, |editor, cx| work(editor, window, cx)));
        done.map_err(|_| Stop::Halt)
    }

    async fn until<T>(
        &mut self,
        limit: Duration,
        mut seek: impl FnMut(&mut Editor, &mut Window, &mut Context<Editor>) -> Option<T>,
    ) -> Does<T> {
        let end = Instant::now() + limit;
        loop {
            self.frame().await?;
            if let Some(found) = self.desk(&mut seek)? {
                return Ok(found);
            }
            if Instant::now() > end {
                return fails(SLOW);
            }
        }
    }

    async fn still(
        &mut self,
        mut seek: impl FnMut(&mut Editor, &mut Context<Editor>) -> Option<Pos>,
    ) -> Does<Pos> {
        let mut last: Option<(Pos, Instant)> = None;
        self.until(SOON, |editor, _, cx| {
            let now = seek(editor, cx);
            let same = last.zip(now);
            let same = same.filter(|((last, _), now)| (*last - *now).magnitude() < 0.5);
            let since = same.map_or_else(Instant::now, |((_, since), _)| since);
            last = now.map(|now| (now, since));
            now.filter(|_| since.elapsed() > RESTS)
        })
        .await
    }

    fn wrist<T>(&mut self, does: impl FnOnce(&mut Wrist) -> T) -> Does<T> {
        let guest = self.guest;
        let done = self.with(|tabs, _| Some(does(&mut tabs.hand.seat_mut(guest)?.wrist)));
        done?.ok_or(Stop::Halt)
    }

    async fn beat(&mut self, beat: Beat) -> Does<()> {
        let long = self.wrist(|wrist| wrist.beat(beat))?;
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
        let sent = self.cx.update(|window, cx| {
            window.dispatch_event(event, cx);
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
        let from = self.at()?;
        let mut reach = None;
        let mut time = Duration::ZERO;
        let mut last = Instant::now();
        loop {
            let Some(to) = self.desk(|editor, _, cx| goal(editor, cx))? else {
                return fails("It went out of sight.");
            };
            if reach.is_none() {
                reach = Some((to, self.wrist(|wrist| wrist.reach(from, to, size, how))?));
            }
            let (first, reach) = reach.as_ref().expect("a way");
            time += last.elapsed().min(STRIDE);
            last = Instant::now();
            let at = if reach.done(time) && how != How::Press {
                to
            } else {
                reach.at(time) + (to - *first) * reach.share(time)
            };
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
        let position = self.at()?;
        self.seat(|seat| seat.pointer.holds = Some(button))?;
        let (modifiers, click_count) = (self.modifiers(), self.clicks);
        self.event(PlatformInput::MouseDown(MouseDownEvent {
            button,
            position,
            modifiers,
            click_count,
            first_mouse: false,
        }))?;
        self.beat(Beat::Press).await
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
            window.dispatch_keystroke(stroke.clone(), cx);
            window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke: stroke }), cx);
        });
        typed.map_err(|_| Stop::Halt)
    }

    async fn write(&mut self, text: &str) -> Does<()> {
        let strokes = self.wrist(|wrist| wrist.types(text))?;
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

    async fn show(&mut self, room: impl FnOnce(&Editor) -> Option<Bounds<Pixels>>) -> Does<()> {
        let there = |editor: &Editor| editor.camera == editor.destination();
        let moves = self.desk(|editor, window, cx| {
            if let Some(room) = room(editor) {
                editor.reveal(room, window.viewport_size());
                editor.redraw(cx);
            }
            !there(editor) || !editor.glides.rest()
        })?;
        self.until(SOON, |editor, _, _| {
            (there(editor) && editor.glides.rest()).then_some(())
        })
        .await?;
        match moves {
            true => self.beat(Beat::Seen).await,
            false => Ok(()),
        }
    }

    async fn place(&mut self, kind: &str, base: &str, beside: Option<(Beside, &str)>) -> Does<()> {
        let (goal, room) = self.desk(|editor, window, _| {
            let goal = editor.seat_beside(kind, beside, window.viewport_size());
            let (_, footprint) = editor.shape_of(kind, None);
            (goal, footprint + goal)
        })?;
        self.show(|_| Some(room)).await?;
        let middle = self.desk(|editor, _, _| editor.camera.project(room.center()))?;
        self.unfold_paper(middle).await?;
        self.follow(&["New node".into()]).await?;
        self.click().await?;
        self.seek_tile(kind, base).await?;
        self.press(MouseButton::Left).await?;
        self.glide(PAPER, How::Drag, |editor, _| {
            let (header, _) = editor.shape_of(kind, None);
            Some(editor.camera.project(goal + header.center()))
        })
        .await?;
        self.beat(Beat::Aim).await?;
        let before = self.desk(|editor, _, _| editor.cards_there())?;
        self.pass(Sign::Placed(before))?;
        self.release()?;
        self.proven().await
    }

    async fn seek_tile(&mut self, kind: &str, base: &str) -> Does<()> {
        self.until(SOON, |editor, _, _| editor.library_open().then_some(()))
            .await?;
        self.beat(Beat::Seen).await?;
        self.write(base).await?;
        self.still(|editor, cx| editor.tile_seat(kind, cx)).await?;
        self.beat(Beat::Seen).await?;
        self.glide(TILE, How::Press, |editor, cx| editor.tile_seat(kind, cx))
            .await
    }

    async fn reach_paper(&mut self, near: Pos) -> Does<()> {
        let switch = self.with(|tabs, _| tabs.hand.switch.get().dilate(px(24.)))?;
        let paper = self.desk(|editor, window, cx| {
            editor.free_paper(near, |at| !switch.contains(at), window, cx)
        })?;
        let Some(paper) = paper else {
            return fails("There is no free paper in sight.");
        };
        self.glide(PAPER, How::Press, |_, _| Some(paper)).await
    }

    async fn unfold_paper(&mut self, near: Pos) -> Does<()> {
        self.reach_paper(near).await?;
        self.press(MouseButton::Right).await?;
        self.release()?;
        self.unfolded().await
    }

    async fn unfolded(&mut self) -> Does<()> {
        self.until(SOON, |editor, _, _| {
            (editor.flower_depth() == Some(0)).then_some(())
        })
        .await
    }

    async fn unfold(&mut self, of: &Of) -> Does<()> {
        let mut stay = false;
        match of {
            Of::Paper => {
                let near = self.at()?;
                return self.unfold_paper(near).await;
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
            }
        }
        self.press(MouseButton::Right).await?;
        if stay {
            self.pause(STAY).await?;
        }
        self.release()?;
        self.unfolded().await
    }

    async fn reach_card(&mut self, id: &str) -> Does<()> {
        let grip = self.desk(|editor, window, _| editor.card_grip(id, window))?;
        let Some(grip) = grip else {
            return fails("Other cards cover it.");
        };
        self.glide(HEADER, How::Press, |_, _| Some(grip)).await
    }

    async fn reach_cards(&mut self, ids: &[String]) -> Does<()> {
        self.show(|editor| editor.extent(ids.iter().map(String::as_str)))
            .await?;
        let chosen = self.desk(|editor, _, _| editor.groupable())?;
        let same = chosen.len() == ids.len() && ids.iter().all(|id| chosen.contains(id));
        let first = ids.first().expect("a card");
        if !same && chosen.contains(first) {
            let near = self.at()?;
            self.reach_paper(near).await?;
            self.click().await?;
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
        let Some(end) = spot.end() else {
            return fails("The card is not there.");
        };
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
        let free = self.desk(|editor, _, _| {
            let under = editor.target_at(at, Some(MouseButton::Right));
            under.is_some_and(|(_, socket)| socket.is_some_and(|socket| socket == own))
        })?;
        match free {
            true => Ok(()),
            false => fails(format!("Something covers {}.", spot.name())),
        }
    }

    async fn reach_cable(&mut self, from: &Spot, to: &Spot) -> Does<()> {
        let (Some(start), Some(end)) = (from.end(), to.end()) else {
            return fails("The card is not there.");
        };
        let cards = [&start, &end].map(|end| end.node.clone());
        self.show(|editor| editor.extent(cards.iter().map(String::as_str)))
            .await?;
        let spot = self.desk(|editor, window, _| {
            let mut wires = editor.worker.snapshot.graph.connections.iter();
            let wire = wires.find(|wire| wire.from == start && wire.to == end)?;
            Some(editor.cable_grip(wire, window))
        })?;
        let Some(spot) = spot else {
            return fails("The cable is not there.");
        };
        let Some(spot) = spot else {
            return fails("Something covers the cable.");
        };
        let size = CABLE * self.desk(|editor, _, _| editor.camera.scale())?;
        self.glide(size, How::Press, |_, _| Some(spot)).await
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
                if !more && depth + 1 == path.len() {
                    return Ok(());
                }
                let level = self.desk(|editor, _, _| editor.flower_depth())?;
                self.click().await?;
                self.until(SOON, |editor, _, _| {
                    (editor.flower_depth() > level).then_some(())
                })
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
        let found = self.desk(|editor, _, cx| {
            let petals = editor.open_petals(cx)?;
            let petal = Petal::find(&petals, &menu.choose).filter(|petal| petal.there)?;
            Some((petal.path.clone(), petal.asks))
        })?;
        let Some((path, asks)) = found else {
            return fails(format!("“{word}” isn't in the menu of {of} now."));
        };
        self.follow(&path).await?;
        if let Some(say) = &menu.say {
            self.say(say).await?;
            return self.land(format!(
                "Pointed at {word} in the menu of {of}. The menu is still open."
            ));
        }
        let sign = Sign::Chosen(before, asks == Asks::Words);
        match (asks, &menu.with) {
            (Asks::Node, Some(with)) => {
                self.click().await?;
                let kind = self.desk(|editor, _, _| editor.kind_called(with))?;
                let (kind, base) = kind.map_err(Stop::Fails)?;
                self.seek_tile(&kind, &base).await?;
                self.decide_twice(sign).await?;
                self.until(SOON, |editor, _, _| editor.picker.is_none().then_some(()))
                    .await?;
            }
            (Asks::Line(_) | Asks::Words, with) => {
                self.click().await?;
                self.name(with.as_deref(), sign).await?;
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
        let answer = self.until(SOON, |editor, _, _| {
            let refused = editor.remark.as_ref().and_then(|remark| remark.refusal());
            let there = (editor.asks_words() == open).then_some(Ok(()));
            refused.map(|why| Err(why.to_owned())).or(there)
        });
        answer.await?.map_err(Stop::Fails)
    }

    async fn name(&mut self, name: Option<&str>, sign: Sign) -> Does<()> {
        self.line(true).await?;
        self.beat(Beat::Seen).await?;
        match name {
            Some("") => self.stroke("backspace")?,
            Some(name) => self.write(name).await?,
            None => {}
        }
        self.beat(Beat::Glance).await?;
        self.pass(sign)?;
        self.stroke("enter")?;
        self.line(false).await
    }

    async fn travel(&mut self, way: Way) -> Does<()> {
        let near = self.at()?;
        self.unfold_paper(near).await?;
        let mut there = false;
        while self.step.is_some() {
            let next = self.desk(|editor, _, _| editor.history.entries(way, 1))?;
            let Some(entry) = next.first() else {
                return fails(way.nothing());
            };
            if !there {
                self.follow(&[way.name().into()]).await?;
                there = true;
            }
            let before = self.facts()?;
            self.decide(Sign::Travelled(*entry, before)).await?;
            self.proven().await?;
        }
        self.beat(Beat::Glance).await?;
        self.stroke("escape")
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
                    Some((id.clone(), Some(id.clone())))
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
                    Some((near.1, snapshot.routes.home(&group.id).map(str::to_owned)))
                }
            }
        })?;
        let Some((target, home)) = target else {
            return fails("The group is gone.");
        };
        self.show(|editor| editor.extent([id, &target])).await?;
        self.reach_cards(&[id.into()]).await?;
        self.press(MouseButton::Left).await?;
        if !self.desk(|editor, _, _| editor.carries())? {
            return fails("The card slipped out of the hand.");
        }
        self.glide(PAPER, How::Drag, |editor, _| {
            Some(editor.card_seen(&target)?.center())
        })
        .await?;
        self.beat(Beat::Aim).await?;
        self.pass(Sign::Dropped(home))?;
        self.release()?;
        self.proven().await
    }

    async fn connect(&mut self, from: &Spot, to: &Spot) -> Does<()> {
        let (Some(start), Some(end)) = (from.end(), to.end()) else {
            return fails("The card is not there.");
        };
        if self.desk(|editor, _, _| editor.joined(from, to))? {
            return self.land(format!(
                "{} -> {} was there already.",
                from.name(),
                to.name()
            ));
        }
        let cards = [&start, &end].map(|end| end.node.clone());
        self.show(|editor| editor.extent(cards.iter().map(String::as_str)))
            .await?;
        let size = SOCKET * self.desk(|editor, _, _| editor.camera.scale())?;
        self.glide(size, How::Press, |editor, _| {
            editor.socket_seen(&start, false)
        })
        .await?;
        let at = self.at()?;
        let free = self.desk(|editor, _, _| {
            let under = editor.target_at(at, Some(MouseButton::Left));
            under.is_some_and(|(_, socket)| {
                socket.is_some_and(|socket| !socket.input && socket.endpoint == start)
            })
        })?;
        if !free {
            return fails(format!("Something covers {}.", from.name()));
        }
        self.press(MouseButton::Left).await?;
        self.glide(size, How::Drag, |editor, _| editor.socket_seen(&end, true))
            .await?;
        self.beat(Beat::Aim).await?;
        self.pass(Sign::Joined)?;
        self.release()?;
        self.proven().await
    }

    async fn set(&mut self, what: &Spot, to: &Value) -> Does<()> {
        let Some(Endpoint {
            node: card,
            port: key,
        }) = what.end()
        else {
            return fails("The card is not there.");
        };
        let to = &self
            .desk(|editor, _, _| editor.goal(&card, &key, to))?
            .map_err(Stop::Fails)?;
        let grasp = self.desk(|editor, _, _| editor.way_to_set(&card, &key, to))?;
        let grasp = grasp.map_err(Stop::Fails)?;
        let to = &match &grasp {
            Some(Grasp::File { folder, .. }) => {
                let root = self.desk(|editor, _, _| editor.worker.snapshot.project.root.clone())?;
                let path = to
                    .as_str()
                    .and_then(super::super::workspace::local)
                    .ok_or_else(|| Stop::Fails("Choose a local path.".into()))?;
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
        let sign = Sign::Set(old, to.clone());
        if !matches!(grasp, Some(Grasp::File { .. })) {
            self.desk(|editor, _, _| editor.worker.begin_setting(&card))?;
        }
        match &grasp {
            Some(opener @ Grasp::Open(_)) => {
                self.reach_part(&card, opener).await?;
                self.click().await?;
                let field = self
                    .until(SOON, |editor, _, _| {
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

    async fn push(&mut self, card: &Whom, button: &str) -> Does<()> {
        let Some(id) = card.id.as_deref() else {
            return fails("The card is not there.");
        };
        self.show(|editor| editor.extent([id])).await?;
        let found = self.desk(|editor, _, _| editor.button(id, &card.name, button))?;
        let (label, grasp) = found.map_err(Stop::Fails)?;
        let old = self.desk(|editor, _, _| editor.settings(id))?;
        self.desk(|editor, _, cx| editor.mark_card(Some(id), cx))?;
        self.press_button(id, &grasp, Sign::Pushed(label, old))
            .await?;
        self.desk(|editor, _, cx| editor.mark_card(None, cx))?;
        self.proven().await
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
        let mut text = wanted.to_string_lossy().into_owned();
        if folder && !text.ends_with(std::path::is_separator) {
            text.push(std::path::MAIN_SEPARATOR);
        }
        self.reach_part(card, grasp).await?;
        self.click().await?;
        self.until(SOON, |editor, window, cx| {
            (editor.file_bar.read(cx).filing()
                && editor.browser.read(cx).ready_for_path(window, cx))
            .then_some(())
        })
        .await?;
        self.beat(Beat::Seen).await?;
        self.key(Keystroke {
            key: "a".into(),
            modifiers: Modifiers {
                control: !cfg!(target_os = "macos"),
                platform: cfg!(target_os = "macos"),
                ..Default::default()
            },
            ..Default::default()
        })?;
        self.write(&text).await?;
        let offered = self
            .until(SOON, |editor, _, cx| {
                editor.browser.read(cx).offers_path(&text, &wanted, cx)
            })
            .await?;
        if !offered {
            return fails(format!("Gemma's file window does not offer “{text}”."));
        }
        self.beat(Beat::Seen).await?;
        let fits = self.desk(|editor, _, cx| {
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
                && editor.browser.read(cx).offers_path(&text, &wanted, cx) == Some(true)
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
        self.until(SOON, |editor, _, cx| {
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
        for _ in 0..MOVES {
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
            let (aimed, aim) = self.aim(card, key, &goal).await?.unzip();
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
            let cell = self.desk(|editor, _, _| editor.cell(card, key, &goal))?;
            if let Some((cell, to)) = cell.filter(|_| !there) {
                self.press_setting(card, &cell, &to).await?;
                self.lands(card).await?;
                continue;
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
            self.pull(card, key, &goal, hold).await?;
            self.lands(card).await?;
        }
        Ok(())
    }

    async fn lands(&mut self, card: &str) -> Does<()> {
        let start = Instant::now();
        self.until(LONG, |editor, _, _| {
            let landed = start.elapsed() > RESTS && editor.worker.shows_edits(card);
            landed.then_some(())
        })
        .await?;
        Ok(())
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
        let end = Instant::now() + LONG;
        loop {
            self.frame().await?;
            match aim.answer.try_recv() {
                Ok(Ok(Aimed {
                    refused: Some(why), ..
                }))
                | Ok(Err(why)) => return fails(why),
                Ok(Ok(aimed)) => return Ok(Some((aimed, aim))),
                Err(TryRecvError::Empty) if Instant::now() < end => {}
                Err(_) => return fails(SLOW),
            }
        }
    }

    async fn pull(&mut self, card: &str, key: &str, to: &Value, hold: Hold) -> Does<()> {
        self.beat(Beat::Glance).await?;
        self.glide(hold.size.min(SOCKET), How::Drag, |_, _| Some(hold.press))
            .await?;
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
        self.press(MouseButton::Left).await?;
        if way.magnitude() > 0. && way.magnitude() < TREMBLE {
            let far = way * (2. * TREMBLE / way.magnitude()) as f32;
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
        .await
    }

    async fn press_button(&mut self, card: &str, grasp: &Grasp, sign: Sign) -> Does<()> {
        self.reach_part(card, grasp).await?;
        self.beat(Beat::Aim).await?;
        self.pass(sign)?;
        self.down(grasp.mouse()).await?;
        self.pause(HOLD).await?;
        self.release()
    }

    async fn press_setting(&mut self, card: &str, grasp: &Grasp, to: &Value) -> Does<()> {
        self.reach_part(card, grasp).await?;
        if matches!(grasp, Grasp::Field { .. }) {
            self.click().await?;
            self.until(SOON, |editor, _, _| {
                let entry = editor.controls.entry.as_ref()?;
                (entry.target.target().node == *card).then_some(())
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
        self.seat(|seat| {
            seat.pointer.on = Some(at.clone());
            seat.pointer.since = Instant::now();
            seat.pointer.says = say.map(str::to_owned);
        })
    }
}

fn roomy(at: Pos, size: f32, free: impl Fn(&Pos) -> bool) -> bool {
    let far = 0.2 * size;
    let around = [-far, 0., far];
    around
        .iter()
        .all(|x| around.iter().all(|y| free(&(at + pos(*x, *y)))))
}

impl Editor {
    pub(super) fn socket_seen(&self, end: &Endpoint, input: bool) -> Option<Pos> {
        Some(self.camera.project(self.socket_point(end, input)?))
    }

    pub(in crate::editor) fn spot_seen(&self, spot: &Spot) -> Option<Pos> {
        let card = spot.card.id.as_deref()?;
        let bounds = self.card_seen(card)?;
        let corner = bounds.bottom_right() - pos(18., 14.);
        match &spot.part {
            Some((side @ (Side::Input | Side::Output), ..)) => {
                let end = spot.end()?;
                let input = *side == Side::Input;
                self.socket_seen(&end, input).or(Some(corner))
            }
            _ => Some(corner),
        }
    }

    fn card_grip(&self, id: &str, window: &Window) -> Option<Pos> {
        const ALONG: [f32; 5] = [0.5, 0.35, 0.65, 0.2, 0.8];
        let view = placement::window(window.viewport_size());
        let card = self.card_seen(id)?;
        let header = self.layouts.get(id)?.header;
        let head = Bounds::new(
            card.origin + header.origin * self.camera.scale(),
            self.camera.project_size(header.size),
        );
        let on = |room: Bounds<Pixels>, x: f32, y: f32| {
            room.origin + gpui::point(room.size.width * x, room.size.height * y)
        };
        let own = |at: &Pos| {
            let under = self.target_at(*at, Some(MouseButton::Right));
            view.contains(at)
                && at.y > px(BAR)
                && under.is_some_and(|(card, socket)| card == id && socket.is_none())
        };
        let heads = ALONG.into_iter().map(|x| on(head, x, 0.5));
        let grid = (1..12).flat_map(|y| (1..12).map(move |x| (x as f32 / 12., y as f32 / 12.)));
        let mut spots = heads.chain(grid.map(|(x, y)| on(card, x, y)));
        spots.find(|at| roomy(*at, HEADER, own))
    }

    fn cable_grip(&self, wire: &Connection, window: &Window) -> Option<Pos> {
        let view = placement::window(window.viewport_size());
        let mut spots = self.wire_spots(wire).into_iter();
        spots.find(|at| {
            view.contains(at)
                && at.y > px(BAR)
                && self.target_at(*at, Some(MouseButton::Right)).is_none()
                && self.wire_at(*at) == Some(wire)
        })
    }

    fn free_paper(
        &self,
        middle: Pos,
        bare: impl Fn(&Pos) -> bool,
        window: &Window,
        cx: &gpui::App,
    ) -> Option<Pos> {
        let view = placement::window(window.viewport_size());
        let free = |at: &Pos| {
            view.contains(at)
                && bare(at)
                && at.y > px(BAR)
                && self.target_at(*at, Some(MouseButton::Right)).is_none()
                && self.wire_at(*at).is_none()
                && !self.on_player(*at, cx)
        };
        let rings = (0..24).flat_map(|ring| {
            let far = 24. * ring as f32;
            (0..12).map(move |turn| {
                let way = turn as f32 * std::f32::consts::TAU / 12.;
                middle + pos(way.cos() * far, way.sin() * far)
            })
        });
        let mut spots = rings.filter(|at| roomy(*at, PAPER, free));
        spots.next()
    }
}
