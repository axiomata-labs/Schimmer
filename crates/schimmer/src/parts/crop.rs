//! A picture to crop: a frame over it says what is kept, what lies outside it dims; its corners and edges are taken
//! and dragged, the frame itself moves. Where the app asks for a shape (16 : 9, a square) the frame keeps it and only
//! its corners are taken.
//!
//! The frame is told in shares of the picture, 0 to 1 — the app crops the picture's pixels by them. A frame given
//! outside the picture, smaller than the least or off its shape shows kept inside them, and is told back so once it
//! moves: an app crops by what it is told. It is one stop for the Tab key: the arrows move the frame, with ⇧ ten
//! times as far; with ⌥ they move its lower right corner, so it grows and shrinks. A screen reader hears its name
//! and where the frame stands, in per cent of the picture.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{grown, words_scale};
use crate::formats::Formats;
use crate::ring::KeyedRing as _;
use crate::shell::{Palette, hold_still};

/// The least a frame keeps of the picture's width and height, of the whole.
const LEAST: f32 = 0.05;
/// How far an arrow moves the frame, of the whole, and how many times as far with ⇧.
const KEY_STEP: f32 = 0.01;
const BIG_STEP: f32 = 10.;
/// The side of a handle at a corner or an edge, px, and the room round it that also takes it.
const HANDLE: f32 = 12.;
const HANDLE_REACH: f32 = 8.;
const FULL_REACH: f32 = HANDLE + HANDLE_REACH * 2.;
/// The frame's line and the faint lines that cut it in thirds, px, how strongly those show, and into how many parts
/// they cut it each way.
const FRAME_LINE: f32 = 2.;
const THIRDS_LINE: f32 = 1.;
const THIRDS_OPACITY: f32 = 0.5;
const THIRDS: usize = 3;
/// How many handles' reach a frame must be wide and high before its edges get handles of their own between the
/// corners; and how much of a small frame's side a handle may take, so its middle still moves it.
const EDGE_ROOM: f32 = 3.;
const HANDLE_SHARE: f32 = 3.;
/// A share as a whole number of per cent.
const PER_CENT: f32 = 100.;

type Cropped = Rc<dyn Fn(Bounds<f32>, &mut Window, &mut App)>;

/// What a press takes: the frame to move, or one of its corners or edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grip {
    Move,
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

impl Grip {
    /// Which way it moves the frame's left or right edge (-1 the left, 1 the right, 0 neither), and its top or bottom.
    fn sides(self) -> (i8, i8) {
        match self {
            Grip::Move => (0, 0),
            Grip::North => (0, -1),
            Grip::South => (0, 1),
            Grip::East => (1, 0),
            Grip::West => (-1, 0),
            Grip::NorthEast => (1, -1),
            Grip::NorthWest => (-1, -1),
            Grip::SouthEast => (1, 1),
            Grip::SouthWest => (-1, 1),
        }
    }

    /// Where its handle stands on the frame, as shares of the frame's width and height.
    fn spot(self) -> (f32, f32) {
        let (across, down) = self.sides();
        (f32::from(across + 1) / 2., f32::from(down + 1) / 2.)
    }
}

/// The grips a frame has: all corners and edges, or only the corners where it keeps a shape.
fn grips(shaped: bool) -> &'static [Grip] {
    if shaped {
        &[
            Grip::NorthWest,
            Grip::NorthEast,
            Grip::SouthWest,
            Grip::SouthEast,
        ]
    } else {
        &[
            Grip::NorthWest,
            Grip::North,
            Grip::NorthEast,
            Grip::East,
            Grip::SouthEast,
            Grip::South,
            Grip::SouthWest,
            Grip::West,
        ]
    }
}

/// The colour of what is drawn over a picture — the frame, its lines, its handles: white, which a photograph's
/// colours leave in sight in either appearance, as a camera's frame is.
fn on_picture() -> Hsla {
    white()
}

/// `value` between `low` and `high`, without the panic of `f32::clamp` where rounding leaves `high` a hair below
/// `low`: then `low` wins.
fn limit(value: f32, low: f32, high: f32) -> f32 {
    value.min(high).max(low)
}

/// The least width a frame of `shape` (its width over its height, in shares) keeps, so that neither side is less than
/// `LEAST`.
fn least_width(shape: f32) -> f32 {
    LEAST.max(LEAST * shape)
}

/// `frame` inside the picture and at least `LEAST` either way, keeping `shape` (its width over its height, in
/// shares) where there is one. A frame that is no frame (not finite) is the whole picture.
fn kept(frame: Bounds<f32>, shape: Option<f32>) -> Bounds<f32> {
    let finite = [
        frame.origin.x,
        frame.origin.y,
        frame.size.width,
        frame.size.height,
    ]
    .iter()
    .all(|value| value.is_finite());
    let frame = if finite {
        frame
    } else {
        Bounds {
            origin: point(0., 0.),
            size: size(1., 1.),
        }
    };
    let (width, height) = match shape {
        Some(shape) => {
            // The width leads; as wide as the picture's width and height let a frame of that shape be.
            let width = limit(frame.size.width, least_width(shape), 1f32.min(shape));
            (width, width / shape)
        }
        None => (
            limit(frame.size.width, LEAST, 1.),
            limit(frame.size.height, LEAST, 1.),
        ),
    };
    Bounds {
        origin: point(
            limit(frame.origin.x, 0., 1. - width),
            limit(frame.origin.y, 0., 1. - height),
        ),
        size: size(width, height),
    }
}

/// `frame` after `grip` was dragged by `by` (shares of the picture): moved inside the picture, or its edges moved —
/// never past each other, never out of the picture, never smaller than `LEAST`. With a `shape`, a corner keeps it:
/// the drag counts as far as it goes along the frame's diagonal, so a pull straight down grows it too.
fn dragged(frame: Bounds<f32>, grip: Grip, by: Point<f32>, shape: Option<f32>) -> Bounds<f32> {
    let (left, top) = (frame.origin.x, frame.origin.y);
    let (right, bottom) = (left + frame.size.width, top + frame.size.height);
    if grip == Grip::Move {
        return kept(
            Bounds {
                origin: point(left + by.x, top + by.y),
                size: frame.size,
            },
            None,
        );
    }
    let (across, down) = grip.sides();
    if let Some(shape) = shape.filter(|_| across != 0 && down != 0) {
        // The drag along the diagonal (1, 1 / shape) from the anchor, outward counted positive: the width grows by it.
        let (out_x, out_y) = (f32::from(across) * by.x, f32::from(down) * by.y);
        let grown = (out_x + out_y / shape) / (1. + 1. / (shape * shape));
        let anchor_x = if across < 0 { right } else { left };
        let anchor_y = if down < 0 { bottom } else { top };
        let room_x = if across < 0 { anchor_x } else { 1. - anchor_x };
        let room_y = if down < 0 { anchor_y } else { 1. - anchor_y };
        let width = limit(
            frame.size.width + grown,
            least_width(shape),
            room_x.min(room_y * shape),
        );
        let height = width / shape;
        let x = if across < 0 {
            anchor_x - width
        } else {
            anchor_x
        };
        let y = if down < 0 {
            anchor_y - height
        } else {
            anchor_y
        };
        return Bounds {
            origin: point(x, y),
            size: size(width, height),
        };
    }
    // The edges that move, each between the far edge (less the least) and the picture's border.
    let moved = |near: f32, far: f32, way: i8, by: f32| -> f32 {
        if way < 0 {
            limit(near + by, 0., far - LEAST)
        } else {
            limit(near + by, far + LEAST, 1.)
        }
    };
    let (mut new_left, mut new_right) = (left, right);
    match across {
        -1 => new_left = moved(left, right, -1, by.x),
        1 => new_right = moved(right, left, 1, by.x),
        _ => {}
    }
    let (mut new_top, mut new_bottom) = (top, bottom);
    match down {
        -1 => new_top = moved(top, bottom, -1, by.y),
        1 => new_bottom = moved(bottom, top, 1, by.y),
        _ => {}
    }
    Bounds {
        origin: point(new_left, new_top),
        size: size(new_right - new_left, new_bottom - new_top),
    }
}

/// The move a key asks for: an arrow moves the frame, with ⌥ its lower right corner; ⇧ goes ten times as far. None
/// for another key, or one held with ⌘ or ⌃ — the app's.
fn keyed(key: &str, modifiers: &Modifiers) -> Option<(Grip, Point<f32>)> {
    if modifiers.platform || modifiers.control {
        return None;
    }
    let step = if modifiers.shift {
        KEY_STEP * BIG_STEP
    } else {
        KEY_STEP
    };
    let by = match key {
        "left" => point(-step, 0.),
        "right" => point(step, 0.),
        "up" => point(0., -step),
        "down" => point(0., step),
        _ => return None,
    };
    let grip = if modifiers.alt {
        Grip::SouthEast
    } else {
        Grip::Move
    };
    Some((grip, by))
}

/// Where a frame stands, as a screen reader hears it: its left and top, its width and height, in per cent.
fn spoken(frame: Bounds<f32>, formats: &Formats) -> String {
    let cent = |share: f32| formats.percent(f64::from((share * PER_CENT).round()), 0);
    format!(
        "{}, {}, {} × {}",
        cent(frame.origin.x),
        cent(frame.origin.y),
        cent(frame.size.width),
        cent(frame.size.height)
    )
}

/// What a crop keeps from frame to frame: where the picture was laid out, where a drag began and the frame then, the
/// frame it was last given, and the one it last asked for since — so keys faster than the app step on from there.
#[derive(Default)]
struct Held {
    at: Cell<Bounds<Pixels>>,
    start: Cell<Option<(Point<f32>, Bounds<f32>)>>,
    seen: Cell<Bounds<f32>>,
    asked: Cell<Option<Bounds<f32>>>,
}

impl Held {
    fn current(&self) -> Bounds<f32> {
        self.asked.get().unwrap_or(self.seen.get())
    }

    /// Where `position` stands on the picture, in shares of it.
    fn share_of(&self, position: Point<Pixels>) -> Point<f32> {
        let at = self.at.get();
        let width = f32::from(at.size.width).max(1.);
        let height = f32::from(at.size.height).max(1.);
        point(
            f32::from(position.x - at.origin.x) / width,
            f32::from(position.y - at.origin.y) / height,
        )
    }
}

/// What a drag of a crop carries: its own state and the grip taken, so only that crop answers its moves.
#[derive(Clone)]
struct Cropping(Rc<Held>, Grip);

impl Render for Cropping {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// A picture with a frame to crop it by.
#[derive(IntoElement)]
pub struct ImageCrop {
    id: ElementId,
    name: SharedString,
    picture: ImageSource,
    ratio: f32,
    frame: Bounds<f32>,
    shape: Option<f32>,
    on_change: Option<Cropped>,
}

impl ImageCrop {
    /// `picture`, named `name` for a screen reader ("Ausschnitt des Titelbilds"), `ratio` times as wide as it is high
    /// (its pixels' width over their height), with `frame` over it in shares of the picture.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        picture: impl Into<ImageSource>,
        ratio: f32,
        frame: Bounds<f32>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            picture: picture.into(),
            ratio: if ratio.is_finite() && ratio > 0. {
                ratio
            } else {
                1.
            },
            frame,
            shape: None,
            on_change: None,
        }
    }

    /// The frame keeps this shape: its width over its height in the picture's pixels (16 / 9, 1 for a square).
    pub fn shape(mut self, shape: f32) -> Self {
        self.shape = (shape.is_finite() && shape > 0.).then_some(shape);
        self
    }

    /// Called with the frame, in shares of the picture, as it is dragged or moved by the keys.
    pub fn on_change(
        mut self,
        change: impl Fn(Bounds<f32>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(change));
        self
    }
}

impl RenderOnce for ImageCrop {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        // The shape in shares of the picture: a frame square in pixels is narrower in shares of a wide picture.
        let shape = self.shape.map(|shape| shape / self.ratio);
        let frame = kept(self.frame, shape);
        let usable = self.on_change.is_some();
        let focus = super::focus_of(&self.id, window, cx).tab_stop(usable);
        let focused = usable && focus.is_focused(window);
        let held: Rc<Held> = window
            .use_keyed_state((self.id.clone(), "held"), cx, |_, _| {
                Rc::new(Held::default())
            })
            .read(cx)
            .clone();
        if held.seen.get() != frame {
            held.seen.set(frame);
            held.asked.set(None);
        }
        let ask = self.on_change.map(|change| {
            let held = held.clone();
            Rc::new(move |to: Bounds<f32>, window: &mut Window, cx: &mut App| {
                if to != held.current() {
                    held.asked.set(Some(to));
                    change(to, window, cx);
                }
            }) as Cropped
        });
        let on_picture = on_picture();
        let dim = palette.scrim;
        let (left, top) = (frame.origin.x, frame.origin.y);
        let (right, bottom) = (left + frame.size.width, top + frame.size.height);
        let shade = |element: Div| element.absolute().bg(dim);
        // What lies outside the frame, dimmed: above, below, and to either side between.
        let shades = [
            shade(div()).left_0().right_0().top_0().h(relative(top)),
            shade(div())
                .left_0()
                .right_0()
                .bottom_0()
                .h(relative(1. - bottom)),
            shade(div())
                .left_0()
                .top(relative(top))
                .h(relative(frame.size.height))
                .w(relative(left)),
            shade(div())
                .right_0()
                .top(relative(top))
                .h(relative(frame.size.height))
                .w(relative(1. - right)),
        ];
        let thirds = (1..THIRDS).flat_map(|third| {
            let at = relative(third as f32 / THIRDS as f32);
            [
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(at)
                    .w(grown(THIRDS_LINE)),
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(at)
                    .h(grown(THIRDS_LINE)),
            ]
            .map(|line| line.bg(on_picture.opacity(THIRDS_OPACITY)))
        });
        let measured = held.clone();
        let grip_at = |grip: Grip, element: Stateful<Div>| {
            let (press, ask) = (held.clone(), ask.clone());
            element.when_some(ask.filter(|_| usable), |element, _| {
                let focus = focus.clone();
                element
                    .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                        // The press is the crop's: it moves no window, and the crop takes the focus.
                        hold_still(cx);
                        cx.stop_propagation();
                        window.focus(&focus, cx);
                        press
                            .start
                            .set(Some((press.share_of(event.position), press.current())));
                    })
                    .on_drag(Cropping(held.clone(), grip), |dragged, _, _, cx| {
                        cx.new(|_| dragged.clone())
                    })
            })
        };
        let frame_box = grip_at(
            Grip::Move,
            div()
                .id((self.id.clone(), "frame"))
                .absolute()
                .left(relative(left))
                .top(relative(top))
                .w(relative(frame.size.width))
                .h(relative(frame.size.height))
                .border(grown(FRAME_LINE))
                .border_color(on_picture)
                .when(usable, |frame| frame.cursor_move())
                .children(thirds),
        );
        // A small frame's handles take less room, and its edges none, so its middle can still be taken to move it.
        let laid = held.at.get().size;
        // Measured in the window's pixels; the handles' reach is a length at the words' own size.
        let smaller_side = (f32::from(laid.width) * frame.size.width)
            .min(f32::from(laid.height) * frame.size.height)
            / words_scale(window);
        let measured_yet = laid.width > px(0.);
        let reach = if measured_yet {
            FULL_REACH.min(smaller_side / HANDLE_SHARE).max(HANDLE)
        } else {
            FULL_REACH
        };
        let corners_only =
            shape.is_some() || (measured_yet && smaller_side < FULL_REACH * EDGE_ROOM);
        let handles = grips(corners_only).iter().map(|&grip| {
            let (across, down) = grip.spot();
            grip_at(
                grip,
                div()
                    .id((self.id.clone(), SharedString::from(format!("{grip:?}"))))
                    .absolute()
                    .left(relative(left + frame.size.width * across))
                    .top(relative(top + frame.size.height * down))
                    .ml(grown(-reach / 2.))
                    .mt(grown(-reach / 2.))
                    .size(grown(reach))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(usable, |handle| handle.cursor_crosshair())
                    .child(
                        div()
                            .size(grown(HANDLE))
                            .rounded_full()
                            .bg(on_picture)
                            .shadow(palette.float_shadow()),
                    ),
            )
        });
        // The picture's room in its shape, not clipped: a handle at its edge stands half outside, whole.
        let surface = div()
            .relative()
            .w_full()
            .aspect_ratio(self.ratio)
            .child(
                img(self.picture)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            )
            .child(
                canvas(
                    move |bounds, _, _| measured.at.set(bounds),
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .children(shades)
            .child(frame_box)
            .when(usable, |surface| surface.children(handles));
        let (drag_held, key_held, keys, drag_ask) = (held.clone(), held.clone(), ask.clone(), ask);
        let press_focus = focus.clone();
        div()
            .id(self.id)
            .w_full()
            // Room for the half of a handle that stands outside the picture.
            .p(grown(FULL_REACH / 2.))
            .role(Role::Group)
            .aria_label(self.name)
            .aria_description(spoken(frame, &crate::formats::current()))
            .when(usable, |crop| {
                crop.track_focus(&focus)
                    // A press beside the frame is the crop's too: it moves no window, and the crop takes the focus.
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        hold_still(cx);
                        cx.stop_propagation();
                        window.focus(&press_focus, cx);
                    })
                    .on_drag_move::<Cropping>(move |event, window, cx| {
                        let Cropping(dragging, grip) = event.drag(cx).clone();
                        if !Rc::ptr_eq(&dragging, &drag_held) {
                            return;
                        }
                        let Some((from, frame)) = dragging.start.get() else {
                            return;
                        };
                        let now = dragging.share_of(event.event.position);
                        if let Some(ask) = &drag_ask {
                            ask(dragged(frame, grip, now - from, shape), window, cx);
                        }
                    })
                    .on_key_down(move |event, window, cx| {
                        let Some((grip, by)) =
                            keyed(event.keystroke.key.as_str(), &event.keystroke.modifiers)
                        else {
                            return;
                        };
                        cx.stop_propagation();
                        if let Some(ask) = &keys {
                            ask(dragged(key_held.current(), grip, by, shape), window, cx);
                        }
                    })
            })
            .child(surface)
            .keyed_ring(focused, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, Modifiers, point, size};

    use super::{BIG_STEP, Grip, KEY_STEP, LEAST, dragged, kept, keyed, spoken};
    use crate::formats::Formats;

    fn frame(x: f32, y: f32, width: f32, height: f32) -> Bounds<f32> {
        Bounds {
            origin: point(x, y),
            size: size(width, height),
        }
    }

    fn near(a: Bounds<f32>, b: Bounds<f32>) -> bool {
        let close = |x: f32, y: f32| (x - y).abs() < 1e-4;
        close(a.origin.x, b.origin.x)
            && close(a.origin.y, b.origin.y)
            && close(a.size.width, b.size.width)
            && close(a.size.height, b.size.height)
    }

    #[test]
    fn the_frame_moves_inside_the_picture_only() {
        let start = frame(0.2, 0.2, 0.5, 0.5);
        assert!(near(
            dragged(start, Grip::Move, point(0.1, -0.1), None),
            frame(0.3, 0.1, 0.5, 0.5)
        ));
        assert!(near(
            dragged(start, Grip::Move, point(0.9, 0.9), None),
            frame(0.5, 0.5, 0.5, 0.5)
        ));
    }

    #[test]
    fn an_edge_moves_alone_and_never_past_the_other_or_the_border() {
        let start = frame(0.2, 0.2, 0.5, 0.5);
        assert!(near(
            dragged(start, Grip::East, point(0.1, 0.3), None),
            frame(0.2, 0.2, 0.6, 0.5)
        ));
        assert!(near(
            dragged(start, Grip::West, point(-0.5, 0.), None),
            frame(0., 0.2, 0.7, 0.5)
        ));
        let squeezed = dragged(start, Grip::North, point(0., 0.9), None);
        assert!(near(squeezed, frame(0.2, 0.7 - LEAST, 0.5, LEAST)));
    }

    #[test]
    fn a_corner_of_a_shaped_frame_keeps_the_shape_within_the_picture() {
        let start = frame(0.1, 0.1, 0.4, 0.2);
        // Twice as wide as high, in shares: a drag across counts as far as it goes along the diagonal (2, 1).
        let grown = dragged(start, Grip::SouthEast, point(0.2, 0.), Some(2.));
        assert!(near(grown, frame(0.1, 0.1, 0.56, 0.28)), "{grown:?}");
        // At the right the width runs out of room: the height follows it.
        let stopped = dragged(start, Grip::SouthEast, point(0.9, 0.9), Some(2.));
        assert!(near(stopped, frame(0.1, 0.1, 0.9, 0.45)));
        // The anchor stays where it is when the upper left corner is taken.
        let pulled = dragged(start, Grip::NorthWest, point(-0.1, 0.), Some(2.));
        assert!(near(pulled, frame(0.02, 0.06, 0.48, 0.24)), "{pulled:?}");
    }

    #[test]
    fn a_drag_at_the_least_never_panics_where_rounding_leaves_no_room() {
        // A frame a hair below the least in the corner of a picture, as a square on a 3 : 2 picture leaves it.
        let start = frame(0., 0.925, 0.049_999_993, 0.074_999_99);
        let shape = Some(2. / 3.);
        for grip in [
            Grip::NorthWest,
            Grip::SouthEast,
            Grip::NorthEast,
            Grip::SouthWest,
        ] {
            let after = dragged(start, grip, point(0.076, 0.12), shape);
            assert!(after.size.width.is_finite() && after.size.height.is_finite());
        }
        let free = dragged(start, Grip::West, point(0.076, 0.), None);
        assert!(free.size.width >= 0.);
        assert!(near(
            kept(frame(f32::NAN, 0., 0.5, 0.5), None),
            frame(0., 0., 1., 1.)
        ));
    }

    #[test]
    fn a_pull_straight_down_grows_a_shaped_frame_too() {
        let start = frame(0.1, 0.1, 0.4, 0.2);
        let down = dragged(start, Grip::SouthEast, point(0., 0.1), Some(2.));
        assert!(down.size.width > 0.4, "{down:?}");
        assert!((down.size.width / down.size.height - 2.).abs() < 1e-4);
    }

    #[test]
    fn a_frame_given_keeps_inside_its_least_and_its_shape() {
        assert!(near(
            kept(frame(0.9, 0.9, 0.5, 0.5), None),
            frame(0.5, 0.5, 0.5, 0.5)
        ));
        assert!(near(
            kept(frame(0., 0., 0.01, 0.01), None),
            frame(0., 0., LEAST, LEAST)
        ));
        assert!(near(
            kept(frame(0., 0., 0.8, 0.8), Some(2.)),
            frame(0., 0., 0.8, 0.4)
        ));
    }

    #[test]
    fn the_arrows_move_and_with_option_they_grow() {
        let plain = Modifiers::none();
        assert_eq!(keyed("left", &plain), Some((Grip::Move, point(-0.01, 0.))));
        let shift = Modifiers {
            shift: true,
            ..Modifiers::none()
        };
        assert_eq!(
            keyed("down", &shift),
            Some((Grip::Move, point(0., KEY_STEP * BIG_STEP)))
        );
        let alt = Modifiers {
            alt: true,
            ..Modifiers::none()
        };
        assert_eq!(
            keyed("right", &alt),
            Some((Grip::SouthEast, point(0.01, 0.)))
        );
        let command = Modifiers {
            platform: true,
            ..Modifiers::none()
        };
        assert_eq!(keyed("right", &command), None);
        assert_eq!(keyed("a", &plain), None);
    }

    #[test]
    fn a_screen_reader_hears_the_frame_in_per_cent() {
        assert_eq!(
            spoken(frame(0.1, 0.25, 0.5, 0.333), &Formats::of_locale("de-DE")),
            "10\u{a0}%, 25\u{a0}%, 50\u{a0}% × 33\u{a0}%"
        );
    }
}
