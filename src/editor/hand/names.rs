use super::super::Editor;
use gemma::{Interface, words};
use std::collections::BTreeMap;

pub fn alike(a: &str, b: &str) -> bool {
    let plain = |text: &str| -> String {
        let kept = text
            .chars()
            .filter(|c| !c.is_whitespace() && !"_-'’".contains(*c));
        kept.flat_map(char::to_lowercase).collect()
    };
    plain(a) == plain(b)
}

pub const ENDS: [&str; 2] = ["Inputs", "Outputs"];

#[derive(Clone, Debug, Default)]
pub struct Names(BTreeMap<String, (String, String)>);

impl Names {
    pub fn renew(&mut self, cards: Vec<(String, String)>) {
        self.0
            .retain(|id, (base, _)| cards.iter().any(|(card, now)| card == id && now == base));
        for (id, base) in cards {
            if !self.0.contains_key(&id) {
                let name = self.free(&base, &[]);
                self.0.insert(id, (base, name));
            }
        }
    }

    pub fn free(&self, base: &str, taken: &[&str]) -> String {
        let names = (1..).map(|count| match count {
            1 => base.to_owned(),
            count => format!("{base} {count}"),
        });
        let used = |name: &str| {
            let mut own = self.0.values().map(|(_, own)| own.as_str());
            own.any(|own| alike(own, name)) || taken.iter().any(|own| alike(own, name))
        };
        let mut free = names.filter(|name| !used(name));
        free.next().expect("numbers never end")
    }

    pub fn give(&mut self, id: &str, name: &str, base: &str) {
        self.0.remove(id);
        let name = match self.find(name) {
            Some(_) => self.free(base, &[]),
            None => name.into(),
        };
        self.0.insert(id.into(), (base.into(), name));
    }

    pub fn of(&self, id: &str) -> Option<&str> {
        self.0.get(id).map(|(_, name)| name.as_str())
    }

    pub fn find(&self, name: &str) -> Option<&str> {
        let exact = self.0.iter().find(|(_, (_, own))| own == name);
        let near = || self.0.iter().find(|(_, (_, own))| alike(own, name));
        exact.or_else(near).map(|(id, _)| id.as_str())
    }

    pub fn all(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|(id, (_, name))| (id.as_str(), name.as_str()))
    }
}

fn one_line(name: &str) -> String {
    let words: Vec<_> = name.split_whitespace().collect();
    words.join(" ").replace(char::is_control, "")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Setting,
    Input,
    Output,
}

pub fn spelled(key: &str) -> String {
    let mut text = String::new();
    for letter in key.chars() {
        if letter == '_' {
            text.push(' ');
        } else if letter.is_uppercase() && !text.is_empty() {
            text.push(' ');
            text.extend(letter.to_lowercase());
        } else {
            text.push(letter);
        }
    }
    words::capital(&text)
}

fn beside_name(spec: &Interface, key: &str) -> Option<String> {
    let owner = spec.owner(true, key)?;
    let (prefix, group) = spec
        .groups
        .iter()
        .find(|(_, g)| g.beside.iter().any(|peer| peer == owner))?;
    let suffix = key.strip_prefix(owner)?;
    let row = group
        .members
        .iter()
        .position(|member| member.strip_prefix(prefix.as_str()) == Some(suffix))
        .or_else(|| suffix.parse::<usize>().ok())?;
    let label = spec.label(true, owner);
    let own = spec.label(true, key);
    if own != key && !alike(own, label) {
        return Some(words::capital(own));
    }
    Some(format!("{} {}", words::capital(label), row + 1))
}

pub fn shown(spec: &Interface, side: Side, key: &str) -> String {
    if side != Side::Output
        && let Some(name) = beside_name(spec, key)
    {
        return name;
    }
    let label = caption(spec, side, key);
    if parts(spec, side).into_iter().any(|other| {
        other != key && (alike(&caption(spec, side, other), &label) || alike(other, &label))
    }) {
        return spelled(key);
    }
    label
}

fn caption(spec: &Interface, side: Side, key: &str) -> String {
    match side {
        Side::Setting if spec.inputs.contains_key(key) => words::capital(&spec.name(true, key)),
        Side::Setting => spelled(key),
        side => words::capital(&spec.name(side == Side::Input, key)),
    }
}

pub fn parts(spec: &Interface, side: Side) -> Vec<&str> {
    let editable = |key: &str| spec.holds(key) || spec.signature.fields.contains_key(key);
    let own = |key: &&String| !spec.inputs.contains_key(*key) || editable(key);
    let used = |input: bool| move |port: &&String| !spec.covers(input, port);
    let keys: Vec<&String> = match side {
        Side::Setting => spec
            .config
            .keys()
            .filter(own)
            .chain(
                spec.inputs
                    .keys()
                    .filter(|key| !spec.config.contains_key(*key) && editable(key)),
            )
            .collect(),
        Side::Input => spec
            .inputs
            .keys()
            .filter(used(true))
            .chain(spec.groups.keys())
            .collect(),
        Side::Output => spec
            .outputs
            .keys()
            .filter(used(false))
            .chain(spec.output_groups.keys())
            .collect(),
    };
    keys.into_iter().map(String::as_str).collect()
}

pub fn part<'a>(spec: &'a Interface, side: Side, name: &str) -> Option<&'a str> {
    let parts = parts(spec, side);
    if let Some(key) = parts.iter().find(|key| **key == name) {
        return Some(key);
    }
    parts
        .iter()
        .copied()
        .find(|key| alike(&shown(spec, side, key), name))
        .or_else(|| parts.into_iter().find(|key| alike(key, name)))
}

impl Editor {
    pub(super) fn bases(&self) -> Vec<(String, String)> {
        let graph = &self.worker.snapshot.graph;
        let nodes = graph.nodes.iter().map(|node| &node.id);
        let all = nodes.chain(graph.groups.iter().map(|group| &group.id));
        let named = all.filter_map(|id| Some((id.clone(), one_line(&self.worker.thing(id)?))));
        let open = self.open_group().and_then(|id| graph.group(id));
        let ends = open.map(|group| {
            let ids = [group.inlet(), group.outlet()].into_iter();
            ids.zip(ENDS.map(str::to_owned))
        });
        named.chain(ends.into_iter().flatten()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_beside_rows_use_the_row_number() {
        let mut spec = Interface::default();
        spec.groups.insert(
            "layer".into(),
            gemma::PortGroup {
                shape: gemma::Shape::Texture,
                members: vec!["layer0".into(), "layer1".into()],
                beside: vec!["opacity".into()],
                min: 0,
                row: 0,
                role: Default::default(),
            },
        );
        for key in ["opacity0", "opacity1"] {
            spec.config.insert(key.into(), 1.into());
        }
        spec.labels
            .inputs
            .insert("opacity0".into(), "Opacity".into());
        assert_eq!(part(&spec, Side::Setting, "Opacity 1"), Some("opacity0"));
        assert_eq!(part(&spec, Side::Setting, "Opacity 2"), Some("opacity1"));
        spec.groups["layer"].members.clear();
        assert_eq!(shown(&spec, Side::Setting, "opacity0"), "Opacity 1");
    }

    #[test]
    fn a_card_keeps_its_name_until_it_goes() {
        let cards = |list: &[(&str, &str)]| {
            let own = |(id, base): &(&str, &str)| ((*id).into(), (*base).into());
            list.iter().map(own).collect::<Vec<_>>()
        };
        let mut names = Names::default();
        names.renew(cards(&[("a", "Button"), ("b", "Button"), ("c", "Wave")]));
        assert_eq!(names.of("b"), Some("Button 2"));
        assert_eq!(names.find("button2"), Some("b"));
        names.renew(cards(&[("b", "Button"), ("c", "Wave"), ("d", "Button")]));
        assert_eq!(
            (names.of("b"), names.of("d")),
            (Some("Button 2"), Some("Button"))
        );
        assert_eq!(names.free("Button", &["Button 3"]), "Button 4");
        assert_eq!(names.find("a"), None);
        assert_eq!(spelled("strokeWidth"), "Stroke width");
    }
}
