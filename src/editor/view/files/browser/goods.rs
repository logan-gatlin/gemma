use super::*;
use crate::editor::parcel::amount;

pub(super) const WIDTH: f32 = 272.;
pub(in super::super) const PRINT: f32 = WIDTH - 8. - ADD_INSET;

fn entry(name: &str, size: u64) -> Div {
    row()
        .gap(px(12.))
        .child(one_line(div()).flex_1().child(name.to_owned()))
        .child(div().flex_none().text_color(rgb(MIST)).child(amount(size)))
}

fn trouble(text: String) -> Div {
    let sign = row().flex_none().h(px(LINE)).child(dot(ORANGE));
    row()
        .items_start()
        .gap(px(8.))
        .child(sign)
        .child(div().min_w_0().child(text))
}

impl Browser {
    pub(super) fn load(
        &self,
        pixels: f32,
        now: Instant,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let list = column()
            .id("goods")
            .absolute()
            .top(px(self.head_height()))
            .right_0()
            .bottom_0()
            .w(px(WIDTH))
            .pt(px(17.))
            .pr(px(ADD_INSET))
            .pb(px(16.))
            .pl(px(8.))
            .gap(px(9.))
            .text_size(px(SAYING))
            .line_height(px(LINE))
            .overflow_y_scroll();
        let parcel = match &self.goods {
            None => {
                let late = |text: Div, time| text.opacity(if time < 1. { 0. } else { 1. });
                let text = div().text_color(rgb(MIST)).child("Getting it ready");
                return list.child(text.with_animation("ready", Animation::new(PATIENCE), late));
            }
            Some(Err(error)) => return list.child(trouble(error.clone())),
            Some(Ok(Goods::Page(web))) => return list.children(Self::page(web, pixels, now, cx)),
            Some(Ok(Goods::Program(parcel))) => parcel,
        };
        let goods = &parcel.goods;
        let lacking = goods.lacking.iter().map(|lacking| {
            let file = Path::new(&lacking.file).file_name().unwrap_or_default();
            let file = file.to_string_lossy();
            trouble(format!("{} needs {file}, which is missing", lacking.node))
        });
        let own = goods.own.iter().map(|own| {
            let name = Path::new(&own.name).file_name().unwrap_or_default();
            entry(&name.to_string_lossy(), own.size)
        });
        let later = goods.later.iter();
        let mut later = later.map(|later| entry(&later.name, later.size));
        list.child(bold(format!("About {}", amount(parcel.size)), WORD))
            .children(lacking)
            .children(own)
            .child(entry("Gemma", parcel.rest()))
            .children(later.next().map(|first| {
                let head = bold("Loaded at the first start", WORD).pt(px(12.));
                column()
                    .gap(px(9.))
                    .child(head)
                    .child(first)
                    .children(later)
            }))
    }

    fn page(web: &Web, pixels: f32, now: Instant, cx: &Context<Self>) -> Vec<Div> {
        let shown = web.likeness.as_ref().map(|likeness| {
            let (_, height) = likeness.extent().unwrap_or((0, 0));
            let height = height as f32 / pixels;
            let room = Bounds::new(Pos::default(), gpui::size(px(PRINT), px(height)));
            let old = now - Duration::from_secs(1);
            let print = wall::print(
                Some((Some(likeness), old)),
                room,
                1. / pixels,
                || div().into_any_element(),
                now,
            );
            div()
                .flex_none()
                .w_full()
                .h(px(height))
                .mb(px(4.))
                .child(print)
        });
        let notes = web.notes.iter().map(|note| {
            let line = trouble(note.text.clone());
            let Some(card) = note.card.clone() else {
                return line;
            };
            let text = note.text.clone();
            let see =
                move |_: &mut Self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>| {
                    cx.stop_propagation();
                    cx.emit(BrowserEvent::See(card.clone(), text.clone()));
                };
            line.mx(px(-8.))
                .px(px(8.))
                .py(px(4.))
                .rounded(px(8.))
                .cursor_pointer()
                .hover(|s| s.bg(paper::lit()))
                .on_mouse_down(MouseButton::Left, cx.listener(see))
        });
        let size = bold(format!("About {}", amount(web.size)), WORD);
        shown.into_iter().chain([size]).chain(notes).collect()
    }
}
