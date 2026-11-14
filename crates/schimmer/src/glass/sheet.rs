//! What a page is made of: its head, cards of rows, one row of a setting, a row that is picked, the keys of
//! what can be done with something.
//! Each takes plain values and draws in the glass's tone; none knows which app it is in.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::{Icon, Sizable as _, ThemeStyled as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::surface::{CARD_RADIUS, Tone, fade_line};

/// The room at a page's sides and under it, px.
const PAGE_SIDE: f32 = 28.;
/// The room above a page's title: the bar the window is moved by lies over it, see-through, and the page scrolls
/// under that bar.
const PAGE_TOP: f32 = 44.;
/// The size of a page's title, px: the one line of a page set large.
const TITLE: f32 = 30.;
/// The room inside a card, left and right of its rows.
pub const CARD_SIDE: f32 = 18.;

/// A page: its title, one line saying what it is for, and its content below.
pub fn page(
    title: impl Into<SharedString>,
    lead: impl Into<SharedString>,
    content: impl IntoElement,
    cx: &App,
) -> Div {
    let tone = Tone::of(cx);
    v_flex()
        .size_full()
        .min_w_0()
        .px(px(PAGE_SIDE))
        .pt(px(PAGE_TOP))
        .pb(px(PAGE_SIDE))
        .gap_5()
        .child(
            v_flex()
                .gap_1()
                .px(px(4.))
                .child(
                    div()
                        .text_size(px(TITLE))
                        .line_height(px(TITLE + 8.))
                        .font_weight(FontWeight::BOLD)
                        .child(title.into()),
                )
                .child(div().text_color(tone.quiet).child(lead.into())),
        )
        .child(content)
}

/// A page held to the window's height: its title and lead stay, and what stands below them — a [`Split`] — fills
/// the rest down to the window's lower edge and scrolls by itself. The shell must hold the page too
/// (`docs/glass.md` §4, step 5).
pub fn held_page(
    title: impl Into<SharedString>,
    lead: impl Into<SharedString>,
    content: impl IntoElement,
    cx: &App,
) -> Div {
    page(title, lead, div().flex_1().min_h_0().child(content), cx).pb_0()
}

/// How wide the list of a [`Split`] is, px.
const LIST_WIDTH: f32 = 252.;
/// The room between the list and what is picked in it, px.
const SPLIT_GAP: f32 = 22.;

/// A list at the left and, at the right, what is picked in it — the list a card as tall as the page, the other side
/// cards on the ground; each scrolls by itself. For a [`held_page`].
#[derive(IntoElement)]
pub struct Split {
    id: ElementId,
    list: AnyElement,
    detail: AnyElement,
    detail_scroll: Option<ScrollHandle>,
}

/// A [`Split`] of `list` and `detail`.
pub fn split(id: impl Into<ElementId>, list: impl IntoElement, detail: impl IntoElement) -> Split {
    Split {
        id: id.into(),
        list: list.into_any_element(),
        detail: detail.into_any_element(),
        detail_scroll: None,
    }
}

impl Split {
    /// Keeps where the right side is scrolled to in `handle`: a page that shows another thing there can go back
    /// to the top, and a test can ask how far there is to scroll.
    pub fn detail_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.detail_scroll = Some(handle.clone());
        self
    }
}

impl RenderOnce for Split {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tone = Tone::of(cx);
        h_flex()
            .size_full()
            .items_start()
            .child(
                // The card ends above the window's edge as the navigation does; its rows scroll inside it.
                div().flex_none().h_full().pb(px(PAGE_SIDE)).child(
                    tone.card().on(div()
                        .id((self.id.clone(), "list"))
                        .w(px(LIST_WIDTH))
                        .h_full()
                        .px(px(CARD_SIDE))
                        .py(px(12.))
                        .rounded(CARD_RADIUS)
                        .overflow_y_scroll()
                        .child(self.list)),
                ),
            )
            .child(
                // Runs to the window's lower edge: a card leaves there, not at a line in mid-air. The room at its
                // left is inside the scroller, so a card's shadow is not cut where the scroller begins.
                div()
                    .id((self.id, "detail"))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .when_some(self.detail_scroll, |detail, handle| {
                        detail.track_scroll(&handle)
                    })
                    .child(
                        v_flex()
                            .w_full()
                            .pl(px(SPLIT_GAP))
                            .pr(px(4.))
                            .pb(px(PAGE_SIDE))
                            .child(self.detail),
                    ),
            )
    }
}

/// A card: a few things that belong together, on the page's ground.
pub fn card(content: impl IntoElement, cx: &App) -> Div {
    Tone::of(cx)
        .card()
        .on(v_flex().w_full().px(px(CARD_SIDE)).rounded(CARD_RADIUS))
        .child(content)
}

/// What a group of cards is about, above them.
pub fn heading(title: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .px(px(6.))
        .pt_2()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(Tone::of(cx).quiet)
        .child(title.into())
}

/// A card of rows with a hairline between each two, and `title` above it.
pub fn group(
    title: impl Into<SharedString>,
    rows: impl IntoIterator<Item = AnyElement>,
    cx: &App,
) -> Div {
    let tone = Tone::of(cx);
    let mut list = v_flex().w_full();
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            list = list.child(fade_line(&tone));
        }
        list = list.child(row);
    }
    v_flex()
        .w_full()
        .gap_2()
        .child(heading(title, cx))
        .child(card(list, cx))
}

/// One row of a settings page: what it sets on the left, its control on the right.
pub fn setting_row(
    label: impl Into<SharedString>,
    hint: impl Into<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap_6()
        .py(px(14.))
        // The text gives way and wraps; the control keeps its width, so every row's control ends at the same edge.
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(div().font_weight(FontWeight::MEDIUM).child(label.into()))
                .child(
                    div()
                        .text_sm()
                        .text_color(Tone::of(cx).quiet)
                        .child(hint.into()),
                ),
        )
        .child(div().flex_none().child(control))
}

/// Rows of one card stacked with a hairline between each two. Built like a column — `child`, `children`, `when` —
/// so a part that gathers its rows step by step need not count them.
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
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tone = Tone::of(cx);
        let mut list = v_flex().w_full();
        for (index, row) in self.rows.into_iter().enumerate() {
            if index > 0 {
                list = list.child(fade_line(&tone));
            }
            list = list.child(row);
        }
        list
    }
}

/// The head of a card: what its rows are about, and one line more.
pub fn head(title: impl Into<SharedString>, hint: impl Into<SharedString>, cx: &App) -> Div {
    v_flex()
        .w_full()
        .gap_0p5()
        .py(px(14.))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title.into()))
        .child(
            div()
                .text_sm()
                .text_color(Tone::of(cx).quiet)
                .child(hint.into()),
        )
}

/// What hangs under a row: its calendars, its closed folders — a little inset, on a wash of its own, so it reads as
/// belonging to the row above.
pub fn nest(cx: &App) -> Div {
    v_flex()
        .w_full()
        .my(px(12.))
        .px(px(14.))
        .py(px(10.))
        .rounded(super::surface::ROW_RADIUS)
        .bg(Tone::of(cx).wash())
}

/// One line of a card with what can be done about it: the thing itself at the left, giving way and wrapping, its
/// keys at the right, each as wide as its word.
pub fn entry(main: impl IntoElement, keys: impl IntoElement) -> Div {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap_4()
        .py(px(12.))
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

/// What is called when a row is picked.
type Picked = Rc<dyn Fn(&mut Window, &mut App)>;

/// A row of a card that is picked by a click, Enter or Space — to open what hangs under it, or to show what can be
/// done with it. At rest it is only its words; under the pointer it wears a wash, picked a deeper one. With
/// [`PickRow::opens`] it shows an arrow that turns down when open.
#[derive(IntoElement)]
pub struct PickRow {
    id: ElementId,
    picked: bool,
    opens: bool,
    lit: bool,
    pick: Option<Picked>,
    children: Vec<AnyElement>,
}

impl PickRow {
    /// A row not picked, with nothing in it yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            picked: false,
            opens: false,
            lit: false,
            pick: None,
            children: Vec::new(),
        }
    }

    /// Whether it is the picked one.
    pub fn picked(mut self, picked: bool) -> Self {
        self.picked = picked;
        self
    }

    /// It opens something under it: an arrow at its head says so, and whether it is open.
    pub fn opens(mut self) -> Self {
        self.opens = true;
        self
    }

    /// It stands in a list one of whose rows is shown beside the list: picked, it wears the nub, as the page shown
    /// does in the navigation — a wash alone would not say at a glance which one that is.
    pub fn lit(mut self) -> Self {
        self.lit = true;
        self
    }

    /// Called when it is picked.
    pub fn on_pick(mut self, pick: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

impl ParentElement for PickRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for PickRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        /// How far the row reaches beyond its words at both sides, px: its wash has room, its words stay in line
        /// with the card's.
        const REACH: f32 = 10.;
        /// The room above and below its words, px.
        const ROW_ROOM: f32 = 7.;
        /// The height of one line of its words, px: the theme's 14 px at the row's line height of 1.4.
        const FIRST_LINE: f32 = 20.;
        let tone = Tone::of(cx);
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let focused = focus.is_focused(window);
        let wash = tone.wash();
        BaseButton::new(self.id)
            .selected(self.picked)
            .track_focus(&focus)
            .when_some(self.pick, |row, pick| {
                // A row's click is its own: nothing under it gets it too.
                row.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    pick(window, cx);
                })
            })
            .relative()
            // No width of its own: the column it stands in stretches it, and what it reaches beyond its words then
            // counts at both sides — a row as wide as its parent would only be shifted.
            .py(px(ROW_ROOM))
            .px(px(REACH))
            .mx(px(-REACH))
            .gap_2()
            .justify_start()
            // Its parts stand at its top: beside words that run over several lines, the arrow and a mark stay with
            // the first line instead of drifting to the middle.
            .items_start()
            // A base button sets its text as tall as its letters; a row's words may wrap.
            .line_height(relative(1.4))
            .rounded(super::surface::ROW_RADIUS)
            .cursor_pointer()
            // Every row of such a list keeps the room of an edge, so none moves when it is picked.
            .when(self.lit, |row| {
                row.border_1().border_color(gpui_kit::transparent_black())
            })
            .when(self.picked && self.lit, |row| tone.nub().on(row))
            .when(self.picked && !self.lit, |row| {
                row.bg(wash.opacity(wash.a * 1.6))
            })
            .when(!self.picked, |row| row.hover(|style| style.bg(wash)))
            .when(focused, |row| row.focus_ring_style(window, cx))
            .when(self.opens, |row| {
                row.child(
                    // As tall as the first line of the words beside it, so it sits level with that line.
                    div()
                        .flex_none()
                        .h(px(FIRST_LINE))
                        .flex()
                        .items_center()
                        .child(
                            Icon::new(if self.picked {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            })
                            .small()
                            .text_color(tone.quiet),
                        ),
                )
            })
            .children(self.children)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{
        AppContext as _, Context, IntoElement, ParentElement as _, Render, ScrollHandle,
        Styled as _, TestAppContext, Window, WindowOptions, div, px,
    };

    use super::{held_page, split};

    /// A held page whose right side is far taller than any window.
    struct Tall(ScrollHandle);

    impl Render for Tall {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let sides = split("tall", div().h(px(40.)), div().h(px(5_000.))).detail_scroll(&self.0);
            div()
                .size_full()
                .child(held_page("Title", "What it is for.", sides, cx))
        }
    }

    #[gpui_kit::test]
    fn what_is_picked_in_a_list_scrolls_when_it_is_taller_than_the_window(cx: &mut TestAppContext) {
        let handle = ScrollHandle::new();
        let window = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            let handle = handle.clone();
            gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
                cx.new(|_| Tall(handle))
            })
            .expect("a test window opens")
            .0
        });
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            // Layout settles what there is to scroll; the handle knows it from the frame after.
            window.render_frame(cx);
        })
        .unwrap();
        assert!(
            handle.max_offset().y > px(1_000.),
            "the right side has somewhere to scroll to: {:?}",
            handle.max_offset()
        );
    }
}
