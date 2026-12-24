use super::{
    files::{AMBER, Command as File, EDGE, LIT, TOP},
    *,
};
use crate::editor::{clipboard::Transfer, history::Way, playback::Command};
use gpui::{Entity, Focusable as _};
use gpui_component::input::{Input, InputState};

const SPEEDS: [f64; 5] = [0.25, 0.5, 1., 2., 4.];
const RATES: [u32; 4] = [60, 120, 240, 1000];
pub(super) const WIDTH: f32 = 300.;
pub(super) const LINE: f32 = 32.;
const STRIP: f32 = ADD_SIZE - 2.;
pub(super) const DIM: u32 = 0x5d6675;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Reset,
    Play,
    Step,
    Speed(f64),
    Rate,
    Hertz(u32),
    Field,
    Transfer(Transfer),
    Duplicate,
    SelectAll,
    FrameSelection,
    FrameAll,
    Travel(Way),
    File(File),
}

macro_rules! command {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("⌘", $key)
        } else {
            concat!("Ctrl+", $key)
        }
    };
}

const CANVAS: [(Item, &str, &str); 7] = [
    (Item::Transfer(Transfer::Cut), "Cut", command!("X")),
    (Item::Transfer(Transfer::Copy), "Copy", command!("C")),
    (Item::Transfer(Transfer::Paste), "Paste", command!("V")),
    (Item::Duplicate, "Duplicate", command!("D")),
    (Item::SelectAll, "Select all", command!("A")),
    (Item::FrameSelection, "Frame selection", "F"),
    (Item::FrameAll, "Frame all", "Home"),
];

fn lines(rates: bool) -> Vec<Vec<Item>> {
    let mut lines = vec![
        vec![Item::Reset, Item::Play, Item::Step],
        SPEEDS.map(Item::Speed).to_vec(),
        vec![Item::Rate],
    ];
    if rates {
        lines.extend([RATES.map(Item::Hertz).to_vec(), vec![Item::Field]]);
    }
    lines.extend(CANVAS.map(|(item, _, _)| vec![item]));
    let ways = [Way::Undo, Way::Redo].map(Item::Travel);
    let files = File::ALL.map(Item::File);
    lines.extend(ways.into_iter().chain(files).map(|item| vec![item]));
    lines
}

pub(super) fn next<T: Copy + PartialEq>(
    lines: &[Vec<T>],
    at: Option<T>,
    key: &str,
    able: impl Fn(T) -> bool,
    likely: impl Fn(T) -> bool,
) -> Option<T> {
    let found = lines.iter().enumerate().find_map(|(line, items)| {
        let place = items.iter().position(|item| Some(*item) == at)?;
        Some((line, place))
    });
    let usable = |item: &T| able(*item);
    let n = lines.len();
    match (key, found) {
        ("left", Some((line, place))) => {
            let mut before = lines[line][..place].iter().rev().copied();
            before.find(usable).or(at)
        }
        ("right", Some((line, place))) => {
            let mut after = lines[line][place + 1..].iter().copied();
            after.find(usable).or(at)
        }
        ("up" | "down", _) => (1..=n).find_map(|far| {
            let line = match (key, found) {
                ("up", Some((line, _))) => line + n - far,
                ("up", None) => n - far,
                (_, Some((line, _))) => line + far,
                (_, None) => far - 1,
            };
            let items = &lines[line % n];
            let mut usable = items.iter().copied().filter(|item| able(*item));
            let first = usable.clone().next();
            usable.find(|item| likely(*item)).or(first)
        }),
        _ => at,
    }
}

struct Rates {
    input: Entity<InputState>,
    invalid: bool,
}

#[derive(Default)]
struct Open {
    at: Option<Item>,
    rates: Option<Rates>,
    scroll: gpui::ScrollHandle,
    reveal: Option<Item>,
}

#[derive(Default)]
pub(in crate::editor) struct Menu(Option<Open>);

impl Menu {
    pub(in crate::editor) fn is_open(&self) -> bool {
        self.0.is_some()
    }

    pub(super) fn shut(&mut self) {
        self.0 = None;
    }

    fn typing(&self, window: &Window, cx: &gpui::App) -> bool {
        let rates = self.0.as_ref().and_then(|open| open.rates.as_ref());
        rates.is_some_and(|rates| rates.input.focus_handle(cx).is_focused(window))
    }
}

pub(super) fn action(
    text: impl Into<String>,
    active: bool,
    cx: &mut Context<Editor>,
    click: impl Fn(&mut Editor, &mut Window, &mut Context<Editor>) + 'static,
) -> Div {
    let style = if active {
        ButtonStyle::PRIMARY
    } else {
        ButtonStyle::SECONDARY
    };
    style
        .apply(row())
        .h(px(28.))
        .rounded(px(6.))
        .flex_none()
        .px(px(9.))
        .justify_center()
        .cursor_pointer()
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .child(div().truncate().child(text.into()))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.action_error = None;
                this.controls.entry = None;
                click(this, window, cx);
                cx.notify();
            }),
        )
}

pub(super) fn line() -> Div {
    div().h(px(1.)).my(px(6.)).flex_none().bg(rgb(EDGE))
}

impl Editor {
    pub(super) fn open_menu(&mut self, window: &mut Window) {
        self.drop_all();
        self.menu = Menu(Some(Open::default()));
        self.focus.focus(window);
    }

    fn shut_menu(&mut self, window: &mut Window) {
        self.menu.shut();
        self.focus.focus(window);
    }

    pub(super) fn drop_all(&mut self) {
        self.commit_entry();
        self.cancel_wire();
        self.hovered_port = None;
        self.hovered_wire = None;
        self.inspector = None;
        self.action_error = None;
        self.variants.shut();
    }

    fn able(&self, item: Item, cx: &gpui::App) -> bool {
        let status = &self.worker.status;
        match item {
            Item::Play | Item::Speed(_) => status.fault.is_none(),
            Item::Step => status.fault.is_none() && !self.worker.will_run(),
            Item::Transfer(Transfer::Cut | Transfer::Copy) | Item::Duplicate => {
                self.selected.iter().any(|id| !self.is_panel(id))
            }
            Item::SelectAll => self.canvas_cards().any(|id| !self.is_panel(id)),
            Item::FrameSelection => !self.selected.is_empty(),
            Item::FrameAll => self.canvas_cards().next().is_some(),
            Item::Travel(way) => self.history.name(way).is_some(),
            Item::File(_) => !self.file_bar.read(cx).busy(),
            Item::Reset | Item::Rate | Item::Hertz(_) | Item::Field => true,
            Item::Transfer(Transfer::Paste) => true,
        }
    }

    fn in_force(&self, item: Item) -> bool {
        match item {
            Item::Speed(rate) => self.worker.status.rate == rate,
            Item::Hertz(hz) => self.worker.snapshot.graph.simulation_hz == hz,
            _ => false,
        }
    }

    fn choose(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        if !self.able(item, cx) {
            return;
        }
        match item {
            Item::Reset => self.worker.queue(Edit::Transport(Command::Reset)),
            Item::Play => self.worker.play_or_pause(),
            Item::Step => self.worker.queue(Edit::Transport(Command::Step)),
            Item::Speed(rate) => self.worker.queue(Edit::Transport(Command::Rate(rate))),
            Item::Hertz(hz) => self.set_simulation_hz(hz),
            Item::Transfer(transfer) => {
                self.menu.shut();
                self.transfer_cards(transfer, None, window.viewport_size(), cx);
            }
            Item::Duplicate => {
                self.menu.shut();
                self.duplicate_cards();
            }
            Item::SelectAll => {
                self.menu.shut();
                self.select_all_cards();
            }
            Item::FrameSelection | Item::FrameAll => {
                self.menu.shut();
                self.frame_cards(item == Item::FrameSelection, window.viewport_size());
            }
            Item::Travel(way) => self.travel(way, cx),
            Item::File(command) => self
                .file_bar
                .update(cx, |bar, cx| bar.command(command, window, cx)),
            Item::Field => return self.submit_simulation_hz(window, cx),
            Item::Rate => {
                let Some(open) = &mut self.menu.0 else {
                    return;
                };
                if open.rates.take().is_none() {
                    let most = gemma::MAX_SIMULATION_HZ;
                    let input = cx.new(|cx| {
                        InputState::new(window, cx).placeholder(format!("Other, 1 to {most}"))
                    });
                    let invalid = false;
                    open.rates = Some(Rates { input, invalid });
                }
            }
        }
        self.focus.focus(window);
    }

    pub(super) fn canvas_key(
        &mut self,
        key: &gpui::Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.canvas_free() {
            return false;
        }
        let held = key.modifiers;
        let transfer = Transfer::of(key);
        if let Some(transfer) = transfer.filter(|t| self.able(Item::Transfer(*t), cx)) {
            if !self.held_key.repeats {
                self.transfer_cards(transfer, Some(self.pointer), window.viewport_size(), cx);
            }
            return true;
        }
        let command = held.secondary() && held.number_of_modifiers() == 1;
        let item = match key.key.as_str() {
            "menu" | "f10"
                if key.key == "menu" || held.shift && held.number_of_modifiers() == 1 =>
            {
                return !self.held_key.repeats && self.open_selection_menu(window, cx);
            }
            "a" if command => Item::SelectAll,
            "d" if command => Item::Duplicate,
            "f" if !held.modified() && !self.selected.is_empty() => Item::FrameSelection,
            "f" | "home" if !held.modified() => Item::FrameAll,
            _ => return false,
        };
        if !self.held_key.repeats {
            self.choose(item, window, cx);
        }
        true
    }

    fn set_simulation_hz(&mut self, hz: u32) {
        if self.worker.snapshot.graph.simulation_hz != hz {
            self.worker.queue(Edit::SimulationHz(hz));
        }
        if let Some(open) = &mut self.menu.0 {
            open.rates = None;
            open.at = Some(Item::Rate);
        }
        self.action_error = None;
    }

    fn submit_simulation_hz(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rates = self.menu.0.as_mut().and_then(|open| open.rates.as_mut());
        let Some(Rates { input, invalid }) = rates else {
            return;
        };
        let hz = input.read(cx).value().trim().parse::<u32>();
        if let Ok(hz @ 1..=gemma::MAX_SIMULATION_HZ) = hz {
            self.set_simulation_hz(hz);
            self.focus.focus(window);
        } else {
            *invalid = true;
            input.update(cx, |input, cx| input.focus(window, cx));
        }
    }

    pub(super) fn menu_key(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = e.keystroke.key.as_str();
        let held = e.keystroke.modifiers;
        let first = !self.held_key.repeats;
        let Some(open) = &self.menu.0 else {
            let free = self.drag.is_none() && self.film.is_none();
            if key != "f10" || held.modified() || !free {
                return false;
            }
            if first {
                self.open_menu(window);
            }
            return true;
        };
        let typing = self.menu.typing(window, cx);
        let at = if typing { Some(Item::Field) } else { open.at };
        match key {
            "escape" | "f10" if first => self.shut_menu(window),
            "enter" | "return" if typing => self.submit_simulation_hz(window, cx),
            "up" | "down" if !held.modified() => self.go(at, key, window, cx),
            _ if typing => return false,
            "right" if at.is_none() && first => self.choose(Item::Step, window, cx),
            "left" | "right" if !held.modified() => self.go(at, key, window, cx),
            "space" if at.is_none() && first => self.choose(Item::Play, window, cx),
            "enter" | "return" | "space" if first => {
                if let Some(at) = at {
                    self.choose(at, window, cx);
                }
            }
            _ => {
                self.history_key(&e.keystroke, cx);
            }
        }
        true
    }

    fn go(&mut self, at: Option<Item>, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.menu.0 else {
            return;
        };
        let lines = lines(open.rates.is_some());
        let likely = |item| item == Item::Play || self.in_force(item);
        let at = next(&lines, at, key, |item| self.able(item, cx), likely);
        let open = self.menu.0.as_mut().expect("the open menu");
        open.at = at;
        open.reveal = at;
        match &open.rates {
            Some(rates) if at == Some(Item::Field) => {
                rates.input.update(cx, |input, cx| input.focus(window, cx));
            }
            _ => self.focus.focus(window),
        }
    }

    pub(super) fn top_bar(&self, view: gpui::Size<Pixels>, cx: &mut Context<Self>) -> Div {
        let bar = self.file_bar.read(cx);
        let clear = !self.menu.is_open() && !bar.asks();
        column()
            .absolute()
            .top(px(ADD_INSET))
            .left(px(MENU_LEFT))
            .right(px(ADD_INSET))
            .gap(px(TOP - ADD_INSET - ADD_SIZE))
            .items_start()
            .child(self.strip(cx))
            .when(clear, |s| {
                let alarm = self.file_bar.update(cx, |bar, cx| bar.alarm(cx));
                s.children(alarm).children(self.warning(cx))
            })
            .when(clear && !self.conversion.is_empty(), |s| {
                s.child(self.conversion_panel(view, cx))
            })
    }

    fn strip(&self, cx: &mut Context<Self>) -> Div {
        let open =
            |this: &mut Self, _: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>| {
                cx.stop_propagation();
                this.open_menu(window);
                cx.notify();
            };
        let button = row()
            .relative()
            .size(px(STRIP))
            .flex_none()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .when(self.menu.is_open(), |s| s.bg(rgb(LIT)))
            .hover(|s| s.bg(rgb(LIT)))
            .child(symbol("menu.svg", px(16.), 0xc6cedb))
            .child(controls::full_label(
                div().absolute().inset_0(),
                "menu".into(),
                "Menu (F10)",
            ))
            .on_mouse_down(MouseButton::Left, cx.listener(open));
        let word = |text: String, color| {
            div()
                .flex_none()
                .cursor_pointer()
                .text_size(px(13.))
                .text_color(rgb(color))
                .child(text)
        };
        let status = &self.worker.status;
        let time = if status.fault.is_some() {
            Some(word("Stopped".into(), AMBER))
        } else if !status.running {
            Some(word(format!("Paused at {}", self.time()), MUTED))
        } else if status.slow {
            Some(word(format!("Slow, {:.2}×", status.speed), AMBER))
        } else {
            None
        };
        let time = time.map(|time| time.on_mouse_down(MouseButton::Left, cx.listener(open)));
        let paused = !status.running && status.fault.is_none();
        let trail = self.trail(cx);
        let file = self.file_bar.update(cx, |bar, cx| bar.state(cx));
        let grown = trail.is_some() || file.is_some() || time.is_some();
        row()
            .max_w_full()
            .h(px(ADD_SIZE))
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(EDGE))
            .rounded(px(ADD_SIZE / 2.))
            .shadow_lg()
            .occlude()
            .child(button)
            .when(grown, |s| {
                s.child(
                    row()
                        .min_w_0()
                        .pl(px(8.))
                        .pr(px(if paused { 5. } else { 15. }))
                        .gap(px(14.))
                        .children(trail)
                        .children(file)
                        .children(time.map(|time| {
                            row()
                                .flex_none()
                                .gap(px(6.))
                                .child(time)
                                .when(paused, |s| s.child(self.resume(cx)))
                        })),
                )
            })
    }

    fn resume(&self, cx: &mut Context<Self>) -> Div {
        row()
            .relative()
            .size(px(28.))
            .flex_none()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .hover(|s| s.bg(rgb(LIT)))
            .child(symbol("play.svg", px(13.), TEXT))
            .child(controls::full_label(
                div().absolute().inset_0(),
                "resume".into(),
                "Play (Space)",
            ))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.commit_entry();
                    this.worker.play_or_pause();
                    cx.notify();
                }),
            )
    }

    fn time(&self) -> String {
        let status = &self.worker.status;
        let micros = (status.position * 1e6).round() as u64;
        let digits = match micros {
            _ if status.running => 1,
            micros if micros.is_multiple_of(1000) => 3,
            _ => 6,
        };
        format!("{:.*} s", digits, status.position)
    }

    pub(super) fn menu_panel(
        &mut self,
        view: gpui::Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let reveal = self.menu.0.as_mut()?.reveal.take();
        let open = self.menu.0.as_ref()?;
        let shut = || {
            cx.listener(|this: &mut Self, _: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.shut_menu(window);
                cx.notify();
            })
        };
        let beside = div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, shut())
            .on_mouse_down(MouseButton::Middle, shut())
            .on_mouse_down(MouseButton::Right, shut());
        let status = &self.worker.status;
        let hz = self.worker.snapshot.graph.simulation_hz;
        let play = if status.running {
            ("pause.svg", "Pause (Space)")
        } else {
            ("play.svg", "Play (Space)")
        };
        let reason = self.time_trouble().map(|(title, reason)| {
            let text = format!("{title}. {reason}");
            muted(text).px(px(9.)).pb(px(6.)).text_color(rgb(AMBER))
        });
        let time = row()
            .h(px(36.))
            .pl(px(9.))
            .child(
                div()
                    .flex_1()
                    .text_size(px(15.))
                    .text_color(rgb(if status.running { TEXT } else { MUTED }))
                    .child(self.time()),
            )
            .child(self.key(open, Item::Reset, "start.svg", "Reset to 0 s", cx))
            .child(self.key(open, Item::Play, play.0, play.1, cx))
            .child(self.key(open, Item::Step, "step.svg", "Step (Right Arrow)", cx));
        let speeds = SPEEDS.map(|rate| self.chip(open, Item::Speed(rate), format!("{rate}×"), cx));
        let speeds = row()
            .h(px(LINE))
            .pl(px(9.))
            .pr(px(2.))
            .child(div().flex_1().child("Speed"))
            .children(speeds);
        let steps = self
            .entry(open, Item::Rate, "Simulation rate", cx)
            .child(muted(format!("{hz} Hz")))
            .child(symbol(
                if open.rates.is_some() {
                    "expanded.svg"
                } else {
                    "collapsed.svg"
                },
                px(7.),
                MUTED,
            ));
        let mut rows = Vec::new();
        let mut add = |row: Div, selected: bool| {
            if selected {
                open.scroll.scroll_to_item(rows.len());
            }
            rows.push(row);
        };
        add(
            time,
            matches!(reveal, Some(Item::Play | Item::Step | Item::Reset)),
        );
        if let Some(reason) = reason {
            add(reason, false);
        }
        add(speeds, matches!(reveal, Some(Item::Speed(_))));
        add(steps, reveal == Some(Item::Rate));
        if let Some(rates) = &open.rates {
            add(
                self.rates(open, rates, cx),
                matches!(reveal, Some(Item::Hertz(_) | Item::Field)),
            );
        }
        let about = self.file_bar.read(cx).about();
        let mut action = |item, label: &str, keys: &str| {
            self.entry(open, item, label, cx)
                .child(self.shortcut(item, keys, cx))
        };
        add(line(), false);
        for (item, label, keys) in CANVAS {
            add(action(item, label, keys), reveal == Some(item));
        }
        add(line(), false);
        for way in [Way::Undo, Way::Redo] {
            let text = match self.history.name(way) {
                Some(step) => format!("{} {step}", way.name()),
                None => way.name().to_owned(),
            };
            let item = Item::Travel(way);
            add(action(item, &text, way.keys()), reveal == Some(item));
        }
        add(line(), false);
        add(about, false);
        for command in File::ALL {
            let item = Item::File(command);
            add(
                action(item, command.name(), command.shortcut()),
                reveal == Some(item),
            );
        }
        let panel = column()
            .id("menu")
            .w(px(WIDTH))
            .max_h(view.height - px(TOP + ADD_INSET))
            .overflow_y_scroll()
            .track_scroll(&open.scroll)
            .p(px(7.))
            .rounded(px(10.))
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(EDGE))
            .shadow_lg()
            .text_size(px(13.))
            .occlude()
            .children(rows);
        let panel = div()
            .absolute()
            .left(px(MENU_LEFT))
            .top(px(TOP))
            .child(panel);
        Some(div().absolute().inset_0().child(beside).child(panel))
    }

    fn item(&self, open: &Open, item: Item, part: Div, cx: &mut Context<Self>) -> Div {
        let able = self.able(item, cx);
        part.flex_none()
            .rounded(px(6.))
            .when(!able, |s| s.text_color(rgb(DIM)))
            .when(able && open.at == Some(item), |s| s.bg(rgb(LIT)))
            .when(able, |s| s.cursor_pointer())
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                let able = this.able(item, cx);
                let at = able.then_some(item);
                if let Some(open) = &mut this.menu.0
                    && open.at != at
                {
                    open.at = at;
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.choose(item, window, cx);
                    cx.notify();
                }),
            )
    }

    fn entry(&self, open: &Open, item: Item, text: &str, cx: &mut Context<Self>) -> Div {
        let text = library::one_line(div()).flex_1().child(text.to_owned());
        let part = row().h(px(LINE)).px(px(9.)).gap(px(12.)).child(text);
        self.item(open, item, part, cx)
    }

    fn shortcut(&self, item: Item, keys: &str, cx: &gpui::App) -> Div {
        muted(keys).when(!self.able(item, cx), |s| s.text_color(rgb(DIM)))
    }

    fn key(
        &self,
        open: &Open,
        item: Item,
        icon: &'static str,
        hint: &str,
        cx: &mut Context<Self>,
    ) -> Div {
        let color = if self.able(item, cx) { TEXT } else { DIM };
        let part = row()
            .relative()
            .w(px(34.))
            .h(px(LINE))
            .justify_center()
            .child(symbol(icon, px(15.), color))
            .child(controls::full_label(
                div().absolute().inset_0(),
                hint.into(),
                hint,
            ));
        self.item(open, item, part, cx)
    }

    fn chip(&self, open: &Open, item: Item, text: String, cx: &mut Context<Self>) -> Div {
        let chosen = self.in_force(item);
        let part = row()
            .h(px(30.))
            .px(px(7.))
            .justify_center()
            .text_size(px(12.))
            .text_color(rgb(if chosen { BLUE } else { MUTED }))
            .when(chosen, |s| s.font_weight(FontWeight::SEMIBOLD))
            .child(text);
        self.item(open, item, part, cx)
    }

    fn rates(&self, open: &Open, rates: &Rates, cx: &mut Context<Self>) -> Div {
        let own = RATES.map(|hz| {
            self.chip(open, Item::Hertz(hz), hz.to_string(), cx)
                .flex_1()
        });
        let field = div().min_w_0().flex_1().rounded(px(6.)).bg(rgb(BG)).child(
            Input::new(&rates.input)
                .appearance(false)
                .text_size(px(12.)),
        );
        let apply = action("Apply", false, cx, Self::submit_simulation_hz);
        let note = if rates.invalid {
            let most = gemma::MAX_SIMULATION_HZ;
            muted(format!("Use a whole number from 1 to {most}.")).text_color(rgb(AMBER))
        } else {
            muted("Changing the rate restarts at 0 s.")
        };
        column()
            .px(px(9.))
            .pb(px(4.))
            .gap(px(6.))
            .child(row().gap(px(2.)).children(own))
            .child(row().gap(px(6.)).child(field).child(apply))
            .child(note)
    }

    fn time_trouble(&self) -> Option<(&'static str, String)> {
        let status = &self.worker.status;
        if let Some(fault) = &status.fault {
            Some(("Simulation stopped", fault.clone()))
        } else if self.worker.input_queue_full() {
            let reason = "Finishing accepted changes. Reset to restart.";
            Some(("Input queue full", reason.into()))
        } else if status.slow {
            let reason = format!("Runs at {:.2}× of {}×.", status.speed, status.rate);
            Some(("Simulation is slow", reason))
        } else {
            None
        }
    }

    fn warning(&self, cx: &mut Context<Self>) -> Option<Div> {
        let worker = &self.worker;
        let urgent = worker.status.fault.is_some() || worker.input_queue_full();
        let trouble = self.time_trouble().filter(|_| urgent);
        let reset = trouble.is_some().then(|| {
            action("Reset", false, cx, |this, _, _| {
                this.worker.queue(Edit::Transport(Command::Reset));
            })
        });
        let reload = || {
            let error = worker.reload_error.as_ref()?;
            let first = error.lines().next().unwrap_or_default();
            Some(("Code reload failed", first.to_owned()))
        };
        let project = || Some(("Project folder not found", worker.project_warning.clone()?));
        let (title, reason) = trouble.or_else(reload).or_else(project)?;
        Some(
            files::warning(title.to_owned(), reason)
                .children(reset.map(|reset| row().mt(px(4.)).justify_end().child(reset))),
        )
    }

    fn conversion_panel(&self, view: gpui::Size<Pixels>, cx: &mut Context<Self>) -> Div {
        let notes = self.conversion.iter().cloned();
        files::panel(400.)
            .child(
                row()
                    .justify_between()
                    .child(label("Workspace converted").text_size(px(15.)))
                    .child(action("Close", false, cx, |this, window, _| {
                        this.conversion.clear();
                        this.focus.focus(window);
                    })),
            )
            .child(
                column()
                    .gap(px(8.))
                    .id("conversion")
                    .max_h((view.height - px(205.)).max(px(80.)))
                    .overflow_y_scroll()
                    .children(notes.map(|note| div().flex_none().child(note))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_go_round_the_menu_and_skip_what_has_no_effect() {
        let lines = lines(false);
        let able = |item| item != Item::Step && item != Item::Travel(Way::Redo);
        let likely = |item| item == Item::Play || item == Item::Speed(1.);
        let walk = |mut at: Option<Item>, keys: &[&str]| {
            for key in keys {
                at = next(&lines, at, key, able, likely);
            }
            at.unwrap()
        };
        assert_eq!(walk(None, &["down"]), Item::Play);
        assert_eq!(walk(None, &["up"]), Item::File(File::SaveAs));
        assert_eq!(walk(None, &["up", "down"]), Item::Play);
        assert_eq!(walk(Some(Item::Play), &["right"]), Item::Play);
        assert_eq!(walk(Some(Item::Play), &["left", "left"]), Item::Reset);
        let fast = walk(Some(Item::Play), &["down", "right"]);
        assert_eq!(fast, Item::Speed(2.));
        let undo = Some(Item::Travel(Way::Undo));
        assert_eq!(walk(undo, &["down"]), Item::File(File::New));
        let redo = Some(Item::Travel(Way::Redo));
        assert_eq!(walk(redo, &["up"]), Item::Travel(Way::Undo));
    }
}
