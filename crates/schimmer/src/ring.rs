//! The focus ring where the keyboard put the focus, as CSS's `:focus-visible`: a key, a row or a tab pressed with
//! the pointer takes the focus too, and a ring left standing round it after the click only looks like a fault. A
//! text field keeps its ring however it was focused — it shows where typing goes — and does not use this.

use gpui_kit::component::ThemeStyled as _;
use gpui_kit::*;

use crate::shell::Palette;

/// How thick the ring is on a ground that is dark in both looks, px.
const DARK_RING: f32 = 2.;

/// The framework's focus ring, drawn only while the element is focused and the last input came from the keyboard.
pub(crate) trait KeyedRing: Styled + ParentElement + Sized {
    fn keyed_ring(self, focused: bool, window: &Window, cx: &App) -> Self {
        if focused && window.last_input_was_keyboard() {
            self.focus_ring_style(window, cx)
        } else {
            self
        }
    }

    /// The ring of a round key on a ground that is dark in both looks, as the light box is: the framework's ring wears
    /// the ink of the light look there, and is not seen.
    fn keyed_ring_on_dark(self, focused: bool, window: &Window, cx: &App) -> Self {
        if !focused || !window.last_input_was_keyboard() {
            return self;
        }
        self.child(
            div()
                .debug_selector(|| "ring-on-dark".into())
                .absolute()
                .inset_0()
                .rounded_full()
                .border(px(DARK_RING))
                .border_color(Palette::of(cx).rail_ink),
        )
    }

    /// The ring of a round key that is itself as bright as [`Self::keyed_ring_on_dark`]'s: round it, a gap between.
    fn keyed_ring_round_bright(self, focused: bool, window: &Window, cx: &App) -> Self {
        if !focused || !window.last_input_was_keyboard() {
            return self;
        }
        self.child(
            div()
                .debug_selector(|| "ring-round-bright".into())
                .absolute()
                .inset(px(-2. * DARK_RING))
                .rounded_full()
                .border(px(DARK_RING))
                .border_color(Palette::of(cx).rail_ink),
        )
    }

    /// The same ring on what the keys are on while the focus stays elsewhere, in a field that leads through a list
    /// say: it stands as long as it is `led` there, wherever the pointer went since.
    fn led_ring(self, led: bool, window: &Window, cx: &App) -> Self {
        if led {
            self.focus_ring_style(window, cx)
        } else {
            self
        }
    }
}

impl<T: Styled + ParentElement + Sized> KeyedRing for T {}
