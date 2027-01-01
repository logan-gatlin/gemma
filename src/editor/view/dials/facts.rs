use super::*;
use crate::{editor::disk, peers, settings::downloads, touch};

#[derive(Default)]
pub(super) struct Facts {
    pub known: bool,
    pub guests: Vec<(Key, String)>,
    pub slowdowns: Option<u64>,
    pub downloads: Option<u64>,
    pub gone: HashSet<&'static str>,
}

impl Facts {
    fn read() -> Self {
        let gone = settings::all().filter(|setting| {
            let own = setting.value();
            let own = own.as_str().unwrap_or_default();
            matches!(setting.kind, Kind::Folder(_))
                && !own.is_empty()
                && !PathBuf::from(own).is_dir()
        });
        Self {
            known: true,
            guests: peers::guests().into_iter().collect(),
            slowdowns: Some(touch::size()),
            downloads: Some(downloads::size()),
            gone: gone.map(|setting| setting.key).collect(),
        }
    }
}

impl Dials {
    pub(super) fn learn(&mut self, cx: &mut Context<Self>) {
        let facts = cx.background_spawn(async {
            let devices = [false, true].map(gemma::sound::devices);
            (Facts::read(), devices)
        });
        cx.spawn(async move |this, cx| {
            let (facts, devices) = facts.await;
            let _ = this.update(cx, |this, cx| {
                (this.facts, this.devices) = (facts, devices);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn fold(&mut self) {
        (self.unfolded, self.meter, self.level) = (None, None, 0.);
    }

    pub(super) fn unfold(&mut self, setting: &'static Setting, cx: &mut Context<Self>) {
        let open = self.unfolded != Some(setting.key);
        self.fold();
        if open {
            self.unfolded = Some(setting.key);
            self.meter = matches!(setting.kind, Kind::Input).then(gemma::sound::Meter::open);
            self.learn(cx);
        }
        cx.notify();
    }

    pub(super) fn act(&mut self, line: Line, cx: &mut Context<Self>) {
        let held = match line {
            Line::Slowdowns => self.facts.slowdowns,
            Line::Downloads => self.facts.downloads,
            _ => Some(1),
        };
        if held.unwrap_or_default() == 0 {
            return;
        }
        let asks = !matches!(line, Line::Guest(..));
        if asks && self.sure != Some(line.key()) {
            self.sure = Some(line.key());
            return cx.notify();
        }
        (self.sure, self.failed) = (None, None);
        let key = line.key();
        let plainly = |error| disk::plain(error).to_string();
        let done = cx.background_spawn(async move {
            match line {
                Line::Slowdowns => touch::clear(),
                Line::Downloads => downloads::clear().map_err(plainly),
                Line::Guest(key, _) => peers::dismiss(key).map_err(plainly),
                Line::Set(_) => Ok(()),
            }
        });
        cx.spawn(async move |this, cx| {
            let done = done.await;
            let _ = this.update(cx, |this, cx| {
                this.failed = done
                    .err()
                    .map(|why| (key, format!("That didn't work: {why}")));
                this.learn(cx);
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn come_back(
        &mut self,
        setting: &'static Setting,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (query, offset) = (self.search.read(cx).value(), self.scroll.offset());
        self.turn(true, window, cx);
        self.search
            .update(cx, |search, cx| search.set_value(query, window, cx));
        self.scroll.set_offset(offset);
        self.mark = Some(setting.key.to_owned());
    }
}
