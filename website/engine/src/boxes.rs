use super::{
    layout::{Asked, Found, Shows, Slot, What},
    pos,
    surface::Primitive,
    told, width,
};
use gpui::{Bounds, Pixels, px, size};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};
use std::collections::HashMap;
use taffy::prelude::{
    AlignContent, AlignItems, AvailableSpace, Dimension, Display, FlexDirection, FlexWrap,
    FromLength, FromPercent, LengthPercentage, LengthPercentageAuto, NodeId, Position, Rect, Size,
    TaffyAuto, TaffyTree,
};

const FINE: f32 = 4.;

impl Primitive {
    pub(super) fn inner_mask(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        let [left, top, right, bottom] = self.style.border;
        Bounds::from_corners(
            bounds.origin + pos(left, top),
            bounds.bottom_right() - pos(right, bottom),
        )
    }

    pub(super) fn clips(&self) -> bool {
        let overflow = &self.style.place.overflow;
        overflow.x != taffy::Overflow::Visible || overflow.y != taffy::Overflow::Visible
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Line {
    High(f32),
    Times(f32),
}

#[derive(Clone, Default, PartialEq)]
struct Letters {
    size: Option<f32>,
    line: Option<Line>,
    weight: Option<f32>,
    family: Option<u32>,
    even: Option<bool>,
    wraps: Option<bool>,
}

impl Letters {
    fn over(&self, under: &Self) -> Self {
        Self {
            size: self.size.or(under.size),
            line: self.line.or(under.line),
            weight: self.weight.or(under.weight),
            family: self.family.or(under.family),
            even: self.even.or(under.even),
            wraps: self.wraps.or(under.wraps),
        }
    }

    fn wide(&self, text: &str) -> f32 {
        let (size, weight) = (self.size.unwrap_or(13.), self.weight.unwrap_or(400.));
        let even = (self.even == Some(true))
            .then(|| text.replace(|letter: char| letter.is_ascii_digit(), "0"));
        let text = even.as_deref().unwrap_or(text);
        (width(text, size, weight, self.family.unwrap_or(0)) * FINE).ceil() / FINE
    }

    fn high(&self) -> f32 {
        let high = match self.line {
            Some(Line::High(high)) => high,
            Some(Line::Times(times)) => times * self.size.unwrap_or(13.),
            None => 1.618 * self.size.unwrap_or(13.),
        };
        (high * FINE).round() / FINE
    }

    fn room(&self, text: &str, most: Option<f32>) -> Size<f32> {
        let most = most.filter(|_| self.wraps != Some(false));
        let (mut wide, mut lines) = (0f32, 0.);
        for line in text.split('\n') {
            let mut own = String::new();
            for word in line.split_inclusive(' ') {
                let more = format!("{own}{word}");
                if !own.is_empty() && most.is_some_and(|most| self.wide(more.trim_end()) > most) {
                    wide = wide.max(self.wide(own.trim_end()));
                    lines += 1.;
                    own = word.to_owned();
                } else {
                    own = more;
                }
            }
            wide = wide.max(self.wide(&own));
            lines += 1.;
        }
        Size {
            width: most.map_or(wide, |most| wide.min(most)),
            height: lines * self.high(),
        }
    }
}

#[derive(Clone, Default, PartialEq)]
pub struct Style {
    place: taffy::Style,
    letters: Letters,
    above: f32,
    pub corner: f32,
    border: [f32; 4],
}

impl Style {
    pub(super) fn fixed(&self) -> bool {
        let size = self.place.size;
        [size.width, size.height]
            .into_iter()
            .all(|side| side.tag() == taffy::style::CompactLength::LENGTH_TAG)
    }
}

fn number(told: &Value) -> Option<f32> {
    let text = told.as_str()?;
    let rem = text
        .strip_suffix("rem")
        .and_then(|n| Some(16. * n.parse::<f32>().ok()?));
    rem.or_else(|| text.strip_suffix("px")?.parse().ok())
}

fn share(told: &Value) -> Option<f32> {
    let share: f32 = told.as_str()?.strip_suffix('%')?.parse().ok()?;
    Some(share / 100.)
}

fn long<T: FromLength + FromPercent>(told: &Value) -> Option<T> {
    let fixed = number(told).map(T::from_length);
    fixed.or_else(|| share(told).map(T::from_percent))
}

fn own<T: FromLength + FromPercent + TaffyAuto>(told: &Value, rest: T) -> T {
    if told == "auto" {
        T::AUTO
    } else {
        long(told).unwrap_or(rest)
    }
}

fn sides<T>(told: &Value, read: impl Fn(&Value) -> T) -> Rect<T> {
    Rect {
        left: read(&told["left"]),
        right: read(&told["right"]),
        top: read(&told["top"]),
        bottom: read(&told["bottom"]),
    }
}

fn both<T>(told: &Value, read: impl Fn(&Value) -> T) -> Size<T> {
    Size {
        width: read(&told["width"]),
        height: read(&told["height"]),
    }
}

fn aligned(told: &Value) -> Option<AlignItems> {
    Some(match told.as_str()? {
        "Start" => AlignItems::START,
        "End" => AlignItems::END,
        "FlexStart" => AlignItems::FLEX_START,
        "FlexEnd" => AlignItems::FLEX_END,
        "Center" => AlignItems::CENTER,
        "Baseline" => AlignItems::BASELINE,
        _ => AlignItems::STRETCH,
    })
}

fn spread(told: &Value) -> AlignContent {
    match told.as_str() {
        None => AlignContent::default(),
        Some("Start") => AlignContent::START,
        Some("End") => AlignContent::END,
        Some("FlexStart") => AlignContent::FLEX_START,
        Some("FlexEnd") => AlignContent::FLEX_END,
        Some("Center") => AlignContent::CENTER,
        Some("SpaceBetween") => AlignContent::SPACE_BETWEEN,
        Some("SpaceEvenly") => AlignContent::SPACE_EVENLY,
        Some("SpaceAround") => AlignContent::SPACE_AROUND,
        _ => AlignContent::STRETCH,
    }
}

fn hidden(told: &Value) -> taffy::Overflow {
    match told.as_str() {
        None | Some("Visible") => taffy::Overflow::Visible,
        Some("Clip") => taffy::Overflow::Clip,
        _ => taffy::Overflow::Hidden,
    }
}

impl<'de> Deserialize<'de> for Style {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let told = Value::deserialize(d)?;
        let auto = |told: &Value| own(told, LengthPercentageAuto::AUTO);
        let fixed = |told: &Value| long(told).unwrap_or(LengthPercentage::from_length(0f32));
        let float = |name: &str| told[name].as_f64().map(|n| n as f32);
        let place = taffy::Style {
            display: match told["display"].as_str() {
                Some("Flex") => Display::Flex,
                Some("None") => Display::None,
                _ => Display::Block,
            },
            position: match told["position"].as_str() {
                Some("Absolute") => Position::Absolute,
                _ => Position::Relative,
            },
            overflow: taffy::Point {
                x: hidden(&told["overflow"]["x"]),
                y: hidden(&told["overflow"]["y"]),
            },
            inset: sides(&told["inset"], auto),
            size: both(&told["size"], |told| own(told, Dimension::AUTO)),
            min_size: both(&told["min_size"], auto),
            max_size: both(&told["max_size"], auto),
            aspect_ratio: float("aspect_ratio"),
            margin: sides(&told["margin"], |told| {
                own(told, LengthPercentageAuto::from_length(0f32))
            }),
            padding: sides(&told["padding"], fixed),
            border: sides(&told["border_widths"], fixed),
            gap: both(&told["gap"], fixed),
            align_items: aligned(&told["align_items"]).unwrap_or_default(),
            align_self: aligned(&told["align_self"]),
            align_content: spread(&told["align_content"]),
            justify_content: spread(&told["justify_content"]),
            flex_direction: match told["flex_direction"].as_str() {
                Some("Column") => FlexDirection::Column,
                Some("RowReverse") => FlexDirection::RowReverse,
                Some("ColumnReverse") => FlexDirection::ColumnReverse,
                _ => FlexDirection::Row,
            },
            flex_wrap: match told["flex_wrap"].as_str() {
                Some("Wrap") => FlexWrap::Wrap,
                Some("WrapReverse") => FlexWrap::WrapReverse,
                _ => FlexWrap::NoWrap,
            },
            flex_basis: own(&told["flex_basis"], Dimension::AUTO),
            flex_grow: float("flex_grow").unwrap_or(0.),
            flex_shrink: float("flex_shrink").unwrap_or(1.),
            ..Default::default()
        };
        let text = &told["text"];
        let line = &text["line_height"];
        let letters = Letters {
            size: number(&text["font_size"]),
            line: (number(line).map(Line::High)).or_else(|| share(line).map(Line::Times)),
            weight: text["font_weight"].as_f64().map(|n| n as f32),
            family: text["font_family"].as_str().map(|family| match family {
                "title" | "Noto Sans" => 1,
                "monospace" | "Cascadia Mono" => 2,
                _ => 0,
            }),
            even: text["font_features"]["tnum"].as_u64().map(|on| on == 1),
            wraps: text["white_space"].as_str().map(|way| way != "Nowrap"),
        };
        let corner = number(&told["corner_radii"]["top_left"]).unwrap_or_default();
        let border = match told["border_color"].as_str() {
            None | Some("transparent") => [0.; 4],
            Some(color)
                if color.len() == 9 && color.ends_with("00")
                    || color.len() == 5 && color.ends_with('0') =>
            {
                [0.; 4]
            }
            _ => ["left", "top", "right", "bottom"]
                .map(|side| number(&told["border_widths"][side]).unwrap_or_default()),
        };
        Ok(Self {
            place,
            border,
            letters,
            above: number(&told["margin"]["top"]).unwrap_or_default(),
            corner,
        })
    }
}

#[derive(Default)]
struct Leaf {
    text: String,
    letters: Letters,
}

struct Told {
    id: NodeId,
    text: Option<NodeId>,
    lines: Vec<(NodeId, String)>,
    children: Vec<Self>,
}

struct Boxes<'a> {
    asked: &'a Asked<'a>,
    riders: &'a HashMap<String, f32>,
    tree: TaffyTree<Leaf>,
    noted: Vec<(NodeId, String)>,
}

const SOUND: &str = "a tree of boxes";

impl Boxes<'_> {
    fn text(&mut self, text: &str, letters: &Letters) -> NodeId {
        let leaf = Leaf {
            text: text.to_owned(),
            letters: letters.clone(),
        };
        let style = taffy::Style {
            display: Display::Block,
            ..Default::default()
        };
        self.tree.new_leaf_with_context(style, leaf).expect(SOUND)
    }

    fn line(&mut self, text: String, wide: Option<Pixels>, letters: &Letters) -> (NodeId, String) {
        let single = Letters {
            wraps: Some(false),
            ..letters.clone()
        };
        let leaf = self.text(&text, &single);
        let mut style = taffy::Style {
            display: Display::Block,
            ..Default::default()
        };
        if let Some(wide) = wide {
            style.size.width = Dimension::from_length(f32::from(wide));
        }
        let line = self.tree.new_with_children(style, &[leaf]);
        (line.expect(SOUND), text)
    }

    fn part(&mut self, part: &Primitive, letters: &Letters, path: &str, slot: Slot) -> Told {
        let letters = part.style.letters.over(letters);
        let mut place = part.style.place.clone();
        if part.is_shaped() {
            place.position = Position::Absolute;
        }
        if part.words.is_some() && place.size.height.is_auto() {
            place.size.height = Dimension::from_percent(1f32);
        }
        let (push, top) = part.offsets(path, Some(self.asked), Some(self.riders));
        if let Some(push) = push {
            place.margin.top = LengthPercentageAuto::from_length(part.style.above + push);
        }
        if let Some(top) = top {
            place.inset.top = LengthPercentageAuto::from_length(top);
        }
        if slot == Slot::Fill {
            let none = LengthPercentageAuto::from_length(0f32);
            let whole = Dimension::from_percent(1f32);
            place.position = Position::Relative;
            let edge = Rect {
                left: none,
                right: none,
                top: none,
                bottom: none,
            };
            (place.margin, place.inset) = (edge, edge);
            place.size = both(&Value::Null, |_| whole);
        }
        let text = (part.text.as_deref()).map(|text| self.text(text, &letters));
        let (mut lines, mut children) = (vec![], vec![]);
        match &part.shows {
            Some(Shows {
                what: What::Title, ..
            }) => {
                let (text, wide) = self.asked.title;
                lines.push(self.line(text.to_owned(), Some(wide), &letters));
            }
            Some(Shows {
                what: What::Icon, ..
            }) => {}
            Some(
                shows @ Shows {
                    what: What::Words, ..
                },
            ) => {
                place.display = Display::Flex;
                place.flex_direction = FlexDirection::Column;
                place.align_items = AlignItems::CENTER;
                let words = (self.asked.words)(shows).into_iter();
                lines.extend(words.map(|text| self.line(text, None, &letters)));
            }
            _ => {
                children = part
                    .branches(path, self.asked.face)
                    .map(|(child, path, slot)| self.part(child, &letters, &path, slot))
                    .collect()
            }
        }
        let within = text.into_iter().chain(lines.iter().map(|(id, _)| *id));
        let within: Vec<_> = within
            .chain(children.iter().map(|child| child.id))
            .collect();
        let id = self.tree.new_with_children(place, &within).expect(SOUND);
        if part.needs_bounds(slot) {
            self.noted.push((id, path.to_owned()));
        }
        Told {
            id,
            text,
            lines,
            children,
        }
    }

    fn lay(&mut self, root: NodeId) -> NodeId {
        let room = self.asked.room;
        let sides = [
            room.map(|room| f32::from(room.width)),
            room.map(|room| f32::from(room.height)),
        ];
        let [width, height] =
            sides.map(|side| side.map_or(Dimension::AUTO, Dimension::from_length));
        let style = taffy::Style {
            display: Display::Flex,
            size: Size { width, height },
            ..Default::default()
        };
        let whole = self.tree.new_with_children(style, &[root]).expect(SOUND);
        let [width, height] =
            sides.map(|side| side.map_or(AvailableSpace::MaxContent, AvailableSpace::Definite));
        self.tree.disable_rounding();
        let laid = self.tree.compute_layout_with_measure(
            whole,
            Size { width, height },
            |input, _, leaf, style| {
                taffy::compute_leaf_layout(
                    input,
                    style,
                    |_, _| 0.,
                    |known, room| {
                        let Some(leaf) = leaf else {
                            return Size::ZERO;
                        };
                        let most = known.width.or(match room.width {
                            AvailableSpace::Definite(most) => Some(most),
                            _ => None,
                        });
                        leaf.letters.room(&leaf.text, most)
                    },
                )
            },
        );
        laid.expect(SOUND);
        whole
    }

    fn bounds(&self, id: NodeId) -> Bounds<Pixels> {
        let laid = self.tree.layout(id).expect(SOUND);
        let (at, room) = (laid.location, laid.size);
        let border = self.tree.parent(id).map(|id| self.tree.layout(id));
        let border = border.map_or(Rect::zero(), |laid| laid.expect(SOUND).border);
        Bounds::new(
            pos(at.x - border.left, at.y - border.top),
            size(px(room.width), px(room.height)),
        )
    }

    fn tell(&self, part: &Told) -> Value {
        let mut told = json!({ "at": told(self.bounds(part.id)) });
        if let Some(id) = part.text {
            let (at, leaf) = (self.bounds(id), self.tree.get_node_context(id));
            let single =
                leaf.is_some_and(|leaf| f32::from(at.size.height) < 1.5 * leaf.letters.high());
            told["text"] = json!(self::told(at));
            told["single"] = json!(single);
        }
        if !part.lines.is_empty() {
            let lines = part.lines.iter();
            let lines = lines.map(|(id, text)| json!([text, self::told(self.bounds(*id))]));
            told["lines"] = lines.collect();
        }
        if !part.children.is_empty() {
            told["children"] = part.children.iter().map(|child| self.tell(child)).collect();
        }
        told
    }
}

pub fn measure(asked: &Asked<'_>) -> Found {
    let mut boxes = Boxes {
        asked,
        riders: &HashMap::new(),
        tree: TaffyTree::new(),
        noted: vec![],
    };
    let slot = if asked.room.is_some() {
        Slot::Fill
    } else {
        Slot::Free
    };
    let root = boxes.part(asked.root, &Letters::default(), "", slot);
    let whole = boxes.lay(root.id);
    let bounds = |id| {
        let mut bounds = boxes.bounds(id);
        let mut above = boxes.tree.parent(id);
        while let Some(id) = above {
            let laid = boxes.tree.layout(id).expect(SOUND);
            bounds.origin += boxes.bounds(id).origin + pos(laid.border.left, laid.border.top);
            above = boxes.tree.parent(id);
        }
        bounds
    };
    let rects = boxes.noted.iter();
    Found {
        size: boxes.bounds(whole).size,
        rects: rects
            .map(|(id, path)| (path.clone(), bounds(*id)))
            .collect(),
    }
}

pub fn tell(asked: &Asked<'_>, riders: &HashMap<String, f32>) -> Value {
    tell_at(asked, riders, "")
}

pub fn tell_at(asked: &Asked<'_>, riders: &HashMap<String, f32>, path: &str) -> Value {
    let mut boxes = Boxes {
        asked,
        riders,
        tree: TaffyTree::new(),
        noted: vec![],
    };
    let root = boxes.part(asked.root, &Letters::default(), path, Slot::Fill);
    boxes.lay(root.id);
    boxes.tell(&root)
}
