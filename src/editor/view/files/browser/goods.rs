use super::*;
use crate::editor::parcel::amount;

pub(super) const WIDTH: f32 = 272.;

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
    pub(super) fn goods(&self) -> impl IntoElement + use<> {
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
            None => return list,
            Some(Err(error)) => return list.child(trouble(error.clone())),
            Some(Ok(parcel)) => parcel,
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
}
