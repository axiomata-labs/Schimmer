//! The card: a ground a step lighter than its slab, round-cornered, for what belongs together — a figure, a setting
//! and its switches, a section of a page. Its parts draw in the card's roles ([`crate::shell::OnCard`]), so they read
//! on a card of any colour, also one that is light on a dark slab.

use std::panic::Location;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::grown;
use crate::shell::{OnCard, Palette};

/// A card's corner, px.
pub const CARD_CORNER: f32 = 18.;
/// The room inside a card, and between what it holds, px.
const PAD: f32 = 18.;
const GAP: f32 = 14.;
/// The level of a card's title among the page's headings: under a section's heading (level 2).
const CARD_LEVEL: usize = 3;

/// A card. Its children stand one under the other.
#[derive(IntoElement)]
pub struct Card {
    title: Option<SharedString>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
    /// Where the app titled it: the id of its title.
    at: &'static Location<'static>,
}

impl Card {
    /// An empty card.
    #[track_caller]
    pub fn new() -> Self {
        Self {
            title: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
            at: Location::caller(),
        }
    }

    /// What `build` makes, built when the card lays it out: `build` gets the palette in the card's roles, so words,
    /// wells and marks drawn with it read on the card — also where the card is light on a dark slab. What is built
    /// before (with `Palette::of` in the page's render) has the slab's roles.
    pub fn child_with(
        mut self,
        build: impl FnOnce(&Palette, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.children
            .push(Later(Box::new(build)).into_any_element());
        self
    }

    /// A heading over what it holds.
    #[track_caller]
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self.at = Location::caller();
        self
    }
}

type Build = Box<dyn FnOnce(&Palette, &mut Window, &mut App) -> AnyElement>;

/// What is built when it is laid out: inside a card, with the card's roles.
#[derive(IntoElement)]
struct Later(Build);

impl RenderOnce for Later {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        // On a card its own ink is the card's, whether or not it differs from the slab's in lightness.
        let palette = Palette {
            ink: palette.card_ink,
            quiet: palette.card_quiet,
            ..palette
        };
        (self.0)(&palette, window, cx)
    }
}

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Card {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let mut card = div()
            .flex()
            .flex_col()
            .gap(grown(GAP))
            .p(grown(PAD))
            .rounded(grown(CARD_CORNER))
            .bg(palette.card)
            .text_color(palette.card_ink)
            .when_some(palette.card_edge(), |card, edge| {
                card.border_1().border_color(edge)
            });
        // What the app asks of the card's frame — its width, its room — goes over the card's own.
        card.style().refine(&self.style);
        card.child(OnCard::new(
            div()
                .flex()
                .flex_col()
                .gap(grown(GAP))
                .when_some(self.title, |body, title| {
                    // The heading of what the card holds, under the page's section headings.
                    body.child(
                        div()
                            .id(super::made_at(self.at, &title))
                            .role(Role::Heading)
                            .aria_level(CARD_LEVEL)
                            .aria_label(title.clone())
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(title),
                    )
                })
                .children(self.children),
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Context, Hsla, IntoElement, ParentElement as _, Render, RenderOnce,
        TestAppContext, Window, WindowOptions, div, hsla,
    };

    use super::Card;
    use crate::shell::{self, Colours, OwnColours, Palette};
    use crate::testing::Opened as _;

    /// A part that keeps the ink it was laid out with.
    #[derive(IntoElement)]
    struct Probe(Rc<Cell<Option<Hsla>>>);

    impl RenderOnce for Probe {
        fn render(self, _: &mut Window, cx: &mut gpui_kit::App) -> impl IntoElement {
            self.0.set(Some(Palette::of(cx).ink));
            div()
        }
    }

    struct Page {
        outside: Rc<Cell<Option<Hsla>>>,
        inside: Rc<Cell<Option<Hsla>>>,
        built: Rc<Cell<Option<Hsla>>>,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(Probe(Rc::clone(&self.outside))).child(
                Card::new()
                    .child(Probe(Rc::clone(&self.inside)))
                    .child_with({
                        let built = Rc::clone(&self.built);
                        move |palette, _, _| {
                            built.set(Some(palette.ink));
                            div().into_any_element()
                        }
                    }),
            )
        }
    }

    #[gpui_kit::test]
    fn a_part_on_a_light_card_over_a_dark_slab_takes_the_card_s_ink(cx: &mut TestAppContext) {
        let (outside, inside, built) = (
            Rc::new(Cell::new(None)),
            Rc::new(Cell::new(None)),
            Rc::new(Cell::new(None)),
        );
        let (seen_outside, seen_inside, seen_built) =
            (Rc::clone(&outside), Rc::clone(&inside), Rc::clone(&built));
        let own = Colours {
            slab: Some(hsla(0.62, 0.3, 0.2, 1.)),
            card: Some(hsla(0., 0., 0.98, 1.)),
            ..Colours::default()
        };
        let (opened, palette) = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            shell::colours(
                OwnColours {
                    light: own,
                    dark: own,
                },
                cx,
            );
            let task = gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Page {
                    outside,
                    inside,
                    built,
                })
            });
            (task, Palette::of(cx))
        });
        opened.opened(cx);
        cx.run_until_parked();
        assert_eq!(
            seen_outside.get(),
            Some(palette.ink),
            "on the slab, the slab's ink"
        );
        assert_eq!(
            seen_inside.get(),
            Some(palette.card_ink),
            "on the card, the card's"
        );
        assert_ne!(palette.ink, palette.card_ink);
        assert_eq!(
            seen_built.get(),
            Some(palette.card_ink),
            "built in the card, with the card's ink"
        );
        assert_eq!(
            cx.update(|cx| Palette::of(cx).ink),
            palette.ink,
            "after the card, the slab's again"
        );
    }
}
