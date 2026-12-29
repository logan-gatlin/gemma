use super::{
    plan::{GAP, Mark, UNDER},
    *,
};
use crate::editor::catalog::Destination;

const RAIL_TOP: f32 = HEAD + SPACE;
const RAIL: f32 = 112.;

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

pub(super) fn title_line(text: impl Into<String>, Text { size, line }: Text) -> Div {
    one_line(heading(text, size).line_height(px(line)))
}

pub(super) fn band(name: &str, face: u32, text: Text) -> Div {
    heading(name, text.size)
        .line_height(px(text.line))
        .px(px(PAD))
        .rounded(px(BAND_RADIUS))
        .bg(rgb(face))
        .text_color(rgb(palette::band_ink(face)))
        .when(face == CREAM, |s| s.child(outline(BAND_RADIUS, RULE)))
}

pub(super) fn square(tint: Option<u32>, ring: u32) -> Div {
    let square = div().flex_none().size(px(11.)).rounded(px(2.5));
    match tint {
        Some(tint) => square.bg(rgb(tint)).border_1().border_color(rgb(ring)),
        None => square.border_2().border_color(rgb(ring)),
    }
}

pub(super) fn edge(color: u32) -> Div {
    outline(SHEET_RADIUS, color)
}

impl Showroom {
    pub(super) fn sign_under(&self, pointer: Pos, now: Instant) -> Option<String> {
        let x = self.board_x(pointer)?;
        let y = f32::from(pointer.y);
        let space = &self.space;
        if x < space.left() {
            let at = y - BAR - RAIL_TOP - f32::from(self.rail.offset().y);
            let inside = at >= 0. && y < f32::from(self.rail.bounds().bottom());
            let at = (at / (ENTRY_HEIGHT + TIGHT)) as usize;
            let (sign, _) = self.packages.get(at).filter(|_| inside)?;
            return Some(sign.package.clone()).filter(|package| real(package));
        }
        if y < BAR + plan::SEARCH || !self.scroll.landed(now) {
            return None;
        }
        let package = self.plan.sign_at(y - BAR - HEAD + self.scroll.at(now))?;
        Some(package.to_owned()).filter(|package| real(package))
    }
}

fn real(package: &str) -> bool {
    ![stock::LIKELY, stock::LOST, stock::NONE].contains(&package)
}

#[derive(PartialEq)]
struct State {
    shift: f32,
    offset: f32,
    shown: f32,
    leaving: Option<(f32, f32)>,
    over: Option<Spot>,
    chosen: Option<String>,
    frames: Vec<(gpui::ImageId, f32)>,
}

type Pictures = HashMap<String, Keep<(Option<gpui::ImageId>, bool, bool)>>;

#[derive(Default)]
pub(super) struct Cache {
    view: Option<Entity<Board>>,
    state: Option<State>,
    kept: Pictures,
    visible: Vec<Wanted>,
    pub(super) pending: Vec<Wanted>,
}

impl Cache {
    pub(super) fn invalidate(&mut self) {
        self.state = None;
    }

    pub(super) fn developed(&mut self, wanted: &Wanted) -> bool {
        let visible = self.visible.contains(wanted);
        if visible {
            self.invalidate();
        }
        visible
    }
}

struct Board {
    editor: WeakEntity<Editor>,
    now: Instant,
}

impl Render for Board {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.editor
            .update(cx, |editor, cx| editor.board(self.now, window, cx))
            .unwrap_or_else(|_| div())
    }
}

impl Editor {
    pub(super) fn board_frame(&mut self, now: Instant, cx: &mut Context<Self>) -> Div {
        let editor = cx.weak_entity();
        let room = &mut self.showroom;
        let shift = room.pages.board;
        let state = State {
            shift,
            offset: room.scroll.at(now),
            shown: room.scroll.shown(now),
            leaving: room.scroll.leaving(now),
            chosen: room.chosen().map(str::to_owned),
            over: room
                .over
                .as_ref()
                .filter(|_| !room.scroll.moving(now))
                .map(|(spot, _)| spot.clone()),
            frames: room
                .reels
                .iter()
                .filter_map(|reel| {
                    let (frame, shown) = reel.shown(now)?;
                    Some((frame.id, shown))
                })
                .collect(),
        };
        let view = room
            .board
            .view
            .get_or_insert_with(|| cx.new(|_| Board { editor, now }));
        if room.board.state.as_ref() != Some(&state) {
            room.board.state = Some(state);
            view.update(cx, |board, cx| {
                board.now = now;
                cx.notify();
            });
        }
        let grid = AnyView::from(view.clone()).cached(StyleRefinement::default().size_full());
        div()
            .absolute()
            .top(px(BAR))
            .bottom_0()
            .left(px(shift))
            .w_full()
            .overflow_hidden()
            .child(grid)
            .child(self.board_top(cx))
    }

    fn board(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let room = &self.showroom;
        let space = room.space;
        let left = space.left();
        let bar = room.scroll.bar(room.most());
        let empty = room.plan.tiles.is_empty() && self.worker.starting();
        let (offset, shown) = (room.scroll.at(now), room.scroll.shown(now));
        let landed = room.scroll.landed(now);
        let leaving = room.scroll.leaving(now);
        room.drawn.borrow_mut().retain(|(on, _), _| *on != On::Wall);
        let start = room.wanted.len();
        let setting = Rc::new(Setting::of(window));
        let leaving = leaving.map(|(offset, shown)| {
            let stretch = self
                .stretch(offset, false, &setting, window, cx)
                .id("leaving");
            passage::fading(stretch, shown).heard(false)
        });
        let stretch = self.stretch(offset, true, &setting, window, cx);
        let room = &mut self.showroom;
        room.board.pending = room.wanted.split_off(start);
        room.board.visible.clone_from(&room.board.pending);
        let drawn = room.drawn.borrow();
        room.board
            .kept
            .retain(|key, _| drawn.contains_key(&(On::Wall, key.clone())));
        drop(drawn);
        let photos = std::mem::take(&mut room.photos);
        self.develop_photos(&photos, self.photo_room(), cx);
        self.fetch_stills(cx);
        let margin = |width| div().w(px(width)).h_full().bg(rgb(BLUE));
        let top = div()
            .flex_1()
            .h(px(plan::SEARCH))
            .bg(rgb(BLUE))
            .pt(px(plan::TOP))
            .child(div().size_full().rounded_t(px(SHEET_RADIUS)).bg(rgb(CREAM)));
        let frame = div()
            .absolute()
            .inset_0()
            .flex()
            .child(margin(left - INSET))
            .child(top)
            .child(margin(space.margin()));
        div()
            .relative()
            .size_full()
            .child(frame)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .top(px(plan::SEARCH))
                    .overflow_hidden()
                    .children(leaving)
                    .child(passage::fading(stretch, shown).heard(landed)),
            )
            .when(empty, |s| {
                let text = div().absolute().left(px(left)).top(px(HEAD));
                s.child(text.text_color(rgb(FADED)).child("Loading nodes"))
            })
            .child(self.rail(cx))
            .children(bar)
    }

    fn stretch(
        &mut self,
        offset: f32,
        stays: bool,
        setting: &Rc<Setting>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let room = &self.showroom;
        let space = room.space;
        let whole = |v: f32| (v * space.pixels).round() / space.pixels;
        let offset = whole(offset);
        let left = space.left();
        let (start, end) = (offset + plan::SEARCH - HEAD, offset + space.height - HEAD);
        let mut heads = vec![];
        let entries = &room.plan.heads;
        let above = entries.partition_point(|head| head.bottom <= start);
        for head in entries[above..].iter().take_while(|head| head.top < end) {
            let top = HEAD + head.top - offset;
            let line = self
                .board_head(head.mark, &space, cx)
                .absolute()
                .left(px(left + head.left))
                .top(px(whole(top) - plan::SEARCH));
            heads.push(line.w(px(head.width)));
        }
        let name = space.name();
        let tiles = &room.plan.tiles;
        let above = tiles
            .partition_point(|tile| f32::from(tile.picture.bottom()) + GAP + name.line <= start);
        let visible = tiles[above..]
            .iter()
            .take_while(|tile| f32::from(tile.picture.top()) - GAP < end);
        let near = visible.map(|tile| {
            let mut corner = tile.picture.origin + pos(left, HEAD - offset);
            corner.y = px(whole(corner.y.into()));
            let bounds = Bounds::new(corner, tile.picture.size);
            (tile.item.clone(), bounds)
        });
        let near: Vec<_> = near.collect();
        let chosen = room.chosen().and_then(|key| room.plan.ring(key));
        let chosen = chosen.map(str::to_owned);
        let mut tiles = vec![];
        let mut kept = std::mem::take(&mut self.showroom.board.kept);
        for (item, bounds) in near {
            let spot = (On::Wall, item.key.clone());
            if stays {
                let drawn = bounds + pos(self.showroom.pages.board, BAR);
                self.showroom.drawn.borrow_mut().insert(spot.clone(), drawn);
            }
            let marked = chosen.as_ref() == Some(&item.key);
            let over = self
                .showroom
                .board
                .state
                .as_ref()
                .and_then(|state| state.over.as_ref());
            let over = stays && over == Some(&spot);
            let tile = cards::place(div(), bounds - pos(0., plan::SEARCH));
            if let Some(chosen) = self.showroom.rack.chosen.get(&item.kind).cloned() {
                self.ask_cast(&chosen, cx);
            }
            let demo = self.demo_of(&item).cloned();
            let fixed = demo.filter(|demo| {
                !self.showroom.reels.iter().any(|reel| {
                    demo.film.as_ref() == Some(&reel.film) && reel.shown(Instant::now()).is_some()
                })
            });
            let print = fixed.and_then(|demo| {
                let still = self.still(&demo, bounds.size);
                let state = (still.as_ref().map(|image| image.id), marked, over);
                let keep = kept.entry(item.key.clone()).or_default();
                keep.get(state, setting, window, |_, window| {
                    Print::new(bounds.size, 1., window, cx, |_| {
                        let shown = div()
                            .relative()
                            .size_full()
                            .bg(rgb(TILE))
                            .children(still.as_ref().map(filled));
                        Some(self.board_tile(&item, bounds.size, shown, marked, over))
                    })
                })
            });
            let tile = match print {
                Some(print) => tile.child(print.show(Pose::STILL)),
                None => {
                    let shown = self.demo_picture(&spot, &item, bounds.size, cx);
                    tile.child(self.board_tile(&item, bounds.size, shown, marked, over))
                }
            };
            let tile = tile
                .when(marked, |s| s.child(focus_ring(SHEET_RADIUS, None)))
                .when(over, |s| {
                    let hand = div().absolute().inset_0().cursor_pointer();
                    s.child(hand.bottom(px(-UNDER - name.line)))
                });
            tiles.push(tile);
        }
        self.showroom.board.kept = kept;
        div().absolute().inset_0().children(heads).children(tiles)
    }

    fn board_tile(
        &self,
        item: &Item,
        size: gpui::Size<Pixels>,
        shown: Div,
        marked: bool,
        over: bool,
    ) -> Div {
        div()
            .relative()
            .size_full()
            .child(shown.rounded(px(SHEET_RADIUS)).child(edge(RULE)))
            .child(
                self.item_name(item, self.showroom.space.name())
                    .absolute()
                    .top(size.height + px(UNDER))
                    .left_0()
                    .w(size.width)
                    .text_color(rgb(if marked || over { FOCUS } else { INK }))
                    .when(marked, |s| s.font_weight(FontWeight::BOLD)),
            )
    }

    pub(super) fn item_name(&self, item: &Item, text: Text) -> Div {
        let node = self.worker.library.get(&item.kind);
        let ware = item.ware.as_ref();
        let broken = ware.is_some_and(|ware| ware.trouble.is_some() || ware.broken.is_some())
            || node.is_some_and(|node| node.rejected.is_some());
        row()
            .gap(px(SMALL_GAP))
            .font_family(fonts::TITLE)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(text.size))
            .line_height(px(text.line))
            .when(broken, |s| s.child(dot(ORANGE)))
            .child(one_line(div()).child(item.name.clone()))
            .children(item.origin.clone().map(|origin| {
                one_line(div())
                    .font_weight(FontWeight::NORMAL)
                    .text_color(rgb(FADED))
                    .child(origin)
            }))
    }

    fn board_head(&self, mark: Mark, space: &Space, cx: &Context<Self>) -> Div {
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
                    .child(one_line(band(
                        &sign.name,
                        tint(&sign.package).unwrap_or(CREASE),
                        space.title(),
                    )))
                    .when(!about.is_empty(), |s| {
                        let about = one_line(div()).child(about);
                        let about = about.text_size(px(size)).line_height(px(line));
                        s.child(about.text_color(rgb(FADED)))
                    });
                if sign.package != stock::NONE {
                    return words;
                }
                let write_one = action_button(
                    "Write this node",
                    YELLOW,
                    cx,
                    |this: &mut Self, window, cx| {
                        this.new_node(Destination::New, window, cx);
                    },
                );
                row()
                    .gap(px(SECTION))
                    .child(words.flex_1().min_w_0())
                    .child(write_one.flex_none())
            }
            Mark::Row(shelf, at) => {
                let name = plan.shelves[shelf].rows[at].name.clone();
                row()
                    .gap(px(INSET))
                    .child(title_line(name.unwrap_or_default(), space.row()))
                    .child(div().flex_1().min_w(px(24.)).h(px(1.)).bg(rgb(RULE)))
            }
        }
    }

    fn board_top(&self, cx: &Context<Self>) -> Div {
        let room = &self.showroom;
        let space = &room.space;
        let input = &room.search;
        let clears = !input.read(cx).value().is_empty();
        let hint = match (self.laid.is_some(), room.count) {
            (true, _) => format!(
                "Search {} that fit",
                gemma::words::count(room.count, "node")
            ),
            _ => format!("Search {}", gemma::words::count(room.count, "node")),
        };
        let aim = self.aim_words().map(|aim| {
            row()
                .flex_none()
                .max_w(px(space.search_width() * 0.5))
                .h(px(28.))
                .ml(px(-9.))
                .pl(px(PAD))
                .pr(px(TIGHT))
                .gap(px(TIGHT))
                .rounded(px(CONTROL_RADIUS))
                .bg(rgb(YELLOW))
                .text_color(rgb(INK))
                .child(one_line(bold(aim, palette::SAYING)))
                .child(cross(INK, cx, Self::drop_aim))
        });
        let glass = aim.is_none();
        entry_frame(input, room.chosen().is_none(), cx)
            .absolute()
            .top(px(plan::TOP + INSET))
            .left(px(space.left()))
            .w(px(space.search_width()))
            .when(glass, |s| s.child(symbol("search.svg", px(16.), FADED)))
            .children(aim)
            .child(entry_text(input, hint, true, cx))
            .when(clears, |s| {
                s.child(cross(INK, cx, Self::clear_search).mr(px(-4.)))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.focus_search(window, cx);
                }),
            )
    }

    pub(super) fn jump_to_package(
        &mut self,
        package: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_search(window, cx);
        if !self.showroom.plan.has(package) {
            self.clear_search(window, cx);
            self.restock(cx);
        }
        let room = &mut self.showroom;
        if let Some(top) = room.plan.start(package) {
            let key = room.plan.first_in(package).map(str::to_owned);
            room.told = false;
            room.show(key.map_or(Page::Cover, Page::Node));
            room.scroll.leap(top, room.most(), room.space.height);
        }
        self.redraw(cx);
    }

    fn rail(&mut self, cx: &Context<Self>) -> Div {
        let room = &mut self.showroom;
        let space = room.space;
        let searched = room.order.as_ref().is_some_and(|order| !order.blank());
        let standing = room.plan.standing(room.scroll.end());
        let standing = standing.filter(|_| !searched).map(str::to_owned);
        if standing != room.standing {
            let at = |package: &String| {
                room.packages
                    .iter()
                    .position(|(it, _)| it.package == *package)
            };
            if let Some(at) = standing.as_ref().and_then(at) {
                room.rail.scroll_to_item(at);
            }
            room.standing = standing;
        }
        let size = space.name().size;
        let entry = |text: &str, on: bool, mark: Option<Div>| {
            row()
                .flex_none()
                .h(px(ENTRY_HEIGHT))
                .px(px(PAD))
                .gap(px(SPACE))
                .rounded(px(CONTROL_RADIUS))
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
        let entries = room.packages.iter().map(|(sign, _)| {
            let on = room.standing.as_ref() == Some(&sign.package);
            let tint = tint(&sign.package);
            let here = room.plan.has(&sign.package);
            let package = sign.package.clone();
            let line = entry(&sign.name, on, (!on).then(|| square(tint, MIST)));
            let line = if on {
                let face = tint.unwrap_or(CREASE);
                line.bg(rgb(face)).text_color(rgb(palette::band_ink(face)))
            } else {
                line.text_color(rgb(if here { CHALK } else { MIST }))
                    .hover(|s| s.text_color(rgb(palette::WHITE)))
            };
            line.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.jump_to_package(&package, window, cx);
                }),
            )
        });
        let packages = matches!(room.page, Page::Packages | Page::Package(_));
        let last = entry("Packages", packages, None)
            .mt(px(INSET))
            .text_color(rgb(if packages { CHALK } else { MIST }))
            .hover(|s| s.text_color(rgb(palette::WHITE)))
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
            .left(px(if space.small() { SPACE } else { INSET }))
            .top(px(RAIL_TOP))
            .bottom(px(12.))
            .w(px(RAIL))
            .child(
                column()
                    .id("library-rail")
                    .size_full()
                    .gap(px(TIGHT))
                    .overflow_y_scroll()
                    .track_scroll(&room.rail)
                    .children(entries)
                    .child(last),
            )
    }
}
