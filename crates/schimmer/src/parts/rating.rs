//! A rating: a row of stars, as many filled as the rating says. One that can be set is a stop for the Tab key and a
//! slider to a screen reader: ← ↓ and → ↑ take a star away and give one, Home takes all, End gives all, a digit sets
//! that many; the pointer over a star shows what a click there would give, and a click on the rating it already has
//! takes it back to none. One that only shows — an average, "4,3" — fills the last star in part, and is a measure to
//! a screen reader. A digit sets up to nine stars.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{focus_of, grown};
use crate::ring::KeyedRing as _;
use crate::shell::{Palette, hold_still};

/// How many stars a rating has unless told otherwise, and the side of each, px.
const STARS: u8 = 5;
const STAR: f32 = 20.;
/// The room between two stars, px.
const STAR_GAP: f32 = 2.;
/// How strongly the stars a click would give show while the pointer is over them: the ink, fainter.
const PREVIEW: f32 = 0.55;

type Rated = Rc<dyn Fn(u8, &mut Window, &mut App)>;

/// A row of stars.
#[derive(IntoElement)]
pub struct Rating {
    id: ElementId,
    name: SharedString,
    value: f32,
    most: u8,
    side: f32,
    spoken: Option<SharedString>,
    on_rate: Option<Rated>,
}

impl Rating {
    /// A rating named `name` for a screen reader ("Bewertung"), standing at `value` of five stars. Without
    /// [`Rating::on_rate`] it only shows, and `value` may lie between whole stars.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, value: f32) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            value,
            most: STARS,
            side: STAR,
            spoken: None,
            on_rate: None,
        }
    }

    /// How many stars it has.
    pub fn most(mut self, most: u8) -> Self {
        self.most = most.max(1);
        self
    }

    /// The side of a star, px.
    pub fn side(mut self, side: f32) -> Self {
        self.side = side;
        self
    }

    /// What a screen reader hears as its value, in the app's language ("4,3 von 5 Sternen"); else the number.
    pub fn spoken(mut self, spoken: impl Into<SharedString>) -> Self {
        self.spoken = Some(spoken.into());
        self
    }

    /// Called with the whole stars asked for, 0 to the most: it can be set.
    pub fn on_rate(mut self, rate: impl Fn(u8, &mut Window, &mut App) + 'static) -> Self {
        self.on_rate = Some(Rc::new(rate));
        self
    }
}

/// How much of star `index` (from 0) a rating of `value` fills: 0 to 1.
fn filled(value: f32, index: u8) -> f32 {
    (value - f32::from(index)).clamp(0., 1.)
}

/// The stars a key asks for from `stars` of `most`: none for another key.
fn keyed(stars: u8, most: u8, key: &str) -> Option<u8> {
    match key {
        "left" | "down" => Some(stars.saturating_sub(1)),
        "right" | "up" => Some(stars.saturating_add(1).min(most)),
        "home" => Some(0),
        "end" => Some(most),
        _ => key
            .parse::<u8>()
            .ok()
            .filter(|digit| *digit <= most && key.len() == 1),
    }
}

/// The stars a click on star `index` (from 0) gives a rating of `stars`: that many, or none where it has them
/// already.
fn clicked(stars: u8, index: u8) -> u8 {
    let given = index.saturating_add(1);
    if stars == given { 0 } else { given }
}

/// What a rating keeps from frame to frame: the star the pointer is over, the stars it was last given, and the stars
/// it last asked for since — so keys and clicks faster than the app answers go on from what they asked.
#[derive(Default)]
struct Held {
    pointed: Cell<Option<u8>>,
    seen: Cell<u8>,
    asked: Cell<Option<u8>>,
}

impl Held {
    fn current(&self) -> u8 {
        self.asked.get().unwrap_or(self.seen.get())
    }
}

impl RenderOnce for Rating {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let most = self.most;
        let value = if self.value.is_finite() {
            self.value.clamp(0., f32::from(most))
        } else {
            0.
        };
        // What can be set stands on whole stars.
        let stars = value.round() as u8;
        let settable = self.on_rate.is_some();
        let focus = focus_of(&self.id, window, cx).tab_stop(settable);
        let focused = settable && focus.is_focused(window);
        let held: Rc<Held> = window
            .use_keyed_state((self.id.clone(), "held"), cx, |_, _| {
                Rc::new(Held::default())
            })
            .read(cx)
            .clone();
        if held.seen.get() != stars {
            held.seen.set(stars);
            held.asked.set(None);
        }
        // Under the pointer the stars show what a click there would give — faint while that is not what stands.
        let preview = held
            .pointed
            .get()
            .filter(|_| settable)
            .map(|over| clicked(held.current(), over))
            .filter(|given| *given != stars);
        let side = self.side;
        let star = move |index: u8| {
            let (full, ink) = match preview {
                Some(given) => (
                    f32::from(u8::from(index < given)),
                    palette.ink.opacity(PREVIEW),
                ),
                None => (filled(value, index), palette.ink),
            };
            div()
                .id(index as usize)
                .relative()
                .size(grown(side))
                .child(
                    Icon::new(IconName::Star)
                        .size(grown(side))
                        .text_color(palette.quiet),
                )
                // The filled star over the empty one, cut at the share it fills: a clip is a rectangle, which is
                // what a part of a star needs.
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .h_full()
                        .w(relative(full))
                        .overflow_hidden()
                        .child(
                            Icon::new(IconName::StarFill)
                                .size(grown(side))
                                .text_color(ink),
                        ),
                )
        };
        let spoken = self.spoken.unwrap_or_else(|| {
            let formats = crate::formats::current();
            let shown = if settable { f32::from(stars) } else { value };
            format!("{} / {most}", formats.figure(shown)).into()
        });
        // Asks the app for `to` stars, unless that is what stands.
        let ask = self.on_rate.map(|rate| {
            let held = held.clone();
            Rc::new(move |to: u8, window: &mut Window, cx: &mut App| {
                if to != held.current() {
                    held.asked.set(Some(to));
                    rate(to, window, cx);
                }
            }) as Rated
        });
        div()
            .id(self.id.clone())
            .flex()
            .flex_none()
            .gap(grown(STAR_GAP))
            .aria_label(self.name)
            .aria_value(spoken)
            .map(|row| {
                // One that only shows is a measure: a screen reader tells its value, as a gauge's.
                row.role(if settable { Role::Slider } else { Role::Meter })
                    .aria_numeric_value(f64::from(if settable { f32::from(stars) } else { value }))
                    .aria_min_numeric_value(0.)
                    .aria_max_numeric_value(f64::from(most))
            })
            .when_some(ask, |row, ask| {
                let (keys, more, less) = (ask.clone(), ask.clone(), ask.clone());
                let (key_held, more_held, less_held, left) =
                    (held.clone(), held.clone(), held.clone(), held.clone());
                row.track_focus(&focus)
                    .on_key_down(move |event, window, cx| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        if let Some(to) =
                            keyed(key_held.current(), most, event.keystroke.key.as_str())
                        {
                            cx.stop_propagation();
                            keys(to, window, cx);
                        }
                    })
                    .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                        more(more_held.current().saturating_add(1).min(most), window, cx);
                    })
                    .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                        less(less_held.current().saturating_sub(1), window, cx);
                    })
                    .on_hover(move |over, window, _| {
                        if !over && left.pointed.take().is_some() {
                            window.refresh();
                        }
                    })
                    .children((0..most).map(|index| {
                        let (ask, over, clicks) = (ask.clone(), held.clone(), held.clone());
                        let press_focus = focus.clone();
                        star(index)
                            .cursor_pointer()
                            .on_hover(move |hovered, window, _| {
                                if *hovered && over.pointed.get() != Some(index) {
                                    over.pointed.set(Some(index));
                                    window.refresh();
                                }
                            })
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                // The press is the rating's: it moves no window, and the rating takes the focus.
                                hold_still(cx);
                                cx.stop_propagation();
                                window.focus(&press_focus, cx);
                            })
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                // What was given shows whole: no preview until the pointer goes to another star.
                                clicks.pointed.set(None);
                                ask(clicked(clicks.current(), index), window, cx);
                            })
                    }))
            })
            .when(!settable, |row| row.children((0..most).map(star)))
            .keyed_ring(focused, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::{clicked, filled, keyed};

    #[test]
    fn a_rating_fills_its_stars_and_the_last_in_part() {
        assert_eq!(filled(3., 2), 1.);
        assert_eq!(filled(3., 3), 0.);
        assert!((filled(4.3, 4) - 0.3).abs() < 1e-5);
        assert_eq!(filled(0., 0), 0.);
    }

    #[test]
    fn keys_give_and_take_stars_and_a_digit_sets_them() {
        assert_eq!(keyed(3, 5, "right"), Some(4));
        assert_eq!(keyed(5, 5, "up"), Some(5));
        assert_eq!(keyed(0, 5, "left"), Some(0));
        assert_eq!(keyed(3, 5, "home"), Some(0));
        assert_eq!(keyed(3, 5, "end"), Some(5));
        assert_eq!(keyed(3, 5, "4"), Some(4));
        assert_eq!(keyed(3, 5, "0"), Some(0));
        assert_eq!(keyed(3, 5, "7"), None, "more than it has");
        assert_eq!(keyed(3, 5, "a"), None);
    }

    #[test]
    fn a_click_on_the_rating_it_has_takes_it_back() {
        assert_eq!(clicked(0, 2), 3);
        assert_eq!(clicked(3, 2), 0);
        assert_eq!(clicked(3, 4), 5);
    }
}
