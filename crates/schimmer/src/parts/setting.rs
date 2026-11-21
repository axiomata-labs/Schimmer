//! A setting's row: what it sets and a sentence on it at the start, the control that sets it at the end — a switch,
//! a choice, a picker. Rows of settings stand one under the other in a card, a divider between them. A long
//! explanation shows its first sentence; the rest waits behind a quiet "more" ([`SettingRow::more`]).

use gpui_kit::base::Button as BaseButton;
use gpui_kit::*;

use super::focus_of;
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// A setting row's least height, and the room between its words and its control, px.
const ROW_HEIGHT: f32 = 52.;
const CONTROL_GAP: f32 = 16.;
/// The room above and below its words, px: a two-line sentence still breathes.
const ROW_PAD: f32 = 10.;

/// A setting's row.
#[derive(IntoElement)]
pub struct SettingRow {
    title: SharedString,
    detail: Option<SharedString>,
    control: Option<AnyElement>,
    /// The rest of the explanation, folded: the id that keeps it open, the word that opens it, and the rest.
    more: Option<(ElementId, SharedString, SharedString)>,
}

impl SettingRow {
    /// The row of the setting `title` ("Mitschnitt").
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            detail: None,
            control: None,
            more: None,
        }
    }

    /// A sentence under the title, in the quiet ink: what the setting does. It wraps.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The rest of a long explanation after [`Self::detail`], behind the quiet word `label` ("Mehr"): the row stays
    /// one line or two, and what is open stays open while the page is shown. `id` keeps that, unique in the window.
    pub fn more(
        mut self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        rest: impl Into<SharedString>,
    ) -> Self {
        self.more = Some((id.into(), label.into(), rest.into()));
        self
    }

    /// The control at its end.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }
}

impl RenderOnce for SettingRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        // The rest of the explanation: shown once opened, else the word that opens it.
        let more = self.more.map(|(id, label, rest)| {
            let open = window.use_keyed_state((id.clone(), "more"), cx, |_, _| false);
            if *open.read(cx) {
                div().child(rest).into_any_element()
            } else {
                let focus = focus_of(&id, window, cx);
                let focused = focus.is_focused(window);
                let word = BaseButton::new(id)
                    .track_focus(&focus)
                    .accessibility_label(label.clone())
                    .keyed_ring(focused, window, cx)
                    .cursor_pointer()
                    .text_color(palette.ink)
                    .hover(|word| word.underline())
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        open.update(cx, |open, cx| {
                            *open = true;
                            cx.notify();
                        });
                    })
                    .child(label);
                // In a row of its own it stays as wide as its word, at the start, under the sentence.
                div().flex().child(word).into_any_element()
            }
        });
        div()
            .flex()
            .items_center()
            .gap(px(CONTROL_GAP))
            .w_full()
            .min_h(px(ROW_HEIGHT))
            .py(px(ROW_PAD))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(self.title),
                    )
                    .children(
                        self.detail
                            .map(|detail| div().text_xs().text_color(palette.quiet).child(detail)),
                    )
                    .children(
                        more.map(|more| div().text_xs().text_color(palette.quiet).child(more)),
                    ),
            )
            .children(self.control.map(|control| div().flex_none().child(control)))
    }
}
