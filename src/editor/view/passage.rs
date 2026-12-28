use super::*;
use crate::editor::motion::Glide;
use gpui::{
    App, Element, ElementId, FrozenPaint, GlobalElementId, InspectorElementId, LayoutId, PaintMark,
    SharedString, Style,
};

const SPAN: Duration = Duration::from_millis(260);
const RISE: f32 = 10.;

pub(in crate::editor) trait Redraws: Sized + 'static {
    fn draw_again(&mut self, cx: &mut Context<Self>);
}

impl Redraws for Editor {
    fn draw_again(&mut self, cx: &mut Context<Self>) {
        self.redraw(cx);
    }
}

impl Redraws for Tabs {
    fn draw_again(&mut self, cx: &mut Context<Self>) {
        cx.notify();
    }
}

type Last = Rc<Cell<Option<PaintMark>>>;

struct Stay {
    key: SharedString,
    shown: Glide,
    last: Last,
    kept: Option<Rc<FrozenPaint>>,
    fresh: bool,
}

impl Stay {
    fn freeze(&mut self, window: &Window) {
        if let Some(last) = self.last.take() {
            self.kept = Some(Rc::new(window.freeze(&last)));
        }
    }
}

enum Kind {
    Slip,
    Cover,
    Peek,
}

pub(in crate::editor) struct Passage {
    stays: Vec<Stay>,
    kind: Kind,
}

impl Passage {
    pub fn slips() -> Self {
        Self {
            stays: vec![],
            kind: Kind::Slip,
        }
    }

    pub fn covers() -> Self {
        Self {
            stays: vec![],
            kind: Kind::Cover,
        }
    }

    pub(super) fn peek() -> Self {
        Self {
            stays: vec![],
            kind: Kind::Peek,
        }
    }

    pub fn at(&self, now: Instant) -> f32 {
        let shown = self.stays.iter().map(|stay| stay.shown.at(now));
        shown.fold(0., f32::max).min(1.)
    }

    pub(super) fn take_last(&mut self, window: &Window) -> Option<Rc<FrozenPaint>> {
        let stay = self.stays.last_mut()?;
        stay.freeze(window);
        stay.kept.take()
    }

    pub fn show<K: Into<SharedString>, V: Redraws>(
        &mut self,
        views: impl IntoIterator<Item = (K, AnyElement)>,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Vec<Passing> {
        let views = views.into_iter().map(|(key, view)| (key.into(), view));
        let views: Vec<(SharedString, _)> = views.collect();
        for (key, _) in &views {
            if self.stays.iter().all(|stay| stay.key != *key) {
                self.stays.push(Stay {
                    key: key.clone(),
                    shown: Glide::rest(0.),
                    last: Last::default(),
                    kept: None,
                    fresh: !matches!(self.kind, Kind::Peek),
                });
            }
        }
        let mut moving = false;
        self.stays.retain_mut(|stay| {
            let here = views.iter().any(|(key, _)| *key == stay.key);
            let fresh = std::mem::take(&mut stay.fresh);
            let span = match self.kind {
                Kind::Peek => Duration::from_millis(if here { 130 } else { 90 }),
                Kind::Slip | Kind::Cover => SPAN,
            };
            let preparing = stay.shown.reveal(here, span, now, fresh);
            if here {
                stay.kept = None;
            } else {
                stay.freeze(window);
            }
            let moves = preparing || stay.shown.moving(now);
            moving |= moves;
            here || moves
        });
        if moving {
            cx.on_next_frame(window, |this, _, cx| this.draw_again(cx));
        }
        let passing = |stay: &Stay, seen| Passing {
            seen,
            shown: stay.shown.at(now).clamp(0., 1.),
            rise: if matches!(self.kind, Kind::Slip) {
                RISE
            } else {
                0.
            },
            heard: true,
        };
        let here = |stay: &Stay| views.iter().any(|(key, _)| *key == stay.key);
        let gone = self.stays.iter().filter(|stay| !here(stay));
        let mut all: Vec<_> = gone
            .filter_map(|stay| Some(passing(stay, Seen::Kept(stay.kept.clone()?))))
            .collect();
        for (key, view) in views {
            let stay = self.stays.iter().find(|stay| stay.key == key);
            all.extend(stay.map(|stay| passing(stay, Seen::Live(view, stay.last.clone()))));
        }
        all
    }
}

enum Seen {
    Live(AnyElement, Last),
    Kept(Rc<FrozenPaint>),
}

pub(in crate::editor) struct Passing {
    seen: Seen,
    shown: f32,
    rise: f32,
    heard: bool,
}

impl Passing {
    fn by(&self) -> Pos {
        pos(0., self.rise * (1. - self.shown))
    }

    pub fn heard(self, heard: bool) -> Self {
        Self { heard, ..self }
    }
}

pub(in crate::editor) fn fading(view: impl IntoElement, shown: f32) -> Passing {
    Passing {
        seen: Seen::Live(view.into_any_element(), Last::default()),
        shown,
        rise: 0.,
        heard: true,
    }
}

impl Element for Passing {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let layout = match &mut self.seen {
            Seen::Live(view, _) => view.request_layout(window, cx),
            Seen::Kept(_) => {
                let nowhere = Style {
                    position: gpui::Position::Absolute,
                    ..Style::default()
                };
                window.request_layout(nowhere, None, cx)
            }
        };
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let by = self.by();
        if let Seen::Live(view, _) = &mut self.seen {
            window.with_fading(self.shown, by, self.heard, |window| {
                view.prepaint(window, cx);
            });
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let by = self.by();
        window.with_fading(self.shown, by, self.heard, |window| match &mut self.seen {
            Seen::Live(view, last) => {
                let mark = window.paint_marked(|window| view.paint(window, cx));
                last.set(Some(mark));
            }
            Seen::Kept(kept) => window.paint_frozen(kept, |_| ()),
        });
    }
}
