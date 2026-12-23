//! Where a row that scrolls goes on beyond its edge ([`Fading`]): what stands there grows fainter towards it, so one
//! sees that there is more. The items themselves are faint, not a shade over them — a part does not know the ground it
//! stands on, and over glass a shade would show.

use gpui_kit::*;

use super::grown_px;

/// How far from the edge the items begin to grow fainter, by their middle, and how strongly they show at it, px.
const EDGE_ROOM: f32 = 64.;
const EDGE_STRENGTH: f32 = 0.3;
/// How much of its neighbours the chosen item shows as it is brought into view, px: at the very edge it would hide that
/// more follow.
pub(crate) const PEEK: f32 = 24.;
/// How far a row must go on for that to count: the layout rounds, px.
const GOES_ON: f32 = 1.;

/// How strongly the items of a row show, as it was last laid out.
pub(crate) struct Fading {
    scroll: ScrollHandle,
    axis: Axis,
    /// Which children of the row its items are.
    items: Vec<usize>,
    strengths: Vec<f32>,
}

impl Fading {
    /// The children `items` of what `scroll` scrolls along `axis`.
    pub(crate) fn of(
        scroll: &ScrollHandle,
        axis: Axis,
        items: impl IntoIterator<Item = usize>,
        window: &Window,
    ) -> Self {
        let items: Vec<usize> = items.into_iter().collect();
        Self {
            strengths: strengths(scroll, axis, &items, window),
            scroll: scroll.clone(),
            axis,
            items,
        }
    }

    /// How strongly item number `at` shows: 1 where the row does not go on near it.
    pub(crate) fn strength(&self, at: usize) -> f32 {
        self.strengths.get(at).copied().unwrap_or(1.)
    }

    /// Laid out after the row: draws again where the row came to stand otherwise than it was known to.
    pub(crate) fn settling(self) -> impl IntoElement {
        canvas(
            move |_, window, cx| {
                let now = strengths(&self.scroll, self.axis, &self.items, window);
                if now != self.strengths {
                    window.defer(cx, |window, _| window.refresh());
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_0()
    }
}

fn strengths(scroll: &ScrollHandle, axis: Axis, items: &[usize], window: &Window) -> Vec<f32> {
    let view = scroll.bounds();
    let start = view.origin.along(axis);
    let end = start + view.size.along(axis);
    let (now, most) = (scroll.offset().along(axis), scroll.max_offset().along(axis));
    let more = (now < -px(GOES_ON), now > px(GOES_ON) - most);
    let room = grown_px(EDGE_ROOM, window);
    items
        .iter()
        .map(|item| {
            scroll.bounds_for_item(*item).map_or(1., |item| {
                let middle = item.center().along(axis) + now;
                strength(middle, (start, end), more, room)
            })
        })
        .collect()
}

/// How strongly an item shows whose middle stands at `middle` in a row seen from `view.0` to `view.1`, which goes on
/// before (`more.0`) or after it (`more.1`).
fn strength(middle: Pixels, view: (Pixels, Pixels), more: (bool, bool), room: Pixels) -> f32 {
    let inside = match more {
        (true, true) => (middle - view.0).min(view.1 - middle),
        (true, false) => middle - view.0,
        (false, true) => view.1 - middle,
        (false, false) => return 1.,
    };
    EDGE_STRENGTH + (1. - EDGE_STRENGTH) * (inside / room).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::{EDGE_STRENGTH, strength};

    #[test]
    fn an_item_grows_fainter_towards_an_edge_where_the_row_goes_on() {
        let at = |middle: f32, more| strength(px(middle), (px(100.), px(400.)), more, px(50.));
        assert_eq!(at(390., (false, false)), 1., "all of it is seen");
        assert_eq!(at(390., (true, false)), 1., "it goes on at the other side");
        assert_eq!(at(400., (false, true)), EDGE_STRENGTH);
        assert_eq!(at(430., (false, true)), EDGE_STRENGTH, "beyond it, too");
        assert_eq!(at(350., (false, true)), 1.);
        assert!((at(375., (false, true)) - (1. + EDGE_STRENGTH) / 2.).abs() < 1e-6);
        assert!(at(110., (true, true)) < at(120., (true, true)));
    }
}
