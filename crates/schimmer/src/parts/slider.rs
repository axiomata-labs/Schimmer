//! The slider: a well with a round thumb on it, the share up to the thumb filled with the ink — what is set is
//! chosen, and what is chosen wears the ink (Q14). One thumb sets a measure; two set a span (a range slider), each
//! thumb its end. A measure that runs both ways from a rest (louder and softer) fills from the middle.
//!
//! Dragging is gpui-base's; the keys are Schimmer's: each thumb is a stop for the Tab key, ← ↓ and → ↑ step it,
//! Page ↑ ↓ step it ten times, Home and End take it to the ends. A screen reader hears each thumb as a slider with
//! its name and value, and may step it itself. A state belongs to one slider: two drawn over one state would share
//! its measure of the well and each answer every drag.

use gpui_kit::base::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::base::{SliderIndicator, SliderThumb, SliderTrack};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{CONTROL_HEIGHT, DISABLED, HALFWAY, Inert as _, focus_of, grown, track};
use crate::ring::KeyedRing as _;
use crate::shell::{Palette, hold_still, ink_on, light_ground};

/// The well's height and the thumb's side, px.
pub(super) const WELL: f32 = 6.;
pub(super) const THUMB: f32 = 20.;
/// The mark at the rest of a measure that runs both ways: its width, and how far it reaches past the well, px.
const REST_MARK: f32 = 2.;
const REST_REACH: f32 = 4.;
/// How many steps Page ↑ and Page ↓ take at once.
const PAGE: f32 = 10.;

/// A slider over the measure, or the span, `state` holds. Its owner listens to the state's [`SliderEvent`]s.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    state: Entity<SliderState>,
    name: SharedString,
    ends: Option<(SharedString, SharedString)>,
    from_middle: bool,
    disabled: bool,
}

impl Slider {
    /// A slider over `state`, named `name` for a screen reader — it shows no text itself; its label stands beside it.
    /// A state whose value is a span ([`SliderValue::Range`]) gets two thumbs.
    pub fn new(
        id: impl Into<ElementId>,
        state: &Entity<SliderState>,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            name: name.into(),
            ends: None,
            from_middle: false,
            disabled: false,
        }
    }

    /// What a screen reader calls the two thumbs of a span after the slider's name ("Von", "Bis").
    pub fn ends(mut self, start: impl Into<SharedString>, end: impl Into<SharedString>) -> Self {
        self.ends = Some((start.into(), end.into()));
        self
    }

    /// Its measure runs both ways from a rest in the middle: the ink fills from the middle to the thumb.
    pub fn from_middle(mut self) -> Self {
        self.from_middle = true;
        self
    }

    /// Whether it cannot be moved: it shows where it stands, fainter, and takes neither focus nor keys.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Where the ink in the well begins and how wide it is, as shares of the well, for a thumb (or a span's thumbs) at
/// `at`: from the start to the thumb, between a span's thumbs, or — resting in the middle — from there to the thumb.
fn filled(at: (f32, f32), span: bool, from_middle: bool) -> (f32, f32) {
    let (start, end) = at;
    if span {
        (start, (end - start).max(0.))
    } else if from_middle {
        (end.min(HALFWAY), (end - HALFWAY).abs())
    } else {
        (0., end)
    }
}

/// The colour of a thumb — what the hand takes: light on either ground, as a switch's thumb is when on.
pub(super) fn thumb_colour(palette: &Palette) -> Hsla {
    if light_ground(palette.card) {
        palette.card
    } else {
        palette.ink
    }
}

/// The value a key asks for from `value`, in steps of `step` between `least` and `most`: none for another key.
pub(super) fn keyed(value: f32, key: &str, step: f32, least: f32, most: f32) -> Option<f32> {
    let next = match key {
        "left" | "down" => value - step,
        "right" | "up" => value + step,
        "pagedown" => value - step * PAGE,
        "pageup" => value + step * PAGE,
        "home" => least,
        "end" => most,
        _ => return None,
    };
    Some(next.clamp(least, most))
}

/// `value` on the grid of `step` counted from `least`, as a drag sets it (gpui-base since gpui-kit 0.12), between
/// `least` and `most`: steps added up never drift.
fn snapped(value: f32, step: f32, least: f32, most: f32) -> f32 {
    let on_grid = if step > 0. {
        least + ((value - least) / step).round() * step
    } else {
        value
    };
    on_grid.clamp(least, most)
}

/// The value after the thumb `start` (or the end thumb) moved to `to`: a span's thumbs never pass each other.
fn moved(value: SliderValue, start: bool, to: f32) -> SliderValue {
    match value {
        SliderValue::Single(_) => SliderValue::Single(to),
        SliderValue::Range(_, till) if start => SliderValue::Range(to.min(till), till),
        SliderValue::Range(from, _) => SliderValue::Range(from, to.max(from)),
    }
}

/// Moves the thumb `start` (or the end thumb) of `state` where `ask` says from where it stands now — read when asked,
/// not when drawn, so keys pressed faster than frames all count —, and tells the owner if it moved. Whether `ask`
/// asked for anything at all.
fn nudge(
    state: &Entity<SliderState>,
    start: bool,
    ask: impl FnOnce(f32, f32, f32, f32) -> Option<f32>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    state.update(cx, |state, cx| {
        let value = state.value();
        let (step, least, most) = (state.step_value(), state.min_value(), state.max_value());
        let current = if start { value.start() } else { value.end() };
        let Some(to) = ask(current, step, least, most) else {
            return false;
        };
        let next = moved(value, start, snapped(to, step, least, most));
        if next != value {
            state.set_value(next, window, cx);
            cx.emit(SliderEvent::Change(next));
            cx.emit(SliderEvent::Release(next));
        }
        true
    })
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (value, shares, least, most) = {
            let state = self.state.read(cx);
            let shares = state.percentage();
            (
                state.value(),
                (shares.start, shares.end),
                state.min_value(),
                state.max_value(),
            )
        };
        let span = value.is_range();
        let usable = !self.disabled;
        let (begin, width) = filled(shares, span, self.from_middle);
        let thumb = thumb_colour(&palette);
        // The end's thumb lies over the start's; where both stand at the far end, the start's goes over, or neither
        // could be taken back.
        let order = if span && shares.0 >= shares.1 && shares.1 > HALFWAY {
            [false, true]
        } else {
            [true, false]
        };
        let thumbs: Vec<AnyElement> = order
            .into_iter()
            .filter(|start| span || !start)
            .map(|start| {
                let key = ElementId::from((self.id.clone(), if start { "start" } else { "end" }));
                let focus = focus_of(&key, window, cx).tab_stop(usable);
                let focused = usable && focus.is_focused(window);
                let (at, current) = if start {
                    (shares.0, value.start())
                } else {
                    (shares.1, value.end())
                };
                let name = match (&self.ends, span) {
                    (Some((from, till)), true) => SharedString::from(format!(
                        "{}, {}",
                        self.name,
                        if start { from } else { till }
                    )),
                    _ => self.name.clone(),
                };
                let (keys, more, less) =
                    (self.state.clone(), self.state.clone(), self.state.clone());
                SliderThumb::new(&self.state)
                    .start(start)
                    .disabled(self.disabled)
                    .role(Role::Slider)
                    .aria_label(name)
                    .aria_numeric_value(f64::from(current))
                    .aria_min_numeric_value(f64::from(least))
                    .aria_max_numeric_value(f64::from(most))
                    .when(usable, |thumb| {
                        thumb
                            .track_focus(&focus)
                            .on_key_down(move |event, window, cx| {
                                if event.keystroke.modifiers.modified() {
                                    return;
                                }
                                let key = event.keystroke.key.as_str();
                                let asked = nudge(
                                    &keys,
                                    start,
                                    |value, step, least, most| keyed(value, key, step, least, most),
                                    window,
                                    cx,
                                );
                                if asked {
                                    cx.stop_propagation();
                                }
                            })
                            .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                                nudge(
                                    &more,
                                    start,
                                    |value, step, _, _| Some(value + step),
                                    window,
                                    cx,
                                );
                            })
                            .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                                nudge(
                                    &less,
                                    start,
                                    |value, step, _, _| Some(value - step),
                                    window,
                                    cx,
                                );
                            })
                    })
                    .absolute()
                    .top(grown(-(THUMB - WELL) / 2.))
                    .left(relative(at))
                    .ml(grown(-THUMB / 2.))
                    .size(grown(THUMB))
                    .rounded_full()
                    .bg(thumb)
                    .border_1()
                    .border_color(ink_on(thumb).opacity(palette.edge))
                    .shadow(palette.float_shadow())
                    .when(usable, |thumb| thumb.cursor_grab())
                    .keyed_ring(focused, window, cx)
                    .into_any_element()
            })
            .collect();
        // The root is no slider of its own to a screen reader: each thumb is one. It only ends a drag let go of
        // anywhere, as gpui-base's root would.
        let (up, up_out) = (self.state.clone(), self.state.clone());
        div()
            .id(self.id.clone())
            .flex()
            .items_center()
            .w_full()
            .when(!usable, |slider| slider.opacity(DISABLED))
            .when(usable, |slider| {
                slider
                    // A span's track is dragged without a drag of GPUI's: in a float, that must not move the window.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| hold_still(cx))
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                        up.update(cx, |state, cx| state.handle_release(cx));
                    })
                    .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                        up_out.update(cx, |state, cx| state.handle_release(cx));
                    })
            })
            .child(
                SliderTrack::new(&self.state)
                    .disabled(self.disabled)
                    .flex()
                    .items_center()
                    .w_full()
                    .h(grown(CONTROL_HEIGHT))
                    // Room for half a thumb at both ends, so it never leaves the control.
                    .px(grown(THUMB / 2.))
                    .when(usable, |track| track.cursor_pointer())
                    .when(!usable, |track| track.inert().cursor_not_allowed())
                    .child(
                        SliderIndicator::new(&self.state)
                            .relative()
                            .w_full()
                            .h(grown(WELL))
                            .rounded_full()
                            .bg(track(&palette))
                            // A measure that rests in the middle shows where that is, also while nothing fills.
                            .when(self.from_middle && !span, |well| {
                                well.child(
                                    div()
                                        .absolute()
                                        .left(relative(HALFWAY))
                                        .ml(grown(-REST_MARK / 2.))
                                        .top(grown(-REST_REACH))
                                        .bottom(grown(-REST_REACH))
                                        .w(grown(REST_MARK))
                                        .rounded_full()
                                        .bg(palette.quiet),
                                )
                            })
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(relative(begin))
                                    .w(relative(width))
                                    .rounded_full()
                                    .bg(palette.chosen),
                            )
                            .children(thumbs),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::base::slider::SliderValue;

    use super::{filled, keyed, moved, snapped};

    #[test]
    fn the_ink_fills_from_the_start_between_a_span_or_from_the_middle() {
        assert_eq!(filled((0., 0.3), false, false), (0., 0.3));
        assert_eq!(filled((0., 0.5), false, true), (0.5, 0.));
        assert_eq!(filled((0., 0.75), false, true), (0.5, 0.25));
        assert_eq!(filled((0., 0.25), false, true), (0.25, 0.25));
        assert_eq!(filled((0.2, 0.6), true, false), (0.2, 0.6 - 0.2));
    }

    #[test]
    fn the_keys_step_page_and_jump_to_the_ends_and_never_beyond() {
        assert_eq!(keyed(5., "right", 1., 0., 10.), Some(6.));
        assert_eq!(keyed(5., "down", 1., 0., 10.), Some(4.));
        assert_eq!(keyed(5., "pageup", 1., 0., 10.), Some(10.));
        assert_eq!(keyed(5., "pagedown", 1., 0., 10.), Some(0.));
        assert_eq!(keyed(5., "home", 1., 0., 10.), Some(0.));
        assert_eq!(keyed(5., "end", 1., 0., 10.), Some(10.));
        assert_eq!(keyed(10., "right", 1., 0., 10.), Some(10.));
        assert_eq!(keyed(5., "a", 1., 0., 10.), None);
    }

    #[test]
    fn a_spans_thumbs_never_pass_each_other() {
        assert_eq!(
            moved(SliderValue::Range(2., 6.), true, 8.),
            SliderValue::Range(6., 6.)
        );
        assert_eq!(
            moved(SliderValue::Range(2., 6.), false, 1.),
            SliderValue::Range(2., 2.)
        );
        assert_eq!(
            moved(SliderValue::Range(2., 6.), true, 3.),
            SliderValue::Range(3., 6.)
        );
        assert_eq!(
            moved(SliderValue::Single(2.), false, 3.),
            SliderValue::Single(3.)
        );
    }

    #[test]
    fn a_step_lands_on_the_grid_and_inside_the_bounds() {
        assert_eq!(snapped(0.1 + 0.2, 0.1, 0., 1.), 0.3);
        assert_eq!(snapped(7.4, 1., 0., 10.), 7.);
        // The grid counts from the least value, as a drag's does: 1, 3, 5, 7.
        assert_eq!(snapped(5., 2., 1., 7.), 5.);
        assert_eq!(snapped(5.8, 2., 1., 7.), 5.);
        assert_eq!(snapped(12., 1., 0., 10.), 10.);
        assert_eq!(snapped(0.25, 0., 0., 1.), 0.25, "no step, no grid");
    }
}
