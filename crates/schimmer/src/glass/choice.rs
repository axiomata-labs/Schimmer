//! A choice of a few options side by side: a well with the options in it, and a nub that glides to the chosen one.
//! Every option is a button of gpui-base's — it takes focus, Enter and Space, and a screen reader hears which one
//! is chosen.

use std::rc::Rc;

use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::ThemeStyled as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::marker::{Spots, Way};
use super::surface::{CONTROL_HEIGHT, Tone};

/// The room between the well's edge and its options, the well's border included.
const INSET: f32 = 3.;
/// The height of an option, px: the well around it is as tall as every other control.
const OPTION_HEIGHT: f32 = CONTROL_HEIGHT - 2. * INSET;

/// What is called with the index of the option clicked.
type Pick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A choice of a few options, the chosen one marked. See [`segmented`].
#[derive(IntoElement)]
pub struct Choice {
    id: ElementId,
    labels: Vec<SharedString>,
    chosen: usize,
    disabled: bool,
    pick: Pick,
}

impl Choice {
    /// Whether the choice can be changed: while it cannot, it shows what is chosen, fainter.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// A choice of a few options side by side, the chosen one marked. `pick` gets the index of the one clicked.
pub fn segmented(
    id: &'static str,
    labels: impl IntoIterator<Item = SharedString>,
    chosen: usize,
    pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Choice {
    Choice {
        id: id.into(),
        labels: labels.into_iter().collect(),
        chosen,
        disabled: false,
        pick: Rc::new(pick),
    }
}

impl RenderOnce for Choice {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tone = Tone::of(cx);
        let spots = Spots::keyed((self.id.clone(), "spots"), window, cx);
        let (chosen, disabled) = (self.chosen, self.disabled);
        let options: Vec<AnyElement> = self
            .labels
            .into_iter()
            .enumerate()
            .map(|(index, label)| {
                let id = ElementId::from((self.id.clone(), SharedString::from(index.to_string())));
                let focus = window
                    .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle())
                    .read(cx)
                    .clone();
                let focused = focus.is_focused(window);
                let pick = Rc::clone(&self.pick);
                BaseButton::new(id)
                    .selected(index == chosen)
                    .disabled(disabled)
                    .track_focus(&focus)
                    // An option's click is its own: nothing under the choice gets it too.
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        pick(index, window, cx);
                    })
                    .relative()
                    .flex_none()
                    .h(px(OPTION_HEIGHT))
                    .px(px(11.))
                    .rounded_full()
                    .when(disabled, |option| option.cursor_not_allowed().opacity(0.55))
                    .when(!disabled, |option| option.cursor_pointer())
                    .text_sm()
                    // One weight for all: a heavier chosen one would push its neighbours aside.
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if index == chosen {
                        tone.ink
                    } else {
                        tone.quiet
                    })
                    // An option that could be taken answers the pointer: a wash under it, deeper when pressed.
                    .when(index != chosen && !disabled, |option| {
                        option
                            .hover(|style| style.text_color(tone.ink).bg(tone.wash()))
                            .active(|style| style.bg(tone.wash().opacity(tone.wash().a * 2.2)))
                    })
                    .when(focused, |option| option.focus_ring_style(window, cx))
                    .child(spots.note(index))
                    .child(label)
                    .into_any_element()
            })
            .collect();
        tone.well()
            .on(div()
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .rounded_full()
                .p(px(INSET - 1.)))
            .child(spots.marker(chosen, Way::Across, tone.nub(), px(OPTION_HEIGHT / 2.)))
            .children(options)
    }
}
