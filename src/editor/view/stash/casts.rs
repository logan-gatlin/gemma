use super::*;
use crate::editor::stash::Cast;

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
                this.showroom.refresh_tiles();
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

    pub(in crate::editor::view) fn ends(&self, saved: &Saved) -> Option<Arc<Interface>> {
        let (stamps, ends) = self.stash.ends.get(&saved.path)?;
        ends.clone().filter(|_| *stamps == saved.stamps)
    }

    pub(in crate::editor::view) fn foresee_ends(&mut self, cx: &mut Context<Self>) {
        let near = self.hovered_port.is_some() || self.hovered_wire.is_some();
        let idle = self.wire_source.is_none() && (!near || self.picker.is_some());
        if self.hidden || self.worker.retired() || self.worker.stopped() || idle {
            self.stash.stop_seeing();
            return;
        }
        if self.stash.seen || self.stash.seeing.is_some() {
            return;
        }
        let known = |saved: &Saved| {
            let known = self.stash.ends.get(&saved.path);
            known.is_some_and(|(stamps, _)| *stamps == saved.stamps)
        };
        let new = self.stash.list.iter().filter(|saved| !known(saved));
        let new: Vec<_> = new.cloned().collect();
        if new.is_empty() {
            self.stash.seen = true;
            return;
        }
        let mut answer = self.worker.ends(new).chunks(256);
        self.stash.seeing = Some(cx.spawn(async move |this, cx| {
            while let Some(batch) = answer.next().await {
                let _ = this.update(cx, |this, _| {
                    let ends = batch.into_iter().map(|(saved, ends)| {
                        (
                            saved.path.clone(),
                            (saved.stamps.clone(), ends.map(Arc::new)),
                        )
                    });
                    this.stash.ends.extend(ends);
                });
            }
            let _ = this.update(cx, |this, cx| {
                this.stash.seeing = None;
                this.stash.seen = true;
                if this.picker.is_some() && this.laid.is_some() && this.wire_source.is_some() {
                    this.showroom.sockets_ready();
                    this.redraw(cx);
                }
            });
        }));
    }

    pub(in crate::editor::view) fn among<T>(
        &mut self,
        saved: &Saved,
        alone: bool,
        draw: impl FnOnce(&mut Self, &str) -> Option<T>,
    ) -> Option<T> {
        self.cast(saved)?;
        let mut cast = self.stash.casts.get_mut(&saved.path)?.cast.take()?;
        let drawn = cast.show(self, alone, draw);
        self.stash.casts.get_mut(&saved.path)?.cast = Some(cast);
        drawn.flatten()
    }
}

impl Stash {
    pub(in crate::editor) fn stop_seeing(&mut self) {
        self.seeing = None;
    }

    pub(in crate::editor) fn melt(&mut self) {
        self.casts.clear();
        self.ends.clear();
        self.seen = false;
        self.stop_seeing();
    }

    pub(in crate::editor::view) fn casts(&mut self) -> impl Iterator<Item = &mut Cast> {
        let all = self.casts.values_mut();
        all.filter_map(|known| known.cast.as_deref_mut())
    }
}
