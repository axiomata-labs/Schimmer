//! The seams between the slabs of the row: every gap between two slabs is one, unless the app keeps its own
//! sharing ([`super::Shell::seams`]). A drag gives the slab on one side what it takes from the one on the other, and
//! the other slabs stand still; a seam is a Tab stop, where ← → move it a step (⇧ a long step), Home and End as far
//! as the two slabs allow, and Enter — or a double click — gives the whole row back to the app's sharing.
//!
//! Once a seam moved, every slab in the row has the owner's width: the window drawn larger or smaller by an edge
//! changes the slab at that edge only ([`super::layout::Edge`]).

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{GAP, Palette, Resized, State, focus_of};
use crate::ring::KeyedRing as _;

/// How far a key moves a seam, and with ⇧, px.
const STEP: f32 = 16.;
const LONG_STEP: f32 = 64.;
/// The grip a seam shows where the pointer or the keyboard is on it: its thickness and length, px.
const GRIP: (f32, f32) = (4., 36.);

/// A slab as it stands in the row this frame.
#[derive(Clone)]
pub(super) struct InRow {
    pub id: SharedString,
    pub width: f32,
    /// The least it can be laid out in, px.
    pub least: f32,
    pub resized: Option<Resized>,
}

/// What a drag of a seam carries: the index of the slab before it in the row.
#[derive(Clone)]
pub(super) struct SeamDragged(pub usize);

impl Render for SeamDragged {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// Where the seam after the row's slab `after` stands from the row's start, px: the middle of its gap.
pub(super) fn middle(row: &[InRow], after: usize) -> f32 {
    row.iter()
        .take(after + 1)
        .map(|slab| slab.width + GAP)
        .sum::<f32>()
        - GAP / 2.
}

/// The least and the most the slab before the seam after `after` can be: its neighbour keeps its least.
fn bounds(row: &[InRow], after: usize) -> (f32, f32) {
    let (before, next) = (&row[after], &row[after + 1]);
    let most = before.width + next.width - next.least;
    (before.least, most.max(before.least))
}

/// The row's widths with the seam after `after` moved so the slab before it is `wanted` wide, held between what both
/// slabs allow; the others stand still.
pub(super) fn moved(row: &[InRow], after: usize, wanted: f32) -> Vec<f32> {
    let (least, most) = bounds(row, after);
    let pair = row[after].width + row[after + 1].width;
    let before = wanted.clamp(least, most);
    let mut widths: Vec<f32> = row.iter().map(|slab| slab.width).collect();
    widths[after] = before;
    widths[after + 1] = pair - before;
    widths
}

/// What a key asks of the seam after `after`: the row's new widths, `Some(None)` for the app's sharing again, or
/// `None` for a key that does not move the seam — also one that would move it no further than its bound, so the row
/// keeps the app's sharing.
pub(super) fn keyed(
    key: &str,
    long: bool,
    row: &[InRow],
    after: usize,
) -> Option<Option<Vec<f32>>> {
    let step = if long { LONG_STEP } else { STEP };
    let (least, most) = bounds(row, after);
    let width = row[after].width;
    let wanted = match key {
        "left" => width - step,
        "right" => width + step,
        "home" => least,
        "end" => most,
        "enter" => return Some(None),
        _ => return None,
    };
    let widths = moved(row, after, wanted);
    (widths[after] != width).then_some(Some(widths))
}

/// Gives every slab of `row` the owner's width from `widths`, or takes every owner's width away for `None` — also
/// those of slabs not in the row now (a drawer, another page's); tells each slab's app in the row whose width
/// changed.
pub(super) fn set_widths(
    state: &Entity<State>,
    row: &[InRow],
    widths: Option<&[f32]>,
    window: &mut Window,
    cx: &mut App,
) {
    let changed: Vec<(usize, Option<f32>)> = {
        let kept = &state.read(cx).widths;
        (0..row.len())
            .map(|index| (index, widths.map(|widths| widths[index])))
            .filter(|(index, width)| kept.get(&row[*index].id).copied() != *width)
            .collect()
    };
    let clear = widths.is_none() && !state.read(cx).widths.is_empty();
    if changed.is_empty() && !clear {
        return;
    }
    state.update(cx, |state, cx| {
        if clear {
            state.widths.clear();
        }
        for (index, width) in &changed {
            let id = row[*index].id.clone();
            match width {
                Some(width) => state.widths.insert(id, *width),
                None => state.widths.remove(&id),
            };
        }
        cx.notify();
    });
    for (index, width) in changed {
        if let Some(resized) = &row[index].resized {
            resized(width, window, cx);
        }
    }
}

/// The seam after the row's slab `after`, named `name` for a screen reader: a gap that shows a grip where the pointer
/// or the keyboard is on it.
pub(super) fn seam_view(
    row: &Rc<Vec<InRow>>,
    after: usize,
    name: SharedString,
    palette: &Palette,
    state: &Entity<State>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = ElementId::Name(SharedString::from(format!("seam:{}", row[after].id)));
    let focus = focus_of(&id, window, cx).tab_stop(true);
    let focused = focus.is_focused(window);
    let (least, most) = bounds(row, after);
    let width = row[after].width;
    let (keys, keys_state) = (Rc::clone(row), state.clone());
    let (twice, twice_state) = (Rc::clone(row), state.clone());
    let (more, more_state) = (Rc::clone(row), state.clone());
    let (less, less_state) = (Rc::clone(row), state.clone());
    let closing = state.clone();
    div()
        .id(id)
        // On Windows a seam is no title bar: it keeps the pointer from the gap's, so its drag stays the app's.
        .map(super::frame::over_gap)
        .group("shell-seam")
        .flex_none()
        .w(px(GAP))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        // Never fully clear: on macOS a press there would go to the window underneath.
        .bg(palette.grip_ground())
        .cursor_col_resize()
        .role(Role::Splitter)
        .aria_orientation(Orientation::Vertical)
        .aria_label(name)
        .aria_numeric_value(f64::from(width))
        .aria_min_numeric_value(f64::from(least))
        .aria_max_numeric_value(f64::from(most))
        .track_focus(&focus)
        .keyed_ring(focused, window, cx)
        .child(
            div()
                .rounded_full()
                .bg(palette.quiet)
                .w(px(GRIP.0))
                .h(px(GRIP.1))
                .invisible()
                .group_hover("shell-seam", |grip| grip.visible())
                .when(focused, |grip| grip.visible()),
        )
        // A press on the seam is the seam's: it moves no window, and stopping it also stops GPUI's own focusing. It
        // is still a gap: it closes an open drawer, as every gap does.
        .on_mouse_down(MouseButton::Left, {
            let focus = focus.clone();
            move |_, window, cx| {
                window.focus(&focus, cx);
                cx.stop_propagation();
                closing.update(cx, |state, cx| {
                    if state.drawer.take().is_some() {
                        cx.notify();
                    }
                });
            }
        })
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            if event.click_count() == 2 {
                set_widths(&twice_state, &twice, None, window, cx);
            }
        })
        .on_drag(SeamDragged(after), |dragged, _, _, cx| {
            cx.new(|_| dragged.clone())
        })
        .on_key_down(move |event, window, cx| {
            let modifiers = event.keystroke.modifiers;
            if modifiers.control || modifiers.alt || modifiers.platform {
                return;
            }
            if let Some(widths) = keyed(event.keystroke.key.as_str(), modifiers.shift, &keys, after)
            {
                cx.stop_propagation();
                set_widths(&keys_state, &keys, widths.as_deref(), window, cx);
            }
        })
        // A screen reader's more is a wider slab before the seam.
        .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
            if let Some(Some(widths)) = keyed("right", false, &more, after) {
                set_widths(&more_state, &more, Some(&widths), window, cx);
            }
        })
        .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
            if let Some(Some(widths)) = keyed("left", false, &less, after) {
                set_widths(&less_state, &less, Some(&widths), window, cx);
            }
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{GAP, InRow, keyed, middle, moved};

    fn row(widths: &[f32]) -> Vec<InRow> {
        widths
            .iter()
            .enumerate()
            .map(|(index, width)| InRow {
                id: format!("slab-{index}").into(),
                width: *width,
                least: 200.,
                resized: None,
            })
            .collect()
    }

    #[test]
    fn a_seam_stands_in_the_middle_of_its_gap() {
        let row = row(&[300., 400., 500.]);
        assert_eq!(middle(&row, 0), 300. + GAP / 2.);
        assert_eq!(middle(&row, 1), 300. + GAP + 400. + GAP / 2.);
    }

    #[test]
    fn a_seam_moves_width_between_its_two_slabs_and_the_others_stand_still() {
        let row = row(&[300., 400., 500.]);
        assert_eq!(moved(&row, 0, 350.), vec![350., 350., 500.]);
        assert_eq!(
            moved(&row, 1, 100.),
            vec![300., 200., 700.],
            "never below the least"
        );
        assert_eq!(
            moved(&row, 0, 900.),
            vec![500., 200., 500.],
            "the neighbour keeps its least"
        );
    }

    #[test]
    fn keys_move_the_seam_and_enter_gives_the_row_back_to_the_app() {
        let row = row(&[300., 400.]);
        assert_eq!(keyed("right", false, &row, 0), Some(Some(vec![316., 384.])));
        assert_eq!(keyed("left", true, &row, 0), Some(Some(vec![236., 464.])));
        assert_eq!(keyed("home", false, &row, 0), Some(Some(vec![200., 500.])));
        assert_eq!(keyed("end", false, &row, 0), Some(Some(vec![500., 200.])));
        assert_eq!(keyed("enter", false, &row, 0), Some(None));
        assert_eq!(keyed("up", false, &row, 0), None);
    }

    #[test]
    fn a_key_at_the_seam_s_bound_moves_nothing_and_keeps_the_app_s_sharing() {
        let row = row(&[200., 400.]);
        assert_eq!(keyed("left", false, &row, 0), None);
        assert_eq!(keyed("home", false, &row, 0), None);
    }
}
