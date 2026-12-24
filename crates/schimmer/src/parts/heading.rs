//! What orders a page: a divider between what does not belong together, a section's heading over what does, an
//! empty state where nothing is yet, and an avatar for a person or a voice.

use std::panic::Location;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Card, grown};
use crate::shell::{Palette, cards_around};

/// A section heading's room above and below, px: more above, so it belongs to what follows.
const HEADING_ABOVE: f32 = 8.;
const HEADING_BELOW: f32 = 2.;
/// The room between a heading and its note, px.
const NOTE_GAP: f32 = 8.;
/// The circle round an empty state's sign and the sign in it, px.
const EMPTY_RING: f32 = 56.;
const EMPTY_SIGN: f32 = 24.;
/// The room around an empty state, and between its parts, px.
const EMPTY_PAD: f32 = 32.;
const EMPTY_GAP: f32 = 12.;
/// The widest an empty state's sentence runs, px: a sentence, not a column.
const EMPTY_MEASURE: f32 = 360.;
/// An avatar's side unless asked for another, px; its initials at this share of its side.
const AVATAR: f32 = 32.;
const INITIALS: f32 = 0.4;
/// How many letters an avatar's initials have at most.
const INITIALS_COUNT: usize = 2;
/// How much of an avatar in a stack the next one covers, of its side, and the rim that parts them, px.
const STACK_OVERLAP: f32 = 0.22;
const STACK_RIM: f32 = 2.;
/// How many avatars a stack shows unless told otherwise, before "+3" stands for the rest.
const STACK_SHOWN: usize = 4;
/// A divider's thickness, px.
const HAIRLINE: f32 = 1.;
/// The level a section's heading has under the page's statement.
const HEADING_LEVEL: usize = 2;

/// A line between what does not belong together: the ink, faint, across or down.
#[derive(IntoElement, Default)]
pub struct Divider {
    down: bool,
}

impl Divider {
    /// A line across.
    pub fn new() -> Self {
        Self::default()
    }

    /// A line down, between things side by side.
    pub fn down(mut self) -> Self {
        self.down = true;
        self
    }
}

impl RenderOnce for Divider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .flex_none()
            .bg(palette.ink.opacity(palette.edge))
            .map(|line| {
                if self.down {
                    line.w(grown(HAIRLINE)).self_stretch()
                } else {
                    line.h(grown(HAIRLINE)).w_full()
                }
            })
    }
}

/// A section's heading: small and strong, with a quieter note beside it ("3 Stimmen").
#[derive(IntoElement)]
pub struct SectionHeading {
    id: ElementId,
    title: SharedString,
    note: Option<SharedString>,
}

impl SectionHeading {
    /// A heading `title`; a screen reader hears it as a heading under the page's statement.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            note: None,
        }
    }

    /// A note beside it in the quiet ink.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }
}

impl RenderOnce for SectionHeading {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .id(self.id)
            .role(Role::Heading)
            .aria_level(HEADING_LEVEL)
            .aria_label(self.title.clone())
            .flex()
            .items_baseline()
            .gap(grown(NOTE_GAP))
            .pt(grown(HEADING_ABOVE))
            .pb(grown(HEADING_BELOW))
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.ink)
                    .child(self.title),
            )
            .children(self.note.map(|note| {
                div()
                    .text_sm()
                    .text_color(palette.quiet)
                    .child(super::words("note", note))
            }))
    }
}

/// Where nothing is yet: a sign in a circle, a sentence that says what will be here and how it comes, and the key that
/// brings it. It lies on a card of its own in the middle of the room it is given; on a card already — in a dialog, in a
/// popover — it adds none.
#[derive(IntoElement)]
pub struct EmptyState {
    icon: IconName,
    says: SharedString,
    lead: Option<SharedString>,
    key: Option<AnyElement>,
    /// Where the app made it: the id of its words.
    at: &'static Location<'static>,
}

impl EmptyState {
    /// An empty state with `icon` and the sentence `says` ("Noch keine Stimmen.").
    #[track_caller]
    pub fn new(icon: IconName, says: impl Into<SharedString>) -> Self {
        Self {
            icon,
            says: says.into(),
            lead: None,
            key: None,
            at: Location::caller(),
        }
    }

    /// A second, quieter sentence: how something comes here.
    pub fn lead(mut self, lead: impl Into<SharedString>) -> Self {
        self.lead = Some(lead.into());
        self
    }

    /// The key that brings what is missing — usually a [`super::Key`].
    pub fn key(mut self, key: impl IntoElement) -> Self {
        self.key = Some(key.into_any_element());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        if cards_around(cx) == 0 {
            // Laid out again inside the card, where it takes the card's colours.
            let card = Card::new()
                .w_full()
                .max_w(grown(EMPTY_MEASURE + 2. * EMPTY_PAD))
                .p(grown(0.))
                .child(self);
            return div().flex().justify_center().w_full().child(card);
        }
        let palette = Palette::of(cx);
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(grown(EMPTY_GAP))
            .p(grown(EMPTY_PAD))
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(grown(EMPTY_RING))
                    .rounded_full()
                    .bg(palette.well)
                    .child(
                        Icon::new(self.icon)
                            .size(grown(EMPTY_SIGN))
                            .text_color(palette.quiet),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .max_w(grown(EMPTY_MEASURE))
                    .text_center()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(palette.ink)
                            .child(super::words(
                                super::made_at(self.at, &self.says),
                                self.says.clone(),
                            )),
                    )
                    .children(self.lead.map(|lead| {
                        div()
                            .text_sm()
                            .text_color(palette.quiet)
                            .child(super::words(
                                (super::made_at(self.at, &self.says), "lead"),
                                lead,
                            ))
                    })),
            )
            .children(self.key)
    }
}

/// An avatar: a person's or a voice's picture in a circle, or their initials where there is none. Beside the name it
/// stands for — in a row — a screen reader passes it over; alone, [`Avatar::heard`] makes it a picture it names.
#[derive(IntoElement)]
pub struct Avatar {
    heard: Option<ElementId>,
    name: SharedString,
    picture: Option<ImageSource>,
    side: f32,
}

impl Avatar {
    /// The avatar of `name`, whose initials stand in for a picture.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            heard: None,
            name: name.into(),
            picture: None,
            side: AVATAR,
        }
    }

    /// The picture: a file, bytes or an address.
    pub fn picture(mut self, picture: impl Into<ImageSource>) -> Self {
        self.picture = Some(picture.into());
        self
    }

    /// A screen reader hears it as a picture of its name: where no name stands beside it.
    pub fn heard(mut self, id: impl Into<ElementId>) -> Self {
        self.heard = Some(id.into());
        self
    }

    /// Its side, px.
    pub fn side(mut self, side: f32) -> Self {
        self.side = side;
        self
    }
}

/// Avatars stacked, each covering the edge of the one before, and "+3" for those past the ones shown. To a screen
/// reader it is one picture, named by the app ("Ada, Ben, Cem und 3 weitere").
#[derive(IntoElement)]
pub struct AvatarStack {
    id: ElementId,
    name: SharedString,
    avatars: Vec<Avatar>,
    shown: usize,
    side: f32,
}

impl AvatarStack {
    /// A stack of `avatars` from the left, named `name` for a screen reader.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        avatars: impl IntoIterator<Item = Avatar>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            avatars: avatars.into_iter().collect(),
            shown: STACK_SHOWN,
            side: AVATAR,
        }
    }

    /// How many it shows before "+3" stands for the rest.
    pub fn shown(mut self, shown: usize) -> Self {
        self.shown = shown.max(1);
        self
    }

    /// The side of each, px.
    pub fn side(mut self, side: f32) -> Self {
        self.side = side;
        self
    }
}

/// How many of `count` avatars a stack that shows `shown` draws, and how many "+3" stands for: where only one would
/// be left over, it is drawn in place of a "+1".
fn stacked(count: usize, shown: usize) -> (usize, usize) {
    if count <= shown.saturating_add(1) {
        (count, 0)
    } else {
        (shown, count - shown)
    }
}

impl RenderOnce for AvatarStack {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let side = self.side;
        let (drawn, rest) = stacked(self.avatars.len(), self.shown);
        // Each after the first sits in a rim of the card's colour, so where it overlaps the one before a gap parts
        // them; on the card's colour too, as a face's well is not opaque and would let the one before show through.
        let rimmed = move |index: usize, face: AnyElement| {
            div()
                .flex_none()
                .rounded_full()
                .bg(palette.card)
                .when(index > 0, |rim| {
                    rim.border(grown(STACK_RIM))
                        .border_color(palette.card)
                        .ml(grown(-side * STACK_OVERLAP - STACK_RIM))
                })
                .child(face)
        };
        let more = (rest > 0).then(|| {
            div()
                .size(grown(side))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(palette.well)
                .text_color(palette.quiet)
                .text_size(grown(side * INITIALS))
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("+{rest}"))
                .into_any_element()
        });
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .role(Role::Image)
            .aria_label(self.name)
            .children(
                self.avatars
                    .into_iter()
                    .take(drawn)
                    .map(|avatar| avatar.side(side).into_any_element())
                    .chain(more)
                    .enumerate()
                    .map(|(index, face)| rimmed(index, face)),
            )
    }
}

/// The initials of `name`: the first letters of its first words, as capitals.
fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(INITIALS_COUNT)
        .flat_map(char::to_uppercase)
        .collect()
}

impl RenderOnce for Avatar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let letters = initials(&self.name);
        let centred = || div().size_full().flex().items_center().justify_center();
        div()
            .when_some(self.heard, |avatar, id| {
                avatar.child(
                    div()
                        .id(id)
                        .role(Role::Image)
                        .aria_label(self.name)
                        .absolute()
                        .size_full(),
                )
            })
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(grown(self.side))
            .rounded_full()
            .overflow_hidden()
            .bg(palette.well)
            .text_color(palette.ink)
            .text_size(grown(self.side * INITIALS))
            .font_weight(FontWeight::SEMIBOLD)
            .map(|avatar| match self.picture {
                Some(picture) => avatar.child(
                    img(picture)
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        // Where the picture does not come, the initials do; while it comes, the well alone.
                        .with_fallback(move || centred().child(letters.clone()).into_any_element()),
                ),
                None => avatar.child(letters),
            })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::assets::IconName;
    use gpui_kit::{
        App, AppContext as _, Context, IntoElement, ParentElement as _, Render, RenderOnce,
        TestAppContext, Window, WindowOptions, div,
    };

    use super::{EmptyState, initials, stacked};
    use crate::parts::Card;
    use crate::shell::cards_around;
    use crate::testing::Opened as _;

    /// A part that notes on how many cards it was laid out.
    #[derive(IntoElement)]
    struct Probe(Rc<Cell<Option<usize>>>);

    impl RenderOnce for Probe {
        fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
            self.0.set(Some(cards_around(cx)));
            div()
        }
    }

    /// An empty state on a page, and one on a card.
    #[derive(Clone, Default)]
    struct Page {
        alone: Rc<Cell<Option<usize>>>,
        on_card: Rc<Cell<Option<usize>>>,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let empty = |cards: &Rc<Cell<Option<usize>>>| {
                EmptyState::new(IconName::Inbox, "Noch nichts.").key(Probe(Rc::clone(cards)))
            };
            div()
                .child(empty(&self.alone))
                .child(Card::new().child(empty(&self.on_card)))
        }
    }

    #[gpui_kit::test]
    fn an_empty_state_lies_on_one_card_wherever_it_stands(cx: &mut TestAppContext) {
        let page = Page::default();
        let shown = page.clone();
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| cx.new(|_| shown))
        })
        .opened(cx);
        cx.run_until_parked();
        assert_eq!(page.alone.get(), Some(1), "it brings its own");
        assert_eq!(page.on_card.get(), Some(1), "it adds none to the one there");
    }

    #[test]
    fn a_stack_draws_one_more_in_place_of_a_plus_one() {
        assert_eq!(stacked(3, 4), (3, 0));
        assert_eq!(stacked(5, 4), (5, 0));
        assert_eq!(stacked(6, 4), (4, 2));
        assert_eq!(stacked(0, 4), (0, 0));
    }

    #[test]
    fn initials_are_the_first_two_words_first_letters_in_capitals() {
        assert_eq!(initials("ada lovelace"), "AL");
        assert_eq!(initials("Aurora"), "A");
        assert_eq!(initials("Anna Maria Sommer"), "AM");
        assert_eq!(initials("  "), "");
        assert_eq!(initials("ölmühle nord"), "ÖN");
    }
}
