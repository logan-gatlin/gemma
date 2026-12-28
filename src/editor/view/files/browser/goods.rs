use super::*;
use crate::editor::parcel::amount;
use gpui::PathBuilder;

pub(super) const WIDTH: f32 = 290.;
pub(in super::super) const PRINT: f32 = WIDTH - 28.;
const LINE: f32 = 17.;

fn entry(name: &str, size: Option<u64>) -> Div {
    let size = size.map_or("Size unknown".into(), amount);
    row()
        .gap(px(PAD))
        .child(one_line(div()).flex_1().child(name.to_owned()))
        .child(div().flex_none().text_color(rgb(QUIET)).child(size))
}

fn trouble(text: String) -> Div {
    let sign = row().flex_none().h(px(LINE)).child(dot(ORANGE));
    row()
        .items_start()
        .gap(px(SPACE))
        .child(sign)
        .child(div().min_w_0().child(text))
}

fn coin(goes: bool) -> impl IntoElement {
    let paint = move |view: Bounds<Pixels>, (), window: &mut Window, _: &mut gpui::App| {
        if goes {
            let mut check = PathBuilder::stroke(px(1.8));
            check.move_to(view.origin + pos(4.2, 8.2));
            check.line_to(view.origin + pos(6.9, 10.9));
            check.line_to(view.origin + pos(11.6, 5.4));
            if let Ok(check) = check.build() {
                window.paint_path(check, rgb(INK));
            }
        }
    };
    div()
        .flex_none()
        .size(px(16.))
        .rounded_full()
        .map(|s| match goes {
            true => s.bg(rgb(YELLOW)),
            false => s.border_2().border_color(rgb(QUIET)),
        })
        .child(canvas(|_, _, _| (), paint).size_full())
}

fn choice(goes: bool) -> Div {
    row()
        .mx(px(-SPACE))
        .px(px(SPACE))
        .py(px(TIGHT))
        .gap(px(SPACE))
        .rounded(px(CONTROL_RADIUS))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(PALE)))
        .when(!goes, |s| s.text_color(rgb(QUIET)))
        .child(coin(goes))
}

impl Browser {
    pub(super) fn load(
        &self,
        plan: &Room,
        pixels: f32,
        now: Instant,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let list = column()
            .id("goods")
            .absolute()
            .top(plan.wall.top() + px(PAD))
            .right(px(plan.margin - SPACE))
            .bottom_0()
            .w(px(PRINT + 2. * SPACE))
            .px(px(SPACE))
            .pb(px(SECTION))
            .gap(px(FORM_GAP))
            .text_size(px(SAYING))
            .line_height(px(LINE))
            .overflow_y_scroll();
        let (parcel, packing) = match &self.goods {
            None => {
                let late = |text: Div, time| text.opacity(if time < 1. { 0. } else { 1. });
                let text = div().text_color(rgb(QUIET)).child("Getting it ready");
                return list.child(text.with_animation("ready", Animation::new(PATIENCE), late));
            }
            Some(Err(error)) => return list.child(trouble(error.clone())),
            Some(Ok(Ware::Page(web))) => return list.children(Self::page(web, pixels, now, cx)),
            Some(Ok(Ware::Program(parcel, packing))) => (parcel, packing),
            _ => unreachable!(),
        };
        let left = &packing.left;
        let watch = choice(packing.watch)
            .child("Restart on crash or freeze")
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(Ok(Ware::Program(_, packing))) = &mut this.goods {
                        packing.watch = !packing.watch;
                        cx.notify();
                    }
                }),
            );
        let goods = &parcel.goods;
        let lacking = goods.lacking.iter().map(|lacking| {
            let file = Path::new(&lacking.file).file_name().unwrap_or_default();
            let file = file.to_string_lossy();
            trouble(format!("{} needs {file}, which is missing", lacking.node))
        });
        let own = goods.own.iter().map(|own| {
            let name = Path::new(&own.name).file_name().unwrap_or_default();
            entry(&name.to_string_lossy(), Some(own.size))
        });
        let later = goods.later.iter();
        let mut later =
            later.map(|(name, size)| tipped(entry(name, *size), format!("later-{name}"), name));
        let kept: Vec<_> = goods
            .kept
            .iter()
            .map(|kept| {
                Self::kept(
                    &kept.name,
                    kept.size,
                    &kept.inner,
                    !left.contains(&kept.inner),
                    cx,
                )
            })
            .collect();
        let again =
            (!left.is_empty()).then_some("What you leave out is loaded or worked out again.");
        list.child(heading(
            format!("About {}", amount(parcel.weight(left))),
            16.,
        ))
        .child(watch)
        .children(parcel.warning.map(|text| trouble(text.into())))
        .children(lacking)
        .children(own)
        .child(entry("Gemma", Some(parcel.rest())))
        .when(!kept.is_empty(), |s| {
            s.child(heading("Kept and loaded", 16.).pt(px(PAD)))
                .child(column().gap(px(1.)).children(kept))
                .children(again.map(|text| div().text_color(rgb(QUIET)).child(text)))
        })
        .children(later.next().map(|first| {
            let head = heading("Loaded at the first start", 16.).pt(px(PAD));
            column()
                .gap(px(FORM_GAP))
                .child(head)
                .child(first)
                .children(later)
        }))
    }

    fn kept(name: &str, size: u64, key: &str, goes: bool, cx: &Context<Self>) -> Div {
        let inner = key.to_owned();
        let turn =
            move |this: &mut Self, _: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>| {
                cx.stop_propagation();
                let toggle = |left: &mut std::collections::BTreeSet<String>| {
                    if !left.remove(&inner) {
                        left.insert(inner.clone());
                    }
                };
                match &mut this.goods {
                    Some(Ok(Ware::Program(_, packing))) => toggle(&mut packing.left),
                    Some(Ok(Ware::Page(web))) => {
                        let (plan, mut left) = (web.plan.clone(), web.left.clone());
                        toggle(&mut left);
                        this.goods = None;
                        this.weigh(
                            move |leash| plan.web(leash, left).map(|web| Ware::Page(Arc::new(web))),
                            cx,
                        );
                    }
                    _ => return,
                }
                cx.notify();
            };
        let entry = entry(name, Some(size)).flex_1().min_w_0();
        choice(goes)
            .child(tipped(entry, format!("kept-{key}"), name))
            .on_mouse_down(MouseButton::Left, cx.listener(turn))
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
                .mb(px(TIGHT))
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
            line.mx(px(-SPACE))
                .px(px(SPACE))
                .py(px(TIGHT))
                .rounded(px(CONTROL_RADIUS))
                .cursor_pointer()
                .hover(|s| s.bg(rgb(PALE)))
                .on_mouse_down(MouseButton::Left, cx.listener(see))
        });
        let size = heading(format!("About {}", amount(web.size)), 16.);
        let kept = (!web.plan.kept.is_empty()).then(|| {
            let rows =
                web.plan.kept.iter().map(|(name, _, size)| {
                    Self::kept(name, *size, name, !web.left.contains(name), cx)
                });
            column()
                .gap(px(1.))
                .child(heading("Kept", 16.))
                .children(rows)
        });
        shown
            .into_iter()
            .chain([size])
            .chain(kept)
            .chain(notes)
            .collect()
    }
}
