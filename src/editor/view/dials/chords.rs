use super::{writing::Listening, *};
use crate::settings::keys::{self, Chord};
use gpui::{Keystroke, Subscription};

const AGAIN: Duration = Duration::from_millis(60);
const HELD: [&str; 5] = ["shift", "control", "alt", "platform", "function"];

struct Clash {
    chord: Chord,
    others: Vec<&'static Setting>,
}

pub(super) struct Hears {
    setting: &'static Setting,
    at: usize,
    began: Option<(String, Option<Instant>)>,
    refused: Option<&'static str>,
    clash: Option<Clash>,
    _ear: Subscription,
    _alone: Listening,
}

fn quoted(others: &[&Setting]) -> String {
    let names: Vec<_> = others.iter().map(|it| format!("“{}”", it.name)).collect();
    names.join(" and ")
}

impl Dials {
    pub(super) fn listen(
        &mut self,
        setting: &'static Setting,
        at: usize,
        key: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let panel = cx.entity().downgrade();
        let ear = cx.intercept_keystrokes(move |e, _, cx| {
            let heard = panel.update(cx, |this, cx| this.hear(&e.keystroke, cx));
            if heard.unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        (self.mark, self.chip) = (Some(setting.key.to_owned()), Some(at));
        self.hears = Some(Hears {
            setting,
            at,
            began: key.map(|key| (key.to_owned(), None)),
            refused: None,
            clash: None,
            _ear: ear,
            _alone: Listening::begin(),
        });
        cx.notify();
    }

    pub(super) fn let_up(&mut self, key: &str) {
        let began = self.hears.as_mut().and_then(|hears| hears.began.as_mut());
        if let Some((_, up)) = began.filter(|(began, _)| began == key) {
            *up = Some(Instant::now());
        }
    }

    fn hear(&mut self, stroke: &Keystroke, cx: &mut Context<Self>) -> bool {
        let Some(hears) = &mut self.hears else {
            return false;
        };
        let key = stroke.key.as_str();
        if HELD.contains(&key) {
            return true;
        }
        if let Some((began, up)) = &mut hears.began {
            if began == key && up.is_none_or(|up| up.elapsed() < AGAIN) {
                *up = None;
                return true;
            }
            hears.began = None;
        }
        cx.notify();
        let (setting, at) = (hears.setting, hears.at);
        let plain = !stroke.modifiers.modified();
        if key == "escape" && plain {
            self.hears = None;
            return true;
        }
        if let Some(clash) = hears.clash.take_if(|_| key == "enter" && plain) {
            self.take(setting, at, clash, cx);
            return true;
        }
        match setting.takes(stroke) {
            Err(why) => (hears.refused, hears.clash) = (Some(why), None),
            Ok(chord) => {
                let others = setting.others(&chord);
                if others.is_empty() || setting.chords().contains(&chord) {
                    self.take(
                        setting,
                        at,
                        Clash {
                            chord,
                            others: vec![],
                        },
                        cx,
                    );
                } else {
                    (hears.refused, hears.clash) = (None, Some(Clash { chord, others }));
                }
            }
        }
        true
    }

    fn take(&mut self, setting: &'static Setting, at: usize, clash: Clash, cx: &mut Context<Self>) {
        let Clash { chord, others } = clash;
        let (mut words, mut own) = (Words::new(), setting.chords());
        if !own.contains(&chord) {
            own.splice(at..own.len().min(at + 1), [chord.clone()]);
        }
        words.insert(setting.key.into(), keys::listed(&own));
        for other in others {
            let mut left = other.chords();
            left.retain(|it| !it.like(&chord));
            words.insert(other.key.into(), keys::listed(&left));
        }
        (self.hears, self.before, self.chip) = (None, None, None);
        settings::change(words, cx);
        cx.notify();
    }

    fn drop_chord(&mut self, setting: &'static Setting, at: usize, cx: &mut Context<Self>) {
        let mut own = setting.chords();
        if at < own.len() {
            own.remove(at);
        }
        self.chip = None;
        self.put(setting, keys::listed(&own), cx);
    }

    pub(super) fn chip_at(&self, setting: &Setting) -> usize {
        let plus = setting.chords().len();
        self.chip.map_or(plus, |at| at.min(plus))
    }

    pub(super) fn erase(&mut self, setting: &'static Setting, cx: &mut Context<Self>) {
        let at = self.chip_at(setting);
        if setting.place().is_some() && at < setting.chords().len() {
            self.drop_chord(setting, at, cx);
        } else {
            self.put(setting, Value::Null, cx);
        }
    }

    pub(super) fn chords(&self, setting: &'static Setting, cx: &Context<Self>) -> Div {
        let own = setting.chords();
        let (none, last) = (own.is_empty(), own.len());
        let hears = self
            .hears
            .as_ref()
            .filter(|it| it.setting.key == setting.key);
        let marked = self.mark.as_deref() == Some(setting.key);
        let cursor = marked.then(|| self.chip_at(setting));
        let cap = |at: usize| {
            let ring = (cursor == Some(at) && hears.is_none())
                .then(|| focus_ring(CONTROL_RADIUS - TIGHT, None));
            row()
                .relative()
                .flex_none()
                .h(px(PRESS))
                .rounded(px(CONTROL_RADIUS))
                .bg(rgb(IVORY))
                .hover(|s| s.bg(rgb(CREASE)))
                .cursor_pointer()
                .child(outline(CONTROL_RADIUS, FIELD_EDGE))
                .children(ring)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        window.prevent_default();
                        this.take_number(window, cx);
                        this.listen(setting, at, None, cx);
                    }),
                )
        };
        let waiting = || {
            row()
                .flex_none()
                .h(px(PRESS))
                .px(px(PAD))
                .rounded(px(CONTROL_RADIUS))
                .bg(rgb(INK))
                .text_color(rgb(CREAM))
                .child(bold("Press new shortcut", SAYING))
        };
        let caps = own.iter().enumerate().map(|(at, chord)| {
            if hears.is_some_and(|it| it.at == at) {
                return waiting();
            }
            let cross = row()
                .h_full()
                .pl(px(TIGHT))
                .pr(px(SPACE))
                .text_color(rgb(FADED))
                .child(symbol("close.svg", px(8.), FADED))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        window.prevent_default();
                        this.drop_chord(setting, at, cx);
                    }),
                );
            let text = bold(chord.shown(), SAYING);
            cap(at).pl(px(PAD)).child(text).child(cross)
        });
        let adds = match hears.is_some_and(|it| it.at == last) {
            true => waiting(),
            false => cap(last).w(px(PRESS)).justify_center().child(plus(INK)),
        };
        row()
            .flex_wrap()
            .justify_end()
            .max_w(px(CHIPS))
            .gap(px(SMALL_GAP))
            .when(none && hears.is_none(), |s| {
                s.child(said("No shortcut").mr(px(TIGHT)))
            })
            .children(caps)
            .child(adds)
    }

    pub(super) fn clash(&self, setting: &Setting) -> Option<String> {
        setting.place()?;
        let hears = self.hears.as_ref();
        if let Some(hears) = hears.filter(|it| it.setting.key == setting.key) {
            return hears.refused.map(str::to_owned);
        }
        let own = setting.chords();
        let mut own = own.iter().map(|chord| (chord, setting.others(chord)));
        let (chord, others) = own.find(|(_, others)| !others.is_empty())?;
        Some(format!(
            "{} is also used for {}.",
            chord.shown(),
            quoted(&others)
        ))
    }

    pub(super) fn ask_clash(&self, setting: &Setting, cx: &Context<Self>) -> Option<Div> {
        let hears = self.hears.as_ref()?;
        let clash = hears.clash.as_ref()?;
        if hears.setting.key != setting.key {
            return None;
        }
        let (own, at) = (hears.setting, hears.at);
        let words = format!(
            "{} is already used for {}.",
            clash.chord.shown(),
            quoted(&clash.others)
        );
        let (chord, others) = (clash.chord.clone(), clash.others.clone());
        let take = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
            let (chord, others) = (chord.clone(), others.clone());
            this.take(own, at, Clash { chord, others }, cx);
        };
        let cancel = |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
            this.hears = None;
            cx.notify();
        };
        let buttons = row()
            .flex_none()
            .gap(px(SPACE))
            .child(button("Reassign", YELLOW, cx, take))
            .child(quiet_button("Cancel", cx, cancel));
        Some(
            row()
                .relative()
                .w_full()
                .flex_wrap()
                .justify_between()
                .gap(px(PAD))
                .p(px(PAD))
                .rounded(px(CONTROL_RADIUS))
                .bg(rgb(IVORY))
                .child(outline(CONTROL_RADIUS, RED))
                .child(complaint(&words))
                .child(buttons),
        )
    }
}
