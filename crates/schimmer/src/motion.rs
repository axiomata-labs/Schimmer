//! The library's motion: how long a part takes to come and to go, how far it rises, and the springs it turns and
//! glides by — one measure for every part, and for an app that moves its own things in step with them. Everything here
//! is there at once where the system or the app asks for less motion (`App::reduce_motion`, [`crate::shell::Needs`]):
//! [`Turning::shown`] and [`comes`] are told so, and gpui-base's `spring` asks by itself.
//!
//! Something that comes eases out and is soon there; something that goes leaves quicker still, so it never stands in
//! the way of what follows.

use std::time::{Duration, Instant};

use gpui_kit::base::Spring;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, ElementId, IntoElement, Styled, ease_out_quint,
};

/// How long something takes to come — a menu, a popover, a toast, a tooltip, what a disclosure opens.
pub const COMES: Duration = Duration::from_millis(170);
/// How long something takes to go: quicker than it came.
pub const GOES: Duration = Duration::from_millis(110);
/// How far a float rises into its place as it comes, px at the words' own size.
pub const RISE: f32 = 8.;
/// A chosen word taking the ink's opposite, in step with the marker that glides under it.
pub const LIGHT_UP: Spring = Spring::new(Duration::from_millis(300)).with_damping(1.);
/// A chevron's quarter turn as what it heads opens: quick, without overshoot.
pub const TURN: Spring = Spring::new(Duration::from_millis(220)).with_damping(1.);
/// How long the rail takes to fold to its icons, or to open again.
pub const FOLDS: Duration = Duration::from_millis(220);
/// The faintest a thing that comes is drawn, of its full strength: never invisible, so a window that gets no frames —
/// covered, or locked — still shows it, if not quite at full strength (`docs/pitfalls.md`).
pub const FAINTEST: f32 = 0.35;

/// Whether something is open, and since when it comes or goes — for what stays drawn while it goes: an overlay, the
/// rail's fold.
#[derive(Debug, Default, Clone, Copy)]
pub struct Turning {
    /// Whether it is open, or on its way there.
    pub open: bool,
    /// When it turned, how long it comes and goes, and how far it had come then: turned back on its way, it goes on
    /// from there rather than from its end.
    turned: Option<(Instant, Duration, Duration, f32)>,
}

impl Turning {
    /// Open, or closed: from now on it comes in [`COMES`], or goes in [`GOES`].
    pub fn turn(&mut self, open: bool) {
        self.turn_in(open, COMES, GOES);
    }

    /// Open, or closed: from now on it comes in `comes`, or goes in `goes`.
    pub fn turn_in(&mut self, open: bool, comes: Duration, goes: Duration) {
        if self.open != open {
            let (from, _) = self.shown(false);
            self.open = open;
            self.turned = Some((Instant::now(), comes, goes, from));
        }
    }

    /// Open, or closed, at once: where the change is not one to be watched — the window grew past a width.
    pub fn set(&mut self, open: bool) {
        self.open = open;
        self.turned = None;
    }

    /// How far it has come, 0–1, and whether it is still on its way; at once where it must `still` (less motion).
    pub fn shown(&self, still: bool) -> (f32, bool) {
        let rest = if self.open { 1. } else { 0. };
        let Some((turned, comes, goes, from)) = self.turned.filter(|_| !still) else {
            return (rest, false);
        };
        let lasts = if self.open { comes } else { goes };
        let gone = turned.elapsed().as_secs_f32() / lasts.as_secs_f32();
        if gone >= 1. {
            return (rest, false);
        }
        (from + (rest - from) * ease_out_quint()(gone), true)
    }
}

/// `element` fading in over [`COMES`], from [`FAINTEST`], from the frame it is first drawn — again each time it comes back after it was
/// gone; at once under less motion. `id` names it among its siblings.
pub fn comes<E>(id: impl Into<ElementId>, element: E, cx: &App) -> AnyElement
where
    E: IntoElement + Styled + 'static,
{
    if cx.reduce_motion() {
        return element.into_any_element();
    }
    element
        .with_animation(
            id,
            Animation::new(COMES).with_easing(ease_out_quint()),
            |element, shown| element.opacity(FAINTEST + (1. - FAINTEST) * shown),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn under_less_motion_it_is_there_at_once_and_otherwise_on_its_way() {
        let mut turning = Turning::default();
        turning.turn(true);
        assert_eq!(turning.shown(true), (1., false));
        let (shown, moving) = turning.shown(false);
        assert!(moving && shown < 1.);
        turning.set(false);
        assert_eq!(turning.shown(false), (0., false), "set: no way to go");
    }

    #[test]
    fn turned_back_on_its_way_it_goes_on_from_where_it_was() {
        let mut turning = Turning::default();
        turning.turn(true);
        turning.turn(false);
        let (shown, moving) = turning.shown(false);
        assert!(
            moving && shown < 0.5,
            "it had hardly come, so it does not leap open: {shown}"
        );
    }

    #[test]
    fn it_goes_quicker_than_it_comes() {
        assert!(GOES < COMES);
    }
}
