//! A disclosure: a heading that opens what lies under it, and closes it again — for what is seldom needed ("Mehr
//! Einstellungen"). An accordion is a stack of them of which one stands open at a time. The chevron turns as it
//! opens and what it opens fades in, at once where motion is to be spared; a screen reader hears whether it is open.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::{Button as BaseButton, spring};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{DISABLED, Divider, Inert as _, focus_of, grown};
use crate::motion::{TURN, comes};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// A heading's height, and the room before what it opens, px.
const HEADING_HEIGHT: f32 = 40.;
const OPENED_BELOW: f32 = 12.;
/// The room between the chevron and the heading's words, px.
const CHEVRON_GAP: f32 = 8.;
/// A quarter turn: the chevron points down once open.
const QUARTER_TURN: f32 = std::f32::consts::FRAC_PI_2;

type Toggled = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A disclosure. Controlled: `on_toggle` gets whether it is asked to open; the owner keeps it and draws again.
#[derive(IntoElement)]
pub struct Disclosure {
    id: ElementId,
    title: SharedString,
    content: AnyElement,
    open: bool,
    disabled: bool,
    on_toggle: Option<Toggled>,
}

impl Disclosure {
    /// A disclosure titled `title`, opening `content`.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            content: content.into_any_element(),
            open: false,
            disabled: false,
            on_toggle: None,
        }
    }

    /// Whether it is open.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Whether it cannot be opened or closed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with whether a click, Enter or Space asks it to open.
    pub fn on_toggle(mut self, toggle: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(toggle));
        self
    }
}

impl RenderOnce for Disclosure {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let open = self.open;
        let usable = !self.disabled && self.on_toggle.is_some();
        let opened = ElementId::from((self.id.clone(), "opened"));
        let turned = spring(
            (self.id.clone(), "turn"),
            if open { 1. } else { 0. },
            TURN,
            window,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(
                BaseButton::new(self.id)
                    .track_focus(&focus)
                    .accessibility_label(self.title.clone())
                    .disabled(!usable)
                    .aria_expanded(open)
                    .when_some(self.on_toggle.filter(|_| usable), |heading, toggle| {
                        // A heading's click is its own: nothing under it gets it too.
                        heading
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                toggle(&!open, window, cx);
                            })
                            .cursor_pointer()
                    })
                    .when(!usable, |heading| {
                        heading.inert().cursor_not_allowed().opacity(DISABLED)
                    })
                    .flex()
                    .items_center()
                    .justify_start()
                    .gap(grown(CHEVRON_GAP))
                    .w_full()
                    .h(grown(HEADING_HEIGHT))
                    .rounded_md()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.ink)
                    .keyed_ring(focused, window, cx)
                    .child(
                        Icon::new(IconName::ChevronRight)
                            .small()
                            .text_color(palette.quiet)
                            .rotate(radians(QUARTER_TURN * turned)),
                    )
                    .child(self.title),
            )
            // What it opens fades in, as an overlay comes; the height is there at once, so nothing under it glides.
            .when(open, |disclosure| {
                disclosure.child(comes(
                    opened,
                    div().pb(grown(OPENED_BELOW)).child(self.content),
                    cx,
                ))
            })
    }
}

type Opened = Rc<dyn Fn(Option<usize>, &mut Window, &mut App)>;

/// An accordion: disclosures one under the other, one open at a time. Controlled: `on_open` gets the one asked to
/// open, or none when the open one is closed.
#[derive(IntoElement)]
pub struct Accordion {
    id: ElementId,
    sections: Vec<(SharedString, AnyElement)>,
    open: Option<usize>,
    on_open: Option<Opened>,
}

impl Accordion {
    /// An accordion, all closed.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            sections: Vec::new(),
            open: None,
            on_open: None,
        }
    }

    /// A section titled `title`, opening `content`.
    pub fn section(mut self, title: impl Into<SharedString>, content: impl IntoElement) -> Self {
        self.sections
            .push((title.into(), content.into_any_element()));
        self
    }

    /// The section open.
    pub fn open(mut self, open: Option<usize>) -> Self {
        self.open = open;
        self
    }

    /// Called with the section asked to open, or none.
    pub fn on_open(
        mut self,
        open: impl Fn(Option<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(open));
        self
    }
}

impl RenderOnce for Accordion {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let open = self.open;
        let mut stack = div().flex().flex_col().w_full();
        for (index, (title, content)) in self.sections.into_iter().enumerate() {
            if index > 0 {
                stack = stack.child(Divider::new());
            }
            let section = Disclosure::new(
                ElementId::from((self.id.clone(), SharedString::from(index.to_string()))),
                title,
                content,
            )
            .open(open == Some(index));
            stack = stack.child(match self.on_open.clone() {
                Some(on_open) => section.on_toggle(move |opens, window, cx| {
                    on_open(opens.then_some(index), window, cx);
                }),
                None => section,
            });
        }
        stack
    }
}
