//! The glass everything but her stage is made of: a ground the desktop shows through, panes floating on it, wells
//! sunk into them and nubs raised from them. One recipe each, so no page mixes its own.
//!
//! GPUI blurs only what lies behind the whole window (macOS does it), never what lies behind one element. So the
//! depth is drawn, not computed: every surface is a faint gradient of light, an edge that catches it, a line of
//! light inside its top and a soft shadow under it. Layered — ground, pane, well, nub — that reads as glass.

use crate::theme::Glass;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

/// The corner of a pane: a page's frame, the navigation.
pub const PANE_RADIUS: Pixels = px(20.);
/// The corner of a card inside a page.
pub const CARD_RADIUS: Pixels = px(16.);
/// The corner of a row that can be pointed at.
pub const ROW_RADIUS: Pixels = px(10.);
/// The height every control shares — a key, a field, a choice, a menu's pill — so a row of them is one line.
pub const CONTROL_HEIGHT: f32 = 30.;
/// The least solid the ground gets, at the glass's most see-through: below it words on the ground are hard to read
/// whatever lies behind the window.
const GROUND_FLOOR: f32 = 0.25;
/// The same on Graphit, where bright things behind the window cost dark words more.
const GROUND_FLOOR_DARK: f32 = 0.35;

/// The glass the owner chose, kept where every part finds it.
#[derive(Clone, Copy, Default)]
pub struct Pane(pub Glass);

impl Global for Pane {}

/// How one surface is painted.
#[derive(Clone, Debug)]
pub struct Surface {
    /// Its fill at the top and at the bottom: light falls from above.
    pub top: Hsla,
    pub bottom: Hsla,
    /// Its edge, one pixel.
    pub edge: Hsla,
    /// What lies under it and inside it.
    pub shadows: Vec<BoxShadow>,
}

impl Surface {
    /// The fill, from top to bottom.
    pub fn fill(&self) -> Background {
        linear_gradient(
            180.,
            linear_color_stop(self.top, 0.),
            linear_color_stop(self.bottom, 1.),
        )
    }

    /// `element` dressed as this surface; its corners stay the caller's.
    pub fn on<E: Styled>(&self, element: E) -> E {
        element
            .bg(self.fill())
            .border_1()
            .border_color(self.edge)
            .shadow(self.shadows.clone())
    }

    /// Paints the surface at `bounds`, for a part drawn on a canvas.
    pub fn paint(&self, bounds: Bounds<Pixels>, radius: Pixels, window: &mut Window) {
        let corners = Corners::all(radius);
        window.paint_drop_shadows(bounds, corners, &self.shadows);
        window.paint_quad(quad(
            bounds,
            corners,
            self.fill(),
            px(1.),
            self.edge,
            BorderStyle::default(),
        ));
        window.paint_inset_shadows(bounds, corners, &self.shadows);
    }
}

/// A shadow under a surface.
fn drop(y: f32, blur: f32, colour: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.), px(y), colour).blur_radius(px(blur))
}

/// A line of light or shade inside a surface's upper edge.
fn inner(y: f32, blur: f32, colour: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.), px(y), colour)
        .blur_radius(px(blur))
        .inset()
}

/// The colours of the glass in one frame: the theme's, and how solid the owner wants it.
#[derive(Clone, Copy, Debug)]
pub struct Tone {
    pub dark: bool,
    /// The text colour.
    pub ink: Hsla,
    /// The colour of quiet text.
    pub quiet: Hsla,
    /// The colour of what lives and of the one primary action.
    pub accent: Hsla,
    /// The theme's solid ground.
    ground: Hsla,
    /// The theme's ground of what floats over a page: a menu.
    over: Hsla,
    glass: Glass,
}

impl Tone {
    /// The tone of this frame.
    pub fn of(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            dark: theme.is_dark(),
            ink: theme.foreground,
            // The theme's quiet colour as `theme::dress` set it for glass.
            quiet: theme.muted_foreground,
            accent: theme.primary,
            ground: theme.background,
            over: theme.popover,
            glass: cx.try_global::<Pane>().map(|pane| pane.0).unwrap_or(Glass {
                on: false,
                ..Glass::default()
            }),
        }
    }

    /// Light at `alpha`: what a surface catches.
    fn light(alpha: f32) -> Hsla {
        hsla(0., 0., 1., alpha)
    }

    /// Shade at `alpha`: black on Graphit, the warm ink on Papier.
    fn shade(&self, alpha: f32) -> Hsla {
        if self.dark {
            hsla(0., 0., 0., alpha)
        } else {
            self.ink.opacity(alpha)
        }
    }

    /// A line between two rows.
    pub fn hairline(&self) -> Hsla {
        if self.dark {
            Self::light(0.09)
        } else {
            self.ink.opacity(0.10)
        }
    }

    /// What a row wears while it is pointed at.
    pub fn wash(&self) -> Hsla {
        if self.dark {
            Self::light(0.055)
        } else {
            self.ink.opacity(0.05)
        }
    }

    /// The window's ground at the top and at the bottom, as see-through as the owner set it — but never so thin
    /// that words on it get lost ([`GROUND_FLOOR`]). On Graphit it is a shade darker than the theme's ground: macOS
    /// lays a grey of its own behind the window, and the two together must stay dark.
    pub fn ground(&self) -> (Hsla, Hsla) {
        let (top, bottom) = if self.dark {
            (self.ground, self.ground.blend(hsla(0., 0., 0., 0.35)))
        } else {
            (self.ground.blend(Self::light(0.35)), self.ground)
        };
        let see_through = |colour: Hsla| {
            let asked = self.glass.surface(colour).a;
            let floor = if self.dark {
                GROUND_FLOOR_DARK
            } else {
                GROUND_FLOOR
            };
            colour.opacity(floor + (1.0 - floor) * asked)
        };
        (see_through(top), see_through(bottom))
    }

    /// A pane floating on the ground: the navigation, a page's frame.
    pub fn pane(&self) -> Surface {
        if self.dark {
            Surface {
                top: Self::light(0.11),
                bottom: Self::light(0.05),
                edge: Self::light(0.12),
                shadows: vec![
                    drop(18., 44., self.shade(0.32)),
                    drop(2., 6., self.shade(0.20)),
                    inner(1., 0., Self::light(0.17)),
                ],
            }
        } else {
            Surface {
                top: Self::light(0.72),
                bottom: Self::light(0.46),
                edge: Self::light(0.85),
                shadows: vec![
                    drop(16., 40., self.shade(0.10)),
                    drop(1., 3., self.shade(0.08)),
                    inner(1., 0., Self::light(0.95)),
                ],
            }
        }
    }

    /// A card on a page: a group of rows. Flatter than a pane, as many lie beside each other.
    pub fn card(&self) -> Surface {
        if self.dark {
            Surface {
                top: Self::light(0.10),
                bottom: Self::light(0.05),
                edge: Self::light(0.11),
                shadows: vec![
                    drop(10., 28., self.shade(0.26)),
                    inner(1., 0., Self::light(0.16)),
                ],
            }
        } else {
            Surface {
                top: Self::light(0.66),
                bottom: Self::light(0.42),
                edge: Self::light(0.8),
                shadows: vec![
                    drop(8., 24., self.shade(0.07)),
                    drop(1., 2., self.shade(0.06)),
                    inner(1., 0., Self::light(0.9)),
                ],
            }
        }
    }

    /// A well sunk into a pane: the track of a switch or of a choice.
    pub fn well(&self) -> Surface {
        if self.dark {
            Surface {
                top: self.shade(0.30),
                bottom: self.shade(0.20),
                edge: Self::light(0.06),
                shadows: vec![inner(1., 3., self.shade(0.45))],
            }
        } else {
            Surface {
                top: self.shade(0.10),
                bottom: self.shade(0.06),
                edge: self.shade(0.06),
                shadows: vec![inner(1., 3., self.shade(0.12))],
            }
        }
    }

    /// A nub raised from a well: what marks the chosen one.
    pub fn nub(&self) -> Surface {
        if self.dark {
            Surface {
                top: Self::light(0.22),
                bottom: Self::light(0.12),
                edge: Self::light(0.16),
                shadows: vec![
                    drop(3., 10., self.shade(0.35)),
                    inner(1., 0., Self::light(0.20)),
                ],
            }
        } else {
            Surface {
                top: Self::light(1.0),
                bottom: Self::light(0.88),
                edge: Self::light(1.0),
                shadows: vec![
                    drop(3., 10., self.shade(0.14)),
                    drop(0., 1., self.shade(0.10)),
                ],
            }
        }
    }

    /// A sheet floating over the page: a menu. Solid — nothing can be blurred behind one part of the window, so
    /// what lay under a see-through sheet would read through its words.
    pub fn sheet(&self) -> Surface {
        /// How solid a sheet is.
        const SOLID: f32 = 1.0;
        let fill = self.over.opacity(SOLID);
        if self.dark {
            Surface {
                top: fill.blend(Self::light(0.07)).opacity(SOLID),
                bottom: fill,
                edge: Self::light(0.13),
                shadows: vec![
                    drop(18., 40., self.shade(0.45)),
                    drop(2., 6., self.shade(0.25)),
                    inner(1., 0., Self::light(0.10)),
                ],
            }
        } else {
            Surface {
                top: Self::light(SOLID),
                bottom: fill,
                edge: self.shade(0.10),
                shadows: vec![
                    drop(16., 36., self.shade(0.16)),
                    drop(1., 3., self.shade(0.10)),
                ],
            }
        }
    }

    /// The light on the option of a menu the pointer or the arrow keys are at.
    pub fn lit(&self) -> Surface {
        let wash = self.wash();
        Surface {
            top: wash.opacity(wash.a * 2.6),
            bottom: wash.opacity(wash.a * 2.0),
            edge: wash.opacity(wash.a * 1.2),
            shadows: Vec::new(),
        }
    }

    /// A key raised a little from its pane: a button. `lift` is 0 at rest and 1 under the pointer.
    pub fn key(&self, lift: f32) -> Surface {
        if self.dark {
            Surface {
                top: Self::light(0.15 + 0.07 * lift),
                bottom: Self::light(0.08 + 0.05 * lift),
                edge: Self::light(0.15 + 0.05 * lift),
                shadows: vec![
                    drop(1., 2., self.shade(0.30)),
                    inner(1., 0., Self::light(0.16)),
                ],
            }
        } else {
            Surface {
                top: Self::light(0.96),
                bottom: Self::light(0.80 + 0.12 * lift),
                edge: Self::light(1.0),
                shadows: vec![
                    drop(1., 2., self.shade(0.14)),
                    drop(0., 0., self.shade(0.07)).spread_radius(px(0.5)),
                ],
            }
        }
    }

    /// The one primary action: the accent, catching the light as the glass does, with a glow under it — it lives.
    /// `lift` is 0 at rest, 1 under the pointer and -1 pressed.
    pub fn living(&self, lift: f32) -> Surface {
        // On Papier the accent carries a bright word: there it is deepened instead of lightened, so the word reads.
        let (sheen, depth) = if self.dark { (0.16, 0.04) } else { (0.0, 0.20) };
        let top = self
            .accent
            .blend(hsla(0., 0., 0., depth * 0.5))
            .blend(Self::light((sheen + 0.08 * lift).max(0.)));
        let bottom = self
            .accent
            .blend(hsla(0., 0., 0., (depth - 0.10 * lift).max(0.)));
        Surface {
            top,
            bottom,
            edge: self.accent.blend(Self::light(0.25)),
            shadows: vec![
                drop(
                    4.,
                    12.,
                    self.accent.opacity(if self.dark { 0.38 } else { 0.28 }),
                ),
                inner(1., 0., Self::light(0.28)),
            ],
        }
    }

    /// The thumb of a switch: bright on both themes, as it lies on the accent when on.
    pub fn thumb(&self, on: f32) -> Surface {
        let rest = if self.dark { 0.80 } else { 1.0 };
        let top = rest + (1.0 - rest) * on;
        Surface {
            top: Self::light(top),
            bottom: Self::light(top - 0.08),
            edge: Self::light(top),
            shadows: vec![drop(1., 3., hsla(0., 0., 0., 0.28))],
        }
    }
}

/// A colour between `from` and `to`, mixed as light is — through red, green and blue, so grey turns to the accent
/// without passing other hues.
pub fn mix(from: Hsla, to: Hsla, amount: f32) -> Hsla {
    let (from, to) = (Rgba::from(from), Rgba::from(to));
    let amount = amount.clamp(0., 1.);
    let between = |a: f32, b: f32| a + (b - a) * amount;
    Hsla::from(Rgba {
        r: between(from.r, to.r),
        g: between(from.g, to.g),
        b: between(from.b, to.b),
        a: between(from.a, to.a),
    })
}

/// A pool of light on the ground: no shape of its own, only its glow.
fn pool(left: f32, top: f32, side: f32, colour: Hsla) -> Div {
    /// How far a pool's light reaches beyond it, px.
    const REACH: f32 = 150.;
    div()
        .absolute()
        .left(relative(left))
        .top(relative(top))
        .size(px(side))
        .rounded_full()
        .shadow(vec![
            BoxShadow::new(px(0.), px(0.), colour)
                .blur_radius(px(REACH))
                .spread_radius(px(side * 0.1)),
        ])
}

/// The window's ground: the desktop, blurred by macOS, under a tint that is lighter where the light falls, with two
/// pools of light on it — a cool one above, a warm one below. `alive` (0–1) is how much of her is there: while she
/// is in a conversation the warm pool glows in the accent and breathes with `breath` (0–1), else it rests.
pub fn ground(tone: &Tone, alive: f32, breath: f32) -> Div {
    let (top, bottom) = tone.ground();
    let cool = if tone.dark {
        hsla(0.62, 0.55, 0.60, 0.20)
    } else {
        hsla(0.58, 0.50, 0.80, 0.22)
    };
    let rest = if tone.dark {
        hsla(0.07, 0.45, 0.58, 0.13)
    } else {
        hsla(0.09, 0.60, 0.86, 0.26)
    };
    // While she lives the warm pool is hers: clearly the accent, and it breathes — fuller and a little higher on
    // the in-breath.
    let living = tone
        .accent
        .opacity(if tone.dark { 0.36 } else { 0.30 } * (0.55 + 0.45 * breath));
    let warm = mix(rest, living, alive);
    let side = 420. + 60. * alive * breath;
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .bg(linear_gradient(
            180.,
            linear_color_stop(top, 0.),
            linear_color_stop(bottom, 1.),
        ))
        .child(pool(0.08, -0.22, 380., cool))
        // At rest the warm pool lies low at the right; while she lives it lies along the window's lower edge, where
        // no card covers it.
        .child(pool(
            0.62 - 0.40 * alive,
            0.72 + (0.12 - 0.05 * breath) * alive,
            side,
            warm,
        ))
}

/// A hairline that fades out at both ends, between two rows of a card: two halves, as a gradient here runs between
/// two colours only.
pub fn fade_line(tone: &Tone) -> Div {
    let line = tone.hairline();
    let half = |from: f32, to: f32| {
        div().flex_1().h(px(1.)).bg(linear_gradient(
            90.,
            linear_color_stop(line.opacity(from), 0.),
            linear_color_stop(line.opacity(to), 1.),
        ))
    };
    div()
        .flex()
        .flex_none()
        .w_full()
        .h(px(1.))
        .child(half(0.0, 1.0))
        .child(half(1.0, 0.0))
}

#[cfg(test)]
mod tests {
    use crate::theme::Glass;
    use gpui_kit::{Rgba, hsla};

    use super::{Tone, mix};

    fn tone(dark: bool, glass: Glass) -> Tone {
        Tone {
            dark,
            ink: hsla(0., 0., if dark { 0.95 } else { 0.1 }, 1.),
            quiet: hsla(0., 0., 0.5, 1.),
            accent: hsla(0.07, 1., 0.55, 1.),
            ground: hsla(0., 0., if dark { 0.07 } else { 0.93 }, 1.),
            over: hsla(0., 0., if dark { 0.1 } else { 0.99 }, 1.),
            glass,
        }
    }

    #[test]
    fn the_ground_is_as_see_through_as_the_glass_and_solid_without_it() {
        let glass = Glass {
            on: true,
            opacity: 60,
        };
        // 60 % asked for, above the floor that keeps words on the ground readable.
        let (top, bottom) = tone(true, glass).ground();
        assert!((top.a - 0.74).abs() < 1e-3 && (bottom.a - 0.74).abs() < 1e-3);
        let (top, _) = tone(false, glass).ground();
        assert!((top.a - 0.7).abs() < 1e-3);
        let solid = Glass {
            on: false,
            opacity: 60,
        };
        let (top, bottom) = tone(true, solid).ground();
        assert!((top.a - 1.0).abs() < 1e-3 && (bottom.a - 1.0).abs() < 1e-3);
    }

    #[test]
    fn light_falls_from_above_on_every_raised_surface() {
        for dark in [true, false] {
            let tone = tone(dark, Glass::default());
            for surface in [tone.pane(), tone.card(), tone.nub()] {
                assert!(
                    surface.top.a > surface.bottom.a,
                    "the top of a raised surface catches more light"
                );
            }
        }
    }

    #[test]
    fn a_well_is_sunk_and_a_nub_is_raised() {
        let tone = tone(true, Glass::default());
        assert!(tone.well().shadows.iter().all(|shadow| shadow.inset));
        assert!(tone.nub().shadows.iter().any(|shadow| !shadow.inset));
    }

    #[test]
    fn a_switched_on_thumb_is_fully_bright() {
        let tone = tone(true, Glass::default());
        assert!(tone.thumb(0.0).top.a < tone.thumb(1.0).top.a);
        assert!((tone.thumb(1.0).top.a - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_mix_goes_straight_from_one_colour_to_the_other() {
        let grey = hsla(0., 0., 0.3, 1.);
        let orange = hsla(0.07, 1., 0.55, 1.);
        assert_eq!(Rgba::from(mix(grey, orange, 0.)), Rgba::from(grey));
        assert_eq!(Rgba::from(mix(grey, orange, 1.)), Rgba::from(orange));
        let half = Rgba::from(mix(grey, orange, 0.5));
        let (from, to) = (Rgba::from(grey), Rgba::from(orange));
        assert!((half.r - (from.r + to.r) / 2.).abs() < 1e-4);
        // No hue in between that neither end has: green stays between the two.
        assert!(half.g >= from.g.min(to.g) && half.g <= from.g.max(to.g));
    }
}
