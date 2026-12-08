//! Room. A scroll area with Schimmer's own scrollbar: a thin pill of the faint ink at the edge, shown while the area
//! scrolls or the pointer is over the bar, wider while held; it is gpui-base's scrollbar, dressed. The area is a stop
//! for the Tab key where ↑ ↓ (← → across), Page Up, Page Down, Home and End scroll it. The dock: areas side by
//! side with seams between them that move ([`super::Split`]), each with tabs of its own; a tab dragged onto another
//! area moves there, and from the keys ⌥← ⌥→ move the tab with the focus to the area before or after. Each area keeps
//! at least [`AREA_LEAST`] of the width: a dock is given room for all its areas. A frame of a
//! fixed shape (aspect ratio): what it holds keeps its width to its height however wide it is drawn.
//!
//! A scroll area may follow its end ([`ScrollArea::follow_end`]), as a chat or a log does: while the reader stands at
//! the end, what is added below comes into view; scrolled away, the reader stays where they are and a key brings
//! the end back.

use std::rc::Rc;

use gpui_kit::base::{Scrollbar, ScrollbarMode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use gpui_kit::assets::IconName;

use super::{Key, Split, grown, line};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The scrollbar's thumb: its width at rest and while held, how far it stays from the edge, px.
const THUMB: f32 = 6.;
const THUMB_HELD: f32 = 8.;
const THUMB_INSET: f32 = 3.;
/// How strongly the thumb shows at rest and under the pointer: the ink, faint.
const THUMB_REST: f32 = 0.24;
const THUMB_HOVER: f32 = 0.4;
/// The room inside a dock's area, between its tabs, and its corner, px.
const AREA_PAD: f32 = 10.;
const TAB_GAP: f32 = 2.;
const AREA_CORNER: f32 = 16.;
/// The least width of a dock's area, px.
pub const AREA_LEAST: f32 = 160.;
/// How far an arrow scrolls a scroll area, px.
const SCROLL_STEP: f32 = 40.;
/// The room round the name of a tab being dragged, px.
const DRAG_PAD: f32 = 8.;
/// How near the end a reader still stands at it, px: the layout rounds, so the end is a little wide.
const END_SLACK: f32 = 1.;
/// How far over the bottom the key that brings the end back stands, px.
const END_KEY_INSET: f32 = 12.;

type Moved = Rc<dyn Fn(usize, usize, usize, &mut Window, &mut App)>;
type Picked = Rc<dyn Fn(usize, usize, &mut Window, &mut App)>;

/// An area that scrolls, with Schimmer's scrollbar.
#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    content: AnyElement,
    across: bool,
    height: Option<f32>,
    name: SharedString,
    follow_end: Option<SharedString>,
}

/// Whether a reader at `offset` (GPUI's: zero at the top, more negative further down) stands at the end, where the
/// area could scroll as far as `most`.
fn at_end(offset: Pixels, most: Pixels) -> bool {
    most + offset <= px(END_SLACK)
}

impl ScrollArea {
    /// An area showing `content`, scrolled up and down, named `name` for a screen reader ("Verlauf"): it is a stop
    /// for the Tab key.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            across: false,
            height: None,
            name: name.into(),
            follow_end: None,
        }
    }

    /// It follows its end, as a chat or a log does: it opens at the end, and while the reader stands there, what is
    /// added below — a message, the words of an answer as they come — comes into view. Scrolled away, the reader stays
    /// where they are, and a key named `end_name` ("Zum Neuesten") brings the end back. Up and down only.
    pub fn follow_end(mut self, end_name: impl Into<SharedString>) -> Self {
        self.follow_end = Some(end_name.into());
        self
    }

    /// Its height, px; unless told, as high as what holds it.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// It scrolls across instead.
    pub fn across(mut self) -> Self {
        self.across = true;
        self
    }
}

/// `bar` in Schimmer's dress: a thin pill of the faint ink, shown while its area scrolls or the pointer is over it,
/// wider while held — for every part that scrolls.
pub(super) fn dressed(bar: Scrollbar, palette: &Palette) -> Scrollbar {
    let thumb = palette.ink.opacity(THUMB_REST);
    let hovered = palette.ink.opacity(THUMB_HOVER);
    bar.mode(ScrollbarMode::Hover).styles(move |styles| {
        styles
            // The track is as wide as the held thumb: a press beside it is the content's.
            .track(|track| {
                track
                    .bg(gpui_kit::transparent_black())
                    .width(px(THUMB_HELD + 2. * THUMB_INSET))
            })
            .thumb(|bar| {
                bar.bg(thumb)
                    .width(px(THUMB))
                    .inset(px(THUMB_INSET))
                    .radius(px(THUMB / 2.))
            })
            .thumb_hover(|bar| bar.bg(hovered))
            .thumb_active(|bar| {
                bar.bg(hovered)
                    .width(px(THUMB_HELD))
                    .radius(px(THUMB_HELD / 2.))
            })
    })
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let handle = window
            .use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        let bar = dressed(
            if self.across {
                Scrollbar::horizontal(&handle)
            } else {
                Scrollbar::vertical(&handle)
            },
            &palette,
        )
        .id((self.id.clone(), "bar"));
        // Whether the reader stood at the end: the offset as the reader left it, against the end as it was last laid
        // out. Content added since is beyond that end, so a reader there is taken along to the new one, before this
        // frame's layout.
        let follow_end = self.follow_end.filter(|_| !self.across);
        let away = follow_end.and_then(|end_name| {
            if at_end(handle.offset().y, handle.max_offset().y) {
                handle.scroll_to_bottom();
                None
            } else {
                Some(end_name)
            }
        });
        let end_key = away.map(|end_name| {
            let back = handle.clone();
            div()
                .absolute()
                .bottom(grown(END_KEY_INSET))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    Key::icon_only((self.id.clone(), "end"), IconName::ArrowDown, end_name)
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            back.scroll_to_bottom();
                            window.refresh();
                        }),
                )
        });
        let focus = super::focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let (scrolled, across) = (handle.clone(), self.across);
        div()
            .relative()
            .w_full()
            .map(|frame| match self.height {
                Some(height) => frame.h(grown(height)),
                None => frame.h_full(),
            })
            .child(
                div()
                    .id(self.id)
                    .role(Role::ScrollView)
                    .aria_label(self.name)
                    .track_focus(&focus.tab_stop(true))
                    .on_key_down(move |event, window, cx| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        let (offset, most) = (scrolled.offset(), scrolled.max_offset());
                        let page = scrolled.bounds().size;
                        let (now, end, page) = if across {
                            (-offset.x, most.x, page.width)
                        } else {
                            (-offset.y, most.y, page.height)
                        };
                        let (back, on) = if across {
                            ("left", "right")
                        } else {
                            ("up", "down")
                        };
                        let key = event.keystroke.key.as_str();
                        let to = match key {
                            _ if key == back => now - px(SCROLL_STEP),
                            _ if key == on => now + px(SCROLL_STEP),
                            "pageup" => now - page,
                            "pagedown" => now + page,
                            "home" => Pixels::ZERO,
                            "end" => end,
                            _ => return,
                        };
                        cx.stop_propagation();
                        let to = -to.clamp(Pixels::ZERO, end);
                        scrolled.set_offset(if across {
                            point(to, offset.y)
                        } else {
                            point(offset.x, to)
                        });
                        window.refresh();
                    })
                    .keyed_ring(focused, window, cx)
                    .size_full()
                    .map(|area| {
                        if self.across {
                            area.overflow_x_scroll()
                        } else {
                            area.overflow_y_scroll()
                        }
                    })
                    .track_scroll(&handle)
                    .child(self.content),
            )
            .child(div().absolute().inset_0().child(bar))
            .children(end_key)
    }
}

/// A frame of a fixed shape.
#[derive(IntoElement)]
pub struct AspectRatio {
    ratio: f32,
    content: AnyElement,
}

impl AspectRatio {
    /// A frame as wide as what holds it and `ratio` times as wide as it is high (16 / 9), holding `content`, which
    /// fills it.
    pub fn new(ratio: f32, content: impl IntoElement) -> Self {
        Self {
            // A frame of no shape, or a shape inside out, would have no layout: a square stands in.
            ratio: if ratio.is_finite() && ratio > 0. {
                ratio
            } else {
                1.
            },
            content: content.into_any_element(),
        }
    }
}

impl RenderOnce for AspectRatio {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .relative()
            .w_full()
            .aspect_ratio(self.ratio)
            .overflow_hidden()
            .child(div().absolute().inset_0().child(self.content))
    }
}

/// A tab of a dock's area: its name, and what it shows.
pub struct DockTab {
    key: SharedString,
    title: SharedString,
    content: AnyElement,
}

impl DockTab {
    /// A tab named `title` showing `content`; `key` is its own among the dock's tabs ("voices"), so it keeps the
    /// focus when it moves to another area.
    pub fn new(
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        content: impl IntoElement,
    ) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            content: content.into_any_element(),
        }
    }
}

/// An area of a dock: its tabs, and the one shown.
pub struct DockArea {
    name: SharedString,
    tabs: Vec<DockTab>,
    chosen: usize,
}

impl DockArea {
    /// An area named `name` for a screen reader ("Links") of `tabs`, the first shown.
    pub fn new(name: impl Into<SharedString>, tabs: impl IntoIterator<Item = DockTab>) -> Self {
        Self {
            name: name.into(),
            tabs: tabs.into_iter().collect(),
            chosen: 0,
        }
    }

    /// The tab shown.
    pub fn chosen(mut self, chosen: usize) -> Self {
        self.chosen = chosen;
        self
    }
}

/// A tab on its way to another area.
#[derive(Clone)]
struct Dragged {
    dock: ElementId,
    area: usize,
    tab: usize,
    title: SharedString,
}

impl Render for Dragged {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        super::sheet(&palette)
            .px(grown(DRAG_PAD * 2.))
            .py(grown(DRAG_PAD))
            .text_sm()
            .child(self.title.clone())
    }
}

/// Where ⌥← or ⌥→ move a tab from `area` among `count` areas: the area before or after, none past either end.
pub(crate) fn moved_to(area: usize, count: usize, key: &str) -> Option<usize> {
    match key {
        "left" => area.checked_sub(1),
        "right" => (area + 1 < count).then_some(area + 1),
        _ => None,
    }
}

/// Areas side by side, each with tabs, the tabs moving between them.
#[derive(IntoElement)]
pub struct Dock {
    id: ElementId,
    name: SharedString,
    seam: SharedString,
    areas: Vec<DockArea>,
    pick: Option<Picked>,
    moved: Option<Moved>,
}

impl Dock {
    /// A dock named `name` for a screen reader ("Arbeitsbereich"), its seams named `seam` ("Breite").
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        seam: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            seam: seam.into(),
            areas: Vec::new(),
            pick: None,
            moved: None,
        }
    }

    /// An area at its end.
    pub fn area(mut self, area: DockArea) -> Self {
        self.areas.push(area);
        self
    }

    /// Called with the area and the tab a click, Enter or Space shows.
    pub fn on_pick(mut self, pick: impl Fn(usize, usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }

    /// Called with the area a tab comes from, the tab, and the area it is dropped on or moved to by the keys: the app
    /// moves it and draws again.
    pub fn on_move(
        mut self,
        moved: impl Fn(usize, usize, usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.moved = Some(Rc::new(moved));
        self
    }
}

impl RenderOnce for Dock {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let count = self.areas.len();
        let dock_id = self.id.clone();
        debug_assert!(
            {
                let mut keys: Vec<&SharedString> = self
                    .areas
                    .iter()
                    .flat_map(|area| area.tabs.iter().map(|tab| &tab.key))
                    .collect();
                let all = keys.len();
                keys.sort();
                keys.dedup();
                keys.len() == all
            },
            "a dock's tabs need keys of their own: two alike would share an id and a focus"
        );
        let mut areas: Vec<AnyElement> = self
            .areas
            .into_iter()
            .enumerate()
            .map(|(area, DockArea { name, tabs, chosen })| {
                let chosen = chosen.min(tabs.len().saturating_sub(1));
                let mut shown = None;
                let mut keys = Vec::new();
                for (
                    tab,
                    DockTab {
                        key,
                        title,
                        content,
                    },
                ) in tabs.into_iter().enumerate()
                {
                    if tab == chosen {
                        shown = Some(content);
                    }
                    let (pick, key_move) = (self.pick.clone(), self.moved.clone());
                    let dragged = Dragged {
                        dock: dock_id.clone(),
                        area,
                        tab,
                        title: title.clone(),
                    };
                    let tab_id = ElementId::from((
                        dock_id.clone(),
                        SharedString::from(format!("tab-{key}")),
                    ));
                    keys.push(
                        div()
                            .id((tab_id.clone(), "drag"))
                            .role(Role::Tab)
                            .aria_label(title.clone())
                            .aria_selected(tab == chosen)
                            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
                            // ⌥← ⌥→ move the tab with the focus to the area beside.
                            .on_key_down(move |event, window, cx| {
                                let keys = &event.keystroke;
                                let only_alt = keys.modifiers.alt
                                    && !(keys.modifiers.control
                                        || keys.modifiers.platform
                                        || keys.modifiers.shift);
                                if let (true, Some(to), Some(moved)) = (
                                    only_alt,
                                    moved_to(area, count, keys.key.as_str()),
                                    &key_move,
                                ) {
                                    cx.stop_propagation();
                                    moved(area, tab, to, window, cx);
                                }
                            })
                            .child(
                                Key::new(tab_id, title)
                                    .quiet()
                                    .chosen(tab == chosen)
                                    .on_click(move |_, window, cx| {
                                        if let Some(pick) = &pick {
                                            pick(area, tab, window, cx);
                                        }
                                    }),
                            )
                            .into_any_element(),
                    );
                }
                let (drop_dock, over_dock, dropped) =
                    (dock_id.clone(), dock_id.clone(), self.moved.clone());
                let lit = palette.ink.opacity(THUMB_HOVER);
                div()
                    .id((dock_id.clone(), SharedString::from(format!("area-{area}"))))
                    .role(Role::Group)
                    .aria_label(name.clone())
                    .size_full()
                    .min_w(grown(AREA_LEAST))
                    .flex()
                    .flex_col()
                    .gap(grown(AREA_PAD))
                    .p(grown(AREA_PAD))
                    .rounded(grown(AREA_CORNER))
                    .bg(palette.well)
                    .border_1()
                    .border_color(gpui_kit::transparent_black())
                    // A tab of this dock dragged over an area lights its edge; dropped, it moves there.
                    .drag_over::<Dragged>(move |style, dragged, _, _| {
                        if dragged.dock != over_dock || dragged.area == area {
                            style
                        } else {
                            style.border_color(lit)
                        }
                    })
                    .on_drop(move |dragged: &Dragged, window, cx| {
                        if dragged.dock != drop_dock || dragged.area == area {
                            return;
                        }
                        cx.stop_propagation();
                        if let Some(moved) = &dropped {
                            moved(dragged.area, dragged.tab, area, window, cx);
                        }
                    })
                    .child(
                        div()
                            .id((dock_id.clone(), SharedString::from(format!("tabs-{area}"))))
                            .role(Role::TabList)
                            .aria_label(name.clone())
                            .flex()
                            .flex_wrap()
                            .gap(grown(TAB_GAP))
                            .pb(grown(AREA_PAD))
                            .border_b_1()
                            .border_color(line(&palette))
                            .children(keys),
                    )
                    .child(
                        div()
                            .id((dock_id.clone(), SharedString::from(format!("panel-{area}"))))
                            .role(Role::TabPanel)
                            .flex_1()
                            .min_h_0()
                            .overflow_hidden()
                            .children(shown),
                    )
                    .into_any_element()
            })
            .collect();
        // The areas nest in splits, each seam sharing what is left equally.
        let last = areas.pop();
        let mut nested = last.unwrap_or_else(|| div().into_any_element());
        for (index, area) in areas.into_iter().enumerate().rev() {
            let left = count - index;
            nested = Split::new(
                (self.id.clone(), SharedString::from(format!("seam-{index}"))),
                // Numbered: a screen reader tells the seams apart.
                SharedString::from(format!("{} {}", self.seam, index + 1)),
                area,
                nested,
            )
            .share(1. / left as f32)
            .min(AREA_LEAST, AREA_LEAST * (left - 1) as f32)
            .into_any_element();
        }
        div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.name)
            .size_full()
            .flex()
            .child(nested)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::{at_end, moved_to};

    #[test]
    fn a_reader_stands_at_the_end_where_the_offset_reaches_it_or_nothing_scrolls() {
        assert!(
            at_end(px(0.), px(0.)),
            "an area that does not scroll is at its end"
        );
        assert!(at_end(px(-200.), px(200.)));
        assert!(
            at_end(px(-199.5), px(200.)),
            "the layout's rounding still counts"
        );
        assert!(!at_end(px(-150.), px(200.)), "scrolled away");
        assert!(at_end(px(-200.), px(120.)), "past an end that shrank");
    }

    #[test]
    fn the_keys_move_a_tab_to_the_area_beside_but_not_past_the_ends() {
        assert_eq!(moved_to(1, 3, "left"), Some(0));
        assert_eq!(moved_to(1, 3, "right"), Some(2));
        assert_eq!(moved_to(0, 3, "left"), None);
        assert_eq!(moved_to(2, 3, "right"), None);
        assert_eq!(moved_to(1, 3, "up"), None);
    }
}
