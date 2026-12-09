//! A head over a slab's content: tools at its start, a title in its middle, a search or more tools at its end. The
//! shell lays it over the slab ([`crate::shell::Slab::head`]): it stays while the content scrolls, leaves the
//! window's three buttons their room where the slab holds them, and a drag on its empty ground moves the window —
//! the head of an app without a rail.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::grown;
use crate::shell::Palette;

/// The room between the head's three parts, px.
const GAP: f32 = 12.;
/// The most of the head's width its title takes: the tools beside it keep the rest.
const TITLE_MOST: f32 = 0.5;
/// What a screen reader counts the head's title as: the page's first heading.
const TITLE_LEVEL: usize = 1;

/// A head. Its start and its end share the room beside the title alike, so the title stands in the head's middle; a
/// toolbar in either takes the width it is given and puts what does not fit into its menu for more.
#[derive(IntoElement)]
pub struct Head {
    id: ElementId,
    start: Option<AnyElement>,
    title: Option<SharedString>,
    subtitle: Option<SharedString>,
    end: Option<AnyElement>,
}

impl Head {
    /// An empty head.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            start: None,
            title: None,
            subtitle: None,
            end: None,
        }
    }

    /// What stands at its start: mostly a [`super::Toolbar`].
    pub fn start(mut self, start: impl IntoElement) -> Self {
        self.start = Some(start.into_any_element());
        self
    }

    /// Its title, in its middle: what the window or the slab shows ("Posteingang").
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// A line under the title in the quiet ink ("12 ungelesen").
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// What stands at its end: a search field, a toolbar.
    pub fn end(mut self, end: impl IntoElement) -> Self {
        self.end = Some(end.into_any_element());
        self
    }
}

impl RenderOnce for Head {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        // The start and the end grow alike from nothing: the title between them stands in the middle.
        let side = || div().flex().flex_1().min_w_0().items_center();
        let title = self.title.map(|title| {
            div()
                .id((self.id.clone(), "title"))
                .role(Role::Heading)
                .aria_level(TITLE_LEVEL)
                .aria_label(title.clone())
                .flex()
                .flex_col()
                .items_center()
                .min_w_0()
                .max_w(relative(TITLE_MOST))
                .child(
                    div()
                        .max_w_full()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.ink)
                        .child(title),
                )
                .when_some(self.subtitle, |title, subtitle| {
                    title.child(
                        div()
                            .max_w_full()
                            .truncate()
                            .text_xs()
                            .text_color(palette.quiet)
                            .child(subtitle),
                    )
                })
        });
        div()
            .id(self.id)
            .flex()
            .items_center()
            .size_full()
            .gap(grown(GAP))
            .child(side().children(self.start))
            .children(title)
            .child(side().justify_end().children(self.end))
    }
}
