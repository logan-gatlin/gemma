use super::{
    super::controls::Target,
    menu::{Choice, Item, Line, Whose, paragraphs},
    *,
};

const USUAL: &str = "System default";

impl Editor {
    pub(super) fn choose_device(
        &mut self,
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.pointer;
        let found = cx
            .background_executor()
            .spawn(async { gemma::sound::outputs() });
        self.controls.choosing = Some(cx.spawn_in(window, async move |this, cx| {
            let found = found.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.device(&target).is_some() {
                    this.open_choices(Whose::Device(target, found), at, window, cx);
                }
            });
        }));
    }

    fn device(&self, target: &Target) -> Option<&str> {
        let config = &self.worker.snapshot.interfaces.get(&target.node)?.config;
        config.get(&target.key)?.as_str()
    }

    pub(super) fn device_lines(&self, target: &Target, found: &[String]) -> Vec<Line> {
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
            let trouble = "Not connected. The system default plays instead";
            names.push(choice(device, device).unless(Some(trouble.into())).into());
        }
        paragraphs([vec![choice("", USUAL).into()], names])
    }
}
