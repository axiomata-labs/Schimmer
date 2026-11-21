//! Two areas inside a slab with a seam between them that moves: a list beside its details, an editor above its
//! output. The seam is a faint line that shows a grip where the pointer or the keyboard is on it. A drag moves it;
//! it is a stop for the Tab key, where ← → (↑ ↓ for areas above each other) move it a step, with ⇧ a long step, Home
//! and End to the least and the most either area allows, Enter back to where it began. A double click does the same
//! as Enter. A screen reader hears it as a splitter with its name and how far it stands, and may move it itself.
//!
//! Where the seam stands is kept per split from frame to frame; an app that keeps it beyond the window's life
//! listens with [`Split::on_change`] and gives it back with [`Split::at`]. Its id must be unique among the splits
//! of a window, as a drag finds its split by it.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{focus_of, line};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The seam's width, the band that takes the pointer, px; the line in it is one pixel.
const SEAM: f32 = 9.;
/// The grip shown on it: its length and thickness, px.
const GRIP_LENGTH: f32 = 28.;
const GRIP_THICKNESS: f32 = 4.;
/// How far a key moves the seam, and with ⇧, px.
const STEP: f32 = 16.;
const LONG_STEP: f32 = 64.;
/// The least an area keeps unless the app says otherwise, px.
const AREA_MIN: f32 = 120.;
/// Where the seam begins unless the app says otherwise: the first area's share of the room.
const HALF: f32 = 0.5;
/// A share, as a screen reader hears it: percent.
const WHOLE: f64 = 100.;
/// The line in the seam, px.
const RULE: f32 = 1.;
/// How much the room must change, px, before it is measured anew: less is a rounding of the layout.
const REMEASURE: f32 = 0.5;
/// The least room a share is a share of, px: a guard against dividing by nothing before the first layout.
const LEAST_ROOM: f32 = 1.;

/// Which way the areas lie.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SplitWay {
    /// Side by side; the seam stands upright.
    #[default]
    Across,
    /// One above the other; the seam lies.
    Down,
}

type Changed = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// Where a split's seam stands, the room it was last laid out in, and the place the app last gave it.
struct Seam {
    share: f32,
    room: f32,
    given: Option<f32>,
}

/// What a drag of a seam carries: which split it belongs to.
#[derive(Clone)]
struct Dragged(ElementId);

impl Render for Dragged {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// Two areas with a seam between them.
#[derive(IntoElement)]
pub struct Split {
    id: ElementId,
    name: SharedString,
    way: SplitWay,
    first: AnyElement,
    second: AnyElement,
    start: f32,
    at: Option<f32>,
    min: (f32, f32),
    changed: Option<Changed>,
}

impl Split {
    /// `first` and `second` side by side, their seam named `name` for a screen reader ("Breite der Liste").
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        first: impl IntoElement,
        second: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            way: SplitWay::default(),
            first: first.into_any_element(),
            second: second.into_any_element(),
            start: HALF,
            at: None,
            min: (AREA_MIN, AREA_MIN),
            changed: None,
        }
    }

    /// Which way the areas lie.
    pub fn way(mut self, way: SplitWay) -> Self {
        self.way = way;
        self
    }

    /// Where the seam begins, and where Enter and a double click take it back: the first area's share of the room,
    /// 0–1.
    pub fn share(mut self, share: f32) -> Self {
        self.start = share.clamp(0., 1.);
        self
    }

    /// Where the seam stands now, as the app kept it ([`Split::on_change`]): taken whenever it differs from what the
    /// app gave last, so a place restored after the first frame still arrives. Enter still goes back to
    /// [`Split::share`].
    pub fn at(mut self, share: f32) -> Self {
        self.at = Some(share.clamp(0., 1.));
        self
    }

    /// The least each area keeps, px.
    pub fn min(mut self, first: f32, second: f32) -> Self {
        self.min = (first.max(0.), second.max(0.));
        self
    }

    /// Called with the first area's new share whenever the seam moves.
    pub fn on_change(mut self, changed: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.changed = Some(Rc::new(changed));
        self
    }
}

/// The share `wanted` held inside what both areas' least sizes allow in `room` px; as wanted while the room is not
/// yet known or too small for both.
fn held(wanted: f32, room: f32, min: (f32, f32)) -> f32 {
    let usable = usable(room);
    if usable <= min.0 + min.1 {
        return wanted.clamp(0., 1.);
    }
    wanted.clamp(min.0 / usable, 1. - min.1 / usable)
}

/// The room the two areas share, px: all but the seam.
fn usable(room: f32) -> f32 {
    room - SEAM
}

/// The share a key asks for from `share` in `room` px, or `None` for a key that does not move the seam.
fn keyed(
    key: &str,
    long: bool,
    way: SplitWay,
    share: f32,
    start: f32,
    room: f32,
    min: (f32, f32),
) -> Option<f32> {
    let share = held(share, room, min);
    let step = if long { LONG_STEP } else { STEP } / usable(room).max(LEAST_ROOM);
    let (less, more) = match way {
        SplitWay::Across => ("left", "right"),
        SplitWay::Down => ("up", "down"),
    };
    let wanted = match key {
        key if key == less => share - step,
        key if key == more => share + step,
        "home" => 0.,
        "end" => 1.,
        "enter" => start,
        _ => return None,
    };
    Some(held(wanted, room, min))
}

/// Sets the seam of `state` to `share` and tells the app.
fn moved(
    state: &Entity<Seam>,
    share: f32,
    changed: Option<&Changed>,
    window: &mut Window,
    cx: &mut App,
) {
    let before = state.read(cx).share;
    if (before - share).abs() < f32::EPSILON {
        return;
    }
    state.update(cx, |seam, cx| {
        seam.share = share;
        cx.notify();
    });
    if let Some(changed) = changed {
        changed(share, window, cx);
    }
}

impl RenderOnce for Split {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let start = self.start;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Seam {
            share: start,
            room: 0.,
            given: None,
        });
        if let Some(at) = self.at.filter(|at| state.read(cx).given != Some(*at)) {
            state.update(cx, |seam, _| {
                seam.share = at;
                seam.given = Some(at);
            });
        }
        let Seam { share, room, .. } = *state.read(cx);
        let (min, way) = (self.min, self.way);
        let share = held(share, room, min);
        let seam_id = ElementId::from((self.id.clone(), "seam"));
        let focus = focus_of(&seam_id, window, cx).tab_stop(true);
        let focused = focus.is_focused(window);
        let across = way == SplitWay::Across;
        let changed = self.changed.clone();

        let grip = div()
            .absolute()
            .rounded_full()
            .bg(palette.quiet)
            .map(|grip| {
                if across {
                    grip.w(px(GRIP_THICKNESS)).h(px(GRIP_LENGTH))
                } else {
                    grip.h(px(GRIP_THICKNESS)).w(px(GRIP_LENGTH))
                }
            })
            .invisible()
            .group_hover("seam", |grip| grip.visible())
            .when(focused, |grip| grip.visible());
        let (keys, more, less) = (state.clone(), state.clone(), state.clone());
        let (on_keys, on_more, on_less) = (changed.clone(), changed.clone(), changed.clone());
        let (twice, on_twice) = (state.clone(), changed.clone());
        let seam = div()
            .id(seam_id)
            .group("seam")
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .map(|seam| {
                if across {
                    seam.w(px(SEAM)).h_full().cursor_col_resize()
                } else {
                    seam.h(px(SEAM)).w_full().cursor_row_resize()
                }
            })
            .role(Role::Splitter)
            .aria_orientation(if across {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            })
            .aria_label(self.name)
            .aria_numeric_value(f64::from(share) * WHOLE)
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(WHOLE)
            .track_focus(&focus)
            .keyed_ring(focused, window, cx)
            .child(div().bg(line(&palette)).map(|rule| {
                if across {
                    rule.w(px(RULE)).h_full()
                } else {
                    rule.h(px(RULE)).w_full()
                }
            }))
            .child(grip)
            // A press on the seam is the seam's: it moves no window and starts no drag of what lies under it. Stopping
            // it also stops GPUI's own focusing, so the seam takes the focus itself.
            .on_mouse_down(MouseButton::Left, {
                let focus = focus.clone();
                move |_, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                }
            })
            .on_click(move |event, window, cx| {
                cx.stop_propagation();
                if event.click_count() == 2 {
                    let room = twice.read(cx).room;
                    moved(
                        &twice,
                        held(start, room, min),
                        on_twice.as_ref(),
                        window,
                        cx,
                    );
                }
            })
            .on_drag(Dragged(self.id.clone()), |dragged, _, _, cx| {
                cx.new(|_| dragged.clone())
            })
            .on_key_down(move |event, window, cx| {
                let modifiers = event.keystroke.modifiers;
                if modifiers.control || modifiers.alt || modifiers.platform {
                    return;
                }
                let Seam { share, room, .. } = *keys.read(cx);
                let key = event.keystroke.key.as_str();
                if let Some(wanted) = keyed(key, modifiers.shift, way, share, start, room, min) {
                    cx.stop_propagation();
                    moved(&keys, wanted, on_keys.as_ref(), window, cx);
                }
            })
            .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                let Seam { share, room, .. } = *more.read(cx);
                let wanted = keyed(
                    if across { "right" } else { "down" },
                    false,
                    way,
                    share,
                    start,
                    room,
                    min,
                );
                if let Some(wanted) = wanted {
                    moved(&more, wanted, on_more.as_ref(), window, cx);
                }
            })
            .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                let Seam { share, room, .. } = *less.read(cx);
                let wanted = keyed(
                    if across { "left" } else { "up" },
                    false,
                    way,
                    share,
                    start,
                    room,
                    min,
                );
                if let Some(wanted) = wanted {
                    moved(&less, wanted, on_less.as_ref(), window, cx);
                }
            });

        let (measured, dragging) = (state.clone(), state.clone());
        let id = self.id.clone();
        div()
            .id(self.id)
            .relative()
            .size_full()
            .flex()
            .when(!across, |split| split.flex_col())
            .child(
                div()
                    .flex_none()
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .map(|area| {
                        // A share of the room beside the seam, as the drag and the keys measure it; before the room
                        // is known, of the whole.
                        let size: DefiniteLength = if usable(room) > 0. {
                            px(share * usable(room)).into()
                        } else {
                            relative(share)
                        };
                        if across {
                            area.w(size).h_full()
                        } else {
                            area.h(size).w_full()
                        }
                    })
                    .child(self.first),
            )
            .child(seam)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .child(self.second),
            )
            // The room it is laid out in, kept for the keys and the clamps of the next frame.
            .child(
                canvas(
                    move |bounds, _, cx| {
                        let room = f32::from(if across {
                            bounds.size.width
                        } else {
                            bounds.size.height
                        });
                        // Measured anew only when it changed, so the next frame it asks for is the last one.
                        if (measured.read(cx).room - room).abs() >= REMEASURE {
                            measured.update(cx, |seam, cx| {
                                seam.room = room;
                                cx.notify();
                            });
                        }
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .on_drag_move::<Dragged>(move |event, window, cx| {
                if event.drag(cx).0 != id {
                    return;
                }
                let bounds = event.bounds;
                let (offset, room) = if across {
                    (event.event.position.x - bounds.origin.x, bounds.size.width)
                } else {
                    (event.event.position.y - bounds.origin.y, bounds.size.height)
                };
                let wanted =
                    (f32::from(offset) - SEAM / 2.) / usable(f32::from(room)).max(LEAST_ROOM);
                let share = held(wanted, f32::from(room), min);
                moved(&dragging, share, changed.as_ref(), window, cx);
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{SEAM, SplitWay, held, keyed};

    const ROOM: f32 = 1000. + SEAM;
    const MIN: (f32, f32) = (100., 200.);

    #[test]
    fn the_seam_keeps_both_areas_at_their_least() {
        assert!((held(0., ROOM, MIN) - 0.1).abs() < 1e-6);
        assert!((held(1., ROOM, MIN) - 0.8).abs() < 1e-6);
        assert!((held(0.5, ROOM, MIN) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn the_second_area_keeps_its_least_in_pixels() {
        let first = held(1., ROOM, MIN) * (ROOM - SEAM);
        assert!((ROOM - SEAM - first - MIN.1).abs() < 1e-3);
    }

    #[test]
    fn in_too_little_room_or_before_it_is_measured_the_share_stays_as_wanted() {
        assert!((held(0.3, 0., MIN) - 0.3).abs() < 1e-6);
        assert!((held(0.3, 250., MIN) - 0.3).abs() < 1e-6);
    }

    #[test]
    fn the_keys_of_its_way_move_it_a_step_and_others_do_not() {
        let step = keyed("right", false, SplitWay::Across, 0.5, 0.5, ROOM, MIN).expect("a step");
        assert!((step - 0.516).abs() < 1e-6);
        let long = keyed("up", true, SplitWay::Down, 0.5, 0.5, ROOM, MIN).expect("a long step");
        assert!((long - 0.436).abs() < 1e-6);
        assert_eq!(
            keyed("up", false, SplitWay::Across, 0.5, 0.5, ROOM, MIN),
            None
        );
        assert_eq!(
            keyed("x", false, SplitWay::Across, 0.5, 0.5, ROOM, MIN),
            None
        );
    }

    #[test]
    fn home_end_and_enter_go_to_the_ends_and_back_to_the_start() {
        let way = SplitWay::Across;
        assert_eq!(
            keyed("home", false, way, 0.5, 0.3, ROOM, MIN),
            Some(held(0., ROOM, MIN))
        );
        assert_eq!(
            keyed("end", false, way, 0.5, 0.3, ROOM, MIN),
            Some(held(1., ROOM, MIN))
        );
        assert_eq!(keyed("enter", false, way, 0.5, 0.3, ROOM, MIN), Some(0.3));
    }
}
