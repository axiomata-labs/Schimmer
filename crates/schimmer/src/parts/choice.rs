//! The choice: a few options side by side in a well, one chosen; the ink marks it and glides to the next one like a
//! drop ([`super::marker`]), at once where motion is to be spared. For a setting of two to five values — a
//! period, a view. More options, or longer words, want a picker.

use std::rc::Rc;

use gpui_kit::base::{Button as BaseButton, spring};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::marker::{Spots, Way};
use super::{CONTROL_HEIGHT, DISABLED, Inert as _, focus_of, grown, mix, roving, stepped};
use crate::motion::LIGHT_UP;
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The room between the well's edge and its options, px.
const INSET: f32 = 3.;
const OPTION_HEIGHT: f32 = CONTROL_HEIGHT - 2. * INSET;
/// The room beside an option's word, px.
const OPTION_PAD: f32 = 12.;

type Picked = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A choice of a few options. Controlled: `on_pick` gets the option asked for; the owner keeps it and draws again.
#[derive(IntoElement)]
pub struct Choice {
    id: ElementId,
    options: Vec<SharedString>,
    chosen: usize,
    disabled: bool,
    pick: Option<Picked>,
    name: Option<SharedString>,
    tooltip: Option<SharedString>,
    tooltip_keys: Option<SharedString>,
}

impl Choice {
    /// A choice of `options`, the first chosen.
    pub fn new(
        id: impl Into<ElementId>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            options: options.into_iter().map(Into::into).collect(),
            chosen: 0,
            disabled: false,
            pick: None,
            name: None,
            tooltip: None,
            tooltip_keys: None,
        }
    }

    /// The option chosen.
    pub fn chosen(mut self, chosen: usize) -> Self {
        self.chosen = chosen;
        self
    }

    /// Whether it cannot be changed: it shows what is chosen, fainter.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// What it chooses, as a screen reader names the group — "Period", "View"; each option is named by its word.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// What it does, shown while the pointer rests on it — on any of its options.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// The keys that do the same — that turn to the next option, say —, shown in its tooltip beside what it does: as
    /// a binding is written, best read back from the app's menus ([`crate::menus::keys_of`]). They stand beside
    /// [`Self::tooltip`]'s words; without those there is no tooltip to show them in.
    pub fn tooltip_keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.tooltip_keys = Some(keys.into());
        self
    }

    /// Called with the option a click, Enter or Space asks for.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

impl RenderOnce for Choice {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let spots = Spots::keyed((self.id.clone(), "spots"), window, cx);
        let (chosen, disabled) = (self.chosen, self.disabled);
        let count = self.options.len();
        let ids: Vec<ElementId> = (0..count)
            .map(|index| ElementId::from((self.id.clone(), SharedString::from(index.to_string()))))
            .collect();
        // One stop for the Tab key — the chosen option —, the arrows go on from there.
        let focuses: Rc<Vec<FocusHandle>> = Rc::new(
            ids.iter()
                .enumerate()
                .map(|(index, id)| {
                    roving(
                        &focus_of(id, window, cx),
                        index,
                        chosen.min(count.saturating_sub(1)),
                    )
                })
                .collect(),
        );
        let options: Vec<AnyElement> = self
            .options
            .into_iter()
            .enumerate()
            .map(|(index, label)| {
                let id = ids[index].clone();
                let focused = focuses[index].is_focused(window);
                let here = index == chosen;
                let (pick, on_key) = (self.pick.clone(), self.pick.clone());
                let neighbours = Rc::clone(&focuses);
                // The chosen option's word takes the ink's opposite as the marker arrives under it.
                let lit = spring(
                    (id.clone(), "lit"),
                    if here { 1. } else { 0. },
                    LIGHT_UP,
                    window,
                    cx,
                );
                BaseButton::new(id)
                    .selected(here)
                    .disabled(disabled)
                    // A screen reader hears one of a group, and which is chosen.
                    .role(Role::RadioButton)
                    .accessibility_label(label.clone())
                    .aria_selected(here)
                    .track_focus(&focuses[index])
                    // gpui-base's button sets the Tab stop itself: one stop for the choice, the chosen option.
                    .tab_stop(index == chosen.min(count.saturating_sub(1)))
                    .when_some(on_key.filter(|_| !disabled), |option, pick| {
                        option.on_key_down(move |event, window, cx| {
                            if let Some(to) = stepped(index, neighbours.len(), event, true) {
                                cx.stop_propagation();
                                window.focus(&neighbours[to], cx);
                                pick(to, window, cx);
                            }
                        })
                    })
                    .when_some(pick.filter(|_| !disabled), |option, pick| {
                        // An option's click is its own: nothing under the choice gets it too.
                        option.on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            pick(index, window, cx);
                        })
                    })
                    .relative()
                    .flex_none()
                    .h(grown(OPTION_HEIGHT))
                    .px(grown(OPTION_PAD))
                    .rounded_full()
                    .text_sm()
                    // One weight for all: a heavier chosen one would push its neighbours aside.
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(mix(palette.quiet, palette.chosen_ink, lit))
                    .when(!here && !disabled, |option| {
                        option
                            .cursor_pointer()
                            .hover(|style| style.text_color(palette.ink))
                    })
                    .keyed_ring(focused, window, cx)
                    .child(spots.note(index))
                    .child(label)
                    .into_any_element()
            })
            .collect();
        super::own_width(
            div()
                .id(self.id.clone())
                .role(Role::RadioGroup)
                .when_some(self.name, |choice, name| choice.aria_label(name))
                .when_some(self.tooltip, |choice, tooltip| {
                    let keys = self.tooltip_keys;
                    choice.tooltip(move |window, cx| {
                        let tip = super::Tip::new(tooltip.clone());
                        match keys.clone() {
                            Some(keys) => tip.keys(keys),
                            None => tip,
                        }
                        .build(window, cx)
                    })
                })
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .h(grown(CONTROL_HEIGHT))
                .p(grown(INSET))
                .rounded_full()
                .bg(palette.well)
                .when(disabled, |choice| {
                    choice.inert().cursor_not_allowed().opacity(DISABLED)
                })
                .child(spots.marker(
                    chosen,
                    Way::Across,
                    palette.chosen,
                    grown(OPTION_HEIGHT / 2.),
                ))
                .children(options),
        )
    }
}
