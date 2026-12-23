//! The data grid: a table for many rows, beyond [`super::Table`]. Only the rows in sight are built, so a hundred
//! thousand scroll as lightly as ten. Its head stays at the top and its first columns at the start while the rest
//! scrolls across; a column is made wider or narrower by the grip at its head's end, and moved by dragging its head
//! onto another. Rows are chosen as in a list of files — a click one, ⌘ a click more, ⇧ a click a run — and a cell
//! that may be written in is opened with Enter, F2 or a double click; Enter keeps what was written, Esc leaves it.
//!
//! Keys: the grid is one stop for the Tab key and holds a cursor on one cell. ↑ ↓ ← → move it, Page Up and Page Down
//! a page, Home and End to the first and last column, ⌘↑ and ⌘↓ to the first and last row; with ⇧ the run of chosen
//! rows grows with it. Space chooses the cursor's row or lets it go, ⌘A chooses all. On a column's head — each is a
//! stop for the Tab key, Enter and Space sort by it — ⌥← and ⌥→ make the column narrower and wider (⇧ a long step),
//! ⌥⌘← and ⌥⌘→ move it. A screen reader hears a grid with its name, its rows and columns, which rows are chosen,
//! and where the cursor stands.
//!
//! What the owner did to the columns — their order and widths — is kept by the grid from frame to frame; an app that
//! keeps it beyond the window's life listens with [`DataGrid::on_layout`] and gives it back with
//! [`DataGrid::layout`].

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::field::inked;
use super::intercept::intercept_keys;
use super::table::Order;
use super::{DISABLED, EDGE, LABEL_LINE, draw_again, focus_of, grown, words_scale};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// A row's height, the head's height and the room beside a cell's content, px.
const ROW_HEIGHT: f32 = 32.;
const HEAD_HEIGHT: f32 = 32.;
const CELL_PAD: f32 = 10.;
/// A column's width where the app says nothing, and the least it can be made, px.
const COLUMN_WIDTH: f32 = 160.;
const COLUMN_LEAST: f32 = 48.;
/// The grip at a head's end that sizes its column: the band that takes the pointer, px.
const SIZE_GRIP: f32 = 8.;
/// How far a key sizes a column, and with ⇧, px.
const SIZE_STEP: f32 = 16.;
const SIZE_LONG_STEP: f32 = 64.;
/// The grid's height where the app says nothing, px: what does not fit scrolls.
const GRID_HEIGHT: f32 = 360.;
/// How many rows Page Up and Page Down go at once.
const PAGE_ROWS: usize = 10;
/// The room between a head's name and its sign of order, px.
const SORT_GAP: f32 = 4.;
/// The line between rows and between the still and the moving columns: fainter than a control's edge.
const ROW_LINE: f32 = EDGE / 2.;
/// A line's thickness, px.
const HAIRLINE: f32 = 1.;
/// How a line of the mouse wheel is turned into pixels when the wheel speaks in lines, px.
const WHEEL_LINE: f32 = 20.;
/// How much the room must change, px, before it is measured anew: less is a rounding of the layout.
const REMEASURE: f32 = 0.5;
/// The corner of the well a cell is written in, px.
const EDIT_CORNER: f32 = 6.;

/// A column of a data grid.
#[derive(Clone, Debug)]
pub struct GridColumn {
    key: SharedString,
    name: SharedString,
    width: f32,
    least: f32,
    end: bool,
    sortable: bool,
    editable: bool,
}

impl GridColumn {
    /// A column known by `key` — which stays when the owner moves it, and by which the app finds its cells — and
    /// named `name` in its head.
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            width: COLUMN_WIDTH,
            least: COLUMN_LEAST,
            end: false,
            sortable: false,
            editable: false,
        }
    }

    /// Its width until the owner sizes it, px.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width.max(self.least);
        self
    }

    /// The least the owner can make it, px.
    pub fn least(mut self, least: f32) -> Self {
        self.least = least.max(0.);
        self.width = self.width.max(self.least);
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

    /// Its cells can be written in ([`DataGrid::on_edit`]).
    pub fn editable(mut self) -> Self {
        self.editable = true;
        self
    }
}

/// A column as the owner left it: where it stands and how wide it is.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnLayout {
    pub key: SharedString,
    pub width: f32,
}

type CellText = Rc<dyn Fn(usize, &SharedString) -> SharedString>;
type Sorted = Rc<dyn Fn(&SharedString, Order, &mut Window, &mut App)>;
type Selected = Rc<dyn Fn(BTreeSet<usize>, &mut Window, &mut App)>;
type Laid = Rc<dyn Fn(Vec<ColumnLayout>, &mut Window, &mut App)>;
type Edited = Rc<dyn Fn(usize, &SharedString, SharedString, &mut Window, &mut App)>;

/// A grid of `rows` rows in columns. Controlled as the table is: `on_sort` gets the column and order asked for,
/// `on_select` the rows chosen, `on_edit` what was written in a cell; the owner keeps them and draws again.
#[derive(IntoElement)]
pub struct DataGrid {
    id: ElementId,
    name: SharedString,
    columns: Vec<GridColumn>,
    rows: usize,
    cell: CellText,
    sorted: Option<(SharedString, Order)>,
    order_names: Option<(SharedString, SharedString)>,
    selected: Rc<BTreeSet<usize>>,
    frozen: usize,
    height: f32,
    layout: Option<Vec<ColumnLayout>>,
    disabled: bool,
    on_sort: Option<Sorted>,
    on_select: Option<Selected>,
    on_layout: Option<Laid>,
    on_edit: Option<Edited>,
}

impl DataGrid {
    /// A grid named `name` for a screen reader, with `columns` and `rows` rows; `cell` gives the words of a row's
    /// cell in a column, by the column's key, when it comes into sight.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        columns: impl IntoIterator<Item = GridColumn>,
        rows: usize,
        cell: impl Fn(usize, &SharedString) -> SharedString + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            columns: columns.into_iter().collect(),
            rows,
            cell: Rc::new(cell),
            sorted: None,
            order_names: None,
            selected: Rc::default(),
            frozen: 0,
            height: GRID_HEIGHT,
            layout: None,
            disabled: false,
            on_sort: None,
            on_select: None,
            on_layout: None,
            on_edit: None,
        }
    }

    /// The column the rows are sorted by, by its key, and how.
    pub fn sorted(mut self, key: impl Into<SharedString>, order: Order) -> Self {
        self.sorted = Some((key.into(), order));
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

    /// The rows chosen, by their place among the rows. Shared, not copied: a grid drawn every frame costs nothing for
    /// a hundred thousand rows chosen.
    pub fn selected(mut self, rows: &Rc<BTreeSet<usize>>) -> Self {
        self.selected = Rc::clone(rows);
        self
    }

    /// How many columns, from the first, stay at the start while the others scroll across.
    pub fn frozen(mut self, columns: usize) -> Self {
        self.frozen = columns;
        self
    }

    /// Its height, px: what does not fit scrolls.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// The columns as the app kept them ([`DataGrid::on_layout`]): taken whenever it differs from what the app gave
    /// last, so a layout restored after the first frame still arrives.
    pub fn layout(mut self, layout: Vec<ColumnLayout>) -> Self {
        self.layout = Some(layout);
        self
    }

    /// Whether its rows cannot be chosen, its columns not sorted and its cells not written in.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the column's key and the order a press on a sortable head asks for.
    pub fn on_sort(
        mut self,
        sort: impl Fn(&SharedString, Order, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_sort = Some(Rc::new(sort));
        self
    }

    /// Called with the rows chosen whenever a click or a key chooses: then rows can be chosen.
    pub fn on_select(
        mut self,
        select: impl Fn(BTreeSet<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(select));
        self
    }

    /// Called with the columns in their order and widths whenever the owner moves or sizes one.
    pub fn on_layout(
        mut self,
        laid: impl Fn(Vec<ColumnLayout>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_layout = Some(Rc::new(laid));
        self
    }

    /// Called with the row, the column's key and the words written when the owner keeps what was written in a cell of
    /// an [`GridColumn::editable`] column: then such cells can be written in.
    pub fn on_edit(
        mut self,
        edit: impl Fn(usize, &SharedString, SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_edit = Some(Rc::new(edit));
        self
    }
}

/// What a grid keeps from frame to frame.
#[derive(Default)]
struct GridState {
    /// The columns' keys in the order the owner left them, and the widths the owner gave.
    order: Vec<SharedString>,
    widths: HashMap<SharedString, f32>,
    /// The layout the app gave last ([`DataGrid::layout`]).
    given: Option<Vec<ColumnLayout>>,
    /// How far the moving columns are scrolled across, and the room they are seen in: px at the words' own size, as
    /// the columns' widths are.
    across: f32,
    room: f32,
    /// Where the grid starts in the window, in its pixels: a click finds its column from there.
    start: f32,
    /// The cell under the cursor: its row, and its column's place among the columns in their order.
    cursor: Option<(usize, usize)>,
    /// The row a run of chosen rows starts from.
    anchor: Option<usize>,
    /// The cell written in, by its row and its column's key; and whether its field had the focus yet.
    editing: Option<(usize, SharedString)>,
    edit_focused: bool,
    /// The words the cell held when it was opened: kept unchanged, they are no edit.
    edit_from: SharedString,
}

/// What a drag of a column's head carries: its grid, and whether it moves the column or sizes it.
#[derive(Clone)]
struct HeadDragged {
    grid: ElementId,
    key: SharedString,
    sizes: bool,
}

impl Render for HeadDragged {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// The columns' places in `columns` in the order `order` keeps: a column the order does not know yet comes after
/// those it does, and a key no column has any more is passed over.
fn arranged(columns: &[GridColumn], order: &[SharedString]) -> Vec<usize> {
    let mut placed: Vec<usize> = order
        .iter()
        .filter_map(|key| columns.iter().position(|column| &column.key == key))
        .collect();
    for index in 0..columns.len() {
        if !placed.contains(&index) {
            placed.push(index);
        }
    }
    placed
}

/// `order` with the column `key` moved to stand at `to`.
fn moved_column(order: &[SharedString], key: &SharedString, to: usize) -> Vec<SharedString> {
    let mut order: Vec<SharedString> = order.to_vec();
    let Some(from) = order.iter().position(|at| at == key) else {
        return order;
    };
    let column = order.remove(from);
    order.insert(to.min(order.len()), column);
    order
}

/// Where a key moves the cursor from `at` in `rows` × `columns` cells, `far` for ⌘: none for another key, or where it
/// would not move.
fn stepped(
    at: Option<(usize, usize)>,
    rows: usize,
    columns: usize,
    key: &str,
    far: bool,
) -> Option<(usize, usize)> {
    let (last_row, last_column) = (rows.checked_sub(1)?, columns.checked_sub(1)?);
    let Some((row, column)) = at else {
        return matches!(
            key,
            "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown"
        )
        .then_some((0, 0));
    };
    let to = match (key, far) {
        ("up", true) => (0, column),
        ("down", true) => (last_row, column),
        ("up", false) => (row.saturating_sub(1), column),
        ("down", false) => ((row + 1).min(last_row), column),
        ("left", _) => (row, column.saturating_sub(1)),
        ("right", _) => (row, (column + 1).min(last_column)),
        ("pageup", _) => (row.saturating_sub(PAGE_ROWS), column),
        ("pagedown", _) => ((row + PAGE_ROWS).min(last_row), column),
        ("home", _) => (row, 0),
        ("end", _) => (row, last_column),
        _ => return None,
    };
    (to != (row, column)).then_some(to)
}

/// How a row is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    /// It alone.
    One,
    /// It joins the chosen ones, or leaves them.
    Toggle,
    /// The run from the anchor to it.
    Run,
}

/// The rows chosen after `row` is picked as `pick` with `chosen` chosen and the run starting at `anchor`; and the
/// anchor after.
fn picked(
    chosen: &BTreeSet<usize>,
    anchor: Option<usize>,
    row: usize,
    pick: Pick,
) -> (BTreeSet<usize>, usize) {
    match pick {
        Pick::One => (BTreeSet::from([row]), row),
        Pick::Toggle => {
            let mut chosen = chosen.clone();
            if !chosen.remove(&row) {
                chosen.insert(row);
            }
            (chosen, row)
        }
        Pick::Run => {
            let from = anchor.unwrap_or(row);
            ((from.min(row)..=from.max(row)).collect(), from)
        }
    }
}

/// How far the moving columns are scrolled so a column from `left` to `left + width` among them is in sight in
/// `room`, from `across`.
fn across_to_show(across: f32, room: f32, left: f32, width: f32) -> f32 {
    if left < across {
        left
    } else if left + width > across + room {
        (left + width - room).max(0.)
    } else {
        across
    }
}

/// What a grid draws from: its columns in order with their widths, split into the still and the moving.
struct Laidout {
    /// The columns' places in the grid's columns, in their order.
    order: Vec<usize>,
    widths: Vec<f32>,
    /// How many of them stand still, and how wide they are together, px.
    still: usize,
    still_width: f32,
    /// How wide the moving ones are together, px.
    moving_width: f32,
}

impl Laidout {
    fn new(columns: &[GridColumn], state: &GridState, frozen: usize) -> Self {
        let order = arranged(columns, &state.order);
        let widths: Vec<f32> = order
            .iter()
            .map(|index| {
                let column = &columns[*index];
                state
                    .widths
                    .get(&column.key)
                    .copied()
                    .unwrap_or(column.width)
                    .max(column.least)
            })
            .collect();
        let still = frozen.min(order.len());
        let still_width = widths[..still].iter().sum();
        let moving_width = widths[still..].iter().sum();
        Self {
            order,
            widths,
            still,
            still_width,
            moving_width,
        }
    }

    /// Where the column at `place` starts among its own — the still or the moving —, px.
    fn left(&self, place: usize) -> f32 {
        let from = if place < self.still { 0 } else { self.still };
        self.widths[from..place].iter().sum()
    }

    /// The layout of the columns as the owner left them.
    fn reported(&self, columns: &[GridColumn]) -> Vec<ColumnLayout> {
        self.order
            .iter()
            .zip(&self.widths)
            .map(|(index, width)| ColumnLayout {
                key: columns[*index].key.clone(),
                width: *width,
            })
            .collect()
    }
}

/// Everything a row or a head needs to be drawn, shared by the closures that draw the rows in sight.
struct Drawn {
    id: ElementId,
    columns: Vec<GridColumn>,
    laid: Laidout,
    cell: CellText,
    selected: Rc<BTreeSet<usize>>,
    cursor: Option<(usize, usize)>,
    across: f32,
    focused: bool,
    usable: bool,
    palette: Palette,
    /// What the heads show and answer.
    sorted: Option<(SharedString, Order)>,
    order_names: Option<(SharedString, SharedString)>,
    on_sort: Option<Sorted>,
    on_layout: Option<Laid>,
    /// How much larger the words stand here than their own size ([`words_scale`]), for what is measured in a handler:
    /// it runs when nothing is drawn, and knows only the window's own size of the words.
    words: f32,
}

/// A cell's frame, `width` wide.
fn framed(width: f32, end: bool) -> Div {
    div()
        .flex_none()
        .w(grown(width))
        .h_full()
        .flex()
        .items_center()
        .px(grown(CELL_PAD))
        .overflow_hidden()
        .when(end, |cell| cell.justify_end())
}

/// A row of cells: the still columns, then the moving ones scrolled across, clipped to their room.
fn two_parts(still: Vec<AnyElement>, moving: Vec<AnyElement>, drawn: &Drawn) -> Div {
    let line = drawn.palette.ink.opacity(ROW_LINE);
    div()
        .flex()
        .w_full()
        .h_full()
        .when(drawn.laid.still > 0, |row| {
            row.child(
                div()
                    .flex()
                    .flex_none()
                    .h_full()
                    .w(grown(drawn.laid.still_width))
                    .border_r(grown(HAIRLINE))
                    .border_color(line)
                    .children(still),
            )
        })
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(grown(-drawn.across))
                        .flex()
                        .children(moving),
                ),
        )
}

/// The row `index`, its cells' words from the app, or a field where a cell is written in.
fn grid_row(
    index: usize,
    drawn: &Drawn,
    editing: Option<(&SharedString, &Entity<InputState>)>,
    window: &Window,
    cx: &App,
) -> Div {
    let palette = drawn.palette;
    let mut still = Vec::new();
    let mut moving = Vec::new();
    for (place, (column_index, width)) in
        drawn.laid.order.iter().zip(&drawn.laid.widths).enumerate()
    {
        let column = &drawn.columns[*column_index];
        let here = drawn.cursor == Some((index, place));
        let content: AnyElement = match editing {
            Some((key, field)) if *key == column.key => div()
                // A press in the field places its caret: the row under it must not take it as a click.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .relative()
                .w_full()
                .px(grown(CELL_PAD / 2.))
                .rounded(grown(EDIT_CORNER))
                .bg(palette.well)
                .child(inked(field, palette))
                .child(
                    Input::new(field)
                        .small()
                        .appearance(false)
                        .aria_label(column.name.clone()),
                )
                .into_any_element(),
            _ => div()
                .min_w_0()
                .truncate()
                .child((drawn.cell)(index, &column.key))
                .into_any_element(),
        };
        let cell = framed(*width, column.end)
            .id(ElementId::from((
                drawn.id.clone(),
                SharedString::from(format!("cell-{index}-{place}")),
            )))
            .role(Role::GridCell)
            // AccessKit counts from 0, where ARIA counts from 1.
            .aria_column_index(place)
            // The cursor's cell wears the ring while the grid has the focus and the keys moved it, and a screen reader
            // hears it as the focused cell.
            .keyed_ring(drawn.focused && here, window, cx)
            .when(here, |cell| cell.aria_active_descendant())
            .child(content)
            .into_any_element();
        if place < drawn.laid.still {
            still.push(cell);
        } else {
            moving.push(cell);
        }
    }
    two_parts(still, moving, drawn)
}

/// The head of the column at `place`: its name and sign of order, a key that sorts it where it can be sorted, the
/// grip that sizes it, and a place to drop another column's head.
fn head(
    place: usize,
    drawn: &Drawn,
    state: &Entity<GridState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let palette = drawn.palette;
    let (sorted, order_names) = (drawn.sorted.as_ref(), drawn.order_names.as_ref());
    let (on_sort, on_layout) = (drawn.on_sort.as_ref(), drawn.on_layout.as_ref());
    let column = &drawn.columns[drawn.laid.order[place]];
    let key = column.key.clone();
    let order = sorted.filter(|(at, _)| *at == key).map(|(_, order)| *order);
    let name: SharedString = match (order, order_names) {
        (Some(Order::Rising), Some((rising, _))) => format!("{}, {rising}", column.name).into(),
        (Some(Order::Falling), Some((_, falling))) => format!("{}, {falling}", column.name).into(),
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
    let id = ElementId::from((drawn.id.clone(), SharedString::from(format!("head-{key}"))));
    let focus = focus_of(&id, window, cx);
    let focused = focus.is_focused(window);
    let sort = on_sort.filter(|_| drawn.usable && column.sortable).cloned();
    let asked = match order {
        Some(order) => order.turned(),
        None => Order::Rising,
    };
    let (sizing, moving) = (state.clone(), state.clone());
    let (sized_by, moved_by) = (on_layout.cloned(), on_layout.cloned());
    let columns = Rc::new(drawn.columns.clone());
    let (size_columns, move_columns) = (Rc::clone(&columns), Rc::clone(&columns));
    let (frozen, width, least) = (drawn.laid.still, drawn.laid.widths[place], column.least);
    let grid = drawn.id.clone();
    let (sort_key, key_for_keys, drop_key) = (key.clone(), key.clone(), key.clone());
    let words = div()
        .min_w_0()
        .line_height(relative(LABEL_LINE))
        .truncate()
        .child(column.name.clone());
    let (before, after) = if column.end {
        (sign, None)
    } else {
        (None, sign)
    };
    let label = BaseButton::new(id)
        .track_focus(&focus.clone().tab_stop(drawn.usable))
        .accessibility_label(name)
        .role(Role::ColumnHeader)
        .aria_column_index(place)
        .flex()
        .flex_1()
        .min_w_0()
        .h_full()
        .items_center()
        .gap(grown(SORT_GAP))
        .px(grown(CELL_PAD))
        // A head's name stands where its cells' words stand.
        .map(|label| {
            if column.end {
                label.justify_end()
            } else {
                label.justify_start()
            }
        })
        .keyed_ring(focused, window, cx)
        .children(before)
        .child(words)
        .children(after)
        .when_some(sort, |label, sort| {
            label
                .cursor_pointer()
                .hover(move |style| style.text_color(palette.ink))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    sort(&sort_key, asked, window, cx);
                })
        });
    let dropped = state.clone();
    let drop_layout = on_layout.cloned();
    let drop_columns = Rc::clone(&columns);
    let drop_grid = grid.clone();
    let grip = div()
        .id(ElementId::from((
            drawn.id.clone(),
            SharedString::from(format!("grip-{key}")),
        )))
        .absolute()
        .top_0()
        .bottom_0()
        // Inside the head's end: the moving columns' room clips what stands past it.
        .right_0()
        .w(grown(SIZE_GRIP))
        .cursor_col_resize()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_drag(
            HeadDragged {
                grid: grid.clone(),
                key: key.clone(),
                sizes: true,
            },
            |dragged, _, _, cx| cx.new(|_| dragged.clone()),
        );
    let (over_grid, over_key) = (grid.clone(), key.clone());
    let moved = HeadDragged {
        grid,
        key: key.clone(),
        sizes: false,
    };
    framed(width, false)
        .id(ElementId::from((
            drawn.id.clone(),
            SharedString::from(format!("column-{key}")),
        )))
        .relative()
        .px_0()
        .when(drawn.usable, |head| {
            head.on_drag(moved, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
        })
        .drag_over::<HeadDragged>(move |style, dragged, _, _| {
            // Lit only where a head dragged to move it would land.
            if dragged.grid == over_grid && !dragged.sizes && dragged.key != over_key {
                style.bg(palette.well)
            } else {
                style
            }
        })
        .on_drop::<HeadDragged>(move |dragged, window, cx| {
            if dragged.grid != drop_grid || dragged.sizes || dragged.key == drop_key {
                return;
            }
            let to = if (place < frozen)
                == (dragged_place(&dropped, &drop_columns, &dragged.key, cx) < frozen)
            {
                place
            } else {
                return;
            };
            set_order(
                &dropped,
                &drop_columns,
                &dragged.key,
                to,
                frozen,
                drop_layout.as_ref(),
                window,
                cx,
            );
        })
        // ⌥← ⌥→ size it and ⌥⌘← ⌥⌘→ move it while its head has the focus: the head's key passes them on to here.
        .on_key_down(move |event, window, cx| {
            let keys = &event.keystroke;
            if !keys.modifiers.alt || !matches!(keys.key.as_str(), "left" | "right") {
                return;
            }
            cx.stop_propagation();
            let way: f32 = if keys.key == "left" { -1. } else { 1. };
            if keys.modifiers.secondary(cx) {
                let to = (place as f32 + way).max(0.) as usize;
                // A column moves only among its own: the still ones, or the moving ones.
                let to = if place < frozen {
                    to.min(frozen.saturating_sub(1))
                } else {
                    to.max(frozen)
                };
                set_order(
                    &moving,
                    &move_columns,
                    &key_for_keys,
                    to,
                    frozen,
                    moved_by.as_ref(),
                    window,
                    cx,
                );
            } else {
                let step = if keys.modifiers.shift {
                    SIZE_LONG_STEP
                } else {
                    SIZE_STEP
                };
                let width = (width + way * step).max(least);
                set_width(
                    &sizing,
                    &size_columns,
                    &key_for_keys,
                    width,
                    frozen,
                    sized_by.as_ref(),
                    window,
                    cx,
                );
            }
        })
        .child(label)
        .when(drawn.usable, |head| head.child(grip))
        .into_any_element()
}

/// Where the column `key` stands among the columns in their order.
fn dragged_place(
    state: &Entity<GridState>,
    columns: &[GridColumn],
    key: &SharedString,
    cx: &App,
) -> usize {
    let order = arranged(columns, &state.read(cx).order);
    order
        .iter()
        .position(|index| &columns[*index].key == key)
        .unwrap_or(0)
}

/// Moves the column `key` to stand at `to`, and tells the app.
#[allow(clippy::too_many_arguments)]
fn set_order(
    state: &Entity<GridState>,
    columns: &[GridColumn],
    key: &SharedString,
    to: usize,
    frozen: usize,
    laid: Option<&Laid>,
    window: &mut Window,
    cx: &mut App,
) {
    let order: Vec<SharedString> = arranged(columns, &state.read(cx).order)
        .into_iter()
        .map(|index| columns[index].key.clone())
        .collect();
    let moved = moved_column(&order, key, to);
    if moved == order {
        return;
    }
    state.update(cx, |state, cx| {
        state.order = moved;
        cx.notify();
    });
    told(state, columns, frozen, laid, window, cx);
}

/// Gives the column `key` the width `width`, and tells the app.
#[allow(clippy::too_many_arguments)]
fn set_width(
    state: &Entity<GridState>,
    columns: &[GridColumn],
    key: &SharedString,
    width: f32,
    frozen: usize,
    laid: Option<&Laid>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(column) = columns.iter().find(|column| &column.key == key) else {
        return;
    };
    let width = width.max(column.least);
    let before = state
        .read(cx)
        .widths
        .get(key)
        .copied()
        .unwrap_or(column.width);
    if (before - width).abs() < f32::EPSILON {
        return;
    }
    state.update(cx, |state, cx| {
        state.widths.insert(key.clone(), width);
        cx.notify();
    });
    told(state, columns, frozen, laid, window, cx);
}

/// Tells the app the columns as they stand now.
fn told(
    state: &Entity<GridState>,
    columns: &[GridColumn],
    frozen: usize,
    laid: Option<&Laid>,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(laid) = laid {
        let layout = Laidout::new(columns, state.read(cx), frozen).reported(columns);
        laid(layout, window, cx);
    }
}

impl RenderOnce for DataGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| GridState::default());
        let scroll = window
            .use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| {
                UniformListScrollHandle::new()
            })
            .read(cx)
            .clone();
        let field = window.use_keyed_state((self.id.clone(), "field"), cx, |window, cx| {
            InputState::new(window, cx)
        });
        // A layout the app gives anew wins over the one kept.
        if let Some(layout) = self
            .layout
            .clone()
            .filter(|layout| state.read(cx).given.as_ref() != Some(layout))
        {
            state.update(cx, |state, _| {
                state.order = layout.iter().map(|column| column.key.clone()).collect();
                state.widths = layout
                    .iter()
                    .map(|column| (column.key.clone(), column.width))
                    .collect();
                state.given = Some(layout);
            });
        }
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let usable = !self.disabled;
        let (rows, frozen) = (self.rows, self.frozen);
        let laid = Laidout::new(&self.columns, state.read(cx), frozen);
        let column_count = laid.order.len();
        // The cursor, a cell written in and how far the columns are scrolled stay inside the grid as its rows and
        // columns change: kept so, every key and click after reads them so too.
        let inside = |(row, column): &(usize, usize)| *row < rows && *column < column_count;
        let most_across = (laid.moving_width - state.read(cx).room).max(0.);
        state.update(cx, |state, _| {
            state.cursor = state.cursor.filter(inside);
            state.anchor = state.anchor.filter(|row| *row < rows);
            if state.editing.as_ref().is_some_and(|(row, _)| *row >= rows) {
                state.editing = None;
                state.edit_focused = false;
            }
            state.across = state.across.clamp(0., most_across);
        });
        let (cursor, across) = {
            let state = state.read(cx);
            (state.cursor, state.across)
        };
        let editable = self.on_edit.clone().filter(|_| usable);
        let selects = self.on_select.clone().filter(|_| usable);

        // The cell written in: kept as it stands when its field loses the focus, as a spreadsheet does.
        let editing = state.read(cx).editing.clone();
        if let Some((row, key)) = &editing {
            let field_focused = field.read(cx).focus_handle(cx).is_focused(window);
            let seen = state.read(cx).edit_focused;
            if field_focused && !seen {
                state.update(cx, |state, _| state.edit_focused = true);
            } else if !field_focused && seen {
                let (row, key, field, edit, done) = (
                    *row,
                    key.clone(),
                    field.clone(),
                    editable.clone(),
                    state.clone(),
                );
                window.defer(cx, move |window, cx| {
                    end_edit(
                        &done,
                        &field,
                        edit.as_ref().map(|edit| (edit, row, &key)),
                        false,
                        window,
                        cx,
                    );
                });
            }
        }
        // Enter and Esc in the field are the grid's before the field's own: it keeps what was written, or leaves it.
        let (answering, answer_field, answer_edit, answer_focus) = (
            state.clone(),
            field.clone(),
            editable.clone(),
            focus.clone(),
        );
        intercept_keys(
            (self.id.clone(), "keys"),
            window,
            cx,
            move |keystroke, window, cx| {
                let Some((row, key)) = answering.read(cx).editing.clone() else {
                    return false;
                };
                if !answer_field.read(cx).focus_handle(cx).is_focused(window)
                    || keystroke.modifiers.modified()
                {
                    return false;
                }
                let keeps = match keystroke.key.as_str() {
                    "enter" => true,
                    "escape" => false,
                    _ => return false,
                };
                let edit = answer_edit.as_ref().map(|edit| (edit, row, &key));
                end_edit(&answering, &answer_field, edit, !keeps, window, cx);
                window.focus(&answer_focus, cx);
                true
            },
        );

        let drawn = Rc::new(Drawn {
            id: self.id.clone(),
            columns: self.columns.clone(),
            laid,
            cell: Rc::clone(&self.cell),
            selected: Rc::clone(&self.selected),
            cursor,
            across,
            focused,
            usable,
            palette,
            sorted: self.sorted.clone(),
            order_names: self.order_names.clone(),
            on_sort: self.on_sort.clone(),
            on_layout: self.on_layout.clone(),
            words: words_scale(window),
        });
        let heads: Vec<AnyElement> = (0..column_count)
            .map(|place| head(place, &drawn, &state, window, cx))
            .collect();
        let (still_heads, moving_heads): (Vec<_>, Vec<_>) = {
            let mut heads = heads;
            let moving = heads.split_off(drawn.laid.still.min(heads.len()));
            (heads, moving)
        };
        let sizing = (state.clone(), Rc::clone(&drawn), self.on_layout.clone());
        let header = two_parts(still_heads, moving_heads, &drawn)
            .id((self.id.clone(), "head-row"))
            .role(Role::Row)
            .aria_row_index(0)
            .h(grown(HEAD_HEIGHT))
            .border_b_1()
            .border_color(palette.ink.opacity(palette.edge))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(palette.quiet)
            .on_drag_move::<HeadDragged>(move |event, window, cx| {
                let (state, drawn, laid) = (&sizing.0, &sizing.1, &sizing.2);
                let dragged = event.drag(cx);
                if dragged.grid != drawn.id || !dragged.sizes {
                    return;
                }
                let Some(place) = drawn
                    .laid
                    .order
                    .iter()
                    .position(|index| drawn.columns[*index].key == dragged.key)
                else {
                    return;
                };
                // Where the column starts in the window: the still ones from the grid's start, the moving ones after
                // them, scrolled across.
                let start = if place < drawn.laid.still {
                    drawn.laid.left(place)
                } else {
                    drawn.laid.still_width + drawn.laid.left(place) - drawn.across
                };
                // The pointer in the window's pixels; widths are lengths at the words' own size.
                let width =
                    f32::from(event.event.position.x - event.bounds.origin.x) / drawn.words - start;
                let key = dragged.key.clone();
                set_width(
                    state,
                    &drawn.columns,
                    &key,
                    width,
                    drawn.laid.still,
                    laid.as_ref(),
                    window,
                    cx,
                );
            });

        let body_drawn = Rc::clone(&drawn);
        let (click_state, click_focus, click_select, click_edit, click_field) = (
            state.clone(),
            focus.clone(),
            selects.clone(),
            editable.clone(),
            field.clone(),
        );
        let body = uniform_list((self.id.clone(), "rows"), rows, move |range, window, cx| {
            range
                .map(|index| {
                    let drawn = &body_drawn;
                    let editing = editing_here(&click_state, index, cx);
                    let chosen = drawn.selected.contains(&index);
                    let (state, focus, select, edit, field) = (
                        click_state.clone(),
                        click_focus.clone(),
                        click_select.clone(),
                        click_edit.clone(),
                        click_field.clone(),
                    );
                    let columns_here = Rc::clone(drawn);
                    let row = grid_row(
                        index,
                        drawn,
                        editing.as_ref().map(|key| (key, &field)),
                        window,
                        cx,
                    );
                    row.id(("row", index))
                        .role(Role::Row)
                        .aria_row_index(index + 1)
                        .aria_selected(chosen)
                        .h(grown(ROW_HEIGHT))
                        .text_sm()
                        .border_b(grown(HAIRLINE))
                        .border_color(drawn.palette.ink.opacity(ROW_LINE))
                        .when(chosen, |row| row.bg(drawn.palette.well))
                        .on_click(move |event, window, cx| {
                            cx.stop_propagation();
                            window.focus(&focus, cx);
                            let from = (f32::from(event.position().x) - state.read(cx).start)
                                / columns_here.words;
                            let place = place_at(&columns_here.laid, columns_here.across, from);
                            state.update(cx, |state, cx| {
                                state.cursor = Some((index, place));
                                cx.notify();
                            });
                            if event.click_count() == 2 {
                                start_edit(
                                    &state,
                                    &field,
                                    &columns_here,
                                    edit.is_some(),
                                    index,
                                    place,
                                    window,
                                    cx,
                                );
                                return;
                            }
                            if let Some(select) = &select {
                                let modifiers = event.modifiers();
                                let pick = if modifiers.shift {
                                    Pick::Run
                                } else if modifiers.secondary(cx) {
                                    Pick::Toggle
                                } else {
                                    Pick::One
                                };
                                choose(
                                    &state,
                                    &columns_here.selected,
                                    index,
                                    pick,
                                    select,
                                    window,
                                    cx,
                                );
                            }
                        })
                })
                .collect()
        })
        .track_scroll(&scroll)
        .w_full()
        .flex_1();

        // The room the moving columns are seen in, kept for scrolling across and for the keys.
        let (measured, wheel_state) = (state.clone(), state.clone());
        let (still_width, moving_width) = (drawn.laid.still_width, drawn.laid.moving_width);
        let words = drawn.words;
        let measure = canvas(
            move |bounds, window, cx| {
                // The room at the words' own size, as the widths are; the start in the window's pixels.
                let room =
                    (f32::from(bounds.size.width) / words_scale(window) - still_width).max(0.);
                let start = f32::from(bounds.origin.x);
                let (was_room, was_start) = {
                    let state = measured.read(cx);
                    (state.room, state.start)
                };
                if (was_room - room).abs() >= REMEASURE || (was_start - start).abs() >= REMEASURE {
                    measured.update(cx, |state, _| {
                        state.room = room;
                        state.start = start;
                    });
                    draw_again(&measured, window, cx);
                }
                bounds
            },
            move |_, bounds: Bounds<Pixels>, window, _| {
                // Across by the wheel or the trackpad, wherever the pointer is over the grid; up and down stays the
                // rows' own.
                let wheel = wheel_state.clone();
                window.on_mouse_event(move |event: &ScrollEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture || !bounds.contains(&event.position) {
                        return;
                    }
                    let delta =
                        f32::from(event.delta.pixel_delta(px(WHEEL_LINE * words)).x) / words;
                    if delta == 0. {
                        return;
                    }
                    wheel.update(cx, |state, cx| {
                        let most = (moving_width - state.room).max(0.);
                        let to = (state.across - delta).clamp(0., most);
                        if (to - state.across).abs() > f32::EPSILON {
                            state.across = to;
                            cx.notify();
                        }
                    });
                });
            },
        )
        .absolute()
        .inset_0();

        let (key_state, key_drawn, key_select, key_edit, key_field, key_scroll) = (
            state.clone(),
            Rc::clone(&drawn),
            selects.clone(),
            editable.clone(),
            field.clone(),
            scroll.clone(),
        );
        let key_focus = focus.clone();
        div()
            .id(self.id.clone())
            .role(Role::Grid)
            .aria_label(self.name)
            .aria_row_count(rows + 1)
            .aria_column_count(column_count)
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .h(grown(self.height))
            .text_color(palette.ink)
            .track_focus(&focus.clone().tab_stop(usable))
            .keyed_ring(focused && cursor.is_none(), window, cx)
            .when(!usable, |grid| grid.opacity(DISABLED))
            .on_key_down(move |event, window, cx| {
                // Keys meant for a head or a cell's field stay theirs: the grid answers only its own.
                if !key_focus.is_focused(window) {
                    return;
                }
                let keys = &event.keystroke;
                let modifiers = keys.modifiers;
                if modifiers.alt || modifiers.control && !modifiers.secondary(cx) {
                    return;
                }
                let drawn = &key_drawn;
                let columns = drawn.laid.order.len();
                let at = key_state.read(cx).cursor;
                let far = modifiers.secondary(cx);
                match keys.key.as_str() {
                    "a" if far => {
                        if let Some(select) = &key_select {
                            cx.stop_propagation();
                            select((0..rows).collect(), window, cx);
                        }
                        return;
                    }
                    "space" if !far => {
                        if let (Some(select), Some((row, _))) = (&key_select, at) {
                            cx.stop_propagation();
                            choose(
                                &key_state,
                                &drawn.selected,
                                row,
                                Pick::Toggle,
                                select,
                                window,
                                cx,
                            );
                        }
                        return;
                    }
                    "enter" | "f2" if !far && !modifiers.shift => {
                        if let Some((row, place)) = at {
                            cx.stop_propagation();
                            start_edit(
                                &key_state,
                                &key_field,
                                drawn,
                                key_edit.is_some(),
                                row,
                                place,
                                window,
                                cx,
                            );
                        }
                        return;
                    }
                    _ => {}
                }
                let Some((row, place)) = stepped(at, rows, columns, keys.key.as_str(), far) else {
                    return;
                };
                cx.stop_propagation();
                key_scroll.scroll_to_item(row, ScrollStrategy::Nearest);
                key_state.update(cx, |state, cx| {
                    state.cursor = Some((row, place));
                    if place >= drawn.laid.still {
                        let left = drawn.laid.left(place);
                        state.across = across_to_show(
                            state.across,
                            state.room,
                            left,
                            drawn.laid.widths[place],
                        );
                    }
                    cx.notify();
                });
                if let Some(select) = &key_select {
                    let pick = if modifiers.shift {
                        Pick::Run
                    } else {
                        Pick::One
                    };
                    // ← → move the cursor along its row: the rows chosen stay as they are.
                    if at.map(|(from, _)| from) != Some(row) {
                        choose(&key_state, &drawn.selected, row, pick, select, window, cx);
                    }
                }
            })
            .child(header)
            .child(body)
            .child(measure)
    }
}

/// The key of the column written in on row `index`, if one is.
fn editing_here(state: &Entity<GridState>, index: usize, cx: &App) -> Option<SharedString> {
    state
        .read(cx)
        .editing
        .as_ref()
        .filter(|(row, _)| *row == index)
        .map(|(_, key)| key.clone())
}

/// The place of the column `x` px from the grid's start, with the moving columns scrolled `across`: the last column
/// past the end.
fn place_at(laid: &Laidout, across: f32, x: f32) -> usize {
    let (from, mut x) = if x < laid.still_width {
        (0, x)
    } else {
        (laid.still, x - laid.still_width + across)
    };
    let last = laid.order.len().saturating_sub(1);
    let upto = if from < laid.still {
        laid.still
    } else {
        laid.order.len()
    };
    for (place, width) in laid.widths.iter().enumerate().take(upto).skip(from) {
        if x < *width {
            return place;
        }
        x -= width;
    }
    upto.saturating_sub(1).min(last)
}

/// Chooses `row` as `pick` asks and tells the app.
fn choose(
    state: &Entity<GridState>,
    chosen: &BTreeSet<usize>,
    row: usize,
    pick: Pick,
    select: &Selected,
    window: &mut Window,
    cx: &mut App,
) {
    let anchor = state.read(cx).anchor;
    let (chosen, anchor) = picked(chosen, anchor, row, pick);
    state.update(cx, |state, _| state.anchor = Some(anchor));
    select(chosen, window, cx);
}

/// Opens the cell at `row` and the column at `place` to be written in, where its column allows it.
#[allow(clippy::too_many_arguments)]
fn start_edit(
    state: &Entity<GridState>,
    field: &Entity<InputState>,
    drawn: &Drawn,
    editable: bool,
    row: usize,
    place: usize,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(column) = drawn
        .laid
        .order
        .get(place)
        .map(|index| &drawn.columns[*index])
    else {
        return;
    };
    if !editable || !column.editable {
        return;
    }
    let words = (drawn.cell)(row, &column.key);
    let key = column.key.clone();
    state.update(cx, |state, cx| {
        state.editing = Some((row, key));
        state.edit_focused = false;
        state.edit_from = words.clone();
        cx.notify();
    });
    field.update(cx, |field, cx| field.set_value(words, window, cx));
    // The field is in the window once this frame is drawn.
    let field = field.clone();
    window.defer(cx, move |window, cx| {
        let focus = field.focus_handle(cx);
        window.focus(&focus, cx);
    });
}

/// Closes the cell written in: what was written goes to the app, unless `leave`.
fn end_edit(
    state: &Entity<GridState>,
    field: &Entity<InputState>,
    edit: Option<(&Edited, usize, &SharedString)>,
    leave: bool,
    window: &mut Window,
    cx: &mut App,
) {
    if state.read(cx).editing.is_none() {
        return;
    }
    state.update(cx, |state, cx| {
        state.editing = None;
        state.edit_focused = false;
        cx.notify();
    });
    if leave {
        return;
    }
    if let Some((edit, row, key)) = edit {
        let words = field.read(cx).value();
        if words == state.read(cx).edit_from {
            return;
        }
        edit(row, key, words, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use gpui_kit::SharedString;

    use super::{
        GridColumn, GridState, Laidout, Pick, across_to_show, arranged, moved_column, picked,
        place_at, stepped,
    };

    fn keys(keys: &[&'static str]) -> Vec<SharedString> {
        keys.iter().map(|key| SharedString::from(*key)).collect()
    }

    #[test]
    fn the_owner_s_order_holds_and_new_columns_come_after_it() {
        let columns = [
            GridColumn::new("a", "A"),
            GridColumn::new("b", "B"),
            GridColumn::new("c", "C"),
        ];
        assert_eq!(arranged(&columns, &[]), vec![0, 1, 2]);
        assert_eq!(arranged(&columns, &keys(&["c", "a"])), vec![2, 0, 1]);
        assert_eq!(
            arranged(&columns, &keys(&["gone", "b"])),
            vec![1, 0, 2],
            "a key no column has is passed over"
        );
    }

    #[test]
    fn a_column_moves_to_where_it_is_dropped() {
        let order = keys(&["a", "b", "c"]);
        assert_eq!(moved_column(&order, &"a".into(), 2), keys(&["b", "c", "a"]));
        assert_eq!(moved_column(&order, &"c".into(), 0), keys(&["c", "a", "b"]));
        assert_eq!(moved_column(&order, &"x".into(), 0), order);
    }

    #[test]
    fn the_cursor_steps_and_pages_and_stops_at_the_ends() {
        assert_eq!(stepped(None, 100, 3, "down", false), Some((0, 0)));
        assert_eq!(stepped(Some((5, 1)), 100, 3, "right", false), Some((5, 2)));
        assert_eq!(stepped(Some((5, 2)), 100, 3, "right", false), None);
        assert_eq!(
            stepped(Some((5, 1)), 100, 3, "pagedown", false),
            Some((15, 1))
        );
        assert_eq!(
            stepped(Some((95, 1)), 100, 3, "pagedown", false),
            Some((99, 1))
        );
        assert_eq!(stepped(Some((5, 1)), 100, 3, "down", true), Some((99, 1)));
        assert_eq!(stepped(Some((5, 1)), 100, 3, "home", false), Some((5, 0)));
        assert_eq!(
            stepped(Some((5, 1)), 0, 3, "down", false),
            None,
            "no rows, no cursor"
        );
        assert_eq!(stepped(Some((5, 1)), 100, 3, "x", false), None);
    }

    #[test]
    fn rows_are_chosen_one_more_or_as_a_run() {
        let none = BTreeSet::new();
        assert_eq!(picked(&none, None, 3, Pick::One), (BTreeSet::from([3]), 3));
        let three = BTreeSet::from([3]);
        assert_eq!(
            picked(&three, Some(3), 5, Pick::Toggle),
            (BTreeSet::from([3, 5]), 5)
        );
        assert_eq!(
            picked(&BTreeSet::from([3, 5]), Some(5), 3, Pick::Toggle),
            (BTreeSet::from([5]), 3)
        );
        assert_eq!(
            picked(&three, Some(3), 6, Pick::Run),
            (BTreeSet::from([3, 4, 5, 6]), 3)
        );
        assert_eq!(
            picked(&three, Some(3), 1, Pick::Run),
            (BTreeSet::from([1, 2, 3]), 3)
        );
    }

    #[test]
    fn the_columns_scroll_across_just_enough_to_show_the_cursor_s() {
        assert_eq!(across_to_show(0., 300., 100., 100.), 0., "in sight already");
        assert_eq!(across_to_show(0., 300., 250., 100.), 50.);
        assert_eq!(across_to_show(200., 300., 100., 100.), 100.);
    }

    #[test]
    fn a_click_finds_its_column_among_the_still_and_the_scrolled() {
        let columns = [
            GridColumn::new("a", "A").width(100.),
            GridColumn::new("b", "B").width(150.),
            GridColumn::new("c", "C").width(200.),
        ];
        let laid = Laidout::new(&columns, &GridState::default(), 1);
        assert_eq!(place_at(&laid, 0., 50.), 0);
        assert_eq!(place_at(&laid, 0., 120.), 1);
        assert_eq!(
            place_at(&laid, 100., 120.),
            1,
            "scrolled 100 across: 120 is 120 into the moving ones"
        );
        assert_eq!(place_at(&laid, 100., 180.), 2);
        assert_eq!(place_at(&laid, 0., 900.), 2, "past the end: the last");
    }
}
