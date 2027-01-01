use super::{
    art::Art,
    flower::{AROUND, Drawn, Form, HUB, Line, Middle, Pose, SEATS, Stem, toward},
    menu::{Choice, Choices, Item, Page},
    palette::{CREAM, DROP_DARK, GREEN, HEART, INK, ORANGE, PINK, ROYAL, SKY, VIOLET, YELLOW},
    plant::{Level, Under},
    popup::Face,
    *,
};
use std::{array, ops::Index, sync::Arc};

const GAP: f32 = 8.;
const MARGIN: f32 = 10.;
const FLICK: f32 = 24.;
const STILL: f32 = 4.;
const HOLD: Duration = Duration::from_millis(250);
pub(super) const TAP: Duration = Duration::from_millis(180);
const PAUSE: Duration = Duration::from_millis(260);
const TWICE: Duration = Duration::from_millis(400);
const CLEAR: f32 = 24.;
const EDGE_ROOM: f32 = 34.;
const ORDER: [usize; 8] = [1, 5, 7, 3, 2, 8, 6, 0];
const COLORS: [u32; 9] = [
    PINK, SKY, YELLOW, ROYAL, CREAM, GREEN, ORANGE, VIOLET, CREAM,
];
pub(super) const ICON: f32 = 32.;
pub(super) const PHOTO: gpui::Size<f32> = gpui::Size {
    width: 62.,
    height: 40.,
};

#[derive(Clone, Default)]
pub(super) enum Emblem {
    #[default]
    Bud,
    Gemma,
    Art(Art),
    Icon(Arc<gpui::RenderImage>, u32),
    Count(usize),
}

#[derive(Clone, Default)]
pub(super) struct Heart {
    pub emblem: Emblem,
    pub word: String,
}

impl Heart {
    pub fn new(emblem: Emblem, word: &str) -> Self {
        let word = word.to_owned();
        Self { emblem, word }
    }

    fn of(choice: &Choice) -> Self {
        let emblem = match &choice.icon {
            Some(icon) => Emblem::Icon(icon.clone(), INK),
            None => Emblem::Art(choice.art),
        };
        Self::new(emblem, &choice.text)
    }

    pub fn bud(&self) -> bool {
        matches!(self.emblem, Emblem::Bud)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Stand {
    Always,
    Sometimes(bool),
}

#[derive(Clone, Default)]
pub(super) struct Nine {
    pub heart: Heart,
    pub stands: [Option<Stand>; SEATS],
    petals: [Option<Choice>; SEATS],
}

impl Index<usize> for Nine {
    type Output = Option<Choice>;

    fn index(&self, seat: usize) -> &Self::Output {
        &self.petals[seat]
    }
}

impl Nine {
    pub fn bare(&self) -> bool {
        self.petals.iter().all(Option::is_none)
    }

    pub fn renew(&mut self, new: &Self, left: impl Fn(usize) -> bool) {
        self.heart.clone_from(&new.heart);
        self.stands = new.stands;
        for (seat, choice) in new.petals.iter().enumerate() {
            if choice.is_some() || left(seat) {
                self.petals[seat].clone_from(choice);
            }
        }
    }
}

#[derive(Default)]
pub(in crate::editor) struct Flowers {
    fold: Option<Fold>,
}

impl Flowers {
    pub fn folds(&self) -> bool {
        self.fold.is_some()
    }
}

struct Fold {
    levels: Vec<(Level, Option<usize>)>,
    into: Option<usize>,
}

fn settled(at: Pos, form: &Form, view: gpui::Size<Pixels>) -> Pos {
    let whole = Form::full().whole().union(&form.whole());
    let whole = whole.dilate(px(MARGIN));
    let along = |at: Pixels, low: Pixels, high: Pixels, room: Pixels| at.min(room - high).max(-low);
    let top = px(BAR);
    let (low, high) = (whole.origin, whole.bottom_right());
    point(
        along(at.x, low.x, high.x, view.width),
        along(at.y, low.y - top, high.y, view.height),
    )
}

fn beside(at: Pos, form: &Form, view: gpui::Size<Pixels>) -> Pos {
    let whole = Form::full().whole().union(&form.whole());
    let below = at.y + px(CLEAR) - whole.top();
    let fits = below + whole.bottom() + px(MARGIN) <= view.height;
    let above = at.y - px(CLEAR) - whole.bottom();
    point(at.x, if fits { below } else { above })
}

pub(super) fn step(form: &Form, from: Option<usize>, key: &str) -> Option<usize> {
    let from = from.unwrap_or(HUB);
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
    let seats = form.seats.iter().copied().filter(|at| *at != from);
    let near = seats.filter_map(|at| {
        let way = place(at) - place(from);
        let along = f32::from(way.x * f32::from(to.x) + way.y * f32::from(to.y));
        let far = way.magnitude() as f32;
        (along > 0.3 * far).then(|| (far.powi(3) / along.powi(2), at))
    });
    let near = near.min_by(|a, b| a.0.total_cmp(&b.0));
    near.map(|(_, at)| at)
        .or(Some(from).filter(|at| *at != HUB))
}

pub(super) fn clockwise(choices: &mut [Choice]) {
    let (count, compass) = (choices.len(), Form::compass());
    for (i, choice) in choices.iter_mut().enumerate() {
        let seat = compass[(6 + (i * 8 + count / 2) / count) % 8];
        choice.seat = Some(seat);
        choice.color = COLORS[seat];
    }
}

fn always(choice: &Choice) -> bool {
    choice.stand == Stand::Always
}

fn gap(big: impl Fn(usize) -> bool, seat: usize) -> Option<usize> {
    let back = AROUND.into_iter().rev().cycle();
    let back = back.skip_while(|at| *at != seat).take(AROUND.len());
    back.into_iter().find(|at| big(*at))
}

fn seated(choices: Vec<Choice>) -> Option<[Option<Choice>; SEATS]> {
    let mut nine: [Option<Choice>; SEATS] = array::from_fn(|_| None);
    let (big, slim): (Vec<_>, Vec<_>) = choices.into_iter().partition(always);
    let mut loose = vec![];
    for choice in big {
        match choice.seat {
            Some(at) if at != HUB && nine[at].is_none() => nine[at] = Some(choice),
            _ => loose.push(choice),
        }
    }
    let wanted = |at: &usize| slim.iter().any(|choice| choice.seat == Some(*at));
    let free = ORDER.into_iter().filter(|at| nine[*at].is_none());
    let (last, first): (Vec<_>, Vec<_>) = free.partition(wanted);
    let free: Vec<_> = first.into_iter().chain(last).collect();
    if loose.len() > free.len() {
        return None;
    }
    for (at, choice) in free.into_iter().zip(loose) {
        let color = COLORS[at];
        nine[at] = Some(Choice { color, ..choice });
    }
    let big: [bool; SEATS] = array::from_fn(|at| nine[at].is_some());
    let gap = |at: usize| gap(|at| big[at], at);
    let mut held = vec![];
    let (own, loose): (Vec<_>, Vec<_>) = slim.into_iter().partition(|choice| choice.seat.is_some());
    for choice in own.into_iter().chain(loose) {
        let free = |at: &usize| !big[*at] && !held.contains(&gap(*at));
        let (at, color) = match choice.seat {
            Some(at) => (Some(at).filter(free)?, choice.color),
            None => {
                let at = ORDER.into_iter().find(free)?;
                (at, COLORS[at])
            }
        };
        held.push(gap(at));
        nine[at] = Some(Choice { color, ..choice });
    }
    Some(nine)
}

fn colored(nine: &mut [Option<Choice>; SEATS]) {
    let all = Form::ring(|seat| nine[seat].is_some());
    let big = Form::ring(|seat| nine[seat].as_ref().is_some_and(always));
    for ring in [all, big] {
        for (n, seat) in ring.iter().enumerate() {
            let color = |at: usize| nine[at].as_ref().map(|choice| choice.color);
            let before = ring[(n + ring.len() - 1) % ring.len()];
            if before != *seat && color(before) == color(*seat) {
                let free = COLORS
                    .into_iter()
                    .find(|free| (0..SEATS).all(|at| color(at) != Some(*free)));
                let choice = nine[*seat].as_mut().expect("a petal");
                choice.color = free.unwrap_or(choice.color);
            }
        }
    }
}

fn paged(choices: Vec<Choice>, turn: usize) -> Vec<Choice> {
    let big = choices.into_iter().filter(Choice::there);
    let mut big: Vec<_> = big
        .map(|choice| Choice {
            stand: Stand::Always,
            ..choice
        })
        .collect();
    if big.len() > ORDER.len() {
        let room = ORDER.len() - 1;
        big.sort_by_key(|choice| choice.seat.is_none_or(|seat| seat == HUB));
        let pinned = big.iter().filter(|choice| choice.seat.is_some()).count();
        let pinned = pinned.min(room - 1);
        let rest = big.split_off(pinned);
        let each = room - pinned;
        let mut rest: Vec<_> = rest.into_iter().skip(turn * each).collect();
        if rest.len() > each + 1 {
            rest.truncate(each);
            rest.push(Choice::new(Item::More, "More").placed(Art::More, CREAM, HUB));
        }
        big.extend(rest);
    }
    big
}

fn led(choices: &[Choice], turn: usize) -> Option<Vec<Choice>> {
    let here = choices.iter().filter(|choice| choice.there()).cloned();
    let (mut big, slim): (Vec<_>, Vec<_>) = here.partition(always);
    if big.is_empty() || slim.is_empty() {
        return None;
    }
    if big.len() + slim.len() > ORDER.len() {
        let rest = big.split_off(ORDER.len() - 1 - slim.len());
        if turn > 0 {
            return Some(paged(rest, turn - 1));
        }
        big.push(Choice::new(Item::More, "More").placed(Art::More, CREAM, HUB));
    }
    big.extend(slim);
    Some(big)
}

pub(super) fn arrange(choices: Vec<Choice>, turn: usize, heart: Heart) -> Nine {
    let fits = match choices.iter().any(always) {
        true => seated(choices.clone()),
        false => None,
    };
    debug_assert!(
        fits.is_some() || choices.len() > ORDER.len() || !choices.iter().any(always),
        "more slim petals than gaps: {:?}",
        choices
            .iter()
            .map(|choice| &choice.text)
            .collect::<Vec<_>>()
    );
    let fits = fits.or_else(|| seated(led(&choices, turn)?));
    let fits = fits.or_else(|| seated(paged(choices, turn)));
    let mut nine = fits.expect("a page fits");
    colored(&mut nine);
    let stands = nine.each_ref();
    let stands = stands.map(|choice| choice.as_ref().map(|choice| choice.stand));
    for petal in &mut nine {
        petal.take_if(|choice| !choice.there());
    }
    Nine {
        heart,
        stands,
        petals: nine,
    }
}

impl Editor {
    fn painted_flower(&self, nine: &Nine, drawn: Drawn) -> Div {
        let labels = drawn.labels.iter().filter(|label| label.clear > 0.);
        let labels = labels.map(|label| {
            let choice = nine[label.seat].as_ref().expect("a petal");
            let photo = choice.photo().map(|saved| {
                let extent = PHOTO.map(|side| px(side * label.scale));
                let place = Bounds::centered_at(label.picture, extent);
                self.photo(saved, extent)
                    .absolute()
                    .left(place.left())
                    .top(place.top())
                    .rounded(px(5.))
            });
            let icon = choice.icon.clone().map(|icon| {
                let side = ICON * label.scale;
                let place = Bounds::centered_at(label.picture, size(px(side), px(side)));
                div()
                    .absolute()
                    .left(place.left())
                    .top(place.top())
                    .size(px(side))
                    .p(px(side * 0.15))
                    .rounded(px(6.))
                    .bg(rgb(INK))
                    .child(gpui::img(icon).size_full())
            });
            let words = label.lines.iter().map(|line| {
                let Line { at, size, .. } = line;
                div()
                    .absolute()
                    .left(at.x - px(line.wide / 2. + 1.))
                    .top(at.y - px(line.high / 2.))
                    .w(px(line.wide + 2.))
                    .text_center()
                    .whitespace_nowrap()
                    .text_size(px(*size))
                    .line_height(px(line.high))
                    .opacity(if line.side { 0.8 } else { 1. })
                    .child(line.text.clone())
            });
            let words: Vec<_> = words.collect();
            div()
                .absolute()
                .inset_0()
                .opacity(label.clear)
                .font_family(fonts::TITLE)
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgb(label.ink))
                .children(photo)
                .children(icon)
                .children(words)
        });
        let labels: Vec<_> = labels.collect();
        let heart = drawn.heart.as_ref();
        let heart = heart.map(|middle| Self::painted_heart(&nine.heart, middle));
        let paint = move |_, (), window: &mut Window, _: &mut gpui::App| {
            drawn.shade.paint(DROP_DARK, window);
            drawn.petals.paint(1., window);
            drawn.middle.paint(drawn.fade, window);
        };
        div()
            .absolute()
            .inset_0()
            .child(canvas(|_, _, _| (), paint).absolute().inset_0())
            .children(labels)
            .children(heart)
    }

    fn painted_heart(heart: &Heart, middle: &Middle) -> Div {
        let Middle { emblem, scale, .. } = *middle;
        let extent = |n: f32| px(n * scale);
        let framed = |n: f32| {
            let place = Bounds::centered_at(emblem, size(extent(n), extent(n)));
            let whole = row().absolute().justify_center().size(extent(n));
            whole.left(place.left()).top(place.top())
        };
        let emblem = match &heart.emblem {
            Emblem::Bud | Emblem::Art(_) => None,
            Emblem::Gemma => Some(framed(66.).child(image(&crate::icons::MENU_LOGO).size_full())),
            Emblem::Icon(icon, ground) => {
                let icon = gpui::img(icon.clone()).size_full();
                let whole = framed(66.).p(extent(10.)).rounded(extent(13.));
                Some(whole.opacity(middle.clear).bg(rgb(*ground)).child(icon))
            }
            Emblem::Count(count) => {
                let whole = framed(90.).text_size(extent(66.)).line_height(extent(90.));
                Some(whole.opacity(middle.clear).child(count.to_string()))
            }
        };
        let (top, line) = if middle.caption.lines.len() == 2 {
            (9., 11.5)
        } else {
            (12., 14.)
        };
        let word = column()
            .absolute()
            .left(middle.at.x - px(HEART))
            .top(middle.at.y + px(top))
            .w(px(2. * HEART))
            .items_center()
            .whitespace_nowrap()
            .text_size(px(middle.caption.size))
            .line_height(px(line))
            .opacity(middle.word * middle.clear)
            .children(
                middle
                    .caption
                    .lines
                    .iter()
                    .cloned()
                    .map(|line| div().child(line)),
            );
        div()
            .absolute()
            .inset_0()
            .font_family(fonts::TITLE)
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(rgb(INK))
            .children(emblem)
            .child(word)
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

    pub(super) fn fold(&mut self, into: Option<usize>) {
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
        let levels: Vec<_> = levels.collect();
        let seats: Vec<_> = levels.iter().map(|level| level.seat).collect();
        let next = seats.into_iter().skip(1).map(Some).chain([None]);
        let levels = levels.into_iter().zip(next);
        self.flowers.fold = Some(Fold {
            levels: levels.collect(),
            into,
        });
    }

    pub(super) fn folding(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let fold = self.flowers.fold.as_mut()?;
        let now = Instant::now();
        let mut open = false;
        for (level, next) in &mut fold.levels {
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
        let links = links.map(|((level, _), (next, _))| level.bloom.stem(next.seat, &next.bloom));
        let flowers = fold.levels.iter().map(|(level, next)| {
            self.painted_flower(&level.seen, level.bloom.draw(&level.seen, *next, window))
        });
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
        let nines = choices
            .levels()
            .map(|level| self.nine_of(choices, level, cx));
        let nines: Vec<_> = nines.collect();
        let choices = self.choices_mut()?;
        let (mark, now) = (choices.mark, choices.stem.len());
        for (n, (level, nine)) in choices.levels_mut().zip(&nines).enumerate() {
            level.fit(nine, mark.filter(|_| n == now));
        }
        let nine = &nines[now];
        let form = &choices.now.bloom.form;
        let wish = if choices.aside {
            beside(choices.wish, form, view)
        } else {
            choices.wish
        };
        choices.center = settled(wish, form, view);
        Self::aim_at_tile(choices, cx);
        let (center, moved) = (choices.center, choices.moved);
        let room = Bounds::from_corners(
            pos(EDGE_ROOM, BAR + EDGE_ROOM),
            point(view.width, view.height) - pos(EDGE_ROOM, EDGE_ROOM),
        );
        if choices.grow(room) {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        let choices = self.choices()?;
        let mark = match choices.under() {
            Some(Under::Seat(seat)) => Some(seat),
            _ => None,
        };
        let depth = choices.stem.len();
        let left = |level: usize| {
            let mut gone = choices.gone.iter().filter(|(_, gone)| gone.bloom.covers());
            gone.find(|(at, _)| *at == level + 1)
                .map(|(_, gone)| gone.seat)
        };
        let levels = choices.stem.iter().enumerate().map(|(n, level)| {
            let next = choices.stem.get(n + 1).unwrap_or(&choices.now).seat;
            (level, Some(next))
        });
        let levels = levels.chain([(&choices.now, left(depth))]);
        let gone = choices.gone.iter();
        let levels = levels.chain(gone.map(|(at, level)| (level, left(*at))));
        let mut clipped = false;
        let flowers = levels.enumerate().map(|(index, (level, empty))| {
            let drawn = level.bloom.draw(&level.seen, empty, window);
            if index == depth {
                clipped = if mark == Some(HUB) {
                    drawn
                        .heart
                        .as_ref()
                        .is_some_and(|middle| middle.caption.clipped)
                } else {
                    drawn
                        .labels
                        .iter()
                        .any(|label| Some(label.seat) == mark && label.clipped)
                };
            }
            self.painted_flower(&level.seen, drawn)
        });
        let flowers: Vec<_> = flowers.collect();
        let flower = self.painted_stems(choices.stems()).children(flowers);
        let form = choices.now.bloom.form.clone();
        let worn = nine.petals.iter().flatten().filter_map(Choice::photo);
        let worn: Vec<_> = worn.cloned().collect();
        self.develop_photos(&worn, self.photo_room(), cx);
        let whole = (mark == Some(HUB) && moved && clipped).then(|| nine.heart.word.clone());
        let hint = mark.and_then(|at| nine[at].as_ref()?.hint(clipped));
        let hint = hint.or(whole).map(|hint| tip().max_w(px(300.)).child(hint));
        let whole = form.extent() + center;
        let beside = self.popup_note(cx).or(hint).map(|beside| {
            let below = view.height - whole.bottom() >= whole.top() - px(BAR);
            let (from, to, delta) = if below {
                (gpui::Anchor::BottomCenter, gpui::Anchor::TopCenter, GAP)
            } else {
                (gpui::Anchor::TopCenter, gpui::Anchor::BottomCenter, -GAP)
            };
            gpui::anchored()
                .anchor(to)
                .attach(whole, from)
                .offset(pos(0., delta))
                .snap_to_window_with_margin(px(GAP))
                .child(beside)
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
        let Some(choices) = self.choices_mut() else {
            return;
        };
        let was = choices.under();
        let aside = (choices.center - choices.from).magnitude() as f32 > HEART / 2.;
        let still = if aside { 3. * STILL } else { STILL };
        choices.moved |= (at - choices.from).magnitude() as f32 > still;
        choices.held &= pressed == Some(MouseButton::Right);
        choices.pointer = at;
        Self::aim_at_tile(choices, cx);
        if was != choices.under() {
            cx.notify();
        }
    }

    fn aim_at_tile(choices: &mut Choices, cx: &mut Context<Self>) {
        let at = choices.pointer;
        if choices.moved {
            let bloom = &choices.now.bloom;
            choices.mark = match choices.held {
                true => bloom.form.aim(at - choices.center, FLICK),
                false => bloom.touched(at),
            };
        }
        let leads = |seat: usize| {
            let choice = choices.now.seen[seat].as_ref();
            choice.is_some_and(|choice| choice.item.leads())
        };
        let onward = match choices.under() {
            Some(Under::Seat(seat)) if choices.held && leads(seat) => Some(seat),
            _ => None,
        };
        let rests = choices.rest.as_ref().is_some_and(|(place, seat, _)| {
            Some(*seat) == onward && ((at - *place).magnitude() as f32) < 2. * STILL
        });
        if !rests {
            choices.rest = onward.map(|seat| {
                let paused = cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(PAUSE).await;
                    let _ = this.update(cx, |this, cx| this.lead_on(seat, this.pointer, cx));
                });
                (at, seat, paused)
            });
        }
    }

    fn lead_on(&mut self, seat: usize, at: Pos, cx: &mut Context<Self>) {
        let Some(choices) = self.choices() else {
            return;
        };
        let nine = self.nine(choices, cx);
        let Some(choice) = nine[seat].as_ref() else {
            return;
        };
        let next = match choice.item {
            Item::Turn(page) => (page, 0),
            Item::More => (choices.now.page, choices.now.turn + 1),
            _ => return,
        };
        let heart = Heart::of(choice);
        if matches!(next.0, Page::Machines | Page::Show | Page::Watch) {
            self.worker.fleet.seek();
        }
        if let Some(choices) = self.choices_mut() {
            choices.lead(seat, heart, next, at);
            choices.mark = None;
        }
        cx.notify();
    }

    fn go_back(&mut self, level: usize, at: Option<Pos>, cx: &mut Context<Self>) {
        let pointer = self.pointer;
        let Some(choices) = self.choices_mut() else {
            return;
        };
        choices.go_back(level, at, pointer);
        choices.moved = at.is_none();
        choices.mark = None;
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
        let since = choices.since.elapsed();
        let tap = choices.tap.filter(|_| since < TAP);
        let chosen = since > HOLD && far > FLICK;
        let under = tap.map(Under::Seat).or_else(|| choices.under());
        match under {
            _ if !choices.held => {}
            Some(Under::Earlier(level)) => self.go_back(level, Some(e.position), cx),
            Some(Under::Seat(HUB)) => {}
            _ if !chosen && tap.is_none() => {}
            Some(Under::Seat(mark)) => self.take_tile(mark, e.position, window, cx),
            None => self.shut_popup(window, cx),
        }
        if let Some(choices) = self.choices_mut() {
            (choices.held, choices.rest) = (false, None);
        }
    }

    fn press_tile(&mut self, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if e.button == MouseButton::Right {
            let on = self
                .choices()
                .is_some_and(|choices| choices.covers(e.position));
            self.shut_popup(window, cx);
            let below = e.position.y > px(BAR) && self.canvas_focused(cx) && self.film.is_none();
            let other = !on && below && {
                let target = self.target_at(e.position, Some(e.button)).is_some();
                target || self.wire_at(e.position).is_some()
            };
            if other {
                self.commit_entry();
                self.right_click(e, window, cx);
            }
            return;
        }
        if let Some(choices) = self.choices_mut() {
            choices.moved = true;
        }
        self.point_at_tile(e.position, None, cx);
        let Some(choices) = self.choices() else {
            return;
        };
        let inside = (e.position - choices.center).magnitude() < HEART.into();
        match choices.under() {
            _ if e.click_count > 1 && choices.since.elapsed() < TWICE => {}
            Some(Under::Earlier(level)) => self.go_back(level, Some(e.position), cx),
            _ if inside => self.step_back(cx),
            Some(Under::Seat(mark)) => self.take_tile(mark, e.position, window, cx),
            None => self.shut_popup(window, cx),
        }
    }

    pub(super) fn step_back(&mut self, cx: &mut Context<Self>) {
        let depth = self.choices().map_or(0, |choices| choices.stem.len());
        if let Some(level) = depth.checked_sub(1) {
            self.go_back(level, None, cx);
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
        let Some(choice) = nine[mark].as_ref() else {
            return;
        };
        let item = choice.item.clone();
        if item.leads() {
            return self.lead_on(mark, pointer, cx);
        }
        if !self.stays_after(&item) {
            self.fold(Some(mark));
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
    use super::{
        super::flower::{Bloom, NOOK, apart},
        *,
    };

    #[test]
    fn a_choice_keeps_its_place_and_what_has_none_fills_the_rest() {
        let choice = |text: &str, seat| Choice {
            seat,
            ..Choice::new(Item::Channels, text)
        };
        let names = |nine: &Nine| {
            let name = |choice: &Option<Choice>| choice.as_ref().map_or("", |c| &c.text).to_owned();
            nine.petals[..9]
                .iter()
                .map(name)
                .collect::<Vec<_>>()
                .join(" ")
        };
        let few = || vec![choice("a", None), choice("z", Some(8)), choice("b", None)];
        let hub = || {
            vec![
                choice("a", None),
                choice("z", Some(8)),
                choice("b", Some(HUB)),
            ]
        };
        for list in [few(), hub()] {
            assert_eq!(names(&arrange(list, 0, Heart::default())), " a    b   z");
        }
        let many = || (0..22).map(|n| choice(&n.to_string(), None)).collect();
        let seen = |turn| names(&arrange(many(), turn, Heart::default()));
        let turns = [seen(0), seen(1), seen(2)].join(" ");
        let numbers = turns.split(' ').filter_map(|name| name.parse().ok());
        let mut all: Vec<usize> = numbers.collect();
        all.sort_unstable();
        assert_eq!(all, (0..22).collect::<Vec<_>>());
        assert!(seen(1).contains("More") && !seen(2).contains("More"));
        let slim = |text: &str, seat| choice(text, Some(seat)).sometimes(true);
        let mixed = |turn| {
            let big = (0..9).map(|n| choice(&n.to_string(), None));
            let slim = [slim("x", 8), slim("y", 6), slim("z", 0)];
            names(&arrange(big.chain(slim).collect(), turn, Heart::default()))
        };
        assert_eq!(mixed(0), "z 0 More 3  1 y 2 x");
        assert_eq!(mixed(1), " 4 8 7  5  6 ");
    }

    #[test]
    fn the_flower_stays_in_the_window_and_a_direction_finds_its_petal() {
        let choices = (0..8).map(|_| Choice::new(Item::More, "")).collect();
        let form = Form::of(&arrange(choices, 0, Heart::default()), None);
        let view = size(px(1000.), px(700.));
        assert_eq!(settled(pos(500., 300.), &form, view), pos(500., 300.));
        let corner = form.extent() + settled(pos(3., 699.), &form, view);
        assert!(corner.left() >= px(MARGIN));
        assert!(corner.bottom() <= view.height - px(MARGIN));
        for (way, seat) in [
            (pos(9., 9.), Some(HUB)),
            (pos(0., -900.), Some(1)),
            (pos(80., 10.), Some(5)),
            (pos(-70., 60.), Some(6)),
            (pos(-70., -8.), Some(3)),
        ] {
            assert_eq!(form.aim(way, HEART), seat);
        }
        assert_eq!(step(&form, None, "down"), Some(7));
        assert_eq!(step(&form, Some(3), "right"), Some(5));
        assert_eq!(step(&form, Some(0), "left"), Some(3));

        let ends = [3, 1, 5].map(|at| Choice::new(Item::More, "").placed(Art::More, CREAM, at));
        let nine = arrange(ends.into(), 0, Heart::default());
        let form = Form::of(&nine, None);
        assert!(form.way(3).cos() < -0.8 && form.way(5).cos() > 0.8);
        assert!(form.way(1).sin() < -0.99);
        let color = |at: usize| nine[at].as_ref().map(|choice| choice.color);
        assert!(color(3) != color(1) && color(1) != color(5) && color(5) != color(3));
    }

    #[test]
    fn only_a_drawn_petal_takes_a_press() {
        let taken = |seats: &[(usize, Option<bool>)]| {
            let choices = seats.iter().map(|(seat, there)| {
                let choice = Choice::new(Item::More, "").placed(Art::More, CREAM, *seat);
                match there {
                    Some(there) => choice.sometimes(*there),
                    None => choice,
                }
            });
            let nine = arrange(choices.collect(), 0, Heart::default());
            let (start, center) = (Instant::now(), pos(500., 500.));
            let mut bloom = Bloom::new(center, start);
            bloom.fit(&nine, None);
            assert_eq!(bloom.touched(center + pos(0., -100.)), None);
            for frame in 1..120 {
                let now = start + frame * Duration::from_millis(16);
                bloom.step(now, center, Pose::Open(None));
            }
            let form = bloom.form.clone();
            for seat in form.seats.iter().copied() {
                let end = form.cut(seat).tip;
                let at = |far: f32| center + toward(form.way(seat), far);
                assert_eq!(bloom.touched(at(end - 4.)), Some(seat));
                assert_ne!(bloom.touched(at(end + 10.)), Some(seat));
            }
            move |at: Pos| bloom.touched(center + at)
        };
        let fixed = [0, 1, 2, 3, 5, 7, 8].map(|seat| (seat, None));
        let shown = taken(&[&fixed[..], &[(6, Some(true))]].concat());
        assert_eq!(shown(pos(108., 225.)), None);
        assert_eq!(shown(pos(9., 9.)), Some(HUB));
        let alone = taken(&[(1, None), (3, Some(true))]);
        assert_eq!(alone(pos(0., -400.)), None);
    }

    #[test]
    fn a_slim_petal_stands_in_the_middle_of_its_gap_and_moves_no_big_one() {
        let seats = [Form::compass(), vec![NOOK]].concat();
        for pattern in 0..2 * 3_u32.pow(8) {
            let kind = |n: usize| match pattern / 3_u32.pow(n as u32) {
                nook if n == 8 => 2 * nook,
                kind => kind % 3,
            };
            let bigs: Vec<_> = (0..9).filter(|n| kind(*n) == 1).collect();
            let slims: Vec<_> = (0..9).filter(|n| kind(*n) == 2).collect();
            let gap = |seat: usize| gap(|at| bigs.iter().any(|n| seats[*n] == at), seat);
            let gaps: std::collections::HashSet<_> = slims.iter().map(|n| gap(seats[*n])).collect();
            if bigs.is_empty() || gaps.len() < slims.len() {
                continue;
            }
            let form = |there: u32| {
                let choices = (0..9).filter(|n| kind(*n) > 0).map(|n| {
                    let choice = Choice::new(Item::More, "").placed(Art::More, CREAM, seats[n]);
                    match kind(n) {
                        1 => choice,
                        _ => choice.sometimes(there >> n & 1 == 1),
                    }
                });
                let nine = arrange(choices.collect(), 0, Heart::default());
                (Form::of(&nine, None), nine)
            };
            let (all, seen) = form(511);
            assert_eq!(all.seats.len(), bigs.len() + slims.len());
            let half = std::f32::consts::PI / bigs.len() as f32;
            for slim in &slims {
                let way = all.way(seats[*slim]);
                let mut near = bigs.iter().map(|n| apart(all.way(seats[*n]), way));
                assert!(near.all(|off| off > half - 0.001));
                let before = gap(seats[*slim]).expect("a big petal");
                assert!((apart(all.way(before), way) - half).abs() < 0.001);
                assert_eq!(all.cut(seats[*slim]).tip, all.cut(seats[slims[0]]).tip);
            }
            for there in [0, 0b1_0101_0101, 0b1001_1100] {
                let (few, nine) = form(there);
                let color = |nine: &Nine, seat: usize| nine[seat].as_ref().map(|c| c.color);
                for seat in few.seats.iter().copied() {
                    assert_eq!(few.way(seat), all.way(seat));
                    assert_eq!(few.cut(seat).tip, all.cut(seat).tip);
                    assert_eq!(few.lines(), all.lines());
                    assert_eq!(color(&nine, seat), color(&seen, seat));
                }
                assert!(bigs.iter().all(|n| few.seats.contains(&seats[*n])));
            }
        }
    }
}
