//! The key: a pill to press. Plain (a card's colour, raised a hair from its slab), quiet (only its word until pointed
//! at), the one primary action (the accent, the largest on the page), grave (its word in the colour of danger), and a
//! key that is only its icon (round, named for a screen reader and in its tooltip). Chosen among keys side by side, it
//! wears the ink.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{
    CONTROL_HEIGHT, DIP, DISABLED, HOVER_VEIL, Inert as _, PRESS_VEIL, PRIMARY_HEIGHT, focus_of,
    grown,
    sign::{KEY_SIGN, Sign},
};
use crate::ring::KeyedRing as _;
use crate::shell::{Palette, ink_on, light_ground};

/// The room beside a key's word, px.
const PAD: f32 = 14.;
const PRIMARY_PAD: f32 = 18.;
/// A small key's height and the room beside its word, px: one that sits in a row of text, a diff's head of a change.
const SMALL_HEIGHT: f32 = 24.;
const SMALL_PAD: f32 = 10.;
/// How much deeper the well under a quiet key is while pressed than while pointed at.
const PRESS_DEEPEN: f32 = 2.;
/// The room between a key's icon and its word, px.
const ICON_GAP: f32 = 6.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Plain,
    Quiet,
    Primary,
}

type Clicked = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Which half of two keys joined into one pill a key is: a split key's action and its menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Half {
    Start,
    End,
}

/// The corner where two joined keys meet, px: a hair of round, so they read as one pill cut in two.
const SEAM_CORNER: f32 = 4.;
/// A key with its name under its sign — a toolbar's that shows both —: its height, the room beside it, between its
/// sign and its name, and its corners, px.
const STACKED_HEIGHT: f32 = 46.;
const STACKED_PAD: f32 = 8.;
const STACKED_GAP: f32 = 2.;
const STACKED_CORNER: f32 = 10.;

/// A key. See the module.
#[derive(IntoElement)]
pub struct Key {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    /// A sign drawn by Schimmer, in place of the icon.
    sign: Option<Sign>,
    tooltip: Option<SharedString>,
    /// The keys that do the same, shown in the tooltip.
    tooltip_keys: Option<SharedString>,
    kind: Kind,
    grave: bool,
    chosen: bool,
    /// Whether it was told whether it is chosen: then it is one of keys that toggle.
    toggles: bool,
    disabled: bool,
    on_click: Option<Clicked>,
    /// A sign after its word: the chevron of a key that opens a menu.
    trail: Option<IconName>,
    /// Whether what it opens is open, for a key that opens something.
    expanded: Option<bool>,
    half: Option<Half>,
    /// Whether it is small, to sit in a row of text.
    small: bool,
    /// Whether a press leaves the focus where it is: a key on a card over an editor, whose keys do the same.
    leaves_focus: bool,
    /// What a screen reader hears in place of its word ("Seite 5" for a key that says "5").
    spoken: Option<SharedString>,
    /// The focus it tracks where what holds it keeps it — a toolbar, whose arrows go from key to key —, and whether
    /// the Tab key stops at it; else a focus of its own, a stop.
    focus: Option<(FocusHandle, bool)>,
    /// Whether its word stands small under its sign: a toolbar's key that shows both.
    stacked: bool,
    /// Whether it is one of a few of which one is chosen — a palette's tool —, a radio to a screen reader.
    one_of: bool,
    /// Whether it fills the width it is given, its sign and word at its start: a tool of a palette.
    fills: bool,
}

impl Key {
    /// A plain key with `label` on it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            sign: None,
            tooltip: None,
            tooltip_keys: None,
            kind: Kind::Plain,
            grave: false,
            chosen: false,
            toggles: false,
            disabled: false,
            on_click: None,
            trail: None,
            expanded: None,
            half: None,
            spoken: None,
            small: false,
            leaves_focus: false,
            focus: None,
            stacked: false,
            one_of: false,
            fills: false,
        }
    }

    /// One of a few of which one is chosen ([`Key::chosen`]): a screen reader hears a radio, not a toggle.
    pub(crate) fn one_of(mut self) -> Self {
        self.one_of = true;
        self
    }

    /// It fills the width it is given, its sign and its word at its start: a tool of a palette.
    pub(crate) fn fills(mut self) -> Self {
        self.fills = true;
        self
    }

    /// Its word small under its sign, the chevron after the word: a toolbar's key that shows both.
    pub(crate) fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }

    /// It tracks `focus`, which what holds it keeps, instead of a focus of its own; the Tab key stops at it only where
    /// `tab_stop` — one stop for a group whose arrows go from key to key.
    pub(crate) fn focus(mut self, focus: FocusHandle, tab_stop: bool) -> Self {
        self.focus = Some((focus, tab_stop));
        self
    }

    /// What a screen reader hears in place of its word.
    pub(crate) fn spoken(mut self, spoken: impl Into<SharedString>) -> Self {
        self.spoken = Some(spoken.into());
        self
    }

    /// A press leaves the focus where it is, and Tab passes it by — so it takes no Enter or Space: for a key on a
    /// card over an editor, which keeps the keys, where a binding of the app's does the same.
    #[cfg_attr(not(feature = "editor"), allow(dead_code))]
    pub(crate) fn leaves_focus(mut self) -> Self {
        self.leaves_focus = true;
        self
    }

    /// A sign after its word.
    pub(crate) fn trail(mut self, icon: IconName) -> Self {
        self.trail = Some(icon);
        self
    }

    /// It opens something, which is `open` now: a screen reader hears whether it is.
    pub(crate) fn expanded(mut self, open: bool) -> Self {
        self.expanded = Some(open);
        self
    }

    /// It is one half of two keys joined into one pill.
    pub(crate) fn half(mut self, half: Half) -> Self {
        self.half = Some(half);
        self
    }

    /// A key that is only `icon`: round, and `name` is what it does — in its tooltip and for a screen reader.
    pub fn icon_only(
        id: impl Into<ElementId>,
        icon: IconName,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            icon: Some(icon),
            tooltip: Some(name.into()),
            tooltip_keys: None,
            ..Self::new(id, SharedString::default())
        }
    }

    /// [`Self::icon_only`] with a sign drawn by Schimmer.
    pub(super) fn sign_only(
        id: impl Into<ElementId>,
        sign: Sign,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            sign: Some(sign),
            tooltip: Some(name.into()),
            ..Self::new(id, SharedString::default())
        }
    }

    /// Small: lower, its word smaller — for a key that sits in a row of text, as a diff's keys of a change do.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// A sign before its word.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// What it does, shown while the pointer rests on it.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// The keys that do the same, shown in its tooltip beside what it does — as a binding is written, best read back
    /// from the app's menus ([`crate::menus::keys_of`]), so the hint never tells other keys than the menu.
    /// They stand beside [`Self::tooltip`]'s words; without those there is no tooltip to show them in.
    pub fn tooltip_keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.tooltip_keys = Some(keys.into());
        self
    }

    /// Only its word until it is pointed at: for what can be done with a row, beside the row.
    pub fn quiet(mut self) -> Self {
        self.kind = Kind::Quiet;
        self
    }

    /// The one primary action of a page: the accent, and the largest thing to press.
    pub fn primary(mut self) -> Self {
        self.kind = Kind::Primary;
        self
    }

    /// It takes something away for good: its word wears the colour of danger.
    pub fn grave(mut self) -> Self {
        self.grave = true;
        self
    }

    /// Whether it is the chosen one of a few keys side by side: then it wears the ink.
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self.toggles = true;
        self
    }

    /// Whether it cannot be pressed: then it is fainter, and says so to a screen reader.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called on a click, Enter or Space.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// A veil that lightens or darkens `colour` by `amount`: lighter over a dark colour, darker over a light one.
pub(crate) fn veiled(colour: Hsla, amount: f32) -> Hsla {
    let veil = if light_ground(colour) {
        hsla(0., 0., 0., amount)
    } else {
        hsla(0., 0., 1., amount)
    };
    colour.blend(veil)
}

impl RenderOnce for Key {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        // gpui-base's button sets the Tab stop on the focus it tracks: its own word counts, not the handle's.
        let (focus, tab_stop) = match self.focus.clone() {
            Some(held) => held,
            None => (focus_of(&self.id, window, cx), true),
        };
        let focused = focus.is_focused(window);
        let usable = !self.disabled;
        let wordless = self.label.is_empty();
        debug_assert!(
            !wordless || self.tooltip.is_some(),
            "a key without a word needs a name: Key::icon_only, or a tooltip"
        );
        let (ground, ink, edge) = match (self.kind, self.chosen) {
            (_, true) => (palette.chosen, palette.chosen_ink, palette.chosen),
            // The one primary action that takes something away for good wears the colour of danger, not the accent.
            (Kind::Primary, false) if self.grave => {
                (palette.danger, ink_on(palette.danger), palette.danger)
            }
            (Kind::Primary, false) => (palette.accent, palette.accent_ink, palette.accent),
            (Kind::Plain, false) => (
                palette.card,
                palette.card_ink,
                palette.card_ink.opacity(palette.edge),
            ),
            (Kind::Quiet, false) => (
                gpui_kit::transparent_black(),
                palette.ink,
                gpui_kit::transparent_black(),
            ),
        };
        let ink = if self.grave && !self.chosen && self.kind != Kind::Primary {
            palette.danger
        } else {
            ink
        };
        let quiet = self.kind == Kind::Quiet && !self.chosen;
        // A quiet key shows a well under the pointer; the others lighten or darken a little.
        let (hover, pressed) = if quiet {
            (
                palette.well,
                Hsla {
                    a: (palette.well.a * PRESS_DEEPEN).min(1.),
                    ..palette.well
                },
            )
        } else {
            (veiled(ground, HOVER_VEIL), veiled(ground, PRESS_VEIL))
        };
        let stacked = self.stacked && self.icon.is_some() && !wordless;
        let (height, pad) = match self.kind {
            Kind::Primary => (PRIMARY_HEIGHT, PRIMARY_PAD),
            _ if stacked => (STACKED_HEIGHT, STACKED_PAD),
            _ if self.small => (SMALL_HEIGHT, SMALL_PAD),
            _ => (CONTROL_HEIGHT, PAD),
        };
        // Only a sign is a round key; a sign with a chevron after it is as wide as both.
        let round = wordless && self.trail.is_none();
        let fills = self.fills;
        let key = BaseButton::new(self.id)
            .track_focus(&focus)
            .tab_stop(tab_stop)
            .when(self.leaves_focus, |key| {
                key.focusable(false).tab_stop(false)
            })
            .disabled(self.disabled)
            .selected(self.chosen)
            // A key that can be chosen is a toggle to a screen reader, and says whether it is.
            .when(self.one_of, |key| {
                key.role(Role::RadioButton).aria_selected(self.chosen)
            })
            .when(self.toggles && !self.one_of, |key| {
                key.aria_toggled(if self.chosen {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .when_some(self.expanded, |key, open| key.aria_expanded(open))
            // Its name to a screen reader: what it was told to say, else its word — the word on it is drawn, not
            // read — else, for a key with only a sign, its tooltip.
            .when_some(
                self.spoken.or_else(|| {
                    if wordless {
                        self.tooltip.clone()
                    } else {
                        Some(self.label.clone())
                    }
                }),
                |key, name| key.accessibility_label(name),
            )
            .when_some(self.tooltip, |key, tooltip| {
                let keys = self.tooltip_keys;
                key.tooltip(move |window, cx| {
                    let tip = super::Tip::new(tooltip.clone());
                    match keys.clone() {
                        Some(keys) => tip.keys(keys),
                        None => tip,
                    }
                    .build(window, cx)
                })
            })
            .when_some(self.on_click.filter(|_| usable), |key, on_click| {
                // A key's click is its own: nothing under it gets it too.
                key.on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    on_click(event, window, cx);
                })
            })
            .relative()
            .flex_none()
            .h(grown(height))
            .when(round && !self.fills, |key| key.w(grown(height)))
            .when(!round, |key| key.px(grown(pad)))
            // Its sign and word at its start; stacked, they stay in its middle, as in every key with its word under.
            .when(self.fills, |key| key.w_full())
            .when(self.fills && !stacked, |key| key.justify_start())
            .gap(grown(if stacked { STACKED_GAP } else { ICON_GAP }))
            .when(stacked, |key| key.flex_col().rounded(grown(STACKED_CORNER)))
            .when(!stacked, |key| key.rounded_full())
            .when(self.half == Some(Half::Start), |key| {
                key.rounded_r(grown(SEAM_CORNER)).pr(grown(pad - ICON_GAP))
            })
            .when(self.half == Some(Half::End), |key| {
                key.rounded_l(grown(SEAM_CORNER))
            })
            .bg(ground)
            .border_1()
            .border_color(edge)
            .map(|key| {
                if self.small || stacked {
                    key.text_xs()
                } else {
                    key.text_sm()
                }
            })
            .font_weight(if self.kind == Kind::Primary {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(ink)
            .when(usable, |key| {
                key.cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .active(move |style| style.bg(pressed).top(grown(DIP)))
            })
            .when(!usable, |key| {
                key.inert().cursor_not_allowed().opacity(DISABLED)
            })
            .keyed_ring(focused, window, cx)
            .children(self.icon.map(|icon| Icon::new(icon).small()))
            .children(self.sign.map(|sign| sign.drawn(KEY_SIGN, ink)))
            .map(|key| {
                let trail = self.trail.map(|icon| {
                    let icon = Icon::new(icon);
                    if self.small || stacked {
                        icon.xsmall()
                    } else {
                        icon.small()
                    }
                });
                if stacked {
                    // The word and its chevron, a row under the sign.
                    key.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(grown(STACKED_GAP))
                            .child(self.label)
                            .children(trail),
                    )
                } else {
                    key.when(!wordless, |key| key.child(self.label))
                        .children(trail)
                }
            });
        // A form's column stretches what it holds: a key keeps the width of its words there.
        if fills {
            key.into_any_element()
        } else {
            super::own_width(key).into_any_element()
        }
    }
}
