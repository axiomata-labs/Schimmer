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
}

impl<T: Styled + ParentElement + Sized> KeyedRing for T {}
