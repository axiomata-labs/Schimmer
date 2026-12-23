//! How numbers, days and times are written: by the region the system is set to, apart from the language — someone who
//! reads English in Germany writes 21.11.2026, 14:05 and 1.284,5 —, and by the owner's own settings where the system
//! keeps them (macOS: the 24-hour switch, the first day of the week, the separators; Linux: `LC_TIME` and
//! `LC_NUMERIC`). An app that keeps its own says so once with [`set`]. A part writes a figure, a share, a day and a
//! time through [`current`].

use std::sync::{Mutex, OnceLock};

use chrono::{Datelike, NaiveDate};

/// The order a day's parts are written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateOrder {
    /// 21.11.2026, 21/11/2026.
    DayMonthYear,
    /// 11/21/2026.
    MonthDayYear,
    /// 2026-11-21.
    YearMonthDay,
}

/// How the hours of a day are counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hours {
    /// 0 to 23: 14:05.
    TwentyFour,
    /// 1 to 12 with AM and PM: 2:05 PM.
    Twelve,
}

/// How numbers, days and times are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Formats {
    /// The mark between a number's whole part and its fraction: `,` in Germany, `.` in the United States.
    pub decimal: char,
    /// The mark between groups of three digits: `.` in Germany, `,` in the United States.
    pub group: char,
    /// Whether a space stands before a percent sign: "48 %" in German, "48%" in English.
    pub percent_gap: bool,
    /// The order of a day's parts, and the mark between them.
    pub order: DateOrder,
    pub date_mark: char,
    pub hours: Hours,
    /// Whether a week begins on Sunday, else on Monday.
    pub sunday_first: bool,
}

/// The least digits a whole part has before its groups are marked: 1.284, not 1284.
const GROUPED_FROM: usize = 4;
/// The most digits of a fraction a figure is written with when it is not told how many.
const FRACTION_MOST: usize = 6;
/// A space that does not break: between a figure and its percent sign, which must stand on one line.
const NO_BREAK: char = '\u{a0}';
/// A narrow space that does not break: the mark between groups of digits in France, Sweden or Poland.
const NARROW_NO_BREAK: char = '\u{202f}';
/// The minus sign, a dash of a digit's width — not the hyphen.
const MINUS: char = '\u{2212}';

/// Regions that write a fraction after a comma and group by a full stop.
const COMMA_AND_STOP: &[&str] = &[
    "DE", "AT", "NL", "BE", "ES", "IT", "DK", "BR", "ID", "TR", "PT", "AR", "CL", "CO", "GR", "RO",
    "SI", "HR", "RS", "VN",
];
/// Regions that write a fraction after a comma and group by a narrow space.
const COMMA_AND_SPACE: &[&str] = &[
    "FR", "SE", "NO", "FI", "PL", "CZ", "SK", "RU", "UA", "HU", "BG", "LT", "LV", "EE", "ZA",
];
/// Regions that group by an apostrophe.
const APOSTROPHE: &[&str] = &["CH", "LI"];
/// Languages that set a space before the percent sign.
const PERCENT_GAP: &[&str] = &[
    "de", "fr", "sv", "nb", "no", "fi", "da", "cs", "sk", "pl", "ru",
];
/// Regions that count the hours to twelve.
const TWELVE_HOURS: &[&str] = &["US", "CA", "AU", "NZ", "IN", "PH", "PK", "EG"];
/// Regions whose week begins on Sunday.
const SUNDAY_FIRST: &[&str] = &["US", "CA", "JP", "BR", "IL", "MX", "PH", "KR", "TW", "HK"];
/// Regions that write the month first, and those that write the year first.
const MONTH_FIRST: &[&str] = &["US", "PH"];
const YEAR_FIRST: &[(&str, char)] = &[
    ("SE", '-'),
    ("LT", '-'),
    ("CA", '-'),
    ("JP", '/'),
    ("CN", '/'),
    ("TW", '/'),
    ("KR", '.'),
    ("HU", '.'),
];
/// Regions that set a full stop between a day's parts, written day first.
const DATE_STOP: &[&str] = &[
    "DE", "AT", "CH", "LI", "PL", "RU", "CZ", "SK", "NO", "FI", "DK", "UA", "TR", "RO", "HR", "SI",
    "RS", "BG",
];
/// The region a language without one is written as.
const REGION_OF_LANGUAGE: &[(&str, &str)] = &[
    ("de", "DE"),
    ("en", "US"),
    ("fr", "FR"),
    ("es", "ES"),
    ("it", "IT"),
    ("nl", "NL"),
    ("sv", "SE"),
    ("ja", "JP"),
    ("pt", "BR"),
    ("da", "DK"),
    ("fi", "FI"),
    ("nb", "NO"),
    ("pl", "PL"),
    ("cs", "CZ"),
    ("ru", "RU"),
    ("uk", "UA"),
    ("tr", "TR"),
    ("el", "GR"),
    ("hu", "HU"),
    ("zh", "CN"),
    ("ko", "KR"),
];
/// Where a locale names a region apart from its own ("en_US@rg=dezzzz": English, written as in Germany).
const REGION_KEY: &str = "rg=";
/// An apostrophe typed for a group mark where the region writes `’`.
const TYPED_APOSTROPHE: char = '\'';

impl Formats {
    /// The formats of a locale as the systems write it: `de-DE`, `en_GB.UTF-8`, `en-DE` (English in Germany),
    /// `de_CH@currency=CHF`, `en_US@rg=dezzzz` (a region of its own for the formats). Without a region, the
    /// language's own; without either, the United States'.
    pub fn of_locale(locale: &str) -> Self {
        let own_region = locale.split_once(REGION_KEY).and_then(|(_, rest)| {
            let region = rest.get(..2)?;
            region
                .chars()
                .all(|c| c.is_ascii_alphabetic())
                .then(|| region.to_ascii_uppercase())
        });
        let mut parts = locale
            .split(['.', '@'])
            .next()
            .unwrap_or_default()
            .split(['-', '_']);
        let language = parts.next().unwrap_or_default().to_ascii_lowercase();
        // A script ("Hans") stands between language and region in some: the region is the two letters.
        let region = own_region
            .or_else(|| {
                parts
                    .find(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_alphabetic()))
                    .map(str::to_ascii_uppercase)
            })
            .or_else(|| {
                REGION_OF_LANGUAGE
                    .iter()
                    .find(|(of, _)| *of == language)
                    .map(|(_, region)| (*region).to_owned())
            })
            .unwrap_or_else(|| "US".to_owned());
        let region = region.as_str();
        let (decimal, group) = if COMMA_AND_STOP.contains(&region) {
            (',', '.')
        } else if COMMA_AND_SPACE.contains(&region) {
            (',', NARROW_NO_BREAK)
        } else if APOSTROPHE.contains(&region) {
            ('.', '’')
        } else {
            ('.', ',')
        };
        let (order, date_mark) = if MONTH_FIRST.contains(&region) {
            (DateOrder::MonthDayYear, '/')
        } else if let Some((_, mark)) = YEAR_FIRST.iter().find(|(of, _)| *of == region) {
            (DateOrder::YearMonthDay, *mark)
        } else if DATE_STOP.contains(&region) {
            (DateOrder::DayMonthYear, '.')
        } else {
            (DateOrder::DayMonthYear, '/')
        };
        Self {
            decimal,
            group,
            percent_gap: PERCENT_GAP.contains(&language.as_str()),
            order,
            date_mark,
            hours: if TWELVE_HOURS.contains(&region) {
                Hours::Twelve
            } else {
                Hours::TwentyFour
            },
            sunday_first: SUNDAY_FIRST.contains(&region),
        }
    }

    /// `value` with `digits` after its decimal mark, its whole part grouped: 1.284,50.
    pub fn number(&self, value: f64, digits: usize) -> String {
        let written = format!("{:.digits$}", value.abs());
        let (whole, fraction) = written.split_once('.').unwrap_or((&written, ""));
        let mut out = String::new();
        if value < 0. && written.chars().any(|c| c.is_ascii_digit() && c != '0') {
            out.push(MINUS);
        }
        let count = whole.len();
        for (at, digit) in whole.chars().enumerate() {
            if at > 0 && count >= GROUPED_FROM && (count - at) % 3 == 0 {
                out.push(self.group);
            }
            out.push(digit);
        }
        if !fraction.is_empty() {
            out.push(self.decimal);
            out.push_str(fraction);
        }
        out
    }

    /// `value` with as many digits as it has, and no more than six: 0,5, 1.284, 2,125.
    pub fn figure(&self, value: f32) -> String {
        // f32's own writing knows its digits; as f64 it would show the error of its binary fraction (0.100000001),
        // so the figure is read back from that writing.
        let own = value.to_string();
        let digits = own
            .split_once('.')
            .map_or(0, |(_, fraction)| fraction.len())
            .min(FRACTION_MOST);
        let written = self.number(own.parse().unwrap_or(f64::from(value)), digits);
        if digits == 0 {
            return written;
        }
        // Cut at six digits, what is left may end in zeros (0,000000 for 1e-7): they say nothing.
        let kept = written.trim_end_matches('0');
        let kept = kept.strip_suffix(self.decimal).unwrap_or(kept);
        if kept.chars().all(|c| !c.is_ascii_digit() || c == '0') {
            "0".to_owned()
        } else {
            kept.to_owned()
        }
    }

    /// `value` percent with `digits` after the decimal mark: "48 %" in German, "48%" in English.
    pub fn percent(&self, value: f64, digits: usize) -> String {
        let number = self.number(value, digits);
        if self.percent_gap {
            format!("{number}{NO_BREAK}%")
        } else {
            format!("{number}%")
        }
    }

    /// `day` in figures: 21.11.2026, 21/11/2026, 11/21/2026 or 2026-11-21.
    pub fn date(&self, day: NaiveDate) -> String {
        let (d, m, y, mark) = (day.day(), day.month(), day.year(), self.date_mark);
        match self.order {
            DateOrder::DayMonthYear => format!("{d:02}{mark}{m:02}{mark}{y}"),
            DateOrder::MonthDayYear => format!("{m:02}{mark}{d:02}{mark}{y}"),
            DateOrder::YearMonthDay => format!("{y}{mark}{m:02}{mark}{d:02}"),
        }
    }

    /// The time `hour`:`minute` (0–23, 0–59): 14:05, or 2:05 PM.
    pub fn time(&self, hour: u32, minute: u32) -> String {
        match self.hours {
            Hours::TwentyFour => format!("{hour:02}:{minute:02}"),
            Hours::Twelve => {
                let half = if hour < 12 { "AM" } else { "PM" };
                let shown = match hour % 12 {
                    0 => 12,
                    other => other,
                };
                format!("{shown}:{minute:02}{NO_BREAK}{half}")
            }
        }
    }

    /// A number as someone writes it here — its groups marked or not, its fraction after the decimal mark, a minus
    /// as a hyphen or a sign —, or `None` where it is none: a group mark that does not stand before three digits
    /// ("1.5" in German), a word ("NaN", "inf"), an exponent.
    pub fn parse_number(&self, text: &str) -> Option<f64> {
        let text = text.trim();
        let (negative, text) = match text.strip_prefix(['-', MINUS]) {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let whole = text
            .split_once(self.decimal)
            .map_or(text, |(whole, _)| whole);
        let digits = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
        let mut groups = whole.split(|sign| self.is_group(sign));
        let first = groups.next().filter(|first| digits(first))?;
        let mut plain = String::from(if negative { "-" } else { "" });
        plain.push_str(first);
        for group in groups {
            // Groups of three after a first of one to three: "12.345", never "1.5" or "1234.567".
            if first.len() > 3 || group.len() != 3 || !digits(group) {
                return None;
            }
            plain.push_str(group);
        }
        if let Some((_, fraction)) = text.split_once(self.decimal) {
            if !digits(fraction) {
                return None;
            }
            plain.push('.');
            plain.push_str(fraction);
        }
        plain.parse().ok()
    }

    /// Whether `text` may stand in a field while a number is written in it: digits, the marks between their groups, one
    /// decimal mark, a minus before them. [`Self::parse_number`] says whether it is one yet.
    pub(crate) fn may_become_number(&self, text: &str) -> bool {
        let text = text.trim();
        let text = text.strip_prefix(['-', MINUS]).unwrap_or(text);
        let (whole, fraction) = text.split_once(self.decimal).unwrap_or((text, ""));
        whole
            .chars()
            .all(|sign| sign.is_ascii_digit() || self.is_group(sign))
            && fraction.chars().all(|sign| sign.is_ascii_digit())
    }

    /// The number written in `text` as Rust writes it ("1284.50"), every digit of its fraction kept; none where it is
    /// no number.
    pub(crate) fn plain_number(&self, text: &str) -> Option<String> {
        self.parse_number(text)?;
        let plain = text.trim().chars().filter(|sign| !self.is_group(*sign));
        Some(
            plain
                .map(|sign| match sign {
                    MINUS => '-',
                    sign if sign == self.decimal => '.',
                    sign => sign,
                })
                .collect(),
        )
    }

    /// Whether `sign` stands between groups of digits, as someone types it.
    fn is_group(&self, sign: char) -> bool {
        sign == self.group
            || sign.is_whitespace()
            || sign == NARROW_NO_BREAK
            || sign == NO_BREAK
            || (self.group == '’' && sign == TYPED_APOSTROPHE)
    }

    /// The order and the mark of a day as a pattern of the system writes it ("dd.MM.yy", "M/d/yy", "y-MM-dd"), where
    /// it says.
    pub fn order_of_pattern(pattern: &str) -> Option<(DateOrder, char)> {
        // Words in quotes are the pattern's own text, not its fields.
        let mut fields = Vec::new();
        let mut quoted = false;
        for c in pattern.chars() {
            match c {
                '\'' => quoted = !quoted,
                'd' | 'M' | 'L' | 'y' if !quoted && fields.last() != Some(&c) => fields.push(c),
                _ => {}
            }
        }
        let at = |field: char| fields.iter().position(|f| *f == field);
        let (day, month, year) = (at('d')?, at('M').or_else(|| at('L'))?, at('y')?);
        let order = if year < month && month < day {
            DateOrder::YearMonthDay
        } else if month < day {
            DateOrder::MonthDayYear
        } else {
            DateOrder::DayMonthYear
        };
        // The first mark outside quotes; a pattern without one ("y年M月d日") is written with a slash.
        let mut quoted = false;
        let mark = pattern
            .chars()
            .find(|c| {
                if *c == '\'' {
                    quoted = !quoted;
                }
                !quoted && ['.', '/', '-'].contains(c)
            })
            .unwrap_or('/');
        Some((order, mark))
    }
}

/// The formats an app keeps itself ([`set`]), over the system's.
static OWN: Mutex<Option<Formats>> = Mutex::new(None);

/// The app's own formats from now on, or the system's again with `None`.
pub fn set(own: Option<Formats>) {
    if let Ok(mut kept) = OWN.lock() {
        *kept = own;
    }
}

/// The formats in force: the app's own, or the system's.
pub fn current() -> Formats {
    OWN.lock().ok().and_then(|own| *own).unwrap_or_else(system)
}

/// The system's formats, read once.
pub fn system() -> Formats {
    static SYSTEM: OnceLock<Formats> = OnceLock::new();
    *SYSTEM.get_or_init(read_system)
}

/// The system's formats: macOS says them itself, with the owner's own settings; Linux by the locale's variables for
/// times and for numbers; elsewhere the system's locale tells the region.
fn read_system() -> Formats {
    #[cfg(target_os = "macos")]
    if let Some(formats) = crate::shell::native::formats() {
        return formats;
    }
    #[cfg(target_os = "linux")]
    if let Some(formats) = from_variables(|name| std::env::var(name).ok()) {
        return formats;
    }
    Formats::of_locale(sys_locale::get_locale().as_deref().unwrap_or_default())
}

/// The formats by the locale's variables, read through `var`: `LC_ALL` over `LC_TIME` or `LC_NUMERIC` over `LANG`.
/// `C` and `POSIX` say nothing.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn from_variables(var: impl Fn(&str) -> Option<String>) -> Option<Formats> {
    let said = |names: [&str; 3]| {
        names.into_iter().find_map(|name| {
            var(name).filter(|value| !value.is_empty() && value != "C" && value != "POSIX")
        })
    };
    let times = said(["LC_ALL", "LC_TIME", "LANG"]);
    let numbers = said(["LC_ALL", "LC_NUMERIC", "LANG"]);
    if times.is_none() && numbers.is_none() {
        return None;
    }
    let of_times = Formats::of_locale(times.as_deref().or(numbers.as_deref()).unwrap_or_default());
    let of_numbers =
        Formats::of_locale(numbers.as_deref().or(times.as_deref()).unwrap_or_default());
    Some(Formats {
        decimal: of_numbers.decimal,
        group: of_numbers.group,
        percent_gap: of_numbers.percent_gap,
        ..of_times
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn germany_writes_comma_and_stop_twenty_four_hours_and_the_day_first() {
        let de = Formats::of_locale("de_DE.UTF-8");
        assert_eq!(de.number(1284.5, 2), "1.284,50");
        assert_eq!(de.figure(0.5), "0,5");
        assert_eq!(de.percent(48., 0), "48\u{a0}%");
        let day = NaiveDate::from_ymd_opt(2026, 11, 21).expect("a day");
        assert_eq!(de.date(day), "21.11.2026");
        assert_eq!(de.time(14, 5), "14:05");
        assert!(!de.sunday_first);
    }

    #[test]
    fn the_united_states_write_the_month_first_twelve_hours_and_begin_on_sunday() {
        let us = Formats::of_locale("en-US");
        assert_eq!(us.number(-1284.5, 1), "\u{2212}1,284.5");
        assert_eq!(us.percent(48., 0), "48%");
        let day = NaiveDate::from_ymd_opt(2026, 11, 21).expect("a day");
        assert_eq!(us.date(day), "11/21/2026");
        assert_eq!(us.time(0, 5), "12:05\u{a0}AM");
        assert_eq!(us.time(14, 5), "2:05\u{a0}PM");
        assert!(us.sunday_first);
    }

    #[test]
    fn english_in_germany_is_written_as_germany_writes_and_a_language_alone_as_its_own_region() {
        assert_eq!(Formats::of_locale("en-DE").decimal, ',');
        assert_eq!(Formats::of_locale("en-DE").hours, Hours::TwentyFour);
        assert_eq!(Formats::of_locale("de"), Formats::of_locale("de-DE"));
        assert_eq!(
            Formats::of_locale("zh-Hans-TW").order,
            DateOrder::YearMonthDay
        );
        assert_eq!(Formats::of_locale(""), Formats::of_locale("en-US"));
        assert_eq!(Formats::of_locale("ru"), Formats::of_locale("ru-RU"));
        assert_eq!(
            Formats::of_locale("en_US@rg=dezzzz"),
            Formats::of_locale("en-DE")
        );
    }

    #[test]
    fn a_figure_shows_the_digits_f32_has_and_no_zeros_after_them() {
        let us = Formats::of_locale("en-US");
        assert_eq!(us.figure(1e20), "100,000,000,000,000,000,000");
        assert_eq!(us.figure(1e-7), "0");
        assert_eq!(us.figure(0.1), "0.1");
        assert_eq!(us.figure(-2.125), "\u{2212}2.125");
        assert_eq!(us.figure(1284.), "1,284");
    }

    #[test]
    fn small_numbers_are_not_grouped_and_a_rounded_zero_has_no_minus() {
        let de = Formats::of_locale("de-DE");
        assert_eq!(de.number(999., 0), "999");
        assert_eq!(de.number(1000., 0), "1.000");
        assert_eq!(de.number(-0.001, 1), "0,0");
    }

    #[test]
    fn a_number_is_read_back_as_it_is_written() {
        let de = Formats::of_locale("de-DE");
        assert_eq!(de.parse_number("1.284,5"), Some(1284.5));
        assert_eq!(de.parse_number("\u{2212}2,5"), Some(-2.5));
        assert_eq!(de.parse_number("zwei"), None);
        assert_eq!(
            de.parse_number("1.5"),
            None,
            "a stop before one digit is no group"
        );
        assert_eq!(de.parse_number("0,5"), Some(0.5));
        assert_eq!(de.parse_number("12.345.678"), Some(12_345_678.));
        assert_eq!(de.parse_number("NaN"), None);
        assert_eq!(de.parse_number("inf"), None);
        assert_eq!(de.parse_number("1e5"), None);
        assert_eq!(
            Formats::of_locale("de-CH").parse_number("1'284.5"),
            Some(1284.5)
        );
        assert_eq!(Formats::of_locale("en-US").parse_number("1,5"), None);
        assert_eq!(
            Formats::of_locale("en-US").parse_number("1,284.5"),
            Some(1284.5)
        );
    }

    #[test]
    fn the_system_s_pattern_tells_the_order_and_the_mark() {
        assert_eq!(
            Formats::order_of_pattern("dd.MM.yy"),
            Some((DateOrder::DayMonthYear, '.'))
        );
        assert_eq!(
            Formats::order_of_pattern("M/d/yy"),
            Some((DateOrder::MonthDayYear, '/'))
        );
        assert_eq!(
            Formats::order_of_pattern("y-MM-dd"),
            Some((DateOrder::YearMonthDay, '-'))
        );
        assert_eq!(Formats::order_of_pattern("'day' d"), None);
        assert_eq!(
            Formats::order_of_pattern("d 'de-x' M y"),
            Some((DateOrder::DayMonthYear, '/'))
        );
    }

    #[test]
    fn linux_s_variables_give_times_and_numbers_each_their_own_locale() {
        let vars = |name: &str| match name {
            "LANG" => Some("en_US.UTF-8".to_owned()),
            "LC_NUMERIC" => Some("de_DE.UTF-8".to_owned()),
            _ => None,
        };
        let formats = from_variables(vars).expect("formats");
        assert_eq!(formats.decimal, ',');
        assert_eq!(formats.hours, Hours::Twelve);
        assert_eq!(from_variables(|_| Some("C".to_owned())), None);
    }

    #[test]
    fn a_field_takes_what_may_still_become_a_number_of_the_region() {
        let de = Formats::of_locale("de-DE");
        for text in ["", "-", "1", "1,", ",5", "1,5", "1.284,50", "−3"] {
            assert!(de.may_become_number(text), "{text}");
        }
        for text in ["1,5,", "1,2.3", "x", "1-2", "1e3"] {
            assert!(!de.may_become_number(text), "{text}");
        }
        let us = Formats::of_locale("en-US");
        assert!(us.may_become_number("1,284.50"));
        assert!(!us.may_become_number("1.2,5"));
    }

    #[test]
    fn a_number_of_the_region_is_plain_with_every_digit_of_its_fraction() {
        let de = Formats::of_locale("de-DE");
        assert_eq!(de.plain_number("1.284,50").as_deref(), Some("1284.50"));
        assert_eq!(de.plain_number("−0,25").as_deref(), Some("-0.25"));
        assert_eq!(de.plain_number("1,"), None);
        assert_eq!(
            de.plain_number("1.5"),
            None,
            "a group mark before one digit"
        );
    }
}
