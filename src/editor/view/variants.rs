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
    variants::{Kinds, Variant, folder, list},
};
use choices::Choices;
use gpui::{ScrollHandle, Task};
use gpui_component::input;
use naming::{Naming, Removing};
use photos::Photos;
use std::{collections::BTreeMap, sync::Arc};

const SAID: Duration = Duration::from_secs(5);
const MARGIN: f32 = 8.;

#[derive(Default)]
pub(in crate::editor) struct Variants {
    list: Vec<Arc<Variant>>,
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
    Removing(Removing),
}

struct Said {
    at: Pos,
    text: String,
    _end: Task<()>,
}

impl Variants {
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

    pub(super) fn any(&self) -> bool {
        !self.list.is_empty()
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
    pub(in crate::editor) fn rescan_variants(&mut self, cx: &mut Context<Self>) {
        if self.film.is_some() {
            return;
        }
        if self.variants.scan.is_some() {
            self.variants.due = true;
            return;
        }
        let Some(folder) = folder() else { return };
        let known = self.variants.list.clone();
        let found = cx.background_spawn(async move { list(&folder, &known) });
        self.variants.scan = Some(cx.spawn(async move |this, cx| {
            let found = found.await;
            let _ = this.update(cx, |this, cx| {
                let variants = &mut this.variants;
                variants.scan = None;
                let mut pairs = found.iter().zip(&variants.list);
                let same =
                    found.len() == variants.list.len() && pairs.all(|(a, b)| Arc::ptr_eq(a, b));
                if !same {
                    variants.list = found;
                    this.tray.outdate();
                    cx.notify();
                }
                if std::mem::take(&mut this.variants.due) {
                    this.rescan_variants(cx);
                }
            });
        }));
    }

    pub(super) fn kinds(&self) -> Kinds<'_> {
        Kinds::of(&self.worker.snapshot.project, &self.worker.library)
    }

    pub(super) fn all_variants(&self) -> &[Arc<Variant>] {
        &self.variants.list
    }

    fn definition(&self, id: &str) -> Option<&Arc<NodeKind>> {
        self.worker.library.get(self.node_kind(id)?)
    }

    pub(super) fn company(&self, variant: &Variant) -> Option<String> {
        let kinds = self.kinds();
        let names = variant.cards.iter().filter(|card| !card.main).map(|card| {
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
        self.variants.said = None;
        self.variants.popup = Some(Popup { at, face });
    }

    pub(super) fn shut_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.variants.popup = None;
        if self.picker.is_some() {
            self.focus_search(window, cx);
        } else {
            self.focus.focus(window);
        }
        cx.notify();
    }

    fn say(&mut self, at: Pos, text: String, cx: &mut Context<Self>) {
        let end = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAID).await;
            let _ = this.update(cx, |this, cx| {
                this.variants.said = None;
                cx.notify();
            });
        });
        self.variants.said = Some(Said {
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
        match self.variants.popup.as_ref().map(|popup| &popup.face) {
            None => return false,
            Some(Face::Naming(_)) => return self.naming_key(key, first, window, cx),
            _ if key == "escape" => self.shut_popup(window, cx),
            Some(Face::Choices(_)) => self.choices_key(key, first, window, cx),
            Some(Face::Removing(_)) => self.removing_key(key, first, window, cx),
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
        match self.variants.popup.as_ref().map(|popup| &popup.face) {
            Some(Face::Choices(_)) => self.choices_key(key, false, window, cx),
            Some(Face::Naming(_)) => drop(self.naming_key(key, false, window, cx)),
            Some(Face::Removing(_)) => self.removing_key(key, false, window, cx),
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
        let popup = self.variants.popup.as_ref()?;
        let at = popup.at;
        let most = view.height - px(2. * MARGIN);
        let panel = match &popup.face {
            Face::Choices(_) => self.choices_panel(most, window, cx)?,
            Face::Naming(naming) => self.naming_panel(naming, cx),
            Face::Removing(removing) => self.removing_panel(removing, cx),
        };
        let popup = self.variants.popup.as_ref()?;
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
        let Said { at, text, .. } = self.variants.said.as_ref()?;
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
