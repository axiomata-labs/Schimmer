//! The signs on the room's tools, drawn here: most of them are not among the icons gpui-kit gives every app, and one
//! an app forgot to embed would leave a key bare. They keep to the others' measure — a box of 24, lines of 2, round.

use gpui_kit::*;

use super::stage::Tool;
use crate::parts::grown;

/// A sign's side, px, the side of the box its places are in, and its lines' width there.
const SIDE: f32 = 16.;
const BOX: f32 = 24.;
const LINE: f32 = 2.;

type Place = (f32, f32);

/// A sign: its lines, and whether they are smooth through their places, as a hand draws, or straight.
pub(super) struct Sign {
    lines: &'static [&'static [Place]],
    smooth: bool,
}

/// A line by hand.
const PEN: Sign = Sign {
    lines: &[&[
        (3., 17.),
        (5., 8.),
        (9., 5.),
        (10., 12.),
        (9., 19.),
        (14., 18.),
        (15., 10.),
        (18., 9.),
        (18., 14.),
        (21., 14.),
    ]],
    smooth: true,
};
const ARROW: Sign = Sign {
    lines: &[&[(5., 19.), (19., 5.)], &[(9., 5.), (19., 5.), (19., 15.)]],
    smooth: false,
};
const RECTANGLE: Sign = Sign {
    lines: &[&[
        (3., 5.),
        (21., 5.),
        (21., 19.),
        (3., 19.),
        (3., 5.),
        (4., 5.),
    ]],
    smooth: false,
};
/// A T.
const WORDS: Sign = Sign {
    lines: &[
        &[(5., 7.), (5., 4.), (19., 4.), (19., 7.)],
        &[(12., 4.), (12., 20.)],
        &[(9., 20.), (15., 20.)],
    ],
    smooth: false,
};
/// A bin.
pub(super) const CLEAR: Sign = Sign {
    lines: &[
        &[(3., 6.), (21., 6.)],
        &[(5., 6.), (6., 21.), (18., 21.), (19., 6.)],
        &[(8., 6.), (8., 3.), (16., 3.), (16., 6.)],
    ],
    smooth: false,
};

impl Tool {
    pub(super) fn sign(self) -> Sign {
        match self {
            Self::Line => PEN,
            Self::Arrow => ARROW,
            Self::Rectangle => RECTANGLE,
            Self::Words => WORDS,
        }
    }
}

impl Sign {
    /// It in `ink`.
    pub(super) fn drawn(self, ink: Hsla) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let unit = bounds.size.width / BOX;
                let at = |(x, y): Place| bounds.origin + point(unit * x, unit * y);
                for line in self.lines {
                    if let Some(path) = way(line, self.smooth, unit * LINE, at) {
                        window.paint_path(path, ink);
                    }
                }
            },
        )
        .size(grown(SIDE))
    }
}

/// A line `wide` along `places`, each standing where `at` says.
fn way(
    places: &[Place],
    smooth: bool,
    wide: Pixels,
    at: impl Fn(Place) -> Point<Pixels>,
) -> Option<Path> {
    let (first, rest) = places.split_first()?;
    let mut builder = PathBuilder::stroke(wide).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: f32::from(wide),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..StrokeOptions::default()
    }));
    builder.move_to(at(*first));
    if smooth {
        for sides in rest.windows(2) {
            let (corner, next) = (sides[0], sides[1]);
            let middle = (corner.0.midpoint(next.0), corner.1.midpoint(next.1));
            builder.curve_to(at(middle), at(corner));
        }
        builder.line_to(at(*rest.last()?));
    } else {
        rest.iter().for_each(|place| builder.line_to(at(*place)));
    }
    builder.build().ok()
}
