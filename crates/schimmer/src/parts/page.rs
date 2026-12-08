//! What a page is built of, put together from the parts: cards of rows with a divider between each two, cards side
//! by side where the slab is wide, the head of a card, a line with its keys, the keys under a thing, what hangs under
//! a row, and a section's heading. Every app's settings and lists are made of these, so they are Schimmer's, not each
//! app's own. [`head`] and [`nest`] read the palette where the page is drawn, so they wear the slab's roles; on a card
//! whose roles differ from its slab's — light on a dark slab — build them inside [`Card::child_with`].

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use super::{Card, Divider, SectionHeading, grown};
use crate::grid::{COLUMNS, Cell, Grid, Size};
use crate::shell::Palette;

/// The room above and below the head of a card and an entry of a card, px.
const HEAD_ROOM: f32 = 14.;
const ENTRY_ROOM: f32 = 12.;
/// What hangs under a row: the room between it and the rows around it, and its own room inside at the sides and
/// above and below, px — a little inset, so it reads as the row's.
const NEST_ROOM: f32 = 12.;
const NEST_SIDE: f32 = 14.;
const NEST_TOP: f32 = 10.;
/// The corner of what hangs under a row, px.
const NEST_CORNER: f32 = 14.;

/// What a group of cards or a stretch of a list holds, above it. Its id is made of its words: a heading has no state
/// to keep, so two of the same words on one page only share an id, never a state.
pub fn heading(title: impl Into<SharedString>) -> SectionHeading {
    let title = title.into();
    SectionHeading::new(ElementId::Name(format!("heading:{title}").into()), title)
}

/// A card holding `content`. What a card holds brings its own room above and below — a stack of rows each its own,
/// a column of fields its padding — so the card keeps only its room at the sides.
pub fn card(content: impl IntoElement) -> Card {
    Card::new().w_full().py(grown(0.)).child(content)
}

/// A card of `rows` with a divider between each two, and `title` above it.
pub fn group(title: impl Into<SharedString>, rows: impl IntoIterator<Item = AnyElement>) -> Div {
    v_flex()
        .w_full()
        .gap_2()
        .child(heading(title))
        .child(card(stack().children(rows)))
}

/// Cards two side by side where the slab is wide, so a wide window is not half empty; one under the other where it
/// is not. `id` is the grid's, unique in the app: the grid keeps its width under it.
pub fn side_by_side(id: impl Into<ElementId>, cards: impl IntoIterator<Item = AnyElement>) -> Grid {
    Grid::new(id).cells(
        cards
            .into_iter()
            .map(|card| Cell::new(card).span(COLUMNS).at(Size::Wide, COLUMNS / 2)),
    )
}

/// Rows of one card stacked with a divider between each two. Built like a column — `child`, `children`, `when` — so a
/// page that gathers its rows step by step need not count them.
#[derive(IntoElement)]
pub struct Stack {
    rows: Vec<AnyElement>,
}

/// An empty [`Stack`].
pub fn stack() -> Stack {
    Stack { rows: Vec::new() }
}

impl ParentElement for Stack {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.rows.extend(elements);
    }
}

impl RenderOnce for Stack {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut list = v_flex().w_full();
        for (index, row) in self.rows.into_iter().enumerate() {
            if index > 0 {
                list = list.child(Divider::new());
            }
            list = list.child(row);
        }
        list
    }
}

/// The head of a card: what its rows are about, and one line more in the quiet ink.
pub fn head(title: impl Into<SharedString>, hint: impl Into<SharedString>, cx: &App) -> Div {
    v_flex()
        .w_full()
        .gap_0p5()
        .py(grown(HEAD_ROOM))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title.into()))
        .child(
            div()
                .text_sm()
                .text_color(Palette::of(cx).quiet)
                .child(hint.into()),
        )
}

/// One line of a card with what can be done about it: the thing itself at the left, giving way and wrapping, its
/// keys at the right, each as wide as its word.
pub fn entry(main: impl IntoElement, keys: impl IntoElement) -> Div {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_4()
        .py(grown(ENTRY_ROOM))
        .child(div().flex_1().min_w_0().child(main))
        .child(h_flex().flex_none().items_center().gap_2().child(keys))
}

/// The keys of what can be done with the thing above them: side by side at the left, and the one that takes
/// something away for good apart at the right, where no hand lands on it by habit.
pub fn key_bar(keys: impl IntoIterator<Item = AnyElement>, apart: Option<AnyElement>) -> Div {
    h_flex()
        .w_full()
        .items_center()
        .gap_2()
        .flex_wrap()
        .children(keys)
        .child(div().flex_1())
        .children(apart)
}

/// What hangs under a row — the items it holds, the exceptions to it: a little inset, in a well of its own, so it
/// reads as belonging to the row above.
pub fn nest(cx: &App) -> Div {
    v_flex()
        .w_full()
        .my(grown(NEST_ROOM))
        .px(grown(NEST_SIDE))
        .py(grown(NEST_TOP))
        .rounded(grown(NEST_CORNER))
        .bg(Palette::of(cx).well)
}
