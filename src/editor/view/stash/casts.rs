use super::*;
use crate::editor::stash::{Cast, Stamps};

pub(super) struct Known {
    stamps: Stamps,
    cast: Option<Box<Cast>>,
    asked: Option<Task<()>>,
}

impl Editor {
    fn known(&self, saved: &Saved) -> Option<&Known> {
        let known = self.stash.casts.get(&saved.path)?;
        (known.stamps == saved.stamps).then_some(known)
    }

    pub(in crate::editor) fn cast(&self, saved: &Saved) -> Option<&Cast> {
        self.known(saved)?.cast.as_deref()
    }

    pub(in crate::editor::view) fn awaits_cast(&self, saved: &Saved) -> bool {
        self.known(saved).is_none_or(|known| known.asked.is_some())
    }

    pub(in crate::editor::view) fn ask_cast(&mut self, saved: &Arc<Saved>, cx: &mut Context<Self>) {
        if self.known(saved).is_some() {
            return;
        }
        let answer = self.worker.cast(saved.clone());
        let answer = cx.background_spawn(async move { answer.recv().ok() });
        let path = saved.path.clone();
        let asked = cx.spawn(async move |this, cx| {
            let cast = answer.await;
            let _ = this.update(cx, |this, cx| {
                let cast = cast.map(|mut cast| {
                    this.measure_layout |= cast.lay_out(this);
                    cast
                });
                if let Some(known) = this.stash.casts.get_mut(&path) {
                    known.asked = None;
                    known.cast = cast;
                }
                this.redraw(cx);
            });
        });
        let known = Known {
            stamps: saved.stamps.clone(),
            cast: None,
            asked: Some(asked),
        };
        self.stash.casts.insert(saved.path.clone(), known);
    }

    pub(in crate::editor::view) fn among<T>(
        &mut self,
        saved: &Saved,
        alone: bool,
        draw: impl FnOnce(&mut Self, &str) -> Option<T>,
    ) -> Option<T> {
        self.cast(saved)?;
        let mut cast = self.stash.casts.get_mut(&saved.path)?.cast.take()?;
        self.stash.sign = self.channel_sign(saved);
        let drawn = cast.show(self, alone, draw);
        self.stash.sign = None;
        self.stash.casts.get_mut(&saved.path)?.cast = Some(cast);
        drawn
    }
}

impl Stash {
    pub(in crate::editor) fn melt(&mut self) {
        self.casts.clear();
    }

    pub(in crate::editor::view) fn casts(&mut self) -> impl Iterator<Item = &mut Cast> {
        let all = self.casts.values_mut();
        all.filter_map(|known| known.cast.as_deref_mut())
    }
}
