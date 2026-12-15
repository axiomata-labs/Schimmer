//! The editor's sample: a piece of Rust, its words told apart by a small stand-in for a grammar, its rows wrapped
//! and laid into stretches as an editor's core would — wide characters on their own, two cells each — and a frame
//! of what is in view.

use std::ops::Range;
use std::sync::Arc;

use gpui_kit::{Pixels, point, px};
use schimmer::parts::editor::{
    CommandLine, CursorGlide, CursorShape, EditorCursor, EditorFrame, EditorMark, EditorMessage,
    EditorMode, EditorNote, EditorRow, FoldMark, ImeContext, InkRun, MarkKind, Minimap, ModeTone,
    Severity, Stretch,
};
use schimmer::parts::{Span, Token};

/// The sample's lines.
pub const SOURCE: [&str; 17] = [
    "use std::collections::HashMap;",
    "",
    "/// Counts how often each word occurs — 漢字 as well.",
    "fn count(text: &str) -> HashMap<&str, usize> {",
    "    let mut seen = HashMap::new();",
    "    for word in text.split_whitespace() {",
    "        *seen.entry(word).or_insert(0) += 1;",
    "    }",
    "    seen",
    "}",
    "",
    "fn main() {",
    "    let words = count(\"the breath and the shimmer and the light and the glow, which flickers in the dark\");",
    "    println!(\"{}\", words.len() as u8 + \"1\");",
    "    let found = words.get(\"and\").copied().unwrap_or_default();",
    "    println!(\"{found}\");",
    "}",
];

/// Where the sample's rows wrap, in cells.
pub const WRAP: usize = 72;
/// The gutter's width, in cells: room for the highest number.
pub const GUTTER: u16 = 2;
/// A minimap row's height and a cell's width in it, px.
const MINIMAP_ROW: f32 = 2.;
const MINIMAP_CELL: f32 = 1.;
/// The words of the language the stand-in knows.
const KEYWORDS: [&str; 10] = [
    "use", "fn", "let", "mut", "for", "in", "as", "pub", "return", "if",
];
/// The types it knows without a capital.
const PRIMITIVES: [&str; 3] = ["str", "usize", "u8"];

/// Whether `ch` takes two cells: the ideographs the sample holds.
fn wide(ch: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&ch)
}

/// The kinds of the words of `lines`, line by line: brackets counted in depth across them.
pub fn highlight(lines: &[&str]) -> Vec<Vec<Span>> {
    let mut depth: u8 = 0;
    lines
        .iter()
        .map(|line| {
            let mut spans = Vec::new();
            let mut chars = line.char_indices().peekable();
            while let Some((start, ch)) = chars.next() {
                let mut end = start + ch.len_utf8();
                let token = match ch {
                    '/' if line[start..].starts_with("//") => {
                        end = line.len();
                        while chars.next().is_some() {}
                        Token::Comment
                    }
                    '"' => {
                        for (at, next) in chars.by_ref() {
                            end = at + next.len_utf8();
                            if next == '"' {
                                break;
                            }
                        }
                        Token::String
                    }
                    '(' | '[' | '{' => {
                        depth = depth.saturating_add(1);
                        Token::Bracket(depth - 1)
                    }
                    ')' | ']' | '}' => {
                        depth = depth.saturating_sub(1);
                        Token::Bracket(depth)
                    }
                    '0'..='9' => {
                        while let Some(&(at, next)) =
                            chars.peek().filter(|(_, next)| next.is_ascii_digit())
                        {
                            end = at + next.len_utf8();
                            chars.next();
                        }
                        Token::Number
                    }
                    ch if ch.is_alphabetic() || ch == '_' => {
                        while let Some(&(at, next)) = chars
                            .peek()
                            .filter(|(_, next)| next.is_alphanumeric() || *next == '_')
                        {
                            end = at + next.len_utf8();
                            chars.next();
                        }
                        let word = &line[start..end];
                        let next = line[end..].chars().next();
                        if KEYWORDS.contains(&word) {
                            Token::Keyword
                        } else if next == Some('(') || next == Some('!') {
                            Token::Function
                        } else if PRIMITIVES.contains(&word) || word.starts_with(char::is_uppercase)
                        {
                            Token::Type
                        } else {
                            Token::Variable
                        }
                    }
                    ' ' => continue,
                    '&' | '*' | '+' | '=' | '-' | '>' | '<' | '!' => Token::Operator,
                    _ => Token::Punctuation,
                };
                spans.push(Span::new(start..end, token));
            }
            spans
        })
        .collect()
}

/// The stretches of the bytes `range` of `line`, from cell 0: wide characters alone; the words' kinds cut to each.
fn stretches(line: &str, range: Range<usize>, spans: &[Span]) -> Vec<Stretch> {
    let mut out = Vec::new();
    let mut cell = 0u32;
    let mut run: Option<(u32, usize)> = None;
    let close = |out: &mut Vec<Stretch>, run: (u32, usize), end: usize| {
        out.push(Stretch::new(run.0, line[run.1..end].to_owned()).spans(cut(spans, run.1..end)));
    };
    for (at, ch) in line[range.clone()].char_indices() {
        let at = range.start + at;
        if wide(ch) {
            if let Some(open) = run.take() {
                close(&mut out, open, at);
            }
            let end = at + ch.len_utf8();
            out.push(Stretch::wide(cell, ch.to_string()).spans(cut(spans, at..end)));
            cell += 2;
            continue;
        }
        run.get_or_insert((cell, at));
        cell += 1;
    }
    if let Some(open) = run {
        close(&mut out, open, range.end);
    }
    out
}

/// `spans` cut to the bytes `range`, counted from its start.
fn cut(spans: &[Span], range: Range<usize>) -> Vec<Span> {
    spans
        .iter()
        .filter_map(|span| {
            let start = span.range.start.max(range.start);
            let end = span.range.end.min(range.end);
            (start < end).then(|| Span::new(start - range.start..end - range.start, span.token))
        })
        .collect()
}

/// The blocks of the sample: the lines they start and end on.
const BLOCKS: [(usize, usize); 3] = [(3, 9), (5, 7), (11, 16)];
/// How many cells an indent is.
const INDENT: u32 = 4;
/// The block the sample folds, when it is folded.
const FOLD: (usize, usize) = (3, 9);

/// The innermost block line `line` lies inside, its head and its end not counted.
fn block_of(line: usize) -> Option<(usize, usize)> {
    BLOCKS
        .iter()
        .filter(|(start, end)| *start < line && line < *end)
        .min_by_key(|(start, end)| end - start)
        .copied()
}

/// How many cells line `line` is indented.
fn indent_of(line: usize) -> u32 {
    // The sample's lines are short: their cells fit a u32.
    SOURCE[line].chars().take_while(|ch| *ch == ' ').count() as u32
}

/// What the gutter and the guides show of line `line`'s first row, the cursor on line `current`.
fn decorated(mut row: EditorRow, line: usize, current: usize, folded: bool) -> EditorRow {
    row.guides = (0..indent_of(line).div_ceil(INDENT))
        .map(|level| level * INDENT)
        .filter(|cell| *cell < indent_of(line))
        .collect();
    row.active_guide = block_of(current)
        .filter(|(start, end)| *start < line && line < *end)
        .map(|(start, _)| indent_of(start));
    row.fold = BLOCKS.iter().find(|(start, _)| *start == line).map(|_| {
        if folded && line == FOLD.0 {
            FoldMark::Closed
        } else {
            FoldMark::Open
        }
    });
    if folded && line == FOLD.0 {
        // A count of the sample's lines: it fits a u32.
        row.folded = Some((FOLD.1 - FOLD.0 - 1) as u32);
    }
    row
}

/// Every row of the sample: its lines wrapped at [`WRAP`] cells, the number on a line's first row only, and the body
/// of [`FOLD`] left out where it is `folded`; and for each row its line and the line's byte it starts at.
pub fn rows(current: usize, folded: bool) -> Vec<(EditorRow, usize, usize)> {
    let spans = highlight(&SOURCE);
    let mut out = Vec::new();
    for (index, line) in SOURCE.iter().enumerate() {
        if folded && FOLD.0 < index && index < FOLD.1 {
            continue;
        }
        let mut starts: Vec<usize> = line
            .char_indices()
            .map(|(at, _)| at)
            .enumerate()
            .filter(|(count, _)| count % WRAP == 0)
            .map(|(_, at)| at)
            .collect();
        if starts.is_empty() {
            starts.push(0);
        }
        for (part, &start) in starts.iter().enumerate() {
            let end = starts.get(part + 1).copied().unwrap_or(line.len());
            let mut row = EditorRow {
                stretches: Arc::from(stretches(line, start..end, &spans[index])),
                gutter: (part == 0).then(|| (index + 1).to_string().into()),
                current: index == current,
                ..EditorRow::default()
            };
            if part == 0 {
                row = decorated(row, index, current, folded);
            }
            out.push((row, index, start));
        }
    }
    out
}

/// How the sample is shown: the cursor's line and the cursors, the marks, and what the view adds.
#[derive(Default)]
pub struct Sample {
    pub current: usize,
    pub cursors: Vec<EditorCursor>,
    pub marks: Vec<EditorMark>,
    /// Whether the first function's body is folded.
    pub folded: bool,
    /// Whether the minimap shows.
    pub minimap: bool,
    /// Whether the editor lies on the card itself, without a well of its own.
    pub flat: bool,
    /// Where the main cursor glides, its head and tail in cells (with a fraction) and rows of the view.
    pub glide: Option<((f32, f32), (f32, f32))>,
    /// The lines an agent changed, each with how strongly it still glows.
    pub trail: Vec<(usize, f32)>,
    /// The line the agent's flag stands at the end of, and its name.
    pub flag: Option<(usize, &'static str)>,
    /// Problems: their line, how grave, and the message shown after the line.
    pub problems: Vec<(usize, Severity, &'static str)>,
    /// Whether the pointer is a hand: ⌘ is held over a symbol.
    pub pointer_link: bool,
    /// A modal editor's mode; with one, the bottom row is kept for its command line and messages.
    pub mode: Option<EditorMode>,
    pub command_line: Option<CommandLine>,
    pub message: Option<EditorMessage>,
}

/// The minimap's runs of one row: each word a run of its kind's colour.
fn ink_of(row: &EditorRow) -> Arc<[InkRun]> {
    let mut runs = Vec::new();
    for stretch in row.stretches.iter() {
        // A wide character is two cells, whatever of it a span takes; the sample's rows fit a u32.
        let cells = |bytes: &str| -> u32 {
            match (stretch.wide, bytes.is_empty()) {
                (_, true) => 0,
                (true, false) => 2,
                (false, false) => bytes.chars().count() as u32,
            }
        };
        for span in stretch.spans.iter() {
            let from = stretch.cell + cells(&stretch.text[..span.range.start]);
            let to = from + cells(&stretch.text[span.range.clone()]);
            runs.push(InkRun {
                from,
                to,
                token: span.token,
            });
        }
    }
    runs.into()
}

/// What is in view of `sample` from row `first_row` on: `shown` rows of it, the heads of the blocks the view is
/// inside pinned at the top, and what the sample adds. A cell `cell` wide and a row `row` high place a glide.
pub fn frame(
    first_row: usize,
    shown: usize,
    sample: &Sample,
    cell: Pixels,
    row: Pixels,
) -> EditorFrame {
    let mut all = rows(sample.current, sample.folded);
    let lines: Vec<usize> = all.iter().map(|(_, line, _)| *line).collect();
    for (at, (row, line, _)) in all.iter_mut().enumerate() {
        row.trail = sample
            .trail
            .iter()
            .find(|(changed, _)| changed == line)
            .map(|(_, strength)| *strength);
        // The flag stands on the last row the line is wrapped into.
        let last = lines.get(at + 1) != Some(line);
        row.flag = sample
            .flag
            .filter(|(flagged, _)| flagged == line && last)
            .map(|(_, name)| name.into());
        let problem = sample.problems.iter().find(|(at, _, _)| at == line);
        // The sign on a line's first row, the message after its last.
        row.diagnostic = problem
            .filter(|_| row.gutter.is_some())
            .map(|(_, severity, _)| *severity);
        row.note = problem
            .filter(|_| last)
            .map(|(_, severity, text)| EditorNote {
                text: (*text).into(),
                severity: *severity,
            });
    }
    let line = SOURCE[sample.current];
    let top_line = all.get(first_row).map_or(0, |(_, line, _)| *line);
    let sticky: Vec<EditorRow> = BLOCKS
        .iter()
        .filter(|(start, end)| *start < top_line && top_line <= *end)
        .filter_map(|(start, _)| all.iter().find(|(_, line, _)| line == start))
        .map(|(row, _, _)| row.clone())
        .collect();
    let minimap = sample.minimap.then(|| {
        let rows: Vec<Arc<[InkRun]>> = all.iter().map(|(row, _, _)| ink_of(row)).collect();
        // A sample of a few rows: their count fits a float.
        Minimap {
            rows: rows.into(),
            row_px: px(MINIMAP_ROW),
            cell_px: px(MINIMAP_CELL),
            slider_top: px(MINIMAP_ROW * first_row as f32),
            slider_height: px(MINIMAP_ROW * shown as f32),
            ..Minimap::default()
        }
    });
    let at = |(cells, rows): (f32, f32)| point(cell * cells, row * rows);
    EditorFrame {
        first_row,
        total_rows: all.len(),
        rows: all
            .iter()
            .skip(first_row)
            .take(shown)
            .map(|(row, _, _)| row.clone())
            .collect(),
        gutter_cells: GUTTER,
        folding: true,
        signs: !sample.problems.is_empty(),
        pointer_link: sample.pointer_link,
        command_row: sample.mode.is_some(),
        mode: sample.mode.clone(),
        command_line: sample.command_line.clone(),
        message: sample.message.clone(),
        sticky: sticky.into(),
        minimap,
        glide: sample.glide.map(|(head, tail)| CursorGlide {
            head: at(head),
            tail: at(tail),
        }),
        ime: Some(ImeContext {
            text: line.into(),
            selection: line.len()..line.len(),
        }),
        status: format!("Line {}, column {}", sample.current + 1, 1).into(),
        cursors: sample.cursors.clone().into(),
        marks: sample.marks.clone().into(),
        ..EditorFrame::default()
    }
}

/// The row and the cells of the `nth` (from 0) `needle` in line `line` of the sample, as wrapped.
pub fn find(line: usize, needle: &str, nth: usize) -> (usize, Range<u32>) {
    let text = SOURCE[line];
    let byte = text.match_indices(needle).nth(nth).map_or(0, |(at, _)| at);
    let at = text[..byte].chars().count();
    let first = rows(0, false)
        .iter()
        .position(|(_, of, _)| *of == line)
        .unwrap_or_default();
    // The sample's lines are short: their cells fit a u32.
    let cell = (at % WRAP) as u32;
    let len = needle.chars().count() as u32;
    (first + at / WRAP, cell..cell + len)
}

/// The kinds of the words of line `line` of the sample.
pub fn spans_of(line: usize) -> Vec<Span> {
    highlight(&SOURCE).swap_remove(line)
}

/// Marks of `kind` over the whole of line `line` of the sample, a mark on each row it is wrapped into.
pub fn whole_line(line: usize, kind: MarkKind) -> Vec<EditorMark> {
    rows(0, false)
        .iter()
        .enumerate()
        .filter(|(_, (_, of, _))| *of == line)
        .map(|(row, (shown, _, _))| {
            let start = shown.stretches.first().map_or(0, |stretch| stretch.cell);
            // A row of the sample is short: its cells fit a u32.
            let end = shown.stretches.last().map_or(0, |stretch| {
                let width = if stretch.wide {
                    2
                } else {
                    stretch.text.chars().count() as u32
                };
                stretch.cell + width
            });
            mark(row, start..end, kind)
        })
        .collect()
}

/// A mode called `label` of `tone`.
pub fn mode(label: &'static str, tone: ModeTone) -> EditorMode {
    EditorMode {
        label: label.into(),
        tone,
        ..EditorMode::default()
    }
}

/// A cursor of `shape` at `cell` of row `row`.
pub fn cursor(row: usize, cell: u32, shape: CursorShape) -> EditorCursor {
    EditorCursor { row, cell, shape }
}

/// A mark of `kind` over the cells `cells` of row `row`.
pub fn mark(row: usize, cells: Range<u32>, kind: MarkKind) -> EditorMark {
    EditorMark {
        row,
        from_cell: cells.start,
        to_cell: cells.end,
        kind,
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::{MarkKind, SOURCE, Sample, WRAP, frame, rows, whole_line};

    #[test]
    fn the_long_line_wraps_and_the_ideographs_stand_alone() {
        let rows = rows(0, false);
        assert_eq!(rows.len(), SOURCE.len() + 1, "one line wraps once");
        let wrapped: Vec<_> = rows
            .iter()
            .filter(|(row, _, _)| row.gutter.is_none())
            .collect();
        assert_eq!(wrapped.len(), 1);
        let (comment, _, _) = &rows[2];
        assert!(
            comment
                .stretches
                .iter()
                .any(|stretch| stretch.wide && stretch.text == "漢")
        );
    }

    #[test]
    fn a_trail_glows_on_its_lines_and_the_flag_stands_on_the_last_row_of_its_line() {
        let sample = Sample {
            trail: vec![(12, 1.), (13, 0.5)],
            flag: Some((12, "Agent")),
            ..Sample::default()
        };
        let frame = frame(0, 30, &sample, px(8.), px(20.));
        let glowing: Vec<_> = frame
            .rows
            .iter()
            .filter(|row| row.trail.is_some())
            .collect();
        assert_eq!(glowing.len(), 3, "the long line glows on both of its rows");
        let flagged: Vec<_> = frame
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.flag.is_some())
            .map(|(at, _)| at)
            .collect();
        assert_eq!(flagged, [13], "on the row the long line goes on in");
        let scope = whole_line(12, MarkKind::FindScope);
        assert_eq!(scope.len(), 2);
        assert_eq!(scope[0].to_cell, WRAP as u32);
    }
}
