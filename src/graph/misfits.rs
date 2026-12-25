use std::collections::{BTreeMap, HashMap, HashSet};

use super::{Endpoint, Graph, GraphError, Routes, Step};
use crate::{Interface, Interfaces};

pub type Misfits = BTreeMap<String, GraphError>;

impl GraphError {
    pub fn giver(&self) -> Option<&Endpoint> {
        match self {
            Self::Mismatch { from, .. } | Self::Complaint { from, .. } => Some(from),
            Self::UnknownOutput(from) => Some(from),
            _ => None,
        }
    }

    pub fn is_loop(&self) -> bool {
        matches!(self, Self::InstantFeedback(_) | Self::FeedbackType(_))
    }
}

impl Interface {
    pub fn lacks(&self, input: &str) -> bool {
        matches!(self.misfits.get(input), Some(GraphError::UnknownInput(_)))
    }

    pub fn lost(&self, input: bool, port: &str) -> bool {
        match input {
            true => self.lacks(port),
            false => self.gone.contains(port),
        }
    }

    pub fn lacking(&self) -> impl Iterator<Item = &String> {
        self.misfits.keys().filter(|port| self.lacks(port))
    }
}

impl Step<'_> {
    pub fn loosen(&mut self, error: &GraphError) -> bool {
        let here = |to: &Endpoint| to.node == self.node.id;
        let ports: Vec<_> = match error {
            GraphError::UnknownInput(to)
            | GraphError::Mismatch { to, .. }
            | GraphError::Complaint { to, .. }
                if here(to) =>
            {
                vec![to.port.clone()]
            }
            GraphError::UnknownOutput(lost) => {
                let sources = self.sources.iter().filter(|(_, from)| *from == lost);
                sources.map(|(port, _)| port.clone()).collect()
            }
            GraphError::InstantFeedback(ids) | GraphError::FeedbackType(ids)
                if ids.contains(&self.node.id) =>
            {
                let around = |from: &Endpoint| ids.contains(&from.node);
                let found = self.sources.iter().find(|(_, from)| around(from));
                found.map(|(port, _)| port.clone()).into_iter().collect()
            }
            _ => vec![],
        };
        for port in &ports {
            self.sources.remove(port);
            if matches!(error, GraphError::UnknownInput(_)) {
                self.open.remove(port);
            } else {
                self.open.insert(port.clone());
            }
            self.misfits.insert(port.clone(), error.clone());
        }
        !ports.is_empty()
    }
}

impl Graph {
    pub fn astray(&self, routes: &Routes, nodes: &Interfaces) -> HashMap<Endpoint, GraphError> {
        let whole = |spec: &Interface| spec.misfits.is_empty() && spec.gone.is_empty();
        if nodes.values().all(|spec| whole(spec)) {
            return HashMap::new();
        }
        let mut found = HashMap::new();
        let (mut carrying, mut idle) = (HashSet::new(), HashMap::new());
        for wire in &self.connections {
            let given = nodes.get(&wire.from.node);
            if given.is_some_and(|spec| spec.gone.contains(&wire.from.port)) {
                let error = GraphError::UnknownOutput(wire.from.clone());
                found.insert(wire.to.clone(), error);
            }
            let Some(spec) = nodes.get(&wire.to.node) else {
                continue;
            };
            let ports = routes.passed(&wire.from);
            if let Some(error) = spec.misfits.get(&wire.to.port) {
                found.insert(wire.to.clone(), error.clone());
                idle.extend(ports.map(|port| (port, error)));
            } else {
                carrying.extend(ports);
            }
        }
        for end in routes.heard() {
            let error = nodes
                .get(&end.node)
                .and_then(|spec| spec.misfits.get(&end.port));
            if let Some(error) = error.filter(|error| error.is_loop()) {
                found.insert(end.clone(), error.clone());
            }
        }
        for group in &self.groups {
            for (names, end, start) in group.sides() {
                for name in names {
                    let port = |node: &str| Endpoint {
                        node: node.into(),
                        port: name.clone(),
                    };
                    let start = port(&start);
                    if let Some(error) = idle.get(&start).filter(|_| !carrying.contains(&start)) {
                        found.insert(port(&end), (*error).clone());
                    }
                }
            }
        }
        found
    }
}
