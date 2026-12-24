use super::*;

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

#[derive(Clone, Copy)]
pub(super) struct Issue<'a> {
    phase: &'static str,
    note: &'static str,
    trace: &'a str,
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
                .when(cfg!(target_os = "linux"), |s| s.font_family("Noto Sans"))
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
        let mut list = Vec::new();
        if let Some(trace) = self.worker.previews.errors.get(id) {
            list.push(Issue {
                phase: "Runtime",
                note: "All outputs are null.",
                trace,
                badge: FAILURE,
            });
        }
        let display = self.worker.previews.displays.get(id);
        if let Some(trace) = display.and_then(|d| d.media_error.as_deref()) {
            list.push(Issue {
                phase: "Picture",
                note: "A picture or mesh could not be drawn. The controls still work.",
                trace,
                badge: FAILURE,
            });
        }
        if let Some(trace) = display.and_then(|d| d.error.as_deref()) {
            list.push(Issue {
                phase: "Display",
                note: "The node preview could not be drawn.",
                trace,
                badge: FAILURE,
            });
        }
        if let Some(rejected) = &definition.rejected {
            list.push(Issue {
                phase: "Validation",
                note: if rejected.placeholder {
                    "No working version yet. Outputs are null."
                } else {
                    "Running the last working version."
                },
                trace: &rejected.trace,
                badge: VALIDATION,
            });
        }
        list
    }

    pub(in crate::editor) fn traces(
        &self,
        id: &str,
        definition: &catalog::NodeKind,
    ) -> Vec<(&'static str, String)> {
        let issues = self.issues(id, definition).into_iter();
        issues
            .map(|issue| (issue.phase, issue.trace.to_owned()))
            .collect()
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
        let width = px(510.).min(view.width - px(24.));
        let x = if bounds.right() + width + px(24.) < view.width {
            bounds.right() + px(12.)
        } else {
            bounds.left() - width - px(12.)
        };
        let title = format!("{}  ·  {id}", definition.metadata.name);
        let copy = std::iter::once(title.clone())
            .chain(issues.iter().map(|i| format!("{}\n{}", i.phase, i.trace)))
            .collect::<Vec<_>>()
            .join("\n\n");
        let header = row()
            .h(px(42.))
            .px(px(14.))
            .gap(px(14.))
            .flex_none()
            .child(label(title).flex_1().min_w_0().truncate())
            .child(
                label("Copy trace")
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
                column()
                    .flex_none()
                    .p(px(14.))
                    .gap(px(7.))
                    .border_t_1()
                    .border_color(rgb(0x38404d))
                    .child(label(issue.phase).text_color(rgb(issue.badge.color)))
                    .child(muted(issue.note))
                    .child(
                        div()
                            .p(px(10.))
                            .rounded(px(5.))
                            .bg(rgb(BG))
                            .font_family("monospace")
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .child(issue.trace.to_owned()),
                    )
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
