use gemma::Config;
use indexmap::IndexMap;
use std::cmp::Reverse;

const TAG: f32 = 0.8;
const CHOICE: f32 = 0.7;
const ABOUT: f32 = 0.5;
const ASIDE: f32 = 0.3;
const MADE: f32 = 0.9;
const LONGER: f32 = 0.8;
const ALIKE: f32 = 0.5;
const CLOSE: f32 = 0.5;
const SURE: f32 = 0.4;

pub type Rank = (
    [bool; 4],
    bool,
    Reverse<u32>,
    [bool; 2],
    (bool, usize),
    bool,
);

type Pairs = Vec<(char, char)>;

pub struct Search {
    words: Vec<String>,
    joined: String,
    phrase: String,
}

#[derive(Default)]
pub struct Told<'a> {
    pub name: &'a str,
    pub tags: &'a [String],
    pub about: &'a str,
    pub shelf: String,
    pub stem: &'a str,
    pub choices: Vec<&'a str>,
    pub aside: Vec<&'a str>,
    pub fits: bool,
    pub turned: bool,
    pub made: bool,
    pub yields: bool,
}

pub struct Ranked {
    pub places: Vec<Option<Rank>>,
    pub fits: bool,
    pub sure: bool,
}

fn parts(text: &str) -> impl Iterator<Item = &str> {
    let parts = text.split(|c: char| !c.is_alphanumeric());
    parts.filter(|part| !part.is_empty())
}

pub fn words(text: &str) -> Vec<String> {
    parts(&text.to_lowercase()).map(str::to_owned).collect()
}

fn signs(text: &str) -> Vec<String> {
    let words = words(text);
    if !words.is_empty() {
        return words;
    }
    text.split_whitespace().map(str::to_lowercase).collect()
}

fn key(text: &str, joined: bool) -> String {
    let kept = |c: &char| !matches!(c, '-' | '_') && !(joined && c.is_whitespace());
    let key = text.chars().filter(kept).flat_map(char::to_lowercase);
    let key: String = key.collect();
    if key.trim().is_empty() {
        text.to_lowercase()
    } else {
        key
    }
}

fn pairs(word: &str) -> Pairs {
    let letters: Vec<_> = [' '].into_iter().chain(word.chars()).collect();
    let apart = |by: usize| letters.iter().zip(letters.iter().skip(by));
    let pairs = apart(1).chain(apart(2)).map(|(a, b)| (*a, *b));
    let mut pairs: Pairs = pairs.collect();
    pairs.sort_unstable();
    pairs.dedup();
    pairs
}

fn alike(a: &Pairs, b: &Pairs) -> f32 {
    let shared = a.iter().filter(|pair| b.binary_search(pair).is_ok());
    let alike = shared.count() as f32 / a.len().max(b.len()) as f32;
    if alike < ALIKE { 0. } else { alike * alike }
}

fn fits(word: &str, token: &str) -> f32 {
    let length = |text: &str| text.chars().count() as f32;
    let fits = |short, long| (1. + length(short) / length(long)) / 2.;
    if token.starts_with(word) {
        fits(word, token)
    } else if word.starts_with(token) && token.len() > 3 {
        fits(token, word) * LONGER
    } else {
        0.
    }
}

impl Told<'_> {
    fn each(&self, near: bool, mut see: impl FnMut(&str, f32)) {
        let worth = if self.made { MADE } else { 1. };
        let tags = self.tags.iter().map(|tag| (&**tag, TAG));
        let named = [(self.name, 1.)].into_iter().chain(tags);
        for (text, own) in named.clone() {
            see(&key(text, true), own * worth);
        }
        let aside = self.aside.iter().chain(&self.choices).copied();
        let aside = aside.chain([&*self.shelf, self.stem]);
        let aside = aside.filter(|_| !near).map(|text| (text, ASIDE));
        for (text, own) in named.chain([(self.about, ABOUT)]).chain(aside) {
            for word in parts(&text.to_lowercase()) {
                see(word, own * worth);
            }
        }
    }
}

impl Search {
    pub fn new(text: &str) -> Self {
        let text = text.trim();
        let mut words = vec![];
        for word in signs(text) {
            if !words.contains(&word) {
                words.push(word);
            }
        }
        Self {
            words,
            joined: key(text, true),
            phrase: key(text, false),
        }
    }

    pub fn blank(&self) -> bool {
        self.words.is_empty()
    }

    pub fn names(&self, name: &str) -> bool {
        key(name, true) == self.joined
    }

    pub fn within(&self, name: &str) -> bool {
        let name = words(name);
        self.words.iter().all(|word| name.contains(word))
    }

    pub fn chosen(&self, name: &str, choices: &IndexMap<String, Config>) -> Config {
        if self.names(name) {
            return Config::default();
        }
        let count = self.words.len();
        let ends = (0..count).flat_map(|from| (from + 1..=count).map(move |to| from..to));
        let runs: Vec<_> = ends.map(|run| self.words[run].concat()).collect();
        let whole = self.words.concat();
        let named = |choice: &str| {
            let choice = signs(choice).concat();
            let begun = whole.len() > 2 && choice.starts_with(&whole);
            let known = begun || runs.contains(&choice);
            let shared = choice.len().min(whole.len());
            known.then_some((shared, !begun || whole == choice))
        };
        let known = choices.iter();
        let known = known.filter_map(|(choice, config)| Some((named(choice)?, config)));
        let mut known: Vec<_> = known.collect();
        known.sort_by_key(|(worth, _)| Reverse(*worth));
        let mut chosen = Config::default();
        for (key, value) in known.into_iter().flat_map(|(_, config)| config) {
            chosen.entry(key.clone()).or_insert_with(|| value.clone());
        }
        chosen
    }

    pub fn rank(&self, offers: &[Told]) -> Ranked {
        let count = self.words.len();
        let mut hits = vec![0_f32; count * offers.len()];
        let mut missing = vec![true; count];
        for (told, hits) in offers.iter().zip(hits.chunks_mut(count)) {
            told.each(false, |token, worth| {
                for (at, word) in self.words.iter().enumerate() {
                    hits[at] = hits[at].max(fits(word, token) * worth);
                    missing[at] &= !token.starts_with(word.as_str());
                }
            });
            if told.choices.iter().any(|choice| self.names(choice)) {
                hits.iter_mut().for_each(|hit| *hit = hit.max(CHOICE));
            }
        }
        let missing = (0..count).filter(|at| missing[*at]);
        let missing: Vec<_> = missing.map(|at| (at, pairs(&self.words[at]))).collect();
        if !missing.is_empty() {
            for (told, hits) in offers.iter().zip(hits.chunks_mut(count)) {
                told.each(true, |token, worth| {
                    let token = pairs(token);
                    for (at, word) in &missing {
                        hits[*at] = hits[*at].max(alike(word, &token) * worth);
                    }
                });
            }
        }
        let rare = |at: usize| {
            let hits = hits.iter().skip(at).step_by(count);
            let few = hits.filter(|hit| **hit > 0.).count().max(1);
            (1. + offers.len() as f32 / few as f32).ln()
        };
        let rare: Vec<_> = (0..count).map(rare).collect();
        let whole: f32 = rare.iter().sum();
        let score = |hits: &[f32]| hits.iter().zip(&rare).map(|(a, b)| a * b).sum::<f32>() / whole;
        let scores: Vec<_> = hits.chunks(count).map(score).collect();
        let place = |(told, score): (&Told, &f32)| self.place(told, *score);
        let places: Vec<_> = offers.iter().zip(&scores).map(place).collect();
        let sure = |at: &usize| {
            let mut hits = hits[at * count..][..count].iter();
            scores[*at] >= SURE || missing.is_empty() && hits.all(|hit| *hit > 0.)
        };
        let first = |all: bool| {
            let known = (0..offers.len()).filter(|at| scores[*at] > 0.);
            let known = known.filter(|at| all || offers[*at].fits);
            known.min_by_key(|at| places[*at])
        };
        let own = first(false);
        let best = own.filter(sure).or(first(true).filter(sure)).or(own);
        let fits = best.is_none_or(|at| offers[at].fits);
        let least = best.map_or(0., |at| scores[at] * CLOSE);
        let kept = |at: usize| {
            let kept = scores[at] > least || places[at].0.contains(&false);
            (kept && offers[at].fits == fits).then_some(places[at])
        };
        Ranked {
            places: (0..offers.len()).map(kept).collect(),
            fits,
            sure: best.as_ref().is_some_and(sure),
        }
    }

    fn tagged(&self, tags: &[String]) -> (bool, usize) {
        let keys = || tags.iter().map(|tag| key(tag, true));
        let whole = keys().position(|tag| tag == self.joined);
        let start = || keys().position(|tag| tag.starts_with(&self.joined));
        let place = whole.or_else(start).unwrap_or(usize::MAX);
        (whole.is_none(), place)
    }

    fn strange(&self, told: &Told) -> [bool; 4] {
        let stem = key(told.stem, true);
        let (package, id) = crate::editor::sources::split(&stem);
        let (other, place) = self.tagged(told.tags);
        [
            told.yields || !self.names(told.name),
            !self.names(&told.shelf) && package != self.joined,
            told.yields || id != self.joined,
            other || place > 0 && self.words.len() < 2,
        ]
    }

    fn place(&self, told: &Told, score: f32) -> Rank {
        let name = key(told.name, true);
        let apart = [
            told.yields || !name.starts_with(&self.joined),
            told.yields || !name.contains(&self.joined),
        ];
        let told_of = !told.made && key(told.about, false).contains(&self.phrase);
        let score = Reverse((score * 1000.) as u32);
        (
            self.strange(told),
            told.turned,
            score,
            apart,
            self.tagged(told.tags),
            !told_of,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rare_words_of_a_name_weigh_more_than_all_words_in_the_ports() {
        let tags = ["lines", "network"].map(str::to_owned);
        let connect = Told {
            name: "Connect",
            tags: &tags,
            fits: true,
            ..Told::default()
        };
        let bodies = Told {
            name: "Rigid Bodies",
            aside: vec!["Dots or lines", "A cone that is connected with it"],
            ..Told::default()
        };
        let others = ["Blur", "Mix", "Path"].map(|name| Told {
            name,
            choices: vec!["≤"],
            fits: true,
            ..Told::default()
        });
        let offers: Vec<_> = [bodies, connect].into_iter().chain(others).collect();
        let first = |text: &str| {
            let ranked = Search::new(text).rank(&offers);
            let named = offers.iter().zip(ranked.places);
            let named = named.filter_map(|(told, place)| Some((place?, told.name)));
            let first = named.min().map_or("", |(_, name)| name);
            (first, ranked.fits, ranked.sure)
        };
        assert_eq!(first("connect dots with lines").0, "Connect");
        assert_eq!(first("dots"), ("Rigid Bodies", false, true));
        assert_eq!(first("conect"), ("Connect", true, true));
        assert_eq!(first("a kettle with a path"), ("Path", true, false));
        assert_eq!(first("≤"), ("Blur", true, true));
        assert_eq!(first("ß"), ("", true, false));
    }

    #[test]
    fn a_word_names_a_choice() {
        let modes = ["Color", "Color Burn", "OR", "<"];
        let modes = modes.map(|mode| {
            (
                mode.to_owned(),
                Config::from([("mode".into(), mode.into())]),
            )
        });
        let modes = modes.into_iter().collect();
        for (text, mode) in [
            ("color", Some("Color")),
            ("Match Color", None),
            ("match-color", None),
            ("a color burn", Some("Color Burn")),
            ("color bu", Some("Color Burn")),
            ("bright col", None),
            ("or", Some("OR")),
            ("<", Some("<")),
        ] {
            let chosen = Search::new(text).chosen("Match Color", &modes);
            assert_eq!(chosen.get("mode").and_then(|mode| mode.as_str()), mode);
        }
    }
}
