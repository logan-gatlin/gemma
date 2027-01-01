use super::{
    art::Art,
    instruments::readout,
    menu::{Choice, Item, Page, Whose},
    nine::{Emblem, Heart},
    palette::{CREAM, SKY, VIOLET, YELLOW},
    *,
};
use crate::peers::{Home, Lamp, Step};

pub(super) fn told(home: &Home) -> String {
    let Some(name) = home.name.as_ref().filter(|_| home.trouble.is_none()) else {
        return String::new();
    };
    if name == "Browser" && home.key.is_none() {
        return match (home.lamp, home.late) {
            (Lamp::On, Some(late)) => format!(
                "Runs in the browser, {:.1} ms away",
                late.as_secs_f64() * 1e3
            ),
            (Lamp::On, None) => "Runs in the browser".into(),
            (Lamp::Loads, _) => "Getting the page ready".into(),
            (Lamp::Off, _) => "Waiting for a browser".into(),
        };
    }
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
        let place = fleet.home(group);
        let browser = place
            .as_ref()
            .is_some_and(|home| home.key.is_none() && home.name.as_deref() == Some("Browser"));
        let home = place.and_then(|home| home.key);
        let network = fleet.network(group).unwrap_or(false);
        let parented = self
            .worker
            .snapshot
            .graph
            .group(group)
            .is_some_and(|g| !g.independent);
        let give = |key| Item::Give(group.to_owned(), key);
        let own = Choice {
            chosen: !parented && home.is_none() && !browser,
            ..Choice::new(
                give(None),
                match (group.is_empty(), home.is_some(), fleet.home("").is_some()) {
                    (true, true, _) => "Take show back",
                    (true, false, _) => "Stop on close",
                    (false, _, true) => "With the show",
                    _ => "This computer",
                },
            )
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
        let address = Choice::new(Item::Address(group.to_owned()), "Address");
        let address = address.placed(Art::Cable, CREAM, 6);
        let parent = Choice::new(Item::Independent(group.to_owned()), "Run with parent");
        let parent = parent.placed(Art::Group, VIOLET, 8);
        let rest = [address]
            .into_iter()
            .chain((!group.is_empty() && !parented).then_some(parent));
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
        let page = (!group.is_empty()).then(|| Choice {
            chosen: browser,
            ..Choice::new(Item::Browser(group.into(), network), "Browser").placed(
                Art::Screen,
                SKY,
                4,
            )
        });
        let open = fleet.link(group).map(|_| {
            [
                Choice::new(Item::OpenBrowser(group.into()), "Open in browser"),
                Choice::new(Item::CopyBrowser(group.into()), "Copy link"),
            ]
        });
        let share = (browser && (network || fleet.can_share())).then(|| {
            let name = if network {
                "Only this computer"
            } else {
                "Allow local network"
            };
            Choice::new(Item::Browser(group.into(), !network), name)
        });
        [own]
            .into_iter()
            .chain(page)
            .chain(open.into_iter().flatten())
            .chain(share)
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
            Some(ref name) if name == "Browser" && self.worker.fleet.link(group).is_some() => {
                Choice {
                    art: Art::Machine(lit),
                    ..turn("Runs in the browser")
                }
            }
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
        let issue = snapshot.insides[id]
            .nodes
            .iter()
            .find_map(|&index| self.move_issue(&snapshot.graph.nodes[index]));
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

    pub(super) fn machine_sticker(&self, id: &str, scale: f32, cx: &mut Context<Self>) -> Div {
        let home = self.group_status(id);
        let machine = home
            .as_ref()
            .filter(|h| h.name.is_some() || h.left.is_some())
            .map(|h| h.lamp == Lamp::On && h.trouble.is_none());
        let mut hint = home
            .as_ref()
            .map_or_else(|| "Runs independently".into(), told);
        if let Some(home) = &home {
            if let Some(left) = &home.left {
                hint = format!("Waiting for {left} to stop.");
            }
            if let Some(note) = &home.trouble {
                let name = home.name.as_deref().unwrap_or("This computer");
                hint = format!("{name}\n{note}");
            } else if let Some(note) = &home.pictures {
                hint = format!("{hint}\n{note}");
            }
        }
        let area = self.hover_tip(format!("machine:{}", self.spot(id)), &hint);
        let id = id.to_owned();
        div()
            .cursor_pointer()
            .child(
                drawing(scale, move |bounds, scale, pen| {
                    envelope::sticker(bounds, scale, machine, pen)
                })
                .size_full(),
            )
            .children(area)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.open_machines(id.clone(), window, cx);
                }),
            )
    }

    pub(super) fn encounter_slip(
        &self,
        view: gpui::Size<Pixels>,
        cx: &Context<Self>,
    ) -> Option<(String, AnyElement)> {
        let encounter = self.worker.fleet.encounter()?;
        let bounds = if encounter.group.is_empty() {
            Bounds::new(
                point(view.width / 2., view.height / 3.),
                gpui::Size::default(),
            )
        } else {
            self.seat_of(&encounter.group)?
        };
        if !Bounds::new(Pos::default(), view).intersects(&bounds) {
            return None;
        }
        let name = &encounter.name;
        let (digits, words) = match &encounter.step {
            Step::Checking(_) => (None, Some("Checking what can move…".into())),
            Step::Keep(_, resets) => {
                let reset = resets
                    .iter()
                    .filter_map(|id| self.worker.snapshot.node(id))
                    .map(|node| {
                        format!(
                            "{} ({})",
                            node.kind.rsplit('#').next().unwrap_or(&node.kind),
                            node.id
                        )
                    })
                    .collect::<Vec<_>>();
                let mut text = format!(
                    "Project files go to {name}. Cameras and speakers switch to its own. Local windows close. Media reloads."
                );
                if !reset.is_empty() {
                    text.push_str(&format!(" These nodes start fresh — {}.", reset.join(", ")));
                }
                text.push_str(" Use gemma lend --resume both times for automatic restart. Nodes start fresh after a restart.");
                (None, Some(text))
            }
            Step::Different(_, missing) => {
                let mut text = format!("{name} has a different copy. The show there is unchanged.");
                if let Some(reason) = missing {
                    text.push_str(&format!(" {reason}"));
                }
                (None, Some(text))
            }
            Step::Moving(problem) => {
                (
                    None,
                    Some(problem.clone().unwrap_or_else(|| {
                        format!("Keep the project open while {name} gets ready.")
                    })),
                )
            }
            Step::Kept(restart) => (
                None,
                Some(format!(
                    "{name} is running the show. You can close the project. {}",
                    if *restart {
                        "Use --resume again after a restart."
                    } else {
                        "Automatic restart is off."
                    }
                )),
            ),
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
            this.worker.fleet.agree(vec![]);
        };
        let answers = match &encounter.step {
            Step::Keep(..) => {
                let snapshot = &self.worker.snapshot;
                let screens: Vec<_> = snapshot
                    .graph
                    .nodes
                    .iter()
                    .filter(|node| {
                        let owner = snapshot.routes.owner(&node.id);
                        node.kind == crate::page::SCREEN
                            && (owner.is_empty() || self.worker.fleet.home(owner).is_none())
                    })
                    .map(|node| node.id.clone())
                    .collect();
                buttons()
                    .child(button("Move show", YELLOW, cx, agree))
                    .when(!screens.is_empty(), |row| {
                        row.child(quiet_button("With screens", cx, move |this, _, _| {
                            this.worker.fleet.agree(screens.clone())
                        }))
                    })
                    .child(quiet_button("Cancel", cx, part))
            }
            Step::Different(key, missing) => {
                let key = *key;
                buttons()
                    .when(missing.is_none(), |row| {
                        row.child(button("Use this copy", YELLOW, cx, move |this, _, _| {
                            this.worker.fleet.replace(key)
                        }))
                    })
                    .child(quiet_button("Take back", cx, |this, _, _| {
                        this.worker.fleet.give("", None)
                    }))
                    .child(quiet_button("Leave it", cx, part))
            }
            Step::Moving(_) => buttons()
                .child(quiet_button("Take back", cx, |this, _, _| {
                    this.worker.fleet.give("", None)
                }))
                .child(quiet_button("Hide", cx, part)),
            Step::Kept(_) => buttons().child(button("Done", YELLOW, cx, part)),
            Step::Shows(_) => buttons()
                .child(button("Yes", YELLOW, cx, agree))
                .child(quiet_button("No", cx, part)),
            Step::Failed(_) => buttons().child(quiet_button("Close", cx, part)),
            _ => buttons().child(quiet_button("Stop", cx, part)),
        };
        let warning = matches!(encounter.step, Step::Keep(..))
            .then(|| {
                let snapshot = &self.worker.snapshot;
                snapshot.graph.nodes.iter().find_map(|node| {
                    let owner = snapshot.routes.owner(&node.id);
                    if !owner.is_empty() && self.worker.fleet.home(owner).is_some() {
                        return None;
                    }
                    self.move_issue(node)
                })
            })
            .flatten();
        let width = if matches!(encounter.step, Step::Keep(..) | Step::Different(..)) {
            360.
        } else {
            268.
        };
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
            .children(warning.map(said))
            .child(answers);
        let slip = by_card(bounds, view, px(width)).child(slip);
        Some(("encounter".into(), slip.into_any_element()))
    }
}

impl Editor {
    pub(super) fn audience(&self, cx: &Context<Self>) -> Option<Div> {
        let strip = || {
            row()
                .absolute()
                .right(px(16.))
                .top(px(48.))
                .occlude()
                .items_center()
                .gap(px(8.))
                .p(px(6.))
                .rounded(px(10.))
                .bg(rgb(CREAM))
                .text_color(rgb(palette::INK))
                .text_size(px(13.))
        };
        if let Some(visit) = &self.visit {
            if let Some(message) = &visit.message {
                return Some(strip().child(message.clone()));
            }
            let who = visit
                .holder
                .as_ref()
                .map_or_else(|| "The user".to_string(), |(name, _)| name.clone());
            let color = visit.holder.as_ref().map(|(_, color)| *color);
            return Some(
                strip()
                    .children(color.map(|color| super::hand::arrow(color, 0.8)))
                    .child(format!("{who} is working")),
            );
        }
        let host = self.host.as_ref()?;
        let mut names = host.names();
        names.extend(self.worker.fleet.audience());
        names.sort();
        names.dedup();
        let label = if names.is_empty() {
            "Sharing show".to_string()
        } else {
            format!("Watching · {}", names.join(", "))
        };
        Some(strip().child(label).child(super::kit::quiet_button(
            "Stop sharing",
            cx,
            |this, _, cx| {
                if let Some(host) = this.host.take() {
                    host.stop()
                }
                cx.notify();
            },
        )))
    }
}
