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

/// The width a column of [`Columns`] keeps unless asked for another, px: a card with its words still fits.
const COLUMN_LEAST: f32 = 300.;

/// Cards in columns that each fill from the top — masonry: a short card beside a long one leaves no hole, the next
/// card goes under the short one. As many columns as fit at [`Columns::min_column`] wide in the room's own width,
/// [`GAP`] apart; each card goes into the column that is shortest at its turn, in order.
///
/// Widths and heights are measured as they are drawn and kept by the ids, as [`Grid`] keeps its width. The cards are
/// dealt out by their heights once every height has been measured at the present number of columns, and then not
/// again until that number changes: a card that grows (a section opened) stays in its column, a card added goes into
/// the shortest, and nothing jumps away under the pointer. Before any measure, the cards stand in one column for a
/// frame.
///
/// The id is unique among the app's columns and grids, a card's key among the cards of its columns. The cards bring
/// their own ground. The columns take a definite width from their parent (a slab, a column), since they are counted
/// from their own.
#[derive(IntoElement)]
pub struct Columns {
    id: ElementId,
    least: f32,
    items: Vec<(ElementId, AnyElement)>,
}

impl Columns {
    /// `id` keeps the measures while the app runs: unique among the app's columns and grids.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            least: COLUMN_LEAST,
            items: Vec::new(),
        }
    }

    /// The least width of a column, px: there are as many columns as fit at this width.
    pub fn min_column(mut self, least: f32) -> Self {
        self.least = least;
        self
    }

    /// A card after the others; `key` keeps its height and its column, unique among the cards.
    pub fn item(mut self, key: impl Into<ElementId>, content: impl IntoElement) -> Self {
        self.items.push((key.into(), content.into_any_element()));
        self
    }

    /// Cards after the others, in order, each with its key.
    pub fn items<K: Into<ElementId>, E: IntoElement>(
        mut self,
        items: impl IntoIterator<Item = (K, E)>,
    ) -> Self {
        self.items.extend(
            items
                .into_iter()
                .map(|(key, content)| (key.into(), content.into_any_element())),
        );
        self
    }
}

/// The narrowest a column may be asked to be, px: less would split the room into slivers.
const COLUMN_NARROWEST: f32 = 48.;

/// How many columns at least `least` wide — never less than [`COLUMN_NARROWEST`] — fit in `width` with `gap`
/// between them: one at the least.
fn column_count(width: f32, least: f32, gap: f32) -> usize {
    let least = least.max(COLUMN_NARROWEST);
    // Truncated on purpose: a column that would not fit whole is no column.
    (((width + gap) / (least + gap)).floor() as usize).max(1)
}

/// Where each of `keys` stands among `count` columns: a card kept in a column that still is stays there, every other
/// goes in order into the column whose kept cards are shortest by `heights`. Without any height, the cards are dealt
/// round in turn.
fn placed(
    keys: &[ElementId],
    heights: &HashMap<ElementId, f32>,
    count: usize,
    kept: &HashMap<ElementId, usize>,
) -> HashMap<ElementId, usize> {
    let mut filled = vec![0f32; count];
    let mut placed = HashMap::new();
    let blind = keys.iter().all(|key| !heights.contains_key(key));
    for (index, key) in keys.iter().enumerate() {
        let column = match kept.get(key) {
            Some(&column) if column < count => column,
            _ if blind => index % count,
            _ => (0..count)
                .min_by(|a, b| filled[*a].total_cmp(&filled[*b]))
                .unwrap_or(0),
        };
        filled[column] += heights.get(key).copied().unwrap_or(0.) + GAP;
        placed.insert(key.clone(), column);
    }
    placed
}

/// A card's height as last measured, and how many columns there were then: a height measured at another count is
/// stale — the card was wider or narrower, its words wrapped otherwise.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Height {
    px: f32,
    at: usize,
}

/// What a [`Columns`] keeps from frame to frame: its width, its cards' heights, where they stand, and whether they
/// were dealt by heights measured at the count they stand in.
#[derive(Default)]
struct Laid {
    width: Option<f32>,
    heights: HashMap<ElementId, Height>,
    count: usize,
    columns: HashMap<ElementId, usize>,
    settled: bool,
}

/// Every [`Columns`]' measures, by its id.
#[derive(Default)]
struct ColumnsLaid(HashMap<ElementId, Laid>);

impl Global for ColumnsLaid {}

/// Whether the cards are dealt anew, and whether they stand settled after: the columns changed, or the cards were
/// dealt by stale heights and every height is now `fresh` — once, and never again until the columns change. A card
/// added or grown in settled columns finds a place without moving the others.
fn deals_anew(count_changed: bool, settled: bool, fresh: bool) -> (bool, bool) {
    let settled = settled && !count_changed;
    if !settled && fresh {
        (true, true)
    } else {
        (count_changed, settled)
    }
}

impl RenderOnce for Columns {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Columns { id, least, items } = self;
        let keys: Vec<ElementId> = items.iter().map(|(key, _)| key.clone()).collect();
        debug_assert!(
            keys.iter()
                .enumerate()
                .all(|(at, key)| !keys[..at].contains(key)),
            "the cards of a Columns need keys of their own"
        );
        let laid = cx
            .default_global::<ColumnsLaid>()
            .0
            .entry(id.clone())
            .or_default();
        let count = laid
            .width
            .map_or(1, |width| column_count(width, least, GAP));
        // A card gone takes its height along: a list that comes and goes does not grow the kept heights.
        laid.heights.retain(|key, _| keys.contains(key));
        let fresh = !keys.is_empty()
            && keys.iter().all(|key| {
                laid.heights
                    .get(key)
                    .is_some_and(|height| height.at == count)
            });
        let (anew, settled) = deals_anew(count != laid.count, laid.settled, fresh);
        if anew {
            laid.columns.clear();
        }
        let heights: HashMap<ElementId, f32> = laid
            .heights
            .iter()
            .map(|(key, height)| (key.clone(), height.px))
            .collect();
        laid.columns = placed(&keys, &heights, count, &laid.columns);
        laid.count = count;
        laid.settled = settled;
        let columns = laid.columns.clone();
        let mut stacks: Vec<Vec<AnyElement>> = (0..count).map(|_| Vec::new()).collect();
        for (key, content) in items {
            let column = columns.get(&key).copied().unwrap_or(0);
            let (owner, measured) = (id.clone(), key.clone());
            stacks[column].push(
                div()
                    .relative()
                    .w_full()
                    .child(content)
                    .child(
                        canvas(
                            move |bounds, window, cx| {
                                let now = Height {
                                    px: f32::from(bounds.size.height),
                                    at: count,
                                };
                                let laid = cx
                                    .default_global::<ColumnsLaid>()
                                    .0
                                    .entry(owner)
                                    .or_default();
                                let was = laid.heights.get(&measured).copied();
                                let changed = was.is_none_or(|was| {
                                    was.at != now.at || (was.px - now.px).abs() > MEASURE_TOLERANCE
                                });
                                if changed {
                                    laid.heights.insert(measured, now);
                                    // Columns not yet settled are dealt once more by the fresh heights — in a frame
                                    // of its own, since a refresh asked for while drawing is dropped. A card that
                                    // grew in settled columns stays where it is.
                                    if !laid.settled {
                                        window.request_animation_frame();
                                    }
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    )
                    .into_any_element(),
            );
        }
        let measured = id.clone();
        div()
            .id(id)
            .relative()
            .w_full()
            .min_w_0()
            .flex()
            .items_start()
            .gap(px(GAP))
            .children(stacks.into_iter().map(|stack| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .children(stack)
            }))
            // Measures its own width; a width that changed is counted in the next frame, asked for with a frame of
            // its own, since a refresh asked for while drawing is dropped.
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let now = f32::from(bounds.size.width);
                        let laid = cx
                            .default_global::<ColumnsLaid>()
                            .0
                            .entry(measured)
                            .or_default();
                        if laid
                            .width
                            .is_none_or(|was| (was - now).abs() > MEASURE_TOLERANCE)
                        {
                            laid.width = Some(now);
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
    use std::collections::HashMap;

    use super::{COLUMNS, Cell, GAP, Size, column_count, deals_anew, placed, span_width};
    use gpui_kit::ElementId;
    use gpui_kit::div;

    fn keys(names: &[&'static str]) -> Vec<ElementId> {
        names.iter().map(|name| ElementId::from(*name)).collect()
    }

    #[test]
    fn as_many_columns_as_fit_at_their_least_width() {
        assert_eq!(column_count(0., 300., GAP), 1);
        assert_eq!(column_count(299., 300., GAP), 1);
        assert_eq!(column_count(300. * 2. + GAP, 300., GAP), 2);
        assert_eq!(column_count(300. * 2. + GAP - 1., 300., GAP), 1);
        assert_eq!(column_count(1240., 300., GAP), 3, "four would need 1248 px");
        // A column is never narrower than the narrowest: (1000 + 16) / (48 + 16) columns.
        assert_eq!(column_count(1000., 0., GAP), 15);
        assert_eq!(column_count(1000., f32::NAN, GAP), 15);
    }

    #[test]
    fn a_card_goes_under_the_shortest_column_and_leaves_no_hole() {
        let cards = keys(&["mails", "files", "calendar", "notes"]);
        let heights: HashMap<ElementId, f32> =
            cards.iter().cloned().zip([400., 100., 80., 60.]).collect();
        let at = placed(&cards, &heights, 2, &HashMap::new());
        let column = |name: &'static str| at[&ElementId::from(name)];
        assert_eq!(column("mails"), 0);
        assert_eq!(column("files"), 1);
        assert_eq!(
            column("calendar"),
            1,
            "under the short card, not under the long one"
        );
        assert_eq!(column("notes"), 1);
    }

    #[test]
    fn cards_are_dealt_anew_once_by_fresh_heights_and_then_only_when_the_columns_change() {
        // (count changed, settled, every height fresh) → (deal anew, settled after)
        assert_eq!(
            deals_anew(true, true, false),
            (true, false),
            "new columns: dealt by what is known"
        );
        assert_eq!(
            deals_anew(false, false, false),
            (false, false),
            "waiting for fresh heights"
        );
        assert_eq!(
            deals_anew(false, false, true),
            (true, true),
            "once, by fresh heights"
        );
        assert_eq!(
            deals_anew(false, true, true),
            (false, true),
            "settled: a grown card stays"
        );
        assert_eq!(
            deals_anew(false, true, false),
            (false, true),
            "settled: a card added finds a place"
        );
        assert_eq!(deals_anew(true, true, true), (true, true));
    }

    #[test]
    fn without_heights_the_cards_are_dealt_round() {
        let cards = keys(&["a", "b", "c", "d", "e"]);
        let at = placed(&cards, &HashMap::new(), 3, &HashMap::new());
        let columns: Vec<usize> = cards.iter().map(|key| at[key]).collect();
        assert_eq!(columns, [0, 1, 2, 0, 1]);
    }

    #[test]
    fn a_card_kept_in_a_column_stays_there_when_it_grows() {
        let cards = keys(&["mails", "files", "calendar"]);
        let mut heights: HashMap<ElementId, f32> =
            cards.iter().cloned().zip([400., 100., 80.]).collect();
        let first = placed(&cards, &heights, 2, &HashMap::new());
        heights.insert(ElementId::from("files"), 900.);
        let again = placed(&cards, &heights, 2, &first);
        assert_eq!(first, again, "nothing jumps when a card opens");
        let fewer = placed(&cards, &heights, 1, &first);
        assert!(
            fewer.values().all(|column| *column == 0),
            "a column that is gone gives its cards back"
        );
    }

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
