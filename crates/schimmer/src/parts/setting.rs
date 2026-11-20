//! A setting's row: what it sets and a sentence on it at the start, the control that sets it at the end — a switch,
//! a choice, a picker. Rows of settings stand one under the other in a card, a divider between them.

use gpui_kit::*;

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
}

impl SettingRow {
    /// The row of the setting `title` ("Mitschnitt").
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            detail: None,
            control: None,
        }
    }

    /// A sentence under the title, in the quiet ink: what the setting does. It wraps.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The control at its end.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }
}

impl RenderOnce for SettingRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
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
                    ),
            )
            .children(self.control.map(|control| div().flex_none().child(control)))
    }
}
