mod choices;
mod naming;
mod photos;

use super::{
    files::{AMBER, EDGE, LIT, RED},
    library::one_line,
    menu::{DIM, LINE, WIDTH},
    *,
};
use crate::editor::{
    catalog::NodeKind,
    stash::{Kinds, Saved, discard, folder, list, nodes, remove},
};
use choices::Choices;
use gpui::{ScrollHandle, Task};
use gpui_component::input;
use naming::Naming;
use photos::Photos;
use std::{collections::BTreeMap, io, path::PathBuf, sync::Arc};

const SAID: Duration = Duration::from_secs(5);
const MARGIN: f32 = 8.;
const IN_USE: &str = "Cards of this project use it.";

#[derive(Default)]
pub(in crate::editor) struct Stash {
    list: Vec<Arc<Saved>>,
    scan: Option<Task<()>>,
    due: bool,
    popup: Option<Popup>,
    said: Option<Said>,
    worn: HashMap<String, String>,
    photos: Photos,
}

struct Popup {
    at: Pos,
    face: Face,
}

enum Face {
    Choices(Choices),
    Naming(Naming),
}

#[derive(Clone)]
pub(super) enum Thing {
    Node(String),
    Saved(Arc<Saved>),
}

struct Said {
    at: Pos,
    text: String,
    _end: Task<()>,
}

impl Stash {
    pub(in crate::editor) fn is_open(&self) -> bool {
        self.popup.is_some()
    }

    pub(super) fn shut(&mut self) {
        self.popup = None;
        self.said = None;
    }

    pub(super) fn pressed(&mut self) -> bool {
        self.said.take().is_some()
    }

    pub(in crate::editor) fn wear(&mut self, node: &str, name: String) {
        self.worn.insert(node.to_owned(), name);
    }

    pub(in crate::editor) fn leave(&mut self) {
        self.shut();
        self.worn.clear();
    }
}

pub(super) fn popup_panel() -> Div {
    column()
        .p(px(7.))
        .rounded(px(10.))
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(EDGE))
        .shadow_lg()
        .text_size(px(13.))
        .occlude()
}

fn counted(names: Vec<String>) -> Vec<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for name in &names {
        *counts.entry(name).or_default() += 1;
    }
    let mut seen = HashSet::new();
    let first = names.iter().filter(|name| seen.insert(*name));
    first
        .map(|name| match counts[&**name] {
            1 => name.clone(),
            n => format!("{n} × {name}"),
        })
        .collect()
}

fn joined(names: Vec<String>, most: usize) -> Option<String> {
    let mut names = counted(names);
    if names.len() > most {
        let rest = names.split_off(most - 1);
        names.push(format!("{} more", rest.len()));
    }
    let last = names.pop()?;
    Some(if names.is_empty() {
        last
    } else {
        format!("{} and {last}", names.join(", "))
    })
}

impl Editor {
    pub(in crate::editor) fn rescan_stash(&mut self, cx: &mut Context<Self>) {
        if self.film.is_some() {
            return;
        }
        if self.stash.scan.is_some() {
            self.stash.due = true;
            return;
        }
        let Some(folder) = folder(&self.worker.snapshot.project.root) else {
            return;
        };
        let known = self.stash.list.clone();
        let found = cx.background_spawn(async move { list(&folder, &known) });
        self.stash.scan = Some(cx.spawn(async move |this, cx| {
            let found = found.await;
            let _ = this.update(cx, |this, cx| {
                let stash = &mut this.stash;
                stash.scan = None;
                let mut pairs = found.iter().zip(&stash.list);
                let same = found.len() == stash.list.len() && pairs.all(|(a, b)| Arc::ptr_eq(a, b));
                if !same {
                    stash.list = found;
                    this.tray.outdate();
                    cx.notify();
                }
                if std::mem::take(&mut this.stash.due) {
                    this.rescan_stash(cx);
                }
            });
        }));
    }

    pub(super) fn kinds(&self) -> Kinds<'_> {
        Kinds::of(&self.worker.library)
    }

    pub(super) fn all_saved(&self) -> &[Arc<Saved>] {
        &self.stash.list
    }

    fn definition(&self, id: &str) -> Option<&Arc<NodeKind>> {
        self.worker.library.get(self.node_kind(id)?)
    }

    pub(super) fn named_thing(&self, thing: &Thing) -> Option<(String, PathBuf)> {
        match thing {
            Thing::Node(kind) => {
                let kind = self.worker.library.get(kind)?;
                let path = self.worker.snapshot.project.nodes.get(&kind.stem)?;
                Some((kind.metadata.name.clone(), path.clone()))
            }
            Thing::Saved(saved) => Some((saved.name.clone(), saved.path.clone())),
        }
    }

    pub(super) fn homemade(&self, kind: &str) -> bool {
        let kind = self.worker.library.get(kind);
        kind.is_some_and(|kind| !nodes::id(&kind.stem).unwrap_or(&kind.stem).contains('#'))
    }

    fn used_here(&self, thing: &Thing) -> bool {
        let Thing::Node(kind) = thing else {
            return false;
        };
        let mut nodes = self.worker.snapshot.graph.nodes.iter();
        nodes.any(|node| node.kind == *kind)
    }

    pub(super) fn throw_away(&mut self, thing: Thing, at: Pos, cx: &mut Context<Self>) {
        let Some((name, path)) = self.named_thing(&thing) else {
            return;
        };
        if self.used_here(&thing) {
            return self.say(at, IN_USE.into(), cx);
        }
        let work = move || match thing {
            Thing::Node(_) => discard(&path),
            Thing::Saved(_) => remove(&path),
        };
        let done = format!("{name} is in the trash.");
        self.do_with_library(work, done, at, cx);
    }

    fn do_with_library(
        &mut self,
        work: impl FnOnce() -> io::Result<()> + Send + 'static,
        done: String,
        at: Pos,
        cx: &mut Context<Self>,
    ) {
        let work = cx.background_spawn(async move { work() });
        cx.spawn(async move |this, cx| {
            let text = match work.await {
                Ok(()) => done,
                Err(error) => error.to_string(),
            };
            let _ = this.update(cx, |this, cx| {
                this.say(at, text, cx);
                this.rescan_stash(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn insides(&self, saved: &Saved) -> Option<String> {
        let kinds = self.kinds();
        let names = saved.stems().map(|stem| {
            let kind = kinds.key(stem).and_then(|key| self.worker.library.get(key));
            kind.map_or_else(|| stem.to_owned(), |kind| kind.metadata.name.clone())
        });
        joined(names.collect(), 5)
    }

    pub(super) fn company(&self, saved: &Saved) -> Option<String> {
        let kinds = self.kinds();
        let names = saved.cards.iter().filter(|card| !card.main).map(|card| {
            let Some(stem) = &card.kind else {
                return "a group".to_owned();
            };
            let key = kinds.key(stem);
            let kind = key.and_then(|key| self.worker.library.get(key));
            kind.map_or_else(|| stem.clone(), |kind| kind.metadata.name.clone())
        });
        joined(names.collect(), 4)
    }

    fn open_popup(&mut self, at: Pos, face: Face) {
        self.stash.said = None;
        self.stash.popup = Some(Popup { at, face });
    }

    pub(super) fn shut_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stash.popup = None;
        if self.picker.is_some() {
            self.focus_search(window, cx);
        } else {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    fn say(&mut self, at: Pos, text: String, cx: &mut Context<Self>) {
        let end = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAID).await;
            let _ = this.update(cx, |this, cx| {
                this.stash.said = None;
                cx.notify();
            });
        });
        self.stash.said = Some(Said {
            at,
            text,
            _end: end,
        });
    }

    pub(super) fn popup_key(
        &mut self,
        e: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = e.keystroke.key.as_str();
        let first = !self.held_key.repeats;
        match self.stash.popup.as_ref().map(|popup| &popup.face) {
            None => return false,
            Some(Face::Naming(_)) => return self.naming_key(key, first, window, cx),
            Some(Face::Choices(_)) if key == "escape" => self.shut_popup(window, cx),
            Some(Face::Choices(_)) => self.choices_key(key, first, window, cx),
        }
        true
    }

    pub(super) fn popup_shortcuts(surface: Div, cx: &Context<Self>) -> Div {
        surface
            .key_context("Input")
            .capture_action::<input::IndentInline>(cx.listener(|this, _, window, cx| {
                this.popup_tab("down", window, cx);
                cx.stop_propagation();
            }))
            .capture_action::<input::OutdentInline>(cx.listener(|this, _, window, cx| {
                this.popup_tab("up", window, cx);
                cx.stop_propagation();
            }))
    }

    fn popup_tab(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.stash.popup.as_ref().map(|popup| &popup.face) {
            Some(Face::Choices(_)) => self.choices_key(key, false, window, cx),
            Some(Face::Naming(_)) => drop(self.naming_key(key, false, window, cx)),
            None => {}
        }
        cx.notify();
    }

    pub(super) fn popup(
        &mut self,
        view: gpui::Size<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let popup = self.stash.popup.as_ref()?;
        let at = popup.at;
        let most = view.height - px(2. * MARGIN);
        let panel = match &popup.face {
            Face::Choices(_) => self.choices_panel(most, window, cx)?,
            Face::Naming(naming) => self.naming_panel(naming, cx),
        };
        let popup = self.stash.popup.as_ref()?;
        let ring = match &popup.face {
            Face::Naming(naming) => self.ring(naming),
            _ => None,
        };
        let shut = || {
            cx.listener(|this: &mut Self, _: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                if !this.popup_busy() {
                    this.shut_popup(window, cx);
                }
            })
        };
        let beside = div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, shut())
            .on_mouse_down(MouseButton::Middle, shut())
            .on_mouse_down(MouseButton::Right, shut());
        let place = gpui::anchored()
            .position(at)
            .snap_to_window_with_margin(px(MARGIN))
            .child(panel);
        Some(
            div()
                .absolute()
                .inset_0()
                .children(ring)
                .child(beside)
                .child(place),
        )
    }

    pub(super) fn notice(&self) -> Option<impl IntoElement + use<>> {
        let Said { at, text, .. } = self.stash.said.as_ref()?;
        Some(remark(*at, text.clone(), TEXT))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_companions_fit_on_one_line() {
        let list = |names: &[&str]| joined(names.iter().map(|name| (*name).into()).collect(), 3);
        assert_eq!(list(&[]), None);
        assert_eq!(list(&["Image"]).unwrap(), "Image");
        assert_eq!(list(&["Mix", "Image", "Mix"]).unwrap(), "2 × Mix and Image");
        assert_eq!(list(&["A", "B", "C"]).unwrap(), "A, B and C");
        assert_eq!(list(&["A", "B", "C", "D"]).unwrap(), "A, B and 2 more");
    }
}
