//! Tabs: the views of one thing, side by side over it. Two looks — a line under the chosen tab ([`TabsLook::Line`]),
//! the quieter one for a slab's head, or pills with the chosen one in the ink ([`TabsLook::Pills`]). A tab may carry a
//! count ("Entwürfe 3"). The ink glides to the chosen tab like a drop. Keyboard: the Tab key reaches the chosen tab,
//! ← → step to a neighbour and choose it; a screen reader hears a list of tabs, which is chosen, and where each
//! stands. Tabs wider than their room scroll across, the chosen one is brought into view, and the others grow fainter
//! towards a side where more follow.

use std::rc::Rc;

use gpui_kit::base::{Tab, spring};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::edge::{Fading, PEEK};
use super::marker::{Spots, Way};
use super::{CONTROL_HEIGHT, DISABLED, focus_of, grown, grown_px, mix, roving, stepped};
use crate::motion::LIGHT_UP;
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The line under the chosen tab, px.
const LINE: f32 = 2.;
/// A line tab's height and the room beside its word, px.
const LINE_TAB: f32 = 36.;
const LINE_PAD: f32 = 4.;
/// The room between tabs: wider for lines, which have no ground of their own, px.
const LINE_GAP: f32 = 20.;
const PILL_GAP: f32 = 4.;
const PILL_PAD: f32 = 14.;
/// How the count on the chosen pill shows: the pill's ink, faint.
const COUNT_ON_CHOSEN: f32 = 0.2;
/// A tab's count: its height and the room beside its figures, px.
const COUNT: f32 = 18.;
const COUNT_PAD: f32 = 6.;
const COUNT_GAP: f32 = 6.;
/// The room kept round the tabs for a tab's focus ring, inside the row that scrolls them and given back outside it:
/// the row clips what lies beyond its sides, px.
const RING_ROOM: f32 = 4.;

/// How the tabs look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TabsLook {
    /// A line under the chosen tab, the ink; the others in the quiet ink.
    #[default]
    Line,
    /// Pills; the chosen one in the ink.
    Pills,
}

type Picked = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// What tabs keep from frame to frame: how far their row is scrolled, and the tab it last brought into view.
struct Row {
    scroll: ScrollHandle,
    shown: Option<usize>,
}

/// Tabs. Controlled: `on_pick` gets the tab asked for; the owner keeps it and draws again.
#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    tabs: Vec<(SharedString, Option<SharedString>)>,
    /// `None`: none of them.
    chosen: Option<usize>,
    look: TabsLook,
    disabled: bool,
    pick: Option<Picked>,
    name: Option<SharedString>,
}

impl Tabs {
    /// Tabs named `names`, the first chosen.
    pub fn new(
        id: impl Into<ElementId>,
        names: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            tabs: names.into_iter().map(|name| (name.into(), None)).collect(),
            chosen: Some(0),
            look: TabsLook::default(),
            disabled: false,
            pick: None,
            name: None,
        }
    }

    /// What the tabs move between, as a screen reader names the list — "Views", "States"; each tab is named by its
    /// word. Worth giving where a page holds more than one row of tabs.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// A count on tab `index`: what waits there, or how many there are.
    pub fn count(mut self, index: usize, count: impl Into<SharedString>) -> Self {
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.1 = Some(count.into());
        }
        self
    }

    /// The tab chosen; one beyond the last is none ([`Self::none_chosen`]).
    pub fn chosen(mut self, chosen: usize) -> Self {
        self.chosen = Some(chosen);
        self
    }

    /// None of them is chosen: what is shown belongs to no tab.
    pub fn none_chosen(mut self) -> Self {
        self.chosen = None;
        self
    }

    /// How they look.
    pub fn look(mut self, look: TabsLook) -> Self {
        self.look = look;
        self
    }

    /// Whether they cannot be changed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the tab a click, Enter, Space or an arrow asks for.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let spots = Spots::keyed((self.id.clone(), "spots"), window, cx);
        let (disabled, look) = (self.disabled, self.look);
        let count = self.tabs.len();
        let chosen = self.chosen.filter(|chosen| *chosen < count);
        // Tabs wider than their room scroll across; a newly chosen tab is brought into view.
        let row = window.use_keyed_state((self.id.clone(), "row"), cx, |_, _| Row {
            scroll: ScrollHandle::new(),
            shown: None,
        });
        let peek = grown_px(PEEK, window);
        let scroll = row.update(cx, |row, _| {
            if row.shown != chosen {
                // The marker's place is the row's first child; the tabs follow it.
                let item = chosen.map(|chosen| chosen + 1);
                match item {
                    // Before the row is laid out GPUI brings it to the row's edge; the next frame does the rest.
                    Some(item) if !bring_into_view(&row.scroll, item, peek, Axis::Horizontal) => {
                        row.scroll.scroll_to_item(item);
                    }
                    _ => row.shown = chosen,
                }
            }
            row.scroll.clone()
        });
        // The marker's place comes before the tabs.
        let fading = Fading::of(&scroll, Axis::Horizontal, 1..=count, window);
        let ids: Vec<ElementId> = (0..count)
            .map(|index| ElementId::from((self.id.clone(), SharedString::from(index.to_string()))))
            .collect();
        // One stop for the Tab key — the chosen tab, the first where none is —, the arrows go on from there.
        let focuses: Rc<Vec<FocusHandle>> = Rc::new(
            ids.iter()
                .enumerate()
                .map(|(index, id)| roving(&focus_of(id, window, cx), index, chosen.unwrap_or(0)))
                .collect(),
        );
        let tabs: Vec<AnyElement> = self
            .tabs
            .into_iter()
            .enumerate()
            .map(|(index, (name, figure))| {
                let here = chosen == Some(index);
                let focused = focuses[index].is_focused(window);
                let keyed = focused && window.last_input_was_keyboard();
                let usable = !disabled && self.pick.is_some();
                let (on_click, on_key) = (self.pick.clone(), self.pick.clone());
                let neighbours = Rc::clone(&focuses);
                // The chosen pill's word takes the ink's opposite as the marker arrives under it.
                let lit = spring(
                    (ids[index].clone(), "lit"),
                    if here { 1. } else { 0. },
                    LIGHT_UP,
                    window,
                    cx,
                );
                let named = match &figure {
                    Some(figure) => SharedString::from(format!("{name}, {figure}")),
                    None => name.clone(),
                };
                let colour = match look {
                    TabsLook::Pills => mix(palette.quiet, palette.chosen_ink, lit),
                    TabsLook::Line => mix(palette.quiet, palette.ink, lit),
                };
                let badge = figure.map(|figure| {
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .h(grown(COUNT))
                        .min_w(grown(COUNT))
                        .px(grown(COUNT_PAD))
                        .rounded_full()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .bg(if here && look == TabsLook::Pills {
                            palette.chosen_ink.opacity(COUNT_ON_CHOSEN)
                        } else {
                            palette.well
                        })
                        .text_color(colour)
                        .child(figure)
                });
                // In the line look the note is the line's place under the word; in pills, the whole tab.
                let note = match look {
                    TabsLook::Line => div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(grown(LINE))
                        .child(spots.note(index))
                        .into_any_element(),
                    TabsLook::Pills => spots.note(index).into_any_element(),
                };
                Tab::new(ids[index].clone())
                    .selected(here)
                    .disabled(disabled)
                    .accessibility_label(named)
                    .set_position(index + 1, count)
                    .track_focus(&focuses[index])
                    .when_some(on_click.filter(|_| usable), |tab, pick| {
                        // A tab's click is its own: nothing under the tabs gets it too.
                        tab.on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            pick(index, window, cx);
                        })
                    })
                    .when_some(on_key.filter(|_| usable), |tab, pick| {
                        // Only the arrows: Enter and Space are the primitive's click, which chooses the tab already.
                        tab.on_key_down(move |event, window, cx| {
                            if let Some(to) = stepped(index, neighbours.len(), event, true) {
                                cx.stop_propagation();
                                window.focus(&neighbours[to], cx);
                                pick(to, window, cx);
                            }
                        })
                    })
                    .relative()
                    .flex_none()
                    .gap(grown(COUNT_GAP))
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colour)
                    // The chosen one's ground is the marker, which is not faint; nor is the ring of the one with the
                    // keys.
                    .when(!here && !keyed && fading.strength(index) < 1., |tab| {
                        tab.debug_selector(move || format!("faint-tab:{index}"))
                            .opacity(fading.strength(index))
                    })
                    .map(|tab| match look {
                        TabsLook::Line => tab.h(grown(LINE_TAB)).px(grown(LINE_PAD)),
                        TabsLook::Pills => tab
                            .h(grown(CONTROL_HEIGHT))
                            .px(grown(PILL_PAD))
                            .rounded_full(),
                    })
                    .when(usable && !here, |tab| {
                        tab.cursor_pointer()
                            .hover(move |style| style.text_color(palette.ink))
                    })
                    .keyed_ring(focused, window, cx)
                    .child(note)
                    .child(name)
                    .children(badge)
                    .into_any_element()
            })
            .collect();
        let radius = match look {
            TabsLook::Line => grown(LINE / 2.),
            TabsLook::Pills => grown(CONTROL_HEIGHT / 2.),
        };
        // A tab list of its own, not gpui-base's `Tabs`: that one (since gpui-kit 0.12) gives each tab a focus of its
        // own and moves it with the arrows without choosing; here the arrows choose (`stepped`) and stop at the ends.
        let tabs = div()
            .id(self.id.clone())
            .role(Role::TabList)
            .when_some(self.name, |tabs, name| tabs.aria_label(name))
            .aria_orientation(Orientation::Horizontal)
            .relative()
            .flex()
            .min_w_0()
            .items_center()
            .gap(grown(match look {
                TabsLook::Line => LINE_GAP,
                TabsLook::Pills => PILL_GAP,
            }))
            // Across only: a wheel turned down over the tabs scrolls the page they stand on.
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&scroll)
            // The row clips on both sides and above and below: room for a tab's ring all round, given back outside.
            .p(grown(RING_ROOM))
            .m(grown(-RING_ROOM))
            .when(disabled, |tabs| tabs.opacity(DISABLED))
            // Its place stays where no tab is chosen: the tabs are counted from it.
            .child(match chosen {
                Some(chosen) => spots
                    .marker(chosen, Way::Across, palette.chosen, radius)
                    .into_any_element(),
                None => div().absolute().into_any_element(),
            })
            .children(tabs);
        // Pills are as wide as they are, at most as wide as their room; a line runs under the whole width it is given.
        match look {
            TabsLook::Pills => div()
                .flex()
                .min_w_0()
                .max_w_full()
                .items_center()
                .child(tabs)
                .child(fading.settling())
                .into_any_element(),
            TabsLook::Line => div()
                .flex()
                .flex_col()
                .min_w_0()
                .border_b_1()
                .border_color(palette.ink.opacity(palette.edge))
                .child(tabs)
                .child(fading.settling())
                .into_any_element(),
        }
    }
}

/// Scrolls `scroll` along `axis` so its child `item` is seen whole, `room` from the row's ends, as the row was last
/// laid out: false where it has not been yet.
pub(crate) fn bring_into_view(
    scroll: &ScrollHandle,
    item: usize,
    room: Pixels,
    axis: Axis,
) -> bool {
    let Some(item) = scroll.bounds_for_item(item) else {
        return false;
    };
    let ends = |bounds: Bounds<Pixels>| {
        let start = bounds.origin.along(axis);
        (start, start + bounds.size.along(axis))
    };
    let ((start, end), (from, to)) = (ends(scroll.bounds()), ends(item));
    let offset = scroll.offset();
    // A child's bounds are where it was laid out; it is seen moved by the offset.
    let now = offset.along(axis);
    // No further than the row goes: before the first item and after the last there is nothing to show.
    let shown = offset_to_show(now, start, end, from, to, room)
        .min(px(0.))
        .max(-scroll.max_offset().along(axis));
    if shown != now {
        scroll.set_offset(offset.apply_along(axis, |_| shown));
    }
    true
}

/// The offset at which an item laid out from `left` to `right` is seen whole inside a row from `start` to `end`,
/// `room` from its ends, moving the row no more than it must; scrolled `offset` now.
pub(super) fn offset_to_show(
    offset: Pixels,
    start: Pixels,
    end: Pixels,
    left: Pixels,
    right: Pixels,
    room: Pixels,
) -> Pixels {
    if left + offset < start + room {
        start + room - left
    } else if right + offset > end - room {
        // Never past its left: a tab wider than the row shows its start.
        (end - room - right).max(start + room - left)
    } else {
        offset
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _,
        TestAppContext, VisualTestContext, Window, WindowOptions, div, px,
    };

    use super::{Tabs, TabsLook, offset_to_show};
    use crate::testing::Opened as _;

    struct Page {
        chosen: Option<usize>,
        picked: Rc<RefCell<Vec<usize>>>,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let picked = Rc::clone(&self.picked);
            let tabs = Tabs::new("tabs", ["Eins", "Zwei", "Drei"])
                .on_pick(move |index, _, _| picked.borrow_mut().push(index));
            match self.chosen {
                Some(chosen) => tabs.chosen(chosen),
                None => tabs.none_chosen(),
            }
        }
    }

    #[gpui_kit::test]
    fn with_none_chosen_the_tab_key_reaches_the_first_and_the_arrows_go_on(
        cx: &mut TestAppContext,
    ) {
        // One beyond the last is none, too, however far beyond.
        for chosen in [None, Some(3), Some(usize::MAX)] {
            let picked: Rc<RefCell<Vec<usize>>> = Rc::default();
            let kept = Rc::clone(&picked);
            let window = cx
                .update(|cx| {
                    gpui_kit::init(cx);
                    crate::theme::install(cx);
                    gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                        cx.new(|_| Page {
                            chosen,
                            picked: kept,
                        })
                    })
                })
                .opened(cx)
                .0;
            let mut visual = VisualTestContext::from_window(window, cx);
            visual.run_until_parked();
            visual.simulate_keystrokes("tab");
            visual.simulate_keystrokes("right");
            assert_eq!(*picked.borrow(), [1], "{chosen:?}");
        }
    }

    #[test]
    fn a_tab_out_of_view_is_scrolled_in_with_room_for_its_ring_and_a_seen_one_stays() {
        let (start, end, room) = (px(0.), px(100.), px(4.));
        // Seen whole: nothing moves.
        assert_eq!(
            offset_to_show(px(0.), start, end, px(10.), px(50.), room),
            px(0.)
        );
        // Beyond the right end: its right side comes to the end, less the ring's room.
        assert_eq!(
            offset_to_show(px(0.), start, end, px(150.), px(190.), room),
            px(-94.)
        );
        // Scrolled past on the left: its left side comes to the start.
        assert_eq!(
            offset_to_show(px(-120.), start, end, px(50.), px(90.), room),
            px(-46.)
        );
        // Wider than the row: its start is seen.
        assert_eq!(
            offset_to_show(px(0.), start, end, px(200.), px(400.), room),
            px(-196.)
        );
    }

    /// Many tabs in a narrow room.
    struct Many(usize);

    const NAMES: [&str; 8] = [
        "Übersicht",
        "Sitzungen",
        "Aufgaben",
        "Notizen",
        "Verlauf",
        "Dateien",
        "Regeln",
        "Personen",
    ];

    impl Render for Many {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let tabs = Tabs::new("many", NAMES)
                .look(TabsLook::Pills)
                .chosen(self.0);
            div().w(px(300.)).child(tabs)
        }
    }

    #[gpui_kit::test]
    fn tabs_grow_fainter_only_where_more_follow(cx: &mut TestAppContext) {
        for (chosen, faint, whole) in [(0, 7, 0), (7, 0, 7)] {
            let window = cx
                .update(|cx| {
                    gpui_kit::init(cx);
                    crate::theme::install(cx);
                    gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                        cx.new(|_| Many(chosen))
                    })
                })
                .opened(cx)
                .0;
            let mut visual = VisualTestContext::from_window(window, cx);
            visual.run_until_parked();
            let mut is_faint = |index: usize| {
                let name: &'static str = Box::leak(format!("faint-tab:{index}").into_boxed_str());
                visual.debug_bounds(name).is_some()
            };
            assert!(is_faint(faint), "with {chosen} chosen");
            assert!(!is_faint(whole), "with {chosen} chosen");
            // The neighbour of the chosen one at the closed side stands well away from the open one.
            assert!(!is_faint(if chosen == 0 { 1 } else { 6 }));
        }
        // One in the middle leaves a piece of its neighbours in sight, from the first look on.
        let window = cx
            .update(|cx| {
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| Many(4))
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        let next = visual.debug_bounds("faint-tab:5").expect("it is faint");
        assert!(next.left() < px(300. - 8.), "{next:?}");
    }
}
