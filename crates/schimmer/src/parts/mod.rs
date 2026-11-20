//! The parts of the floating look (`docs/plans/library.md` Q13, Q14): drawn by Schimmer itself on GPUI's elements, in
//! the palette's roles only ([`crate::shell::Palette`]), so an app's own colours (Q22) reach every one of them. Their
//! language: pills; what is chosen wears the ink, never the accent; the accent only for the one primary action and
//! what lives; fields and tracks are wells. Their behaviour — focus, Enter and Space, what a screen reader hears — is
//! gpui-base's unstyled primitives'; their motion follows reduced motion.
//!
//! They come in groups (Q21 step 3): the page's sentence, then keys, choices and tabs, then values and words —
//! sliders and fields, then what shows — chips, badges, progress, figures, rows, headings, empty states and avatars.

mod card;
mod check;
mod chip;
mod choice;
mod disclosure;
mod field;
mod figure;
mod heading;
mod key;
mod menu;
mod overlay;
mod popover;
mod progress;
mod slider;
mod statement;
mod switch;
mod table;
mod tabs;
mod toast;

pub use card::{CARD_CORNER, Card};
pub use check::{Check, Radio, Radios};
pub use chip::{Badge, BadgeTone, Chip};
pub use choice::Choice;
pub use disclosure::{Accordion, Disclosure};
pub use field::{NumberField, SearchField, TextArea, TextField};
pub use figure::{Figure, Row, Trend};
pub use heading::{Avatar, Divider, EmptyState, SectionHeading};
pub use key::Key;
pub use menu::{ContextMenu, Picker};
pub use overlay::MenuItem;
pub use popover::{Dialog, Popover};
pub use progress::{Progress, Spinner};
pub use slider::Slider;
pub use statement::Statement;
pub use switch::Switch;
pub use table::{Column, Order, Table};
pub use tabs::{Tabs, TabsLook};
pub use toast::{Toast, ToastHost, show as show_toast};

use std::time::Duration;

use gpui_kit::base::Spring;
use gpui_kit::{App, ElementId, FocusHandle, Hsla, KeyDownEvent, Window};

/// The height of a control: a key, a choice, a tab of pills, px.
pub const CONTROL_HEIGHT: f32 = 32.;
/// The height of the one primary action: the largest thing to press on a page, px.
pub const PRIMARY_HEIGHT: f32 = 36.;
/// How far a key dips while pressed, px.
const DIP: f32 = 1.;
/// How faint a part is that cannot be used.
const DISABLED: f32 = 0.45;
/// How strongly a control's edge shows: the ink, faint — it reads on a slab and on a card, light or dark.
const EDGE: f32 = 0.16;
/// How strongly the edge of an empty mark shows — a check, a radio, a switch that is off: a state that must be seen,
/// so stronger than a key's edge.
const MARK_EDGE: f32 = 0.32;
/// Where a part changing state counts as changed: halfway.
const HALFWAY: f32 = 0.5;
/// How a chosen option's word takes the ink's opposite: in step with the marker that glides under it, so it never
/// stands light on the light well or dark on the dark marker.
const LIGHT_UP: Spring = Spring::new(Duration::from_millis(300)).with_damping(1.);
/// How much a key lightens under the pointer and darkens pressed, as a veil over its colour.
const HOVER_VEIL: f32 = 0.08;
const PRESS_VEIL: f32 = 0.12;

/// The focus of the part `id`, kept from frame to frame: the part draws its ring from the same handle the primitive
/// tracks.
fn focus_of(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

/// `a` turned `t` of the way to `b`.
fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0., 1.);
    let (a, b) = (a.to_rgb(), b.to_rgb());
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    gpui_kit::Rgba {
        r: lerp(a.r, b.r),
        g: lerp(a.g, b.g),
        b: lerp(a.b, b.b),
        a: lerp(a.a, b.a),
    }
    .into()
}

/// The option an arrow key steps to from `from` among `count` options laid `across` or down: none past either end.
fn step(from: usize, count: usize, key: &str, across: bool) -> Option<usize> {
    let (back, on) = if across {
        ("left", "right")
    } else {
        ("up", "down")
    };
    if key == back {
        from.checked_sub(1)
    } else if key == on {
        (from + 1 < count).then_some(from + 1)
    } else {
        None
    }
}

/// The option an arrow `event` steps to, as [`step`]: a key held with a modifier (⌘←, ⇧→) is the app's, not a step.
fn stepped(from: usize, count: usize, event: &KeyDownEvent, across: bool) -> Option<usize> {
    if event.keystroke.modifiers.modified() {
        return None;
    }
    step(from, count, event.keystroke.key.as_str(), across)
}

/// The focus of option `index` of a group in which only `stop` is reached by the Tab key — the chosen one, or the
/// first while none is: the group is one stop, and arrows go from option to option (a roving tab stop).
fn roving(focus: &FocusHandle, index: usize, stop: usize) -> FocusHandle {
    focus.clone().tab_stop(index == stop)
}

#[cfg(test)]
mod tests {
    use super::step;

    #[test]
    fn the_arrows_step_to_a_neighbour_along_the_group_and_stop_at_either_end() {
        assert_eq!(step(1, 3, "left", true), Some(0));
        assert_eq!(step(1, 3, "right", true), Some(2));
        assert_eq!(step(0, 3, "left", true), None);
        assert_eq!(step(2, 3, "right", true), None);
        assert_eq!(step(1, 3, "up", true), None, "a row does not go up");
        assert_eq!(step(1, 3, "down", false), Some(2));
        assert_eq!(
            step(1, 3, "right", false),
            None,
            "a column does not go right"
        );
    }
}

#[cfg(test)]
mod keys;
