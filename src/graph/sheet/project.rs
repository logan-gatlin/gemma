use super::{Item, Items, Variants};
use crate::{FileSlot, Graph, Interface, Settings};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Resources {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<FileSlot>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub channels: BTreeMap<String, (bool, String)>,
}

impl Resources {
    pub fn of(spec: &Interface) -> Option<Self> {
        let channels = spec
            .addressed()
            .map(|(key, send, name)| (key.to_owned(), (send, name.into_owned())))
            .collect::<BTreeMap<_, _>>();
        (!spec.files.is_empty() || !channels.is_empty()).then(|| Self {
            files: spec.files.clone(),
            channels,
        })
    }
}

pub struct Entry<'a> {
    pub id: &'a str,
    pub kind: Option<&'a str>,
    pub identity: Option<&'a str>,
    pub resources: Option<&'a Resources>,
    pub parked: Option<&'a Item>,
}

pub struct ProjectNode<'a> {
    pub id: &'a str,
    pub kind: &'a mut String,
    pub args: &'a mut Settings,
    pub config: &'a mut Settings,
    pub resources: Option<&'a mut Resources>,
}

impl Items {
    fn entries(&self) -> impl Iterator<Item = Entry<'_>> {
        self.0.iter().flat_map(|(id, item)| {
            let entry = Entry {
                id,
                kind: item.kind.as_deref(),
                identity: item
                    .identity
                    .as_deref()
                    .filter(|_| item.independent == Some(true)),
                resources: item.resources.as_ref(),
                parked: Some(item),
            };
            let inner = item.nodes.iter().flat_map(Items::entries);
            let others = item.variants.iter().flat_map(|v| v.entries());
            std::iter::once(entry)
                .chain(Box::new(inner.chain(others)) as Box<dyn Iterator<Item = Entry<'_>>>)
        })
    }

    fn edit<E>(
        &mut self,
        visit: &mut impl FnMut(ProjectNode<'_>) -> Result<(), E>,
    ) -> Result<(), E> {
        for (id, item) in &mut self.0 {
            if let Some(inside) = &mut item.nodes {
                inside.edit(visit)?;
                if let Some(v) = &mut item.variants {
                    Arc::make_mut(v).edit(visit)?;
                }
            } else if let Item {
                kind: Some(kind),
                args,
                values,
                resources,
                ..
            } = item
            {
                visit(ProjectNode {
                    id,
                    kind,
                    args: args.get_or_insert_default(),
                    config: values.get_or_insert_default(),
                    resources: resources.as_mut(),
                })?;
                for map in [args, values] {
                    if map.as_ref().is_some_and(|s| s.is_empty()) {
                        *map = None;
                    }
                }
            }
        }
        Ok(())
    }
}

impl Variants {
    fn entries(&self) -> impl Iterator<Item = Entry<'_>> {
        self.others.values().flat_map(|body| body.nodes.entries())
    }

    fn edit<E>(
        &mut self,
        visit: &mut impl FnMut(ProjectNode<'_>) -> Result<(), E>,
    ) -> Result<(), E> {
        for body in self.others.values_mut() {
            body.nodes.edit(visit)?;
        }
        Ok(())
    }
}

impl Graph {
    pub fn set_origins(&mut self, origins: &mut BTreeMap<String, Arc<crate::GroupOrigin>>) {
        fn parked(
            variants: &mut Option<Arc<Variants>>,
            origins: &mut BTreeMap<String, Arc<crate::GroupOrigin>>,
        ) {
            if let Some(variants) = variants
                && !origins.is_empty()
            {
                for body in Arc::make_mut(variants).others.values_mut() {
                    inside(&mut body.nodes, origins);
                }
            }
        }
        fn inside(nodes: &mut Items, origins: &mut BTreeMap<String, Arc<crate::GroupOrigin>>) {
            for (id, item) in &mut nodes.0 {
                if let Some(origin) = origins.remove(id) {
                    item.origin = Some(origin);
                }
                if let Some(nodes) = &mut item.nodes {
                    inside(nodes, origins);
                }
                parked(&mut item.variants, origins);
            }
        }
        for group in &mut self.groups {
            if let Some(origin) = origins.remove(&group.id) {
                group.origin = Some(origin);
            }
        }
        for group in &mut self.groups {
            parked(&mut group.variants, origins);
        }
    }

    pub fn project(&self) -> impl Iterator<Item = Entry<'_>> {
        let live = self.nodes.iter().map(|n| Entry {
            id: &n.id,
            kind: Some(&n.kind),
            identity: None,
            resources: None,
            parked: None,
        });
        live.chain(self.groups.iter().flat_map(|g| {
            let group = Entry {
                id: &g.id,
                kind: None,
                identity: g.identity.as_deref().filter(|_| g.independent),
                resources: None,
                parked: None,
            };
            std::iter::once(group).chain(g.variants.iter().flat_map(|v| v.entries()))
        }))
    }

    pub fn wired(&self, kind: &str, port: &str) -> bool {
        self.project().any(|entry| {
            entry.kind == Some(kind)
                && match entry.parked {
                    Some(item) => item.inputs.get(port).is_some_and(Option::is_some),
                    None => self
                        .connections
                        .iter()
                        .any(|wire| wire.to.node == entry.id && wire.to.port == port),
                }
        })
    }

    pub fn edit_project<E>(
        &mut self,
        mut visit: impl FnMut(ProjectNode<'_>) -> Result<(), E>,
    ) -> Result<(), E> {
        for n in &mut self.nodes {
            let member = Arc::make_mut(&mut n.member);
            visit(ProjectNode {
                id: &member.id,
                kind: &mut member.kind,
                args: &mut n.args,
                config: &mut n.config,
                resources: None,
            })?;
        }
        for group in &mut self.groups {
            if let Some(v) = &mut group.variants {
                Arc::make_mut(v).edit(&mut visit)?;
            }
        }
        Ok(())
    }

    pub fn update_project(&mut self, mut visit: impl FnMut(ProjectNode<'_>)) {
        let Ok(()) = self.edit_project(|n| {
            visit(n);
            Ok::<_, std::convert::Infallible>(())
        });
    }
}
