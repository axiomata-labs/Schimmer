//! A toolbar and a toggle group. The toggle group: a few keys side by side in a well, each on or off on its own —
//! bold, italic, underlined —; those on wear the ink. It is one stop for the Tab key: the arrows go from key to key,
//! Enter or Space turn the one with the focus. The toolbar: a row on a card's ground that holds keys, dropdown keys
//! and toggle groups, with thin lines between what belongs together; a screen reader hears it by its name.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{CONTROL_HEIGHT, DISABLED, Inert as _, focus_of, grown, line, roving, stepped};
use crate::ring::KeyedRing as _;
use crate::shell::{OnCard, Palette};

/// The room between the well's edge and its keys, px.
const TOGGLE_INSET: f32 = 3.;
const TOGGLE_HEIGHT: f32 = CONTROL_HEIGHT - 2. * TOGGLE_INSET;
/// The room beside a toggle's word, and between the keys, px.
const TOGGLE_PAD: f32 = 12.;
const TOGGLE_GAP: f32 = 2.;
/// The room inside a toolbar and between what it holds, px.
const TOOLBAR_INSET: f32 = 4.;
const TOOLBAR_GAP: f32 = 4.;
/// The height of a line between a toolbar's groups, and the room beside it, px.
const RULE_HEIGHT: f32 = 18.;
const RULE_ROOM: f32 = 4.;

type Toggled = Rc<dyn Fn(usize, bool, &mut Window, &mut App)>;

/// A key of a toggle group: a word, or a sign with a name.
#[derive(Clone, Debug)]
pub struct ToggleItem {
    label: SharedString,
    icon: Option<IconName>,
}

impl ToggleItem {
    /// A key that says `label`.
    pub fn word(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
        }
    }

    /// A key that is only `icon`; `name` is what it does — in its tooltip and for a screen reader ("Fett").
    pub fn icon(icon: IconName, name: impl Into<SharedString>) -> Self {
        Self {
            label: name.into(),
            icon: Some(icon),
        }
    }
}

/// Keys side by side, each on or off on its own. Controlled: `on_toggle` gets the key and what it asks to be; the
/// owner keeps it and draws again.
#[derive(IntoElement)]
pub struct ToggleGroup {
    id: ElementId,
    name: SharedString,
    items: Vec<ToggleItem>,
    on: Vec<bool>,
    disabled: bool,
    toggle: Option<Toggled>,
}

impl ToggleGroup {
    /// A group named `name` for a screen reader ("Auszeichnung") of `items`, all off.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        items: impl IntoIterator<Item = ToggleItem>,
    ) -> Self {
        let items: Vec<ToggleItem> = items.into_iter().collect();
        Self {
            id: id.into(),
            name: name.into(),
            on: vec![false; items.len()],
            items,
            disabled: false,
            toggle: None,
        }
    }

    /// Which keys are on, in their order; those missing are off.
    pub fn on(mut self, on: impl IntoIterator<Item = bool>) -> Self {
        let mut on: Vec<bool> = on.into_iter().collect();
        on.resize(self.items.len(), false);
        self.on = on;
        self
    }

    /// Whether none can be turned: they show what is on, fainter.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with a key and whether it asks to be on, on a click, Enter or Space.
    pub fn on_toggle(
        mut self,
        toggle: impl Fn(usize, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.toggle = Some(Rc::new(toggle));
        self
    }
}

impl RenderOnce for ToggleGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let disabled = self.disabled;
        let count = self.items.len();
        let ids: Vec<ElementId> = (0..count)
            .map(|index| ElementId::from((self.id.clone(), SharedString::from(index.to_string()))))
            .collect();
        // One stop for the Tab key — the first key that is on, or the first —; the arrows go on from there.
        let stop = self.on.iter().position(|on| *on).unwrap_or(0);
        let focuses: Rc<Vec<FocusHandle>> = Rc::new(
            ids.iter()
                .enumerate()
                .map(|(index, id)| roving(&focus_of(id, window, cx), index, stop))
                .collect(),
        );
        let keys: Vec<AnyElement> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let on = self.on[index];
                let focused = focuses[index].is_focused(window);
                let neighbours = Rc::clone(&focuses);
                let toggle = self.toggle.clone().filter(|_| !disabled);
                let wordless = item.icon.is_some();
                let (ground, ink) = if on {
                    (palette.chosen, palette.chosen_ink)
                } else {
                    (gpui_kit::transparent_black(), palette.quiet)
                };
                let name = item.label.clone();
                BaseButton::new(ids[index].clone())
                    .track_focus(&focuses[index])
                    .disabled(disabled)
                    .selected(on)
                    .aria_toggled(if on {
                        gpui_kit::Toggled::True
                    } else {
                        gpui_kit::Toggled::False
                    })
                    // Its word is drawn, not read: it names the key, as its tooltip does a key with only a sign.
                    .accessibility_label(name.clone())
                    .when(wordless, |key| {
                        key.tooltip(move |window, cx| {
                            super::Tip::new(name.clone()).build(window, cx)
                        })
                    })
                    // The arrows move the focus along the group; they turn nothing.
                    .when(!disabled, |key| {
                        key.on_key_down(move |event, window, cx| {
                            if let Some(to) = stepped(index, neighbours.len(), event, true) {
                                cx.stop_propagation();
                                window.focus(&neighbours[to], cx);
                            }
                        })
                    })
                    .when_some(toggle, |key, toggle| {
                        // A key's click is its own: nothing under the group gets it too.
                        key.on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            toggle(index, !on, window, cx);
                        })
                    })
                    .relative()
                    .flex_none()
                    .h(grown(TOGGLE_HEIGHT))
                    .when(wordless, |key| key.w(grown(TOGGLE_HEIGHT)))
                    .when(!wordless, |key| key.px(grown(TOGGLE_PAD)))
                    .rounded_full()
                    .bg(ground)
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ink)
                    .when(!on && !disabled, |key| {
                        key.cursor_pointer()
                            .hover(|style| style.text_color(palette.ink))
                    })
                    .keyed_ring(focused, window, cx)
                    .map(|key| match item.icon {
                        Some(icon) => key.child(Icon::new(icon).small()),
                        None => key.child(item.label),
                    })
                    .into_any_element()
            })
            .collect();
        super::own_width(
            div()
                .id(self.id)
                .role(Role::Group)
                .aria_label(self.name)
                .flex()
                .flex_none()
                .items_center()
                .gap(grown(TOGGLE_GAP))
                .h(grown(CONTROL_HEIGHT))
                .p(grown(TOGGLE_INSET))
                .rounded_full()
                .bg(palette.well)
                .when(disabled, |group| {
                    group.inert().cursor_not_allowed().opacity(DISABLED)
                })
                .children(keys),
        )
    }
}

/// A row of tools.
#[derive(IntoElement)]
pub struct Toolbar {
    id: ElementId,
    name: SharedString,
    items: Vec<Option<AnyElement>>,
}

impl Toolbar {
    /// An empty toolbar named `name` for a screen reader ("Werkzeuge").
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            items: Vec::new(),
        }
    }

    /// A tool at its end: a key, a dropdown key, a toggle group.
    pub fn child(mut self, tool: impl IntoElement) -> Self {
        self.items.push(Some(tool.into_any_element()));
        self
    }

    /// A thin line at its end, between what belongs together.
    pub fn rule(mut self) -> Self {
        self.items.push(None);
        self
    }
}

impl RenderOnce for Toolbar {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let rule = line(&palette.on_card());
        let items = self.items.into_iter().map(|item| match item {
            Some(tool) => tool,
            None => div()
                .flex_none()
                .w(grown(1.))
                .h(grown(RULE_HEIGHT))
                .mx(grown(RULE_ROOM))
                .bg(rule)
                .into_any_element(),
        });
        super::own_width(
            div()
                .id(self.id)
                .role(Role::Toolbar)
                .aria_label(self.name)
                .flex_none()
                .p(grown(TOOLBAR_INSET))
                .rounded_full()
                .bg(palette.card)
                .border_1()
                .border_color(line(&palette))
                .child(OnCard::new(
                    div()
                        .flex()
                        .items_center()
                        .gap(grown(TOOLBAR_GAP))
                        .children(items),
                )),
        )
    }
}
