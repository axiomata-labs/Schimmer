//! A card beside a list of suggestions — the lit item's documentation —, placed once the list stands: at its right
//! where the window has room for it, else at its left, else below or above it; always inside the window, a little off
//! its edge. The list alone decides where the two hang: the card takes no room in its layout.

use std::cell::Cell;
use std::panic::Location;
use std::rc::Rc;

use gpui_kit::*;

/// Where the list stood this frame, noted as it was laid out: the card goes beside it.
pub(super) type Noted = Rc<Cell<Option<Bounds<Pixels>>>>;

/// The card, placed beside the list noted.
pub(super) struct Beside {
    pub(super) list: Noted,
    pub(super) card: AnyElement,
    /// The room between the list and the card, and between the card and the window's edge, px.
    pub(super) gap: Pixels,
    pub(super) edge: Pixels,
}

impl Element for Beside {
    type RequestLayoutState = LayoutId;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, LayoutId) {
        // Laid out in the list's own node — not as a root of its own, where GPUI measures wrapped words at the room
        // given rather than at the card's width and cuts off its last line —, but out of the flow: the list's size is
        // the size of the two. Its right and bottom stay free, so the card keeps its own size.
        let card = self.card.request_layout(window, cx);
        let style = Style {
            position: Position::Absolute,
            inset: Edges {
                top: px(0.).into(),
                left: px(0.).into(),
                ..Edges::auto()
            },
            ..Style::default()
        };
        (window.request_layout(style, [card], cx), card)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        card: &mut LayoutId,
        window: &mut Window,
        cx: &mut App,
    ) {
        let laid = window.layout_bounds(*card);
        let offset = self.list.get().map_or(Point::default(), |list| {
            let room = Bounds::new(Point::default(), window.viewport_size());
            placed(list, laid.size, room, self.gap, self.edge) - laid.origin
        });
        window.with_element_offset(offset, |window| self.card.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut LayoutId,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.card.paint(window, cx);
    }
}

/// Where a card of `card` size goes beside `list` in a window of `room`, `gap` off the list and at least `edge` off the
/// window's edge: right of it where it fits, else left, else below, else above; where it fits nowhere, on the side
/// with the most room, kept inside the window.
fn placed(
    list: Bounds<Pixels>,
    card: Size<Pixels>,
    room: Bounds<Pixels>,
    gap: Pixels,
    edge: Pixels,
) -> Point<Pixels> {
    let inside = Bounds::from_corners(
        point(room.left() + edge, room.top() + edge),
        point(room.right() - edge, room.bottom() - edge),
    );
    let right = inside.right() - (list.right() + gap);
    let left = list.left() - gap - inside.left();
    let below = inside.bottom() - (list.bottom() + gap);
    let above = list.top() - gap - inside.top();
    // Beside the list it stands level with its top; under or over it, level with its left.
    let at = if card.width <= right {
        point(list.right() + gap, list.top())
    } else if card.width <= left {
        point(list.left() - gap - card.width, list.top())
    } else if card.height <= below {
        point(list.left(), list.bottom() + gap)
    } else if card.height <= above {
        point(list.left(), list.top() - gap - card.height)
    } else if right >= left {
        point(list.right() + gap, list.top())
    } else {
        point(list.left() - gap - card.width, list.top())
    };
    // Kept inside: where it is too tall or too wide for its place, it slides along the list's side.
    point(
        at.x.min(inside.right() - card.width).max(inside.left()),
        at.y.min(inside.bottom() - card.height).max(inside.top()),
    )
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, Pixels, Point, point, px, size};

    use super::placed;

    fn at(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    /// A card 360 × 200 beside `list` in a window 1200 × 800, 4 px off the list and 8 off the edge.
    fn card_for(list: Bounds<Pixels>) -> Point<Pixels> {
        placed(
            list,
            size(px(360.), px(200.)),
            at(0., 0., 1200., 800.),
            px(4.),
            px(8.),
        )
    }

    #[test]
    fn the_card_stands_right_of_the_list_where_there_is_room() {
        assert_eq!(
            card_for(at(100., 300., 380., 240.)),
            point(px(484.), px(300.))
        );
    }

    #[test]
    fn near_the_windows_right_edge_the_card_goes_left_of_the_list() {
        // The list ends at 1180: no room right of it, room enough left.
        assert_eq!(
            card_for(at(800., 300., 380., 240.)),
            point(px(436.), px(300.))
        );
    }

    #[test]
    fn with_no_room_on_either_side_the_card_goes_below_the_list() {
        let narrow = placed(
            at(200., 100., 380., 240.),
            size(px(360.), px(200.)),
            at(0., 0., 700., 800.),
            px(4.),
            px(8.),
        );
        assert_eq!(narrow, point(px(200.), px(344.)));
    }

    #[test]
    fn a_card_too_tall_for_its_place_slides_up_to_stay_inside() {
        // Right of a list near the window's foot: its foot would pass 792.
        assert_eq!(
            card_for(at(100., 700., 380., 80.)),
            point(px(484.), px(592.))
        );
    }

    #[test]
    fn where_it_fits_nowhere_it_takes_the_roomier_side_inside_the_window() {
        let cramped = placed(
            at(100., 8., 380., 784.),
            size(px(500.), px(300.)),
            at(0., 0., 800., 800.),
            px(4.),
            px(8.),
        );
        // Right has 308 px, left 88: right, slid in so its 500 px end at 792.
        assert_eq!(cramped, point(px(292.), px(8.)));
    }
}
