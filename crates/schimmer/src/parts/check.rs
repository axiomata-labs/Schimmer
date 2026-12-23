//! The check and the radio: a small well with its label beside it, the whole row to press. Ticked, the well fills with
//! the ink and the mark wears the ink's opposite (Q14); a check may also stand half, for "some of these". Radios come
//! in a group ([`Radios`]): one of them is chosen, the Tab key reaches the group once and the arrows go from radio to
//! radio, and a screen reader hears the group by its name. Their labels take the ink of what they lie on.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::{Checkbox, CheckboxState, Radio as BaseRadio, RadioGroup};
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{DISABLED, Inert as _, focus_of, grown, plain_arrow, roving, stepped};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The check's box and the radio's circle, px.
const MARK: f32 = 18.;
/// The check's corners, px.
const MARK_RADIUS: f32 = 5.;
/// The radio's dot when chosen, px.
const DOT: f32 = 8.;
/// The room between the mark and its label, and between the radios of a group, px.
const LABEL_GAP: f32 = 10.;
const GROUP_GAP: f32 = 10.;

type Asked = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A check: ticked, not, or half. Controlled: `on_click` gets the value asked for.
#[derive(IntoElement)]
pub struct Check {
    id: ElementId,
    label: SharedString,
    state: CheckboxState,
    disabled: bool,
    on_click: Option<Asked>,
}

impl Check {
    /// A check that is not ticked, with `label` beside it — also what a screen reader calls it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            state: CheckboxState::Unchecked,
            disabled: false,
            on_click: None,
        }
    }

    /// Whether it is ticked.
    pub fn ticked(mut self, ticked: bool) -> Self {
        self.state = if ticked {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        };
        self
    }

    /// It stands half: some of what it stands for are ticked. A press ticks it.
    pub fn half(mut self) -> Self {
        self.state = CheckboxState::Indeterminate;
        self
    }

    /// Whether it cannot be ticked: it shows where it stands, fainter.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the value a click, Enter or Space asks for: the part's change, named `on_click` as gpui-kit's own
    /// and in every part that is turned on and off (`Switch`, `Check`, `Chip`). It keeps no value of its own: the app
    /// sets the one it was told.
    pub fn on_click(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Check {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let usable = !self.disabled;
        let filled = self.state != CheckboxState::Unchecked;
        let mark = match self.state {
            CheckboxState::Checked => Some(IconName::Check),
            CheckboxState::Indeterminate => Some(IconName::Minus),
            CheckboxState::Unchecked => None,
        };
        Checkbox::new(self.id)
            .state(self.state)
            .disabled(self.disabled)
            .accessibility_label(self.label.clone())
            .track_focus(&focus)
            .when_some(self.on_click.filter(|_| usable), |check, on_click| {
                // A check's click is its own: nothing under it gets it too.
                check.on_change(move |next, _, window, cx| {
                    cx.stop_propagation();
                    on_click(&(next == CheckboxState::Checked), window, cx);
                })
            })
            .flex()
            .items_center()
            .gap(grown(LABEL_GAP))
            .text_sm()
            .when(usable, |check| check.cursor_pointer())
            .when(!usable, |check| {
                check.inert().cursor_not_allowed().opacity(DISABLED)
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(grown(MARK))
                    .rounded(grown(MARK_RADIUS))
                    .bg(if filled { palette.chosen } else { palette.well })
                    .when(!filled, |mark| {
                        mark.border_1()
                            .border_color(palette.ink.opacity(palette.mark_edge))
                    })
                    .keyed_ring(focused, window, cx)
                    .children(
                        mark.map(|mark| Icon::new(mark).size_3().text_color(palette.chosen_ink)),
                    ),
            )
            // As wide as is left, so a long one breaks.
            .child(div().min_w_0().child(self.label))
    }
}

/// One radio of a group: its label and what a press on it asks for.
pub struct Radio {
    label: SharedString,
    disabled: bool,
}

impl Radio {
    /// A radio with `label` beside it — also what a screen reader calls it.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            disabled: false,
        }
    }

    /// Whether this one cannot be chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

type Picked = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A group of radios, one of them chosen, one under the other or side by side.
#[derive(IntoElement)]
pub struct Radios {
    id: ElementId,
    name: SharedString,
    radios: Vec<Radio>,
    chosen: Option<usize>,
    across: bool,
    pick: Option<Picked>,
}

impl Radios {
    /// A group named `name` — what a screen reader calls the group — of `radios`, none chosen yet.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        radios: impl IntoIterator<Item = Radio>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            radios: radios.into_iter().collect(),
            chosen: None,
            across: false,
            pick: None,
        }
    }

    /// The one chosen.
    pub fn chosen(mut self, chosen: usize) -> Self {
        self.chosen = Some(chosen);
        self
    }

    /// Side by side instead of one under the other.
    pub fn across(mut self) -> Self {
        self.across = true;
        self
    }

    /// Called with the radio a click, Enter or Space chooses.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

impl RenderOnce for Radios {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let count = self.radios.len();
        let across = self.across;
        let ids: Vec<ElementId> = (0..count)
            .map(|index| ElementId::from((self.id.clone(), SharedString::from(index.to_string()))))
            .collect();
        // One stop for the Tab key — the chosen radio, or the first while none is —, the arrows go on from there.
        // gpui-base's group (since gpui-kit 0.12) sets the stop itself in the same way, and passes over a disabled
        // chosen radio to the first one usable.
        let stop = self.chosen.unwrap_or(0).min(count.saturating_sub(1));
        let focuses: Rc<Vec<FocusHandle>> = Rc::new(
            ids.iter()
                .enumerate()
                .map(|(index, id)| roving(&focus_of(id, window, cx), index, stop))
                .collect(),
        );
        let radios: Vec<AnyElement> = self
            .radios
            .into_iter()
            .enumerate()
            .map(|(index, radio)| {
                let focused = focuses[index].is_focused(window);
                let chosen = self.chosen == Some(index);
                let usable = !radio.disabled;
                let (pick, on_key) = (self.pick.clone(), self.pick.clone());
                let neighbours = Rc::clone(&focuses);
                BaseRadio::new(ids[index].clone())
                    .tab_stop(index == stop)
                    .checked(chosen)
                    .disabled(radio.disabled)
                    .accessibility_label(radio.label.clone())
                    .set_position(index + 1, count)
                    .track_focus(&focuses[index])
                    .when_some(on_key.filter(|_| usable), |radio, pick| {
                        radio.on_key_down(move |event, window, cx| {
                            if let Some(to) = stepped(index, neighbours.len(), event, across) {
                                cx.stop_propagation();
                                window.focus(&neighbours[to], cx);
                                pick(to, window, cx);
                            } else if plain_arrow(event) {
                                // gpui-base's group would wrap round to the other end; it leaves a key alone that
                                // is handled already. What lies round the group (a scroll area) still gets it.
                                window.prevent_default();
                            }
                        })
                    })
                    .when_some(pick.filter(|_| usable), |radio, pick| {
                        // A radio's click is its own: nothing under the group gets it too.
                        radio.on_change(move |_, _, window, cx| {
                            cx.stop_propagation();
                            pick(index, window, cx);
                        })
                    })
                    .flex()
                    .items_center()
                    .gap(grown(LABEL_GAP))
                    .text_sm()
                    .when(usable, |radio| radio.cursor_pointer())
                    .when(!usable, |radio| {
                        radio.inert().cursor_not_allowed().opacity(DISABLED)
                    })
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(grown(MARK))
                            .rounded_full()
                            .bg(if chosen { palette.chosen } else { palette.well })
                            .when(!chosen, |mark| {
                                mark.border_1()
                                    .border_color(palette.ink.opacity(palette.mark_edge))
                            })
                            .keyed_ring(focused, window, cx)
                            .when(chosen, |mark| {
                                mark.child(
                                    div().size(grown(DOT)).rounded_full().bg(palette.chosen_ink),
                                )
                            }),
                    )
                    .child(div().min_w_0().child(radio.label))
                    .into_any_element()
            })
            .collect();
        RadioGroup::new(self.id)
            .aria_label(self.name)
            .axis(if self.across {
                Axis::Horizontal
            } else {
                Axis::Vertical
            })
            .flex()
            .when(self.across, |group| group.flex_row().flex_wrap())
            .when(!self.across, |group| group.flex_col())
            .gap(grown(GROUP_GAP))
            .children(radios)
    }
}
