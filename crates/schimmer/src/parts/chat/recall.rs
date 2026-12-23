//! Earlier messages brought back into the field with ↑ and ↓ ([`super::ChatInput::on_earlier`]).

use std::rc::Rc;

use gpui_kit::component::input::{BufferPoint, RopeExt as _, TextareaState};
use gpui_kit::*;

/// What stands in the field in place of what is written there.
pub(super) type Recalled =
    Rc<dyn Fn(&str, &mut Window, &mut App) -> Option<SharedString> + 'static>;

/// What the app brings back with ↑ and with ↓.
#[derive(Clone, Default)]
pub(super) struct Recall {
    pub earlier: Option<Recalled>,
    pub later: Option<Recalled>,
}

impl Recall {
    /// Answers `keystroke` in `field`: ↑ in its first row and ↓ in its last, as they are drawn, bring back what the
    /// app has there. Says whether it did; where it did not, the key is the field's.
    pub(super) fn key(
        &self,
        field: &Entity<TextareaState>,
        keystroke: &Keystroke,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        if keystroke.modifiers.modified() {
            return false;
        }
        let recalled = match keystroke.key.as_str() {
            "up" => self
                .earlier
                .as_ref()
                .filter(|_| at_edge(field, Edge::First, cx)),
            "down" => self
                .later
                .as_ref()
                .filter(|_| at_edge(field, Edge::Last, cx)),
            _ => None,
        };
        let Some(recalled) = recalled else {
            return false;
        };
        let written = field.read(cx).value();
        let Some(words) = recalled(&written, window, cx) else {
            return false;
        };
        field.update(cx, |field, cx| {
            let end = words.len();
            field.set_value(words, window, cx);
            field.set_selected_range(end..end, cx);
        });
        window.refresh();
        true
    }
}

/// An edge of what is written.
#[derive(Clone, Copy)]
enum Edge {
    First,
    Last,
}

/// Whether the cursor of `field` stands in its first or its last row, a long line counting as many as it is broken
/// into; not while words are selected.
fn at_edge(field: &Entity<TextareaState>, edge: Edge, cx: &App) -> bool {
    let field = field.read(cx);
    if !field.selected_range().is_empty() {
        return false;
    }
    let row_of = |offset: usize| {
        let place = field.text().offset_to_point(offset);
        let place = BufferPoint::new(place.row, place.column);
        field.display_map().buffer_pos_to_display_pos(place).row
    };
    let edge = match edge {
        Edge::First => 0,
        Edge::Last => field.text().len(),
    };
    row_of(field.cursor()) == row_of(edge)
}
