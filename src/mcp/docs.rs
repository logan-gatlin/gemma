use regex::Regex;
use rust_embed::RustEmbed;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::LazyLock,
};

pub const SITE: &str = "https://gemma.logan.md/docs/";
const FRONT: &str = "index";
const HITS: usize = 7;
const TELLS: usize = 160;

#[derive(RustEmbed)]
#[folder = "docs/"]
#[include = "*.md"]
#[include = "words.json"]
struct Files;

static BOOK: LazyLock<Book> = LazyLock::new(Book::open);
static CALL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\.?[a-zA-Z_$][\w$.]*(?:<.*>(?:\(.*\))?|\(.*\))$").unwrap());
static NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\.?[a-zA-Z_$][\w$]*(\.[\w$]+)*$").unwrap());

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Page,
    Part,
    Name,
}

struct Entry {
    page: String,
    id: Option<String>,
    title: String,
    kind: Kind,
    said: String,
    more: String,
    lines: Range<usize>,
}

struct Page {
    title: String,
    lines: Vec<String>,
}

struct Book {
    order: Vec<String>,
    pages: HashMap<String, Page>,
    entries: Vec<Entry>,
}

enum Part {
    Plain(String),
    Code(String),
    Link(Vec<Part>),
    Strong(Vec<Part>),
    Em(Vec<Part>),
}

fn words(parts: &[Part]) -> String {
    let word = |part: &Part| match part {
        Part::Plain(text) | Part::Code(text) => text.clone(),
        Part::Link(parts) | Part::Strong(parts) | Part::Em(parts) => words(parts),
    };
    parts.iter().map(word).collect()
}

fn shut(text: &str, open: char, close: char) -> Option<usize> {
    let mut depth = 0;
    let mut letters = text.char_indices();
    while let Some((at, letter)) = letters.next() {
        match letter {
            '\\' => _ = letters.next(),
            _ if letter == open => depth += 1,
            _ if letter == close => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

fn code(text: &str) -> Option<(Part, usize)> {
    let ticks = text.len() - text.trim_start_matches('`').len();
    if ticks == 0 {
        return None;
    }
    let mut at = ticks;
    while let Some(next) = text[at..].find('`') {
        let start = at + next;
        let run = text[start..].len() - text[start..].trim_start_matches('`').len();
        if run == ticks {
            let inner = &text[ticks..start];
            let bare = inner.strip_prefix(' ').and_then(|s| s.strip_suffix(' '));
            return Some((Part::Code(bare.unwrap_or(inner).to_owned()), start + run));
        }
        at = start + run;
    }
    None
}

fn link(text: &str) -> Option<(Part, usize)> {
    let mark = usize::from(text.starts_with('!'));
    let rest = &text[mark..];
    if !rest.starts_with('[') {
        return None;
    }
    let end = shut(rest, '[', ']')?;
    let to = &rest[end + 1..];
    if !to.starts_with('(') {
        return None;
    }
    let close = shut(to, '(', ')')?;
    Some((
        Part::Link(inline(&rest[1..end])),
        mark + end + 1 + close + 1,
    ))
}

fn stressed(text: &str, before: Option<char>) -> Option<(Part, usize)> {
    let sign = text.chars().next().filter(|sign| "*_".contains(*sign))?;
    let double = text[1..].starts_with(sign);
    let mark = if double { 2 } else { 1 };
    let inner = &text[mark..];
    if inner.starts_with(char::is_whitespace) {
        return None;
    }
    if !double && sign == '_' && before.is_some_and(char::is_alphanumeric) {
        return None;
    }
    let close = &text[..mark];
    let mut from = inner.chars().next()?.len_utf8();
    while let Some(next) = inner[from..].find(close) {
        let at = from + next;
        let after = inner[at + mark..].chars().next();
        let ends = !inner[..at].ends_with(char::is_whitespace)
            && (double || !after.is_some_and(|next| next.is_alphanumeric() || next == '_'));
        if ends {
            let parts = inline(&inner[..at]);
            let part = if double { Part::Strong } else { Part::Em };
            return Some((part(parts), 2 * mark + at));
        }
        from = at + 1;
    }
    None
}

fn inline(text: &str) -> Vec<Part> {
    let (mut parts, mut plain) = (vec![], String::new());
    let mut at = 0;
    while let Some(letter) = text[at..].chars().next() {
        let rest = &text[at..];
        let before = text[..at].chars().next_back();
        let found = code(rest)
            .or_else(|| link(rest))
            .or_else(|| stressed(rest, before));
        if let Some((part, long)) = found {
            if !plain.is_empty() {
                parts.push(Part::Plain(std::mem::take(&mut plain)));
            }
            parts.push(part);
            at += long;
            continue;
        }
        let next = rest[letter.len_utf8()..].chars().next();
        if letter == '\\'
            && let Some(next) = next.filter(|next| next.is_ascii_punctuation())
        {
            plain.push(next);
            at += 2;
            continue;
        }
        plain.push(if letter == '\n' { ' ' } else { letter });
        at += letter.len_utf8();
    }
    if !plain.is_empty() {
        parts.push(Part::Plain(plain));
    }
    parts
}

fn cells(row: &str) -> Vec<Vec<Part>> {
    let row = row.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let row = match row.strip_suffix('|') {
        Some(short) if !short.ends_with('\\') => short,
        _ => row,
    };
    let (mut found, mut coded, mut before) = (vec![String::new()], false, ' ');
    for letter in row.chars() {
        coded ^= letter == '`';
        if letter == '|' && !coded && before != '\\' {
            found.push(String::new());
        } else {
            found.last_mut().unwrap().push(letter);
        }
        before = letter;
    }
    found.iter().map(|cell| inline(cell.trim())).collect()
}

fn slugged(text: &str) -> String {
    let text = text.to_lowercase();
    let words = text.split(|letter: char| !letter.is_alphanumeric());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words.join("-")
}

fn key(sign: &str) -> &str {
    sign.split(['(', '<']).next().unwrap_or(sign)
}

fn names(title: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0_usize;
    title
        .split(move |c| match c {
            '(' | '<' => {
                depth += 1;
                false
            }
            ')' | '>' => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => c == ',' && depth == 0,
        })
        .map(|part| key(part.trim()))
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.len() - line.trim_start_matches('#').len();
    let rest = line[level..].strip_prefix(' ')?.trim();
    ((1..=6).contains(&level) && !rest.is_empty()).then(|| (level, rest.trim_end_matches(" #")))
}

fn fenced(line: &str) -> bool {
    line.starts_with("```") || line.starts_with("~~~")
}

fn item(line: &str) -> bool {
    let line = line.trim_start();
    let digits = line.trim_start_matches(|letter: char| letter.is_ascii_digit());
    let numbered =
        digits.len() < line.len() && (digits.starts_with(". ") || digits.starts_with(") "));
    numbered || ["- ", "* ", "+ "].iter().any(|mark| line.starts_with(mark))
}

fn ruled(line: &str) -> bool {
    line.contains('|') && line.contains('-') && line.trim().chars().all(|c| "|-: ".contains(c))
}

enum Block {
    Heading(usize, String),
    Text(String),
    Table(Vec<usize>),
    Other(String),
}

fn blocks(lines: &[String]) -> Vec<(Range<usize>, Block)> {
    let mut found = vec![];
    let mut at = 0;
    while at < lines.len() {
        let (from, line) = (at, lines[at].as_str());
        at += 1;
        if line.trim().is_empty() {
            continue;
        }
        let block = if fenced(line) {
            let mark = &line[..3];
            while at < lines.len() && !lines[at].starts_with(mark) {
                at += 1;
            }
            at += 1;
            Block::Other(String::new())
        } else if let Some((level, text)) = heading(line) {
            Block::Heading(level, text.to_owned())
        } else if line.contains('|') && lines.get(at).is_some_and(|next| ruled(next)) {
            at += 1;
            let first = at;
            while lines.get(at).is_some_and(|row| row.contains('|')) {
                at += 1;
            }
            Block::Table((first..at).collect())
        } else {
            let plain = !item(line) && !line.starts_with('>');
            let goes = |next: &String| {
                let stops = fenced(next) || heading(next).is_some();
                let turns = plain && (item(next) || next.starts_with('>'));
                !next.trim().is_empty() && !stops && !turns
            };
            while lines.get(at).is_some_and(goes) {
                at += 1;
            }
            let text = lines[from..at].join("\n");
            if plain {
                Block::Text(text)
            } else {
                Block::Other(text)
            }
        };
        found.push((from..at.min(lines.len()), block));
    }
    found
}

fn marked(ids: &mut HashSet<String>, text: &str) -> String {
    let mut id = slugged(text);
    if id.is_empty() {
        id = "part".into();
    }
    while !ids.insert(id.clone()) {
        id.push_str("-2");
    }
    id
}

fn copied(mut lines: Vec<String>) -> Vec<String> {
    let (mut inside, mut plan, mut notes) = (false, None, vec![]);
    for line in &mut lines {
        if !fenced(line) {
            let start = line.trim_start();
            let typed = plan.as_deref() == Some("ts")
                || plan.as_deref() == Some("js")
                    && (start.starts_with("/*") || start.starts_with('*'));
            let mark = if typed { "  | " } else { " | " };
            if plan.is_some()
                && let Some((code, note)) = line.split_once(mark)
                && !code.trim().is_empty()
            {
                notes.push(format!("- `{}`: {}", code.trim(), note.trim()));
                *line = code.trim_end().to_owned();
            }
            continue;
        }
        inside = !inside;
        if inside {
            let mark = line[..3].to_owned();
            let mut words = line[3..].split_whitespace();
            let first = words.next().unwrap_or_default();
            let kind = words.next().filter(|_| first == "plan").unwrap_or(first);
            plan = (first == "plan" && kind != "files").then(|| kind.to_owned());
            *line = format!("{mark}{}", if kind == "files" { "text" } else { kind });
        } else {
            plan = None;
            if !notes.is_empty() {
                *line = format!("{line}\n\nAbout these lines:\n{}", notes.join("\n"));
                notes.clear();
            }
        }
    }
    lines
}

fn read(slug: &str, source: &str, chapter: Option<&str>, entries: &mut Vec<Entry>) -> Page {
    let lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let blocks = blocks(&lines);
    let end = |at: usize, least: usize| {
        let mut later = blocks[at + 1..].iter();
        let next =
            later.find(|(_, block)| matches!(block, Block::Heading(level, _) if *level <= least));
        next.map_or(lines.len(), |(range, _)| range.start)
    };
    let told = |at: usize| {
        let texts = blocks[at + 1..]
            .iter()
            .take_while(|(_, block)| !matches!(block, Block::Heading(..)));
        let texts = texts.filter_map(|(_, block)| match block {
            Block::Text(text) | Block::Other(text) if !text.is_empty() => {
                Some(words(&inline(text)))
            }
            _ => None,
        });
        let mut texts = texts.collect::<Vec<_>>().into_iter();
        (
            texts.next().unwrap_or_default(),
            texts.collect::<Vec<_>>().join(" "),
        )
    };
    let title = match &blocks[0].1 {
        Block::Heading(1, title) => words(&inline(title)),
        _ => slug.to_owned(),
    };
    let title = match chapter {
        Some(name) => format!("{name} {}", title.to_lowercase()),
        None => title,
    };
    let mut ids = HashSet::new();
    let mut entry = |id, title, kind, (said, more), lines| {
        let page = slug.to_owned();
        entries.push(Entry {
            page,
            id,
            title,
            kind,
            said,
            more,
            lines,
        });
    };
    entry(None, title.clone(), Kind::Page, told(0), 0..lines.len());
    if slug == FRONT {
        return Page {
            title,
            lines: copied(lines),
        };
    }
    let mut tables = Vec::new();
    let mut record = None;
    for (at, (range, block)) in blocks.iter().enumerate().skip(1) {
        if let Block::Table(rows) = block {
            tables.push((range, rows, record.clone()));
        }
        let Block::Heading(level, text) = block else {
            continue;
        };
        let parts = inline(text);
        if *level != 2 && matches!(parts[0], Part::Link(_)) {
            record = None;
            continue;
        }
        let said = words(&parts);
        let named = *level != 2 && (CALL.is_match(&said) || NAME.is_match(&said));
        record = (named && NAME.is_match(&said)).then(|| format!("{said}."));
        let id = marked(&mut ids, if named { key(&said) } else { &said });
        let kind = if named { Kind::Name } else { Kind::Part };
        entry(
            Some(id),
            said,
            kind,
            told(at),
            range.start..end(at, (*level).max(2)),
        );
    }
    let mut ahead = true;
    for (at, (range, block)) in blocks.iter().enumerate().skip(1) {
        match block {
            Block::Heading(level, _) => ahead = *level == 2,
            Block::Text(text) if ahead && at > 1 => {
                let parts = inline(text);
                for part in &parts {
                    if let Part::Strong(inner) = part {
                        let said = words(inner);
                        let id = marked(&mut ids, &said);
                        let told = (words(&parts), String::new());
                        entry(Some(id), said, Kind::Part, told, range.clone());
                    }
                }
            }
            _ => {}
        }
    }
    for (range, rows, record) in tables {
        let head = cells(&lines[range.start]);
        let column = head.first().map(|cell| words(cell));
        let owner = match (column.as_deref(), record.as_deref()) {
            (Some("Function" | "Type"), _) => "",
            (Some("Method"), _) => ".",
            (Some("Field"), Some(owner)) => owner,
            _ => continue,
        };
        for &row in rows {
            let cells = cells(&lines[row]);
            let signs = cells[0].iter().filter(|part| {
                !matches!(part, Part::Plain(text) if text.chars().all(|c| c == ',' || c.is_whitespace()))
            });
            let sign = |part: &Part| match part {
                Part::Code(text) if CALL.is_match(text) || NAME.is_match(text) => {
                    let owner = if text.starts_with(owner) { "" } else { owner };
                    Some(format!("{owner}{text}"))
                }
                _ => None,
            };
            let signs: Option<Vec<_>> = signs.map(sign).collect();
            if let Some(signs) = signs.filter(|signs| !signs.is_empty()) {
                let id = marked(&mut ids, key(&signs[0]));
                let said = cells.get(1).map(|cell| words(cell)).unwrap_or_default();
                entry(
                    Some(id),
                    signs.join(", "),
                    Kind::Name,
                    (said, String::new()),
                    row..row + 1,
                );
            }
        }
    }
    Page {
        title,
        lines: copied(lines),
    }
}

impl Entry {
    fn link(&self) -> String {
        link_to(&self.page, self.id.as_deref())
    }

    fn mark(&self) -> String {
        let id = self.id.as_ref().map(|id| format!("#{id}"));
        format!("{}{}", self.page, id.unwrap_or_default())
    }
}

fn link_to(page: &str, id: Option<&str>) -> String {
    match id {
        _ if page == FRONT => SITE.to_owned(),
        Some(id) => format!("{SITE}#{page}/{id}"),
        None => format!("{SITE}#{page}"),
    }
}

const PLAIN: &str = " a an the is are was were be been am do does did how what which who when where why can could should would will i my me we our you your it its this that these those to of in on at by for with from and or as if so then than there here into onto out up off about over under not no one some any all get gets got have has had want need like let make makes made use uses using way work works thing things something ";

fn split(text: &str) -> Vec<String> {
    let mut found = vec![String::new()];
    let mut before = ' ';
    for letter in text.chars() {
        let humps = letter.is_uppercase() && (before.is_lowercase() || before.is_ascii_digit());
        if humps || !letter.is_alphanumeric() {
            found.push(String::new());
        }
        if letter.is_alphanumeric() {
            found.last_mut().unwrap().extend(letter.to_lowercase());
        }
        before = letter;
    }
    found.retain(|word| !word.is_empty());
    found
}

fn stem(word: &str) -> &str {
    if word.chars().count() < 4 {
        return word;
    }
    let cut = |word: &'_ str, end: &str| {
        let short = word.strip_suffix(end)?;
        (short.chars().count() >= 3).then_some(short.len())
    };
    let mut long = word.len();
    if word.ends_with('s') && !word.ends_with("ss") {
        long -= 1;
    }
    for ends in [&["ing", "ed"][..], &["e"]] {
        long = ends
            .iter()
            .find_map(|end| cut(&word[..long], end))
            .unwrap_or(long);
    }
    &word[..long]
}

fn like(word: &str, other: &str) -> f32 {
    if word == other {
        1.
    } else if stem(word) == stem(other) {
        0.9
    } else if word.len() > 1 && other.starts_with(word) {
        0.35 + 0.4 * word.len() as f32 / other.len() as f32
    } else {
        0.
    }
}

impl Book {
    fn open() -> Self {
        let file = |name: &str| {
            let file = Files::get(name).expect("a page of the docs");
            String::from_utf8(file.data.into_owned()).expect("text")
        };
        let front = file("index.md");
        let link = Regex::new(r"^- \[[^\]]+\]\((\w+)\.md\)").unwrap();
        let listed = front.lines().filter_map(|line| {
            if let Some((2, name)) = heading(line) {
                return Some((format!("{}_intro", slugged(name)), Some(name)));
            }
            Some((link.captures(line)?[1].to_owned(), None))
        });
        let mut order = vec![];
        let mut entries = vec![];
        let mut pages = HashMap::new();
        for (slug, chapter) in std::iter::once((FRONT.to_owned(), None)).chain(listed) {
            let page = read(&slug, &file(&format!("{slug}.md")), chapter, &mut entries);
            pages.insert(slug.clone(), page);
            order.push(slug);
        }
        let more: HashMap<String, String> =
            serde_json::from_str(&file("words.json")).expect("words for the search");
        for entry in &mut entries {
            let mark = entry.mark().replacen('#', ".md#", 1);
            let mark = if entry.id.is_none() {
                format!("{mark}.md")
            } else {
                mark
            };
            let own = names(&entry.title).filter(|_| entry.kind == Kind::Name);
            let meant = own.chain([mark.as_str()]).filter_map(|name| more.get(name));
            let meant: Vec<_> = meant.map(String::as_str).collect();
            entry.more = format!("{} {}", entry.more, meant.join(" ").repeat(4));
        }
        Self {
            order,
            pages,
            entries,
        }
    }

    fn ranked(&self, asked: &str) -> Vec<&Entry> {
        let whole = key(asked.trim()).to_lowercase();
        let said = split(asked);
        let telling: Vec<_> = said
            .iter()
            .filter(|word| !PLAIN.contains(&format!(" {word} ")))
            .collect();
        let telling = if telling.is_empty() {
            said.iter().collect()
        } else {
            telling
        };
        let fields: Vec<_> = self
            .entries
            .iter()
            .map(|entry| {
                let page = if entry.kind == Kind::Page {
                    ""
                } else {
                    &self.pages[&entry.page].title
                };
                [
                    (&*entry.title, 7.),
                    (page, 1.6),
                    (&*entry.said, 1.5),
                    (&*entry.more, 1.2),
                ]
                .map(|(text, weight)| (split(text), weight))
            })
            .collect();
        let mut points = vec![0.; self.entries.len()];
        let mut shares = vec![0.; self.entries.len()];
        let mut full = 0.;
        for word in telling {
            let best = |fields: &[(Vec<String>, f32); 4]| {
                let best = fields.iter().map(|(words, weight)| {
                    let most = words
                        .iter()
                        .map(|other| like(word, other))
                        .fold(0., f32::max);
                    weight * most
                });
                best.fold(0., f32::max)
            };
            let found: Vec<_> = fields.iter().map(best).collect();
            let held = found.iter().filter(|point| **point > 0.).count();
            let rare = (1. + found.len() as f32 / (1. + held as f32)).ln();
            full += rare;
            for (at, point) in found
                .into_iter()
                .enumerate()
                .filter(|(_, point)| *point > 0.)
            {
                points[at] += rare * point;
                shares[at] += rare;
            }
        }
        let mut found: Vec<_> = self
            .entries
            .iter()
            .zip(points.iter().zip(shares))
            .map(|(entry, (point, share))| {
                let title = entry.title.to_lowercase();
                let mut own = names(&title);
                let exact = title == whole
                    || own.any(|name| name == whole || name.rsplit('.').next() == Some(&whole));
                (
                    point * (share / f32::max(full, 0.01)).powf(1.5)
                        + if exact { 200. } else { 0. },
                    entry,
                )
            })
            .filter(|(point, _)| *point > 0.)
            .collect();
        found.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        let least = found.first().map_or(0., |(most, _)| 0.15 * most.min(40.));
        let found = found.into_iter().filter(|(point, _)| *point > least);
        found.map(|(_, entry)| entry).take(HITS).collect()
    }

    fn told(&self, entry: &Entry) -> String {
        let lines = &self.pages[&entry.page].lines;
        let heads = self
            .entries
            .iter()
            .filter(|other| other.page == entry.page && other.id.is_some());
        let heads = heads.filter(|other| lines[other.lines.start].starts_with('#'));
        let heads: HashMap<_, _> = heads.map(|head| (head.lines.start, head)).collect();
        let row = lines[entry.lines.start].contains('|') && entry.lines.len() == 1;
        let head = (0..entry.lines.start).rev().find(|at| ruled(&lines[*at]));
        let before = head.filter(|_| row).map(|at| at - 1..at + 1);
        let mut told = vec![];
        for at in before.into_iter().flatten().chain(entry.lines.clone()) {
            told.push(match heads.get(&at) {
                Some(head) => format!("{}  <{}>", lines[at], head.link()),
                None => lines[at].clone(),
            });
        }
        let link = entry.link();
        format!(
            "{} {link}\n\n{}",
            self.pages[&entry.page].title,
            told.join("\n").trim()
        )
    }

    fn at(&self, wanted: &str) -> Result<&Entry, String> {
        let bare = wanted
            .trim()
            .trim_start_matches(SITE)
            .trim_start_matches('#');
        let (page, id) = bare.split_once(['#', '/']).unwrap_or((bare, ""));
        let page = page.trim_end_matches(".md");
        let page = if ["", "top"].contains(&page) {
            FRONT
        } else {
            page
        };
        let mut own = self
            .entries
            .iter()
            .filter(|entry| entry.page == page)
            .peekable();
        if own.peek().is_none() {
            let pages = self.order.join(", ");
            return Err(format!("There is no page {page}. The pages are {pages}."));
        }
        let ids: Vec<_> = own
            .clone()
            .filter_map(|entry| entry.id.as_deref())
            .collect();
        let found = own.find(|entry| entry.id.as_deref().unwrap_or_default() == id);
        found.ok_or_else(|| {
            format!(
                "The page {page} has no part {id}. It has {}.",
                ids.join(", ")
            )
        })
    }
}

pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "search": {"type": "string", "description": "Words or a name in code, e.g. \"run once per item\" or \"optional\""},
            "read": {"type": "string", "description": "A page or a part of one, e.g. \"ports\", \"ports#inputs\" or its link"}
        },
        "additionalProperties": false
    })
}

pub const TOLD: &str = "Use `find` first for nodes to connect. These pages explain project layout and, for a missing operation, how to write a node in JavaScript, TypeScript or WGSL. Give `search` for the best part in full and links to others, `read` for a whole page or part, neither for the list of pages. Give the link that accompanies each part as a reference. For a specific node, look it up in the library or inspect its card for its actual fields and ports. For compiled classes, the execute row types declare the ports. The outer arrays are batches. A cable may carry a union if at least one member fits. Other rows give a warning.";

pub fn answer(with: &Value) -> Result<String, String> {
    let given = |key: &str| {
        let text = with.get(key).and_then(Value::as_str).map(str::trim);
        text.filter(|text| !text.is_empty())
    };
    if let Some(wanted) = given("read") {
        if given("search").is_some() {
            return Err("Give `search` or `read`, not both.".into());
        }
        return BOOK.at(wanted).map(|entry| BOOK.told(entry));
    }
    let Some(asked) = given("search") else {
        return Ok(BOOK.told(BOOK.at(FRONT)?));
    };
    let found = BOOK.ranked(asked);
    let [best, others @ ..] = &*found else {
        return Err(format!(
            "The docs say nothing about “{asked}”. Call docs without arguments for the list of pages."
        ));
    };
    let others = others.iter().map(|entry| {
        let mut said: String = entry.said.chars().take(TELLS).collect();
        if said.len() < entry.said.len() {
            said.push('…');
        }
        format!(
            "- {} ({}): {said} <{}>",
            entry.title,
            BOOK.pages[&entry.page].title,
            entry.link()
        )
    });
    let others: Vec<_> = others.collect();
    let mut told = BOOK.told(best);
    if !others.is_empty() {
        told.push_str(&format!("\n\nAlso found:\n{}", others.join("\n")));
    }
    Ok(told)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Stdio;

    #[test]
    fn code_can_be_copied_without_the_notes_beside_it() {
        let page = BOOK.pages["workspace"].lines.join("\n");
        let code = page.split("```json\n").nth(1).unwrap();
        let (code, notes) = code.split_once("\n```").unwrap();
        serde_json::from_str::<Value>(code).unwrap();
        assert!(notes.contains("- `\"amount\": {`: Node id"));
    }

    #[test]
    fn typed_examples_keep_the_union_in_the_code() {
        let code = copied(vec![
            "```plan ts drawn".into(),
            "  value: number | null;  | Amount".into(),
            "```".into(),
        ]);
        assert_eq!(
            names("Range<Min, Max>, Several<T>").collect::<Vec<_>>(),
            ["Range", "Several"]
        );
        assert_eq!(code[0], "```ts");
        assert_eq!(code[1], "  value: number | null;");
        assert!(code[2].ends_with("`value: number | null;`: Amount"));
    }

    #[test]
    fn links_lead_to_the_parts_the_website_has() {
        let script = "import { pages } from './docs/pages.js';
            const sites = [...pages()].map(([slug, { ids }]) => [slug, slug === 'index' ? [] : [...ids].sort()]);
            console.log(JSON.stringify(Object.fromEntries(sites)));";
        let mut website = gemma::bun_command();
        let website = website
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args(["-e", script])
            .stderr(Stdio::inherit())
            .output();
        let website: HashMap<String, Vec<String>> =
            serde_json::from_slice(&website.unwrap().stdout).unwrap();
        let mut own: HashMap<String, Vec<String>> = HashMap::new();
        for entry in &BOOK.entries {
            own.entry(entry.page.clone())
                .or_default()
                .extend(entry.id.clone());
        }
        own.values_mut().for_each(|ids| ids.sort());
        assert_eq!(own, website);
        for entry in &BOOK.entries {
            assert!(
                std::ptr::eq(BOOK.at(&entry.link()).unwrap(), entry),
                "{}",
                entry.link()
            );
        }
    }
}
