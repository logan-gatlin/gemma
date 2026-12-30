use super::{Descriptor, GraphError, Group, InputShapes, Step};
use crate::{
    Interface, Interfaces, Ports, RECEIVER, Shape, TRANSMITTER, Values,
    signatures::{Declaration, NodeSignature, TypeForm, ValueType},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
};

#[derive(Clone, Default, PartialEq)]
struct Binding {
    members: Vec<(Shape, Value)>,
}

impl Binding {
    fn add(&mut self, kind: &Shape, written: Option<&Value>) {
        if let Shape::Union { union } = kind {
            for (i, member) in union.iter().enumerate() {
                self.add(member, written.and_then(|v| v.get("union")?.get(i)));
            }
        } else if *kind != Shape::NULL && !self.members.iter().any(|(k, _)| k == kind) {
            self.members.push((
                kind.clone(),
                written.cloned().unwrap_or_else(|| json!(kind)),
            ));
        }
    }

    fn written(&self) -> Option<Value> {
        match &self.members[..] {
            [] => None,
            [(_, value)] => Some(value.clone()),
            members => Some(
                json!({"type":"union", "union":members.iter().map(|(_, value)| value).collect::<Vec<_>>()}),
            ),
        }
    }
}

fn project(kind: &ValueType, bindings: &[Binding]) -> (Shape, Value) {
    fn visit(kind: &mut Value, bindings: &[Binding]) {
        if kind["type"] == "conditional" {
            let id = kind["id"].as_u64().unwrap() as usize;
            let nullable = kind["nullable"] == true;
            let mut target = kind["extends"].take();
            visit(&mut target, bindings);
            let target: Shape = serde_json::from_value(target).unwrap();
            let mut result = Binding::default();
            let mut choose = |branch: &str, bindings: &[Binding]| {
                let mut part = kind[branch].clone();
                visit(&mut part, bindings);
                let shape = serde_json::from_value(part.clone()).unwrap();
                if shape == Shape::NULL {
                    result.members.push((shape, part));
                } else {
                    result.add(&shape, Some(&part));
                }
            };
            let members = bindings.get(id).map_or(&[][..], |b| b.members.as_slice());
            if members.is_empty() {
                choose("yes", bindings);
                choose("no", bindings);
            } else {
                let mut narrowed = bindings.to_vec();
                for (actual, written) in members {
                    narrowed[id].members = vec![(actual.clone(), written.clone())];
                    if actual.is_open() {
                        choose("yes", &narrowed);
                        choose("no", &narrowed);
                    } else {
                        choose(
                            if actual.extends(&target) { "yes" } else { "no" },
                            &narrowed,
                        );
                    }
                }
            }
            *kind = result.written().unwrap_or_else(|| json!(Shape::Any));
            if nullable {
                kind["nullable"] = true.into();
            }
            return;
        }
        if kind["type"] == "variable" {
            let id = kind["id"].as_u64().unwrap() as usize;
            let nullable = kind["nullable"] == true;
            *kind = bindings
                .get(id)
                .and_then(Binding::written)
                .unwrap_or_else(|| json!(Shape::Any));
            if nullable {
                kind["nullable"] = true.into();
            }
        }
        let ty = kind["type"].as_str().unwrap_or_default();
        match ty {
            "drawing" | "path" | "transform" => {
                kind["word"] = kind["type"].clone();
                kind["type"] = "struct".into();
            }
            "color" => {
                kind["type"] = "vector".into();
                kind["name"] = "color".into();
                kind["length"] = 4.into();
            }
            "choice" => kind["type"] = "union".into(),
            _ => {}
        }
        for key in ["items", "optional", "index"] {
            if let Some(part) = kind.get_mut(key) {
                visit(part, bindings);
            }
        }
        for key in ["fields", "mesh"] {
            if let Some(fields) = kind.get_mut(key).and_then(Value::as_object_mut) {
                for part in fields.values_mut() {
                    visit(part, bindings);
                }
            }
        }
        if let Some(members) = kind.get_mut("union").and_then(Value::as_array_mut) {
            let mut union = Binding::default();
            for member in members {
                visit(member, bindings);
                let shape = serde_json::from_value(member.clone()).unwrap();
                if shape == Shape::NULL {
                    union.members.push((shape, member.clone()));
                } else {
                    union.add(&shape, Some(member));
                }
            }
            if let Some(mut value) = union.written() {
                if kind["nullable"] == true {
                    value["nullable"] = true.into();
                }
                *kind = value;
            }
        }
    }
    let mut value = json!(kind);
    visit(&mut value, bindings);
    (serde_json::from_value(value.clone()).unwrap(), value)
}

fn variables(kind: &ValueType, found: &mut BTreeSet<usize>) {
    use TypeForm::*;
    match &kind.form {
        Variable { id } => {
            found.insert(*id);
        }
        Conditional {
            id,
            extends,
            yes,
            no,
        } => {
            found.insert(*id);
            for part in [extends, yes, no] {
                variables(part, found);
            }
        }
        Array { items, .. }
        | Vector { items, .. }
        | Color { items, .. }
        | Points { items, .. }
        | Optional { optional: items } => variables(items, found),
        Union { union } | Choice { union } => union.iter().for_each(|item| variables(item, found)),
        Record { fields, index } | Transform { fields, index } => {
            for item in fields.values().chain(index.as_deref()) {
                variables(item, found);
            }
        }
        Drawing { fields } | Path { fields } | Mesh { mesh: fields } => {
            fields.values().for_each(|item| variables(item, found))
        }
        _ => {}
    }
}

fn ids(kind: &ValueType) -> BTreeSet<usize> {
    let mut ids = BTreeSet::new();
    variables(kind, &mut ids);
    ids
}

impl NodeSignature {
    fn bounds(&self) -> Vec<Binding> {
        fn resolve(signature: &NodeSignature, i: usize, bounds: &mut [Binding], seen: &mut [bool]) {
            if i >= seen.len() || std::mem::replace(&mut seen[i], true) {
                return;
            }
            if let Some(bound) = &signature.variables[i].bound {
                for dependency in ids(bound) {
                    resolve(signature, dependency, bounds, seen);
                }
                let (kind, value) = project(bound, bounds);
                bounds[i].add(&kind, Some(&value));
            }
        }
        let mut bounds = vec![Binding::default(); self.variables.len()];
        let mut seen = vec![false; bounds.len()];
        for i in 0..bounds.len() {
            resolve(self, i, &mut bounds, &mut seen);
        }
        bounds
    }
}

fn matched_depth(pattern: &ValueType, actual: &Shape) -> Option<usize> {
    match &pattern.form {
        TypeForm::Variable { .. } => Some(0),
        TypeForm::Array { items, .. } | TypeForm::Points { items, .. } => {
            Some(1 + matched_depth(items, actual.item()?)?)
        }
        _ => Some(1),
    }
}

fn infer(
    pattern: &ValueType,
    actual: &Shape,
    written: Option<&Value>,
    bounds: &[Binding],
    bindings: &mut [Binding],
) {
    use TypeForm::*;
    if *actual == Shape::NULL {
        return;
    }
    if let Shape::Union { union } = actual {
        for (i, member) in union.iter().enumerate() {
            infer(
                pattern,
                member,
                written.and_then(|v| v.get("union")?.get(i)),
                bounds,
                bindings,
            );
        }
        return;
    }
    let child = |part: &str| written.and_then(|value| value.get(part));
    match &pattern.form {
        Variable { id } => {
            let Some(binding) = bindings.get_mut(*id) else {
                return;
            };
            let accepts = |kind: &Shape| {
                bounds[*id].members.is_empty()
                    || bounds[*id]
                        .members
                        .iter()
                        .any(|(bound, _)| bound.accepts(kind))
            };
            if !accepts(actual) {
                return;
            }
            if let Shape::Literal { literal } = actual {
                let wide = match literal {
                    crate::Literal::Boolean(_) => Shape::Boolean,
                    crate::Literal::Number(_) => Shape::Number,
                    crate::Literal::String(_) => Shape::String,
                    crate::Literal::Null => return,
                };
                if accepts(&wide) {
                    binding.add(&wide, None);
                    return;
                }
            }
            binding.add(actual, written);
        }
        Optional { optional } => match actual {
            Shape::Optional { optional: value } => {
                infer(optional, value, child("optional"), bounds, bindings)
            }
            _ => infer(optional, actual, written, bounds, bindings),
        },
        Array { items, .. } | Vector { items, .. } | Color { items, .. } | Points { items, .. } => {
            if let Some((_, inner)) = actual.list() {
                infer(items, inner, child("items"), bounds, bindings);
            }
        }
        Record { fields, .. }
        | Transform { fields, .. }
        | Drawing { fields }
        | Path { fields }
        | Mesh { mesh: fields } => {
            let index = match &pattern.form {
                Record { index, .. } | Transform { index, .. } => index.as_deref(),
                _ => None,
            };
            if let (
                Some(item),
                Shape::Record {
                    index: Some(part), ..
                },
            ) = (index, actual)
            {
                infer(item, part, child("index"), bounds, bindings);
            }
            let (parts, written) = match actual {
                Shape::Record { fields, .. } => (fields, child("fields")),
                Shape::Mesh { mesh } => (mesh, child("mesh")),
                _ => return,
            };
            for (key, part) in parts {
                let pattern = fields.get(key).or(index);
                if let Some(pattern) = pattern {
                    infer(
                        pattern,
                        part,
                        written.and_then(|v| v.get(key)),
                        bounds,
                        bindings,
                    );
                }
            }
        }
        Choice { union } | Union { union } => {
            let mut best = (false, false, None);
            let mut matches = Vec::new();
            for part in union {
                let projected = project(part, bounds).0;
                if !projected.accepts(actual) {
                    continue;
                }
                let concrete = ids(part).is_empty();
                let rank = (
                    actual.extends(&projected),
                    concrete,
                    matched_depth(part, actual),
                );
                if rank > best {
                    matches.clear();
                    best = rank;
                }
                if !concrete && rank == best {
                    matches.push(part);
                }
            }
            for part in matches {
                infer(part, actual, written, bounds, bindings);
            }
        }
        _ => {}
    }
}

impl Interface {
    fn declaration(&self, input: bool, key: &str) -> Option<&Declaration> {
        let ports = if input {
            &self.signature.inputs
        } else {
            &self.signature.outputs
        };
        ports
            .get(key)
            .or_else(|| ports.get(self.owner(input, key)?))
    }

    pub(crate) fn declared(&mut self, step: &Step, signature: Arc<NodeSignature>) {
        self.signature = signature;
        for key in self.inputs.keys() {
            if let Some(port) = self.declaration(true, key)
                && !ids(&port.kind).is_empty()
            {
                self.deciding.insert(key.clone());
            }
        }
        if step.node.kind == TRANSMITTER
            && let Some(air) = &step.air
        {
            let mut types = Ports::new();
            air.fill(&mut types, None);
            if let Some(shape) = types.shift_remove(air.address())
                && let Some(input) = self.inputs.get_mut("value")
            {
                *input = shape;
            }
        }
    }

    pub(crate) fn suggest(&mut self) {
        for (key, group) in &self.output_groups {
            if group.members.is_empty() {
                self.outputs
                    .insert(format!("{key}0"), Shape::array(group.shape.clone(), None));
            }
        }
        if !self.signature.variables.is_empty() {
            self.specialize(&self.signature.bounds(), true);
        }
    }

    pub fn with_input(&self, key: &str, given: &Shape) -> Option<Self> {
        let signature = &self.signature;
        let decl = self.declaration(true, key)?;
        if ids(&decl.kind).is_empty() {
            return None;
        }
        let expected = self
            .inputs
            .get(key)
            .or_else(|| self.groups.get(key).map(|group| &group.shape))?;
        let given = given.among(expected);
        if !expected.takes(&given) {
            return None;
        }
        let mut row = expected.arrive(&given);
        if expected.wraps(&row) {
            row = row.wrapped();
        }
        expected.fill_colors(&mut row);
        let mut bindings = self.bindings(
            &Ports::from([(key.into(), row)]),
            &Values::new(),
            &BTreeSet::new(),
        );
        let mut spec = self.clone();
        let bounds = signature.bounds();
        for (variable, bound) in bindings.iter_mut().zip(bounds) {
            if variable.members.is_empty() {
                *variable = bound;
            }
        }
        spec.specialize(&bindings, false);
        Some(spec)
    }

    fn bindings(
        &self,
        arrivals: &Ports,
        written: &Values,
        absent: &BTreeSet<String>,
    ) -> Vec<Binding> {
        let signature = &self.signature;
        let bounds = signature.bounds();
        let mut bindings = vec![Binding::default(); bounds.len()];
        let mut defaults = vec![Binding::default(); bounds.len()];
        let locals = self
            .inputs
            .keys()
            .filter(|key| !arrivals.contains_key(*key));
        for key in arrivals.keys().chain(locals) {
            let Some(port) = self.declaration(true, key) else {
                continue;
            };
            if absent.contains(key) || ids(&port.kind).is_empty() {
                continue;
            }
            if let Some(given) = arrivals.get(key) {
                infer(&port.kind, given, written.get(key), &bounds, &mut bindings);
            } else if let Some(field) = port
                .field
                .as_ref()
                .and_then(|field| signature.fields.get(field))
                && (field.initialized || self.holds(key))
            {
                let kind = match &field.kind.form {
                    TypeForm::Array { items, .. } if port.several.is_some() => items,
                    _ => &field.kind,
                };
                let (local, value) = project(kind, &[]);
                let into = if self.locals.get(key) == Some(&Value::Null) {
                    &mut defaults
                } else {
                    &mut bindings
                };
                infer(&port.kind, &local, Some(&value), &bounds, into);
            }
        }
        for (binding, local) in bindings.iter_mut().zip(defaults) {
            if binding.members.is_empty() {
                *binding = local;
            }
        }
        bindings
    }

    fn specialize(&mut self, bindings: &[Binding], batch: bool) -> BTreeSet<String> {
        let mut missing = BTreeSet::new();
        let signature = &self.signature;
        for (key, group) in &mut self.output_groups {
            if let Some(port) = signature.outputs.get(key) {
                group.shape = project(&port.kind, bindings).0;
            }
        }
        for key in self.outputs.keys().cloned().collect::<Vec<_>>() {
            let Some(port) = self.declaration(false, &key) else {
                continue;
            };
            let vars = ids(&port.kind);
            if vars.is_empty() {
                continue;
            }
            if vars
                .iter()
                .any(|id| bindings.get(*id).is_none_or(|b| b.members.is_empty()))
            {
                missing.insert(key.clone());
            }
            let (output, written) = project(&port.kind, bindings);
            if batch {
                self.outputs[&key] = Shape::array(output, None);
                self.written
                    .insert(key, json!({"type":"array","items":written}));
            } else {
                self.outputs[&key] = output;
                self.written.insert(key, written);
            }
        }
        missing
    }
}

fn depth(shape: &Shape) -> usize {
    match shape {
        Shape::Array { items, .. }
        | Shape::Vector { items, .. }
        | Shape::Points { items, .. }
        | Shape::Optional { optional: items } => 1 + depth(items),
        Shape::Record { fields, index, .. } => {
            1 + fields
                .values()
                .chain(index.as_deref())
                .map(depth)
                .max()
                .unwrap_or_default()
        }
        Shape::Mesh { mesh: fields } => 1 + fields.values().map(depth).max().unwrap_or_default(),
        Shape::Union { union } => union.iter().map(depth).max().unwrap_or_default(),
        _ => 0,
    }
}

type Trail = BTreeMap<(String, usize), (usize, bool)>;

#[derive(Default)]
struct Evidence {
    open: BTreeSet<String>,
    trails: BTreeMap<String, Trail>,
}

impl Evidence {
    fn advances(&self, previous: &Self) -> bool {
        self.open != previous.open
            || self.trails.iter().any(|(port, trail)| {
                let seen = previous.trails.get(port);
                trail
                    .keys()
                    .any(|at| !seen.is_some_and(|old| old.contains_key(at)))
            })
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Progress {
    #[default]
    Initial,
    Learned,
    Revised,
    Unstable,
}

impl Progress {
    fn settles(
        &mut self,
        before: Option<&Shape>,
        after: Option<&Shape>,
        was_open: bool,
        open: bool,
    ) -> bool {
        let widening = || match (before, after) {
            (Some(a), Some(b)) => depth(b) <= depth(a) && a.extends(b) && !b.extends(a),
            _ => false,
        };
        *self = match *self {
            Self::Initial => Self::Learned,
            Self::Unstable => Self::Unstable,
            state if was_open && !open || was_open == open && (before == after || widening()) => {
                state
            }
            Self::Learned => Self::Revised,
            Self::Revised => Self::Unstable,
        };
        *self != Self::Unstable
    }
}

#[derive(Clone, Default)]
struct Changes {
    outputs: BTreeMap<String, Progress>,
    components: Progress,
}

impl Changes {
    fn limit(
        &mut self,
        before: &Interface,
        spec: &mut Interface,
        old: &Evidence,
        next: &mut Evidence,
    ) {
        for (key, shape) in &mut spec.outputs {
            let progress = self.outputs.entry(key.clone()).or_default();
            if !progress.settles(
                before.outputs.get(key),
                Some(shape),
                old.open.contains(key),
                next.open.contains(key),
            ) {
                *shape = Shape::array(Shape::Any, None);
                spec.written.shift_remove(key);
                next.open.insert(key.clone());
                next.trails.remove(key);
            }
        }
        if !self.components.settles(
            before.components.as_ref(),
            spec.components.as_ref(),
            false,
            false,
        ) {
            spec.components = None;
        }
    }
}

#[derive(Default)]
struct Feedback {
    anchors: BTreeSet<String>,
    evidence: BTreeMap<String, Evidence>,
    recursive: bool,
}

impl Feedback {
    fn trace(
        &mut self,
        step: &Step,
        spec: &Interface,
        bindings: &mut [Binding],
    ) -> BTreeMap<String, Trail> {
        let mut through = vec![Trail::new(); bindings.len()];
        for (key, from) in &step.sources {
            let Some(trail) = self
                .evidence
                .get(&from.node)
                .and_then(|e| e.trails.get(&from.port))
            else {
                continue;
            };
            let Some(port) = spec.declaration(true, key) else {
                continue;
            };
            for i in ids(&port.kind) {
                if let Some(at) = through.get_mut(i) {
                    at.extend(trail.clone());
                }
            }
        }
        if self.anchors.contains(&step.node.id) {
            for (i, binding) in bindings.iter_mut().enumerate() {
                if binding.members.len() > 1 {
                    binding
                        .members
                        .sort_by_cached_key(|(shape, _)| serde_json::to_vec(shape).unwrap());
                }
                let here = (step.node.id.clone(), i);
                let depth = binding
                    .members
                    .iter()
                    .map(|(kind, _)| depth(kind))
                    .max()
                    .unwrap_or_default();
                let previous = through[i].get(&here);
                let grew = previous.is_some_and(|&(was, _)| depth > was);
                if grew && previous.is_some_and(|&(_, before)| before) {
                    self.recursive = true;
                }
                through[i].insert(here, (depth, grew));
            }
        }
        let mut trails = BTreeMap::new();
        for key in spec.outputs.keys() {
            let Some(port) = spec.declaration(false, key) else {
                continue;
            };
            let mut trail = Trail::new();
            for i in ids(&port.kind) {
                if let Some(at) = through.get(i) {
                    trail.extend(at.clone());
                }
            }
            if step.node.kind == RECEIVER
                && let Some(from) = &step.broadcast
                && let Some(sent) = self
                    .evidence
                    .get(&from.node)
                    .and_then(|e| e.trails.get(&from.port))
            {
                trail.extend(sent.clone());
            }
            trails.insert(key.clone(), trail);
        }
        trails
    }
}

impl Step {
    pub(crate) fn checked(
        &mut self,
        spec: &Interface,
        interfaces: &Interfaces,
    ) -> Result<InputShapes, GraphError> {
        self.sources.retain(|key, _| !spec.covers(true, key));
        loop {
            match self.input_shapes(spec, interfaces) {
                Err(error) if self.loosen(&error) => continue,
                result => return result,
            }
        }
    }

    fn solve(
        &self,
        spec: &mut Interface,
        inputs: &InputShapes,
        mut feedback: Option<&mut Feedback>,
        upstream: &Interfaces,
    ) -> Evidence {
        if spec.signature.variables.is_empty() && self.node.kind != RECEIVER {
            spec.collect(&inputs.levels);
            return Evidence::default();
        }
        let pending = |from: &super::Endpoint| {
            feedback
                .as_ref()
                .and_then(|loop_| loop_.evidence.get(&from.node))
                .is_some_and(|e| e.open.contains(&from.port))
        };
        let missing = self
            .sources
            .iter()
            .filter(|(_, from)| pending(from))
            .map(|(key, _)| key.clone())
            .collect();
        let unheard = self.broadcast.as_ref().is_some_and(pending);
        let mut arrivals: Ports = self
            .sources
            .keys()
            .map(|key| (key.clone(), inputs.actual[key].clone()))
            .collect();
        let mut written: Values = inputs
            .typed
            .iter()
            .filter_map(|(key, descriptor)| match descriptor {
                Descriptor::Written(value) => Some((key.clone(), value.clone())),
                _ => None,
            })
            .collect();
        for key in &inputs.mixed {
            let list = &arrivals[key];
            let Some(row) = list.item() else { continue };
            let row = row.clone();
            if let Some(port) = spec.declaration(true, key)
                && matches!(
                    port.kind.form,
                    TypeForm::Union { .. } | TypeForm::Choice { .. }
                )
            {
                arrivals[key] = row;
                continue;
            }
            if let Some(kind) = written.get_mut(key) {
                *kind = json!({"type":"union","union":[kind,{"type":"array","items":kind}]});
            }
            arrivals[key] = Shape::Union {
                union: vec![row, list.clone()],
            };
        }
        let mut bindings = spec.bindings(&arrivals, &written, &missing);
        if !missing.is_empty() && bindings.iter().any(|b| b.members.is_empty()) {
            let provisional = spec.bindings(&arrivals, &written, &BTreeSet::new());
            for (binding, candidate) in bindings.iter_mut().zip(provisional) {
                if binding.members.is_empty()
                    && candidate.members.iter().any(|(kind, _)| depth(kind) > 0)
                {
                    *binding = candidate;
                }
            }
        }
        let trails = feedback
            .as_mut()
            .map(|f| f.trace(self, spec, &mut bindings))
            .unwrap_or_default();
        let mut open = spec.specialize(&bindings, true);
        if self.node.kind == RECEIVER
            && let Some(air) = &self.air
        {
            let mut typed = Ports::new();
            let from = self
                .broadcast
                .as_ref()
                .filter(|_| !unheard)
                .and_then(|end| upstream.get(&end.node)?.outputs.get(&end.port));
            air.fill(&mut typed, from.and_then(Shape::item));
            if let Some(sent) = typed.shift_remove(air.address())
                && let Some(output) = spec.outputs.get_mut("value")
            {
                *output = Shape::array(sent, None);
                spec.written.shift_remove("value");
                open.remove("value");
            } else if unheard {
                open.insert("value".into());
            }
        }
        spec.collect(&inputs.levels);
        Evidence { open, trails }
    }

    pub(crate) fn infer(&self, spec: &mut Interface, inputs: &InputShapes, upstream: &Interfaces) {
        self.solve(spec, inputs, None, upstream);
    }
}

impl Group {
    pub(crate) fn infer(&self, interfaces: &mut Interfaces) -> Result<(), GraphError> {
        let mut feedback = Feedback::default();
        let mut users = BTreeMap::<&str, Vec<usize>>::new();
        let mut todo = VecDeque::new();
        for (i, step) in self.steps.iter().enumerate() {
            let id = &step.node.id;
            let spec = &mut interfaces.get_mut(id).unwrap();
            let mut evidence = Evidence::default();
            let empty = vec![Binding::default(); spec.signature.variables.len()];
            evidence.open = Arc::make_mut(spec).specialize(&empty, true);
            if step.node.kind == RECEIVER && step.broadcast.is_some() {
                evidence.open.insert("value".into());
            }
            if !step.late.is_empty() {
                feedback.anchors.insert(id.clone());
            }
            if let Some(from) = &step.broadcast {
                feedback.anchors.insert(from.node.clone());
            }
            feedback.evidence.insert(id.clone(), evidence);
            todo.push_back(i);
            for end in step.sources.values().chain(&step.broadcast) {
                users.entry(&end.node).or_default().push(i);
            }
        }
        let mut queued = vec![true; self.steps.len()];
        let mut changes = vec![Changes::default(); self.steps.len()];
        while let Some(i) = todo.pop_front() {
            queued[i] = false;
            let mut step = self.steps[i].clone();
            let id = &self.steps[i].node.id;
            let mut spec = (*interfaces[id]).clone();
            let inputs = step.checked(&spec, interfaces)?;
            let mut next = step.solve(&mut spec, &inputs, Some(&mut feedback), interfaces);
            if feedback.recursive {
                return Err(GraphError::FeedbackType(
                    self.steps.iter().map(|step| step.node.id.clone()).collect(),
                ));
            }
            let before = &interfaces[id];
            changes[i].limit(before, &mut spec, &feedback.evidence[id], &mut next);
            if spec.outputs == before.outputs
                && spec.components == before.components
                && !next.advances(&feedback.evidence[id])
            {
                continue;
            }
            interfaces.insert(id.clone(), Arc::new(spec));
            feedback.evidence.insert(id.clone(), next);
            for &user in users.get(id.as_str()).into_iter().flatten() {
                if !std::mem::replace(&mut queued[user], true) {
                    todo.push_back(user);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Channel, Endpoint, Freight, Graph, Node};

    fn signature(input: Value, output: Value, bound: Option<Shape>) -> Arc<NodeSignature> {
        serde_json::from_value(json!({
            "variables":[{"name":"T","bound":bound}],
            "inputs":{"a":{"kind":input},"b":{"kind":{"type":"variable","id":0}}},
            "outputs":{"out":{"kind":output}},
            "args":{},"fields":{},"execute":"sync"
        }))
        .unwrap()
    }

    fn spec(step: &Step, signature: Arc<NodeSignature>) -> Interface {
        let bounds = signature.bounds();
        let mut spec = Interface {
            inputs: signature
                .inputs
                .iter()
                .map(|(key, d)| (key.clone(), project(&d.kind, &bounds).0))
                .collect(),
            outputs: Ports::from([("out".into(), Shape::array(Shape::Any, None))]),
            ..Interface::default()
        };
        spec.declared(step, signature);
        spec
    }

    #[test]
    fn conditions_choose_for_each_member_and_narrow_the_variable_in_both_branches() {
        use Shape::{Any, Boolean, Number, String as Text, Union};
        let var = json!({"type":"variable","id":0});
        let triple = Shape::vector(Some(3), None);
        let vector = Shape::vector(Some(4), None);
        let ink = Shape::vector(Some(4), Some("color".into()));
        let list = Shape::array(Number, None);
        let condition: ValueType = serde_json::from_value(json!({
            "type":"conditional","id":0,"extends":Boolean,"yes":Number,
            "no":{"type":"conditional","id":0,"extends":list,"yes":Text,
                "no":{"type":"conditional","id":0,"extends":ink,"yes":Boolean,"no":var}}
        }))
        .unwrap();
        for (inputs, expected) in [
            (vec![Boolean], Number),
            (vec![Number], Number),
            (vec![triple.clone()], triple),
            (vec![vector.clone()], vector.clone()),
            (vec![ink.clone()], Boolean),
            (vec![list.clone()], Text),
            (
                vec![list, vector.clone(), Boolean, ink],
                Union {
                    union: vec![Text, vector, Number, Boolean],
                },
            ),
            (
                vec![Any],
                Union {
                    union: vec![Number, Text, Boolean, Any],
                },
            ),
            (
                vec![],
                Union {
                    union: vec![Number, Text, Boolean, Any],
                },
            ),
        ] {
            let mut binding = Binding::default();
            for given in inputs {
                binding.add(&given, None);
            }
            assert_eq!(project(&condition, &[binding]).0, expected);
        }
        let result = serde_json::from_value(json!({"type":"struct","fields":{"value":{
            "type":"union","union":[var,Text],"nullable":true
        }}}))
        .unwrap();
        let mut binding = Binding::default();
        binding.add(&Number, None);
        assert_eq!(
            project(&result, &[binding]).1["fields"]["value"]["nullable"],
            true
        );
    }

    #[test]
    fn local_fields_and_widened_literals_both_bind_variables() {
        let node = Node::new("n", "test");
        let var = json!({"type":"variable","id":0});
        let mut sig = signature(var.clone(), var, None);
        let inner = Arc::make_mut(&mut sig);
        inner.inputs["a"].field = Some("a".into());
        inner.fields.insert(
            "a".into(),
            serde_json::from_value(json!({"kind":Shape::Number,"initialized":true})).unwrap(),
        );
        let mut spec = spec(&Step::new(&node), sig);
        spec.locals.insert("a".into(), json!(42));
        for (value, expected) in [
            (json!(2), Shape::Number),
            (
                json!("hello"),
                Shape::Union {
                    union: vec![Shape::String, Shape::Number],
                },
            ),
            (
                json!(false),
                Shape::Union {
                    union: vec![Shape::Boolean, Shape::Number],
                },
            ),
        ] {
            let given = serde_json::from_value(json!({"type":"literal","literal":value})).unwrap();
            assert_eq!(
                spec.with_input("b", &given).unwrap().outputs["out"],
                expected
            );
        }
        let locals = spec.bindings(&Ports::new(), &Values::new(), &BTreeSet::new());
        assert_eq!(locals[0].members[0].0, Shape::Number);
    }

    #[test]
    fn arrivals_are_rows_and_bind_only_the_positions_that_match() {
        use Shape::{Any, Number, String as Text, Texture, Union};
        let node = Node::new("n", "test");
        let var = json!({"type":"variable","id":0});
        let list = json!({"type":"array","items":var});
        let nested = json!({"type":"union","union":[list,{"type":"array","items":list}]});
        let color = Shape::vector(Some(4), Some("color".into()));
        let rgb = Shape::vector(Some(3), None);
        let channels = json!({"type":"union","union":[list,rgb,color]});
        let mixed = Union {
            union: vec![Number, Text],
        };
        let pair = Shape::vector(Some(2), None);
        let vectors = Union {
            union: vec![pair.clone(), rgb.clone(), Shape::vector(Some(4), None)],
        };
        let record = json!({"type":"struct","fields":{"x":var}});
        let column = json!({"type":"struct","fields":{"x":list}});
        let mut nullable = column.clone();
        nullable["fields"]["x"]["items"]["nullable"] = true.into();
        let gaps = Shape::array(
            Union {
                union: vec![Number, Shape::NULL],
            },
            None,
        );
        let map = json!({"type":"struct","fields":{},"index":var});
        let points = json!({"type":"points","items":record});
        let positions = Shape::Points {
            items: Box::new(
                serde_json::from_value(json!({"type":"struct","fields":{"x":rgb}})).unwrap(),
            ),
            length: None,
        };
        for (pattern, given, bound, expected, unsure) in [
            (&var, vec![], Some(Number), Any, false),
            (&var, vec![Number, Text], None, mixed.clone(), false),
            (&var, vec![Number, Number], None, Number, false),
            (
                &var,
                vec![Shape::array(Text, None)],
                None,
                Shape::array(Text, None),
                false,
            ),
            (&list, vec![Shape::array(Text, None)], None, Text, false),
            (&list, vec![Number], None, Number, false),
            (&list, vec![rgb.clone()], None, rgb.clone(), false),
            (&channels, vec![rgb.clone()], None, Any, false),
            (&channels, vec![color.clone()], None, Any, false),
            (
                &channels,
                vec![Shape::array(color.clone(), None)],
                None,
                color.clone(),
                false,
            ),
            (
                &channels,
                vec![Shape::array(Number, Some(3))],
                None,
                Number,
                false,
            ),
            (
                &column,
                vec![serde_json::from_value(json!({"type":"struct","fields":{"x":gaps}})).unwrap()],
                Some(Number),
                Number,
                true,
            ),
            (
                &nullable,
                vec![serde_json::from_value(json!({"type":"struct","fields":{"x":gaps}})).unwrap()],
                Some(Number),
                Number,
                false,
            ),
            (
                &nested,
                vec![Shape::array(rgb.clone(), None)],
                None,
                rgb.clone(),
                false,
            ),
            (
                &nested,
                vec![Shape::array(Shape::array(rgb.clone(), None), None)],
                None,
                rgb.clone(),
                false,
            ),
            (
                &map,
                vec![
                    serde_json::from_value(json!({"type":"struct","fields":{"x":Number,"y":Text}}))
                        .unwrap(),
                ],
                None,
                mixed.clone(),
                false,
            ),
            (
                &map,
                vec![
                    serde_json::from_value(json!({"type":"struct","fields":{},"index":Text}))
                        .unwrap(),
                ],
                None,
                Text,
                false,
            ),
            (
                &var,
                vec![vectors.clone()],
                Some(Union {
                    union: vec![Number, pair.clone(), rgb.clone()],
                }),
                Union {
                    union: vec![pair.clone(), rgb.clone()],
                },
                true,
            ),
            (
                &var,
                vec![Shape::array(vectors, None)],
                Some(Shape::array(
                    Union {
                        union: vec![Number, pair.clone(), rgb.clone()],
                    },
                    None,
                )),
                Shape::array(
                    Union {
                        union: vec![pair, rgb.clone()],
                    },
                    None,
                ),
                true,
            ),
            (&var, vec![rgb], Some(color.clone()), color, true),
            (
                &points,
                vec![positions],
                None,
                Shape::vector(Some(3), None),
                false,
            ),
            (&var, vec![mixed], Some(Number), Number, true),
            (&var, vec![Any], Some(Number), Any, true),
            (&var, vec![Text], Some(Texture), Any, false),
        ] {
            let mut step = Step::new(&node);
            let mut source = Interface::default();
            for (key, item) in ["a", "b"].into_iter().zip(&given) {
                source
                    .outputs
                    .insert(key.into(), Shape::array(item.clone(), None));
                step.sources.insert(
                    key.into(),
                    Endpoint {
                        node: "from".into(),
                        port: key.into(),
                    },
                );
            }
            let upstream = Interfaces::from([("from".into(), Arc::new(source))]);
            let mut spec = spec(
                &step,
                signature(pattern.clone(), var.clone(), bound.clone()),
            );
            if let [given] = given.as_slice() {
                let mut menu = spec.clone();
                menu.suggest();
                assert_eq!(
                    menu.outputs["out"].item(),
                    Some(bound.as_ref().unwrap_or(&Any))
                );
                if bound != Some(Texture) {
                    assert_eq!(
                        menu.fed("a", given).as_slice(),
                        std::slice::from_ref(&expected),
                        "{given:?}"
                    );
                }
            }
            let inputs = step.checked(&spec, &upstream).unwrap();
            assert_eq!(
                !step.misfits.is_empty(),
                bound == Some(Texture),
                "{given:?}"
            );
            assert_eq!(!inputs.unsure.is_empty(), unsure, "{given:?}");
            step.infer(&mut spec, &inputs, &upstream);
            assert_eq!(spec.outputs["out"].item(), Some(&expected), "{given:?}");
        }
    }

    #[test]
    fn a_named_parameter_groups_by_its_control_and_leaves_bad_values_for_the_node() {
        let list = Shape::array(Shape::Number, None);
        for (input, hint, given, rows, expected) in [
            (Shape::One, Shape::Number, list.clone(), 2, Shape::Number),
            (Shape::Any, list.clone(), list.clone(), 1, list),
            (Shape::One, Shape::Number, Shape::String, 1, Shape::String),
            (
                Shape::One,
                Shape::vector(Some(2), None),
                Shape::Any,
                1,
                Shape::Any,
            ),
        ] {
            let spec = Interface {
                inputs: Ports::from([("a".into(), input)]),
                parameters: Ports::from([("a".into(), hint)]),
                ..Interface::default()
            };
            let source = Interface {
                outputs: Ports::from([("out".into(), Shape::array(given, None))]),
                ..Interface::default()
            };
            let mut step = Step::new(&Node::new("n", "test"));
            step.sources.insert(
                "a".into(),
                Endpoint {
                    node: "s".into(),
                    port: "out".into(),
                },
            );
            let upstream = Interfaces::from([("s".into(), Arc::new(source))]);
            let shapes = step.input_shapes(&spec, &upstream).unwrap();
            assert_eq!(shapes.levels.len(), rows);
            assert_eq!(shapes.actual["a"], expected);
            if expected == Shape::Any {
                assert_eq!(shapes.varying, spec.parameters);
            }
            assert!(shapes.unsure.is_empty());
        }
    }

    #[test]
    fn a_mixed_input_may_receive_one_row_or_a_whole_batch() {
        let vector = Shape::vector(Some(2), None);
        let list = Shape::array(vector.clone(), None);
        let both = Shape::Union {
            union: vec![vector.clone(), list.clone()],
        };
        let numbers = Shape::array(Shape::Number, None);
        let strength = Shape::Union {
            union: vec![Shape::Number, numbers],
        };
        let var = json!({"type":"variable","id":0});
        let condition =
            json!({"type":"conditional","id":0,"extends":list,"yes":Shape::Number,"no":var});
        for (bound, item, expected, mixed, unsure) in [
            (
                both.clone(),
                vector.clone(),
                Shape::Union {
                    union: vec![vector.clone(), Shape::Number],
                },
                true,
                false,
            ),
            (both, list, Shape::Number, false, false),
            (
                strength.clone(),
                vector.clone(),
                vector.clone(),
                false,
                false,
            ),
            (
                strength.clone(),
                Shape::Union {
                    union: vec![Shape::Number, vector],
                },
                strength,
                true,
                true,
            ),
        ] {
            let source = Interface {
                outputs: Ports::from([("out".into(), Shape::array(item, None))]),
                ..Interface::default()
            };
            let upstream = Interfaces::from([("s".into(), Arc::new(source))]);
            let mut step = Step::new(&Node::new("n", "test"));
            step.sources.insert(
                "a".into(),
                Endpoint {
                    node: "s".into(),
                    port: "out".into(),
                },
            );
            let mut spec = spec(
                &step,
                signature(var.clone(), condition.clone(), Some(bound)),
            );
            let inputs = step.checked(&spec, &upstream).unwrap();
            assert_eq!(!inputs.mixed.is_empty(), mixed);
            assert_eq!(!inputs.unsure.is_empty(), unsure);
            step.infer(&mut spec, &inputs, &upstream);
            assert_eq!(spec.outputs["out"].item(), Some(&expected));
        }
    }

    #[test]
    fn the_menu_follows_forward_bounds_and_stops_at_an_open_variable() {
        let mut sig = signature(
            json!({"type":"variable","id":0}),
            json!({"type":"variable","id":0}),
            None,
        );
        let step = Step::new(&Node::new("n", "test"));
        for (bound, expected) in [
            (json!({"type":"number"}), Shape::Number),
            (json!({"type":"variable","id":0}), Shape::Any),
        ] {
            Arc::make_mut(&mut sig).variables = serde_json::from_value(json!([
                {"name":"T","bound":{"type":"variable","id":1}},
                {"name":"U","bound":bound}
            ]))
            .unwrap();
            let mut menu = spec(&step, sig.clone());
            menu.suggest();
            assert_eq!(menu.outputs["out"].item(), Some(&expected));
        }
    }

    #[test]
    fn the_channel_carries_rows_and_falls_back_to_its_declared_type() {
        let mut graph = Graph::default();
        let mut node = Node::new("listener", RECEIVER);
        node.config
            .insert("receives".into(), json!("channel:level"));
        let mut step = Step::new(&node);
        let mut source = Interface::default();
        let list = Shape::array(Shape::String, None);
        source
            .outputs
            .insert("output".into(), Shape::array(list.clone(), None));
        let upstream = Interfaces::from([("feed".into(), Arc::new(source))]);
        step.broadcast = Some(Endpoint {
            node: "feed".into(),
            port: "output".into(),
        });
        let signature = serde_json::from_value(json!({
            "variables":[], "inputs":{}, "outputs":{"value":{"kind":{"type":"any"}}},
            "args":{},"fields":{},"execute":"sync"
        }))
        .unwrap();
        let mut spec = Interface {
            signature,
            outputs: Ports::from([("value".into(), Shape::array(Shape::Any, None))]),
            ..Interface::default()
        };
        for (carries, expected) in [
            (None, list.clone()),
            (Some(Freight::Number), Shape::Number),
            (Some(Freight::Text), list),
        ] {
            graph.channels.clear();
            graph.channels.push(Channel {
                carries,
                ..Channel::called("level")
            });
            step.air = graph.air(&node);
            let inputs = step.checked(&spec, &upstream).unwrap();
            step.infer(&mut spec, &inputs, &upstream);
            assert_eq!(spec.outputs["value"].item(), Some(&expected));
        }
    }

    #[test]
    fn alternating_feedback_leaves_only_the_unsettled_output_unknown() {
        let t = json!({"type":"variable","id":0});
        let u = json!({"type":"variable","id":1});
        let signature = serde_json::from_value(json!({
            "variables":[{"name":"T"},{"name":"U"}],
            "inputs":{"a":{"kind":t,"field":"a"},"b":{"kind":u}},
            "outputs":{
                "out":{"kind":{"type":"conditional","id":0,"extends":u,
                    "yes":{"type":"struct","fields":{"v":Shape::String}},"no":Shape::Number}},
                "stable":{"kind":t}
            },
            "args":{},"fields":{"a":{"kind":Shape::Number,"initialized":true}},"execute":"sync"
        }))
        .unwrap();
        let mut step = Step::new(&Node::new("n", "test"));
        step.sources.insert(
            "b".into(),
            Endpoint {
                node: "n".into(),
                port: "out".into(),
            },
        );
        step.late.insert("b".into());
        let mut face = spec(&step, signature);
        face.outputs
            .insert("stable".into(), Shape::array(Shape::Any, None));
        let mut pool = Interfaces::from([("n".into(), Arc::new(face))]);
        Group {
            steps: vec![step],
            feedback: true,
        }
        .infer(&mut pool)
        .unwrap();
        assert_eq!(pool["n"].outputs["out"].item(), Some(&Shape::Any));
        assert_eq!(pool["n"].outputs["stable"].item(), Some(&Shape::Number));
    }

    #[test]
    fn feedback_keeps_a_seed_and_only_refuses_ever_deeper_lists() {
        let node = Node::new("n", "test");
        let var = json!({"type":"variable","id":0});
        let list = json!({"type":"array","items":var});
        for (input, output, seed) in [
            (&var, &list, false),
            (&var, &list, true),
            (&var, &var, false),
            (&var, &var, true),
            (&list, &list, false),
            (&list, &list, true),
        ] {
            let mut step = Step::new(&node);
            step.sources.insert(
                "a".into(),
                Endpoint {
                    node: "n".into(),
                    port: "out".into(),
                },
            );
            step.late.insert("a".into());
            let mut signature = signature(input.clone(), output.clone(), None);
            if seed {
                let sig = Arc::make_mut(&mut signature);
                sig.inputs["b"].field = Some("b".into());
                sig.fields.insert(
                    "b".into(),
                    serde_json::from_value(
                        json!({"kind":{"type":"number","unit":"s"},"initialized":true}),
                    )
                    .unwrap(),
                );
            }
            let mut pool = Interfaces::from([("n".into(), Arc::new(spec(&step, signature)))]);
            let result = Group {
                steps: vec![step],
                feedback: true,
            }
            .infer(&mut pool);
            if input != output {
                assert!(matches!(result, Err(GraphError::FeedbackType(_))));
                continue;
            }
            result.unwrap();
            let given = pool["n"].outputs["out"].item().unwrap();
            let written = &pool["n"].written["out"]["items"];
            let (given, written) = if output == &list {
                (given.item().unwrap(), &written["items"])
            } else {
                (given, written)
            };
            if seed {
                assert_eq!(given, &Shape::Number);
                assert_eq!(written["unit"], "s");
            } else {
                assert_eq!(given, &Shape::Any);
            }
        }
    }
}
