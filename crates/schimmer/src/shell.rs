//! The plain parts of a page on gpui-kit's own look — its head, an empty state, a choice of a few options, a
//! settings row — for a window that does not wear the glass yet ([`crate::glass`] has their counterparts).
//! Each takes plain values and draws in the theme's colours; none knows which app it is in.

use gpui_kit::assets::IconName;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonGroup};
use gpui_kit::component::{ActiveTheme as _, Icon, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::theme::{ICON_LARGE, PAGE_PADDING};

/// A page: its title, one line saying what it is for, and its content below.
pub fn page(
    title: impl Into<SharedString>,
    lead: impl Into<SharedString>,
    content: impl IntoElement,
    cx: &App,
) -> Div {
    v_flex()
        .size_full()
        .min_w_0()
        .p(PAGE_PADDING)
        .gap_6()
        .child(
            v_flex()
                .gap_1()
                .child(div().text_2xl().font_semibold().child(title.into()))
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(lead.into()),
                ),
        )
        .child(content)
}

/// What a page shows while it has nothing yet: an icon, what will be here, and how it comes.
pub fn empty_state(
    icon: IconName,
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    cx: &App,
) -> Div {
    v_flex()
        .flex_1()
        .items_center()
        .justify_center()
        .gap_3()
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_dashed()
        .border_color(cx.theme().input)
        .p_8()
        .child(
            Icon::new(icon)
                .size(ICON_LARGE)
                .text_color(cx.theme().muted_foreground),
        )
        .child(div().font_semibold().child(title.into()))
        .child(
            div()
                .max_w(px(460.))
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .child(text.into()),
        )
}

/// One row of a settings page: what it sets on the left, its control on the right.
pub fn setting_row(
    label: impl Into<SharedString>,
    hint: impl Into<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap_6()
        .py_4()
        .border_b_1()
        .border_color(cx.theme().border)
        // The text gives way and wraps; the control keeps its width, so every row's control ends at the same edge.
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(div().font_medium().child(label.into()))
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(hint.into()),
                ),
        )
        .child(div().flex_none().child(control))
}

/// A choice of a few options side by side, the chosen one marked. `pick` gets the index of the one clicked.
pub fn segmented(
    id: &'static str,
    labels: impl IntoIterator<Item = SharedString>,
    chosen: usize,
    pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> ButtonGroup {
    ButtonGroup::new(id)
        .outline()
        .small()
        .children(labels.into_iter().enumerate().map(|(index, label)| {
            Button::new((id, index))
                .label(label)
                .selected(index == chosen)
                .when(index == chosen, |button| button.font_semibold())
        }))
        .on_click(move |picked, window, cx| {
            if let Some(&index) = picked.first() {
                pick(index, window, cx);
            }
        })
}
