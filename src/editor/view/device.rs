#[cfg(target_os = "linux")]
mod titles;

use super::{
    super::{
        controls::Target,
        surface::{Device, Outlet},
    },
    menu::{Choice, Item, Page, Whose},
    *,
};

type Position = [i32; 2];

fn pairs(pages: &mut Vec<Vec<Choice>>, mut choices: Vec<Choice>, title: &str) -> Choice {
    nine::clockwise(&mut choices);
    let chosen = choices.iter().any(|c| c.chosen);
    let item = Item::Turn(Page::Pairs(pages.len()));
    pages.push(choices);
    Choice {
        chosen,
        ..Choice::new(item, title)
    }
}

fn speaker_choices(
    target: &Target,
    current: &str,
    outputs: Vec<gemma::sound::Output>,
    list: &mut Vec<Choice>,
    pages: &mut Vec<Vec<Choice>>,
) {
    let add = |address: String, title: &str| Choice {
        chosen: current == address,
        ..Choice::new(
            Item::Device(target.clone(), address, Some(Outlet::Sound)),
            title,
        )
    };
    list.push(add("sound:".into(), "System default"));
    for output in outputs {
        let address = gemma::address::of("sound:", &output.name);
        let channels = match output.channels {
            Ok(n) => n.min(64) / 2 * 2,
            Err(issue) => {
                let chosen = current == address
                    || current.split_once('?').is_some_and(|(card, pair)| {
                        card == address
                            && pair.split_once('?').is_some_and(|(_, id)| id == output.id)
                    });
                list.push(Choice {
                    chosen,
                    ..Choice::new(Item::Unavailable, output.name).under(issue)
                });
                continue;
            }
        };
        if channels < 4 {
            let first = format!("{address}?1?{}", output.id);
            if channels == 2 && (current == first || output.id.starts_with("hw:CARD=")) {
                list.push(add(first, &output.name));
            } else if !output.id.starts_with("hw:CARD=") {
                list.push(add(address, &output.name));
            }
            continue;
        }
        let mut ranges = vec![];
        for low in (1..channels).step_by(16) {
            let high = (low + 15).min(channels);
            let mut options = vec![];
            for first in (low..high).step_by(2) {
                let setting = format!("{address}?{first}?{}", output.id);
                let mut option = add(setting, &format!("{first}–{}", first + 1));
                option.chosen |= first == 1 && current == address;
                options.push(option);
            }
            if channels <= 16 {
                ranges = options;
            } else if options.len() == 1 {
                ranges.extend(options);
            } else {
                ranges.push(pairs(pages, options, &format!("{low}–{high}")));
            }
        }
        list.push(pairs(pages, ranges, &output.name).under(format!("1–{channels}")));
    }
    if !list.iter().any(|item| item.chosen)
        && let Some(selected) = current.strip_prefix("sound:")
    {
        let mut parts = selected.split('?');
        let mut name = gemma::address::unescape(parts.next().unwrap_or_default()).into_owned();
        if let Some(first) = parts.next().and_then(|n| n.parse::<u16>().ok()) {
            name = format!("{first}–{}  {name}", first.saturating_add(1));
        }
        list.push(add(current.to_owned(), &name).under("Not connected".into()));
    }
}

impl Editor {
    pub(super) fn choose_screen(
        &mut self,
        target: Target,
        address: String,
        position: Option<Position>,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project = self.worker.snapshot.project.root.clone();
        let request = address.clone();
        let root = project.clone();
        let chosen = cx
            .background_executor()
            .spawn(async move { gemma::devices::choose_screen(&project, &request, position) });
        self.controls.choosing = Some(cx.spawn_in(window, async move |this, cx| {
            let chosen = chosen.await;
            let _ = this.update(cx, |this, cx| match chosen {
                Ok(true)
                    if this.worker.snapshot.project.root == root
                        && this.address_setting(&target).is_some() =>
                {
                    this.worker.devices.shared(&address);
                    this.worker
                        .set_field(&target.node, &target.key, address.into());
                    cx.notify();
                }
                Ok(_) => {}
                Err(trouble) => this.say(at, trouble, cx),
            });
        }));
    }

    pub(super) fn choose_device(
        &mut self,
        target: Target,
        choices: Vec<Device>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.pointer;
        let windows = self.worker.windows.clone();
        let devices = self.worker.devices.clone();
        let speaker =
            self.node_kind(&target.node) == Some("@gemma/sound#speaker") && target.key == "device";
        let found = cx.background_executor().spawn(async move {
            choices
                .into_iter()
                .map(|device| {
                    let mut monitors = Vec::new();
                    let mut outputs = None;
                    let names = match device.of {
                        Outlet::Sound if speaker => {
                            outputs = Some(gemma::sound::outputs());
                            vec![]
                        }
                        Outlet::Sound => gemma::sound::devices(false),
                        Outlet::Microphone => gemma::sound::devices(true),
                        Outlet::Camera => gemma::devices::cameras(),
                        Outlet::Midi => gemma::devices::midi_outputs(),
                        Outlet::MidiInput => gemma::devices::midi_inputs(),
                        Outlet::Serial => gemma::devices::serial_ports(),
                        Outlet::Pad => devices.gamepads(),
                        Outlet::Screen | Outlet::ScreenOutput => {
                            monitors = windows.monitors();
                            monitors
                                .iter()
                                .filter(|m| !m.gone)
                                .map(|m| m.name.clone())
                                .collect()
                        }
                        #[cfg(target_os = "linux")]
                        Outlet::Window => titles::list(),
                        #[cfg(not(target_os = "linux"))]
                        Outlet::Window => vec![],
                    };
                    (device, names, monitors, outputs)
                })
                .collect::<Vec<_>>()
        });
        self.controls.choosing = Some(cx.spawn_in(window, async move |this, cx| {
            let found = found.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(current) = this.address_setting(&target) else {
                    return;
                };
                let mut list = vec![Choice {
                    chosen: current.is_empty(),
                    ..Choice::new(
                        Item::Device(target.clone(), String::new(), None),
                        "No device",
                    )
                }];
                let mixed = found.len() > 1;
                let mut pages = vec![];
                for (Device { of, prefix }, names, monitors, outputs) in found {
                    if let Some(outputs) = outputs {
                        speaker_choices(&target, current, outputs, &mut list, &mut pages);
                        continue;
                    }
                    let label = prefix.trim_end_matches(':');
                    let mut add = |name: &str, text: &str, under: Option<&str>| {
                        let address = gemma::address::of(&prefix, name);
                        let chosen = current == address;
                        let item = if matches!(of, Outlet::Screen | Outlet::Window) {
                            let position = monitors
                                .iter()
                                .find(|m| m.name == name)
                                .map(|m| [m.place[0] as i32, m.place[1] as i32]);
                            Item::Screen(target.clone(), address, position)
                        } else {
                            Item::Device(target.clone(), address, Some(of))
                        };
                        let under = under.or(mixed.then_some(label)).map(str::to_owned);
                        list.push(Choice {
                            chosen,
                            under,
                            ..Choice::new(item, text)
                        });
                    };
                    let sound = matches!(of, Outlet::Sound | Outlet::Microphone);
                    if sound {
                        add("", "System default", None);
                    }
                    let selected = current
                        .strip_prefix(&prefix)
                        .map(gemma::address::unescape)
                        .unwrap_or_default();
                    if of == Outlet::Window && names.is_empty() && cfg!(target_os = "linux") {
                        add(
                            if selected.is_empty() {
                                "Window"
                            } else {
                                &selected
                            },
                            "Choose a window",
                            None,
                        );
                        continue;
                    }
                    for name in &names {
                        add(name, name, None);
                    }
                    if !selected.is_empty() && !names.iter().any(|name| *name == selected) {
                        add(&selected, &selected, Some("Not connected"));
                    }
                }
                this.open_choices(Whose::Device(target, list, pages), at, window, cx);
            });
        }));
    }

    pub(super) fn address_setting(&self, target: &Target) -> Option<&str> {
        let config = &self.worker.snapshot.interfaces.get(&target.node)?.config;
        match config.get(&target.key)? {
            serde_json::Value::Null => Some(""),
            value => value.as_str(),
        }
    }
}
