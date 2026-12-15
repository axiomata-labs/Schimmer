//! An editor's rows as they are drawn: each stretch's plain ASCII shaped as one run, so a font's ligatures stay, and
//! every other character alone at its own cell — so a character from a fallback font never pushes the rest of its
//! row off the grid of cells the app's core counts in.

use std::ops::Range;

use gpui_kit::{
    App, Bounds, Font, HighlightStyle, Hsla, PathBuilder, Pixels, Point, ShapedLine, SharedString,
    TextAlign, TextRun, Window, point, px,
};
use unicode_segmentation::UnicodeSegmentation as _;

use super::model::{EditorRow, MarkKind, Severity, Stretch};
use crate::parts::lines::{Token, code_colours, kept};
use crate::shell::Palette;

/// How a selection shows: the chosen colour, faint enough to read the words through it — as in a field.
const SELECTION: f32 = 0.24;
/// How strongly a search's matches show, and the one it stands on, of the warning's colour.
const MATCH: f32 = 0.22;
const MATCH_CURRENT: f32 = 0.45;
/// How strongly the cursor's word shows where it occurs again, of the ink.
const WORD: f32 = 0.10;
/// How strongly a bracket pair's frame shows, of the ink.
const BRACKET_FRAME: f32 = 0.45;
/// How strongly the room a search looks in shows, of the chosen colour.
const FIND_SCOPE: f32 = 0.14;
/// How strongly the frame round the match a search stands on shows, of the warning's colour.
const MATCH_FRAME: f32 = 0.85;
/// How strongly a snippet's stop shows, of the ink.
const SNIPPET_STOP: f32 = 0.45;
/// How strongly a hint's line shows, of the quiet ink.
const HINT: f32 = 0.7;
/// A waved line's height from crest to trough, the length of one wave, and its thickness, px.
const WAVE_HEIGHT: f32 = 2.;
const WAVE_LENGTH: f32 = 4.;
const WAVE_LINE: f32 = 1.;

/// A row as it is drawn: each piece of text shaped, at its cell.
#[derive(Default)]
pub(crate) struct Row {
    pub texts: Vec<(u32, ShapedLine)>,
}

/// The pieces of `stretch`: a run of ASCII from its cell, or one character alone at its cell — each with its bytes.
pub(crate) fn pieces(stretch: &Stretch) -> Vec<(u32, Range<usize>)> {
    let text = stretch.text.as_str();
    if stretch.wide {
        return vec![(stretch.cell, 0..text.len())];
    }
    let mut out: Vec<(u32, Range<usize>)> = Vec::new();
    let mut ascii: Option<(u32, Range<usize>)> = None;
    for (at, (start, grapheme)) in text.grapheme_indices(true).enumerate() {
        // A row is never so long that its cells pass a u32.
        let cell = stretch.cell + u32::try_from(at).unwrap_or(u32::MAX - stretch.cell);
        let range = start..start + grapheme.len();
        if grapheme.len() == 1 && grapheme.is_ascii() {
            match &mut ascii {
                Some((_, run)) => run.end = range.end,
                None => ascii = Some((cell, range)),
            }
            continue;
        }
        out.extend(ascii.take());
        out.push((cell, range));
    }
    out.extend(ascii);
    out
}

/// The cell the character at the end of `stretch` reaches to, the last not taken.
pub(crate) fn end_of(stretch: &Stretch) -> u32 {
    if stretch.wide {
        return stretch.cell + 2;
    }
    let count = stretch.text.graphemes(true).count();
    stretch.cell + u32::try_from(count).unwrap_or(u32::MAX - stretch.cell)
}

/// The character at cell `cell` of `row`, and whether it is wide.
pub(crate) fn char_at(row: &EditorRow, cell: u32) -> Option<(SharedString, bool)> {
    let stretch = row
        .stretches
        .iter()
        .find(|stretch| stretch.cell <= cell && cell < end_of(stretch))?;
    if stretch.wide {
        return Some((stretch.text.clone(), true));
    }
    let at = usize::try_from(cell - stretch.cell).ok()?;
    let grapheme = stretch.text.graphemes(true).nth(at)?;
    Some((SharedString::from(grapheme.to_owned()), false))
}

/// The runs of the bytes `range` of `stretch`: its words' kinds laid on `font` in `ink`.
fn runs(
    stretch: &Stretch,
    range: &Range<usize>,
    font: &Font,
    ink: Hsla,
    palette: &Palette,
) -> Vec<TextRun> {
    let text = stretch.text.as_str();
    let mut spans: Vec<(Range<usize>, Token)> = stretch
        .spans
        .iter()
        .filter_map(|span| kept(&span.range, text).map(|kept| (kept, span.token)))
        .filter_map(|(span, token)| {
            let start = span.start.max(range.start);
            let end = span.end.min(range.end);
            (start < end).then_some((start..end, token))
        })
        .collect();
    spans.sort_by_key(|(span, _)| span.start);
    let run = |len: usize, look: HighlightStyle| TextRun {
        len,
        font: Font {
            weight: look.font_weight.unwrap_or(font.weight),
            style: look.font_style.unwrap_or(font.style),
            ..font.clone()
        },
        color: look.color.unwrap_or(ink),
        background_color: look.background_color,
        underline: look.underline,
        strikethrough: look.strikethrough,
    };
    let mut out = Vec::new();
    let mut at = range.start;
    for (span, token) in spans {
        if span.start < at {
            continue;
        }
        if span.start > at {
            out.push(run(span.start - at, HighlightStyle::default()));
        }
        out.push(run(span.len(), token.look(palette)));
        at = span.end;
    }
    if at < range.end {
        out.push(run(range.end - at, HighlightStyle::default()));
    }
    out
}

/// `row` laid out to be drawn, in `font` at `font_size`, its plain text in `ink`.
pub(crate) fn row_of(
    row: &EditorRow,
    font: &Font,
    font_size: Pixels,
    ink: Hsla,
    palette: &Palette,
    window: &mut Window,
) -> Row {
    let mut out = Row::default();
    for stretch in row.stretches.iter() {
        for (cell, range) in pieces(stretch) {
            let piece = &stretch.text[range.clone()];
            if piece.trim().is_empty() {
                continue;
            }
            let runs = runs(stretch, &range, font, ink, palette);
            let shaped = window.text_system().shape_line(
                SharedString::from(piece.to_owned()),
                font_size,
                &runs,
                None,
            );
            out.texts.push((cell, shaped));
        }
    }
    out
}

/// Paints `row` with its text starting at `left`, its top at `top`, each cell `cell_width` wide and `height` high.
pub(crate) fn paint_row(
    row: &Row,
    left: Pixels,
    top: Pixels,
    cell_width: Pixels,
    height: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    for (cell, line) in &row.texts {
        // A row is never so long that its cells lose a pixel as a float.
        let at = point(left + cell_width * *cell as f32, top);
        // A line that cannot be painted (its glyphs not rasterised) is left out: the next frame draws it.
        let _ = line.paint(at, height, TextAlign::Left, None, window, cx);
    }
}

/// How a mark is drawn.
pub(crate) enum Look {
    /// A ground under its cells.
    Ground(Hsla),
    /// A frame round its cells.
    Frame(Hsla),
    /// A waved line under its cells.
    Wave(Hsla),
    /// A ground under its cells and a frame round them.
    FramedGround(Hsla, Hsla),
    /// A frame round its cells, or a thin upright line at its cell where it takes none.
    Stop(Hsla),
    /// A straight line under its cells, as under a link.
    Underline(Hsla),
}

/// Which marks lie over which: the room a search looks in lowest, then the cursor's word, the matches, the one the
/// search stands on, what is chosen, a bracket pair, a snippet's stops; waves and a link's line go over the text.
pub(crate) fn layer_of(kind: MarkKind) -> u8 {
    match kind {
        MarkKind::FindScope => 0,
        MarkKind::WordHighlight => 1,
        MarkKind::Match => 2,
        MarkKind::MatchCurrent => 3,
        MarkKind::Selection => 4,
        MarkKind::BracketPair => 5,
        MarkKind::SnippetStop => 6,
        MarkKind::Error | MarkKind::Warning | MarkKind::Info | MarkKind::Hint | MarkKind::Link => 7,
    }
}

/// How a mark of `kind` looks on `palette`.
pub(crate) fn look_of(kind: MarkKind, palette: &Palette) -> Look {
    match kind {
        MarkKind::Selection => Look::Ground(
            palette
                .code
                .selection
                .unwrap_or(palette.chosen.opacity(SELECTION)),
        ),
        MarkKind::Match => Look::Ground(palette.warning.opacity(MATCH)),
        MarkKind::MatchCurrent => Look::FramedGround(
            palette.warning.opacity(MATCH_CURRENT),
            palette.warning.opacity(MATCH_FRAME),
        ),
        MarkKind::FindScope => Look::Ground(palette.chosen.opacity(FIND_SCOPE)),
        MarkKind::SnippetStop => Look::Stop(palette.ink.opacity(SNIPPET_STOP)),
        MarkKind::WordHighlight => Look::Ground(palette.ink.opacity(WORD)),
        MarkKind::BracketPair => Look::Frame(palette.ink.opacity(BRACKET_FRAME)),
        MarkKind::Error => Look::Wave(severity_colour(Severity::Error, palette)),
        MarkKind::Warning => Look::Wave(severity_colour(Severity::Warning, palette)),
        MarkKind::Info => Look::Wave(severity_colour(Severity::Info, palette)),
        MarkKind::Hint => Look::Wave(severity_colour(Severity::Hint, palette)),
        MarkKind::Link => Look::Underline(palette.ink),
    }
}

/// The colour of a problem of `severity`: the roles of danger and warning, the code's information, a hint quieter.
pub(crate) fn severity_colour(severity: Severity, palette: &Palette) -> Hsla {
    match severity {
        Severity::Error => palette.danger,
        Severity::Warning => palette.warning,
        Severity::Info => code_colours(palette.dark).info,
        Severity::Hint => palette.quiet.opacity(HINT),
    }
}

/// A waved line along the bottom of `bounds`.
pub(crate) fn paint_wave(bounds: Bounds<Pixels>, colour: Hsla, window: &mut Window) {
    let bottom = f32::from(bounds.bottom()) - WAVE_LINE;
    let (left, right) = (f32::from(bounds.left()), f32::from(bounds.right()));
    let mut path = PathBuilder::stroke(px(WAVE_LINE));
    path.move_to(point(px(left), px(bottom)));
    let mut x = left;
    let mut up = true;
    while x < right {
        x = (x + WAVE_LENGTH / 2.).min(right);
        let y = if up { bottom - WAVE_HEIGHT } else { bottom };
        path.line_to(Point::new(px(x), px(y)));
        up = !up;
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{char_at, end_of, pieces};
    use crate::parts::editor::model::{EditorRow, Stretch};

    #[test]
    fn ascii_keeps_together_and_every_other_character_stands_alone_at_its_cell() {
        let stretch = Stretch::new(4, "a=>é b\u{301}c");
        assert_eq!(
            pieces(&stretch),
            vec![(4, 0..3), (7, 3..5), (8, 5..6), (9, 6..9), (10, 9..10)]
        );
        assert_eq!(end_of(&stretch), 11);
        assert_eq!(pieces(&Stretch::wide(2, "漢")), vec![(2, 0..3)]);
        assert_eq!(end_of(&Stretch::wide(2, "漢")), 4);
    }

    #[test]
    fn the_character_under_a_cell_is_found_wide_or_not() {
        let row = EditorRow {
            stretches: Arc::from([
                Stretch::new(0, "ab"),
                Stretch::wide(2, "漢"),
                Stretch::new(4, "é"),
            ]),
            ..EditorRow::default()
        };
        assert_eq!(
            char_at(&row, 1).map(|(text, _)| text.to_string()),
            Some("b".into())
        );
        assert_eq!(char_at(&row, 3), Some(("漢".into(), true)));
        assert_eq!(
            char_at(&row, 4).map(|(text, _)| text.to_string()),
            Some("é".into())
        );
        assert_eq!(char_at(&row, 5), None);
    }
}
