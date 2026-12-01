//! The window's frame where the app draws it itself — Linux, under Wayland and X11 alike. There the system draws no
//! frame round a window that asks for none (client-side decorations): the slabs float over the desktop as on macOS,
//! and the window's three keys — close, minimise, maximise — are drawn by the shell, in the room it keeps for macOS's
//! own buttons. gpui-kit lays its own frame round every such window — a band for a shadow and for resizing, told to
//! the compositor, and a line inside it (`docs/pitfalls.md`) —; the shell and the overlays stand inside it
//! ([`room`]).

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::Icon;
use gpui_kit::*;

use super::Palette;
use crate::parts::{HOVER_VEIL, PRESS_VEIL, veiled};
use crate::ring::KeyedRing as _;

/// Whether the app draws the window's frame itself: on Linux and the BSDs, where the system offers to leave it to
/// the app. macOS draws its own buttons over the shell; Windows keeps its frame (`docs/pitfalls.md`).
pub const DRAWN_FRAME: bool = cfg!(any(target_os = "linux", target_os = "freebsd"));

/// The side of each of the window's keys, and the room between them, px: three of them fill the room the shell keeps
/// for macOS's buttons (`LIGHTS_WIDTH`).
const KEY_SIDE: f32 = 16.;
const KEY_GAP: f32 = 6.;
/// How far above the buttons' place on macOS the drawn keys start, px: macOS's buttons are smaller and stand lower.
const KEY_LIFT: f32 = 2.;

/// What a screen reader calls the window's keys: the app's words ("Schließen", "Minimieren", "Maximieren").
#[derive(Clone, Debug)]
pub struct WindowKeyNames {
    pub(super) close: SharedString,
    pub(super) minimize: SharedString,
    pub(super) maximize: SharedString,
}

impl WindowKeyNames {
    /// The names of the keys that close, minimise and maximise the window.
    pub fn new(
        close: impl Into<SharedString>,
        minimize: impl Into<SharedString>,
        maximize: impl Into<SharedString>,
    ) -> Self {
        Self {
            close: close.into(),
            minimize: minimize.into(),
            maximize: maximize.into(),
        }
    }
}

impl Default for WindowKeyNames {
    fn default() -> Self {
        Self::new("Close", "Minimize", "Maximize")
    }
}

/// Whether this window's frame is the app's to draw: asked of the system, which may still give a frame of its own
/// (a compositor without client-side decorations).
pub(super) fn drawn(window: &Window) -> bool {
    DRAWN_FRAME && matches!(window.window_decorations(), Decorations::Client { .. })
}

/// The line gpui-kit draws round a window whose frame is the app's (Linux), inside its band, px. gpui-component
/// 0.9.0 keeps it private (`BORDER_SIZE`): checked again at every version step of gpui-kit.
const FRAME_LINE: f32 = 1.;

/// Asked before the window is closed by the close key the shell draws: `false` keeps it open.
pub(super) type CloseRequest = Rc<dyn Fn(&mut Window, &mut App) -> bool>;

/// The window's room for the app: the whole window, or — where the app draws the frame (Linux) — what lies inside
/// the frame gpui-kit lays round every such window: a band for its shadow and resizing, and a line. The shell and
/// whatever covers the window (a dialog, a sheet, the light box) stand in it; elsewhere the band is none.
pub fn room(window: &Window) -> Bounds<Pixels> {
    let tiling = match window.window_decorations() {
        Decorations::Client { tiling } => Some(tiling),
        Decorations::Server => None,
    };
    room_from(
        window.viewport_size(),
        gpui_kit::component::window_paddings(window),
        tiling,
    )
}

/// The room inside `viewport` once gpui-kit's `band` is taken off, and — for a window whose frame is the app's, tiled
/// as `tiling` says — its line on every side not against the screen's edge.
fn room_from(
    viewport: Size<Pixels>,
    mut band: Edges<Pixels>,
    tiling: Option<Tiling>,
) -> Bounds<Pixels> {
    if let Some(tiling) = tiling {
        let line = |tiled: bool| if tiled { px(0.) } else { px(FRAME_LINE) };
        band.top += line(tiling.top);
        band.bottom += line(tiling.bottom);
        band.left += line(tiling.left);
        band.right += line(tiling.right);
    }
    Bounds {
        origin: point(band.left, band.top),
        size: size(
            viewport.width - band.left - band.right,
            viewport.height - band.top - band.bottom,
        ),
    }
}

/// The window's keys at `at` (where macOS's buttons would stand): close, then minimise and maximise where the system
/// lets the window be.
pub(super) fn window_keys(
    at: (f32, f32),
    names: &WindowKeyNames,
    close_request: Option<CloseRequest>,
    palette: &Palette,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let controls = window.window_controls();
    let keys = [
        (
            "schimmer-window-close",
            IconName::Close,
            names.close.clone(),
            true,
            WindowKey::Close,
        ),
        (
            "schimmer-window-minimize",
            IconName::Minus,
            names.minimize.clone(),
            controls.minimize,
            WindowKey::Minimize,
        ),
        (
            "schimmer-window-maximize",
            IconName::Maximize,
            names.maximize.clone(),
            controls.maximize,
            WindowKey::Maximize,
        ),
    ];
    let ground = palette.rail_ring;
    let (hover, held) = (veiled(ground, HOVER_VEIL), veiled(ground, PRESS_VEIL));
    let ink = palette.rail_quiet;
    div()
        .absolute()
        .left(px(at.0))
        .top(px(at.1 - KEY_LIFT))
        .flex()
        .gap(px(KEY_GAP))
        .children(
            keys.into_iter()
                .filter(|key| key.3)
                .map(|(id, icon, name, _, key)| {
                    let focus = super::focus_of(&ElementId::from(id), window, cx);
                    let focused = focus.is_focused(window);
                    BaseButton::new(id)
                        .track_focus(&focus)
                        .accessibility_label(name.clone())
                        .tooltip(move |window, cx| {
                            crate::parts::Tip::new(name.clone()).build(window, cx)
                        })
                        .size(px(KEY_SIDE))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(ground)
                        .cursor_pointer()
                        .hover(move |style| style.bg(hover))
                        .active(move |style| style.bg(held))
                        // The press is the key's: the gap under it would move the window.
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        // A right click on a key is no right click on the gap: no window menu.
                        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .on_click({
                            let close_request = close_request.clone();
                            move |_, window, cx| {
                                cx.stop_propagation();
                                key.press(close_request.as_ref(), window, cx);
                            }
                        })
                        .keyed_ring(focused, window, cx)
                        .child(Icon::new(icon).size_3().text_color(ink))
                        .into_any_element()
                }),
        )
        .into_any_element()
}

/// What a window key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WindowKey {
    Close,
    Minimize,
    Maximize,
}

impl WindowKey {
    fn press(self, close_request: Option<&CloseRequest>, window: &mut Window, cx: &mut App) {
        match self {
            // Asked first, as the system asks before its own close: unsaved work may keep the window.
            Self::Close => {
                if close_request.is_none_or(|ask| ask(window, cx)) {
                    window.remove_window();
                }
            }
            Self::Minimize => window.minimize_window(),
            Self::Maximize => window.zoom_window(),
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Edges, Tiling, px, size};

    use super::{FRAME_LINE, room_from};

    #[test]
    fn the_room_lies_inside_gpui_kit_s_band_and_line_where_the_frame_is_the_app_s() {
        let viewport = size(px(1280.), px(800.));
        let whole = room_from(viewport, Edges::all(px(0.)), None);
        assert_eq!(
            (whole.origin.x, whole.size),
            (px(0.), viewport),
            "the system's frame: the whole window"
        );

        let band = px(20.);
        let framed = room_from(viewport, Edges::all(band), Some(Tiling::default()));
        let inset = band + px(FRAME_LINE);
        assert_eq!((framed.origin.x, framed.origin.y), (inset, inset));
        assert_eq!(
            framed.size,
            size(px(1280.) - inset * 2., px(800.) - inset * 2.)
        );

        // Tiled to the left half: no band and no line against the screen's edge.
        let left = Tiling {
            left: true,
            top: true,
            bottom: true,
            right: false,
        };
        let band = Edges {
            left: px(0.),
            top: px(0.),
            bottom: px(0.),
            right: px(20.),
        };
        let tiled = room_from(viewport, band, Some(left));
        assert_eq!((tiled.origin.x, tiled.origin.y), (px(0.), px(0.)));
        assert_eq!(tiled.size, size(px(1280. - 20. - FRAME_LINE), px(800.)));
    }
}
