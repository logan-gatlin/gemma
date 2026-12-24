use super::{
    super::controls::Target,
    super::surface::Outlet,
    menu::{Choice, Item, Line, Whose, paragraphs},
    *,
};

fn found(of: Outlet) -> Vec<String> {
    match of {
        Outlet::Sound => gemma::sound::devices(false),
        Outlet::Microphone => gemma::sound::devices(true),
        Outlet::Midi => gemma::devices::midi_outputs(),
        Outlet::Serial => gemma::devices::serial_ports(),
    }
}

impl Editor {
    pub(super) fn choose_device(
        &mut self,
        target: Target,
        of: Outlet,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.pointer;
        let found = cx.background_executor().spawn(async move { found(of) });
        self.controls.choosing = Some(cx.spawn_in(window, async move |this, cx| {
            let found = found.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.device(&target).is_some() {
                    this.open_choices(Whose::Device(target, of, found), at, window, cx);
                }
            });
        }));
    }

    fn device(&self, target: &Target) -> Option<&str> {
        let config = &self.worker.snapshot.interfaces.get(&target.node)?.config;
        config.get(&target.key)?.as_str()
    }

    pub(super) fn device_lines(&self, target: &Target, of: Outlet, found: &[String]) -> Vec<Line> {
        let device = self.device(target).unwrap_or_default();
        let choice = |name: &str, text: &str| {
            let item = Item::Device(target.clone(), name.to_owned());
            let choice = Choice::new(item, text);
            if name == device {
                choice.icon("check.svg")
            } else {
                choice
            }
        };
        let mut names: Vec<Line> = found.iter().map(|name| choice(name, name).into()).collect();
        if !device.is_empty() && !found.iter().any(|name| name == device) {
            let trouble = match of {
                Outlet::Sound | Outlet::Microphone => {
                    "Not connected. The system default is used instead"
                }
                Outlet::Midi | Outlet::Serial => "Not connected",
            };
            names.push(choice(device, device).unless(Some(trouble.into())).into());
        }
        let usual = match of {
            Outlet::Sound | Outlet::Microphone => "System default",
            Outlet::Midi | Outlet::Serial => "No device",
        };
        paragraphs([vec![choice("", usual).into()], names])
    }
}
