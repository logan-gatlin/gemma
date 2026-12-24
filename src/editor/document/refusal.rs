use gemma::{Endpoint, Error, Graph, GraphError, NodeGroup, Place};

use super::Document;
use crate::editor::words;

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
    fn title(&self, graph: &Graph, id: &str) -> String {
        match graph.place(id) {
            Some(Place::Node(node)) => self.live.name(&node.kind).unwrap_or(&node.kind).into(),
            Some(Place::Group(group)) => group.name.clone(),
            Some(Place::Inlet(_)) => "Inputs".into(),
            Some(Place::Outlet(_)) => "Outputs".into(),
            None => id.into(),
        }
    }

    fn lost(&self, graph: &Graph, port: &Endpoint, input: bool) -> String {
        let card = self.title(graph, &port.node);
        let spec = self.live.interfaces().get(&port.node);
        let spec = spec.filter(|spec| {
            let ports = if input { &spec.inputs } else { &spec.outputs };
            ports.contains_key(&port.port)
        });
        match spec.map(|spec| spec.name(input, &port.port)) {
            Some(name) => format!("{card} would lose {name}, which has a cable. Unplug it first."),
            None if input => format!("{card} has no input {}.", port.port),
            None => format!("{card} has no output {}.", port.port),
        }
    }

    fn mismatch(
        &mut self,
        graph: &Graph,
        [from, to]: [&Endpoint; 2],
        [actual, expected]: [&gemma::Shape; 2],
    ) -> String {
        let port = self.input_name(graph, to);
        let port = port.as_ref().unwrap_or(&to.port);
        let homes = [from, to].map(|end| home(graph, &end.node));
        let apart = homes[0].map(|group| &group.id) != homes[1].map(|group| &group.id);
        let card = |end: &Endpoint, home: Option<&NodeGroup>| {
            let title = self.title(graph, &end.node);
            match home.filter(|_| apart) {
                Some(group) => format!("{title} in “{}”", group.name),
                None => title,
            }
        };
        let (giver, taker) = (card(from, homes[0]), card(to, homes[1]));
        match words::lacking(expected, actual) {
            Some(part) => format!(
                "{taker} needs “{part}” in the {} for {port}, which {giver} does not give.",
                words::kind(actual)
            ),
            None => format!(
                "{taker} takes {} for {port}, but {giver} gives {}.",
                words::a_kind(expected),
                words::a_kind(actual)
            ),
        }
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
        let names = |ids: &[String]| {
            let names = ids.iter().map(|id| self.title(graph, id));
            words::list(names, 3).unwrap_or_default()
        };
        match error {
            Error::Graph(GraphError::Mismatch {
                from,
                to,
                actual,
                expected,
            }) => Refusal {
                text: self.mismatch(graph, [&from, &to], [&actual, &expected]),
                cards: vec![to.node, from.node],
            },
            Error::Graph(GraphError::InstantFeedback(cards)) => {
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
            Error::Graph(GraphError::FeedbackType(cards)) => Refusal {
                text: format!(
                    "The loop through {} turns its value into another kind on every round.",
                    names(&cards)
                ),
                cards,
            },
            Error::Graph(GraphError::UnknownInput(port)) => Refusal {
                text: self.lost(graph, &port, true),
                cards: vec![port.node],
            },
            Error::Graph(GraphError::UnknownOutput(port)) => Refusal {
                text: self.lost(graph, &port, false),
                cards: vec![port.node],
            },
            other => self.failure(other),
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
        assert_eq!(
            wrong.text,
            "Mix in “Group” takes 3 or 4 numbers for Color 1, but Repeat gives a list of numbers."
        );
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
        doc.set(&delay, Values::from([("delay".into(), json!(1))]))
            .unwrap();
        wire(&mut doc).unwrap();
    }
}
