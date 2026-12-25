use super::{Editor, motion, view::Exit};
use gpui::{Context, Entity, EventEmitter, IntoElement, Render, Window, div, prelude::*};

pub(super) enum TabEvent {
    Leaves,
    Gone,
}

impl EventEmitter<TabEvent> for Editor {}

pub struct Tabs {
    front: Entity<Editor>,
    home: Option<Entity<Editor>>,
    quits: bool,
}

impl Tabs {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::serve_profile(cx);
        motion::ask(cx);
        let tabs = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let asked = tabs.update(cx, |tabs, cx| {
                tabs.quits = true;
                let front = tabs.front.clone();
                front.update(cx, |editor, cx| {
                    editor.asked_to_close(Exit::default(), window, cx)
                })
            });
            asked.unwrap_or(true)
        });
        let front = cx.new(|cx| Editor::new(window, cx));
        let tabs = Self {
            front,
            home: None,
            quits: false,
        };
        tabs.hear(&tabs.front, window, cx);
        tabs.front.update(cx, |front, cx| front.refocus(cx));
        tabs
    }

    pub(super) fn front(&self) -> &Entity<Editor> {
        &self.front
    }

    fn hear(&self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        cx.subscribe_in(
            editor,
            window,
            |this, editor, event, window, cx| match event {
                TabEvent::Leaves => this.quits = false,
                TabEvent::Gone if this.quits || editor.read(cx).homeless() => {
                    leave(window);
                }
                TabEvent::Gone => this.close(editor, window, cx),
            },
        )
        .detach();
        cx.observe_in(editor, window, |this, editor, window, cx| {
            let open = editor.read(cx);
            if this.home.is_none() && !open.homeless() && !open.starting() {
                this.home = Some(this.make_home(window, cx));
            }
        })
        .detach();
    }

    fn make_home(&self, window: &mut Window, cx: &mut Context<Self>) -> Entity<Editor> {
        let home = cx.new(|cx| Editor::home(window, cx));
        self.hear(&home, window, cx);
        home
    }

    fn close(&mut self, editor: &Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        let home = self.home.take();
        let home = home.unwrap_or_else(|| self.make_home(window, cx));
        let parted = editor.update(cx, Editor::part);
        home.update(cx, |home, cx| home.return_to(parted, cx));
        self.front = home;
        cx.notify();
    }
}

impl Render for Tabs {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.front.clone())
    }
}

#[allow(clippy::disallowed_methods)]
fn leave(window: &mut Window) {
    window.remove_window();
}
