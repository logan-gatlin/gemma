use super::{Editor, Side, Tabs, names, shown};
use crate::editor::Reader;
use gemma::Endpoint;
use gpui::App;
use serde_json::json;

const SOCKETS: usize = 32;

impl Editor {
    pub(super) fn inspection(
        &self,
        id: &str,
        focus: Option<&(Side, String, String)>,
        most: Option<u32>,
        cx: &App,
    ) -> Option<Reader> {
        let snapshot = &self.worker.snapshot;
        let spec = snapshot.interfaces.get(id)?;
        let mut ports = vec![];
        let mut omitted = 0;
        for side in [Side::Output, Side::Input] {
            let input = side == Side::Input;
            let sockets = if input { &spec.inputs } else { &spec.outputs };
            let groups = if input {
                &spec.groups
            } else {
                &spec.output_groups
            };
            let wanted = focus.and_then(|(selected, key, name)| {
                if side == *selected {
                    Some(key.as_str())
                } else if most.is_none() {
                    names::part(spec, side, name)
                } else {
                    None
                }
            });
            for key in sockets.keys() {
                if spec.covers(input, key)
                    || focus.is_some()
                        && !wanted.is_some_and(|name| {
                            key == name
                                || groups
                                    .get(name)
                                    .is_some_and(|group| group.members.contains(key))
                        })
                {
                    continue;
                }
                if ports.len() >= SOCKETS {
                    omitted += 1;
                    continue;
                }
                let end = Endpoint {
                    node: id.into(),
                    port: key.clone(),
                };
                let socket = if input {
                    snapshot.graph.end(&end)
                } else {
                    snapshot.routes.source(&end)
                }
                .unwrap_or(&end);
                ports.push(json!([
                    socket.node,
                    socket.port,
                    shown(spec, side, key),
                    input
                ]));
            }
        }
        let question = json!({"id": id, "ports": ports, "focus": focus.is_some(), "omitted": omitted, "most": most});
        Some(self.worker.reader(question, cx))
    }
}

impl Tabs {
    pub(crate) fn output(
        &mut self,
        name: &str,
        most: u32,
        cx: &App,
    ) -> Result<Option<Reader>, String> {
        let desk = self.know(cx)?;
        let editor = self.front.read(cx);
        let sight = editor.sight(self.hand.names(desk), cx);
        let spot = sight.spot(name, &[Side::Output])?;
        let Some(part) = &spot.part else {
            return Ok(None);
        };
        let id = spot.card.id.as_deref().ok_or("The card isn't there.")?;
        editor
            .inspection(id, Some(part), Some(most), cx)
            .map(Some)
            .ok_or_else(|| "The output isn't ready.".into())
    }
}
