use std::collections::{BTreeMap, HashMap, HashSet};

use super::{Endpoint, Graph, GraphError, Routes, Step};
use crate::Interfaces;

pub type Misfits = BTreeMap<String, GraphError>;

impl GraphError {
    pub fn giver(&self) -> Option<&Endpoint> {
        match self {
            Self::Mismatch { from, .. } | Self::Complaint { from, .. } => Some(from),
            _ => None,
        }
    }

    pub fn is_loop(&self) -> bool {
        matches!(self, Self::FeedbackType(_))
    }
}

impl Step<'_> {
    pub fn loosen(&mut self, error: &GraphError) -> bool {
        let here = |to: &Endpoint| to.node == self.node.id;
        let ports: Vec<_> = match error {
            GraphError::Mismatch { to, .. } | GraphError::Complaint { to, .. } if here(to) => {
                vec![to.port.clone()]
            }
            GraphError::FeedbackType(ids) if ids.contains(&self.node.id) => {
                let mut late = self.late.iter();
                let found = late.find(|port| {
                    let from = self.sources.get(*port);
                    from.is_some_and(|from| ids.contains(&from.node))
                });
                found.cloned().into_iter().collect()
            }
            _ => vec![],
        };
        for port in &ports {
            self.sources.remove(port);
            self.open.insert(port.clone());
            self.misfits.insert(port.clone(), error.clone());
        }
        !ports.is_empty()
    }
}

impl Graph {
    pub fn astray(&self, routes: &Routes, nodes: &Interfaces) -> HashMap<Endpoint, GraphError> {
        if nodes.values().all(|spec| spec.misfits.is_empty()) {
            return HashMap::new();
        }
        let mut found = HashMap::new();
        let (mut carrying, mut idle) = (HashSet::new(), HashMap::new());
        for wire in &self.connections {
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
