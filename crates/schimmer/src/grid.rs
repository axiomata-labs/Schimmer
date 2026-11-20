//! The grid inside a slab (`docs/plans/library.md` Q11): twelve columns measured by the width the grid itself is
//! given — the slab's, not the window's — so a card says how many it spans at each size and a slab laid narrow by the
//! shell lays its cards out narrow, wherever in the window it stands.
//!
//! ```ignore
//! Grid::new("figures")
//!     .cell(Cell::new(visible).span(12).at(Size::Wide, 6).at(Size::Huge, 4))
//!     .cell(Cell::new(place).span(12).at(Size::Wide, 6).at(Size::Huge, 4))
//!     .cell(Cell::new(trend).span(12).at(Size::Huge, 4))
//! ```
//!
//! The width is measured as the grid is drawn and kept, by the grid's id, for the frames after; a change is laid out in
//! the next frame. Only the very first frame of a grid, before any measure, lays the cells out as at
//! [`Size::Narrow`] — one under the other, which is never wrong, only plain. A page shown again finds its width kept.
//!
//! The grid's id is unique in the app: two grids of one id would measure into one place. Its parent gives it a
//! definite width (a slab, a column), since the cells' widths are taken from the grid's own.

use std::collections::HashMap;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// How many columns the grid has.
pub const COLUMNS: u8 = 12;
/// The gap between two cells, across and down, px.
pub const GAP: f32 = 16.;
/// How far the measured width may move before the cells are laid out again: less is a rounding, not a resize, px.
const MEASURE_TOLERANCE: f32 = 0.5;
/// The widths the sizes begin at, px.
const MEDIUM_FROM: f32 = 560.;
const WIDE_FROM: f32 = 820.;
const HUGE_FROM: f32 = 1100.;

/// How much room a grid has, by its own width. Each size begins at its [`Size::from`] width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    /// Less than [`Size::Medium`]: a narrow slab or a drawer.
    Narrow,
    /// Two cards side by side, about.
    Medium,
    /// Three.
    Wide,
    /// Four, or a card and its neighbours with room to spare.
    Huge,
}

impl Size {
    const ALL: [Size; 4] = [Size::Narrow, Size::Medium, Size::Wide, Size::Huge];

    /// The least width this size begins at, px.
    pub const fn from(self) -> f32 {
        match self {
            Size::Narrow => 0.,
            Size::Medium => MEDIUM_FROM,
            Size::Wide => WIDE_FROM,
            Size::Huge => HUGE_FROM,
        }
    }

    /// The size a grid `width` wide has.
    pub fn of(width: f32) -> Self {
        Self::ALL
            .into_iter()
            .rev()
            .find(|size| width >= size.from())
            .unwrap_or(Size::Narrow)
    }
}

/// How wide a cell spanning `span` columns is in a grid `width` wide, its share of the gaps included; floored to a
/// whole pixel so a row of cells never sums to more than the width and breaks early.
pub fn span_width(width: f32, span: u8) -> f32 {
    let span = span.clamp(1, COLUMNS);
    let column = (width - GAP * f32::from(COLUMNS - 1)) / f32::from(COLUMNS);
    (column * f32::from(span) + GAP * f32::from(span - 1))
        .max(0.)
        .floor()
}

/// A card in the grid: what it spans at each size.
pub struct Cell {
    content: AnyElement,
    /// What it spans from [`Size::Narrow`] up, unless a larger size says otherwise.
    span: u8,
    at: Vec<(Size, u8)>,
}

impl Cell {
    /// A cell spanning the whole width at every size, until told otherwise.
    pub fn new(content: impl IntoElement) -> Self {
        Self {
            content: content.into_any_element(),
            span: COLUMNS,
            at: Vec::new(),
        }
    }

    /// The columns it spans at every size (1 to 12).
    pub fn span(mut self, span: u8) -> Self {
        self.span = span.clamp(1, COLUMNS);
        self
    }

    /// The columns it spans from `size` up, until a larger size says otherwise.
    pub fn at(mut self, size: Size, span: u8) -> Self {
        self.at.retain(|(at, _)| *at != size);
        self.at.push((size, span.clamp(1, COLUMNS)));
        self
    }

    /// What it spans in a grid of `size`.
    pub fn span_at(&self, size: Size) -> u8 {
        self.at
            .iter()
            .filter(|(at, _)| *at <= size)
            .max_by_key(|(at, _)| *at)
            .map_or(self.span, |(_, span)| *span)
    }
}

/// Twelve columns, measured by the grid's own width; cells flow in rows and break where a row is full.
#[derive(IntoElement)]
pub struct Grid {
    id: ElementId,
    cells: Vec<Cell>,
}

impl Grid {
    /// `id` keeps the grid's measured width while the app runs: unique among the app's grids.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            cells: Vec::new(),
        }
    }

    /// A cell after the others.
    pub fn cell(mut self, cell: Cell) -> Self {
        self.cells.push(cell);
        self
    }

    /// Cells after the others, in order.
    pub fn cells(mut self, cells: impl IntoIterator<Item = Cell>) -> Self {
        self.cells.extend(cells);
        self
    }
}

/// The grids' widths as last measured, by their ids: kept while a grid is not shown, so it comes back laid out.
#[derive(Default)]
struct Measures(HashMap<ElementId, f32>);

impl Global for Measures {}

impl RenderOnce for Grid {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Grid { id, cells } = self;
        let known = cx
            .try_global::<Measures>()
            .and_then(|measures| measures.0.get(&id).copied());
        let size = known.map_or(Size::Narrow, Size::of);
        let room = known.unwrap_or(0.);
        let measured = id.clone();
        div()
            .id(id)
            .relative()
            .w_full()
            .min_w_0()
            .flex()
            .flex_wrap()
            .gap(px(GAP))
            .children(cells.into_iter().map(|cell| {
                let span = cell.span_at(size);
                div()
                    .flex_none()
                    .min_w_0()
                    .when(known.is_some() && span < COLUMNS, |slot| {
                        slot.w(px(span_width(room, span)))
                    })
                    .when(known.is_none() || span >= COLUMNS, |slot| slot.w_full())
                    .child(cell.content)
            }))
            // Measures the grid as it is laid out; a width that changed is laid out in the next frame — asked for
            // with a frame of its own, since a refresh asked for while drawing is dropped.
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let now = f32::from(bounds.size.width);
                        let measures = cx.default_global::<Measures>();
                        let was = measures.0.get(&measured).copied();
                        if was.is_none_or(|was| (was - now).abs() > MEASURE_TOLERANCE) {
                            measures.0.insert(measured, now);
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI's glob brings its own `test` attribute.
    use super::{COLUMNS, Cell, GAP, Size, span_width};
    use gpui_kit::div;

    #[test]
    fn the_size_follows_the_grid_s_own_width() {
        assert_eq!(Size::of(0.), Size::Narrow);
        assert_eq!(Size::of(559.), Size::Narrow);
        assert_eq!(Size::of(560.), Size::Medium);
        assert_eq!(Size::of(900.), Size::Wide);
        assert_eq!(Size::of(2000.), Size::Huge);
    }

    #[test]
    fn a_cell_spans_what_the_largest_size_up_to_the_grid_s_says() {
        let cell = Cell::new(div())
            .span(12)
            .at(Size::Wide, 6)
            .at(Size::Huge, 4);
        assert_eq!(cell.span_at(Size::Narrow), 12);
        assert_eq!(cell.span_at(Size::Medium), 12);
        assert_eq!(cell.span_at(Size::Wide), 6);
        assert_eq!(cell.span_at(Size::Huge), 4);
        let later = Cell::new(div()).at(Size::Huge, 3).at(Size::Medium, 6);
        assert_eq!(
            later.span_at(Size::Wide),
            6,
            "the order they are given in does not matter"
        );
        assert_eq!(later.span_at(Size::Huge), 3);
    }

    #[test]
    fn spans_out_of_range_are_held_to_one_and_twelve() {
        assert_eq!(Cell::new(div()).span(0).span_at(Size::Narrow), 1);
        assert_eq!(Cell::new(div()).span(40).span_at(Size::Narrow), 12);
    }

    #[test]
    fn cells_that_share_a_row_never_sum_to_more_than_its_width() {
        for width in [560., 777., 1000., 1333.] {
            for span in [1u8, 2, 3, 4, 6] {
                let per_row = COLUMNS / span;
                let row =
                    span_width(width, span) * f32::from(per_row) + GAP * f32::from(per_row - 1);
                assert!(row <= width, "{per_row} × {span} columns in {width}: {row}");
                assert!(
                    row > width - f32::from(per_row),
                    "and leave no more than a pixel each"
                );
            }
        }
        assert_eq!(span_width(1000., 12), 1000.);
    }
}
