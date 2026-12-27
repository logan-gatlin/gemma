use std::ops::Range;

const CLOCK: [i128; 7] = [1, 10, 60, 600, 3600, 36000, 360_000];
const FINEST: i32 = 9;

pub(super) struct Digits<'a> {
    text: &'a str,
    start: usize,
    point: usize,
    clock: bool,
}

impl<'a> Digits<'a> {
    pub fn of(text: &'a str) -> Option<Self> {
        let start = usize::from(text.starts_with(['-', '+']));
        let body = &text[start..];
        let point = body.find('.').unwrap_or(body.len());
        let (whole, fraction) = (&body[..point], body[point..].trim_start_matches('.'));
        let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
        let groups: Vec<_> = whole.split(':').collect();
        let clock = groups.len() > 1;
        let fits = groups.iter().all(|part| !part.is_empty() && digits(part))
            && groups[1..].iter().all(|part| part.len() == 2)
            && groups.len() < 4
            && whole.len() < if clock { 10 } else { 21 }
            && whole.len() + fraction.len() <= 35
            && digits(fraction);
        fits.then_some(Self {
            text,
            start,
            point: start + point,
            clock,
        })
    }

    pub fn start(&self) -> usize {
        self.start
    }

    fn decimals(&self) -> usize {
        self.text.len().saturating_sub(self.point + 1)
    }

    fn whole(&self) -> i32 {
        let digits = self.text[self.start..self.point].bytes();
        digits.filter(u8::is_ascii_digit).count() as i32
    }

    pub fn range(&self) -> (i32, i32) {
        let most = if self.clock {
            CLOCK.len() as i32 - 1
        } else {
            18
        };
        let places = self.decimals() as i32;
        let least = if places < FINEST { places + 1 } else { places };
        (-least, self.whole().min(most))
    }

    pub fn seat(&self, place: i32) -> Option<Range<usize>> {
        let at = if place < 0 {
            self.point + place.unsigned_abs() as usize
        } else {
            let digits = self.text[self.start..self.point].char_indices().rev();
            let mut digits = digits.filter(|(_, c)| c.is_ascii_digit());
            self.start + digits.nth(place as usize)?.0
        };
        (at < self.text.len()).then_some(at..at + 1)
    }

    pub fn turned(&self, place: i32, by: i64) -> String {
        let kept = self.decimals().max(place.min(0).unsigned_abs() as usize);
        let one = 10_i128.pow(kept as u32);
        let worth = |place: i32| match usize::try_from(place) {
            Err(_) => 10_i128.pow((kept as i32 + place) as u32),
            Ok(place) if self.clock => CLOCK[place.min(CLOCK.len() - 1)] * one,
            Ok(place) => 10_i128.pow(place as u32) * one,
        };
        let (from, to) = (-(self.decimals() as i32), self.whole());
        let sum: i128 = (from..to)
            .filter_map(|place| {
                let digit = self.text[self.seat(place)?].parse::<i128>().ok()?;
                Some(digit * worth(place))
            })
            .sum();
        let sign = if self.text.starts_with('-') { -1 } else { 1 };
        let sum = sign * sum + i128::from(by) * worth(place);
        let (whole, rest) = (sum.abs() / one, sum.abs() % one);
        let whole = match (self.clock, whole / 3600, whole / 60 % 60, whole % 60) {
            (false, ..) => whole.to_string(),
            (_, 0, minutes, seconds) => format!("{minutes}:{seconds:02}"),
            (_, hours, minutes, seconds) => format!("{hours}:{minutes:02}:{seconds:02}"),
        };
        let sign = if sum < 0 { "-" } else { "" };
        if kept == 0 {
            format!("{sign}{whole}")
        } else {
            format!("{sign}{whole}.{rest:0kept$}")
        }
    }
}

pub(super) fn same(a: &str, b: &str) -> bool {
    let bare = |text: &str| {
        let text = text.strip_prefix('+').unwrap_or(text);
        if text.contains('.') && !text.contains(['e', 'E']) {
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            text.to_owned()
        }
    };
    bare(a) == bare(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_digit_carries_and_goes_through_zero() {
        for (text, place, by, turned) in [
            ("199", 0, 1, "200"),
            ("12.5", -1, 5, "13.0"),
            ("12.5", -2, 1, "12.51"),
            ("5", 1, -1, "-5"),
            ("-0.5", 0, 1, "0.5"),
            ("100", 1, -1, "90"),
            ("5", -1, -1, "4.9"),
            ("0:59", 0, 1, "1:00"),
            ("59:30.5", 3, 1, "1:09:30.5"),
            ("1:00:00", 0, -1, "59:59"),
        ] {
            assert_eq!(
                Digits::of(text).unwrap().turned(place, by),
                turned,
                "{text}"
            );
        }
        for text in ["", "1e9", "1:5", "—", "1.2.3"] {
            assert!(Digits::of(text).is_none(), "{text}");
        }
    }
}
