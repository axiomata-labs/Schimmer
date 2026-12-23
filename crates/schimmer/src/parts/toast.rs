//! Toasts: a short word that something happened ("Stimme gespeichert."), at the top of the window over the slabs, as a
//! float; it goes again by itself, or carries a key to undo or to see. One that is [named](Toast::named) takes the
//! place of the one before it. Any part of an app shows one with [`show`]; the shell holds them ([`ToastHost`]). A
//! screen reader hears each as it comes, in the window at hand. It comes down a little and fades in, and fades as it
//! goes — at once under less motion.
//! It keeps clear of the floats: where one stands in its way at the window's top — a switch over a page's head — the
//! toasts stand below it.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{HOVER_VEIL, focus_of, grown, grown_px};
use crate::motion::{FAINTEST, GOES, RISE, Turning};
use crate::ring::KeyedRing as _;
use crate::shell::{OnCard, Palette, floats_of, ink_on};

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
    name: Option<SharedString>,
}

impl Toast {
    /// A toast that says `says`; `dismiss` names its × for a screen reader ("Schließen").
    pub fn new(says: impl Into<SharedString>, dismiss: impl Into<SharedString>) -> Self {
        Self {
            says: says.into(),
            grave: false,
            key: None,
            dismiss: dismiss.into(),
            name: None,
        }
    }

    /// What it is about, by a name nobody sees ("export"): where a toast of the same name still stands, this one takes
    /// its place — "Lädt …" becomes "Fertig." — and its time begins anew.
    pub fn named(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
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
    /// How far each toast has come, or gone: one that goes stays drawn until it is gone.
    turning: HashMap<u64, Turning>,
    /// How often a toast's words were taken for others: only the time of the last runs out.
    turns: HashMap<u64, u32>,
}

impl Toasts {
    /// Whether toast `id` is being read or reached: then its time does not run out.
    fn held(&self, id: u64) -> bool {
        self.hovered.contains(&id) || self.focused == Some(id)
    }

    /// The toast standing that is about `name`, unless it is on its way out.
    fn about(&self, name: &SharedString) -> Option<u64> {
        self.standing
            .iter()
            .find(|(id, toast)| toast.name.as_ref() == Some(name) && !self.going(*id))
            .map(|(id, _)| *id)
    }

    /// Forgets all of toast `id` but the toast itself.
    fn forget(&mut self, id: u64) {
        self.hovered.remove(&id);
        self.turning.remove(&id);
        self.turns.remove(&id);
    }

    /// Whether toast `id` is on its way out.
    fn going(&self, id: u64) -> bool {
        self.turning.get(&id).is_some_and(|turning| !turning.open)
    }
}

impl Global for Toasts {}

/// Takes the toast `id` away, if it still stands: it goes in [`GOES`], at once under less motion.
fn dismiss(id: u64, cx: &mut App) {
    let still = cx.reduce_motion();
    let toasts = cx.default_global::<Toasts>();
    if toasts.going(id) || !toasts.standing.iter().any(|(at, _)| *at == id) {
        return;
    }
    toasts.hovered.remove(&id);
    if still {
        gone(id, cx);
        return;
    }
    toasts.turning.entry(id).or_default().turn(false);
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(GOES).await;
        cx.update(|cx| gone(id, cx));
    })
    .detach();
}

/// The toast `id` is gone: no longer drawn.
fn gone(id: u64, cx: &mut App) {
    let toasts = cx.default_global::<Toasts>();
    let before = toasts.standing.len();
    toasts.standing.retain(|(at, _)| *at != id);
    toasts.forget(id);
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
    let stands = toast.name.as_ref().and_then(|name| toasts.about(name));
    let id = if let Some(id) = stands {
        // It keeps its number, and with it the pointer or the focus that rests on it.
        if let Some((_, had)) = toasts.standing.iter_mut().find(|(at, _)| *at == id) {
            *had = toast;
        }
        id
    } else {
        let id = toasts.next;
        toasts.next += 1;
        toasts.standing.push((id, toast));
        let mut coming = Turning::default();
        coming.turn(true);
        toasts.turning.insert(id, coming);
        id
    };
    let turns = toasts.turns.entry(id).or_default();
    *turns += 1;
    let turn = *turns;
    // The oldest make room at once: what comes is to be watched, not what it pushes out.
    let over = toasts.standing.len().saturating_sub(AT_ONCE);
    let old: Vec<u64> = toasts.standing.drain(..over).map(|(old, _)| old).collect();
    for old in old {
        toasts.forget(old);
    }
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        // Its time runs out only while nobody reads or reaches it: held, it waits another while.
        loop {
            cx.background_executor().timer(stays).await;
            let gone = cx.update(|cx| {
                let (held, last) = cx.try_global::<Toasts>().map_or((false, false), |toasts| {
                    (toasts.held(id), toasts.turns.get(&id) == Some(&turn))
                });
                // Another took its place: that one's time counts.
                if !last {
                    return true;
                }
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
        let still = cx.reduce_motion();
        // Every window shows the toasts; heard in each of them they would be said more than once.
        let heard = window.is_window_active();
        let toasts: Vec<AnyElement> = standing
            .into_iter()
            .map(|(id, toast)| {
                // It comes down a little from above and fades in, and fades as it goes.
                let (shown, moving) = cx
                    .try_global::<Toasts>()
                    .and_then(|toasts| toasts.turning.get(&id))
                    .map_or((1., false), |turning| turning.shown(still));
                if moving {
                    window.request_animation_frame();
                }
                // Another in its place is another to say, though the words be the same.
                let turn = cx
                    .try_global::<Toasts>()
                    .and_then(|toasts| toasts.turns.get(&id).copied())
                    .unwrap_or_default();
                let says = if heard {
                    let said = SharedString::from(format!("toast-{id}-says-{turn}"));
                    let said = LiveRegion::new(said, toast.says.clone());
                    let said = if toast.grave { said.assertive() } else { said };
                    said.flex_1().min_w_0().truncate().into_any_element()
                } else {
                    let says = div().flex_1().min_w_0().truncate();
                    says.child(toast.says.clone()).into_any_element()
                };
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
                            // Going, it does nothing more: its act is done once.
                            if cx
                                .try_global::<Toasts>()
                                .is_some_and(|toasts| toasts.going(id))
                            {
                                return;
                            }
                            act(window, cx);
                            dismiss(id, cx);
                            window.blur(cx);
                        })
                });
                div()
                    .id(SharedString::from(format!("toast-{id}")))
                    // An alert's role alone is not said on macOS: the words are a live region, or else its name.
                    .when(!heard, |alert| {
                        alert.role(Role::Alert).aria_label(toast.says.clone())
                    })
                    .occlude()
                    .opacity(FAINTEST + (1. - FAINTEST) * shown)
                    .mt(grown(-RISE * (1. - shown)))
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
                    .child(says)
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
        let count = toasts.len() as f32;
        let column = Column {
            middle: window.viewport_size().width / 2.,
            half: grown_px(TOAST_MOST, window) / 2.,
            top: grown_px(TOAST_TOP, window),
            height: grown_px(
                TOAST_HEIGHT * count + TOAST_GAP * (count - 1.).max(0.),
                window,
            ),
            gap: grown_px(TOAST_GAP, window),
        };
        let top = column.clear_of(&floats_of(window, cx));
        div()
            .absolute()
            .top(top)
            .left_0()
            .right_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(grown(TOAST_GAP))
            .children(toasts)
    }
}

/// Where the toasts stand: a column round the window's middle, as wide as the widest toast, from `top` down as tall as
/// they stand together; and the room between it and a float it goes below.
struct Column {
    middle: Pixels,
    half: Pixels,
    top: Pixels,
    height: Pixels,
    gap: Pixels,
}

impl Column {
    /// Where the column's top goes so that none of `floats` stands in it: its own top, or below each float in its way,
    /// one after the other — a float met lower down may stand in the way of the column moved below the first.
    fn clear_of(&self, floats: &[Bounds<Pixels>]) -> Pixels {
        let mut floats = floats.to_vec();
        floats.sort_by(|one, other| f32::from(one.top()).total_cmp(&f32::from(other.top())));
        let mut top = self.top;
        for float in floats {
            let across =
                float.left() < self.middle + self.half && float.right() > self.middle - self.half;
            let down = float.top() < top + self.height && float.bottom() > top;
            if across && down {
                top = float.bottom() + self.gap;
            }
        }
        top
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, Pixels, TestAppContext, point, px, size};

    use super::{Column, GOES, STAYS, Toast, Toasts, dismiss, show};

    /// The column of one toast in a window 1000 px wide: 480 px round its middle, from 24 px down, 40 px tall.
    fn one_toast() -> Column {
        Column {
            middle: px(500.),
            half: px(240.),
            top: px(24.),
            height: px(40.),
            gap: px(8.),
        }
    }

    fn at(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    #[test]
    fn toasts_stand_at_the_top_where_no_float_is_in_their_way() {
        // A switch at the left of the page's head, and a status pill at its foot.
        let floats = [at(100., 8., 140., 32.), at(400., 900., 200., 32.)];
        assert_eq!(one_toast().clear_of(&floats), px(24.));
    }

    #[test]
    fn toasts_go_below_a_float_at_the_top_in_their_way() {
        // A pill of keys in the middle of the window's head, 16 to 56.
        assert_eq!(one_toast().clear_of(&[at(400., 16., 200., 40.)]), px(64.));
    }

    #[test]
    fn toasts_go_below_floats_one_under_another() {
        // Moved below the first, the column meets the second.
        let floats = [at(300., 60., 100., 30.), at(450., 10., 200., 40.)];
        assert_eq!(one_toast().clear_of(&floats), px(98.));
    }

    /// The toasts drawn now, and the newest's id.
    fn standing(cx: &mut TestAppContext) -> (usize, Option<u64>) {
        cx.update(|cx| {
            cx.try_global::<Toasts>().map_or((0, None), |toasts| {
                (
                    toasts.standing.len(),
                    toasts.standing.last().map(|(id, _)| *id),
                )
            })
        })
    }

    #[gpui_kit::test]
    fn a_toast_that_goes_fades_before_it_is_gone_and_goes_at_once_under_less_motion(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| show(Toast::new("Saved.", "Close"), cx));
        let (_, Some(id)) = standing(cx) else {
            panic!("the toast stands");
        };
        cx.update(|cx| dismiss(id, cx));
        assert_eq!(standing(cx).0, 1, "it is still drawn, fading");
        assert!(cx.update(|cx| cx.global::<Toasts>().going(id)));
        cx.executor().advance_clock(GOES);
        cx.run_until_parked();
        assert_eq!(standing(cx).0, 0, "and gone once it has faded");

        cx.update(|cx| {
            cx.set_reduce_motion(true);
            show(Toast::new("Saved.", "Close"), cx);
        });
        let (_, Some(id)) = standing(cx) else {
            panic!("the toast stands");
        };
        cx.update(|cx| dismiss(id, cx));
        assert_eq!(standing(cx).0, 0, "under less motion it goes at once");
    }

    #[gpui_kit::test]
    fn a_toast_takes_the_place_of_the_one_with_its_name_and_its_time_begins_anew(
        cx: &mut TestAppContext,
    ) {
        let said = |cx: &mut TestAppContext| {
            cx.update(|cx| {
                let toasts = &cx.default_global::<Toasts>().standing;
                toasts
                    .iter()
                    .map(|(_, toast)| toast.says.to_string())
                    .collect::<Vec<_>>()
            })
        };
        let shows = |says: &'static str, name: &'static str, cx: &mut TestAppContext| {
            cx.update(|cx| show(Toast::new(says, "Close").named(name), cx));
        };
        shows("Exporting …", "export", cx);
        shows("Saved.", "save", cx);
        let (_, newest) = standing(cx);
        cx.executor().advance_clock(STAYS - GOES);
        shows("Exported.", "export", cx);
        assert_eq!(said(cx), ["Exported.", "Saved."], "where the first stood");
        assert_eq!(standing(cx).1, newest, "it is no new one");
        // The first one's time is up, and the other's with it; the new words stay for theirs.
        cx.executor().advance_clock(GOES);
        cx.run_until_parked();
        cx.executor().advance_clock(GOES);
        cx.run_until_parked();
        assert_eq!(said(cx), ["Exported."]);
        // On its way out it is not taken up again.
        cx.executor().advance_clock(STAYS - GOES - GOES);
        cx.run_until_parked();
        shows("Exporting …", "export", cx);
        assert_eq!(said(cx), ["Exported.", "Exporting …"]);
        cx.executor().advance_clock(STAYS + GOES);
        cx.run_until_parked();
        cx.executor().advance_clock(GOES);
        cx.run_until_parked();
        assert_eq!(standing(cx).0, 0);
    }
}
