//! Chips and badges. A filter chip is a small pill that narrows what a page shows ("Nur Stimmen"): pressed, it is
//! chosen and wears the ink; one that was added by hand carries a × that takes it away again (whoever takes it away
//! hands the focus on, to a neighbour: the chip and its × are gone). A badge is smaller
//! still and cannot be pressed: a count or a state beside a name — quiet in a well, in the accent where something
//! lives, in the colour of care where something is due, in the colour of danger where something failed. Both may
//! wear a hue the app gives instead — a label's colour —, muted so that their words read.

use std::panic::Location;

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{DISABLED, HOVER_VEIL, Inert as _, focus_of, grown};
use crate::ring::KeyedRing as _;
use crate::shell::{Palette, ink_on};

/// A chip's height, the room beside its word and the side of its ×, px.
const CHIP_HEIGHT: f32 = 28.;
const CHIP_PAD: f32 = 12.;
const REMOVE: f32 = 20.;
/// The room between a chip's word and its ×, and the × from the chip's end, px.
const REMOVE_GAP: f32 = 2.;
const REMOVE_INSET: f32 = 4.;
/// A badge's height and the room beside its word, px.
const BADGE_HEIGHT: f32 = 18.;
const BADGE_PAD: f32 = 7.;

type Asked = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type Removed = Rc<dyn Fn(&mut Window, &mut App)>;

/// A filter chip. Controlled: `on_click` gets whether it is asked to be chosen; the owner keeps it and draws again.
#[derive(IntoElement)]
pub struct Chip {
    id: ElementId,
    label: SharedString,
    chosen: bool,
    disabled: bool,
    hue: Option<f32>,
    on_click: Option<Asked>,
    remove: Option<(SharedString, Removed)>,
}

impl Chip {
    /// A chip with `label` on it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            chosen: false,
            disabled: false,
            hue: None,
            on_click: None,
            remove: None,
        }
    }

    /// Whether it is chosen: then what it names is what the page shows.
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    /// Whether it cannot be pressed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Tinted in `hue` (0–1 round the wheel) while it is not chosen: a label's colour. Muted, and its words read in
    /// both appearances ([`Palette::hued`]); chosen, it wears the ink as every chip does.
    pub fn hue(mut self, hue: f32) -> Self {
        self.hue = Some(hue);
        self
    }

    /// Called with whether a click, Enter or Space asks it to be chosen.
    pub fn on_click(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// A × that takes the chip away, named `name` for a screen reader and in its tooltip ("Stimmen entfernen").
    pub fn on_remove(
        mut self,
        name: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.remove = Some((name.into(), Rc::new(handler)));
        self
    }
}

impl RenderOnce for Chip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let usable = !self.disabled;
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let (ground, ink) = match (self.chosen, self.hue) {
            (true, _) => (palette.chosen, palette.chosen_ink),
            (false, Some(hue)) => palette.hued(hue),
            (false, None) => (palette.well, palette.ink),
        };
        let chosen = self.chosen;
        let pressable = self.on_click.is_some();
        let remove = self.remove.map(|(name, removed)| {
            let id = ElementId::from((self.id.clone(), "remove"));
            let focus = focus_of(&id, window, cx);
            let focused = focus.is_focused(window);
            BaseButton::new(id)
                .track_focus(&focus)
                .disabled(self.disabled)
                .accessibility_label(name.clone())
                .tooltip(move |window, cx| super::Tip::new(name.clone()).build(window, cx))
                .when(usable, |key| {
                    key.on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        removed(window, cx);
                    })
                    .cursor_pointer()
                    .hover(move |style| style.bg(ink.opacity(HOVER_VEIL)))
                })
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(grown(REMOVE))
                .rounded_full()
                .text_color(ink)
                .keyed_ring(focused, window, cx)
                .child(Icon::new(IconName::Close).xsmall())
        });
        let removable = remove.is_some();
        let pad_right = if removable { 0. } else { CHIP_PAD };
        let label = match self.on_click {
            // A chip that can be pressed is a toggle: a stop for the Tab key, and says whether it is chosen.
            Some(on_click) => BaseButton::new(self.id)
                .track_focus(&focus)
                // Its word is drawn, not read: it is the chip's name too.
                .accessibility_label(self.label.clone())
                .disabled(self.disabled)
                .selected(chosen)
                .aria_toggled(if chosen {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .when(usable, |chip| {
                    // A chip's click is its own: nothing under it gets it too.
                    chip.on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        on_click(&!chosen, window, cx);
                    })
                    .cursor_pointer()
                })
                .when(!usable, |chip| chip.inert().cursor_not_allowed())
                .h_full()
                .pl(grown(CHIP_PAD))
                .pr(grown(pad_right))
                .rounded_full()
                .keyed_ring(focused, window, cx)
                .child(self.label)
                .into_any_element(),
            // One that cannot — only taken away by its × — is its word alone.
            None => div()
                .flex()
                .items_center()
                .h_full()
                .pl(grown(CHIP_PAD))
                .pr(grown(pad_right))
                .child(super::words((self.id, "label"), self.label))
                .into_any_element(),
        };
        debug_assert!(
            pressable || removable,
            "a chip does something: on_click, on_remove or both"
        );
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(grown(REMOVE_GAP))
            .h(grown(CHIP_HEIGHT))
            .pr(grown(if removable { REMOVE_INSET } else { 0. }))
            .rounded_full()
            .bg(ground)
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(ink)
            .when(pressable && usable, |chip| {
                chip.hover(move |style| style.bg(ground.blend(ink.opacity(HOVER_VEIL))))
            })
            .when(!usable, |chip| chip.opacity(DISABLED))
            .child(label)
            .children(remove)
    }
}

/// How a badge shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeTone {
    /// In a well: a count, a kind.
    #[default]
    Quiet,
    /// In the accent: something lives or waits there.
    Live,
    /// In the colour of care: something is due soon, or wants a look.
    Warn,
    /// In the colour of danger: something failed there.
    Grave,
}

/// A badge: a count or a state beside a name. It cannot be pressed.
#[derive(IntoElement)]
pub struct Badge {
    label: SharedString,
    tone: BadgeTone,
    hue: Option<f32>,
    /// Where the app made it: the id of its words.
    at: &'static Location<'static>,
}

impl Badge {
    /// A quiet badge with `label` on it.
    #[track_caller]
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            tone: BadgeTone::default(),
            hue: None,
            at: Location::caller(),
        }
    }

    /// How it shows.
    pub fn tone(mut self, tone: BadgeTone) -> Self {
        self.tone = tone;
        self
    }

    /// Tinted in `hue` (0–1 round the wheel) instead of its tone: a label's colour. Muted, and its words read in
    /// both appearances ([`Palette::hued`]).
    pub fn hue(mut self, hue: f32) -> Self {
        self.hue = Some(hue);
        self
    }
}

impl RenderOnce for Badge {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (ground, ink) = match (self.hue, self.tone) {
            (Some(hue), _) => palette.hued(hue),
            // The full ink: small words on a well need it to be read.
            (None, BadgeTone::Quiet) => (palette.well, palette.ink),
            (None, BadgeTone::Live) => (palette.accent, palette.accent_ink),
            (None, BadgeTone::Warn) => (palette.warning, ink_on(palette.warning)),
            (None, BadgeTone::Grave) => (palette.danger, ink_on(palette.danger)),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(grown(BADGE_HEIGHT))
            .min_w(grown(BADGE_HEIGHT))
            .px(grown(BADGE_PAD))
            .rounded_full()
            .bg(ground)
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(ink)
            .child(super::words(
                super::made_at(self.at, &self.label),
                self.label,
            ))
    }
}
