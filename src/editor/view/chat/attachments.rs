use super::*;
use crate::editor::hand::chat::{Attachment, sign};
use gpui::{ClipboardEntry, ExternalPaths};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
};

enum Source {
    File(PathBuf),
    Data(Vec<u8>),
}

fn picture(source: Source) -> Option<Attachment> {
    use ::image::{ImageReader, codecs::png::PngEncoder, imageops::FilterType};
    let data = match source {
        Source::File(path) => {
            let meta = path.metadata().ok()?;
            if !meta.is_file() || meta.len() > 64 << 20 {
                return None;
            }
            std::fs::read(path).ok()?
        }
        Source::Data(data) => data,
    };
    let mut reader = ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut limits = ::image::Limits::default();
    limits.max_alloc = Some(256 << 20);
    reader.limits(limits);
    let mut image = reader.decode().ok()?;
    if image.width().max(image.height()) > 1440 {
        image = image.resize(1440, 1440, FilterType::Triangle);
    }
    let mut bytes = vec![];
    image
        .to_rgba8()
        .write_with_encoder(PngEncoder::new(&mut bytes))
        .ok()?;
    let file = sign(&bytes) + ".png";
    let image = gpui::Image::from_bytes(gpui::ImageFormat::Png, bytes);
    Some(Attachment::Image {
        file,
        image: Some(Arc::new(image)),
    })
}

impl Tabs {
    pub(super) fn paste_chat(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        self.hand.panel.typing = true;
        for data in item.entries() {
            match data {
                ClipboardEntry::Image(image) => {
                    return self.attach(Source::Data(image.bytes.clone()), cx);
                }
                ClipboardEntry::ExternalPaths(paths) => return self.drop_pictures(paths, cx),
                _ => {}
            }
        }
        if let Some(text) = item.text() {
            let room = self.here();
            let draft = self.hand.panel.drafts.entry(room).or_default();
            draft.buffer.paste(&text, false);
            cx.notify();
        }
    }

    pub(super) fn drop_pictures(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        for path in paths.paths() {
            self.attach(Source::File(path.clone()), cx);
        }
    }

    fn attach(&mut self, source: Source, cx: &mut Context<Self>) {
        let room = self.here();
        let draft = self.hand.panel.drafts.entry(room).or_default();
        if draft.loading
            + draft
                .attachments
                .iter()
                .filter(|a| matches!(a, Attachment::Image { .. }))
                .count()
            >= 4
        {
            draft.notice = Some("Send up to four pictures at once.".into());
            cx.notify();
            return;
        }
        draft.loading += 1;
        self.hand.panel.typing = true;
        cx.notify();
        let result = cx.background_spawn(async move { picture(source) });
        cx.spawn(async move |tabs, cx| {
            let image = result.await;
            let _ = tabs.update(cx, |tabs, cx| {
                let Some(draft) = tabs.hand.panel.drafts.get_mut(&room) else {
                    return;
                };
                draft.loading -= 1;
                if let Some(image) = image {
                    draft.attachments.push(image);
                    draft.notice = None;
                } else {
                    draft.notice = Some("This picture could not be opened.".into());
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn attach_cards(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let Ok(desk) = self.know(cx) else { return };
        let names = self.hand.names(desk);
        let cards: Vec<_> = ids
            .into_iter()
            .filter_map(|id| {
                let name = names.of(&id)?.to_owned();
                Some(Attachment::Card { id, name })
            })
            .collect();
        let room = self.here();
        let draft = self.hand.panel.drafts.entry(room).or_default();
        for card in cards {
            if !draft.attachments.iter().any(|a| {
                matches!((a,&card),
                (Attachment::Card{id,..},Attachment::Card{id:other,..}) if id==other)
            }) {
                draft.attachments.push(card);
            }
        }
        self.hand.panel.typing = true;
        cx.notify();
    }
}

fn face(editor: &mut Editor, id: &str, cx: &mut Context<Editor>) -> Option<Div> {
    editor.worker.snapshot.interfaces.get(id)?;
    let size = editor.shown(id)?.bounds.size;
    let scale = (px(54.) / size.width).min(px(40.) / size.height).min(1.);
    let size = gpui::size(size.width * scale, size.height * scale);
    let card = editor.at_scale(scale, |editor| editor.stocked(id, Cut::Whole, cx))?;
    Some(
        div()
            .relative()
            .w(size.width)
            .h(size.height)
            .overflow_hidden()
            .child(cards::place(card, Bounds::new(Pos::default(), size))),
    )
}

pub(super) fn show(
    items: &[Attachment],
    folder: Option<&Path>,
    room: usize,
    editor: &gpui::Entity<Editor>,
    cx: &mut Context<Tabs>,
) -> Div {
    let draft = folder.is_none();
    let mut parts = row().w_full().flex_wrap().gap(px(5.));
    for (at, attachment) in items.iter().enumerate() {
        let mut chip = row().gap(px(5.)).p(px(4.)).rounded(px(7.)).bg(rgb(CREAM));
        match attachment {
            Attachment::Card { id, name } => {
                let id = id.clone();
                let name = name.clone();
                let face = editor.update(cx, |editor, cx| face(editor, &id, cx));
                chip = chip.child(
                    row()
                        .gap(px(6.))
                        .relative()
                        .cursor_pointer()
                        .children(face)
                        .child(bold(name.clone(), 12.))
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .occlude()
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |tabs, _, window, cx| {
                                        cx.stop_propagation();
                                        tabs.visit_card(&name, Some(&id), window, cx);
                                    }),
                                ),
                        ),
                );
            }
            Attachment::Image { file, image } => {
                let image = match (image, folder) {
                    (Some(image), _) => gpui::img(image.clone()),
                    (None, Some(folder)) => gpui::img(folder.join(file)),
                    (None, None) => continue,
                };
                let side = if draft { 56. } else { 144. };
                chip = chip.child(
                    image
                        .object_fit(gpui::ObjectFit::Contain)
                        .rounded(px(4.))
                        .max_w(px(side))
                        .max_h(px(side)),
                );
            }
        }
        if draft {
            chip = chip.child(cross(FADED, cx, move |this, _, cx| {
                let draft = this.hand.panel.drafts.entry(room).or_default();
                if at < draft.attachments.len() {
                    draft.attachments.remove(at);
                }
                cx.notify();
            }));
        }
        parts = parts.child(chip);
    }
    parts
}
