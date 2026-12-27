//! The signs on the room's tools ([`Sign`]).

use super::stage::Tool;
use crate::parts::sign::Sign;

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
