use super::{
    art::Art,
    instruments::{AMBER, MINT, ramp, readout, shadow},
    menu::{Choice, Item, Page, Whose},
    nine::{Emblem, Heart},
    palette::{CREAM, FADED, INK, SKY, VIOLET, YELLOW},
    *,
};
use crate::{
    editor::motion,
    peers::{Home, Lamp, Step},
};

const BOARD: gpui::Size<f32> = gpui::Size {
    width: 64.,
    height: 48.,
};
const SOCKET: [f32; 2] = [38., 48.];
const LINE: f32 = 18.;
const FLAG: f32 = 18.;
const REACH: f32 = 26.;
const JACKET: u32 = 0xb9c2c6;
const EDGE: u32 = 0x566268;
const DARK: u32 = 0x39434a;

#[derive(Default)]
pub(in crate::editor) struct Leads(HashMap<String, (Home, motion::Slide)>);

fn bend(from: Pos, to: Pos) -> Vec<Pos> {
    let (a, b) = (point(from.x, to.y + (from.y - to.y) * 0.25), to);
    let last = point(from.x + (to.x - from.x) * 0.25, to.y);
    let steps = 14;
    let curve = (0..=steps).map(|n| {
        let t = n as f32 / steps as f32;
        let u = 1. - t;
        let [p, q, r, s] = [u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t];
        from * p + a * q + last * r + b * s
    });
    curve.collect()
}

fn hose(line: &[Pos], half: f32) -> [Vec<Pos>; 2] {
    let side = |n: usize| {
        let (before, after) = (line[n.saturating_sub(1)], line[(n + 1).min(line.len() - 1)]);
        let along = after - before;
        let long = f32::from(along.x).hypot(f32::from(along.y)).max(0.01);
        point(-along.y, along.x) * (half / long)
    };
    let edge = |way: f32| (0..line.len()).map(move |n| line[n] + side(n) * way);
    [edge(1.).collect(), edge(-1.).collect()]
}

fn wiring(lamp: Option<u32>, out: f32, scale: f32) -> Div {
    let board = drawing(scale, move |bounds, scale, pen| {
        let at = |x: f32, y: f32| bounds.origin + pos(x, y) * scale;
        let block = |x: f32, y: f32, w: f32, h: f32| {
            Bounds::new(at(x, y), size(px(w * scale), px(h * scale)))
        };
        let [x, y] = [SOCKET[0], SOCKET[1] - 8.];
        let (sin, cos) = (-0.34 * out).sin_cos();
        let plug = |across: f32, up: f32| {
            let up = up + 9. * out;
            at(
                x - 3. * out + across * cos + up * sin,
                y - up * cos + across * sin,
            )
        };
        let line = bend(plug(0., 11.), at(0., BOARD.height - LINE - FLAG / 2.));
        for (half, color) in [(2.1, EDGE), (1.3, JACKET)] {
            pen.ribbon(hose(&line, half * scale), rgb(color));
        }
        let shell = |a: f32, b: f32, low: f32, high: f32| {
            [plug(a, low), plug(b, low), plug(b, high), plug(a, high)]
        };
        pen.polygon(shell(-2.6, 2.6, 7., 12.5), rgb(EDGE));
        pen.polygon(shell(-4.6, 4.6, -5., 8.), rgb(0xdfe5e6));
        for wire in [-2.7, -0.9, 0.9, 2.7] {
            pen.polygon(shell(wire - 0.45, wire + 0.45, -5., 1.5), rgb(0xc9a24a));
        }
        pen.polygon(shell(-1.7, 1.7, 2.5, 6.8), rgb(0xffffff));
        let (left, top) = (x - 11., y);
        let case = block(left, top, 28., 10.);
        pen.shadow(case, px(2.5 * scale), shadow(scale, 1.5, 3., 0x00000080));
        pen.quad(fill(case, ramp(0xf8f9f6, 0x9ca2a4)).corner_radii(px(2.5 * scale)));
        let mouth = block(left + 4.5, top + 2., 13., 6.);
        pen.quad(fill(mouth, rgb(0x161c1f)).corner_radii(px(1. * scale)));
        let glass = block(left + 20.5, top + 2.7, 4.6, 4.6);
        if let Some(color) = lamp {
            pen.shadow(
                glass,
                px(2.3 * scale),
                shadow(scale, 0., 7., color << 8 | 0xb0),
            );
        }
        pen.quad(fill(glass, rgb(lamp.unwrap_or(DARK))).corner_radii(px(2.3 * scale)));
    });
    div()
        .absolute()
        .bottom_0()
        .right_0()
        .w(px(BOARD.width * scale))
        .h(px(BOARD.height * scale))
        .child(board.size_full())
}

fn told(home: &Home) -> String {
    let Some(name) = home.name.as_ref().filter(|_| home.trouble.is_none()) else {
        return String::new();
    };
    match (home.lamp, home.late) {
        (Lamp::On, Some(late)) => {
            let late = late.as_secs_f64() * 1e3;
            format!("Runs on {name}, {late:.1} ms away")
        }
        (Lamp::On, None) => format!("Runs on {name}"),
        (Lamp::Loads, _) => format!("{name} gets ready"),
        (Lamp::Off, _) => format!("Calls {name}"),
    }
}

impl Editor {
    pub(super) fn machine_choices(&self, group: &str) -> Vec<Choice> {
        let fleet = &self.worker.fleet;
        let home = fleet.home(group).and_then(|home| home.key);
        let give = |key| Item::Give(group.to_owned(), key);
        let own = Choice {
            chosen: home.is_none(),
            ..Choice::new(give(None), "This computer")
        };
        let own = own.placed(Art::Screen, SKY, flower::TOP);
        let others = fleet.known().into_iter().map(|known| {
            let item = match known.met {
                true => give(Some(known.key)),
                false => Item::Meet(group.to_owned(), known.name.clone(), known.place),
            };
            let (art, state) = match (known.met, known.there) {
                (false, _) => (Art::Plug, "Not connected yet"),
                (_, true) => (Art::Machine(true), "Ready"),
                (_, false) => (Art::Machine(false), "Does not answer"),
            };
            Choice {
                art,
                chosen: home == Some(known.key),
                ..Choice::new(item, known.name).under(state.into())
            }
        });
        let rest = [
            Choice::new(Item::Address(group.to_owned()), "Address").placed(Art::Cable, CREAM, 6),
            Choice::new(Item::Independent(group.to_owned()), "Run with parent").placed(
                Art::Group,
                VIOLET,
                8,
            ),
        ];
        let snapshot = &self.worker.snapshot;
        let screens = home.and_then(|_| {
            let nodes: Vec<_> = snapshot
                .graph
                .nodes
                .iter()
                .filter(|node| {
                    node.kind == crate::page::SCREEN && snapshot.routes.owner(&node.id) == group
                })
                .map(|n| n.id.clone())
                .collect();
            if nodes.is_empty() {
                return None;
            }
            let shown = fleet.showing(group, &nodes);
            let label = if shown {
                "Close screens"
            } else {
                "Show screens"
            };
            Some(
                Choice::new(Item::Screens(group.to_owned(), nodes, !shown), label).placed(
                    Art::Screen,
                    SKY,
                    5,
                ),
            )
        });
        [own]
            .into_iter()
            .chain(others)
            .chain(screens)
            .chain(rest)
            .collect()
    }

    pub(super) fn machine_choice(&self, group: &str) -> Choice {
        let home = self.worker.fleet.home(group);
        let name = home.as_ref().and_then(|home| home.name.clone());
        let lit = home.is_some_and(|home| home.lamp == Lamp::On);
        let turn = |text| Choice::new(Item::Turn(Page::Machines), text);
        match name {
            Some(_) => Choice {
                art: Art::Machine(lit),
                ..turn("Runs on").side(name)
            },
            None => turn("Runs here"),
        }
    }

    pub(super) fn beside(&self, group: &str) -> Art {
        let home = self.worker.fleet.home(group);
        let away = home.filter(|home| home.name.is_some());
        away.map_or(Art::Clock, |home| Art::Machine(home.lamp == Lamp::On))
    }

    fn open_machines(&mut self, group: String, window: &mut Window, cx: &mut Context<Self>) {
        let own = self.worker.snapshot.graph.group(&group);
        if self.film.is_some() || !own.is_some_and(|group| group.independent) {
            return;
        }
        self.open_choices(Whose::Cards(vec![group]), self.pointer, window, cx);
        if let Some(choices) = self.choices_mut() {
            choices.now.page = Page::Machines;
            choices.now.heart = Some(Heart::new(Emblem::Art(Art::Machine(true)), "Runs on"));
            choices.mark = None;
        }
        self.worker.fleet.seek();
    }

    fn group_status(&self, id: &str) -> Option<Home> {
        let snapshot = &self.worker.snapshot;
        let group = snapshot.graph.group(id)?;
        let home = self.worker.fleet.home(id);
        if home
            .as_ref()
            .is_some_and(|h| h.trouble.is_some() || h.left.is_some())
        {
            return home;
        }
        if !group.independent && group.variants.is_none() && snapshot.graph.setups.len() < 2 {
            return home;
        }
        let issue = snapshot.insides[id].nodes.iter().find_map(|&index| {
            let node = &snapshot.graph.nodes[index];
            let definition = self.worker.library.get(&node.kind)?;
            if let Some(rejected) = &definition.rejected {
                return Some(crate::editor::problem(&rejected.trace));
            }
            if definition.stem == "@gemma/graphics#video-input"
                && node
                    .config
                    .get("device")
                    .and_then(serde_json::Value::as_str)
                    .is_none_or(str::is_empty)
            {
                return Some("Choose a camera or screen.".into());
            }
            let issues = self.issues(&node.id, definition);
            issues
                .first()
                .map(|issue| crate::editor::problem(issue.trace))
        });
        let Some(trouble) = issue else { return home };
        let mut home = home.unwrap_or_else(|| Home {
            key: None,
            name: Some("This computer".into()),
            lamp: Lamp::On,
            trouble: None,
            left: None,
            late: None,
            pictures: None,
        });
        home.trouble = Some(trouble);
        Some(home)
    }

    pub(super) fn leads(
        &mut self,
        view: gpui::Size<Pixels>,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut previous = std::mem::take(&mut self.leads.0);
        if !self.worker.fleet.used()
            && previous.is_empty()
            && self.worker.snapshot.graph.groups.is_empty()
        {
            return vec![];
        }
        let groups: Vec<_> = self.group_cards().map(str::to_owned).collect();
        let whole = Bounds::new(Pos::default(), view);
        let mut moves = false;
        let mut leads = Vec::new();
        for group in groups {
            let home = self.group_status(&group);
            let out = home.as_ref().is_none_or(|home| {
                home.lamp == Lamp::Off && (home.trouble.is_some() || home.name.is_none())
            });
            let (home, slide) = match (home, previous.remove(&group)) {
                (Some(home), last) => {
                    let mut slide =
                        last.map_or_else(|| motion::Slide::rest(out), |(_, slide)| slide);
                    slide.show(out, motion::TRAVEL, now);
                    (home, slide)
                }
                (None, Some((mut home, mut slide))) => {
                    slide.show(true, motion::TRAVEL, now);
                    if !slide.moving(now) {
                        continue;
                    }
                    home.lamp = Lamp::Off;
                    (home, slide)
                }
                (None, None) => continue,
            };
            if self.positions.contains_key(&group) && self.layouts.contains_key(&group) {
                let seat = self.card_bounds(&group);
                let near = seat.dilate(px(90. * self.camera.scale()));
                if near.intersects(&whole) {
                    moves |= slide.moving(now);
                    leads.push(self.cord(group.clone(), &home, seat, slide.at(now), cx));
                }
            }
            self.leads.0.insert(group, (home, slide));
        }
        if moves {
            cx.on_next_frame(window, |this, _, cx| this.redraw(cx));
        }
        leads
    }

    fn cord(
        &self,
        group: String,
        home: &Home,
        seat: Bounds<Pixels>,
        out: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.camera.scale();
        let u = |n: f32| px(n * scale);
        let lamp = match home.lamp {
            Lamp::On => Some(home.trouble.as_ref().map_or(MINT, |_| AMBER)),
            Lamp::Loads => Some(AMBER),
            Lamp::Off => None,
        };
        let stays = |left: &String| format!("Waiting for {left} to stop.");
        let lines = home
            .trouble
            .as_ref()
            .or(home.pictures.as_ref())
            .into_iter()
            .cloned();
        let lines: Vec<_> = lines.chain(home.left.iter().map(stays)).collect();
        let name = home.name.as_ref().or(home.left.as_ref());
        let name = name.cloned().unwrap_or_default();
        let most = f32::from(seat.size.width) / scale - BOARD.width - REACH;
        let small = |line: String| {
            div()
                .text_size(u(11.5))
                .line_height(u(14.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(FADED))
                .child(line)
        };
        let tail = div()
            .absolute()
            .right(gpui::relative(1.))
            .bottom(u((FLAG - 4.2) / 2.))
            .w(u(REACH))
            .h(u(4.2))
            .bg(palette::fade(270., JACKET << 8 | 0xff, JACKET << 8));
        let hint = told(home);
        let quiet = self.drag.is_none() && self.popup.is_none() && !hint.is_empty();
        let hint = quiet.then(|| {
            let area = div().absolute().inset_0();
            tipped(area, format!("lead:{}", self.spot(&group)), &hint)
        });
        let opens = group.clone();
        let flag = column()
            .relative()
            .max_w_full()
            .min_h(u(FLAG))
            .justify_center()
            .px(u(8.))
            .rounded(u(2.5))
            .bg(rgb(CREAM))
            .text_color(rgb(INK))
            .shadow(vec![shadow(scale, 1., 2.5, 0x00000080)])
            .when(!lines.is_empty(), |s| s.py(u(4.)))
            .child(tail)
            .child(
                row().gap(u(4.)).child(
                    one_line(div())
                        .flex_1()
                        .text_size(u(12.5))
                        .line_height(u(FLAG))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                ),
            )
            .children(lines.into_iter().map(small))
            .children(hint)
            .occlude()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    if this.worker.fleet.home(&opens).is_some() {
                        this.open_machines(opens.clone(), window, cx);
                    } else {
                        this.enter_group(&opens, window.viewport_size());
                        cx.notify();
                    }
                }),
            );
        let place = div()
            .absolute()
            .right(u(BOARD.width))
            .bottom(u(LINE))
            .w(u(most.max(130.)))
            .flex()
            .justify_end()
            .child(flag);
        let board = BOARD.map(|side| px(side * scale));
        div()
            .absolute()
            .left(seat.right() - board.width)
            .top(seat.top() - board.height + u(1.))
            .w(board.width)
            .h(board.height)
            .child(wiring(lamp, out, scale))
            .child(place)
            .into_any_element()
    }

    pub(super) fn encounter_slip(
        &self,
        view: gpui::Size<Pixels>,
        cx: &Context<Self>,
    ) -> Option<(String, AnyElement)> {
        let encounter = self.worker.fleet.encounter()?;
        let bounds = self.seat_of(&encounter.group)?;
        if !Bounds::new(Pos::default(), view).intersects(&bounds) {
            return None;
        }
        let name = &encounter.name;
        let (digits, words) = match &encounter.step {
            Step::Calls => (Some("––– –––"), None),
            Step::Shows(digits) => (
                Some(&**digits),
                Some(format!("Does {name} show the same number?")),
            ),
            Step::Waits(digits) => (Some(&**digits), Some(format!("Say yes on {name} too."))),
            Step::Failed(trouble) => (None, Some(trouble.clone())),
        };
        let part = |this: &mut Self, _: &mut Window, _: &mut Context<Self>| {
            this.worker.fleet.part();
        };
        let agree = |this: &mut Self, _: &mut Window, _: &mut Context<Self>| {
            this.worker.fleet.agree();
        };
        let answers = match &encounter.step {
            Step::Shows(_) => buttons()
                .child(button("Yes", YELLOW, cx, agree))
                .child(quiet_button("No", cx, part)),
            Step::Failed(_) => buttons().child(quiet_button("Close", cx, part)),
            _ => buttons().child(quiet_button("Stop", cx, part)),
        };
        let width = 268.;
        let slip = wide_slip(width)
            .child(headline(name.clone()))
            .children(digits.map(|digits| {
                readout(1.5)
                    .justify_center()
                    .font_family(fonts::CODE)
                    .text_size(px(25.))
                    .child(digits.to_owned())
            }))
            .children(words.map(said))
            .child(answers);
        let x = bounds.center().x - px(width / 2.);
        let slip = gpui::anchored()
            .position(point(x, bounds.bottom() + px(8.)))
            .snap_to_window_with_margin(px(10.))
            .child(slip);
        Some(("encounter".into(), slip.into_any_element()))
    }
}
