//! Choosing a colour. The colour picker: a field of the hue from white to its full colour across and to black
//! downwards, a track of all hues under it, and — where a colour may shine through — a track of how much; a field
//! for the colour written as hex ("#E8692C"), and a row of colours given beforehand. The field and the tracks are
//! stops for the Tab key: the arrows move the ring on them a little, with ⇧ a long way; a drag moves it too. The
//! colour field: a well with the colour and its hex that opens the picker under it.
//!
//! The picker is controlled: the app keeps the colour ([`Hsla`]) and is told every change. The names a screen reader
//! hears for the field, the tracks and the hex are the app's ([`ColorNames`]).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{
    CONTROL_HEIGHT, DISABLED, Inert as _, Popover, bounds, bounds_hovered, focus_of, grown, line,
};
use crate::ring::KeyedRing as _;
use crate::shell::{Palette, hold_still, ink_on};

/// The picker's width, the field's height and corner, and the room between its rows, px.
const PICKER_WIDTH: f32 = 240.;
const FIELD_HEIGHT: f32 = 150.;
const FIELD_CORNER: f32 = 10.;
const PICKER_GAP: f32 = 12.;
/// A track's height, and the side of the ring that moves on the field and the tracks, px.
const TRACK_HEIGHT: f32 = 12.;
const RING_SIDE: f32 = 16.;
/// How thick the ring's edge is, px.
const RING_EDGE: f32 = 2.;
/// How far an arrow moves the ring, and with ⇧, as a share of the whole.
const NUDGE: f32 = 0.01;
const LONG_NUDGE: f32 = 0.1;
/// The side of a colour given beforehand, and the room between them, px.
const SWATCH: f32 = 22.;
const SWATCH_GAP: f32 = 6.;
/// The squares behind a colour that lets the ground shine through, px, and how strongly they show.
const CHECKER: f32 = 6.;
const CHECKER_INK: f32 = 0.18;
/// The hues of the hue track, in sixths: red, yellow, green, cyan, blue, magenta, and red again.
const SIXTHS: usize = 6;
/// The colour field's width unless asked otherwise, the dot of its colour, and the room beside them, px.
const COLOR_FIELD_WIDTH: f32 = 180.;
const DOT: f32 = 18.;
const FIELD_LEAD: f32 = 7.;
const FIELD_GAP: f32 = 8.;

type Changed = Rc<dyn Fn(Hsla, &mut Window, &mut App)>;
/// What the hex field hands on: the colour written, and whether its alpha was written too.
type Commit = Rc<dyn Fn(Hsla, bool, &mut Window, &mut App)>;
/// The digits of a hex that writes its alpha too ("RRGGBBAA").
const HEX_WITH_ALPHA: usize = 8;
/// A hue is told in degrees, an alpha in percent.
const DEGREES: f32 = 360.;
const PERCENT: f32 = 100.;

/// The names a colour picker's parts have for a screen reader, in the app's language.
#[derive(Clone, Debug)]
pub struct ColorNames {
    field: SharedString,
    hue: SharedString,
    alpha: SharedString,
    hex: SharedString,
    swatches: SharedString,
}

impl Default for ColorNames {
    /// The names in the app's language (`lang::set`).
    fn default() -> Self {
        let words = crate::lang::words();
        Self::new(
            words.shade,
            words.hue,
            words.alpha,
            words.hex,
            words.swatches,
        )
    }
}

impl ColorNames {
    /// The names of the `field` of light and depth ("Sättigung und Helligkeit"), the `hue` track ("Farbton"), the
    /// `alpha` track ("Deckkraft"), the `hex` field ("Hex") and the row of `swatches` ("Vorgaben").
    pub fn new(
        field: impl Into<SharedString>,
        hue: impl Into<SharedString>,
        alpha: impl Into<SharedString>,
        hex: impl Into<SharedString>,
        swatches: impl Into<SharedString>,
    ) -> Self {
        Self {
            field: field.into(),
            hue: hue.into(),
            alpha: alpha.into(),
            hex: hex.into(),
            swatches: swatches.into(),
        }
    }
}

/// A colour as hue, saturation and value, each 0–1, and its alpha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hsv {
    pub h: f32,
    pub s: f32,
    pub v: f32,
    pub a: f32,
}

impl Hsv {
    /// `colour` as hue, saturation and value.
    pub fn of(colour: Hsla) -> Self {
        let rgb = colour.to_rgb();
        let high = rgb.r.max(rgb.g).max(rgb.b);
        let low = rgb.r.min(rgb.g).min(rgb.b);
        let span = high - low;
        let h = if span <= f32::EPSILON {
            0.
        } else if high == rgb.r {
            ((rgb.g - rgb.b) / span).rem_euclid(6.) / 6.
        } else if high == rgb.g {
            ((rgb.b - rgb.r) / span + 2.) / 6.
        } else {
            ((rgb.r - rgb.g) / span + 4.) / 6.
        };
        let s = if high <= f32::EPSILON {
            0.
        } else {
            span / high
        };
        Self {
            h,
            s,
            v: high,
            a: rgb.a,
        }
    }

    /// The colour it is.
    pub fn colour(self) -> Hsla {
        let h = self.h.rem_euclid(1.) * 6.;
        let c = self.v * self.s;
        let x = c * (1. - (h.rem_euclid(2.) - 1.).abs());
        let (r, g, b) = match h as usize {
            0 => (c, x, 0.),
            1 => (x, c, 0.),
            2 => (0., c, x),
            3 => (0., x, c),
            4 => (x, 0., c),
            _ => (c, 0., x),
        };
        let m = self.v - c;
        Rgba {
            r: r + m,
            g: g + m,
            b: b + m,
            a: self.a,
        }
        .into()
    }
}

/// `colour` written as hex: "#RRGGBB", with "AA" after it where it lets the ground shine through.
pub(crate) fn hex_of(colour: Hsla) -> SharedString {
    let rgb = colour.to_rgb();
    let byte = |channel: f32| (channel.clamp(0., 1.) * 255.).round() as u8;
    let mut hex = format!("#{:02X}{:02X}{:02X}", byte(rgb.r), byte(rgb.g), byte(rgb.b));
    if byte(rgb.a) < u8::MAX {
        hex.push_str(&format!("{:02X}", byte(rgb.a)));
    }
    hex.into()
}

/// The colour `text` writes as hex — "#RGB", "#RRGGBB" or "#RRGGBBAA", the "#" may be left out —, or `None`.
pub(crate) fn parse_hex(text: &str) -> Option<Hsla> {
    let digits = text.trim().trim_start_matches('#');
    if !digits.chars().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let pairs: String = match digits.len() {
        3 => digits.chars().flat_map(|digit| [digit, digit]).collect(),
        6 | 8 => digits.to_string(),
        _ => return None,
    };
    let channel = |at: usize| {
        u8::from_str_radix(pairs.get(at..at + 2)?, 16)
            .ok()
            .map(|byte| f32::from(byte) / 255.)
    };
    Some(
        Rgba {
            r: channel(0)?,
            g: channel(2)?,
            b: channel(4)?,
            a: if pairs.len() == 8 { channel(6)? } else { 1. },
        }
        .into(),
    )
}

/// Where a ring moved by `key` goes from `at` on a track 0–1: `None` for a key that is not the track's.
fn nudged(at: f32, key: &str, long: bool, back: &str, on: &str) -> Option<f32> {
    let step = if long { LONG_NUDGE } else { NUDGE };
    let to = match key {
        _ if key == back => at - step,
        _ if key == on => at + step,
        "home" => 0.,
        "end" => 1.,
        _ => return None,
    };
    Some(to.clamp(0., 1.))
}

/// What a picker keeps from frame to frame.
struct PickerState {
    /// The hue, kept where the colour has none — grey, black, white —, so the field does not jump to red.
    hue: f32,
    /// The colour last drawn: when the app gives another, the hue follows it.
    seen: Option<Hsla>,
    /// Which part a drag that began on it moves: none, the field, the hue, the alpha.
    dragging: Option<Part>,
    field: Rc<Cell<Bounds<Pixels>>>,
    hue_track: Rc<Cell<Bounds<Pixels>>>,
    alpha_track: Rc<Cell<Bounds<Pixels>>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Field,
    Hue,
    Alpha,
}

/// The hex field of a picker, and what it tells when Enter is pressed in it or it is left.
struct HexField {
    input: Entity<InputState>,
    changed: Rc<RefCell<Option<Commit>>>,
    _subscription: Subscription,
}

/// A colour picker.
#[derive(IntoElement)]
pub struct ColorPicker {
    id: ElementId,
    names: ColorNames,
    value: Hsla,
    alpha: bool,
    swatches: Vec<Hsla>,
    changed: Option<Changed>,
}

impl ColorPicker {
    /// A picker of `value`, its parts named `names` for a screen reader.
    pub fn new(id: impl Into<ElementId>, names: &ColorNames, value: Hsla) -> Self {
        Self {
            id: id.into(),
            names: names.clone(),
            value,
            alpha: false,
            swatches: Vec::new(),
            changed: None,
        }
    }

    /// Whether the colour may let the ground shine through: then a track for how much.
    pub fn alpha(mut self, alpha: bool) -> Self {
        self.alpha = alpha;
        self
    }

    /// Colours given beforehand, in a row under it.
    pub fn swatches(mut self, swatches: impl IntoIterator<Item = Hsla>) -> Self {
        self.swatches = swatches.into_iter().collect();
        self
    }

    /// Called with the colour as it changes: a drag, a key, a swatch, the hex.
    pub fn on_change(mut self, changed: impl Fn(Hsla, &mut Window, &mut App) + 'static) -> Self {
        self.changed = Some(Rc::new(changed));
        self
    }
}

/// A ring that marks where a colour stands, at `x`, `y` as shares of what holds it.
fn ring(x: f32, y: f32, colour: Hsla) -> Div {
    div()
        .absolute()
        .left(relative(x))
        .top(relative(y))
        .ml(grown(-RING_SIDE / 2.))
        .mt(grown(-RING_SIDE / 2.))
        .size(grown(RING_SIDE))
        .rounded_full()
        .border(grown(RING_EDGE))
        .border_color(ink_on(colour))
        .bg(colour)
        .shadow_sm()
}

/// A share 0–1 of the way across (or down) `bounds` that `position` stands.
fn share_of(position: Point<Pixels>, bounds: Bounds<Pixels>, down: bool) -> f32 {
    let (at, start, length) = if down {
        (position.y, bounds.top(), bounds.size.height)
    } else {
        (position.x, bounds.left(), bounds.size.width)
    };
    if length <= Pixels::ZERO {
        return 0.;
    }
    ((at - start) / length).clamp(0., 1.)
}

impl RenderOnce for ColorPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let value = self.value;
        let state = window.use_keyed_state((self.id.clone(), "picker"), cx, |_, _| PickerState {
            hue: Hsv::of(value).h,
            seen: None,
            dragging: None,
            field: Rc::default(),
            hue_track: Rc::default(),
            alpha_track: Rc::default(),
        });
        // The app gave another colour: its hue, unless it has none.
        if state.read(cx).seen != Some(value) {
            state.update(cx, |state, _| {
                let hsv = Hsv::of(value);
                if hsv.s > 0. && hsv.v > 0. {
                    state.hue = hsv.h;
                }
                state.seen = Some(value);
            });
        }
        let hsv = Hsv {
            h: state.read(cx).hue,
            ..Hsv::of(value)
        };
        let changed = self
            .changed
            .clone()
            .unwrap_or_else(|| Rc::new(|_, _, _| {}));
        // Sets the colour from `hsv`, keeping the hue the picker shows.
        let set = {
            let (state, changed) = (state.clone(), changed.clone());
            Rc::new(move |hsv: Hsv, window: &mut Window, cx: &mut App| {
                let colour = hsv.colour();
                state.update(cx, |state, cx| {
                    state.hue = hsv.h;
                    state.seen = Some(colour);
                    // Drawn anew also where the colour stays — the hue of a grey —: the ring moves.
                    cx.notify();
                });
                changed(colour, window, cx);
            })
        };
        // What a position asks of the part a drag began on.
        let moved = {
            let (state, set) = (state.clone(), set.clone());
            move |part: Part, position: Point<Pixels>, window: &mut Window, cx: &mut App| {
                let (bounds, hsv) = {
                    let state = state.read(cx);
                    let bounds = match part {
                        Part::Field => state.field.get(),
                        Part::Hue => state.hue_track.get(),
                        Part::Alpha => state.alpha_track.get(),
                    };
                    (
                        bounds,
                        Hsv {
                            h: state.hue,
                            ..hsv
                        },
                    )
                };
                let next = match part {
                    Part::Field => Hsv {
                        s: share_of(position, bounds, false),
                        v: 1. - share_of(position, bounds, true),
                        ..hsv
                    },
                    Part::Hue => Hsv {
                        h: share_of(position, bounds, false).min(1. - f32::EPSILON),
                        ..hsv
                    },
                    Part::Alpha => Hsv {
                        a: share_of(position, bounds, false),
                        ..hsv
                    },
                };
                set(next, window, cx);
            }
        };
        let moved = Rc::new(moved);
        let pure = Hsv {
            s: 1.,
            v: 1.,
            a: 1.,
            ..hsv
        }
        .colour();
        let focus_field = focus_of(&ElementId::from((self.id.clone(), "field")), window, cx);
        let focus_hue = focus_of(&ElementId::from((self.id.clone(), "hue")), window, cx);
        let focus_alpha = focus_of(&ElementId::from((self.id.clone(), "alpha")), window, cx);
        // A part that a press begins a drag on, a stop for the Tab key whose arrows move it.
        let part = |part: Part,
                    id: &'static str,
                    name: SharedString,
                    focus: FocusHandle,
                    keys: KeyAnswer| {
            let (down, up_state) = (moved.clone(), state.clone());
            let focused = focus.is_focused(window);
            let pressed = focus.clone();
            div()
                .id((self.id.clone(), id))
                .role(if part == Part::Field {
                    Role::Group
                } else {
                    Role::Slider
                })
                .aria_label(name)
                .track_focus(&focus.tab_stop(true))
                .relative()
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    cx.stop_propagation();
                    // The drag is the picker's: the window stays where it is.
                    hold_still(cx);
                    window.focus(&pressed, cx);
                    up_state.update(cx, |state, _| state.dragging = Some(part));
                    down(part, event.position, window, cx);
                })
                .on_key_down(move |event, window, cx| {
                    let keystroke = &event.keystroke;
                    let modifiers = keystroke.modifiers;
                    if modifiers.control || modifiers.alt || modifiers.platform {
                        return;
                    }
                    if keys(keystroke.key.as_str(), modifiers.shift, window, cx) {
                        cx.stop_propagation();
                    }
                })
                .keyed_ring(focused, window, cx)
        };
        // A drag goes on wherever the pointer goes, out of the part and the window too, until the button comes up.
        let following = {
            let (state, moved) = (state.clone(), moved.clone());
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let (moving, ending, moved) = (state.clone(), state.clone(), moved.clone());
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        let Some(part) = moving.read(cx).dragging else {
                            return;
                        };
                        if event.pressed_button == Some(MouseButton::Left) {
                            moved(part, event.position, window, cx);
                        } else {
                            moving.update(cx, |state, _| state.dragging = None);
                        }
                    });
                    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture && ending.read(cx).dragging.is_some() {
                            ending.update(cx, |state, _| state.dragging = None);
                        }
                    });
                },
            )
            .absolute()
            .size_0()
        };
        let field_keys: KeyAnswer = {
            let (state, set) = (state.clone(), set.clone());
            Rc::new(
                move |key: &str, long: bool, window: &mut Window, cx: &mut App| {
                    let hsv = Hsv {
                        h: state.read(cx).hue,
                        ..hsv
                    };
                    let next = if let Some(s) = nudged(hsv.s, key, long, "left", "right") {
                        Hsv { s, ..hsv }
                    } else if let Some(v) = nudged(hsv.v, key, long, "down", "up") {
                        Hsv { v, ..hsv }
                    } else {
                        return false;
                    };
                    set(next, window, cx);
                    true
                },
            )
        };
        let track_keys = |which: Part| -> KeyAnswer {
            let (state, set) = (state.clone(), set.clone());
            Rc::new(
                move |key: &str, long: bool, window: &mut Window, cx: &mut App| {
                    let hsv = Hsv {
                        h: state.read(cx).hue,
                        ..hsv
                    };
                    let at = if which == Part::Hue { hsv.h } else { hsv.a };
                    let Some(to) = nudged(at, key, long, "left", "right") else {
                        return false;
                    };
                    set(
                        if which == Part::Hue {
                            Hsv {
                                h: to.min(1. - f32::EPSILON),
                                ..hsv
                            }
                        } else {
                            Hsv { a: to, ..hsv }
                        },
                        window,
                        cx,
                    );
                    true
                },
            )
        };
        let (field_at, hue_at, alpha_at) = {
            let state = state.read(cx);
            (
                Rc::clone(&state.field),
                Rc::clone(&state.hue_track),
                Rc::clone(&state.alpha_track),
            )
        };
        let measure = |at: Rc<Cell<Bounds<Pixels>>>| {
            canvas(move |bounds, _, _| at.set(bounds), |_, (), _, _| {})
                .absolute()
                .inset_0()
        };
        let field = part(
            Part::Field,
            "field",
            self.names.field.clone(),
            focus_field,
            field_keys,
        )
        .w_full()
        .h(grown(FIELD_HEIGHT))
        .rounded(grown(FIELD_CORNER))
        .bg(linear_gradient(
            90.,
            linear_color_stop(gpui_kit::white(), 0.),
            linear_color_stop(pure, 1.),
        ))
        .child(measure(field_at))
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(grown(FIELD_CORNER))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(gpui_kit::transparent_black(), 0.),
                    linear_color_stop(gpui_kit::black(), 1.),
                )),
        )
        .child(ring(hsv.s, 1. - hsv.v, Hsv { a: 1., ..hsv }.colour()));
        // All hues, in sixths: a gradient has two colours, so the track is six of them side by side.
        let sixths = (0..SIXTHS).map(|sixth| {
            let hue_at = |at: usize| {
                Hsv {
                    h: at as f32 / SIXTHS as f32,
                    s: 1.,
                    v: 1.,
                    a: 1.,
                }
                .colour()
            };
            div()
                .flex_1()
                .h_full()
                .when(sixth == 0, |part| part.rounded_l_full())
                .when(sixth == SIXTHS - 1, |part| part.rounded_r_full())
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(hue_at(sixth), 0.),
                    linear_color_stop(hue_at(sixth + 1), 1.),
                ))
        });
        let hue = part(
            Part::Hue,
            "hue",
            self.names.hue.clone(),
            focus_hue,
            track_keys(Part::Hue),
        )
        .aria_value(format!("{}°", (hsv.h * DEGREES).round()))
        .aria_numeric_value(f64::from(hsv.h * DEGREES))
        .aria_min_numeric_value(0.)
        .aria_max_numeric_value(f64::from(DEGREES))
        .w_full()
        .h(grown(TRACK_HEIGHT))
        .flex()
        .child(measure(hue_at))
        .children(sixths)
        .child(ring(hsv.h, 0.5, pure));
        let solid = Hsv { a: 1., ..hsv }.colour();
        let alpha = self.alpha.then(|| {
            part(
                Part::Alpha,
                "alpha",
                self.names.alpha.clone(),
                focus_alpha,
                track_keys(Part::Alpha),
            )
            .aria_value(crate::formats::current().percent(f64::from((hsv.a * PERCENT).round()), 0))
            .aria_numeric_value(f64::from(hsv.a * PERCENT))
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(f64::from(PERCENT))
            // Where the ring stands, as a screen reader tells it: saturation and value, in percent.
            .aria_value({
                let formats = crate::formats::current();
                let cent = |share: f32| formats.percent(f64::from((share * PERCENT).round()), 0);
                format!("S {}, V {}", cent(hsv.s), cent(hsv.v))
            })
            .w_full()
            .h(grown(TRACK_HEIGHT))
            .rounded_full()
            .bg(checkerboard(palette.ink.opacity(CHECKER_INK), CHECKER))
            .child(measure(alpha_at))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded_full()
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(solid.opacity(0.), 0.),
                        linear_color_stop(solid, 1.),
                    )),
            )
            .child(ring(hsv.a, 0.5, value))
        });
        // The hex field: written and taken on Enter or when left; it follows the colour while not being written in.
        let hex = window.use_keyed_state((self.id.clone(), "hex"), cx, |window, cx| {
            let input = cx.new(|cx| InputState::new(window, cx));
            let changed: Rc<RefCell<Option<Commit>>> = Rc::default();
            let told = Rc::clone(&changed);
            let subscription = cx.subscribe_in(
                &input,
                window,
                move |_, input, event: &InputEvent, window, cx| {
                    // Taken on Enter only: leaving the field — Tab, Escape, a press elsewhere — keeps the colour as
                    // it was, as a half-written hex is not a choice.
                    if !matches!(event, InputEvent::PressEnter { .. }) {
                        return;
                    }
                    let typed = input.read(cx).value();
                    let alpha_given = typed.trim().trim_start_matches('#').len() == HEX_WITH_ALPHA;
                    let commit = told.borrow().clone();
                    if let (Some(colour), Some(commit)) = (parse_hex(&typed), commit) {
                        commit(colour, alpha_given, window, cx);
                    }
                },
            );
            HexField {
                input,
                changed,
                _subscription: subscription,
            }
        });
        let input = hex.read(cx).input.clone();
        // The hex goes through the same way as a drag: the hue and the ring follow it. Where the colour may not let
        // the ground through, it is solid; a hex without alpha keeps the alpha the colour had.
        let (commit_set, alpha_on, current) = (set.clone(), self.alpha, hsv);
        let commit: Commit = Rc::new(move |colour, alpha_given, window, cx| {
            let typed = Hsv::of(colour);
            let a = match (alpha_on, alpha_given) {
                (false, _) => 1.,
                (true, true) => typed.a,
                (true, false) => current.a,
            };
            // A grey keeps the hue the picker shows.
            let h = if typed.s > 0. && typed.v > 0. {
                typed.h
            } else {
                current.h
            };
            commit_set(Hsv { h, a, ..typed }, window, cx);
        });
        *hex.read(cx).changed.borrow_mut() = Some(commit);
        let written = hex_of(value);
        if !input.focus_handle(cx).is_focused(window) && input.read(cx).value() != written {
            let input = input.clone();
            window.defer(cx, move |window, cx| {
                input.update(cx, |input, cx| input.set_value(written.clone(), window, cx));
            });
        }
        let swatches: Vec<AnyElement> = self
            .swatches
            .iter()
            .enumerate()
            .map(|(index, &swatch)| {
                let id = ElementId::from((
                    self.id.clone(),
                    SharedString::from(format!("swatch-{index}")),
                ));
                let focus = focus_of(&id, window, cx);
                let focused = focus.is_focused(window);
                let (click, key) = (changed.clone(), changed.clone());
                let here = hex_of(swatch) == hex_of(value);
                div()
                    .id(id)
                    .role(Role::RadioButton)
                    .aria_label(hex_of(swatch))
                    .aria_selected(here)
                    .track_focus(&focus.tab_stop(true))
                    .size(grown(SWATCH))
                    .rounded_full()
                    .bg(swatch)
                    .border_1()
                    .border_color(line(&palette))
                    .cursor_pointer()
                    .when(here, |dot| {
                        dot.border(grown(RING_EDGE)).border_color(palette.ink)
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        click(swatch, window, cx);
                    })
                    .on_key_down(move |event, window, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space")
                            && !event.keystroke.modifiers.modified()
                        {
                            cx.stop_propagation();
                            key(swatch, window, cx);
                        }
                    })
                    .keyed_ring(focused, window, cx)
                    .into_any_element()
            })
            .collect();
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(grown(PICKER_GAP))
            .w(grown(PICKER_WIDTH))
            .relative()
            .child(following)
            .child(field)
            .child(hue)
            .children(alpha)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(grown(FIELD_GAP))
                    .child(
                        div()
                            .flex_none()
                            .size(grown(DOT))
                            .rounded_full()
                            .bg(checkerboard(palette.ink.opacity(CHECKER_INK), CHECKER))
                            .child(div().size_full().rounded_full().bg(value)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h(grown(CONTROL_HEIGHT))
                            .px(grown(FIELD_LEAD * 2.))
                            .flex()
                            .items_center()
                            .rounded_full()
                            .bg(palette.well)
                            .border_1()
                            .border_color(bounds(&palette))
                            // Choosing words in it does not move the window.
                            .on_mouse_down(MouseButton::Left, |_, _, cx| hold_still(cx))
                            .child(
                                Input::new(&input)
                                    .appearance(false)
                                    .aria_label(self.names.hex),
                            ),
                    ),
            )
            .when(!self.swatches.is_empty(), |picker| {
                picker.child(
                    div()
                        .id("swatches")
                        .role(Role::RadioGroup)
                        .aria_label(self.names.swatches.clone())
                        .flex()
                        .flex_wrap()
                        .gap(grown(SWATCH_GAP))
                        .children(swatches),
                )
            })
    }
}

/// What a part of the picker answers to a key, and whether it was its.
type KeyAnswer = Rc<dyn Fn(&str, bool, &mut Window, &mut App) -> bool>;

/// What a colour field keeps from frame to frame: whether its picker is open.
#[derive(Default)]
struct ColorFieldState {
    open: bool,
}

/// A well with a colour and its hex that opens a picker of it.
#[derive(IntoElement)]
pub struct ColorField {
    id: ElementId,
    name: SharedString,
    names: ColorNames,
    value: Hsla,
    alpha: bool,
    swatches: Vec<Hsla>,
    width: f32,
    disabled: bool,
    changed: Option<Changed>,
}

impl ColorField {
    /// A field of `value`, named `name` for a screen reader ("Akzentfarbe"), its picker's parts named `names`.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        names: &ColorNames,
        value: Hsla,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            names: names.clone(),
            value,
            alpha: false,
            swatches: Vec::new(),
            width: COLOR_FIELD_WIDTH,
            disabled: false,
            changed: None,
        }
    }

    /// Whether the colour may let the ground shine through, as [`ColorPicker::alpha`].
    pub fn alpha(mut self, alpha: bool) -> Self {
        self.alpha = alpha;
        self
    }

    /// Colours given beforehand, as [`ColorPicker::swatches`].
    pub fn swatches(mut self, swatches: impl IntoIterator<Item = Hsla>) -> Self {
        self.swatches = swatches.into_iter().collect();
        self
    }

    /// Its width, px.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Whether it cannot be changed: it shows the colour, fainter.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the colour as it changes.
    pub fn on_change(mut self, changed: impl Fn(Hsla, &mut Window, &mut App) + 'static) -> Self {
        self.changed = Some(Rc::new(changed));
        self
    }
}

impl RenderOnce for ColorField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state = window.use_keyed_state((self.id.clone(), "color-field"), cx, |_, _| {
            ColorFieldState::default()
        });
        let usable = !self.disabled;
        // A field made unusable while open closes.
        if !usable && state.read(cx).open {
            state.update(cx, |state, _| state.open = false);
        }
        let open = state.read(cx).open;
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let hex = hex_of(self.value);
        let picker_id = ElementId::from((self.id.clone(), "picker"));
        let into = focus_of(&ElementId::from((picker_id.clone(), "field")), window, cx);
        let (toggling, keyed, closing) = (state.clone(), state.clone(), state);
        let pill = div()
            .id(self.id.clone())
            .role(Role::Button)
            .aria_label(SharedString::from(format!("{}: {}", self.name, hex)))
            .aria_expanded(open)
            .track_focus(&focus.tab_stop(usable))
            .flex()
            .flex_none()
            .items_center()
            .gap(grown(FIELD_GAP))
            .w(grown(self.width))
            .h(grown(CONTROL_HEIGHT))
            .pl(grown(FIELD_LEAD))
            .rounded_full()
            .bg(palette.well)
            .border_1()
            .border_color(bounds(&palette))
            .text_sm()
            .text_color(palette.ink)
            .when(usable, |pill| {
                pill.cursor_pointer()
                    .hover(move |style| style.border_color(bounds_hovered(&palette)))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        toggling.update(cx, |state, cx| {
                            state.open = !state.open;
                            cx.notify();
                        });
                    })
                    .on_key_down(move |event, _, cx| {
                        let key = event.keystroke.key.as_str();
                        if matches!(key, "enter" | "space" | "down")
                            && !event.keystroke.modifiers.modified()
                        {
                            cx.stop_propagation();
                            keyed.update(cx, |state, cx| {
                                state.open = true;
                                cx.notify();
                            });
                        }
                    })
            })
            .when(!usable, |pill| {
                pill.inert().cursor_not_allowed().opacity(DISABLED)
            })
            .keyed_ring(focused, window, cx)
            .child(
                div()
                    .flex_none()
                    .size(grown(DOT))
                    .rounded_full()
                    .bg(checkerboard(palette.ink.opacity(CHECKER_INK), CHECKER))
                    .child(
                        div()
                            .size_full()
                            .rounded_full()
                            .bg(self.value)
                            .border_1()
                            .border_color(line(&palette)),
                    ),
            )
            .child(div().flex_1().truncate().child(hex));
        let mut picker = ColorPicker::new(picker_id, &self.names, self.value)
            .alpha(self.alpha)
            .swatches(self.swatches);
        if let Some(changed) = self.changed {
            picker = picker.on_change(move |colour, window, cx| changed(colour, window, cx));
        }
        Popover::new((self.id.clone(), "popover"), self.name, pill, picker)
            .open(open && usable)
            .focus_into(into)
            .on_close(move |_, cx| {
                closing.update(cx, |state, cx| {
                    state.open = false;
                    cx.notify();
                });
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Hsla, Rgba};

    use super::{Hsv, hex_of, nudged, parse_hex};

    fn rgb(r: f32, g: f32, b: f32) -> Hsla {
        Rgba { r, g, b, a: 1. }.into()
    }

    #[test]
    fn hex_is_written_and_read_back() {
        let orange = parse_hex("#E8692C").expect("a colour");
        assert_eq!(hex_of(orange), "#E8692C");
        assert_eq!(hex_of(parse_hex("f00").expect("a colour")), "#FF0000");
        assert_eq!(
            hex_of(parse_hex("#00FF0080").expect("a colour")),
            "#00FF0080"
        );
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("#GGGGGG"), None);
    }

    #[test]
    fn a_colour_goes_to_hsv_and_back() {
        for colour in [
            rgb(1., 0., 0.),
            rgb(0.2, 0.6, 0.4),
            rgb(0.9, 0.41, 0.17),
            rgb(0.5, 0.5, 0.5),
        ] {
            let back = Hsv::of(colour).colour();
            assert_eq!(hex_of(back), hex_of(colour));
        }
        let red = Hsv::of(rgb(1., 0., 0.));
        assert_eq!((red.h, red.s, red.v), (0., 1., 1.));
        assert_eq!(Hsv::of(rgb(0., 0., 1.)).h, 2. / 3.);
    }

    #[test]
    fn the_arrows_nudge_and_stay_within_the_track() {
        assert_eq!(nudged(0.5, "right", false, "left", "right"), Some(0.51));
        assert_eq!(nudged(0.95, "right", true, "left", "right"), Some(1.));
        assert_eq!(nudged(0.5, "home", false, "left", "right"), Some(0.));
        assert_eq!(nudged(0.5, "up", false, "left", "right"), None);
    }
}
