use super::{
    layout::{Anchor, FIELD, PREVIEW_ROWS},
    surface::{Primitive, Root, Surface},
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

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Justify {
    Start,
    Center,
    End,
    Between,
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Packing {
    pub gap: Option<u16>,
    pub align: Option<Align>,
    pub justify: Option<Justify>,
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

#[derive(Clone, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Widget {
    Surface(Surface),
    Card {
        root: Root,
        face: Option<Root>,
    },
    TextEditor(LongText),
    Ports {
        widget: Box<Widget>,
        ends: Vec<Anchor>,
    },
    Row {
        children: Vec<Widget>,
        #[serde(flatten)]
        packing: Packing,
    },
    Column {
        children: Vec<Widget>,
        #[serde(flatten)]
        packing: Packing,
    },
}

impl Widget {
    pub fn content(&self) -> &Self {
        let mut inner = self;
        while let Self::Ports { widget, .. } = inner {
            inner = widget;
        }
        inner
    }

    pub fn unused(&self, spec: &gemma::Interface) -> bool {
        let mut inner = self;
        let mut ports = 0;
        while let Self::Ports { widget, ends } = inner {
            let used = |end: &Anchor| {
                let input = end.input.as_ref();
                end.output.is_some() || input.is_some_and(|key| !spec.covers(true, key))
            };
            if ends.iter().any(used) {
                return false;
            }
            ports += ends.len();
            inner = widget;
        }
        ports > 0
            || matches!(inner, Self::Surface(surface) if surface.unused)
            || self.binding().is_some_and(|key| spec.unused.contains(key))
    }

    pub fn parts(&self) -> Option<&[Self]> {
        match self.content() {
            Self::Row { children, .. } | Self::Column { children, .. } => Some(children),
            _ => None,
        }
    }

    pub fn binding(&self) -> Option<&str> {
        use Widget::*;
        match self {
            Surface(s) => s.binding.as_deref(),
            TextEditor(sheet) => Some(&sheet.binding),
            _ => None,
        }
    }

    pub fn label(&self) -> Option<&str> {
        match self {
            Self::Surface(s) => s.label.as_deref(),
            Self::TextEditor(sheet) => sheet.label.as_deref(),
            _ => None,
        }
    }

    pub fn visit_surfaces(&self, f: &mut impl FnMut(&Primitive)) {
        match self {
            Self::Surface(s) => s.root.visit(f),
            Self::Card { root, face } => {
                root.visit(f);
                face.iter().for_each(|face| face.visit(f));
            }
            Self::Ports { widget, .. } => widget.visit_surfaces(f),
            Self::Row { children, .. } | Self::Column { children, .. } => {
                children.iter().for_each(|child| child.visit_surfaces(f));
            }
            _ => {}
        }
    }

    pub fn holds(&self, input: &str) -> bool {
        let here = |anchors: &[Anchor]| anchors.iter().any(|a| a.input.as_deref() == Some(input));
        let inside = |root: &Primitive| {
            let mut held = false;
            root.visit(&mut |element| {
                let port = element.port.as_ref();
                held |= here(&element.anchors);
                held |= port.is_some_and(|port| port.input && port.name == input);
            });
            held
        };
        match self {
            Self::Surface(s) => inside(&s.root),
            Self::Card { root, face } => inside(root) || face.iter().any(|face| inside(face)),
            Self::Ports { widget, ends } => here(ends) || widget.holds(input),
            Self::Row { children, .. } | Self::Column { children, .. } => {
                children.iter().any(|child| child.holds(input))
            }
            Self::TextEditor(_) => false,
        }
    }

    pub fn same_layout(&self, next: &Self) -> bool {
        use Widget::*;
        match (self, next) {
            (Surface(a), Surface(b)) => {
                a.width == b.width
                    && a.height == b.height
                    && a.grow == b.grow
                    && ((!a.root.has_ports() && !b.root.has_ports()) || a.root.same_layout(&b.root))
            }
            (Card { root: a, face: x }, Card { root: b, face: y }) => {
                a.corner() == b.corner()
                    && a.same_layout(b)
                    && x.is_some() == y.is_some()
                    && x.iter().zip(y).all(|(x, y)| x.same_layout(y))
            }
            (Ports { widget: a, ends: x }, Ports { widget: b, ends: y }) => {
                x == y && a.same_layout(b)
            }
            (
                Row {
                    children: a,
                    packing: x,
                },
                Row {
                    children: b,
                    packing: y,
                },
            )
            | (
                Column {
                    children: a,
                    packing: x,
                },
                Column {
                    children: b,
                    packing: y,
                },
            ) => x == y && same_layout(a, b),
            _ => self == next,
        }
    }
}

pub(super) fn same_layout(a: &[Widget], b: &[Widget]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(left, right)| left.same_layout(right))
}
