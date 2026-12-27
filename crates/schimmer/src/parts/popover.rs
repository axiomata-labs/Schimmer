//! A popover and a dialog: a sheet over the page, asked for by the app. The popover hangs from what opened it — a key —
//! and holds a little more about it, or a few settings; a press beside it or Escape closes it. The dialog stands in
//! the middle of the window over a dimmed page and asks one thing before going on; the Tab key stays in it, and
//! Escape or a press on the dimmed page closes it. Both are controlled: the owner keeps whether they are open and is
//! told when they ask to close. Opened, the focus goes into them; closed, back where it was.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::{FocusTrapElement as _, Scrollbar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::overlay::{HANG, SHEET_CORNER, WINDOW_ROOM, sheet};
use super::reading::interface;
use super::space::{dressed, scrolled_by};
use super::{draw_again, grown, grown_px};
use crate::motion::{RISE, Turning};
use crate::shell::{MARGIN, OnCard, Palette, SLAB_RADIUS, is_on_text, keeps_press};

/// The room inside a popover and a dialog, px.
const POPOVER_PAD: f32 = 14.;
const DIALOG_PAD: f32 = 24.;
/// A dialog's width, and the room between its title, its words and its keys, px.
const DIALOG_WIDTH: f32 = 420.;
const DIALOG_GAP: f32 = 16.;
const KEYS_GAP: f32 = 8.;
/// The least of a dialog's content that is seen where the window is too low for all of it, px: about two lines. Below
/// that the whole dialog scrolls.
const BODY_LEAST: f32 = 48.;
/// The room kept over and under a dialog's content for a focus ring, inside what scrolls it and given back outside:
/// it clips there, px. At the sides the dialog's own padding serves.
const BODY_RING: f32 = 4.;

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

/// The overlays that close in this frame: the focus each held, and where that was before it opened. A dialog that asked
/// over a sheet and closes with it would hand the focus back into the sheet, which is going: it goes on to where the
/// sheet had it from.
#[derive(Default)]
struct Closing(Vec<(FocusHandle, FocusHandle)>);

impl Global for Closing {}

impl Closing {
    /// Where the focus goes instead of `back`, over every overlay that closes and holds it.
    fn beyond(back: FocusHandle, window: &Window, cx: &App) -> FocusHandle {
        let closing = cx.try_global::<Self>();
        // The one that lay on top is the last: from it down to the lowest.
        closing
            .iter()
            .flat_map(|closing| closing.0.iter().rev())
            .fold(back, |back, (held, before)| {
                if held.contains(&back, window) {
                    before.clone()
                } else {
                    back
                }
            })
    }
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
        // Asked while the frame before is still the one that is drawn: in it all of them stood.
        let before = before.map(|before| Closing::beyond(before, window, cx));
        if let Some(before) = &before {
            let closing = cx.default_global::<Closing>();
            closing.0.push((focus.clone(), before.clone()));
        }
        let entering = state.clone();
        // The focus moves once this frame is drawn: the sheet's focus is tracked by then. Going, it goes back only if
        // it is still the overlay's — whatever was pressed to close it, and took the focus, keeps it.
        window.defer(cx, move |window, cx| {
            if !open {
                let closing = cx.default_global::<Closing>();
                closing.0.retain(|(held, _)| *held != focus);
            }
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
    focus_into: Option<FocusHandle>,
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
            focus_into: None,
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

    /// What in it takes the focus as it opens — a field it asks to be filled —; unless told, the dialog itself.
    pub fn focus_into(mut self, focus: FocusHandle) -> Self {
        self.focus_into = Some(focus);
        self
    }

    /// Called when it asks to close: Escape, or a press on the dimmed page.
    pub fn on_close(mut self, close: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(close));
        self
    }
}

/// What a dialog's content keeps while the dialog is shown: where it is scrolled, and how high it is, measured.
#[derive(Default)]
struct BodyState {
    scroll: ScrollHandle,
    height: Pixels,
}

/// Scrolls the first of `areas` that `key` moves; whether one of them did.
fn first_scrolled(areas: &[ScrollHandle], key: &str) -> bool {
    areas.iter().any(|area| {
        let before = area.offset();
        scrolled_by(area, false, key) && area.offset() != before
    })
}

/// A dialog's content: as high as it is, and where the window has less room, it scrolls between the title and the
/// keys, which stay.
fn scrolling(
    body: AnyElement,
    state: &Entity<BodyState>,
    palette: &Palette,
    id: ElementId,
    window: &Window,
    cx: &App,
) -> Div {
    let (scroll, height) = (state.read(cx).scroll.clone(), state.read(cx).height);
    let measured = state.clone();
    let bar = dressed(Scrollbar::vertical(&scroll), palette).id((id.clone(), "bar"));
    div()
        .debug_selector(|| "dialog-body".into())
        .relative()
        .flex()
        .flex_col()
        .min_h(grown_px(BODY_LEAST, window).min(height))
        // As wide as the dialog: its bar stands at the dialog's edge, and a ring at the content's side is whole.
        .mx(grown(-DIALOG_PAD))
        .my(grown(-BODY_RING))
        .child(
            div()
                .id(id)
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(
                    div()
                        .relative()
                        .px(grown(DIALOG_PAD))
                        .py(grown(BODY_RING))
                        .text_sm()
                        .text_color(palette.card_quiet)
                        .child(body)
                        .child(
                            canvas(
                                move |bounds, window, cx| {
                                    if measured.read(cx).height != bounds.size.height {
                                        measured.update(cx, |state, _| {
                                            state.height = bounds.size.height;
                                        });
                                        draw_again(&measured, window, cx);
                                    }
                                },
                                |_, (), _, _| {},
                            )
                            .absolute()
                            .inset_0(),
                        ),
                ),
        )
        .child(div().absolute().inset_0().child(bar))
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (state, shown) = turned(&self.id, self.open, self.focus_into, window, cx);
        let focus = state.read(cx).focus.clone();
        // The window's room inside the frame an app's window may wear (Linux): the overlay covers that, not the frame.
        let room = crate::shell::room(window);
        let viewport = room.size;
        let open = self.open;
        let shows = open || shown > 0.;
        let close = self.on_close.unwrap_or_else(|| Rc::new(|_, _| {}));
        let (on_scrim, escape) = (Rc::clone(&close), close);
        let title = self.title;
        // Kept only while it is shown: opened again, it starts at its top.
        // Kept only while it is shown: opened again, it starts at its top.
        let content = self.body.filter(|_| shows).map(|body| {
            let id = ElementId::from((self.id.clone(), "body"));
            let state = window.use_keyed_state(id.clone(), cx, |_, _| BodyState::default());
            let scroll = state.read(cx).scroll.clone();
            (scrolling(body, &state, &palette, id, window, cx), scroll)
        });
        let (body, within) = content.unzip();
        let whole = shows.then(|| {
            window
                .use_keyed_state((self.id.clone(), "whole"), cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone()
        });
        // What the keys scroll: the content, and past its end the whole dialog, where that scrolls.
        let areas: Vec<ScrollHandle> = within.into_iter().chain(whole.clone()).collect();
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
                            // Text on the dialog lets its press through, for the window's selection to hear.
                            if is_on_text(cx) {
                                return;
                            }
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
                                // Taller than the window, its content scrolls between the title and the keys; where
                                // not even they have room, all of it does.
                                .max_h(viewport.height - px(2. * MARGIN))
                                .overflow_y_scroll()
                                .when_some(whole, |dialog, whole| dialog.track_scroll(&whole))
                                .p(grown(DIALOG_PAD))
                                .rounded(grown(SHEET_CORNER))
                                .opacity(shown)
                                .mt(grown(RISE * (1. - shown)))
                                // A press on the dialog is the dialog's: the page behind it is not pressed.
                                .on_mouse_down(MouseButton::Left, |_, _, cx| keeps_press(cx))
                                .on_key_down(move |event, window, cx| {
                                    if !open {
                                        return;
                                    }
                                    let key = event.keystroke.key.as_str();
                                    if key == "escape" {
                                        cx.stop_propagation();
                                        escape(window, cx);
                                    } else if !event.keystroke.modifiers.modified()
                                        && first_scrolled(&areas, key)
                                    {
                                        cx.stop_propagation();
                                        window.refresh();
                                    }
                                })
                                .child(OnCard::new(
                                    div()
                                        .flex_none()
                                        .text_lg()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(title),
                                ))
                                .children(body.map(OnCard::new))
                                .when(!self.keys.is_empty(), |dialog| {
                                    dialog.child(OnCard::new(
                                        div()
                                            .debug_selector(|| "dialog-keys".into())
                                            .flex()
                                            .flex_none()
                                            .flex_wrap()
                                            .justify_end()
                                            .gap(grown(KEYS_GAP))
                                            .children(self.keys),
                                    ))
                                })
                                // The Tab key goes round inside it: the page behind is out of reach while it stands.
                                .focus_trap((self.id.clone(), "trap"), &focus),
                        ),
                ),
            ))
            .with_priority(2)
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
        ParentElement as _, Pixels, Render, Size, TestAppContext, VisualTestContext, Window,
        WindowOptions, div, px, size,
    };

    use super::Dialog;
    use crate::parts::Key;
    use crate::testing::Opened as _;

    struct Page {
        lines: usize,
        open: bool,
        /// What takes the focus as it opens.
        into: Option<FocusHandle>,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let field = self.into.as_ref().map(|into| div().track_focus(into));
            let lines = (0..self.lines).map(|line| {
                div()
                    .debug_selector(move || format!("line-{line}"))
                    .child(format!("Zeile {line}"))
            });
            let dialog = Dialog::new("dialog", "Wirklich löschen?")
                .body(div().children(lines).children(field))
                .key(Key::new("keep", "Behalten"))
                .key(Key::new("delete", "Löschen").primary())
                .open(self.open);
            match &self.into {
                Some(into) => dialog.focus_into(into.clone()),
                None => dialog,
            }
        }
    }

    fn opened(
        lines: usize,
        room: Size<Pixels>,
        words: f32,
        cx: &mut TestAppContext,
    ) -> (VisualTestContext, Entity<Page>) {
        let made: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
        let making = Rc::clone(&made);
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                // There and gone at once: it comes and goes by the real clock.
                cx.set_reduce_motion(true);
                gpui_kit::component::Theme::update(cx, |theme| theme.font_size = px(16. * words));
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    let page = cx.new(|_| Page {
                        lines,
                        open: true,
                        into: None,
                    });
                    *making.borrow_mut() = Some(page.clone());
                    page
                })
            })
            .opened(cx)
            .0;
        let visual = VisualTestContext::from_window(window, cx);
        visual.simulate_resize(room);
        visual.run_until_parked();
        (visual, made.take().expect("the page is made"))
    }

    /// Asserts that a dialog with more to say than a window of `room` holds keeps its keys, and some of its content,
    /// in it, the words `words` times their own size.
    fn keeps_its_keys(room: Size<Pixels>, words: f32, cx: &mut TestAppContext) {
        let (mut visual, _) = opened(60, room, words, cx);
        let body = visual.debug_bounds("dialog-body").expect("it is drawn");
        let keys = visual.debug_bounds("dialog-keys").expect("they are drawn");
        assert!(
            keys.size.height >= px(36. * words),
            "the words are as large as asked"
        );
        assert!(keys.bottom() <= room.height, "{keys:?}");
        assert!(keys.top() >= body.bottom(), "{body:?} {keys:?}");
        assert!(
            body.size.height >= px(48. * words),
            "something of it is read"
        );
    }

    #[gpui_kit::test]
    fn too_high_for_a_window_its_content_scrolls_and_the_keys_stay(cx: &mut TestAppContext) {
        keeps_its_keys(size(px(480.), px(360.)), 1., cx);
    }

    #[gpui_kit::test]
    fn with_large_words_the_keys_stay_too(cx: &mut TestAppContext) {
        keeps_its_keys(size(px(760.), px(640.)), 2., cx);
    }

    #[gpui_kit::test]
    fn where_not_even_the_keys_have_room_the_whole_dialog_scrolls_to_them(cx: &mut TestAppContext) {
        let room = size(px(480.), px(360.));
        let (mut visual, _) = opened(60, room, 2., cx);
        let below = visual.debug_bounds("dialog-keys").expect("they are drawn");
        assert!(
            below.bottom() > room.height,
            "two rows of large keys: {below:?}"
        );
        // The content to its end, then the dialog to its own.
        visual.simulate_keystrokes("end end");
        visual.run_until_parked();
        let keys = visual.debug_bounds("dialog-keys").expect("they are drawn");
        assert!(keys.bottom() <= room.height, "{keys:?}");
    }

    /// Opens or closes the dialog of `page`.
    fn turn(visual: &mut VisualTestContext, page: &Entity<Page>, open: bool) {
        visual.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.open = open;
                cx.notify();
            })
        });
        visual.run_until_parked();
    }

    #[gpui_kit::test]
    fn opened_again_it_starts_at_its_top(cx: &mut TestAppContext) {
        let (mut visual, page) = opened(60, size(px(480.), px(360.)), 2., cx);
        let first = visual.debug_bounds("line-0").expect("it is drawn");
        visual.simulate_keystrokes("end end");
        turn(&mut visual, &page, false);
        assert_eq!(visual.debug_bounds("dialog-body"), None, "it is gone");
        turn(&mut visual, &page, true);
        let again = visual.debug_bounds("line-0").expect("it is drawn");
        assert!(
            (again.top() - first.top()).abs() <= px(1.),
            "{again:?} {first:?}"
        );
    }

    #[gpui_kit::test]
    fn what_the_app_names_takes_the_focus_as_it_opens(cx: &mut TestAppContext) {
        let (mut visual, page) = opened(1, size(px(480.), px(360.)), 1., cx);
        turn(&mut visual, &page, false);
        let field = visual.update(|_, cx| {
            let field = cx.focus_handle();
            page.update(cx, |page, _| page.into = Some(field.clone()));
            field
        });
        turn(&mut visual, &page, true);
        assert!(visual.update(|window, _| field.is_focused(window)));
    }

    #[gpui_kit::test]
    fn the_keys_scroll_what_does_not_fit(cx: &mut TestAppContext) {
        let (mut visual, _) = opened(60, size(px(480.), px(360.)), 1., cx);
        let first = visual.debug_bounds("line-0").expect("it is drawn");
        visual.simulate_keystrokes("end");
        visual.run_until_parked();
        let body = visual.debug_bounds("dialog-body").expect("it is drawn");
        let last = visual.debug_bounds("line-59").expect("it is drawn");
        assert!(last.bottom() <= body.bottom(), "{last:?} {body:?}");
        visual.simulate_keystrokes("home");
        visual.run_until_parked();
        let again = visual.debug_bounds("line-0").expect("it is drawn");
        // The layout rounds to half pixels as it scrolls.
        assert!(
            (again.top() - first.top()).abs() <= px(1.),
            "{again:?} {first:?}"
        );
    }

    #[gpui_kit::test]
    fn with_room_it_is_as_high_as_what_it_says(cx: &mut TestAppContext) {
        let room = size(px(760.), px(640.));
        let one = opened(1, room, 1., cx)
            .0
            .debug_bounds("dialog-body")
            .expect("it is drawn");
        let three = opened(3, room, 1., cx)
            .0
            .debug_bounds("dialog-body")
            .expect("it is drawn");
        let line = (three.size.height - one.size.height) / 2.;
        assert!(
            line > px(10.) && one.size.height < line * 2.,
            "{one:?} {three:?}"
        );
    }
}
