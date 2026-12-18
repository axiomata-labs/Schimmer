//! What is chosen of a terminal's text: a stream of cells from one place to another, whole words, or whole lines —
//! across the history and the screen, by lines counted from the oldest line of the history. Its text runs over wide
//! characters (their second half is no character of its own) and over lines a program's text ran on from.

use super::model::{CellWidth, TermCell};

/// A place in a terminal's text: a line counted from the oldest of the history, and a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Spot {
    pub line: i64,
    pub col: u16,
}

/// What a press and a drag choose: cells, words, or lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Cell,
    Word,
    Line,
}

/// A choice: where the press was, where the pointer is, and what it chooses by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Selection {
    pub anchor: Spot,
    pub head: Spot,
    pub unit: Unit,
}

impl Selection {
    /// The first and the last cell chosen, both chosen, grown to whole words or lines; `line` gives a line's cells.
    pub(crate) fn span<'a>(&self, line: impl Fn(i64) -> Option<&'a [TermCell]>) -> (Spot, Spot) {
        let (start, end) = if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        };
        match self.unit {
            Unit::Cell => (start, end),
            Unit::Line => (
                Spot {
                    line: start.line,
                    col: 0,
                },
                Spot {
                    line: end.line,
                    col: u16::MAX,
                },
            ),
            Unit::Word => {
                let start_cells = line(start.line).unwrap_or_default();
                let end_cells = line(end.line).unwrap_or_default();
                (
                    Spot {
                        line: start.line,
                        col: word_bounds(start_cells, start.col).0,
                    },
                    Spot {
                        line: end.line,
                        col: word_bounds(end_cells, end.col).1,
                    },
                )
            }
        }
    }

    /// Whether only one cell was pressed: a click, not a choice.
    pub(crate) fn is_click(&self) -> bool {
        self.unit == Unit::Cell && self.anchor == self.head
    }
}

/// Whether `ch` belongs to a word: what a double click takes with it — a path, an address, a name.
fn in_word(ch: char) -> bool {
    !ch.is_whitespace() && !"()[]{}<>'\"`|,;".contains(ch)
}

/// The first and the last column of the word at `col` of `cells`; the cell alone where it holds none.
pub(crate) fn word_bounds(cells: &[TermCell], col: u16) -> (u16, u16) {
    let at = usize::from(col);
    let word = |cell: &TermCell| cell.width == CellWidth::Spacer || in_word(cell.ch);
    if cells.get(at).is_none_or(|cell| !word(cell)) {
        return (col, col);
    }
    let start = cells[..at]
        .iter()
        .rposition(|cell| !word(cell))
        .map_or(0, |before| before + 1);
    let end = cells[at..]
        .iter()
        .position(|cell| !word(cell))
        .map_or(cells.len(), |after| at + after)
        - 1;
    (
        u16::try_from(start).unwrap_or(u16::MAX),
        u16::try_from(end).unwrap_or(u16::MAX),
    )
}

/// Whether a line ran on into the next: it fills its last column, so the program's text was wrapped there.
pub(crate) fn ran_on(cells: &[TermCell]) -> bool {
    cells.last().is_some_and(|cell| cell.ch != ' ')
}

/// The text from `start` to `end`, both cells taken; `line` gives a line's cells. A line that fills its last column
/// ran on into the next — the program's text was wrapped there —, so no line break is put between them; any other
/// line ends with one, its trailing blanks left out.
pub(crate) fn text<'a>(
    start: Spot,
    end: Spot,
    line: impl Fn(i64) -> Option<&'a [TermCell]>,
) -> String {
    let mut out = String::new();
    for at in start.line..=end.line {
        let cells = line(at).unwrap_or_default();
        let from = if at == start.line {
            usize::from(start.col)
        } else {
            0
        };
        let to = if at == end.line {
            usize::from(end.col).saturating_add(1).min(cells.len())
        } else {
            cells.len()
        };
        let mut part = String::new();
        for cell in cells.get(from..to).unwrap_or_default() {
            if cell.width == CellWidth::Spacer {
                continue;
            }
            part.push(cell.ch);
            part.extend(cell.combining);
        }
        if at != end.line && ran_on(cells) {
            out.push_str(&part);
        } else {
            out.push_str(part.trim_end_matches(' '));
            if at != end.line {
                out.push('\n');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Selection, Spot, Unit, text, word_bounds};
    use crate::parts::terminal::model::{CellWidth, TermCell};

    fn line(text: &str, width: usize) -> Vec<TermCell> {
        let mut cells: Vec<TermCell> = Vec::new();
        for ch in text.chars() {
            if ch == '世' {
                cells.push(TermCell::new(ch).wide());
                cells.push(TermCell {
                    width: CellWidth::Spacer,
                    ..TermCell::default()
                });
            } else {
                cells.push(TermCell::new(ch));
            }
        }
        cells.resize(width, TermCell::default());
        cells
    }

    #[test]
    fn a_word_is_what_lies_between_blanks_and_brackets() {
        let cells = line("ls (src/main.rs) x", 20);
        assert_eq!(
            word_bounds(&cells, 6),
            (4, 14),
            "the path inside the brackets"
        );
        assert_eq!(word_bounds(&cells, 2), (2, 2), "a blank alone");
    }

    #[test]
    fn text_runs_over_wide_characters_and_wrapped_lines_and_ends_others() {
        let lines = [
            line("hello 世界  ", 12),
            line("abcdefgh", 8),
            line("ijk", 8),
        ];
        let get = |at: i64| lines.get(at as usize).map(Vec::as_slice);
        let all = text(Spot { line: 0, col: 0 }, Spot { line: 2, col: 7 }, get);
        assert_eq!(all, "hello 世界\nabcdefghijk");
        let part = text(Spot { line: 0, col: 6 }, Spot { line: 0, col: 7 }, get);
        assert_eq!(part, "世", "a wide character and its second half are one");
    }

    #[test]
    fn a_double_click_grows_to_words_and_a_triple_to_lines() {
        let lines = [line("one two three", 16)];
        let get = |at: i64| lines.get(at as usize).map(Vec::as_slice);
        let word = Selection {
            anchor: Spot { line: 0, col: 5 },
            head: Spot { line: 0, col: 5 },
            unit: Unit::Word,
        };
        let (start, end) = word.span(get);
        assert_eq!(text(start, end, get), "two");
        let whole = Selection {
            unit: Unit::Line,
            ..word
        };
        let (start, end) = whole.span(get);
        assert_eq!(text(start, end, get), "one two three");
        assert!(!word.is_click());
    }
}
