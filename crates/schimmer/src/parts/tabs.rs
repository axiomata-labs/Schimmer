//! Tabs: the views of one thing, side by side over it. Two looks — a line under the chosen tab ([`TabsLook::Line`]),
//! the quieter one for a slab's head, or pills with the chosen one in the ink ([`TabsLook::Pills`]). A tab may carry a
//! count ("Entwürfe 3"). The ink glides to the chosen tab like a drop. Keyboard: the Tab key reaches the chosen tab,
//! ← → step to a neighbour and choose it; a screen reader hears a list of tabs, which is chosen, and where each
//! stands.

use std::rc::Rc;

use gpui_kit::base::{Tab, spring};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::marker::{Spots, Way};
use super::{CONTROL_HEIGHT, DISABLED, LIGHT_UP, focus_of, grown, mix, roving, stepped};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The line under the chosen tab, px.
const LINE: f32 = 2.;
/// A line tab's height and the room beside its word, px.
const LINE_TAB: f32 = 36.;
const LINE_PAD: f32 = 4.;
/// The room between tabs: wider for lines, which have no ground of their own, px.
const LINE_GAP: f32 = 20.;
const PILL_GAP: f32 = 4.;
const PILL_PAD: f32 = 14.;
/// How the count on the chosen pill shows: the pill's ink, faint.
const COUNT_ON_CHOSEN: f32 = 0.2;
/// A tab's count: its height and the room beside its figures, px.
const COUNT: f32 = 18.;
const COUNT_PAD: f32 = 6.;
const COUNT_GAP: f32 = 6.;

/// How the tabs look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabsLook {
    /// A line under the chosen tab, the ink; the others in the quiet ink.
    #[default]
    Line,
    /// Pills; the chosen one in the ink.
    Pills,
}

type Picked = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Tabs. Controlled: `on_pick` gets the tab asked for; the owner keeps it and draws again.
#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    tabs: Vec<(SharedString, Option<SharedString>)>,
    chosen: usize,
    look: TabsLook,
    disabled: bool,
    pick: Option<Picked>,
    name: Option<SharedString>,
}

impl Tabs {
    /// Tabs named `names`, the first chosen.
    pub fn new(
        id: impl Into<ElementId>,
        names: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            tabs: names.into_iter().map(|name| (name.into(), None)).collect(),
            chosen: 0,
            look: TabsLook::default(),
            disabled: false,
            pick: None,
            name: None,
        }
    }

    /// What the tabs move between, as a screen reader names the list — "Views", "States"; each tab is named by its
    /// word. Worth giving where a page holds more than one row of tabs.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// A count on tab `index`: what waits there, or how many there are.
    pub fn count(mut self, index: usize, count: impl Into<SharedString>) -> Self {
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.1 = Some(count.into());
        }
        self
    }

    /// The tab chosen.
    pub fn chosen(mut self, chosen: usize) -> Self {
        self.chosen = chosen;
        self
    }

    /// How they look.
    pub fn look(mut self, look: TabsLook) -> Self {
        self.look = look;
        self
    }

    /// Whether they cannot be changed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the tab a click, Enter, Space or an arrow asks for.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let spots = Spots::keyed((self.id.clone(), "spots"), window, cx);
        let (chosen, disabled, look) = (self.chosen, self.disabled, self.look);
        let count = self.tabs.len();
        let ids: Vec<ElementId> = (0..count)
            .map(|index| ElementId::from((self.id.clone(), SharedString::from(index.to_string()))))
            .collect();
        // One stop for the Tab key — the chosen tab —, the arrows go on from there.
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
        let tabs: Vec<AnyElement> = self
            .tabs
            .into_iter()
            .enumerate()
            .map(|(index, (name, figure))| {
                let here = index == chosen;
                let focused = focuses[index].is_focused(window);
                let usable = !disabled && self.pick.is_some();
                let (on_click, on_key) = (self.pick.clone(), self.pick.clone());
                let neighbours = Rc::clone(&focuses);
                // The chosen pill's word takes the ink's opposite as the marker arrives under it.
                let lit = spring(
                    (ids[index].clone(), "lit"),
                    if here { 1. } else { 0. },
                    LIGHT_UP,
                    window,
                    cx,
                );
                let named = match &figure {
                    Some(figure) => SharedString::from(format!("{name}, {figure}")),
                    None => name.clone(),
                };
                let colour = match look {
                    TabsLook::Pills => mix(palette.quiet, palette.chosen_ink, lit),
                    TabsLook::Line => mix(palette.quiet, palette.ink, lit),
                };
                let badge = figure.map(|figure| {
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .h(grown(COUNT))
                        .min_w(grown(COUNT))
                        .px(grown(COUNT_PAD))
                        .rounded_full()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .bg(if here && look == TabsLook::Pills {
                            palette.chosen_ink.opacity(COUNT_ON_CHOSEN)
                        } else {
                            palette.well
                        })
                        .text_color(colour)
                        .child(figure)
                });
                // In the line look the note is the line's place under the word; in pills, the whole tab.
                let note = match look {
                    TabsLook::Line => div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(grown(LINE))
                        .child(spots.note(index))
                        .into_any_element(),
                    TabsLook::Pills => spots.note(index).into_any_element(),
                };
                Tab::new(ids[index].clone())
                    .selected(here)
                    .disabled(disabled)
                    .accessibility_label(named)
                    .set_position(index + 1, count)
                    .track_focus(&focuses[index])
                    .when_some(on_click.filter(|_| usable), |tab, pick| {
                        // A tab's click is its own: nothing under the tabs gets it too.
                        tab.on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            pick(index, window, cx);
                        })
                    })
                    .when_some(on_key.filter(|_| usable), |tab, pick| {
                        // Only the arrows: Enter and Space are the primitive's click, which chooses the tab already.
                        tab.on_key_down(move |event, window, cx| {
                            if let Some(to) = stepped(index, neighbours.len(), event, true) {
                                cx.stop_propagation();
                                window.focus(&neighbours[to], cx);
                                pick(to, window, cx);
                            }
                        })
                    })
                    .relative()
                    .flex_none()
                    .gap(grown(COUNT_GAP))
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colour)
                    .map(|tab| match look {
                        TabsLook::Line => tab.h(grown(LINE_TAB)).px(grown(LINE_PAD)),
                        TabsLook::Pills => tab
                            .h(grown(CONTROL_HEIGHT))
                            .px(grown(PILL_PAD))
                            .rounded_full(),
                    })
                    .when(usable && !here, |tab| {
                        tab.cursor_pointer()
                            .hover(move |style| style.text_color(palette.ink))
                    })
                    .keyed_ring(focused, window, cx)
                    .child(note)
                    .child(name)
                    .children(badge)
                    .into_any_element()
            })
            .collect();
        let radius = match look {
            TabsLook::Line => grown(LINE / 2.),
            TabsLook::Pills => grown(CONTROL_HEIGHT / 2.),
        };
        // A tab list of its own, not gpui-base's `Tabs`: that one (since gpui-kit 0.12) gives each tab a focus of its
        // own and moves it with the arrows without choosing; here the arrows choose (`stepped`) and stop at the ends.
        let tabs = div()
            .id(self.id.clone())
            .role(Role::TabList)
            .when_some(self.name, |tabs, name| tabs.aria_label(name))
            .aria_orientation(Orientation::Horizontal)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(grown(match look {
                TabsLook::Line => LINE_GAP,
                TabsLook::Pills => PILL_GAP,
            }))
            .when(look == TabsLook::Line, |tabs| {
                tabs.border_b_1()
                    .border_color(palette.ink.opacity(palette.edge))
            })
            .when(disabled, |tabs| tabs.opacity(DISABLED))
            .child(spots.marker(chosen, Way::Across, palette.chosen, radius))
            .children(tabs);
        // Pills are as wide as they are; a line runs under the whole width it is given.
        match look {
            TabsLook::Pills => super::own_width(tabs).into_any_element(),
            TabsLook::Line => tabs.into_any_element(),
        }
    }
}
