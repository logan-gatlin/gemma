use super::{Binding, Group, Step, ids, infer, output};
use crate::{
    Graph, GraphError, Interface, Interfaces, Ports, Routes, Slot, SlotView,
    graph::slots::{Row, pair},
    signatures::Side,
};
use std::{collections::BTreeMap, sync::Arc};

fn named(side: &Side, variables: &[Binding]) -> Ports {
    match side {
        Side::Ports { ports } => ports
            .iter()
            .map(|(key, port)| (key.clone(), output(port, variables).0))
            .collect(),
        Side::Row { .. } => Ports::new(),
    }
}

impl Interface {
    pub(super) fn declare_slots(&mut self, step: &Step) {
        if self.signature.slots.is_empty() && step.node.slots.is_empty() {
            return;
        }
        let bounds = self.signature.bounds();
        for (field, decl) in &self.signature.slots {
            self.slots.insert(
                field.clone(),
                SlotView {
                    rack: decl.rack,
                    offers: named(&decl.inputs, &bounds),
                    wants: named(&decl.outputs, &bounds),
                    ..SlotView::default()
                },
            );
        }
        for (field, slot) in &step.node.slots {
            let items = slot
                .items()
                .iter()
                .map(|item| crate::Binding {
                    node: item.node.clone(),
                    inputs: self.slot_clips(field, item, true),
                    outputs: self.slot_clips(field, item, false),
                })
                .collect();
            self.slots
                .entry(field.clone())
                .or_insert_with(|| SlotView {
                    rack: matches!(slot, Slot::Rack(_)),
                    ..SlotView::default()
                })
                .items = items;
        }
    }

    pub(super) fn infer_clips(&mut self, variables: &mut [Binding], upstream: &Interfaces) {
        let bounds = self.signature.bounds();
        let mut reverse = vec![Binding::default(); variables.len()];
        for (field, slot) in &self.signature.slots {
            for item in &self.slots[field].items {
                let Some(child) = upstream.get(&item.node) else {
                    continue;
                };
                for (side, clips, ports, written, target) in [
                    (
                        &slot.inputs,
                        &item.inputs,
                        &child.inputs,
                        None,
                        &mut reverse[..],
                    ),
                    (
                        &slot.outputs,
                        &item.outputs,
                        &child.outputs,
                        Some(&child.written),
                        &mut variables[..],
                    ),
                ] {
                    let Side::Ports { ports: decls } = side else {
                        continue;
                    };
                    for (key, name) in clips {
                        let Some(decl) = decls.get(key) else { continue };
                        let Some(kind) = ports.get(name).filter(|k| !k.is_open()) else {
                            continue;
                        };
                        let written = written.and_then(|values| values.get(name));
                        infer(&decl.kind, kind, written, &bounds, target);
                    }
                }
            }
        }
        let mut constrained = bounds.clone();
        for (id, binding) in variables.iter_mut().enumerate() {
            if binding.members.is_empty() {
                if !reverse[id].members.is_empty() {
                    *binding = reverse[id].clone();
                    constrained[id] = binding.clone();
                } else {
                    *binding = bounds[id].clone();
                }
            }
        }
        for (key, port) in &self.signature.inputs {
            if ids(&port.kind)
                .iter()
                .any(|&id| !reverse[id].members.is_empty())
                && self.inputs.contains_key(key)
            {
                self.inputs[key] = output(port, &constrained).0;
            }
        }
        for (field, slot) in &self.signature.slots {
            let view = &mut self.slots[field];
            if matches!(slot.inputs, Side::Ports { .. }) {
                view.offers = named(&slot.inputs, variables);
            }
            if matches!(slot.outputs, Side::Ports { .. }) {
                view.wants = named(&slot.outputs, variables);
            }
        }
    }

    fn expand_rows(&mut self, step: &Step, upstream: &Interfaces) {
        let mut rows = BTreeMap::new();
        let signature = self.signature.clone();
        for (field, decl) in &signature.slots {
            let Some(first) = self.slots[field].items.first() else {
                continue;
            };
            let Some(child) = upstream.get(&first.node) else {
                continue;
            };
            for (side, input, map) in [
                (&decl.inputs, true, &first.inputs),
                (&decl.outputs, false, &first.outputs),
            ] {
                let Side::Row { row } = side else { continue };
                if rows.contains_key(row) {
                    continue;
                }
                let saved = step.node.racks.get(field).and_then(|rack| {
                    if input {
                        rack.inputs.as_ref()
                    } else {
                        rack.outputs.as_ref()
                    }
                });
                let mut shape = saved
                    .cloned()
                    .unwrap_or_else(|| Row::from_child(child, input, map));
                if signature.input_row == Some(*row) {
                    self.inputs.retain(|key, _| {
                        self.stray.contains(key) && !shape.ports.contains_key(key)
                    });
                    self.inputs.extend(shape.ports.clone());
                    self.roles = shape.roles;
                    self.groups.clone_from(&shape.groups);
                    for key in shape.ports.keys() {
                        self.unused.remove(key);
                        self.stray.remove(key);
                        self.vacant.remove(key);
                        if saved.is_some()
                            && let Some(value) = step.node.config.get(key)
                        {
                            shape.locals.insert(key.clone(), value.clone());
                        }
                    }
                    self.config.extend(shape.locals.clone());
                    self.locals = shape.locals;
                    self.labels.inputs.extend(shape.labels.clone());
                    self.words.inputs.extend(shape.words.clone());
                }
                if signature.output_row == Some(*row) {
                    self.outputs = shape.ports.clone();
                    self.output_groups = shape.groups;
                    self.labels.outputs.extend(shape.labels);
                    self.words.outputs.extend(shape.words);
                    self.written.extend(shape.written);
                }
                rows.insert(*row, shape.ports);
            }
        }
        for (field, slot) in &signature.slots {
            let view = &mut self.slots[field];
            if let Side::Row { row } = slot.inputs {
                view.offers = rows.get(&row).cloned().unwrap_or_default();
            }
            if let Side::Row { row } = slot.outputs {
                view.wants = rows.get(&row).cloned().unwrap_or_default();
            }
        }
    }

    fn verify_clips(&mut self, graph: &Graph, step: &Step, upstream: &Interfaces) {
        for (field, view) in &mut self.slots {
            view.errors.clear();
            for item in &view.items {
                let check = || {
                    let slot = self
                        .signature
                        .slots
                        .get(field)
                        .ok_or_else(|| format!("The slot “{field}” is no longer declared."))?;
                    if slot.rack != matches!(step.node.slots[field], Slot::Rack(_)) {
                        return Err(format!("The slot “{field}” changed its number of cards."));
                    }
                    let child = upstream
                        .get(&item.node)
                        .ok_or_else(|| format!("Missing card {}.", item.node))?;
                    for (input, side, clips, map) in [
                        (true, &slot.inputs, &view.offers, &item.inputs),
                        (false, &slot.outputs, &view.wants, &item.outputs),
                    ] {
                        let ports = graph.available(&item.node, child, input);
                        pair(input, clips, Some(side), &ports, map, false)?;
                    }
                    Ok(())
                };
                if let Err(error) = check() {
                    view.errors.insert(item.node.clone(), error);
                }
            }
        }
    }
}

impl Group {
    pub(crate) fn infer_slots(
        &mut self,
        graph: &Graph,
        routes: &Routes,
        interfaces: &mut Interfaces,
    ) -> Result<(), GraphError> {
        let ids: BTreeMap<_, _> = self
            .steps
            .iter()
            .enumerate()
            .map(|(i, step)| (step.node.id.clone(), i))
            .collect();
        let base: Vec<_> = self
            .steps
            .iter()
            .map(|step| interfaces[&step.node.id].clone())
            .collect();
        for _ in 0..(4 * self.steps.len() + 8) {
            let before = if graph.groups.is_empty() {
                interfaces.clone()
            } else {
                graph.interfaces(routes, interfaces)
            };
            let mut arrivals = vec![Ports::new(); self.steps.len()];
            for step in &self.steps {
                let host = &before[&step.node.id];
                for (field, view) in &host.slots {
                    let whole = host.signature.slots.get(field).is_some_and(|decl| {
                        matches!(decl.inputs, Side::Row { row } if Some(row) == host.signature.input_row)
                    });
                    for item in &view.items {
                        for (clip, name) in &item.inputs {
                            let Some(offer) = view.offers.get(clip) else {
                                continue;
                            };
                            let actual = step
                                .sources
                                .get(clip)
                                .filter(|_| whole)
                                .and_then(|end| before.get(&end.node)?.outputs.get(&end.port))
                                .unwrap_or(offer);
                            if let Some(group) = graph.group(&item.node) {
                                for end in graph.fed(group, name) {
                                    arrivals[ids[&end.node]]
                                        .insert(end.port.clone(), actual.clone());
                                }
                            } else if let Some(&index) = ids.get(&item.node) {
                                arrivals[index].insert(name.clone(), actual.clone());
                            }
                        }
                    }
                }
            }
            let mut changed = false;
            for (i, step) in self.steps.iter_mut().enumerate() {
                step.clips = std::mem::take(&mut arrivals[i]);
                let mut spec = (*base[i]).clone();
                spec.expand_rows(step, &before);
                step.clips.retain(|key, _| spec.inputs.contains_key(key));
                let inputs = step.clone().checked(&spec, &before)?;
                step.infer(&mut spec, &inputs, &before);
                spec.verify_clips(graph, step, &before);
                if spec != *interfaces[&step.node.id] {
                    changed = true;
                    interfaces.insert(step.node.id.clone(), Arc::new(spec));
                }
            }
            if !changed {
                return Ok(());
            }
        }
        Err(GraphError::FeedbackType(ids.into_keys().collect()))
    }
}
