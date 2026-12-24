use super::*;
use crate::editor::{
    variants::{Draft, Refusal, Saved, remove, rename, save, title},
    view::files::{buttons, panel, small},
};
use gpui::{Entity, Subscription};
use gpui_component::input::{Input, InputEvent, InputState, SelectAll};
use std::path::PathBuf;

const ROWS: f32 = 5.5;
const ROW: f32 = 30.;

enum Goal {
    Save {
        cards: Vec<String>,
        mains: Vec<String>,
        at: usize,
    },
    Rename(Arc<Variant>),
}

pub(super) struct Naming {
    goal: Goal,
    field: Entity<InputState>,
    replace: Option<String>,
    trouble: Option<String>,
    work: Option<Task<()>>,
    scroll: ScrollHandle,
    _changes: Subscription,
}

pub(super) struct Removing {
    variant: Arc<Variant>,
    agree: bool,
    trouble: Option<String>,
    work: Option<Task<()>>,
}

impl Naming {
    fn main(&self) -> Option<&str> {
        match &self.goal {
            Goal::Save { mains, at, .. } => mains.get(*at).map(String::as_str),
            Goal::Rename(_) => None,
        }
    }

    fn settle(&mut self) {
        self.replace = None;
        self.trouble = None;
    }
}

fn alike(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl Editor {
    pub(super) fn mains(&self, cards: &[String]) -> Vec<String> {
        let graph = &self.worker.snapshot.graph;
        let inside = cards.iter().flat_map(|id| graph.contents(id));
        let ids: HashSet<_> = cards.iter().map(String::as_str).chain(inside).collect();
        let nodes = graph.nodes.iter().filter(|node| ids.contains(&*node.id));
        let nodes = nodes.filter(|node| {
            let kind = self.worker.library.get(&node.kind);
            let rejected = kind.map(|kind| kind.rejected.as_ref());
            rejected.is_some_and(|rejected| !rejected.is_some_and(|r| r.placeholder))
        });
        let nodes: Vec<_> = nodes.map(|node| &*node.id).collect();
        let routes = &self.worker.snapshot.routes;
        let wires = graph.connections.iter();
        let feeds = wires.map(|wire| {
            let source = routes.source(&wire.from).unwrap_or(&wire.from);
            (&*source.node, &*wire.to.node)
        });
        by_sense(&nodes, &feeds.collect::<Vec<_>>())
    }

    pub(super) fn name_variant(
        &mut self,
        cards: Vec<String>,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mains = self.mains(&cards);
        let Some(first) = mains.first() else { return };
        let worn = self.variants.worn.get(first).cloned();
        let known = worn.filter(|name| self.twin(first, name).is_some());
        let goal = Goal::Save {
            cards,
            mains,
            at: 0,
        };
        self.open_naming(goal, known.unwrap_or_default(), at, window, cx);
    }

    pub(in crate::editor::view) fn rename_variant(
        &mut self,
        variant: Arc<Variant>,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = variant.name.clone();
        self.open_naming(Goal::Rename(variant), name, at, window, cx);
    }

    fn open_naming(
        &mut self,
        goal: Goal,
        name: String,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Name")
                .default_value(name.clone())
        });
        field.update(cx, |field, cx| field.focus(window, cx));
        if !name.is_empty() {
            cx.on_next_frame(window, |_, window, cx| {
                window.dispatch_action(Box::new(SelectAll), cx);
            });
        }
        let changes = cx.subscribe(&field, |this, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change)
                && let Some(naming) = this.naming()
            {
                naming.settle();
                cx.notify();
            }
        });
        let naming = Naming {
            goal,
            field,
            replace: None,
            trouble: None,
            work: None,
            scroll: ScrollHandle::new(),
            _changes: changes,
        };
        self.open_popup(at, Face::Naming(naming));
        cx.notify();
    }

    fn naming(&mut self) -> Option<&mut Naming> {
        match &mut self.variants.popup.as_mut()?.face {
            Face::Naming(naming) => Some(naming),
            _ => None,
        }
    }

    pub(super) fn popup_busy(&self) -> bool {
        self.variants
            .popup
            .as_ref()
            .is_some_and(|popup| match &popup.face {
                Face::Naming(naming) => naming.work.is_some(),
                Face::Removing(removing) => removing.work.is_some(),
                Face::Choices(_) => false,
            })
    }

    pub(super) fn naming_key(
        &mut self,
        key: &str,
        first: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let busy = self.popup_busy();
        match key {
            "escape" if !busy => self.shut_popup(window, cx),
            "enter" | "return" if first && !busy => self.submit_name(window, cx),
            "escape" | "enter" | "return" => {}
            "up" | "down" if !busy => {
                let Some(naming) = self.naming() else {
                    return false;
                };
                if let Goal::Save { mains, at, .. } = &mut naming.goal {
                    let n = mains.len();
                    *at = (*at + if key == "up" { n - 1 } else { 1 }) % n;
                    naming.scroll.scroll_to_item(*at);
                    naming.settle();
                }
            }
            _ => return false,
        }
        true
    }

    fn twin(&self, main: &str, name: &str) -> Option<&Arc<Variant>> {
        let kind = self.node_kind(main)?;
        let kinds = self.kinds();
        let mut own = self.variants.list.iter();
        own.find(|other| alike(&other.name, name) && kinds.home(other) == Some(kind))
    }

    fn draft(&self, cards: &[String], main: &str, name: String) -> Option<Draft> {
        let project = &self.worker.snapshot.project;
        let title = self.definition(main)?.metadata.name.clone();
        let (graph, _) = self.cut(cards, false);
        let ids = graph.nodes.iter().map(|node| node.id.clone());
        let ids = ids.chain(graph.groups.iter().map(|group| group.id.clone()));
        let picture = self.portrait(ids.collect(), main.to_owned());
        let mut workspace = self.capture(&graph);
        let bound = |graph: &gemma::Graph| graph.nodes.iter().any(|node| !node.kind.contains('#'));
        if bound(&workspace.graph) {
            workspace.project = Some(project.root.clone());
        }
        Some(Draft {
            name,
            saved: Saved::new(title, main.to_owned(), workspace),
            root: project.root.clone(),
            picture: Box::new(picture),
        })
    }

    fn submit_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(naming) = self.naming() else { return };
        let name = match title(&naming.field.read(cx).value()) {
            Ok(name) => name,
            Err(trouble) => {
                naming.trouble = Some(trouble);
                return cx.notify();
            }
        };
        let agreed = naming.replace.as_ref().is_some_and(|old| alike(old, &name));
        let (work, said): (gpui::Task<Result<PathBuf, Refusal>>, _) = match &naming.goal {
            Goal::Rename(variant) => {
                let (path, name) = (variant.path.clone(), name.clone());
                let work = cx.background_spawn(async move { rename(&path, &name) });
                (work, None)
            }
            Goal::Save { cards, mains, at } => {
                let (cards, main) = (cards.clone(), mains[*at].clone());
                let Some((draft, folder)) = self.draft(&cards, &main, name.clone()).zip(folder())
                else {
                    return self.shut_popup(window, cx);
                };
                let node = draft.saved.node.clone();
                let work = cx.background_spawn(async move { save(&folder, draft, agreed) });
                (work, Some((main, node)))
            }
        };
        let work = cx.spawn_in(window, async move |this, cx| {
            let done = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.named(done, name, said, window, cx);
            });
        });
        if let Some(naming) = self.naming() {
            naming.trouble = None;
            naming.work = Some(work);
        }
        cx.notify();
    }

    fn named(
        &mut self,
        done: Result<PathBuf, Refusal>,
        name: String,
        said: Option<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.rescan_variants(cx);
        let Some(at) = self.variants.popup.as_ref().map(|popup| popup.at) else {
            return;
        };
        let Some(naming) = self.naming() else { return };
        naming.work = None;
        match (done, said) {
            (Ok(_), said) => {
                self.shut_popup(window, cx);
                if let Some((main, node)) = said {
                    let text = format!("Saved {name}. Find it in the library under {node}.");
                    self.variants.wear(&main, name);
                    self.say(at, text, cx);
                }
            }
            (Err(Refusal::Taken(old)), Some(_)) => naming.replace = Some(old),
            (Err(Refusal::Taken(old)), None) => {
                naming.trouble = Some(format!("There is already a variant {old}."));
            }
            (Err(Refusal::Other(reason)), _) => naming.trouble = Some(reason),
        }
        cx.notify();
    }

    pub(super) fn ring(&self, naming: &Naming) -> Option<Div> {
        let Goal::Save { mains, .. } = &naming.goal else {
            return None;
        };
        let main = naming.main().filter(|_| mains.len() > 1)?;
        let routes = &self.worker.snapshot.routes;
        let mut card = main;
        while !self.here(card) {
            card = routes.home(card)?;
        }
        self.layouts.get(card)?;
        let bounds = self.card_bounds(card).dilate(px(6.));
        let ring = div().rounded(px(9.)).border_3().border_color(rgb(AMBER));
        Some(cards::place(ring, bounds))
    }

    fn notes(&self, cards: &[String], main: &str) -> Vec<String> {
        let (graph, _) = self.cut(cards, false);
        let mut home = main;
        let routes = &self.worker.snapshot.routes;
        while !cards.iter().any(|card| card == home) {
            let Some(up) = routes.home(home) else { break };
            home = up;
        }
        let others = cards.iter().filter(|id| *id != home);
        let names = others.map(|id| match self.definition(id) {
            Some(kind) => kind.metadata.name.clone(),
            None => {
                let group = self.worker.snapshot.graph.group(id);
                group.map_or("a group".into(), |group| group.name.clone())
            }
        });
        let mut notes = vec![];
        if home != main {
            let count = graph.nodes.len() - 1;
            let nodes = if count == 1 { "node" } else { "nodes" };
            if count > 0 {
                notes.push(format!("Brings its group with {count} more {nodes}."));
            }
        }
        if let Some(names) = joined(names.collect(), 5) {
            notes.push(format!("Brings {names} along."));
        }
        let kinds = graph.nodes.iter();
        let kinds = kinds.filter_map(|node| self.worker.library.get(&node.kind));
        let own = kinds.filter(|kind| !kind.stem.contains('#'));
        let own: Vec<_> = own.map(|kind| kind.metadata.name.clone()).collect();
        if let Some(names) = joined(own, 3) {
            notes.push(format!(
                "Works only in projects that have {names}, since this project made it."
            ));
        }
        notes
    }

    pub(super) fn naming_panel(&self, naming: &Naming, cx: &mut Context<Self>) -> gpui::AnyElement {
        let busy = naming.work.is_some();
        let name = |id: &str| {
            let kind = self.definition(id);
            kind.map_or(String::new(), |kind| kind.metadata.name.clone())
        };
        let mut notes = vec![];
        let mut old = naming.replace.clone();
        let (heading, choice) = match &naming.goal {
            Goal::Rename(variant) => (format!("Rename {}", variant.name), None),
            Goal::Save { cards, mains, at } => {
                notes = self.notes(cards, &mains[*at]);
                let text = naming.field.read(cx).value();
                let twin = self.twin(&mains[*at], text.trim());
                old = old.or(twin.map(|twin| twin.name.clone()));
                if let [main] = &mains[..] {
                    (format!("Save as variant of {}", name(main)), None)
                } else {
                    let row = |(i, id): (usize, &String)| self.main_row(i, id, i == *at, cx);
                    let rows: Vec<_> = mains.iter().enumerate().map(row).collect();
                    let list = column()
                        .id("mains")
                        .max_h(px(ROWS * ROW))
                        .overflow_y_scroll()
                        .track_scroll(&naming.scroll)
                        .children(rows);
                    ("Save as variant of".to_owned(), Some(list))
                }
            }
        };
        let sure = naming.replace.is_some();
        let warning = old.map(|old| {
            if sure {
                format!("Replace {old}? What it holds now gets lost.")
            } else {
                format!("There is already a variant {old}.")
            }
        });
        let verb = match &naming.goal {
            _ if busy => "Saving",
            Goal::Rename(_) => "Rename",
            Goal::Save { .. } if sure => "Replace",
            Goal::Save { .. } => "Save",
        };
        let cancel = cx.listener(|this, _: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            if !this.popup_busy() {
                this.shut_popup(window, cx);
            }
        });
        let submit = cx.listener(|this, _: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            if !this.popup_busy() {
                this.submit_name(window, cx);
            }
        });
        let input = Input::new(&naming.field)
            .appearance(false)
            .text_size(px(13.));
        panel(WIDTH)
            .child(label(heading))
            .children(choice)
            .child(div().rounded(px(6.)).bg(rgb(BG)).child(input))
            .children(notes.into_iter().map(muted))
            .children(warning.map(|text| muted(text).text_color(rgb(AMBER))))
            .children(
                naming
                    .trouble
                    .clone()
                    .map(|text| muted(text).text_color(rgb(RED))),
            )
            .child(
                buttons()
                    .child(small("Cancel", false).on_mouse_down(MouseButton::Left, cancel))
                    .child(small(verb, true).on_mouse_down(MouseButton::Left, submit)),
            )
            .id("naming")
            .into_any_element()
    }

    fn main_row(&self, at: usize, id: &str, chosen: bool, cx: &mut Context<Self>) -> Div {
        let name = self.definition(id).map(|kind| kind.metadata.name.clone());
        let routes = &self.worker.snapshot.routes;
        let home = routes
            .home(id)
            .filter(|home| Some(*home) != self.open_group());
        let group = home.and_then(|home| self.worker.snapshot.graph.group(home));
        row()
            .flex_none()
            .h(px(ROW))
            .px(px(9.))
            .gap(px(10.))
            .rounded(px(6.))
            .cursor_pointer()
            .when(chosen, |s| s.bg(rgb(LIT)))
            .child(
                div()
                    .flex_none()
                    .size(px(8.))
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(if chosen { AMBER } else { DIM }))
                    .when(chosen, |s| s.bg(rgb(AMBER))),
            )
            .child(one_line(div()).flex_1().children(name))
            .children(group.map(|group| one_line(muted(group.name.clone())).max_w(px(120.))))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(naming) = this.naming()
                        && naming.work.is_none()
                        && let Goal::Save { at: old, .. } = &mut naming.goal
                    {
                        *old = at;
                        naming.settle();
                    }
                    cx.notify();
                }),
            )
    }

    pub(in crate::editor::view) fn remove_variant(
        &mut self,
        variant: Arc<Variant>,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let removing = Removing {
            variant,
            agree: false,
            trouble: None,
            work: None,
        };
        self.open_popup(at, Face::Removing(removing));
        self.focus.focus(window);
        cx.notify();
    }

    fn removing(&mut self) -> Option<&mut Removing> {
        match &mut self.variants.popup.as_mut()?.face {
            Face::Removing(removing) => Some(removing),
            _ => None,
        }
    }

    pub(super) fn removing_key(
        &mut self,
        key: &str,
        first: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(removing) = self.removing() else {
            return;
        };
        match key {
            "left" | "right" | "up" | "down" => removing.agree = !removing.agree,
            "enter" | "return" | "space" if first => {
                let agree = removing.agree;
                self.decide_removal(agree, window, cx);
            }
            _ => {}
        }
    }

    fn decide_removal(&mut self, agree: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.popup_busy() {
            return;
        }
        if !agree {
            return self.shut_popup(window, cx);
        }
        let Some(removing) = self.removing() else {
            return;
        };
        let path = removing.variant.path.clone();
        let gone = cx.background_spawn(async move { remove(&path) });
        removing.work = Some(cx.spawn_in(window, async move |this, cx| {
            let gone = gone.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.rescan_variants(cx);
                match gone {
                    Ok(()) => this.shut_popup(window, cx),
                    Err(error) => {
                        if let Some(removing) = this.removing() {
                            removing.work = None;
                            removing.trouble = Some(error.to_string());
                        }
                    }
                }
                cx.notify();
            });
        }));
    }

    pub(super) fn removing_panel(
        &self,
        removing: &Removing,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let variant = &removing.variant;
        let choice = |text: &str, agree: bool| {
            small(text, false)
                .border_1()
                .border_color(rgb(if removing.agree == agree { BLUE } else { LIT }))
                .when(agree, |s| s.text_color(rgb(RED)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.decide_removal(agree, window, cx);
                    }),
                )
        };
        let note = format!(
            "This variant of {} cannot come back. Cards that use it stay as they are.",
            variant.node
        );
        panel(WIDTH)
            .child(label(format!("Delete {}?", variant.name)))
            .child(muted(note))
            .children(
                removing
                    .trouble
                    .clone()
                    .map(|text| muted(text).text_color(rgb(RED))),
            )
            .child(
                buttons()
                    .child(choice("Cancel", false))
                    .child(choice("Delete", true)),
            )
            .id("removing")
            .into_any_element()
    }
}

fn by_sense(nodes: &[&str], feeds: &[(&str, &str)]) -> Vec<String> {
    let above = |node: &str| {
        let mut seen: Vec<&str> = vec![node];
        let mut at = 0;
        while let Some(&id) = seen.get(at) {
            for (from, to) in feeds {
                if *to == id && nodes.contains(from) && !seen.contains(from) {
                    seen.push(from);
                }
            }
            at += 1;
        }
        seen.len()
    };
    let mut order: Vec<_> = nodes.iter().map(|id| (above(id), *id)).collect();
    order.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    order.into_iter().map(|(_, id)| id.to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_node_that_the_others_feed_comes_first() {
        let feeds = [("image", "mix"), ("color", "mix"), ("mix", "shader")];
        let order = |nodes: &[&str]| by_sense(nodes, &feeds);
        assert_eq!(
            order(&["color", "mix", "shader", "image"]),
            ["shader", "mix", "color", "image"]
        );
        assert_eq!(order(&["image", "shader"]), ["image", "shader"]);
        let round = [("a", "b"), ("b", "a")];
        assert_eq!(by_sense(&["a", "b"], &round), ["a", "b"]);
    }
}
