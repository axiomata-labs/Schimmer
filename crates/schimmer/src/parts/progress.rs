//! Progress: a thin well filled with the ink as far as a job has come — or, where nobody knows how far, a short
//! piece of ink that runs through it — and the spinner, a small turning sign for a wait without a measure. Both
//! stand still where motion is to be spared: the piece rests at the start, the sign stops. A screen reader hears
//! what is under way and, where it is known, how far.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::{Progress as BaseProgress, ProgressIndicator, ProgressTrack};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::grown;
use crate::shell::Palette;

/// The well's height, px.
const WELL: f32 = 6.;
/// How much of the well the running piece takes, and how long it takes to run through.
const PIECE: f32 = 0.3;
const RUN: Duration = Duration::from_millis(1400);
/// How long the spinner's sign takes to turn once.
const TURN: Duration = Duration::from_millis(900);
/// The whole: a job done, percent.
const WHOLE: f32 = 100.;

/// A progress bar.
#[derive(IntoElement)]
pub struct Progress {
    id: ElementId,
    name: SharedString,
    done: Option<f32>,
}

impl Progress {
    /// A bar for the job `name` ("Stimme wird geladen"), as yet without a measure: a piece of ink runs through it.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            done: None,
        }
    }

    /// How far the job has come, percent: the ink fills the well this far.
    pub fn done(mut self, percent: f32) -> Self {
        // A measure that is no number shows nothing done rather than a bar of no width at all.
        self.done = Some(if percent.is_nan() {
            0.
        } else {
            percent.clamp(0., WHOLE)
        });
        self
    }
}

/// Where the running piece begins at `delta` of its run, as a share of the well: it comes in from beyond the start and
/// leaves beyond the end, so it never stands still at either.
fn running(delta: f32) -> f32 {
    -PIECE + delta * (1. + PIECE)
}

impl RenderOnce for Progress {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let ink = div()
            .absolute()
            .top_0()
            .bottom_0()
            .rounded_full()
            .bg(palette.chosen);
        let fill = match self.done {
            Some(done) => ProgressIndicator::new()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(relative(done / WHOLE))
                .rounded_full()
                .bg(palette.chosen)
                .into_any_element(),
            // Resting at the start, the piece reads as under way, not as half done.
            None if cx.reduce_motion() => ink.left_0().w(relative(PIECE)).into_any_element(),
            None => ink
                .w(relative(PIECE))
                .with_animation(
                    (self.id.clone(), "run"),
                    Animation::new(RUN).repeat().with_easing(ease_in_out),
                    |piece, delta| piece.left(relative(running(delta))),
                )
                .into_any_element(),
        };
        BaseProgress::new(self.id)
            .accessibility_label(self.name)
            .when_some(self.done, |progress, done| progress.value(done))
            .indeterminate(self.done.is_none())
            .w_full()
            .child(
                ProgressTrack::new()
                    .relative()
                    .w_full()
                    .h(grown(WELL))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(palette.well)
                    .child(fill),
            )
    }
}

/// A spinner: a wait without a measure, small, in the quiet ink.
#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
    name: SharedString,
}

impl Spinner {
    /// A spinner for the wait `name` ("Wird gesucht"), for a screen reader.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
        }
    }
}

impl RenderOnce for Spinner {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let sign = Icon::new(IconName::Loader)
            .small()
            .text_color(palette.quiet);
        div()
            .id(self.id.clone())
            .role(Role::ProgressIndicator)
            .aria_label(self.name)
            .flex_none()
            .map(|spinner| {
                if cx.reduce_motion() {
                    spinner.child(sign)
                } else {
                    spinner.child(sign.with_animation(
                        (self.id, "turn"),
                        Animation::new(TURN).repeat(),
                        |sign, delta| sign.transform(Transformation::rotate(percentage(delta))),
                    ))
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{PIECE, running};

    #[test]
    fn the_running_piece_comes_in_before_the_start_and_leaves_past_the_end() {
        assert!((running(0.) + PIECE).abs() < f32::EPSILON);
        assert!((running(1.) - 1.).abs() < f32::EPSILON);
    }
}
