//! A placeholder while something loads: the shape of what will stand there — lines of text, a round picture, a
//! block — as quiet wells that breathe slowly, so the page does not jump when the content arrives. Under reduced
//! motion they stand still. A placeholder says nothing to a screen reader: what is loading is named where it is
//! awaited (a [`super::Spinner`] or the region's own name), not once per grey line.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::grown;
use crate::shell::Palette;

/// A line's height and corner, px: about a line of text at the body's size.
const LINE_HEIGHT: f32 = 12.;
/// A block's corner, px.
const BLOCK_CORNER: f32 = 12.;
/// How far apart the lines of a paragraph stand, px.
const LINE_GAP: f32 = 10.;
/// The last line of a paragraph is shorter, as the last line of a text is: its share of the width.
const LAST_LINE: f32 = 0.6;
/// How faint it gets at its faintest, and how long one breath takes.
const FAINTEST: f32 = 0.45;
const BREATH: Duration = Duration::from_millis(1600);

/// The shape of a placeholder.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    /// Lines of text: how many.
    Lines(usize),
    /// A circle of this diameter, px: an avatar, an icon.
    Circle(f32),
    /// A block of this height, px: a picture, a card.
    Block(f32),
}

/// A placeholder.
#[derive(IntoElement)]
pub struct Skeleton {
    id: ElementId,
    shape: Shape,
    width: Option<f32>,
}

impl Skeleton {
    /// One line of text, as wide as its place.
    pub fn line(id: impl Into<ElementId>) -> Self {
        Self::lines(id, 1)
    }

    /// `count` lines of a paragraph; the last one shorter.
    pub fn lines(id: impl Into<ElementId>, count: usize) -> Self {
        Self {
            id: id.into(),
            shape: Shape::Lines(count.max(1)),
            width: None,
        }
    }

    /// A circle `diameter` px across.
    pub fn circle(id: impl Into<ElementId>, diameter: f32) -> Self {
        Self {
            id: id.into(),
            shape: Shape::Circle(diameter),
            width: None,
        }
    }

    /// A block `height` px high, as wide as its place.
    pub fn block(id: impl Into<ElementId>, height: f32) -> Self {
        Self {
            id: id.into(),
            shape: Shape::Block(height),
            width: None,
        }
    }

    /// Its width, px, where it should not fill its place (a line that stands for a short title). A circle keeps its
    /// diameter.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
}

impl RenderOnce for Skeleton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let well = |element: Div| element.flex_none().bg(palette.well);
        let shape = match self.shape {
            Shape::Lines(count) => {
                div()
                    .flex()
                    .flex_col()
                    .gap(grown(LINE_GAP))
                    .children((0..count).map(|index| {
                        let last = count > 1 && index + 1 == count;
                        well(div())
                            .h(grown(LINE_HEIGHT))
                            .rounded(grown(LINE_HEIGHT / 2.))
                            .w(relative(if last { LAST_LINE } else { 1. }))
                    }))
            }
            Shape::Circle(diameter) => well(div()).size(grown(diameter)).rounded_full(),
            Shape::Block(height) => well(div()).h(grown(height)).rounded(grown(BLOCK_CORNER)),
        };
        // A circle keeps its diameter; a width given to it would make it an oval.
        let shape = shape.map(|shape| match (self.shape, self.width) {
            (Shape::Circle(_), _) => shape,
            (_, Some(width)) => shape.w(grown(width)),
            (_, None) => shape.w_full(),
        });
        if cx.reduce_motion() {
            shape.into_any_element()
        } else {
            shape
                .with_animation(self.id, Animation::new(BREATH).repeat(), |shape, delta| {
                    shape.opacity(breath(delta))
                })
                .into_any_element()
        }
    }
}

/// How visible it is at `delta` (0–1) of a breath: fully at the start and the end, [`FAINTEST`] halfway.
fn breath(delta: f32) -> f32 {
    let swing = (delta * std::f32::consts::TAU).cos() * 0.5 + 0.5;
    FAINTEST + (1. - FAINTEST) * swing
}

#[cfg(test)]
mod tests {
    use super::{FAINTEST, breath};

    #[test]
    fn a_breath_starts_and_ends_full_and_is_faintest_halfway() {
        assert!((breath(0.) - 1.).abs() < 1e-6);
        assert!((breath(1.) - 1.).abs() < 1e-6);
        assert!((breath(0.5) - FAINTEST).abs() < 1e-6);
    }
}
