//! How the picture is seen in the room: from its pixels to the window's and back, and the marks painted there.

use std::rc::Rc;

use gpui_kit::*;
use resvg::tiny_skia::{self, PathSegment};

use super::outline::Outline;
use super::stage::Drawn;
use crate::parts::light_box::Fitting;
use crate::parts::plane::PlaneView;

/// The crosshair: how far its arms reach from the middle, where they begin, how thick they are, and the dark rim that
/// lets them be seen on a light picture, px.
const CROSS_REACH: f32 = 14.;
const CROSS_OPEN: f32 = 4.;
const CROSS_LINE: f32 = 2.;
const CROSS_RIM: f32 = 1.;
/// How far the crosshair stays from the edge of what is seen, px.
const CROSS_ROOM: f32 = 24.;

/// How the picture is seen: between its pixels and the window's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sight {
    pub(super) fitting: Fitting,
    pub(super) view: PlaneView,
    /// The screen's pixels on one of the window's: a picture at 100 % shows one of its own on each.
    pub(super) scale: f32,
    /// Where the room begins.
    pub(super) origin: Point<Pixels>,
}

impl Sight {
    /// The picture's size in pixels.
    pub(super) fn picture(&self) -> Size<f32> {
        self.fitting.picture.map(|side| side * self.scale)
    }

    pub(super) fn to_picture(self, at: Point<Pixels>) -> Point<f32> {
        self.view
            .to_plane(at - self.origin)
            .map(|at| at * self.scale)
    }

    pub(super) fn to_window(self, at: Point<f32>) -> Point<Pixels> {
        self.origin + self.view.to_screen(at.map(|at| at / self.scale))
    }

    /// How many of the picture's pixels lie on `length` of the window's.
    pub(super) fn pixels(&self, length: f32) -> f32 {
        length * self.scale / self.view.zoom
    }

    /// Where the picture stands in the window.
    pub(super) fn place(&self) -> Bounds<Pixels> {
        let place = self.fitting.place(self.view);
        Bounds::new(self.origin + place.origin, place.size)
    }

    /// The view that has the picture's place `at` in sight, not nearer than [`CROSS_ROOM`] to the edge of the frame.
    pub(super) fn reaching(&self, at: Point<f32>) -> PlaneView {
        let seen = self.to_window(at) - self.origin;
        let frame = self.fitting.frame;
        let along = |at: Pixels, start: f32, length: f32| {
            let (at, room) = (f32::from(at), CROSS_ROOM.min(length / 2.));
            px(at.clamp(start + room, start + length - room) - at)
        };
        self.fitting.settled(self.view.moved(point(
            along(seen.x, frame.origin.x, frame.size.width),
            along(seen.y, frame.origin.y, frame.size.height),
        )))
    }
}

/// `colour` for the window.
pub(super) fn on_screen([red, green, blue]: [u8; 3]) -> Rgba {
    let share = |part: u8| f32::from(part) / f32::from(u8::MAX);
    Rgba {
        r: share(red),
        g: share(green),
        b: share(blue),
        a: 1.,
    }
}

/// What the window paints of a mark: kept while the picture stays where it is, for a picture is painted anew with
/// every move of the pointer, and a long line has thousands of places.
pub(super) struct Seen {
    /// Where the picture stood, and how large it was.
    place: Bounds<Pixels>,
    outline: Rc<Outline>,
    paths: Vec<(Path, Rgba)>,
}

/// Paints `drawn` as it is seen: the outlines the picture's pixels are painted by.
pub(super) fn paint(drawn: &Drawn, sight: Sight, window: &mut Window) {
    let outline = drawn.outline(sight.picture());
    let place = sight.place();
    let mut kept = drawn.seen.borrow_mut();
    let seen = match kept.take() {
        Some(seen) if seen.place == place && Rc::ptr_eq(&seen.outline, &outline) => seen,
        _ => {
            let colour = drawn.mark.colour;
            let paths = [(&outline.rim, colour.rim()), (&outline.ink, colour.ink())]
                .into_iter()
                .flat_map(|(paths, colour)| {
                    let paths = paths.iter().filter_map(move |path| as_seen(path, sight));
                    paths.map(move |path| (path, on_screen(colour)))
                })
                .collect();
            Seen {
                place,
                outline,
                paths,
            }
        }
    };
    for (path, colour) in &seen.paths {
        window.paint_path(path.clone(), *colour);
    }
    *kept = Some(seen);
}

/// `path` of the picture as it is seen.
fn as_seen(path: &tiny_skia::Path, sight: Sight) -> Option<Path> {
    let at = |at: tiny_skia::Point| sight.to_window(point(at.x, at.y));
    // Every contour counts, as in the picture: a line that crosses itself has no holes.
    let mut builder = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions {
        fill_rule: FillRule::NonZero,
    }));
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(to) => builder.move_to(at(to)),
            PathSegment::LineTo(to) => builder.line_to(at(to)),
            PathSegment::QuadTo(by, to) => builder.curve_to(at(to), at(by)),
            PathSegment::CubicTo(one, other, to) => {
                builder.cubic_bezier_to(at(to), at(one), at(other));
            }
            PathSegment::Close => builder.close(),
        }
    }
    builder.build().ok()
}

/// Paints the crosshair with its middle `at`: open there, light in a dark rim.
pub(super) fn paint_cross(at: Point<Pixels>, window: &mut Window) {
    let arm = |x: f32, y: f32, wider: f32| {
        let (reach, half) = (CROSS_REACH - CROSS_OPEN, CROSS_LINE / 2.);
        let from = CROSS_OPEN + reach / 2.;
        let (across, along) = (
            if x == 0. { half } else { reach / 2. } + wider,
            if y == 0. { half } else { reach / 2. } + wider,
        );
        Bounds::new(
            at + point(px(x * from - across), px(y * from - along)),
            size(px(across * 2.), px(along * 2.)),
        )
    };
    for (colour, wider) in [(black(), CROSS_RIM), (white(), 0.)] {
        for (x, y) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.)] {
            window.paint_quad(fill(arm(x, y, wider), colour));
        }
    }
}
