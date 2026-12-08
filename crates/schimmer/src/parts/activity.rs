//! An activity feed: what happened, one after another down a line — each a mark on the line (a dot, or a sign in a
//! circle), its title in the ink, when in the quiet ink beside it, and what more there is to say under it. To a
//! screen reader it is a list of its entries.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{grown, line};
use crate::shell::Palette;

/// The column the marks and the line stand in, px.
const MARK_COLUMN: f32 = 24.;
/// A plain mark's side, and a mark with a sign, px.
const DOT: f32 = 8.;
const SIGN_MARK: f32 = 24.;
/// The line's width, px.
const LINE: f32 = 2.;
/// How far the title stands from its mark, and the room below an entry before the next, px.
const MARK_GAP: f32 = 12.;
const ENTRY_GAP: f32 = 16.;
/// How far a plain mark stands from the top of its entry: in the middle of the title's line, px.
const DOT_TOP: f32 = 7.;
/// The room between the title and its time, and above what more there is to say, px.
const TIME_GAP: f32 = 8.;
const DETAIL_GAP: f32 = 4.;

/// Something that happened.
pub struct ActivityEntry {
    title: SharedString,
    time: Option<SharedString>,
    icon: Option<IconName>,
    detail: Option<AnyElement>,
}

impl ActivityEntry {
    /// What happened ("Ada hat die Aufnahme geschnitten").
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            time: None,
            icon: None,
            detail: None,
        }
    }

    /// When, in the app's words ("vor 2 Stunden").
    pub fn time(mut self, time: impl Into<SharedString>) -> Self {
        self.time = Some(time.into());
        self
    }

    /// A sign in its mark, in place of a dot.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// What more there is to say, under it: words or a part.
    pub fn detail(mut self, detail: impl IntoElement) -> Self {
        self.detail = Some(detail.into_any_element());
        self
    }
}

/// What happened, down a line.
#[derive(IntoElement)]
pub struct ActivityFeed {
    id: ElementId,
    name: SharedString,
    entries: Vec<ActivityEntry>,
}

impl ActivityFeed {
    /// A feed named `name` for a screen reader ("Verlauf"), of `entries` from the top.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        entries: impl IntoIterator<Item = ActivityEntry>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            entries: entries.into_iter().collect(),
        }
    }
}

impl RenderOnce for ActivityFeed {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let last = self.entries.len().saturating_sub(1);
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .role(Role::List)
            .aria_label(self.name)
            .children(self.entries.into_iter().enumerate().map(|(index, entry)| {
                let mark = match entry.icon {
                    Some(icon) => div()
                        .flex_none()
                        .size(grown(SIGN_MARK))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(palette.well)
                        .text_color(palette.ink)
                        .child(Icon::new(icon).small()),
                    None => div()
                        .flex_none()
                        .size(grown(DOT))
                        .rounded_full()
                        .bg(palette.quiet),
                };
                // A dot stands lower than a sign, in the middle of the title's line: the line from the entry before
                // runs on down to it.
                let column = div()
                    .flex_none()
                    .w(grown(MARK_COLUMN))
                    .flex()
                    .flex_col()
                    .items_center()
                    .when(entry.icon.is_none(), |column| {
                        column.child(
                            div()
                                .flex_none()
                                .h(grown(DOT_TOP))
                                .w(grown(LINE))
                                .when(index > 0, |line_above| line_above.bg(line(&palette))),
                        )
                    })
                    .child(mark)
                    // The line runs on from under the mark to the next entry; the last has none below it.
                    .when(index < last, |column| {
                        column.child(
                            div()
                                .flex_1()
                                .w(grown(LINE))
                                .rounded_full()
                                .bg(line(&palette)),
                        )
                    });
                let head = div()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .gap_x(grown(TIME_GAP))
                    .child(div().text_color(palette.ink).child(entry.title))
                    .children(
                        entry
                            .time
                            .map(|time| div().text_sm().text_color(palette.quiet).child(time)),
                    );
                div()
                    .id(index)
                    .role(Role::ListItem)
                    .flex()
                    .gap(grown(MARK_GAP))
                    .child(column)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(index < last, |body| body.pb(grown(ENTRY_GAP)))
                            .child(head)
                            .children(entry.detail.map(|detail| {
                                div()
                                    .mt(grown(DETAIL_GAP))
                                    .text_sm()
                                    .text_color(palette.quiet)
                                    .child(detail)
                            })),
                    )
            }))
    }
}
