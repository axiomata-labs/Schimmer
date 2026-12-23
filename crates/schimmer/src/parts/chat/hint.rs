//! What a command in the field still expects, faint after the cursor ([`super::ChatInput::hint`]).

use gpui_kit::component::input::TextareaState;
use gpui_kit::*;

use crate::parts::grown_px;

/// The room between the cursor and the hint, px.
const APART: f32 = 2.;

/// `hint` in `ink` right after the cursor of `field`, as far as the field's line has room; nothing while words follow
/// the cursor or are selected, or another part has the focus. It stands after the field among its siblings: the
/// cursor's place is this frame's by then.
pub(super) fn hinted(
    field: &Entity<TextareaState>,
    hint: SharedString,
    ink: Hsla,
) -> impl IntoElement {
    let field = field.clone();
    canvas(
        move |bounds, window, cx| {
            let state = field.read(cx);
            let at_end = state.selected_range().is_empty() && state.cursor() == state.text().len();
            if !at_end || !state.focus_handle(cx).is_focused(window) {
                return None;
            }
            let caret = state.prepaint_caret_geometry()?;
            let (at, line) = (caret.cursor_bounds(), caret.line_height());
            let left = at.right() + grown_px(APART, window);
            // The cursor is lower than its line: the hint stands on the line, not on the cursor.
            let top = at.center().y + caret.scroll_offset().y - line / 2.;
            let free = bounds.right() - left;
            if free <= Pixels::ZERO {
                return None;
            }
            let mut words = div()
                .debug_selector(|| "chat-hint".into())
                .max_w(free)
                .truncate()
                .text_sm()
                .line_height(line)
                .text_color(ink)
                .child(hint)
                .into_any_element();
            let room = size(
                AvailableSpace::Definite(free),
                AvailableSpace::Definite(line),
            );
            words.prepaint_as_root(point(left, top), room, window, cx);
            Some(words)
        },
        |_, words: Option<AnyElement>, window, cx| {
            if let Some(mut words) = words {
                words.paint(window, cx);
            }
        },
    )
    .absolute()
    .inset_0()
}
