use super::*;
use crate::editor::sources::home_of;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Badge {
    glyph: &'static str,
    pub color: u32,
}

const FAILURE: Badge = Badge {
    glyph: "!",
    color: 0xff6565,
};
const VALIDATION: Badge = Badge {
    glyph: "?",
    color: 0xffda54,
};
const WORST_FIRST: [Badge; 2] = [FAILURE, VALIDATION];
const ONLY_THE_CARD: &str = "Only the card is affected. The node still runs.";
const WIDTH: f32 = 380.;

#[derive(Clone, Copy)]
pub(super) struct Issue<'a> {
    trace: &'a str,
    note: Option<&'static str>,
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
                .bg(rgb(BG))
                .hover(|s| s.bg(rgb(0x303946)))
                .font_family(fonts::TITLE)
                .font_weight(FontWeight::BOLD)
                .text_size(unit(16.))
                .text_color(rgb(badge.color))
                .child(badge.glyph)
        }))
}

impl Editor {
    pub(super) fn trouble(&self, id: &str, issues: &[Issue<'_>]) -> Option<gpui::Hsla> {
        let blamed = self.blames(id).then_some(FAILURE);
        let badge = blamed.or_else(|| issues.first().map(|issue| issue.badge));
        badge.map(|badge| rgb(badge.color).into())
    }

    pub(super) fn issues<'a>(
        &'a self,
        id: &str,
        definition: &'a catalog::NodeKind,
    ) -> Vec<Issue<'a>> {
        let failure = |trace: &'a String, note| Issue {
            trace,
            note,
            badge: FAILURE,
        };
        let ran = self.worker.previews.errors.get(id);
        let mut list: Vec<_> = ran.map(|trace| failure(trace, None)).into_iter().collect();
        if let Some(display) = self.worker.previews.displays.get(id) {
            let drawn = display.error.as_ref();
            list.extend(display.media_error.iter().map(|trace| failure(trace, None)));
            list.extend(drawn.map(|trace| failure(trace, Some(ONLY_THE_CARD))));
        }
        list.extend(definition.rejected.as_ref().map(|rejected| Issue {
            trace: &rejected.trace,
            note: Some(if rejected.placeholder {
                "The node does nothing until its code works."
            } else {
                "The last working version keeps running."
            }),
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

    fn place_link(trace: &str, place: trace::Place, cx: &mut Context<Self>) -> Div {
        let name = label(place.to_string()).text_size(px(12.));
        if !place.file.is_file() {
            return name.text_color(rgb(MUTED));
        }
        let trace = trace.to_owned();
        let open = cx.listener(move |this, _, window, cx| {
            cx.stop_propagation();
            this.open_trace(place.file.clone(), trace.clone(), window, cx);
        });
        name.text_color(rgb(BLUE))
            .cursor_pointer()
            .hover(|s| s.text_color(rgb(TEXT)))
            .on_mouse_down(MouseButton::Left, open)
    }

    pub(super) fn issue_panel(
        &self,
        view: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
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
        let x = if bounds.right() + width + px(24.) < view.width {
            bounds.right() + px(12.)
        } else {
            bounds.left() - width - px(12.)
        };
        let title = definition.metadata.name.clone();
        let home = home_of(&self.worker.snapshot.project, &definition.stem);
        let traces = issues.iter().map(|issue| issue.trace);
        let copy: Vec<_> = std::iter::once(&*title).chain(traces).collect();
        let copy = copy.join("\n\n");
        let header = row()
            .h(px(42.))
            .px(px(14.))
            .gap(px(14.))
            .flex_none()
            .child(label(title).flex_1().min_w_0().truncate())
            .child(
                label("Copy")
                    .text_size(px(12.))
                    .text_color(rgb(BLUE))
                    .cursor_pointer()
                    .hover(|s| s.text_color(rgb(TEXT)))
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(copy.clone()))
                    }),
            )
            .child(
                row()
                    .size(px(22.))
                    .justify_center()
                    .cursor_pointer()
                    .rounded(px(4.))
                    .hover(|s| s.bg(rgb(0x353d49)))
                    .child(symbol("close.svg", px(11.), TEXT))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.inspector = None;
                            cx.notify();
                        }),
                    ),
            );
        let body = column()
            .id(gpui::SharedString::from(format!("trace-{id}")))
            .max_h(px(355.).min(view.height - px(70.)))
            .overflow_y_scroll()
            .children(issues.into_iter().map(|issue| {
                let place = trace::place(issue.trace, &home);
                let mut lines = trace::message(issue.trace)
                    .splitn(2, '\n')
                    .map(str::to_owned);
                let words = column()
                    .flex_1()
                    .min_w_0()
                    .gap(px(6.))
                    .children(lines.next())
                    .children(
                        lines
                            .next()
                            .map(|code| muted(code).font_family(fonts::CODE)),
                    )
                    .children(place.map(|place| Self::place_link(issue.trace, place, cx)))
                    .children(issue.note.map(muted));
                let mark = label(issue.badge.glyph).font_weight(FontWeight::BOLD);
                row()
                    .items_start()
                    .flex_none()
                    .p(px(14.))
                    .gap(px(10.))
                    .border_t_1()
                    .border_color(rgb(0x38404d))
                    .text_size(px(13.))
                    .child(mark.text_color(rgb(issue.badge.color)))
                    .child(words)
            }));
        Some(
            gpui::anchored()
                .position(point(x, bounds.top()))
                .snap_to_window_with_margin(px(10.))
                .child(
                    column()
                        .w(width)
                        .bg(rgb(PANEL))
                        .border_1()
                        .border_color(rgb(0x485262))
                        .rounded(px(9.))
                        .shadow_lg()
                        .occlude()
                        .child(header)
                        .child(body),
                ),
        )
    }
}
