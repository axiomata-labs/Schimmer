//! What a dialog's dimming lies over beyond its own room. A scrim dims the window inside its margin — over the margin
//! it would draw the window's frame onto the desktop —, but a float over a slab stands across the slab's edge, half in
//! the margin: there it would stay bright over a dimmed page. So the shell notes where its floats stood each frame,
//! and every scrim dims what of them lies outside its room as well. A toast keeps clear of them by the same note.

use std::collections::HashMap;

use gpui_kit::*;

/// Where the floats of each window stood this frame, and how round they are, px.
#[derive(Default)]
struct Floats(HashMap<WindowId, Vec<(Bounds<Pixels>, Pixels)>>);

impl Global for Floats {}

/// Forgets where `window`'s floats stood: the shell calls it each frame before its floats are laid out.
pub(super) fn forget(window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let open: Vec<WindowId> = cx
        .windows()
        .iter()
        .map(AnyWindowHandle::window_id)
        .collect();
    let floats = &mut cx.default_global::<Floats>().0;
    // A window closed leaves nothing behind.
    floats.retain(|window, _| open.contains(window));
    if let Some(floats) = floats.get_mut(&id) {
        floats.clear();
    }
}

/// Notes a float of `window` standing at `bounds`, a pill: round at its ends. The dock and the drawers' keys are
/// noted too: they lie inside the dimmed room, but a toast keeps clear of them as well.
pub(super) fn note(bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let radius = bounds.size.width.min(bounds.size.height) / 2.;
    cx.default_global::<Floats>()
        .0
        .entry(id)
        .or_default()
        .push((bounds, radius));
}

/// Where `window`'s floats stood in the last frame it drew: what a toast keeps clear of.
pub(crate) fn floats_of(window: &Window, cx: &App) -> Vec<Bounds<Pixels>> {
    let id = window.window_handle().window_id();
    cx.try_global::<Floats>()
        .and_then(|floats| floats.0.get(&id))
        .map(|floats| floats.iter().map(|(bounds, _)| *bounds).collect())
        .unwrap_or_default()
}

/// What a dimming of `colour` lays over the floats where they reach out of its room: drawn in the scrim's own
/// element, filling it, so it comes after the floats and goes with the scrim.
pub(crate) fn floats_dimmed(colour: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |room, _, window, cx| {
            let id = window.window_handle().window_id();
            let Some(floats) = cx
                .try_global::<Floats>()
                .and_then(|floats| floats.0.get(&id))
                .cloned()
            else {
                return;
            };
            for (float, radius) in floats {
                for piece in overhang(float, room) {
                    // The whole pill, cut to the piece out of the room: its round ends stay round.
                    window.with_content_mask(Some(ContentMask { bounds: piece }), |window| {
                        window.paint_quad(fill(float, colour).corner_radii(radius));
                    });
                }
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// What of `float` lies outside `room`: the bands above and below it, and beside it between them — none where the float
/// stands wholly inside.
fn overhang(float: Bounds<Pixels>, room: Bounds<Pixels>) -> Vec<Bounds<Pixels>> {
    let mut pieces = Vec::new();
    let mut band = |left: Pixels, top: Pixels, right: Pixels, bottom: Pixels| {
        if right > left && bottom > top {
            pieces.push(Bounds::from_corners(point(left, top), point(right, bottom)));
        }
    };
    let (top, bottom) = (float.top(), float.bottom());
    band(float.left(), top, float.right(), room.top().min(bottom));
    band(float.left(), room.bottom().max(top), float.right(), bottom);
    let (inner_top, inner_bottom) = (top.max(room.top()), bottom.min(room.bottom()));
    band(
        float.left(),
        inner_top,
        room.left().min(float.right()),
        inner_bottom,
    );
    band(
        room.right().max(float.left()),
        inner_top,
        float.right(),
        inner_bottom,
    );
    pieces
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, point, px, size};

    use super::overhang;

    fn at(x: f32, y: f32, width: f32, height: f32) -> Bounds<gpui_kit::Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    #[test]
    fn a_float_inside_the_room_reaches_out_nowhere() {
        assert!(overhang(at(100., 100., 200., 40.), at(16., 16., 800., 600.)).is_empty());
    }

    #[test]
    fn a_pill_across_the_rooms_foot_reaches_out_below_it() {
        // The room ends at 616; the pill stands from 600 to 640.
        assert_eq!(
            overhang(at(300., 600., 200., 40.), at(16., 16., 800., 600.)),
            vec![at(300., 616., 200., 24.)]
        );
    }

    #[test]
    fn a_pill_across_the_rooms_head_reaches_out_above_it() {
        assert_eq!(
            overhang(at(40., 8., 120., 32.), at(16., 16., 800., 600.)),
            vec![at(40., 8., 120., 8.)]
        );
    }

    #[test]
    fn a_float_in_a_corner_reaches_out_above_and_beside_without_dimming_twice() {
        // Above it the whole width; beside it only below the room's top, where the band above ended.
        assert_eq!(
            overhang(at(4., 4., 40., 40.), at(16., 16., 800., 600.)),
            vec![at(4., 4., 40., 12.), at(4., 16., 12., 28.)]
        );
    }

    #[test]
    fn a_float_wholly_outside_the_room_is_one_piece() {
        assert_eq!(
            overhang(at(900., 100., 40., 40.), at(16., 16., 800., 600.)),
            vec![at(900., 100., 40., 40.)]
        );
    }
}
