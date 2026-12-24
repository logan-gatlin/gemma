use super::*;
use crate::editor::stash::Stamps;
use gemma::Interface;

pub(super) struct Known {
    stamps: Stamps,
    kind: Arc<NodeKind>,
    ports: Option<Interface>,
}

impl Known {
    fn fits(&self, saved: &Saved, kind: &Arc<NodeKind>) -> bool {
        self.stamps == saved.stamps && Arc::ptr_eq(&self.kind, kind)
    }
}

impl Editor {
    pub(in crate::editor::view) fn ports_of(
        &self,
        saved: &Saved,
        kind: &Arc<NodeKind>,
    ) -> Option<&Interface> {
        let known = self.stash.ports.get(&saved.path)?;
        known.ports.as_ref().filter(|_| known.fits(saved, kind))
    }

    pub(in crate::editor::view) fn look_up_ports(&mut self, cx: &mut Context<Self>) {
        let Some(spot) = self.tray.spot() else { return };
        let Some(ware) = &spot.ware else { return };
        let Some(kind) = self.worker.library.get(&spot.kind).cloned() else {
            return;
        };
        let saved = ware.saved.clone();
        let known = self.stash.ports.get(&saved.path);
        if known.is_some_and(|known| known.fits(&saved, &kind)) {
            return;
        }
        let answer = self.worker.ports(spot.kind.clone(), saved.path.clone());
        let known = Known {
            stamps: saved.stamps.clone(),
            kind: kind.clone(),
            ports: None,
        };
        self.stash.ports.insert(saved.path.clone(), known);
        let answer = cx.background_spawn(async move { answer.recv().ok() });
        cx.spawn(async move |this, cx| {
            let ports = answer.await;
            let _ = this.update(cx, |this, cx| {
                let known = this.stash.ports.get_mut(&saved.path);
                if let Some(known) = known.filter(|known| known.fits(&saved, &kind)) {
                    known.ports = Some(ports.unwrap_or_else(|| kind.interface.clone()));
                    this.redraw(cx);
                }
            });
        })
        .detach();
    }
}
