//! What is drawn on a picture, as a value of its own: in the picture's pixels, without a window. An app keeps it,
//! compares it, and paints it into the picture's pixels ([`Markup::draw_on`]).

use anyhow::{Context as _, Result, ensure};
use gpui_kit::{Point, Size, size};
use resvg::tiny_skia::{Color, FillRule, IntRect, Paint, Path, Pixmap, Rect, Transform};

use super::letters;
use super::outline::Outline;

/// How many bytes a pixel takes: red, green, blue and how solid it is.
const PIXEL: usize = 4;
/// How far the painted pixels reach round an outline, for its smoothed edge.
const SMOOTH: f32 = 1.;
/// A byte that is wholly there.
const FULL: f32 = 255.;

/// The colour of a mark. It goes into the picture, so it is the same in both looks; the thin rim round every line —
/// dark round yellow, white round the others — lets it be seen on any picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MarkColour {
    /// The first one.
    #[default]
    Red,
    /// For a dark picture.
    Yellow,
    /// As for what is right.
    Green,
    /// For a picture with much red in it.
    Blue,
}

impl MarkColour {
    /// All of them, as they stand in the room.
    pub(super) const ALL: [Self; 4] = [Self::Red, Self::Yellow, Self::Green, Self::Blue];

    /// The colour itself: red, green, blue.
    pub(super) fn ink(self) -> [u8; 3] {
        match self {
            Self::Red => [232, 40, 40],
            Self::Yellow => [255, 208, 20],
            Self::Green => [28, 160, 72],
            Self::Blue => [24, 112, 240],
        }
    }

    /// The colour of its rim.
    pub(super) fn rim(self) -> [u8; 3] {
        match self {
            Self::Yellow => [28, 28, 28],
            _ => [255, 255, 255],
        }
    }
}

/// What a mark is, its places in the picture's pixels from its top left corner.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum MarkShape {
    /// A line drawn by hand, through these places; only one is a dot.
    Line(Vec<Point<f32>>),
    /// An arrow that points at `to`.
    Arrow { from: Point<f32>, to: Point<f32> },
    /// A rectangle between two corners that lie across from each other.
    Rectangle { from: Point<f32>, to: Point<f32> },
    /// A few words in one line; `at` is their top left corner. They move left or up where they would leave the picture.
    Words { at: Point<f32>, words: String },
}

/// Something drawn on a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    /// What it is, and where.
    pub shape: MarkShape,
    /// What it is drawn in.
    pub colour: MarkColour,
}

impl Mark {
    /// `shape` in `colour`.
    pub fn new(shape: MarkShape, colour: MarkColour) -> Self {
        Self { shape, colour }
    }
}

/// All that is drawn on a picture, the last on top.
///
/// ```
/// # use gpui_kit::point;
/// # use schimmer::parts::{Mark, MarkColour, MarkShape, Markup};
/// let arrow = MarkShape::Arrow { from: point(10., 90.), to: point(60., 40.) };
/// let markup = Markup::from_iter([Mark::new(arrow, MarkColour::Red)]);
/// // A picture of 120 × 100 pixels, each red, green, blue and how solid it is.
/// let mut pixels = vec![255; 120 * 100 * 4];
/// markup.draw_on(120, 100, &mut pixels)?;
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Markup {
    marks: Vec<Mark>,
}

impl FromIterator<Mark> for Markup {
    fn from_iter<T: IntoIterator<Item = Mark>>(marks: T) -> Self {
        Self {
            marks: marks.into_iter().collect(),
        }
    }
}

impl Markup {
    /// The marks in the order they were drawn.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// Whether nothing is drawn.
    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    /// Paints it into a picture of `width` × `height` pixels, as it stands in the window: `pixels` are those of the
    /// picture row by row from the top, each four bytes — red, green, blue and how solid it is, the colour not
    /// multiplied by that (`RgbaImage` of the crate `image` holds them so). Pixels it does not touch stay as they are.
    ///
    /// It needs no window and takes its time with a large picture: an app calls it off the thread that draws. Words
    /// with letters Inter does not have make it read the system's typefaces, once for the app; a letter none of them has
    /// is an empty box.
    ///
    /// # Errors
    /// Where `pixels` are not as many as the picture has, or there is no memory for them.
    pub fn draw_on(&self, width: u32, height: u32, pixels: &mut [u8]) -> Result<()> {
        let row = width as usize * PIXEL;
        ensure!(
            row.checked_mul(height as usize) == Some(pixels.len()),
            "a picture of {width} × {height} pixels does not have {} bytes",
            pixels.len()
        );
        let picture = size(width as f32, height as f32);
        for mark in &self.marks {
            let mut outline = Outline::of(&mark.shape, picture);
            if outline.waits {
                letters::read_system();
                outline = Outline::of(&mark.shape, picture);
            }
            paint(&outline, mark.colour, picture, row, pixels)?;
        }
        Ok(())
    }
}

/// Paints one mark into the `pixels` of a picture whose rows are `row` bytes long.
fn paint(
    outline: &Outline,
    colour: MarkColour,
    picture: Size<f32>,
    row: usize,
    pixels: &mut [u8],
) -> Result<()> {
    let Some(part) = outline.bounds().and_then(|bounds| touched(bounds, picture)) else {
        return Ok(());
    };
    let mut layer = Pixmap::new(part.width(), part.height())
        .context("there is no memory for what is drawn on the picture")?;
    let moved = Transform::from_translate(-part.x() as f32, -part.y() as f32);
    let mut fill = |paths: &[Path], [red, green, blue]: [u8; 3]| {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(red, green, blue, u8::MAX));
        for path in paths {
            layer.fill_path(path, &paint, FillRule::Winding, moved, None);
        }
    };
    fill(&outline.rim, colour.rim());
    fill(&outline.ink, colour.ink());
    let (left, top) = (part.x() as usize * PIXEL, part.y() as usize);
    let across = part.width() as usize * PIXEL;
    for (at, drawn) in layer.data().chunks_exact(across).enumerate() {
        let from = (top + at) * row + left;
        let (under, _) = pixels[from..from + across].as_chunks_mut::<PIXEL>();
        let (drawn, _) = drawn.as_chunks::<PIXEL>();
        for (pixel, over) in under.iter_mut().zip(drawn) {
            lay(over, pixel);
        }
    }
    Ok(())
}

/// The pixels of `picture` that `bounds` reach, if any.
fn touched(bounds: Rect, picture: Size<f32>) -> Option<IntRect> {
    let within = |at: f32, length: f32| at.clamp(0., length) as i32;
    IntRect::from_ltrb(
        within((bounds.left() - SMOOTH).floor(), picture.width),
        within((bounds.top() - SMOOTH).floor(), picture.height),
        within((bounds.right() + SMOOTH).ceil(), picture.width),
        within((bounds.bottom() + SMOOTH).ceil(), picture.height),
    )
}

/// Lays a pixel `over` another, the colour of the first multiplied by how solid it is, that of `pixel` not.
fn lay(over: &[u8; PIXEL], pixel: &mut [u8; PIXEL]) {
    let solid = f32::from(over[3]) / FULL;
    if over[3] == 0 {
        return;
    }
    let under = f32::from(pixel[3]) / FULL * (1. - solid);
    let both = solid + under;
    for (colour, over) in pixel.iter_mut().zip(over).take(3) {
        let mixed = (f32::from(*over) + f32::from(*colour) * under) / both;
        *colour = mixed.round().min(FULL) as u8;
    }
    pixel[3] = (both * FULL).round().min(FULL) as u8;
}

#[cfg(test)]
mod tests {
    use gpui_kit::point;

    use super::{Mark, MarkColour, MarkShape, Markup, PIXEL, lay};

    const WIDTH: u32 = 400;
    const HEIGHT: u32 = 300;

    /// A picture of one colour.
    fn picture(pixel: [u8; PIXEL]) -> Vec<u8> {
        pixel.repeat((WIDTH * HEIGHT) as usize)
    }

    fn at(pixels: &[u8], x: u32, y: u32) -> [u8; PIXEL] {
        let from = ((y * WIDTH + x) as usize) * PIXEL;
        pixels[from..from + PIXEL].try_into().expect("a pixel")
    }

    fn drawn(shape: MarkShape, colour: MarkColour, ground: [u8; PIXEL]) -> Vec<u8> {
        let mut pixels = picture(ground);
        Markup::from_iter([Mark::new(shape, colour)])
            .draw_on(WIDTH, HEIGHT, &mut pixels)
            .expect("it is drawn");
        pixels
    }

    fn solid([red, green, blue]: [u8; 3]) -> [u8; PIXEL] {
        [red, green, blue, u8::MAX]
    }

    #[test]
    fn a_mark_is_painted_where_it_is_and_the_rest_stays_byte_for_byte() {
        // Neither black nor white nor solid: what is mixed and taken apart again would not come back the same.
        let ground = [13, 77, 201, 9];
        let shape = MarkShape::Rectangle {
            from: point(300., 200.),
            to: point(100., 100.),
        };
        let pixels = drawn(shape, MarkColour::Red, ground);
        assert_eq!(
            at(&pixels, 100, 150),
            solid(MarkColour::Red.ink()),
            "a side"
        );
        assert_eq!(
            at(&pixels, 200, 200),
            solid(MarkColour::Red.ink()),
            "the foot"
        );
        for (x, y) in [(200, 150), (0, 0), (399, 299), (92, 150), (108, 150)] {
            assert_eq!(at(&pixels, x, y), ground, "{x}, {y} is not touched");
        }
    }

    #[test]
    fn every_line_has_a_rim_that_is_seen_where_the_colour_is_not() {
        // So large that the rim is more than a pixel wide.
        let (width, height) = (1600, 1200);
        for colour in MarkColour::ALL {
            let mut pixels = solid(colour.ink()).repeat(width * height);
            let shape = MarkShape::Line(vec![point(50., 600.), point(1500., 600.)]);
            Markup::from_iter([Mark::new(shape, colour)])
                .draw_on(width as u32, height as u32, &mut pixels)
                .expect("it is drawn");
            let column: Vec<&[u8]> = (585..=600)
                .map(|y| &pixels[(y * width + 800) * PIXEL..][..PIXEL])
                .collect();
            let rim = solid(colour.rim());
            assert!(column.contains(&rim.as_slice()), "{colour:?}: {column:?}");
            assert_eq!(column[15], solid(colour.ink()), "{colour:?} within it");
        }
    }

    #[test]
    fn a_single_place_is_a_dot_and_what_lies_outside_draws_nothing() {
        let ground = solid([0; 3]);
        let dot = drawn(
            MarkShape::Line(vec![point(20., 20.)]),
            MarkColour::Blue,
            ground,
        );
        assert_eq!(at(&dot, 20, 20), solid(MarkColour::Blue.ink()));
        for places in [
            vec![],
            vec![point(-90., -90.), point(-50., -60.)],
            vec![point(f32::NAN, 10.), point(f32::INFINITY, 10.)],
        ] {
            let pixels = drawn(MarkShape::Line(places), MarkColour::Blue, ground);
            assert!(pixels == picture(ground));
        }
        // One that leaves the picture is drawn as far as it goes.
        let across = MarkShape::Line(vec![point(-500., 150.), point(900., 150.)]);
        let pixels = drawn(across, MarkColour::Blue, ground);
        assert_eq!(at(&pixels, 0, 150), solid(MarkColour::Blue.ink()));
        assert_eq!(at(&pixels, 399, 150), solid(MarkColour::Blue.ink()));
    }

    #[test]
    fn an_arrow_is_widest_behind_its_point() {
        let ground = solid([0; 3]);
        let shape = MarkShape::Arrow {
            from: point(50., 150.),
            to: point(350., 150.),
        };
        let pixels = drawn(shape, MarkColour::Red, ground);
        let wide = |x| (0..HEIGHT).filter(|y| at(&pixels, x, *y) != ground).count();
        assert!(
            wide(340) * 2 >= wide(200) * 3,
            "{} and {}",
            wide(340),
            wide(200)
        );
        assert!(wide(348) < wide(340));
        assert_eq!(wide(360), 0);
    }

    #[test]
    fn words_are_written_and_stay_in_the_picture() {
        let ground = solid([0; 3]);
        let red = solid(MarkColour::Red.ink());
        let inked = |at_place| {
            let shape = MarkShape::Words {
                at: at_place,
                words: "Hier <&>".into(),
            };
            let pixels = drawn(shape, MarkColour::Red, ground);
            let columns: Vec<u32> = (0..WIDTH)
                .filter(|x| (0..HEIGHT).any(|y| at(&pixels, *x, y) == red))
                .collect();
            (columns[0], columns[columns.len() - 1], columns.len())
        };
        let (left, right, within) = inked(point(40., 40.));
        assert!((40..46).contains(&left), "{left}");
        assert!(right > left + 50, "{right}");
        let (left, right, moved) = inked(point(390., 295.));
        assert!(left < 390 && right < WIDTH - 1, "{left} to {right}");
        assert!(
            moved.abs_diff(within) <= 2,
            "all of them: {moved}, {within}"
        );
    }

    #[test]
    fn the_last_mark_lies_on_top() {
        let line = |colour| {
            Mark::new(
                MarkShape::Line(vec![point(50., 150.), point(350., 150.)]),
                colour,
            )
        };
        let mut pixels = picture(solid([0; 3]));
        Markup::from_iter([line(MarkColour::Red), line(MarkColour::Green)])
            .draw_on(WIDTH, HEIGHT, &mut pixels)
            .expect("it is drawn");
        assert_eq!(at(&pixels, 200, 150), solid(MarkColour::Green.ink()));
    }

    #[test]
    fn pixels_that_are_not_the_pictures_are_refused() {
        let markup = Markup::default();
        assert!(markup.is_empty());
        assert!(markup.draw_on(2, 2, &mut [0; 15]).is_err());
        assert!(markup.draw_on(u32::MAX, u32::MAX, &mut []).is_err());
        assert!(markup.draw_on(2, 2, &mut [0; 16]).is_ok());
        assert!(markup.draw_on(0, 0, &mut []).is_ok());
    }

    #[test]
    fn a_pixel_laid_over_another_mixes_by_how_solid_both_are() {
        let mut pixel = [0, 0, 0, 0];
        lay(&[128, 0, 0, 128], &mut pixel);
        assert_eq!(pixel, [255, 0, 0, 128], "over nothing it is itself");
        let mut pixel = [255, 255, 255, 255];
        lay(&[0, 0, 0, 128], &mut pixel);
        assert_eq!(pixel, [127, 127, 127, 255]);
    }
}
