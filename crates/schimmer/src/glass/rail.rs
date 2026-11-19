//! The navigation: a pane floating at the window's left with the app's name, its pages, and one page apart at the
//! bottom. A nub glides to the page shown. Selection is neutral glass; only the sign beside the name wears the
//! accent, and only while something lives.

use std::rc::Rc;

use crate::theme::ICON;
use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, ThemeStyled as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::marker::{Spots, Way};
use super::surface::{PANE_RADIUS, Tone, fade_line};

/// The rail's width, px.
pub const RAIL_WIDTH: Pixels = px(204.);
/// The height of one page's row.
const ROW_HEIGHT: f32 = 36.;
/// The corner of a row and of the nub on it.
const ROW_CORNER: f32 = 12.;
/// The height of the count of what waits on a page, px: a circle for one digit, a pill for more.
const COUNT: f32 = 18.;
/// The side of the sign beside the name.
const SIGN: f32 = 8.;

/// What is called when a page is picked.
pub type Go = Rc<dyn Fn(&mut Window, &mut App)>;

/// One page in the rail.
pub struct RailItem {
    /// Its sign.
    pub icon: IconName,
    /// Its name.
    pub label: SharedString,
    /// Called when it is picked.
    pub pick: Go,
}

/// The navigation. See the module.
#[derive(IntoElement)]
pub struct Rail {
    id: ElementId,
    name: SharedString,
    /// Whether the sign beside the name glows.
    alive: bool,
    /// The room at the head's left that is the window's own: its three buttons stand there.
    lead: Pixels,
    items: Vec<RailItem>,
    /// The page that stands apart at the bottom.
    apart: Option<RailItem>,
    /// The page shown: an index into the pages, with the one apart counted last.
    chosen: usize,
    /// What waits on a page: the page's index, the count shown at the end of its row, and what a screen reader
    /// hears of it.
    waiting: Vec<(usize, SharedString, SharedString)>,
    /// Where a group of pages begins, under a quiet heading: the page's index and the heading.
    sections: Vec<(usize, SharedString)>,
}

impl Rail {
    /// A rail under the app's `name`, without pages yet.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            alive: false,
            lead: px(0.),
            items: Vec::new(),
            apart: None,
            chosen: 0,
            waiting: Vec::new(),
            sections: Vec::new(),
        }
    }

    /// The pages, from the top.
    pub fn items(mut self, items: impl IntoIterator<Item = RailItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    /// The page at the bottom, apart from the others.
    pub fn apart(mut self, item: RailItem) -> Self {
        self.apart = Some(item);
        self
    }

    /// The page shown, counted from the top with the one apart last.
    pub fn chosen(mut self, chosen: usize) -> Self {
        self.chosen = chosen;
        self
    }

    /// Something waits for the owner on the page `index` (counted as for [`Self::chosen`]): `count` shows at the
    /// end of its row in the accent — the one place in the rail where it belongs — and a screen reader hears
    /// `named` ("2 proposals wait") after the page's name.
    pub fn waiting(
        mut self,
        index: usize,
        count: impl Into<SharedString>,
        named: impl Into<SharedString>,
    ) -> Self {
        self.waiting.push((index, count.into(), named.into()));
        self
    }

    /// Begins a group at the page `index` (counted as for [`Self::chosen`], not the one apart) under a quiet
    /// `heading`: pages that are not the app's own — a plugin's (Axiomata's plugins.md Q15) — stand apart from its own.
    pub fn section(mut self, index: usize, heading: impl Into<SharedString>) -> Self {
        self.sections.push((index, heading.into()));
        self
    }

    /// Leaves `lead` of the head's left to the window's own buttons; the name moves to the right of them.
    pub fn lead(mut self, lead: Pixels) -> Self {
        self.lead = lead;
        self
    }

    /// Whether something lives: the sign beside the name glows in the accent then.
    pub fn alive(mut self, alive: bool) -> Self {
        self.alive = alive;
        self
    }
}

impl RenderOnce for Rail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tone = Tone::of(cx);
        let spots = Spots::keyed((self.id.clone(), "spots"), window, cx);
        let chosen = self.chosen;
        let waiting = self.waiting;
        let mut row = |index: usize, item: RailItem| {
            let count = waiting
                .iter()
                .find(|(page, _, _)| *page == index)
                .map(|(_, count, named)| (count.clone(), named.clone()));
            let id = ElementId::from((self.id.clone(), SharedString::from(index.to_string())));
            let focus = window
                .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone();
            let focused = focus.is_focused(window);
            let here = index == chosen;
            let colour = if here { tone.ink } else { tone.quiet };
            let pick = item.pick;
            BaseButton::new(id)
                .selected(here)
                .track_focus(&focus)
                .when_some(count.clone(), |row, (_, named)| {
                    row.accessibility_label(format!("{}, {named}", item.label))
                })
                // A page's click is its own: nothing under the rail gets it too.
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    pick(window, cx);
                })
                .relative()
                .w_full()
                .h(px(ROW_HEIGHT))
                .px(px(12.))
                .gap(px(10.))
                .justify_start()
                .rounded(px(ROW_CORNER))
                .cursor_pointer()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(colour)
                .when(!here, |row| {
                    row.hover(|style| style.bg(tone.wash()).text_color(tone.ink))
                })
                .when(focused, |row| row.focus_ring_style(window, cx))
                .child(spots.note(index))
                .child(Icon::new(item.icon).with_size(ICON).text_color(colour))
                .child(div().flex_1().min_w_0().truncate().child(item.label))
                .children(count.map(|(count, _)| {
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .h(px(COUNT))
                        .min_w(px(COUNT))
                        .px(px(6.))
                        .rounded_full()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .bg(tone.accent)
                        .text_color(cx.theme().primary_foreground)
                        .child(count)
                }))
        };
        let count = self.items.len();
        let sections = self.sections;
        let mut pages: Vec<AnyElement> = Vec::new();
        for (index, item) in self.items.into_iter().enumerate() {
            if let Some((_, heading)) = sections.iter().find(|(at, _)| *at == index) {
                pages.push(
                    div()
                        .pt(px(10.))
                        .px(px(12.))
                        .pb(px(4.))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(tone.quiet)
                        .child(heading.clone())
                        .into_any_element(),
                );
            }
            pages.push(row(index, item).into_any_element());
        }
        let apart = self.apart.map(|item| row(count, item));

        let sign = if self.alive {
            div().bg(tone.accent).shadow(vec![
                BoxShadow::new(px(0.), px(0.), tone.accent.opacity(0.7)).blur_radius(px(6.)),
            ])
        } else {
            div().bg(tone.quiet.opacity(0.45))
        };
        // Beside the window's own buttons the name stands at the head's right; without them it leads the head.
        let beside = self.lead > px(0.);
        let name = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(ROW_HEIGHT))
            .pl(self.lead + px(14.))
            .pr(px(14.))
            .when(beside, |name| name.justify_end())
            .child(sign.flex_none().size(px(SIGN)).rounded_full())
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tone.ink)
                    .child(self.name),
            );

        tone.pane()
            .on(div()
                .id(self.id)
                .relative()
                .flex()
                .flex_col()
                .flex_none()
                .w(RAIL_WIDTH)
                .h_full()
                .p(px(8.))
                .gap(px(2.))
                .rounded(PANE_RADIUS))
            .child(spots.marker(chosen, Way::Down, tone.nub(), px(ROW_CORNER)))
            .child(name)
            .child(div().px(px(10.)).pb(px(6.)).child(fade_line(&tone)))
            .children(pages)
            .child(div().flex_1())
            .children(apart)
    }
}
