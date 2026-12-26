use std::collections::BTreeMap;

use gemma::{Endpoint, Error, Graph, GraphError, Node, NodeGroup, Place, Routes, words};

use super::Document;

pub type Misplaced = BTreeMap<String, BTreeMap<String, String>>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Refusal {
    pub text: String,
    pub cards: Vec<String>,
}

impl From<String> for Refusal {
    fn from(text: String) -> Self {
        Self {
            text,
            cards: vec![],
        }
    }
}

impl From<&str> for Refusal {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl From<Refusal> for String {
    fn from(refusal: Refusal) -> Self {
        refusal.text
    }
}

fn home<'a>(graph: &'a Graph, id: &str) -> Option<&'a NodeGroup> {
    let holds = |group: &&NodeGroup| group.members.iter().any(|member| member == id);
    graph.groups.iter().find(holds)
}

impl Document {
    pub(in crate::editor) fn title(&self, graph: &Graph, id: &str) -> String {
        match graph.place(id) {
            Some(Place::Node(Node {
                name: Some(name), ..
            })) => name.clone(),
            Some(Place::Node(node)) => {
                let name = self.live.name(&node.kind).unwrap_or(&node.kind);
                let spec = self.live.interfaces().get(id);
                spec.map_or(name, |spec| spec.title(name)).into()
            }
            Some(Place::Group(group)) => group.name.clone(),
            Some(Place::Inlet(_)) => "Inputs".into(),
            Some(Place::Outlet(_)) => "Outputs".into(),
            None => id.into(),
        }
    }

    fn mismatch(
        &self,
        graph: &Graph,
        [from, to]: [&Endpoint; 2],
        [actual, expected]: [&gemma::Shape; 2],
        port: &str,
    ) -> String {
        let mut taker = self.title(graph, &to.node);
        let [source, group] = [from, to].map(|end| home(graph, &end.node));
        if let Some(group) = group
            && source.is_none_or(|source| source.id != group.id)
        {
            taker = format!("{taker} in “{}”", group.name);
        }
        words::refusal(&taker, port, expected, actual)
    }

    pub fn failure(&self, error: Error) -> Refusal {
        match error {
            Error::Resolve { id, kind, message } => Refusal {
                text: format!("{}: {message}", self.live.name(&kind).unwrap_or(&kind)),
                cards: vec![id],
            },
            Error::Definition { message, .. } | Error::Execution(message) => message.into(),
            other => other.to_string().into(),
        }
    }

    pub fn refuse(&mut self, error: Error, graph: &Graph) -> Refusal {
        let Error::Graph(error) = error else {
            return self.failure(error);
        };
        let input = match &error {
            GraphError::Mismatch { to, .. } => self.input_name(graph, to),
            _ => None,
        };
        self.explain(error, graph, input)
    }

    pub fn misfits(&self, routes: &Routes) -> Misplaced {
        let mut found = Misplaced::new();
        for (end, error) in self.graph.astray(routes, self.live.interfaces()) {
            let text = match error {
                GraphError::Complaint { message, .. } => message,
                error => self.explain(error, &self.graph, None).text,
            };
            found.entry(end.node).or_default().insert(end.port, text);
        }
        found
    }

    fn explain(&self, error: GraphError, graph: &Graph, input: Option<String>) -> Refusal {
        let names = |ids: &[String]| {
            let names = ids.iter().map(|id| self.title(graph, id));
            words::list(names, 3).unwrap_or_default()
        };
        let spec = |end: &Endpoint| self.live.interfaces().get(&end.node);
        let left = |end: Endpoint, side: &str| {
            let card = self.title(graph, &end.node);
            let spec = spec(&end);
            let told = spec.and_then(|spec| spec.told(side == "input", &end.port));
            let (name, ending) = told.map_or((&*end.port, ""), |name| (name, " any more"));
            Refusal {
                text: format!("{card} has no {side} “{name}”{ending}."),
                cards: vec![end.node],
            }
        };
        match error {
            GraphError::Mismatch {
                from,
                to,
                actual,
                expected,
            } => {
                let name = || spec(&to).map(|spec| spec.name(true, &to.port));
                let port = input.or_else(name).unwrap_or_else(|| to.port.clone());
                Refusal {
                    text: self.mismatch(graph, [&from, &to], [&actual, &expected], &port),
                    cards: vec![to.node, from.node],
                }
            }
            GraphError::Complaint { to, message, .. } => Refusal {
                text: format!("{}: {message}", self.title(graph, &to.node)),
                cards: vec![to.node],
            },
            GraphError::InstantFeedback(cards) => {
                let delays = |kind: &str| {
                    let meta = self.live.metadata(kind);
                    meta.is_some_and(|meta| meta.delay.is_some())
                };
                let mut nodes = graph.nodes.iter();
                let delay = nodes.find(|node| cards.contains(&node.id) && delays(&node.kind));
                let text = match delay {
                    Some(node) => format!(
                        "In a loop, the time of {} must be above 0 and not come from a cable.",
                        self.title(graph, &node.id)
                    ),
                    None => format!("The loop through {} needs a Delay.", names(&cards)),
                };
                Refusal { text, cards }
            }
            GraphError::FeedbackType(cards) => Refusal {
                text: format!(
                    "The loop through {} turns its value into another kind on every round.",
                    names(&cards)
                ),
                cards,
            },
            GraphError::UnknownInput(end) => left(end, "input"),
            GraphError::UnknownOutput(end) => left(end, "output"),
            other => self.failure(other.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gemma::Values;
    use serde_json::json;

    fn port(node: &str, port: &str) -> Endpoint {
        Endpoint {
            node: node.into(),
            port: port.into(),
        }
    }

    #[tokio::test]
    async fn refusals_name_cards_and_ports_like_the_canvas() {
        let mut doc = Document::demo().await.unwrap();
        let repeat = doc.add("repeat").unwrap();
        let (delay, hold) = (doc.add("delay").unwrap(), doc.add("hold").unwrap());
        let mix = "mix-3".to_owned();
        let group = doc.group(&["color-2".into(), mix.clone()], &[]).unwrap();
        let wrong = doc.connect(port(&repeat, "repeated"), port(&group, "Color"));
        let wrong = wrong.unwrap_err();
        assert_eq!(wrong.text, "Color 1 takes a color, not a list of numbers.");
        assert_eq!(wrong.cards, [mix, repeat]);

        doc.connect(port(&hold, "value"), port(&delay, "value"))
            .unwrap();
        let wire = |doc: &mut Document| doc.connect(port(&delay, "value"), port(&hold, "value"));
        doc.set(&delay, Values::from([("delay".into(), json!(0))]))
            .unwrap();
        assert_eq!(
            wire(&mut doc).unwrap_err().text,
            "In a loop, the time of Delay must be above 0 and not come from a cable."
        );
        let own = doc.connect(port(&hold, "value"), port(&hold, "value"));
        assert_eq!(
            own.unwrap_err().text,
            "The loop through Hold needs a Delay."
        );
        let set = |doc: &mut Document, time: u32| {
            doc.set(&delay, Values::from([("delay".into(), json!(time))]))
                .unwrap();
        };
        set(&mut doc, 1);
        wire(&mut doc).unwrap();
        let before = (doc.graph.clone(), doc.live.interfaces().clone());
        set(&mut doc, 0);
        assert_eq!(
            doc.misfits(&doc.routes())[&delay]["value"],
            "In a loop, the time of Delay must be above 0 and not come from a cable."
        );
        assert_eq!(doc.graph.connections, before.0.connections);
        set(&mut doc, 1);
        assert_eq!((doc.graph, doc.live.interfaces().clone()), before);
    }
}
