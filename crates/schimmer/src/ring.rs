//! The focus ring where the keyboard put the focus, as CSS's `:focus-visible`: a key, a row or a tab pressed with
//! the pointer takes the focus too, and a ring left standing round it after the click only looks like a fault. A
//! text field keeps its ring however it was focused — it shows where typing goes — and does not use this.

use gpui_kit::component::ThemeStyled as _;
use gpui_kit::*;

/// The framework's focus ring, drawn only while the element is focused and the last input came from the keyboard.
pub(crate) trait KeyedRing: Styled + ParentElement + Sized {
    fn keyed_ring(self, focused: bool, window: &Window, cx: &App) -> Self {
        if focused && window.last_input_was_keyboard() {
            self.focus_ring_style(window, cx)
        } else {
            self
        }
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
