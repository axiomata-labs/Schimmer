//! The colours of the floating look (`docs/plans/library.md` Q4, Q14): a dark rail whatever the appearance, slabs of
//! Graphit or Papier — solid, or see-through over the blur where the glass is on — cards a step lighter, ink for what is
//! chosen, the app's one accent for what lives and the primary action. An app may give any of these grounds a colour of
//! its own (Q22, [`Colours`]); the ink on it then follows the ground's lightness, so words stay readable.

use std::panic::Location;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    AnyElement, App, Bounds, BoxShadow, Element, ElementId, Global, GlobalElementId, Hsla,
    InspectorElementId, IntoElement, LayoutId, Pixels, Rgba, Styled, Window, hsla, px,
};

use super::code::{CodeScheme, CodeTheme};
use crate::parts::{EDGE, MARK_EDGE};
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
/// The rings of the glow round a part the size of a card, from the edge out: how far out, px, and how strongly the
/// accent shows. Rings and not a shadow: a shadow is drawn under the part too, and shows through a ground that is
/// not quite opaque.
const ALIVE_HALO: [(f32, f32); 3] = [(1., 0.4), (2., 0.22), (3., 0.1)];

/// How much darker a rail's foot is than its head, where the app gives the rail one colour: the dark rail's gradient.
const RAIL_FALL: f32 = 0.05;
/// How much darker a deep slab's ground is than a slab's, in lightness (0–1): enough for a dark figure to stand out
/// against it, near enough that it still reads as a slab of the same window.
const DEEP_FALL: f32 = 0.06;
/// The shadow under a card that lies on a deep slab ([`Palette::lifted`]): how dark, how far down and how soft, px.
const LIFTED_SHADE: f32 = 0.1;
const LIFTED_DOWN: f32 = 1.;
const LIFTED_BLUR: f32 = 3.;
/// How strongly a tone tints a ground and its edge ([`Palette::tinted`]).
const TONE_WASH: f32 = 0.12;
const TONE_EDGE: f32 = 0.28;
/// What wears a hue the app gives (a label's colour): its ground's strength and lightness, and its words', on a dark
/// ground and on a light one, as HSL's saturation and lightness (0–1). The words are then moved further from the
/// ground until they read.
const HUED_DARK_GROUND: (f32, f32) = (0.30, 0.30);
const HUED_LIGHT_GROUND: (f32, f32) = (0.50, 0.88);
const HUED_DARK_INK: (f32, f32) = (0.55, 0.86);
const HUED_LIGHT_INK: (f32, f32) = (0.60, 0.27);
/// The two inks: on a light ground and on a dark one.
const DARK_INK: f32 = 0.07;
const LIGHT_INK: f32 = 0.96;
/// How strongly the quiet ink shows against the ink.
const QUIET: f32 = 0.58;
/// How strongly the library's own quiet words show: on Papier's slab still 4.5 : 1 (WCAG's least for words).
const LIBRARY_QUIET: f32 = 0.6;
/// WCAG's least contrast for words of ordinary size, which an accent's words and a warning's reach where the system
/// asks for more contrast.
const READABLE: f32 = 4.5;
/// How far a colour's lightness is moved at a time until its words read, and at most how often.
const LIGHTNESS_STEP: f32 = 0.01;
const LIGHTNESS_STEPS: usize = 60;
/// How deep a well sinks below a dark ground and a light one: black, this strong.
const DARK_WELL: f32 = 0.28;
const LIGHT_WELL: f32 = 0.06;
/// Papier's slab: near white, so the page reads as paper and the white of a card, a float, a field sits on it lightly
/// (the owner's choice, 2026-12-15, after Glut's window). Lightness, 0 to 1.
const PAPER_SLAB: f32 = 0.98;
/// Below this contrast between a card and its slab (WCAG ratio) the card is told apart by a hairline: a white card on
/// Papier's near-white slab. Graphit's cards stand a step lighter than its slabs and need none.
const CARDS_APART: f32 = 1.1;
/// How strongly the page behind a dialog is dimmed on Graphit and on Papier: more on Papier, whose page is bright.
const DARK_SCRIM: f32 = 0.45;
/// How strongly a control's edge and a line in content show, and the edge of an empty mark (a check, a radio, a
/// switch that is off), where the system asks for more contrast (else `parts::EDGE` and `parts::MARK_EDGE`).
const CONTRAST_EDGE: f32 = 0.5;
const CONTRAST_MARK_EDGE: f32 = 0.7;
/// How strongly quiet words show where the system asks for more contrast: nearly the ink, still a step below it.
const CONTRAST_QUIET: f32 = 0.85;
/// How strongly a slab's and the rail's edge show then.
const CONTRAST_SLAB_EDGE: f32 = 0.45;
/// How much deeper a well lies then.
const CONTRAST_WELL: f32 = 2.;
const LIGHT_SCRIM: f32 = 0.28;

/// The hues of a chart's series after the first: blue, teal, violet, amber, rose, green — far apart on the wheel,
/// and none the accent's orange.
const SERIES_HUES: [f32; 6] = [0.58, 0.47, 0.75, 0.13, 0.95, 0.33];
/// How bright and how strong a series' colour is, on a dark ground and on a light one: a thin line of each stands
/// out from a card at 3 : 1 at least (WCAG's least for graphics).
const SERIES_SATURATION: f32 = 0.62;
const SERIES_DARK: f32 = 0.66;
const SERIES_LIGHT: f32 = 0.37;

/// How opaque a grip's ground is: a few steps of 255, below what an eye sees over any desktop.
const GRIP_ALPHA: f32 = 0.012;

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

/// `top` laid over `ground` by its own alpha, as an opaque colour: how a see-through ground shows on what it lies on.
pub(crate) fn laid(top: Hsla, ground: Hsla) -> Hsla {
    let (top, ground) = (top.to_rgb(), ground.to_rgb());
    let blend = |a: f32, b: f32| a * top.a + b * (1. - top.a);
    Rgba {
        r: blend(top.r, ground.r),
        g: blend(top.g, ground.g),
        b: blend(top.b, ground.b),
        a: 1.,
    }
    .into()
}

/// The contrast ratio (WCAG) of `ink` laid over `ground` as an opaque colour, 1 to 21.
pub(crate) fn contrast_ratio(ink: Hsla, ground: Hsla) -> f32 {
    let (laid, ground) = (luminance(laid(ink, ground)), luminance(ground));
    (laid.max(ground) + 0.05) / (laid.min(ground) + 0.05)
}

/// The colour of a character under a block cursor in `cursor`'s colour: the opaque `ground` it stands on, as if cut out
/// of the block — or the ink that reads on the block, where the ground would not.
#[cfg_attr(not(any(feature = "editor", feature = "terminal")), allow(dead_code))]
pub(crate) fn letter_on(cursor: Hsla, ground: Hsla) -> Hsla {
    if contrast_ratio(ground, cursor) >= READABLE {
        ground
    } else {
        ink_on(cursor)
    }
}

/// `colour` made lighter or darker, a step at a time, until `ink` on it — or it on `ink`, the same ratio — reads.
/// Away from `ink`: darker when the ink is light.
fn readable(colour: Hsla, ink: Hsla) -> Hsla {
    let step = if luminance(ink.opacity(1.)) > luminance(colour.opacity(1.)) {
        -LIGHTNESS_STEP
    } else {
        LIGHTNESS_STEP
    };
    let mut colour = colour;
    for _ in 0..LIGHTNESS_STEPS {
        if contrast_ratio(ink, colour) >= READABLE {
            break;
        }
        colour.l = (colour.l + step).clamp(0., 1.);
    }
    colour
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

/// How many cards are being laid out around the parts drawn now ([`OnCard`]): more than none, and
/// [`Palette::of`] is the palette [`Palette::on_card`].
#[derive(Default)]
struct OnCards(usize);

impl Global for OnCards {}

/// On how many cards, one in the other, the parts laid out now stand ([`OnCard`]).
pub(crate) fn cards_around(cx: &App) -> usize {
    cx.try_global::<OnCards>().map_or(0, |cards| cards.0)
}

/// How many grounds of code are being laid out or drawn around the parts drawn now ([`OnCode`]): more than none, and
/// [`Palette::of`] is the palette [`Palette::for_code`].
#[derive(Default)]
struct OnCodes(usize);

impl Global for OnCodes {}

/// What it holds lies on the ground of a part that shows code: its parts — a key in a diff's head, the copy key of a
/// block of code — draw in that ground's palette ([`Palette::for_code`]). Counted while what it holds is laid out,
/// prepainted and painted: the rows of a `list`, made while it is prepainted, see it too.
pub(crate) struct OnCode {
    child: AnyElement,
}

impl OnCode {
    /// `child`, on a ground of code.
    pub(crate) fn new(child: impl IntoElement) -> Self {
        Self {
            child: child.into_any_element(),
        }
    }
}

/// `inside` with one more ground of code counted round it.
fn on_code<T>(cx: &mut App, inside: impl FnOnce(&mut App) -> T) -> T {
    cx.default_global::<OnCodes>().0 += 1;
    let made = inside(cx);
    cx.default_global::<OnCodes>().0 -= 1;
    made
}

impl Element for OnCode {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let child = &mut self.child;
        (on_code(cx, |cx| child.request_layout(window, cx)), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        on_code(cx, |cx| child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        on_code(cx, |cx| child.paint(window, cx));
    }
}

/// What it holds is on a card (or a float, which wears a card's colour): its parts draw in the card's roles
/// ([`Palette::on_card`]). Parts take their colours when they are laid out, so this counts the cards around them
/// while it lays out what it holds. What is drawn later than that — a cached view (`Entity::cached`), the rows of a
/// `list` — does not see the card: such a view takes `Palette::of(cx).on_card()` itself.
pub struct OnCard {
    child: AnyElement,
}

impl OnCard {
    /// `child`, on a card.
    pub fn new(child: impl IntoElement) -> Self {
        Self {
            child: child.into_any_element(),
        }
    }
}

impl Element for OnCard {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        cx.default_global::<OnCards>().0 += 1;
        let layout = self.child.request_layout(window, cx);
        cx.default_global::<OnCards>().0 -= 1;
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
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
    /// What asks for care, and what went well: the theme's colours, for a notice's sign.
    pub warning: Hsla,
    pub success: Hsla,
    /// What lies over the page behind a dialog: it dims the page, so the dialog is what is seen.
    pub scrim: Hsla,
    /// How strongly a control's edge and a line in content show, of the ink.
    pub edge: f32,
    /// How strongly the edge of an empty mark shows, of the ink — a check, a radio, a switch that is off, today's ring.
    pub mark_edge: f32,
    /// Whether the system asks for more contrast ([`super::Needs`]): edges, quiet words and wells are stronger.
    pub contrast: bool,
    /// The app's scheme of code for this appearance ([`super::code_theme`]).
    pub(crate) code: CodeScheme,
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
        let needs = super::needs(cx);
        // Only where the blur can be masked to the slabs are they see-through; elsewhere solid (Q6) — and where the
        // system asks for solid slabs.
        let glass = Glass {
            on: glass.on && super::MASKED_GLASS && !needs.solid,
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
                card_quiet: grey(0.95, LIBRARY_QUIET),
                well: grey(0., DARK_WELL),
                ink: grey(0.95, 1.),
                quiet: grey(0.95, LIBRARY_QUIET),
                chosen: grey(0.95, 1.),
                chosen_ink: grey(0.1, 1.),
                accent: theme.primary,
                accent_ink: theme.primary_foreground,
                danger: theme.danger,
                warning: theme.warning,
                success: theme.success,
                scrim: grey(0., DARK_SCRIM),
                edge: EDGE,
                mark_edge: MARK_EDGE,
                contrast: false,
                code: CodeScheme::new(),
            }
        } else {
            Self {
                dark,
                glass: glass.on,
                rail_top: grey(0.27, rail_see),
                rail_bottom: grey(0.15, rail_see),
                rail_edge: grey(1., 0.06),
                rail_ink: grey(0.98, 1.),
                rail_quiet: grey(0.98, 0.66),
                rail_wash: grey(1., 0.12),
                rail_chosen: grey(1., 1.),
                rail_chosen_ink: grey(0.08, 1.),
                rail_ring: grey(1., 0.10),
                slab: grey(PAPER_SLAB, see),
                slab_edge: grey(1., 0.9),
                card: grey(1., card_see),
                card_ink: grey(0.07, 1.),
                card_quiet: grey(0.07, LIBRARY_QUIET),
                well: grey(0., LIGHT_WELL),
                ink: grey(0.07, 1.),
                quiet: grey(0.07, LIBRARY_QUIET),
                chosen: grey(0.07, 1.),
                chosen_ink: grey(1., 1.),
                accent: theme.primary,
                accent_ink: theme.primary_foreground,
                danger: theme.danger,
                warning: theme.warning,
                success: theme.success,
                scrim: grey(0., LIGHT_SCRIM),
                edge: EDGE,
                mark_edge: MARK_EDGE,
                contrast: false,
                code: CodeScheme::new(),
            }
        };
        let palette = match own {
            Some(own) => base.coloured(own, see, card_see, rail_see),
            None => base,
        };
        let palette = if needs.more_contrast {
            palette.contrasted()
        } else {
            palette
        };
        let palette = if cx.try_global::<OnCards>().is_some_and(|cards| cards.0 > 0) {
            palette.on_card()
        } else {
            palette
        };
        if cx.try_global::<OnCodes>().is_some_and(|codes| codes.0 > 0) {
            palette.for_code(cx)
        } else {
            palette
        }
    }

    /// The palette where the system asks for more contrast: what was faint — edges, quiet words, wells, the slabs'
    /// rims — is stronger, so a part stands out from what it lies on and a quiet word still reads.
    pub fn contrasted(self) -> Self {
        let quiet = |colour: Hsla| Hsla {
            a: colour.a.max(CONTRAST_QUIET),
            ..colour
        };
        let rim = |colour: Hsla| Hsla {
            a: colour.a.max(CONTRAST_SLAB_EDGE),
            ..colour
        };
        Self {
            rail_quiet: quiet(self.rail_quiet),
            card_quiet: quiet(self.card_quiet),
            quiet: quiet(self.quiet),
            rail_edge: rim(self.rail_edge),
            slab_edge: if self.dark {
                grey(1., CONTRAST_SLAB_EDGE)
            } else {
                grey(0., CONTRAST_SLAB_EDGE)
            },
            well: Hsla {
                a: (self.well.a * CONTRAST_WELL).min(1.),
                ..self.well
            },
            // The primary action's words read on it, and a warning's words on a card.
            accent: readable(self.accent, self.accent_ink),
            danger: readable(self.danger, self.card),
            edge: CONTRAST_EDGE,
            mark_edge: CONTRAST_MARK_EDGE,
            contrast: true,
            ..self
        }
    }

    /// What a part that shows code sees on its own ground (an editor, a block of code, a diff): the app's scheme of
    /// code for the appearance ([`super::code_theme`]), and where it gives a ground, the palette of that ground — its
    /// lightness, the ink that reads on it (the scheme's text, else the ink of its lightness), what is quiet and chosen
    /// after it, a well sunk below it, and the colours of meaning made to read on it.
    pub(crate) fn for_code(self, cx: &App) -> Self {
        let scheme = cx
            .try_global::<CodeTheme>()
            .map(|theme| {
                if cx.theme().is_dark() {
                    theme.dark
                } else {
                    theme.light
                }
            })
            .unwrap_or_default();
        let palette = Self {
            code: scheme,
            ..self
        };
        let quiet = if self.contrast { CONTRAST_QUIET } else { QUIET };
        match (scheme.ground, scheme.text) {
            (Some(ground), text) => {
                let light = light_ground(ground);
                let ink = text.unwrap_or_else(|| ink_on(ground));
                let well = grey(0., if light { LIGHT_WELL } else { DARK_WELL });
                let well = if self.contrast {
                    Hsla {
                        a: (well.a * CONTRAST_WELL).min(1.),
                        ..well
                    }
                } else {
                    well
                };
                Self {
                    dark: !light,
                    ink,
                    quiet: ink.opacity(quiet),
                    chosen: ink,
                    chosen_ink: ink_on(ink),
                    well,
                    success: readable(self.success, ground),
                    warning: readable(self.warning, ground),
                    danger: readable(self.danger, ground),
                    accent: readable(self.accent, ground),
                    ..palette
                }
            }
            (None, Some(text)) => Self {
                ink: text,
                quiet: text.opacity(quiet),
                chosen: text,
                chosen_ink: ink_on(text),
                ..palette
            },
            (None, None) => palette,
        }
    }

    /// The ground a part that shows code lies on: the app's scheme's, or the library's well.
    pub(crate) fn code_ground(&self) -> Hsla {
        self.code.ground.unwrap_or(self.well)
    }

    /// The ground an editor draws of its own: where it lies `flat`, only the app's scheme's, if it gives one.
    #[cfg_attr(not(feature = "editor"), allow(dead_code))]
    pub(crate) fn own_ground(&self, flat: bool) -> Option<Hsla> {
        if flat {
            self.code.ground
        } else {
            Some(self.code_ground())
        }
    }

    /// The opaque colour seen where a part draws `ground` of its own — or none, and what it lies on is its ground: the
    /// card being laid out around it, else the slab. For what must cover the words under it and for words cut out of
    /// a block, where a see-through ground would be black. Asked while the part is laid out, as [`OnCard`] counts.
    #[cfg_attr(not(any(feature = "editor", feature = "terminal")), allow(dead_code))]
    pub(crate) fn solid_ground(&self, ground: Option<Hsla>, cx: &App) -> Hsla {
        let on_card = cx.try_global::<OnCards>().is_some_and(|cards| cards.0 > 0);
        let under = if on_card { self.card } else { self.slab }.alpha(1.);
        ground.map_or(under, |ground| laid(ground, under))
    }

    /// The editor's cursor, and the glow and the streak it leaves: the app's scheme's, or the accent.
    #[cfg_attr(not(feature = "editor"), allow(dead_code))]
    pub(crate) fn cursor(&self) -> Hsla {
        self.code.cursor.unwrap_or(self.accent)
    }

    /// The colour of a line's number — of the cursor's line, firmer: the app's scheme of code's, or the ink's.
    pub(crate) fn number(&self, current: bool) -> Hsla {
        if current {
            self.code.current_number.unwrap_or(self.ink)
        } else {
            self.code.numbers.unwrap_or(self.quiet)
        }
    }

    /// What a part on a card sees: the card's ink where the slab's would not read on it — a light card on a dark
    /// slab, a dark one on a light slab —, and what is chosen and the wells after it. On a card like its slab, the
    /// palette as it is.
    pub fn on_card(self) -> Self {
        if light_ground(self.card) == light_ground(self.slab) {
            return self;
        }
        let ink = self.card_ink;
        // What is chosen and the wells follow the card only where they followed the slab: colours the app gave them
        // (Q22) stay.
        let (chosen, chosen_ink) = if self.chosen == self.ink {
            (ink, ink_on(ink))
        } else {
            (self.chosen, self.chosen_ink)
        };
        let well = if self.well == grey(0., LIGHT_WELL) || self.well == grey(0., DARK_WELL) {
            if light_ground(self.card) {
                grey(0., LIGHT_WELL)
            } else {
                grey(0., DARK_WELL)
            }
        } else {
            self.well
        };
        Self {
            ink,
            quiet: self.card_quiet,
            chosen,
            chosen_ink,
            well,
            ..self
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
            // The wells sink below the slab as below the library's own of its lightness, unless given below.
            palette.well = if light_ground(slab) {
                grey(0., LIGHT_WELL)
            } else {
                grey(0., DARK_WELL)
            };
            palette.slab_edge = if light_ground(slab) {
                grey(1., 0.9)
            } else {
                grey(1., 0.08)
            };
            palette.ink = ink;
            palette.quiet = ink.opacity(QUIET);
            palette.chosen = ink;
            palette.chosen_ink = ink_on(ink);
            // The library's card stays as it is: its ink is the one that reads on it, not the slab's.
            let card_ink = ink_on(palette.card);
            palette.card_ink = card_ink;
            palette.card_quiet = card_ink.opacity(QUIET);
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

    /// The ground of a deep slab ([`super::Ground::Deep`]): the slab's own colour, a step darker, at the same
    /// see-through. It never crosses to the other side of the inks — the slab's ink must still read on it —, so a slab
    /// that cannot get darker without that stays as it is. The wells keep the strength they have on a slab, so on a
    /// deep one they stand out a little less; and through thin glass the desktop behind shows as much as on a slab,
    /// so the step is clearest on solid slabs.
    pub fn deep_slab(&self) -> Hsla {
        let deep = Hsla {
            l: (self.slab.l - DEEP_FALL).max(0.),
            ..self.slab
        };
        if light_ground(deep) == light_ground(self.slab) {
            deep
        } else {
            self.slab
        }
    }

    /// `element` as a card lying on a deep slab ([`super::Ground::Deep`]): a card's ground and ink, a fine edge and a
    /// light shadow — the row shown of a [`crate::parts::Shelf`], or of a list an app draws on such a slab itself. What
    /// is in it goes into an [`OnCard`]. The edge takes 1 px all round: the other rows leave it that room.
    pub fn lifted<E: Styled>(&self, element: E) -> E {
        let shade = BoxShadow::new(px(0.), px(LIFTED_DOWN), grey(0., LIFTED_SHADE));
        element
            .bg(self.card)
            .text_color(self.card_ink)
            .border_1()
            .border_color(self.card_ink.opacity(self.edge))
            .shadow(vec![shade.blur_radius(px(LIFTED_BLUR))])
    }

    /// The ground and the edge of what wears a tone — a notice of success, of care, of a failure —: the tone as a
    /// wash, so the words on it stay in the ink.
    pub fn tinted(&self, tone: Hsla) -> (Hsla, Hsla) {
        (tone.opacity(TONE_WASH), tone.opacity(TONE_EDGE))
    }

    /// The ground and the ink of what wears a hue the app gives — a label's colour, which an app may derive from its
    /// name —: the hue muted to a ground of the lightness of what it stands on, the words in a deep shade of the same
    /// hue that reads there (4.5 : 1, WCAG). `hue` goes round the wheel from 0 to 1 (red, yellow, green, blue, …);
    /// beyond, it goes round again.
    pub fn hued(&self, hue: f32) -> (Hsla, Hsla) {
        let hue = hue.rem_euclid(1.);
        // Light words mean a dark ground under them: the part's own, on a card or on a slab.
        let (ground, ink) = if light_ground(self.ink) {
            (HUED_DARK_GROUND, HUED_DARK_INK)
        } else {
            (HUED_LIGHT_GROUND, HUED_LIGHT_INK)
        };
        let ground = hsla(hue, ground.0, ground.1, 1.);
        (ground, readable(hsla(hue, ink.0, ink.1, 1.), ground))
    }

    /// The ground of the grips in the window's margin: not seen, yet not fully clear. macOS hands a click on a fully
    /// clear part of a window to the window under it, so a margin no slab's shadow reaches could not be taken hold of
    /// to resize the window (`docs/pitfalls.md`).
    pub fn grip_ground(&self) -> Hsla {
        grey(0., GRIP_ALPHA)
    }

    /// The colour of a chart's `index`th series: the ink first, then hues of one lightness that tell each other apart
    /// in both appearances — never the accent, which is kept for what lives. They go round after the last.
    pub fn series(&self, index: usize) -> Hsla {
        let Some(at) = index.checked_sub(1) else {
            return self.ink;
        };
        let hue = SERIES_HUES[at % SERIES_HUES.len()];
        let lightness = if self.dark { SERIES_DARK } else { SERIES_LIGHT };
        hsla(hue, SERIES_SATURATION, lightness, 1.)
    }

    /// The edge of a card whose ground is too close to its slab's to tell it apart — a white card on Papier's
    /// near-white slab —: a hairline of the card's ink. None where the card stands apart by its ground.
    pub fn card_edge(&self) -> Option<Hsla> {
        (contrast_ratio(self.card, self.slab) < CARDS_APART)
            .then(|| self.card_ink.opacity(self.edge))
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

    /// The glow round a part the size of a card where something lives: rings outside its edge, how far out each
    /// stands (px) and its colour, from the edge out.
    pub fn alive_halo(&self) -> impl Iterator<Item = (Pixels, Hsla)> + use<> {
        let accent = self.accent;
        ALIVE_HALO
            .into_iter()
            .map(move |(out, strength)| (px(out), accent.opacity(strength)))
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
    use gpui_kit::TestAppContext;

    use super::*;
    use crate::theme::Appearance;

    #[test]
    fn the_words_on_every_hue_read_on_both_grounds() {
        for dark in [false, true] {
            let palette = library(dark);
            for step in 0..40 {
                let (ground, ink) = palette.hued(step as f32 / 40.);
                assert!(
                    contrast_ratio(ink, ground) >= READABLE,
                    "hue {step}/40, dark {dark}: {}",
                    contrast_ratio(ink, ground)
                );
                assert_eq!(
                    light_ground(ground),
                    !dark,
                    "the ground keeps the side of the appearance"
                );
            }
        }
        assert_eq!(
            library(true).hued(1.25),
            library(true).hued(0.25),
            "the hue goes round"
        );
    }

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
            slab: grey(PAPER_SLAB, 1.),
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
            warning: hsla(0.1, 0.9, 0.5, 1.),
            success: hsla(0.38, 0.6, 0.4, 1.),
            scrim: grey(0., LIGHT_SCRIM),
            edge: EDGE,
            mark_edge: MARK_EDGE,
            contrast: false,
            code: CodeScheme::new(),
        }
    }

    /// The library's own palette, dressed in `appearance`, solid, with the system asking `needs`.
    fn dressed(
        appearance: Appearance,
        needs: super::super::Needs,
        cx: &mut TestAppContext,
    ) -> Palette {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            super::super::dress(appearance, Glass::default(), None, cx);
            super::super::set_needs(Some(needs), cx);
            Palette::of(cx)
        })
    }

    /// WCAG's least contrast for what marks a control's state (1.4.11).
    const MARKS: f32 = 3.;

    #[gpui_kit::test]
    fn an_apps_scheme_of_code_colours_its_kinds_and_its_ground_turns_every_colour_on_it_readable(
        cx: &mut TestAppContext,
    ) {
        use gpui_kit::FontWeight;

        use crate::parts::Token;
        use crate::shell::{CodeScheme, CodeTheme, Needs, TokenLook};

        let mocha = hsla(0.67, 0.2, 0.15, 1.);
        let mauve = hsla(0.75, 0.75, 0.8, 1.);
        let line = hsla(0.67, 0.2, 0.5, 1.);
        let scheme = CodeScheme::new()
            .ground(mocha)
            .numbers(line, mauve)
            .token(Token::Keyword, TokenLook::new().colour(mauve));
        let library = dressed(Appearance::Light, Needs::default(), cx);
        let (outside, inside) = cx.update(|cx| {
            assert_eq!(
                library.for_code(cx).code_ground(),
                library.well,
                "without a scheme, the library's"
            );
            crate::shell::code_theme(
                CodeTheme {
                    dark: CodeScheme::new(),
                    light: scheme,
                },
                cx,
            );
            (Palette::of(cx), on_code(cx, |cx| Palette::of(cx)))
        });
        assert_eq!(
            outside.code,
            CodeScheme::new(),
            "away from code's ground, the library's looks"
        );
        assert_eq!(Token::Keyword.look(&outside).color, None);
        assert_eq!(inside.code_ground(), mocha);
        assert!(
            inside.dark,
            "a dark ground of the app's on Papier draws as a dark one"
        );
        for (colour, what) in [
            (inside.ink, "text"),
            (inside.success, "a string"),
            (inside.warning, "a number"),
            (inside.danger, "a removed line's sign"),
        ] {
            assert!(
                contrast_ratio(colour, mocha) >= READABLE,
                "{what} reads on the app's ground"
            );
        }
        assert_eq!(inside.number(false), line);
        assert_eq!(inside.number(true), mauve);
        let keyword = Token::Keyword.look(&inside);
        assert_eq!(keyword.color, Some(mauve));
        assert_eq!(
            keyword.font_weight,
            Some(FontWeight::SEMIBOLD),
            "the library's weight stays"
        );
    }

    #[test]
    fn a_flat_editor_draws_only_the_ground_of_the_apps_scheme() {
        let mut palette = library(false);
        assert_eq!(palette.own_ground(false), Some(palette.well));
        assert_eq!(palette.own_ground(true), None);
        let mocha = hsla(0.67, 0.2, 0.15, 1.);
        palette.code = CodeScheme::new().ground(mocha);
        assert_eq!(palette.own_ground(true), Some(mocha));
        assert_eq!(palette.own_ground(false), Some(mocha));
    }

    #[test]
    fn a_character_under_a_block_takes_the_ground_unless_it_would_not_read() {
        let white = grey(1., 1.);
        assert_eq!(letter_on(grey(0.1, 1.), white), white);
        let pale = grey(0.8, 1.);
        assert_eq!(letter_on(pale, white), grey(DARK_INK, 1.));
    }

    #[gpui_kit::test]
    fn what_covers_words_is_opaque_and_the_colour_of_what_it_lies_on(cx: &mut TestAppContext) {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let palette = dressed(appearance, super::super::Needs::default(), cx);
            let (flat, sunk, carded) = cx.update(|cx| {
                let flat = palette.solid_ground(None, cx);
                let sunk = palette.solid_ground(Some(palette.well), cx);
                cx.default_global::<OnCards>().0 += 1;
                let carded = palette.solid_ground(None, cx);
                cx.default_global::<OnCards>().0 -= 1;
                (flat, sunk, carded)
            });
            assert_eq!(
                flat,
                palette.slab.alpha(1.),
                "the slab's colour, without its glass"
            );
            assert_eq!(carded, palette.card.alpha(1.), "on a card, the card's");
            assert_eq!(sunk.a, 1.);
            assert!(sunk.l < flat.l, "a well a shade below its slab");
            for ground in [flat, sunk, carded] {
                assert!(
                    contrast_ratio(palette.ink, ground) >= READABLE,
                    "words composed over the text read, {appearance:?}"
                );
                assert!(
                    contrast_ratio(letter_on(palette.accent, ground), palette.accent) >= 3.,
                    "the character under a block cursor reads, {appearance:?}"
                );
            }
        }
    }

    #[gpui_kit::test]
    fn the_words_of_code_read_on_a_slab_as_they_do_on_its_well(cx: &mut TestAppContext) {
        use crate::parts::Token;

        for appearance in [Appearance::Light, Appearance::Dark] {
            for more_contrast in [false, true] {
                let asked = super::super::Needs {
                    more_contrast,
                    solid: true,
                    ..Default::default()
                };
                let palette = dressed(appearance, asked, cx);
                for token in [
                    Token::String,
                    Token::Comment,
                    Token::Number,
                    Token::Type,
                    Token::Property,
                    Token::Punctuation,
                    Token::Bracket(0),
                    Token::Bracket(1),
                    Token::Bracket(2),
                ] {
                    let colour = token.look(&palette).color.unwrap_or(palette.ink);
                    let on_slab = contrast_ratio(colour, palette.slab);
                    let on_well = contrast_ratio(colour, laid(palette.well, palette.slab));
                    assert!(
                        on_slab >= READABLE.min(on_well),
                        "{token:?}, {appearance:?}, contrast {more_contrast}: {on_slab:.2} : 1 on the slab, \
                         {on_well:.2} : 1 on the well"
                    );
                }
            }
        }
    }

    #[gpui_kit::test]
    fn words_marks_and_fields_read_on_every_ground_and_more_so_under_more_contrast(
        cx: &mut TestAppContext,
    ) {
        for more_contrast in [false, true] {
            let asked = super::super::Needs {
                more_contrast,
                solid: true,
                ..Default::default()
            };
            for appearance in [Appearance::Light, Appearance::Dark] {
                let palette = dressed(appearance, asked, cx);
                assert_eq!(palette.contrast, more_contrast);
                let words = vec![
                    (palette.quiet, palette.slab, "quiet words on a slab"),
                    (palette.card_quiet, palette.card, "quiet words on a card"),
                    (
                        palette.rail_quiet,
                        palette.rail_top,
                        "a page's name in the rail",
                    ),
                    (palette.ink, palette.card, "words on a card"),
                    (
                        palette.accent_ink,
                        palette.accent,
                        "the primary action's words",
                    ),
                    (palette.danger, palette.card, "a warning's words on a card"),
                ];
                for (ink, ground, what) in words {
                    let seen = contrast_ratio(ink, ground);
                    assert!(
                        seen >= READABLE,
                        "{what}, {appearance:?}, contrast {more_contrast}: {seen:.2} : 1"
                    );
                }
                let mark = contrast_ratio(palette.ink.opacity(palette.mark_edge), palette.card);
                assert!(
                    mark >= MARKS,
                    "an empty check's edge, {appearance:?}: {mark:.2} : 1"
                );
                // A field's bounds are drawn over its well, and seen against the ground round it.
                for ground in [palette.card, palette.slab] {
                    let edge = laid(crate::parts::bounds(&palette), laid(palette.well, ground));
                    let seen = contrast_ratio(edge, ground);
                    assert!(
                        seen >= MARKS,
                        "a field's bounds, {appearance:?}: {seen:.2} : 1"
                    );
                }
            }
        }
    }

    #[gpui_kit::test]
    fn papiers_white_cards_on_its_near_white_slabs_wear_a_hairline_and_graphits_need_none(
        cx: &mut TestAppContext,
    ) {
        let asked = super::super::Needs {
            solid: true,
            ..Default::default()
        };
        let papier = dressed(Appearance::Light, asked, cx);
        assert_eq!(papier.slab, grey(PAPER_SLAB, 1.));
        let edge = papier
            .card_edge()
            .expect("a white card on Papier's slab is told apart by its edge");
        let seen = contrast_ratio(edge, papier.card);
        assert!(seen > 1.2, "the hairline shows on the card: {seen:.2} : 1");
        let graphit = dressed(Appearance::Dark, asked, cx);
        assert_eq!(
            graphit.card_edge(),
            None,
            "Graphit's cards stand a step lighter than its slabs"
        );
    }

    #[test]
    fn more_contrast_makes_the_faint_strong_and_leaves_the_rest() {
        for dark in [false, true] {
            let (plain, strong) = (library(dark), library(dark).contrasted());
            assert!(strong.contrast);
            assert!(strong.quiet.a > plain.quiet.a, "quiet words read");
            assert!(
                strong.quiet.a < strong.ink.a,
                "and stay a step below the ink"
            );
            assert!(strong.edge > plain.edge && strong.mark_edge > plain.mark_edge);
            assert!(strong.well.a > plain.well.a);
            assert_eq!((strong.ink, strong.card), (plain.ink, plain.card));
            assert_eq!(
                (strong.accent.h, strong.accent.s),
                (plain.accent.h, plain.accent.s),
                "the accent stays orange, only deeper or brighter"
            );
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
    fn a_deep_slab_is_darker_than_a_slab_in_both_appearances_and_keeps_its_see_through() {
        for dark in [true, false] {
            let palette = library(dark);
            let deep = palette.deep_slab();
            assert!(
                deep.l < palette.slab.l,
                "deeper on {}",
                if dark { "Graphit" } else { "Papier" }
            );
            assert_eq!(deep.a, palette.slab.a);
            assert_eq!(light_ground(deep), light_ground(palette.slab));
        }
        let mut see_through = library(true);
        see_through.slab = see_through.slab.opacity(0.6);
        assert_eq!(see_through.deep_slab().a, 0.6);
    }

    #[test]
    fn a_deep_slab_never_takes_the_other_ink() {
        // A grey just on the light side of the inks: a step darker would ask for the light ink.
        let edge = (0..=1000)
            .map(|step| step as f32 / 1000.)
            .find(|&l| light_ground(grey(l, 1.)))
            .expect("some grey is light");
        let mut palette = library(false);
        palette.slab = grey(edge, 1.);
        assert_eq!(palette.deep_slab(), palette.slab);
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
            grey(DARK_INK, 1.),
            "the library's white card keeps the ink that reads on it"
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

    #[test]
    fn a_light_card_on_a_dark_slab_gives_its_parts_the_card_s_ink_and_wells() {
        let palette = library(false).coloured(
            Colours {
                slab: Some(hsla(0.62, 0.3, 0.2, 1.)),
                card: Some(grey(0.98, 1.)),
                ..Colours::default()
            },
            1.,
            1.,
            1.,
        );
        assert_eq!(
            palette.well,
            grey(0., DARK_WELL),
            "a dark slab's wells sink as Graphit's"
        );
        let card = palette.on_card();
        assert_eq!(card.ink, grey(DARK_INK, 1.));
        assert_eq!(card.chosen, grey(DARK_INK, 1.));
        assert_eq!(card.chosen_ink, grey(LIGHT_INK, 1.));
        assert_eq!(card.well, grey(0., LIGHT_WELL));
    }

    #[test]
    fn a_card_like_its_slab_leaves_the_palette_as_it_is() {
        let palette = library(false);
        let card = palette.on_card();
        assert_eq!(card.ink, palette.ink);
        assert_eq!(card.well, palette.well);
        assert_eq!(card.chosen, palette.chosen);
    }

    #[test]
    fn on_a_card_the_app_s_own_chosen_and_wells_stay() {
        let blue = hsla(0.6, 0.7, 0.45, 1.);
        let well = hsla(0.6, 0.2, 0.5, 0.2);
        let palette = library(false)
            .coloured(
                Colours {
                    slab: Some(hsla(0.62, 0.3, 0.2, 1.)),
                    chosen: Some(blue),
                    well: Some(well),
                    ..Colours::default()
                },
                1.,
                1.,
                1.,
            )
            .on_card();
        assert_eq!(palette.ink, grey(DARK_INK, 1.), "the white card's ink");
        assert_eq!(palette.chosen, blue);
        assert_eq!(palette.well, well);
    }
}
