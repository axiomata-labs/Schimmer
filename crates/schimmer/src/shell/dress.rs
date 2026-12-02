//! The family's themes (Graphit, Papier — [`crate::theme`]) dressed for the slabs: what gpui-kit still draws with
//! beneath Schimmer's own parts — its text input, tooltips, the scrollbar, the focus ring — gets see-through fills,
//! edges that catch light and softer corners, so it sits on a slab as Schimmer's parts do.

use crate::theme::{self, Appearance, Glass};
use gpui_kit::component::Theme;
use gpui_kit::*;

/// The corner of a button and of a field: a small button becomes a pill.
const RADIUS: Pixels = px(13.);
/// Below this opacity of the glass, in percent, quiet words are drawn firmer.
const THIN_GLASS: u8 = 55;
/// The corner of a menu and of a dialog.
const RADIUS_LARGE: Pixels = px(18.);

/// Shows `appearance` through `glass`, as [`crate::theme::apply`] does, and dresses the theme for the slabs. The
/// theme is loaded anew each time, so nothing is thinned twice.
pub(super) fn theme(
    appearance: Appearance,
    glass: Glass,
    window: Option<&mut Window>,
    cx: &mut App,
) {
    theme::apply(appearance, glass, window, cx);
    Theme::update(cx, |theme| {
        let dark = theme.is_dark();
        let ink = theme.foreground;
        // Light on Graphit, the warm ink on Papier: what a see-through fill or edge is made of.
        let veil = |on_dark: f32, on_light: f32| {
            if dark {
                hsla(0., 0., 1., on_dark)
            } else {
                ink.opacity(on_light)
            }
        };
        theme.radius = RADIUS;
        theme.radius_lg = RADIUS_LARGE;
        // Menus and dialogs float: they cast a shadow.
        theme.shadow = true;
        theme.border = veil(0.10, 0.12);
        theme.input = veil(0.17, 0.22);
        theme.secondary = veil(0.07, 0.05);
        theme.secondary_hover = veil(0.11, 0.08);
        theme.secondary_active = veil(0.15, 0.12);
        theme.accent = veil(0.08, 0.06);
        theme.muted = veil(0.06, 0.05);
        theme.list_hover = veil(0.055, 0.05);
        theme.scrollbar_thumb = veil(0.22, 0.24);
        theme.scrollbar_thumb_hover = veil(0.34, 0.36);
        // Quiet words lie on glass, with whatever shines through behind them: the ink thinned reads better there
        // than the theme's grey, which was mixed for a solid ground.
        // Where the owner set the glass thin, more shines through behind them: they stand a little firmer there.
        let thin = glass.on && glass.opacity < THIN_GLASS;
        theme.muted_foreground = ink.opacity(match (dark, thin) {
            (true, true) => 0.80,
            (true, false) => 0.72,
            (false, _) => 0.70,
        });
        // Where the keyboard is: neutral, and bright enough to be seen on glass.
        theme.ring = ink.opacity(0.6);
        // A slider sets a measure; nothing lives there: its bar is neutral.
        theme.slider_bar = ink.opacity(0.55);
        // The line gpui-kit draws round a window whose frame is the app's (Linux): the slabs float over the desktop
        // as on macOS, with no line round the window. Its room stays kept (`shell::room`).
        theme.window_border = transparent_black();
    });
}
