use std::collections::BTreeMap;

use gemma::{Endpoint, Error, Graph, GraphError, NodeGroup, Place, Routes, words};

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

fn doorway(graph: &Graph, from: &Endpoint, to: &Endpoint) -> Option<Endpoint> {
    let mut door = None;
    let mut end = to.clone();
    while let Some(group) = home(graph, &end.node) {
        if from.node == group.inlet() || group.members.contains(&from.node) {
            break;
        }
        let inlet = group.inlet();
        let mut wires = graph.connections.iter();
        let wire = wires.find(|wire| wire.to == end && wire.from.node == inlet)?;
        end = Endpoint {
            node: group.id.clone(),
            port: wire.from.port.clone(),
        };
        door = Some(end.clone());
    }
    door
}

impl Document {
    pub(in crate::editor) fn title(&self, graph: &Graph, id: &str) -> String {
        match graph.place(id) {
            Some(Place::Node(node)) => {
                if let Some(name) = &node.name {
                    return name.clone();
                }
                let name = self.live.name(&node.kind).unwrap_or(&node.kind);
                name.into()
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
            let text = self.explain(error, &self.graph, None).text;
            found.entry(end.node).or_default().insert(end.port, text);
        }
        for (id, spec) in self.live.interfaces() {
            for port in spec.stray.difference(&spec.vacant) {
                let card = self.title(&self.graph, id);
                let text = format!("{card} has no input “{port}”.");
                found
                    .entry(id.clone())
                    .or_default()
                    .insert(port.clone(), text);
            }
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
            let name = spec.map_or(&*end.port, |spec| spec.label(side == "input", &end.port));
            Refusal {
                text: format!("{card} has no {side} “{name}”."),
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
                let door = doorway(graph, &from, &to);
                let whole = door.as_ref().and_then(|door| {
                    let specs = graph.interfaces(&graph.routes().ok()?, self.live.interfaces());
                    specs.get(&door.node)?.inputs.get(&door.port).cloned()
                });
                let expected = whole.unwrap_or(*expected);
                let port = door.map(|door| door.port).or(input).or_else(name);
                let port = port.unwrap_or_else(|| to.port.clone());
                Refusal {
                    text: self.mismatch(graph, [&from, &to], [&actual, &expected], &port),
                    cards: vec![to.node, from.node],
                }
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
    use crate::fixture::Fixture;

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
        let number = doc.add("number").unwrap();
        doc.connect(port(&number, "value"), port(&repeat, "item"))
            .unwrap();
        let mix = "mix-3".to_owned();
        let group = doc.group(&["color-2".into(), mix.clone()], &[], 0).unwrap();
        let wrong = doc.connect(port(&repeat, "repeated"), port(&group, "Color"));
        let wrong = wrong.unwrap_err();
        assert_eq!(wrong.text, "Color takes a color, not a list of numbers.");
        assert_eq!(wrong.cards, [mix, repeat]);
    }

    #[test]
    fn a_list_of_itself_names_the_card_that_changes_kind() {
        let mut engine = gemma::Engine::new().unwrap();
        let list = "export default class {
            static meta = { name: 'List' };
            static test = 'in in:T; out value:T[]'; execute(row) { return { value: [row.in] }; }
        }";
        engine.fixture("list", list).unwrap();
        let mut doc = Document::new(engine.live(&Graph::default()).unwrap());
        let list = doc.add("list").unwrap();
        let own = doc.connect(port(&list, "value"), port(&list, "in"));
        let why = own.unwrap_err();
        assert_eq!(why.cards, [list]);
        assert_eq!(
            why.text,
            "The loop through List turns its value into another kind on every round."
        );
    }
}
