use super::{
    palette::{
        ASH, CREAM, CREASE, FADED, FIELD_EDGE, GREEN, GROUND, INK, IVORY, MIST, ORANGE, PINK, RED,
        ROYAL, RULE, SKY, VIOLET, WHITE, YELLOW,
    },
    wall::{Escape, Way},
    *,
};
use crate::{
    editor::{
        Tabs,
        motion::{self, Glide},
        projects::has_words,
        tabs,
    },
    peers::Key,
    settings::{
        Kind, Section, Setting, Slide, Words,
        keys::{Chord, Place},
    },
};
use chords::Hears;
use facts::Facts;
use gpui::{App, BoxShadow, Entity, EventEmitter, FocusHandle, ScrollHandle};
use gpui_component::{
    input::{self, InputEvent, InputState},
    scroll::{Scrollbar, ScrollbarMode},
};
use serde_json::Value;
use std::{collections::HashSet, path::PathBuf};

mod chords;
mod facts;

const RAIL: f32 = 208.;
const SHEET: f32 = 572.;
const LEAST: f32 = 320.;
const LINE: f32 = 44.;
const TRACK: f32 = 148.;
const NUMBER: f32 = 66.;
const WIDE: f32 = 238.;
const CHIPS: f32 = 350.;
const MARGIN: f32 = 18.;
const GRIP: f32 = 16.;
const LATCH: [f32; 2] = [44., 24.];
const SLACK: f64 = 0.015;

pub(in crate::editor) struct Seeks(&'static Setting);

#[derive(Clone)]
enum Line {
    Set(&'static Setting),
    Guest(Key, String),
    Slowdowns,
    Downloads,
}

pub(in crate::editor) struct Dials {
    open: bool,
    slide: Glide,
    view: gpui::Size<Pixels>,
    search: Entity<InputState>,
    number: Entity<InputState>,
    typed: Option<&'static Setting>,
    grip: Option<(&'static Setting, Slide)>,
    held: Option<(&'static str, f64)>,
    mark: Option<String>,
    unfolded: Option<&'static str>,
    chip: Option<usize>,
    hears: Option<Hears>,
    devices: [Vec<String>; 2],
    meter: Option<gemma::sound::Meter>,
    level: f32,
    facts: Facts,
    sure: Option<String>,
    failed: Option<(String, String)>,
    scroll: ScrollHandle,
    scale: f32,
    tracks: HashMap<&'static str, Gap>,
    lines: HashMap<String, Gap>,
    heads: HashMap<&'static str, Gap>,
    list: Gap,
    before: Option<Words>,
    left: Option<FocusHandle>,
}

fn tint(section: Section) -> u32 {
    match section {
        Section::Canvas => SKY,
        Section::Interface => PINK,
        Section::Sound => VIOLET,
        Section::Projects => YELLOW,
        Section::Code => ORANGE,
        Section::Ai => GREEN,
        Section::Network => ROYAL,
        Section::Storage => RED,
        Section::Shortcuts => CREAM,
    }
}

impl Line {
    fn all(facts: &Facts) -> Vec<Self> {
        let mut lines = vec![];
        for setting in settings::all() {
            lines.push(Self::Set(setting));
            match setting.key {
                "computer_name" => {
                    let guests = facts.guests.iter().cloned();
                    lines.extend(guests.map(|(key, name)| Self::Guest(key, name)));
                }
                "record_slowdowns" => lines.push(Self::Slowdowns),
                "downloads_folder" => lines.push(Self::Downloads),
                _ => {}
            }
        }
        lines
    }

    fn key(&self) -> String {
        match self {
            Self::Set(setting) => setting.key.into(),
            Self::Guest(key, _) => key.to_string(),
            Self::Slowdowns => "slowdowns".into(),
            Self::Downloads => "downloads".into(),
        }
    }

    fn section(&self) -> Section {
        match self {
            Self::Set(setting) => setting.section,
            Self::Guest(..) => Section::Network,
            Self::Slowdowns | Self::Downloads => Section::Storage,
        }
    }

    fn place(&self) -> Option<Place> {
        match self {
            Self::Set(setting) => setting.place(),
            _ => None,
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::Set(setting) => setting.name,
            Self::Guest(_, name) => name,
            Self::Slowdowns => "Slowdown records",
            Self::Downloads => "Downloaded models and files",
        }
    }

    fn note(&self) -> &'static str {
        match self {
            Self::Set(setting) => setting.note,
            Self::Guest(..) => "May send projects to this computer.",
            Self::Slowdowns => "",
            Self::Downloads => "Downloaded again when a project needs them.",
        }
    }

    fn also(&self) -> &'static str {
        match self {
            Self::Set(setting) => setting.also,
            Self::Guest(..) => "",
            Self::Slowdowns => "slow moments kept empty",
            Self::Downloads => "kept loaded empty",
        }
    }

    fn found(&self, query: &str) -> bool {
        if let Self::Set(setting) = self
            && setting.place().is_some()
            && let Some(wanted) = Chord::typed(query)
        {
            return setting.chords().iter().any(|chord| chord.like(&wanted));
        }
        let choices = match self {
            Self::Set(Setting {
                kind: Kind::Choice(choices),
                ..
            }) => choices.join(" "),
            Self::Set(setting) if setting.place().is_some() => setting.says(&setting.value()),
            _ => String::new(),
        };
        let place = self.place().map_or("", Place::title);
        let title = self.section().title();
        let texts = [
            self.name(),
            self.note(),
            self.also(),
            title,
            place,
            &choices,
        ];
        has_words(query, &texts.map(str::to_lowercase))
    }
}

impl EventEmitter<Seeks> for Dials {}

impl Dials {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let [search, number] = [(); 2].map(|()| cx.new(|cx| line_input(window, cx)));
        on_change(&search, window, cx, |this, _, cx| {
            this.mark = None;
            this.fold();
            this.scroll.set_offset(Pos::default());
            cx.notify();
        });
        cx.subscribe_in(&number, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::Blur) {
                this.take_number(window, cx);
            }
        })
        .detach();
        let gaps = || settings::all().map(|it| (it.key, Gap::default()));
        let heads = Section::ALL.iter().map(|it| (it.title(), Gap::default()));
        Self {
            open: false,
            slide: Glide::rest(0.),
            view: Default::default(),
            search,
            number,
            typed: None,
            grip: None,
            held: None,
            mark: None,
            unfolded: None,
            chip: None,
            hears: None,
            devices: Default::default(),
            meter: None,
            level: 0.,
            facts: Facts::default(),
            sure: None,
            failed: None,
            scroll: ScrollHandle::new(),
            scale: window.scale_factor(),
            tracks: gaps().collect(),
            lines: Default::default(),
            heads: heads.collect(),
            list: Gap::default(),
            before: None,
            left: None,
        }
    }

    fn turn(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open = open;
        let goal = f32::from(open);
        self.slide.go(goal, motion::TRAVEL, Instant::now());
        (self.typed, self.grip, self.mark) = (None, None, None);
        (self.chip, self.hears) = (None, None);
        (self.sure, self.failed) = (None, None);
        self.fold();
        if open {
            self.learn(cx);
            self.scale = window.scale_factor();
            self.before = None;
            self.left = window.focused(cx);
            self.scroll.set_offset(Pos::default());
            self.search.update(cx, |search, cx| {
                search.set_value("", window, cx);
                search.focus(window, cx);
            });
        } else if let Some(left) = self.left.take() {
            left.focus(window, cx);
        }
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.turn(false, window, cx);
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().to_lowercase()
    }

    fn shown(&self, cx: &App) -> Vec<Line> {
        let query = self.query(cx);
        let all = Line::all(&self.facts).into_iter();
        all.filter(|line| line.found(&query)).collect()
    }

    fn marked(&self, cx: &App) -> Option<Line> {
        let mark = self.mark.as_ref()?;
        let mut shown = self.shown(cx).into_iter();
        shown.find(|line| line.key() == *mark)
    }

    fn reveal(&self, gap: &Gap, top: bool) {
        let (line, list) = (gap.get(), self.list.get());
        let mut offset = self.scroll.offset();
        if top || line.top() < list.top() {
            offset.y -= line.top() - list.top() - px(if top { 0. } else { SECTION });
        } else if line.bottom() > list.bottom() {
            offset.y -= line.bottom() - list.bottom() + px(SECTION);
        }
        offset.y = offset.y.clamp(-self.scroll.max_offset().y, px(0.));
        self.scroll.set_offset(offset);
    }

    fn stay(&mut self, shown: &[Line], window: &mut Window, cx: &mut Context<Self>) {
        let scale = window.scale_factor();
        let by = std::mem::replace(&mut self.scale, scale) / scale;
        if by == 1. {
            return;
        }
        let gaps = || shown.iter().filter_map(|line| self.lines.get(&line.key()));
        let marked = self.mark.as_ref().and_then(|key| self.lines.get(key));
        let pointer = window.mouse_position().y / by;
        let under = || gaps().find(|gap| (gap.get().top()..gap.get().bottom()).contains(&pointer));
        let Some(gap) = marked.or_else(under).cloned() else {
            return;
        };
        let at = match marked {
            Some(_) => gap.get().center().y,
            None => pointer,
        };
        let mut offset = self.scroll.offset();
        offset.y = (offset.y + at * (by - 1.)).min(px(0.));
        self.scroll.set_offset(offset);
        cx.on_next_frame(window, move |this, _, cx| {
            this.reveal(&gap, false);
            cx.notify();
        });
    }

    fn step(&mut self, way: Way, window: &mut Window, cx: &mut Context<Self>) {
        if self.typed.is_some() {
            self.take_number(window, cx);
        }
        let shown = self.shown(cx);
        let at = shown.iter().position(|it| Some(it.key()) == self.mark);
        let next = match (way, at) {
            (Way::Up | Way::Back, None | Some(0)) => None,
            (Way::Up | Way::Back, Some(at)) => Some(at - 1),
            (_, at) => Some(at.map_or(0, |at| at + 1).min(shown.len().saturating_sub(1))),
        };
        self.mark = next.and_then(|at| shown.get(at)).map(Line::key);
        self.chip = None;
        match self.mark.as_ref().and_then(|key| self.lines.get(key)) {
            Some(gap) => self.reveal(gap, false),
            None => self.scroll.set_offset(Pos::default()),
        }
        cx.notify();
    }

    fn put(&mut self, setting: &'static Setting, value: impl Into<Value>, cx: &mut Context<Self>) {
        (self.before, self.sure) = (None, None);
        settings::set(setting.key, value, cx);
        cx.notify();
    }

    fn nudge(&mut self, setting: &'static Setting, by: i32, cx: &mut Context<Self>) {
        let now = setting.value();
        match setting.kind {
            Kind::Switch => self.put(setting, by > 0, cx),
            Kind::Choice(choices) => {
                let at = choices.iter().position(|choice| now == *choice);
                let at = at.unwrap_or_default().saturating_add_signed(by as isize);
                self.put(setting, choices[at.min(choices.len() - 1)], cx);
            }
            Kind::Slide(slide) => {
                let value = now.as_f64().unwrap_or_default() + slide.step * f64::from(by);
                self.put(setting, slide.fit(value), cx);
            }
            Kind::Output | Kind::Input => {
                let names = self.names(setting);
                let at = names.iter().position(|name| now == name.as_str());
                let at = at.unwrap_or_default().saturating_add_signed(by as isize);
                let name = names[at.min(names.len() - 1)].clone();
                self.put(setting, name, cx);
            }
            Kind::Keys(_) => {
                let at = self.chip_at(setting).saturating_add_signed(by as isize);
                self.chip = Some(at.min(setting.chords().len()));
                cx.notify();
            }
            Kind::Folder(_) | Kind::Text(_) => {}
        }
    }

    fn names(&self, setting: &Setting) -> Vec<String> {
        let named = &self.devices[usize::from(matches!(setting.kind, Kind::Input))];
        let own = setting.value().as_str().unwrap_or_default().to_owned();
        let gone = Some(own).filter(|own| !own.is_empty() && !named.contains(own));
        let usual = std::iter::once(String::new());
        usual.chain(named.iter().cloned()).chain(gone).collect()
    }

    fn press(&mut self, setting: &'static Setting, window: &mut Window, cx: &mut Context<Self>) {
        let now = setting.value();
        match setting.kind {
            Kind::Switch => self.put(setting, now != true, cx),
            Kind::Choice(choices) => {
                let at = choices.iter().position(|choice| now == *choice);
                let at = at.map_or(0, |at| (at + 1) % choices.len());
                self.put(setting, choices[at], cx);
            }
            Kind::Slide(_) | Kind::Text(_) => self.type_number(setting, window, cx),
            Kind::Output | Kind::Input => self.unfold(setting, cx),
            Kind::Folder(_) => cx.emit(Seeks(setting)),
            Kind::Keys(_) => self.listen(setting, self.chip_at(setting), None, cx),
        }
    }

    fn type_number(
        &mut self,
        setting: &'static Setting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = setting.says(&setting.value());
        let text = match setting.kind {
            Kind::Slide(slide) => text.trim_end_matches(slide.unit).trim().to_owned(),
            Kind::Text(usual) if text.is_empty() => usual(),
            _ => text,
        };
        (self.typed, self.mark) = (Some(setting), Some(setting.key.to_owned()));
        self.number.update(cx, |line, cx| {
            line.set_value(text, window, cx);
            line.focus(window, cx);
            line.select_all(window, cx);
        });
        cx.notify();
    }

    fn take_number(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(setting) = self.typed.take() else {
            return;
        };
        if let Kind::Slide(slide) = setting.kind
            && let Some(value) = slide.read(&self.number.read(cx).value())
            && setting.value().as_f64() != Some(value)
        {
            self.put(setting, value, cx);
        }
        if let Kind::Text(usual) = setting.kind {
            let text = self.number.read(cx).value().trim().to_owned();
            let text = if text == usual() { String::new() } else { text };
            if setting.value() != text.as_str() {
                self.put(setting, text, cx);
            }
        }
        if self.open {
            self.search.update(cx, |line, cx| line.focus(window, cx));
        }
        cx.notify();
    }

    fn pull(&mut self, at: Pos, cx: &mut Context<Self>) {
        let Some((setting, slide)) = self.grip else {
            return;
        };
        let track = self.tracks[setting.key].get();
        let (left, room) = (track.left() + px(GRIP / 2.), track.size.width - px(GRIP));
        let share = f64::from((at.x - left) / room.max(px(1.)));
        let usual = setting.factory().as_f64().unwrap_or_default();
        let value = if (share - slide.share(usual)).abs() < SLACK {
            usual
        } else {
            slide.at(share)
        };
        if slide.late {
            self.held = Some((setting.key, value));
            cx.notify();
        } else if setting.value().as_f64() != Some(value) {
            self.put(setting, value, cx);
        }
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        let grip = self.grip.take();
        if let Some(((setting, _), (_, value))) = grip.zip(self.held.take()) {
            self.put(setting, value, cx);
        }
        cx.notify();
    }

    fn all_back(&mut self, cx: &mut Context<Self>) {
        let undo = self.before.take();
        if undo.is_none() {
            self.before = Some(settings::kept());
        }
        settings::restore(&undo.unwrap_or_default(), cx);
        cx.notify();
    }

    fn key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let held = e.keystroke.modifiers;
        if held.control || held.alt || held.platform {
            return;
        }
        let marked = self.marked(cx).filter(|_| self.typed.is_none());
        match (e.keystroke.key.as_str(), marked) {
            ("escape", _) if self.typed.is_some() => {
                self.typed = None;
                self.search.update(cx, |line, cx| line.focus(window, cx));
            }
            ("escape", _) if self.unfolded.is_some() => self.fold(),
            ("escape", Some(_)) => self.mark = None,
            ("escape", None) => match Escape::of(&self.search, e.is_held, cx) {
                Escape::Stay => {}
                Escape::Clear => self.clear(window, cx),
                Escape::Close => self.close(window, cx),
            },
            ("enter", _) if self.typed.is_some() => self.take_number(window, cx),
            (key @ ("enter" | "space"), Some(line)) if !e.is_held => match line {
                Line::Set(setting) if setting.place().is_some() => {
                    self.listen(setting, self.chip_at(setting), Some(key), cx);
                }
                Line::Set(setting) => self.press(setting, window, cx),
                line => self.act(line, cx),
            },
            _ => return,
        }
        cx.stop_propagation();
        window.prevent_default();
        cx.notify();
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |line, cx| line.set_value("", window, cx));
        self.mark = None;
        cx.notify();
    }

    fn choice(
        &self,
        setting: &'static Setting,
        choices: &'static [&'static str],
        cx: &Context<Self>,
    ) -> Div {
        let now = setting.value();
        let parts = choices.iter().map(|choice| {
            let on = now == *choice;
            row()
                .h_full()
                .px(px(FORM_GAP))
                .rounded(px(CONTROL_RADIUS))
                .child(bold(*choice, SAYING))
                .cursor_pointer()
                .when(on, |s| s.bg(rgb(INK)).text_color(rgb(CREAM)))
                .when(!on, |s| s.hover(|s| s.bg(rgb(CREASE))))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.put(setting, *choice, cx);
                    }),
                )
        });
        row()
            .relative()
            .flex_none()
            .h(px(PRESS))
            .rounded(px(CONTROL_RADIUS))
            .bg(rgb(IVORY))
            .child(outline(CONTROL_RADIUS, FIELD_EDGE))
            .children(parts)
    }

    fn latch(&self, setting: &'static Setting, cx: &Context<Self>) -> Div {
        let on = setting.value() == true;
        let [wide, high] = LATCH;
        let inset = 3.;
        let knob = high - 2. * inset;
        div()
            .relative()
            .flex_none()
            .w(px(wide))
            .h(px(high))
            .rounded_full()
            .bg(rgb(if on { GREEN } else { FIELD_EDGE }))
            .cursor_pointer()
            .child(
                div()
                    .absolute()
                    .top(px(inset))
                    .left(px(if on { wide - knob - inset } else { inset }))
                    .size(px(knob))
                    .rounded_full()
                    .bg(rgb(IVORY)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.press(setting, window, cx);
                }),
            )
    }

    fn slider(&self, setting: &'static Setting, slide: Slide, cx: &Context<Self>) -> Div {
        let held = self.held.filter(|held| held.0 == setting.key);
        let value = held.map(|held| held.1).or_else(|| setting.value().as_f64());
        let value = value.unwrap_or_default();
        let share = slide.share(value) as f32;
        let along = share * (TRACK - GRIP);
        let bar = |wide: f32, color: u32| {
            div()
                .absolute()
                .top(px(PRESS / 2. - 2.))
                .left_0()
                .w(px(wide))
                .h(px(4.))
                .rounded_full()
                .bg(rgb(color))
        };
        let knob = div()
            .absolute()
            .top(px((PRESS - GRIP) / 2.))
            .left(px(along))
            .size(px(GRIP))
            .rounded_full()
            .bg(rgb(INK));
        let track = div()
            .relative()
            .flex_none()
            .w(px(TRACK))
            .h(px(PRESS))
            .cursor_pointer()
            .child(bar::measured(self.tracks[setting.key].clone()))
            .child(bar(TRACK, ASH))
            .child(bar(along + GRIP / 2., INK))
            .child(knob)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.take_number(window, cx);
                    (this.grip, this.mark) = (Some((setting, slide)), None);
                    this.pull(e.position, cx);
                }),
            );
        let types = self.typed.is_some_and(|typed| typed.key == setting.key);
        let number = row()
            .relative()
            .flex_none()
            .justify_end()
            .w(px(NUMBER))
            .h(px(PRESS))
            .px(px(SPACE))
            .rounded(px(CONTROL_RADIUS))
            .bg(rgb(IVORY))
            .child(outline(CONTROL_RADIUS, FIELD_EDGE));
        let number = if types {
            number
                .child(focus_ring(CONTROL_RADIUS, None))
                .child(entry_text(&self.number, "", true, cx))
        } else {
            number
                .cursor(CursorStyle::IBeam)
                .child(bold(slide.says(value), SAYING))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        window.prevent_default();
                        this.take_number(window, cx);
                        this.type_number(setting, window, cx);
                    }),
                )
        };
        row().flex_none().gap(px(PAD)).child(track).child(number)
    }

    fn place(&self, setting: &'static Setting, usual: Option<PathBuf>, cx: &Context<Self>) -> Div {
        let own = setting.value().as_str().unwrap_or_default().to_owned();
        let path = settings::folder(&own).or(usual).unwrap_or_default();
        let home = dirs::home_dir();
        let inner = home.and_then(|home| path.strip_prefix(home).ok().map(PathBuf::from));
        let shown = inner.unwrap_or(path).to_string_lossy().into_owned();
        self.wide_button(shown, "folder.svg", setting, cx)
    }

    fn wide_button(
        &self,
        text: String,
        icon: &'static str,
        setting: &'static Setting,
        cx: &Context<Self>,
    ) -> Div {
        row()
            .relative()
            .flex_none()
            .h(px(PRESS))
            .max_w(px(WIDE))
            .px(px(PAD))
            .gap(px(SPACE))
            .rounded(px(CONTROL_RADIUS))
            .bg(rgb(IVORY))
            .hover(|s| s.bg(rgb(CREASE)))
            .cursor_pointer()
            .child(outline(CONTROL_RADIUS, FIELD_EDGE))
            .child(one_line(bold(text, SAYING)))
            .child(symbol(icon, px(12.), INK))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    this.take_number(window, cx);
                    this.press(setting, window, cx);
                    cx.notify();
                }),
            )
    }

    fn words(&self, setting: &'static Setting, usual: fn() -> String, cx: &Context<Self>) -> Div {
        let own = setting.value().as_str().unwrap_or_default().to_owned();
        let types = self.typed.is_some_and(|typed| typed.key == setting.key);
        let field = row()
            .relative()
            .flex_none()
            .w(px(WIDE))
            .h(px(PRESS))
            .px(px(PAD))
            .rounded(px(CONTROL_RADIUS))
            .bg(rgb(IVORY))
            .child(outline(CONTROL_RADIUS, FIELD_EDGE));
        if types {
            return field
                .child(focus_ring(CONTROL_RADIUS, None))
                .child(entry_text(&self.number, "", true, cx));
        }
        let text = if own.is_empty() { usual() } else { own };
        field
            .cursor(CursorStyle::IBeam)
            .child(one_line(bold(text, SAYING)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    this.take_number(window, cx);
                    this.type_number(setting, window, cx);
                }),
            )
    }

    fn device(&self, setting: &'static Setting, cx: &Context<Self>) -> Div {
        let open = self.unfolded == Some(setting.key);
        let icon = if open { "up.svg" } else { "down.svg" };
        self.wide_button(setting.says(&setting.value()), icon, setting, cx)
    }

    fn device_list(&self, setting: &'static Setting, cx: &Context<Self>) -> Div {
        let now = setting.value();
        let rows = self.names(setting).into_iter().map(|name| {
            let on = now == name.as_str();
            let shown = if name.is_empty() {
                settings::SYSTEM.to_owned()
            } else {
                name.clone()
            };
            row()
                .h(px(PRESS))
                .px(px(PAD))
                .rounded(px(CONTROL_RADIUS))
                .cursor_pointer()
                .when(on, |s| s.bg(rgb(INK)).text_color(rgb(CREAM)))
                .when(!on, |s| s.hover(|s| s.bg(rgb(CREASE))))
                .child(one_line(bold(shown, SAYING)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.put(setting, name.clone(), cx);
                    }),
                )
        });
        let meter = matches!(setting.kind, Kind::Input).then(|| {
            let level = self.level.sqrt().min(1.);
            let hears = self.meter.as_ref().is_some_and(gemma::sound::Meter::hears);
            let bar = div()
                .relative()
                .flex_1()
                .h(px(8.))
                .rounded_full()
                .bg(rgb(ASH))
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(level))
                        .rounded_full()
                        .bg(rgb(if level > 0.95 { RED } else { GREEN })),
                );
            let words = if hears {
                "Say something"
            } else {
                "No sound comes in"
            };
            row()
                .px(px(PAD))
                .h(px(PRESS))
                .gap(px(PAD))
                .child(said(words).flex_none())
                .child(bar)
        });
        column()
            .relative()
            .w_full()
            .p(px(TIGHT))
            .rounded(px(CONTROL_RADIUS))
            .bg(rgb(IVORY))
            .child(outline(CONTROL_RADIUS, FIELD_EDGE))
            .children(rows)
            .children(meter)
    }

    fn amount(&self, line: &Line, size: Option<u64>, cx: &Context<Self>) -> Div {
        let text = match size {
            None => "…".into(),
            Some(0) => "Empty".into(),
            Some(size) => crate::editor::amount(size),
        };
        let sure = self.sure == Some(line.key());
        let own = line.clone();
        let word = if sure { "Really clear?" } else { "Clear" };
        let clear = size.is_some_and(|size| size > 0).then(|| {
            let press = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                this.act(own.clone(), cx);
            };
            quiet_button(word, cx, press)
                .h(px(PRESS))
                .bg(rgb(if sure { ORANGE } else { IVORY }))
                .child(outline(CONTROL_RADIUS, FIELD_EDGE))
        });
        row()
            .flex_none()
            .h(px(PRESS))
            .gap(px(PAD))
            .child(said(text))
            .children(clear)
    }

    fn control(&self, line: &Line, cx: &Context<Self>) -> Div {
        let setting = match line {
            Line::Set(setting) => setting,
            Line::Slowdowns => return self.amount(line, self.facts.slowdowns, cx),
            Line::Downloads => return self.amount(line, self.facts.downloads, cx),
            Line::Guest(..) => {
                let own = line.clone();
                let press = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                    this.act(own.clone(), cx);
                };
                return quiet_button("Forget", cx, press)
                    .relative()
                    .flex_none()
                    .h(px(PRESS))
                    .bg(rgb(IVORY))
                    .child(outline(CONTROL_RADIUS, FIELD_EDGE));
            }
        };
        match setting.kind {
            Kind::Switch => self.latch(setting, cx),
            Kind::Choice(choices) => self.choice(setting, choices, cx),
            Kind::Slide(slide) => self.slider(setting, slide, cx),
            Kind::Folder(usual) => self.place(setting, usual(), cx),
            Kind::Text(usual) => self.words(setting, usual, cx),
            Kind::Output | Kind::Input => self.device(setting, cx),
            Kind::Keys(_) => self.chords(setting, cx),
        }
    }

    fn trouble(&self, line: &Line) -> Option<String> {
        if let Some((_, why)) = self.failed.as_ref().filter(|it| it.0 == line.key()) {
            return Some(why.clone());
        }
        let Line::Set(setting) = line else {
            return None;
        };
        let clash = self.clash(setting);
        clash.or_else(|| self.lack(setting).map(str::to_owned))
    }

    fn lack(&self, setting: &Setting) -> Option<&'static str> {
        let own = setting.value();
        let own = own.as_str().filter(|own| !own.is_empty())?.to_owned();
        let input = usize::from(matches!(setting.kind, Kind::Input));
        match setting.kind {
            Kind::Folder(_) if self.facts.gone.contains(&setting.key) => {
                Some("This folder is not there right now.")
            }
            Kind::Output | Kind::Input
                if self.facts.known && !self.devices[input].contains(&own) =>
            {
                Some("Not connected. Gemma uses the system default for now.")
            }
            _ => None,
        }
    }

    fn line(&self, line: &Line, cx: &Context<Self>) -> Div {
        let key = line.key();
        let marked = self.mark.as_ref() == Some(&key);
        let own = match line {
            Line::Set(setting) => Some(*setting),
            _ => None,
        };
        let changed = own.filter(|setting| setting.changed());
        let back = changed.map(|setting| {
            let usual = match setting.kind {
                Kind::Switch | Kind::Choice(_) | Kind::Slide(_) => {
                    format!("Reset to {}", setting.says(&setting.factory()))
                }
                Kind::Keys(_) if setting.factory().as_array().is_some_and(|it| it.len() < 2) => {
                    format!("Reset to {}", setting.says(&setting.factory()))
                }
                _ => "Reset".into(),
            };
            let press = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                this.put(setting, Value::Null, cx);
            };
            quiet_button(usual, cx, press)
                .h(px(PRESS - 4.))
                .px(px(SPACE))
                .ml(px(-SPACE))
                .text_color(rgb(FADED))
        });
        let changed = changed.is_some();
        let name = row()
            .relative()
            .when(changed, |s| {
                s.child(dot(RED).size(px(7.)).absolute().left(px(-15.)))
                    .font_weight(FontWeight::BOLD)
            })
            .child(line.name().to_owned());
        let name = row()
            .flex_wrap()
            .min_h(px(PRESS))
            .gap_x(px(TIGHT + SPACE))
            .child(name)
            .children(back);
        let note = match self.trouble(line) {
            Some(trouble) => Some(complaint(&trouble)),
            None => (!line.note().is_empty()).then(|| said(line.note())),
        };
        let list = own.filter(|setting| self.unfolded == Some(setting.key));
        let gap = self.lines.get(&key).cloned();
        row()
            .relative()
            .flex_wrap()
            .justify_between()
            .items_start()
            .min_h(px(LINE))
            .py(px(SPACE))
            .gap_x(px(INSET))
            .gap_y(px(SMALL_GAP))
            .children(gap.map(bar::measured))
            .when(marked, |s| {
                s.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(px(-MARGIN))
                        .right(px(-MARGIN))
                        .rounded(px(CONTROL_RADIUS))
                        .bg(rgb(CREASE))
                        .child(focus_ring(CONTROL_RADIUS - TIGHT, None)),
                )
            })
            .child(
                column()
                    .relative()
                    .flex_1()
                    .min_w(px(150.))
                    .child(name)
                    .children(note.map(|note| note.mt(px(-2.)))),
            )
            .child(self.control(line, cx))
            .children(list.map(|setting| self.device_list(setting, cx)))
            .children(own.and_then(|setting| self.ask_clash(setting, cx)))
    }

    fn head(&self, section: Section) -> Div {
        row()
            .gap(px(PAD))
            .pt(px(INSET))
            .pb(px(TIGHT))
            .child(bar::measured(self.heads[section.title()].clone()))
            .relative()
            .child(headline(section.title()).flex_none())
            .child(div().flex_1().h(px(1.)).bg(rgb(RULE)))
    }

    fn rail(&self, shown: &[Line], cx: &Context<Self>) -> Div {
        let list = self.list.get();
        let here = |section: &&Section| {
            let gap = self.heads[section.title()].get();
            gap.top() <= list.top() + px(SECTION)
        };
        let has = |section: &Section| shown.iter().any(|it| it.section() == *section);
        let sections = || Section::ALL.iter().filter(|section| has(section));
        let bottom = -self.scroll.offset().y >= self.scroll.max_offset().y - px(1.);
        let scrolls = self.scroll.max_offset().y > px(1.);
        let on = match bottom && scrolls {
            true => sections().next_back(),
            false => sections().rfind(here).or_else(|| sections().next()),
        };
        let entries = Section::ALL.iter().map(|section| {
            let (on, has) = (on == Some(section), has(section));
            let face = tint(*section);
            let gap = self.heads[section.title()].clone();
            row()
                .flex_none()
                .h(px(ENTRY_HEIGHT))
                .px(px(PAD))
                .gap(px(SPACE))
                .rounded(px(CONTROL_RADIUS))
                .font_family(fonts::TITLE)
                .text_size(px(HEADING))
                .font_weight(if on {
                    FontWeight::BOLD
                } else {
                    FontWeight::MEDIUM
                })
                .when(!on, |s| {
                    let mark = div().flex_none().size(px(11.)).rounded(px(2.5));
                    s.child(mark.bg(rgb(face)).border_1().border_color(rgb(MIST)))
                        .text_color(rgb(if has { palette::CHALK } else { MIST }))
                })
                .when(on, |s| {
                    s.bg(rgb(face)).text_color(rgb(palette::band_ink(face)))
                })
                .when(has && !on, |s| s.hover(|s| s.text_color(rgb(WHITE))))
                .child(one_line(div()).child(section.title()))
                .when(has, |s| {
                    s.cursor_pointer().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.mark = None;
                            this.reveal(&gap, true);
                            cx.notify();
                        }),
                    )
                })
        });
        column()
            .flex_none()
            .w(px(RAIL))
            .pt(px(72.))
            .px(px(PAD))
            .gap(px(TIGHT))
            .children(entries)
    }

    fn troubles(&self, cx: &Context<Self>) -> Option<Div> {
        let (trouble, strange) = (settings::trouble(), settings::strange());
        let words = match (trouble, strange.is_empty()) {
            (Some(trouble), _) => trouble,
            (None, true) => return None,
            (None, false) => {
                let named = strange.iter().map(|key| match settings::find(key) {
                    Some(setting) => format!("“{}”", setting.name),
                    None => key.clone(),
                });
                let named = named.collect::<Vec<_>>().join(", ");
                format!("Gemma can't use what the file says about {named}.")
            }
        };
        let show = quiet_button("Show the file", cx, |_, _, cx| {
            if let Some(file) = settings::file() {
                cx.reveal_path(&file);
            }
        });
        let drop = (!strange.is_empty() && settings::trouble().is_none()).then(|| {
            quiet_button("Remove them", cx, |_: &mut Self, _, cx| {
                settings::drop_strange(cx);
            })
        });
        let buttons = row().gap(px(SPACE)).child(show).children(drop);
        Some(
            column()
                .mt(px(PAD))
                .p(px(PAD))
                .gap(px(SPACE))
                .rounded(px(CONTROL_RADIUS))
                .bg(rgb(IVORY))
                .child(outline(CONTROL_RADIUS, RED))
                .relative()
                .child(complaint(&words))
                .child(buttons),
        )
    }

    fn foot(&self, cx: &Context<Self>) -> Option<Div> {
        let changed = settings::all().any(Setting::changed);
        let text = match (&self.before, changed) {
            (Some(_), _) => "Undo",
            (None, true) => "Reset all settings",
            _ => return None,
        };
        let press = |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| this.all_back(cx);
        let words = self
            .before
            .as_ref()
            .map(|_| said("All settings are reset."));
        let line = row().mt(px(SECTION)).gap(px(PAD));
        Some(line.children(words).child(button(text, CREASE, cx, press)))
    }

    fn sheet(&self, shown: &[Line], wide: f32, cx: &mut Context<Self>) -> Div {
        let mut list = column().px(px(SECTION)).pb(px(SECTION));
        list = list.children(self.troubles(cx));
        let searching = !self.query(cx).is_empty();
        for section in Section::ALL {
            let own: Vec<_> = shown.iter().filter(|it| it.section() == *section).collect();
            if !own.is_empty() {
                list = list.child(self.head(*section));
                let mut place = None;
                for line in own {
                    if line.place() != place {
                        place = line.place();
                        let title = place.map_or("", Place::title);
                        list = list.child(aside(title).pt(px(PAD)).pb(px(TIGHT)));
                    }
                    list = list.child(self.line(line, cx));
                }
            }
        }
        if shown.is_empty() {
            list = list.child(aside("No setting found.").mt(px(SECTION)));
        }
        if !searching {
            list = list.children(self.foot(cx));
        }
        let close = icon_button("close.svg", 12., INK, cx, Self::close);
        let top = row()
            .flex_none()
            .gap(px(SPACE))
            .px(px(INSET))
            .pt(px(INSET))
            .pb(px(SPACE))
            .child(search(
                &self.search,
                "Search settings",
                self.typed.is_none(),
                Self::clear,
                cx,
            ))
            .child(close);
        let bar = Scrollbar::vertical(&self.scroll).mode(ScrollbarMode::Scrolling);
        column()
            .flex_none()
            .w(px(wide))
            .h_full()
            .rounded_t(px(SHEET_RADIUS))
            .bg(rgb(CREAM))
            .child(top)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(bar::measured(self.list.clone()))
                    .child(
                        div()
                            .id("settings-list")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(list),
                    )
                    .child(div().absolute().inset_0().child(bar)),
            )
    }
}

impl Render for Dials {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let out = self.slide.at(now).clamp(0., 1.);
        if self.slide.moving(now) {
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        if !self.open && out <= 0. {
            return div();
        }
        let view = f32::from(self.view.width);
        let rails = view >= RAIL + SHEET + PAGE_MARGIN;
        let sheet = if rails {
            SHEET
        } else {
            SHEET.min(view.max(LEAST))
        };
        let margin = if rails { SPACE } else { 0. };
        let wide = sheet + margin + if rails { RAIL } else { 0. };
        let shown = self.shown(cx);
        for line in &shown {
            self.lines.entry(line.key()).or_default();
        }
        self.stay(&shown, window, cx);
        if let Some(meter) = &mut self.meter {
            self.level = meter.level();
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
        let marked = self.marked(cx).filter(|_| self.typed.is_none());
        let nudged = marked.and_then(|line| match line {
            Line::Set(setting) => Some(setting),
            _ => None,
        });
        let drags = self.grip.is_some().then(|| {
            let panel = cx.entity().downgrade();
            canvas(
                |_, _, _| (),
                move |_, (), window, _| {
                    let moved = panel.clone();
                    window.on_mouse_event(move |e: &MouseMoveEvent, _, _, cx| {
                        let _ = moved.update(cx, |this, cx| this.pull(e.position, cx));
                    });
                    window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                        let _ = panel.update(cx, |this, cx| this.let_go(cx));
                    });
                },
            )
            .absolute()
        });
        row()
            .items_stretch()
            .absolute()
            .top(px(tabs::head(cx)))
            .bottom_0()
            .left(px(view - wide * out))
            .w(px(wide))
            .pt(px(SPACE))
            .bg(rgb(GROUND))
            .shadow(vec![
                BoxShadow::new(px(-4.), px(0.), gpui::Hsla::from(rgb(INK)).opacity(0.25))
                    .blur_radius(px(14.)),
            ])
            .text_color(rgb(INK))
            .font_family(fonts::TITLE)
            .text_size(px(15.))
            .occlude()
            .accept_kept_input()
            .key_context("Settings")
            .capture_action::<input::MoveUp>(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.step(Way::Up, window, cx);
            }))
            .capture_action::<input::MoveDown>(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.step(Way::Down, window, cx);
            }))
            .capture_action::<input::IndentInline>(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.step(Way::On, window, cx);
            }))
            .capture_action::<input::OutdentInline>(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.step(Way::Back, window, cx);
            }))
            .when_some(nudged, |s, setting| {
                let back = move |this: &mut Self, cx: &mut Context<Self>| {
                    cx.stop_propagation();
                    this.erase(setting, cx);
                };
                s.capture_action::<input::MoveLeft>(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.nudge(setting, -1, cx);
                }))
                .capture_action::<input::MoveRight>(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.nudge(setting, 1, cx);
                }))
                .capture_action::<input::Backspace>(
                    cx.listener(move |this, _, _, cx| back(this, cx)),
                )
                .capture_action::<input::Delete>(cx.listener(move |this, _, _, cx| back(this, cx)))
            })
            .capture_key_down(cx.listener(Self::key))
            .capture_key_up(cx.listener(|this, e: &KeyUpEvent, _, _| this.let_up(&e.keystroke.key)))
            .capture_any_mouse_down(cx.listener(|this, _, _, cx| {
                if this.hears.take().is_some() {
                    cx.notify();
                }
            }))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                if this.hears.take().is_some() {
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.take_number(window, cx);
                    window.prevent_default();
                    this.search.update(cx, |line, cx| line.focus(window, cx));
                }),
            )
            .children(rails.then(|| self.rail(&shown, cx)))
            .child(self.sheet(&shown, sheet, cx))
            .children(drags)
    }
}

#[derive(Clone, Default, PartialEq)]
pub(in crate::editor) struct Heeded {
    sound: [String; 2],
    projects: String,
    library: String,
    downloads: String,
    shut: bool,
}

impl Tabs {
    pub(in crate::editor) fn toggle_settings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hand.panel.rest();
        let panel = self.dials.take().unwrap_or_else(|| {
            let panel = cx.new(|cx| Dials::new(window, cx));
            cx.subscribe_in(&panel, window, |this, _, Seeks(setting), window, cx| {
                this.seek_folder(setting, window, cx);
            })
            .detach();
            panel
        });
        self.dials = Some(panel.clone());
        panel.update(cx, |panel, cx| {
            panel.turn(!panel.open, window, cx);
        });
        cx.notify();
    }

    pub(in crate::editor) fn show_setting(
        &mut self,
        setting: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dials.as_ref().is_none_or(|panel| !panel.read(cx).open) {
            self.toggle_settings(window, cx);
        }
        let name = settings::find(setting).map_or("", |it| it.name);
        if let Some(panel) = &self.dials {
            panel.update(cx, |panel, cx| {
                let search = &panel.search;
                search.update(cx, |search, cx| search.set_value(name, window, cx));
            });
            let search = panel.read(cx).search.clone();
            cx.on_next_frame(window, move |_, window, cx| {
                cx.on_next_frame(window, move |_, window, cx| {
                    search.update(cx, |search, cx| search.focus(window, cx));
                });
                cx.notify();
            });
        }
    }

    fn seek_folder(
        &mut self,
        setting: &'static Setting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(panel), Kind::Folder(usual)) = (self.dials.clone(), setting.kind) else {
            return;
        };
        let value = setting.value();
        let own = settings::folder(value.as_str().unwrap_or_default()).or_else(usual);
        let own = own.unwrap_or_default().to_string_lossy().into_owned();
        let front = self.front.clone();
        if !front.update(cx, |front, cx| {
            front.choose_place(setting.key, own, window, cx)
        }) {
            return;
        }
        panel.update(cx, |panel, cx| panel.turn(false, window, cx));
        let bar = front.read(cx).file_bar.clone();
        self.seeks = Some(cx.observe_in(&bar, window, move |this, bar, window, cx| {
            if bar.read(cx).choosing() {
                return;
            }
            this.seeks = None;
            let panel = panel.clone();
            cx.on_next_frame(window, move |_, window, cx| {
                cx.on_next_frame(window, move |_, window, cx| {
                    panel.update(cx, |panel, cx| panel.come_back(setting, window, cx));
                    cx.notify();
                });
                cx.notify();
            });
            cx.notify();
        }));
    }

    pub(in crate::editor) fn heed_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = Heeded {
            sound: [settings::output_device(), settings::input_device()],
            projects: settings::projects_folder(),
            library: settings::library_folder(),
            downloads: settings::downloads_folder(),
            shut: !settings::allow_ai(),
        };
        if now == self.heeded {
            return;
        }
        let old = std::mem::replace(&mut self.heeded, now.clone());
        if old.sound != now.sound {
            let [output, input] = &now.sound;
            gemma::sound::prefer(output, input);
        }
        if old.downloads != now.downloads {
            gemma::load_into(settings::downloads::chosen());
            if let Some(panel) = &self.dials {
                panel.update(cx, |panel, cx| {
                    panel.sure = None;
                    panel.learn(cx);
                });
            }
        }
        let opened = self.open.iter().filter_map(|tab| tab.editor.clone());
        let editors: Vec<_> = opened.chain(self.home.clone()).collect();
        for editor in editors {
            editor.update(cx, |editor, cx| {
                if old.projects != now.projects
                    && let Some(gallery) = &editor.gallery
                {
                    gallery.update(cx, |gallery, cx| gallery.look_anew(cx));
                }
                if old.library != now.library {
                    editor.worker.look_anew();
                    editor.redraw(cx);
                }
            });
        }
        if now.shut {
            self.send_away(window, cx);
        }
    }

    pub(in crate::editor) fn settings_layer(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let view = self.beside_chat(window, cx);
        let panel = self.dials.clone()?;
        panel.update(cx, |panel, _| panel.view = view);
        Some(panel.into_any_element())
    }
}
