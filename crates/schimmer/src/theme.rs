//! The family's look on gpui-kit: Graphit (dark) and Papier (light), the colours of Axiomata's themes of the same names,
//! and the appearance the owner picks — the system's, or one of the two always.
//!
//! The accent rule holds here as in Axiomata: orange only where something lives, works or needs the owner (the one
//! primary action, the caret, progress); a selection is a neutral tint, never orange — but one that shows: a chosen
//! button (`button.active.background`, which gpui-kit paints for "selected" and "pressed" alike) is the foreground at
//! about a fifth, where gpui-kit's own fallback differed from an unchosen one by a shade the owner could not see.
//!
//! **Glass** (H9): the window's ground lets the desktop through, blurred by macOS itself (`NSVisualEffectView`, whose
//! strength the system fixes); the ground, the sidebar and the title bar are see-through to the degree the owner sets.
//! Fields, menus and dialogs keep their solid colours, so text never sits on the moving desktop alone. gpui-kit lays
//! the theme's background under every window, solid; [`clear_ground`] takes that one layer away, and the app's view
//! paints the see-through ground itself — the theme's background stays solid for the dialogs and sheets drawn on it.

use std::rc::Rc;

use gpui_kit::component::{Theme, ThemeConfig, ThemeMode, ThemeSet};
use gpui_kit::{App, Hsla, Pixels, Window, WindowBackgroundAppearance, px};
use serde::{Deserialize, Serialize};

/// The two themes as gpui-kit reads them.
pub(crate) const THEMES: &str = include_str!("theme.json");

/// An icon in a list or a button (Axiomata's `--ax-icon-md`): larger than Zed's, which the owner finds too small.
pub const ICON: Pixels = px(16.);
/// An icon that leads a page or an empty state (`--ax-icon-xl`).
pub const ICON_LARGE: Pixels = px(24.);
/// The width of the navigation on the left.
pub const SIDEBAR_WIDTH: Pixels = px(232.);
/// The space around a page's content.
pub const PAGE_PADDING: Pixels = px(32.);

/// Which of the two themes is shown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    /// The system's appearance, following it when it changes.
    #[default]
    System,
    Light,
    Dark,
}

impl Appearance {
    /// Every choice in the order a picker shows them.
    pub const ALL: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];
}

/// How far the glass may go, as the opacity of its surfaces in percent: below 40 text on it gets hard to read, at 100
/// it is solid.
pub const GLASS_OPACITY: std::ops::RangeInclusive<u8> = 40..=100;

/// The glass the owner chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Glass {
    /// Whether the desktop shows through at all.
    pub on: bool,
    /// How solid the see-through surfaces are, in percent ([`GLASS_OPACITY`]).
    pub opacity: u8,
}

impl Default for Glass {
    fn default() -> Self {
        Self {
            on: true,
            opacity: 70,
        }
    }
}

impl Glass {
    /// What the window's own background is: blurred while the glass is on.
    pub fn window_background(&self) -> WindowBackgroundAppearance {
        if self.on {
            WindowBackgroundAppearance::Blurred
        } else {
            WindowBackgroundAppearance::Opaque
        }
    }

    /// This glass with its opacity inside [`GLASS_OPACITY`], as a stored value may lie outside it.
    pub fn clamped(self) -> Self {
        Self {
            opacity: self
                .opacity
                .clamp(*GLASS_OPACITY.start(), *GLASS_OPACITY.end()),
            ..self
        }
    }

    /// The opacity of a see-through surface, 0–1; 1 without glass.
    fn alpha(&self) -> f32 {
        if self.on {
            f32::from(
                self.opacity
                    .clamp(*GLASS_OPACITY.start(), *GLASS_OPACITY.end()),
            ) / 100.0
        } else {
            1.0
        }
    }

    /// `colour` as a see-through surface of this glass.
    pub fn surface(&self, colour: Hsla) -> Hsla {
        colour.opacity(self.alpha())
    }
}

/// Takes away the solid ground gpui-kit lays under `window`'s content (its root's background), so the window's own
/// view decides what shows through. Call once, after the window opened; the view must then paint its ground itself.
pub fn clear_ground(window: &mut Window, cx: &mut App) {
    if let Some(Some(root)) = window.root::<gpui_kit::base::Root>() {
        root.update(cx, |root, cx| {
            use gpui_kit::Styled as _;
            root.style().background = Some(gpui_kit::transparent_black().into());
            cx.notify();
        });
    }
}

/// Graphit and Papier, read from the embedded file.
///
/// # Panics
/// Only if the embedded file is broken, which the tests rule out.
fn configs() -> (Rc<ThemeConfig>, Rc<ThemeConfig>) {
    let set: ThemeSet = serde_json::from_str(THEMES).expect("the embedded theme file parses");
    let mut dark = None;
    let mut light = None;
    for config in set.themes {
        if config.mode.is_dark() {
            dark = Some(Rc::new(config));
        } else {
            light = Some(Rc::new(config));
        }
    }
    (
        dark.expect("the theme file has a dark theme"),
        light.expect("the theme file has a light theme"),
    )
}

/// Makes Graphit and Papier the themes gpui-kit switches between. Call once, after `gpui_kit::init`.
pub fn install(cx: &mut App) {
    let (dark, light) = configs();
    Theme::update(cx, |theme| {
        theme.dark_theme = dark;
        theme.light_theme = light;
    });
}

/// Shows `appearance` — one of the two themes always, or the one the system's appearance asks for — through `glass`.
/// The theme is loaded anew each time, so the glass never thins an already thinned colour.
pub fn apply(appearance: Appearance, glass: Glass, mut window: Option<&mut Window>, cx: &mut App) {
    match appearance {
        Appearance::System => Theme::sync_system_appearance(window.as_deref_mut(), cx),
        Appearance::Light => Theme::change(ThemeMode::Light, window.as_deref_mut(), cx),
        Appearance::Dark => Theme::change(ThemeMode::Dark, window.as_deref_mut(), cx),
    }
    if glass.on {
        Theme::update(cx, |theme| {
            theme.sidebar = glass.surface(theme.sidebar);
            theme.title_bar = glass.surface(theme.title_bar);
        });
    }
    if let Some(window) = window {
        window.set_background_appearance(glass.window_background());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_file_has_one_dark_and_one_light_theme() {
        let (dark, light) = configs();
        assert_eq!(dark.name.as_ref(), "Graphit");
        assert_eq!(light.name.as_ref(), "Papier");
    }

    #[test]
    fn glass_thins_a_surface_within_its_bounds_and_off_leaves_it() {
        let colour = gpui_kit::hsla(0.1, 0.2, 0.3, 1.0);
        let glass = |on, opacity| Glass { on, opacity };
        assert!((glass(true, 70).surface(colour).a - 0.7).abs() < 1e-6);
        assert!(
            (glass(true, 5).surface(colour).a - 0.4).abs() < 1e-6,
            "never below 40 %"
        );
        assert_eq!(glass(false, 50).surface(colour), colour);
        assert_eq!(
            glass(false, 50).window_background(),
            WindowBackgroundAppearance::Opaque
        );
        assert_eq!(
            Glass::default().window_background(),
            WindowBackgroundAppearance::Blurred
        );
    }

    #[test]
    fn an_appearance_is_stored_as_a_plain_word() {
        assert_eq!(
            serde_json::to_string(&Appearance::Dark).unwrap(),
            "\"dark\""
        );
        let read: Appearance = serde_json::from_str("\"system\"").unwrap();
        assert_eq!(read, Appearance::System);
    }
}
