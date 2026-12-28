use super::{
    art::{Art, lively},
    palette::{
        CORNER, CREAM, CREASE, FADED, GREEN, INK, PINK, SAYING, SKY, SMALL_WORD, VIOLET, YELLOW,
    },
    *,
};
use crate::editor::{
    motion::{self, Spring},
    playback::Command,
};

const SPEEDS: [(f64, &str); 5] = [(0.25, "¼"), (0.5, "½"), (1., "1"), (2., "2"), (4., "4")];
const RATES: [(u32, usize, u32); 4] = [
    (60, 3, SKY),
    (120, 5, PINK),
    (240, 8, YELLOW),
    (1000, 13, CREAM),
];
const BELOW: f32 = 16.;
const HIGH: f32 = 72.;
const HIGHER: f32 = 132.;
const WIDE: f32 = 800.;
const NARROW: f32 = 436.;
const TIME: f32 = 146.;
const STOP: f32 = 38.;
const EDGE: f32 = 3.;
const NOTCH: f32 = 20.;
const LIGHTS: (f32, f32) = (620., 33.);
const SLIDES: (f32, f32) = (1400., 75.);

pub(in crate::editor) struct Player {
    open: bool,
    over: Option<usize>,
    lit: [Spring; 4],
    knob: Spring,
    grip: Option<f32>,
    asked: Option<f64>,
    rolled: f32,
    rail: Gap,
    place: Bounds<Pixels>,
    seen: Option<Instant>,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            open: false,
            over: None,
            lit: Default::default(),
            knob: Spring::rest(seat(1.)),
            grip: None,
            asked: None,
            rolled: 0.,
            rail: Gap::default(),
            place: Bounds::default(),
            seen: None,
        }
    }
}

fn seat(rate: f64) -> f32 {
    (rate.log2() as f32 + 2.).clamp(0., SPEEDS.len() as f32 - 1.)
}

fn nearest(at: f32) -> usize {
    (at.round().max(0.) as usize).min(SPEEDS.len() - 1)
}

fn speed(at: f32) -> String {
    format!("{}×", SPEEDS[nearest(at)].1)
}

fn drawn(at: f32) -> f32 {
    let stop = nearest(at) as f32;
    stop + 4. * (at - stop).powi(3)
}

impl Player {
    pub fn shut(&mut self) -> bool {
        self.grip = None;
        self.over = None;
        std::mem::take(&mut self.open)
    }

    fn along(&self, at: Pos) -> f32 {
        let left = self.rail.get().left() + px(EDGE + STOP / 2.);
        (f32::from(at.x - left) / STOP).clamp(0., SPEEDS.len() as f32 - 1.)
    }

    fn step(&mut self, rate: f64, fresh: bool, now: Instant) -> bool {
        self.asked.take_if(|asked| *asked == rate);
        let passed = self
            .seen
            .map_or(0., |seen| now.duration_since(seen).as_secs_f32());
        let goal = match self.grip {
            Some(at) => drawn(at),
            None => seat(self.asked.unwrap_or(rate)),
        };
        let mut rests = true;
        if !motion::enabled() || fresh {
            self.knob = Spring::rest(goal);
        }
        rests &= self.knob.go(goal, SLIDES, passed);
        for (at, lit) in self.lit.iter_mut().enumerate() {
            let goal = f32::from(self.over == Some(at));
            if !motion::enabled() {
                *lit = Spring::rest(goal);
            }
            rests &= lit.go(goal, LIGHTS, passed);
        }
        self.seen = (!rests).then_some(now);
        !rests
    }
}

fn comb(count: usize, color: u32) -> impl IntoElement {
    let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut gpui::App| {
        let apart = bounds.size.width / count as f32;
        let wide = (apart * 0.6).floor().max(px(1.));
        for n in 0..count {
            let at = bounds.origin + point((apart * n as f32).round(), px(0.));
            let stroke = Bounds::new(at, size(wide, bounds.size.height));
            window.paint_quad(fill(stroke, rgb(color)));
        }
    };
    canvas(|_, _, _| (), paint)
        .flex_none()
        .w(px(26.))
        .h(px(14.))
}

impl Editor {
    pub(super) fn playing_speed(&self) -> String {
        speed(seat(self.worker.status.rate))
    }

    pub(in crate::editor) fn player_here(&self, cx: &gpui::App) -> bool {
        self.player.open
            && self.inspection.is_none()
            && !self.at_home()
            && self.film.is_none()
            && !self.authoring.editing()
            && !self.player_covered(cx)
    }

    fn player_covered(&self, cx: &gpui::App) -> bool {
        self.picker.is_some() || self.file_bar.read(cx).filing()
    }

    pub(super) fn toggle_player(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.player_covered(cx) {
            self.toggle_library(false, None, window, cx);
            self.player.open = true;
        } else if !self.player.shut() {
            self.player.open = true;
        }
    }

    pub(super) fn player_room(&self, view: gpui::Size<Pixels>, cx: &gpui::App) -> f32 {
        match self.player_here(cx) {
            true => BELOW + self.player_size(view).height.as_f32() - 8.,
            false => 0.,
        }
    }

    fn shows_find(&self) -> bool {
        self.worker.status.slow && self.worker.status.moves()
    }

    fn player_size(&self, view: gpui::Size<Pixels>) -> gpui::Size<Pixels> {
        let wide = WIDE + if self.shows_find() { 46. } else { 0. };
        match view.width >= px(wide + 2. * BELOW) {
            true => size(px(wide), px(HIGH)),
            false => size(px(NARROW), px(HIGHER)),
        }
    }

    pub(in crate::editor) fn on_player(&self, at: Pos, cx: &gpui::App) -> bool {
        let shown = self.player_here(cx) || self.passages.player.at(Instant::now()) > 0.;
        shown && self.player.place.contains(&at)
    }

    pub(super) fn player_leaves(&self, now: Instant, cx: &gpui::App) -> Option<Div> {
        let place = self.player.place;
        (!self.player_here(cx) && self.passages.player.at(now) > 0.).then(|| {
            div()
                .absolute()
                .left(place.left())
                .top(place.top())
                .w(place.size.width)
                .h(place.size.height)
                .occlude()
        })
    }

    fn ask_speed(&mut self, stop: usize) {
        let (rate, _) = SPEEDS[stop];
        if self.player.asked.unwrap_or(self.worker.status.rate) != rate {
            self.player.asked = Some(rate);
            self.worker.queue(Edit::Transport(Command::Rate(rate)));
        }
    }

    fn slide_speed(&mut self, at: Pos) {
        let at = self.player.along(at);
        self.player.grip = Some(at);
        self.ask_speed(nearest(at));
    }

    fn player_key(
        &self,
        at: usize,
        (art, color, wide): (Art, u32, f32),
        (hint, able): (&str, bool),
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let press =
            move |this: &mut Self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>| {
                cx.stop_propagation();
                this.commit_entry();
                match at {
                    0 => this.worker.queue(Edit::Transport(Command::Reset)),
                    1 => this.worker.play_or_pause(),
                    2 => this.worker.queue(Edit::Transport(Command::Step)),
                    _ => this.find_slow(cx),
                }
                cx.notify();
            };
        let lit = self.player.lit[at].at;
        row()
            .id(("player", at))
            .relative()
            .flex_none()
            .size(px(wide))
            .justify_center()
            .rounded_full()
            .bg(rgb(color))
            .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                match over {
                    true => this.player.over = Some(at),
                    false => _ = this.player.over.take_if(|over| *over == at),
                }
                cx.notify();
            }))
            .child(lively(art, wide * 0.66, if able { lit } else { 0. }, color))
            .child(tipped(
                div().absolute().inset_0(),
                format!("player {hint}"),
                hint,
            ))
            .map(|s| match able {
                true => s
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(press)),
                false => s.opacity(0.35),
            })
    }

    fn player_keys(&self, cx: &Context<Self>) -> Div {
        let status = &self.worker.status;
        let able = status.fault.is_none();
        let (art, play) = match status.runs() {
            true => (Art::Pause, "Pause (Space)"),
            false => (Art::Play, "Play (Space)"),
        };
        row()
            .flex_none()
            .gap(px(8.))
            .child(self.player_key(0, (Art::Start, SKY, 38.), ("To the start", true), cx))
            .child(self.player_key(1, (art, VIOLET, 52.), (play, able), cx))
            .child(self.player_key(2, (Art::Step, GREEN, 38.), ("One step (→)", able), cx))
            .when(self.shows_find(), |s| {
                s.child(self.player_key(
                    3,
                    (Art::Find, YELLOW, 38.),
                    ("Find slow nodes in 5 seconds", true),
                    cx,
                ))
            })
    }

    fn player_time(&self) -> Div {
        let status = &self.worker.status;
        let hz = self.worker.snapshot.graph.ticks;
        let step = (!status.runs()).then(|| {
            let step = status.step(hz);
            let hint = format!("Step {step} of {hz} in this second");
            div()
                .relative()
                .flex_none()
                .text_size(px(SMALL_WORD))
                .text_color(rgb(FADED))
                .child(step.to_string())
                .child(tipped(
                    div().absolute().inset(px(-4.)),
                    "player-step".into(),
                    &hint,
                ))
        });
        row()
            .flex_none()
            .w(px(TIME))
            .gap(px(5.))
            .items_baseline()
            .child(bold(self.time(), 27.).flex_none().line_height(px(34.)))
            .children(step)
    }

    fn player_speed(&self, cx: &Context<Self>) -> Div {
        let able = self.worker.status.fault.is_none();
        let rail = self.player.rail.clone();
        let place = canvas(move |bounds, _, _| rail.set(bounds), |_, (), _, _| ())
            .absolute()
            .inset_0();
        let stop = |text: String| {
            row()
                .flex_none()
                .justify_center()
                .w(px(STOP))
                .h(px(26.))
                .child(bold(text, SAYING))
        };
        let knob = stop(speed(self.player.knob.at))
            .absolute()
            .left(px(EDGE + self.player.knob.at * STOP))
            .top(px(EDGE))
            .rounded_full()
            .bg(rgb(INK))
            .text_color(rgb(CREAM));
        let press =
            |this: &mut Self, e: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>| {
                cx.stop_propagation();
                this.commit_entry();
                this.slide_speed(e.position);
                cx.notify();
            };
        let roll = |this: &mut Self, e: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>| {
            cx.stop_propagation();
            this.player.rolled += f32::from(e.delta.pixel_delta(px(NOTCH)).y);
            if this.player.rolled.abs() >= NOTCH {
                let rate = this.player.asked.unwrap_or(this.worker.status.rate);
                let way = this.player.rolled.signum();
                this.player.rolled = 0.;
                this.ask_speed(nearest(seat(rate) + way));
                cx.notify();
            }
        };
        row()
            .relative()
            .flex_none()
            .p(px(EDGE))
            .rounded_full()
            .bg(rgb(CREASE))
            .child(place)
            .children(SPEEDS.map(|(_, text)| stop(text.into())))
            .child(knob)
            .child(tipped(
                div().absolute().inset_0(),
                "player-speed".into(),
                "Speed",
            ))
            .map(|s| match able {
                true => s
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(press))
                    .on_scroll(cx.listener(roll)),
                false => s.opacity(0.35),
            })
    }

    fn player_rates(&self, cx: &Context<Self>) -> Div {
        let hz = self.worker.snapshot.graph.ticks;
        let rates = RATES.map(|(rate, strokes, color)| {
            let on = hz == rate;
            let press = move |this: &mut Self,
                              _: &MouseDownEvent,
                              _: &mut Window,
                              cx: &mut Context<Self>| {
                cx.stop_propagation();
                if this.worker.snapshot.graph.ticks != rate {
                    this.commit_entry();
                    this.worker.queue(Edit::Ticks(rate));
                }
                cx.notify();
            };
            column()
                .relative()
                .flex_none()
                .items_center()
                .justify_center()
                .gap(px(3.))
                .w(px(42.))
                .h(px(46.))
                .rounded(px(CORNER))
                .cursor_pointer()
                .map(|s| match on {
                    true => s.bg(rgb(INK)).text_color(rgb(CREAM)),
                    false => s.hover(|s| s.bg(rgb(CREASE))),
                })
                .child(comb(strokes, if on { color } else { INK }))
                .child(bold(rate.to_string(), SMALL_WORD).line_height(px(14.)))
                .child(tipped(
                    div().absolute().inset_0(),
                    format!("player-rate-{rate}"),
                    &format!("{rate} steps a second"),
                ))
                .on_mouse_down(MouseButton::Left, cx.listener(press))
        });
        row().flex_none().gap(px(2.)).children(rates)
    }

    pub(super) fn player(
        &mut self,
        view: gpui::Size<Pixels>,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if !self.player_here(cx) {
            return None;
        }
        let broken = self.worker.status.fault.is_some();
        self.player.asked.take_if(|_| broken);
        if broken || self.file_bar.read(cx).asks() {
            self.player.grip = None;
        }
        let fresh = self.passages.player.at(now) <= 0.;
        let extent = self.player_size(view);
        let player = &mut self.player;
        if player.step(self.worker.status.rate, fresh, now) {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        let held = player.grip.is_some();
        let low = point(view.width / 2., view.height - px(BELOW));
        let corner = low - point(extent.width / 2., extent.height);
        player.place = Bounds::new(corner, extent);
        let close = cross(INK, cx, |this: &mut Self, _, _| _ = this.player.shut());
        let (keys, time) = (self.player_keys(cx), self.player_time());
        let (speed, rates) = (self.player_speed(cx), self.player_rates(cx));
        let slip = slip()
            .w(extent.width)
            .h(extent.height)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_choices(menu::Whose::Playback, e.position, window, cx);
                }),
            )
            .px(px(16.))
            .justify_center();
        let slip = if extent.height == px(HIGH) {
            let line = row().justify_between();
            slip.child(
                line.children([keys, time, speed, rates])
                    .child(close.mr(px(-4.))),
            )
        } else {
            let gap = if self.shows_find() { 16. } else { 22. };
            let over = row().gap(px(gap)).child(keys).child(time);
            let over = over.child(div().flex_1()).child(close.mr(px(-4.)));
            let under = row().justify_between().child(speed).child(rates);
            slip.gap(px(10.)).child(over).child(under)
        };
        let slide =
            |this: &mut Self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>| {
                cx.stop_propagation();
                match e.pressed_button {
                    Some(MouseButton::Left) => this.slide_speed(e.position),
                    _ => this.player.grip = None,
                }
                cx.notify();
            };
        let drop = |this: &mut Self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>| {
            this.player.grip = None;
            cx.notify();
        };
        let hold = held.then(|| {
            div()
                .absolute()
                .inset_0()
                .occlude()
                .cursor_pointer()
                .on_mouse_move(cx.listener(slide))
                .on_mouse_up(MouseButton::Left, cx.listener(drop))
        });
        let place = row()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(BELOW))
            .justify_center()
            .child(slip);
        Some(div().absolute().inset_0().child(place).children(hold))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_knob_rests_at_the_speed_it_shows() {
        for (at, (rate, _)) in SPEEDS.into_iter().enumerate() {
            assert_eq!(nearest(seat(rate)), at);
            assert_eq!(drawn(at as f32), seat(rate));
        }
        assert_eq!(drawn(1.5), 1.5);
        assert!(drawn(1.2) < 1.1);
    }
}
