//! A setting's row: what it sets and a sentence on it at the start, the control that sets it at the end — a switch,
//! a choice, a picker. Rows of settings stand one under the other in a card, a divider between them. A long
//! explanation shows its first sentence; the rest waits behind a round key "i" beside the control and opens under the
//! row ([`SettingRow::more`]). The explanation is as large as the title — on a wide page a smaller one is hard to
//! read —, quieter only in its ink.

use std::panic::Location;

use gpui_kit::assets::IconName;
use gpui_kit::*;

use super::{Key, grown};
use crate::shell::Palette;

/// A setting row's least height, and the room between its words and its control, px.
const ROW_HEIGHT: f32 = 52.;
const CONTROL_GAP: f32 = 16.;
/// The room above and below its words, px: a two-line sentence still breathes.
const ROW_PAD: f32 = 10.;
/// The room between the row and the rest of its explanation, opened under it, px.
const REST_GAP: f32 = 6.;

/// A setting's row.
#[derive(IntoElement)]
pub struct SettingRow {
    title: SharedString,
    detail: Option<SharedString>,
    control: Option<AnyElement>,
    /// The rest of the explanation, folded: the id that keeps it open, the key's name, and the rest.
    more: Option<(ElementId, SharedString, SharedString)>,
    /// Where the app made it: the id of its words.
    at: &'static Location<'static>,
}

impl SettingRow {
    /// The row of the setting `title` ("Mitschnitt").
    #[track_caller]
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            detail: None,
            control: None,
            more: None,
            at: Location::caller(),
        }
    }

    /// A sentence under the title, in the quiet ink: what the setting does. It wraps.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The rest of a long explanation after [`Self::detail`], behind a round key "i" beside the control, named `label`
    /// for a screen reader ("Mehr"): a press opens it under the row, another closes it. The row stays one line or two,
    /// and what is open stays open while the page is shown. `id` keeps that, unique in the window.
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
        // The rest of the explanation, behind a round key beside the control: open, it stands under the whole row.
        let (more_key, rest) = match self.more {
            Some((id, label, rest)) => {
                let open = window.use_keyed_state((id.clone(), "more"), cx, |_, _| false);
                let shown = *open.read(cx);
                let key = Key::icon_only(id, IconName::Info, label)
                    .quiet()
                    .chosen(shown)
                    .expanded(shown)
                    .on_click(move |_, _, cx| {
                        open.update(cx, |open, cx| {
                            *open = !*open;
                            cx.notify();
                        });
                    });
                (Some(key), shown.then_some(rest))
            }
            None => (None, None),
        };
        div()
            .flex()
            .flex_col()
            .w_full()
            .min_h(grown(ROW_HEIGHT))
            .py(grown(ROW_PAD))
            .gap(grown(REST_GAP))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(grown(CONTROL_GAP))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(
                                super::words(
                                    super::made_at(self.at, &self.title),
                                    self.title.clone(),
                                ),
                            ))
                            .children(self.detail.map(|detail| {
                                div()
                                    .text_sm()
                                    .text_color(palette.quiet)
                                    .child(super::words(
                                        (super::made_at(self.at, &self.title), "detail"),
                                        detail,
                                    ))
                            })),
                    )
                    .children(more_key.map(|key| div().flex_none().child(key)))
                    .children(self.control.map(|control| div().flex_none().child(control))),
            )
            .children(rest.map(|rest| div().text_sm().text_color(palette.quiet).child(rest)))
    }
}
