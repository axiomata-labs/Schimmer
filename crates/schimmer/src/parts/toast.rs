//! Toasts: a short word that something happened ("Stimme gespeichert."), at the top of the window over the slabs, as a
//! float; it goes again by itself, or carries a key to undo or to see. Any part of an app shows one with [`show`];
//! the shell holds them ([`ToastHost`]). A screen reader hears each as it comes.

use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{HOVER_VEIL, focus_of, grown};
use crate::ring::KeyedRing as _;
use crate::shell::{OnCard, Palette, ink_on};

/// How long a toast stays: longer with a key, which wants time to be reached.
const STAYS: Duration = Duration::from_secs(4);
const STAYS_WITH_KEY: Duration = Duration::from_secs(8);
/// How many toasts stand at once: an older one makes room for a newer.
const AT_ONCE: usize = 3;
/// A toast's height, the room inside it, between it and its neighbours, and above the first, px.
const TOAST_HEIGHT: f32 = 40.;
const TOAST_PAD: f32 = 16.;
const TOAST_END: f32 = 6.;
const TOAST_GAP: f32 = 8.;
const TOAST_TOP: f32 = 24.;
/// The room between a toast's words, its key and its ×, px; and the ×'s side.
const PARTS_GAP: f32 = 10.;
const DISMISS: f32 = 26.;
/// The circle round a grave toast's sign, px.
const GRAVE_SIGN: f32 = 20.;
/// The widest a toast grows, px: a longer word is cut with "…".
const TOAST_MOST: f32 = 480.;

type Acted = Rc<dyn Fn(&mut Window, &mut App)>;

/// A toast.
#[derive(Clone)]
pub struct Toast {
    says: SharedString,
    grave: bool,
    key: Option<(SharedString, Acted)>,
    dismiss: SharedString,
}

impl Toast {
    /// A toast that says `says`; `dismiss` names its × for a screen reader ("Schließen").
    pub fn new(says: impl Into<SharedString>, dismiss: impl Into<SharedString>) -> Self {
        Self {
            says: says.into(),
            grave: false,
            key: None,
            dismiss: dismiss.into(),
        }
    }

    /// Something failed: its sign wears the colour of danger.
    pub fn grave(mut self) -> Self {
        self.grave = true;
        self
    }

    /// A key on it that does `act` ("Rückgängig"); pressed, the toast goes.
    pub fn key(
        mut self,
        label: impl Into<SharedString>,
        act: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.key = Some((label.into(), Rc::new(act)));
        self
    }
}

/// The toasts standing now, the newest last.
#[derive(Default)]
struct Toasts {
    next: u64,
    standing: Vec<(u64, Toast)>,
    /// The toasts the pointer rests on, and the one the focus is in: they stay until left.
    hovered: HashSet<u64>,
    focused: Option<u64>,
}

impl Toasts {
    /// Whether toast `id` is being read or reached: then its time does not run out.
    fn held(&self, id: u64) -> bool {
        self.hovered.contains(&id) || self.focused == Some(id)
    }
}

impl Global for Toasts {}

/// Takes the toast `id` away, if it still stands.
fn dismiss(id: u64, cx: &mut App) {
    let toasts = cx.default_global::<Toasts>();
    let before = toasts.standing.len();
    toasts.standing.retain(|(at, _)| *at != id);
    toasts.hovered.remove(&id);
    if toasts.standing.len() != before {
        cx.refresh_windows();
    }
}

/// Shows `toast`, in every window's shell, until its time is up.
pub fn show(toast: Toast, cx: &mut App) {
    let stays = if toast.key.is_some() {
        STAYS_WITH_KEY
    } else {
        STAYS
    };
    let toasts = cx.default_global::<Toasts>();
    let id = toasts.next;
    toasts.next += 1;
    toasts.standing.push((id, toast));
    let over = toasts.standing.len().saturating_sub(AT_ONCE);
    toasts.standing.drain(..over);
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        // Its time runs out only while nobody reads or reaches it: held, it waits another while.
        loop {
            cx.background_executor().timer(stays).await;
            let gone = cx.update(|cx| {
                let held = cx
                    .try_global::<Toasts>()
                    .is_some_and(|toasts| toasts.held(id));
                if !held {
                    dismiss(id, cx);
                }
                !held
            });
            if gone {
                break;
            }
        }
    })
    .detach();
}

/// Where the toasts stand: the shell draws it over everything but a dialog.
#[derive(IntoElement, Default)]
pub struct ToastHost;

impl RenderOnce for ToastHost {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx).on_card();
        // Which toast the focus is in is learnt anew each frame.
        if let Some(toasts) = cx.try_global::<Toasts>()
            && toasts.focused.is_some()
        {
            cx.default_global::<Toasts>().focused = None;
        }
        let standing: Vec<(u64, Toast)> = cx
            .try_global::<Toasts>()
            .map(|toasts| toasts.standing.clone())
            .unwrap_or_default();
        let toasts: Vec<AnyElement> = standing
            .into_iter()
            .map(|(id, toast)| {
                let dismiss_id = ElementId::from(("toast-dismiss", id));
                let focus = focus_of(&dismiss_id, window, cx);
                let focused = focus.is_focused(window);
                if focused {
                    cx.default_global::<Toasts>().focused = Some(id);
                }
                let key = toast.key.map(|(label, act)| {
                    super::Key::new(SharedString::from(format!("toast-{id}-key")), label)
                        .quiet()
                        .on_click(move |_, window, cx| {
                            act(window, cx);
                            dismiss(id, cx);
                            window.blur(cx);
                        })
                });
                div()
                    .id(SharedString::from(format!("toast-{id}")))
                    // A screen reader says it as it comes, whatever has the focus.
                    .role(Role::Alert)
                    .aria_label(toast.says.clone())
                    .occlude()
                    .flex()
                    .items_center()
                    .gap(grown(PARTS_GAP))
                    .h(grown(TOAST_HEIGHT))
                    .max_w(grown(TOAST_MOST))
                    .on_hover(move |over, _, cx| {
                        let hovered = &mut cx.default_global::<Toasts>().hovered;
                        if *over {
                            hovered.insert(id);
                        } else {
                            hovered.remove(&id);
                        }
                    })
                    .pl(grown(TOAST_PAD))
                    .pr(grown(TOAST_END))
                    .rounded_full()
                    .bg(palette.card)
                    .border_1()
                    .border_color(palette.slab_edge)
                    .shadow(palette.float_shadow())
                    .text_sm()
                    .text_color(palette.card_ink)
                    .when(toast.grave, |toast| {
                        toast.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(grown(GRAVE_SIGN))
                                .rounded_full()
                                .bg(palette.danger)
                                .child(
                                    Icon::new(IconName::TriangleAlert)
                                        .xsmall()
                                        .text_color(ink_on(palette.danger)),
                                ),
                        )
                    })
                    .child(div().flex_1().min_w_0().truncate().child(toast.says))
                    .child(OnCard::new(
                        div().flex().items_center().children(key).child(
                            BaseButton::new(dismiss_id)
                                .track_focus(&focus)
                                .accessibility_label(toast.dismiss)
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    dismiss(id, cx);
                                    // Its × is gone with it: the focus is nowhere rather than on what is gone.
                                    window.blur(cx);
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(grown(DISMISS))
                                .rounded_full()
                                .cursor_pointer()
                                .hover(move |style| style.bg(palette.card_ink.opacity(HOVER_VEIL)))
                                .keyed_ring(focused, window, cx)
                                .child(
                                    Icon::new(IconName::Close)
                                        .xsmall()
                                        .text_color(palette.card_quiet),
                                ),
                        ),
                    ))
                    .into_any_element()
            })
            .collect();
        div()
            .absolute()
            .top(grown(TOAST_TOP))
            .left_0()
            .right_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(grown(TOAST_GAP))
            .children(toasts)
    }
}
