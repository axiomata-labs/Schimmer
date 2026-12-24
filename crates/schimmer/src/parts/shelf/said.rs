//! What a row of a [`super::Shelf`] says beside its name: the lines under it ([`ShelfWords`]) and how what it leads to
//! stands, as a small sign ([`ShelfMark`]). Both are described, not drawn, by the app: so a row's height is known
//! without drawing it, and a closed row can show the sign of one in it.

use std::ops::Range;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{ABOUT_LINE, NAME_DOT, ROW_GAP, dot};
use crate::parts::grown;
use crate::parts::lines::kept;
use crate::shell::Palette;

/// The side of a sign's icon, and of the room every sign stands in, so that the names under one another line up, px.
const MARK: f32 = 12.;
/// The edge of the empty dot, px on the screen.
const MARK_LINE: f32 = 1.;
/// The side of the icon before words under a name, and the room between the two, px.
const WORDS_ICON: f32 = 11.;
const WORDS_GAP: f32 = 4.;

/// How what a row leads to stands, as a small sign before its name ([`super::ShelfRow::mark`]) — each a shape of its
/// own, never a colour alone. In the order of how much it wants the reader: the first of those in a closed row is the
/// one it shows.
///
/// [`Self::Waiting`] shows `CircleQuestionMark` and [`Self::Resting`] `Repeat`, which gpui-kit does not embed by
/// default: an app that uses them embeds them (`gpui_kit::assets::icon_assets!(ExtraIcons, [CircleQuestionMark,
/// Repeat])`, see `docs/pitfalls.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum ShelfMark {
    /// It waits for the reader: a question mark in the colour of care.
    Waiting,
    /// It did not succeed: a cross.
    Failed,
    /// It is under way: a dot of the accent.
    Working,
    /// Its work is done, but something it began goes on, a command say: an empty dot.
    Serving,
    /// It is done, and nobody has looked at it since: a tick.
    Done,
    /// It rests until its next round: two arrows in a circle.
    Resting,
}

impl ShelfMark {
    /// Its sign, in the room every sign has.
    pub(super) fn drawn(self, palette: &Palette) -> Div {
        let icon = |icon: IconName, ink: Hsla| {
            Icon::new(icon)
                .size(grown(MARK))
                .text_color(ink)
                .into_any_element()
        };
        let sign = match self {
            Self::Waiting => icon(IconName::CircleQuestionMark, palette.warning),
            Self::Failed => icon(IconName::CircleX, palette.danger),
            Self::Working => dot(NAME_DOT, palette.accent).into_any_element(),
            Self::Serving => dot(NAME_DOT, transparent_black())
                .border(px(MARK_LINE))
                .border_color(palette.quiet)
                .into_any_element(),
            Self::Done => icon(IconName::CircleCheck, palette.success),
            Self::Resting => icon(IconName::Repeat, palette.quiet),
        };
        div()
            .flex_none()
            .size(grown(MARK))
            .flex()
            .items_center()
            .justify_center()
            .child(sign)
    }
}

/// Words under a row's name ([`super::ShelfRow::line`], [`super::ShelfRow::passage`]), small and quiet.
#[derive(Clone, Debug)]
pub struct ShelfWords {
    text: SharedString,
    icon: Option<IconName>,
    lit: Vec<Range<usize>>,
}

impl ShelfWords {
    /// `text` on one line: a line's end in it is drawn as room between two words.
    pub fn new(text: impl Into<SharedString>) -> Self {
        let text = text.into();
        Self {
            // Byte for byte, so the ranges of `lit` stay where they are.
            text: match text.contains(['\n', '\r']) {
                true => text.replace(['\n', '\r'], " ").into(),
                false => text,
            },
            icon: None,
            lit: Vec::new(),
        }
    }

    /// A small sign before them: a branch's.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The places in the text that were looked for, in bytes, in the row's ink and firm — as
    /// [`crate::parts::hits_in`] finds them.
    pub fn lit(mut self, places: impl IntoIterator<Item = Range<usize>>) -> Self {
        self.lit = in_order(&self.text, places);
        self
    }

    /// What a screen reader hears of them.
    pub(super) fn text(&self) -> &SharedString {
        &self.text
    }

    /// They over `lines` lines at most, cut at the end of the last.
    fn drawn(self, lines: usize, palette: &Palette) -> Div {
        let look = HighlightStyle {
            color: Some(palette.ink),
            font_weight: Some(FontWeight::SEMIBOLD),
            ..HighlightStyle::default()
        };
        let lit = self.lit.into_iter().map(|place| (place, look));
        let words = div()
            .min_w_0()
            .map(|words| match lines {
                1 => words.truncate(),
                _ => words.overflow_hidden().line_clamp(lines).text_ellipsis(),
            })
            .child(StyledText::new(self.text).with_highlights(lit));
        div()
            .flex()
            .min_w_0()
            .gap(grown(WORDS_GAP))
            .children(self.icon.map(|icon| {
                // As high as a line: it stands in the middle of the first of them.
                h_flex().flex_none().h(grown(ABOUT_LINE)).child(
                    Icon::new(icon)
                        .size(grown(WORDS_ICON))
                        .text_color(palette.quiet),
                )
            }))
            .child(words)
    }
}

/// `places` in `text`, whole letters each and one after the other: drawn, any other would be a panic.
fn in_order(text: &str, places: impl IntoIterator<Item = Range<usize>>) -> Vec<Range<usize>> {
    let mut places: Vec<_> = places
        .into_iter()
        .filter_map(|place| kept(&place, text))
        .collect();
    places.sort_by_key(|place| place.start);
    let mut reached = 0;
    places.retain_mut(|place| {
        place.start = place.start.max(reached);
        reached = reached.max(place.end);
        place.start < place.end
    });
    places
}

/// What stands under a row's name, from the top.
pub(super) enum Under {
    /// Words beside each other on a line.
    Line(Vec<ShelfWords>),
    /// Words over this many lines.
    Passage(ShelfWords, usize),
}

impl Under {
    /// How many lines high it is.
    pub(super) fn lines(&self) -> usize {
        match self {
            Self::Line(_) => 1,
            Self::Passage(_, lines) => *lines,
        }
    }

    pub(super) fn words(&self) -> &[ShelfWords] {
        match self {
            Self::Line(words) => words,
            Self::Passage(words, _) => std::slice::from_ref(words),
        }
    }

    pub(super) fn drawn(self, palette: &Palette) -> Div {
        let height = ABOUT_LINE * self.lines() as f32;
        let line = div()
            .flex()
            .w_full()
            .flex_none()
            .h(grown(height))
            .overflow_hidden()
            .gap(grown(ROW_GAP))
            .text_xs()
            .line_height(grown(ABOUT_LINE))
            .text_color(palette.quiet);
        match self {
            Self::Line(words) => {
                let last = words.len().saturating_sub(1);
                line.children(words.into_iter().enumerate().map(|(at, words)| {
                    let text = words.text.clone();
                    // The last has what the others leave: it gives way first, and they only where it has nothing.
                    words
                        .drawn(1, palette)
                        .debug_selector(move || format!("shelf-words-at:{at}:{text}"))
                        .when(at == last, |words| words.flex_1())
                }))
            }
            Self::Passage(words, lines) => line.child(words.drawn(lines, palette).flex_1()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ShelfMark, ShelfWords, in_order};
    use crate::parts::hits_in;

    #[test]
    fn what_wants_the_reader_most_comes_first() {
        let mut marks = [
            ShelfMark::Resting,
            ShelfMark::Done,
            ShelfMark::Serving,
            ShelfMark::Working,
            ShelfMark::Failed,
            ShelfMark::Waiting,
        ];
        marks.sort();
        assert_eq!(
            marks,
            [
                ShelfMark::Waiting,
                ShelfMark::Failed,
                ShelfMark::Working,
                ShelfMark::Serving,
                ShelfMark::Done,
                ShelfMark::Resting,
            ]
        );
    }

    #[test]
    fn places_that_do_not_fit_the_text_are_cut_to_it() {
        // "ü" is two bytes: a place that ends in it ends before it.
        assert_eq!(in_order("für uns", [5..99, 0..2]), [0..1, 5..8]);
        assert_eq!(in_order("abcdef", [2..5, 0..3, 1..2]), [0..3, 3..5]);
        assert_eq!(in_order("abc", [9..12, 1..1]), [0..0; 0]);
    }

    #[test]
    fn a_line_s_end_is_room_and_moves_no_place() {
        let text = "eins\r\nzwei";
        let words = ShelfWords::new(text).lit(hits_in(text, "zwei"));
        assert_eq!(words.text().as_ref(), "eins  zwei");
        assert_eq!(&words.text()[words.lit[0].clone()], "zwei");
    }
}
