use super::{
    art::Art,
    flower::{Drawn, Form, HUB, Nine, Pose, Stem, toward},
    menu::{Choice, Choices, Item, Whose, printed},
    palette::{
        CREAM, DROP_DARK, GREEN, HEART, INK, ORANGE, PINK, ROYAL, SIDE_WORD, SKY, SMALL_WORD,
        VIOLET, WORD, YELLOW,
    },
    plant::Level,
    popup::Face,
    *,
};
use std::array;

const GAP: f32 = 8.;
const MARGIN: f32 = 10.;
const FLICK: f32 = 24.;
const STILL: f32 = 4.;
const BLIND: Duration = Duration::from_millis(250);
pub(super) const TAP: Duration = Duration::from_millis(180);
const PAUSE: Duration = Duration::from_millis(260);
const CLEAR: f32 = 24.;
const EDGE_ROOM: f32 = 34.;
const BEYOND: f32 = 60.;
const ORDER: [usize; 8] = [1, 5, 7, 3, 2, 8, 6, 0];
const COLORS: [u32; 9] = [
    PINK, SKY, YELLOW, ROYAL, CREAM, GREEN, ORANGE, VIOLET, CREAM,
];
const ICON: f32 = 32.;
const PHOTO: gpui::Size<f32> = gpui::Size {
    width: 62.,
    height: 40.,
};

#[derive(Default)]
pub(in crate::editor) struct Flowers {
    fold: Option<Fold>,
}

struct Fold {
    levels: Vec<(Nine, Level, Option<usize>)>,
    into: Option<usize>,
}

fn settled(nine: &Nine, at: Pos, view: gpui::Size<Pixels>) -> Pos {
    let whole = Form::of(nine).extent().dilate(px(MARGIN));
    let along = |at: Pixels, low: Pixels, high: Pixels, room: Pixels| at.min(room - high).max(-low);
    let top = px(BAR);
    let (low, high) = (whole.origin, whole.bottom_right());
    point(
        along(at.x, low.x, high.x, view.width),
        along(at.y, low.y - top, high.y, view.height),
    )
}

fn beside(nine: &Nine, at: Pos, view: gpui::Size<Pixels>) -> Pos {
    let whole = Form::of(nine).extent();
    let below = at.y + px(CLEAR) - whole.top();
    let fits = below + whole.bottom() + px(MARGIN) <= view.height;
    let above = at.y - px(CLEAR) - whole.bottom();
    point(at.x, if fits { below } else { above })
}

pub(super) fn step(nine: &Nine, from: Option<usize>, key: &str) -> Option<usize> {
    let Some(from) = from else {
        return [HUB].into_iter().chain(ORDER).find(|at| able(nine, *at));
    };
    let form = Form::of(nine);
    let place = |seat: usize| match seat {
        HUB => Pos::default(),
        _ => toward(form.way(seat), 1.),
    };
    let to = match key {
        "left" => pos(-1., 0.),
        "right" => pos(1., 0.),
        "up" => pos(0., -1.),
        _ => pos(0., 1.),
    };
    let seats = (0..9).filter(|at| *at != from && able(nine, *at));
    let near = seats.filter_map(|at| {
        let way = place(at) - place(from);
        let along = f32::from(way.x * f32::from(to.x) + way.y * f32::from(to.y));
        let far = way.magnitude() as f32;
        (along > 0.3 * far).then(|| (far.powi(3) / along.powi(2), at))
    });
    let near = near.min_by(|a, b| a.0.total_cmp(&b.0));
    near.map(|(_, at)| at).or(Some(from))
}

pub(super) fn able(nine: &Nine, at: usize) -> bool {
    nine[at].as_ref().is_some_and(|choice| choice.able)
}

pub(super) fn arrange(choices: Vec<Choice>, turn: usize, heart: Option<(Art, u32)>) -> Nine {
    let mut nine: Nine = array::from_fn(|_| None);
    nine[HUB] = heart.map(Choice::back);
    let mut loose = vec![];
    for choice in choices {
        match choice.seat {
            Some(at) if nine[at].is_none() => nine[at] = Some(choice),
            _ => loose.push(choice),
        }
    }
    nine[HUB].get_or_insert_with(Choice::close);
    let free: Vec<_> = ORDER.into_iter().filter(|at| nine[*at].is_none()).collect();
    if loose.len() > free.len() {
        let room = free.len() - 1;
        let turns = loose.len().div_ceil(room);
        let part = loose.into_iter().skip(turn * room).take(room);
        loose = part.collect();
        if turn + 1 < turns {
            let more = Choice::new(Item::More, "More");
            nine[free[room]] = Some(more.placed(Art::More, COLORS[free[room]], free[room]));
        }
    }
    for (at, choice) in free.into_iter().zip(loose) {
        let color = COLORS[at];
        nine[at] = Some(Choice { color, ..choice });
    }
    let ring = Form::of(&nine).seats;
    for (n, seat) in ring.iter().enumerate() {
        let color = |at: usize| nine[at].as_ref().map(|choice| choice.color);
        let before = ring[(n + ring.len() - 1) % ring.len()];
        if before != *seat && color(before) == color(*seat) {
            let free = COLORS
                .into_iter()
                .find(|free| (0..9).all(|at| color(at) != Some(*free)));
            let choice = nine[*seat].as_mut().expect("a petal");
            choice.color = free.unwrap_or(choice.color);
        }
    }
    nine
}

impl Editor {
    fn painted_flower(&self, nine: &Nine, drawn: Drawn) -> Div {
        let most = Form::of(nine).lines();
        let labels = drawn.labels.iter().filter(|label| label.clear > 0.);
        let labels = labels.map(|label| {
            let choice = nine[label.seat].as_ref().expect("a petal");
            let hub = label.seat == HUB;
            let lines = match (&choice.side, hub) {
                (Some(_), _) => most - 1,
                (None, true) => 2,
                (None, false) => most,
            };
            let long =
                choice.short(most).is_some() || choice.text.split(' ').any(|word| word.len() > 9);
            let wide = match (long, choice.wraps() && !hub) {
                (true, _) => 82.,
                (_, true) => 58.,
                _ => 70.,
            };
            let small = if hub || long { SMALL_WORD } else { WORD };
            let photo = choice.photo().map(|saved| {
                let place = Bounds::centered_at(label.picture, PHOTO.map(px));
                self.photo(saved, PHOTO.map(px))
                    .absolute()
                    .left(place.left())
                    .top(place.top())
                    .rounded(px(5.))
                    .when(!choice.able, |s| s.opacity(0.4))
            });
            let icon = choice.icon.clone().map(|icon| {
                let place = Bounds::centered_at(label.picture, size(px(ICON), px(ICON)));
                div()
                    .absolute()
                    .left(place.left())
                    .top(place.top())
                    .size(px(ICON))
                    .p(px(ICON * 0.15))
                    .rounded(px(6.))
                    .bg(rgb(INK))
                    .child(gpui::img(icon).size_full())
            });
            let word = |text: String| div().w_full().text_center().child(text);
            let side = choice.side.clone().map(|side| {
                word(side)
                    .truncate()
                    .text_size(px(SIDE_WORD))
                    .line_height(px(13.))
                    .opacity(0.8)
            });
            let words = column()
                .absolute()
                .left(label.word.x - px(wide / 2.))
                .top(label.word.y)
                .w(px(wide))
                .items_center()
                .text_size(px(small))
                .line_height(px(14.))
                .font_family(fonts::TITLE)
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgb(label.ink))
                .child(
                    word(choice.short(lines).unwrap_or(choice.text.clone()))
                        .line_clamp(lines)
                        .pb(px(3.)),
                )
                .children(side);
            div()
                .absolute()
                .inset_0()
                .opacity(label.clear)
                .children(photo)
                .children(icon)
                .child(words)
        });
        let labels: Vec<_> = labels.collect();
        let paint = move |_, (), window: &mut Window, _: &mut gpui::App| {
            drawn.shade.paint(DROP_DARK, window);
            drawn.petals.paint(1., window);
        };
        div()
            .absolute()
            .inset_0()
            .child(canvas(|_, _, _| (), paint).absolute().inset_0())
            .children(labels)
    }

    fn painted_stems(&self, stems: Vec<Stem>) -> Div {
        let paint = move |_, (), window: &mut Window, _: &mut gpui::App| {
            for stem in &stems {
                stem.paint(window);
            }
        };
        let stems = canvas(|_, _, _| (), paint).absolute().inset_0();
        div().absolute().inset_0().child(stems)
    }

    pub(super) fn fold(&mut self, into: Option<usize>, cx: &gpui::App) {
        let Some(choices) = self.choices() else {
            return;
        };
        let levels = choices.stem.iter().chain([&choices.now]);
        let nines: Vec<_> = levels
            .map(|level| self.nine_of(choices, level, cx))
            .collect();
        let Some(choices) = self.choices_mut() else {
            return;
        };
        let now = Instant::now();
        let first = Level::first(choices.center, now);
        let last = std::mem::replace(&mut choices.now, first);
        let levels = std::mem::take(&mut choices.stem).into_iter().chain([last]);
        let levels = levels.map(|level| Level {
            bloom: level.bloom.again(now),
            ..level
        });
        let levels: Vec<_> = nines.into_iter().zip(levels).collect();
        let seats: Vec<_> = levels.iter().map(|(_, level)| level.seat).collect();
        let next = seats.into_iter().skip(1).map(Some).chain([None]);
        let levels = levels.into_iter().zip(next);
        let levels = levels.map(|((nine, level), next)| (nine, level, next));
        self.flowers.fold = Some(Fold {
            levels: levels.collect(),
            into,
        });
    }

    pub(super) fn folding(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let fold = self.flowers.fold.as_mut()?;
        let now = Instant::now();
        let mut open = false;
        for (_, level, next) in &mut fold.levels {
            let into = fold.into.filter(|_| next.is_none());
            level.bloom.step(now, level.bloom.at(), Pose::Gone(into));
            open |= !level.bloom.gone();
        }
        if !open {
            self.flowers.fold = None;
            return None;
        }
        cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        let fold = self.flowers.fold.as_ref()?;
        let links = fold.levels.iter().zip(fold.levels.iter().skip(1));
        let links =
            links.map(|((_, level, _), (_, next, _))| level.bloom.stem(next.seat, &next.bloom));
        let flowers = fold
            .levels
            .iter()
            .map(|(nine, level, next)| self.painted_flower(nine, level.bloom.draw(nine, *next)));
        let stems = self.painted_stems(links.collect());
        Some(stems.children(flowers.collect::<Vec<_>>()))
    }

    pub(super) fn choices_layer(
        &mut self,
        view: gpui::Size<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let choices = self.choices()?;
        let nine = self.nine(choices, cx);
        let form = |level: &Level| Form::of(&self.nine_of(choices, level, cx));
        let forms: Vec<_> = choices.levels().map(form).collect();
        let choices = self.choices_mut()?;
        for (level, form) in choices.levels_mut().zip(forms) {
            level.bloom.form = form;
        }
        let wish = match choices.whose {
            Whose::Text(_) => beside(&nine, choices.wish, view),
            _ => choices.wish,
        };
        choices.center = settled(&nine, wish, view);
        let (mark, center, moved) = (choices.mark, choices.center, choices.moved);
        let lit = mark.filter(|at| able(&nine, *at));
        let room = Bounds::from_corners(
            pos(EDGE_ROOM, BAR + EDGE_ROOM),
            point(view.width, view.height) - pos(EDGE_ROOM, EDGE_ROOM),
        );
        if choices.grow(&nine, room, lit) {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        let choices = self.choices()?;
        let depth = choices.stem.len();
        let left = |level: usize| {
            let gone = choices.gone.iter().find(|(at, _)| *at == level + 1);
            gone.map(|(_, gone)| gone.seat)
        };
        let levels = choices.stem.iter().enumerate().map(|(n, level)| {
            let next = choices.stem.get(n + 1).unwrap_or(&choices.now).seat;
            (level, Some(next))
        });
        let levels = levels.chain([(&choices.now, left(depth))]);
        let gone = choices.gone.iter();
        let levels = levels.chain(gone.map(|(at, level)| (level, left(*at))));
        let flowers = levels.map(|(level, empty)| {
            let nine = self.nine_of(choices, level, cx);
            self.painted_flower(&nine, level.bloom.draw(&nine, empty))
        });
        let flowers: Vec<_> = flowers.collect();
        let flower = self.painted_stems(choices.stems()).children(flowers);
        let worn = nine.iter().flatten().filter_map(Choice::photo);
        let worn: Vec<_> = worn.cloned().collect();
        self.develop_photos(&worn, self.photo_room(window), cx);
        let told = mark.filter(|at| moved || *at != HUB);
        let form = Form::of(&nine);
        let hint = told.and_then(|at| nine[at].as_ref()).and_then(|choice| {
            match (&choice.under, choice.keys) {
                (Some(under), _) => Some(under.clone()),
                (None, "") => choice.short(form.lines()).map(|_| choice.text.clone()),
                (None, keys) => Some(printed(keys)),
            }
        });
        let hint = hint.map(|hint| tip().max_w(px(300.)).child(hint));
        let whole = form.extent() + center;
        let beside = self.popup_note(cx).or(hint).map(|beside| {
            let row = row()
                .absolute()
                .left(center.x - px(160.))
                .w(px(320.))
                .justify_center()
                .child(beside);
            if whole.bottom() + px(GAP + 30.) < view.height {
                row.top(whole.bottom() + px(GAP))
            } else {
                row.bottom(view.height - whole.top() + px(GAP))
            }
        });
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                    this.point_at_tile(e.position, e.pressed_button, cx);
                }))
                .on_mouse_up(MouseButton::Right, cx.listener(Self::let_go_of_tile))
                .on_mouse_down(MouseButton::Left, cx.listener(Self::press_tile))
                .on_mouse_down(MouseButton::Right, cx.listener(Self::press_tile))
                .on_mouse_down(
                    MouseButton::Middle,
                    cx.listener(|this, _, window, cx| {
                        cx.stop_propagation();
                        this.shut_popup(window, cx);
                    }),
                )
                .child(touchable())
                .child(flower)
                .children(beside),
        )
    }

    pub(in crate::editor) fn point_at_tile(
        &mut self,
        at: Pos,
        pressed: Option<MouseButton>,
        cx: &mut Context<Self>,
    ) {
        self.pointer = at;
        let Some(choices) = self.choices() else {
            return;
        };
        let far = (at - choices.from).magnitude() as f32;
        let held = choices.held && pressed == Some(MouseButton::Right);
        let aside = (choices.center - choices.from).magnitude() as f32 > HEART / 2.;
        let still = if aside { 3. * STILL } else { STILL };
        let moved = choices.moved || far > still;
        let nine = self.nine(choices, cx);
        let mark = if !moved {
            choices.mark
        } else {
            let blind = held && choices.since.elapsed() < BLIND;
            let form = Form::of(&nine);
            match (blind, held) {
                (true, _) => form.aim(at - choices.from, FLICK, f32::INFINITY),
                (_, true) => form.aim(at - choices.center, FLICK, f32::INFINITY),
                _ => form.aim(at - choices.center, HEART, form.cut().tip + BEYOND),
            }
        };
        let leads = |at: &usize| {
            let choice = nine[*at].as_ref();
            choice.is_some_and(|choice| choice.able && choice.item.leads())
        };
        let onward = mark.filter(|at| held && leads(at));
        let rests = choices.rest.as_ref().is_some_and(|(place, seat, _)| {
            Some(*seat) == onward && ((at - *place).magnitude() as f32) < 2. * STILL
        });
        let over = choices.level_at(at) != choices.level_at(choices.pointer);
        let changed = mark != choices.mark || over;
        let rest = onward.filter(|_| !rests).map(|seat| {
            let paused = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PAUSE).await;
                let _ = this.update(cx, |this, cx| this.lead_on(seat, this.pointer, cx));
            });
            (at, seat, paused)
        });
        if let Some(choices) = self.choices_mut() {
            (choices.held, choices.moved, choices.mark) = (held, moved, mark);
            choices.pointer = at;
            if !rests {
                choices.rest = rest;
            }
        }
        if changed {
            cx.notify();
        }
    }

    fn lead_on(&mut self, seat: usize, at: Pos, cx: &mut Context<Self>) {
        let Some(choices) = self.choices() else {
            return;
        };
        let nine = self.nine(choices, cx);
        let Some(choice) = nine[seat].as_ref().filter(|choice| choice.able) else {
            return;
        };
        let next = match choice.item {
            Item::Turn(page) => (page, 0),
            _ => (choices.now.page, choices.now.turn + 1),
        };
        let heart = (choice.art, choice.color);
        if let Some(choices) = self.choices_mut() {
            choices.lead(seat, heart, next, at);
        }
        self.mark_first(cx);
        cx.notify();
    }

    fn go_back(&mut self, level: usize, at: Option<Pos>, cx: &mut Context<Self>) {
        let pointer = self.pointer;
        let Some(choices) = self.choices_mut() else {
            return;
        };
        choices.go_back(level, at, pointer);
        choices.moved = at.is_none();
        self.mark_first(cx);
        if at.is_none() {
            self.point_at_tile(pointer, None, cx);
        }
        cx.notify();
    }

    pub(in crate::editor) fn let_go_of_tile(
        &mut self,
        e: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.choices().is_none() {
            return;
        }
        cx.stop_propagation();
        if e.position != self.pointer {
            self.point_at_tile(e.position, Some(MouseButton::Right), cx);
        }
        let Some(choices) = self.choices_mut() else {
            return;
        };
        let far = (e.position - choices.from).magnitude() as f32;
        let tap = choices.tap && choices.since.elapsed() < TAP;
        if choices.held && (far > FLICK || tap) {
            match choices.mark {
                Some(mark) => self.take_tile(mark, e.position, window, cx),
                None => self.shut_popup(window, cx),
            }
        }
        if let Some(choices) = self.choices_mut() {
            (choices.held, choices.rest) = (false, None);
        }
    }

    fn press_tile(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        self.point_at_tile(e.position, None, cx);
        let Some(choices) = self.choices() else {
            return;
        };
        if let Some(level) = choices.level_at(e.position) {
            return self.go_back(level, Some(e.position), cx);
        }
        let depth = choices.stem.len();
        if e.button == MouseButton::Right && depth > 0 {
            return self.go_back(depth - 1, None, cx);
        }
        if let Some(mark) = choices.mark {
            return self.take_tile(mark, e.position, window, cx);
        }
        self.shut_popup(window, cx);
        if e.button == MouseButton::Right && self.canvas_focused(cx) {
            self.right_click(e, window, cx);
        }
    }

    pub(super) fn take_tile(
        &mut self,
        mark: usize,
        pointer: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(choices) = self.choices() else {
            return;
        };
        let nine = self.nine(choices, cx);
        let Some(choice) = nine[mark].as_ref().filter(|choice| choice.able) else {
            return;
        };
        let item = choice.item.clone();
        if item.leads() {
            return self.lead_on(mark, pointer, cx);
        }
        if matches!(item, Item::Turn(_)) {
            let depth = choices.stem.len();
            return self.go_back(depth.saturating_sub(1), None, cx);
        }
        if !self.stays_after(&item) {
            self.fold(Some(mark), cx);
        }
        let fold = self.flowers.fold.take();
        self.take_choice(item, window, cx);
        self.flowers.fold = fold;
    }

    pub(super) fn stays_after(&self, item: &Item) -> bool {
        item.stays() && self.choices().is_some_and(|choices| !choices.held)
    }

    pub(super) fn choices(&self) -> Option<&Choices> {
        match &self.popup.as_ref()?.face {
            Face::Choices(choices) => Some(choices),
            _ => None,
        }
    }

    pub(super) fn choices_mut(&mut self) -> Option<&mut Choices> {
        match &mut self.popup.as_mut()?.face {
            Face::Choices(choices) => Some(choices),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_keeps_its_place_and_what_has_none_fills_the_rest() {
        let choice = |text: &str, seat| Choice {
            seat,
            ..Choice::new(Item::Frame(true), text)
        };
        let names = |nine: &Nine| {
            let name = |choice: &Option<Choice>| choice.as_ref().map_or("", |c| &c.text).to_owned();
            nine.iter().map(name).collect::<Vec<_>>().join(" ")
        };
        let heart = Some((Art::More, CREAM));
        let few = || vec![choice("a", None), choice("z", Some(8)), choice("b", None)];
        assert_eq!(names(&arrange(few(), 0, None)), " a    b   z");
        assert_eq!(names(&arrange(few(), 0, heart)), " a    b   z");
        let many = || (0..20).map(|n| choice(&n.to_string(), None)).collect();
        let seen = |turn| names(&arrange(many(), turn, heart));
        let turns = [seen(0), seen(1), seen(2)].join(" ");
        let numbers = turns.split(' ').filter_map(|name| name.parse().ok());
        let mut all: Vec<usize> = numbers.collect();
        all.sort_unstable();
        assert_eq!(all, (0..20).collect::<Vec<_>>());
        assert!(seen(1).contains("More") && !seen(2).contains("More"));
    }

    #[test]
    fn the_flower_stays_in_the_window_and_a_direction_finds_its_petal() {
        let choices = (0..8).map(|_| Choice::new(Item::More, "")).collect();
        let mut nine = arrange(choices, 0, None);
        let view = size(px(1000.), px(700.));
        assert_eq!(settled(&nine, pos(500., 300.), view), pos(500., 300.));
        let corner = Form::of(&nine).extent() + settled(&nine, pos(3., 699.), view);
        assert!(corner.left() >= px(MARGIN));
        assert!(corner.bottom() <= view.height - px(MARGIN));
        for (way, seat) in [
            (pos(9., 9.), Some(HUB)),
            (pos(0., -900.), Some(1)),
            (pos(80., 10.), Some(5)),
            (pos(-70., 60.), Some(6)),
            (pos(-70., -8.), Some(3)),
        ] {
            assert_eq!(Form::of(&nine).aim(way, HEART, f32::INFINITY), seat);
        }
        assert_eq!(Form::of(&nine).aim(pos(0., -900.), HEART, 230.), None);
        nine[4].as_mut().unwrap().able = false;
        assert_eq!(step(&nine, None, "down"), Some(1));
        assert_eq!(step(&nine, Some(3), "right"), Some(5));
        assert_eq!(step(&nine, Some(7), "up"), Some(1));
        assert_eq!(step(&nine, Some(0), "left"), Some(3));

        let ends = [3, 7, 5].map(|at| Choice::new(Item::More, "").placed(Art::More, CREAM, at));
        let nine = arrange(ends.into(), 0, None);
        let form = Form::of(&nine);
        assert!(form.way(3).cos() < -0.8 && form.way(5).cos() > 0.8);
        let color = |at: usize| nine[at].as_ref().map(|choice| choice.color);
        assert!(color(3) != color(7) && color(7) != color(5) && color(5) != color(3));
    }
}
