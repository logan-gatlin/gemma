use super::{
    ear::LEAN,
    lettering::{Name, RISE},
    look::Face,
    palette::INK,
    *,
};
use crate::editor::{
    Tabs,
    motion::{self, Glide},
    projects::{self, tints},
    ways::Stage,
};
use gpui::{App, BoxShadow, Task};

const REST: Duration = Duration::from_millis(450);
const COMES: f32 = 130.;
const GOES: f32 = 90.;
const HIGH: f32 = 184.;
const WIDE: [f32; 2] = [170., 276.];
const BELOW: f32 = 7.;
const SAID: f32 = 15.;
const LINE: f32 = 19.;
const PAD: f32 = 11.;
const LINES: usize = 6;

pub(in crate::editor) struct Peek {
    tab: usize,
    front: bool,
    over: Option<usize>,
    shows: Glide,
    wait: Option<Task<()>>,
}

impl Default for Peek {
    fn default() -> Self {
        Self {
            tab: usize::MAX,
            front: false,
            over: None,
            shows: Glide::rest(0.),
            wait: None,
        }
    }
}

impl Peek {
    fn go(&mut self, to: f32) {
        let span = if to > 0. { COMES } else { GOES };
        let span = motion::span(span as u64).as_secs_f32() * 1000.;
        if self.shows.end() != to {
            self.shows.go(to, span, 0., Instant::now());
        }
    }

    pub fn leave(&mut self) {
        self.wait = None;
        self.go(0.);
    }
}

impl Tabs {
    pub(in crate::editor) fn peek_at(
        &mut self,
        under: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if under == self.peek.over {
            return;
        }
        self.peek.over = None;
        self.peek.leave();
        let tab = self.open.iter().find(|tab| Some(tab.id) == under);
        let Some(tab) = tab.filter(|_| self.may_peek(cx)) else {
            return;
        };
        let id = tab.id;
        self.peek.over = Some(id);
        let (path, front) = (tab.path.clone(), self.on_paper(tab));
        if let Some(gallery) = self.gallery(cx).filter(|_| !front) {
            gallery.update(cx, |gallery, cx| gallery.want(&path, cx));
        }
        if self.peek.shows.at(Instant::now()) > 0.4 {
            (self.peek.tab, self.peek.front) = (id, front);
            return self.peek.go(1.);
        }
        self.peek.wait = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(REST).await;
            let _ = this.update(cx, |this, cx| {
                (this.peek.tab, this.peek.front) = (id, front);
                this.peek.go(1.);
                cx.notify();
            });
        }));
    }

    fn may_peek(&self, cx: &App) -> bool {
        let front = self.front.read(cx);
        self.ways.stage() == Stage::Work
            && self.naming.is_none()
            && !self.pulls()
            && !front.shows_choices()
            && !front.carries()
    }

    pub(in crate::editor) fn peek(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Canvas<()>> {
        if !self.may_peek(cx) {
            self.peek.leave();
        }
        let now = Instant::now();
        if self.peek.shows.moving(now) {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        let clear = self.peek.shows.at(now);
        let tab = self.open.iter().find(|tab| tab.id == self.peek.tab)?;
        let [left, seat] = self.ways.seat(tab.id).filter(|_| clear > 0.01)?;
        let closes = Self::crossed(seat).then_some(false);
        let mut flap = self.flap(tab, [left, seat], closes, window, cx);
        flap.short |= self.hides(tab.id, &flap, window, cx);
        let photo = (!self.peek.front).then_some(&tab.path);
        let photo = photo.map(|path| self.photo(path, cx));
        let (face, ratio) = photo.unwrap_or((Face::Blank, 1.));
        if matches!(face, Face::Blank) && !flap.short {
            return None;
        }
        let blank = matches!(face, Face::Blank);
        let wide = (HIGH * ratio).clamp(WIDE[0], WIDE[1]);
        let high = if blank { 0. } else { (wide / ratio).min(HIGH) };
        let name = flap.short.then(|| {
            let name = Name::of(&projects::title(&tab.path), None, window);
            name.set((wide - 2. * PAD) / SAID, LINES, window)
        });
        let rows = name.unwrap_or_default();
        let foot = if rows.is_empty() {
            0.
        } else {
            LINE * rows.len() as f32 + if blank { 2. * PAD - 4. } else { PAD - 1. }
        };
        let room = f32::from(window.viewport_size().width) - wide - 10.;
        let corner = pos((left - LEAN).min(room).max(10.), BAR + BELOW);
        let picture = Bounds::new(corner, size(px(wide), px(high)));
        let card = Bounds::new(corner, size(px(wide), px(high + foot)));
        let tint = flap.tint;
        let paint = move |_, (), window: &mut Window, cx: &mut App| {
            window.with_element_opacity(Some(clear), |window| {
                let ink = gpui::Hsla::from(rgb(INK));
                let near = BoxShadow::new(px(0.), px(2.), ink.opacity(0.3)).blur_radius(px(5.));
                let far = BoxShadow::new(px(0.), px(9.), ink.opacity(0.3)).blur_radius(px(26.));
                window.paint_drop_shadows(card, px(4.).into(), &[far, near]);
                let rim = fill(card.dilate(px(1.)), rgb(tints::rim(tint)));
                window.paint_quad(rim.corner_radii(px(5.)));
                window.paint_quad(fill(card, rgb(tint)).corner_radii(px(4.)));
                if !blank {
                    face.paint(picture.inset(px(5.)), window, cx);
                }
                let first = f32::from(card.bottom()) - foot + if blank { PAD - 2. } else { -1. };
                for (at, row) in rows.iter().enumerate() {
                    let base = first + LINE * at as f32 + SAID * (RISE - 0.25);
                    for (word, x) in row {
                        let at = pos(f32::from(card.left()) + PAD + x * SAID, base);
                        word.paint(at, SAID, rgb(INK).into(), window, cx);
                    }
                }
            });
        };
        Some(canvas(|_, _, _| (), paint).absolute().inset_0())
    }
}
