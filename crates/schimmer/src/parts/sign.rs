//! Signs drawn here: they are not among the icons gpui-kit gives every app, and one an app forgot to embed would leave
//! a key bare. They keep to the others' measure — a box of 24, lines of 2, round.

use gpui_kit::*;

use super::grown;

/// A sign's side, px: as large as a key's icon, and as a tool's in a room of its own.
pub(super) const KEY_SIGN: f32 = 14.;
pub(super) const TOOL_SIGN: f32 = 16.;
/// The side of the box its places are in, and its lines' width there.
const BOX: f32 = 24.;
const LINE: f32 = 2.;

type Place = (f32, f32);

/// A sign: its lines, and whether they are smooth through their places, as a hand draws, or straight.
#[derive(Clone, Copy)]
pub(super) struct Sign {
    pub(super) lines: &'static [&'static [Place]],
    pub(super) smooth: bool,
}

/// What a picture was made from: the signs round a word of code.
pub(super) const SOURCE: Sign = Sign {
    lines: &[
        &[(8., 6.), (2., 12.), (8., 18.)],
        &[(14., 4.), (10., 20.)],
        &[(16., 6.), (22., 12.), (16., 18.)],
    ],
    smooth: false,
};
/// A picture: a hill and the sun in a frame.
pub(super) const PICTURE: Sign = Sign {
    lines: &[
        &[
            (3., 4.),
            (21., 4.),
            (21., 20.),
            (3., 20.),
            (3., 4.),
            (4., 4.),
        ],
        &[(6., 20.), (16., 11.), (21., 15.5)],
        &[(8.5, 9.), (8.6, 9.)],
    ],
    smooth: false,
};

impl Sign {
    /// It in `ink`, `side` px large.
    pub(super) fn drawn(self, side: f32, ink: Hsla) -> impl IntoElement {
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
        .size(grown(side))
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
