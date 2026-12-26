use super::*;
use crate::editor::{
    view::{look::Face, palette::blend, pictures::Picture},
    ways::Stood,
};
use gpui::{AnyElement, BoxShadow, FrozenPaint};

pub(in crate::editor) struct Fold {
    at: usize,
    tile: Option<(PathBuf, Bounds<Pixels>, Face)>,
    page: Rc<FrozenPaint>,
    pub ground: Rc<FrozenPaint>,
}

#[derive(Clone, Copy)]
struct Turn {
    back: Bounds<Pixels>,
    front: Bounds<Pixels>,
    sheet: Bounds<Pixels>,
    depth: f32,
    lift: f32,
    stack: Stack,
}

fn interval(t: f32, a: f32, b: f32) -> f32 {
    let u = ((t - a) / (b - a)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}

fn shadow(bounds: Bounds<Pixels>, blur: f32, drop: f32, alpha: f32, window: &mut Window) {
    let ink = gpui::Hsla::from(rgb(INK)).opacity(alpha);
    let shade = BoxShadow::new(px(0.), px(drop), ink).blur_radius(px(blur));
    window.paint_drop_shadows(bounds, px(3.).into(), &[shade]);
}

const OPEN: f32 = 0.51;

impl Fold {
    pub fn stack(at: usize) -> Self {
        Self {
            at,
            tile: None,
            page: Rc::default(),
            ground: Rc::default(),
        }
    }

    pub fn picture(path: &Path, bounds: Bounds<Pixels>, mut face: Face) -> Self {
        if let Face::Picture(picture) = &mut face {
            picture.less.clear();
        }
        Self {
            tile: Some((path.into(), bounds, face)),
            ..Self::stack(0)
        }
    }

    pub fn index(&self) -> Option<usize> {
        self.tile.is_none().then_some(self.at)
    }

    pub(in crate::editor::view::files) fn placeholder(&self) -> Option<(PathBuf, Face)> {
        let (path, _, face) = self.tile.as_ref()?;
        face.bare().then(|| (path.clone(), face.clone()))
    }

    pub fn takes(&self, path: &Path) -> bool {
        self.tile.as_ref().is_some_and(|(own, ..)| own == path)
    }

    pub fn needs_page(&self, t: f32, ready: bool) -> bool {
        !self.page.ready() && (t >= OPEN || ready && t >= 0.22)
    }

    fn turn(&self, plan: &Plan, mut stack: Stack, t: f32) -> Turn {
        let view = plan.view;
        let lift = interval(t, 0., 0.48);
        let (back, scale) = if let Some((_, picture, _)) = &self.tile {
            let to = (view.width / picture.size.width).max(view.height / picture.size.height);
            let close = interval(t, 0.09, 0.48);
            let scale = 1. + (to - 1.) * close;
            let by = picture.size.height.min(view.height * 0.4) * (0.2 * interval(t, 0., 0.28));
            let origin = (picture.origin - point(px(0.), by)) * (1. - close);
            (
                Bounds::new(origin, picture.size.map(|v| v * scale)),
                scale / to,
            )
        } else {
            let y = stack.edges[self.at] * (1. - lift);
            let overlap = f32::from(view.height) + plan.tall - stack.edges[self.at + 1];
            for edge in &mut stack.edges {
                *edge += overlap.max(0.) * lift;
            }
            stack.edges[self.at] = y;
            (Bounds::new(pos(0., y), view), 1.)
        };
        let sheet = Bounds::new(back.origin, view.map(|v| v * scale));
        let reach = sheet.size.height / back.size.height;
        let lens = 2.8_f32;
        let eye = 1.35 * reach / lens;
        let limit = ((1. - reach) / eye.hypot(1.)).acos() - eye.atan();
        let angle = interval(t, OPEN, 1.) * limit;
        let depth = angle.sin() / lens;
        let width = back.size.width / (1. - depth);
        let y = back.top()
            + back.size.height * ((1. - angle.cos() + 0.35 * reach * depth) / (1. - depth));
        let left = back.center().x - width * 0.5;
        let front = Bounds::new(point(left, y), size(width, (back.bottom() - y).max(px(0.))));
        Turn {
            back,
            front,
            sheet,
            depth,
            lift,
            stack,
        }
    }

    pub fn show(
        self: &Rc<Self>,
        folders: Rc<Folders>,
        stack: Stack,
        t: f32,
        paper: Option<AnyElement>,
        layers: &mut Vec<AnyElement>,
    ) {
        let view = folders.plan.view;
        let turn = self.turn(&folders.plan, stack, t);
        let fold = self.clone();
        let under = folders.clone();
        let paint =
            move |_, (), window: &mut Window, cx: &mut App| fold.back(&under, turn, window, cx);
        layers.push(
            canvas(|_, _, _| (), paint)
                .absolute()
                .inset_0()
                .into_any_element(),
        );
        if t >= OPEN || paper.is_some() {
            let clip = turn.sheet;
            let scale = clip.size.width / view.width;
            let page = Stood {
                child: paper.unwrap_or_else(|| div().absolute().inset_0().into_any_element()),
                frozen: Some(self.page.clone()),
                scale,
                by: clip.origin,
                clip: Some(if t >= OPEN { clip } else { Bounds::default() }),
                heard: false,
            };
            layers.push(page.into_any_element());
        }
        let fold = self.clone();
        let paint = move |_, (), window: &mut Window, cx: &mut App| {
            fold.front(turn, window, cx);
            if fold.tile.is_none() && t < OPEN {
                folders.paint(fold.at + 1..3, &turn.stack, window, cx);
            }
        };
        layers.push(
            canvas(|_, _, _| (), paint)
                .absolute()
                .inset_0()
                .into_any_element(),
        );
    }

    fn back(&self, folders: &Folders, turn: Turn, window: &mut Window, cx: &mut App) {
        let Turn {
            back, lift, stack, ..
        } = turn;
        if self.tile.is_none() {
            folders.paint(0..self.at, &stack, window, cx);
        }
        if lift > 0. {
            shadow(back, 6. + 44. * lift, 2. + 12. * lift, 0.32, window);
        }
        if let Some((_, picture, _)) = &self.tile {
            let scale = back.size.width / picture.size.width;
            window.paint_quad(gallery::ear(back, scale));
            window.paint_quad(fill(back, rgb(GROUND)).corner_radii(px(3. * scale)));
        } else {
            folders.paint(self.at..self.at + 1, &stack, window, cx);
        }
    }

    fn front(&self, turn: Turn, window: &mut Window, cx: &mut App) {
        let Turn {
            back, front, depth, ..
        } = turn;
        if front.top() >= window.viewport_size().height
            || front.size.height <= px(0.)
            || depth == 0. && self.tile.is_none()
        {
            return;
        }
        if depth > 0. {
            window.with_content_mask(Some(ContentMask { bounds: back }), |window| {
                shadow(front, 3. + depth * 44., -depth * 8., 0.28, window);
            });
        }
        let shade = depth * depth * 1.6;
        if let Some((_, _, face)) = &self.tile {
            match face {
                Face::Picture(image) if depth > 0. => turn.print(image, window),
                _ => face.paint(front, window, cx),
            }
            if depth == 0. {
                return;
            }
        }
        let tone = |amount| match self.tile {
            None => gpui::Hsla::from(rgb(blend(FACES[self.at], INK, amount))),
            Some(_) => gpui::Hsla::from(rgb(INK)).opacity(amount),
        };
        let color = gpui::linear_gradient(
            180.,
            gpui::linear_color_stop(tone(shade * 0.69), 0.),
            gpui::linear_color_stop(tone(shade * 1.36), 1.),
        );
        let mut edge = PathBuilder::fill();
        edge.move_to(front.origin);
        edge.line_to(front.top_right());
        edge.line_to(back.bottom_right());
        edge.line_to(back.bottom_left());
        edge.close();
        if let Ok(path) = edge.build() {
            window.paint_path(path, color);
            let rim = Bounds::new(front.origin, size(front.size.width, px(1.5)));
            window.paint_quad(fill(rim, gpui::Hsla::from(rgb(MILK)).opacity(depth)));
        }
    }
}

impl Turn {
    fn print(&self, image: &Picture, window: &mut Window) {
        let [w, h] = [self.front.size.width, self.front.size.height].map(f32::from);
        let [iw, ih] = [image.extent.0, image.extent.1].map(|v| v as f32);
        let ratio =
            (f32::from(self.back.size.width) / iw).max(f32::from(self.back.size.height) / ih);
        let (cw, ch) = (
            iw * ratio / f32::from(self.back.size.width),
            ih * ratio / f32::from(self.back.size.height),
        );
        let step = 2. / window.scale_factor();
        let visible = f32::from(window.viewport_size().height - self.front.top());
        let count = (h.min(visible) / step).ceil() as usize;
        let image = image.near(w * window.scale_factor());
        let d = self.depth;
        for i in 0..count {
            let a = i as f32 * step;
            let b = (a + step).min(h);
            let y = 0.5 * (a + b);
            let v = y / h;
            let scale = 1. - d * v;
            let u = v * (1. - d) / scale;
            let high = h * scale * scale / (1. - d);
            let wide = w * scale;
            let x = self.back.center().x;
            let top = self.front.top() + px(a);
            let bounds = Bounds::new(point(x - px(wide * 0.5), top), size(px(wide), px(b - a)));
            let center = point(x, self.front.top() + px(y + (0.5 - u) * high));
            let tile = Bounds::centered_at(center, size(px(wide * cw), px(high * ch)));
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                let _ = window.paint_image(tile, tile, Default::default(), image.clone(), 0, false);
            });
        }
    }
}
