use super::*;
use crate::editor::view::{
    files::cover::{DARKS, SOFT, label},
    lettering::{FALL, RISE, Word},
    palette::blend,
};
use crate::editor::ways::SHORT;
use gpui::ContentMask;

pub(super) const PALE: u32 = 0xc4eaf8;
pub(super) const QUIET: u32 = 0x3d5b69;
pub(super) const FOLDED: u32 = 0x4b9fc9;
pub(super) const HANG: f32 = 7.;
const DEEP: [u32; 4] = [SKY, 0x6cbfe2, 0x5cb0d6, 0x4fa3ca];
const TITLE: f32 = 27.;
const FADES: usize = 6;
const FRONT: f32 = 12.;
const BACK: f32 = 8.;
const TUCK: f32 = 0.5;
const LETTERS: f32 = 2.4;
const LONGEST: usize = 120;

#[derive(Clone, Copy)]
pub(in crate::editor::view) struct Berth {
    pub edge: f32,
    pub tab: Option<[f32; 2]>,
    pub light: bool,
}

impl Berth {
    pub fn below(view: gpui::Size<Pixels>) -> Self {
        Self {
            edge: f32::from(view.height) + 130.,
            tab: None,
            light: false,
        }
    }
}

pub(super) struct Room {
    pub edge: f32,
    pub margin: f32,
    pub shelf: f32,
    pub left: f32,
    pub row: f32,
    pub beyond: f32,
    pub wall: Bounds<Pixels>,
}

type Line = Vec<(Rc<Word>, f32)>;

pub(super) struct Flap {
    path: PathBuf,
    name: String,
    line: Line,
    own: f32,
    short: bool,
    place: [f32; 2],
}

pub(super) struct Pulled {
    begin: [f32; 2],
    along: Glide,
    before: Rc<Vec<Flap>>,
}

pub(super) fn slab(text: impl Into<String>, size: f32) -> Div {
    div()
        .font_family(fonts::SLAB)
        .font_weight(fonts::LABEL)
        .text_size(px(size))
        .child(text.into())
}

fn shaped(text: impl Into<String>) -> Div {
    row()
        .relative()
        .flex_none()
        .h(px(FIELD))
        .px(px(20.))
        .rounded_full()
        .child(slab(text, 15.))
}

pub(super) fn key<T: 'static>(
    text: impl Into<String>,
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    shaped(text)
        .bg(rgb(YELLOW))
        .hover(|s| s.bg(rgb(blend(YELLOW, INK, 0.1))))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                press(this, window, cx);
                cx.notify();
            }),
        )
}

pub(super) fn idle(text: impl Into<String>) -> Div {
    shaped(text).cursor_default().text_color(rgb(QUIET))
}

pub(super) fn written(field: Div) -> Div {
    let field = field.bg(rgb(PALE)).font_family(fonts::SLAB);
    field.font_weight(fonts::LABEL)
}

pub(super) fn toggle<T: 'static>(
    text: &'static str,
    on: bool,
    cx: &Context<T>,
    press: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) -> Div {
    let line = div().absolute().left_0().right_0().bottom(px(6.)).h(px(2.));
    row()
        .relative()
        .h(px(FIELD))
        .cursor_pointer()
        .text_color(rgb(if on { INK } else { QUIET }))
        .hover(|s| s.text_color(rgb(INK)))
        .child(slab(text, 14.))
        .when(on, |s| s.child(line.bg(rgb(INK))))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                press(this, window, cx);
                cx.notify();
            }),
        )
}

fn fitted(text: &str, most: f32, window: &Window) -> (Line, f32, bool) {
    let signs: Vec<_> = text
        .char_indices()
        .map(|(at, _)| at)
        .take(LONGEST)
        .collect();
    if signs.len() < LONGEST {
        let whole = label(text, window);
        if whole.1 <= most {
            return (whole.0, whole.1, false);
        }
    }
    let part = |count: usize| label(&format!("{}…", text[..signs[count]].trim_end()), window);
    let counts: Vec<_> = (1..signs.len()).collect();
    let fits = counts.partition_point(|&count| part(count).1 <= most);
    let (line, own) = match fits {
        0 => label("…", window),
        fits => part(fits),
    };
    (line, own, true)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn raised(tall: f32) -> f32 {
    (tall * 0.12).round()
}

fn deepened(far: f32) -> u32 {
    let at = |far: usize| DEEP[far.min(DEEP.len() - 1)];
    blend(at(far as usize), at(far as usize + 1), far.fract())
}

impl Browser {
    pub(super) fn plan(&self, view: gpui::Size<Pixels>) -> Option<Room> {
        let sleeve = self.sleeve.as_ref()?;
        let [wide, high] = [view.width, view.height].map(f32::from);
        let edge = BAR + sleeve.tall + 12.;
        let margin = margin(wide);
        let shelf = (wide * 0.15).clamp(150., 250.);
        let left = margin + shelf + 24.;
        let row = edge + 22.;
        let films = if self.films() { MORE } else { 0. };
        let top = row + FIELD + films + 12.;
        let right = wide - margin - self.beside();
        Some(Room {
            edge,
            margin,
            shelf,
            left,
            row,
            beyond: margin.min(24.),
            wall: Bounds::from_corners(pos(left, top), pos(right, high)),
        })
    }

    fn flaps(&self, plan: &Room, window: &Window) -> Vec<Flap> {
        let Some(sleeve) = &self.sleeve else {
            return vec![];
        };
        let (tall, word) = (sleeve.tall, sleeve.word);
        let begin = plan.margin + 0.6 * tall;
        let room = f32::from(plan.wall.right()) + self.beside() - begin - 0.6 * tall;
        let most = 2 + (room / (TUCK * tall)).max(0.) as usize;
        let parts = names::trail(&self.folder, user_folder().as_deref(), most);
        let last = parts.len().saturating_sub(1);
        let parts = parts.into_iter().enumerate().map(|(at, (name, path))| {
            let most = if at == last { FRONT } else { BACK };
            let most = if at + 1 >= last && last > 0 {
                most.min((0.5 * room - 1.5 * tall) / word)
            } else {
                most
            };
            let (line, own, cut) = fitted(&name, most, window);
            (name, path, (line, own, cut), own * word + 1.5 * tall)
        });
        let mut parts: Vec<_> = parts.collect();
        let near = parts.len().saturating_sub(2);
        let last: f32 = parts[near..].iter().map(|part| part.3).sum();
        let mut left = room - last;
        let skipped = near.saturating_sub((left / (TUCK * tall)).max(0.) as usize);
        parts.drain(..skipped);
        let mut shares = vec![None; parts.len()];
        for at in (0..near - skipped).rev() {
            let share = left - TUCK * tall * at as f32;
            let least = (LETTERS * word + 1.6 * tall).min(parts[at].3);
            shares[at] = match () {
                () if share >= parts[at].3 => None,
                () if share >= least => Some(share),
                () => Some(TUCK * tall),
            };
            left -= shares[at].unwrap_or(parts[at].3);
        }
        let mut from = begin;
        let flaps = parts.into_iter().zip(shares);
        let flaps = flaps.map(|((name, path, whole, step), share)| {
            let (line, own, cut) = match share {
                Some(share) => fitted(&name, (share - tall) / word, window),
                None => whole,
            };
            let named = share.is_none() || own > LETTERS / 2.;
            let start = from;
            from += share.unwrap_or(step);
            let over = if share.is_some() { 0.3 } else { -0.6 };
            Flap {
                short: share.is_some() || cut,
                name,
                path,
                line: if named { line } else { vec![] },
                own,
                place: [start.round(), (from + over * tall).round()],
            }
        });
        flaps.collect()
    }

    pub(super) fn lay(&mut self, plan: &Room, still: bool, window: &Window) {
        let wide = plan.wall.right() + px(self.beside());
        let laid = Some((self.folder.clone(), [wide, px(plan.edge)]));
        if self.laid == laid {
            return;
        }
        self.laid = laid;
        let flaps = Rc::new(self.flaps(plan, window));
        let before = std::mem::replace(&mut self.flaps, flaps);
        let known = before.last().filter(|flap| flap.path != Path::new(""));
        self.pulled = known.filter(|_| !still).map(|flap| {
            let time = self.clock.time;
            let begin = self.pulled.as_ref().map_or(flap.place, |pulled| {
                let t = pulled.along.at(time);
                [0, 1].map(|end| mix(pulled.begin[end], flap.place[end], t))
            });
            let mut along = Glide::rest(0.);
            along.go(1., SHORT, 0., time);
            Pulled {
                begin,
                along,
                before: before.clone(),
            }
        });
    }

    pub(super) fn slides(&self) -> bool {
        let pulled = self.pulled.as_ref();
        pulled.is_some_and(|pulled| pulled.along.moving(self.clock.time))
    }

    pub(super) fn lift(&mut self) -> bool {
        let time = self.clock.time;
        let tall = self.sleeve.as_ref().map_or(0., |sleeve| sleeve.tall);
        if let Some(over) = &self.over
            && !self.lifts.iter().any(|(path, _)| path == over)
        {
            self.lifts.push((over.clone(), Glide::rest(0.)));
        }
        for (path, lift) in &mut self.lifts {
            let to = if self.over.as_ref() == Some(path) {
                raised(tall)
            } else {
                0.
            };
            if lift.end() != to {
                lift.go(to, 200., 0., time);
            }
        }
        self.lifts
            .retain(|(_, lift)| lift.end() > 0. || lift.moving(time));
        self.lifts.iter().any(|(_, lift)| lift.moving(time))
    }

    pub(super) fn folder(&self, plan: &Room, window: &Window) -> gpui::Canvas<()> {
        let (sleeve, berth, t) = (self.sleeve.clone(), self.berth, self.risen);
        let (edge, margin, row) = (plan.edge, plan.margin, plan.row);
        let room = plan.left - margin - 16.;
        let (time, flaps) = (self.clock.time, self.flaps.clone());
        let title = label(self.title(), window);
        let pulled = self.pulled.as_ref();
        let along = pulled.map_or(1., |pulled| pulled.along.at(time));
        let begin = pulled.map(|pulled| pulled.begin);
        let before = pulled.map(|pulled| pulled.before.clone());
        let lifted = |path: &Path| {
            let lift = self.lifts.iter().find(|(own, _)| own == path);
            lift.map_or(0., |(_, lift)| lift.at(time))
        };
        let lifts: Vec<_> = flaps.iter().map(|flap| lifted(&flap.path)).collect();
        let paint = move |view: Bounds<Pixels>, (), window: &mut Window, cx: &mut gpui::App| {
            let Some((sleeve, berth)) = sleeve.as_ref().zip(berth) else {
                return;
            };
            let Some((front, behind)) = flaps.split_last() else {
                return;
            };
            let (tall, word) = (sleeve.tall, sleeve.word);
            let base = -tall / 2. + 2. + (RISE - FALL) / 2. * word;
            let [wide, high] = [view.size.width, view.size.height].map(f32::from);
            let named = berth.tab.map_or(1., |_| ((t - 0.15) / 0.3).clamp(0., 1.));
            let rises = ((t - 0.35) / 0.65).clamp(0., 1.);
            let down = match berth.tab {
                Some(_) => (1. - rises) * (tall + 4.),
                None => 0.,
            };
            let begin = begin.unwrap_or(front.place);
            let own = [0, 1].map(|end| mix(begin[end], front.place[end], along));
            let shut = berth.tab.unwrap_or(own);
            let own = [0, 1].map(|end| mix(shut[end], own[end], t));
            let cut = (own[0] + own[1]) / 2.;
            let old = before.as_ref().filter(|_| along < 1.);
            let old = old.map_or(&[][..], |before| &before[..]);
            let mut shown = vec![];
            let slid =
                |from: [f32; 2], to: [f32; 2]| [0, 1].map(|end| mix(from[end], to[end], along));
            for (at, (flap, lift)) in behind.iter().zip(&lifts).enumerate() {
                let far = (behind.len() - at) as f32;
                let was = old.iter().position(|own| own.path == flap.path);
                let was = was.or(old.len().checked_sub(1));
                let (place, far) = was.map_or((flap.place, far), |was| {
                    let deep = (old.len() - 1 - was) as f32;
                    (slid(old[was].place, flap.place), mix(deep, far, along))
                });
                shown.push((flap, place, far, *lift));
            }
            for (at, flap) in old.iter().enumerate().take(old.len().saturating_sub(1)) {
                if !behind.iter().any(|own| own.path == flap.path) {
                    let deep = (old.len() - 1 - at) as f32;
                    shown.push((flap, slid(flap.place, front.place), deep, 0.));
                }
            }
            let shade =
                |tab: [f32; 2], edge: f32, room: [f32; 2], over: f32, window: &mut Window| {
                    let top = if over > 0. { 1.6 } else { 1. };
                    let (ink, by) = match berth.light {
                        _ if over <= 0. => (DARKS[0], 0.5),
                        true => (SOFT, over),
                        false => (DARKS[0], over),
                    };
                    let mut strip = |from: f32, till: f32, share: f32| {
                        let corner = pos(from, edge - top * tall);
                        let bounds = Bounds::from_corners(corner, pos(till.max(from), edge + 2.));
                        let ink = (ink, share * by * mix(0.3, 0.13, t));
                        sleeve.shade(tab, edge, ink, bounds, window);
                    };
                    let mut from = room[0];
                    if over <= 0. && from > 0. {
                        let step = (0.32 * tall / FADES as f32).ceil();
                        for at in 1..=FADES {
                            let till = (from + step).min(room[1]);
                            strip(from, till, at as f32 / (FADES + 1) as f32);
                            from = till;
                        }
                    }
                    strip(from, room[1], 1.);
                };
            let say = |line: &Line,
                       start: f32,
                       foot: f32,
                       ink: f32,
                       window: &mut Window,
                       cx: &mut gpui::App| {
                let ink = gpui::Hsla::from(rgb(INK)).opacity(ink);
                for (own, x) in line {
                    own.paint(pos(start + x * word, foot), word, ink, window, cx);
                }
            };
            let (edge, full) = (edge + down, raised(tall));
            let near = |from: f32| (from - 0.3 * tall).max(0.);
            let mut foot = 0.;
            let bounds = Bounds::from_corners(pos(0., 0.), pos(cut, high));
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                let tucks = |a: &(_, [f32; 2], f32, f32), b: &(_, [f32; 2], f32, f32)| {
                    b.1[0] < a.1[1] + 0.3 * tall
                };
                let mut runs = shown.chunk_by(tucks).peekable();
                while let Some(run) = runs.next() {
                    let whole = [run[0].1[0], run[run.len() - 1].1[1]];
                    let next = runs
                        .peek()
                        .map_or(own[0] + 0.25 * tall, |next| next[0].1[0]);
                    let end = next.min(whole[1] + 0.6 * tall);
                    shade(whole, edge, [foot, near(whole[0])], 0., window);
                    shade(whole, edge, [near(whole[0]), end], 1., window);
                    for (at, (flap, place, far, lift)) in run.iter().enumerate() {
                        let edge = edge - lift;
                        if at > 0 {
                            shade(*place, edge, [foot, place[0] + 0.3 * tall], 0., window);
                        }
                        foot = match *lift > 0. {
                            true => 0.,
                            false => (place[0] - 0.86 * tall).max(0.).round(),
                        };
                        if *lift > 0. {
                            let room = [near(place[0]), place[1] + 0.6 * tall];
                            shade(*place, edge, room, lift / full, window);
                        }
                        sleeve.paint(*place, edge, deepened(*far), edge + lift + 2., window);
                        let start = place[0] + 0.45 * tall;
                        say(&flap.line, start, edge + base, 0.72, window, cx);
                    }
                }
            });
            let edge = edge - down;
            shade(own, edge, [foot, near(own[0]).min(cut)], 0., window);
            shade(own, edge, [near(own[0]), wide], 1., window);
            sleeve.paint(own, edge, SKY, edge + high, window);
            let bounds =
                Bounds::from_corners(pos(own[0] - 0.2 * tall, 0.), pos(own[1] + 0.2 * tall, high));
            let mut face = |line: &Line, wide: f32, ink: f32| {
                let start = (own[0] + own[1] - wide * word) / 2.;
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    say(line, start, edge + base, ink, window, cx);
                });
            };
            let fresh = ((along - 0.35) / 0.4).clamp(0., 1.);
            face(&front.line, front.own, named * fresh);
            if let Some(gone) = old.last().filter(|_| along < 0.3) {
                face(&gone.line, gone.own, named * (1. - along / 0.3));
            }
            if named < 1. {
                face(&title.0, title.1, 1. - named);
            }
            let size = word.min(TITLE).min(room / title.1);
            let line = row + FIELD / 2. + 0.36 * size;
            for (word, start) in &title.0 {
                let place = pos(margin + start * size, line);
                word.paint(place, size, rgb(INK).into(), window, cx);
            }
        };
        canvas(|_, _, _| (), paint)
    }

    pub(super) fn ears(&self, plan: &Room, cx: &Context<Self>) -> Vec<gpui::AnyElement> {
        let tall = self.sleeve.as_ref().map_or(0., |sleeve| sleeve.tall);
        if self.slides() || self.risen < 1. {
            let strip = div().absolute().left_0().right_0().occlude();
            let strip = strip.top(px(plan.edge - tall)).h(px(tall));
            return vec![strip.into_any_element()];
        }
        let last = self.flaps.len().saturating_sub(1);
        let ears = self.flaps.iter().enumerate().map(|(at, flap)| {
            let [from, till] = flap.place;
            let up = match self.over.as_ref() == Some(&flap.path) {
                true => raised(tall),
                false => 0.,
            };
            let named = flap.short.then(|| {
                let area = div().absolute().size_full();
                tipped(area, format!("flap {at}"), &flap.name)
            });
            let ear = div()
                .id(("flap", at))
                .absolute()
                .left(px(from - 0.3 * tall))
                .w(px(till - from + 0.6 * tall))
                .top(px(plan.edge - tall - up))
                .h(px(tall + up))
                .occlude()
                .children(named);
            if at == last {
                return ear.into_any_element();
            }
            let (path, own) = (flap.path.clone(), flap.path.clone());
            ear.cursor_pointer()
                .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
                    let over = inside.then(|| own.clone());
                    if *inside || this.over.as_ref() == Some(&own) {
                        this.over = over;
                        cx.notify();
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.over = None;
                        this.go(path.clone(), None, window, cx);
                    }),
                )
                .into_any_element()
        });
        ears.collect()
    }
}
