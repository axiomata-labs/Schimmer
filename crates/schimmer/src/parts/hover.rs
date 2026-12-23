//! A hover card: more about something named on the page — a person behind a name, the page behind a link — on a
//! sheet that comes when the pointer has rested on it a moment, and stays while the pointer is on it or on the
//! sheet. It comes at once when what it names takes the focus from the keys, and Escape sends it away until the focus
//! leaves. It only shows more: what can be done is done elsewhere, so nothing on it must be reached.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::*;

use super::grown;
use super::overlay::{HANG, WINDOW_ROOM, sheet};
use super::reading::interface;
use crate::motion::Turning;
use crate::shell::{OnCard, Palette};

/// How long the pointer rests before the card comes, and how long it may be away before the card goes.
const COMES_AFTER: Duration = Duration::from_millis(500);
const GOES_AFTER: Duration = Duration::from_millis(250);
/// The room inside the card, and its widest, px.
const HOVER_PAD: f32 = 14.;
const HOVER_WIDTH: f32 = 300.;

/// What a hover card keeps from frame to frame.
struct HoverState {
    turning: Turning,
    /// Whether the pointer asks for it: it rested on what is named, and has not been away long.
    asked: bool,
    over_named: bool,
    over_card: bool,
    /// Counts the waits: a wait that is no longer the last one does nothing.
    waits: usize,
    wait: Option<Task<()>>,
    /// Whether Escape sent it away while the focus is on what it names.
    sent_away: bool,
    /// Holds the focus of what is named, which lies inside; never reached by the Tab key itself.
    focus: FocusHandle,
    at: Rc<Cell<Bounds<Pixels>>>,
}

/// After `delay`, the card of `state` is asked for (`asks`) — if the wait is still the last, and, going, the pointer is
/// on neither what is named nor the card.
fn wait(state: &Entity<HoverState>, asks: bool, delay: Duration, cx: &mut App) {
    let kept = state.downgrade();
    let waits = state.update(cx, |state, _| {
        state.waits += 1;
        state.waits
    });
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(delay).await;
        kept.update(cx, |state, cx| {
            let pointed = state.over_named || state.over_card;
            if state.waits == waits && (asks || !pointed) {
                state.asked = asks;
                cx.notify();
            }
        })
        .ok();
    });
    state.update(cx, |state, _| state.wait = Some(task));
}

/// A hover card over `named`.
#[derive(IntoElement)]
pub struct HoverCard {
    id: ElementId,
    name: SharedString,
    named: AnyElement,
    content: AnyElement,
}

impl HoverCard {
    /// A card named `name` for a screen reader, holding `content`, for `named` — a link, a name, an avatar.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        named: impl IntoElement,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            named: named.into_any_element(),
            content: content.into_any_element(),
        }
    }
}

impl RenderOnce for HoverCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state = window.use_keyed_state((self.id.clone(), "hover"), cx, |_, cx| HoverState {
            turning: Turning::default(),
            asked: false,
            over_named: false,
            over_card: false,
            waits: 0,
            wait: None,
            sent_away: false,
            focus: cx.focus_handle().tab_stop(false),
            at: Rc::default(),
        });
        let (focus, at) = {
            let state = state.read(cx);
            (state.focus.clone(), Rc::clone(&state.at))
        };
        let focused = focus.contains_focused(window, cx);
        let shows = state.update(cx, |state, _| {
            if !focused {
                state.sent_away = false;
            }
            let shows = state.asked || (focused && !state.sent_away);
            state.turning.turn(shows);
            shows
        });
        let (shown, moving) = state.read(cx).turning.shown(cx.reduce_motion());
        if moving {
            window.request_animation_frame();
        }
        let noted = Rc::clone(&at);
        let card = (shows || shown > 0.).then(|| {
            let held = at.get();
            let over = state.clone();
            deferred(interface(
                anchored()
                    .position(point(held.left(), held.bottom() + px(HANG)))
                    .snap_to_window_with_margin(px(WINDOW_ROOM))
                    .child(
                        sheet(&palette)
                            .id((self.id.clone(), "card"))
                            .role(Role::Group)
                            .aria_label(self.name)
                            .occlude()
                            .max_w(grown(HOVER_WIDTH))
                            .p(grown(HOVER_PAD))
                            .opacity(shown)
                            .on_hover(move |hovered, _, cx| {
                                over.update(cx, |state, _| state.over_card = *hovered);
                                wait(
                                    &over,
                                    *hovered,
                                    if *hovered { Duration::ZERO } else { GOES_AFTER },
                                    cx,
                                );
                            })
                            .child(OnCard::new(self.content)),
                    ),
            ))
            .with_priority(1)
        });
        let (over, escape) = (state.clone(), state);
        super::own_width(
            div()
                .id(self.id)
                .flex_none()
                .relative()
                .track_focus(&focus)
                .on_hover(move |hovered, _, cx| {
                    over.update(cx, |state, _| state.over_named = *hovered);
                    wait(
                        &over,
                        *hovered,
                        if *hovered { COMES_AFTER } else { GOES_AFTER },
                        cx,
                    );
                })
                .on_key_down(move |event, _, cx| {
                    if event.keystroke.key == "escape" && shows {
                        cx.stop_propagation();
                        escape.update(cx, |state, cx| {
                            state.sent_away = true;
                            state.asked = false;
                            // A wait still running would bring it back.
                            state.waits += 1;
                            state.wait = None;
                            cx.notify();
                        });
                    }
                })
                .child(
                    canvas(move |bounds, _, _| noted.set(bounds), |_, (), _, _| {})
                        .absolute()
                        .inset_0(),
                )
                .child(self.named)
                .children(card),
        )
    }
}
