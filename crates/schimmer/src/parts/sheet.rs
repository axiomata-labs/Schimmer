//! A sheet: a page of its own that comes down from the window's top over a dimmed page and holds more than a dialog
//! — a form to fill, a choice among many, the settings of one thing — with a title over it and its keys under it.
//! Like the dialog it is modal: the Tab key stays in it and Escape asks to close. Unlike the dialog a press on the
//! dimmed page does not close it: a sheet holds work, and a press beside it is too easily made to throw that away.
//! A sheet that holds a terminal or an editor turns both round: Escape belongs to the program in it
//! (`escape_closes(false)`), and the way out is a press beside it (`close_on_press_beside(true)`) or a key.
//! It is controlled: the owner keeps whether it is open and is told when it asks to close. Opened, the focus goes
//! into it — or into what the owner names; closed, back where it was.

use std::rc::Rc;

use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::grown;
use super::overlay::{SHEET_CORNER, WINDOW_ROOM, sheet};
use super::popover::turned;
use super::reading::{interface, interface_px};
use crate::shell::{MARGIN, OnCard, Palette, SLAB_RADIUS, is_on_text, keeps_press};

/// A sheet's width unless asked for another, px: room for a form's labels beside its fields.
const WIDTH: f32 = 560.;
/// The room between the window's margin and the sheet's top, px: the window's three buttons stay in sight above it.
const TOP: f32 = 36.;
/// The room inside a sheet, and between its title, its content and its keys, px.
const PAD: f32 = 24.;
const GAP: f32 = 16.;
/// The room between the keys at its foot, px.
const KEYS_GAP: f32 = 8.;
/// The room round its content inside the part that scrolls, px: a field's edge and a focus ring lie a little
/// outside what they belong to, and the scrolling would cut them off.
const RING_ROOM: f32 = 4.;
/// How far a sheet comes down as it opens, px: from a little above where it stands, as the system's sheets come down
/// from the window's top.
const DROP: f32 = 24.;

type Closed = Rc<dyn Fn(&mut Window, &mut App)>;

/// A sheet over the window.
#[derive(IntoElement)]
pub struct Sheet {
    id: ElementId,
    title: SharedString,
    content: Option<AnyElement>,
    keys: Vec<AnyElement>,
    width: f32,
    open: bool,
    on_close: Option<Closed>,
    focus_into: Option<FocusHandle>,
    escape_closes: bool,
    close_on_press_beside: bool,
}

impl Sheet {
    /// A sheet titled `title`, which a screen reader hears it by.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            content: None,
            keys: Vec::new(),
            width: WIDTH,
            open: false,
            on_close: None,
            focus_into: None,
            escape_closes: true,
            close_on_press_beside: false,
        }
    }

    /// What it holds under its title; taller than the window leaves room for, it scrolls between title and keys.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// A key at its foot — the way out first, the one primary action last.
    pub fn key(mut self, key: impl IntoElement) -> Self {
        self.keys.push(key.into_any_element());
        self
    }

    /// Another width, px; never wider than the window leaves room for.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Whether it is open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// What in it takes the focus as it opens — its first field —; unless told, the sheet itself.
    pub fn focus_into(mut self, focus: FocusHandle) -> Self {
        self.focus_into = Some(focus);
        self
    }

    /// Whether Escape asks it to close; so unless told. Not when what it holds needs the key itself — a terminal, where
    /// Escape belongs to the program running in it, or an editor's modes: then Escape goes on to them. Such a sheet
    /// still needs a way out by the keys alone, which the owner gives: a key at its foot the Tab key reaches, or a
    /// chord of its own (⌘. on the Mac) — a terminal keeps the Tab key and Ctrl chords, so its `takes_key` must let
    /// the chord go.
    pub fn escape_closes(mut self, closes: bool) -> Self {
        self.escape_closes = closes;
        self
    }

    /// Whether a press on the dimmed page beside it asks it to close; not unless told, since a sheet holds work. A
    /// sheet whose Escape belongs to what it holds wants this way out. The press never reaches the page behind.
    pub fn close_on_press_beside(mut self, closes: bool) -> Self {
        self.close_on_press_beside = closes;
        self
    }

    /// Called when it asks to close: Escape (unless `escape_closes(false)`), or a press on the dimmed page beside it
    /// if `close_on_press_beside(true)`.
    pub fn on_close(mut self, close: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(close));
        self
    }
}

impl RenderOnce for Sheet {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (state, shown) = turned(&self.id, self.open, self.focus_into, window, cx);
        let focus = state.read(cx).focus.clone();
        // The window's room inside the frame an app's window may wear (Linux): the overlay covers that, not the frame.
        let room = crate::shell::room(window);
        let viewport = room.size;
        // Its top: the window's margin, then a room that grows with the words as the sheet does.
        let top = interface_px(TOP, window, cx);
        let open = self.open;
        let shows = open || shown > 0.;
        let close = self.on_close.unwrap_or_else(|| Rc::new(|_, _| {}));
        let (beside, escape) = (Rc::clone(&close), close);
        let (escape_closes, close_on_press_beside) =
            (self.escape_closes, self.close_on_press_beside);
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
                        .flex_col()
                        .items_center()
                        .pt(px(MARGIN) + top)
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
                        // A press on the dimmed page never reaches the page behind; the sheet stays unless told.
                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            // Text on the sheet lets its press through, for the window's selection to hear.
                            if is_on_text(cx) {
                                return;
                            }
                            cx.stop_propagation();
                            if open && close_on_press_beside {
                                beside(window, cx);
                            }
                        })
                        .child(
                            sheet(&palette)
                                .id((self.id.clone(), "sheet"))
                                .role(Role::Dialog)
                                .aria_label(title.clone())
                                .flex()
                                .flex_col()
                                .gap(grown(GAP))
                                .w(grown(self.width))
                                .max_w(viewport.width - px(2. * (MARGIN + WINDOW_ROOM)))
                                .max_h(viewport.height - px(2. * MARGIN) - top)
                                .p(grown(PAD))
                                .rounded(grown(SHEET_CORNER))
                                .opacity(shown)
                                .mt(grown(-DROP * (1. - shown)))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| keeps_press(cx))
                                .on_key_down(move |event, window, cx| {
                                    if open && escape_closes && event.keystroke.key == "escape" {
                                        cx.stop_propagation();
                                        escape(window, cx);
                                    }
                                })
                                .child(OnCard::new(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(grown(GAP))
                                        .min_h_0()
                                        .child(
                                            div()
                                                .text_lg()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(title),
                                        )
                                        .children(self.content.map(|content| {
                                            div()
                                                .id((self.id.clone(), "content"))
                                                .min_h_0()
                                                .flex_shrink(1.)
                                                .overflow_y_scroll()
                                                .p(grown(RING_ROOM))
                                                .m(grown(-RING_ROOM))
                                                .child(content)
                                        }))
                                        .when(!self.keys.is_empty(), |sheet| {
                                            sheet.child(
                                                div()
                                                    .flex()
                                                    .flex_none()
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
