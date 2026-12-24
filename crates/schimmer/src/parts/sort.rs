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
//! A lane may refuse an item ([`SortLane::accepts`]): while one is dragged, a lane that takes it nowhere stands
//! faint and shows no line, a drop there does nothing, and the keys pass it by. An item drawn by the lane
//! ([`SortItem::drawn`]) follows the pointer whole, not only its name. A board's lanes are put in another order by
//! dragging their heads, or with ⌥← ⌥→ ([`SortBoard::on_lane_move`]).
//!
//! A lane whose items open ([`SortLane::on_open`]) opens one on a click or Enter; Space alone takes it up then. A key
//! the lane does not use itself is told to the app with the item under the ring ([`SortLane::on_key`]): a key of the
//! app's own that acts on the lane that holds the focus.
//!
//! Controlled: the lane shows the items it is given; [`SortLane::on_move`] tells the app what went where, and the app
//! moves it and draws again.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{DISABLED, beside_root, focus_of, grown};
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
/// How strong a whole item is drawn as it follows the pointer: what lies under it shows through a little.
const CARRIED_WHOLE: f32 = 0.92;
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

/// How an item is drawn, as often as it is asked: in its lane, and as it follows the pointer.
type Draw = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Something in a lane.
pub struct SortItem {
    key: SharedString,
    name: SharedString,
    content: Option<AnyElement>,
    draw: Option<Draw>,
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
            content: Some(content.into_any_element()),
            draw: None,
        }
    }

    /// An item known by `key`, named `name` for a screen reader, drawn by `draw` — in its lane, and whole as it follows
    /// the pointer or is carried by the keys to another lane, as wide as it stood.
    pub fn drawn(
        key: impl Into<SharedString>,
        name: impl Into<SharedString>,
        draw: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            content: None,
            draw: Some(Rc::new(draw)),
        }
    }
}

impl SortItem {
    /// What it shows in its lane: its content, or what it draws.
    fn shown(self, window: &mut Window, cx: &mut App) -> AnyElement {
        match (self.content, self.draw) {
            (Some(content), _) => content,
            (None, Some(draw)) => draw(window, cx),
            (None, None) => Empty.into_any_element(),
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
/// Whether an item may be put where a move would take it.
type Accepts = Rc<dyn Fn(&SortMove) -> bool>;
/// Told the key of an item opened.
type Opened = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
/// Told a key the lane does not use, with the item under its ring: whether the app took it.
type KeyTold = Rc<dyn Fn(&Keystroke, Option<&SharedString>, &mut Window, &mut App) -> bool>;

/// A board's lane put at another place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaneMove {
    /// The lane, by its key.
    pub key: SharedString,
    /// Its place among the other lanes, from the left.
    pub index: usize,
}

type LaneMoved = Rc<dyn Fn(&LaneMove, &mut Window, &mut App)>;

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
    accepts: Option<Accepts>,
    on_open: Option<Opened>,
    on_key: Option<KeyTold>,
    /// On a board whose lanes move: who is told, the lane's place and how many lanes there are.
    lane_move: Option<(LaneMoved, usize, usize)>,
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
            accepts: None,
            on_open: None,
            on_key: None,
            lane_move: None,
        }
    }

    /// Called with an item's key when a click or Enter opens it — its details, a page of its own —; Space alone takes
    /// it up then. A press that becomes a drag opens nothing.
    pub fn on_open(
        mut self,
        open: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(open));
        self
    }

    /// Told a key pressed while the lane holds the focus — on itself or on one of its items — that the lane does not
    /// use, with the key of the item under its ring (none in an empty lane): `true` takes the key, and nothing round
    /// the lane hears it. Every such key is told — Tab and Esc, and keys with their modifiers too: the app looks at
    /// `keystroke.modifiers`, and takes only its own. Not while an item is taken up, not in a disabled lane. For a key
    /// of the app's own that acts on the lane, N for a new item in it.
    pub fn on_key(
        mut self,
        told: impl Fn(&Keystroke, Option<&SharedString>, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.on_key = Some(Rc::new(told));
        self
    }

    /// Asked whether an item may be put where a move would take it, in this lane: `false` refuses it there. While an
    /// item is dragged a lane that takes it nowhere stands faint and takes no drop; the keys pass it by, and places
    /// in it that are refused.
    pub fn accepts(mut self, accepts: impl Fn(&SortMove) -> bool + 'static) -> Self {
        self.accepts = Some(Rc::new(accepts));
        self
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
    on_lane_move: Option<LaneMoved>,
}

impl SortBoard {
    /// A board of `lanes`, in their order from the left.
    pub fn new(lanes: impl IntoIterator<Item = SortLane>) -> Self {
        Self {
            lanes: lanes.into_iter().collect(),
            lane_width: None,
            fill_height: false,
            on_lane_move: None,
        }
    }

    /// Called with a lane put at another place — its head dragged, or ⌥← ⌥→ in it —: then its lanes can be moved.
    pub fn on_lane_move(
        mut self,
        moved: impl Fn(&LaneMove, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_lane_move = Some(Rc::new(moved));
        self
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

/// What a board keeps from frame to frame: where it is scrolled to, the lane the keys last brought into view, and
/// where its lanes stood when last drawn — a lane's head dragged finds its place by them.
struct BoardKept {
    scroll: ScrollHandle,
    shown: Option<usize>,
    columns: Rc<RefCell<Vec<Bounds<Pixels>>>>,
}

/// What a drag of a lane's head carries, and what follows the pointer: its name on a small card.
#[derive(Clone)]
struct CarriedLane {
    group: SharedString,
    key: SharedString,
    from_index: usize,
    name: SharedString,
    palette: Palette,
}

impl Render for CarriedLane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        beside_root(cx).child(carried_card(&self.name, &self.palette))
    }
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
            columns: Rc::default(),
        });
        let scroll = kept.read(cx).scroll.clone();
        let columns = Rc::clone(&kept.read(cx).columns);
        columns.borrow_mut().clear();
        let lane_moved = self.on_lane_move.clone();
        let count = keys.len();
        let (lane_landing, lane_dragging) = {
            let group = group.read(cx);
            (group.lane_landing, group.lane_dragging)
        };
        // The lanes as they will stand: registered for the keys, which carry an item past lanes that refuse it.
        group.update(cx, |group, _| group.order = keys.clone());
        if sideways {
            let (drift, dragging, focused) = {
                let group = group.read(cx);
                let focused = keys.iter().position(|key| {
                    group
                        .focuses
                        .get(key)
                        .is_some_and(|focus| focus.is_focused(window))
                });
                (
                    group.sideways,
                    group.dragging.is_some() || group.lane_dragging,
                    focused,
                )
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
            lane.lane_move = lane_moved.clone().map(|moved| (moved, index, count));
            let carried = CarriedLane {
                group: lane.group.clone(),
                key: lane.key.clone(),
                from_index: index,
                name: lane.name.clone(),
                palette,
            };
            let spot = Rc::clone(&columns);
            let lifting = group.clone();
            // The name is the lane's, which a screen reader hears already: shown, not said twice.
            let head = lane.head.take().unwrap_or_else(|| {
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(palette.quiet)
                    .child(lane.name.clone())
                    .into_any_element()
            });
            // A head that moves its lane: dragged, it carries the lane's name; a press on it is its own.
            let head = div()
                .id(ElementId::Name(SharedString::from(format!(
                    "sort-head{ID_SEPARATOR}{}{ID_SEPARATOR}{}",
                    lane.group, lane.key
                ))))
                .flex_none()
                .debug_selector({
                    let lane = lane.key.clone();
                    move || format!("sort-head:{lane}")
                })
                .child(head)
                .when(lane_moved.is_some(), |head| {
                    head.cursor_grab()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_drag(carried, move |carried, _, window, cx| {
                            lifting.update(cx, |group, _| group.lane_dragging = true);
                            window.refresh();
                            cx.new(|_| carried.clone())
                        })
                });
            // The line where a lane dragged by its head lands: in the gap before this lane, or after the last.
            let line = |after: bool| {
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .w(grown(LANDING))
                    .map(|line| {
                        let gap = -(LANE_GAP + LANDING) / 2.;
                        if after {
                            line.right(grown(gap))
                        } else {
                            line.left(grown(gap))
                        }
                    })
                    .rounded_full()
                    .bg(palette.ink)
            };
            div()
                .map(|column| match lane_width {
                    Some(width) => column.flex_none().w(grown(width)),
                    None => column.flex_1().min_w_0(),
                })
                .relative()
                .flex()
                .flex_col()
                .gap(grown(NAME_GAP))
                .when(tall, |column| column.h_full().min_h_0())
                .child(head)
                .child(lane)
                .when(lane_landing == Some(index), |column| {
                    column.child(line(false))
                })
                .when(
                    lane_landing == Some(count) && index + 1 == count,
                    |column| column.child(line(true)),
                )
                // Where it stands, for a lane dragged by its head to find its place by.
                .child(
                    canvas(
                        move |bounds, _, _| spot.borrow_mut().push(bounds),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
        });
        let (lane_group, lane_drop_group, lane_columns) =
            (group.clone(), group.clone(), Rc::clone(&columns));
        let lane_group_name = group_name.clone();
        let drop_moved = self.on_lane_move.clone();
        let ending = group.clone();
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
            .when(self.on_lane_move.is_some(), |board| {
                board
                    .on_drag_move::<CarriedLane>(move |event, window, cx| {
                        let carried = event.drag(cx);
                        if carried.group != lane_group_name {
                            return;
                        }
                        let at = event.event.position;
                        // Near the board's sides it scrolls on, to the lanes out of sight.
                        if sideways {
                            let inside =
                                at.y >= event.bounds.top() && at.y <= event.bounds.bottom();
                            let drift = if inside {
                                drift_at(
                                    f32::from(at.x),
                                    f32::from(event.bounds.left()),
                                    f32::from(event.bounds.right()),
                                )
                            } else {
                                0.
                            };
                            if lane_group.read(cx).sideways != drift {
                                lane_group.update(cx, |group, _| group.sideways = drift);
                                window.refresh();
                            }
                        }
                        let landing = event.bounds.contains(&at).then(|| {
                            let columns = lane_columns.borrow();
                            columns
                                .iter()
                                .position(|column| at.x < column.origin.x + column.size.width / 2.)
                                .unwrap_or(columns.len())
                        });
                        if lane_group.read(cx).lane_landing != landing {
                            lane_group.update(cx, |group, _| group.lane_landing = landing);
                            window.refresh();
                        }
                    })
                    .on_drop::<CarriedLane>(move |carried, window, cx| {
                        let landing =
                            lane_drop_group.update(cx, |group, _| group.lane_landing.take());
                        window.refresh();
                        let Some(landing) = landing else {
                            return;
                        };
                        let index = among_others(landing, true, carried.from_index);
                        if index != carried.from_index
                            && let Some(moved) = &drop_moved
                        {
                            let to = LaneMove {
                                key: carried.key.clone(),
                                index,
                            };
                            moved(&to, window, cx);
                        }
                    })
                    .when(lane_landing.is_some() || lane_dragging, |board| {
                        board.child(ended(&ending))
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
    dragging: Option<Dragged>,
    /// How each lane's items are drawn, where they are drawn by it: carried by the keys to another lane, an item is
    /// drawn there.
    draws: HashMap<SharedString, HashMap<SharedString, Draw>>,
    /// Which items each lane may take, and how many it holds: an item dragged or carried passes lanes and places
    /// that refuse it.
    accepts: HashMap<SharedString, Accepts>,
    counts: HashMap<SharedString, usize>,
    /// The lanes of the board, from the left, and where a lane dragged by its head would land among them.
    order: Vec<SharedString>,
    lane_landing: Option<usize>,
    /// Whether a lane is being dragged by its head: the board scrolls on near its sides.
    lane_dragging: bool,
    /// How fast a drag near a lane's top or foot scrolls it, by the lane's key, and near a board's sides the board, px
    /// a frame.
    drift: Option<(SharedString, f32)>,
    sideways: f32,
    /// The item the keys last brought into view in each lane that scrolls.
    shown: HashMap<SharedString, usize>,
}

/// An item on its way — dragged by the pointer, or carried by the keys —, and the lane and place it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Dragged {
    key: SharedString,
    from: SharedString,
    from_index: usize,
}

/// What a drag of an item carries, and what follows the pointer: its name on a small card, or the item whole, as
/// wide as it stood.
#[derive(Clone)]
struct Carried {
    group: SharedString,
    key: SharedString,
    from: SharedString,
    from_index: usize,
    name: SharedString,
    palette: Palette,
    draw: Option<Draw>,
    width: Option<Pixels>,
}

impl Render for Carried {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.draw {
            Some(draw) => beside_root(cx)
                .when_some(self.width, |whole, width| whole.w(width))
                .opacity(CARRIED_WHOLE)
                .child(draw(window, cx))
                .into_any_element(),
            None => beside_root(cx)
                .child(carried_card(&self.name, &self.palette))
                .into_any_element(),
        }
    }
}

impl Taken {
    /// It, as an item on its way.
    fn moving(&self) -> Dragged {
        Dragged {
            key: self.key.clone(),
            from: self.from.clone(),
            from_index: self.from_index,
        }
    }
}

impl Carried {
    /// It, as an item on its way.
    fn moving(&self) -> Dragged {
        Dragged {
            key: self.key.clone(),
            from: self.from.clone(),
            from_index: self.from_index,
        }
    }
}

/// Whether the lane `to` takes the item `moving` at `index` among its other items: where it came from always — put
/// back is no move —, elsewhere unless its app refuses.
fn takes(group: &Group, moving: &Dragged, to: &SharedString, index: usize) -> bool {
    if moving.from == *to && moving.from_index == index {
        return true;
    }
    group.accepts.get(to).is_none_or(|accepts| {
        accepts(&SortMove {
            key: moving.key.clone(),
            from: moving.from.clone(),
            to: to.clone(),
            index,
        })
    })
}

/// The places among the other items of the lane `to` that take the item `moving`, first to last.
fn places(group: &Group, moving: &Dragged, to: &SharedString) -> Vec<usize> {
    let held = group.counts.get(to).copied().unwrap_or(0);
    // The item does not stand among the others of its own lane.
    let others = if moving.from == *to {
        held.saturating_sub(1)
    } else {
        held
    };
    (0..=others)
        .filter(|index| takes(group, moving, to, *index))
        .collect()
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

/// Where a key carries an item taken up, standing in `lane` with the lanes `beside` it: ↑ ↓ to the next place in its
/// lane that takes it, ← → to the last place that takes it in the nearest lane that way which takes it at all —
/// passing lanes that are disabled or refuse it. `None` for another key, or where it can go nowhere.
fn carried_to(
    group: &Group,
    taken: &Taken,
    key: &str,
    lane: &SharedString,
    beside: &(Option<SharedString>, Option<SharedString>),
) -> Option<(Option<SharedString>, usize)> {
    let moving = taken.moving();
    let here = places(group, &moving, lane);
    match key {
        "up" => here
            .iter()
            .rev()
            .find(|at| **at < taken.index)
            .map(|at| (None, *at)),
        "down" => here
            .iter()
            .find(|at| **at > taken.index)
            .map(|at| (None, *at)),
        "left" | "right" => {
            let back = key == "left";
            // On a board the lanes are known from the left; elsewhere only the ones beside.
            let lanes: Vec<SharedString> = match group.order.iter().position(|at| at == lane) {
                Some(at) if back => group.order[..at].iter().rev().cloned().collect(),
                Some(at) => group.order[at + 1..].to_vec(),
                None => if back { &beside.0 } else { &beside.1 }
                    .iter()
                    .cloned()
                    .collect(),
            };
            lanes.into_iter().find_map(|next| {
                let open = group.open.get(&next).copied().unwrap_or(false);
                let last = places(group, &moving, &next).last().copied();
                last.filter(|_| open).map(|at| (Some(next), at))
            })
        }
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
                if drifting
                    && landing_here
                    && let Some(dragged) = group.dragging.clone()
                {
                    let spots = group.spots.borrow().get(&lane).cloned().unwrap_or_default();
                    // A place the lane refuses shows no line, as under a moving pointer.
                    let place = landing_at(&spots, mouse.y);
                    let index = among_others(place, dragged.from == lane, dragged.from_index);
                    group.landing =
                        takes(group, &dragged, &lane, index).then(|| (lane.clone(), place));
                }
            });
        }
        let draws: HashMap<SharedString, Draw> = self
            .items
            .iter()
            .filter_map(|item| item.draw.clone().map(|draw| (item.key.clone(), draw)))
            .collect();
        let accepting = self.accepts.clone();
        let held = self.items.len();
        group.update(cx, |group, _| {
            group.draws.insert(lane.clone(), draws);
            match accepting {
                Some(accepts) => group.accepts.insert(lane.clone(), accepts),
                None => group.accepts.remove(&lane),
            };
            group.counts.insert(lane.clone(), held);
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
        // While an item is dragged or carried, a lane that takes it nowhere stands faint.
        let refused = {
            let group = group.read(cx);
            let moving = dragging.clone().or(taken.as_ref().map(Taken::moving));
            moving.is_some_and(|moving| places(group, &moving, &lane).is_empty())
        };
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
                    let content = item
                        .map_or_else(|| Empty.into_any_element(), |item| item.shown(window, cx));
                    (key, names[*index].clone(), content)
                }
                // The item taken up stands here: in its own lane as itself, in another as a card with its name.
                None => {
                    let taken = taken
                        .as_ref()
                        .expect("a place without an item is the item taken up");
                    let draw = group
                        .read(cx)
                        .draws
                        .get(&taken.from)
                        .and_then(|draws| draws.get(&taken.key))
                        .cloned();
                    let content = match (items_by_key.remove(&taken.key), draw) {
                        (Some(item), _) => item.shown(window, cx),
                        (None, Some(draw)) => draw(window, cx),
                        (None, None) => carried_card(&taken.name, &palette).into_any_element(),
                    };
                    (taken.key.clone(), taken.name.clone(), content)
                }
            };
            let lifted = at.is_none();
            let here = ring == Some(place);
            let left_behind = dragging.as_ref().is_some_and(|dragged| dragged.key == key);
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
                draw: group
                    .read(cx)
                    .draws
                    .get(&lane)
                    .and_then(|draws| draws.get(&key))
                    .cloned(),
                width: None,
            };
            let measured = Rc::clone(&spots);
            let measured_lane = lane.clone();
            let item = div()
                .id(ElementId::Name(SharedString::from(format!(
                    "sort-item{ID_SEPARATOR}{}{ID_SEPARATOR}{key}",
                    self.group
                ))))
                .role(Role::ListBoxOption)
                .debug_selector({
                    let key = key.clone();
                    move || format!("sort-item:{key}")
                })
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
                // A click opens it, where the lane's items open; a press that became a drag is no click.
                .when_some(
                    self.on_open.clone().filter(|_| !self.disabled),
                    |item, open| {
                        let key = key.clone();
                        item.cursor_pointer().on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            open(&key, window, cx);
                        })
                    },
                )
                // Not while the keys hold an item: a drag then would start from a place that is not the item's own.
                .when(usable && taken.is_none(), |item| {
                    item.cursor_grab()
                        .on_drag(carried, move |carried, _, window, cx| {
                            lifting.update(cx, |group, _| {
                                group.dragging = Some(Dragged {
                                    key: carried.key.clone(),
                                    from: carried.from.clone(),
                                    from_index: carried.from_index,
                                });
                            });
                            window.refresh();
                            // A whole item follows the pointer as wide as it stood.
                            let width = measured
                                .borrow()
                                .get(&measured_lane)
                                .and_then(|spots| spots.get(place))
                                .map(|spot| spot.size.width);
                            let carried = Carried {
                                width,
                                ..carried.clone()
                            };
                            cx.new(|_| carried)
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
                )
                // The ring last: it is drawn as a child, over what the item holds — a glow round a card too.
                .keyed_ring(focused && here, window, cx);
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
        let (drop_check, drop_check_lane) = (group.clone(), lane.clone());
        let lane_move = self.lane_move.clone();
        let key_open = self.on_open.clone().filter(|_| !self.disabled);
        let key_told = self.on_key.clone().filter(|_| !self.disabled);
        let tall = scroll.is_some();
        div()
            .id(id)
            .role(Role::ListBox)
            .aria_label(self.name)
            .debug_selector({
                let lane = lane.clone();
                move || format!("sort-lane:{lane}")
            })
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
            // An empty lane is a stop too where the lanes move: ⌥← ⌥→ move it.
            .track_focus(
                &focus
                    .clone()
                    .tab_stop((count > 0 || self.lane_move.is_some()) && !self.disabled),
            )
            .keyed_ring(focused && ring.is_none(), window, cx)
            .when(self.disabled || refused, |lane| lane.opacity(DISABLED))
            .when(refused && dragging.is_some(), |lane| {
                lane.cursor_not_allowed()
            })
            .on_key_down(move |event, window, cx| {
                if !key_focus.is_focused(window) {
                    return;
                }
                let modifiers = event.keystroke.modifiers;
                let key = event.keystroke.key.as_str();
                let lane = &key_lane;
                let taken = keyed.read(cx).taken.clone();
                // The item under the ring: where the keys left it, else the first.
                let ringed = |cx: &App| {
                    let at = keyed.read(cx).rings.get(lane).copied().unwrap_or(0);
                    at.min(keys_now.len().saturating_sub(1))
                };
                // A key the lane does not use goes to the app, with the item under the ring.
                let tell = |window: &mut Window, cx: &mut App| {
                    if let Some(told) = &key_told {
                        let item = keys_now.get(ringed(cx));
                        if told(&event.keystroke, item, window, cx) {
                            cx.stop_propagation();
                        }
                    }
                };
                // ⌥← ⌥→ move the lane itself on a board whose lanes move, while no item is taken up.
                if modifiers.alt
                    && !modifiers.platform
                    && !modifiers.control
                    && !modifiers.shift
                    && taken.is_none()
                    && let Some((moved, index, count)) = &lane_move
                {
                    let to = match key {
                        "left" => index.checked_sub(1),
                        "right" => (index + 1 < *count).then_some(index + 1),
                        _ => {
                            tell(window, cx);
                            return;
                        }
                    };
                    cx.stop_propagation();
                    if let Some(to) = to {
                        let to = LaneMove {
                            key: lane.clone(),
                            index: to,
                        };
                        moved(&to, window, cx);
                    }
                    return;
                }
                if modifiers.modified() {
                    if taken.is_none() {
                        tell(window, cx);
                    }
                    return;
                }
                match (taken, key) {
                    // Taken up: the keys move it, Space and Enter put it down, Esc puts it back.
                    (Some(taken), "space" | "enter") => {
                        cx.stop_propagation();
                        // Put down only where it is taken: else it stays up, to be carried on or put back.
                        if !takes(keyed.read(cx), &taken.moving(), &taken.lane, taken.index) {
                            return;
                        }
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
                        let Some((to_lane, index)) =
                            carried_to(keyed.read(cx), &taken, key, lane, &beside)
                        else {
                            // A key that moves nothing here is still the lane's: an arrow does not scroll the page.
                            if matches!(key, "up" | "down" | "left" | "right") {
                                cx.stop_propagation();
                            }
                            return;
                        };
                        cx.stop_propagation();
                        let next = to_lane.clone().unwrap_or_else(|| lane.clone());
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
                        let from = ringed(cx);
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
                    // Enter opens the item under the ring, where the lane's items open.
                    (None, "enter") if key_open.is_some() && !keys_now.is_empty() => {
                        cx.stop_propagation();
                        let at = ringed(cx);
                        if let Some(open) = &key_open {
                            open(&keys_now[at], window, cx);
                        }
                    }
                    (None, "space" | "enter") if key_moved.is_some() && !keys_now.is_empty() => {
                        cx.stop_propagation();
                        let at = ringed(cx);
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
                    (None, _) => tell(window, cx),
                }
            })
            // Only a lane of its group that can take it shows where it lands, and takes the drop.
            .can_drop(move |value, _, cx| {
                usable
                    && value.downcast_ref::<Carried>().is_some_and(|carried| {
                        carried.group == accepts
                            && !places(drop_check.read(cx), &carried.moving(), &drop_check_lane)
                                .is_empty()
                    })
            })
            .when(usable, |lane| {
                lane.on_drag_move::<Carried>(move |event, window, cx| {
                    let carried = event.drag(cx).clone();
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
                        // A place the lane refuses shows no line, and takes no drop.
                        let place = landing_at(&spots, position.y);
                        let index =
                            among_others(place, carried.from == drag_lane, carried.from_index);
                        let group = drag_group.read(cx);
                        takes(group, &carried.moving(), &drag_lane, index)
                            .then(|| (drag_lane.clone(), place))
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
                    // Asked again as it lands: what the lane refuses is not put there.
                    if !takes(drop_group.read(cx), &carried.moving(), &at, index) {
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
                        let lane_landed = group.lane_landing.take().is_some()
                            | std::mem::take(&mut group.lane_dragging);
                        let landed = group.landing.take().is_some() || lane_landed;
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

    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Context, IntoElement, Modifiers, MouseButton, ParentElement as _, Render,
        Styled as _, TestAppContext, VisualTestContext, Window, WindowBounds, WindowOptions, div,
    };

    use super::{
        DRIFT_EDGE, DRIFT_MOST, Dragged, Group, LaneMove, SortBoard, SortItem, SortLane, SortMove,
        Taken, among_others, carried_to, drift_at, landing_at, places, shown_with,
    };
    use crate::testing::Opened as _;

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

    /// A board of three lanes whose last takes nothing, telling what moved.
    struct Sorting {
        moves: Rc<RefCell<Vec<SortMove>>>,
        lane_moves: Rc<RefCell<Vec<LaneMove>>>,
        opened: Rc<RefCell<Vec<SharedString>>>,
        told: Told,
    }

    /// The keys a lane told: the lane, the key, the item under its ring.
    type Told = Rc<RefCell<Vec<(SharedString, String, Option<SharedString>)>>>;

    impl Render for Sorting {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let lanes = [
                ("todo", vec!["a", "b"]),
                ("doing", vec!["c"]),
                ("done", vec![]),
            ]
            .map(|(key, items)| {
                let moves = Rc::clone(&self.moves);
                let opened = Rc::clone(&self.opened);
                let told = Rc::clone(&self.told);
                SortLane::new(
                    "test",
                    key,
                    key,
                    items
                        .into_iter()
                        .map(|name| SortItem::new(name, name, div().h(px(30.)).child(name))),
                )
                .head(div().h(px(20.)).child(key))
                .accepts(|to| to.to != "done")
                .on_move(move |to, _, _| moves.borrow_mut().push(to.clone()))
                .on_open({
                    let opened = Rc::clone(&opened);
                    move |key, _, _| opened.borrow_mut().push(key.clone())
                })
                .on_key(move |keystroke, item, _, _| {
                    let alt = if keystroke.modifiers.alt { "alt-" } else { "" };
                    let pressed = format!("{alt}{}", keystroke.key);
                    told.borrow_mut()
                        .push((key.into(), pressed.clone(), item.cloned()));
                    pressed == "n"
                })
            });
            let lane_moves = Rc::clone(&self.lane_moves);
            div().size_full().child(
                SortBoard::new(lanes)
                    .on_lane_move(move |to, _, _| lane_moves.borrow_mut().push(to.clone())),
            )
        }
    }

    type Moves = (
        Rc<RefCell<Vec<SortMove>>>,
        Rc<RefCell<Vec<LaneMove>>>,
        Rc<RefCell<Vec<SharedString>>>,
        Told,
    );

    /// Opens the board in a window and draws it.
    fn sorting(cx: &mut TestAppContext) -> (VisualTestContext, Moves) {
        let moves: Moves = (Rc::default(), Rc::default(), Rc::default(), Rc::default());
        let given = (
            Rc::clone(&moves.0),
            Rc::clone(&moves.1),
            Rc::clone(&moves.2),
            Rc::clone(&moves.3),
        );
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(0.), px(0.)),
                        size: size(px(900.), px(400.)),
                    })),
                    ..WindowOptions::default()
                };
                gpui_kit::open_window(options, cx, move |_, cx| {
                    cx.new(|_| Sorting {
                        moves: given.0,
                        lane_moves: given.1,
                        opened: given.2,
                        told: given.3,
                    })
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
        (visual, moves)
    }

    /// Drags from the middle of what `from` names to the middle of what `to` names — or near its left edge, `early`.
    fn drag(visual: &mut VisualTestContext, from: &'static str, to: &'static str, early: bool) {
        let start = visual
            .debug_bounds(from)
            .expect("what is dragged is drawn")
            .center();
        let target = visual.debug_bounds(to).expect("where it goes is drawn");
        let end = if early {
            point(target.origin.x + px(4.), target.center().y)
        } else {
            target.center()
        };
        let none = Modifiers::none();
        visual.simulate_mouse_down(start, MouseButton::Left, none);
        visual.simulate_mouse_move(start + point(px(8.), px(8.)), MouseButton::Left, none);
        visual.run_until_parked();
        visual.simulate_mouse_move(end, MouseButton::Left, none);
        visual.run_until_parked();
        visual.simulate_mouse_move(end + point(px(1.), px(1.)), MouseButton::Left, none);
        visual.run_until_parked();
        visual.simulate_mouse_up(end, MouseButton::Left, none);
        visual.run_until_parked();
    }

    #[gpui_kit::test]
    fn a_lane_that_refuses_an_item_takes_no_drop_and_another_does(cx: &mut TestAppContext) {
        let (mut visual, (moves, ..)) = sorting(cx);
        drag(&mut visual, "sort-item:a", "sort-lane:done", false);
        assert!(
            moves.borrow().is_empty(),
            "done takes nothing: {:?}",
            moves.borrow()
        );
        drag(&mut visual, "sort-item:a", "sort-lane:doing", false);
        let moved = moves.borrow();
        assert_eq!(moved.len(), 1);
        assert_eq!(
            (
                moved[0].key.as_ref(),
                moved[0].from.as_ref(),
                moved[0].to.as_ref()
            ),
            ("a", "todo", "doing")
        );
    }

    #[gpui_kit::test]
    fn a_lane_dragged_by_its_head_lands_where_it_is_let_go(cx: &mut TestAppContext) {
        let (mut visual, (_, lane_moves, ..)) = sorting(cx);
        drag(&mut visual, "sort-head:done", "sort-head:todo", true);
        assert_eq!(
            lane_moves.borrow().as_slice(),
            &[LaneMove {
                key: "done".into(),
                index: 0
            }]
        );
    }

    #[gpui_kit::test]
    fn the_keys_move_a_lane_with_option_and_the_arrows(cx: &mut TestAppContext) {
        let (mut visual, (_, lane_moves, ..)) = sorting(cx);
        // Tab reaches the first lane that holds something.
        visual.simulate_keystrokes("tab alt-right");
        assert_eq!(
            lane_moves.borrow().as_slice(),
            &[LaneMove {
                key: "todo".into(),
                index: 1
            }]
        );
    }

    #[gpui_kit::test]
    fn a_click_or_enter_opens_an_item_and_a_drag_does_not(cx: &mut TestAppContext) {
        let (mut visual, (moves, _, opened, _)) = sorting(cx);
        let at = visual
            .debug_bounds("sort-item:b")
            .expect("the item is drawn")
            .center();
        visual.simulate_click(at, Modifiers::none());
        visual.run_until_parked();
        assert_eq!(opened.borrow().as_slice(), &[SharedString::from("b")]);
        drag(&mut visual, "sort-item:a", "sort-lane:doing", false);
        assert_eq!(moves.borrow().len(), 1, "the drag moved it");
        assert_eq!(opened.borrow().len(), 1, "and opened nothing");
        // The ring stands on the item pressed last in the first lane: a, which the view did not move.
        visual.simulate_keystrokes("enter");
        assert_eq!(
            opened.borrow().as_slice(),
            &[SharedString::from("b"), SharedString::from("a")],
            "Enter opens the item under the ring"
        );
    }

    #[gpui_kit::test]
    fn a_key_the_lane_does_not_use_is_told_with_the_item_under_its_ring(cx: &mut TestAppContext) {
        let (mut visual, (.., told)) = sorting(cx);
        // ↓ is the lane's own; N is told, with b under the ring, and so is ⌥N on a board whose lanes move.
        visual.simulate_keystrokes("tab down n alt-n");
        // Taken up, the item holds every key: X is not told.
        visual.simulate_keystrokes("space x escape");
        // An empty lane tells its keys with no item.
        visual.simulate_keystrokes("tab tab n");
        let item = |name: &str| Some(SharedString::from(name));
        assert_eq!(
            told.borrow().as_slice(),
            &[
                ("todo".into(), "n".to_string(), item("b")),
                ("todo".into(), "alt-n".to_string(), item("b")),
                ("done".into(), "n".to_string(), None),
            ]
        );
    }

    #[gpui_kit::test]
    fn an_empty_lane_moves_with_the_keys_too(cx: &mut TestAppContext) {
        let (mut visual, (_, lane_moves, ..)) = sorting(cx);
        visual.simulate_keystrokes("tab tab tab alt-left");
        assert_eq!(
            lane_moves.borrow().as_slice(),
            &[LaneMove {
                key: "done".into(),
                index: 1
            }]
        );
    }

    #[test]
    fn an_item_may_always_be_put_back_where_it_came_from() {
        let mut group = board(&[("done", 2)]);
        group
            .accepts
            .insert("done".into(), Rc::new(|_: &SortMove| false));
        let back = Dragged {
            key: "a".into(),
            from: "done".into(),
            from_index: 1,
        };
        assert_eq!(
            places(&group, &back, &"done".into()),
            vec![1],
            "its own place, and no other"
        );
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

    fn board(lanes: &[(&str, usize)]) -> Group {
        let mut group = Group::default();
        for (lane, count) in lanes {
            group.order.push(SharedString::from(*lane));
            group.counts.insert(SharedString::from(*lane), *count);
            group.open.insert(SharedString::from(*lane), true);
        }
        group
    }

    fn taken(lane: &str, index: usize) -> Taken {
        Taken {
            key: "a".into(),
            name: "A".into(),
            from: "todo".into(),
            from_index: 0,
            lane: lane.into(),
            index,
        }
    }

    #[test]
    fn the_keys_carry_an_item_taken_up_in_its_lane_and_to_the_lanes_beside() {
        let group = board(&[("todo", 3), ("doing", 2)]);
        let none = (None, None);
        let todo = SharedString::from("todo");
        assert_eq!(
            carried_to(&group, &taken("todo", 0), "down", &todo, &none),
            Some((None, 1))
        );
        assert_eq!(
            carried_to(&group, &taken("todo", 2), "down", &todo, &none),
            None,
            "at the end already"
        );
        assert_eq!(
            carried_to(&group, &taken("todo", 0), "up", &todo, &none),
            None
        );
        assert_eq!(
            carried_to(&group, &taken("todo", 1), "left", &todo, &none),
            None,
            "no lane before it"
        );
        assert_eq!(
            carried_to(&group, &taken("todo", 1), "right", &todo, &none),
            Some((Some("doing".into()), 2)),
            "to the end of the lane beside"
        );
    }

    #[test]
    fn the_keys_pass_places_and_lanes_that_refuse_the_item() {
        let mut group = board(&[("todo", 4), ("doing", 2), ("review", 1), ("done", 0)]);
        // Nothing goes to review; doing takes nothing at its top.
        group
            .accepts
            .insert("review".into(), Rc::new(|_: &SortMove| false));
        group
            .accepts
            .insert("doing".into(), Rc::new(|to: &SortMove| to.index > 0));
        group
            .accepts
            .insert("todo".into(), Rc::new(|to: &SortMove| to.index != 2));
        let none = (None, None);
        let (todo, doing) = (SharedString::from("todo"), SharedString::from("doing"));
        assert_eq!(
            carried_to(&group, &taken("todo", 1), "down", &todo, &none),
            Some((None, 3)),
            "past the place its lane refuses"
        );
        let in_doing = Taken {
            lane: "doing".into(),
            index: 2,
            ..taken("todo", 0)
        };
        assert_eq!(
            carried_to(&group, &in_doing, "right", &doing, &none),
            Some((Some("done".into()), 0)),
            "past the lane that refuses it"
        );
        let at_top = Taken {
            lane: "doing".into(),
            index: 1,
            ..taken("todo", 0)
        };
        assert_eq!(
            carried_to(&group, &at_top, "up", &doing, &none),
            None,
            "the top refuses it"
        );
        group.open.insert("done".into(), false);
        assert_eq!(
            carried_to(&group, &in_doing, "right", &doing, &none),
            None,
            "a disabled lane takes nothing"
        );
    }
}
