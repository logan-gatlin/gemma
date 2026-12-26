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
pub(super) const GAP: f32 = 0.278;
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
    pub below: bool,
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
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
    pub fn in_tab(&self, left: f32, wide: f32) -> Self {
        let mut end = left + START;
        let said = self.said.iter().map(|(word, ..)| {
            let at = pos(end, BASE);
            end += (word.width + GAP) * LABEL;
            (word.clone(), at, LABEL)
        });
        Self {
            said: said.collect(),
            picture: Bounds::new(
                pos(left + INSET, (BAR - SMALL.height) / 2.),
                size(px(SMALL.width), px(SMALL.height)),
            ),
            patch: Some(Bounds::from_corners(
                pos(left + 44., 12.),
                pos(left + wide - 36., 36.),
            )),
            till: left + wide - if wide < 100. { wide - 46. } else { 32. },
            below: false,
        }
    }

    pub fn in_folder(&self, [from, till]: [f32; 2], line: f32, size: f32, wide: f32) -> Self {
        let by = size / LABEL;
        let widths = self.said.iter().map(|(word, ..)| word.width + GAP);
        let long = START * by + (widths.sum::<f32>() - GAP) * size;
        let start = (from + till - long.min(till - from)) / 2.;
        let mut end = start + (START - INSET) * by;
        let said = self.said.iter().map(|(word, ..)| {
            let at = pos(end, line);
            end += (word.width + GAP) * size;
            (word.clone(), at, size)
        });
        let small = gpui::size(px(SMALL.width * by), px(SMALL.height * by));
        let middle = line - 0.41 * size;
        Self {
            said: said.collect(),
            picture: Bounds::new(pos(start, middle - SMALL.height * by / 2.), small),
            patch: None,
            till: wide + 400.,
            below: false,
        }
    }

    pub fn between(&self, other: &Self, k: f32, side: f32, lift: f32) -> Self {
        let left = |t| {
            let ends = [self, other].map(|look| f32::from(look.picture.left()));
            mix(ends[0], ends[1], t)
        };
        let slip = pos(left(side) - left(k), lift * (1. - k));
        let bounds = |a, b| motion::between(a, b, k.clamp(0., 1.)) + slip;
        let foot = |look: &Self| f32::from(look.picture.bottom());
        let said = self.said.iter().zip(&other.said).map(|(a, b)| {
            let size = mix(a.2, b.2, k);
            let [from, to] = [a, b].map(|said| said.1.map(f32::from));
            let y = if self.below {
                let hangs = mix(
                    (from.y - foot(self)) * size / a.2,
                    to.y - foot(other),
                    k.powi(4),
                );
                mix(foot(self), foot(other), k) + hangs
            } else {
                mix(from.y, to.y, k)
            };
            (a.0.clone(), pos(mix(from.x, to.x, k), y) + slip, size)
        });
        Self {
            said: said.collect(),
            picture: bounds(self.picture, other.picture),
            patch: self.patch.zip(other.patch).map(|(a, b)| bounds(a, b)),
            till: mix(self.till, other.till, k) + f32::from(slip.x),
            below: false,
        }
    }

    pub fn moved(&self, by: Pos) -> Self {
        let said = self.said.iter();
        Self {
            said: said
                .map(|(word, at, size)| (word.clone(), *at + by, *size))
                .collect(),
            picture: self.picture + by,
            patch: self.patch.map(|patch| patch + by),
            till: self.till + f32::from(by.x),
            below: self.below,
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
            below: self.below,
        }
    }

    pub fn write(&self, ink: Hsla, window: &mut Window, cx: &mut App) {
        for (word, at, size) in &self.said {
            let ink = ink.opacity(if word.aside() { ASIDE } else { 1. });
            word.paint(*at, *size, ink, window, cx);
        }
    }
}
