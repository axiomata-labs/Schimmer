//! The marker of a chosen option — in a choice, tabs, a menu — that glides to the next one like a drop: the edge
//! ahead sets off quickly, the edge behind follows, so it stretches on its way and gathers itself again at rest.
//!
//! The options note where they stand while they are laid out ([`Spots::note`]); the marker is painted after that, in
//! the same frame ([`Spots::marker`]) — it never lags a frame behind a layout that moved.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::*;

/// The spring of the edge ahead: quick, a little past its place and back.
const LEAD: SpringConfig = SpringConfig::new(420., 32., 1.);
/// The spring of the edge behind: slower, without a swing.
const TRAIL: SpringConfig = SpringConfig::new(190., 25., 1.);
/// An edge this near its place (px) and this slow (px/s) has arrived.
const NEAR: f32 = 0.3;
const SLOW: f32 = 4.0;
/// How long the marker may grow on its way, as a multiple of its size at rest.
const STRETCH: f32 = 1.8;
/// The longest step taken at once: a frame that came late does not throw the marker.
const MAX_STEP: Duration = Duration::from_millis(34);

/// The way a marker travels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Left and right: a choice of a few options side by side.
    Across,
    /// Up and down: the items of a menu.
    Down,
}

/// The two edges of the marker on its way, relative to the control.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Edges2 {
    near: SpringState,
    far: SpringState,
}

/// Where the edges are and where they go.
#[derive(Debug, Default)]
struct Glide {
    edges: Edges2,
    /// The option the marker stood at or set off to last.
    chosen: Option<usize>,
    /// Whether the edges are on their way; at rest they follow the layout at once.
    moving: bool,
    /// Whether the last travel went towards larger coordinates: the far edge leads then.
    forward: bool,
    stepped: Option<Instant>,
}

impl Glide {
    /// The edges `now`, on their way to `near`..`far` of option `chosen`; `still` takes them there at once.
    fn step(
        &mut self,
        chosen: usize,
        near: f32,
        far: f32,
        now: Instant,
        still: bool,
    ) -> (f32, f32) {
        let at = |position: f32| SpringState {
            position,
            velocity: 0.,
        };
        let first = self.chosen.is_none();
        if self.chosen != Some(chosen) {
            self.forward = near > self.edges.near.position;
            self.chosen = Some(chosen);
            self.moving = !first && !still;
            self.stepped = Some(now);
        }
        // Less motion asked for on the way: it is there at once, too.
        if still {
            self.moving = false;
        }
        if !self.moving {
            self.edges = Edges2 {
                near: at(near),
                far: at(far),
            };
            return (near, far);
        }
        let elapsed = self
            .stepped
            .map_or(Duration::ZERO, |last| now.saturating_duration_since(last))
            .min(MAX_STEP)
            .as_secs_f32();
        self.stepped = Some(now);
        let (near_spring, far_spring) = if self.forward {
            (TRAIL, LEAD)
        } else {
            (LEAD, TRAIL)
        };
        self.edges.near = near_spring.step(self.edges.near, near, elapsed);
        self.edges.far = far_spring.step(self.edges.far, far, elapsed);
        let arrived = |edge: SpringState, target: f32| {
            (edge.position - target).abs() < NEAR && edge.velocity.abs() < SLOW
        };
        if arrived(self.edges.near, near) && arrived(self.edges.far, far) {
            self.moving = false;
            self.edges = Edges2 {
                near: at(near),
                far: at(far),
            };
        }
        // However the springs swing, the marker keeps a body — its edges never cross — and stays a drop: on a long
        // way the edge behind is pulled along, so it never grows into a bar ([`STRETCH`]).
        let (mut low, mut high) = (
            self.edges.near.position.min(self.edges.far.position - 1.0),
            self.edges.far.position,
        );
        let longest = (far - near) * STRETCH;
        if high - low > longest {
            if self.forward {
                low = high - longest;
            } else {
                high = low + longest;
            }
        }
        (low, high)
    }
}

/// What a control keeps from frame to frame.
#[derive(Default)]
struct State {
    /// Where each option stood when it was last laid out.
    spots: Vec<Option<Bounds<Pixels>>>,
    glide: Glide,
}

/// The places of a control's options, and its marker.
#[derive(Clone)]
pub struct Spots(Rc<RefCell<State>>);

impl Spots {
    /// The spots of the control `id`, kept from frame to frame.
    pub fn keyed(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Self {
        let kept = window.use_keyed_state(id.into(), cx, |_, _| Spots(Rc::default()));
        kept.read(cx).clone()
    }

    /// An invisible child for option `index`: it fills the option (which must be `relative`) and notes where it
    /// stands.
    pub fn note(&self, index: usize) -> impl IntoElement {
        let state = Rc::clone(&self.0);
        canvas(
            move |bounds, _, _| {
                let mut state = state.borrow_mut();
                if state.spots.len() <= index {
                    state.spots.resize(index + 1, None);
                }
                state.spots[index] = Some(bounds);
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// The marker at option `chosen`, a flat `colour` with corners of `radius` (which grows with the words where it is
    /// [`grown`](super::grown)). It takes no room in the control and
    /// comes before the options, so it is painted under them.
    pub fn marker(
        &self,
        chosen: usize,
        way: Way,
        colour: Hsla,
        radius: impl Into<AbsoluteLength>,
    ) -> impl IntoElement {
        let radius = radius.into();
        let state = Rc::clone(&self.0);
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                let mut state = state.borrow_mut();
                let Some(spot) = state.spots.get(chosen).copied().flatten() else {
                    return;
                };
                let origin = bounds.origin;
                let (near, far) = match way {
                    Way::Across => (
                        f32::from(spot.left() - origin.x),
                        f32::from(spot.right() - origin.x),
                    ),
                    Way::Down => (
                        f32::from(spot.top() - origin.y),
                        f32::from(spot.bottom() - origin.y),
                    ),
                };
                let now = cx.background_executor().now();
                let (near, far) = state.glide.step(chosen, near, far, now, cx.reduce_motion());
                if state.glide.moving {
                    window.request_animation_frame();
                }
                let drawn = match way {
                    Way::Across => Bounds::from_corners(
                        point(origin.x + px(near), spot.top()),
                        point(origin.x + px(far), spot.bottom()),
                    ),
                    Way::Down => Bounds::from_corners(
                        point(spot.left(), origin.y + px(near)),
                        point(spot.right(), origin.y + px(far)),
                    ),
                };
                window.paint_quad(
                    fill(drawn, colour).corner_radii(radius.to_pixels(window.rem_size())),
                );
            },
        )
        // Without a size and without a side it holds to: it stands where the first option does. GPUI counts every
        // child of a scroller as something to scroll to and adds the scroller's padding, so a marker that filled the
        // control let a list that fits scroll by its padding.
        .absolute()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use gpui_kit::{
        AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
        ScrollDelta, ScrollEvent, StatefulInteractiveElement as _, Styled as _, TestAppContext,
        VisualTestContext, Window, WindowOptions, div, point, px, red,
    };

    use super::{Glide, Spots, Way};
    use crate::testing::Opened as _;

    /// A row and a column that scroll, with room round their options, which fit.
    struct Lists;

    impl Render for Lists {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let list = |name: &'static str, option: &'static str, way| {
                let spots = Spots::keyed(name, window, cx);
                div()
                    .id(name)
                    .flex()
                    .size(px(200.))
                    .p(px(10.))
                    .child(spots.marker(0, way, red(), px(0.)))
                    .child(
                        div()
                            .debug_selector(move || option.into())
                            .relative()
                            .size(px(50.))
                            .child(spots.note(0)),
                    )
            };
            let [across, down] = [
                ("across", "option-across", Way::Across),
                ("down", "option-down", Way::Down),
            ]
            .map({
                let mut list = list;
                move |(name, option, way)| list(name, option, way)
            });
            div()
                .child(across.overflow_x_scroll())
                .child(down.flex_col().overflow_y_scroll())
        }
    }

    #[gpui_kit::test]
    fn a_list_that_fits_does_not_scroll_for_its_marker(cx: &mut TestAppContext) {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Lists))
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        for option in ["option-across", "option-down"] {
            let before = visual.debug_bounds(option).expect("it is drawn");
            visual.simulate_event(ScrollEvent {
                position: before.center(),
                delta: ScrollDelta::Pixels(point(px(-50.), px(-50.))),
                ..ScrollEvent::default()
            });
            visual.update(|window, _| window.refresh());
            visual.run_until_parked();
            assert_eq!(visual.debug_bounds(option), Some(before), "{option}");
        }
    }

    fn frames(
        glide: &mut Glide,
        chosen: usize,
        near: f32,
        far: f32,
        start: Instant,
        count: u32,
    ) -> Vec<(f32, f32)> {
        (0..count)
            .map(|n| {
                glide.step(
                    chosen,
                    near,
                    far,
                    start + Duration::from_millis(16) * n,
                    false,
                )
            })
            .collect()
    }

    #[test]
    fn the_first_place_is_taken_at_once() {
        let mut glide = Glide::default();
        assert_eq!(glide.step(2, 40., 80., Instant::now(), false), (40., 80.));
        assert!(!glide.moving);
    }

    #[test]
    fn on_its_way_the_marker_stretches_and_arrives_whole() {
        let mut glide = Glide::default();
        let start = Instant::now();
        glide.step(0, 0., 40., start, false);
        let way = frames(&mut glide, 1, 100., 140., start, 120);
        let longest = way
            .iter()
            .map(|(near, far)| far - near)
            .fold(0.0_f32, f32::max);
        assert!(
            longest > 50. && longest <= 40. * super::STRETCH + 0.01,
            "it stretches on its way, but stays a drop: it was {longest} at its longest"
        );
        assert_eq!(way.last(), Some(&(100., 140.)));
        assert!(!glide.moving);
    }

    #[test]
    fn going_back_the_other_edge_leads() {
        let mut glide = Glide::default();
        let start = Instant::now();
        glide.step(1, 100., 140., start, false);
        let way = frames(&mut glide, 0, 0., 40., start, 8);
        let (near, far) = way[7];
        assert!(
            100. - near > 140. - far,
            "the near edge is ahead on the way back"
        );
    }

    #[test]
    fn at_rest_it_follows_a_layout_that_moved_without_a_swing() {
        let mut glide = Glide::default();
        let start = Instant::now();
        glide.step(1, 100., 140., start, false);
        assert_eq!(glide.step(1, 130., 170., start, false), (130., 170.));
        assert!(!glide.moving);
    }

    #[test]
    fn with_reduced_motion_it_is_there_at_once() {
        let mut glide = Glide::default();
        let start = Instant::now();
        glide.step(0, 0., 40., start, true);
        assert_eq!(glide.step(1, 100., 140., start, true), (100., 140.));
        assert!(!glide.moving);
    }

    #[test]
    fn with_reduced_motion_asked_for_on_its_way_it_arrives_at_once() {
        let mut glide = Glide::default();
        let start = Instant::now();
        glide.step(0, 0., 40., start, false);
        frames(&mut glide, 1, 100., 140., start, 2);
        assert!(glide.moving);
        let later = start + Duration::from_millis(40);
        assert_eq!(glide.step(1, 100., 140., later, true), (100., 140.));
        assert!(!glide.moving);
    }

    #[test]
    fn its_edges_never_cross() {
        let mut glide = Glide::default();
        let start = Instant::now();
        glide.step(0, 0., 10., start, false);
        for (near, far) in frames(&mut glide, 1, 300., 310., start, 120) {
            assert!(far > near);
        }
    }
}
