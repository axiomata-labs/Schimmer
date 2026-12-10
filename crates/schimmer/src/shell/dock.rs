//! The dock (owner 2026-12-10): the navigation as one pill floating at the window's top, in its middle, only as
//! wide as what it holds — an app takes it instead of a rail ([`super::Shell::dock`]). It holds, apart by thin lines
//! and each only where the app gives it: the app's sign with its name and a small caption, the pages, a slot for the
//! app's own parts, and the keys at its end. Where the room grows short the pages' names go first — each page its sign
//! alone, its name in its tooltip —, then the last pages go into a menu behind a key for more. It is one stop for the
//! Tab key: the arrows go from page to page and on to the keys, Enter and Space pick. The window's three buttons stand
//! at its left, in the window's corner.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{
    Go, PILL_RADIUS, Page, PageAt, PageLook, Palette, ROW, RailKey, SIGN, Spots, State, focus_of,
    frame, live_dot, moves_window, noted, page_view, rail_keys,
};
use crate::parts::{LABEL_LINE, MenuItem, along, grown, grown_px, hung_from};
use crate::ring::KeyedRing as _;

/// The dock's height, px: a page's round key and the room round it.
pub const DOCK_HEIGHT: f32 = 52.;
/// The room inside the dock's edge, at its ends, px: as much as above and below a page's key, so the pill is even.
const INSET: f32 = (DOCK_HEIGHT - ROW) / 2.;
/// The room between two of the dock's pages or keys, px.
const GAP: f32 = 4.;
/// A line between the dock's groups: its height, its width, and the room beside it, px.
const RULE_HEIGHT: f32 = 22.;
const RULE_WIDTH: f32 = 1.;
const RULE_ROOM: f32 = 6.;
/// The room between the app's sign and its words, and at the brand's start, px.
const BRAND_GAP: f32 = 10.;
const BRAND_START: f32 = 5.;
/// How far a measured length may move before what fits is worked out again, px: less is a rounding of the layout.
const REMEASURE: f32 = 0.5;

/// The navigation as a pill at the window's top. See the module.
pub struct DockBar {
    name: SharedString,
    brand: Option<(IconName, SharedString)>,
    caption: Option<SharedString>,
    pages: Vec<Page>,
    chosen: usize,
    slot: Option<AnyElement>,
    keys: Vec<RailKey>,
    more: SharedString,
    alive: bool,
}

impl DockBar {
    /// An empty dock, called "Navigation" by a screen reader in the app's language ([`crate::lang`]).
    pub fn new() -> Self {
        let words = crate::lang::words();
        Self {
            name: words.navigation.into(),
            brand: None,
            caption: None,
            pages: Vec::new(),
            chosen: 0,
            slot: None,
            keys: Vec::new(),
            more: words.more.into(),
            alive: false,
        }
    }

    /// What a screen reader calls the dock, in the app's words.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = name.into();
        self
    }

    /// The app's sign and name at the dock's start; the name goes where the room grows short.
    pub fn brand(mut self, icon: IconName, name: impl Into<SharedString>) -> Self {
        self.brand = Some((icon, name.into()));
        self
    }

    /// A small caption under the app's name: the workspace, the document.
    pub fn caption(mut self, caption: impl Into<SharedString>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    /// The app's pages, as a rail's ([`Page`]): what lives on one wears a dot of the accent ([`Page::live`]), what
    /// waits on one a count ([`Page::waiting`]).
    pub fn pages(mut self, pages: impl IntoIterator<Item = Page>) -> Self {
        self.pages = pages.into_iter().collect();
        self
    }

    /// The page shown: its sign wears the neutral chosen, never the accent.
    pub fn chosen(mut self, chosen: usize) -> Self {
        self.chosen = chosen;
        self
    }

    /// The app's own parts, after the pages: a strip of the day, a chip of what is in focus. The dock gives them its
    /// height and leaves their keys to them. They never give way — only the pages do —, so they stay small: in the
    /// least window, what the dock holds besides its pages must fit.
    pub fn slot(mut self, slot: impl IntoElement) -> Self {
        self.slot = Some(slot.into_any_element());
        self
    }

    /// The keys at the dock's end, round, each its sign with its name in its tooltip: search, settings, help.
    pub fn keys(mut self, keys: impl IntoIterator<Item = RailKey>) -> Self {
        self.keys = keys.into_iter().collect();
        self
    }

    /// The name of the key that holds the pages that do not fit, in the app's words.
    pub fn more_name(mut self, name: impl Into<SharedString>) -> Self {
        self.more = name.into();
        self
    }

    /// Whether something lives: the dock then wears the accent's glow, as a rail does ([`super::Rail::alive`]).
    pub fn alive(mut self, alive: bool) -> Self {
        self.alive = alive;
        self
    }

    /// What its width hangs on besides the room: the size of the words and what it holds — another, and it is
    /// measured again.
    fn signature(&self, rem: f32) -> u64 {
        let mut hasher = DefaultHasher::new();
        rem.to_bits().hash(&mut hasher);
        self.brand.as_ref().map(|(_, name)| name).hash(&mut hasher);
        self.caption.hash(&mut hasher);
        // A count that changes moves the dock by a few pixels at most: the widths follow when it is drawn next, and the
        // dock does not show every name for a frame each time something comes to wait.
        for page in &self.pages {
            page.label.hash(&mut hasher);
            page.waiting.is_some().hash(&mut hasher);
        }
        self.keys.len().hash(&mut hasher);
        self.slot.is_some().hash(&mut hasher);
        hasher.finish()
    }
}

impl Default for DockBar {
    fn default() -> Self {
        Self::new()
    }
}

/// How the dock shows its pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Showing {
    /// Each with its sign and its name.
    Worded,
    /// Each as its sign alone; the first `shown` of them, the rest in the menu for more.
    Bare { shown: usize },
}

/// A stop of the arrows in the dock.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stop {
    Page(usize),
    More,
    Key(SharedString),
}

/// What the dock keeps from frame to frame, in the shell's state.
#[derive(Default)]
pub(super) struct Held {
    /// What the widths below were measured for ([`DockBar::signature`]).
    of: Option<u64>,
    /// The dock's width less its slot's, with the pages' names and with their signs alone, px.
    worded: Option<f32>,
    bare: Option<f32>,
    /// The slot's width as last drawn, px.
    slot: f32,
    /// The stop the arrows reached last: the Tab key comes back to it, until another page is shown.
    reached: Option<Stop>,
    /// The page shown when a stop was reached.
    chosen: Option<usize>,
}

/// How the dock shows `pages` in `room`, px, given its width with their names and with their signs alone (less its
/// slot's, which `slot` adds back), each round page `page` long with the gap after it, and the key for more `more`
/// long with its gap. A width not measured yet is drawn to be measured.
pub(super) fn showing(
    room: f32,
    worded: Option<f32>,
    bare: Option<f32>,
    pages: usize,
    page: f32,
    more: f32,
) -> Showing {
    let room = room + REMEASURE;
    let Some(worded) = worded else {
        return Showing::Worded;
    };
    if worded <= room {
        return Showing::Worded;
    }
    let Some(bare) = bare else {
        return Showing::Bare { shown: pages };
    };
    if bare <= room {
        return Showing::Bare { shown: pages };
    }
    let shown = (0..pages)
        .rev()
        .find(|&shown| bare - (pages - shown) as f32 * page + more <= room)
        .unwrap_or(0);
    Showing::Bare { shown }
}

/// The dock in a row of the window's width, in its middle: `room` the most it may take, px.
pub(super) fn dock_view(
    dock: DockBar,
    room: f32,
    palette: &Palette,
    spots: &Spots,
    state: &Entity<State>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let rem = f32::from(window.rem_size());
    let signature = dock.signature(rem);
    state.update(cx, |state, _| {
        let held = &mut state.dock;
        if held.of != Some(signature) {
            let (reached, chosen) = (held.reached.take(), held.chosen);
            *held = Held {
                of: Some(signature),
                reached,
                chosen,
                ..Held::default()
            };
        }
        // Another page shown: the Tab key stops at it again.
        if held.chosen != Some(dock.chosen) {
            held.reached = None;
        }
    });
    let gap = f32::from(grown_px(GAP, window));
    let round = f32::from(grown_px(ROW, window));
    let count = dock.pages.len();
    let shows = {
        let held = &state.read(cx).dock;
        showing(
            room,
            held.worded.map(|width| width + held.slot),
            held.bare.map(|width| width + held.slot),
            count,
            round + gap,
            round + gap,
        )
    };
    let (worded, shown) = match shows {
        Showing::Worded => (true, count),
        Showing::Bare { shown } => (false, shown),
    };

    // The stops of the arrows: the pages shown, the key for more, the keys that can be pressed.
    let mut stops: Vec<Stop> = (0..shown).map(Stop::Page).collect();
    if shown < count {
        stops.push(Stop::More);
    }
    stops.extend(
        dock.keys
            .iter()
            .filter(|key| !key.disabled)
            .map(|key| Stop::Key(key.id.clone())),
    );
    let focus_by = |stop: &Stop, window: &mut Window, cx: &mut App| {
        let id = match stop {
            Stop::Page(index) => ElementId::Name(SharedString::from(format!("dock-page:{index}"))),
            Stop::More => ElementId::Name("dock-more".into()),
            Stop::Key(id) => ElementId::Name(SharedString::from(format!("rail-key:{id}"))),
        };
        focus_of(&id, window, cx)
    };
    let arrows: Rc<Vec<(Stop, FocusHandle)>> = Rc::new(
        stops
            .iter()
            .map(|at| (at.clone(), focus_by(at, window, cx)))
            .collect(),
    );
    // The Tab key stops where the focus is in the dock — reached by the arrows or a click —, else where the arrows
    // went last, else at the page shown.
    let focused = arrows
        .iter()
        .find(|(_, focus)| focus.is_focused(window))
        .map(|(at, _)| at.clone());
    let reached = state.read(cx).dock.reached.clone();
    let stop = focused
        .or(reached.filter(|reached| stops.contains(reached)))
        .or_else(|| {
            Some(if dock.chosen < shown {
                Stop::Page(dock.chosen)
            } else if shown < count {
                Stop::More
            } else {
                stops.first()?.clone()
            })
        });

    let DockBar {
        name,
        brand,
        caption,
        pages,
        chosen,
        slot,
        keys,
        more,
        alive,
    } = dock;
    let mut groups: Vec<AnyElement> = Vec::new();
    if let Some((icon, brand_name)) = brand {
        groups.push(brand_view(icon, brand_name, caption, worded, palette).into_any_element());
    }
    let mut hidden: Vec<(usize, Page)> = Vec::new();
    let mut page_keys: Vec<AnyElement> = Vec::new();
    for (index, page) in pages.into_iter().enumerate() {
        if index >= shown {
            hidden.push((index, page));
            continue;
        }
        let at = PageAt {
            kind: "dock",
            index,
            here: index == chosen,
            tab_stop: stop == Some(Stop::Page(index)),
            look: if worded {
                PageLook::Row { fills: false }
            } else {
                PageLook::Round
            },
        };
        page_keys.push(page_view(page, at, palette, window, cx));
    }
    if !hidden.is_empty() {
        let tab_stop = stop == Some(Stop::More);
        page_keys.push(more_key(
            hidden, chosen, more, tab_stop, palette, window, cx,
        ));
    }
    if !page_keys.is_empty() {
        groups.push(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(grown(GAP))
                .children(page_keys)
                .into_any_element(),
        );
    }
    if let Some(slot) = slot {
        let measured = state.clone();
        groups.push(
            div()
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .child(slot)
                .child(measure(move |bounds, cx| {
                    let width = f32::from(bounds.size.width);
                    if (measured.read(cx).dock.slot - width).abs() >= REMEASURE {
                        measured.update(cx, |state, cx| {
                            state.dock.slot = width;
                            cx.notify();
                        });
                    }
                }))
                .into_any_element(),
        );
    }
    let key_stop = stop.clone();
    if let Some(keys) = rail_keys(
        keys,
        true,
        true,
        &|key| key_stop == Some(Stop::Key(key.id.clone())),
        palette,
        window,
        cx,
    ) {
        groups.push(keys.flex_none().into_any_element());
    }
    let rule = palette.rail_wash;
    let mut laid: Vec<AnyElement> = Vec::new();
    for (index, group) in groups.into_iter().enumerate() {
        if index > 0 {
            laid.push(
                div()
                    .flex_none()
                    .w(px(RULE_WIDTH))
                    .h(grown(RULE_HEIGHT))
                    .mx(grown(RULE_ROOM))
                    .bg(rule)
                    .into_any_element(),
            );
        }
        laid.push(group);
    }

    let (remember, measured) = (state.clone(), state.clone());
    let all_shown = shown == count;
    let surface = div()
        .id("dock")
        .role(Role::Navigation)
        .aria_label(name)
        .relative()
        .h(grown(DOCK_HEIGHT))
        .px(grown(INSET))
        .flex()
        .flex_none()
        .items_center()
        .gap(grown(GAP))
        .bg(linear_gradient(
            180.,
            linear_color_stop(palette.rail_top, 0.),
            linear_color_stop(palette.rail_bottom, 1.),
        ))
        .border_1()
        .border_color(if alive {
            palette.alive_edge()
        } else {
            palette.rail_edge
        })
        .rounded_full()
        .shadow(if alive {
            palette.alive_shadow()
        } else {
            palette.slab_shadow()
        })
        .text_color(palette.rail_ink)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        // A right click there is the surface's too: on Linux the gap under it opens the window's menu.
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        // On Windows the system asks for the window's parts under the pointer: the gap under it is no title bar here.
        .map(frame::over_gap)
        // The arrows go from stop to stop; a menu open from the key for more keeps its own.
        .on_key_down(move |event, window, cx| {
            let Some(from) = arrows
                .iter()
                .position(|(_, focus)| focus.is_focused(window))
            else {
                return;
            };
            let usable = vec![true; arrows.len()];
            let Some(to) = along(from, &usable, false, event) else {
                return;
            };
            cx.stop_propagation();
            let (at, focus) = &arrows[to];
            window.focus(focus, cx);
            let at = at.clone();
            remember.update(cx, |state, cx| {
                state.dock.reached = Some(at);
                state.dock.chosen = Some(chosen);
                cx.notify();
            });
        })
        .children(laid)
        // Last: the slot has told its width this frame, so what is left is the dock's own.
        .child(measure(move |bounds, cx| {
            let width = f32::from(bounds.size.width);
            let held = &measured.read(cx).dock;
            let own = width - held.slot;
            let was = if worded {
                held.worded
            } else if all_shown {
                held.bare
            } else {
                // With the key for more, the width says nothing of all the pages.
                return;
            };
            if was.is_none_or(|was| (was - own).abs() >= REMEASURE) {
                measured.update(cx, |state, cx| {
                    if worded {
                        state.dock.worded = Some(own);
                    } else {
                        state.dock.bare = Some(own);
                    }
                    cx.notify();
                });
            }
        }));
    // The whole dock moves the window, its empty part and its pages alike, as the rail does.
    let surface = moves_window(surface, state);
    div()
        .flex_none()
        .w_full()
        .flex()
        .justify_center()
        .child(noted(div().flex_none(), spots, PILL_RADIUS).child(surface))
        .into_any_element()
}

/// The app's sign, and its name with the caption under it where the names are shown.
fn brand_view(
    icon: IconName,
    name: SharedString,
    caption: Option<SharedString>,
    worded: bool,
    palette: &Palette,
) -> Stateful<Div> {
    div()
        .id("dock-brand")
        // Its name for a screen reader also where only its sign shows.
        .role(Role::Image)
        .aria_label(name.clone())
        .flex()
        .flex_none()
        .items_center()
        .gap(grown(BRAND_GAP))
        .pl(grown(BRAND_START))
        .child(
            div()
                .flex_none()
                .size(grown(SIGN))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(palette.rail_ring)
                .child(Icon::new(icon).size_4().text_color(palette.rail_ink)),
        )
        .when(worded, |brand| {
            brand.child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(relative(LABEL_LINE))
                            .text_color(palette.rail_ink)
                            .child(name),
                    )
                    .children(caption.map(|caption| {
                        div()
                            .text_xs()
                            .line_height(relative(LABEL_LINE))
                            .text_color(palette.rail_quiet)
                            .child(caption)
                    })),
            )
        })
}

/// The key that holds the pages that do not fit, `hidden`: a menu of their names, the one shown ticked. It wears the
/// chosen look while the page shown is among them.
fn more_key(
    hidden: Vec<(usize, Page)>,
    chosen: usize,
    name: SharedString,
    tab_stop: bool,
    palette: &Palette,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let here = hidden.iter().any(|(index, _)| *index == chosen);
    // What lives on a page in the menu is not lost from sight: the key wears the dot, and a screen reader hears it.
    let lives: Vec<SharedString> = hidden
        .iter()
        .filter_map(|(_, page)| page.live.clone())
        .collect();
    let live = !lives.is_empty();
    let spoken = SharedString::from(
        std::iter::once(name.as_ref())
            .chain(lives.iter().map(SharedString::as_ref))
            .collect::<Vec<&str>>()
            .join(", "),
    );
    let (items, picks): (Vec<MenuItem>, Vec<Go>) = hidden
        .into_iter()
        .map(|(index, page)| {
            let item = MenuItem::new(page.label)
                .icon(page.icon)
                .checked(index == chosen);
            (item, page.pick)
        })
        .unzip();
    let id = ElementId::Name("dock-more".into());
    let focus = focus_of(&id, window, cx);
    let focused = focus.is_focused(window);
    let palette = *palette;
    hung_from(
        ElementId::Name("dock-more-menu".into()),
        items,
        move |index, window, cx| {
            if let Some(pick) = picks.get(index) {
                pick(window, cx);
            }
        },
        move |open, toggle, window, cx| {
            let tip = name.clone();
            BaseButton::new(id)
                .selected(here)
                .track_focus(&focus)
                .tab_stop(tab_stop)
                .accessibility_label(spoken)
                .tooltip(move |window, cx| crate::parts::Tip::new(tip.clone()).build(window, cx))
                .flex_none()
                .size(grown(ROW))
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .when(here || open, |key| key.bg(palette.rail_wash))
                .hover(|key| key.bg(palette.rail_wash))
                .keyed_ring(focused, window, cx)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    toggle(window, cx);
                })
                .child(
                    div()
                        .relative()
                        .size(grown(SIGN))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(if here {
                            palette.rail_chosen
                        } else {
                            palette.rail_ring
                        })
                        .when(live, |sign| sign.child(live_dot(&palette)))
                        .child(
                            Icon::new(IconName::Ellipsis)
                                .size_3p5()
                                .text_color(if here {
                                    palette.rail_chosen_ink
                                } else {
                                    palette.rail_quiet
                                }),
                        ),
                )
                .into_any_element()
        },
        window,
        cx,
    )
}

/// An invisible child that tells `measured` the bounds of what holds it, as it is drawn.
fn measure(measured: impl Fn(Bounds<Pixels>, &mut App) + 'static) -> impl IntoElement {
    canvas(move |bounds, _, cx| measured(bounds, cx), |_, (), _, _| {})
        .absolute()
        .inset_0()
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui_kit::assets::IconName;
    use gpui_kit::{
        AppContext as _, Bounds, Context, IntoElement, Render, TestAppContext, VisualTestContext,
        Window, WindowBounds, WindowOptions, div, point, px, size,
    };

    use super::{DockBar, Showing, showing};
    use crate::shell::{Page, Shell, Slab};
    use crate::testing::Opened as _;

    /// A window with a dock of a few pages.
    struct Docked;

    impl Render for Docked {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let pages = [
                "Overview",
                "Sessions",
                "Board",
                "Notes",
                "Settings and more",
            ]
            .map(|name| Page::new(IconName::Inbox, name, Rc::new(|_, _| {})));
            Shell::new("docked")
                .dock(DockBar::new().pages(pages).chosen(0))
                .slab(Slab::new("only", div()))
        }
    }

    /// Opens the dock in a window `width` px wide and tells whether the first page shows its name.
    fn named_at(width: f32, cx: &mut TestAppContext) -> bool {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(0.), px(0.)),
                        size: size(px(width), px(600.)),
                    })),
                    ..WindowOptions::default()
                };
                gpui_kit::open_window(options, cx, move |_, cx| cx.new(|_| Docked))
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        // Drawn with its names, measured, drawn again as it fits.
        for _ in 0..3 {
            visual.update(|window, _| window.refresh());
            visual.run_until_parked();
        }
        visual.debug_bounds("dock-label:0").is_some()
    }

    #[gpui_kit::test]
    fn a_wide_window_shows_the_pages_names(cx: &mut TestAppContext) {
        assert!(named_at(2400., cx));
    }

    #[gpui_kit::test]
    fn a_narrow_window_shows_the_pages_signs_alone(cx: &mut TestAppContext) {
        assert!(!named_at(500., cx));
    }

    /// A round page with its gap, and the key for more with its gap, px.
    const PAGE: f32 = 42.;
    const MORE: f32 = 42.;

    #[test]
    fn the_dock_is_drawn_with_names_until_it_is_measured_and_keeps_them_where_they_fit() {
        assert_eq!(showing(800., None, None, 5, PAGE, MORE), Showing::Worded);
        assert_eq!(
            showing(800., Some(700.), None, 5, PAGE, MORE),
            Showing::Worded
        );
    }

    #[test]
    fn the_names_go_first_where_the_room_grows_short() {
        assert_eq!(
            showing(600., Some(700.), None, 5, PAGE, MORE),
            Showing::Bare { shown: 5 },
            "drawn bare to be measured"
        );
        assert_eq!(
            showing(600., Some(700.), Some(400.), 5, PAGE, MORE),
            Showing::Bare { shown: 5 }
        );
    }

    #[test]
    fn then_the_last_pages_go_into_the_menu_for_more() {
        // Bare it takes 400: at 330 two pages leave (−84) and the key for more comes (+42): 358 > 330; three: 316.
        assert_eq!(
            showing(330., Some(700.), Some(400.), 5, PAGE, MORE),
            Showing::Bare { shown: 2 }
        );
        // No room even for the key beside the rest: every page goes into the menu.
        assert_eq!(
            showing(10., Some(700.), Some(400.), 5, PAGE, MORE),
            Showing::Bare { shown: 0 }
        );
    }

    #[test]
    fn a_rounding_of_the_layout_is_no_lack_of_room() {
        assert_eq!(
            showing(700., Some(700.3), Some(400.), 5, PAGE, MORE),
            Showing::Worded
        );
    }
}
