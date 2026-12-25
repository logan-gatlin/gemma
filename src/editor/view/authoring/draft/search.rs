use super::{
    super::super::palette::CREASE,
    panel::{MORE, START},
    *,
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Tool {
    Find,
    Replace,
    GoTo,
}

pub(super) struct Search {
    kind: Tool,
    query: Entity<InputState>,
    replacement: Option<Entity<InputState>>,
}

impl Search {
    pub(super) fn focused(&self, window: &Window, cx: &App) -> Option<Tool> {
        if self.query.focus_handle(cx).is_focused(window) {
            Some(if self.kind == Tool::GoTo {
                Tool::GoTo
            } else {
                Tool::Find
            })
        } else if self
            .replacement
            .as_ref()
            .is_some_and(|r| r.focus_handle(cx).is_focused(window))
        {
            Some(Tool::Replace)
        } else {
            None
        }
    }

    pub(super) fn tab(&self, reverse: bool, window: &mut Window, cx: &mut App) -> bool {
        match (self.focused(window, cx), &self.replacement, reverse) {
            (Some(Tool::Find), Some(replacement), false) => {
                replacement.focus_handle(cx).focus(window, cx)
            }
            (Some(Tool::Replace), _, true) => self.query.focus_handle(cx).focus(window, cx),
            _ => return false,
        }
        true
    }
}

fn find(buffer: &Buffer, query: &str) -> Vec<Range<usize>> {
    if query.is_empty() {
        return vec![];
    }
    let Ok(pattern) = regex::RegexBuilder::new(&regex::escape(query))
        .case_insensitive(true)
        .build()
    else {
        return vec![];
    };
    pattern
        .find_iter(&buffer.text.to_string())
        .map(|m| m.range())
        .collect()
}

impl Draft {
    pub(super) fn open_tool(&mut self, kind: Tool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_edit() || kind == Tool::Replace && !self.writable() {
            return;
        }
        self.buffer.marked = None;
        self.drag = None;
        self.find_origin = self.buffer.selection;
        let mut value = String::new();
        if kind != Tool::GoTo && self.tool.as_ref().is_some_and(|t| t.kind != Tool::GoTo) {
            value = self.last_find.clone();
        } else if kind != Tool::GoTo {
            let selected = self.buffer.selected();
            value = if selected.is_empty() || selected.contains(['\r', '\n']) {
                self.last_find.clone()
            } else {
                selected
            };
        }

        let query = cx.new(|cx| line_input(window, cx).default_value(value.clone()));
        cx.subscribe(&query, move |this, query, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                if kind != Tool::GoTo {
                    this.last_find = query.read(cx).value().to_string();
                    this.search();
                }
                cx.notify();
            }
        })
        .detach();
        if kind != Tool::GoTo {
            self.last_find = value;
            self.search();
        } else {
            self.matches.clear();
        }
        let replacement = (kind == Tool::Replace).then(|| cx.new(|cx| line_input(window, cx)));
        query.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.tool = Some(Search {
            kind,
            query,
            replacement,
        });
        cx.notify();
    }

    pub(super) fn close_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tool = None;
        self.matches.clear();
        self.focus.focus(window, cx);
        self.interact(false, cx);
    }

    fn search(&mut self) {
        self.matches = find(&self.buffer, &self.last_find);
        let origin = self.find_origin.range().start;
        let index = self.matches.partition_point(|r| r.start < origin);
        let selection = self
            .matches
            .get(index)
            .or_else(|| self.matches.first())
            .cloned()
            .map(Selection::from)
            .unwrap_or(self.find_origin);
        self.buffer.select(selection);
        self.surface.reveal = true;
    }

    pub(super) fn refresh_matches(&mut self) {
        if self.tool.as_ref().is_some_and(|t| t.kind != Tool::GoTo) {
            self.find_origin = self.buffer.selection;
            self.matches = find(&self.buffer, &self.last_find);
        }
    }

    pub(super) fn next_result(
        &mut self,
        previous: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(tool) = &self.tool
            && tool.kind == Tool::GoTo
        {
            if let Some(offset) = self.buffer.go_to(&tool.query.read(cx).value()) {
                self.buffer.move_to(offset, false);
                self.close_tool(window, cx);
            }
            return;
        }
        if self.last_find.is_empty() {
            if self.tool.is_none() {
                self.open_tool(Tool::Find, window, cx);
            }
            return;
        }
        let hidden = self.tool.is_none();
        if hidden {
            self.matches = find(&self.buffer, &self.last_find);
        }
        if self.matches.is_empty() {
            return;
        }
        let range = self.buffer.selection.range();
        let index = if previous {
            self.matches
                .partition_point(|m| m.start < range.start)
                .checked_sub(1)
                .unwrap_or(self.matches.len() - 1)
        } else {
            self.matches.partition_point(|m| m.start < range.end) % self.matches.len()
        };
        self.buffer.select(self.matches[index].clone());
        if hidden {
            self.matches.clear();
        }
        self.interact(false, cx);
    }

    pub(super) fn replace_match(&mut self, all: bool, cx: &mut Context<Self>) {
        let Some(input) = self.tool.as_ref().and_then(|t| t.replacement.as_ref()) else {
            return;
        };
        if self.matches.is_empty() {
            return;
        }
        let value = input.read(cx).value();
        if all {
            self.buffer.replace_all(&self.matches, &value);
        } else {
            let start = self.buffer.selection.range().start;
            let index = self.matches.partition_point(|r| r.start < start) % self.matches.len();
            self.buffer.replace(self.matches[index].clone(), &value);
        }
        self.changed(cx);
        if !all && !self.matches.is_empty() {
            let after = self.buffer.selection.head;
            let next = self.matches.partition_point(|m| m.start < after) % self.matches.len();
            self.buffer.select(self.matches[next].clone());
        }
    }

    pub(super) fn tool_lines(&self, cx: &Context<Self>) -> Vec<Div> {
        let Some(tool) = &self.tool else {
            return vec![];
        };
        let go = tool.kind == Tool::GoTo;
        let text = tool.query.read(cx).value();
        let status = if go {
            let fits = self.buffer.go_to(&text).is_some();
            (!fits).then(|| format!("1–{}", self.buffer.text.lines_len()))
        } else if text.is_empty() {
            None
        } else if self.matches.is_empty() {
            Some("No matches".to_owned())
        } else {
            let start = self.buffer.selection.range().start;
            let index = self.matches.partition_point(|m| m.start < start);
            let count = self.matches.len();
            Some(format!("{} of {count}", index % count + 1))
        };
        let line = || {
            row()
                .flex_none()
                .h(px(MORE - 8.))
                .mt(px(-4.))
                .mb(px(12.))
                .pl(px(START))
                .pr(px(ADD_INSET))
                .gap(px(8.))
        };
        let hint = if go { "Go to line" } else { "Find" };
        let field = kit::field(&tool.query, hint, true, cx)
            .max_w(px(if go { 200. } else { 340. }))
            .children(status.map(|status| said(status).flex_none()));
        let steps = [true, false].map(|previous| {
            let step = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.next_result(previous, window, cx);
            };
            icon_button(if previous { "up.svg" } else { "down.svg" }, 11., cx, step)
        });
        let replacing = tool.replacement.is_some();
        let first = line().child(field);
        let first = if go {
            first.child(button("Go", CREASE, cx, |this: &mut Self, window, cx| {
                this.next_result(false, window, cx);
            }))
        } else {
            let swap = self.writable().then(|| {
                switch(
                    "Replace",
                    replacing,
                    cx,
                    move |this: &mut Self, window, cx| {
                        let kind = if replacing { Tool::Find } else { Tool::Replace };
                        this.open_tool(kind, window, cx);
                    },
                )
            });
            first.children(steps).children(swap)
        };
        let enter = |line: Div| {
            line.capture_action::<input::Enter>(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                let focused = this.tool.as_ref().and_then(|t| t.focused(window, cx));
                if focused == Some(Tool::Replace) {
                    this.replace_match(false, cx);
                } else {
                    this.next_result(false, window, cx);
                }
            }))
            .capture_action::<input::Escape>(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.close_tool(window, cx);
            }))
        };
        let second = tool.replacement.as_ref().map(|replacement| {
            let field = kit::field(replacement, "Replace with", true, cx).max_w(px(340.));
            let ways = [("Replace one", false), ("Replace all", true)].map(|(name, all)| {
                if self.matches.is_empty() {
                    return dead_button(name);
                }
                button(name, CREASE, cx, move |this: &mut Self, window, cx| {
                    this.replace_match(all, cx);
                    if all {
                        this.focus.focus(window, cx);
                    }
                })
            });
            line().child(field).children(ways)
        });
        [Some(first), second]
            .into_iter()
            .flatten()
            .map(enter)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replace_all_is_one_undo_even_when_replacement_contains_the_query() {
        let mut b = Buffer::new("one → ONE → one", Language::Text);
        b.select(8..11);
        let previous = b.selection;
        let matches = find(&b, "one");
        b.replace_all(&matches, "one more");
        assert_eq!(b.text.to_string(), "one more → one more → one more");
        assert_eq!(b.selected(), "one more");
        b.undo(false);
        assert!(!b.dirty());
        assert_eq!(b.selection, previous);
        assert_eq!(b.selected(), "ONE");
        b.undo(true);
        assert_eq!(b.text.to_string(), "one more → one more → one more");
    }

    #[test]
    fn find_is_literal_case_insensitive_and_returns_utf8_byte_ranges() {
        let b = Buffer::new("Été.a\n🌧️ ÉtÉ.A\nÉté_a", Language::Text);
        let ranges = find(&b, "été.a");
        let found: Vec<_> = ranges
            .into_iter()
            .map(|m| b.text.slice(m).to_string())
            .collect();
        assert_eq!(found, ["Été.a", "ÉtÉ.A"]);
        assert!(find(&b, ".*").is_empty());
        assert!(find(&b, "").is_empty());
    }
}
