use super::*;
use crate::editor::catalog::{Library, NodeKind};
use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
    sync::{Arc, Weak},
};

#[derive(Clone)]
struct Face {
    size: gpui::Size<Pixels>,
    kind: Arc<NodeKind>,
}

impl PartialEq for Face {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size && Arc::ptr_eq(&self.kind, &other.kind)
    }
}

#[derive(Clone, Default)]
pub(in crate::editor) struct Faces(HashMap<String, Face>);

struct Revision {
    kind: Weak<NodeKind>,
    size: gpui::Size<Pixels>,
}

impl Hash for Revision {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.kind.as_ptr().hash(state);
        self.size.hash(state);
    }
}

#[derive(Hash)]
pub(in crate::editor) struct Revisions(BTreeMap<String, Option<Revision>>);

impl Revisions {
    pub(super) fn current(&self, faces: &Faces) -> bool {
        self.0.iter().all(|(name, old)| {
            let old = old.as_ref().map(|r| (r.kind.as_ptr(), r.size));
            let now = faces.0.get(name).map(|f| (Arc::as_ptr(&f.kind), f.size));
            old == now
        })
    }
}

impl Faces {
    pub fn revisions(&self, graph: &gemma::Graph) -> Revisions {
        let mut used = BTreeMap::new();
        for node in &graph.nodes {
            used.entry(node.kind.clone()).or_insert_with(|| {
                self.0.get(&node.kind).map(|face| Revision {
                    kind: Arc::downgrade(&face.kind),
                    size: face.size,
                })
            });
        }
        Revisions(used)
    }

    pub fn known(&self) -> bool {
        !self.0.is_empty()
    }

    pub fn shipped(&self, graph: &gemma::Graph) -> Option<Library> {
        let kinds = graph.nodes.iter().map(|node| &node.kind);
        let kinds = kinds.filter(|kind| kind.contains('#'));
        let known = kinds.filter_map(|kind| Some((kind.clone(), self.0.get(kind)?.kind.clone())));
        self.known().then(|| known.collect())
    }

    pub fn extent(
        &self,
        graph: &gemma::Graph,
        (id, kind): (&str, Option<&str>),
    ) -> gpui::Size<Pixels> {
        if let Some(face) = kind.and_then(|kind| self.0.get(kind)) {
            return face.size;
        }
        if let Some(group) = graph.group(id) {
            let ports = group.inputs.len().max(group.outputs.len());
            let rows = layout::PORT_STEP * ports.saturating_sub(1) as f32;
            return size(px(layout::ENVELOPE), px(layout::FIRST_TAG + rows + 98.));
        }
        size(px(FALLBACK_WIDTH), px(140.))
    }

    pub fn learn(self: &mut Arc<Self>, more: &Self) -> bool {
        let new = |(kind, face): &(&String, &Face)| self.0.get(*kind) != Some(*face);
        let new: Vec<_> = more.0.iter().filter(new).collect();
        let learns = !new.is_empty();
        if learns {
            let new = new
                .into_iter()
                .map(|(kind, face)| (kind.clone(), face.clone()));
            Arc::make_mut(self).0.extend(new);
        }
        learns
    }
}

impl Editor {
    pub(in crate::editor) fn meet_faces(&mut self) {
        let kinds = self.worker.library.iter();
        let faces = kinds.filter_map(|(key, kind)| {
            let face = Face {
                size: self.library_layouts.get(key)?.bounds.size,
                kind: kind.clone(),
            };
            Some((kind.stem.clone(), face))
        });
        self.faces = Arc::new(Faces(faces.collect()));
        self.shows_faces = true;
    }
}
