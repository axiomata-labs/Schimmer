//! What a ⌘-click opens in a terminal's plain text, where no program marked a link: an address (`http`, `https`,
//! `mailto`) or a file's path with the place in it a compiler, a test or an agent printed — `src/a.rs`,
//! `src/a.rs:12`, `src/a.rs:12:5`, `src/a.ts(3)`, `src/a.ts(3,1)`. Found in the text of a line, its rows wrapped by
//! the terminal joined; whether the file is there only the app can tell, so everything that looks like a path is one.

use std::ops::Range;

use super::model::{CellWidth, TermCell};
use super::select::{Spot, ran_on};

/// How many rows a line is followed up and down for where the terminal wrapped it: a path longer than that is not one
/// anyone clicks, and the search stays short while ⌘ is held over a long output.
const WRAPPED_ROWS: i64 = 8;
/// The schemes of an address found in plain text: those a terminal opens at all ([`super::model::openable`]).
const SCHEMES: [&str; 3] = ["https://", "http://", "mailto:"];
/// What ends an address in plain text, beside a blank and a closing parenthesis it did not open.
const ADDRESS_ENDS: &str = "\"'`<>[]{}";
/// A column past any row's last: a target that runs on to the next row is underlined to its row's end.
pub(crate) const ROW_END: u16 = u16::MAX;
/// What a path holds beside letters and digits.
const PATH_MARKS: &str = "/.-_~@+";
/// What is left off the end of an address: the sentence's punctuation round it.
const TRAILING: &[char] = &['.', ',', ';', ':', '!', '?'];

/// What a ⌘-click opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// An address, to open as a link.
    Link(String),
    /// A file's path as printed, relative or absolute, and the line and the column in it, counted as printed.
    Path {
        path: String,
        line: Option<u32>,
        column: Option<u32>,
    },
}

/// A target and the characters of the text it stands on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Found {
    pub span: Range<usize>,
    pub target: Target,
}

/// The target at character `at` of `text`, if one stands there — its place included (`:12:5`, `(3,1)`).
pub(crate) fn target_at(text: &str, at: usize) -> Option<Found> {
    let chars: Vec<char> = text.chars().collect();
    targets(&chars)
        .into_iter()
        .find(|found| found.span.contains(&at))
}

/// Every target of `chars`, from the left.
fn targets(chars: &[char]) -> Vec<Found> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let starts = at == 0 || !chars[at - 1].is_alphanumeric();
        if starts && let Some(address) = address_at(chars, at) {
            at = address.span.end;
            found.push(address);
            continue;
        }
        let starts = at == 0 || !in_path(chars[at - 1]);
        if starts && in_path(chars[at]) {
            let (path, next) = path_at(chars, at);
            found.extend(path);
            at = next;
            continue;
        }
        at += 1;
    }
    found
}

/// The address beginning at `start`, if one does: up to a blank or a bracket, its trailing punctuation left off.
fn address_at(chars: &[char], start: usize) -> Option<Found> {
    let scheme = SCHEMES.iter().find(|scheme| {
        let len = scheme.chars().count();
        chars.get(start..start + len).is_some_and(|head| {
            head.iter()
                .zip(scheme.chars())
                .all(|(ch, want)| ch.eq_ignore_ascii_case(&want))
        })
    })?;
    // An address may hold parentheses (`wiki/Foo_(bar)`); one that closes what it did not open is the text's.
    let mut end = start;
    let mut open = 0usize;
    for &ch in &chars[start..] {
        if ch.is_whitespace() || ADDRESS_ENDS.contains(ch) {
            break;
        }
        if ch == '(' {
            open += 1;
        } else if ch == ')' {
            let Some(left) = open.checked_sub(1) else {
                break;
            };
            open = left;
        }
        end += 1;
    }
    while end > start && TRAILING.contains(&chars[end - 1]) {
        end -= 1;
    }
    (end > start + scheme.chars().count()).then(|| Found {
        span: start..end,
        target: Target::Link(chars[start..end].iter().collect()),
    })
}

/// Whether `ch` belongs to a path.
fn in_path(ch: char) -> bool {
    ch.is_alphanumeric() || PATH_MARKS.contains(ch)
}

/// The path that runs from `start` with its place, if what runs there looks like a path; and where the search goes
/// on.
fn path_at(chars: &[char], start: usize) -> (Option<Found>, usize) {
    let run = chars[start..]
        .iter()
        .position(|ch| !in_path(*ch))
        .map_or(chars.len(), |len| start + len);
    // A full stop ends a sentence, not a path: and after it no place follows.
    let mut end = run;
    while end > start && chars[end - 1] == '.' {
        end -= 1;
    }
    let path = &chars[start..end];
    if !looks_like_path(path) {
        return (None, run);
    }
    let (line, column, end) = if end == run {
        place_at(chars, end)
    } else {
        (None, None, end)
    };
    let found = Found {
        span: start..end,
        target: Target::Path {
            path: path.iter().collect(),
            line,
            column,
        },
    };
    (Some(found), end.max(run))
}

/// Whether `path` looks like a file's path and not like a word or a number: a letter in it, and a folder or a
/// name's extension that begins with a letter (`a/b`, `main.rs`, `.gitignore` — not `1.25s`).
fn looks_like_path(path: &[char]) -> bool {
    let lettered = path.iter().any(|ch| ch.is_alphabetic());
    let folder = path.contains(&'/');
    let extension = path
        .windows(2)
        .any(|pair| pair[0] == '.' && pair[1].is_alphabetic());
    lettered && (folder || extension)
}

/// The place printed right after a path at `at`: `:line`, `:line:column`, `(line)` or `(line,column)`; and where it
/// ends — `at` itself where none is.
fn place_at(chars: &[char], at: usize) -> (Option<u32>, Option<u32>, usize) {
    match chars.get(at) {
        Some(':') => {
            let Some((line, after)) = number_at(chars, at + 1) else {
                return (None, None, at);
            };
            match chars.get(after) {
                Some(':') => match number_at(chars, after + 1) {
                    Some((column, end)) => (Some(line), Some(column), end),
                    None => (Some(line), None, after),
                },
                _ => (Some(line), None, after),
            }
        }
        Some('(') => {
            let Some((line, after)) = number_at(chars, at + 1) else {
                return (None, None, at);
            };
            match chars.get(after) {
                Some(')') => (Some(line), None, after + 1),
                Some(',') => match number_at(chars, after + 1) {
                    Some((column, end)) if chars.get(end) == Some(&')') => {
                        (Some(line), Some(column), end + 1)
                    }
                    _ => (None, None, at),
                },
                _ => (None, None, at),
            }
        }
        _ => (None, None, at),
    }
}

/// The number written from `at`, and where it ends; none where no digit is, or it is too large for a place.
fn number_at(chars: &[char], at: usize) -> Option<(u32, usize)> {
    let len = chars
        .get(at..)?
        .iter()
        .take_while(|ch| ch.is_ascii_digit())
        .count();
    let digits: String = chars[at..at + len].iter().collect();
    Some((digits.parse().ok()?, at + len))
}

/// The text of the line `at` stands on, the rows the terminal wrapped it into joined, one character a cell — a
/// combining mark is left out, the second half of a wide character is none —; each character's cell; and which
/// character `at` is. None where `at` is past the line's cells.
pub(crate) fn line_at<'a>(
    at: Spot,
    line: impl Fn(i64) -> Option<&'a [TermCell]>,
) -> Option<(String, Vec<Spot>, usize)> {
    let mut first = at.line;
    for _ in 0..WRAPPED_ROWS {
        match line(first - 1) {
            Some(cells) if ran_on(cells) => first -= 1,
            _ => break,
        }
    }
    let mut last = at.line;
    for _ in 0..WRAPPED_ROWS {
        if line(last).is_some_and(ran_on) && line(last + 1).is_some() {
            last += 1;
        } else {
            break;
        }
    }
    let mut text = String::new();
    let mut spots = Vec::new();
    for number in first..=last {
        let cells = line(number).unwrap_or_default();
        for (col, cell) in cells.iter().enumerate() {
            if cell.width == CellWidth::Spacer {
                continue;
            }
            let Ok(col) = u16::try_from(col) else { break };
            text.push(cell.ch);
            spots.push(Spot { line: number, col });
        }
    }
    let index = spots.iter().position(|spot| *spot == at)?;
    Some((text, spots, index))
}

/// The columns of `line` that `pointed` covers, from its first cell to its last: its first and its last.
pub(crate) fn pointed_cols(pointed: Option<(Spot, Spot)>, line: i64) -> Option<(u16, u16)> {
    let (first, last) = pointed?;
    if !(first.line..=last.line).contains(&line) {
        return None;
    }
    let from = if line == first.line { first.col } else { 0 };
    let to = if line == last.line { last.col } else { ROW_END };
    Some((from, to))
}

#[cfg(test)]
mod tests {
    use super::{Found, ROW_END, Target, line_at, pointed_cols, target_at};
    use crate::parts::terminal::model::TermCell;
    use crate::parts::terminal::select::Spot;

    /// The target found where `marker` first stands in `text`.
    fn at(text: &str, marker: &str) -> Option<Target> {
        let byte = text.find(marker).expect("the marker is in the text");
        target_at(text, text[..byte].chars().count()).map(|found| found.target)
    }

    fn path(path: &str, line: Option<u32>, column: Option<u32>) -> Option<Target> {
        Some(Target::Path {
            path: path.into(),
            line,
            column,
        })
    }

    #[test]
    fn every_form_of_a_place_is_read() {
        assert_eq!(at("src/a.rs", "a.rs"), path("src/a.rs", None, None));
        assert_eq!(at("src/a.rs:12", "src"), path("src/a.rs", Some(12), None));
        assert_eq!(
            at("src/a.rs:12:5", "a"),
            path("src/a.rs", Some(12), Some(5))
        );
        assert_eq!(at("src/x.ts(3)", "x"), path("src/x.ts", Some(3), None));
        assert_eq!(
            at("src/x.ts(3,1): error TS2304", "x"),
            path("src/x.ts", Some(3), Some(1))
        );
        assert_eq!(
            at("/home/me/a-b_c/~x.py:7", "me"),
            path("/home/me/a-b_c/~x.py", Some(7), None)
        );
        assert_eq!(at("~/notes.md", "notes"), path("~/notes.md", None, None));
        assert_eq!(at("../up/one.rs", "one"), path("../up/one.rs", None, None));
    }

    #[test]
    fn what_compilers_and_agents_print_is_found() {
        let rustc = "  --> src/a.rs:12:5";
        assert_eq!(at(rustc, "a.rs"), path("src/a.rs", Some(12), Some(5)));
        let stack = "    at src/x.ts:3:1";
        assert_eq!(at(stack, "x.ts"), path("src/x.ts", Some(3), Some(1)));
        let agent = "● Read(src/x.rs)";
        assert_eq!(at(agent, "x.rs"), path("src/x.rs", None, None));
        let quoted = "File \"tests/test_a.py\", line 4";
        assert_eq!(at(quoted, "test_a"), path("tests/test_a.py", None, None));
    }

    #[test]
    fn the_place_is_part_of_the_target() {
        assert_eq!(
            at("src/a.rs:12:5", "12"),
            path("src/a.rs", Some(12), Some(5))
        );
        assert_eq!(at("src/x.ts(3,1)", ","), path("src/x.ts", Some(3), Some(1)));
        let found = target_at("see a.rs:4 here", 4).expect("found");
        assert_eq!(found.span, 4..10);
    }

    #[test]
    fn the_sentence_round_a_path_is_left_off() {
        assert_eq!(at("in src/a.rs.", "src"), path("src/a.rs", None, None));
        assert_eq!(
            at("src/a.rs:12, then", "src"),
            path("src/a.rs", Some(12), None)
        );
        assert_eq!(at("src/a.rs:12:", "src"), path("src/a.rs", Some(12), None));
        assert_eq!(at("src/a.rs;", "src"), path("src/a.rs", None, None));
        assert_eq!(at("[src/a.rs]", "src"), path("src/a.rs", None, None));
        assert_eq!(at("'src/a.rs'", "src"), path("src/a.rs", None, None));
        assert_eq!(
            at("src/x.ts(3, 1)", "src"),
            path("src/x.ts", None, None),
            "an unfinished place is no place"
        );
    }

    #[test]
    fn words_and_numbers_are_no_paths() {
        assert_eq!(at("error: unused variable", "error"), None);
        assert_eq!(at("took 1.25s", "1.25"), None);
        assert_eq!(at("std::io::Error", "io"), None);
        assert_eq!(at("  --> src/a.rs", "-->"), None);
        assert_eq!(at("a ... b", "..."), None);
        assert_eq!(at("x / y", "/"), None);
        assert_eq!(target_at("", 0), None);
    }

    #[test]
    fn addresses_in_plain_text_are_links() {
        let link = |url: &str| Some(Target::Link(url.into()));
        assert_eq!(
            at("see https://example.org/a.rs.", "example"),
            link("https://example.org/a.rs")
        );
        assert_eq!(
            at("(http://x.org/p?q=1)", "x.org"),
            link("http://x.org/p?q=1")
        );
        assert_eq!(at("mail mailto:a@b.org, now", "a@"), link("mailto:a@b.org"));
        assert_eq!(at("HTTPS://X.ORG", "X"), link("HTTPS://X.ORG"));
        assert_eq!(
            at("(see https://w.org/wiki/Foo_(bar))", "w.org"),
            link("https://w.org/wiki/Foo_(bar)"),
            "a parenthesis the address opened is its own"
        );
        assert_eq!(at("https://", "https"), None, "a scheme alone is nothing");
        assert_eq!(
            at("file:///etc/passwd", "etc"),
            path("///etc/passwd", None, None),
            "only the path of an address not opened is found"
        );
    }

    #[test]
    fn several_targets_on_a_line_are_kept_apart() {
        let text = "a.rs:1 b.rs:2";
        assert_eq!(at(text, "b"), path("b.rs", Some(2), None));
        assert_eq!(
            target_at(text, 6),
            None,
            "the blank between them is neither"
        );
        let found = target_at(text, 0).map(|Found { span, .. }| span);
        assert_eq!(found, Some(0..6));
    }

    fn row(text: &str) -> Vec<TermCell> {
        text.chars().map(TermCell::new).collect()
    }

    #[test]
    fn a_line_the_terminal_wrapped_is_read_whole() {
        // Rows of four columns: the first ends in a blank, so the line begins on the second, which runs on into the
        // third and that into the fourth.
        let lines = [
            row("--> "),
            row("src/"),
            row("a.rs"),
            row(":3  "),
            row("next"),
        ];
        let line = |at: i64| {
            usize::try_from(at)
                .ok()
                .and_then(|at| lines.get(at))
                .map(Vec::as_slice)
        };
        let (text, spots, index) = line_at(Spot { line: 2, col: 1 }, line).expect("on the line");
        assert_eq!(text, "src/a.rs:3  ");
        assert_eq!(spots[index], Spot { line: 2, col: 1 });
        let found = target_at(&text, index).expect("found");
        assert_eq!(
            found.target,
            Target::Path {
                path: "src/a.rs".into(),
                line: Some(3),
                column: None,
            }
        );
        assert_eq!(spots[found.span.start], Spot { line: 1, col: 0 });
        assert_eq!(spots[found.span.end - 1], Spot { line: 3, col: 1 });
        assert!(
            line_at(Spot { line: 4, col: 0 }, line).is_some_and(|(text, ..)| text == "next"),
            "a line that ended stays apart from the next"
        );
    }

    #[test]
    fn a_wide_character_is_one_character_of_the_line() {
        let mut cells = vec![TermCell::new('界').wide(), TermCell::new(' ')];
        cells[1].width = crate::parts::terminal::model::CellWidth::Spacer;
        cells.extend(row(" a.rs"));
        let line = |at: i64| (at == 0).then_some(cells.as_slice());
        let (text, spots, index) = line_at(Spot { line: 0, col: 3 }, line).expect("on the line");
        assert_eq!(text, "界 a.rs");
        assert_eq!(index, 2);
        assert_eq!(spots[index].col, 3);
        assert!(
            line_at(Spot { line: 0, col: 9 }, line).is_none(),
            "past the cells"
        );
    }

    #[test]
    fn a_target_over_rows_is_underlined_on_each() {
        let pointed = Some((Spot { line: 1, col: 3 }, Spot { line: 3, col: 1 }));
        assert_eq!(pointed_cols(pointed, 0), None);
        assert_eq!(pointed_cols(pointed, 1), Some((3, ROW_END)));
        assert_eq!(pointed_cols(pointed, 2), Some((0, ROW_END)));
        assert_eq!(pointed_cols(pointed, 3), Some((0, 1)));
        assert_eq!(pointed_cols(pointed, 4), None);
        assert_eq!(pointed_cols(None, 1), None);
    }
}
