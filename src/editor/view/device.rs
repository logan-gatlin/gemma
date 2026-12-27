use super::{
    super::controls::Target,
    super::surface::Outlet,
    menu::{Choice, Item, Whose},
    *,
};

fn found(of: Outlet) -> Vec<String> {
    match of {
        Outlet::Sound => gemma::sound::devices(false),
        Outlet::Microphone => gemma::sound::devices(true),
        Outlet::Camera => gemma::devices::cameras(),
        Outlet::Midi => gemma::devices::midi_outputs(),
        Outlet::MidiInput => gemma::devices::midi_inputs(),
        Outlet::Serial => gemma::devices::serial_ports(),
    }
}

fn screen_kind(device: &str) -> Option<&str> {
    let (kind, _) = device.split_once('#')?;
    matches!(kind, "Screen" | "Window").then_some(kind)
}

impl Editor {
    pub(super) fn choose_screen(
        &mut self,
        target: Target,
        at: Pos,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chosen = cx
            .background_executor()
            .spawn(async { gemma::devices::choose_screen() });
        self.controls.choosing = Some(cx.spawn_in(window, async move |this, cx| {
            let chosen = chosen.await;
            let _ = this.update(cx, |this, cx| match chosen {
                Ok(Some(device)) if this.address_setting(&target).is_some() => {
                    this.worker
                        .set_field(&target.node, &target.key, device.into());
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
        of: Outlet,
        prefix: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.pointer;
        let found = cx.background_executor().spawn(async move { found(of) });
        self.controls.choosing = Some(cx.spawn_in(window, async move |this, cx| {
            let found = found.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.address_setting(&target).is_some() {
                    this.open_choices(Whose::Device(target, of, prefix, found), at, window, cx);
                }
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

    pub(super) fn device_choices(
        &self,
        target: &Target,
        of: Outlet,
        prefix: &str,
        found: &[String],
    ) -> Vec<Choice> {
        let address = self.address_setting(target).unwrap_or_default();
        let name = gemma::address::unescape(address.strip_prefix(prefix).unwrap_or_default());
        let device = name.as_ref();
        let choice = |name: &str, text: &str| {
            let item = Item::Device(target.clone(), gemma::address::of(prefix, name));
            Choice {
                chosen: name == device,
                ..Choice::new(item, text)
            }
        };
        let usual = match of {
            Outlet::Sound | Outlet::Microphone => "System default",
            Outlet::Camera | Outlet::Midi | Outlet::MidiInput | Outlet::Serial => "No device",
        };
        let mut list = vec![choice("", usual)];
        list.extend(found.iter().map(|name| choice(name, name)));
        let screen = of == Outlet::Camera && screen_kind(device).is_some();
        if !device.is_empty() && !screen && !found.iter().any(|name| name == device) {
            let trouble = match of {
                Outlet::Sound | Outlet::Microphone => {
                    "Not connected. The system default is used instead"
                }
                Outlet::Camera | Outlet::Midi | Outlet::MidiInput | Outlet::Serial => {
                    "Not connected"
                }
            };
            list.push(choice(device, device).under(trouble.into()));
        }
        if prefix.is_empty() && of == Outlet::Camera && cfg!(target_os = "linux") {
            if let Some(kind) = screen_kind(device) {
                list.push(choice(device, kind));
            }
            let item = Item::Screen(target.clone());
            list.push(Choice::new(item, "Screen or window"));
        }
        list
    }
}
