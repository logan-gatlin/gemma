use super::{
    instruments::AMBER,
    palette::{self, CREASE, INK, ORANGE, SHADE},
    *,
};
use crate::editor::sources::home_of;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Badge {
    glyph: &'static str,
    pub color: u32,
    sign: u32,
}

const FAILURE: Badge = Badge {
    glyph: "!",
    color: instruments::RED,
    sign: palette::RED,
};
const VALIDATION: Badge = Badge {
    glyph: "?",
    color: AMBER,
    sign: ORANGE,
};
const WORST_FIRST: [Badge; 2] = [FAILURE, VALIDATION];
const ONLY_THE_FACE: &str = "Only the face is affected. The node still runs.";
const WIDTH: f32 = 380.;

#[derive(Clone, Copy)]
pub(super) struct Issue<'a> {
    pub(super) trace: &'a str,
    note: Option<&'static str>,
    port: Option<&'a str>,
    pub badge: Badge,
}

impl Issue<'_> {
    pub fn rank(&self) -> usize {
        let place = WORST_FIRST.iter().position(|badge| *badge == self.badge);
        place.unwrap_or(WORST_FIRST.len())
    }
}

pub(super) fn badges(issues: &[Issue<'_>], scale: f32) -> Div {
    let unit = |n| px(n * scale);
    let shown = WORST_FIRST
        .into_iter()
        .filter(|badge| issues.iter().any(|issue| issue.badge == *badge));
    row()
        .flex_none()
        .gap(unit(3.))
        .cursor_pointer()
        .children(shown.map(|badge| {
            row()
                .size(unit(21.))
                .justify_center()
                .rounded(unit(instruments::CONTROL_RADIUS))
                .bg(rgb(INK))
                .hover(|s| s.bg(rgb(SHADE)))
                .font_family(fonts::TITLE)
                .font_weight(FontWeight::BOLD)
                .text_size(unit(16.))
                .text_color(rgb(badge.color))
                .child(badge.glyph)
        }))
}

impl Editor {
    pub(super) fn trouble(&self, id: &str, issues: &[Issue<'_>]) -> Option<gpui::Hsla> {
        let blamed = (self.blames(id) || self.asks(id)).then_some(AMBER);
        let ink = blamed.or_else(|| issues.first().map(|issue| issue.badge.color));
        ink.map(|ink| rgb(ink).into())
    }

    pub(super) fn move_issue(&self, node: &gemma::Node) -> Option<String> {
        let definition = self.worker.library.get(&node.kind)?;
        if let Some(rejected) = &definition.rejected {
            return Some(crate::editor::problem(&rejected.trace));
        }
        self.diagnose(&node.id, definition, true)
            .first()
            .map(|issue| crate::editor::problem(issue.trace))
    }

    pub(super) fn issues<'a>(
        &'a self,
        id: &str,
        definition: &'a catalog::NodeKind,
    ) -> Vec<Issue<'a>> {
        self.diagnose(id, definition, false)
    }

    fn diagnose<'a>(
        &'a self,
        id: &str,
        definition: &'a catalog::NodeKind,
        moving: bool,
    ) -> Vec<Issue<'a>> {
        let failure = |trace: &'a str, note| Issue {
            trace,
            note,
            port: None,
            badge: FAILURE,
        };
        let misfits = self.worker.snapshot.misfits.get(id);
        let misfits = misfits.into_iter().flatten();
        let misfits: BTreeMap<_, _> = misfits.map(|(port, trace)| (trace, &**port)).collect();
        let misfits = misfits.into_iter().map(|(trace, port)| Issue {
            port: Some(port),
            ..failure(trace, None)
        });
        let ran = self.worker.previews.errors.get(id);
        let refused = self.left_out(id).filter(|_| ran.is_none());
        let refused = refused.map(|load| Issue {
            badge: VALIDATION,
            ..failure(&load.label, Some("It was not loaded."))
        });
        let ran = ran.map(|trace| failure(trace, None));
        let mut list: Vec<_> = misfits.chain(ran).chain(refused).collect();
        if definition.stem == "@gemma/graphics#video-input"
            && (moving || self.worker.snapshot.routes.home(id).is_some())
            && let Some(node) = self.worker.snapshot.node(id)
            && node
                .config
                .get("device")
                .and_then(|v| v.as_str())
                .is_none_or(str::is_empty)
        {
            let index = if moving { 0 } else { list.len() };
            list.insert(
                index,
                Issue {
                    badge: VALIDATION,
                    ..failure("Choose a camera or screen.", None)
                },
            );
        }
        if self.layouts.get(id).is_some_and(|layout| layout.empty) {
            list.push(failure(
                "The card needs a width and a height.",
                Some(ONLY_THE_FACE),
            ));
        }
        if let Some(display) = self.worker.previews.displays.get(id) {
            let drawn = display.error.as_ref();
            list.extend(display.media_error.iter().map(|trace| failure(trace, None)));
            list.extend(drawn.map(|trace| failure(trace, Some(ONLY_THE_FACE))));
        }
        list.extend(definition.rejected.as_ref().map(|rejected| Issue {
            trace: &rejected.trace,
            note: Some(if rejected.placeholder {
                "The node does nothing until its code works."
            } else {
                "The last working version keeps running."
            }),
            port: None,
            badge: VALIDATION,
        }));
        list
    }

    pub(in crate::editor) fn traces(
        &self,
        id: &str,
        definition: &catalog::NodeKind,
    ) -> Vec<String> {
        let issues = self.issues(id, definition).into_iter();
        issues.map(|issue| issue.trace.to_owned()).collect()
    }

    pub(super) fn issue_button(
        &self,
        id: &str,
        issues: &[Issue<'_>],
        cx: &mut Context<Self>,
    ) -> Div {
        let target = id.to_owned();
        badges(issues, self.camera.scale()).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.inspector = (this.inspector.as_ref() != Some(&target)).then(|| target.clone());
                cx.notify();
            }),
        )
    }

    fn step_button(&self, id: &str, port: &str, cx: &mut Context<Self>) -> Option<Div> {
        let mut wires = self.worker.snapshot.graph.connections.iter();
        let wire = wires.find(|wire| wire.to.node == id && wire.to.port == port)?;
        let (from, to) = (WireSource::Output(wire.from.clone()), wire.to.clone());
        let (kind, words) = self.step_between(&from, &to)?;
        let put = move |this: &mut Self, window: &mut Window, _: &mut Context<Self>| {
            this.inspector = None;
            this.put_between(
                kind.clone(),
                None,
                from.clone(),
                to.clone(),
                window.viewport_size(),
            );
        };
        Some(row().child(quiet_button(words, cx, put).mx(px(-14.))))
    }

    fn place_link(trace: &str, place: trace::Place, cx: &mut Context<Self>) -> Div {
        let name = row().child(bold(place.to_string(), palette::WORD));
        let trace = trace.to_owned();
        let open = cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.open_trace(place.file.clone(), trace.clone(), window, cx);
        });
        let link = name
            .px(px(SPACE))
            .mx(px(-8.))
            .h(px(24.))
            .rounded(px(CONTROL_RADIUS))
            .underline()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(CREASE)))
            .on_mouse_down(MouseButton::Left, open);
        row().child(link)
    }

    pub(super) fn issue_slip(
        &self,
        view: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<(String, AnyElement)> {
        let id = self.inspector.as_ref()?;
        let definition = self.node_definition(id)?;
        let issues = self.issues(id, definition);
        if issues.is_empty() || self.picker.is_some() || self.authoring.editing() {
            return None;
        }
        let bounds = self.card_bounds(id);
        if !Bounds::new(Pos::default(), view).intersects(&bounds) {
            return None;
        }
        let width = px(WIDTH).min(view.width - px(24.));
        let title = self.node_title(id)?;
        let home = home_of(&self.worker.snapshot.project, &definition.stem);
        let traces = issues.iter().map(|issue| issue.trace);
        let copy: Vec<_> = std::iter::once(&*title).chain(traces).collect();
        let copy = copy.join("\n\n");
        let header = row()
            .pt(px(FORM_GAP))
            .pl(px(18.))
            .pr(px(PAD))
            .gap(px(TIGHT))
            .flex_none()
            .child(headline(title).flex_1().min_w_0().truncate())
            .child(quiet_button("Copy", cx, move |_: &mut Self, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy.clone()))
            }))
            .child(cross(INK, cx, |this: &mut Self, _, _| {
                this.inspector = None
            }));
        let loads = self.refused_loads(id, cx);
        let body = column()
            .id(gpui::SharedString::from(format!("trace-{id}")))
            .max_h(px(355.).min(view.height - px(70.)))
            .overflow_y_scroll()
            .children(issues.into_iter().enumerate().map(|(at, issue)| {
                let place = trace::place(issue.trace, &home);
                let mut lines = trace::message(issue.trace)
                    .splitn(2, '\n')
                    .map(str::to_owned);
                let words = column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(SMALL_GAP))
                    .children(lines.next())
                    .children(lines.next().map(|code| said(code).font_family(fonts::CODE)))
                    .children(place.map(|place| Self::place_link(issue.trace, place, cx)))
                    .children(issue.note.map(said))
                    .children(issue.port.and_then(|port| self.step_button(id, port, cx)));
                row()
                    .items_start()
                    .flex_none()
                    .pt(px(if at == 0 { 4. } else { 14. }))
                    .pb(px(INSET))
                    .px(px(18.))
                    .gap(px(FORM_GAP))
                    .when(at > 0, |s| s.border_t_1().border_color(rgb(CREASE)))
                    .child(dot(issue.badge.sign).mt(px(5.)))
                    .child(words)
            }))
            .children(loads.into_iter().map(|load| load.pl(px(35.)).pb(px(INSET))));
        let slip = by_card(bounds, view, width).child(slip().w(width).child(header).child(body));
        Some((id.clone(), slip.into_any_element()))
    }
}
