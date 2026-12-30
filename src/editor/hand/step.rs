use super::{
    super::{
        Editor, Pos,
        history::Way,
        placement,
        view::{Asks, Petal},
    },
    grasp::pushed,
    names::{ENDS, Names, Side, alike, part, parts, shown},
};
use gemma::{Connection, Endpoint, Interface, words};
use gpui::{App, Pixels};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;

const MOST: usize = 12;
const LONGEST: usize = 280;
const SHOWN: usize = 60;
const MOST_TRAVELS: usize = 50;
const PETALS: usize = 32;

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "lowercase", deny_unknown_fields)]
enum Wish {
    Place {
        node: String,
        r#where: Option<Value>,
        r#as: Option<String>,
    },
    Drop {
        what: String,
        into: Option<String>,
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
    Point {
        at: String,
        say: Option<String>,
    },
    Menu {
        of: Option<Value>,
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
                    "do": one("place"),
                    "node": text("A node name or key from `find`, e.g. \"Button\"."),
                    "where": text("\"left of Counter\", \"right of\", \"above\", \"below\" or \"near\" a card. Left out, Gemma finds a free place."),
                    "as": text("A short name of your own for the new card, for later steps.")
                }),
                &["do", "node"],
            ),
            step(
                json!({
                    "do": one("drop"),
                    "what": text("The card to drag."),
                    "into": text("A group on this canvas. Leave out to drag the card out of the open group.")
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
                    "to": {"description": "The new value as `look` with `at` tells it: a number, a text, true/false, a file path (absolute or relative to the project), or a list or map for points, RGBA colors and tables. Gemma types it, or presses and drags what is on the card until it is there."}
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
                    "do": one("point"),
                    "at": text("A card or a part of one, e.g. \"Counter\" or \"Counter.Total\"."),
                    "say": text("One short sentence that is shown beside your pointer.")
                }),
                &["do", "at"],
            ),
            step(
                json!({
                    "do": one("menu"),
                    "of": {
                        "anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}, "minItems": 1}],
                        "description": "Whose menu: a card, several cards as a list, a socket like \"Counter.Trigger\", a cable like \"Button.Pressed -> Counter.Trigger\", \"project\" for its tab or \"Gemma\" for the sign of the program. Left out, the menu of the canvas."
                    },
                    "choose": text("What to choose there, by its words, e.g. \"Delete\", \"Group\", \"Disconnect\" or \"Settings > Rename\". `look` with `at` tells what a menu has."),
                    "with": text("What it asks for next: a new name, or the node for New node, Replace and Insert node."),
                    "as": text("A short name of your own for the card it makes, for later steps."),
                    "say": text("Choose nothing: only open the menu, point at it and say this sentence."),
                    "leave": text("Choose it and leave the page it opens (code, files, channels) on the screen for the user, with this sentence beside your pointer. Without it your next step closes the page.")
                }),
                &["do", "choose"],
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
            port: self.key().to_owned(),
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
            Self::Paper | Self::Project | Self::Gemma => vec![],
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

    pub fn petal(&self) -> String {
        self.choose.join(" > ")
    }
}

pub fn menu(petals: &[Petal]) -> Option<String> {
    let there = petals.iter().filter(|petal| petal.there && !petal.leads);
    words::list(there.map(Petal::told), PETALS)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Deed {
    Place {
        kind: String,
        base: String,
        name: String,
        alias: Option<String>,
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
            Self::Point { at, say } => match say {
                Some(say) => format!("Point at {}: “{say}”", at.said()),
                None => format!("Point at {}", at.said()),
            },
            Self::Menu(menu) => {
                let (petal, of) = (menu.petal(), menu.of.said());
                match (&menu.say, menu.leave.as_ref().or(menu.with.as_ref())) {
                    (Some(say), _) => format!("Show {petal} on {of}: “{say}”"),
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
            Self::Place { beside, .. } => beside.iter_mut().map(|(_, card)| card).collect(),
            Self::Drop { card, into } => std::iter::once(card).chain(into).collect(),
            Self::Connect { from, to } => vec![&mut from.card, &mut to.card],
            Self::Set { what, .. } => vec![&mut what.card],
            Self::Press { card, .. } => vec![card],
            Self::Point { at, .. } => vec![&mut at.card],
            Self::Menu(menu) => menu.of.cards(),
            Self::Travel { .. } => vec![],
        }
    }

    pub fn renew(&mut self, names: &Names) {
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
    pub coming: Vec<Coming<'a>>,
    pub copied: bool,
    pub newer: bool,
    pub first: bool,
    pub moves: bool,
    pub cx: &'a App,
}

pub fn moves(deed: &Deed) -> bool {
    match deed {
        Deed::Travel { .. } => true,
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
        if let Some(id) = self.names.find(name) {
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
        if self.moves && ENDS.iter().any(|end| alike(end, name)) {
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

    fn split<'b>(&self, name: &'b str) -> Result<(Whom, Option<&'b str>), String> {
        match self.whom(name) {
            Ok(card) => Ok((card, None)),
            Err(why) => match name.split_once('.') {
                Some((card, part)) => Ok((self.whom(card.trim())?, Some(part.trim()))),
                None => Err(why),
            },
        }
    }

    pub fn spot(&self, name: &str, sides: &[Side]) -> Result<Spot, String> {
        let (card, wanted) = self.split(name)?;
        let Some(wanted) = wanted else {
            return Ok(Spot { card, part: None });
        };
        let Some(spec) = self.spec(&card) else {
            return Err(match card.id {
                Some(_) => format!("{} is not ready yet.", card.name),
                None => format!(
                    "The parts of {} are known once it is there. Send this step after that.",
                    card.name
                ),
            });
        };
        let found = sides
            .iter()
            .find_map(|side| Some((*side, part(spec, *side, wanted)?)));
        if let Some((side, key)) = found {
            let shown = shown(spec, side, key);
            return Ok(Spot {
                card,
                part: Some((side, key.to_owned(), shown)),
            });
        }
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
        let plain = name.trim().trim_start_matches("the ");
        let known = self.whom(name.trim());
        match plain {
            _ if known.is_ok() => {}
            "canvas" | "paper" | "" => return Ok(Of::Paper),
            "project" | "project tab" => return Ok(Of::Project),
            _ if plain.eq_ignore_ascii_case("gemma") => return Ok(Of::Gemma),
            _ => {}
        }
        let spot = self.spot(name.trim(), &[Side::Output, Side::Input])?;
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
        if choose.is_empty() {
            return Err("Say in `choose` what to choose there.".into());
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

    pub fn read(&self, step: &Value) -> Result<Deed, String> {
        let wish: Wish = serde_json::from_value(step.clone())
            .map_err(|error| format!("{error}. See the schema of `do`."))?;
        match wish {
            Wish::Place {
                node,
                r#where,
                r#as,
            } => {
                let (kind, base) = self.editor.kind_called(node.trim())?;
                let beside = r#where.map(|place| self.beside(&place)).transpose()?;
                let taken: Vec<_> = self.coming.iter().map(|coming| coming.name).collect();
                let name = self.names.free(&base, &taken);
                Ok(Deed::Place {
                    kind,
                    base,
                    name,
                    alias: r#as,
                    beside,
                })
            }
            Wish::Drop { what, into } => Ok(Deed::Drop {
                card: self.whom(&what)?,
                into: into.as_deref().map(|name| self.whom(name)).transpose()?,
            }),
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
            Wish::Point { at, say } => {
                let at = self.spot(&at, &[Side::Output, Side::Input, Side::Setting])?;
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
                let mut ways = [Way::Undo, Way::Redo].into_iter();
                let way = ways.find(|way| alike(way.name(), &menu.choose[0]));
                let own = menu.of == Of::Paper && menu.say.is_none();
                match way.filter(|_| own) {
                    Some(way) => travel(way, None),
                    None => Ok(Deed::Menu(menu)),
                }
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

    pub fn check(&self, deed: &Deed) -> Result<(), String> {
        let editor = self.editor;
        let mut own = deed.clone();
        for card in own.cards() {
            let there = match &card.id {
                Some(id) => self.names.of(id).is_some(),
                None => self.coming.iter().any(|coming| coming.name == card.name),
            };
            if !there {
                return Err(match card.id {
                    Some(_) => format!("{} is gone.", card.name),
                    None => format!("Nothing in the queue places {}.", card.name),
                });
            }
            if let Some(id) = &card.id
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
        match deed {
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
            Deed::Connect { from, to } => self.fits(from, to),
            Deed::Set { what, to } => {
                let spec = self.spec(&what.card);
                let there = spec.is_some_and(|spec| spec.config.contains_key(what.key()));
                if !there {
                    return Err(format!("{} is gone.", what.name()));
                }
                match &what.card.id {
                    Some(id) => {
                        let goal = editor.goal(id, what.key(), to)?;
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
            Deed::Point { at, .. } => match &at.part {
                Some((side, key, _)) => {
                    let spec = self.spec(&at.card);
                    let there = spec.is_some_and(|spec| parts(spec, *side).contains(&&**key));
                    let gone = || format!("{} is gone.", at.name());
                    there.then_some(()).ok_or_else(gone)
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
        let (of, word) = (menu.of.name(), menu.petal());
        let Some(petals) = self.petals(&menu.of) else {
            return match &menu.of {
                Of::Cable(..) if self.first => Err(format!("{of} isn't there.")),
                _ => Ok(()),
            };
        };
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
            (Asks::Nothing, Some(_)) => {
                Err(format!("“{word}” asks for nothing, leave `with` out."))
            }
            (Asks::Line(_) | Asks::Node, _) if menu.leave.is_some() => {
                Err(format!("“{word}” opens no page, leave `leave` out."))
            }
            (Asks::Line(what), None) => {
                Err(format!("“{word}” asks for {what}, give it as `with`."))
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
            return Err(format!("{} is gone.", gone.name()));
        };
        if !expected.can_wire(given) {
            let port = to.part.as_ref().map_or("", |(.., shown)| shown);
            return Err(words::refusal(&to.card.name, port, expected, given));
        }
        Ok(())
    }

    pub fn fact(&self, id: &str, (side, key, _): &(Side, String, String)) -> Option<Fact> {
        let snapshot = &self.editor.worker.snapshot;
        snapshot.interfaces.get(id)?;
        match side {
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

    pub(super) fn seat_beside(
        &self,
        kind: &str,
        beside: Option<(Beside, &str)>,
        view: gpui::Size<Pixels>,
    ) -> Pos {
        let (_, footprint) = self.shape_of(kind, None);
        let card = beside.and_then(|(side, id)| Some((side, self.footprint_of(id)?)));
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
