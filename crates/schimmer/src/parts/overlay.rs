//! What overlays share: a sheet over the page (a card's colour, a float's shadow, round corners) that comes at ease
//! and goes quickly — at once where motion is to be spared —, and the list of a menu on it: a light that follows
//! the pointer and the arrow keys from item to item and glides like the drop of the choice, a tick on the chosen
//! one, Enter or Space to take the lit one, Escape or Tab to close.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::marker::{Spots, Way};
use super::{DISABLED, Kbd, grown};
use crate::shell::Palette;

/// How long a sheet takes to come, and to go: it comes at ease and leaves quickly.
const COMES: Duration = Duration::from_millis(170);
const GOES: Duration = Duration::from_millis(110);
/// A sheet's corner, and the room inside it around a menu's items, px.
pub(super) const SHEET_CORNER: f32 = 16.;
pub(super) const SHEET_INSET: f32 = 5.;
/// A menu item's height, corner and the room beside its words, px.
pub(super) const ITEM_HEIGHT: f32 = 30.;
pub(super) const ITEM_CORNER: f32 = 10.;
pub(super) const ITEM_PAD: f32 = 10.;
pub(super) const ITEM_GAP: f32 = 8.;
/// The line above an item that begins another kind, px.
const DIVIDER: f32 = 1.;
/// The room between what a sheet hangs from and the sheet, and between the sheet and the window's edge, px.
pub(super) const HANG: f32 = 6.;
pub(super) const WINDOW_ROOM: f32 = 8.;
/// The tallest a menu grows before it scrolls, px.
pub(super) const MENU_MOST: f32 = 320.;

/// Whether an overlay is open, and since when it comes or goes.
#[derive(Default)]
pub(super) struct Turning {
    pub open: bool,
    turned: Option<Instant>,
}

impl Turning {
    /// Open, or closed: from now on it comes, or goes.
    pub fn turn(&mut self, open: bool) {
        if self.open != open {
            self.open = open;
            self.turned = Some(Instant::now());
        }
    }

    /// How far it has come, 0–1, and whether it is still on its way; at once where it must `still` (reduced motion).
    pub fn shown(&self, still: bool) -> (f32, bool) {
        let rest = if self.open { 1. } else { 0. };
        let Some(turned) = self.turned.filter(|_| !still) else {
            return (rest, false);
        };
        let lasts = if self.open { COMES } else { GOES };
        let gone = turned.elapsed().as_secs_f32() / lasts.as_secs_f32();
        if gone >= 1. {
            return (rest, false);
        }
        let eased = ease_out_quint()(gone);
        (if self.open { eased } else { 1. - eased }, true)
    }
}

/// The ground of what floats over the page — a menu, a popover, a toast, or what an app lets follow the pointer (a
/// thing being dragged): a card's colour, the slabs' edge, a float's shadow. Its colour is solid even on glass: what
/// lies over words and switches must not let them show through it.
pub fn sheet(palette: &Palette) -> Div {
    div()
        .bg(palette.card.alpha(1.))
        .border_1()
        .border_color(palette.slab_edge)
        .rounded(grown(SHEET_CORNER))
        .shadow(palette.float_shadow())
        .text_color(palette.card_ink)
}

/// An item of a menu.
#[derive(Clone, Debug)]
pub struct MenuItem {
    pub(crate) label: SharedString,
    pub(crate) icon: Option<IconName>,
    pub(crate) grave: bool,
    pub(crate) disabled: bool,
    pub(crate) keys: Option<SharedString>,
    pub(crate) checked: Option<bool>,
    pub(crate) divided: bool,
}

impl MenuItem {
    /// An item that says `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            grave: false,
            disabled: false,
            keys: None,
            checked: None,
            divided: false,
        }
    }

    /// A sign before its words.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// It takes something away for good: its words wear the colour of danger.
    pub fn grave(mut self) -> Self {
        self.grave = true;
        self
    }

    /// Whether it cannot be taken: the light passes it by.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The keys that do the same, shown at its end ("secondary-s", as a binding is written; [`super::Kbd`]).
    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.keys = Some(keys.into());
        self
    }

    /// A mode it turns on and off: a tick while `checked`, and a screen reader hears it as one that can be ticked.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// A line above it: it begins another kind of items.
    pub fn divided(mut self) -> Self {
        self.divided = true;
        self
    }
}

/// What is told the item the light comes to, and the item taken.
pub(super) type Lit = Rc<dyn Fn(usize, &mut App)>;
pub(super) type Taken = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// What a key asks of an open menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    /// The light to this item.
    Light(usize),
    /// The lit item taken.
    Take,
    /// The menu closed, nothing taken.
    Close,
}

/// What `key` asks of a menu whose light is on `lit`, among items of which `usable` can be taken: the arrows go round
/// and pass by what cannot be taken.
pub(super) fn asked(lit: usize, key: &str, usable: &[bool]) -> Option<Asked> {
    let count = usable.len();
    let usable_at = |index: usize| usable.get(index).copied().unwrap_or(false);
    let walk = |from: usize, forward: bool| {
        (1..=count)
            .map(|step| {
                if forward {
                    (from + step) % count
                } else {
                    (from + count * 2 - step) % count
                }
            })
            .find(|&index| usable_at(index))
    };
    match key {
        // A way out, also from a menu with nothing in it.
        "escape" | "tab" => Some(Asked::Close),
        _ if count == 0 => None,
        "down" => walk(lit, true).map(Asked::Light),
        "up" => walk(lit, false).map(Asked::Light),
        "home" => walk(count - 1, true).map(Asked::Light),
        "end" => walk(0, false).map(Asked::Light),
        "enter" | "space" => usable_at(lit).then_some(Asked::Take),
        _ => None,
    }
}

/// The items of a menu, for a sheet: `lit` under the light, `chosen` ticked. `light` is called as the pointer comes
/// over an item, `take` when one is clicked.
pub(super) fn items(
    items: &[MenuItem],
    lit: usize,
    chosen: Option<usize>,
    spots: &Spots,
    palette: &Palette,
    light: Lit,
    take: Taken,
) -> Vec<AnyElement> {
    let mut list: Vec<AnyElement> = vec![
        spots
            .marker(
                lit.min(items.len().saturating_sub(1)),
                Way::Down,
                palette.well,
                grown(ITEM_CORNER),
            )
            .into_any_element(),
    ];
    list.extend(items.iter().enumerate().map(|(index, item)| {
        let (light, take) = (Rc::clone(&light), Rc::clone(&take));
        let ink = if item.grave {
            palette.danger
        } else {
            palette.card_ink
        };
        div()
            .id(("item", index))
            .role(if item.checked.is_some() {
                Role::MenuItemCheckBox
            } else {
                Role::MenuItem
            })
            .aria_label(item.label.clone())
            .when_some(item.checked, |row, checked| {
                row.aria_toggled(if checked {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .when(chosen.is_some(), |row| {
                row.aria_selected(chosen == Some(index))
            })
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(grown(ITEM_GAP))
            .h(grown(ITEM_HEIGHT))
            .px(grown(ITEM_PAD))
            .rounded(grown(ITEM_CORNER))
            .text_sm()
            .text_color(ink)
            .child(spots.note(index))
            .children(item.icon.map(|icon| Icon::new(icon).small()))
            .when(item.divided, |row| {
                row.child(
                    div()
                        .absolute()
                        .top_0()
                        .left(grown(ITEM_PAD))
                        .right(grown(ITEM_PAD))
                        .h(grown(DIVIDER))
                        .bg(palette.slab_edge),
                )
            })
            .child(div().flex_1().truncate().child(item.label.clone()))
            .when(chosen == Some(index) || item.checked == Some(true), |row| {
                row.child(Icon::new(IconName::Check).small())
            })
            .children(item.keys.clone().map(Kbd::new))
            .when(item.disabled, |row| {
                row.opacity(DISABLED).cursor_not_allowed()
            })
            .when(!item.disabled, |row| {
                row.cursor_pointer()
                    .on_hover(move |over, _, cx| {
                        if *over {
                            light(index, cx);
                        }
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        take(index, window, cx);
                    })
            })
            .into_any_element()
    }));
    list
}

/// How tall a menu of `count` items stands, fully come: all of them, or [`MENU_MOST`] and a scroll.
pub(super) fn menu_height(count: usize) -> f32 {
    // Its items, the room around them, and its edge above and below.
    (count as f32 * ITEM_HEIGHT + 2. * SHEET_INSET + 2.).min(MENU_MOST)
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::{Asked, ITEM_HEIGHT, MENU_MOST, Turning, asked, menu_height};

    #[test]
    fn the_arrows_go_round_and_pass_by_what_cannot_be_taken() {
        let all = [true, true, true];
        assert_eq!(asked(0, "down", &all), Some(Asked::Light(1)));
        assert_eq!(asked(2, "down", &all), Some(Asked::Light(0)));
        assert_eq!(asked(0, "up", &all), Some(Asked::Light(2)));
        let middle_off = [true, false, true];
        assert_eq!(asked(0, "down", &middle_off), Some(Asked::Light(2)));
        assert_eq!(asked(2, "up", &middle_off), Some(Asked::Light(0)));
        let first_off = [false, true, true];
        assert_eq!(asked(2, "home", &first_off), Some(Asked::Light(1)));
        assert_eq!(asked(1, "end", &[true, true, false]), Some(Asked::Light(1)));
        assert_eq!(
            asked(1, "enter", &middle_off),
            None,
            "what cannot be taken is not taken"
        );
        assert_eq!(asked(0, "enter", &all), Some(Asked::Take));
        assert_eq!(asked(0, "escape", &all), Some(Asked::Close));
        assert_eq!(asked(0, "a", &all), None);
        assert_eq!(asked(0, "down", &[]), None);
        assert_eq!(
            asked(0, "escape", &[]),
            Some(Asked::Close),
            "an empty menu can be left"
        );
    }

    #[test]
    fn a_menu_is_as_tall_as_its_items_until_it_scrolls() {
        assert!(menu_height(3) > 3. * ITEM_HEIGHT);
        assert!(menu_height(3) < 4. * ITEM_HEIGHT);
        assert_eq!(menu_height(100), MENU_MOST);
    }

    #[gpui_kit::test]
    fn an_overlay_that_must_not_move_is_there_or_gone_at_once(_: &mut TestAppContext) {
        let mut turning = Turning::default();
        assert_eq!(turning.shown(false), (0., false));
        turning.turn(true);
        assert_eq!(turning.shown(true), (1., false));
        let (coming, moving) = turning.shown(false);
        assert!(moving && coming < 1., "just opened, it is on its way");
        turning.turn(false);
        assert_eq!(turning.shown(true), (0., false));
    }
}
