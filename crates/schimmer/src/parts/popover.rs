//! A popover and a dialog: a sheet over the page, asked for by the app. The popover hangs from what opened it — a key —
//! and holds a little more about it, or a few settings; a press beside it or Escape closes it. The dialog stands in
//! the middle of the window over a dimmed page and asks one thing before going on; the Tab key stays in it, and
//! Escape or a press on the dimmed page closes it. Both are controlled: the owner keeps whether they are open and is
//! told when they ask to close. Opened, the focus goes into them; closed, back where it was.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::grown;
use super::overlay::{HANG, SHEET_CORNER, WINDOW_ROOM, sheet};
use super::reading::interface;
use crate::motion::{RISE, Turning};
use crate::shell::{MARGIN, OnCard, Palette, SLAB_RADIUS};

/// The room inside a popover and a dialog, px.
const POPOVER_PAD: f32 = 14.;
const DIALOG_PAD: f32 = 24.;
/// A dialog's width, and the room between its title, its words and its keys, px.
const DIALOG_WIDTH: f32 = 420.;
const DIALOG_GAP: f32 = 16.;
const KEYS_GAP: f32 = 8.;

type Closed = Rc<dyn Fn(&mut Window, &mut App)>;

/// What an overlay keeps from frame to frame.
pub(super) struct OverlayState {
    turning: Turning,
    pub(super) focus: FocusHandle,
    /// Where the focus was before it opened: it goes back there.
    before: Option<FocusHandle>,
    /// Where what it hangs from stood when last laid out.
    at: Rc<Cell<Bounds<Pixels>>>,
    /// Whether the focus went into it since it opened: once it leaves, a popover asks to close.
    entered: bool,
}

/// The state of the overlay `id`, turned to `open` — the focus into it as it opens, and back as it closes — and how
/// far it has come.
pub(super) fn turned(
    id: &ElementId,
    open: bool,
    into: Option<FocusHandle>,
    window: &mut Window,
    cx: &mut App,
) -> (Entity<OverlayState>, f32) {
    let state = window.use_keyed_state((id.clone(), "overlay"), cx, |_, cx| OverlayState {
        turning: Turning::default(),
        focus: cx.focus_handle(),
        before: None,
        at: Rc::default(),
        entered: false,
    });
    if state.read(cx).turning.open != open {
        let focused = window.focused(cx);
        let (focus, before) = state.update(cx, |state, _| {
            state.turning.turn(open);
            state.entered = false;
            if open {
                state.before = focused;
            }
            // Opening keeps where the focus was; closing hands it back.
            (
                state.focus.clone(),
                if open { None } else { state.before.take() },
            )
        });
        let entering = state.clone();
        // The focus moves once this frame is drawn: the sheet's focus is tracked by then. Going, it goes back only if
        // it is still the overlay's — whatever was pressed to close it, and took the focus, keeps it.
        window.defer(cx, move |window, cx| {
            let held = focus.contains_focused(window, cx) || window.focused(cx).is_none();
            match (open, before) {
                (true, _) => {
                    window.focus(into.as_ref().unwrap_or(&focus), cx);
                    entering.update(cx, |state, _| state.entered = true);
                }
                (false, Some(before)) if held => window.focus(&before, cx),
                (false, None) if held => window.blur(cx),
                (false, _) => {}
            }
        });
    }
    let (shown, moving) = state.read(cx).turning.shown(cx.reduce_motion());
    if moving {
        window.request_animation_frame();
    }
    (state, shown)
}

/// A popover hanging from `anchor`.
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    name: SharedString,
    anchor: AnyElement,
    content: AnyElement,
    open: bool,
    on_close: Option<Closed>,
    focus_into: Option<FocusHandle>,
}

impl Popover {
    /// A popover named `name` for a screen reader, holding `content`, hanging from `anchor` — usually the key that
    /// opens it.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        anchor: impl IntoElement,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            anchor: anchor.into_any_element(),
            content: content.into_any_element(),
            open: false,
            on_close: None,
            focus_into: None,
        }
    }

    /// Whether it is open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// What in it takes the focus as it opens — a calendar's days, a field —; unless told, the popover itself.
    pub fn focus_into(mut self, focus: FocusHandle) -> Self {
        self.focus_into = Some(focus);
        self
    }

    /// Called when it asks to close: Escape, or a press beside it.
    pub fn on_close(mut self, close: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(close));
        self
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (state, shown) = turned(&self.id, self.open, self.focus_into.clone(), window, cx);
        let (focus, at) = {
            let state = state.read(cx);
            (state.focus.clone(), Rc::clone(&state.at))
        };
        let noted = Rc::clone(&at);
        let open = self.open;
        let close = self.on_close.clone().unwrap_or_else(|| Rc::new(|_, _| {}));
        // The focus went in and has left — the Tab key, a press on something that takes it —: it asks to close, or it
        // would stand open with no key reaching it.
        // A press on what it hangs from is that one's to answer — its key closes it —, so the focus going there is
        // not a leaving.
        // Only a press counts there: one who left with the Tab key may have left the pointer resting on the key.
        let on_anchor =
            !window.last_input_was_keyboard() && at.get().contains(&window.mouse_position());
        let left = open
            && state.read(cx).entered
            && !on_anchor
            && !focus.contains_focused(window, cx)
            && window.focused(cx).is_some();
        if left {
            state.update(cx, |state, _| state.entered = false);
            let close = Rc::clone(&close);
            window.defer(cx, move |window, cx| close(window, cx));
        }
        let sheet = (open || shown > 0.).then(|| {
            let held = at.get();
            let (out, escape) = (Rc::clone(&close), close);
            deferred(interface(
                anchored()
                    .position(point(held.left(), held.bottom() + px(HANG)))
                    .snap_to_window_with_margin(px(WINDOW_ROOM))
                    .child(
                        sheet(&palette)
                            .id((self.id.clone(), "sheet"))
                            .role(Role::Dialog)
                            .aria_label(self.name)
                            .track_focus(&focus)
                            .occlude()
                            .p(grown(POPOVER_PAD))
                            .opacity(shown)
                            .mt(grown(RISE * (shown - 1.)))
                            // A press on what it hangs from is that one's to answer: the key closes it itself.
                            .on_mouse_down_out(move |event, window, cx| {
                                // Going already, it asks nothing more.
                                if open && !held.contains(&event.position) {
                                    out(window, cx);
                                }
                            })
                            .on_key_down(move |event, window, cx| {
                                if open && event.keystroke.key == "escape" {
                                    cx.stop_propagation();
                                    escape(window, cx);
                                }
                            })
                            .child(OnCard::new(self.content)),
                    ),
            ))
            .with_priority(1)
        });
        super::own_width(
            div()
                .flex_none()
                .relative()
                .child(
                    canvas(move |bounds, _, _| noted.set(bounds), |_, (), _, _| {})
                        .absolute()
                        .inset_0(),
                )
                .child(self.anchor)
                .children(sheet),
        )
    }
}

/// A dialog: a title, a few words, and its keys at the end. It dims the page inside the shell's margin
/// ([`crate::shell::MARGIN`]): over the margin, the window's frame would show on the desktop.
#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    title: SharedString,
    body: Option<AnyElement>,
    keys: Vec<AnyElement>,
    open: bool,
    on_close: Option<Closed>,
}

impl Dialog {
    /// A dialog titled `title`, which a screen reader hears it by.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            body: None,
            keys: Vec::new(),
            open: false,
            on_close: None,
        }
    }

    /// What it says or holds under its title.
    pub fn body(mut self, body: impl IntoElement) -> Self {
        self.body = Some(body.into_any_element());
        self
    }

    /// A key at its end — the way out first, the one primary action last.
    pub fn key(mut self, key: impl IntoElement) -> Self {
        self.keys.push(key.into_any_element());
        self
    }

    /// Whether it is open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called when it asks to close: Escape, or a press on the dimmed page.
    pub fn on_close(mut self, close: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(close));
        self
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (state, shown) = turned(&self.id, self.open, None, window, cx);
        let focus = state.read(cx).focus.clone();
        // The window's room inside the frame an app's window may wear (Linux): the overlay covers that, not the frame.
        let room = crate::shell::room(window);
        let viewport = room.size;
        let open = self.open;
        let shows = open || shown > 0.;
        let close = self.on_close.unwrap_or_else(|| Rc::new(|_, _| {}));
        let (on_scrim, escape) = (Rc::clone(&close), close);
        let title = self.title;
        // In the page's flow it takes no room: a gap between its neighbours stays one gap.
        div().absolute().size_0().children(shows.then(|| {
            deferred(interface(
                anchored().position(room.origin).child(
                    div()
                        .id((self.id.clone(), "scrim"))
                        .occlude()
                        .w(viewport.width)
                        .h(viewport.height)
                        .relative()
                        .flex()
                        .items_center()
                        .justify_center()
                        // The dimming lies over the slabs and the rail, inside the window's margin: over the margin it
                        // would draw the window's frame onto the desktop.
                        .child(
                            div()
                                .absolute()
                                .inset(px(MARGIN))
                                .rounded(px(SLAB_RADIUS))
                                .bg(palette.scrim.opacity(shown))
                                .child(crate::shell::floats_dimmed(palette.scrim.opacity(shown))),
                        )
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            cx.stop_propagation();
                            if open {
                                on_scrim(window, cx);
                            }
                        })
                        .child(
                            sheet(&palette)
                                .id((self.id.clone(), "dialog"))
                                .role(Role::Dialog)
                                .aria_label(title.clone())
                                .flex()
                                .flex_col()
                                .gap(grown(DIALOG_GAP))
                                .w(grown(DIALOG_WIDTH))
                                .max_w(viewport.width - px(2. * (MARGIN + WINDOW_ROOM)))
                                // Taller than the window, it scrolls rather than leaving it.
                                .max_h(viewport.height - px(2. * MARGIN))
                                .overflow_y_scroll()
                                .p(grown(DIALOG_PAD))
                                .rounded(grown(SHEET_CORNER))
                                .opacity(shown)
                                .mt(grown(RISE * (1. - shown)))
                                // A press on the dialog is the dialog's: the page behind it is not pressed.
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_key_down(move |event, window, cx| {
                                    if open && event.keystroke.key == "escape" {
                                        cx.stop_propagation();
                                        escape(window, cx);
                                    }
                                })
                                .child(OnCard::new(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(grown(DIALOG_GAP))
                                        .child(
                                            div()
                                                .text_lg()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(title),
                                        )
                                        .children(self.body.map(|body| {
                                            div()
                                                .text_sm()
                                                .text_color(palette.card_quiet)
                                                .child(body)
                                        }))
                                        .when(!self.keys.is_empty(), |dialog| {
                                            dialog.child(
                                                div()
                                                    .flex()
                                                    .justify_end()
                                                    .gap(grown(KEYS_GAP))
                                                    .children(self.keys),
                                            )
                                        }),
                                ))
                                // The Tab key goes round inside it: the page behind is out of reach while it stands.
                                .focus_trap((self.id.clone(), "trap"), &focus),
                        ),
                ),
            ))
            .with_priority(2)
        }))
    }
}
