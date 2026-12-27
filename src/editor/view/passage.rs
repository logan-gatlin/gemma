use super::*;
use crate::editor::motion::{self, Glide};
use gpui::{
    App, Element, ElementId, FrozenPaint, GlobalElementId, InspectorElementId, LayoutId,
    SharedString, Style,
};
use std::cell::RefCell;

const SPAN: u64 = 260;
const RISE: f32 = 10.;

struct Stay {
    key: SharedString,
    shown: Glide,
    kept: Rc<RefCell<FrozenPaint>>,
    fresh: bool,
}

pub(in crate::editor) struct Passage {
    stays: Vec<Stay>,
    rise: f32,
}

impl Passage {
    pub fn slips() -> Self {
        Self {
            stays: vec![],
            rise: RISE,
        }
    }

    pub fn covers() -> Self {
        Self {
            rise: 0.,
            ..Self::slips()
        }
    }

    pub fn at(&self, now: Instant) -> f32 {
        let shown = self.stays.iter().map(|stay| stay.shown.at(now));
        shown.fold(0., f32::max).min(1.)
    }

    pub fn show<K: Into<SharedString>>(
        &mut self,
        views: impl IntoIterator<Item = (K, AnyElement)>,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Editor>,
    ) -> Vec<Passing> {
        let views = views.into_iter().map(|(key, view)| (key.into(), view));
        let views: Vec<(SharedString, _)> = views.collect();
        let span = motion::span(SPAN).as_secs_f32() * 1000.;
        for (key, _) in &views {
            if self.stays.iter().all(|stay| stay.key != *key) {
                self.stays.push(Stay {
                    key: key.clone(),
                    shown: Glide::rest(0.),
                    kept: Rc::default(),
                    fresh: span > 0.,
                });
            }
        }
        let mut moving = false;
        self.stays.retain_mut(|stay| {
            let here = views.iter().any(|(key, _)| *key == stay.key);
            let goal = f32::from(here);
            let fresh = std::mem::take(&mut stay.fresh);
            if !fresh && stay.shown.end() != goal {
                stay.shown.go(goal, span, 0., now);
            }
            let moves = fresh || stay.shown.moving(now);
            moving |= moves;
            here || moves
        });
        if moving {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        let passing = |stay: &Stay, view| Passing {
            view,
            kept: stay.kept.clone(),
            shown: stay.shown.at(now).clamp(0., 1.),
            rise: self.rise,
        };
        let here = |stay: &Stay| views.iter().any(|(key, _)| *key == stay.key);
        let gone = self.stays.iter().filter(|stay| !here(stay));
        let mut all: Vec<_> = gone.map(|stay| passing(stay, None)).collect();
        for (key, view) in views {
            let stay = self.stays.iter().find(|stay| stay.key == key);
            all.extend(stay.map(|stay| passing(stay, Some(view))));
        }
        all
    }
}

pub(in crate::editor) struct Passing {
    view: Option<AnyElement>,
    kept: Rc<RefCell<FrozenPaint>>,
    shown: f32,
    rise: f32,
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
        let layout = match &mut self.view {
            Some(view) => view.request_layout(window, cx),
            None => {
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
        if let Some(view) = &mut self.view {
            view.prepaint(window, cx);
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
        let by = pos(0., self.rise * (1. - self.shown));
        match &mut self.view {
            Some(view) => {
                let paint = |window: &mut Window| view.paint(window, cx);
                let kept = window.paint_fading(self.shown, by, paint);
                self.kept.replace(kept);
            }
            None => window.paint_faded(&self.kept.borrow(), self.shown, by),
        }
    }
}
