use super::{
    lettering::Word,
    marks::{Pose, Sheet},
    pictures::{Likeness, Picture},
    *,
};
use gpui::{App, ContentMask, Hsla};
use std::sync::Arc;

pub(super) const SMALL: gpui::Size<f32> = gpui::Size {
    width: 36.,
    height: 24.,
};
pub(super) const INSET: f32 = 5.;
pub(super) const LABEL: f32 = 16.;
pub(super) const START: f32 = 51.;
pub(super) const BASE: f32 = 30.6;
const ROUND: f32 = 3.;
const ASIDE: f32 = 0.45;
const MAP: f32 = 400.;

pub(super) type Said = (Rc<Word>, Pos, f32);

#[derive(Clone)]
pub(in crate::editor) enum Face {
    Picture(Picture),
    Map(Arc<Glimpse>),
    Blank,
    Coming,
}

#[derive(Clone)]
pub(in crate::editor) struct Look {
    pub picture: Bounds<Pixels>,
    pub said: Vec<Said>,
    pub patch: Option<Bounds<Pixels>>,
    pub till: f32,
}

impl Face {
    pub fn of(likeness: Option<&Likeness>) -> Self {
        match likeness {
            Some(Likeness::Picture(picture)) => Self::Picture(picture.clone()),
            Some(Likeness::Map(map)) => Self::Map(map.clone()),
            None => Self::Blank,
        }
    }

    pub fn bare(&self) -> bool {
        !matches!(self, Self::Picture(_))
    }

    pub fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let picture = match self {
            Self::Picture(picture) => picture,
            Self::Coming => {
                let blank = fill(bounds, rgb(bar::PATCH)).corner_radii(px(ROUND));
                return window.paint_quad(blank);
            }
            Self::Map(_) | Self::Blank => {
                let mask = Some(ContentMask { bounds });
                return window.with_content_mask(mask, |window| {
                    self.paint_paper(bounds, window, cx);
                });
            }
        };
        let [wide, high] = [picture.extent.0, picture.extent.1].map(|v| v as f32);
        let scale = (f32::from(bounds.size.width) / wide).max(f32::from(bounds.size.height) / high);
        let whole = size(px(wide * scale), px(high * scale));
        let corner = bounds.center() - point(whole.width / 2., whole.height / 2.);
        let image = picture.near(f32::from(whole.width) * window.scale_factor());
        let whole = Bounds::new(corner, whole).dilate(px(0.01));
        let _ = window.paint_image(bounds, whole, px(ROUND).into(), image.clone(), 0, false);
    }

    fn paint_paper(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let share = (f32::from(bounds.size.width) / MAP).min(1.);
        let pan = pos(GRID * 0.5, GRID * 0.5) * share.max(0.3);
        paper::paint(pan, share.max(0.3), false, bounds, window);
        if let Self::Map(map) = self {
            let room = Bounds::new(Pos::default(), bounds.size);
            let sheet = Sheet::drawn(window, |pen| map.fill(room, pen));
            sheet.paint_once(bounds.origin, Pose::STILL, window, cx);
        }
    }
}

impl Look {
    pub fn moved(&self, by: Pos) -> Self {
        let said = self.said.iter();
        Self {
            said: said
                .map(|(word, at, size)| (word.clone(), *at + by, *size))
                .collect(),
            picture: self.picture + by,
            patch: self.patch.map(|patch| patch + by),
            till: self.till + f32::from(by.x),
        }
    }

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
            till: self.till,
        }
    }

    pub fn write(&self, ink: Hsla, window: &mut Window, cx: &mut App) {
        for (word, at, size) in &self.said {
            let ink = ink.opacity(if word.aside() { ASIDE } else { 1. });
            word.paint(*at, *size, ink, window, cx);
        }
    }
}
