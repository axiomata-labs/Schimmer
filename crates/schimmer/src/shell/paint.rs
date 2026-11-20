//! The colours of the floating look (`docs/plans/library.md` Q4, Q14): a dark rail whatever the appearance, slabs of
//! Graphit or Papier — solid, or see-through over the blur where the glass is on — cards a step lighter, ink for what is
//! chosen, the app's one accent for what lives and the primary action.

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
const ALIVE_GLOW_BLUR: f32 = 18.;

fn grey(lightness: f32, alpha: f32) -> Hsla {
    hsla(0., 0., lightness, alpha)
}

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
    /// A well: a field, a track, sunk a shade below its slab.
    pub well: Hsla,
    pub ink: Hsla,
    pub quiet: Hsla,
    /// What is chosen in a choice or a list: ink, never the accent.
    pub chosen: Hsla,
    pub chosen_ink: Hsla,
    pub accent: Hsla,
    pub accent_ink: Hsla,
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
        if dark {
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
                well: grey(0., 0.28),
                ink: grey(0.95, 1.),
                quiet: grey(0.95, 0.6),
                chosen: grey(0.95, 1.),
                chosen_ink: grey(0.1, 1.),
                accent: theme.primary,
                accent_ink: theme.primary_foreground,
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
                well: grey(0., 0.06),
                ink: grey(0.07, 1.),
                quiet: grey(0.07, 0.56),
                chosen: grey(0.07, 1.),
                chosen_ink: grey(1., 1.),
                accent: theme.primary,
                accent_ink: theme.primary_foreground,
            }
        }
    }

    /// The shadow under a slab: its depth over the desktop. It fades out inside the window's margin — the blur is a
    /// Gaussian that reaches about one and a half times its radius, plus the offset — since cut off at the window's
    /// edge, even faintly, it would draw the window's frame onto the desktop.
    pub fn slab_shadow(&self) -> Vec<BoxShadow> {
        let strength = if self.dark { 1.25 } else { 1. };
        vec![
            BoxShadow::new(px(0.), px(3.), grey(0., 0.22 * strength)).blur_radius(px(8.)),
            BoxShadow::new(px(0.), px(1.), grey(0., 0.12 * strength)).blur_radius(px(4.)),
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
