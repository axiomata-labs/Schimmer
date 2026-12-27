//! A mark's outlines in the picture's pixels: what is filled with its rim's colour, then with its own. The window
//! paints them as the picture does, so both show the same; every width comes from the picture's size.

use gpui_kit::{Point, Size, point};
use resvg::tiny_skia::{LineCap, LineJoin, Path, PathBuilder, Rect, Stroke, Transform};

use super::letters::{self, letters};
use super::marks::MarkShape;

/// How many times a line's width goes into the picture's middle side — the root of its area, so a long narrow picture
/// has no thicker lines than a square one —, and the least width, pixels.
const LINE_SHARE: f32 = 190.;
const LINE_LEAST: f32 = 2.5;
/// The rim on each side of a line, of its width, and at least, pixels.
const RIM_SHARE: f32 = 0.25;
const RIM_LEAST: f32 = 1.;
/// How many times the size of the words goes into that side, and the least, pixels.
const WORDS_SHARE: f32 = 32.;
const WORDS_LEAST: f32 = 14.;
/// Where the words' baseline lies under their top, and how high their line is, of their size.
const BASELINE: f32 = 0.97;
const WORDS_LINE: f32 = 1.25;
/// An arrow's head: its length and half its width, of the line's width; no longer than so much of the whole arrow.
const HEAD_LENGTH: f32 = 4.6;
const HEAD_HALF: f32 = 2.1;
const HEAD_MOST: f32 = 0.7;
/// How far from the point the shaft ends, of the head's length: its round end stays within the head.
const SHAFT_END: f32 = 0.6;
/// A line shorter than this is a dot, of its width.
const DOT: f32 = 0.05;
/// How finely curves are cut for a picture seen this many times as near.
const FINE: f32 = 4.;

/// How large what is drawn on a picture is, pixels of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sizes {
    pub(super) line: f32,
    pub(super) rim: f32,
    pub(super) words: f32,
}

impl Sizes {
    /// The sizes on a `picture`.
    pub(super) fn of(picture: Size<f32>) -> Self {
        let side = (picture.width * picture.height).max(0.).sqrt();
        let line = (side / LINE_SHARE).max(LINE_LEAST);
        Self {
            line,
            rim: (line * RIM_SHARE).max(RIM_LEAST),
            words: (side / WORDS_SHARE).max(WORDS_LEAST),
        }
    }

    /// How high a line of words is.
    pub(super) fn words_line(&self) -> f32 {
        self.words * WORDS_LINE
    }
}

/// The outlines of a mark, each filled whole.
pub(super) struct Outline {
    /// What wears the colour of the rim, painted first.
    pub(super) rim: Vec<Path>,
    /// What wears the mark's own.
    pub(super) ink: Vec<Path>,
    /// Whether letters are missing until the system's typefaces are read ([`letters::read_system`]).
    pub(super) waits: bool,
}

impl Outline {
    /// The outlines of `shape` on a `picture`.
    pub(super) fn of(shape: &MarkShape, picture: Size<f32>) -> Self {
        let sizes = Sizes::of(picture);
        match shape {
            MarkShape::Line(places) => Self::lines(line(places, sizes.line), sizes),
            MarkShape::Arrow { from, to } => Self::arrow(*from, *to, sizes),
            MarkShape::Rectangle { from, to } => {
                Self::lines(Shaped::Along(rectangle(*from, *to)), sizes)
            }
            MarkShape::Words { at, words } => Self::words(*at, words, picture, sizes),
        }
    }

    /// What it reaches.
    pub(super) fn bounds(&self) -> Option<Rect> {
        self.rim
            .iter()
            .chain(&self.ink)
            .map(Path::bounds)
            .reduce(|all, next| all.join(&next).unwrap_or(all))
    }

    fn lines(shaped: Shaped, sizes: Sizes) -> Self {
        let wide = |wider: f32| -> Vec<Path> {
            match &shaped {
                Shaped::Along(path) => path
                    .as_ref()
                    .and_then(|path| stroked(path, sizes.line + 2. * wider)),
                Shaped::Dot(at) => PathBuilder::from_circle(at.x, at.y, sizes.line / 2. + wider),
            }
            .into_iter()
            .collect()
        };
        Self {
            rim: wide(sizes.rim),
            ink: wide(0.),
            waits: false,
        }
    }

    fn arrow(from: Point<f32>, to: Point<f32>, sizes: Sizes) -> Self {
        let along = to - from;
        let length = along.x.hypot(along.y);
        if !length.is_finite() || length <= f32::EPSILON {
            return Self::lines(Shaped::Along(None), sizes);
        }
        let way = point(along.x / length, along.y / length);
        let head = (sizes.line * HEAD_LENGTH).min(length * HEAD_MOST);
        let half = head * HEAD_HALF / HEAD_LENGTH;
        let back = |by: f32, aside: f32| {
            point(
                to.x - way.x * by - way.y * aside,
                to.y - way.y * by + way.x * aside,
            )
        };
        let shaft = path(&[from, back(head * SHAFT_END, 0.)], false);
        let mut both = Self::lines(Shaped::Along(shaft), sizes);
        if let Some(head) = path(&[to, back(head, half), back(head, -half)], true) {
            both.rim.extend(stroked(&head, 2. * sizes.rim));
            both.ink.push(head);
        }
        both
    }

    fn words(at: Point<f32>, words: &str, picture: Size<f32>, sizes: Sizes) -> Self {
        let letters::Letters { paths, waits } = letters(words, sizes.words);
        let right = paths
            .iter()
            .map(|path| path.bounds().right())
            .fold(0., f32::max);
        // As far left and up as it takes to stay in the picture with their rim, but never out at the other side.
        let within =
            |at: f32, length: f32, room: f32| at.min(room - length - sizes.rim).max(sizes.rim);
        let (left, top) = (
            within(at.x, right, picture.width),
            within(at.y, sizes.words_line(), picture.height),
        );
        let moved = Transform::from_translate(left, top + sizes.words * BASELINE);
        let ink: Vec<Path> = paths
            .into_iter()
            .filter_map(|path| path.transform(moved))
            .collect();
        Self {
            rim: ink
                .iter()
                .filter_map(|path| stroked(path, 2. * sizes.rim))
                .collect(),
            ink,
            waits,
        }
    }
}

/// What a line is drawn round.
enum Shaped {
    /// The way it goes; none where it goes nowhere.
    Along(Option<Path>),
    Dot(Point<f32>),
}

/// The way of a line drawn by hand through `places`: smooth, each corner rounded towards the middle of its sides.
fn line(places: &[Point<f32>], width: f32) -> Shaped {
    let places: Vec<Point<f32>> = places
        .iter()
        .copied()
        .filter(|at| at.x.is_finite() && at.y.is_finite())
        .collect();
    let Some((&first, rest)) = places.split_first() else {
        return Shaped::Along(None);
    };
    let far = |at: &Point<f32>| (at.x - first.x).hypot(at.y - first.y) > width * DOT;
    if !rest.iter().any(far) {
        return Shaped::Dot(first);
    }
    let mut builder = PathBuilder::new();
    builder.move_to(first.x, first.y);
    for sides in rest.windows(2) {
        let (corner, next) = (sides[0], sides[1]);
        builder.quad_to(
            corner.x,
            corner.y,
            corner.x.midpoint(next.x),
            corner.y.midpoint(next.y),
        );
    }
    if let Some(last) = rest.last() {
        builder.line_to(last.x, last.y);
    }
    Shaped::Along(builder.finish())
}

fn rectangle(from: Point<f32>, to: Point<f32>) -> Option<Path> {
    path(&[from, point(to.x, from.y), to, point(from.x, to.y)], true)
}

/// The way straight from each of `places` to the next, and back to the first where it is `closed`.
fn path(places: &[Point<f32>], closed: bool) -> Option<Path> {
    let (first, rest) = places.split_first()?;
    let mut builder = PathBuilder::new();
    builder.move_to(first.x, first.y);
    for at in rest {
        builder.line_to(at.x, at.y);
    }
    if closed {
        builder.close();
    }
    // None where a place is no number.
    builder.finish()
}

/// The outline of a line `width` wide along `path`, round at its ends and corners.
fn stroked(path: &Path, width: f32) -> Option<Path> {
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    path.stroke(&stroke, FINE)
}

#[cfg(test)]
mod tests {
    use gpui_kit::{point, size};

    use super::{LINE_LEAST, Outline, Sizes, WORDS_LEAST};
    use crate::parts::markup::marks::MarkShape;

    #[test]
    fn a_line_is_as_wide_as_the_picture_asks_for() {
        let shot = Sizes::of(size(1440., 900.));
        assert!((5. ..7.).contains(&shot.line), "{shot:?}");
        assert!((30. ..40.).contains(&shot.words), "{shot:?}");
        let twice = Sizes::of(size(2880., 1800.));
        assert!((twice.line / shot.line - 2.).abs() < 0.01, "twice as large");
        let page = Sizes::of(size(800., 6000.));
        assert!(page.line < 800. / 60., "a long page has no beams: {page:?}");
        let small = Sizes::of(size(40., 30.));
        assert_eq!((small.line, small.words), (LINE_LEAST, WORDS_LEAST));
    }

    #[test]
    fn the_rim_reaches_round_the_whole_mark() {
        let picture = size(1000., 800.);
        let rim = Sizes::of(picture).rim;
        for shape in [
            MarkShape::Line(vec![point(100., 100.), point(200., 180.), point(300., 90.)]),
            MarkShape::Arrow {
                from: point(100., 100.),
                to: point(300., 200.),
            },
            MarkShape::Rectangle {
                from: point(100., 100.),
                to: point(300., 200.),
            },
            MarkShape::Words {
                at: point(100., 100.),
                words: "Hier".into(),
            },
        ] {
            let outline = Outline::of(&shape, picture);
            let reach = |paths: &[resvg::tiny_skia::Path]| {
                paths
                    .iter()
                    .map(|path| path.bounds().left())
                    .fold(f32::MAX, f32::min)
            };
            let left = reach(&outline.ink) - reach(&outline.rim);
            assert!((left - rim).abs() < rim / 2., "{shape:?}: {left} for {rim}");
        }
    }

    #[test]
    fn an_arrow_without_a_way_is_nothing_and_a_short_one_is_mostly_head() {
        let picture = size(1000., 800.);
        let arrow = |to| {
            Outline::of(
                &MarkShape::Arrow {
                    from: point(100., 100.),
                    to,
                },
                picture,
            )
        };
        assert!(arrow(point(100., 100.)).bounds().is_none());
        assert!(arrow(point(f32::NAN, 100.)).bounds().is_none());
        let short = arrow(point(110., 100.)).bounds().expect("it is drawn");
        assert!(short.width() < 10. + 8. * Sizes::of(picture).line);
    }
}
