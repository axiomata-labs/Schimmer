//! A field for a one-time code: one well per digit, side by side; typing fills them from the left, ⌫ empties the
//! last. The cell the next digit goes to shows the focus ring while the field has the focus. Masked, a digit shows
//! as a dot. The typing is gpui-base's (digits only, full-width ones too); its owner listens to the state's
//! `OtpEvent`s — `Complete` when every cell is filled.

use gpui_kit::base::{OtpInput, OtpState};
use gpui_kit::component::ThemeStyled as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{DISABLED, Inert as _, bounds, grown};
use crate::shell::Palette;

/// A cell's width and height, px.
const CELL_WIDTH: f32 = 40.;
const CELL_HEIGHT: f32 = 48.;
/// A cell's corner, px.
const CELL_CORNER: f32 = 12.;
/// The room between two cells, px.
const CELL_GAP: f32 = 8.;
/// What a masked digit shows.
const MASK: &str = "•";

/// A field for a code of `OtpState::len` digits.
#[derive(IntoElement)]
pub struct OtpField {
    id: ElementId,
    state: Entity<OtpState>,
    name: SharedString,
    disabled: bool,
}

impl OtpField {
    /// A field over `state` (its length, its digits, whether it is masked), named `name` for a screen reader
    /// ("Bestätigungscode").
    pub fn new(
        id: impl Into<ElementId>,
        state: &Entity<OtpState>,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            name: name.into(),
            disabled: false,
        }
    }

    /// Whether it cannot be typed in.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for OtpField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let usable = !self.disabled;
        let state = self.state.read(cx);
        // gpui-base's state makes its handle without a stop for the Tab key; the field tracks the same focus as a
        // stop of its own, so Tab reaches it, while the typing stays gpui-base's.
        let focus = state.focus_handle(cx).tab_stop(usable);
        let focused = usable && focus.is_focused(window);
        let masked = state.is_masked();
        let digits: Vec<char> = state.value().chars().collect();
        let length = state.len();
        let next = digits.len().min(length.saturating_sub(1));
        let cells: Vec<AnyElement> = (0..length)
            .map(|index| {
                let shown = digits.get(index).map(|digit| {
                    if masked {
                        SharedString::from(MASK)
                    } else {
                        SharedString::from(digit.to_string())
                    }
                });
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(grown(CELL_WIDTH))
                    .h(grown(CELL_HEIGHT))
                    .rounded(grown(CELL_CORNER))
                    .bg(palette.well)
                    .border_1()
                    .border_color(bounds(&palette))
                    .text_color(palette.ink)
                    .text_xl()
                    .font_weight(FontWeight::MEDIUM)
                    .when(focused && index == next, |cell| {
                        cell.focus_ring_style(window, cx)
                    })
                    .children(shown)
                    .into_any_element()
            })
            .collect();
        let field = div().id(self.id).role(Role::Group).aria_label(self.name);
        if usable {
            field
                .track_focus(&focus)
                // A press on it is its own: it takes the focus and goes no further.
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(
                    OtpInput::new(&self.state)
                        .flex()
                        .gap(grown(CELL_GAP))
                        .children(cells),
                )
                .into_any_element()
        } else {
            // A field that cannot be typed in has no input at all: nothing under it to take the focus.
            field
                .inert()
                .cursor_not_allowed()
                .opacity(DISABLED)
                .child(div().flex().gap(grown(CELL_GAP)).children(cells))
                .into_any_element()
        }
    }
}
