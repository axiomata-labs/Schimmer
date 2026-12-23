//! A terminal's rows as they are drawn: grounds, text, and the characters drawn by hand, each at its column. Text
//! is shaped in stretches of plain ASCII — a monospaced font sets those exactly a cell apart —, and every other
//! character alone at its own column, so a wide character, a symbol or one from a fallback font never pushes the rest
//! of its row off the grid. A screen row's drawing is kept until the row changes.

use gpui_kit::{
    App, Bounds, Font, FontStyle, FontWeight, Hsla, Pixels, Point, ShapedLine, SharedString, Size,
    StrikethroughStyle, TextAlign, TextRun, UnderlineStyle, Window, fill, point, px, size,
};

use super::{
    colour::{TermColor, TermPalette},
    glyphs,
    model::{CellWidth, TermCell},
};

/// How strongly faint text shows, of its colour.
const DIM: f32 = 0.6;
/// How thick an underline and a strike are, px.
pub(crate) const DECORATION: f32 = 1.;
/// How strongly a link's line shows while the pointer is elsewhere, of its text's colour.
const QUIET_LINK: f32 = 0.45;

/// The faces a terminal's text is set in, each at its size.
#[derive(Clone, PartialEq)]
pub(crate) struct Faces {
    /// The text's.
    pub text: Font,
    pub text_size: Pixels,
    /// The symbols' ([`glyphs::symbol`]), at the size that makes one a cell wide.
    pub symbols: Font,
    pub symbols_size: Pixels,
}

/// A row as it is drawn.
#[derive(Default)]
pub(crate) struct Row {
    /// Each stretch of text shaped, at its first column.
    texts: Vec<(u16, ShapedLine)>,
    /// Grounds of their own: from a column, so many columns, in a colour.
    grounds: Vec<(u16, u16, Hsla)>,
    /// The characters drawn by hand, at their column, in their colour.
    glyphs: Vec<(u16, char, Hsla)>,
}

/// The text's colour and the ground's (none: the terminal's own) of `cell`.
pub(crate) fn inks(cell: &TermCell, palette: &TermPalette) -> (Hsla, Option<Hsla>) {
    let mut fg = palette.resolve(cell.fg, palette.foreground);
    let mut bg =
        (cell.bg != TermColor::Default).then(|| palette.resolve(cell.bg, palette.background));
    if cell.inverse {
        let ground = bg.unwrap_or(palette.background);
        bg = Some(fg);
        // The terminal's own ground may be clear; inverted text must still be read.
        fg = Hsla { a: 1., ..ground };
    }
    if cell.dim {
        fg = fg.opacity(DIM);
    }
    (fg, bg)
}

/// `cells` laid out to be drawn, in `faces`; the cells of link `hovered` underlined, and the columns `pointed` (first
/// and last) — what a ⌘-click there opens.
pub(crate) fn row_of(
    cells: &[TermCell],
    palette: &TermPalette,
    hovered: u32,
    pointed: Option<(u16, u16)>,
    faces: &Faces,
    window: &mut Window,
) -> Row {
    let mut row = Row::default();
    // The stretch of ASCII being gathered: its first column, its text, its runs.
    let mut stretch: Option<(u16, String, Vec<TextRun>)> = None;
    let flush =
        |stretch: &mut Option<(u16, String, Vec<TextRun>)>, row: &mut Row, window: &mut Window| {
            if let Some((col, text, runs)) = stretch.take()
                && !text.trim_end().is_empty()
            {
                let shaped = window.text_system().shape_line(
                    SharedString::from(text),
                    faces.text_size,
                    &runs,
                    None,
                );
                row.texts.push((col, shaped));
            }
        };
    for (at, cell) in cells.iter().enumerate() {
        let Ok(col) = u16::try_from(at) else { break };
        if cell.width == CellWidth::Spacer {
            continue;
        }
        let (fg, bg) = inks(cell, palette);
        let cols = if cell.width == CellWidth::Wide { 2 } else { 1 };
        if let Some(bg) = bg {
            match row.grounds.last_mut() {
                Some((start, span, colour)) if *colour == bg && *start + *span == col => {
                    *span += cols
                }
                _ => row.grounds.push((col, cols, bg)),
            }
        }
        if glyphs::drawn_here(cell.ch) {
            flush(&mut stretch, &mut row, window);
            row.glyphs.push((col, cell.ch, fg));
            continue;
        }
        let (font, font_size) = face_of(cell, faces);
        let run = |len: usize| TextRun {
            len,
            font: font.clone(),
            color: fg,
            background_color: None,
            underline: underline_of(
                cell,
                fg,
                hovered,
                pointed.is_some_and(|(first, last)| (first..=last).contains(&col)),
            ),
            strikethrough: cell.strike.then_some(StrikethroughStyle {
                thickness: px(DECORATION),
                color: None,
            }),
        };
        if cell.ch.is_ascii() && cell.combining.is_none() && cell.width == CellWidth::Single {
            let (_, text, runs) = stretch.get_or_insert_with(|| (col, String::new(), Vec::new()));
            text.push(cell.ch);
            let next = run(1);
            match runs.last_mut() {
                Some(last) if same_look(last, &next) => last.len += 1,
                _ => runs.push(next),
            }
            continue;
        }
        flush(&mut stretch, &mut row, window);
        if cell.ch == ' ' && cell.combining.is_none() {
            continue;
        }
        let mut text = String::from(cell.ch);
        text.extend(cell.combining);
        let len = text.len();
        let shaped =
            window
                .text_system()
                .shape_line(SharedString::from(text), font_size, &[run(len)], None);
        row.texts.push((col, shaped));
    }
    flush(&mut stretch, &mut row, window);
    row
}

/// The face `cell` is set in and its size: a symbol's knows neither bold nor italic.
fn face_of(cell: &TermCell, faces: &Faces) -> (Font, Pixels) {
    if glyphs::symbol(cell.ch) {
        return (faces.symbols.clone(), faces.symbols_size);
    }
    let mut font = faces.text.clone();
    if cell.bold {
        font.weight = FontWeight::BOLD;
    }
    if cell.italic {
        font.style = FontStyle::Italic;
    }
    (font, faces.text_size)
}

/// How `cell` is underlined, its text in `fg`: as the program asks, and a link always — quietly, fully while the
/// pointer is on it —, and fully where it is `pointed` at with ⌘ held.
fn underline_of(cell: &TermCell, fg: Hsla, hovered: u32, pointed: bool) -> Option<UnderlineStyle> {
    let line = |color: Option<Hsla>| UnderlineStyle {
        thickness: px(DECORATION),
        color,
        wavy: false,
    };
    if cell.underline || pointed || (cell.link != 0 && cell.link == hovered) {
        Some(line(None))
    } else if cell.link != 0 {
        Some(line(Some(fg.opacity(QUIET_LINK))))
    } else {
        None
    }
}

/// Whether two runs look alike, so one may take the other's text.
fn same_look(a: &TextRun, b: &TextRun) -> bool {
    a.font == b.font
        && a.color == b.color
        && a.underline == b.underline
        && a.strikethrough.is_some() == b.strikethrough.is_some()
}

/// The bounds of `cols` columns from column `col` of the row at `origin`, on whole pixels: neighbours meet edge to
/// edge.
pub(crate) fn cells_at(
    origin: Point<Pixels>,
    cell: Size<Pixels>,
    col: u16,
    cols: u16,
) -> Bounds<Pixels> {
    let left = (f32::from(origin.x) + f32::from(cell.width) * f32::from(col)).round();
    let right = (f32::from(origin.x) + f32::from(cell.width) * f32::from(col + cols)).round();
    Bounds {
        origin: point(px(left), origin.y),
        size: size(px(right - left), cell.height),
    }
}

/// Paints `row` with its top left at `origin`, each cell `cell` large.
pub(crate) fn paint_row(
    row: &Row,
    origin: Point<Pixels>,
    cell: Size<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    for &(col, cols, colour) in &row.grounds {
        window.paint_quad(fill(cells_at(origin, cell, col, cols), colour));
    }
    for (col, line) in &row.texts {
        let at = point(origin.x + cell.width * f32::from(*col), origin.y);
        // A line that cannot be painted (its glyphs not rasterised) is left out: the next frame draws it.
        let _ = line.paint(at, cell.height, TextAlign::Left, None, window, cx);
    }
    for &(col, ch, colour) in &row.glyphs {
        let bounds = Bounds {
            origin: point(origin.x + cell.width * f32::from(col), origin.y),
            size: cell,
        };
        if let Some(shapes) = glyphs::shapes(ch, bounds) {
            glyphs::paint(&shapes, colour, window);
        }
    }
}

/// The columns of the line `line` that `start` to `end` take, both taken; none if the line holds none of them.
pub(crate) fn chosen_cols(
    start: (i64, u16),
    end: (i64, u16),
    line: i64,
    cols: u16,
) -> Option<(u16, u16)> {
    if line < start.0 || line > end.0 || cols == 0 {
        return None;
    }
    let first = if line == start.0 { start.1 } else { 0 };
    let last = if line == end.0 {
        end.1.min(cols - 1)
    } else {
        cols - 1
    };
    (first <= last).then_some((first, last))
}

#[cfg(test)]
mod tests {
    use gpui_kit::{FontStyle, FontWeight, Hsla, font, point, px, size};

    use super::{Faces, cells_at, chosen_cols, face_of, inks};
    use crate::parts::terminal::{
        colour::{TermColor, TermPalette},
        model::TermCell,
    };

    fn palette() -> TermPalette {
        TermPalette {
            ansi: [Hsla::red(); 16],
            foreground: Hsla::white(),
            background: Hsla::black().opacity(0.),
            cursor: Hsla::white(),
            selection: Hsla::white(),
        }
    }

    #[test]
    fn inverted_text_on_a_clear_ground_is_still_read() {
        let (fg, bg) = inks(&TermCell::new('x').inverse(), &palette());
        assert_eq!(bg, Some(Hsla::white()));
        assert_eq!(fg.a, 1.);
        let (fg, bg) = inks(
            &TermCell::new('x').fg(TermColor::Indexed(1)).dim(),
            &palette(),
        );
        assert_eq!(bg, None);
        assert!(fg.a < 1.);
    }

    #[test]
    fn a_symbol_is_set_in_the_symbols_face_however_the_text_is() {
        let faces = Faces {
            text: font("Text"),
            text_size: px(14.),
            symbols: font("Symbols"),
            symbols_size: px(12.),
        };
        let symbol = TermCell::new('\u{f126}').bold().italic();
        assert_eq!(face_of(&symbol, &faces), (font("Symbols"), px(12.)));
        let (text, size) = face_of(&TermCell::new('a').bold().italic(), &faces);
        assert_eq!((text.family.as_ref(), size), ("Text", px(14.)));
        assert_eq!(
            (text.weight, text.style),
            (FontWeight::BOLD, FontStyle::Italic)
        );
    }

    #[test]
    fn neighbouring_cells_meet_on_whole_pixels() {
        let (origin, cell) = (point(px(3.), px(0.)), size(px(8.4), px(17.)));
        let one = cells_at(origin, cell, 2, 1);
        let two = cells_at(origin, cell, 3, 1);
        assert_eq!(one.right(), two.left());
        assert_eq!(f32::from(one.left()).fract(), 0.);
    }

    #[test]
    fn a_choice_takes_its_columns_line_by_line() {
        assert_eq!(chosen_cols((1, 4), (3, 2), 1, 10), Some((4, 9)));
        assert_eq!(chosen_cols((1, 4), (3, 2), 2, 10), Some((0, 9)));
        assert_eq!(chosen_cols((1, 4), (3, 2), 3, 10), Some((0, 2)));
        assert_eq!(chosen_cols((1, 4), (3, 2), 4, 10), None);
        assert_eq!(chosen_cols((1, 0), (1, u16::MAX), 1, 10), Some((0, 9)));
    }
}
