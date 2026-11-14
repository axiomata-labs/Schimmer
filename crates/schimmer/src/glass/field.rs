//! The field: gpui-kit's input, sunk into a well as the track of a switch is, at the height of every other control.
//! The editing is all gpui-kit's; only its frame is the glass's.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Sizable as _, ThemeStyled as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::surface::{CONTROL_HEIGHT, Tone};

/// A field for one line of text.
#[derive(IntoElement)]
pub struct TextField {
    state: Entity<InputState>,
}

impl TextField {
    /// A field over `state`, which holds its text and its placeholder.
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
        }
    }
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tone = Tone::of(cx);
        let focused = self.state.focus_handle(cx).is_focused(window);
        tone.well()
            .on(div()
                .relative()
                .flex()
                .items_center()
                .w_full()
                .h(px(CONTROL_HEIGHT))
                .px(px(4.))
                .rounded_full())
            .when(focused, |field| field.focus_ring_style(window, cx))
            .child(Input::new(&self.state).small().appearance(false))
    }
}
