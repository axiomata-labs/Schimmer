//! Moving things by dragging them, inside the app: a list put in another order, cards from one column to another (a
//! board), things from one slab's list to another's. A lane ([`SortLane`]) is a list whose items can be dragged;
//! lanes of the same group take each other's items, wherever they stand in the window; a board ([`SortBoard`]) lays
//! lanes side by side. A line shows where a dragged item will land.
//!
//! Keys: a lane is one stop for the Tab key, ↑ ↓ go from item to item. Space or Enter takes the item up; then ↑ ↓
//! move it in its lane, ← → to the lane beside it on a board, Space or Enter put it down there, Esc puts it back. A
//! screen reader hears a list with its name, each item with its place ("3 of 5"), and an item taken up with the word
//! the app gives for it ([`SortLane::taken_name`]) — the item keeps the focus as it moves, so its place is read anew.
//!
//! A board may give each lane a width of its own ([`SortBoard::lane_width`]) and scroll sideways where they do not
//! fit, and fill its room's height ([`SortBoard::fill_height`]): each lane then scrolls its own items. A drag near
//! the edge of either scrolls it on; the keys bring the item and the lane they reach into view.
//!
//! Controlled: the lane shows the items it is given; [`SortLane::on_move`] tells the app what went where, and the app
//! moves it and draws again.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{DISABLED, focus_of, grown};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The room between two items, and between two lanes on a board, px.
const ITEM_GAP: f32 = 6.;
const LANE_GAP: f32 = 12.;
/// The line that shows where an item lands: its thickness, px.
const LANDING: f32 = 2.;
/// How faint an item stands where it was taken from while it is dragged.
const LEFT_BEHIND: f32 = 0.35;
/// The room round a dragged item's name as it follows the pointer, and its corner, px.
const CARRIED_PAD: (f32, f32) = (12., 6.);
const CARRIED_CORNER: f32 = 10.;
/// The least height of a lane, so an empty one still takes an item, px.
const LANE_LEAST: f32 = 48.;
/// The room between a lane's name on a board and its items, px.
const NAME_GAP: f32 = 8.;
/// How far round a scrolling lane, and a board that scrolls sideways, its items may spill — a ring, a card's shadow —
/// before they are cut, px: the scroller reaches that far past them.
const SPILL: f32 = 6.;
/// How near a scroller's edge a drag scrolls it on, px.
const DRIFT_EDGE: f32 = 40.;
/// How fast a drag at the very edge scrolls, px a frame: a screen of more frames a second scrolls faster.
const DRIFT_MOST: f32 = 14.;

/// Something in a lane.
pub struct SortItem {
    key: SharedString,
    name: SharedString,
    content: AnyElement,
}

impl SortItem {
    /// An item known by `key` — unique among its group's items —, named `name` for a screen reader and as it follows
    /// the pointer, drawn as `content`.
    pub fn new(
        key: impl Into<SharedString>,
        name: impl Into<SharedString>,
        content: impl IntoElement,
    ) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            content: content.into_any_element(),
        }
    }
}

/// What moved where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SortMove {
    /// The item, by its key.
    pub key: SharedString,
    /// The lane it came from, and the lane it went to, by their keys: the same where it moved within its lane.
    pub from: SharedString,
    pub to: SharedString,
    /// Its place in the lane it went to, among the items that stood there before.
    pub index: usize,
}

type Moved = Rc<dyn Fn(&SortMove, &mut Window, &mut App)>;

/// A list whose items can be dragged into another order, or to another lane of its group.
#[derive(IntoElement)]
pub struct SortLane {
    group: SharedString,
    key: SharedString,
    name: SharedString,
    items: Vec<SortItem>,
    taken_name: SharedString,
    disabled: bool,
    on_move: Option<Moved>,
    /// The lanes beside it on a board, by their keys: where ← and → take an item.
    beside: (Option<SharedString>, Option<SharedString>),
    /// Whether it stretches across its room: on a board.
    fill: bool,
    /// What stands over it on a board, in place of its name.
    head: Option<AnyElement>,
    /// Whether it scrolls its own items: on a board that fills its height.
    scrolls: bool,
}

impl SortLane {
    /// A lane of `group` known by `key`, named `name` for a screen reader ("Zu tun"), holding `items`.
    pub fn new(
        group: impl Into<SharedString>,
        key: impl Into<SharedString>,
        name: impl Into<SharedString>,
        items: impl IntoIterator<Item = SortItem>,
    ) -> Self {
        Self {
            group: group.into(),
            key: key.into(),
            name: name.into(),
            items: items.into_iter().collect(),
            taken_name: crate::lang::words().taken_up.into(),
            disabled: false,
            on_move: None,
            beside: (None, None),
            fill: false,
            head: None,
            scrolls: false,
        }
    }

    /// What stands over it on a board in place of its name — the name, a count, a menu. The name stays what a screen
    /// reader hears for the lane.
    pub fn head(mut self, head: impl IntoElement) -> Self {
        self.head = Some(head.into_any_element());
        self
    }

    /// The word a screen reader says after an item taken up by the keys ("aufgenommen").
    pub fn taken_name(mut self, name: impl Into<SharedString>) -> Self {
        self.taken_name = name.into();
        self
    }

    /// Whether its items cannot be moved.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with what moved where when an item is put down in this lane: then its items can be moved.
    pub fn on_move(mut self, moved: impl Fn(&SortMove, &mut Window, &mut App) + 'static) -> Self {
        self.on_move = Some(Rc::new(moved));
        self
    }
}

/// Lanes side by side, each with its name or its own head over it: a board. ← and → take an item from lane to
/// lane. Its lanes share its width, unless each is given its own.
#[derive(IntoElement)]
pub struct SortBoard {
    lanes: Vec<SortLane>,
    lane_width: Option<f32>,
    fill_height: bool,
}

impl SortBoard {
    /// A board of `lanes`, in their order from the left.
    pub fn new(lanes: impl IntoIterator<Item = SortLane>) -> Self {
        Self {
            lanes: lanes.into_iter().collect(),
            lane_width: None,
            fill_height: false,
        }
    }

    /// Each lane this wide, px at the words' own size, whatever the board's room: where they do not fit, the board
    /// scrolls sideways — a drag near its edge too, and the keys to the lane they reach.
    pub fn lane_width(mut self, width: f32) -> Self {
        self.lane_width = Some(width);
        self
    }

    /// The board as tall as its room, and each lane too: a lane scrolls its own items, its head stays — a drag near
    /// its top or foot scrolls it on, and the keys to the item they reach. For a board that is its slab's content,
    /// in a room of a set height.
    pub fn fill_height(mut self) -> Self {
        self.fill_height = true;
        self
    }
}

/// What a board keeps from frame to frame: where it is scrolled to, and the lane the keys last brought into view.
struct BoardKept {
    scroll: ScrollHandle,
    shown: Option<usize>,
}

impl RenderOnce for SortBoard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let keys: Vec<SharedString> = self.lanes.iter().map(|lane| lane.key.clone()).collect();
        let group_name = self
            .lanes
            .first()
            .map(|lane| lane.group.clone())
            .unwrap_or_default();
        let group = group_of(&group_name, cx);
        let id = ElementId::Name(SharedString::from(format!(
            "sort-board{ID_SEPARATOR}{group_name}"
        )));
        let sideways = self.lane_width.is_some();
        let tall = self.fill_height;
        let kept = window.use_keyed_state((id.clone(), "kept"), cx, |_, _| BoardKept {
            scroll: ScrollHandle::new(),
            shown: None,
        });
        let scroll = kept.read(cx).scroll.clone();
        if sideways {
            let (drift, dragging, focused) = {
                let group = group.read(cx);
                let focused = keys.iter().position(|key| {
                    group
                        .focuses
                        .get(key)
                        .is_some_and(|focus| focus.is_focused(window))
                });
                (group.sideways, group.dragging.is_some(), focused)
            };
            if dragging && drift != 0. {
                drift_by(&scroll, point(px(drift), px(0.)));
                window.request_animation_frame();
            }
            // The keys bring the lane they reach into view, once: a scroll by the wheel afterwards is left as it is.
            let reached = focused.filter(|_| window.last_input_was_keyboard());
            if reached != kept.read(cx).shown {
                if let Some(reached) = reached {
                    scroll.scroll_to_item(reached);
                }
                kept.update(cx, |kept, _| kept.shown = reached);
            }
        }
        let lane_width = self.lane_width;
        let lanes = self.lanes.into_iter().enumerate().map(|(index, mut lane)| {
            lane.beside = (
                index.checked_sub(1).map(|before| keys[before].clone()),
                keys.get(index + 1).cloned(),
            );
            lane.fill = true;
            lane.scrolls = tall;
            // The name is the lane's, which a screen reader hears already: shown, not said twice.
            let head = lane.head.take().unwrap_or_else(|| {
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.quiet)
                    .child(lane.name.clone())
                    .into_any_element()
            });
            div()
                .map(|column| match lane_width {
                    Some(width) => column.flex_none().w(grown(width)),
                    None => column.flex_1().min_w_0(),
                })
                .flex()
                .flex_col()
                .gap(grown(NAME_GAP))
                .when(tall, |column| column.h_full().min_h_0())
                .child(div().flex_none().child(head))
                .child(lane)
        });
        let drift_group = group.clone();
        div()
            .id(id)
            .flex()
            .map(|board| {
                if tall {
                    board.items_stretch().h_full().min_h_0()
                } else {
                    board.items_start()
                }
            })
            .gap(grown(LANE_GAP))
            // A board that scrolls sideways reaches past its lanes, so their edges and shadows are not cut: no width
            // of its own, so the margins less than nothing widen it rather than move it. As tall as its room, it
            // reaches above it, and leaves the same below its lanes.
            .when(!sideways, |board| board.w_full())
            .when(sideways, |board| {
                board
                    .overflow_x_scroll()
                    .track_scroll(&scroll)
                    .px(px(SPILL))
                    .mx(px(-SPILL))
                    .when(tall, |board| board.py(px(SPILL)).mt(px(-SPILL)))
                    .on_drag_move::<Carried>(move |event, window, cx| {
                        let (at, bounds) = (event.event.position, event.bounds);
                        let inside = at.y >= bounds.top() && at.y <= bounds.bottom();
                        let drift = if inside {
                            drift_at(
                                f32::from(at.x),
                                f32::from(bounds.left()),
                                f32::from(bounds.right()),
                            )
                        } else {
                            0.
                        };
                        if drift_group.read(cx).sideways != drift {
                            drift_group.update(cx, |group, _| group.sideways = drift);
                            window.refresh();
                        }
                    })
            })
            .children(lanes)
    }
}

/// How fast a drag at `at` scrolls a scroller that reaches from `start` to `end`, px a frame: toward the edge it is
/// near — back, less than nothing; on, more —, faster the nearer it is, and not at all away from both or outside.
fn drift_at(at: f32, start: f32, end: f32) -> f32 {
    if at < start || at > end {
        return 0.;
    }
    let edge = DRIFT_EDGE.min((end - start) / 2.);
    if at < start + edge {
        -DRIFT_MOST * (1. - (at - start) / edge)
    } else if at > end - edge {
        DRIFT_MOST * (1. - (end - at) / edge)
    } else {
        0.
    }
}

/// Scrolls `scroll` on by `by`, as far as it goes either way.
fn drift_by(scroll: &ScrollHandle, by: Point<Pixels>) {
    let (offset, most) = (scroll.offset(), scroll.max_offset());
    // The offset grows less than nothing as a scroller goes on.
    let along = |offset: Pixels, by: Pixels, most: Pixels| (offset - by).min(px(0.)).max(-most);
    scroll.set_offset(point(
        along(offset.x, by.x, most.x),
        along(offset.y, by.y, most.y),
    ));
}

/// An item taken up by the keys: where it came from, and where it stands now.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Taken {
    key: SharedString,
    name: SharedString,
    from: SharedString,
    from_index: usize,
    lane: SharedString,
    index: usize,
}

/// What the lanes of a group share from frame to frame. Every change draws the window again, as the lanes may stand
/// in different views.
#[derive(Default)]
struct Group {
    /// An item taken up by the keys.
    taken: Option<Taken>,
    /// Where a dragged item would land: its lane and its place among the items shown there.
    landing: Option<(SharedString, usize)>,
    /// Where each lane's items stood when last drawn, and each lane's focus: a drag finds its place by them, the keys
    /// their next lane.
    spots: Rc<RefCell<HashMap<SharedString, Vec<Bounds<Pixels>>>>>,
    focuses: HashMap<SharedString, FocusHandle>,
    /// Which lanes take items: ← → carry none into a lane that is disabled.
    open: HashMap<SharedString, bool>,
    /// The item under each lane's ring of the keys.
    rings: HashMap<SharedString, usize>,
    /// The item being dragged by the pointer: it stands faint where it was taken from.
    dragging: Option<SharedString>,
    /// How fast a drag near a lane's top or foot scrolls it, by the lane's key, and near a board's sides the board, px
    /// a frame.
    drift: Option<(SharedString, f32)>,
    sideways: f32,
    /// The item the keys last brought into view in each lane that scrolls.
    shown: HashMap<SharedString, usize>,
}

/// What a drag of an item carries, and what follows the pointer: its name on a small card.
#[derive(Clone)]
struct Carried {
    group: SharedString,
    key: SharedString,
    from: SharedString,
    from_index: usize,
    name: SharedString,
    palette: Palette,
}

impl Render for Carried {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        carried_card(&self.name, &self.palette)
    }
}

/// An item's name on a small floating card: what follows the pointer, and what stands for an item taken by the keys
/// to a lane that does not draw it.
fn carried_card(name: &SharedString, palette: &Palette) -> Div {
    div()
        .px(grown(CARRIED_PAD.0))
        .py(grown(CARRIED_PAD.1))
        .rounded(grown(CARRIED_CORNER))
        .bg(palette.card)
        .text_color(palette.card_ink)
        .shadow(palette.float_shadow())
        .text_sm()
        .child(name.clone())
}

/// The place among `spots` — items laid top to bottom — where something dropped at `y` lands: before the first item
/// whose middle is below it, or at the end.
fn landing_at(spots: &[Bounds<Pixels>], y: Pixels) -> usize {
    spots
        .iter()
        .position(|spot| y < spot.origin.y + spot.size.height / 2.)
        .unwrap_or(spots.len())
}

/// The place an item lands among the others of a lane, from its place among all the lane shows: an item that came
/// from before that place in the same lane no longer stands before it.
fn among_others(landing: usize, same_lane: bool, from_index: usize) -> usize {
    if same_lane && from_index < landing {
        landing - 1
    } else {
        landing
    }
}

/// The items a lane shows while an item is taken up by the keys, by their places in `keys`: the item taken leaves
/// its lane and stands where it was moved to — `None` for it, `Some` for the others.
fn shown_with(
    lane: &SharedString,
    keys: &[SharedString],
    taken: Option<&Taken>,
) -> Vec<Option<usize>> {
    let mut shown: Vec<Option<usize>> = (0..keys.len())
        .filter(|index| taken.is_none_or(|taken| taken.key != keys[*index]))
        .map(Some)
        .collect();
    if let Some(taken) = taken.filter(|taken| &taken.lane == lane) {
        shown.insert(taken.index.min(shown.len()), None);
    }
    shown
}

/// Where a key moves an item taken up from its place `index` among `others` items in its lane, with the lanes
/// `beside` it: in its lane, or to the end of the lane beside it. `None` for another key, or where it cannot go.
fn taken_step(
    key: &str,
    index: usize,
    others: usize,
    beside: &(Option<SharedString>, Option<SharedString>),
) -> Option<(Option<SharedString>, usize)> {
    match key {
        "up" => index.checked_sub(1).map(|to| (None, to)),
        "down" => (index < others).then_some((None, index + 1)),
        "left" => beside.0.clone().map(|lane| (Some(lane), usize::MAX)),
        "right" => beside.1.clone().map(|lane| (Some(lane), usize::MAX)),
        _ => None,
    }
}

/// The groups' shared state, by the group's name: lanes of a group take each other's items wherever they stand in the
/// window — in another slab too, whose element ids differ.
#[derive(Default)]
struct Groups(HashMap<SharedString, Entity<Group>>);

impl Global for Groups {}

/// The shared state of the group `name`.
fn group_of(name: &SharedString, cx: &mut App) -> Entity<Group> {
    if let Some(group) = cx.default_global::<Groups>().0.get(name) {
        return group.clone();
    }
    let group = cx.new(|_| Group::default());
    cx.global_mut::<Groups>()
        .0
        .insert(name.clone(), group.clone());
    group
}

/// What separates the group's and the lane's names in an element's id: no name holds it.
const ID_SEPARATOR: char = '\u{1f}';

impl RenderOnce for SortLane {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let group = group_of(&self.group, cx);
        let id = ElementId::Name(SharedString::from(format!(
            "sort-lane{ID_SEPARATOR}{}{ID_SEPARATOR}{}",
            self.group, self.key
        )));
        let focus = focus_of(&id, window, cx);
        let focused = focus.is_focused(window);
        let scroll = self.scrolls.then(|| {
            window
                .use_keyed_state((id.clone(), "scroll"), cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone()
        });
        let usable = !self.disabled && self.on_move.is_some();
        let lane = self.key.clone();
        let keys: Vec<SharedString> = self.items.iter().map(|item| item.key.clone()).collect();
        let names: Vec<SharedString> = self.items.iter().map(|item| item.name.clone()).collect();
        // A lane scrolled on under a pointer that stands still: where the item lands follows, by the items' places
        // last frame.
        if self.scrolls {
            let mouse = window.mouse_position();
            group.update(cx, |group, _| {
                let drifting = group.drift.as_ref().is_some_and(|(at, _)| *at == lane);
                let landing_here = group.landing.as_ref().is_some_and(|(at, _)| *at == lane);
                if drifting && landing_here {
                    let spots = group.spots.borrow().get(&lane).cloned().unwrap_or_default();
                    group.landing = Some((lane.clone(), landing_at(&spots, mouse.y)));
                }
            });
        }
        group.update(cx, |group, _| {
            group.focuses.insert(lane.clone(), focus.clone());
            group.open.insert(lane.clone(), usable);
            group.spots.borrow_mut().insert(lane.clone(), Vec::new());
        });
        let (mut taken, landing, spots, ring, dragging) = {
            let group = group.read(cx);
            (
                group.taken.clone(),
                group.landing.clone(),
                Rc::clone(&group.spots),
                group.rings.get(&lane).copied(),
                group.dragging.clone(),
            )
        };
        // An item taken up goes back when the focus leaves the lane it stands in — Tab, a click elsewhere —, and is
        // forgotten when the app took it away.
        if let Some(held) = taken.clone() {
            let gone = held.from == lane && !keys.contains(&held.key);
            let away = held.lane == lane && !focused;
            if gone || away {
                group.update(cx, |group, _| {
                    group.taken = None;
                    group.rings.insert(held.from.clone(), held.from_index);
                });
                taken = None;
                window.refresh();
            }
        }
        // An item taken to this lane from beside it stands at its end until moved: its place is known only here.
        let others = keys
            .iter()
            .filter(|key| taken.as_ref().is_none_or(|taken| taken.key != **key))
            .count();
        if let Some(held) = taken
            .as_mut()
            .filter(|held| held.lane == lane && held.index > others)
        {
            held.index = others;
            let kept = held.clone();
            group.update(cx, |group, _| group.taken = Some(kept));
        }
        let shown = shown_with(&lane, &keys, taken.as_ref());
        let count = shown.len();
        // The ring of the keys: on the item taken up, else where the keys left it, else on the first.
        let ring = shown
            .iter()
            .position(Option::is_none)
            .or(ring.map(|ring| ring.min(count.saturating_sub(1))))
            .or(Some(0))
            .filter(|_| count > 0);
        let landing_here = landing
            .clone()
            .filter(|(at, _)| *at == lane)
            .map(|(_, index)| index);
        if let Some(scroll) = &scroll {
            let drift = group
                .read(cx)
                .drift
                .as_ref()
                .filter(|(at, _)| *at == lane)
                .map(|(_, drift)| *drift);
            if let Some(drift) = drift.filter(|drift| dragging.is_some() && *drift != 0.) {
                drift_by(scroll, point(px(0.), px(drift)));
                window.request_animation_frame();
            }
            // The keys bring the item they reach into view, once — the items are the scroller's children, in their
            // places —: a scroll by the wheel afterwards is left as it is.
            let reached = ring.filter(|_| focused && window.last_input_was_keyboard());
            if reached != group.read(cx).shown.get(&lane).copied() {
                if let Some(reached) = reached {
                    scroll.scroll_to_item(reached);
                }
                group.update(cx, |group, _| match reached {
                    Some(reached) => group.shown.insert(lane.clone(), reached),
                    None => group.shown.remove(&lane),
                });
            }
        }

        let mut items_by_key: HashMap<SharedString, SortItem> = self
            .items
            .into_iter()
            .map(|item| (item.key.clone(), item))
            .collect();
        let mut children: Vec<AnyElement> = Vec::new();
        for (place, at) in shown.iter().enumerate() {
            if landing_here == Some(place) {
                children.push(landing_line(&palette));
            }
            let (key, name, content): (SharedString, SharedString, AnyElement) = match at {
                Some(index) => {
                    let key = keys[*index].clone();
                    let item = items_by_key.remove(&key);
                    let content =
                        item.map_or_else(|| Empty.into_any_element(), |item| item.content);
                    (key, names[*index].clone(), content)
                }
                // The item taken up stands here: in its own lane as itself, in another as a card with its name.
                None => {
                    let taken = taken
                        .as_ref()
                        .expect("a place without an item is the item taken up");
                    let content = items_by_key.remove(&taken.key).map_or_else(
                        || carried_card(&taken.name, &palette).into_any_element(),
                        |item| item.content,
                    );
                    (taken.key.clone(), taken.name.clone(), content)
                }
            };
            let lifted = at.is_none();
            let here = ring == Some(place);
            let left_behind = dragging.as_ref() == Some(&key);
            let (lifting, pressed, press_focus, press_lane) =
                (group.clone(), group.clone(), focus.clone(), lane.clone());
            let spots_now = Rc::clone(&spots);
            let lane_now = lane.clone();
            let carried = Carried {
                group: self.group.clone(),
                key: key.clone(),
                from: lane.clone(),
                from_index: at.unwrap_or(place),
                name: name.clone(),
                palette,
            };
            let item = div()
                .id(ElementId::Name(SharedString::from(format!(
                    "sort-item{ID_SEPARATOR}{}{ID_SEPARATOR}{key}",
                    self.group
                ))))
                .role(Role::ListBoxOption)
                .aria_label(if lifted {
                    SharedString::from(format!("{name}, {}", self.taken_name))
                } else {
                    name
                })
                .aria_position_in_set(place + 1)
                .aria_size_of_set(count)
                // The ring is a cursor, not a choice: a screen reader hears it as the focused item.
                .when(here, |item| item.aria_active_descendant())
                .relative()
                .w_full()
                .keyed_ring(focused && here, window, cx)
                .when(left_behind, |item| item.opacity(LEFT_BEHIND))
                // A press is the item's: it moves no window and presses nothing under it, and the ring goes there.
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    window.focus(&press_focus, cx);
                    pressed.update(cx, |group, _| {
                        group.rings.insert(press_lane.clone(), place);
                    });
                    window.refresh();
                })
                // Not while the keys hold an item: a drag then would start from a place that is not the item's own.
                .when(usable && taken.is_none(), |item| {
                    item.cursor_grab()
                        .on_drag(carried, move |carried, _, window, cx| {
                            lifting.update(cx, |group, _| {
                                group.dragging = Some(carried.key.clone());
                            });
                            window.refresh();
                            cx.new(|_| carried.clone())
                        })
                })
                .child(content)
                // Where it stands, for a drag to find its place by.
                .child(
                    canvas(
                        move |bounds, _, _| {
                            if let Some(spots) = spots_now.borrow_mut().get_mut(&lane_now) {
                                spots.push(bounds);
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                );
            children.push(item.into_any_element());
        }
        if landing_here == Some(count) {
            children.push(landing_line(&palette));
        }

        let moved = self.on_move.clone().filter(|_| usable);
        let (keyed, key_focus, key_moved) = (group.clone(), focus.clone(), moved.clone());
        let (beside, key_lane, keys_now) = (self.beside.clone(), lane.clone(), Rc::new(keys));
        let names_now = Rc::new(names);
        let (drag_group, drag_lane, drag_spots, group_name) = (
            group.clone(),
            lane.clone(),
            Rc::clone(&spots),
            self.group.clone(),
        );
        let (drop_group, drop_lane, drop_moved, drop_name) = (
            group.clone(),
            lane.clone(),
            moved.clone(),
            self.group.clone(),
        );
        let accepts = self.group.clone();
        let tall = scroll.is_some();
        div()
            .id(id)
            .role(Role::ListBox)
            .aria_label(self.name)
            .flex()
            .flex_col()
            .gap(grown(ITEM_GAP))
            .min_h(grown(LANE_LEAST))
            .when(self.fill && !tall, |lane| lane.w_full())
            // A lane that scrolls its items reaches past them, so their rings and shadows are not cut: stretched in
            // its column, without a width of its own, the margins less than nothing widen it.
            .when_some(scroll, |lane, scroll| {
                lane.flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .p(px(SPILL))
                    .m(px(-SPILL))
            })
            .track_focus(&focus.clone().tab_stop(count > 0 && !self.disabled))
            .keyed_ring(focused && ring.is_none(), window, cx)
            .when(self.disabled, |lane| lane.opacity(DISABLED))
            .on_key_down(move |event, window, cx| {
                if !key_focus.is_focused(window) || event.keystroke.modifiers.modified() {
                    return;
                }
                let key = event.keystroke.key.as_str();
                let lane = &key_lane;
                let taken = keyed.read(cx).taken.clone();
                match (taken, key) {
                    // Taken up: the keys move it, Space and Enter put it down, Esc puts it back.
                    (Some(taken), "space" | "enter") => {
                        cx.stop_propagation();
                        keyed.update(cx, |group, _| {
                            group.taken = None;
                            group.rings.insert(taken.lane.clone(), taken.index);
                        });
                        window.refresh();
                        if (&taken.lane, taken.index) != (&taken.from, taken.from_index)
                            && let Some(moved) = &key_moved
                        {
                            let to = SortMove {
                                key: taken.key,
                                from: taken.from,
                                to: taken.lane,
                                index: taken.index,
                            };
                            moved(&to, window, cx);
                        }
                    }
                    (Some(taken), "escape") => {
                        cx.stop_propagation();
                        let back = keyed.read(cx).focuses.get(&taken.from).cloned();
                        keyed.update(cx, |group, _| {
                            group.taken = None;
                            group.rings.insert(taken.from.clone(), taken.from_index);
                        });
                        window.refresh();
                        if let Some(back) = back {
                            window.focus(&back, cx);
                        }
                    }
                    (Some(taken), key) => {
                        let others = keys_now.iter().filter(|at| **at != taken.key).count();
                        let Some((to_lane, index)) = taken_step(key, taken.index, others, &beside)
                        else {
                            return;
                        };
                        cx.stop_propagation();
                        let next = to_lane.clone().unwrap_or_else(|| lane.clone());
                        if !keyed.read(cx).open.get(&next).copied().unwrap_or(false) {
                            return;
                        }
                        let focus_next = keyed.read(cx).focuses.get(&next).cloned();
                        keyed.update(cx, |group, _| {
                            if let Some(taken) = &mut group.taken {
                                taken.lane = next.clone();
                                taken.index = index;
                            }
                        });
                        if to_lane.is_some()
                            && let Some(focus_next) = focus_next
                        {
                            window.focus(&focus_next, cx);
                        }
                        window.refresh();
                    }
                    // Not taken up: ↑ ↓ go from item to item, Space and Enter take the item up.
                    (None, "up" | "down" | "home" | "end") if !keys_now.is_empty() => {
                        let last = keys_now.len() - 1;
                        let from = keyed
                            .read(cx)
                            .rings
                            .get(lane)
                            .copied()
                            .unwrap_or(0)
                            .min(last);
                        let to = match key {
                            "up" => from.saturating_sub(1),
                            "down" => (from + 1).min(last),
                            "home" => 0,
                            _ => last,
                        };
                        cx.stop_propagation();
                        keyed.update(cx, |group, _| {
                            group.rings.insert(lane.clone(), to);
                        });
                        window.refresh();
                    }
                    (None, "space" | "enter") if key_moved.is_some() && !keys_now.is_empty() => {
                        cx.stop_propagation();
                        let last = keys_now.len() - 1;
                        let at = keyed
                            .read(cx)
                            .rings
                            .get(lane)
                            .copied()
                            .unwrap_or(0)
                            .min(last);
                        keyed.update(cx, |group, _| {
                            group.taken = Some(Taken {
                                key: keys_now[at].clone(),
                                name: names_now[at].clone(),
                                from: lane.clone(),
                                from_index: at,
                                lane: lane.clone(),
                                index: at,
                            });
                        });
                        window.refresh();
                    }
                    _ => {}
                }
            })
            // Only a lane of its group that can take it shows where it lands, and takes the drop.
            .can_drop(move |value, _, _| {
                usable
                    && value
                        .downcast_ref::<Carried>()
                        .is_some_and(|carried| carried.group == accepts)
            })
            .when(usable, |lane| {
                lane.on_drag_move::<Carried>(move |event, window, cx| {
                    let carried = event.drag(cx);
                    if carried.group != group_name {
                        return;
                    }
                    let position = event.event.position;
                    let inside = event.bounds.contains(&position);
                    if tall {
                        let drift = if inside {
                            drift_at(
                                f32::from(position.y),
                                f32::from(event.bounds.top()),
                                f32::from(event.bounds.bottom()),
                            )
                        } else {
                            0.
                        };
                        let here = drag_group
                            .read(cx)
                            .drift
                            .as_ref()
                            .is_some_and(|(at, _)| *at == drag_lane);
                        if inside || here {
                            drag_group.update(cx, |group, _| {
                                group.drift = (drift != 0.).then(|| (drag_lane.clone(), drift));
                            });
                        }
                    }
                    let was = drag_group.read(cx).landing.clone();
                    let landing = if inside {
                        let spots = drag_spots
                            .borrow()
                            .get(&drag_lane)
                            .cloned()
                            .unwrap_or_default();
                        Some((drag_lane.clone(), landing_at(&spots, position.y)))
                    } else if was.as_ref().is_some_and(|(at, _)| *at == drag_lane) {
                        None
                    } else {
                        return;
                    };
                    if landing != was {
                        drag_group.update(cx, |group, _| group.landing = landing);
                        window.refresh();
                    }
                })
                .on_drop::<Carried>(move |carried, window, cx| {
                    if carried.group != drop_name {
                        return;
                    }
                    let landing = drop_group.read(cx).landing.clone();
                    drop_group.update(cx, |group, _| group.landing = None);
                    window.refresh();
                    let Some((at, place)) = landing.filter(|(at, _)| *at == drop_lane) else {
                        return;
                    };
                    let index = among_others(place, carried.from == at, carried.from_index);
                    if carried.from == at && index == carried.from_index {
                        return;
                    }
                    if let Some(moved) = &drop_moved {
                        let to = SortMove {
                            key: carried.key.clone(),
                            from: carried.from.clone(),
                            to: at,
                            index,
                        };
                        moved(&to, window, cx);
                    }
                })
            })
            .children(children)
            .when(landing.is_some() || dragging.is_some(), |lane| {
                lane.child(ended(&group))
            })
    }
}

/// The line where a dragged item will land.
fn landing_line(palette: &Palette) -> AnyElement {
    div()
        .h(grown(LANDING))
        .w_full()
        .rounded_full()
        .bg(palette.ink)
        .into_any_element()
}

/// Ends a drag once the button comes up anywhere — after a lane took the drop: a drop outside every lane lands
/// nowhere, and the item stands as before.
fn ended(group: &Entity<Group>) -> AnyElement {
    let group = group.clone();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let group = group.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                // Caught on the way in: a drop taken elsewhere stops the event on its way out.
                if phase != DispatchPhase::Capture {
                    return;
                }
                let group = group.clone();
                window.defer(cx, move |window, cx| {
                    let ended = group.update(cx, |group, _| {
                        group.drift = None;
                        group.sideways = 0.;
                        let landed = group.landing.take().is_some();
                        group.dragging.take().is_some() || landed
                    });
                    if ended {
                        window.refresh();
                    }
                });
            });
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, SharedString, point, px, size};

    use super::{
        DRIFT_EDGE, DRIFT_MOST, Taken, among_others, drift_at, landing_at, shown_with, taken_step,
    };

    fn spots() -> Vec<Bounds<gpui_kit::Pixels>> {
        (0..3)
            .map(|index| {
                Bounds::new(
                    point(px(0.), px(index as f32 * 40.)),
                    size(px(100.), px(34.)),
                )
            })
            .collect()
    }

    #[test]
    fn a_drop_lands_before_the_first_item_whose_middle_is_below_it() {
        assert_eq!(landing_at(&spots(), px(5.)), 0);
        assert_eq!(landing_at(&spots(), px(20.)), 1);
        assert_eq!(
            landing_at(&spots(), px(100.)),
            3,
            "below the last item's middle: at the end"
        );
        assert_eq!(landing_at(&[], px(10.)), 0, "an empty lane: at its start");
    }

    #[test]
    fn a_drag_near_an_edge_scrolls_toward_it_faster_the_nearer_it_is() {
        assert_eq!(drift_at(300., 0., 600.), 0., "away from both edges");
        assert_eq!(
            drift_at(0., 0., 600.),
            -DRIFT_MOST,
            "at the start: back, at the most"
        );
        assert_eq!(
            drift_at(600., 0., 600.),
            DRIFT_MOST,
            "at the end: on, at the most"
        );
        let halfway = drift_at(DRIFT_EDGE / 2., 0., 600.);
        assert!(
            halfway < 0. && halfway > -DRIFT_MOST,
            "halfway into the edge: slower"
        );
        assert_eq!(drift_at(-5., 0., 600.), 0., "outside");
        assert_eq!(drift_at(700., 0., 600.), 0., "outside");
        assert_eq!(
            drift_at(25., 0., 50.),
            0.,
            "a short scroller: its middle stays still"
        );
    }

    #[test]
    fn an_item_moved_down_its_own_lane_no_longer_stands_before_its_landing() {
        assert_eq!(among_others(3, true, 1), 2);
        assert_eq!(among_others(1, true, 3), 1);
        assert_eq!(among_others(3, false, 1), 3);
    }

    #[test]
    fn an_item_taken_up_leaves_its_lane_and_stands_where_it_was_moved() {
        let keys: Vec<SharedString> = ["a", "b", "c"]
            .into_iter()
            .map(SharedString::from)
            .collect();
        let taken = Taken {
            key: "a".into(),
            name: "A".into(),
            from: "todo".into(),
            from_index: 0,
            lane: "todo".into(),
            index: 2,
        };
        assert_eq!(
            shown_with(&"todo".into(), &keys, None),
            vec![Some(0), Some(1), Some(2)]
        );
        assert_eq!(
            shown_with(&"todo".into(), &keys, Some(&taken)),
            vec![Some(1), Some(2), None]
        );
        let elsewhere = Taken {
            lane: "done".into(),
            index: 0,
            ..taken
        };
        assert_eq!(
            shown_with(&"todo".into(), &keys, Some(&elsewhere)),
            vec![Some(1), Some(2)]
        );
        assert_eq!(
            shown_with(&"done".into(), &[], Some(&elsewhere)),
            vec![None]
        );
    }

    #[test]
    fn the_keys_move_an_item_taken_up_in_its_lane_and_to_the_lanes_beside() {
        let beside = (None, Some(SharedString::from("done")));
        assert_eq!(taken_step("down", 0, 2, &beside), Some((None, 1)));
        assert_eq!(
            taken_step("down", 2, 2, &beside),
            None,
            "at the end already"
        );
        assert_eq!(taken_step("up", 0, 2, &beside), None);
        assert_eq!(taken_step("left", 1, 2, &beside), None, "no lane before it");
        assert_eq!(
            taken_step("right", 1, 2, &beside),
            Some((Some("done".into()), usize::MAX))
        );
    }
}
