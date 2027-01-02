use super::{
    super::{
        Editor, Pos,
        history::Way,
        placement,
        view::{Asks, Petal},
    },
    Tabs,
    grasp::{Grasp, pushed},
    names::{ENDS, Names, Side, alike, part, parts, shown},
    project::{Action, Project},
    slots::Slot,
};
use gemma::{Connection, Endpoint, Interface, words};
use gpui::{App, Bounds, Pixels};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;

pub(super) const CODE: &str = "Node code";
const POINT: &[Side] = &[Side::Output, Side::Input, Side::Setting];
const MOST: usize = 12;
const LONGEST: usize = 280;
const SHOWN: usize = 60;
const MOST_TRAVELS: usize = 50;
const PETALS: usize = 32;

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "lowercase", deny_unknown_fields)]
enum Wish {
    Project {
        action: Action,
        name: Option<String>,
        to: Option<String>,
    },
    Place {
        node: String,
        r#where: Option<Value>,
        into: Option<String>,
        r#as: Option<String>,
    },
    Drop {
        what: String,
        into: Option<String>,
        r#where: Option<Value>,
    },
    Connect {
        from: String,
        to: String,
    },
    Set {
        what: String,
        to: Value,
    },
    Press {
        what: String,
    },
    Drag {
        what: String,
        along: Vec<[f32; 2]>,
    },
    Go {
        to: String,
    },
    View {
        of: Option<Value>,
    },
    Point {
        at: String,
        say: Option<String>,
    },
    Menu {
        of: Option<Value>,
        #[serde(default)]
        choose: String,
        with: Option<String>,
        say: Option<String>,
        leave: Option<String>,
        r#as: Option<String>,
    },
    Undo {
        times: Option<usize>,
    },
    Redo {
        times: Option<usize>,
    },
}

pub fn schema() -> Value {
    let text = |told: &str| json!({"type": "string", "description": told});
    let one = |what: &str| json!({"const": what});
    let of = |told: &str| {
        json!({
            "anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}, "minItems": 1}],
            "description": told
        })
    };
    let times = json!({"type": "integer", "minimum": 1, "maximum": MOST_TRAVELS, "description": "How many steps. Left out, one."});
    let step = |fields: Value, required: &[&str]| {
        json!({
            "type": "object",
            "properties": fields,
            "required": required,
            "additionalProperties": false
        })
    };
    json!({
        "anyOf": [
            step(
                json!({
                    "do": one("project"),
                    "action": {"enum": ["new", "start page", "open", "close", "rename", "save as", "duplicate", "trash"], "description": super::project::GUIDE},
                    "name": text("One project title or number from `look`, e.g. \"tab 2\" or \"project 3\". Open also takes an absolute path or one starting with ~/. New optionally names the project. Close, rename and save as default to the current tab. Trash and duplicate require a name."),
                    "to": text("For rename, the new title. For save as, the title of the new copy, or the path of a .json file, absolute, starting with ~/ or relative to the open project.")
                }),
                &["do", "action"],
            ),
            step(
                json!({
                    "do": one("place"),
                    "node": text("A node name or key from `find`, e.g. \"Button\"."),
                    "into": text("A slot like \"Map.Step\". The card goes straight into it, at the end for a row. Omit `where`."),
                    "where": text("\"left of Counter\", \"right of\", \"above\", \"below\" or \"near\" a card. Left out, Gemma finds a free place."),
                    "as": text("A short name of your own for the new card, for later steps.")
                }),
                &["do", "node"],
            ),
            step(
                json!({
                    "do": one("drop"),
                    "what": text("The card to drag."),
                    "into": text("A slot like \"Map.Step\" or a group. With neither `into` nor `where`, lift it out of its slot or, if it has none, out of the open group."),
                    "where": text("Move the card on the canvas, e.g. \"left of Map\", \"right of\", \"above\", \"below\" or \"near\" another card. Omit `into`.")
                }),
                &["do", "what"],
            ),
            step(
                json!({
                    "do": one("connect"),
                    "from": text("An output, e.g. \"Button.Pressed\"."),
                    "to": text("An input, e.g. \"Counter.Trigger\".")
                }),
                &["do", "from", "to"],
            ),
            step(
                json!({
                    "do": one("set"),
                    "what": text("A setting, e.g. \"Number.Value\"."),
                    "to": {"description": "The new value as `look` with `at` tells it: a number, text (including the whole source on a code page), true/false, a file path (absolute or relative to the project), or a list or map for points, RGBA colors and tables. Gemma types it, or presses and drags what is on the card until it is there."}
                }),
                &["do", "what", "to"],
            ),
            step(
                json!({
                    "do": one("press"),
                    "what": text("A button on a card by what stands on it, e.g. \"Math.×\", or a card that is one button, e.g. \"Button\".")
                }),
                &["do", "what"],
            ),
            step(
                json!({
                    "do": one("drag"),
                    "what": text("A card, e.g. Viewer, or a draggable setting, e.g. Number.Value."),
                    "along": {
                        "type": "array", "minItems": 2,
                        "items": {"type": "array", "minItems": 2, "maxItems": 2, "items": {"type": "number"}},
                        "description": "One left-button stroke through [x,y] pairs. Use fractions of the whole card picture, from [0,0] at the top left to [1,1] at the bottom right, even for a named setting. Start on a draggable part. Later points can leave the card."
                    }
                }),
                &["do", "what", "along"],
            ),
            step(
                json!({
                    "do": one("go"),
                    "to": text("Select and fit a card, opening or leaving groups as needed.")
                }),
                &["do", "to"],
            ),
            step(
                json!({
                    "do": one("view"),
                    "of": of("Fit one card or a list of cards in the window. Leave out to fit the whole canvas.")
                }),
                &["do"],
            ),
            step(
                json!({
                    "do": one("point"),
                    "at": text("A card or a part of one, e.g. \"Counter\" or \"Counter.Total\"."),
                    "say": text("One short sentence that is shown beside your pointer.")
                }),
                &["do", "at"],
            ),
            step(
                json!({
                    "do": one("menu"),
                    "of": of("Whose menu: a card, several cards as a list, a socket like \"Counter.Trigger\", a cable like \"Button.Pressed -> Counter.Trigger\", \"library\" for Write node, \"project\" for its tab or \"Gemma\" for the sign of the program. Use card:Library for a card with that name. Left out, the menu of the canvas."),
                    "choose": text("Required unless you give `say`. What to choose there, by its words, e.g. \"Delete\", \"Group\", \"Settings > Rename\" or \"Make a copy\" to edit a shipped card’s Node code. `look` with `at` tells what a menu has."),
                    "with": text("Whole TypeScript source for Write node, a name, a node for New node, Replace and Insert node, or a file path for Save picture, Save as, export or comparison. Paths may be absolute, start with ~/ or be relative to the project. Omit to open the file window."),
                    "as": text("A short name of your own for the card it makes, for later steps."),
                    "say": text("Open the menu and say this sentence without choosing anything. Give `choose` to point at a particular item, or omit it to point at the menu itself."),
                    "leave": text("Choose it and leave the page it opens (code, files, channels) on the screen for the user, with this sentence beside your pointer. Without it your next step closes the page.")
                }),
                &["do"],
            ),
            step(json!({"do": one("undo"), "times": times}), &["do"]),
            step(json!({"do": one("redo"), "times": times}), &["do"]),
        ]
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Whom {
    pub name: String,
    pub id: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub card: Whom,
    pub part: Option<(Side, String, String)>,
}

impl Spot {
    fn named(spec: &Interface, sides: &[Side], name: &str) -> Option<(Side, String, String)> {
        sides.iter().find_map(|&side| {
            let key = part(spec, side, name)?;
            Some((side, key.into(), shown(spec, side, key)))
        })
    }

    fn missing(&self) -> String {
        if self.port().is_none() {
            format!(
                "The new code did not add {}. Use `look` to see its fields and sockets.",
                self.name()
            )
        } else {
            format!("{} is gone.", self.name())
        }
    }

    pub fn name(&self) -> String {
        match &self.part {
            Some((.., shown)) => format!("{}.{shown}", self.card.name),
            None => self.card.name.clone(),
        }
    }

    fn said(&self) -> String {
        match &self.part {
            Some((.., shown)) => format!("{} {shown}", self.card.name),
            None => self.card.name.clone(),
        }
    }

    pub fn key(&self) -> &str {
        self.part.as_ref().map_or("", |(_, key, _)| key)
    }

    pub fn end(&self) -> Option<Endpoint> {
        Some(Endpoint {
            node: self.card.id.clone()?,
            port: self.port()?.to_owned(),
        })
    }

    pub fn port(&self) -> Option<&str> {
        Some(self.key()).filter(|key| !key.is_empty())
    }

    pub fn there(&self) -> Result<Endpoint, String> {
        self.end().ok_or_else(|| match self.card.id {
            Some(_) => self.missing(),
            None => "The card is not there.".into(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Beside {
    Left,
    Right,
    Above,
    Below,
    Near,
}

const SIDES: [(&str, Beside); 8] = [
    ("left of ", Beside::Left),
    ("right of ", Beside::Right),
    ("above ", Beside::Above),
    ("over ", Beside::Above),
    ("below ", Beside::Below),
    ("under ", Beside::Below),
    ("near ", Beside::Near),
    ("beside ", Beside::Near),
];

impl Beside {
    fn word(self) -> &'static str {
        let (word, _) = SIDES.iter().find(|(_, side)| *side == self).unwrap();
        word
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Of {
    Paper,
    Library,
    Cards(Vec<Whom>),
    Socket(Spot),
    Cable(Spot, Spot),
    Project,
    Gemma,
}

impl Of {
    pub fn name(&self) -> String {
        match self {
            Self::Paper => "the canvas".into(),
            Self::Library => "the library".into(),
            Self::Cards(cards) => {
                let names = cards.iter().map(|card| card.name.clone());
                words::list(names, MOST).unwrap_or_default()
            }
            Self::Socket(spot) => spot.name(),
            Self::Cable(from, to) => format!("the cable from {} to {}", from.name(), to.name()),
            Self::Project => "the project".into(),
            Self::Gemma => "Gemma".into(),
        }
    }

    fn said(&self) -> String {
        match self {
            Self::Socket(spot) => spot.said(),
            Self::Cable(from, to) => format!("the cable from {} to {}", from.said(), to.said()),
            other => other.name(),
        }
    }

    fn cards(&mut self) -> Vec<&mut Whom> {
        match self {
            Self::Cards(cards) => cards.iter_mut().collect(),
            Self::Socket(spot) => vec![&mut spot.card],
            Self::Cable(from, to) => vec![&mut from.card, &mut to.card],
            Self::Paper | Self::Library | Self::Project | Self::Gemma => vec![],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub base: String,
    pub name: String,
    pub kind: String,
    pub alias: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub of: Of,
    pub choose: Vec<String>,
    pub with: Option<String>,
    pub say: Option<String>,
    pub leave: Option<String>,
    pub made: Option<Made>,
    pub renames: bool,
}

impl Menu {
    pub fn pastes(&self) -> bool {
        self.of == Of::Paper && self.say.is_none() && alike(&self.petal(), "Paste")
    }

    pub fn copying(&self) -> Option<&Whom> {
        let Of::Cards(cards) = &self.of else {
            return None;
        };
        let [card] = cards.as_slice() else {
            return None;
        };
        (self.say.is_none() && alike(self.choose.last()?, "Make a copy")).then_some(card)
    }

    fn creates_code(&self, card: &Whom) -> bool {
        self.copying() == Some(card)
            || (card.id.is_none()
                && self.of == Of::Library
                && self
                    .made
                    .as_ref()
                    .is_some_and(|made| made.name == card.name))
    }

    pub fn petal(&self) -> String {
        self.choose.join(" > ")
    }
}

pub(super) fn expand(path: &std::path::Path) -> Result<std::path::PathBuf, String> {
    if let Ok(rest) = path.strip_prefix("~") {
        return dirs::home_dir()
            .map(|home| home.join(rest))
            .ok_or_else(|| "There is no home folder.".into());
    }
    Ok(path.to_owned())
}

pub(super) fn file_path(path: &str) -> Result<std::path::PathBuf, String> {
    let local;
    let file = if path
        .get(..7)
        .is_some_and(|s| s.eq_ignore_ascii_case("file://"))
    {
        local = super::super::workspace::local(path).ok_or("Choose a local file.")?;
        local.as_path()
    } else {
        std::path::Path::new(path)
    };
    if file.file_name().is_none()
        || path.contains(['\r', '\n', '\0'])
        || path.ends_with(std::path::is_separator)
    {
        return Err("Give a file path with a name.".into());
    }
    expand(file)
}

pub fn menu(petals: &[Petal]) -> Option<String> {
    let there = petals.iter().filter(|petal| petal.there && !petal.leads);
    words::list(there.map(Petal::told), PETALS)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    Project(Project),
    Go(Whom),
    View(Of),
    Place {
        kind: String,
        stem: String,
        base: String,
        name: String,
        alias: Option<String>,
        beside: Option<(Beside, Whom)>,
        into: Option<Slot>,
    },
    Move {
        card: Whom,
        into: Option<Slot>,
        beside: Option<(Beside, Whom)>,
    },
    Drop {
        card: Whom,
        into: Option<Whom>,
    },
    Connect {
        from: Spot,
        to: Spot,
    },
    Set {
        what: Spot,
        to: Value,
    },
    Press {
        card: Whom,
        button: String,
    },
    Drag {
        what: Spot,
        along: Vec<[f32; 2]>,
    },
    Point {
        at: Spot,
        say: Option<String>,
    },
    Menu(Menu),
    Travel {
        way: Way,
        times: usize,
    },
}

pub fn whole(value: &Value) -> String {
    match value {
        Value::String(text) => format!("“{text}”"),
        Value::Bool(true) => "on".into(),
        Value::Bool(false) => "off".into(),
        Value::Null => "nothing".into(),
        Value::Number(number) if !number.is_f64() => number.to_string(),
        Value::Number(number) => number
            .as_f64()
            .map_or(number.to_string(), |number| number.to_string()),
        other => other.to_string(),
    }
}

pub fn told(value: &Value) -> String {
    let text = match value.as_f64() {
        Some(number) => format!("{number:.5e}")
            .parse()
            .unwrap_or(number)
            .to_string(),
        None => whole(value),
    };
    match text.char_indices().nth(SHOWN) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fact {
    whole: String,
    told: String,
}

impl From<String> for Fact {
    fn from(whole: String) -> Self {
        let told = whole.clone();
        Self { whole, told }
    }
}

impl From<&Value> for Fact {
    fn from(value: &Value) -> Self {
        Self {
            whole: whole(value),
            told: told(value),
        }
    }
}

impl Fact {
    pub fn new(whole: &str, told: &str) -> Self {
        Self {
            whole: whole.into(),
            told: told.into(),
        }
    }

    pub fn same(&self, other: &Self) -> bool {
        self.whole == other.whole
    }

    pub fn since(&self, name: &str, old: &Self) -> Option<String> {
        if self.whole == old.whole {
            return None;
        }
        Some(match self.told == old.told {
            true => format!(
                "{name} is another one now, though it begins alike: {}",
                self.told
            ),
            false => format!("{name} is {}, it was {}", self.told, old.told),
        })
    }

    pub fn told(&self) -> &str {
        &self.told
    }
}

#[derive(Default)]
pub struct Removed {
    ids: HashSet<String>,
    pending: HashSet<String>,
}

impl Removed {
    pub fn check(&mut self, deed: &Deed, graph: &gemma::Graph) -> Result<(), String> {
        if !self.ids.is_empty() || !self.pending.is_empty() {
            for card in deed.clone().cards() {
                let gone = match &card.id {
                    Some(id) => self.ids.contains(id),
                    None => self.pending.contains(&card.name),
                };
                if gone {
                    return Err(format!("A preceding step removes {}.", card.name));
                }
            }
        }
        if let Deed::Menu(menu) = deed
            && menu.say.is_none()
            && let Of::Cards(cards) = &menu.of
            && ["Delete", "Cut"]
                .iter()
                .any(|word| alike(&menu.petal(), word))
        {
            for card in cards {
                if let Some(id) = &card.id {
                    self.ids.insert(id.clone());
                    self.ids
                        .extend(graph.contents(id).into_iter().map(str::to_owned));
                } else {
                    self.pending.insert(card.name.clone());
                }
            }
        }
        Ok(())
    }
}

impl Deed {
    pub fn copies(&self) -> bool {
        matches!(self, Self::Menu(menu) if matches!(menu.of, Of::Cards(_)) && menu.say.is_none() && ["Copy","Cut"].iter().any(|word| alike(&menu.petal(), word)))
    }

    pub fn line(&self) -> String {
        match self {
            Self::Project(project) => project.line(),
            Self::Go(card) => format!("Go to {}", card.name),
            Self::View(of) => format!("Fit {} in the window", of.name()),
            Self::Place {
                name,
                into: Some(slot),
                ..
            } => format!("Place {name} in {}", slot.name()),
            Self::Move {
                card,
                beside: Some((side, other)),
                ..
            } => {
                format!("Move {} {}{}", card.name, side.word(), other.name)
            }
            Self::Move { card, into, .. } => match into {
                Some(slot) => format!("Drop {} into {}", card.name, slot.name()),
                None => format!("Lift {} out of its slot", card.name),
            },
            Self::Place { name, beside, .. } => match beside {
                Some((side, card)) => format!("Place {name} {}{}", side.word(), card.name),
                None => format!("Place {name}"),
            },
            Self::Drop { card, into } => match into {
                Some(group) => format!("Drop {} into {}", card.name, group.name),
                None => format!("Drop {} outside the group", card.name),
            },
            Self::Connect { from, to } => format!("Connect {} to {}", from.said(), to.said()),
            Self::Set { what, to } => format!("Set {} to {}", what.said(), told(to)),
            Self::Press { card, button } => format!("Press {}", pushed(&card.name, button)),
            Self::Drag { what, .. } => format!("Drag on {}", what.said()),
            Self::Point { at, say } => match say {
                Some(say) => format!("Point at {}: “{say}”", at.said()),
                None => format!("Point at {}", at.said()),
            },
            Self::Menu(menu) => {
                let (petal, of) = (menu.petal(), menu.of.said());
                match (&menu.say, menu.leave.as_ref().or(menu.with.as_ref())) {
                    (Some(say), _) if menu.choose.is_empty() => {
                        format!("Show the menu of {of} and say “{say}”")
                    }
                    (Some(say), _) => format!("Show {petal} on {of}: “{say}”"),
                    (None, Some(_)) if menu.of == Of::Library => format!("Choose {petal} on {of}"),
                    (None, Some(with)) => format!("Choose {petal} on {of}: “{with}”"),
                    (None, None) => format!("Choose {petal} on {of}"),
                }
            }
            Self::Travel { way, times: 1 } => way.name().into(),
            Self::Travel { way, times } => {
                format!("{} {}", way.name(), words::count(*times, "step"))
            }
        }
    }

    fn cards(&mut self) -> Vec<&mut Whom> {
        match self {
            Self::Place { beside, into, .. } => beside
                .iter_mut()
                .map(|(_, card)| card)
                .chain(into.iter_mut().map(|slot| &mut slot.host))
                .collect(),
            Self::Move { card, into, beside } => std::iter::once(card)
                .chain(beside.iter_mut().map(|(_, card)| card))
                .chain(into.iter_mut().map(|slot| &mut slot.host))
                .collect(),
            Self::Drop { card, into } => std::iter::once(card).chain(into).collect(),
            Self::Connect { from, to } => vec![&mut from.card, &mut to.card],
            Self::Set { what, .. } | Self::Drag { what, .. } => vec![&mut what.card],
            Self::Press { card, .. } | Self::Go(card) => vec![card],
            Self::Point { at, .. } => vec![&mut at.card],
            Self::View(of) => of.cards(),
            Self::Menu(menu) => menu.of.cards(),
            Self::Project(_) | Self::Travel { .. } => vec![],
        }
    }

    pub fn renew(&mut self, names: &Names, editor: &Editor) {
        let resolve = |spot: &mut Spot, sides: &[Side]| {
            if let Some((_, key, name)) = &spot.part
                && key.is_empty()
                && let Some(id) = &spot.card.id
                && let Some(spec) = editor.worker.snapshot.interfaces.get(id)
                && let Some(found) = Spot::named(spec, sides, name)
            {
                spot.part = Some(found);
            }
        };
        match self {
            Self::Place { kind, stem, .. } if !editor.worker.library.contains_key(kind) => {
                if let Some((current, _)) = editor
                    .worker
                    .library
                    .iter()
                    .find(|(_, node)| node.listed && node.stem == *stem)
                {
                    kind.clone_from(current);
                }
            }
            Self::Connect { from, to } => {
                resolve(from, &[Side::Output]);
                resolve(to, &[Side::Input]);
            }
            Self::Set { what, .. } | Self::Drag { what, .. } => resolve(what, &[Side::Setting]),
            Self::Point { at, .. } => resolve(at, POINT),
            _ => {}
        }
        for card in self.cards() {
            if let Some(name) = card.id.as_deref().and_then(|id| names.of(id)) {
                name.clone_into(&mut card.name);
            }
        }
    }

    pub fn arrive(&mut self, name: &str, id: &str) {
        for card in self.cards() {
            if card.id.is_none() && card.name == name {
                card.id = Some(id.to_owned());
            }
        }
    }

    pub fn ids(&mut self) -> Vec<String> {
        let cards = self.cards().into_iter();
        cards.filter_map(|card| card.id.clone()).collect()
    }

    pub fn makes(&mut self) -> Option<(&str, &mut String)> {
        match self {
            Self::Place { base, name, .. } => Some((base, name)),
            Self::Menu(menu) => {
                let made = menu.made.as_mut()?;
                Some((&made.base, &mut made.name))
            }
            _ => None,
        }
    }

    pub fn rename(&mut self, old: &str, new: &str) {
        let coming = self.cards().into_iter().filter(|card| card.id.is_none());
        let names = coming.map(|card| &mut card.name);
        names
            .filter(|name| *name == old)
            .for_each(|name| new.clone_into(name));
    }
}

pub struct Coming<'a> {
    pub id: Option<&'a str>,
    pub name: &'a str,
    pub kind: &'a str,
    pub alias: Option<&'a str>,
}

pub fn coming(deed: &Deed) -> Option<Coming<'_>> {
    match deed {
        Deed::Place {
            name, kind, alias, ..
        } => Some(Coming {
            id: None,
            name,
            kind,
            alias: alias.as_deref(),
        }),
        Deed::Menu(Menu {
            made: Some(Made {
                name, kind, alias, ..
            }),
            ..
        }) => Some(Coming {
            id: None,
            name,
            kind,
            alias: alias.as_deref(),
        }),
        Deed::Menu(Menu {
            of: Of::Cards(cards),
            with,
            renames: true,
            ..
        }) => cards.first().map(|card| Coming {
            id: card.id.as_deref(),
            name: &card.name,
            kind: "",
            alias: with.as_deref(),
        }),
        _ => None,
    }
}

pub struct Sight<'a> {
    pub editor: &'a Editor,
    pub names: &'a Names,
    pub given: &'a [(String, String)],
    pub before: &'a [&'a Deed],
    pub coming: Vec<Coming<'a>>,
    pub copied: bool,
    pub newer: bool,
    pub first: bool,
    pub moves: bool,
    pub cx: &'a App,
}

pub fn moves(deed: &Deed) -> bool {
    match deed {
        Deed::Travel { .. } | Deed::Go(_) => true,
        Deed::Menu(menu) => {
            let word = menu.choose.last().map_or("", String::as_str);
            menu.say.is_none() && ["Open", "Leave group"].iter().any(|own| alike(own, word))
        }
        _ => false,
    }
}

fn listed(names: impl IntoIterator<Item = String>) -> String {
    words::list(names, MOST).unwrap_or_else(|| "none".into())
}

impl<'a> Sight<'a> {
    fn group_end(&self, end: usize) -> Option<Whom> {
        let snapshot = &self.editor.worker.snapshot;
        let mut open = self.editor.open_group();
        for &deed in self.before.iter().filter(|deed| moves(deed)) {
            if let Deed::Go(card) = deed {
                open = snapshot.routes.home(card.id.as_deref()?);
                continue;
            }
            let Deed::Menu(menu) = deed else { return None };
            open = match &menu.of {
                Of::Cards(cards) => cards.first()?.id.as_deref(),
                Of::Paper => snapshot.routes.home(open?),
                _ => return None,
            };
        }
        let group = snapshot.graph.group(open?)?;
        Some(Whom {
            name: ENDS[end].into(),
            id: Some(if end == 0 {
                group.inlet()
            } else {
                group.outlet()
            }),
        })
    }

    fn whom(&self, name: &str) -> Result<Whom, String> {
        let alias = |coming: &&Coming| coming.alias.is_some_and(|alias| alike(alias, name));
        let named = |coming: &&Coming| alike(coming.name, name);
        let coming = || self.coming.iter().rev();
        if let Some(found) = coming().find(alias) {
            return Ok(Whom {
                name: found.name.into(),
                id: found.id.map(str::to_owned),
            });
        }
        if let Some(id) = self.names.find(name)
            && !(self.moves && self.editor.is_end(id))
        {
            return Ok(Whom {
                name: self.names.of(id).unwrap_or(name).into(),
                id: Some(id.into()),
            });
        }
        if let Some(found) = coming().find(named) {
            return Ok(Whom {
                name: found.name.into(),
                id: None,
            });
        }
        let mut given = self.given.iter().rev();
        let given = given.find(|(alias, id)| alike(alias, name) && self.names.of(id).is_some());
        if let Some((_, id)) = given {
            return Ok(Whom {
                name: self.names.of(id).unwrap_or(name).into(),
                id: Some(id.clone()),
            });
        }
        if self.moves
            && let Some(end) = ENDS.iter().position(|end| alike(end, name))
        {
            if let Some(card) = self.group_end(end) {
                return Ok(card);
            }
            return Err(format!(
                "{name} is there once the group is open. Send this step after that."
            ));
        }
        let new = self.coming.iter().filter(|card| card.id.is_none());
        let known = self.names.all().map(|(_, name)| name.to_owned());
        let known = known.chain(new.map(|card| card.name.to_owned()));
        Err(format!(
            "There is no card called {name}. There are: {}.",
            listed(known)
        ))
    }

    pub fn spec(&self, card: &Whom) -> Option<&'a Interface> {
        let library = &self.editor.worker.library;
        match &card.id {
            Some(id) => self
                .editor
                .worker
                .snapshot
                .interfaces
                .get(id)
                .map(|spec| &**spec),
            None => {
                let coming = self.coming.iter().find(|coming| coming.name == card.name)?;
                Some(&library.get(coming.kind)?.interface)
            }
        }
    }

    fn kind_of(&self, card: &Whom) -> Option<String> {
        match &card.id {
            Some(id) => Some(self.editor.worker.snapshot.node(id)?.kind.clone()),
            None => {
                let coming = self.coming.iter().find(|coming| coming.name == card.name)?;
                Some(coming.kind.into())
            }
        }
    }

    pub(super) fn split<'b>(&self, name: &'b str) -> Result<(Whom, Option<&'b str>), String> {
        match self.whom(name) {
            Ok(card) => Ok((card, None)),
            Err(why) => match name.split_once('.') {
                Some((card, part)) => Ok((self.whom(card.trim())?, Some(part.trim()))),
                None => Err(why),
            },
        }
    }

    fn creating(&self, card: &Whom) -> bool {
        self.before
            .iter()
            .any(|step| matches!(step, Deed::Menu(menu) if menu.creates_code(card)))
    }

    pub(super) fn rewriting(&self, card: &Whom) -> bool {
        if self.creating(card) {
            return true;
        }
        self.before.iter().any(|step| {
            let Deed::Set { what, .. } = step else {
                return false;
            };
            match what.key() {
                CODE => {
                    what.card == *card
                        || self
                            .kind_of(card)
                            .is_some_and(|kind| Some(kind) == self.kind_of(&what.card))
                }
                key if what.card == *card => card
                    .id
                    .as_deref()
                    .and_then(|id| self.editor.grasps(id))
                    .or_else(|| {
                        self.kind_of(card)
                            .and_then(|kind| self.editor.worker.library.get(&kind))
                            .map(|node| Grasp::on(&node.display))
                    })
                    .is_some_and(|grasps| {
                        grasps
                            .iter()
                            .any(|g| matches!(g, Grasp::Page(own, _) if own == key))
                    }),
                _ => false,
            }
        })
    }

    pub fn spot(&self, name: &str, sides: &[Side]) -> Result<Spot, String> {
        let (card, wanted) = self.split(name)?;
        let Some(wanted) = wanted else {
            return Ok(Spot { card, part: None });
        };
        let spec = self.spec(&card);
        if let Some(found) = spec.and_then(|spec| Spot::named(spec, sides, wanted)) {
            return Ok(Spot {
                card,
                part: Some(found),
            });
        }
        if sides == [Side::Setting] && alike(wanted, CODE) {
            return Ok(Spot {
                card,
                part: Some((Side::Setting, CODE.into(), CODE.into())),
            });
        }
        if (sides.len() == 1 || sides == POINT) && !wanted.is_empty() && self.rewriting(&card) {
            return Ok(Spot {
                card,
                part: Some((sides[0], String::new(), wanted.into())),
            });
        }
        let Some(spec) = spec else {
            return Err(match card.id {
                Some(_) => format!("{} is not ready yet.", card.name),
                None => format!(
                    "The parts of {} are known once it is there. Send this step after that.",
                    card.name
                ),
            });
        };
        let there = sides
            .iter()
            .flat_map(|side| parts(spec, *side).into_iter().map(|key| (*side, key)));
        let there = there.map(|(side, key)| shown(spec, side, key));
        let what = match sides {
            [Side::Input] => "input",
            [Side::Output] => "output",
            [Side::Setting] => "editable field",
            _ => "part",
        };
        Err(format!(
            "{} has no {what} called {wanted}. There are: {}.",
            card.name,
            listed(there)
        ))
    }

    fn port(&self, name: &str, side: Side) -> Result<Spot, String> {
        let spot = self.spot(name, &[side])?;
        if spot.part.is_some() {
            return Ok(spot);
        }
        let spec = self.spec(&spot.card);
        let ports = spec.map(|spec| parts(spec, side)).unwrap_or_default();
        let shown = |key: &&str| shown(spec.expect("a card with ports"), side, key);
        match &ports[..] {
            [only] => Ok(Spot {
                part: Some((side, (*only).to_owned(), shown(only))),
                ..spot
            }),
            _ => Err(format!(
                "Say which one of {}: {}.",
                spot.card.name,
                listed(ports.iter().map(shown))
            )),
        }
    }

    pub fn of(&self, name: &str) -> Result<Of, String> {
        if let Some((from, to)) = name.split_once("->") {
            let from = self.port(from.trim(), Side::Output)?;
            return Ok(Of::Cable(from, self.port(to.trim(), Side::Input)?));
        }
        let name = name.trim();
        if let Some(card) = name.strip_prefix("card:") {
            return Ok(Of::Cards(vec![self.whom(card.trim())?]));
        }
        match name
            .trim_start_matches("the ")
            .to_ascii_lowercase()
            .as_str()
        {
            "library" => return Ok(Of::Library),
            "canvas" | "paper" | "" => return Ok(Of::Paper),
            "project" | "project tab" => return Ok(Of::Project),
            "gemma" => return Ok(Of::Gemma),
            _ => {}
        }
        let spot = self.spot(name, &[Side::Output, Side::Input])?;
        Ok(match spot.part {
            Some(_) => Of::Socket(spot),
            None => Of::Cards(vec![spot.card]),
        })
    }

    fn whose(&self, of: Option<Value>) -> Result<Of, String> {
        match of {
            None => Ok(Of::Paper),
            Some(Value::String(name)) => self.of(&name),
            Some(Value::Array(names)) => {
                let mut cards: Vec<Whom> = vec![];
                for name in &names {
                    let name = name.as_str().ok_or("`of` takes names of cards.")?;
                    let card = self.whom(name.trim())?;
                    if !cards.contains(&card) {
                        cards.push(card);
                    }
                }
                match cards.is_empty() {
                    true => Err("`of` needs a card.".into()),
                    false => Ok(Of::Cards(cards)),
                }
            }
            Some(_) => Err("`of` takes a name or a list of names.".into()),
        }
    }

    pub fn petals(&self, of: &Of) -> Option<Vec<Petal>> {
        self.editor.petals(of, self.copied, self.newer, self.cx)
    }

    fn menu(
        &self,
        of: Of,
        choose: &str,
        with: Option<String>,
        [say, leave]: [Option<String>; 2],
        alias: Option<String>,
    ) -> Result<Menu, String> {
        let choose = choose.split(['>', '›']).map(|word| word.trim().to_owned());
        let choose: Vec<_> = choose.filter(|word| !word.is_empty()).collect();
        if choose.is_empty() && say.as_deref().is_none_or(|say| say.trim().is_empty()) {
            return Err(
                "Give `choose` to choose an item or `say` to show the menu without choosing."
                    .into(),
            );
        }
        if choose.is_empty() && (with.is_some() || alias.is_some()) {
            return Err("Leave `with` and `as` out when only showing the menu.".into());
        }
        if say.is_some() && leave.is_some() {
            return Err("Give `say` to only point at it, or `leave` to choose it.".into());
        }
        short(say.as_deref().or(leave.as_deref()))?;
        let petals = self.petals(&of);
        let petal = petals
            .as_ref()
            .and_then(|petals| Petal::find(petals, &choose));
        let (kind, base) = match (petal, &with) {
            (Some(petal), _) if petal.asks == Asks::Code => (
                String::new(),
                Some(alias.clone().unwrap_or_else(|| "New node".into())),
            ),
            (Some(petal), Some(with)) if petal.asks == Asks::Node => {
                let (kind, base) = self.editor.kind_called(with)?;
                (kind, Some(base))
            }
            (Some(petal), _) => {
                let like = match &of {
                    Of::Cards(cards) if petal.copies => cards.first(),
                    _ => None,
                };
                let kind = like.and_then(|card| self.kind_of(card));
                (kind.unwrap_or_default(), petal.makes.clone())
            }
            (None, _) if choose.last().is_some_and(|word| alike(word, "Group")) => {
                (String::new(), Some("Group".into()))
            }
            (None, _) => {
                let kind = with.as_deref().and_then(|with| {
                    let (kind, _) = self.editor.kind_called(with).ok()?;
                    Some(kind)
                });
                let like = || match &of {
                    Of::Cards(cards) => self.kind_of(cards.first()?),
                    _ => None,
                };
                let kind = kind.or_else(like).unwrap_or_default();
                let node = self.editor.worker.library.get(&kind);
                let base = node.map(|node| node.metadata.name.clone());
                (kind, alias.clone().map(|alias| base.unwrap_or(alias)))
            }
        };
        if base.is_none() && alias.is_some() {
            return Err(format!(
                "{} makes no card, leave `as` out.",
                choose.join(" > ")
            ));
        }
        let single = matches!(&of, Of::Cards(cards) if cards.len() == 1);
        let asks = petal.map_or_else(
            || choose.last().is_some_and(|word| alike(word, "Rename")),
            |petal| petal.renames,
        );
        let renames = single && asks && with.is_some() && say.is_none() && alias.is_none();
        let taken: Vec<_> = self.coming.iter().map(|coming| coming.name).collect();
        let base = base.filter(|_| say.is_none());
        let made = base.map(|base| Made {
            name: self.names.free(&base, &taken),
            base,
            kind,
            alias,
        });
        Ok(Menu {
            of,
            choose,
            with,
            say,
            leave,
            made,
            renames,
        })
    }

    pub fn read(&self, step: &Value, tabs: &Tabs) -> Result<Deed, String> {
        let wish: Wish = serde_json::from_value(step.clone())
            .map_err(|error| format!("{error}. See the schema of `do`."))?;
        if self.editor.at_home() && !matches!(wish, Wish::Project { .. }) {
            return Err(super::NO_PROJECT.into());
        }
        match wish {
            Wish::Project { action, name, to } => tabs
                .project_step(action, name.as_deref(), to.as_deref(), self.cx)
                .map(Deed::Project),
            Wish::Go { to } => self.whom(to.trim()).map(Deed::Go),
            Wish::View { of } => match self.whose(of)? {
                of @ (Of::Paper | Of::Cards(_)) => Ok(Deed::View(of)),
                _ => Err(
                    "Give a card or list of cards as `of`, or omit it for the whole canvas.".into(),
                ),
            },
            Wish::Place {
                node,
                r#where,
                into,
                r#as,
            } => {
                let (kind, base) = self.editor.kind_called(node.trim())?;
                if into.is_some() && r#where.is_some() {
                    return Err(
                        "Give `into` for a slot or `where` for a place on the canvas.".into(),
                    );
                }
                let into = into.as_deref().map(|name| self.slot(name)).transpose()?;
                let beside = r#where.map(|place| self.beside(&place)).transpose()?;
                let taken: Vec<_> = self.coming.iter().map(|coming| coming.name).collect();
                let name = self.names.free(&base, &taken);
                Ok(Deed::Place {
                    stem: self.editor.worker.library[&kind].stem.clone(),
                    kind,
                    base,
                    name,
                    alias: r#as,
                    beside,
                    into,
                })
            }
            Wish::Drop {
                what,
                into,
                r#where,
            } => {
                let card = self.whom(&what)?;
                if let Some(place) = r#where {
                    if into.is_some() {
                        return Err("Give `where` or `into`, not both.".into());
                    }
                    let (side, other) = self.beside(&place)?;
                    if card == other {
                        return Err("Choose another card to move it next to.".into());
                    }
                    return Ok(Deed::Move {
                        card,
                        into: None,
                        beside: Some((side, other)),
                    });
                }
                match into.as_deref() {
                    Some(name) if name.contains('.') && self.whom(name).is_err() => {
                        Ok(Deed::Move {
                            card,
                            into: Some(self.slot(name)?),
                            beside: None,
                        })
                    }
                    None if self.in_slot(&card) => Ok(Deed::Move {
                        card,
                        into: None,
                        beside: None,
                    }),
                    _ => Ok(Deed::Drop {
                        card,
                        into: into.as_deref().map(|name| self.whom(name)).transpose()?,
                    }),
                }
            }
            Wish::Connect { from, to } => Ok(Deed::Connect {
                from: self.port(&from, Side::Output)?,
                to: self.port(&to, Side::Input)?,
            }),
            Wish::Set { what, to } => {
                let what = self.port(&what, Side::Setting)?;
                Ok(Deed::Set { what, to })
            }
            Wish::Press { what } => {
                let (card, button) = self.split(&what)?;
                let button = button.unwrap_or_default();
                let button = match &card.id {
                    Some(id) => self.editor.button(id, &card.name, button)?.0,
                    None => button.to_owned(),
                };
                Ok(Deed::Press { card, button })
            }
            Wish::Drag { what, along } => {
                if along.len() < 2 || !along.iter().flatten().all(|n| n.is_finite()) {
                    return Err(
                        "Give at least two [x, y] pairs of finite numbers in `along`.".into(),
                    );
                }
                let what = self.spot(&what, &[Side::Setting])?;
                Ok(Deed::Drag { what, along })
            }
            Wish::Point { at, say } => {
                let at = self.spot(&at, POINT)?;
                short(say.as_deref())?;
                Ok(Deed::Point { at, say })
            }
            Wish::Menu {
                of,
                choose,
                with,
                say,
                leave,
                r#as,
            } => {
                let menu = self.menu(self.whose(of)?, &choose, with, [say, leave], r#as)?;
                if menu.of == Of::Paper
                    && menu.say.is_none()
                    && let [word] = menu.choose.as_slice()
                    && let Some(way) = [Way::Undo, Way::Redo]
                        .into_iter()
                        .find(|way| alike(way.name(), word))
                {
                    return travel(way, None);
                }
                Ok(Deed::Menu(menu))
            }
            Wish::Undo { times } => travel(Way::Undo, times),
            Wish::Redo { times } => travel(Way::Redo, times),
        }
    }

    fn beside(&self, place: &Value) -> Result<(Beside, Whom), String> {
        const HOW: &str = "Write left of, right of, above, below or near and a card, e.g. \"right of Counter\", or leave `where` out.";
        let Some(place) = place.as_str() else {
            return Err(format!("`where` takes words, not numbers. {HOW}"));
        };
        let place = place.trim();
        let place = place.strip_prefix("to the ").unwrap_or(place);
        let place = place.strip_prefix("the ").unwrap_or(place);
        let found = SIDES.iter().find_map(|(word, side)| {
            let head = place.get(..word.len())?;
            head.eq_ignore_ascii_case(word)
                .then(|| (*side, &place[word.len()..]))
        });
        let Some((side, card)) = found else {
            return Err(format!("“{place}” is no place. {HOW}"));
        };
        Ok((side, self.whom(card.trim())?))
    }

    pub fn check(&self, deed: &Deed, tabs: &Tabs) -> Result<(), String> {
        if let Some(Coming {
            alias: Some(alias),
            id: None,
            ..
        }) = coming(deed)
            && self.whom(alias).is_ok()
        {
            return Err(format!(
                "A card already has the name {alias}. Choose another `as`."
            ));
        }
        let editor = self.editor;
        let mut own = deed.clone();
        for card in own.cards() {
            let there = match &card.id {
                Some(id) => self.names.of(id).is_some() || self.moves && editor.is_end(id),
                None => self.coming.iter().any(|coming| coming.name == card.name),
            };
            if !there {
                return Err(match card.id {
                    Some(_) => format!("{} is gone.", card.name),
                    None => format!("Nothing in the queue places {}.", card.name),
                });
            }
            if let Some(id) = &card.id
                && !matches!(deed, Deed::Go(_))
                && !editor.here(id)
                && !self.moves
            {
                let home = editor.worker.snapshot.routes.home(id);
                return Err(match home.and_then(|home| self.names.of(home)) {
                    Some(home) => format!(
                        "{} is inside {home}. Choose Open in the menu of {home} first.",
                        card.name
                    ),
                    None => format!(
                        "{} is outside of this group. Choose Leave group in the menu of the canvas first.",
                        card.name
                    ),
                });
            }
        }
        if !self.moves {
            self.check_slots(deed)?;
        }
        match deed {
            Deed::Move { .. } | Deed::Go(_) | Deed::View(_) => Ok(()),
            Deed::Project(project) => {
                if !self
                    .before
                    .iter()
                    .any(|deed| matches!(deed, Deed::Project(_)))
                {
                    project.check_name()?;
                }
                project.check(tabs, self.cx)
            }
            Deed::Place { kind, base, .. } => {
                let known = editor.worker.library.get(kind);
                let known = known.filter(|node| node.rejected.is_none());
                known.map(drop).ok_or(format!("{base} can't be placed."))
            }
            Deed::Drop { card, into } => {
                if card.id.as_deref().is_some_and(|id| editor.is_end(id)) {
                    return Err("The end cards stay in the group.".into());
                }
                match into {
                    Some(group) if group == card => Err("A card cannot go inside itself.".into()),
                    Some(group)
                        if group
                            .id
                            .as_deref()
                            .is_some_and(|id| editor.worker.snapshot.graph.group(id).is_none()) =>
                    {
                        Err(format!("{} is not a group.", group.name))
                    }
                    None if editor.open_group().is_none() && !self.moves => {
                        Err("Open the group first.".into())
                    }
                    _ => Ok(()),
                }
            }
            Deed::Connect { from, to }
                if self.rewriting(&from.card) || self.rewriting(&to.card) =>
            {
                Ok(())
            }
            Deed::Connect { from, to } => self.fits(from, to),
            Deed::Set { what, to } if what.key() == CODE => {
                if !self.creating(&what.card)
                    && !self
                        .kind_of(&what.card)
                        .is_some_and(|kind| editor.owns(&kind))
                {
                    return Err(
                        "This node is read-only. Choose “Make a copy” on the card first.".into(),
                    );
                }
                to.is_string()
                    .then_some(())
                    .ok_or_else(|| "The code page takes text.".into())
            }
            Deed::Set { what, .. } if self.rewriting(&what.card) => Ok(()),
            Deed::Set { what, to } => {
                let spec = self.spec(&what.card);
                let there =
                    spec.is_some_and(|spec| parts(spec, Side::Setting).contains(&what.key()));
                if !there {
                    return Err(what.missing());
                }
                match &what.card.id {
                    Some(id) => {
                        let goal = editor.goal(id, what.key(), to)?;
                        let changes = self.before.iter().any(|deed| match deed {
                            Deed::Set { what: earlier, .. } => {
                                earlier.card == what.card && earlier.key() != what.key()
                            }
                            Deed::Press { card, .. } => card == &what.card,
                            Deed::Drag { what: earlier, .. } => earlier.card == what.card,
                            _ => false,
                        });
                        let ready = editor.worker.confirmed(id);
                        if (!ready || changes)
                            && !editor
                                .grasps(id)
                                .is_some_and(|grips| grips.iter().any(|grip| grip.sets(what.key())))
                        {
                            return Ok(());
                        }
                        editor.way_to_set(id, what.key(), &goal).map(drop)
                    }
                    None => {
                        let old = spec.and_then(|spec| spec.written(what.key()));
                        let fits = match old {
                            Some(Value::Number(_)) => to.is_number(),
                            Some(Value::Bool(_)) => to.is_boolean(),
                            Some(Value::String(_)) => to.is_string(),
                            Some(Value::Array(values)) => {
                                to.is_array()
                                    || values.len() == 4 && super::grasp::rgba(to).is_some()
                            }
                            Some(Value::Object(_)) => to.is_object(),
                            _ => true,
                        };
                        if fits {
                            Ok(())
                        } else {
                            Err(format!("{} cannot take {}.", what.name(), told(to)))
                        }
                    }
                }
            }
            Deed::Press { card, button } => match &card.id {
                Some(id) => editor.button(id, &card.name, button).map(drop),
                None => Ok(()),
            },
            Deed::Drag { what, along } => {
                if self.first
                    && let Some(id) = &what.card.id
                {
                    if !along[0].iter().all(|n| (0.0..=1.0).contains(n)) {
                        return Err(editor.missed_drag(id, what));
                    }
                    editor.check_drag(id, what)?;
                }
                Ok(())
            }
            Deed::Point { at, .. } if self.rewriting(&at.card) => Ok(()),
            Deed::Point { at, .. } => match &at.part {
                Some((side, key, _)) => {
                    let spec = self.spec(&at.card);
                    let there = spec.is_some_and(|spec| parts(spec, *side).contains(&&**key));
                    there.then_some(()).ok_or_else(|| at.missing())
                }
                None => Ok(()),
            },
            Deed::Menu(menu) if menu.pastes() && !self.copied => {
                Err("Copy or cut cards first. You have your own clipboard.".into())
            }
            Deed::Menu(menu) => self.offers(menu),
            Deed::Travel { way, .. } => match editor.history.name(*way) {
                None if self.first => Err(way.nothing()),
                _ => Ok(()),
            },
        }
    }

    fn offers(&self, menu: &Menu) -> Result<(), String> {
        if self.moves && menu.of == Of::Paper {
            return Ok(());
        }
        let (of, word) = (menu.of.name(), menu.petal());
        let Some(petals) = self.petals(&menu.of) else {
            return match &menu.of {
                Of::Cable(..) if self.first => Err(format!("{of} isn't there.")),
                _ => Ok(()),
            };
        };
        if menu.choose.is_empty() {
            return Ok(());
        }
        let has = || match self::menu(&petals) {
            Some(all) => format!("It has: {all}."),
            None => "It has nothing now.".into(),
        };
        let Some(petal) = Petal::find(&petals, &menu.choose) else {
            return Err(format!("The menu of {of} has no “{word}”. {}", has()));
        };
        if !petal.there && self.first {
            return Err(format!("“{word}” isn't in the menu of {of} now. {}", has()));
        }
        if menu.say.is_some() {
            return Ok(());
        }
        match (petal.asks, &menu.with) {
            _ if petal.leads => Err(format!("“{word}” only opens more. {}", has())),
            (Asks::File(_), Some(_)) if menu.leave.is_some() => Err(
                "Give `with` to choose a file or `leave` to leave the choice to the user.".into(),
            ),
            (Asks::File(_), Some(path)) => file_path(path).map(|_| ()),
            (Asks::Nothing | Asks::Copy, Some(_)) => {
                let hint = match menu.of {
                    Of::Project | Of::Gemma => {
                        " To save a copy, choose “Save as” on “project” with the file path as `with`."
                    }
                    _ => "",
                };
                Err(format!(
                    "“{word}” takes no text. Send the step without `with`.{hint}"
                ))
            }
            (Asks::Line(_) | Asks::Node, _) if menu.leave.is_some() => {
                Err(format!("“{word}” opens no page, leave `leave` out."))
            }
            (Asks::Line(what), None) => {
                Err(format!("“{word}” asks for {what}, give it as `with`."))
            }
            (Asks::Code, None) => Err("Give the whole node source as `with`.".into()),
            (Asks::Code, _) if menu.leave.is_some() => {
                Err("Write node places the card. Leave `leave` out.".into())
            }
            (Asks::Node, None) => Err(format!("“{word}” asks for a node, give it as `with`.")),
            (Asks::Node, Some(with)) => self.editor.kind_called(with).map(drop),
            _ => Ok(()),
        }
    }

    fn fits(&self, from: &Spot, to: &Spot) -> Result<(), String> {
        let given = self.spec(&from.card).and_then(|spec| {
            spec.outputs
                .get(from.key())
                .or_else(|| spec.output_groups.get(from.key()).map(|group| &group.shape))
        });
        let taker = self.spec(&to.card).and_then(|spec| {
            spec.inputs
                .get(to.key())
                .or_else(|| spec.groups.get(to.key()).map(|group| &group.shape))
        });
        let (Some(given), Some(expected)) = (given, taker) else {
            let gone = if given.is_none() { from } else { to };
            return Err(gone.missing());
        };
        if expected.can_wire(given) || self.may_fit(from, to) {
            return Ok(());
        }
        let port = to.part.as_ref().map_or("", |(.., shown)| shown);
        Err(words::refusal(&to.card.name, port, expected, given))
    }

    fn may_fit(&self, from: &Spot, to: &Spot) -> bool {
        let still = |deed: &&Deed| {
            matches!(
                deed,
                Deed::Point { .. }
                    | Deed::Go(_)
                    | Deed::View(_)
                    | Deed::Move { .. }
                    | Deed::Place { .. }
            )
        };
        let known = from.card.id.is_some() && to.card.id.is_some();
        if known && self.before.iter().all(still) {
            return false;
        }
        let specs = self.spec(&from.card).zip(self.spec(&to.card));
        specs.is_some_and(|(given, taker)| given.could_feed(from.key(), taker, to.key()))
    }

    pub fn fact(&self, id: &str, (side, key, _): &(Side, String, String)) -> Option<Fact> {
        let snapshot = &self.editor.worker.snapshot;
        snapshot.interfaces.get(id)?;
        match side {
            Side::Setting if key == CODE => self
                .editor
                .node_code(id)
                .map(|text| Fact::from(&Value::String(text.into()))),
            Side::Setting => self.editor.value_of(id, key).map(Fact::from),
            Side::Input => {
                let mut wires = snapshot.graph.connections.iter();
                let wire = wires.find(|wire| wire.to.node == id && wire.to.port == *key);
                Some(match wire {
                    Some(Connection { from, .. }) => Fact {
                        whole: format!("{} {}", from.node, from.port),
                        told: format!("fed by {}", self.end(from, false)),
                    },
                    None => "not connected".to_owned().into(),
                })
            }
            Side::Output => {
                let wires = snapshot.graph.connections.iter();
                let own = wires.filter(|wire| wire.from.node == id && wire.from.port == *key);
                let ends: Vec<_> = own.map(|wire| &wire.to).collect();
                let whole = ends.iter().map(|end| format!("{} {}", end.node, end.port));
                let told = words::list(ends.iter().map(|end| self.end(end, true)), MOST);
                Some(Fact {
                    whole: whole.collect::<Vec<_>>().join("\n"),
                    told: match told {
                        Some(ends) => format!("connected to {ends}"),
                        None => "not connected".into(),
                    },
                })
            }
        }
    }

    pub fn end(&self, end: &Endpoint, input: bool) -> String {
        let card = self.names.of(&end.node).unwrap_or(match input {
            true => "Outputs",
            false => "Inputs",
        });
        let side = if input { Side::Input } else { Side::Output };
        let spec = self.editor.worker.snapshot.interfaces.get(&end.node);
        let port = spec.map_or_else(|| end.port.clone(), |spec| shown(spec, side, &end.port));
        format!("{card}.{port}")
    }
}

fn short(say: Option<&str>) -> Result<(), String> {
    match say.is_some_and(|say| say.chars().count() > LONGEST) {
        true => Err(format!(
            "Say it in at most {LONGEST} letters, or in two steps."
        )),
        false => Ok(()),
    }
}

fn travel(way: Way, times: Option<usize>) -> Result<Deed, String> {
    let times = times.unwrap_or(1);
    match (1..=MOST_TRAVELS).contains(&times) {
        true => Ok(Deed::Travel { way, times }),
        false => Err(format!("`times` is 1 to {MOST_TRAVELS}.")),
    }
}

impl Way {
    pub fn nothing(self) -> String {
        format!("There is nothing to {}.", self.name().to_lowercase())
    }
}

impl Editor {
    pub(super) fn node_code(&self, id: &str) -> Option<&str> {
        let kind = &self.worker.snapshot.node(id)?.kind;
        let node = self.worker.library.get(kind)?;
        node.listed.then_some(node.source.as_ref())
    }

    pub(super) fn editable_code(&self, id: &str) -> Option<&str> {
        let kind = &self.worker.snapshot.node(id)?.kind;
        self.node_code(id).filter(|_| self.owns(kind))
    }

    pub(super) fn node_keys(&self, name: &str) -> Vec<&str> {
        let library = &self.worker.library;
        if let Some((key, node)) = library.get_key_value(name)
            && node.listed
        {
            return vec![key];
        }
        let listed = library.iter().filter(|(_, node)| node.listed);
        let matching = |fits: fn(&str, &str) -> bool| {
            listed
                .clone()
                .filter_map(|(key, node)| fits(&node.metadata.name, name).then_some(key.as_str()))
                .collect::<Vec<_>>()
        };
        let exact = matching(str::eq_ignore_ascii_case);
        if exact.is_empty() {
            matching(alike)
        } else {
            exact
        }
    }

    pub(super) fn kind_called(&self, name: &str) -> Result<(String, String), String> {
        let (name, library) = (name.trim(), &self.worker.library);
        match self.node_keys(name).as_slice() {
            [] => {}
            [key] => return Ok(((*key).to_owned(), library[*key].metadata.name.clone())),
            keys => {
                return Err(format!(
                    "Several nodes are called {name}. Choose one of {}.",
                    keys.join(", ")
                ));
            }
        }
        let close = self.seek(name).into_iter().take(5);
        let close = close.filter_map(|key| Some(library.get(&key)?.metadata.name.clone()));
        Err(format!(
            "The library has no node called {name}. Closest: {}. `find` searches it by words.",
            words::list(close, MOST).unwrap_or_else(|| "nothing".into())
        ))
    }

    pub(super) fn beside_bounds(&self, id: &str) -> Option<Bounds<Pixels>> {
        self.footprint_of(self.worker.snapshot.ancestors(id).last().unwrap_or(id))
    }

    pub(super) fn seat_beside(
        &self,
        kind: &str,
        beside: Option<(Beside, &str)>,
        view: gpui::Size<Pixels>,
    ) -> Pos {
        let (_, footprint) = self.shape_of(kind, None);
        let card = beside.and_then(|(side, id)| Some((side, self.beside_bounds(id)?)));
        let Some((side, card)) = card else {
            let window = placement::window(view);
            return self.block_near(footprint, self.camera.unproject(window.center()), view);
        };
        self.block_beside(footprint, card, side)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn showing_a_copy_button_never_makes_the_next_step_writable() {
        let card = Whom {
            name: "Blur".into(),
            id: Some("blur".into()),
        };
        let mut menu = Menu {
            of: Of::Cards(vec![card.clone()]),
            choose: vec!["Show code".into(), "Make a copy".into()],
            with: None,
            say: Some("Here".into()),
            leave: None,
            made: None,
            renames: false,
        };
        assert!(!menu.creates_code(&card));
        menu.say = None;
        assert!(menu.creates_code(&card));
        assert!(!menu.creates_code(&Whom {
            id: Some("other".into()),
            ..card.clone()
        }));
        menu.choose = vec!["Copy".into()];
        assert!(!menu.creates_code(&card));
    }

    #[test]
    fn a_small_change_is_noticed_and_a_small_number_keeps_its_digits() {
        assert_eq!(told(&json!(0.00001)), "0.00001");
        assert_eq!(told(&json!(0.1 + 0.2)), "0.3");
        assert_eq!(whole(&json!(0.12345678)), "0.12345678");
        let fact = |value: Value| Fact::from(&value);
        assert_eq!(fact(json!(2)).since("A", &fact(json!(2))), None);
        assert!(
            fact(json!(1.00000001))
                .since("A", &fact(json!(1)))
                .is_some()
        );
        let long = |end: &str| fact(json!(format!("{}{end}", "a".repeat(80))));
        assert!(long("b").since("A", &long("c")).is_some());
    }
}
