use super::*;
use crate::editor::{
    view::{
        bar::Flap,
        ear::{self, EDGE, Ear},
        files::{
            front::{Board, Print, panel},
            gallery::{CORNER, Folder},
        },
        palette::blend,
    },
    ways::Stood,
};
use gpui::{AnyElement, BoxShadow, FrozenPaint};
use std::cell::{Cell, RefCell};

pub(in crate::editor) struct Fold {
    at: usize,
    tile: Option<Folder>,
    newer: RefCell<Option<Print>>,
    dock: Option<Flap>,
    page: Rc<FrozenPaint>,
    woken: Cell<bool>,
    pub ground: Rc<FrozenPaint>,
}

#[derive(Clone, Copy)]
struct Turn {
    back: Bounds<Pixels>,
    front: Bounds<Pixels>,
    sheet: Bounds<Pixels>,
    ear: Option<Ear>,
    close: f32,
    depth: f32,
    lift: f32,
    stack: Stack,
}

fn interval(t: f32, a: f32, b: f32) -> f32 {
    motion::ease((t - a) / (b - a))
}

pub(in crate::editor::view::files) fn shadow(
    bounds: Bounds<Pixels>,
    blur: f32,
    drop: f32,
    alpha: f32,
    window: &mut Window,
) {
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
            newer: RefCell::default(),
            dock: None,
            page: Rc::default(),
            woken: Cell::default(),
            ground: Rc::default(),
        }
    }

    pub fn folder(folder: Folder) -> Self {
        Self {
            tile: Some(folder),
            ..Self::stack(0)
        }
    }

    pub(in crate::editor::view::files) fn renew(&self, print: Print) {
        self.newer.replace(Some(print));
    }

    pub(in crate::editor::view::files) fn taken(&self) -> Option<&Path> {
        self.tile.as_ref().map(|own| own.path.as_path())
    }

    pub fn docked(self, dock: Option<Flap>) -> Self {
        Self { dock, ..self }
    }

    pub fn bar(&self, t: f32) -> f32 {
        interval(t, 0.2, 0.46)
    }

    fn head(&self) -> f32 {
        if self.dock.is_some() { BAR } else { 0. }
    }

    pub fn index(&self) -> Option<usize> {
        self.tile.is_none().then_some(self.at)
    }

    pub fn takes(&self, path: &Path) -> bool {
        self.tile.as_ref().is_some_and(|own| own.path == path)
    }

    pub fn needs_page(&self, t: f32, ready: bool) -> bool {
        self.woken.get() || !self.page.ready() && (t >= OPEN || ready && t >= 0.22)
    }

    pub fn wake(&self) {
        self.woken.set(true);
    }

    pub fn falls(&self, t: f32) -> bool {
        t >= OPEN
    }

    pub fn has_page(&self) -> bool {
        self.page.ready()
    }

    pub fn covers(&self, plan: &Plan, stack: Stack, t: f32, at: Pos) -> bool {
        let turn = self.turn(plan, stack, t);
        let own = if t >= OPEN { turn.sheet } else { turn.back };
        own.contains(&at)
    }

    fn turn(&self, plan: &Plan, mut stack: Stack, t: f32) -> Turn {
        let head = self.head();
        let area = plan.view - size(px(0.), px(head));
        let lift = interval(t, 0., 0.48);
        let (back, close, scale) = if let Some(Folder {
            bounds: picture, ..
        }) = &self.tile
        {
            let to = (area.width / picture.size.width).max(area.height / picture.size.height);
            let close = interval(t, 0.09, 0.48);
            let scale = 1. + (to - 1.) * close;
            let by = picture.size.height.min(area.height * 0.4) * (0.2 * interval(t, 0., 0.28));
            let origin =
                (picture.origin - point(px(0.), by)) * (1. - close) + pos(0., head * close);
            (
                Bounds::new(origin, picture.size.map(|v| v * scale)),
                close,
                scale / to,
            )
        } else {
            let goal = if head > 0. { EDGE } else { 0. };
            let y = stack.edges[self.at] + (goal - stack.edges[self.at]) * lift;
            let overlap = f32::from(plan.view.height) + plan.tall - stack.edges[self.at + 1];
            for edge in &mut stack.edges {
                *edge += overlap.max(0.) * lift;
            }
            stack.edges[self.at] = y;
            (Bounds::new(pos(0., y + head - goal), area), lift, 1.)
        };
        let ear = self.dock.as_ref().map(|dock| {
            let own = match &self.tile {
                Some(Folder { bounds, .. }) => gallery::ear(*bounds).moved(-bounds.origin),
                None => plan.ear(self.at).moved(pos(0., EDGE - BAR)),
            };
            let docked = dock.ear.moved(pos(0., -BAR));
            own.between(docked, close).moved(back.origin)
        });
        let sheet = Bounds::new(back.origin, area.map(|v| v * scale));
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
            ear,
            close,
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
        lines: Option<AnyElement>,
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
            let head = pos(0., self.head() * scale);
            let page = Stood {
                child: paper.unwrap_or_else(|| div().absolute().inset_0().into_any_element()),
                frozen: (!self.woken.get()).then(|| self.page.clone()),
                scale,
                by: clip.origin - head,
                clip: Some(if t >= OPEN { clip } else { Bounds::default() }),
                heard: false,
            };
            layers.push(page.into_any_element());
        }
        layers.extend(lines.filter(|_| t >= OPEN));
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
            back,
            lift,
            stack,
            ear,
            close,
            ..
        } = turn;
        if self.tile.is_none() {
            folders.paint(0..self.at, &stack, window, cx);
        }
        if lift > 0. {
            shadow(back, 6. + 44. * lift, 2. + 12. * lift, 0.32, window);
        }
        let Some((ear, dock)) = ear.zip(self.dock.as_ref()) else {
            return folders.paint(self.at..self.at + 1, &stack, window, cx);
        };
        let Tint { face, rim } = dock.tint;
        let (colors, corner) = match self.tile {
            Some(_) => ([face, rim], CORNER * (1. - close)),
            None => (
                [self.face(close), blend(SLEEVES[self.at].rim, rim, close)],
                0.,
            ),
        };
        if self.tile.is_none() {
            window.with_element_opacity(Some(1. - close), |window| {
                let tab = [ear.from, ear.till];
                folders.shadow.paint(tab, ear.edge, window);
            });
        }
        ear.paint(back, corner, colors, window);
        if self.tile.is_none() {
            let own = folders.plan.tabs[self.at];
            let by = pos(ear.from - own.from, ear.edge);
            window.with_element_opacity(Some(1. - interval(lift, 0., 0.5)), |window| {
                for (word, place, size) in folders.words.get(self.at).into_iter().flatten() {
                    word.paint(by + *place, *size, rgb(INK).into(), window, cx);
                }
            });
        }
        let clear = interval(close, 0.75, 1.);
        if clear > 0. {
            dock.write_at(ear, clear, window, cx);
        }
    }

    fn face(&self, close: f32) -> u32 {
        let own = SLEEVES[self.at].face;
        self.dock
            .as_ref()
            .map_or(own, |dock| blend(own, dock.tint.face, close))
    }

    fn front(&self, turn: Turn, window: &mut Window, cx: &mut App) {
        let Turn {
            back,
            front,
            sheet,
            depth,
            close,
            ..
        } = turn;
        if front.top() >= window.viewport_size().height
            || front.size.height <= px(0.)
            || depth == 0. && self.tile.is_none()
        {
            return;
        }
        if depth > 0. {
            if self.dock.is_some() {
                let side = [sheet.left(), sheet.right()].map(f32::from);
                ear::lip(side, sheet.top().into(), window);
            }
            window.with_content_mask(Some(ContentMask { bounds: back }), |window| {
                shadow(front, 3. + depth * 44., -depth * 8., 0.28, window);
            });
        }
        let plain = match (&self.tile, &self.dock) {
            (Some(folder), _) => folder.tint,
            (None, Some(dock)) => dock.tint,
            _ => SLEEVES[self.at],
        };
        let board = |folder: &Folder| Board {
            bounds: front,
            depth,
            size: folder.front.size,
        };
        if let Some(folder) = self.tile.as_ref().filter(|_| depth == 0.) {
            panel(front, CORNER * (1. - close), plain, window);
            let newer = self.newer.borrow();
            let print = newer.as_ref().unwrap_or(&folder.print);
            return folder
                .front
                .paint(&board(folder), print, plain, true, window, cx);
        }
        let shade = depth * depth * 1.6;
        let tone = |amount| gpui::Hsla::from(rgb(INK)).opacity(amount);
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
            window.paint_path(path.clone(), rgb(plain.face));
            if let Some(folder) = &self.tile {
                let newer = self.newer.borrow();
                let print = newer.as_ref().unwrap_or(&folder.print);
                folder
                    .front
                    .paint(&board(folder), print, plain, true, window, cx);
            }
            window.paint_path(path, color);
            let rim = Bounds::new(front.origin, size(front.size.width, px(1.5)));
            window.paint_quad(fill(rim, gpui::Hsla::from(rgb(MILK)).opacity(depth)));
        }
    }
}
