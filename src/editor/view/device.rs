#[cfg(target_os = "linux")]
mod titles;

use super::{
    super::{
        controls::Target,
        surface::{Device, Outlet},
    },
    menu::{Choice, Item, Whose},
    *,
};

type Position = [i32; 2];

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
        let found = cx.background_executor().spawn(async move {
            choices
                .into_iter()
                .map(|device| {
                    let mut monitors = Vec::new();
                    let names = match device.of {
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
                    (device, names, monitors)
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
                    ..Choice::new(Item::Device(target.clone(), String::new()), "No device")
                }];
                let mixed = found.len() > 1;
                for (Device { of, prefix }, names, monitors) in found {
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
                            Item::Device(target.clone(), address)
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
                        let trouble = if sound {
                            "Not connected. The system default is used instead"
                        } else {
                            "Not connected"
                        };
                        add(&selected, &selected, Some(trouble));
                    }
                }
                this.open_choices(Whose::Device(target, list), at, window, cx);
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
