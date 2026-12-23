//! The characters a terminal draws itself rather than from the font: box drawing (U+2500–257F), block elements
//! (U+2580–259F) and the Powerline separators of a prompt (U+E0B0–E0BF). A font draws them inside its own em square,
//! so neighbours meant to join leave gaps or meet a pixel off; drawn to the cell, they join edge to edge, whatever the
//! font. Each is a few shapes in the cell: filled rectangles on whole pixels, polygons, and curves laid as points.

use gpui_kit::{Bounds, Hsla, PathBuilder, Pixels, Point, Window, fill, point, px, size};

/// How thick a light line is, px; a heavy line is twice as thick, a double line two light lines a light line apart.
const LIGHT: f32 = 1.;
/// How much of its stretch a dash of a dashed line takes.
const DASH_SHARE: f32 = 0.6;
/// How many points lay a quarter of a curve: enough that it reads round at a cell's size.
const CURVE_POINTS: usize = 8;
/// How strongly the three shades fill their cell: light, medium, dark.
const SHADES: [f32; 3] = [0.25, 0.5, 0.75];

/// The box-drawing characters U+2500–257F, each packed: the weight of its arm up, right, down and left in two bits
/// each (0 none, 1 light, 2 heavy, 3 double), how many dashes it is cut into from bit 8, and from bit 12 what it is
/// beside arms: 1 a rounded corner, 2 and 3 a diagonal rising and falling, 4 both. Made from the characters' Unicode
/// names.
const BOX: [u16; 128] = [
    0x0044, 0x0088, 0x0011, 0x0022, 0x0344, 0x0388, 0x0311, 0x0322, 0x0444, 0x0488, 0x0411, 0x0422,
    0x0014, 0x0018, 0x0024, 0x0028, 0x0050, 0x0090, 0x0060, 0x00a0, 0x0005, 0x0009, 0x0006, 0x000a,
    0x0041, 0x0081, 0x0042, 0x0082, 0x0015, 0x0019, 0x0016, 0x0025, 0x0026, 0x001a, 0x0029, 0x002a,
    0x0051, 0x0091, 0x0052, 0x0061, 0x0062, 0x0092, 0x00a1, 0x00a2, 0x0054, 0x0094, 0x0058, 0x0098,
    0x0064, 0x00a4, 0x0068, 0x00a8, 0x0045, 0x0085, 0x0049, 0x0089, 0x0046, 0x0086, 0x004a, 0x008a,
    0x0055, 0x0095, 0x0059, 0x0099, 0x0056, 0x0065, 0x0066, 0x0096, 0x005a, 0x00a5, 0x0069, 0x009a,
    0x00a9, 0x00a6, 0x006a, 0x00aa, 0x0244, 0x0288, 0x0211, 0x0222, 0x00cc, 0x0033, 0x001c, 0x0034,
    0x003c, 0x00d0, 0x0070, 0x00f0, 0x000d, 0x0007, 0x000f, 0x00c1, 0x0043, 0x00c3, 0x001d, 0x0037,
    0x003f, 0x00d1, 0x0073, 0x00f3, 0x00dc, 0x0074, 0x00fc, 0x00cd, 0x0047, 0x00cf, 0x00dd, 0x0077,
    0x00ff, 0x1014, 0x1050, 0x1041, 0x1005, 0x2000, 0x3000, 0x4000, 0x0040, 0x0001, 0x0004, 0x0010,
    0x0080, 0x0002, 0x0008, 0x0020, 0x0048, 0x0021, 0x0084, 0x0012,
];

/// A shape a character is drawn with.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Shape {
    /// A rectangle filled at an opacity.
    Rect(Bounds<Pixels>, f32),
    /// A polygon, filled.
    Fill(Vec<Point<Pixels>>),
    /// A line through points, a light line thick.
    Stroke(Vec<Point<Pixels>>),
}

/// The shapes `ch` is drawn with in `cell`; none for a character the font draws.
pub(crate) fn shapes(ch: char, cell: Bounds<Pixels>) -> Option<Vec<Shape>> {
    match u32::from(ch) {
        code @ 0x2500..=0x257f => Some(boxed(BOX[(code - 0x2500) as usize], cell)),
        0x2580..=0x259f => block(ch, cell),
        code @ 0xe0b0..=0xe0bf => Some(powerline(code, cell)),
        _ => None,
    }
}

/// Whether `ch` is drawn by [`shapes`].
pub(crate) fn drawn_here(ch: char) -> bool {
    matches!(u32::from(ch), 0x2500..=0x259f | 0xe0b0..=0xe0bf)
}

/// Whether `ch` is a symbol of a prompt or a file list, as a Nerd Font (version 3) has them: from the private use
/// areas, and the signs for power. It is drawn from [`crate::font::SYMBOLS`], also the few a typeface for text may
/// have: they look alike then, whichever face an app chose.
pub(crate) fn symbol(ch: char) -> bool {
    matches!(u32::from(ch), 0x23fb..=0x23fe | 0x2b58 | 0xe000..=0xf533 | 0xf0001..=0xf1af0)
        && !drawn_here(ch)
}

/// Paints `shapes` in `colour`.
pub(crate) fn paint(shapes: &[Shape], colour: Hsla, window: &mut Window) {
    for shape in shapes {
        match shape {
            Shape::Rect(bounds, opacity) => {
                window.paint_quad(fill(*bounds, colour.opacity(*opacity)))
            }
            Shape::Fill(points) => {
                let Some((first, rest)) = points.split_first() else {
                    continue;
                };
                let mut path = PathBuilder::fill();
                path.move_to(*first);
                for at in rest {
                    path.line_to(*at);
                }
                path.close();
                if let Ok(path) = path.build() {
                    window.paint_path(path, colour);
                }
            }
            Shape::Stroke(points) => {
                let Some((first, rest)) = points.split_first() else {
                    continue;
                };
                let mut path = PathBuilder::stroke(px(LIGHT));
                path.move_to(*first);
                for at in rest {
                    path.line_to(*at);
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, colour);
                }
            }
        }
    }
}

/// A rectangle from `x0`, `y0` to `x1`, `y1`, on whole pixels: two cells round the edge they share alike, so they
/// meet without a seam or an overlap.
fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Shape {
    let (x0, y0, x1, y1) = (x0.round(), y0.round(), x1.round(), y1.round());
    Shape::Rect(
        Bounds {
            origin: point(px(x0), px(y0)),
            size: size(px((x1 - x0).max(0.)), px((y1 - y0).max(0.))),
        },
        1.,
    )
}

/// The cell's edges and its middle, the middle on a whole pixel.
struct Frame {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    x: f32,
    y: f32,
}

impl Frame {
    fn of(cell: Bounds<Pixels>) -> Self {
        let (left, top) = (f32::from(cell.origin.x), f32::from(cell.origin.y));
        let (right, bottom) = (
            left + f32::from(cell.size.width),
            top + f32::from(cell.size.height),
        );
        Self {
            left,
            top,
            right,
            bottom,
            x: ((left + right) / 2.).floor(),
            y: ((top + bottom) / 2.).floor(),
        }
    }
}

/// A box-drawing character packed as in [`BOX`].
fn boxed(code: u16, cell: Bounds<Pixels>) -> Vec<Shape> {
    let frame = Frame::of(cell);
    let arm = |shift: u16| (code >> shift) & 0b11;
    let (up, right, down, left) = (arm(0), arm(2), arm(4), arm(6));
    let dashes = (code >> 8) & 0b1111;
    match code >> 12 {
        1 => return vec![rounded(&frame, up != 0, right != 0)],
        2 => {
            return vec![Shape::Stroke(vec![
                pt(frame.right, frame.top),
                pt(frame.left, frame.bottom),
            ])];
        }
        3 => {
            return vec![Shape::Stroke(vec![
                pt(frame.left, frame.top),
                pt(frame.right, frame.bottom),
            ])];
        }
        4 => {
            return vec![
                Shape::Stroke(vec![
                    pt(frame.right, frame.top),
                    pt(frame.left, frame.bottom),
                ]),
                Shape::Stroke(vec![
                    pt(frame.left, frame.top),
                    pt(frame.right, frame.bottom),
                ]),
            ];
        }
        _ => {}
    }
    if dashes > 0 {
        return dashed(&frame, dashes, if left != 0 { left } else { up }, left != 0);
    }
    // How far a crossing line reaches each way from the middle: an arm starts there, so it meets the line across.
    let reach = |weight: u16| match weight {
        0 => 0.,
        1 => 0.,
        2 => LIGHT / 2.,
        _ => LIGHT,
    };
    let across_vertical = reach(up.max(down));
    let across_horizontal = reach(left.max(right));
    let mut shapes = Vec::new();
    // Each arm: its lines (one, or two for a double), from the middle to the edge.
    let lines = |weight: u16| -> Vec<(f32, f32)> {
        match weight {
            0 => vec![],
            1 => vec![(0., LIGHT)],
            2 => vec![(-LIGHT / 2., LIGHT * 1.5)],
            _ => vec![(-LIGHT, 0.), (LIGHT, 2. * LIGHT)],
        }
    };
    for (from, to) in lines(left) {
        shapes.push(rect(
            frame.left,
            frame.y + from,
            frame.x + across_vertical + LIGHT,
            frame.y + to,
        ));
    }
    for (from, to) in lines(right) {
        shapes.push(rect(
            frame.x - across_vertical,
            frame.y + from,
            frame.right,
            frame.y + to,
        ));
    }
    for (from, to) in lines(up) {
        shapes.push(rect(
            frame.x + from,
            frame.top,
            frame.x + to,
            frame.y + across_horizontal + LIGHT,
        ));
    }
    for (from, to) in lines(down) {
        shapes.push(rect(
            frame.x + from,
            frame.y - across_horizontal,
            frame.x + to,
            frame.bottom,
        ));
    }
    shapes
}

/// A dashed line of `weight` cut into `dashes`, across the cell (`horizontal`) or down it.
fn dashed(frame: &Frame, dashes: u16, weight: u16, horizontal: bool) -> Vec<Shape> {
    let (from, to) = if weight == 2 {
        (-LIGHT / 2., LIGHT * 1.5)
    } else {
        (0., LIGHT)
    };
    let (start, end) = if horizontal {
        (frame.left, frame.right)
    } else {
        (frame.top, frame.bottom)
    };
    let stretch = (end - start) / f32::from(dashes);
    (0..dashes)
        .map(|dash| {
            let a = start + f32::from(dash) * stretch;
            let b = a + stretch * DASH_SHARE;
            if horizontal {
                rect(a, frame.y + from, b, frame.y + to)
            } else {
                rect(frame.x + from, a, frame.x + to, b)
            }
        })
        .collect()
}

/// A rounded corner joining the middle of the edge it opens to (`up` or down, `right` or left), a quarter of a
/// circle round the corner it turns at.
fn rounded(frame: &Frame, up: bool, right: bool) -> Shape {
    let x = frame.x + LIGHT / 2.;
    let y = frame.y + LIGHT / 2.;
    let edge_x = if right { frame.right } else { frame.left };
    let edge_y = if up { frame.top } else { frame.bottom };
    let radius = (edge_x - x).abs().min((edge_y - y).abs());
    let (side, rise) = (if right { 1. } else { -1. }, if up { -1. } else { 1. });
    // From the vertical edge's middle to where the curve begins, round, then on to the horizontal edge's middle.
    let centre = (x + side * radius, y + rise * radius);
    let mut points = vec![pt(x, edge_y)];
    for step in 0..=CURVE_POINTS {
        let angle = std::f32::consts::FRAC_PI_2 * step as f32 / CURVE_POINTS as f32;
        points.push(pt(
            centre.0 - side * radius * angle.cos(),
            centre.1 - rise * radius * angle.sin(),
        ));
    }
    points.push(pt(edge_x, y));
    Shape::Stroke(points)
}

/// A block element: parts of the cell filled, or the whole at a shade.
fn block(ch: char, cell: Bounds<Pixels>) -> Option<Vec<Shape>> {
    let frame = Frame::of(cell);
    let (w, h) = (frame.right - frame.left, frame.bottom - frame.top);
    let part = |x0: f32, y0: f32, x1: f32, y1: f32| {
        rect(
            frame.left + x0 * w,
            frame.top + y0 * h,
            frame.left + x1 * w,
            frame.top + y1 * h,
        )
    };
    let code = u32::from(ch);
    let eighth = |n: u32| n as f32 / 8.;
    Some(match code {
        0x2580 => vec![part(0., 0., 1., 0.5)],
        // Lower one eighth to full block.
        0x2581..=0x2588 => vec![part(0., 1. - eighth(code - 0x2580), 1., 1.)],
        // Left seven eighths to left one eighth.
        0x2589..=0x258f => vec![part(0., 0., eighth(0x2590 - code), 1.)],
        0x2590 => vec![part(0.5, 0., 1., 1.)],
        0x2591..=0x2593 => match rect(frame.left, frame.top, frame.right, frame.bottom) {
            Shape::Rect(bounds, _) => vec![Shape::Rect(bounds, SHADES[(code - 0x2591) as usize])],
            _ => return None,
        },
        0x2594 => vec![part(0., 0., 1., 0.125)],
        0x2595 => vec![part(0.875, 0., 1., 1.)],
        _ => {
            // The quadrants, as which of upper left, upper right, lower left, lower right they fill.
            let quarters: [bool; 4] = match code {
                0x2596 => [false, false, true, false],
                0x2597 => [false, false, false, true],
                0x2598 => [true, false, false, false],
                0x2599 => [true, false, true, true],
                0x259a => [true, false, false, true],
                0x259b => [true, true, true, false],
                0x259c => [true, true, false, true],
                0x259d => [false, true, false, false],
                0x259e => [false, true, true, false],
                0x259f => [false, true, true, true],
                _ => return None,
            };
            let corners = [(0., 0.), (0.5, 0.), (0., 0.5), (0.5, 0.5)];
            quarters
                .iter()
                .zip(corners)
                .filter(|(on, _)| **on)
                .map(|(_, (x, y))| part(x, y, x + 0.5, y + 0.5))
                .collect()
        }
    })
}

/// A Powerline separator: a triangle or a half of an ellipse, filled or as a line, or a slant.
fn powerline(code: u32, cell: Bounds<Pixels>) -> Vec<Shape> {
    let frame = Frame::of(cell);
    let (l, t, r, b) = (frame.left, frame.top, frame.right, frame.bottom);
    let middle = (t + b) / 2.;
    let shape = |points: Vec<Point<Pixels>>, filled: bool| {
        if filled {
            Shape::Fill(points)
        } else {
            Shape::Stroke(points)
        }
    };
    let filled = code.is_multiple_of(2);
    match code {
        0xe0b0 | 0xe0b1 => vec![shape(vec![pt(l, t), pt(r, middle), pt(l, b)], filled)],
        0xe0b2 | 0xe0b3 => vec![shape(vec![pt(r, t), pt(l, middle), pt(r, b)], filled)],
        0xe0b4..=0xe0b7 => {
            // The flat side on the edge toward its segment, the round one bulging away from it.
            let (flat, bulge) = if code <= 0xe0b5 { (l, r) } else { (r, l) };
            let steps = 2 * CURVE_POINTS;
            let points = (0..=steps)
                .map(|step| {
                    let angle = std::f32::consts::PI * step as f32 / steps as f32;
                    pt(
                        flat + (bulge - flat) * angle.sin(),
                        middle - (middle - t) * angle.cos(),
                    )
                })
                .collect();
            vec![shape(points, filled)]
        }
        0xe0b8 => vec![Shape::Fill(vec![pt(l, t), pt(r, b), pt(l, b)])],
        0xe0ba => vec![Shape::Fill(vec![pt(r, t), pt(r, b), pt(l, b)])],
        0xe0bc => vec![Shape::Fill(vec![pt(l, t), pt(r, t), pt(l, b)])],
        0xe0be => vec![Shape::Fill(vec![pt(l, t), pt(r, t), pt(r, b)])],
        0xe0b9 | 0xe0bf => vec![Shape::Stroke(vec![pt(l, t), pt(r, b)])],
        _ => vec![Shape::Stroke(vec![pt(r, t), pt(l, b)])],
    }
}

fn pt(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, point, px, size};

    use super::{Shape, drawn_here, shapes, symbol};

    fn cell(x: f32) -> Bounds<gpui_kit::Pixels> {
        Bounds {
            origin: point(px(x), px(20.)),
            size: size(px(8.4), px(17.)),
        }
    }

    /// Whether `shape` stays inside `cell`, a light line's width of slack for strokes on its edge.
    fn inside(shape: &Shape, cell: Bounds<gpui_kit::Pixels>) -> bool {
        let slack = px(1.);
        let fits = |at: gpui_kit::Point<gpui_kit::Pixels>| {
            at.x >= cell.left() - slack
                && at.x <= cell.right() + slack
                && at.y >= cell.top() - slack
                && at.y <= cell.bottom() + slack
        };
        match shape {
            Shape::Rect(bounds, _) => fits(bounds.origin) && fits(bounds.bottom_right()),
            Shape::Fill(points) | Shape::Stroke(points) => points.iter().all(|at| fits(*at)),
        }
    }

    #[test]
    fn every_character_of_the_three_ranges_is_drawn_inside_its_cell() {
        let ranges = [0x2500..=0x259f_u32, 0xe0b0..=0xe0bf];
        for code in ranges.into_iter().flatten() {
            let ch = char::from_u32(code).expect("a character");
            assert!(drawn_here(ch));
            let drawn = shapes(ch, cell(3.)).unwrap_or_else(|| panic!("U+{code:04X} is drawn"));
            assert!(!drawn.is_empty(), "U+{code:04X} draws something");
            assert!(
                drawn.iter().all(|shape| inside(shape, cell(3.))),
                "U+{code:04X} stays in its cell"
            );
        }
        assert!(shapes('a', cell(0.)).is_none());
    }

    #[test]
    fn a_horizontal_line_meets_its_neighbour_without_a_seam() {
        let (one, two) = (cell(0.), cell(8.4));
        let end = |shapes: Vec<Shape>| match &shapes[..] {
            [Shape::Rect(left, _), Shape::Rect(right, _)] => (left.left(), right.right()),
            other => panic!("two arms: {other:?}"),
        };
        let (_, first_end) = end(shapes('─', one).expect("drawn"));
        let (second_start, _) = end(shapes('─', two).expect("drawn"));
        assert_eq!(first_end, second_start);
    }

    #[test]
    fn a_full_block_fills_its_cell_and_a_shade_only_partly() {
        let full = shapes('█', cell(0.)).expect("drawn");
        assert_eq!(full.len(), 1);
        let shade = shapes('▒', cell(0.)).expect("drawn");
        assert!(matches!(shade[..], [Shape::Rect(_, opacity)] if opacity == 0.5));
        assert_eq!(
            shapes('▚', cell(0.)).expect("drawn").len(),
            2,
            "two quadrants"
        );
    }

    #[test]
    fn a_prompts_symbols_are_the_symbol_fonts_and_its_separators_drawn_here() {
        for ch in ['\u{f179}', '\u{e0a0}', '\u{f0633}', '\u{23fb}'] {
            assert!(symbol(ch) && !drawn_here(ch), "{ch:?}");
        }
        for ch in ['\u{e0b0}', '\u{e0bf}', '─'] {
            assert!(!symbol(ch) && drawn_here(ch), "{ch:?}");
        }
        for ch in ['a', '✔', '説', '😀', '\u{f8ff}'] {
            assert!(!symbol(ch), "{ch:?}");
        }
    }
}
