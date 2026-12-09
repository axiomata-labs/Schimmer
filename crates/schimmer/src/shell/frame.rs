//! The window's frame where the app draws it itself — Linux, under Wayland and X11 alike, and Windows. On Linux the
//! system draws no frame round a window that asks for none (client-side decorations): the slabs float over the
//! desktop as on macOS, and the window's three keys — close, minimise, maximise — are drawn by the shell, in the room
//! it keeps for macOS's own buttons. gpui-kit lays its own frame round every such window — a band for a shadow and
//! for resizing, told to the compositor, and a line inside it (`docs/pitfalls.md`) —; the shell and the overlays
//! stand inside it ([`room`]). On Windows the system draws no title bar either, and finds the window's parts by
//! asking where the pointer is: the gaps are its title bar and the drawn keys its own ([`ASKED_PARTS`]).

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::Icon;
use gpui_kit::*;

use super::Palette;
use crate::parts::{HOVER_VEIL, PRESS_VEIL, veiled};
use crate::ring::KeyedRing as _;

/// Whether the app draws the window's frame itself: on Linux and the BSDs, where the system offers to leave it to
/// the app, and on Windows, where the shell hides the system's title bar. macOS draws its own buttons over the shell.
pub const DRAWN_FRAME: bool = cfg!(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "windows"
));

/// Whether the system finds the window's own parts by asking where the pointer is (Windows): the gaps are the title
/// bar it moves the window by, the keys are its close, minimise and maximise — so it snaps, maximises on a double
/// click and opens its menu on a right click itself. What lies over a gap must keep the pointer from it ([`over_gap`]).
pub(super) const ASKED_PARTS: bool = cfg!(target_os = "windows");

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
        let words = crate::lang::words();
        Self::new(words.close, words.minimize, words.maximize)
    }
}

/// Whether this window's frame is the app's to draw: asked of the system, which may still give a frame of its own
/// (a compositor without client-side decorations).
pub(super) fn drawn(window: &Window) -> bool {
    ASKED_PARTS
        || (DRAWN_FRAME && matches!(window.window_decorations(), Decorations::Client { .. }))
}

/// Makes `surface` — a slab, the rail, a float, a key — keep the pointer from the gap under it where the system asks
/// where the pointer is (Windows): the first of the window's parts under the pointer wins, and the gap's is the
/// window's title bar.
pub(super) fn over_gap<E: InteractiveElement>(surface: E) -> E {
    if ASKED_PARTS {
        surface.occlude()
    } else {
        surface
    }
}

/// Makes `bar` a title bar where the system asks where the pointer is (Windows): pressed there, the window moves.
/// What stands in it and is pressed keeps the pointer for itself ([`over_gap`]).
pub(super) fn title_bar(bar: Stateful<Div>) -> Stateful<Div> {
    if ASKED_PARTS {
        bar.window_control_area(WindowControlArea::Drag)
    } else {
        bar
    }
}

/// The ground under everything in the shell where the system asks where the pointer is (Windows): the window's title
/// bar, wherever no slab, rail or float lies over it.
pub(super) fn gap_ground() -> Option<AnyElement> {
    ASKED_PARTS.then(|| {
        div()
            .id("schimmer-gap")
            .absolute()
            .inset_0()
            .window_control_area(WindowControlArea::Drag)
            .into_any_element()
    })
}

/// The line gpui-kit draws round a window whose frame is the app's (Linux), inside its band, px — see-through here
/// (`dress.rs`), its room kept all the same. gpui-component 0.12.0 keeps it private (`BORDER_SIZE`): checked again
/// at every version step of gpui-kit.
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
                    let area = match key {
                        WindowKey::Close => WindowControlArea::Close,
                        WindowKey::Minimize => WindowControlArea::Min,
                        WindowKey::Maximize => WindowControlArea::Max,
                    };
                    let button = BaseButton::new(id)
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
                        // The press is the key's: the gap under it would move the window. On Windows the system
                        // must see it: a press the app answers is no press of the system's key any more.
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            if !ASKED_PARTS {
                                cx.stop_propagation();
                            }
                        })
                        // A right click on a key is no right click on the gap: no window menu.
                        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                        .on_click({
                            let close_request = close_request.clone();
                            move |event, window, cx| {
                                // On Windows the system answers the pointer itself — and asks the app before it
                                // closes —; the keyboard's Enter and Space are the shell's to answer everywhere.
                                if ASKED_PARTS && !event.is_keyboard() {
                                    return;
                                }
                                cx.stop_propagation();
                                key.press(close_request.as_ref(), window, cx);
                            }
                        })
                        // A screen reader's press is no pointer's: the system never sees it, the shell answers.
                        .on_a11y_action(AccessibleAction::Click, {
                            let close_request = close_request.clone();
                            move |_, window, cx| key.press(close_request.as_ref(), window, cx)
                        })
                        .keyed_ring(focused, window, cx)
                        .child(Icon::new(icon).size_3().text_color(ink));
                    // On Windows the system presses them: it asks the app before it closes, and shows its snap
                    // layouts over the maximise key.
                    if ASKED_PARTS {
                        button
                            .window_control_area(area)
                            .occlude()
                            .into_any_element()
                    } else {
                        button.into_any_element()
                    }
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
