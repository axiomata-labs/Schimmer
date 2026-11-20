//! The colours of the floating look (`docs/plans/library.md` Q4, Q14): a dark rail whatever the appearance, slabs of
//! Graphit or Papier — solid, or see-through over the blur where the glass is on — cards a step lighter, ink for what is
//! chosen, the app's one accent for what lives and the primary action. An app may give any of these grounds a colour of
//! its own (Q22, [`Colours`]); the ink on it then follows the ground's lightness, so words stay readable.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{App, BoxShadow, Global, Hsla, hsla, px};

use crate::theme::Glass;

/// The glass the shell was dressed with ([`super::dress`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct Look(pub Glass);

impl Global for Look {}

/// The least a slab's ground may be seen through: below, words on it get lost in the blur.
const SLAB_ALPHA_FLOOR: f32 = 0.5;

/// How strongly the accent shows on the edge of a slab where something lives, and in its glow.
const ALIVE_EDGE: f32 = 0.75;
const ALIVE_GLOW: f32 = 0.45;
/// How far the glow reaches, px: within the window's margin ([`super::MARGIN`]).
const ALIVE_GLOW_BLUR: f32 = 6.;

/// How much darker a rail's foot is than its head, where the app gives the rail one colour: the dark rail's gradient.
const RAIL_FALL: f32 = 0.05;
/// The two inks: on a light ground and on a dark one.
const DARK_INK: f32 = 0.07;
const LIGHT_INK: f32 = 0.96;
/// How strongly the quiet ink shows against the ink.
const QUIET: f32 = 0.58;

fn grey(lightness: f32, alpha: f32) -> Hsla {
    hsla(0., 0., lightness, alpha)
}

/// A colour's relative luminance (WCAG), 0 black to 1 white.
fn luminance(colour: Hsla) -> f32 {
    let rgb = colour.to_rgb();
    let linear = |channel: f32| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(rgb.r) + 0.7152 * linear(rgb.g) + 0.0722 * linear(rgb.b)
}

/// Whether words on `ground` read better dark than light: by the contrast ratio of each ink against it (WCAG).
pub fn light_ground(ground: Hsla) -> bool {
    let ground = luminance(ground.opacity(1.));
    let contrast = |ink: f32| {
        let ink = luminance(grey(ink, 1.));
        (ground.max(ink) + 0.05) / (ground.min(ink) + 0.05)
    };
    contrast(DARK_INK) >= contrast(LIGHT_INK)
}

/// The ink that reads on `ground`: dark on a light ground, light on a dark one.
pub fn ink_on(ground: Hsla) -> Hsla {
    if light_ground(ground) {
        grey(DARK_INK, 1.)
    } else {
        grey(LIGHT_INK, 1.)
    }
}

/// Grounds an app colours itself, for one appearance (Q22); `None` keeps the library's. The inks on them follow.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Colours {
    /// The rail: its head, a little darker at its foot.
    pub rail: Option<Hsla>,
    pub slab: Option<Hsla>,
    /// A card on a slab, and a float.
    pub card: Option<Hsla>,
    /// A well: a field, a track. Best a little darker or lighter than its slab, see-through or not.
    pub well: Option<Hsla>,
    /// What is chosen in a choice or a list.
    pub chosen: Option<Hsla>,
    /// The one accent: what lives, the primary action. Without it the theme's primary.
    pub accent: Option<Hsla>,
}

/// An app's own colours for Graphit (`dark`) and Papier (`light`), set once with [`super::colours`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OwnColours {
    pub dark: Colours,
    pub light: Colours,
}

impl Global for OwnColours {}

/// The colours of one frame.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    /// Whether the slabs lie over the system's blur.
    pub glass: bool,
    pub rail_top: Hsla,
    pub rail_bottom: Hsla,
    pub rail_edge: Hsla,
    pub rail_ink: Hsla,
    pub rail_quiet: Hsla,
    /// What a row of the rail wears where it is the page shown, or pointed at.
    pub rail_wash: Hsla,
    /// The circle round a page's icon in the rail, and the icon in it, where it is the page shown.
    pub rail_chosen: Hsla,
    pub rail_chosen_ink: Hsla,
    /// The circle round the other pages' icons.
    pub rail_ring: Hsla,
    pub slab: Hsla,
    pub slab_edge: Hsla,
    /// A card on a slab, and a float.
    pub card: Hsla,
    /// The ink on a card, and its quiet ink: the slab's, unless the card's colour asks for the other.
    pub card_ink: Hsla,
    pub card_quiet: Hsla,
    /// A well: a field, a track, sunk a shade below its slab.
    pub well: Hsla,
    pub ink: Hsla,
    pub quiet: Hsla,
    /// What is chosen in a choice or a list: ink, never the accent.
    pub chosen: Hsla,
    pub chosen_ink: Hsla,
    pub accent: Hsla,
    pub accent_ink: Hsla,
    /// What takes something away for good: the theme's colour of danger, on the word of a grave key.
    pub danger: Hsla,
}

impl Palette {
    /// The palette of this frame, from the theme (Graphit or Papier, the app's accent) and the shell's glass.
    pub fn of(cx: &App) -> Self {
        let theme = cx.theme();
        let dark = theme.is_dark();
        let glass = cx.try_global::<Look>().map(|look| look.0).unwrap_or(Glass {
            on: false,
            ..Glass::default()
        });
        // Only where the blur can be masked to the slabs are they see-through; elsewhere solid (Q6).
        let glass = Glass {
            on: glass.on && super::MASKED_GLASS,
            ..glass
        };
        let see = if glass.on {
            (f32::from(glass.opacity) / 100.).max(SLAB_ALPHA_FLOOR)
        } else {
            1.
        };
        // A card stays solid enough to read where its slab lets the blur through.
        let card_see = if glass.on { see.max(0.85) } else { 1. };
        let rail_see = if glass.on { see.max(0.85) } else { 1. };
        let own = cx
            .try_global::<OwnColours>()
            .map(|own| if dark { own.dark } else { own.light });
        let base = if dark {
            Self {
                dark,
                glass: glass.on,
                rail_top: grey(0.105, rail_see),
                rail_bottom: grey(0.07, rail_see),
                rail_edge: grey(1., 0.06),
                rail_ink: grey(0.96, 1.),
                rail_quiet: grey(0.96, 0.58),
                rail_wash: grey(1., 0.10),
                rail_chosen: grey(1., 1.),
                rail_chosen_ink: grey(0.08, 1.),
                rail_ring: grey(1., 0.09),
                slab: grey(0.16, see),
                slab_edge: grey(1., 0.08),
                card: grey(0.21, card_see),
                card_ink: grey(0.95, 1.),
                card_quiet: grey(0.95, 0.6),
                well: grey(0., 0.28),
                ink: grey(0.95, 1.),
                quiet: grey(0.95, 0.6),
                chosen: grey(0.95, 1.),
                chosen_ink: grey(0.1, 1.),
                accent: theme.primary,
                accent_ink: theme.primary_foreground,
                danger: theme.danger,
            }
        } else {
            Self {
                dark,
                glass: glass.on,
                rail_top: grey(0.32, rail_see),
                rail_bottom: grey(0.18, rail_see),
                rail_edge: grey(1., 0.06),
                rail_ink: grey(0.98, 1.),
                rail_quiet: grey(0.98, 0.66),
                rail_wash: grey(1., 0.12),
                rail_chosen: grey(1., 1.),
                rail_chosen_ink: grey(0.08, 1.),
                rail_ring: grey(1., 0.10),
                slab: grey(0.945, see),
                slab_edge: grey(1., 0.9),
                card: grey(1., card_see),
                card_ink: grey(0.07, 1.),
                card_quiet: grey(0.07, 0.56),
                well: grey(0., 0.06),
                ink: grey(0.07, 1.),
                quiet: grey(0.07, 0.56),
                chosen: grey(0.07, 1.),
                chosen_ink: grey(1., 1.),
                accent: theme.primary,
                accent_ink: theme.primary_foreground,
                danger: theme.danger,
            }
        };
        match own {
            Some(own) => base.coloured(own, see, card_see, rail_see),
            None => base,
        }
    }

    /// This palette with the app's own grounds (Q22): each ground as given, at the glass's see-through, and the
    /// inks on it from its lightness.
    pub fn coloured(self, own: Colours, see: f32, card_see: f32, rail_see: f32) -> Self {
        let mut palette = self;
        if let Some(rail) = own.rail {
            let light = light_ground(rail);
            let ink = ink_on(rail);
            // On a light rail the washes darken; on a dark one they lighten, as on the library's own.
            let wash = if light { grey(0., 1.) } else { grey(1., 1.) };
            palette.rail_top = rail.opacity(rail_see);
            palette.rail_bottom = Hsla {
                l: (rail.l - RAIL_FALL).max(0.),
                ..rail
            }
            .opacity(rail_see);
            palette.rail_ink = ink;
            palette.rail_quiet = ink.opacity(QUIET);
            palette.rail_edge = wash.opacity(0.06);
            palette.rail_wash = wash.opacity(if light { 0.07 } else { 0.10 });
            palette.rail_ring = wash.opacity(if light { 0.07 } else { 0.09 });
            palette.rail_chosen = ink;
            palette.rail_chosen_ink = ink_on(ink);
        }
        if let Some(slab) = own.slab {
            let ink = ink_on(slab);
            palette.slab = slab.opacity(see);
            palette.slab_edge = if light_ground(slab) {
                grey(1., 0.9)
            } else {
                grey(1., 0.08)
            };
            palette.ink = ink;
            palette.quiet = ink.opacity(QUIET);
            palette.chosen = ink;
            palette.chosen_ink = ink_on(ink);
            palette.card_ink = ink;
            palette.card_quiet = ink.opacity(QUIET);
        }
        if let Some(card) = own.card {
            let ink = ink_on(card);
            palette.card = card.opacity(card_see);
            palette.card_ink = ink;
            palette.card_quiet = ink.opacity(QUIET);
        }
        if let Some(well) = own.well {
            palette.well = well;
        }
        if let Some(chosen) = own.chosen {
            palette.chosen = chosen;
            palette.chosen_ink = ink_on(chosen);
        }
        if let Some(accent) = own.accent {
            palette.accent = accent;
            palette.accent_ink = ink_on(accent);
        }
        palette
    }

    /// The shadow under a slab: its depth over the desktop. It fades out inside the window's margin — the blur is a
    /// Gaussian that reaches about one and a half times its radius, plus the offset — since cut off at the window's
    /// edge, even faintly, it would draw the window's frame onto the desktop.
    pub fn slab_shadow(&self) -> Vec<BoxShadow> {
        let strength = if self.dark { 1.25 } else { 1. };
        vec![
            BoxShadow::new(px(0.), px(2.), grey(0., 0.22 * strength)).blur_radius(px(5.)),
            BoxShadow::new(px(0.), px(1.), grey(0., 0.12 * strength)).blur_radius(px(3.)),
        ]
    }

    /// The edge of a slab where something lives: the accent, a little softened.
    pub fn alive_edge(&self) -> Hsla {
        self.accent.opacity(ALIVE_EDGE)
    }

    /// The shadow of a slab where something lives: its depth, and the accent glowing round it. The glow stays inside
    /// the window's margin as the depth does.
    pub fn alive_shadow(&self) -> Vec<BoxShadow> {
        let mut shadows = self.slab_shadow();
        shadows.push(
            BoxShadow::new(px(0.), px(0.), self.accent.opacity(ALIVE_GLOW))
                .blur_radius(px(ALIVE_GLOW_BLUR)),
        );
        shadows
    }

    /// The shadow under what floats over the slabs: a float, an open drawer. Tight, since a float may stand close to
    /// the window's edge (`FLOAT_EDGE`) and its shadow must not be cut there.
    pub fn float_shadow(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow::new(px(0.), px(1.), grey(0., 0.22)).blur_radius(px(4.)),
            BoxShadow::new(px(0.), px(1.), grey(0., 0.12)).blur_radius(px(2.)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(dark: bool) -> Palette {
        let ink = if dark { grey(0.95, 1.) } else { grey(0.07, 1.) };
        Palette {
            dark,
            glass: false,
            rail_top: grey(0.1, 1.),
            rail_bottom: grey(0.07, 1.),
            rail_edge: grey(1., 0.06),
            rail_ink: grey(0.96, 1.),
            rail_quiet: grey(0.96, 0.58),
            rail_wash: grey(1., 0.1),
            rail_chosen: grey(1., 1.),
            rail_chosen_ink: grey(0.08, 1.),
            rail_ring: grey(1., 0.09),
            slab: grey(0.945, 1.),
            slab_edge: grey(1., 0.9),
            card: grey(1., 1.),
            card_ink: ink,
            card_quiet: ink.opacity(0.56),
            well: grey(0., 0.06),
            ink,
            quiet: ink.opacity(0.56),
            chosen: ink,
            chosen_ink: grey(1., 1.),
            accent: hsla(0.06, 0.6, 0.5, 1.),
            accent_ink: grey(1., 1.),
            danger: hsla(0., 0.7, 0.5, 1.),
        }
    }

    #[test]
    fn words_are_dark_on_a_light_ground_and_light_on_a_dark_one() {
        assert!(light_ground(grey(1., 1.)));
        assert!(light_ground(hsla(0.13, 0.9, 0.6, 1.)), "yellow is light");
        assert!(!light_ground(grey(0.1, 1.)));
        assert!(
            !light_ground(hsla(0.63, 0.6, 0.3, 1.)),
            "a deep blue is dark"
        );
        assert_eq!(ink_on(grey(0.95, 1.)), grey(DARK_INK, 1.));
        assert_eq!(ink_on(grey(0.12, 1.)), grey(LIGHT_INK, 1.));
    }

    #[test]
    fn nothing_given_leaves_the_library_s_palette() {
        let palette = library(false);
        let same = palette.coloured(Colours::default(), 1., 1., 1.);
        assert_eq!(same.slab, palette.slab);
        assert_eq!(same.rail_top, palette.rail_top);
        assert_eq!(same.ink, palette.ink);
    }

    #[test]
    fn a_dark_slab_given_on_papier_brings_light_ink_and_a_light_rail_brings_dark_ink() {
        let navy = hsla(0.62, 0.4, 0.18, 1.);
        let sand = hsla(0.11, 0.35, 0.9, 1.);
        let palette = library(false).coloured(
            Colours {
                rail: Some(sand),
                slab: Some(navy),
                ..Colours::default()
            },
            1.,
            1.,
            1.,
        );
        assert_eq!(palette.slab, navy);
        assert_eq!(palette.ink, grey(LIGHT_INK, 1.));
        assert_eq!(
            palette.card_ink,
            grey(LIGHT_INK, 1.),
            "cards follow the slab until given their own"
        );
        assert_eq!(palette.rail_ink, grey(DARK_INK, 1.));
        assert!(
            palette.rail_bottom.l < palette.rail_top.l,
            "the rail falls darker toward its foot"
        );
    }

    #[test]
    fn a_card_of_its_own_brings_its_own_ink_and_glass_thins_the_grounds() {
        let palette = library(true).coloured(
            Colours {
                card: Some(grey(0.98, 1.)),
                slab: Some(grey(0.15, 1.)),
                ..Colours::default()
            },
            0.6,
            0.85,
            0.85,
        );
        assert_eq!(palette.ink, grey(LIGHT_INK, 1.));
        assert_eq!(palette.card_ink, grey(DARK_INK, 1.));
        assert_eq!(palette.slab.a, 0.6);
        assert_eq!(palette.card.a, 0.85);
    }

    #[test]
    fn an_accent_of_its_own_brings_the_ink_that_reads_on_it() {
        let palette = library(false).coloured(
            Colours {
                accent: Some(hsla(0.15, 1., 0.55, 1.)),
                ..Colours::default()
            },
            1.,
            1.,
            1.,
        );
        assert_eq!(
            palette.accent_ink,
            grey(DARK_INK, 1.),
            "dark words on a yellow key"
        );
    }
}
