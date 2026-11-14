//! The slider: a well with a nub in it, as the choice is — only that the nub is taken along it. What fills the well
//! behind the nub is neutral: a slider sets a measure, nothing lives there. Dragging, the arrow keys, focus and what
//! a screen reader hears are gpui-base's.

use gpui_kit::base::{Slider as BaseSlider, SliderIndicator, SliderThumb, SliderTrack};
use gpui_kit::component::slider::SliderState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::surface::{CONTROL_HEIGHT, Tone};

/// The well's height and the nub's side, px.
const WELL: f32 = 8.;
const NUB: f32 = 20.;

/// A slider over the measure `state` holds.
#[derive(IntoElement)]
pub struct Slider {
    state: Entity<SliderState>,
    label: Option<SharedString>,
}

impl Slider {
    /// A slider over `state`.
    pub fn new(state: &Entity<SliderState>) -> Self {
        Self {
            state: state.clone(),
            label: None,
        }
    }

    /// What a screen reader calls it: the slider itself shows no text.
    pub fn named(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// How far along its well a value lies, 0–1.
fn along(value: f32, min: f32, max: f32) -> f32 {
    if max <= min {
        return 0.;
    }
    ((value - min) / (max - min)).clamp(0., 1.)
}

impl RenderOnce for Slider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tone = Tone::of(cx);
        let at = {
            let state = self.state.read(cx);
            along(state.value().end(), state.min_value(), state.max_value())
        };
        // The nub is bright on both themes, as the thumb of a switch is: it is what the hand takes.
        let (rest, lifted) = (tone.thumb(1.), tone.key(1.));
        BaseSlider::new(&self.state)
            .when_some(self.label, |slider, label| {
                slider.accessibility_label(label)
            })
            .flex()
            .flex_1()
            .items_center()
            .w_full()
            .child(
                SliderTrack::new(&self.state)
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .w_full()
                    .h(px(CONTROL_HEIGHT))
                    // Room for half the nub at both ends, so it never leaves the control.
                    .px(px(NUB / 2.))
                    .cursor_pointer()
                    .child(
                        tone.well()
                            .on(SliderIndicator::new(&self.state)
                                .relative()
                                .w_full()
                                .h(px(WELL))
                                .rounded_full())
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left_0()
                                    .w(relative(at))
                                    .rounded_full()
                                    .bg(tone.ink.opacity(0.45)),
                            )
                            .child(
                                rest.on(SliderThumb::new(&self.state)
                                    .absolute()
                                    .top(px(-(NUB - WELL) / 2. - 1.))
                                    .left(relative(at))
                                    .ml(px(-NUB / 2.))
                                    .size(px(NUB))
                                    .rounded_full()
                                    .hover(|nub| nub.border_color(lifted.edge))),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::along;

    #[test]
    fn a_value_lies_along_its_well_and_never_beyond_it() {
        assert_eq!(along(40., 40., 100.), 0.);
        assert_eq!(along(70., 40., 100.), 0.5);
        assert_eq!(along(100., 40., 100.), 1.);
        assert_eq!(along(120., 40., 100.), 1.);
        assert_eq!(along(5., 5., 5.), 0.);
    }
}
