mod native;
mod slots;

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
        } else if !self.members.iter().any(|(k, _)| k == kind) {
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

fn include(kind: &mut Value, extra: Shape) {
    let member = json!(extra);
    if let Some(members) = kind.get_mut("union").and_then(Value::as_array_mut) {
        if !members.contains(&member) {
            members.push(member);
        }
    } else if *kind != member && kind["type"] != "any" {
        *kind = json!({"type":"union","union":[kind,member]});
    }
}

fn output(port: &Declaration, bindings: &[Binding]) -> (Shape, Value) {
    project(&port.kind, bindings)
}

fn project(kind: &ValueType, bindings: &[Binding]) -> (Shape, Value) {
    fn visit(kind: &mut Value, bindings: &[Binding]) {
        let nullable =
            kind.as_object_mut().and_then(|obj| obj.remove("nullable")) == Some(Value::Bool(true));
        resolve(kind, bindings);
        if nullable {
            include(kind, Shape::NULL);
        }
    }
    fn resolve(kind: &mut Value, bindings: &[Binding]) {
        if kind["type"] == "conditional" {
            let id = kind["id"].as_u64().unwrap() as usize;
            let mut target = kind["extends"].take();
            visit(&mut target, bindings);
            let target: Shape = serde_json::from_value(target).unwrap();
            let mut result = Binding::default();
            let mut choose = |branch: &str, bindings: &[Binding]| {
                let mut part = kind[branch].clone();
                visit(&mut part, bindings);
                let shape = serde_json::from_value(part.clone()).unwrap();
                result.add(&shape, Some(&part));
            };
            let members = bindings.get(id).map_or(&[][..], |b| b.members.as_slice());
            if members.is_empty() {
                choose("yes", bindings);
                choose("no", bindings);
            } else {
                let mut narrowed = bindings.to_vec();
                for (actual, written) in members {
                    if *actual == Shape::Boolean {
                        let [off, on] = [false, true].map(|value| Shape::Literal {
                            literal: crate::Literal::Boolean(value),
                        });
                        if off.extends(&target) != on.extends(&target) {
                            for part in [on, off] {
                                let branch = if part.extends(&target) { "yes" } else { "no" };
                                narrowed[id].members = vec![(part.clone(), json!(part))];
                                choose(branch, &narrowed);
                            }
                            continue;
                        }
                    }
                    narrowed[id].members = vec![(actual.clone(), written.clone())];
                    let extends = actual.extends(&target);
                    if extends || actual.may_extend(&target) {
                        choose("yes", &narrowed);
                    }
                    if !extends {
                        choose("no", &narrowed);
                    }
                }
            }
            *kind = result.written().unwrap_or_else(|| json!(Shape::Any));
            return;
        }
        if kind["type"] == "variable" {
            let id = kind["id"].as_u64().unwrap() as usize;
            *kind = bindings
                .get(id)
                .and_then(Binding::written)
                .unwrap_or_else(|| json!(Shape::Any));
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
        for key in ["items", "optional", "index", "body"] {
            if let Some(part) = kind.get_mut(key) {
                visit(part, bindings);
            }
        }
        if let Some(parts) = kind.get_mut("parts").and_then(Value::as_array_mut) {
            for part in parts {
                visit(part, bindings);
            }
            native::expand(kind);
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
                union.add(&shape, Some(member));
            }
            if let Some(value) = union.written() {
                *kind = value;
            }
        }
    }
    let mut value = json!(kind);
    visit(&mut value, bindings);
    (serde_json::from_value(value.clone()).unwrap(), value)
}

fn variables(kind: &ValueType, found: &mut impl FnMut(usize, bool)) {
    use TypeForm::*;
    match &kind.form {
        Variable { id } => found(*id, false),
        Conditional {
            id,
            extends,
            yes,
            no,
        } => {
            found(*id, true);
            for part in [extends, yes, no] {
                variables(part, found);
            }
        }
        Array { items, .. }
        | Vector { items, .. }
        | Color { items, .. }
        | Points { items, .. }
        | Recursive { body: items, .. }
        | Optional { optional: items } => variables(items, found),
        Typed { parts, .. }
        | Set { parts, .. }
        | Map { parts, .. }
        | Tuple { parts, .. }
        | Template { parts, .. } => parts.iter().for_each(|item| variables(item, found)),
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
    variables(kind, &mut |id, _| {
        ids.insert(id);
    });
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

fn local_type(kind: &ValueType, value: &Value, bounds: &[Binding]) -> (Shape, Value) {
    let (shape, written) = project(kind, bounds);
    if !matches!(shape, Shape::Union { .. } | Shape::Any) {
        return (shape, written);
    }
    if !value.is_array() && !value.is_object() {
        let literal = serde_json::from_value(value.clone()).unwrap();
        let actual = Shape::Literal { literal };
        return (actual.clone(), json!(actual));
    }
    if let Shape::Union { union } = &shape {
        let mut choices = union.iter().enumerate().filter(|(_, part)| match part {
            Shape::Record { fields, .. } => {
                value.is_object()
                    && fields.iter().all(|(key, part)| {
                        matches!(part, Shape::Optional { .. }) || value.get(key).is_some()
                    })
            }
            _ => part.list().is_some_and(|(length, _)| {
                value
                    .as_array()
                    .is_some_and(|items| length.is_none_or(|n| n as usize == items.len()))
            }),
        });
        if let Some((i, part)) = choices.next()
            && choices.next().is_none()
        {
            return (part.clone(), written["union"][i].clone());
        }
    }
    (shape, written)
}

fn matched_depth(pattern: &ValueType, actual: &Shape) -> Option<usize> {
    match &pattern.form {
        TypeForm::Variable { .. } => Some(0),
        TypeForm::Array { items, .. } | TypeForm::Points { items, .. } => {
            Some(1 + matched_depth(items, actual.list()?.1)?)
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
    if *actual == Shape::NULL && pattern.nullable {
        return;
    }
    if let Recursive { body, .. } = &pattern.form {
        return infer(body, actual, written, bounds, bindings);
    }
    if matches!(actual, Shape::Recursive { .. })
        && !matches!(pattern.form, Variable { .. } | Reference { .. })
    {
        let expanded = native::unfold(&json!(actual));
        let value = written.map(native::unfold);
        return infer(
            pattern,
            &serde_json::from_value(expanded).unwrap(),
            value.as_ref(),
            bounds,
            bindings,
        );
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
                    crate::Literal::Null => Shape::NULL,
                };
                if accepts(&wide) {
                    binding.add(&wide, None);
                    return;
                }
            }
            binding.add(actual, written);
        }
        Typed { .. } | Set { .. } | Map { .. } | Tuple { .. } | Template { .. } => {
            native::arguments(pattern, actual, written, bounds, bindings);
        }
        Optional { optional } => match actual {
            Shape::Optional { optional: value } => {
                infer(optional, value, child("optional"), bounds, bindings)
            }
            _ => infer(optional, actual, written, bounds, bindings),
        },
        Array { items, .. } | Vector { items, .. } | Color { items, .. } | Points { items, .. } => {
            if let Shape::Tuple { parts, .. } = actual {
                for (i, part) in parts.iter().enumerate() {
                    let source = child("parts").and_then(|v| v.get(i));
                    if let Shape::Optional { optional } = part {
                        infer(
                            items,
                            optional,
                            source.and_then(|v| v.get("optional")),
                            bounds,
                            bindings,
                        );
                        infer(items, &Shape::Undefined, None, bounds, bindings);
                    } else {
                        infer(items, part, source, bounds, bindings);
                    }
                }
            } else if let Some((_, inner)) = actual.list() {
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
            let mut best = (false, false, false, None);
            let mut matches = Vec::new();
            for part in union {
                let projected = project(part, bounds).0;
                if !projected.accepts(actual) {
                    continue;
                }
                let concrete = ids(part).is_empty();
                let depth = matched_depth(part, actual);
                let rank = (
                    !concrete && depth.is_some_and(|n| n > 0),
                    actual.fits_pattern(&projected),
                    concrete,
                    depth,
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

    fn widest(&self, input: bool, key: &str) -> Option<[Shape; 2]> {
        let Some(port) = self.declaration(input, key) else {
            return Some([Shape::Any, Shape::Any]);
        };
        let (mut free, mut conditional) = (false, false);
        variables(&port.kind, &mut |_, test| {
            free = true;
            conditional |= test;
        });
        if conditional {
            return Some([Shape::Any, Shape::Any]);
        }
        let bounds = self.signature.bounds();
        let open = vec![Binding::default(); bounds.len()];
        free.then(|| [open, bounds].map(|bindings| project(&port.kind, &bindings).0))
    }

    pub fn could_feed(&self, output: &str, taker: &Self, input: &str) -> bool {
        let (given, wanted) = (self.widest(false, output), taker.widest(true, input));
        if given.is_none() && wanted.is_none() {
            return false;
        }
        let own = |spec: &Self, side: bool, key: &str| {
            let (ports, groups) = match side {
                true => (&spec.inputs, &spec.groups),
                false => (&spec.outputs, &spec.output_groups),
            };
            let group = || groups.get(key).map(|group| &group.shape);
            let shape = ports.get(key).or_else(group)?;
            Some([shape.clone(), shape.clone()])
        };
        let given = given.or_else(|| own(self, false, output));
        let wanted = wanted.or_else(|| own(taker, true, input));
        wanted
            .zip(given)
            .is_none_or(|([open, bound], [given, most])| {
                open.meets(&given, true) && bound.meets(&most, false)
            })
    }

    pub(crate) fn declared(&mut self, step: &Step, signature: Arc<NodeSignature>) {
        self.signature = signature;
        self.declare_slots(step);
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
                self.outputs.insert(format!("{key}0"), group.shape.clone());
            }
        }
        if !self.signature.variables.is_empty() {
            self.specialize(&self.signature.bounds());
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
        if !expected.takes(given) {
            return None;
        }
        let mut row = expected.arrive(given);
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
        spec.specialize_inputs(&bindings);
        spec.specialize(&bindings);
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
        for (key, port) in &signature.inputs {
            if let Some(id) = port.several.and_then(|s| s.id)
                && let Some(group) = self.groups.get(key)
            {
                let count = group.members.len();
                let tuple = if group.shape == Shape::Number && count > 0 {
                    Shape::vector(Some(count as u32), None)
                } else {
                    Shape::Tuple {
                        parts: vec![group.shape.clone(); count],
                        rest: None,
                        readonly: true,
                    }
                };
                bindings[id].add(&tuple, None);
            }
        }
        for (key, field) in &signature.fields {
            if !signature.inputs.contains_key(key)
                && !ids(&field.kind).is_empty()
                && let Some(value) = self.config.get(key)
            {
                let (actual, written) = local_type(&field.kind, value, &bounds);
                infer(&field.kind, &actual, Some(&written), &bounds, &mut bindings);
            }
        }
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
                if let Shape::Union { union } = given {
                    for (i, part) in union.iter().enumerate() {
                        if *part != Shape::Undefined {
                            infer(
                                &port.kind,
                                part,
                                written.get(key).and_then(|v| v.get("union")?.get(i)),
                                &bounds,
                                &mut bindings,
                            );
                        }
                    }
                } else if *given != Shape::Undefined {
                    infer(&port.kind, given, written.get(key), &bounds, &mut bindings);
                }
            } else if let Some(value) = self.locals.get(key) {
                let field = port
                    .field
                    .as_ref()
                    .and_then(|key| signature.fields.get(key));
                let kind = field.map_or(&port.kind, |field| match &field.kind.form {
                    TypeForm::Array { items, .. } if port.several.is_some() => items,
                    _ => &field.kind,
                });
                let (local, written) = local_type(kind, value, &bounds);
                infer(&port.kind, &local, Some(&written), &bounds, &mut bindings);
            }
        }
        for (id, var) in signature.variables.iter().enumerate() {
            if bindings[id].members.is_empty()
                && let Some(fallback) = &var.fallback
            {
                let (kind, written) = project(fallback, &bindings);
                bindings[id].add(&kind, Some(&written));
            }
        }
        bindings
    }

    fn specialize_inputs(&mut self, bindings: &[Binding]) {
        for (key, port) in &self.signature.inputs {
            let mut conditional = false;
            variables(&port.kind, &mut |_, test| conditional |= test);
            if !conditional {
                continue;
            }
            let shape = project(&port.kind, bindings).0;
            if let Some(group) = self.groups.get_mut(key) {
                group.shape = shape.clone();
                for name in &group.members {
                    self.inputs.insert(name.clone(), shape.clone());
                }
            } else if let Some(input) = self.inputs.get_mut(key) {
                *input = shape;
            }
        }
    }

    fn specialize(&mut self, bindings: &[Binding]) -> BTreeSet<String> {
        let mut missing = BTreeSet::new();
        let signature = &self.signature;
        for (key, group) in &mut self.output_groups {
            if let Some(port) = signature.outputs.get(key) {
                group.shape = output(port, bindings).0;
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
            let (output, written) = output(port, bindings);
            self.outputs[&key] = output;
            self.written.insert(key, written);
        }
        missing
    }
}

fn depth(shape: &Shape) -> usize {
    match shape {
        Shape::Array { items, .. }
        | Shape::Vector { items, .. }
        | Shape::Points { items, .. }
        | Shape::Recursive { body: items, .. }
        | Shape::Optional { optional: items } => 1 + depth(items),
        Shape::Typed { parts, .. }
        | Shape::Set { parts, .. }
        | Shape::Map { parts, .. }
        | Shape::Tuple { parts, .. }
        | Shape::Template { parts, .. } => 1 + parts.iter().map(depth).max().unwrap_or_default(),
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
                *shape = Shape::Any;
                spec.written.shift_remove(key);
                next.open.insert(key.clone());
                next.trails.remove(key);
            }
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
        let arrivals: Ports = self
            .sources
            .keys()
            .chain(self.clips.keys())
            .filter_map(|key| Some((key.clone(), inputs.actual.get(key)?.clone())))
            .collect();
        let written: Values = inputs
            .typed
            .iter()
            .filter_map(|(key, descriptor)| match descriptor {
                Descriptor::Written(value) => Some((key.clone(), value.clone())),
                _ => None,
            })
            .collect();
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
        if !spec.slots.is_empty() {
            spec.infer_clips(&mut bindings, upstream);
        }
        let trails = feedback
            .as_mut()
            .map(|f| f.trace(self, spec, &mut bindings))
            .unwrap_or_default();
        spec.specialize_inputs(&bindings);
        let mut open = spec.specialize(&bindings);
        spec.variables = bindings
            .into_iter()
            .map(|binding| {
                binding
                    .members
                    .into_iter()
                    .map(|(shape, _)| shape)
                    .collect()
            })
            .collect();
        if self.node.kind == RECEIVER
            && let Some(air) = &self.air
        {
            let mut typed = Ports::new();
            let from = self
                .broadcast
                .as_ref()
                .filter(|_| !unheard)
                .and_then(|end| upstream.get(&end.node)?.outputs.get(&end.port));
            air.fill(&mut typed, from);
            if let Some(sent) = typed.shift_remove(air.address())
                && let Some(output) = spec.outputs.get_mut("value")
            {
                *output = sent;
                spec.written.shift_remove("value");
                open.remove("value");
            } else if unheard {
                open.insert("value".into());
            }
        }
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
            evidence.open = Arc::make_mut(spec).specialize(&empty);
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
            let changed = spec.outputs != before.outputs || next.advances(&feedback.evidence[id]);
            interfaces.insert(id.clone(), Arc::new(spec));
            if !changed {
                continue;
            }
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
            "slots":{}, "variables":[{"name":"T","bound":bound}],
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
            outputs: Ports::from([("out".into(), Shape::Any)]),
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
        let uncertain = Shape::array(
            Union {
                union: vec![Number, Any],
            },
            None,
        );
        let condition: ValueType = serde_json::from_value(json!({
            "type":"conditional","id":0,"extends":Boolean,"yes":Number,
            "no":{"type":"conditional","id":0,"extends":list,"yes":Text,
                "no":{"type":"conditional","id":0,"extends":ink,"yes":Boolean,"no":var}}
        }))
        .unwrap();
        for (inputs, expected) in [
            (vec![Boolean], Number),
            (vec![Number], Number),
            (vec![triple], Text),
            (vec![vector.clone()], Text),
            (vec![ink.clone()], Text),
            (vec![list.clone()], Text),
            (
                vec![uncertain.clone()],
                Union {
                    union: vec![Text, uncertain],
                },
            ),
            (
                vec![list, vector, Boolean, ink],
                Union {
                    union: vec![Text, Number],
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
        let switch = serde_json::from_value(json!({
            "type":"conditional","id":0,"extends":{"type":"literal","literal":true},"yes":var,"no":Text
        })).unwrap();
        let mut flag = Binding::default();
        flag.add(&Boolean, None);
        assert_eq!(
            project(&switch, &[flag]).1["union"],
            json!([{"type":"literal","literal":true}, Text])
        );
        let result = serde_json::from_value(json!({"type":"struct","fields":{"value":{
            "type":"union","union":[var,Text],"nullable":true
        }}}))
        .unwrap();
        let mut binding = Binding::default();
        binding.add(&Number, None);
        assert_eq!(
            project(&result, &[binding]).1["fields"]["value"]["union"],
            json!([Number, Text, Shape::NULL])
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
    fn current_settings_socket_counts_and_type_defaults_determine_the_result() {
        let vector = Shape::vector(Some(3), None);
        let mode = json!({"type":"variable","id":0});
        let ring = json!({"type":"literal", "literal":"Ring"});
        let signature = serde_json::from_value(json!({
            "slots":{}, "variables":[{"name":"Mode","bound":{"type":"choice","union":[ring,{"type":"literal","literal":"Ball"}]}},
                {"name":"V"},{"name":"P","fallback":vector},{"name":"A","bound":{"type":"union","union":[Shape::Number,Shape::Sound]}}],
            "fields":{"mode":{"kind":mode},"a":{"kind":{"type":"variable","id":3}}},
            "inputs":{"in":{"kind":Shape::Number,"several":{"min":2,"id":1}},
                "a":{"kind":{"type":"variable","id":3},"field":"a"}},
            "outputs":{"out":{"kind":{"type":"conditional","id":0,"extends":ring,
                "yes":{"type":"variable","id":1},"no":{"type":"variable","id":2}}}},
            "args":{},"execute":"sync"
        })).unwrap();
        let mut face = spec(&Step::new(&Node::new("n", "test")), signature);
        face.groups.insert(
            "in".into(),
            serde_json::from_value(json!({
                "shape":Shape::Number, "members":["in0","in1"]
            }))
            .unwrap(),
        );
        face.locals.insert("a".into(), json!(0));
        for (mode, size) in [("Ring", 2), ("Ball", 3)] {
            face.config.insert("mode".into(), json!(mode));
            let bindings = face.bindings(&Ports::new(), &Values::new(), &BTreeSet::new());
            assert_eq!(bindings[3].written(), Some(json!(Shape::Number)));
            face.specialize(&bindings);
            assert_eq!(face.outputs["out"], Shape::vector(Some(size), None));
        }
    }

    #[test]
    fn cables_keep_lists_whole_and_require_every_member_to_fit() {
        use Shape::{Any, Number, String as Text, Union};
        let var = json!({"type":"variable","id":0});
        let list = Shape::array(Number, None);
        let gap = Union {
            union: vec![Number, Shape::Undefined],
        };
        let mixed = Union {
            union: vec![Number, Text],
        };
        let color = Shape::vector(Some(4), Some("color".into()));
        let pair = Shape::vector(Some(2), None);
        for (input, bound, given, expected) in [
            (var.clone(), None, list.clone(), Some(list.clone())),
            (var.clone(), Some(Number), list.clone(), None),
            (var.clone(), Some(Number), mixed.clone(), None),
            (var.clone(), Some(Number), Any, Some(Any)),
            (
                var.clone(),
                Some(color.clone()),
                Shape::vector(Some(3), None),
                Some(color),
            ),
            (json!({"type":"array","items":var}), None, Number, None),
            (
                json!({"type":"union","union":[{"type":"array","items":var},{"type":"array","items":{"type":"array","items":var}}]}),
                None,
                Shape::array(pair.clone(), None),
                Some(pair),
            ),
            (
                json!({"type":"union","union":[{"type":"array","items":var},Shape::vector(Some(2), None)]}),
                None,
                Shape::vector(Some(2), None),
                Some(Number),
            ),
            (
                json!({"type":"array","items":var}),
                None,
                list.clone(),
                Some(Number),
            ),
            (
                json!({"type":"array","items":var}),
                Some(Number),
                Shape::array(gap, None),
                None,
            ),
            (
                json!({"type":"struct","fields":{"x":var}}),
                Some(Number),
                serde_json::from_value(json!({"type":"struct","fields":{"x":mixed}})).unwrap(),
                None,
            ),
            (var.clone(), Some(Shape::Texture), Text, None),
        ] {
            let mut step = Step::new(&Node::new("n", "test"));
            step.sources.insert(
                "a".into(),
                Endpoint {
                    node: "from".into(),
                    port: "out".into(),
                },
            );
            let source = Interface {
                outputs: Ports::from([("out".into(), given.clone())]),
                ..Interface::default()
            };
            let upstream = Interfaces::from([("from".into(), Arc::new(source))]);
            let mut spec = spec(&step, signature(input, var.clone(), bound));
            let mut menu = spec.clone();
            menu.suggest();
            assert_eq!(
                menu.inputs["a"].takes(&given),
                expected.is_some(),
                "{given:?}"
            );
            let inputs = step.checked(&spec, &upstream).unwrap();
            assert_eq!(step.misfits.is_empty(), expected.is_some(), "{given:?}");
            if let Some(expected) = expected {
                assert_eq!(
                    menu.fed("a", &given),
                    std::slice::from_ref(&expected),
                    "{given:?}"
                );
                step.infer(&mut spec, &inputs, &upstream);
                assert_eq!(spec.outputs["out"], expected, "{given:?}");
            }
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
            assert_eq!(menu.outputs["out"], expected);
        }
    }

    #[test]
    fn the_channel_carries_a_value_and_falls_back_to_its_declared_type() {
        let mut graph = Graph::default();
        let mut node = Node::new("listener", RECEIVER);
        node.config
            .insert("receives".into(), json!("channel:level"));
        let mut step = Step::new(&node);
        let mut source = Interface::default();
        let list = Shape::array(Shape::String, None);
        source.outputs.insert("output".into(), list.clone());
        let upstream = Interfaces::from([("feed".into(), Arc::new(source))]);
        step.broadcast = Some(Endpoint {
            node: "feed".into(),
            port: "output".into(),
        });
        let signature = serde_json::from_value(json!({
            "slots":{}, "variables":[], "inputs":{}, "outputs":{"value":{"kind":{"type":"any"}}},
            "args":{},"fields":{},"execute":"sync"
        }))
        .unwrap();
        let mut spec = Interface {
            signature,
            outputs: Ports::from([("value".into(), Shape::Any)]),
            ..Interface::default()
        };
        for (carries, expected) in [
            (None, list.clone()),
            (Some(Freight::Number), Shape::Number),
            (Some(Freight::Text), Shape::String),
        ] {
            graph.channels.clear();
            graph.channels.push(Channel {
                carries,
                ..Channel::called("level")
            });
            step.air = graph.air(&node);
            let inputs = step.checked(&spec, &upstream).unwrap();
            step.infer(&mut spec, &inputs, &upstream);
            assert_eq!(spec.outputs["value"], expected);
        }
    }

    #[test]
    fn alternating_feedback_leaves_only_the_unsettled_output_unknown() {
        let t = json!({"type":"variable","id":0});
        let u = json!({"type":"variable","id":1});
        let signature = serde_json::from_value(json!({
            "slots":{}, "variables":[{"name":"T"},{"name":"U"}],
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
        face.locals.insert("a".into(), json!(1));
        face.outputs.insert("stable".into(), Shape::Any);
        let mut pool = Interfaces::from([("n".into(), Arc::new(face))]);
        Group {
            steps: vec![step],
            feedback: true,
        }
        .infer(&mut pool)
        .unwrap();
        assert_eq!(pool["n"].outputs["out"], Shape::Any);
        assert_eq!(pool["n"].outputs["stable"], Shape::Number);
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
            let mut face = spec(&step, signature);
            if seed {
                face.locals.insert("b".into(), json!(1));
            }
            let mut pool = Interfaces::from([("n".into(), Arc::new(face))]);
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
            let given = &pool["n"].outputs["out"];
            let written = &pool["n"].written["out"];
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
