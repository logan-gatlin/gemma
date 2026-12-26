use gpui_component::input::Input;

use super::{
    plan::{GAP, Mark, Text, UNDER},
    *,
};
use crate::editor::catalog::Destination;

const PILL: f32 = 38.;
const PILL_TOP: f32 = 18.;
const RAIL_TOP: f32 = 88.;
const RAIL: f32 = 112.;
const ENTRY: f32 = 34.;
const ENTRY_GAP: f32 = 4.;
pub(super) const ROUND: f32 = 3.;
const RING: f32 = 3.;
const AWAY: f32 = 0.35;

pub(super) fn write(text: impl Into<String>, Text { size, line }: Text) -> Div {
    div()
        .font_family(fonts::TITLE)
        .font_weight(FontWeight::BOLD)
        .text_size(px(size))
        .line_height(px(line))
        .child(text.into())
}

pub(super) fn write_line(text: impl Into<String>, size: Text) -> Div {
    let tail = px(size.size * 0.1);
    one_line(write(text, size)).pb(tail).mb(-tail)
}

pub(super) fn square(tint: Option<u32>, ring: u32) -> Div {
    let square = div().flex_none().size(px(11.)).rounded(px(2.5));
    match tint {
        Some(CREAM) if ring == FADED => square.bg(rgb(CREAM)).border_1().border_color(rgb(ASH)),
        Some(tint) => square.bg(rgb(tint)),
        None => square.border_2().border_color(rgb(ring)),
    }
}

pub(super) fn edge(color: u32) -> Div {
    let edge = div().absolute().inset_0().rounded(px(ROUND));
    edge.border(px(1.5)).border_color(rgb(color))
}

impl Showroom {
    pub(super) fn sign_under(&self, pointer: Pos, now: Instant) -> Option<String> {
        let (x, y) = (f32::from(pointer.x), f32::from(pointer.y));
        let space = &self.space;
        if x < space.left() {
            let at = y - BAR - RAIL_TOP - f32::from(self.rail.offset().y);
            let inside = at >= 0. && y < f32::from(self.rail.bounds().bottom());
            let at = (at / (ENTRY + ENTRY_GAP)) as usize;
            let sign = self.signs.get(at).filter(|_| inside)?;
            return Some(sign.package.clone()).filter(|package| real(package));
        }
        if x >= space.wall() || y < BAR + plan::SEARCH {
            return None;
        }
        let package = self.plan.sign_at(y - BAR - HEAD + self.scroll.at(now))?;
        Some(package.to_owned()).filter(|package| real(package))
    }
}

fn real(package: &str) -> bool {
    ![stock::LIKELY, stock::LOST, stock::NONE].contains(&package)
}

impl Editor {
    pub(super) fn board(&mut self, live: bool, now: Instant, cx: &mut Context<Self>) -> Div {
        let room = &self.showroom;
        let space = room.space;
        let whole = |v: f32| (v * space.pixels).round() / space.pixels;
        let offset = whole(room.scroll.at(now));
        let left = space.left();
        let shift = room.shift.at(now);
        let (tiles_were, heads_were) = &room.places;
        let seen = |top: f32, bottom: f32| bottom > 0. && top < space.height;
        let wide = space.width - space.side * room.aside.at(now);
        let mut heads = vec![];
        for head in &room.plan.heads {
            let mut top = HEAD + head.top - offset;
            let was = heads_were.iter().find(|(mark, _)| *mark == head.mark);
            if let Some((_, was)) = was.filter(|_| shift < 1.) {
                top = was + (top - was) * shift;
            }
            if seen(top, top + head.bottom - head.top) {
                let line = self.board_head(head.mark, &space, live, cx);
                let line = line.absolute().left(px(left)).top(px(whole(top)));
                heads.push(line.w(px(wide - left - space.right())));
            }
        }
        let name = space.name();
        let near = room.plan.tiles.iter().filter_map(|tile| {
            let mut corner = tile.picture.origin + pos(left, HEAD - offset);
            let was = tiles_were.get(&tile.item.key).filter(|_| shift < 1.);
            if let Some(was) = was {
                corner = *was + (corner - *was) * shift;
            }
            corner.y = px(whole(corner.y.into()));
            let bounds = Bounds::new(corner, tile.picture.size);
            let (top, bottom) = (f32::from(bounds.top()), f32::from(bounds.bottom()));
            seen(top - GAP, bottom + GAP + name.line).then(|| (tile.item.clone(), bounds))
        });
        let near: Vec<_> = near.collect();
        let chosen = room.chosen().map(|key| match room.plan.find(key) {
            Some(_) => key.to_owned(),
            None => key.split('\n').next().unwrap_or(key).to_owned(),
        });
        let mut tiles = vec![];
        for (item, bounds) in near {
            let spot = (On::Wall, item.key.clone());
            let drawn = bounds + pos(0., BAR);
            self.showroom.drawn.borrow_mut().insert(spot.clone(), drawn);
            let marked = chosen.as_ref() == Some(&item.key);
            let over = self.showroom.over.as_ref();
            let over = live && over.is_some_and(|(over, _)| *over == spot);
            let shown = self.demo_picture(&spot, &item, bounds.size, cx);
            let ring = Bounds::new(Pos::default(), bounds.size).dilate(px(2. * RING));
            let ring = cards::place(div(), ring);
            let ring = ring.rounded(px(ROUND + 2. * RING)).border(px(RING));
            let tile = cards::place(div(), bounds)
                .child(shown.rounded(px(ROUND)).child(edge(SEAM)))
                .when(marked, |s| s.child(ring.border_color(rgb(CREAM))))
                .child(
                    self.item_name(&item, name)
                        .absolute()
                        .top(bounds.size.height + px(UNDER))
                        .left_0()
                        .w(bounds.size.width)
                        .text_color(rgb(if marked || over { 0xffffff } else { MIST }))
                        .when(marked, |s| s.font_weight(FontWeight::BOLD)),
                )
                .when(over, |s| {
                    let hand = div().absolute().inset_0().cursor_pointer();
                    s.child(hand.bottom(px(-UNDER - name.line)))
                });
            tiles.push(tile);
        }
        let most = self.showroom.most();
        let bar = self.showroom.scroll.bar(most).filter(|_| live);
        let empty = self.showroom.plan.tiles.is_empty() && self.worker.starting();
        div()
            .absolute()
            .top(px(BAR))
            .bottom_0()
            .left_0()
            .w(px(wide))
            .overflow_hidden()
            .children(heads)
            .children(tiles)
            .when(empty, |s| {
                let text = div().absolute().left(px(left)).top(px(HEAD));
                s.child(text.text_color(rgb(HAZE)).child("Loading nodes"))
            })
            .child(self.board_top(live, cx))
            .child(self.rail(cx))
            .children(bar)
    }

    pub(super) fn item_name(&self, item: &Item, text: Text) -> Div {
        let node = self.worker.library.get(&item.kind);
        let broken = match &item.ware {
            Some(ware) => ware.trouble.is_some(),
            None => node.is_some_and(|node| node.rejected.is_some()),
        };
        row()
            .gap(px(6.))
            .font_family(fonts::TITLE)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(text.size))
            .line_height(px(text.line))
            .when(broken, |s| s.child(dot(ORANGE)))
            .child(one_line(div()).child(item.name.clone()))
            .children(item.origin.clone().map(|origin| {
                one_line(div())
                    .font_weight(FontWeight::NORMAL)
                    .opacity(0.6)
                    .child(origin)
            }))
    }

    fn board_head(&self, mark: Mark, space: &Space, live: bool, cx: &Context<Self>) -> Div {
        let plan = &self.showroom.plan;
        match mark {
            Mark::Sign(shelf) => {
                let Some(sign) = plan.sign(shelf) else {
                    return div();
                };
                let about = match sign.twin {
                    true => sign.package.clone(),
                    false => sign.about.clone(),
                };
                let Text { size, line } = space.about();
                let words = column()
                    .child(write_line(sign.name.clone(), space.title()))
                    .when(!about.is_empty(), |s| {
                        let about = one_line(div()).child(about);
                        let about = about.text_size(px(size)).line_height(px(line));
                        s.child(about.text_color(rgb(MIST)))
                    });
                if sign.package != stock::NONE || !live {
                    return words;
                }
                let write_one = button(
                    "Write this node",
                    YELLOW,
                    cx,
                    |this: &mut Self, window, cx| {
                        this.new_node(Destination::New, window, cx);
                    },
                );
                row()
                    .gap(px(24.))
                    .child(words.flex_1().min_w_0())
                    .child(write_one.flex_none())
            }
            Mark::Row(shelf, at) => {
                let name = plan.shelves[shelf].rows[at].name.clone();
                row()
                    .gap(px(14.))
                    .child(write_line(name.unwrap_or_default(), space.row()))
                    .child(div().flex_1().min_w(px(24.)).h(px(2.)).bg(rgb(SEAM)))
            }
        }
    }

    fn board_top(&self, live: bool, cx: &Context<Self>) -> Div {
        let room = &self.showroom;
        let space = &room.space;
        let input = &room.search;
        let text = input.read(cx).value();
        let hint = match (self.laid.is_some(), room.count) {
            (true, _) => format!(
                "Search {} that fit",
                gemma::words::count(room.count, "node")
            ),
            _ => format!("Search {}", gemma::words::count(room.count, "node")),
        };
        let hint = text.is_empty().then(|| {
            let hint = one_line(div()).child(hint);
            let line = row().absolute().inset_0().text_color(rgb(HAZE));
            line.child(hint)
        });
        let line = if live {
            let look = |line: Input| line.pl_0().pr_0().text_size(px(15.));
            written_line(input, |line| look(line).text_color(rgb(CHALK)))
        } else {
            one_line(div()).child(text.clone())
        };
        let aim = self.aim_words().map(|aim| {
            row()
                .flex_none()
                .max_w(px(space.pill() * 0.5))
                .h(px(28.))
                .ml(px(-9.))
                .pl(px(12.))
                .pr(px(4.))
                .gap(px(4.))
                .rounded_full()
                .bg(rgb(YELLOW))
                .text_color(rgb(INK))
                .child(one_line(bold(aim, 13.5)))
                .child(cross(INK, cx, Self::drop_aim))
        });
        let glass = aim.is_none();
        let pill = row()
            .h(px(PILL))
            .px(px(14.))
            .gap(px(11.))
            .rounded_full()
            .bg(rgb(PATCH))
            .text_size(px(15.))
            .when(glass, |s| s.child(symbol("search.svg", px(16.), HAZE)))
            .children(aim)
            .child(line.relative().flex_1().min_w_0().children(hint))
            .when(live && !text.is_empty(), |s| {
                s.child(cross(CHALK, cx, Self::clear_search).mr(px(-4.)))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.focus_search(window, cx);
                }),
            );
        let fog = |alpha: u32| INSIDE << 8 | alpha;
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(HEAD))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(62.))
                    .bg(rgb(INSIDE)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(62.))
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .bg(fade(180., fog(0xff), fog(0))),
            )
            .child(
                pill.absolute()
                    .top(px(PILL_TOP))
                    .left(px(space.left()))
                    .w(px(space.pill())),
            )
    }

    fn rail(&mut self, cx: &Context<Self>) -> Div {
        let room = &mut self.showroom;
        let space = room.space;
        let searched = room.order.as_ref().is_some_and(|order| !order.blank());
        let standing = room.plan.standing(room.scroll.end(), &space);
        let standing = standing.filter(|_| !searched).map(str::to_owned);
        if standing != room.standing {
            let at = |package: &String| room.signs.iter().position(|it| it.package == *package);
            if let Some(at) = standing.as_ref().and_then(at) {
                room.rail.scroll_to_item(at);
            }
            room.standing = standing;
        }
        let size = if space.large() { 15.5 } else { 14.5 };
        let entry = |text: &str, on: bool, mark: Option<Div>| {
            row()
                .flex_none()
                .h(px(ENTRY))
                .px(px(12.))
                .gap(px(9.))
                .rounded_full()
                .cursor_pointer()
                .font_family(fonts::TITLE)
                .font_weight(if on {
                    FontWeight::BOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_size(px(size))
                .children(mark)
                .child(one_line(div()).child(text.to_owned()))
        };
        let entries = room.signs.iter().map(|sign| {
            let on = room.standing.as_ref() == Some(&sign.package);
            let tint = tint(&sign.package);
            let here = room.plan.has(&sign.package);
            let package = sign.package.clone();
            let line = entry(&sign.name, on, (!on).then(|| square(tint, MIST)));
            let line = if on {
                let face = tint.unwrap_or(CREASE);
                line.bg(rgb(face)).text_color(rgb(ink(face)))
            } else {
                line.text_color(rgb(MIST))
                    .hover(|s| s.text_color(rgb(0xffffff)))
            };
            line.when(!here, |s| s.opacity(AWAY)).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.focus_search(window, cx);
                    let room = &mut this.showroom;
                    if let Some(top) = room.plan.start(&package) {
                        room.scroll.go(top, room.most());
                    }
                    this.redraw(cx);
                }),
            )
        });
        let packages = matches!(room.page, Page::Packages | Page::Package(_));
        let last = entry("Packages", packages, None)
            .mt(px(14.))
            .text_color(rgb(if packages { CHALK } else { HAZE }))
            .hover(|s| s.text_color(rgb(0xffffff)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.focus_search(window, cx);
                    this.show_package(None, cx);
                }),
            );
        let entries: Vec<_> = entries.collect();
        column()
            .absolute()
            .left(px(if space.small() { 8. } else { 16. }))
            .top(px(RAIL_TOP))
            .bottom(px(12.))
            .w(px(RAIL))
            .child(
                column()
                    .id("library-rail")
                    .size_full()
                    .gap(px(ENTRY_GAP))
                    .overflow_y_scroll()
                    .track_scroll(&room.rail)
                    .children(entries)
                    .child(last),
            )
    }
}
