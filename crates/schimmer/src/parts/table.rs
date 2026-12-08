//! The table: rows of the same things, measured in columns. Its head is small and quiet; a column that can be sorted
//! is pressed to sort by it and pressed again to turn the order round, and shows which way. Figures stand at the
//! column's end, so their places line up. A row is chosen as in a list — a well and an upright line of ink.
//!
//! Keys: the rows are one stop for the Tab key — the chosen row, or the first —, ↑ ↓ step from row to row and
//! choose, Home and End go to the first and the last. A screen reader hears a table with its name, its columns and
//! rows, and which row is chosen.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::{
    Button as BaseButton, Table as BaseTable, TableBody, TableCell, TableHead, TableHeader,
    TableRow,
};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{DISABLED, EDGE, focus_of, grown};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// A row's height, the room beside a cell's content, the head's height, px.
const ROW_HEIGHT: f32 = 40.;
const CELL_PAD: f32 = 12.;
const HEAD_HEIGHT: f32 = 32.;
/// The room between a column head's name and its sign of order, px.
const SORT_GAP: f32 = 4.;
/// A row's corner, and the line of ink that marks the chosen one: its width and how far it stays from the row's top
/// and bottom, px — a list's row ([`super::Row`]) is taller, so its corner and inset are a little larger.
const ROW_CORNER: f32 = 10.;
const MARK: f32 = 3.;
const MARK_INSET: f32 = 9.;
/// The line between rows: fainter than a control's edge, so rows read as one table.
const ROW_LINE: f32 = EDGE / 2.;
/// That line's thickness, px.
const HAIRLINE: f32 = 1.;

/// The order a column is sorted in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// From the least to the most: A to Z, 1 to 9.
    Rising,
    /// From the most to the least.
    Falling,
}

impl Order {
    /// The other way round.
    pub fn turned(self) -> Self {
        match self {
            Order::Rising => Order::Falling,
            Order::Falling => Order::Rising,
        }
    }
}

/// A column of a table.
#[derive(Clone, Debug)]
pub struct Column {
    name: SharedString,
    width: Width,
    end: bool,
    sortable: bool,
}

#[derive(Clone, Copy, Debug)]
enum Width {
    /// A share of the room the fixed columns leave.
    Share(f32),
    /// Fixed, px.
    Fixed(f32),
}

impl Column {
    /// A column named `name`, taking one share of the room.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            width: Width::Share(1.),
            end: false,
            sortable: false,
        }
    }

    /// It takes `shares` of the room the fixed columns leave, against the others' one each.
    pub fn shares(mut self, shares: f32) -> Self {
        self.width = Width::Share(shares);
        self
    }

    /// It is `width` px wide, whatever the room.
    pub fn fixed(mut self, width: f32) -> Self {
        self.width = Width::Fixed(width);
        self
    }

    /// Its content stands at its end: for figures, so their places line up.
    pub fn end(mut self) -> Self {
        self.end = true;
        self
    }

    /// It can be sorted by: its head can be pressed.
    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }
}

type Sorted = Rc<dyn Fn(usize, Order, &mut Window, &mut App)>;
type Picked = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A table. Controlled: `on_sort` gets the column and order asked for, `on_pick` the row; the owner sorts its rows,
/// keeps what is chosen and draws again.
#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    name: SharedString,
    columns: Vec<Column>,
    rows: Vec<Vec<AnyElement>>,
    sorted: Option<(usize, Order)>,
    order_names: Option<(SharedString, SharedString)>,
    chosen: Option<usize>,
    disabled: bool,
    on_sort: Option<Sorted>,
    on_pick: Option<Picked>,
}

impl Table {
    /// A table named `name` for a screen reader, with `columns`.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        columns: impl IntoIterator<Item = Column>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            columns: columns.into_iter().collect(),
            rows: Vec::new(),
            sorted: None,
            order_names: None,
            chosen: None,
            disabled: false,
            on_sort: None,
            on_pick: None,
        }
    }

    /// A row: a cell for each column, in their order — words, figures, or any part. A screen reader reads a cell's
    /// words where they are [`super::words`]: plain strings it does not hear.
    pub fn row(mut self, cells: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.rows.push(
            cells
                .into_iter()
                .map(IntoElement::into_any_element)
                .collect(),
        );
        self
    }

    /// The column the rows are sorted by, and how.
    pub fn sorted(mut self, column: usize, order: Order) -> Self {
        self.sorted = Some((column, order));
        self
    }

    /// What a screen reader says after the sorted column's name ("aufsteigend", "absteigend").
    pub fn order_names(
        mut self,
        rising: impl Into<SharedString>,
        falling: impl Into<SharedString>,
    ) -> Self {
        self.order_names = Some((rising.into(), falling.into()));
        self
    }

    /// The row chosen, by its place among the rows as given: whoever sorts the rows finds the chosen one's new place,
    /// so the choice stays with what was chosen.
    pub fn chosen(mut self, row: Option<usize>) -> Self {
        self.chosen = row;
        self
    }

    /// Whether its rows cannot be chosen nor its columns sorted.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the column and order a press on a sortable head asks for: a new column rising, the sorted one
    /// turned round.
    pub fn on_sort(mut self, sort: impl Fn(usize, Order, &mut Window, &mut App) + 'static) -> Self {
        self.on_sort = Some(Rc::new(sort));
        self
    }

    /// Called with the row a click or an arrow asks for: then rows can be chosen.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(pick));
        self
    }
}

/// The order a press on column `column` asks for when the table is sorted as `sorted`.
fn asked(sorted: Option<(usize, Order)>, column: usize) -> Order {
    match sorted {
        Some((at, order)) if at == column => order.turned(),
        _ => Order::Rising,
    }
}

/// The row a key steps to from `from` among `count` rows: none for another key, or past either end.
fn stepped_row(from: usize, count: usize, key: &str) -> Option<usize> {
    let last = count.checked_sub(1)?;
    match key {
        "up" => from.checked_sub(1),
        "down" => (from < last).then_some(from + 1),
        "home" => Some(0),
        "end" => Some(last),
        _ => None,
    }
}

/// A cell's frame in `column`: its width, and where its content stands.
fn sized<E: Styled + IntoElement>(cell: E, column: &Column) -> E {
    // A share grows from nothing, so the shares alone divide the room; content never widens its column.
    let cell = match column.width {
        Width::Share(shares) => cell
            .flex_grow(shares)
            .flex_basis(grown(0.))
            .flex_shrink(1.)
            .min_w_0(),
        Width::Fixed(width) => cell.flex_none().w(grown(width)),
    };
    cell.flex()
        .items_center()
        .px(grown(CELL_PAD))
        .when(column.end, |cell| cell.justify_end())
}

impl RenderOnce for Table {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let count = self.rows.len();
        let usable = !self.disabled;
        let picks = self.on_pick.clone().filter(|_| usable);
        let stop = self.chosen.unwrap_or(0).min(count.saturating_sub(1));
        let focuses: Rc<Vec<FocusHandle>> = Rc::new(
            (0..count)
                .map(|index| {
                    let id = ElementId::from((
                        self.id.clone(),
                        SharedString::from(format!("row-{index}")),
                    ));
                    // Rows are a stop for the Tab key only where they can be chosen.
                    focus_of(&id, window, cx).tab_stop(picks.is_some() && index == stop)
                })
                .collect(),
        );
        let heads: Vec<AnyElement> = self
            .columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                let order = self
                    .sorted
                    .filter(|(at, _)| *at == index)
                    .map(|(_, order)| order);
                let name = match (order, &self.order_names) {
                    (Some(Order::Rising), Some((rising, _))) => {
                        format!("{}, {rising}", column.name).into()
                    }
                    (Some(Order::Falling), Some((_, falling))) => {
                        format!("{}, {falling}", column.name).into()
                    }
                    _ => column.name.clone(),
                };
                let sign = order.map(|order| {
                    Icon::new(match order {
                        Order::Rising => IconName::SortAscending,
                        Order::Falling => IconName::SortDescending,
                    })
                    .xsmall()
                    .text_color(palette.ink)
                });
                let words = div().child(column.name.clone());
                // At a column's end the sign goes before the name, so the name keeps the figures' edge.
                let (before, after) = if column.end {
                    (sign, None)
                } else {
                    (None, sign)
                };
                let sort = self.on_sort.clone().filter(|_| usable && column.sortable);
                let content: AnyElement = match sort {
                    Some(sort) => {
                        let id = ElementId::from((
                            self.id.clone(),
                            SharedString::from(format!("head-{index}")),
                        ));
                        let focus = focus_of(&id, window, cx);
                        let focused = focus.is_focused(window);
                        let sorted = self.sorted;
                        BaseButton::new(id)
                            .track_focus(&focus)
                            .accessibility_label(name.clone())
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                sort(index, asked(sorted, index), window, cx);
                            })
                            .flex()
                            .items_center()
                            .gap(grown(SORT_GAP))
                            .rounded(grown(ROW_CORNER))
                            .cursor_pointer()
                            .hover(move |style| style.text_color(palette.ink))
                            .keyed_ring(focused, window, cx)
                            .children(before)
                            .child(words)
                            .children(after)
                            .into_any_element()
                    }
                    None => div()
                        .flex()
                        .items_center()
                        .gap(grown(SORT_GAP))
                        .children(before)
                        .child(words)
                        .children(after)
                        .into_any_element(),
                };
                let pressable = self.on_sort.is_some() && usable && column.sortable;
                let head = sized(
                    TableHead::new(
                        ElementId::from((
                            self.id.clone(),
                            SharedString::from(format!("column-{index}")),
                        )),
                        index + 1,
                    ),
                    column,
                )
                // A sortable head's key says its name already: said once, not twice.
                .when(!pressable, |head| head.aria_label(name));
                head.h_full().child(content).into_any_element()
            })
            .collect();
        let columns = Rc::new(self.columns);
        let rows: Vec<AnyElement> = self
            .rows
            .into_iter()
            .enumerate()
            .map(|(index, cells)| {
                debug_assert_eq!(
                    cells.len(),
                    columns.len(),
                    "a table's row has a cell for each column"
                );
                let chosen = self.chosen == Some(index);
                let pickable = picks.is_some();
                let focused = focuses[index].is_focused(window);
                let (click, key) = (picks.clone(), picks.clone());
                let neighbours = Rc::clone(&focuses);
                let cells: Vec<AnyElement> = cells
                    .into_iter()
                    .zip(columns.iter())
                    .enumerate()
                    .map(|(at, (cell, column))| {
                        let frame = sized(
                            TableCell::new(
                                ElementId::from((
                                    self.id.clone(),
                                    SharedString::from(format!("cell-{index}-{at}")),
                                )),
                                at + 1,
                            ),
                            column,
                        );
                        // A word too long for its column ends in "…": the cut is on a block that holds it.
                        frame
                            .h_full()
                            .child(div().min_w_0().truncate().child(cell))
                            .into_any_element()
                    })
                    .collect();
                TableRow::new(
                    ElementId::from((self.id.clone(), SharedString::from(format!("row-{index}")))),
                    // The head is the table's first row.
                    index + 2,
                )
                // A row that cannot be chosen takes no focus, nor says whether it is chosen.
                .when(pickable, |row| {
                    row.track_focus(&focuses[index]).aria_selected(chosen)
                })
                // The line above every row but the first, kept clear of the row's round corners.
                .when(index > 0, |row| {
                    row.child(
                        div()
                            .absolute()
                            .top_0()
                            .left(grown(CELL_PAD))
                            .right(grown(CELL_PAD))
                            .h(grown(HAIRLINE))
                            .bg(palette.ink.opacity(ROW_LINE)),
                    )
                })
                .relative()
                .flex()
                .items_center()
                .h(grown(ROW_HEIGHT))
                .rounded(grown(ROW_CORNER))
                .when(chosen, |row| row.bg(palette.well))
                .when_some(click, |row, pick| {
                    row.cursor_pointer()
                        .when(!chosen, |row| {
                            row.hover(move |style| style.bg(palette.well))
                        })
                        // A row's click is its own: nothing under the table gets it too.
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            pick(index, window, cx);
                        })
                })
                .when_some(key, |row, pick| {
                    let own = neighbours[index].clone();
                    row.on_key_down(move |event, window, cx| {
                        // Keys meant for a part inside a cell — a field — stay that part's.
                        if event.keystroke.modifiers.modified() || !own.is_focused(window) {
                            return;
                        }
                        if let Some(to) =
                            stepped_row(index, neighbours.len(), event.keystroke.key.as_str())
                        {
                            cx.stop_propagation();
                            window.focus(&neighbours[to], cx);
                            pick(to, window, cx);
                        }
                    })
                })
                .keyed_ring(pickable && focused, window, cx)
                .when(chosen, |row| {
                    row.child(
                        div()
                            .absolute()
                            .left_0()
                            .top(grown(MARK_INSET))
                            .bottom(grown(MARK_INSET))
                            .w(grown(MARK))
                            .rounded_full()
                            .bg(palette.chosen),
                    )
                })
                .children(cells)
                .into_any_element()
            })
            .collect();
        BaseTable::new(self.id.clone())
            .accessibility_label(self.name)
            .row_count(count + 1)
            .column_count(columns.len())
            .flex()
            .flex_col()
            .w_full()
            .when(!usable, |table| table.opacity(DISABLED))
            .child(
                TableHeader::new(ElementId::from((self.id.clone(), "header"))).child(
                    TableRow::new(ElementId::from((self.id.clone(), "head-row")), 1)
                        .flex()
                        .items_center()
                        .h(grown(HEAD_HEIGHT))
                        .border_b_1()
                        .border_color(palette.ink.opacity(palette.edge))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.quiet)
                        .children(heads),
                ),
            )
            .child(
                TableBody::new(ElementId::from((self.id.clone(), "body")))
                    .flex()
                    .flex_col()
                    .text_sm()
                    .text_color(palette.ink)
                    .children(rows),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Order, asked, stepped_row};

    #[test]
    fn a_press_sorts_a_new_column_rising_and_turns_the_sorted_one_round() {
        assert_eq!(asked(None, 1), Order::Rising);
        assert_eq!(asked(Some((0, Order::Rising)), 1), Order::Rising);
        assert_eq!(asked(Some((1, Order::Rising)), 1), Order::Falling);
        assert_eq!(asked(Some((1, Order::Falling)), 1), Order::Rising);
    }

    #[test]
    fn the_keys_step_through_the_rows_and_stop_at_either_end() {
        assert_eq!(stepped_row(1, 3, "down"), Some(2));
        assert_eq!(stepped_row(2, 3, "down"), None);
        assert_eq!(stepped_row(0, 3, "up"), None);
        assert_eq!(stepped_row(1, 3, "home"), Some(0));
        assert_eq!(stepped_row(0, 3, "end"), Some(2));
        assert_eq!(stepped_row(0, 0, "down"), None, "no rows, no step");
        assert_eq!(stepped_row(0, 3, "right"), None);
    }
}
