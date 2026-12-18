//! How an editor is laid out and painted, a frame at a time: the gutter (numbers, folds' chevrons), the text with its
//! indent guides, marks and folds' pills, the cursors — the main one gliding where the frame says —, the heads of
//! blocks pinned at the top over all that, and the minimap at the right. Nothing here moves by itself: a glide is
//! the app's frames, one after another.

use gpui_kit::*;

use super::draw::{
    Look, char_at, layer_of, look_of, paint_row, paint_wave, row_of, severity_colour,
};
use super::model::{
    CursorShape, EditorFrame, EditorMetrics, EditorMode, EditorRow, EditorScreen, FoldMark,
    Geometry, Minimap, ModeTone, Severity,
};
use crate::parts::lines::Token;
use crate::shell::{Palette, letter_on};

/// The room between the gutter's numbers and the text, px.
const GUTTER_GAP: f32 = 16.;
/// The column of folds' chevrons beside the numbers, px, and the room before it.
const FOLD_COLUMN: f32 = 14.;
const FOLD_GAP: f32 = 4.;
/// Half a chevron's width and its thickness, px.
const CHEVRON: f32 = 3.5;
const CHEVRON_LINE: f32 = 1.25;
/// The room kept free at the right for the scrollbar, px.
const BAR_ROOM: f32 = 12.;
/// How wide the minimap is, px.
const MINIMAP_WIDTH: f32 = 96.;
/// How strongly the minimap's ink shows, of its words' colours; its slider, resting and under the pointer, of the
/// ink.
const MINIMAP_INK: f32 = 0.55;
const SLIDER: f32 = 0.06;
const SLIDER_HOVER: f32 = 0.12;
/// How thick a cursor drawn as a line is, px.
const CURSOR_LINE: f32 = 2.;
/// How strongly the cursor's line is tinted, of the ink.
const CURRENT_LINE: f32 = 0.05;
/// How much stronger a faint wash is — the cursor's line, the minimap's slider, a resting mode's pill — where the
/// system asks for more contrast.
const CONTRAST_WASH: f32 = 2.;
/// How strongly indent guides show, and the guide round the cursor, of the ink.
const GUIDE: f32 = 0.16;
const ACTIVE_GUIDE: f32 = 0.4;
/// How thick a guide is, px.
const GUIDE_LINE: f32 = 1.;
/// A fold's pill: its ground, of the ink; its room above and below inside the row, px.
const PILL: f32 = 0.10;
const PILL_INSET: f32 = 3.;
/// What a pill says: the lines are there, folded away.
const PILL_TEXT: &str = "⋯";
/// The column of problems' signs before the numbers, px; a sign's half size, a hint's dot's, px; how far a warning's
/// triangle reaches below its middle, of its half size.
const SIGN_COLUMN: f32 = 14.;
const SIGN: f32 = 3.5;
const HINT_DOT: f32 = 2.;
const TRIANGLE_FOOT: f32 = 0.8;
/// The strokes of an error's cross, px: firm enough to read as red at a glance beside a filled sign.
const CROSS_LINE: f32 = 1.75;
/// How strongly a problem's message shows after its line, of its severity's colour.
const NOTE: f32 = 0.75;
/// A link's line under a symbol: its thickness, and its room above the row's bottom, px.
const LINK_LINE: f32 = 1.;
const LINK_DROP: f32 = 2.;
/// The room before a command line's text in the bottom row, px.
pub(super) const COMMAND_PAD: f32 = 8.;
/// What stands at a command line's cursor while a register's name is awaited.
const REGISTER_QUOTE: &str = "\"";
/// The mode's pill: its text's size, of the editor's; the room beside its words, between its pieces, and from the
/// text's edges, px; its ground resting, tinted (replacing) and chosen (visual), of the ink, the accent and the
/// chosen colour; a recording's dot's half size, px.
const MODE_TEXT: f32 = 0.8;
const MODE_PAD: f32 = 8.;
const MODE_GAP: f32 = 6.;
const MODE_MARGIN: f32 = 8.;
const MODE_QUIET: f32 = 0.08;
const MODE_TINT: f32 = 0.16;
const MODE_CHOSEN: f32 = 0.24;
const REC_DOT: f32 = 3.;
/// The room between a recording's dot and its register, px.
const REC_GAP: f32 = 3.;
/// The room round the pill's group on the ground it covers the text with, px.
const UNDER_PAD: f32 = 3.;
/// A hairline: the edge above the bottom row, a pill's border, px.
const HAIRLINE: f32 = 1.;
/// How thick a snippet's stop that takes no cell is drawn, px.
const STOP_LINE: f32 = 1.5;
/// How strongly an agent's trail tints its rows at its strongest, of the accent: about as present as the cursor's
/// line.
const TRAIL: f32 = 0.14;
/// An agent's flag: its ground at its strongest, of the accent; its text's size, of the editor's; its room inside
/// left and right, and its room from the text's right edge, px.
const FLAG: f32 = 0.9;
const FLAG_TEXT: f32 = 0.8;
const FLAG_PAD: f32 = 6.;
const FLAG_MARGIN: f32 = 8.;
/// The edge under the pinned heads, of the ink, and the shadow it casts: its strength at the edge and its depth,
/// px.
const STICKY_EDGE: f32 = 0.12;
const STICKY_SHADOW: f32 = 0.16;
const STICKY_SHADOW_DEPTH: f32 = 6.;
/// A gradient's angle from its first colour to its last, degrees: top to bottom.
const SHADOW_DOWNWARD: f32 = 180.;
/// How strongly a glide's streak shows at the head; at the tail it is gone.
const STREAK: f32 = 0.45;
/// The glow round the cursor and its number: its strength, of the accent, and its blur, px.
const GLOW: f32 = 0.35;
const GLOW_BLUR: f32 = 8.;

/// How an editor is drawn this frame.
pub(super) struct Drawing {
    pub palette: Palette,
    /// The ground the rows are seen on, opaque: what covers them is filled with it.
    pub ground: Hsla,
    pub font: Font,
    pub font_size: Pixels,
    pub cell: Size<Pixels>,
    pub current_line: bool,
    /// Whether the cursor and its number glow: asked for, and the editor has the focus.
    pub glow: bool,
    pub reduce_motion: bool,
}

/// The rectangle a cursor of `shape` takes with its top left at `at`, `width` its cells' width.
fn cursor_rect(
    at: Point<Pixels>,
    shape: CursorShape,
    width: Pixels,
    height: Pixels,
) -> Bounds<Pixels> {
    match shape {
        CursorShape::Bar => Bounds::new(at, size(px(CURSOR_LINE), height)),
        CursorShape::Block => Bounds::new(at, size(width, height)),
        CursorShape::Underline => Bounds::new(
            point(at.x, at.y + height - px(CURSOR_LINE)),
            size(width, px(CURSOR_LINE)),
        ),
    }
}

/// The outline of what `rect` sweeps moving by `by`: the hull of it where it starts and where it ends.
pub(super) fn swept(rect: Bounds<Pixels>, by: Point<Pixels>) -> Vec<Point<Pixels>> {
    let corners = [
        rect.origin,
        rect.top_right(),
        rect.bottom_right(),
        rect.bottom_left(),
    ];
    let mut points: Vec<(f32, f32)> = corners
        .iter()
        .flat_map(|corner| [*corner, *corner + by])
        .map(|at| (f32::from(at.x), f32::from(at.y)))
        .collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    points.dedup();
    // Andrew's monotone chain: the lower and the upper half of the hull.
    let turn = |o: (f32, f32), a: (f32, f32), b: (f32, f32)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut hull: Vec<(f32, f32)> = Vec::new();
    for pass in [false, true] {
        let start = hull.len();
        let ordered: Vec<(f32, f32)> = if pass {
            points.iter().rev().copied().collect()
        } else {
            points.clone()
        };
        for at in ordered {
            while hull.len() >= start + 2
                && turn(hull[hull.len() - 2], hull[hull.len() - 1], at) <= 0.
            {
                hull.pop();
            }
            hull.push(at);
        }
        hull.pop();
    }
    hull.into_iter().map(|(x, y)| point(px(x), px(y))).collect()
}

/// Fills the polygon `points` in `colour`.
fn fill_polygon(points: &[Point<Pixels>], colour: impl Into<Background>, window: &mut Window) {
    let Some((first, rest)) = points.split_first() else {
        return;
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

/// A problem's sign centred on `middle`, in its severity's colour: a cross for an error, a triangle for a warning, a
/// diamond for a note, a dot for a hint — the gutter's and a hover card's alike. No problem is a disc: that is a
/// breakpoint's, which an app draws in the same gutter.
pub(super) fn paint_sign(
    severity: Severity,
    middle: Point<Pixels>,
    palette: &Palette,
    window: &mut Window,
) {
    let colour = severity_colour(severity, palette);
    let r = px(SIGN);
    match severity {
        Severity::Error => {
            let mut path = PathBuilder::stroke(px(CROSS_LINE));
            path.move_to(point(middle.x - r, middle.y - r));
            path.line_to(point(middle.x + r, middle.y + r));
            path.move_to(point(middle.x + r, middle.y - r));
            path.line_to(point(middle.x - r, middle.y + r));
            if let Ok(path) = path.build() {
                window.paint_path(path, colour);
            }
        }
        Severity::Warning => fill_polygon(
            &[
                point(middle.x, middle.y - r),
                point(middle.x + r, middle.y + r * TRIANGLE_FOOT),
                point(middle.x - r, middle.y + r * TRIANGLE_FOOT),
            ],
            colour,
            window,
        ),
        Severity::Info => fill_polygon(
            &[
                point(middle.x, middle.y - r),
                point(middle.x + r, middle.y),
                point(middle.x, middle.y + r),
                point(middle.x - r, middle.y),
            ],
            colour,
            window,
        ),
        Severity::Hint => {
            let dot = px(HINT_DOT);
            let bounds = Bounds::new(middle - point(dot, dot), size(dot * 2., dot * 2.));
            window.paint_quad(fill(bounds, colour).corner_radii(dot));
        }
    }
}

/// The first line of `text`.
fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

/// `at` cut to `text` and down to a character's start.
fn floor_to_char(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// How strongly `row`'s trail shows, kept to 0…1: none where it has none or it has faded out.
fn trail_of(row: &EditorRow) -> Option<f32> {
    row.trail
        .filter(|strength| *strength > 0.)
        .map(|strength| strength.min(1.))
}

impl Drawing {
    /// How wide the gutter is: its numbers, the column of folds, and the room before the text.
    fn gutter_width(&self, frame: &EditorFrame) -> Pixels {
        let folds = if frame.folding {
            FOLD_GAP + FOLD_COLUMN
        } else {
            0.
        };
        let signs = if frame.signs { SIGN_COLUMN } else { 0. };
        if frame.gutter_cells == 0 && !frame.folding && !frame.signs {
            return Pixels::ZERO;
        }
        (self.cell.width * f32::from(frame.gutter_cells) + px(signs + folds + GUTTER_GAP)).round()
    }

    /// Lays out and tells: where the rows, the folds and the minimap are, how many rows and cells fit, the focus.
    pub fn prepaint(
        &self,
        screen: &mut EditorScreen,
        inner: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<EditorScreen>,
    ) {
        let frame = &screen.frame;
        // The bottom row of a command line and messages: kept below the rows, or laid over the last of them.
        let bottom_row = Bounds::new(
            point(inner.left(), inner.bottom() - self.cell.height),
            size(inner.size.width, self.cell.height),
        );
        // An editor of less than two rows has no room for a bottom row.
        let room_for_row = inner.size.height >= self.cell.height * 2.;
        let (inner, command) = if !room_for_row {
            (inner, None)
        } else if frame.command_row {
            let rows = Bounds::new(
                inner.origin,
                size(
                    inner.size.width,
                    (inner.size.height - self.cell.height).max(Pixels::ZERO),
                ),
            );
            (rows, Some(bottom_row))
        } else {
            let shown = frame.command_line.is_some() || frame.message.is_some();
            (inner, shown.then_some(bottom_row))
        };
        let text_left = inner.left() + self.gutter_width(frame);
        let signs = frame
            .signs
            .then(|| Bounds::new(inner.origin, size(px(SIGN_COLUMN), inner.size.height)));
        let numbers_right = inner.left()
            + signs.map_or(Pixels::ZERO, |signs| signs.size.width)
            + self.cell.width * f32::from(frame.gutter_cells);
        let folds = frame.folding.then(|| {
            Bounds::new(
                point(numbers_right + px(FOLD_GAP), inner.top()),
                size(px(FOLD_COLUMN), inner.size.height),
            )
        });
        let bar_left = inner.right() - px(BAR_ROOM);
        let minimap = frame.minimap.as_ref().map(|_| {
            Bounds::new(
                point(bar_left - px(MINIMAP_WIDTH), inner.top()),
                size(px(MINIMAP_WIDTH), inner.size.height),
            )
        });
        let text_right = minimap.map_or(bar_left, |minimap| minimap.left());
        screen.geometry = Some(Geometry {
            inner,
            // The masks of the scrolling rooms round the editor, as it is drawn.
            seen: inner.intersect(&window.content_mask().bounds),
            text_left,
            text_right,
            command,
            signs,
            numbers_right,
            folds,
            minimap,
            cell: self.cell,
        });
        let height = f32::from(self.cell.height).max(1.);
        let mirror = &screen.mirror;
        mirror.bounds.set(inner);
        mirror.row_height.set(height);
        mirror.total_rows.set(frame.total_rows);
        // A document's rows are never so many that their height loses a pixel that matters.
        mirror
            .top
            .set(frame.first_row as f32 * height + f32::from(frame.offset));
        let rows_in = f32::from(inner.size.height) / height;
        let across = f32::from(text_right - text_left) / f32::from(self.cell.width).max(1.);
        // Counts of rows and cells on a screen: far inside what the casts keep.
        let metrics = EditorMetrics {
            rows: rows_in.floor().max(0.) as usize,
            shown: rows_in.ceil().max(0.) as usize + 1,
            cells: across.floor().max(0.) as u32,
            cell_width: self.cell.width,
            row_height: self.cell.height,
            minimap_height: minimap.map_or(Pixels::ZERO, |minimap| minimap.size.height),
        };
        if metrics.rows > 0 && screen.told_metrics != Some(metrics) {
            screen.told_metrics = Some(metrics);
            if let Some(on_resize) = screen.wiring.on_resize.clone() {
                window.defer(cx, move |window, cx| on_resize(&metrics, window, cx));
            }
        }
        // An editor in a window gone to the back has no focus either.
        let focused = screen.focus.is_focused(window) && window.is_window_active();
        if focused != screen.told_focus {
            screen.told_focus = focused;
            if !focused {
                // A composition left open would keep every key from the app: it is taken as it stands. A drag
                // held while the window went to the back ends.
                screen.finish_composing(window, cx);
                screen.end_press(window, cx);
                screen.dead = None;
                screen.after_dead = None;
            }
            if let Some(on_focus) = screen.wiring.on_focus.clone() {
                window.defer(cx, move |window, cx| on_focus(focused, window, cx));
            }
        }
    }

    pub fn paint(&self, screen: &EditorScreen, window: &mut Window, cx: &mut App) {
        let Some(geometry) = screen.geometry else {
            return;
        };
        let frame = &screen.frame;
        let inner = geometry.inner;
        // The rows end above the bottom row where it is laid over them: the editor's own ground shows there.
        let rows_bottom = geometry
            .command
            .map_or(inner.bottom(), |row| row.top().min(inner.bottom()));
        let rows_room = Bounds::from_corners(inner.origin, point(geometry.text_right, rows_bottom));
        // The rows end where the pinned heads do: the editor's own ground shows under the heads, never a row.
        let under_heads = Bounds::from_corners(
            point(inner.left(), geometry.sticky_bottom(frame)),
            point(geometry.text_right, rows_bottom),
        );
        window.with_content_mask(
            Some(ContentMask {
                bounds: under_heads,
            }),
            |window| {
                self.paint_rows(screen, &geometry, window, cx);
                self.paint_cursors(screen, &geometry, window, cx);
            },
        );
        window.with_content_mask(Some(ContentMask { bounds: rows_room }), |window| {
            self.paint_sticky(screen, &geometry, window, cx);
        });
        if let (Some(minimap), Some(bounds)) = (&frame.minimap, geometry.minimap) {
            let hovered = screen.minimap_hovered || screen.pressed_minimap;
            let shown = Bounds::from_corners(
                bounds.origin,
                point(bounds.right(), rows_bottom.max(bounds.top())),
            );
            window.with_content_mask(Some(ContentMask { bounds: shown }), |window| {
                self.paint_minimap(minimap, bounds, hovered, window);
            });
        }
        let focused = screen.focus.is_focused(window) && window.is_window_active();
        let whole = Bounds::from_corners(
            inner.origin,
            point(
                inner.right(),
                geometry.command.map_or(inner.bottom(), |row| row.bottom()),
            ),
        );
        // The mode in the bottom row where there is one; else floating at the bottom right of the text.
        let mode_left = frame.mode.as_ref().map(|mode| {
            let right = geometry.text_right - px(MODE_MARGIN);
            let middle = geometry.command.map_or(
                inner.bottom() - px(MODE_MARGIN) - self.cell.height / 2.,
                |row| row.center().y,
            );
            window.with_content_mask(Some(ContentMask { bounds: whole }), |window| {
                self.paint_mode(
                    mode,
                    point(right, middle),
                    geometry.command.is_none(),
                    window,
                    cx,
                )
            })
        });
        screen.command_cursor.set(None);
        if let Some(row) = geometry.command {
            window.paint_quad(fill(
                Bounds::new(row.origin, size(row.size.width, px(HAIRLINE))),
                self.palette.ink.opacity(STICKY_EDGE),
            ));
            // What is written ends before the mode's pill.
            let right =
                mode_left.map_or(row.right(), |left| (left - px(MODE_GAP)).min(row.right()));
            let room = Bounds::from_corners(row.origin, point(right.max(row.left()), row.bottom()));
            window.with_content_mask(Some(ContentMask { bounds: room }), |window| {
                self.paint_command_row(screen, room, focused, window, cx);
            });
        }
    }

    /// The ink as a wash this `strength`, stronger where the system asks for more contrast: for what is told from the
    /// ground by a wash alone.
    fn faint(&self, strength: f32) -> Hsla {
        self.palette.ink.opacity(if self.palette.contrast {
            strength * CONTRAST_WASH
        } else {
            strength
        })
    }

    /// What the cursor's line is tinted with: the app's scheme of code's, or a wash of the ink.
    fn line_wash(&self) -> Hsla {
        let own = self.palette.code.current_line;
        own.unwrap_or_else(|| self.faint(CURRENT_LINE))
    }

    /// The rows: the cursor's line tinted, the marks, the guides, the text, the gutter, the waves, the pills.
    fn paint_rows(
        &self,
        screen: &EditorScreen,
        geometry: &Geometry,
        window: &mut Window,
        cx: &mut App,
    ) {
        let frame = &screen.frame;
        let palette = &self.palette;
        let inner = geometry.inner;
        let shown = || {
            frame.rows.iter().enumerate().filter_map(|(at, row)| {
                let top = geometry.row_top(frame, frame.first_row + at)?;
                (top < inner.bottom()).then_some((frame.first_row + at, top, row))
            })
        };
        if self.current_line {
            for (_, top, _) in shown().filter(|(_, _, row)| row.current) {
                window.paint_quad(fill(
                    Bounds::new(
                        point(inner.left(), top),
                        size(geometry.text_right - inner.left(), self.cell.height),
                    ),
                    self.line_wash(),
                ));
            }
        }
        let room = Bounds::from_corners(
            point(geometry.text_left, inner.top()),
            point(geometry.text_right, inner.bottom()),
        );
        for (_, top, row) in shown() {
            self.paint_trail(row, top, geometry, window);
        }
        let (mut waves, mut lines) = (Vec::new(), Vec::new());
        let mut marks: Vec<_> = frame.marks.iter().collect();
        marks.sort_by_key(|mark| layer_of(mark.kind));
        for mark in marks {
            let look = look_of(mark.kind, palette);
            let cells = mark.to_cell.saturating_sub(mark.from_cell);
            // A stop that takes no cell is a line at its cell: measured as one cell, drawn at its left.
            let measured = if cells == 0 && matches!(look, Look::Stop(_)) {
                1
            } else {
                cells
            };
            // Cut to the room: a mark may reach far past it (a diagnostic to the end of a long line).
            let Some(bounds) = geometry
                .cells(frame, mark.row, mark.from_cell, measured)
                .filter(|_| measured > 0)
                .map(|bounds| bounds.intersect(&room))
                .filter(|bounds| bounds.size.width > Pixels::ZERO)
            else {
                continue;
            };
            match look {
                Look::Ground(colour) => window.paint_quad(fill(bounds, colour)),
                Look::Frame(colour) => {
                    window.paint_quad(outline(bounds, colour, BorderStyle::Solid))
                }
                Look::FramedGround(ground, edge) => {
                    window.paint_quad(fill(bounds, ground));
                    window.paint_quad(outline(bounds, edge, BorderStyle::Solid));
                }
                Look::Stop(colour) if cells == 0 => window.paint_quad(fill(
                    Bounds::new(bounds.origin, size(px(STOP_LINE), bounds.size.height)),
                    colour,
                )),
                Look::Stop(colour) => {
                    window.paint_quad(outline(bounds, colour, BorderStyle::Solid))
                }
                Look::Wave(colour) => waves.push((bounds, colour)),
                Look::Underline(colour) => lines.push((bounds, colour)),
            }
        }
        for (at, top, row) in shown() {
            self.paint_row(row, top, geometry, screen.gutter_hovered, window, cx);
            if let Some(pill) = geometry.pill(frame, at, row) {
                self.paint_pill(pill, window, cx);
            }
            self.paint_note(row, top, geometry, window, cx);
            self.paint_flag(row, top, geometry, window, cx);
        }
        for (bounds, colour) in waves {
            paint_wave(bounds, colour, window);
        }
        for (bounds, colour) in lines {
            let line = Bounds::new(
                point(bounds.left(), bounds.bottom() - px(LINK_LINE + LINK_DROP)),
                size(bounds.size.width, px(LINK_LINE)),
            );
            window.paint_quad(fill(line, colour));
        }
    }

    /// One row at `top`: its guides, its text, its gutter.
    #[allow(clippy::too_many_arguments)]
    fn paint_row(
        &self,
        row: &EditorRow,
        top: Pixels,
        geometry: &Geometry,
        gutter_hovered: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let palette = &self.palette;
        for &guide in row.guides.iter() {
            let strength = if row.active_guide == Some(guide) {
                ACTIVE_GUIDE
            } else {
                GUIDE
            };
            let left = geometry.cells_at(top, guide, 1).left();
            window.paint_quad(fill(
                Bounds::new(point(left, top), size(px(GUIDE_LINE), self.cell.height)),
                palette.ink.opacity(strength),
            ));
        }
        let drawn = row_of(
            row,
            &self.font,
            self.font_size,
            palette.ink,
            palette,
            window,
        );
        paint_row(
            &drawn,
            geometry.text_left,
            top,
            self.cell.width,
            self.cell.height,
            window,
            cx,
        );
        if let Some(label) = &row.gutter {
            self.paint_number(label, row.current, top, geometry, window, cx);
        }
        if let (Some(severity), Some(signs)) = (row.diagnostic, geometry.signs) {
            let middle = point(signs.center().x, top + self.cell.height / 2.);
            self.paint_sign(severity, middle, window);
        }
        if let (Some(mark), Some(folds)) = (row.fold, geometry.folds)
            && (mark == FoldMark::Closed || gutter_hovered)
        {
            let middle = point(folds.center().x, top + self.cell.height / 2.);
            self.paint_chevron(mark, middle, window);
        }
    }

    /// A row's number in the gutter, right-aligned in its cells: the cursor's line firmer, and glowing where asked.
    #[allow(clippy::too_many_arguments)]
    fn paint_number(
        &self,
        label: &SharedString,
        current: bool,
        top: Pixels,
        geometry: &Geometry,
        window: &mut Window,
        cx: &mut App,
    ) {
        let colour = self.palette.number(current);
        let run = TextRun {
            len: label.len(),
            font: self.font.clone(),
            color: colour,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_line(label.clone(), self.font_size, &[run], None);
        let at = point(geometry.numbers_right - shaped.width, top);
        if current && self.glow {
            self.paint_glow(
                Bounds::new(at, size(shaped.width, self.cell.height)),
                window,
            );
        }
        let _ = shaped.paint(at, self.cell.height, TextAlign::Left, None, window, cx);
    }

    /// A problem's sign centred on `middle`, its shape telling as much as its colour: a cross for an error, a
    /// triangle for a warning, a diamond for information, a small dot for a hint.
    fn paint_sign(&self, severity: Severity, middle: Point<Pixels>, window: &mut Window) {
        paint_sign(severity, middle, &self.palette, window);
    }

    /// A problem's message after `row`'s text, its first line, quiet in its severity's colour.
    fn paint_note(
        &self,
        row: &EditorRow,
        top: Pixels,
        geometry: &Geometry,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(note) = &row.note else {
            return;
        };
        let text: SharedString = note
            .text
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned()
            .into();
        if text.is_empty() {
            return;
        }
        let at = geometry.cells_at(top, Geometry::note_cell(row), 1).origin;
        if at.x >= geometry.text_right {
            return;
        }
        let run = TextRun {
            len: text.len(),
            font: self.font.clone(),
            color: severity_colour(note.severity, &self.palette).opacity(NOTE),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_line(text, self.font_size, &[run], None);
        let _ = shaped.paint(at, self.cell.height, TextAlign::Left, None, window, cx);
    }

    /// The bottom row: a command being written with its cursor, or a message.
    fn paint_command_row(
        &self,
        screen: &EditorScreen,
        row: Bounds<Pixels>,
        focused: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let frame = &screen.frame;
        let palette = &self.palette;
        let left = row.left() + px(COMMAND_PAD);
        let shape = |text: SharedString, colour: Hsla, window: &mut Window| {
            let run = TextRun {
                len: text.len(),
                font: self.font.clone(),
                color: colour,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(text, self.font_size, &[run], None)
        };
        if let Some(line) = &frame.command_line {
            let written: SharedString = format!("{}{}", line.prompt, first_line(&line.text)).into();
            let cursor_at = line.prompt.len() + floor_to_char(first_line(&line.text), line.cursor);
            let shaped = shape(written, palette.ink, window);
            let cursor_x = shaped.x_for_index(cursor_at);
            // A long command scrolls so its cursor stays in view.
            let room = row.size.width - px(COMMAND_PAD * 2.);
            let shift = (cursor_x + self.cell.width - room).max(Pixels::ZERO);
            let at = point(left - shift, row.top());
            let _ = shaped.paint(at, self.cell.height, TextAlign::Left, None, window, cx);
            let x = at.x + cursor_x;
            screen.command_cursor.set(Some(Bounds::new(
                point(x, row.top()),
                size(self.cell.width, self.cell.height),
            )));
            if line.waiting_register {
                let quote = shape(REGISTER_QUOTE.into(), palette.accent, window);
                let _ = quote.paint(
                    point(x, row.top()),
                    self.cell.height,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
            let bar = Bounds::new(point(x, row.top()), size(px(CURSOR_LINE), self.cell.height));
            if !focused {
                window.paint_quad(fill(bar, palette.quiet));
            } else if screen.blink_on {
                window.paint_quad(fill(bar, palette.accent));
            }
        } else if let Some(message) = &frame.message {
            let colour = if message.error {
                palette.danger
            } else {
                palette.ink
            };
            let shaped = shape(first_line(&message.text).to_owned().into(), colour, window);
            let _ = shaped.paint(
                point(left, row.top()),
                self.cell.height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
        }
    }

    /// The mode's pill with its right end at `right_middle`'s x, centred on its y; before it what is half typed,
    /// before that the register a macro is recorded into. On the editor's ground, opaque, where it `floats` over the
    /// text.
    fn paint_mode(
        &self,
        mode: &EditorMode,
        right_middle: Point<Pixels>,
        floats: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Pixels {
        let palette = &self.palette;
        let font = window.text_style().font();
        let font_size = self.font_size * MODE_TEXT;
        let shape = |text: SharedString, colour: Hsla, window: &mut Window| {
            let run = TextRun {
                len: text.len(),
                font: font.clone(),
                color: colour,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(text, font_size, &[run], None)
        };
        let (ground, ink, edge) = match mode.tone {
            ModeTone::Normal => (self.faint(MODE_QUIET), palette.quiet, None),
            ModeTone::Insert => (palette.accent, palette.accent_ink, None),
            ModeTone::Replace => (
                palette.accent.opacity(MODE_TINT),
                palette.accent,
                Some(palette.accent),
            ),
            ModeTone::Visual => (palette.chosen.opacity(MODE_CHOSEN), palette.ink, None),
        };
        let label = shape(mode.label.clone(), ink, window);
        let height = self.cell.height - px(PILL_INSET * 2.);
        let pill_width = label.width + px(MODE_PAD * 2.);
        let top = right_middle.y - height / 2.;
        let pill = Bounds::new(
            point(right_middle.x - pill_width, top),
            size(pill_width, height),
        );
        let pending =
            (!mode.pending.is_empty()).then(|| shape(mode.pending.clone(), palette.quiet, window));
        let recording = mode
            .recording
            .as_ref()
            .map(|register| shape(register.clone(), palette.danger, window));
        let mut left = pill.left();
        let pending_at = pending.as_ref().map(|shaped| {
            left -= shaped.width + px(MODE_GAP);
            left
        });
        let recording_at = recording.as_ref().map(|shaped| {
            left -= shaped.width + px(REC_DOT * 2. + REC_GAP + MODE_GAP);
            left
        });
        if floats {
            let under = Bounds::from_corners(
                point(left - px(MODE_GAP), top - px(UNDER_PAD)),
                point(pill.right() + px(UNDER_PAD), pill.bottom() + px(UNDER_PAD)),
            );
            // Opaque: the text under the pill does not show through.
            window.paint_quad(fill(under, self.ground).corner_radii(under.size.height / 2.));
        }
        let mut quad = fill(pill, ground).corner_radii(height / 2.);
        if let Some(edge) = edge {
            quad = quad.border_widths(px(HAIRLINE)).border_color(edge);
        }
        window.paint_quad(quad);
        let text_top = right_middle.y - self.cell.height / 2.;
        let _ = label.paint(
            point(pill.left() + px(MODE_PAD), text_top),
            self.cell.height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
        if let (Some(shaped), Some(x)) = (pending, pending_at) {
            let _ = shaped.paint(
                point(x, text_top),
                self.cell.height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
        }
        if let (Some(shaped), Some(x)) = (recording, recording_at) {
            let dot = px(REC_DOT);
            let centre = point(x + dot, right_middle.y);
            window.paint_quad(
                fill(
                    Bounds::new(centre - point(dot, dot), size(dot * 2., dot * 2.)),
                    palette.danger,
                )
                .corner_radii(dot),
            );
            let text_x = x + dot * 2. + px(REC_GAP);
            let _ = shaped.paint(
                point(text_x, text_top),
                self.cell.height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
        }
        left
    }

    /// A fold's chevron centred on `middle`: pointing right while closed, down while open.
    fn paint_chevron(&self, mark: FoldMark, middle: Point<Pixels>, window: &mut Window) {
        let (half, step) = (px(CHEVRON), px(CHEVRON / 2.));
        let points = match mark {
            FoldMark::Closed => [
                point(middle.x - step, middle.y - half),
                point(middle.x + step, middle.y),
                point(middle.x - step, middle.y + half),
            ],
            FoldMark::Open => [
                point(middle.x - half, middle.y - step),
                point(middle.x, middle.y + step),
                point(middle.x + half, middle.y - step),
            ],
        };
        let mut path = PathBuilder::stroke(px(CHEVRON_LINE));
        path.move_to(points[0]);
        path.line_to(points[1]);
        path.line_to(points[2]);
        if let Ok(path) = path.build() {
            window.paint_path(path, self.palette.quiet);
        }
    }

    /// A fold's pill in `bounds`: a quiet ground and the sign of what lies folded.
    fn paint_pill(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let inset = Bounds::new(
            point(bounds.left(), bounds.top() + px(PILL_INSET)),
            size(bounds.size.width, bounds.size.height - px(PILL_INSET * 2.)),
        );
        window.paint_quad(
            fill(inset, self.palette.ink.opacity(PILL)).corner_radii(inset.size.height / 2.),
        );
        let run = TextRun {
            len: PILL_TEXT.len(),
            font: self.font.clone(),
            color: self.palette.quiet,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped =
            window
                .text_system()
                .shape_line(PILL_TEXT.into(), self.font_size, &[run], None);
        let at = point(bounds.center().x - shaped.width / 2., bounds.top());
        let _ = shaped.paint(at, self.cell.height, TextAlign::Left, None, window, cx);
    }

    /// The glow an agent's change leaves on `row` at `top`, across the whole row.
    fn paint_trail(&self, row: &EditorRow, top: Pixels, geometry: &Geometry, window: &mut Window) {
        let Some(strength) = trail_of(row) else {
            return;
        };
        let inner = geometry.inner;
        window.paint_quad(fill(
            Bounds::new(
                point(inner.left(), top),
                size(geometry.text_right - inner.left(), self.cell.height),
            ),
            self.palette.accent.opacity(TRAIL * strength),
        ));
    }

    /// The name of the agent that changed `row`, in a pill at the right end of its row, fading with its trail.
    fn paint_flag(
        &self,
        row: &EditorRow,
        top: Pixels,
        geometry: &Geometry,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (Some(name), Some(strength)) = (&row.flag, trail_of(row)) else {
            return;
        };
        // A name is one line: what follows a break is not shown.
        let name: SharedString = name.lines().next().unwrap_or_default().to_owned().into();
        if name.is_empty() {
            return;
        }
        // A name is words, not code: set in the window's own typeface.
        let font = window.text_style().font();
        let font_size = self.font_size * FLAG_TEXT;
        let run = TextRun {
            len: name.len(),
            font,
            color: self.palette.accent_ink.opacity(strength),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_line(name, font_size, &[run], None);
        let width = shaped.width + px(FLAG_PAD * 2.);
        let right = geometry.text_right - px(FLAG_MARGIN);
        let pill = Bounds::new(
            point(
                (right - width).max(geometry.text_left),
                top + px(PILL_INSET),
            ),
            size(width, self.cell.height - px(PILL_INSET * 2.)),
        );
        window.paint_quad(
            fill(pill, self.palette.accent.opacity(FLAG * strength))
                .corner_radii(pill.size.height / 2.),
        );
        let at = point(pill.left() + px(FLAG_PAD), top);
        let _ = shaped.paint(at, self.cell.height, TextAlign::Left, None, window, cx);
    }

    /// A soft glow of the accent round `bounds`.
    fn paint_glow(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        window.paint_drop_shadows(
            bounds,
            Corners::all(px(CURSOR_LINE)),
            &[BoxShadow {
                color: self.palette.cursor().opacity(GLOW),
                offset: point(Pixels::ZERO, Pixels::ZERO),
                blur_radius: px(GLOW_BLUR),
                spread_radius: Pixels::ZERO,
                inset: false,
            }],
        );
    }

    /// The cursors: their shape while focused and blinking on, the main one where it glides with its streak, a
    /// frame without the focus; what an input method composes at the first.
    fn paint_cursors(
        &self,
        screen: &EditorScreen,
        geometry: &Geometry,
        window: &mut Window,
        cx: &mut App,
    ) {
        let frame = &screen.frame;
        let focused = screen.focus.is_focused(window) && window.is_window_active();
        let colour = self.palette.cursor();
        let letter = letter_on(colour, self.ground);
        let origin = point(geometry.text_left, geometry.inner.top());
        for (index, cursor) in frame.cursors.iter().enumerate() {
            let under = cursor
                .row
                .checked_sub(frame.first_row)
                .and_then(|at| frame.rows.get(at))
                .and_then(|row| char_at(row, cursor.cell));
            let cells = if under.as_ref().is_some_and(|(_, wide)| *wide) {
                2
            } else {
                1
            };
            // A glide is the app's while the cursor moves, with the focus or not; under reduced motion the cursor
            // is where it goes at once.
            let glide = frame.glide.filter(|_| index == 0 && !self.reduce_motion);
            let place = match glide {
                Some(glide) => Some(Bounds::new(
                    origin + glide.head,
                    size(self.cell.width * cells as f32, self.cell.height),
                )),
                None => geometry.cells(frame, cursor.row, cursor.cell, cells),
            };
            let Some(place) = place else {
                continue;
            };
            if index == 0
                && let Some(marked) = &screen.marked
            {
                self.paint_marked(&marked.text, place, self.ground, window, cx);
                continue;
            }
            let rect = cursor_rect(
                place.origin,
                cursor.shape,
                place.size.width,
                place.size.height,
            );
            if let Some(glide) = glide.filter(|glide| glide.tail != glide.head) {
                let tail = cursor_rect(
                    origin + glide.tail,
                    cursor.shape,
                    place.size.width,
                    place.size.height,
                );
                self.paint_streak(tail, rect.origin - tail.origin, window);
            }
            if !focused {
                window.paint_quad(outline(place, colour, BorderStyle::Solid));
                continue;
            }
            if !screen.blink_on && glide.is_none() {
                continue;
            }
            if self.glow && index == 0 {
                self.paint_glow(rect, window);
            }
            window.paint_quad(fill(rect, colour));
            // On its way the block stands over other characters than its cell's: drawn plain.
            if cursor.shape == CursorShape::Block
                && glide.is_none()
                && let Some((text, _)) = under.filter(|(text, _)| !text.trim().is_empty())
            {
                // The character under the block, as if cut out of it.
                let run = TextRun {
                    len: text.len(),
                    font: self.font.clone(),
                    color: letter,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let shaped = window
                    .text_system()
                    .shape_line(text, self.font_size, &[run], None);
                let _ = shaped.paint(
                    place.origin,
                    self.cell.height,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
        }
    }

    /// The streak a gliding cursor leaves: what `tail` sweeps moving by `by`, fading out toward the tail.
    fn paint_streak(&self, tail: Bounds<Pixels>, by: Point<Pixels>, window: &mut Window) {
        let (dx, dy) = (f32::from(by.x), f32::from(by.y));
        // A gradient's angle as CSS counts it: 0° up, 90° right — here the way from the tail to the head.
        let angle = dx.atan2(-dy).to_degrees();
        let streak = linear_gradient(
            angle,
            linear_color_stop(self.palette.cursor().opacity(0.), 0.),
            linear_color_stop(self.palette.cursor().opacity(STREAK), 1.),
        );
        fill_polygon(&swept(tail, by), streak, window);
    }

    /// What an input method composes, underlined over the ground at `place`.
    fn paint_marked(
        &self,
        marked: &str,
        place: Bounds<Pixels>,
        ground: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) {
        let run = TextRun {
            len: marked.len(),
            font: self.font.clone(),
            color: self.palette.ink,
            background_color: None,
            underline: Some(UnderlineStyle {
                thickness: px(1.),
                color: None,
                wavy: false,
            }),
            strikethrough: None,
        };
        let shaped = window.text_system().shape_line(
            SharedString::from(marked.to_owned()),
            self.font_size,
            &[run],
            None,
        );
        window.paint_quad(fill(
            Bounds::new(place.origin, size(shaped.width, self.cell.height)),
            ground,
        ));
        let _ = shaped.paint(
            place.origin,
            self.cell.height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
    }

    /// The heads of the blocks the view is inside, pinned at the top over the rows, an edge and a shadow under them.
    fn paint_sticky(
        &self,
        screen: &EditorScreen,
        geometry: &Geometry,
        window: &mut Window,
        cx: &mut App,
    ) {
        let frame = &screen.frame;
        if frame.sticky.is_empty() {
            return;
        }
        let inner = geometry.inner;
        let width = geometry.text_right - inner.left();
        let bottom = geometry.sticky_bottom(frame);
        for (row, (top, room)) in frame.sticky.iter().zip(geometry.sticky_rooms(frame)) {
            window.with_content_mask(Some(ContentMask { bounds: room }), |window| {
                if self.current_line && row.current {
                    window.paint_quad(fill(room, self.line_wash()));
                }
                self.paint_row(row, top, geometry, screen.gutter_hovered, window, cx);
            });
        }
        window.paint_quad(fill(
            Bounds::new(point(inner.left(), bottom - px(1.)), size(width, px(1.))),
            self.palette.ink.opacity(STICKY_EDGE),
        ));
        // A soft shadow under the edge, fading downward over the rows.
        window.paint_quad(fill(
            Bounds::new(
                point(inner.left(), bottom),
                size(width, px(STICKY_SHADOW_DEPTH)),
            ),
            linear_gradient(
                SHADOW_DOWNWARD,
                linear_color_stop(hsla(0., 0., 0., STICKY_SHADOW), 0.),
                linear_color_stop(hsla(0., 0., 0., 0.), 1.),
            ),
        ));
    }

    /// The minimap in `bounds`: each run of ink a small block in its word's colour, and the slider over it.
    fn paint_minimap(
        &self,
        minimap: &Minimap,
        bounds: Bounds<Pixels>,
        hovered: bool,
        window: &mut Window,
    ) {
        let palette = &self.palette;
        for (at, runs) in minimap.rows.iter().enumerate() {
            // A minimap's rows in view are a few hundred: the count is far inside what a float keeps.
            let top = bounds.top() - minimap.first_offset + minimap.row_px * at as f32;
            if top >= bounds.bottom() {
                break;
            }
            for run in runs.iter().filter(|run| run.to > run.from) {
                let colour = if run.token == Token::Plain {
                    palette.ink
                } else {
                    run.token.look(palette).color.unwrap_or(palette.ink)
                };
                let left = bounds.left() + minimap.cell_px * run.from as f32;
                let width = minimap.cell_px * (run.to - run.from) as f32;
                window.paint_quad(fill(
                    Bounds::new(point(left, top), size(width, minimap.row_px)),
                    colour.opacity(MINIMAP_INK),
                ));
            }
        }
        let strength = if hovered { SLIDER_HOVER } else { SLIDER };
        window.paint_quad(fill(
            Bounds::new(
                point(bounds.left(), bounds.top() + minimap.slider_top),
                size(bounds.size.width, minimap.slider_height),
            ),
            self.faint(strength),
        ));
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, point, px, size};

    use std::sync::Arc;

    use super::{swept, trail_of};
    use crate::parts::editor::draw::layer_of;
    use crate::parts::editor::model::MarkKind;
    use crate::parts::editor::model::{EditorFrame, EditorRow, Geometry};

    #[test]
    fn a_rect_moved_sweeps_a_hexagon_and_a_still_one_itself() {
        let rect = Bounds::new(point(px(0.), px(0.)), size(px(2.), px(10.)));
        assert_eq!(swept(rect, point(px(0.), px(0.))).len(), 4);
        let hull = swept(rect, point(px(20.), px(5.)));
        assert_eq!(hull.len(), 6, "{hull:?}");
        assert!(hull.contains(&point(px(0.), px(0.))));
        assert!(hull.contains(&point(px(22.), px(15.))));
    }

    #[test]
    fn a_cell_is_seen_only_where_the_page_round_the_editor_shows_it() {
        let inner = Bounds::new(point(px(0.), px(0.)), size(px(400.), px(200.)));
        let geometry = |seen| Geometry {
            inner,
            seen,
            text_left: px(40.),
            text_right: px(380.),
            command: None,
            signs: None,
            numbers_right: px(30.),
            folds: None,
            minimap: None,
            cell: size(px(8.), px(20.)),
        };
        let frame = EditorFrame {
            total_rows: 10,
            ..EditorFrame::default()
        };
        let whole = geometry(inner);
        assert!(whole.seen_cell(&frame, 2, 3).is_some());
        // The page scrolled the editor's top half away: its upper rows hang nothing, its lower ones do.
        let lower_half = Bounds::new(point(px(0.), px(100.)), size(px(400.), px(100.)));
        assert!(geometry(lower_half).seen_cell(&frame, 2, 3).is_none());
        assert!(geometry(lower_half).seen_cell(&frame, 7, 3).is_some());
        // The page scrolled it out of view altogether.
        let gone = inner.intersect(&Bounds::new(
            point(px(0.), px(900.)),
            size(px(400.), px(100.)),
        ));
        assert!(geometry(gone).seen_cell(&frame, 2, 3).is_none());
        assert!(
            whole.cells(&frame, 2, 3, 1).is_some(),
            "the cell is still in the editor's own view"
        );
    }

    #[test]
    fn a_head_pushed_up_slides_under_the_one_above_and_no_further_than_a_row() {
        let geometry = Geometry {
            inner: Bounds::new(point(px(0.), px(0.)), size(px(400.), px(200.))),
            seen: Bounds::new(point(px(0.), px(0.)), size(px(400.), px(200.))),
            text_left: px(40.),
            text_right: px(380.),
            command: None,
            signs: None,
            numbers_right: px(30.),
            folds: None,
            minimap: None,
            cell: size(px(8.), px(20.)),
        };
        let frame = EditorFrame {
            sticky: Arc::from([EditorRow::default(), EditorRow::default()]),
            sticky_push: px(-10.),
            ..EditorFrame::default()
        };
        let rooms = geometry.sticky_rooms(&frame);
        assert_eq!(rooms[0].1.top(), px(0.));
        assert_eq!(rooms[1].0, px(10.), "the inner head's top, pushed");
        assert_eq!(
            rooms[1].1.top(),
            px(20.),
            "it shows only below the outer one"
        );
        assert_eq!(geometry.sticky_bottom(&frame), px(30.));
        let far = EditorFrame {
            sticky_push: px(-500.),
            ..frame
        };
        assert_eq!(
            geometry.sticky_bottom(&far),
            px(20.),
            "pushed a row at most: gone under the outer one"
        );
    }

    #[test]
    fn a_trail_is_kept_to_its_range_and_marks_lie_in_their_order() {
        let glowing = |trail| {
            trail_of(&EditorRow {
                trail,
                ..EditorRow::default()
            })
        };
        assert_eq!(glowing(Some(3.)), Some(1.));
        assert_eq!(glowing(Some(0.)), None, "faded out");
        assert_eq!(glowing(Some(f32::NAN)), None);
        assert_eq!(glowing(None), None);
        let order = [
            MarkKind::FindScope,
            MarkKind::Match,
            MarkKind::MatchCurrent,
            MarkKind::Selection,
            MarkKind::SnippetStop,
        ];
        assert!(
            order
                .windows(2)
                .all(|pair| layer_of(pair[0]) < layer_of(pair[1]))
        );
    }
}
