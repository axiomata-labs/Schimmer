//! The button: a key of glass raised from its pane, that dips when pressed. Three kinds — the plain key, the quiet
//! one that is only its word until pointed at, and the one primary action of a page, which wears the accent and is
//! the largest thing to press. Focus, Enter and Space, and what a screen reader hears are gpui-base's.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, ThemeStyled as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::surface::{CONTROL_HEIGHT, Tone};

/// The height of the one primary action: larger than every other control.
const PRIMARY_HEIGHT: f32 = 34.;
/// How far a key dips when pressed, px.
const DIP: f32 = 1.;

/// What a button is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A key of glass.
    Plain,
    /// Only its word, until it is pointed at.
    Quiet,
    /// The one primary action.
    Primary,
}

/// What is called when the button is clicked.
type Clicked = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A button. See the module.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    tooltip: Option<SharedString>,
    kind: Kind,
    disabled: bool,
    selected: bool,
    grave: bool,
    on_click: Option<Clicked>,
}

impl Button {
    /// A plain key without a word yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: SharedString::default(),
            icon: None,
            tooltip: None,
            kind: Kind::Plain,
            disabled: false,
            selected: false,
            grave: false,
            on_click: None,
        }
    }

    /// Its word.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// A sign before its word, or in place of it: then [`Self::tooltip`] says what it does.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// What it does, shown while the pointer rests on it — and what a screen reader calls a button without a word.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Only its word, until it is pointed at: for what can be done with a row, beside the row.
    pub fn quiet(mut self) -> Self {
        self.kind = Kind::Quiet;
        self
    }

    /// The one primary action of a page.
    pub fn primary(mut self) -> Self {
        self.kind = Kind::Primary;
        self
    }

    /// It takes something away for good: its word wears the theme's colour of danger, so it is told from the keys
    /// beside it at a glance.
    pub fn grave(mut self) -> Self {
        self.grave = true;
        self
    }

    /// Whether it can be pressed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether it is the chosen one of a few keys side by side.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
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

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tone = Tone::of(cx);
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let focused = focus.is_focused(window);
        let usable = !self.disabled;
        let wordless = self.label.is_empty();
        let base = BaseButton::new(self.id)
            .disabled(self.disabled)
            .when_some(self.tooltip.clone().filter(|_| wordless), |button, name| {
                button.accessibility_label(name)
            })
            .when_some(self.tooltip, |button, tooltip| {
                button.tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
            })
            .gap(px(6.))
            .selected(self.selected)
            .track_focus(&focus)
            .when_some(self.on_click, |button, on_click| {
                // Its click is its own: what lies under it — her stage begins a conversation on a click — never gets it too.
                button.on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    on_click(event, window, cx);
                })
            })
            .relative()
            .flex_none()
            .rounded_full()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .when(usable, |button| button.cursor_pointer())
            .when(!usable, |button| button.cursor_not_allowed().opacity(0.5));
        // A grave key's word is the colour of danger, at rest and under the pointer.
        let word = if self.grave {
            cx.theme().danger
        } else {
            tone.ink
        };
        let button = match self.kind {
            Kind::Plain => {
                let (rest, lifted, pressed) = if self.selected {
                    (tone.nub(), tone.nub(), tone.well())
                } else {
                    (tone.key(0.), tone.key(1.), tone.well())
                };
                rest.on(base.h(px(CONTROL_HEIGHT)).px(px(13.)).text_color(word))
                    .when(usable, |button| {
                        button
                            .hover(|style| style.bg(lifted.fill()).border_color(lifted.edge))
                            .active(|style| {
                                style
                                    .bg(pressed.fill())
                                    .shadow(pressed.shadows.clone())
                                    .top(px(DIP))
                            })
                    })
            }
            Kind::Quiet => base
                .h(px(CONTROL_HEIGHT))
                .when(wordless, |button| button.w(px(CONTROL_HEIGHT)))
                .when(!wordless, |button| button.px(px(10.)))
                .text_color(if self.grave { word } else { word.opacity(0.86) })
                .when(usable, |button| {
                    button
                        .hover(|style| style.bg(tone.wash()).text_color(word))
                        .active(|style| {
                            style
                                .bg(tone.wash().opacity(tone.wash().a * 2.))
                                .top(px(DIP))
                        })
                }),
            Kind::Primary => {
                let (rest, lifted, pressed) = (tone.living(0.), tone.living(1.), tone.living(-1.));
                rest.on(base
                    .h(px(PRIMARY_HEIGHT))
                    .px(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().primary_foreground))
                    .when(usable, |button| {
                        button
                            .hover(|style| style.bg(lifted.fill()))
                            .active(|style| style.bg(pressed.fill()).top(px(DIP)))
                    })
            }
        };
        button
            .when(focused, |button| button.focus_ring_style(window, cx))
            .children(self.icon.map(|icon| Icon::new(icon).small()))
            .when(!wordless, |button| button.child(self.label))
    }
}
