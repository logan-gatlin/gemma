use super::{
    lettering::Word,
    pictures::{Likeness, Picture},
    sketch::{self, Sketch},
    *,
};
use crate::editor::motion::{QUICK, Slide};
use gpui::App;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(super) enum Fit {
    Cover,
    Center,
    File(f32),
}

pub(super) type Said = (Rc<Word>, Pos, f32);

#[derive(Clone)]
pub(in crate::editor) enum Face {
    Picture(Picture),
    Cards(Rc<Sketch>),
    Blank,
    Torn,
    Coming,
}

impl Face {
    pub(super) fn arrival(since: Instant) -> Slide {
        Slide::appear(QUICK, since)
    }

    pub(super) fn of(known: Option<(Option<&Likeness>, Instant)>) -> (Self, Slide) {
        match known {
            Some((Some(Likeness::Picture(picture)), since)) => {
                (Self::Picture(picture.clone()), Self::arrival(since))
            }
            Some((Some(Likeness::Drawn(plan)), since)) => match sketch::drawn(plan) {
                Some((sketch, ready)) => (Self::Cards(sketch), Self::arrival(since.max(ready))),
                None => (Self::Coming, Slide::rest(true)),
            },
            Some((Some(Likeness::Torn), _)) => (Self::Torn, Slide::rest(true)),
            Some((None, _)) => (Self::Blank, Slide::rest(true)),
            None => (Self::Coming, Slide::rest(true)),
        }
    }

    pub fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Picture(a), Self::Picture(b)) => Arc::ptr_eq(&a.image, &b.image),
            (Self::Cards(a), Self::Cards(b)) => Rc::ptr_eq(a, b),
            (Self::Blank, Self::Blank)
            | (Self::Torn, Self::Torn)
            | (Self::Coming, Self::Coming) => true,
            _ => false,
        }
    }

    pub fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        self.draw(bounds, Fit::Cover, window, cx);
    }

    pub(super) fn draw(&self, bounds: Bounds<Pixels>, fit: Fit, window: &mut Window, cx: &mut App) {
        let picture = match self {
            Self::Picture(picture) => picture,
            Self::Blank | Self::Torn | Self::Coming => return,
            Self::Cards(sketch) => return sketch.paint(bounds, window, cx),
        };
        let (w, h) = picture.extent;
        let (w, h) = (px(w as f32), px(h as f32));
        let (clip, whole, round) = match fit {
            Fit::File(scale) => {
                let low = (bounds.size.height - h * scale) / px(scale);
                let at = bounds.origin + pos(0., low.round().max(0.) * scale);
                let whole = Bounds::new(at, size(w * scale, h * scale));
                (whole, whole, wall::RADIUS)
            }
            Fit::Cover | Fit::Center => {
                let (x, y) = (bounds.size.width / w, bounds.size.height / h);
                let cover = matches!(fit, Fit::Cover);
                let scale = if cover { x.max(y) } else { x.min(y) };
                let whole = Bounds::centered_at(bounds.center(), size(w * scale, h * scale));
                (if cover { bounds } else { whole }, whole, 3.)
            }
        };
        let image = picture.near(f32::from(whole.size.width) * window.scale_factor());
        let whole = whole.dilate(px(0.01));
        let _ = window.paint_image(clip, whole, px(round).into(), image.clone(), 0, false);
    }
}
