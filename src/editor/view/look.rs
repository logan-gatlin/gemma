use super::{
    lettering::Word,
    pictures::{Likeness, Picture},
    sketch::{self, Sketch},
    *,
};
use gpui::{App, Hsla};
use std::sync::Arc;

const ROUND: f32 = 3.;
const ASIDE: f32 = 0.45;

pub(super) type Said = (Rc<Word>, Pos, f32);

#[derive(Clone)]
pub(in crate::editor) enum Face {
    Picture(Picture),
    Cards(Rc<Sketch>),
    Blank,
    Coming,
}

#[derive(Clone)]
pub(in crate::editor) struct Look {
    pub picture: Bounds<Pixels>,
    pub said: Vec<Said>,
    pub patch: Option<Bounds<Pixels>>,
}

impl Face {
    pub fn of(likeness: Option<&Likeness>) -> Self {
        match likeness {
            Some(Likeness::Picture(picture)) => Self::Picture(picture.clone()),
            Some(Likeness::Drawn(plan)) => sketch::drawn(plan).map_or(Self::Coming, Self::Cards),
            None => Self::Blank,
        }
    }

    pub fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Picture(a), Self::Picture(b)) => Arc::ptr_eq(&a.image, &b.image),
            (Self::Cards(a), Self::Cards(b)) => Rc::ptr_eq(a, b),
            (Self::Blank, Self::Blank) | (Self::Coming, Self::Coming) => true,
            _ => false,
        }
    }

    pub fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let picture = match self {
            Self::Picture(picture) => picture,
            Self::Blank | Self::Coming => return,
            Self::Cards(sketch) => return sketch.paint(bounds, window, cx),
        };
        let [wide, high] = [picture.extent.0, picture.extent.1].map(|v| v as f32);
        let scale = (f32::from(bounds.size.width) / wide).max(f32::from(bounds.size.height) / high);
        let whole = size(px(wide * scale), px(high * scale));
        let corner = bounds.center() - point(whole.width / 2., whole.height / 2.);
        let image = picture.near(f32::from(whole.width) * window.scale_factor());
        let whole = Bounds::new(corner, whole).dilate(px(0.01));
        let _ = window.paint_image(bounds, whole, px(ROUND).into(), image.clone(), 0, false);
    }
}

impl Look {
    pub fn scaled(&self, from: Pos, to: Pos, scale: f32) -> Self {
        let at = |at: Pos| to + (at - from) * scale;
        let bounds = |bounds: Bounds<Pixels>| {
            Bounds::from_corners(at(bounds.origin), at(bounds.bottom_right()))
        };
        let said = self.said.iter();
        Self {
            said: said
                .map(|(word, place, size)| (word.clone(), at(*place), size * scale))
                .collect(),
            picture: bounds(self.picture),
            patch: self.patch.map(bounds),
        }
    }

    pub fn write(&self, ink: Hsla, window: &mut Window, cx: &mut App) {
        for (word, at, size) in &self.said {
            let ink = ink.opacity(if word.aside() { ASIDE } else { 1. });
            word.paint(*at, *size, ink, window, cx);
        }
    }
}
