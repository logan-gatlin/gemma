use super::{
    super::{
        Act,
        finger::{Finger, Touched},
        motion,
    },
    art::{Art, picture},
    bar::{Lies, cell, piece},
    palette::{CREAM, INK, WORD},
    rims::rims,
    *,
};
use futures::{StreamExt as _, channel::mpsc};
use gpui::{Entity, SharedString};
use std::{collections::BTreeMap, fs::File, process::exit};

pub struct Front {
    editor: Entity<Editor>,
    name: SharedString,
    screens: BTreeMap<String, String>,
    shown: bool,
    began: bool,
    bar: bool,
    finger: Finger,
    _stage: Option<File>,
}

impl Act {
    pub fn window(&self) -> gpui::Size<Pixels> {
        plate::window(&self.plate, 0.)
    }
}

impl Editor {
    fn screens(&self) -> BTreeMap<String, String> {
        let nodes = self.worker.snapshot.graph.nodes.iter();
        let screens = nodes.filter_map(|node| {
            let kind = self.worker.library.get(&node.kind)?;
            let monitor = node.config.get(kind.metadata.window.as_ref()?);
            let monitor = monitor.and_then(|monitor| monitor.as_str());
            Some((node.id.clone(), monitor.unwrap_or_default().to_owned()))
        });
        screens.collect()
    }
}

fn middle(window: &Window, cx: &gpui::App) -> Option<[f64; 2]> {
    let bounds = match gpui::guess_compositor() {
        "Wayland" => window.display(cx)?.bounds(),
        _ => window.bounds(),
    };
    let at = bounds.center();
    Some([at.x, at.y].map(f64::from))
}

impl Front {
    pub fn new(mut act: Act, window: &mut Window, cx: &mut Context<Self>) -> Self {
        motion::ask(cx);
        paper::prepare();
        let name = SharedString::from(act.name.clone());
        let stage = act.stage.take();
        let editor = cx.new(|cx| Editor::standing(act, window, cx));
        cx.observe_in(&editor, window, Self::follow).detach();
        let (told, mut changes) = mpsc::unbounded();
        editor.read(cx).worker.windows.on_change(move || {
            let _ = told.unbounded_send(());
        });
        cx.spawn(async move |this, cx| {
            while changes.next().await.is_some() {
                let look = |this: &mut Self, cx: &mut Context<Self>| {
                    let shown = this.editor.read(cx).worker.windows.play();
                    if std::mem::replace(&mut this.shown, shown) != shown {
                        cx.notify();
                    }
                };
                if this.update(cx, look).is_err() {
                    break;
                }
            }
        })
        .detach();
        let mut front = Self {
            editor,
            name,
            screens: BTreeMap::new(),
            shown: false,
            began: false,
            bar: false,
            finger: Finger::default(),
            _stage: stage,
        };
        #[cfg(target_os = "linux")]
        front.feel(window, cx);
        front
    }

    fn follow(&mut self, editor: Entity<Editor>, window: &mut Window, cx: &mut Context<Self>) {
        let front = editor.read(cx);
        if let Some(error) = &front.worker.workspace_error {
            gemma_start::say(&self.name, error);
            exit(1);
        }
        let (screens, loaded) = (front.screens(), front.worker.loaded());
        if screens != self.screens {
            self.screens = screens;
            cx.notify();
        }
        if loaded && !std::mem::replace(&mut self.began, true) && !self.screens.is_empty() {
            let spare = middle(window, cx);
            let windows = &self.editor.read(cx).worker.windows;
            windows.show(self.screens.clone(), spare, |_| {});
        }
    }

    fn turn(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let windows = &self.editor.read(cx).worker.windows;
        if self.shown {
            windows.close();
        } else {
            windows.show(self.screens.clone(), None, |_| {});
        }
    }

    fn screen_key(&self, cx: &mut Context<Self>) -> Div {
        let lies = if self.shown { Lies::Front } else { Lies::Under };
        let hint = if self.shown {
            "Close the Screen"
        } else {
            "Open the Screen"
        };
        let key = piece("screens", lies)
            .justify_center()
            .child(picture(Art::Screen, 27.));
        cell()
            .flex_none()
            .w(px(BAR + 8.))
            .cursor_pointer()
            .child(key)
            .child(tipped(
                div().absolute().inset_0(),
                "screens-hint".into(),
                hint,
            ))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.turn(window, cx);
                }),
            )
    }

    fn row(&self, own: bool, cx: &mut Context<Self>) -> Div {
        #[allow(clippy::disallowed_methods)]
        let close = |_: &mut Self, window: &mut Window, _: &mut Context<Self>| {
            window.remove_window();
        };
        let keys = (!self.screens.is_empty()).then(|| self.screen_key(cx));
        row()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(BAR))
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .occlude()
            .when(own, |s| {
                s.on_mouse_down(MouseButton::Left, |e, window, _| {
                    if e.click_count == 2 {
                        window.zoom_window();
                    } else {
                        window.start_window_move();
                    }
                })
                .on_mouse_down(MouseButton::Right, |e, window, _| {
                    window.show_window_menu(e.position);
                })
                .child(one_line(bold(self.name.clone(), WORD)).pl(px(14.)))
            })
            .child(div().flex_1())
            .children(keys)
            .when(own, |s| {
                s.child(row().px(px(7.)).child(cross(INK, cx, close)))
            })
    }
}

impl Touched for Front {
    fn finger(&mut self) -> &mut Finger {
        &mut self.finger
    }

    fn front(&self) -> &Entity<Editor> {
        &self.editor
    }
}

impl Render for Front {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let own = window.is_bare();
        let bar = own || !self.screens.is_empty();
        if std::mem::replace(&mut self.bar, bar) != bar && !window.is_maximized() {
            let mut extent = window.viewport_size();
            extent.height += px(if bar { BAR } else { -BAR });
            window.defer(cx, move |window, _| window.resize(extent));
        }
        let head = if bar { BAR } else { 0. };
        tabs::set_head(head, cx);
        self.editor.update(cx, |editor, _| editor.slab.below(head));
        div()
            .relative()
            .size_full()
            .child(Self::fingers(cx))
            .child(self.editor.clone())
            .when(bar, |s| s.child(under_bar()).child(self.row(own, cx)))
            .children(rims(window))
    }
}
