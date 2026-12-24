use super::*;

const SEARCH: f32 = 460.;
const END: f32 = ADD_INSET + ADD_SIZE + 16.;
const MENU: f32 = 240.;
const MENU_TOP: f32 = ADD_INSET + ADD_SIZE + 7.;
const EDGE: u32 = 0x3d474c;
const LIT: u32 = 0x343d42;

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    NewNode,
    Packages,
    EditSource,
}

impl Tool {
    fn name(self) -> &'static str {
        match self {
            Self::NewNode => "New node",
            Self::Packages => "Packages",
            Self::EditSource => "Edit shared JS",
        }
    }
}

#[derive(Default)]
pub(super) struct Menu {
    at: Option<Tool>,
}

impl Editor {
    pub(super) fn tray_head(&self, live: bool, cx: &mut Context<Self>) -> Div {
        head()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .px(px(END))
            .justify_center()
            .child(self.tray_search(live, cx).w_full().max_w(px(SEARCH)))
            .child(self.menu_button(cx))
    }

    fn tray_search(&self, live: bool, cx: &Context<Self>) -> Div {
        let query = self.tray.search.read(cx).value();
        let empty = query.is_empty();
        let swap = (self.swap_kind())
            .and_then(|kind| self.worker.library.get(kind))
            .map(|kind| format!("Swap {}", kind.metadata.name));
        row()
            .min_w_0()
            .h(px(36.))
            .pl(px(12.))
            .gap(px(9.))
            .rounded(px(6.))
            .bg(instruments::ramp(0x0d1517, GLASS))
            .border_1()
            .border_color(rgb(0x4a6066))
            .text_size(px(14.))
            .child(symbol("search.svg", px(17.), 0xa9babc))
            .when_some(swap, |s, swap| {
                s.child(
                    one_line(muted(swap))
                        .flex_none()
                        .max_w(px(200.))
                        .text_size(px(14.)),
                )
                .child(div().flex_none().w(px(1.)).h(px(16.)).bg(rgb(0x4a6066)))
            })
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .when(empty, |s| {
                        s.child(row().absolute().inset_0().text_color(rgb(0x92a3a6)).child(
                            if self.variants.any() {
                                "Search nodes, tags or variants"
                            } else {
                                "Search nodes or tags"
                            },
                        ))
                    })
                    .map(|s| {
                        if live {
                            s.child(
                                Input::new(&self.tray.search)
                                    .appearance(false)
                                    .pl_0()
                                    .text_size(px(14.)),
                            )
                        } else {
                            s.child(row().h(px(34.)).truncate().child(query))
                        }
                    }),
            )
            .when(!empty, |s| {
                s.child(
                    row()
                        .flex_none()
                        .justify_center()
                        .size(px(28.))
                        .mr(px(3.))
                        .rounded(px(5.))
                        .cursor_pointer()
                        .hover(|s| s.bg(rgb(0x2b3c40)))
                        .child(symbol("close.svg", px(10.), 0xa9babc))
                        .on_mouse_down(MouseButton::Left, cx.listener(Self::clear_search)),
                )
            })
    }

    pub(super) fn clear_search(
        &mut self,
        _: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        self.focus_picker(window, cx);
        cx.notify();
    }

    fn menu_button(&self, cx: &Context<Self>) -> Div {
        let open = self.tray.menu.is_some();
        let area = div().absolute().inset_0();
        row()
            .absolute()
            .right(px(ADD_INSET))
            .top(px(ADD_INSET))
            .size(px(ADD_SIZE))
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(LIT)))
            .when(open, |s| s.bg(rgb(LIT)))
            .child(symbol("more.svg", px(18.), 0xa9babc))
            .when(!open, |s| {
                let hint = "New node and packages";
                s.child(controls::full_label(area, "library-menu".into(), hint))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.tray.menu = Some(Menu::default());
                    this.focus.focus(window);
                    cx.notify();
                }),
            )
    }

    pub(super) fn settle_menu(&mut self, window: &Window, cx: &App) {
        if self.picker.is_none()
            || self.authoring.packages_open()
            || self.authoring.editing()
            || self.tray.search.focus_handle(cx).is_focused(window)
        {
            self.tray.menu = None;
        }
    }

    fn selected_source(&self) -> Option<&str> {
        if !matches!(self.picker, Some(Picker::Add { .. })) || self.selected.len() != 1 {
            return None;
        }
        let kind = self.node_kind(self.selected.iter().next()?)?;
        let listed = self.worker.library.get(kind).is_some_and(|k| k.listed);
        listed.then_some(kind)
    }

    fn tools(&self) -> Vec<Tool> {
        let mut tools = vec![Tool::NewNode, Tool::Packages];
        tools.extend(self.selected_source().map(|_| Tool::EditSource));
        tools
    }

    pub(super) fn tray_menu(&self, right: f32, cx: &Context<Self>) -> Option<Div> {
        let at = self.tray.menu.as_ref()?.at;
        let shut = || {
            cx.listener(|this, _: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.focus_search(window, cx);
                cx.notify();
            })
        };
        let kind = (self.selected_source())
            .and_then(|kind| self.worker.library.get(kind))
            .map(|kind| kind.metadata.name.clone());
        let choice = |tool: Tool| {
            let kind = kind.clone().filter(|_| tool == Tool::EditSource);
            row()
                .h(px(32.))
                .px(px(10.))
                .gap(px(12.))
                .rounded(px(6.))
                .cursor_pointer()
                .when(at == Some(tool), |s| s.bg(rgb(LIT)))
                .child(div().flex_none().child(tool.name()))
                .children(kind.map(|kind| one_line(muted(kind)).flex_1().text_right()))
                .on_mouse_move(cx.listener(move |this, _, _, cx| {
                    if let Some(menu) = &mut this.tray.menu
                        && menu.at != Some(tool)
                    {
                        menu.at = Some(tool);
                        cx.notify();
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.use_tool(tool, window, cx);
                    }),
                )
        };
        let menu = column()
            .absolute()
            .left(px(right - ADD_INSET - MENU))
            .top(px(MENU_TOP))
            .w(px(MENU))
            .p(px(5.))
            .rounded(px(10.))
            .bg(rgb(0x20262a))
            .border_1()
            .border_color(rgb(EDGE))
            .shadow_lg()
            .text_size(px(13.))
            .occlude()
            .children(self.tools().into_iter().map(choice));
        let beside = div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, shut())
            .on_mouse_down(MouseButton::Middle, shut())
            .on_mouse_down(MouseButton::Right, shut());
        Some(div().absolute().inset_0().child(beside).child(menu))
    }

    pub(super) fn library_menu_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let tools = self.tools();
        let Some(menu) = &mut self.tray.menu else {
            return false;
        };
        let at = tools.iter().position(|tool| menu.at == Some(*tool));
        let last = tools.len() - 1;
        match key {
            "escape" => self.focus_search(window, cx),
            "up" => menu.at = Some(tools[at.map_or(last, |at| at.checked_sub(1).unwrap_or(last))]),
            "down" => menu.at = Some(tools[at.map_or(0, |at| (at + 1) % tools.len())]),
            "enter" | "return" | "space" => {
                if let Some(at) = at {
                    self.use_tool(tools[at], window, cx);
                }
            }
            _ => return false,
        }
        true
    }

    fn use_tool(&mut self, tool: Tool, window: &mut Window, cx: &mut Context<Self>) {
        self.tray.menu = None;
        match tool {
            Tool::NewNode => self.edit_source(catalog::Destination::New, window, cx),
            Tool::Packages => self.open_packages(window, cx),
            Tool::EditSource => {
                if let Some(kind) = self.selected_source().map(str::to_owned) {
                    self.picker = None;
                    self.edit_source(catalog::Destination::Kind(kind), window, cx);
                }
            }
        }
        cx.notify();
    }
}
