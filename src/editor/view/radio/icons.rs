use super::*;
use crate::editor::view::{menu::Item, popup::Face};
use gpui::ScrollHandle;

const CELL: f32 = 40.;
const COLUMNS: f32 = 10.;

#[derive(Clone, Copy, PartialEq)]
pub(in crate::editor::view) enum Ask {
    Name,
    About,
    Category,
    Icon,
    Wire,
    Drop,
}

pub(in crate::editor::view) struct Icons {
    channel: String,
    scroll: ScrollHandle,
}

impl Icons {
    pub fn channel(&self) -> &str {
        &self.channel
    }
}

impl Editor {
    pub(in crate::editor::view) fn channel_choices(&self, id: &str) -> Vec<Choice> {
        let snapshot = &self.worker.snapshot;
        let ask = |ask, text: &str, art, color, seat| {
            Choice::new(Item::Channel(ask, id.to_owned()), text).placed(art, color, seat)
        };
        let sender = snapshot.graph.sender(&snapshot.interfaces, id);
        let spec = sender.and_then(|sender| snapshot.interfaces.get(&sender.id));
        let tells = |key: &str| spec.is_some_and(|spec| spec.describes(key));
        let sent = snapshot.sent(id).is_some();
        let mut heard = snapshot.receivers(id).peekable();
        let heard = heard.peek().is_some() && heard.all(|node| node.kind == RECEIVER);
        let wire = ask(Ask::Wire, "Use cables", Art::Cable, GREEN, 8).sometimes(sent && heard);
        let kinds = [
            (
                tells("category"),
                ask(Ask::Category, "Category", Art::Folder, YELLOW, 3),
            ),
            (
                tells("description"),
                ask(Ask::About, "Description", Art::Sheet, SKY, 5),
            ),
            (
                spec.is_some(),
                ask(Ask::Name, "Rename", Art::Rename, PINK, TOP),
            ),
            (
                tells("icon"),
                ask(Ask::Icon, "Icon", Art::Picture, VIOLET, 6),
            ),
            (spec.is_some(), ask(Ask::Drop, "Delete", Art::Bin, RED, 7)),
        ];
        let kinds = kinds.into_iter().filter(|(told, _)| *told);
        kinds.map(|(_, choice)| choice).chain([wire]).collect()
    }

    pub(in crate::editor::view) fn ask_channel(
        &mut self,
        ask: Ask,
        id: String,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match ask {
            Ask::Wire => self.worker.queue(Edit::Radio(Radio::Wire(id))),
            Ask::Drop => self.worker.queue(Edit::Radio(Radio::Drop(id))),
            Ask::Icon => {
                let icons = Icons {
                    channel: id,
                    scroll: ScrollHandle::new(),
                };
                self.open_popup(at, Face::Icons(icons));
                self.focus.focus(window, cx);
            }
            _ => self.name_channel(ask, &id, at, window, cx),
        }
    }

    pub(in crate::editor::view) fn tell_channel(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut Channel),
    ) {
        if let Some(channel) = self.worker.snapshot.declared_channel(id) {
            let mut told = channel.clone();
            change(&mut told);
            if told != channel {
                self.worker
                    .queue(Edit::Radio(Radio::Tell(id.to_owned(), Box::new(told))));
            }
        }
    }

    pub(in crate::editor::view) fn icons_slip(
        &self,
        icons: &Icons,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let channel = self.worker.snapshot.declared_channel(&icons.channel)?;
        let color = on_cream(self.tone_of(&channel.name));
        let kinds = self.worker.library.values().filter(|kind| kind.listed);
        let mut kinds: Vec<_> = kinds.collect();
        kinds.sort_by_key(|kind| &kind.stem);
        let cells = kinds.into_iter().enumerate().map(|(at, kind)| {
            let (id, stem) = (channel.name.clone(), kind.stem.clone());
            let chosen = channel.icon == stem;
            let icon = &kind.metadata.icon;
            row()
                .id(at)
                .size(px(CELL))
                .justify_center()
                .rounded(px(CORNER))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(CREASE)))
                .child(if chosen {
                    disc(Some(icon), color, 32.)
                } else {
                    div().children(badge(icon, INK).map(|icon| image(&icon).size(px(20.))))
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        let icon = if chosen { String::new() } else { stem.clone() };
                        this.tell_channel(&id, |channel| channel.icon = icon);
                        this.shut_popup(window, cx);
                    }),
                )
        });
        let cells: Vec<_> = cells.collect();
        let grid = div()
            .id("icons")
            .flex()
            .flex_wrap()
            .w(px(CELL * COLUMNS))
            .max_h(px(CELL * 7.5))
            .overflow_y_scroll()
            .track_scroll(&icons.scroll)
            .children(cells);
        let slip = slip().p(px(12.)).child(grid);
        Some(slip.into_any_element())
    }
}
