//! A list of suggestions over an editor's text — a completion's, a code action's — that leaves the keys and the
//! focus to the editor: the app moves its light (↑↓ go to the core), the list scrolls along, and a click on an item
//! is told without taking the focus. A card may stand beside it — the lit item's documentation —, where the window
//! has room ([`SuggestionList::beside`]).

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::beside::Beside;
use super::card::ordered;
use crate::parts::grown;
use crate::parts::lines::Token;
use crate::parts::overlay::{ITEM_CORNER, SHEET_INSET, WINDOW_ROOM, roomed, sheet};
use crate::parts::{DISABLED, tip};
use crate::shell::Palette;

/// An item's height, the room beside its words and between its pieces, px.
const ROW_HEIGHT: f32 = 24.;
const ROW_PAD: f32 = 6.;
const ROW_GAP: f32 = 8.;
/// How many items show before the list scrolls, unless said otherwise.
const ROWS: usize = 12;
/// The list's width unless said otherwise, px.
const WIDTH: f32 = 380.;
/// A kind's badge: its side and corner, px; its ground, of its colour.
const BADGE: f32 = 16.;
const BADGE_CORNER: f32 = 4.;
const BADGE_GROUND: f32 = 0.16;
/// The width of an item's number, px.
const NUMBER_WIDTH: f32 = 10.;
/// How many items are numbered: 1 to 9, as the keys that take them.
const NUMBERED: usize = 9;
/// The most of an item's width its detail takes.
const DETAIL_MOST: f32 = 0.45;
/// How the item under the pointer shows, of the ink: fainter than the light.
const HOVERED: f32 = 0.05;
/// The room between the list and a card beside it, px.
const BESIDE_GAP: f32 = 4.;

/// What kind of thing a suggestion is: told by a small badge in its kind's colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SymbolKind {
    Function,
    Method,
    Constructor,
    Field,
    Variable,
    Constant,
    Type,
    Interface,
    Enum,
    EnumMember,
    Module,
    Keyword,
    Snippet,
    File,
    Text,
}

impl SymbolKind {
    /// The badge's letters and the kind of word whose colour it wears.
    fn badge(self) -> (&'static str, Option<Token>) {
        match self {
            Self::Function => ("f", Some(Token::Function)),
            Self::Method => ("m", Some(Token::Function)),
            Self::Constructor => ("c", Some(Token::Function)),
            Self::Field => ("p", Some(Token::Property)),
            Self::Variable => ("v", Some(Token::Variable)),
            Self::Constant => ("k", Some(Token::Constant)),
            Self::Type => ("T", Some(Token::Type)),
            Self::Interface => ("I", Some(Token::Type)),
            Self::Enum => ("E", Some(Token::Type)),
            Self::EnumMember => ("e", Some(Token::Constant)),
            Self::Module => ("{}", Some(Token::Keyword)),
            Self::Keyword => ("kw", Some(Token::Keyword)),
            Self::Snippet => ("<>", None),
            Self::File => ("/", None),
            Self::Text => ("ab", None),
        }
    }
}

/// An item of a [`SuggestionList`].
#[derive(Clone, Debug, Default)]
pub struct Suggestion {
    kind: Option<SymbolKind>,
    label: SharedString,
    matched: Vec<Range<usize>>,
    detail: Option<SharedString>,
    disabled: Option<SharedString>,
}

impl Suggestion {
    /// An item that says `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }

    /// What kind of thing it is: a badge before its words.
    pub fn kind(mut self, kind: SymbolKind) -> Self {
        self.kind = Some(kind);
        self
    }

    /// The bytes of its label what was typed matched: firmer.
    pub fn matched(mut self, matched: impl IntoIterator<Item = Range<usize>>) -> Self {
        self.matched = matched.into_iter().collect();
        self
    }

    /// More about it, quiet at its right end: a type, a module.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// It cannot be taken, for `reason`: fainter, the reason a tooltip; a click on it is not told.
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.disabled = Some(reason.into());
        self
    }
}

type Picked = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// What a list keeps from frame to frame: where it scrolls, and the light it last scrolled to.
struct ListState {
    scroll: ScrollHandle,
    followed: Option<(Option<usize>, usize)>,
}

/// A list of suggestions the app lays over an editor ([`super::EditorView::overlay`]): its light where the app
/// says, a click told through [`Self::on_pick`]. It takes neither the keys nor the focus — they stay with the
/// editor, whose core moves the light and takes the lit item.
#[derive(IntoElement)]
pub struct SuggestionList {
    id: ElementId,
    name: SharedString,
    items: Vec<Suggestion>,
    lit: Option<usize>,
    numbered: bool,
    rows: usize,
    width: f32,
    pick: Option<Picked>,
    beside: Option<AnyElement>,
}

impl SuggestionList {
    /// A list named `name` for a screen reader ("Suggestions"), of `items`, none lit.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        items: impl IntoIterator<Item = Suggestion>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            items: items.into_iter().collect(),
            lit: None,
            numbered: false,
            rows: ROWS,
            width: WIDTH,
            pick: None,
            beside: None,
        }
    }

    /// The item lit: the one Enter would take. The list scrolls to it when it changes.
    pub fn lit(mut self, lit: Option<usize>) -> Self {
        self.lit = lit;
        self
    }

    /// Whether the first nine items show their numbers, as the keys that take them: a code action's list.
    pub fn numbered(mut self, numbered: bool) -> Self {
        self.numbered = numbered;
        self
    }

    /// How many items show before it scrolls; twelve unless said otherwise.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /// Its width, px at the words' own size: it grows with them ([`crate::parts::grown`]).
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// A card beside it — mostly a [`super::CodeCard`] with the lit item's documentation —: right of the list where the
    /// window has room, else left of it, else below or above, and never past the window's edge. Where the list hangs
    /// is the list's alone: the card does not push it away from the cursor. The card is laid out in the list's room:
    /// one wider than the list wraps at its width — give it a width ([`super::CodeCard::most`]) no wider than the list.
    pub fn beside(mut self, card: impl IntoElement) -> Self {
        self.beside = Some(card.into_any_element());
        self
    }

    /// Called with the item a click takes; never with a disabled one.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

impl RenderOnce for SuggestionList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let mono = cx.theme().mono_font_family.clone();
        let state =
            window.use_keyed_state((self.id.clone(), "suggestions"), cx, |_, _| ListState {
                scroll: ScrollHandle::new(),
                followed: None,
            });
        let following = (self.lit, self.items.len());
        let scroll = state.update(cx, |state, _| {
            // A new light, or other items (the list filtered as more is typed): the light is brought into view.
            if state.followed != Some(following) {
                state.followed = Some(following);
                if let Some(lit) = self.lit {
                    state.scroll.scroll_to_item(lit);
                }
            }
            state.scroll.clone()
        });
        let count = self.items.len();
        // A list of suggestions is short: its count is far inside what a float keeps.
        let shown = count.min(self.rows) as f32;
        let items: Vec<AnyElement> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let number = (self.numbered && index < NUMBERED).then(|| index + 1);
                suggestion_row(
                    index,
                    item,
                    self.lit == Some(index),
                    number,
                    &palette,
                    &mono,
                    self.pick.clone(),
                )
            })
            .collect();
        let beside = self.beside;
        let list = sheet(&palette)
            .id(self.id.clone())
            .role(Role::ListBox)
            .aria_label(self.name)
            .w(grown(self.width))
            .occlude()
            // A click on the list is the list's: the editor under it is not pressed, and keeps the focus.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .id((self.id, "items"))
                    .flex()
                    .flex_col()
                    .px(grown(SHEET_INSET))
                    // The room above and below is the rows': without any, the sheet keeps it itself.
                    .min_h(grown(SHEET_INSET * 2.))
                    .max_h(grown(ROW_HEIGHT * shown + SHEET_INSET * 2.))
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .children(roomed(items)),
            );
        let Some(card) = beside else {
            return list.into_any_element();
        };
        let noted: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::default();
        let note = Rc::clone(&noted);
        div()
            .relative()
            .child(list)
            // Laid out before the card: where the list stands, the card is placed beside it.
            .child(
                canvas(move |bounds, _, _| note.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
            .child(Beside {
                list: noted,
                card,
                gap: crate::parts::grown_px(BESIDE_GAP, window),
                edge: px(WINDOW_ROOM),
            })
            .into_any_element()
    }
}

/// One item: its badge, its number, its label with what was matched firmer, its detail at the right.
fn suggestion_row(
    index: usize,
    item: Suggestion,
    lit: bool,
    number: Option<usize>,
    palette: &Palette,
    mono: &SharedString,
    pick: Option<Picked>,
) -> AnyElement {
    let enabled = item.disabled.is_none();
    let hovered = palette.ink.opacity(HOVERED);
    let looks: Vec<(Range<usize>, HighlightStyle)> = ordered(
        item.matched
            .iter()
            .filter(|range| {
                range.start < range.end
                    && range.end <= item.label.len()
                    && item.label.is_char_boundary(range.start)
                    && item.label.is_char_boundary(range.end)
            })
            .map(|range| {
                (
                    range.clone(),
                    HighlightStyle {
                        font_weight: Some(FontWeight::BOLD),
                        color: Some(palette.ink),
                        ..Default::default()
                    },
                )
            })
            .collect(),
    );
    let badge = item.kind.map(|kind| {
        let (letters, token) = kind.badge();
        let colour = token
            .and_then(|token| token.look(palette).color)
            .unwrap_or(palette.quiet);
        div()
            .flex_none()
            .size(grown(BADGE))
            .rounded(grown(BADGE_CORNER))
            .bg(colour.opacity(BADGE_GROUND))
            .text_color(colour)
            .font_family(mono.clone())
            .text_xs()
            .flex()
            .items_center()
            .justify_center()
            .child(letters)
    });
    div()
        .id(("suggestion", index))
        .debug_selector(move || format!("suggestion:{index}"))
        .role(Role::ListBoxOption)
        .aria_label(item.label.clone())
        .when_some(item.detail.clone(), |row, detail| {
            row.aria_description(detail)
        })
        .aria_selected(lit)
        .flex()
        .flex_none()
        .items_center()
        .gap(grown(ROW_GAP))
        .h(grown(ROW_HEIGHT))
        .px(grown(ROW_PAD))
        .rounded(grown(ITEM_CORNER))
        .when(lit, |row| row.bg(palette.well))
        .when(!lit && enabled, |row| row.hover(move |row| row.bg(hovered)))
        .when(!enabled, |row| row.opacity(DISABLED))
        .when_some(item.disabled.clone(), |row, reason| {
            row.tooltip(tip(reason))
        })
        .children(badge)
        .when_some(number, |row, number| {
            row.child(
                div()
                    .flex_none()
                    .w(grown(NUMBER_WIDTH))
                    .text_color(palette.quiet)
                    .font_family(mono.clone())
                    .text_sm()
                    .child(number.to_string()),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_family(mono.clone())
                .text_sm()
                .text_color(palette.card_ink)
                .child(StyledText::new(item.label).with_highlights(looks)),
        )
        .when_some(item.detail, |row, detail| {
            row.child(
                div()
                    .flex_none()
                    .max_w(relative(DETAIL_MOST))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_xs()
                    .text_color(palette.quiet)
                    .child(detail),
            )
        })
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            if enabled && let Some(pick) = pick.clone() {
                window.defer(cx, move |window, cx| pick(index, window, cx));
            }
        })
        .into_any_element()
}
