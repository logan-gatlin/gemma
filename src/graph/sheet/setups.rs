use super::{Change, Form, Items, Sheet};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    pub id: String,
    pub name: String,
}

impl Items {
    fn choose(&mut self, old: &str, new: &str, removing: bool) -> Result<(), String> {
        for item in self.0.values_mut() {
            if let Some(variants) = &mut item.variants {
                let variants = Arc::make_mut(variants);
                if !removing {
                    variants.choices.insert(old.into(), variants.active.clone());
                }
                if let Some(name) = variants.choices.remove(new) {
                    item.pick(name, true)?;
                }
                let variants = Arc::make_mut(item.variants.as_mut().unwrap());
                for body in variants.others.values_mut() {
                    body.nodes.choose(old, new, removing)?;
                }
            }
            if let Some(nodes) = &mut item.nodes {
                nodes.choose(old, new, removing)?;
            }
        }
        Ok(())
    }
}

impl Sheet {
    pub fn setup(&self, change: Change, fresh: impl FnOnce() -> String) -> Result<Self, String> {
        let mut page = self.page();
        let setups = &mut page.setups;
        if setups.is_empty() {
            setups.push(Setup {
                id: String::new(),
                name: "Original".into(),
            });
        }
        let old = setups[0].id.clone();
        let removing = matches!(change, Change::Remove);
        if let Change::New(name) | Change::Rename(name) = &change
            && (name.trim().is_empty()
                || setups
                    .iter()
                    .any(|s| s.name == *name && (s.id != old || matches!(change, Change::New(_)))))
        {
            return Err("Give each setup a different name.".into());
        }
        match change {
            Change::New(name) => setups.insert(0, Setup { id: fresh(), name }),
            Change::Rename(name) => setups[0].name = name,
            Change::Pick(name) => {
                let index = setups
                    .iter()
                    .position(|s| s.name == name)
                    .ok_or_else(|| format!("There is no setup named “{name}”."))?;
                setups.swap(0, index);
            }
            Change::Remove => {
                if setups.len() == 1 {
                    return Err("There is only one setup.".into());
                }
                setups.remove(0);
            }
        }
        if old != setups[0].id {
            page.nodes.choose(&old, &setups[0].id, removing)?;
        }
        page.open(Form::Project).map_err(|error| error.why)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setup_restores_variants_even_inside_an_inactive_group() {
        let sheet = Sheet::read(
            r#"{"nodes":{"outer":{"nodes":{"inner":{"nodes":{}}}}}}"#,
            Form::Project,
        )
        .unwrap();
        let vary = |sheet: &Sheet, id: &str, change| {
            let mut fresh = |_: &str| "copy".into();
            sheet
                .vary(
                    id,
                    change,
                    &Default::default(),
                    &mut fresh,
                    || unreachable!(),
                )
                .unwrap()
        };
        let home = sheet
            .setup(Change::New("Studio".into()), || "studio".into())
            .unwrap();
        let venue = vary(&home, "inner", Change::New("Camera".into()));
        let venue = vary(&venue, "outer", Change::New("Off".into()));
        let original = venue
            .setup(Change::Pick("Original".into()), || unreachable!())
            .unwrap();
        let active = |sheet: &Sheet| {
            sheet
                .graph
                .group("inner")
                .unwrap()
                .variants
                .as_ref()
                .unwrap()
                .active
                .clone()
        };
        assert_eq!(active(&original), "Original");
        let back = Sheet::read(&original.text(), Form::Project)
            .unwrap()
            .setup(Change::Pick("Studio".into()), || unreachable!())
            .unwrap();
        assert!(back.graph.group("inner").is_none());
        assert_eq!(
            active(&vary(&back, "outer", Change::Pick("Original".into()))),
            "Camera"
        );
    }
}
