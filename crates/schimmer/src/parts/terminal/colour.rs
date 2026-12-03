//! A terminal's colours: the sixteen of the ANSI palette for each appearance (`theme.json`, under `terminal`), the
//! 256 of xterm built on them — a cube of six levels and a ramp of greys —, any colour given as red, green and blue,
//! and the text, ground, cursor and choice the look gives them.

use std::sync::OnceLock;

use gpui_kit::{App, Hsla, Rgba};
use serde::Deserialize;

use crate::shell::Palette;

/// The six levels of each of red, green and blue in xterm's colour cube (indices 16–231).
const CUBE: [u8; 6] = [0, 95, 135, 175, 215, 255];
/// Where the cube begins, how many steps of grey follow it (indices 232–255), the first grey and the step between.
const CUBE_START: u8 = 16;
const GREYS_START: u8 = 232;
const GREY_FIRST: u8 = 8;
const GREY_STEP: u8 = 10;
/// How strongly chosen text is washed, of the ink: neutral, as every choice of the look.
const CHOSEN_WASH: f32 = 0.25;

/// A colour as a program asks for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TermColor {
    /// The terminal's own text or ground.
    #[default]
    Default,
    /// One of the 256: the sixteen of the palette, the cube, the greys.
    Indexed(u8),
    /// Red, green and blue.
    Rgb(u8, u8, u8),
}

/// The colours a terminal is drawn in. An app that wants its own gives them ([`super::TerminalView::palette`]);
/// otherwise [`TermPalette::of`] the look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TermPalette {
    /// Black, red, green, yellow, blue, magenta, cyan, white, and the eight bright ones.
    pub ansi: [Hsla; 16],
    /// The text's colour where a program asks for none.
    pub foreground: Hsla,
    /// The ground where a program asks for none: the terminal's well.
    pub background: Hsla,
    /// The cursor: the accent, since it is where the program lives.
    pub cursor: Hsla,
    /// The wash over chosen text.
    pub selection: Hsla,
}

impl TermPalette {
    /// The look's colours for a terminal, in the appearance shown.
    pub fn of(cx: &App) -> Self {
        let palette = Palette::of(cx);
        let (dark, light) = ansi();
        Self {
            ansi: if palette.dark { *dark } else { *light },
            foreground: palette.ink,
            background: palette.well,
            cursor: palette.accent,
            selection: palette.ink.opacity(CHOSEN_WASH),
        }
    }

    /// The colour `colour` stands for, `default` where it asks for none.
    pub(crate) fn resolve(&self, colour: TermColor, default: Hsla) -> Hsla {
        match colour {
            TermColor::Default => default,
            TermColor::Indexed(index) => self.indexed(index),
            TermColor::Rgb(r, g, b) => rgb(r, g, b),
        }
    }

    /// The colour of index `index` of the 256.
    fn indexed(&self, index: u8) -> Hsla {
        if index < CUBE_START {
            return self.ansi[usize::from(index)];
        }
        if index >= GREYS_START {
            let level = GREY_FIRST + (index - GREYS_START) * GREY_STEP;
            return rgb(level, level, level);
        }
        let at = index - CUBE_START;
        rgb(
            CUBE[usize::from(at / 36)],
            CUBE[usize::from(at / 6 % 6)],
            CUBE[usize::from(at % 6)],
        )
    }
}

fn rgb(r: u8, g: u8, b: u8) -> Hsla {
    Rgba {
        r: f32::from(r) / 255.,
        g: f32::from(g) / 255.,
        b: f32::from(b) / 255.,
        a: 1.,
    }
    .into()
}

/// The theme file as far as a terminal reads it.
#[derive(Deserialize)]
struct File {
    themes: Vec<Theme>,
}

#[derive(Deserialize)]
struct Theme {
    mode: String,
    terminal: Option<Colours>,
}

#[derive(Deserialize)]
struct Colours {
    ansi: Vec<String>,
}

/// The sixteen colours of the dark and of the light theme, read once from the theme file.
fn ansi() -> &'static ([Hsla; 16], [Hsla; 16]) {
    static ANSI: OnceLock<([Hsla; 16], [Hsla; 16])> = OnceLock::new();
    ANSI.get_or_init(|| {
        let file: File =
            serde_json::from_str(crate::theme::THEMES).expect("the embedded theme file parses");
        let of = |mode: &str| {
            let colours = file
                .themes
                .iter()
                .find(|theme| theme.mode == mode)
                .and_then(|theme| theme.terminal.as_ref())
                .filter(|colours| colours.ansi.len() == 16)
                // The theme file is embedded: a missing or short palette fails the first test, not an app.
                .expect("each theme has its sixteen terminal colours");
            let mut ansi = [Hsla::default(); 16];
            for (slot, hex) in ansi.iter_mut().zip(&colours.ansi) {
                *slot = parse(hex).expect("a terminal colour is #rrggbb");
            }
            ansi
        };
        (of("dark"), of("light"))
    })
}

/// `#rrggbb` as a colour.
fn parse(hex: &str) -> Option<Hsla> {
    let digits = hex.strip_prefix('#').filter(|digits| digits.len() == 6)?;
    let channel = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    Some(rgb(channel(0)?, channel(2)?, channel(4)?))
}

#[cfg(test)]
mod tests {
    use gpui_kit::Hsla;

    use super::{TermColor, TermPalette, ansi, parse, rgb};

    fn palette() -> TermPalette {
        TermPalette {
            ansi: ansi().0,
            foreground: Hsla::white(),
            background: Hsla::black(),
            cursor: Hsla::white(),
            selection: Hsla::white(),
        }
    }

    #[test]
    fn both_themes_have_sixteen_colours() {
        let (dark, light) = ansi();
        assert_eq!(dark.len(), 16);
        assert_ne!(dark, light);
    }

    #[test]
    fn the_256_are_the_palette_the_cube_and_the_greys() {
        let palette = palette();
        assert_eq!(
            palette.resolve(TermColor::Indexed(1), Hsla::black()),
            palette.ansi[1]
        );
        assert_eq!(
            palette.resolve(TermColor::Indexed(16), Hsla::white()),
            rgb(0, 0, 0)
        );
        assert_eq!(
            palette.resolve(TermColor::Indexed(196), Hsla::white()),
            rgb(255, 0, 0)
        );
        assert_eq!(
            palette.resolve(TermColor::Indexed(231), Hsla::white()),
            rgb(255, 255, 255)
        );
        assert_eq!(
            palette.resolve(TermColor::Indexed(232), Hsla::white()),
            rgb(8, 8, 8)
        );
        assert_eq!(
            palette.resolve(TermColor::Indexed(255), Hsla::white()),
            rgb(238, 238, 238)
        );
        assert_eq!(
            palette.resolve(TermColor::Default, Hsla::white()),
            Hsla::white()
        );
        assert_eq!(parse("#ff0000"), Some(rgb(255, 0, 0)));
        assert_eq!(parse("ff0000"), None);
    }
}
