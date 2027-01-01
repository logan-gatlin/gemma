use super::*;
use gpui::{InteractiveText, UnderlineStyle};
use std::ops::Range;

#[derive(Clone)]
enum Link {
    Web(String),
    Card(String),
}

#[derive(Default)]
struct Paragraph {
    text: String,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    fonts: Vec<(Range<usize>, gpui::SharedString)>,
    links: Vec<(Range<usize>, Link)>,
}

struct Address {
    host: String,
    whole: String,
}

fn address(text: &str) -> Option<Address> {
    if text
        .chars()
        .any(|sign| sign.is_whitespace() || sign.is_control())
    {
        return None;
    }
    let url = url::Url::parse(text).ok()?;
    let web = matches!(url.scheme(), "https" | "http");
    let host = url.host_str().filter(|host| web && !host.is_empty())?;
    Some(Address {
        host: host.to_owned(),
        whole: url.to_string(),
    })
}

fn bare(text: &str) -> &str {
    let signs = |sign: char| sign.is_whitespace() || matches!(sign, '<' | '>' | '"' | '`');
    let mut url = &text[..text.find(signs).unwrap_or(text.len())];
    loop {
        let open = url.matches('(').count() < url.matches(')').count();
        url = match url.chars().next_back() {
            Some('.' | ',' | ';' | ':' | '!' | '?' | '*' | '\'' | ']') => &url[..url.len() - 1],
            Some(')') if open => &url[..url.len() - 1],
            _ => return url,
        };
    }
}

fn labelled(text: &str) -> Option<(&str, &str, &str)> {
    let (label, tail) = text.strip_prefix('[')?.split_once("](")?;
    let mut depth = 1;
    let end = tail.find(|sign| {
        depth += i32::from(sign == '(') - i32::from(sign == ')');
        depth == 0
    })?;
    Some((label, &tail[..end], &tail[end + 1..]))
}

fn strong(before: Option<char>, text: &str) -> Option<(&str, &str)> {
    let tail = text.strip_prefix("**")?;
    let tight = |sign: Option<char>| sign.is_some_and(|sign| !sign.is_whitespace() && sign != '*');
    let letter = |sign: Option<char>| sign.is_some_and(char::is_alphanumeric);
    if letter(before) || !tight(tail.chars().next()) {
        return None;
    }
    let (at, _) = tail.match_indices("**").find(|(at, _)| {
        tight(tail[..*at].chars().next_back()) && !letter(tail[at + 2..].chars().next())
    })?;
    Some((&tail[..at], &tail[at + 2..]))
}

impl Paragraph {
    fn span(&mut self, text: &str, code: bool, bold: bool, link: Option<Link>) {
        let from = self.text.len();
        self.text.push_str(text);
        let range = from..self.text.len();
        if range.is_empty() {
            return;
        }
        let mut style = HighlightStyle::default();
        if code {
            self.fonts.push((range.clone(), fonts::CODE.into()));
            style.background_color = Some(rgb(CREASE).into());
        } else if bold {
            self.fonts.push((range.clone(), fonts::TITLE.into()));
            style.font_weight = Some(FontWeight::BOLD);
        }
        if let Some(link) = link {
            style.color = Some(rgb(FOCUS).into());
            style.underline = Some(UnderlineStyle {
                thickness: px(1.),
                ..Default::default()
            });
            self.links.push((range.clone(), link));
        }
        if code || bold || style.underline.is_some() {
            self.highlights.push((range, style));
        }
    }

    fn line(&mut self, mut line: &str) {
        if let Some(body) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            self.text.push_str("•  ");
            line = body;
        }
        self.words(line, false);
    }

    fn words(&mut self, mut line: &str, bold: bool) {
        let mut before = None;
        while let Some(first) = line.chars().next() {
            let whole = line;
            if let Some((body, rest)) = strong(before, line).filter(|_| !bold) {
                self.words(body, true);
                line = rest;
            } else if let Some((body, rest)) =
                line.strip_prefix('`').and_then(|tail| tail.split_once('`'))
            {
                self.span(body, true, false, None);
                line = rest;
            } else if let Some((name, rest)) = line
                .strip_prefix("[[")
                .and_then(|tail| tail.split_once("]]"))
            {
                self.span(name, false, bold, Some(Link::Card(name.into())));
                line = rest;
            } else if let Some((label, to, rest)) = labelled(line)
                && let Some(goal) = address(to)
            {
                let link = Link::Web(goal.whole.clone());
                let names = label.contains('.') && !label.contains(char::is_whitespace);
                let shown = match address(label) {
                    Some(own) if own.whole == goal.whole => label.to_owned(),
                    _ if names => format!("{label} ({})", goal.whole),
                    _ => format!("{label} ({})", goal.host),
                };
                self.span(&shown, false, bold, Some(link));
                line = rest;
            } else if (line.starts_with("https://") || line.starts_with("http://"))
                && let Some(goal) = address(bare(line))
            {
                let url = bare(line);
                let shown = match url.contains(&goal.host) {
                    true => url.to_owned(),
                    false => goal.whole.clone(),
                };
                self.span(&shown, false, bold, Some(Link::Web(goal.whole)));
                line = &line[url.len()..];
            } else {
                let stars = line.len() - line.trim_start_matches('*').len();
                let length = first.len_utf8().max(stars);
                self.span(&line[..length], false, bold, None);
                line = &line[length..];
            }
            before = whole[..whole.len() - line.len()].chars().next_back();
        }
    }
}

fn hidden(sign: char) -> bool {
    matches!(sign, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

pub(super) fn formatted(text: &str, id: Id, cx: &Context<Tabs>) -> InteractiveText {
    let text = text.replace(hidden, "");
    let mut p = Paragraph::default();
    let mut code = false;
    for line in text.lines() {
        if line.starts_with("```") {
            code = !code;
            continue;
        }
        if !p.text.is_empty() {
            p.text.push('\n');
        }
        if code {
            p.span(line, true, false, None)
        } else {
            p.line(line)
        }
    }
    let styled = StyledText::new(p.text)
        .with_highlights(p.highlights)
        .with_font_family_overrides(p.fonts);
    let goals = p.links.clone();
    let (ranges, links): (Vec<_>, Vec<_>) = p.links.into_iter().unzip();
    let tabs = cx.weak_entity();
    InteractiveText::new(("reply", id as usize), styled)
        .on_click(ranges, move |i, window, cx| match &links[i] {
            Link::Web(url) => cx.open_url(url),
            Link::Card(name) => {
                let _ = tabs.update(cx, |tabs, cx| tabs.visit_card(name, None, window, cx));
            }
        })
        .tooltip(move |at, _, cx| {
            let goal = goals.iter().find(|(range, _)| range.contains(&at))?;
            match &goal.1 {
                Link::Web(url) => Some(tip_of(url.clone(), cx)),
                Link::Card(_) => None,
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (String, Vec<(String, String)>, usize) {
        let mut p = Paragraph::default();
        p.line(text);
        let links = p.links.iter().map(|(range, link)| {
            let goal = match link {
                Link::Web(goal) | Link::Card(goal) => goal.clone(),
            };
            (p.text[range.clone()].to_owned(), goal)
        });
        let links = links.collect();
        let bold = p.highlights.iter();
        let bold = bold
            .filter(|(_, style)| style.font_weight.is_some())
            .count();
        (p.text, links, bold)
    }

    #[test]
    fn a_link_shows_where_it_goes() {
        let one = |text: &str, shown: &str, goal: &str| {
            let (_, links, _) = read(text);
            assert_eq!(links, [(shown.to_owned(), goal.to_owned())], "{text}");
        };
        one(
            "[https://bank.example](https://evil.example)",
            "https://bank.example (https://evil.example/)",
            "https://evil.example/",
        );
        one(
            "[docs](https://b.example/x)",
            "docs (b.example)",
            "https://b.example/x",
        );
        one(
            "[docs](https://bank.example@evil.example)",
            "docs (evil.example)",
            "https://bank.example@evil.example/",
        );
        one(
            "(see https://a.example/Mix_(film))",
            "https://a.example/Mix_(film)",
            "https://a.example/Mix_(film)",
        );
        one(
            "[film](https://a.example/Mix_(film)).",
            "film (a.example)",
            "https://a.example/Mix_(film)",
        );
        one("**[[Mix]]**", "Mix", "Mix");
        assert_eq!(
            read("[open](file:///private) `[a](https://a.example)`").1,
            []
        );
    }

    #[test]
    fn stars_are_only_bold_around_words() {
        assert_eq!(read("2 ** 3 ** 4"), ("2 ** 3 ** 4".into(), vec![], 0));
        assert_eq!(read("2**3**4").0, "2**3**4");
        assert_eq!(read("a **b c** d").0, "a b c d");
        assert!(read("a **b c** d").2 > 0);
    }
}
