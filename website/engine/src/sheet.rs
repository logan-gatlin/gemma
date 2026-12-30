use crate::{Connection, Endpoint, Form, Node, Settings, Sheet, Spot};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub fn open(text: &str, form: Form) -> Result<Value, String> {
    let sheet = Sheet::read(text, form)?;
    let graph = &sheet.graph;
    let nodes = graph.nodes.iter().map(
        |node| json!({"id": node.id, "kind": node.kind, "title": node.name, "args": node.args, "config": node.config, "closed": sheet.closed.get(&node.id)}),
    );
    let groups = graph.groups.iter().map(|group| {
        json!({
            "id": group.id, "name": group.name, "members": group.members,
            "inputs": group.inputs, "outputs": group.outputs,
            "closed": sheet.closed.get(&group.id),
        })
    });
    Ok(json!({
        "nodes": nodes.collect::<Vec<_>>(), "groups": groups.collect::<Vec<_>>(),
        "positions": sheet.places, "cables": graph.connections,
    }))
}

#[derive(Deserialize)]
struct Card {
    id: String,
    kind: String,
    args: Settings,
    config: Settings,
}

#[derive(Deserialize)]
struct Cable {
    from: Endpoint,
    to: Endpoint,
    #[serde(default)]
    late: bool,
}

#[derive(Deserialize)]
pub struct Edits {
    source: Option<String>,
    nodes: Vec<Card>,
    cables: Vec<Cable>,
    positions: Option<BTreeMap<String, Spot>>,
}

impl Edits {
    pub fn apply(self) -> Result<Sheet, String> {
        let mut sheet = match self.source {
            Some(text) => Sheet::read(&text, Form::Project)?,
            None => Sheet::default(),
        };
        let graph = &mut sheet.graph;
        for card in self.nodes {
            if let Some(node) = graph.nodes.iter_mut().find(|node| node.id == card.id) {
                node.args = card.args;
                node.config = card.config;
            } else {
                let mut node = Node::new(&card.id, &card.kind);
                node.args = card.args;
                node.config = card.config;
                graph.nodes.push(node);
            }
        }
        graph.connections = self
            .cables
            .into_iter()
            .map(|Cable { from, to, late }| Connection { from, to, late })
            .collect();
        if let Some(positions) = self.positions {
            sheet.places.extend(positions);
        }
        Ok(sheet)
    }
}
