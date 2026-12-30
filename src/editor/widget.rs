use super::{
    layout::{FIELD, PREVIEW_ROWS},
    surface::{Primitive, Root},
};
use serde::Deserialize;
use std::borrow::Cow;

pub(super) fn single_line(text: &str) -> Cow<'_, str> {
    let breaks = ['\r', '\n', '\t'];
    if text.contains(breaks) {
        text.replace(breaks, " ").into()
    } else {
        text.into()
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Text,
    JavaScript,
    TypeScript,
    Json,
    Wgsl,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Page {
    pub width: Option<f32>,
    pub size: Option<f32>,
    pub monospace: bool,
    pub wrap: bool,
    pub footer: bool,
    pub sheet: bool,
    pub hint: String,
    pub rows: usize,
    pub shows: Vec<Piece>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    pub text: String,
    #[serde(default)]
    pub blank: Option<Blank>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Blank {
    Open,
    Filled,
}

impl Default for Page {
    fn default() -> Self {
        Self {
            width: None,
            size: None,
            monospace: false,
            wrap: true,
            footer: true,
            sheet: false,
            hint: "Write text…".into(),
            rows: PREVIEW_ROWS,
            shows: Vec::new(),
        }
    }
}

impl Page {
    pub fn columns(&self) -> usize {
        let room = self.width.unwrap_or(FIELD) - 18.;
        match self.monospace && !self.wrap {
            true => (room / (0.6 * self.size.unwrap_or(13.))) as usize,
            false => usize::MAX,
        }
    }
}

impl Language {
    pub fn module(path: &std::path::Path) -> Self {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("ts" | "cts" | "mts" | "tsx") => Self::TypeScript,
            _ => Self::JavaScript,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::JavaScript => "JavaScript",
            Self::TypeScript => "TypeScript",
            Self::Json => "JSON",
            Self::Wgsl => "WGSL",
        }
    }

    pub fn multiline_preview(self) -> bool {
        matches!(self, Self::Text | Self::Wgsl)
    }

    pub fn code(self) -> bool {
        self != Self::Text
    }

    pub fn comments(self) -> bool {
        matches!(self, Self::JavaScript | Self::TypeScript | Self::Wgsl)
    }
}

#[derive(Clone, Deserialize, PartialEq)]
pub struct LongText {
    pub binding: String,
    pub label: Option<String>,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub page: Page,
    #[serde(default)]
    pub help: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Paper {
    pub rows: usize,
    pub width: f32,
    pub size: f32,
}

impl LongText {
    pub fn paper(&self) -> Option<Paper> {
        let page = &self.page;
        (self.language == Language::Text).then(|| Paper {
            rows: page.rows,
            width: page.width.unwrap_or(FIELD) - if page.sheet { 28. } else { 20. },
            size: page.size.unwrap_or(13.),
        })
    }
}

#[derive(Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub root: Root,
    pub face: Option<Root>,
    #[serde(default)]
    pub ports: FacePorts,
}

#[derive(Clone, Deserialize, PartialEq, Default)]
#[serde(default, deny_unknown_fields)]
pub struct FacePorts {
    pub hidden: [Vec<String>; 2],
    pub dimmed: [Vec<String>; 2],
    pub outlets: std::collections::BTreeMap<String, usize>,
}

impl FacePorts {
    pub fn offer(&self, spec: &mut gemma::Interface) {
        self.size_outputs(spec);
        spec.unused.extend(self.hidden[0].iter().cloned());
        spec.gone
            .extend(self.hidden[1].iter().chain(&self.dimmed[1]).cloned());
    }

    pub fn size_outputs(&self, spec: &mut gemma::Interface) {
        for (key, group) in &spec.output_groups {
            let Some(&drawn) = self.outlets.get(key) else {
                continue;
            };
            let count = drawn.max(group.members.len());
            let base = spec.labels.outputs.get(key).unwrap_or(key).clone();
            for i in 0..count {
                let name = format!("{key}{i}");
                let label = if drawn > 1 || i >= drawn {
                    format!("{base} {}", i + 1)
                } else {
                    base.clone()
                };
                spec.labels.outputs.insert(name.clone(), label);
                spec.outputs
                    .entry(name)
                    .or_insert_with(|| group.shape.clone());
            }
            for i in count.. {
                let name = format!("{key}{i}");
                if spec.outputs.shift_remove(&name).is_none() {
                    break;
                }
                spec.labels.outputs.remove(&name);
            }
        }
    }
}

impl Card {
    pub fn visit(&self, f: &mut impl FnMut(&Primitive)) {
        self.root.visit(f);
        if let Some(face) = &self.face {
            face.visit(f);
        }
    }

    pub fn holds(&self, input: &str) -> bool {
        let mut held = false;
        self.visit(&mut |part| {
            held |= part
                .anchors
                .iter()
                .any(|a| a.input.as_deref() == Some(input))
                || part
                    .port
                    .as_ref()
                    .is_some_and(|port| port.input && port.name == input);
        });
        held
    }

    pub fn same_layout(&self, next: &Self) -> bool {
        self.ports == next.ports
            && self.root.corner() == next.root.corner()
            && self.root.same_layout(&next.root)
            && self.face.is_some() == next.face.is_some()
            && self
                .face
                .iter()
                .zip(&next.face)
                .all(|(a, b)| a.same_layout(b))
    }
}
