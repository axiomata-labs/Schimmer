//! A toolbar and a toggle group. The toggle group: a few keys side by side in a well, each on or off on its own — bold,
//! italic, underlined —; those on wear the ink. It is one stop for the Tab key: the arrows go from key to key, Enter or
//! Space turn the one with the focus. The toolbar: a row on a card's ground that holds keys, keys that are on or off
//! and keys that open a menu ([`Tool`]), with thin lines between what belongs together; a screen reader hears it by its
//! name. It is one stop for the Tab key, the arrows go from tool to tool, and what does not fit goes into a menu behind
//! a key for more.

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{
    CONTROL_HEIGHT, DISABLED, DropdownKey, Inert as _, Key, MenuItem, focus_of, grown, grown_px,
    line, roving, stepped,
};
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
                    // gpui-base's button sets the Tab stop itself: one stop for the group.
                    .tab_stop(index == stop)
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

type Run = Rc<dyn Fn(&mut Window, &mut App)>;
type Take = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A tool of a [`Toolbar`]: a key that does something, one that is on or off, or one that opens a menu. Its name is
/// what a screen reader says, and its item in the menu of the tools that do not fit.
#[derive(Clone)]
pub struct Tool {
    id: SharedString,
    name: SharedString,
    icon: Option<IconName>,
    keys: Option<SharedString>,
    pressed: Option<bool>,
    chosen: Option<bool>,
    disabled: bool,
    run: Option<Run>,
    menu: Option<(Vec<MenuItem>, Option<Take>)>,
}

impl Tool {
    /// A tool `id` — one of its own in its toolbar — named `name`: its word, or its tooltip where it shows a sign.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            icon: None,
            keys: None,
            pressed: None,
            chosen: None,
            disabled: false,
            run: None,
            menu: None,
        }
    }

    /// Its sign: as the toolbar's [`ToolLabels`] say, it shows only this, its name in its tooltip, or its name too.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The keys that do the same ("⌘B"): in its tooltip, and beside it in the menu of what does not fit. A tool with
    /// a menu shows none: its items carry their own.
    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.keys = Some(keys.into());
        self
    }

    /// It is on or off — bold, a grid shown —, `on` now: on, it wears the neutral glass, and a screen reader hears
    /// that it is pressed.
    pub fn pressed(mut self, on: bool) -> Self {
        self.pressed = Some(on);
        self
    }

    /// It is one of a few tools of which one is chosen — the pen of a palette, the hand, the eraser —, `chosen` now:
    /// the chosen one wears the neutral glass, and a screen reader hears one of a group of radios. The app keeps
    /// which is chosen and moves it in [`Tool::on_run`].
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = Some(chosen);
        self
    }

    /// Whether it cannot be used now: fainter, passed by the arrows.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called when it is used: a click, Enter or Space, or its item in the menu of what does not fit.
    pub fn on_run(mut self, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.run = Some(Rc::new(run));
        self
    }

    /// It opens `items`; `take` is told the one taken. A tool with a menu is neither pressed nor chosen: its items
    /// carry their own checks.
    pub fn menu(
        mut self,
        items: impl IntoIterator<Item = MenuItem>,
        take: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.menu = Some((items.into_iter().collect(), Some(Rc::new(take))));
        self
    }
}

/// What a toolbar holds, in its order.
#[derive(Clone)]
enum Entry {
    Tool(Tool),
    /// A thin line between what belongs together.
    Rule,
}

/// What a toolbar keeps from frame to frame.
#[derive(Default)]
struct Held {
    /// The tool the arrows or the pointer reached last: the Tab key comes back to it.
    reached: Option<SharedString>,
    /// Each tool's length along the toolbar as last drawn, px: those in the menu keep theirs, to know when they fit
    /// again.
    lengths: HashMap<SharedString, f32>,
    /// How the lengths were measured — the size of the words, px, the labels, the way —: otherwise the tools are
    /// measured again.
    measured: Option<(f32, ToolLabels, bool)>,
    /// The length the toolbar is given, px, once it has been measured.
    room: Option<f32>,
}

/// A row of tools — keys, keys that are on or off, keys that open a menu — with thin lines between what belongs
/// together. It is one stop for the Tab key: the arrows go from tool to tool, Home and End to the first and the last,
/// and the Tab key comes back to the tool reached last. It takes the width it is given; the tools that do not fit go,
/// from its end, into a menu behind a key for more — so it wants a width given it, as a slab, a head or a column
/// give: in a room only as wide as what it shows, a tool in the menu would not come back. Its id is its own in the
/// window: the tools' widths and the tool reached are kept by it. A palette ([`Toolbar::vertical`]) wants a height
/// given it in the same way. Its tools show their signs, their names or both
/// ([`Toolbar::labels`]); standing one under the other ([`Toolbar::vertical`]) they are a palette, whose tools are
/// mostly modes of which one is chosen ([`Tool::chosen`]).
#[derive(IntoElement)]
pub struct Toolbar {
    id: ElementId,
    name: SharedString,
    entries: Vec<Entry>,
    more: SharedString,
    at_end: bool,
    labels: ToolLabels,
    down: bool,
}

/// How the tools of a [`Toolbar`] show themselves. A tool without a sign shows its name in each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolLabels {
    /// Only its sign, its name in its tooltip.
    #[default]
    Icons,
    /// Its sign and its name beside it.
    Beside,
    /// Its sign and its name small under it: a taller toolbar, as the head of a document's window.
    Under,
    /// Only its name.
    Words,
}

impl Toolbar {
    /// An empty toolbar named `name` for a screen reader ("Werkzeuge").
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            entries: Vec::new(),
            more: crate::lang::words().more.into(),
            at_end: false,
            labels: ToolLabels::Icons,
            down: false,
        }
    }

    /// How its tools show themselves: only their signs unless said otherwise. An app may let its owner choose.
    pub fn labels(mut self, labels: ToolLabels) -> Self {
        self.labels = labels;
        self
    }

    /// Its tools stand one under the other — a palette at a slab's side —, ↑ ↓ go from tool to tool, and those that
    /// do not fit the height it is given go into the menu for more; with their names, each fills the palette's width.
    pub fn vertical(mut self) -> Self {
        self.down = true;
        self
    }

    /// It stands at the end of the room it is given, not at its start: at a head's end.
    pub fn at_end(mut self) -> Self {
        self.at_end = true;
        self
    }

    /// A tool at its end.
    pub fn tool(mut self, tool: Tool) -> Self {
        self.entries.push(Entry::Tool(tool));
        self
    }

    /// A thin line at its end, between what belongs together.
    pub fn rule(mut self) -> Self {
        self.entries.push(Entry::Rule);
        self
    }

    /// The name of the key that holds the tools that do not fit, in its tooltip and for a screen reader; "More"
    /// unless said otherwise.
    pub fn more_name(mut self, name: impl Into<SharedString>) -> Self {
        self.more = name.into();
        self
    }
}

impl RenderOnce for Toolbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let held = window.use_keyed_state((self.id.clone(), "toolbar"), cx, |_, _| Held::default());
        let (labels, down) = (self.labels, self.down);
        let measured = (f32::from(window.rem_size()), labels, down);
        // Lengths measured at another size of the words, with other labels or the other way are no longer theirs;
        // those of tools gone are forgotten.
        held.update(cx, |held, _| {
            if held.measured != Some(measured) {
                held.measured = Some(measured);
                held.lengths.clear();
                held.room = None;
            }
            let tools: Vec<&SharedString> = self
                .entries
                .iter()
                .filter_map(|entry| match entry {
                    Entry::Tool(tool) => Some(&tool.id),
                    Entry::Rule => None,
                })
                .collect();
            held.lengths.retain(|id, _| tools.contains(&id));
        });
        let gap = f32::from(grown_px(TOOLBAR_GAP, window));
        let widths: Vec<Option<f32>> = {
            let held = held.read(cx);
            self.entries
                .iter()
                .map(|entry| match entry {
                    Entry::Tool(tool) => held.lengths.get(&tool.id).copied(),
                    Entry::Rule => Some(f32::from(grown_px(RULE_WIDTH + 2. * RULE_ROOM, window))),
                })
                .collect()
        };
        let rules: Vec<bool> = self
            .entries
            .iter()
            .map(|entry| matches!(entry, Entry::Rule))
            .collect();
        // The room for the tools: inside the toolbar's inset and its edge. The key for more is as long as it is wide.
        let insets = 2. * f32::from(grown_px(TOOLBAR_INSET, window)) + 2. * EDGE;
        let inside = held.read(cx).room.map(|room| room - insets);
        let more_width = f32::from(grown_px(CONTROL_HEIGHT, window));
        let shown = fitting(&widths, &rules, gap, inside, more_width);

        // Every tool's focus, shown or in the menu: one in the menu that had the focus hands it to the key for more.
        let tool_id = |tool: &Tool| ElementId::from((self.id.clone(), tool.id.clone()));
        let more_id = ElementId::from((self.id.clone(), SharedString::from("more")));
        let focuses: HashMap<SharedString, FocusHandle> = self
            .entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Tool(tool) => Some((tool.id.clone(), focus_of(&tool_id(tool), window, cx))),
                Entry::Rule => None,
            })
            .collect();
        let mut entries = self.entries;
        let hidden = entries.split_off(shown);
        let more = hidden.iter().any(|entry| matches!(entry, Entry::Tool(_)));
        let more_focus = more.then(|| focus_of(&more_id, window, cx));
        if let Some(more_focus) = more_focus.clone()
            && hidden.iter().any(
                |entry| matches!(entry, Entry::Tool(tool) if focuses[&tool.id].is_focused(window)),
            )
        {
            window.defer(cx, move |window, cx| window.focus(&more_focus, cx));
        }

        // The stops the arrows go along: the tools shown that can be used, then the key for more.
        let mut stops: Vec<(SharedString, FocusHandle)> = entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Tool(tool) if !tool.disabled => {
                    Some((tool.id.clone(), focuses[&tool.id].clone()))
                }
                _ => None,
            })
            .collect();
        stops.extend(more_focus.map(|focus| (MORE.into(), focus)));
        // Before any is reached, the Tab key stops at the chosen tool of a palette, as at a group of radios.
        // One in the menu for more: the key for more stands for it.
        let chosen = entries.iter().chain(&hidden).find_map(|entry| match entry {
            Entry::Tool(tool) if tool.chosen == Some(true) => Some(tool.id.clone()),
            _ => None,
        });
        let reached = held.read(cx).reached.clone().or(chosen);
        let stop = reached
            .and_then(|reached| {
                stops.iter().position(|(id, _)| *id == reached).or_else(|| {
                    // A tool reached that went into the menu: the key for more stands for it.
                    hidden
                        .iter()
                        .any(|entry| matches!(entry, Entry::Tool(tool) if tool.id == reached))
                        .then(|| stops.len().saturating_sub(1))
                })
            })
            .unwrap_or(0);
        let stops: Rc<Vec<(SharedString, FocusHandle)>> = Rc::new(stops);
        // A tool's focus, and whether the Tab key stops at it: one stop for the toolbar. A tool that cannot be used
        // keeps its focus too, so one disabled while it has it does not drop it.
        let focus_for = |id: &SharedString| {
            let tab_stop = stops.get(stop).is_some_and(|(tool, _)| tool == id);
            (focuses[id].clone(), tab_stop)
        };

        let order: Vec<(SharedString, FocusHandle, bool)> = entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Tool(tool) => {
                    Some((tool.id.clone(), focuses[&tool.id].clone(), !tool.disabled))
                }
                Entry::Rule => None,
            })
            .collect();
        let rule = line(&palette.on_card());
        let items: Vec<AnyElement> = entries
            .into_iter()
            .map(|entry| match entry {
                Entry::Tool(tool) => {
                    let id = tool_id(&tool);
                    let focus = focus_for(&tool.id);
                    let length = (held.clone(), tool.id.clone());
                    let reach = reacher(&held, tool.id.clone());
                    div()
                        .relative()
                        .flex_none()
                        .child(measure(move |bounds, cx| {
                            let (held, tool) = (&length.0, length.1.clone());
                            let long = f32::from(along_of(bounds.size, down));
                            let was = held.read(cx).lengths.get(&tool).copied();
                            if was.is_none_or(|was| (was - long).abs() >= REMEASURE) {
                                held.update(cx, |held, cx| {
                                    held.lengths.insert(tool, long);
                                    cx.notify();
                                });
                            }
                        }))
                        .child(tool_key(tool, id, focus, labels, down, reach))
                        .into_any_element()
                }
                // Across the palette, as wide as its tools.
                Entry::Rule if down => div()
                    .flex_none()
                    .h(grown(RULE_WIDTH))
                    .m(grown(RULE_ROOM))
                    .bg(rule)
                    .into_any_element(),
                Entry::Rule => div()
                    .flex_none()
                    .w(grown(RULE_WIDTH))
                    .h(grown(RULE_HEIGHT))
                    .mx(grown(RULE_ROOM))
                    .bg(rule)
                    .into_any_element(),
            })
            .collect();
        let more_key = more.then(|| {
            let (menu, acts) = overflow(hidden);
            let reach = reacher(&held, MORE.into());
            let tab_stop = stops.len() - 1 == stop;
            // A round key, as long as the room for it counts it — in a palette with the tools' names, a row with its
            // own name as long as a key is high.
            let worded = down && labels != ToolLabels::Icons;
            let look = Look::of(
                Some(IconName::Ellipsis),
                if worded {
                    ToolLabels::Beside
                } else {
                    ToolLabels::Icons
                },
                down,
            );
            DropdownKey::new(more_id, self.more.clone(), menu)
                .when_some(look.icon, DropdownKey::icon)
                .when(!look.worded, |key| key.wordless(self.more.clone()))
                .bare()
                .when(look.stacked, DropdownKey::stacked)
                .when(look.fills, DropdownKey::fills)
                .quiet()
                .when_some(
                    stops.last().map(|(_, focus)| focus.clone()),
                    |key, focus| key.focus(focus, tab_stop),
                )
                .on_take(move |index, window, cx| {
                    reach(cx);
                    match acts.get(index) {
                        Some(Act::Run(Some(run))) => run(window, cx),
                        Some(Act::Take(Some(take), item)) => take(*item, window, cx),
                        _ => {}
                    }
                })
        });
        // What the arrows go along: every tool shown, in its order — one that cannot be used is passed, but the focus
        // may stand on it, disabled while it had it —, then the key for more.
        let arrows: Rc<Vec<(SharedString, FocusHandle, bool)>> = Rc::new(
            order
                .into_iter()
                .chain(
                    stops
                        .last()
                        .filter(|_| more)
                        .map(|(id, focus)| (id.clone(), focus.clone(), true)),
                )
                .collect(),
        );
        let (remember, room) = (held.clone(), held.clone());
        div()
            .relative()
            .flex()
            .items_center()
            .when(down, |room| room.flex_col().h_full().min_h_0())
            .when(!down, |room| room.w_full().min_w_0())
            .when(self.at_end, |room| room.justify_end())
            .child(measure(move |bounds, cx| {
                let long = f32::from(along_of(bounds.size, down));
                if room
                    .read(cx)
                    .room
                    .is_none_or(|was| (was - long).abs() >= REMEASURE)
                {
                    room.update(cx, |held, cx| {
                        held.room = Some(long);
                        cx.notify();
                    });
                }
            }))
            .child(
                div()
                    .id(self.id)
                    .role(Role::Toolbar)
                    .aria_label(self.name)
                    .aria_orientation(if down {
                        Orientation::Vertical
                    } else {
                        Orientation::Horizontal
                    })
                    .flex_none()
                    .p(grown(TOOLBAR_INSET))
                    // A palette with its tools' names is a slab's column, its corners those of a card.
                    .map(|bar| {
                        if down && labels != ToolLabels::Icons {
                            bar.rounded(grown(PALETTE_CORNER))
                        } else {
                            bar.rounded_full()
                        }
                    })
                    .bg(palette.card)
                    .border_1()
                    .border_color(line(&palette))
                    // A press on its ground is its own: it moves no window it stands in the head of.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    // The arrows go from tool to tool; a menu open from one of them keeps its own.
                    .on_key_down(move |event, window, cx| {
                        let Some(from) = arrows
                            .iter()
                            .position(|(_, focus, _)| focus.is_focused(window))
                        else {
                            return;
                        };
                        let usable: Vec<bool> =
                            arrows.iter().map(|(_, _, usable)| *usable).collect();
                        let Some(to) = along(from, &usable, down, event) else {
                            return;
                        };
                        cx.stop_propagation();
                        let (id, focus, _) = &arrows[to];
                        window.focus(focus, cx);
                        let id = id.clone();
                        remember.update(cx, |held, cx| {
                            held.reached = Some(id);
                            cx.notify();
                        });
                    })
                    .child(OnCard::new(
                        div()
                            .flex()
                            .items_center()
                            .when(down, |tools| tools.flex_col().items_stretch())
                            .gap(grown(TOOLBAR_GAP))
                            .children(items)
                            .children(more_key),
                    )),
            )
    }
}

/// What the key for more is called among the stops: no tool's id, which a toolbar's own tools never are.
const MORE: &str = "\u{0}more";
/// The width of a line between groups, px.
const RULE_WIDTH: f32 = 1.;
/// The corners of a palette whose tools show their names, px: a card's.
const PALETTE_CORNER: f32 = 14.;

/// A size's length along a toolbar: its height where the toolbar goes down.
fn along_of(size: Size<Pixels>, down: bool) -> Pixels {
    if down { size.height } else { size.width }
}

/// How far a measured length may move before what fits is worked out again, px: less is a rounding of the layout.
const REMEASURE: f32 = 0.5;
/// A toolbar's edge, px: a hairline, as `border_1`.
const EDGE: f32 = 1.;

/// An invisible child that tells `measured` the bounds of what holds it, as it is drawn.
fn measure(measured: impl Fn(Bounds<Pixels>, &mut App) + 'static) -> impl IntoElement {
    canvas(move |bounds, _, cx| measured(bounds, cx), |_, (), _, _| {})
        .absolute()
        .inset_0()
}

/// What remembers that tool `id` was reached last: the Tab key stops there now.
fn reacher(held: &Entity<Held>, id: SharedString) -> impl Fn(&mut App) + 'static {
    let held = held.clone();
    move |cx| {
        let id = id.clone();
        held.update(cx, |held, cx| {
            held.reached = Some(id);
            cx.notify();
        });
    }
}

/// The key of `tool`, tracking the toolbar's `focus` for it, a Tab stop where told, showing itself as `labels` say;
/// in a palette that goes `down` with the tools' names, it fills the palette's width.
fn tool_key(
    tool: Tool,
    id: ElementId,
    focus: (FocusHandle, bool),
    labels: ToolLabels,
    down: bool,
    reach: impl Fn(&mut App) + 'static,
) -> AnyElement {
    let reach = Rc::new(reach);
    let look = Look::of(tool.icon, labels, down);
    if let Some((items, take)) = tool.menu {
        let reached = Rc::clone(&reach);
        return DropdownKey::new(id, tool.name.clone(), items)
            .when_some(look.icon, DropdownKey::icon)
            .when(!look.worded, |key| key.wordless(tool.name))
            .when(look.stacked, DropdownKey::stacked)
            .when(look.fills, DropdownKey::fills)
            .quiet()
            .disabled(tool.disabled)
            .focus(focus.0, focus.1)
            .when_some(take, |key, take| {
                key.on_take(move |index, window, cx| {
                    reached(cx);
                    take(index, window, cx);
                })
            })
            .into_any_element();
    }
    let key = match look.icon {
        Some(icon) if !look.worded => Key::icon_only(id, icon, tool.name.clone()),
        // A name shown with keys shows them in a tooltip that names it again.
        icon => Key::new(id, tool.name.clone())
            .when_some(icon, Key::icon)
            .when(tool.keys.is_some(), |key| key.tooltip(tool.name.clone())),
    };
    key.quiet()
        .when(look.stacked, Key::stacked)
        .when(look.fills, Key::fills)
        .disabled(tool.disabled)
        .focus(focus.0, focus.1)
        .when_some(tool.keys, Key::tooltip_keys)
        .when_some(tool.pressed, Key::chosen)
        .when_some(tool.chosen, |key, chosen| key.chosen(chosen).one_of())
        .when_some(tool.run, |key, run| {
            key.on_click(move |_, window, cx| {
                reach(cx);
                run(window, cx);
            })
        })
        .into_any_element()
}

/// How a tool's key shows itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Look {
    /// The sign it shows.
    icon: Option<IconName>,
    /// Whether its name shows.
    worded: bool,
    /// Whether its name stands under its sign.
    stacked: bool,
    /// Whether it fills the toolbar's width: a palette's tool with its name.
    fills: bool,
}

impl Look {
    /// The look of a tool with `icon` in a toolbar whose tools show themselves as `labels` say, going `down` or not.
    fn of(icon: Option<IconName>, labels: ToolLabels, down: bool) -> Self {
        let icon = icon.filter(|_| labels != ToolLabels::Words);
        let worded = icon.is_none() || labels != ToolLabels::Icons;
        Self {
            icon,
            worded,
            stacked: labels == ToolLabels::Under && icon.is_some(),
            fills: down && worded,
        }
    }
}

/// What an item of the menu for more does.
enum Act {
    Run(Option<Run>),
    /// An item of a tool's own menu, told to its taker.
    Take(Option<Take>, usize),
}

/// The menu of the tools that do not fit, `hidden`, in their order: a tool is an item, a tool with a menu its items;
/// a line between them begins another kind.
fn overflow(hidden: Vec<Entry>) -> (Vec<MenuItem>, Rc<Vec<Act>>) {
    let mut items: Vec<(MenuItem, Act)> = Vec::new();
    // Whether the next item begins another kind: after a line, and round a tool's own menu.
    let mut apart = false;
    for entry in hidden {
        let tool = match entry {
            Entry::Rule => {
                apart = true;
                continue;
            }
            Entry::Tool(tool) => tool,
        };
        let disabled = tool.disabled;
        let mut menu_items: Vec<(MenuItem, Act)> = match tool.menu {
            Some((menu, take)) => {
                apart = true;
                menu.into_iter()
                    .enumerate()
                    .map(|(index, item)| {
                        // A tool that cannot be used takes its items with it; one of an app's own stays as it is.
                        let item = if disabled { item.disabled(true) } else { item };
                        (item, Act::Take(take.clone(), index))
                    })
                    .collect()
            }
            None => {
                let mut item = MenuItem::new(tool.name).disabled(disabled);
                if let Some(icon) = tool.icon {
                    item = item.icon(icon);
                }
                if let Some(keys) = tool.keys {
                    item = item.keys(keys);
                }
                if let Some(on) = tool.pressed.or(tool.chosen) {
                    item = item.checked(on);
                }
                vec![(item, Act::Run(tool.run))]
            }
        };
        let own_menu =
            menu_items.len() > 1 || matches!(menu_items.first(), Some((_, Act::Take(..))));
        if apart && !items.is_empty() && !menu_items.is_empty() {
            let (first, act) = menu_items.remove(0);
            menu_items.insert(0, (first.divided(), act));
        }
        let empty = menu_items.is_empty();
        items.extend(menu_items);
        // A line before an empty menu still stands before what comes next.
        apart = own_menu || (apart && empty);
    }
    let (items, acts) = items.into_iter().unzip();
    (items, Rc::new(acts))
}

/// How many of a toolbar's entries are shown in `room`, px, given their `widths` and which are `rules`, `gap` apart;
/// the rest go into a menu behind a key `more` wide. All while a width or the room is not known yet: they are drawn
/// to be measured. A line is never the last shown.
fn fitting(
    widths: &[Option<f32>],
    rules: &[bool],
    gap: f32,
    room: Option<f32>,
    more: f32,
) -> usize {
    let count = widths.len();
    let Some(widths) = widths.iter().copied().collect::<Option<Vec<f32>>>() else {
        return count;
    };
    let Some(room) = room else {
        return count;
    };
    // A rounding of the layout is no lack of room.
    let room = room + REMEASURE;
    let across = |shown: usize| -> f32 {
        widths[..shown].iter().sum::<f32>() + gap * shown.saturating_sub(1) as f32
    };
    if across(count) <= room {
        return count;
    }
    (0..count)
        .rev()
        .map(|shown| {
            // A line at the end of what is shown goes with the rest.
            let mut shown = shown;
            while shown > 0 && rules[shown - 1] {
                shown -= 1;
            }
            shown
        })
        .find(|&shown| {
            let with_more = if shown == 0 {
                more
            } else {
                across(shown) + gap + more
            };
            with_more <= room
        })
        .unwrap_or(0)
}

/// The stop an arrow, Home or End `event` goes to from stop `from` among stops that are `usable` or not, in a
/// toolbar that goes `down` or across: the next usable one that way, none past the ends; none for another key, an
/// arrow across the way, or a key held with a modifier, which is the app's.
pub(crate) fn along(
    from: usize,
    usable: &[bool],
    down: bool,
    event: &KeyDownEvent,
) -> Option<usize> {
    if event.keystroke.modifiers.modified() {
        return None;
    }
    let mut ahead = (from + 1..usable.len()).filter(|&to| usable[to]);
    let mut behind = (0..from).rev().filter(|&to| usable[to]);
    match event.keystroke.key.as_str() {
        "down" if down => ahead.next(),
        "up" if down => behind.next(),
        "right" if !down => ahead.next(),
        "left" if !down => behind.next(),
        "home" => usable.iter().position(|usable| *usable),
        "end" => usable.iter().rposition(|usable| *usable),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::assets::IconName;

    use super::{Act, Entry, Look, MenuItem, Tool, ToolLabels, fitting, overflow};

    const NONE: [bool; 4] = [false; 4];

    #[test]
    fn all_tools_show_where_they_fit_or_are_not_measured_yet() {
        let widths = [Some(30.), Some(30.), Some(30.), Some(30.)];
        assert_eq!(
            fitting(&widths, &NONE, 4., Some(132.), 30.),
            4,
            "4 × 30 and 3 gaps of 4"
        );
        assert_eq!(
            fitting(
                &[Some(30.), None, Some(30.), Some(30.)],
                &NONE,
                4.,
                Some(10.),
                30.
            ),
            4
        );
        assert_eq!(
            fitting(&widths, &NONE, 4., None, 30.),
            4,
            "the room is not known yet"
        );
    }

    #[test]
    fn tools_that_do_not_fit_go_from_the_end_and_leave_room_for_the_key_for_more() {
        let widths = [Some(30.), Some(30.), Some(30.), Some(30.)];
        // Two tools and the key for more: 30 + 4 + 30 + 4 + 30.
        assert_eq!(fitting(&widths, &NONE, 4., Some(98.), 30.), 2);
        assert_eq!(fitting(&widths, &NONE, 4., Some(97.), 30.), 1);
        assert_eq!(
            fitting(&widths, &NONE, 4., Some(20.), 30.),
            0,
            "not even the key: it still is the one shown"
        );
    }

    #[test]
    fn a_line_is_never_the_last_tool_shown() {
        let widths = [Some(30.), Some(9.), Some(30.), Some(30.)];
        let rules = [false, true, false, false];
        // 30 + 4 + 9 + 4 + 30 would fit the line, but it would end the row: it goes with the tools after it.
        assert_eq!(fitting(&widths, &rules, 4., Some(81.), 30.), 1);
    }

    #[test]
    fn the_menu_for_more_holds_each_tool_as_an_item_a_tools_own_menu_as_its_items_and_lines_between_kinds()
     {
        let ran = Rc::new(Cell::new(false));
        let kept = Rc::clone(&ran);
        let hidden = vec![
            Entry::Rule,
            Entry::Tool(
                Tool::new("bold", "Bold")
                    .keys("⌘B")
                    .pressed(true)
                    .on_run(move |_, _| kept.set(true)),
            ),
            Entry::Tool(Tool::new("off", "Off").disabled(true)),
            Entry::Rule,
            Entry::Tool(Tool::new("insert", "Insert").disabled(true).menu(
                [MenuItem::new("Image"), MenuItem::new("Table")],
                |_, _, _| {},
            )),
            Entry::Tool(Tool::new("last", "Last")),
        ];
        let (items, acts) = overflow(hidden);
        let labels: Vec<&str> = items.iter().map(|item| item.label.as_ref()).collect();
        assert_eq!(labels, ["Bold", "Off", "Image", "Table", "Last"]);
        // A line that begins the menu is drawn by no item; one after a tool, and round a tool's own menu, is.
        let divided: Vec<bool> = items.iter().map(|item| item.divided).collect();
        assert_eq!(divided, [false, false, true, false, true]);
        assert_eq!(items[0].checked, Some(true));
        assert_eq!(items[0].keys.as_deref(), Some("⌘B"));
        assert!(
            items[1].disabled && items[2].disabled && items[3].disabled,
            "a disabled tool's items with it"
        );
        assert!(!items[4].disabled);
        assert!(matches!(acts[0], Act::Run(Some(_))));
        assert!(
            matches!(acts[3], Act::Take(Some(_), 1)),
            "the second item of the tool's own menu"
        );
        assert!(matches!(acts[4], Act::Run(None)));
    }

    #[test]
    fn a_tool_shows_its_sign_its_name_or_both_and_its_name_where_it_has_no_sign() {
        let sign = Some(IconName::Plus);
        let look = |icon, labels, down| {
            let look = Look::of(icon, labels, down);
            (look.icon.is_some(), look.worded, look.stacked, look.fills)
        };
        assert_eq!(
            look(sign, ToolLabels::Icons, false),
            (true, false, false, false)
        );
        assert_eq!(
            look(sign, ToolLabels::Beside, false),
            (true, true, false, false)
        );
        assert_eq!(
            look(sign, ToolLabels::Under, false),
            (true, true, true, false)
        );
        assert_eq!(
            look(sign, ToolLabels::Words, false),
            (false, true, false, false)
        );
        assert_eq!(
            look(None, ToolLabels::Icons, false),
            (false, true, false, false),
            "no sign: its name"
        );
        assert_eq!(
            look(None, ToolLabels::Under, false),
            (false, true, false, false),
            "nothing to stand under"
        );
        // Down a palette, a tool with its name fills the palette's width; one with only its sign is round.
        assert_eq!(
            look(sign, ToolLabels::Beside, true),
            (true, true, false, true)
        );
        assert_eq!(
            look(sign, ToolLabels::Icons, true),
            (true, false, false, false)
        );
    }
}
