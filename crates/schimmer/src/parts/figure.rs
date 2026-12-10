//! A figure tile and a list row. The tile is GEO's: a card with a sign in a circle, what is measured, the figure large
//! and a note under it — how it moved, where it comes from. The row is one line of a list: a sign or an avatar
//! before it, a title and a quieter detail, and what can be done with it at its end; chosen, it sinks into a well and
//! an upright line of ink marks it — a row filled with the ink would swallow the avatar in it.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Card, DISABLED, Inert as _, focus_of, grown};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The circle round a tile's sign, px.
const SIGN_RING: f32 = 36.;
/// The figure's size and line, px: large, but under the page's statement.
const FIGURE: f32 = 28.;
const FIGURE_LINE: f32 = 34.;
/// The room between a trend's arrow and its words, px.
const TREND_GAP: f32 = 2.;
/// The room between a tile's sign and its words, px.
const TILE_GAP: f32 = 12.;
/// A row's least height, the room inside it and its corner, px.
const ROW_HEIGHT: f32 = 44.;
const ROW_PAD: f32 = 12.;
const ROW_GAP: f32 = 12.;
const ROW_CORNER: f32 = 12.;
/// The line of ink that marks a chosen row: its width, and how far it stays from the row's top and bottom, px.
const MARK: f32 = 3.;
const MARK_INSET: f32 = 10.;
/// A row's title and detail lines, px: room for what hangs below the line ("g", "j").
const TITLE_LINE: f32 = 18.;
const DETAIL_LINE: f32 = 16.;

/// Which way a figure moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trend {
    /// It grew.
    Up,
    /// It shrank.
    Down,
}

/// A figure tile.
#[derive(IntoElement)]
pub struct Figure {
    label: SharedString,
    value: SharedString,
    icon: Option<IconName>,
    note: Option<(Option<Trend>, SharedString)>,
}

impl Figure {
    /// A tile measuring `label` ("Sichtbarkeit") at `value` ("48 %").
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            icon: None,
            note: None,
        }
    }

    /// A sign in a circle over it.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A note under the figure ("in 30 Tagen").
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some((None, note.into()));
        self
    }

    /// A note under the figure that says how it moved, after an arrow ("+6 seit letzter Woche"). The arrow wears the
    /// ink: a figure moving is no cause for the accent.
    pub fn trend(mut self, trend: Trend, note: impl Into<SharedString>) -> Self {
        self.note = Some((Some(trend), note.into()));
        self
    }
}

impl RenderOnce for Figure {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        Card::new().child(FigureBody(self))
    }
}

/// What a figure tile holds, drawn when the card lays it out: in the card's roles, its words in the card's ink.
#[derive(IntoElement)]
struct FigureBody(Figure);

impl RenderOnce for FigureBody {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (ink, quiet) = (palette.card_ink, palette.card_quiet);
        let figure = self.0;
        div()
            .flex()
            .flex_col()
            .gap(grown(TILE_GAP))
            .children(figure.icon.map(|icon| {
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(grown(SIGN_RING))
                    .rounded_full()
                    .bg(palette.well)
                    .child(Icon::new(icon).small().text_color(ink))
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_sm().text_color(quiet).child(figure.label))
                    .child(
                        div()
                            .text_size(grown(FIGURE))
                            .line_height(grown(FIGURE_LINE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ink)
                            .child(figure.value),
                    )
                    .children(figure.note.map(|(trend, note)| {
                        div()
                            .flex()
                            .items_center()
                            .gap(grown(TREND_GAP))
                            .text_sm()
                            .text_color(quiet)
                            .children(trend.map(|trend| {
                                Icon::new(match trend {
                                    Trend::Up => IconName::ArrowUp,
                                    Trend::Down => IconName::ArrowDown,
                                })
                                .xsmall()
                                .text_color(ink)
                            }))
                            .child(note)
                    })),
            )
    }
}

type Clicked = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A row of a list.
#[derive(IntoElement)]
pub struct Row {
    id: ElementId,
    title: SharedString,
    detail: Option<SharedString>,
    leading: Option<AnyElement>,
    trailing: Option<AnyElement>,
    chosen: bool,
    disabled: bool,
    on_click: Option<Clicked>,
    wraps: bool,
    flush: bool,
}

impl Row {
    /// A row titled `title`.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: None,
            leading: None,
            trailing: None,
            chosen: false,
            disabled: false,
            on_click: None,
            wraps: false,
            flush: false,
        }
    }

    /// A quieter line under the title.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// What stands before it: a sign, an avatar.
    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_any_element());
        self
    }

    /// What stands at its end: a badge, a quiet key, a switch.
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }

    /// Whether it is the row chosen: then it wears the ink.
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    /// Its words wrap rather than end in "…": for rows whose words are what they hold.
    pub fn wrap(mut self) -> Self {
        self.wraps = true;
        self
    }

    /// Its words stand where the words around it stand — in a card, under its title —, not a row's room further in;
    /// its ground, while pointed at or chosen, reaches out into that room.
    pub fn flush(mut self) -> Self {
        self.flush = true;
        self
    }

    /// Whether it cannot be pressed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called on a click, Enter or Space: then the row can be pressed.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// A row's frame as wide as the list, or flush: reaching out by its room on either side, so its words stand where
/// the others do. A full width would only move a flush row aside, its far end short by that room; at its natural
/// width, stretched by the list, the room taken on both sides widens it.
fn widened<E: Styled>(row: E, flush: bool) -> E {
    if flush {
        row.mx(grown(-ROW_PAD))
    } else {
        row.w_full()
    }
}

impl RenderOnce for Row {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let wraps = self.wraps;
        let flush = self.flush;
        let usable = !self.disabled && self.on_click.is_some();
        let ground = if self.chosen {
            palette.well
        } else {
            gpui_kit::transparent_black()
        };
        let mark = self.chosen.then(|| {
            div()
                .absolute()
                .left_0()
                .top(grown(MARK_INSET))
                .bottom(grown(MARK_INSET))
                .w(grown(MARK))
                .rounded_full()
                .bg(palette.chosen)
        });
        // Its name to a screen reader: the title; the detail says more.
        let (spoken, said) = (self.title.clone(), self.detail.clone());
        let words = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .text_sm()
                    .line_height(grown(TITLE_LINE))
                    .font_weight(FontWeight::MEDIUM)
                    .when(!wraps, |line| line.truncate())
                    .child(self.title),
            )
            .children(self.detail.map(|detail| {
                div()
                    .text_xs()
                    .line_height(grown(DETAIL_LINE))
                    .text_color(palette.quiet)
                    .when(!wraps, |line| line.truncate())
                    .child(detail)
            }));
        // What the row shows, the same whether it can be pressed or not; its ground is the row's own.
        let body = div()
            .relative()
            .flex()
            .items_center()
            .justify_start()
            .gap(grown(ROW_GAP))
            .size_full()
            .min_h(grown(ROW_HEIGHT))
            .px(grown(ROW_PAD))
            .text_color(palette.ink)
            .children(mark)
            .children(self.leading.map(|leading| div().flex_none().child(leading)))
            .child(words)
            .children(self.trailing);
        let Some(on_click) = self.on_click else {
            // A row that cannot be pressed is a line of the list to a screen reader, not a key.
            return div()
                .id(self.id)
                .role(Role::ListItem)
                .aria_label(spoken)
                .when_some(said, |row, said| row.aria_description(said))
                .map(|row| widened(row, flush))
                .rounded(grown(ROW_CORNER))
                .bg(ground)
                .when(self.disabled, |row| row.opacity(DISABLED))
                .child(body)
                .into_any_element();
        };
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let chosen = self.chosen;
        BaseButton::new(self.id)
            .track_focus(&focus)
            .disabled(self.disabled)
            .selected(chosen)
            // One of the list's options to a screen reader, and whether it is the one chosen.
            .role(Role::ListBoxOption)
            // The key takes no description of its own: its detail follows its title.
            .accessibility_label(match said {
                Some(said) => SharedString::from(format!("{spoken}, {said}")),
                None => spoken,
            })
            .aria_selected(chosen)
            .when(usable, |row| {
                // A row's click is its own: nothing under it gets it too.
                row.on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    on_click(event, window, cx);
                })
                .cursor_pointer()
                .when(!chosen, |row| {
                    row.hover(move |style| style.bg(palette.well))
                })
            })
            .when(self.disabled, |row| {
                row.inert().cursor_not_allowed().opacity(DISABLED)
            })
            .map(|row| widened(row, flush))
            .rounded(grown(ROW_CORNER))
            .bg(ground)
            .keyed_ring(focused, window, cx)
            .child(body)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Pixels, Render,
        Styled as _, TestAppContext, Window, WindowOptions, canvas, div, px,
    };

    use super::{ROW_PAD, Row};
    use crate::testing::Opened as _;

    /// Where a row's sign before it and its part at its end lay out, as wide as a list of [`LIST`] px at [`AT`].
    struct List {
        flush: bool,
        start: Rc<Cell<Option<Bounds<Pixels>>>>,
        end: Rc<Cell<Option<Bounds<Pixels>>>>,
    }

    const AT: f32 = 100.;
    const LIST: f32 = 200.;

    fn noted(into: &Rc<Cell<Option<Bounds<Pixels>>>>) -> impl IntoElement {
        let into = Rc::clone(into);
        canvas(move |bounds, _, _| into.set(Some(bounds)), |_, (), _, _| {}).size(px(1.))
    }

    impl Render for List {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let row = Row::new("row", "Eine Zeile")
                .leading(noted(&self.start))
                .trailing(noted(&self.end));
            div()
                .pl(px(AT))
                .child(div().w(px(LIST)).flex().flex_col().child(if self.flush {
                    row.flush()
                } else {
                    row
                }))
        }
    }

    fn laid_out(flush: bool, cx: &mut TestAppContext) -> (f32, f32) {
        let (start, end) = (Rc::new(Cell::new(None)), Rc::new(Cell::new(None)));
        let (seen_start, seen_end) = (Rc::clone(&start), Rc::clone(&end));
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| List {
                    flush,
                    start: seen_start,
                    end: seen_end,
                })
            })
        })
        .opened(cx);
        cx.run_until_parked();
        let (start, end) = (start.get().expect("drawn"), end.get().expect("drawn"));
        (f32::from(start.left()), f32::from(end.right()))
    }

    #[gpui_kit::test]
    fn a_row_keeps_its_room_inside_the_list(cx: &mut TestAppContext) {
        let (start, end) = laid_out(false, cx);
        assert_eq!(start, AT + ROW_PAD);
        assert_eq!(end, AT + LIST - ROW_PAD);
    }

    #[gpui_kit::test]
    fn a_flush_row_reaches_out_on_both_sides(cx: &mut TestAppContext) {
        let (start, end) = laid_out(true, cx);
        assert_eq!(start, AT, "its words stand where the list's do");
        assert_eq!(
            end,
            AT + LIST,
            "its far end reaches as far out as its near one"
        );
    }
}
