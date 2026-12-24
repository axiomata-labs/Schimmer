//! Panes: a studio's views as a tree — splits across or down, as deep as wanted, with seams that move, and in them
//! groups of tabs. Each group shows a row of tabs over the pane of its chosen tab; a tab carries its sign, its title, a
//! dot while its changes are not saved, a glow while something lives in it ([`super::Alive`]), and a × that shows
//! under the pointer and on the chosen tab. A tab dragged out of its row shows where it lands: half of a group at its
//! edge (the group splits), the whole group in its middle (the tab joins it), a line between two tabs in a row.
//!
//! The part draws and tells; the app keeps the tree. [`Panes::on_move`] gets a tab dropped on a place, and the app
//! moves it, splits a group, drops an emptied one, and draws again; [`Panes::on_resize`] gets a split's new shares.
//! Where a drag lands is the app's rule if it has one ([`Panes::drop_at`], given the groups as they were measured
//! when the drag began); else a group's outer quarter is its edge, the whole's outer 3 % its edge once there is more
//! than one group, and a row of tabs takes the tab between the two whose middles it lies between.
//!
//! Keys: a group's row of tabs is one stop for the Tab key — its chosen tab —, ← → choose the tab beside it; a seam is
//! a stop of its own, ← → (↑ ↓ in a split down) move it, with ⇧ a long step, Home and End to its ends, Enter and a
//! double click share the room of its two panes evenly. Every other key the part only tells the app with the group
//! that holds the focus ([`Panes::on_key`]): ⌃Tab, ⌘W, ⌘\ are the app's — closing a tab and moving it to another
//! group from the keys are the app's commands too, as the × and a drag are the pointer's. A screen reader hears each row as a list of
//! tabs, a tab with its place and "unsaved", and a seam as a splitter with how far it stands. Nothing moves by
//! itself: there is nothing to slow under reduced motion but a living tab's glow, which then stands still.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Tab;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::split::SplitWay;
use super::tabs::bring_into_view;
use super::{
    Alive, ContextMenu, MenuItem, beside_root, focus_of, grown, grown_px, line, roving, stepped,
};
use crate::lang;
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// A tab's height, the room beside its words, between its sign, title and end, px.
const TAB_HEIGHT: f32 = 28.;
const TAB_PAD: f32 = 10.;
const TAB_GAP: f32 = 6.;
/// The room between two tabs, and round the row of them, px.
const TABS_GAP: f32 = 2.;
const BAR_PAD: f32 = 4.;
/// The box at a tab's end that holds its × or its dot, and the dot, px.
const END_BOX: f32 = 18.;
const UNSAVED_DOT: f32 = 8.;
/// The seam between two panes: the band that takes the pointer, px; the line in it is one pixel.
const SEAM: f32 = 9.;
const RULE: f32 = 1.;
/// The grip shown on a seam under the pointer or the keys: its length and thickness, px.
const GRIP_LENGTH: f32 = 28.;
const GRIP_THICKNESS: f32 = 4.;
/// How far a key moves a seam, and with ⇧, px.
const STEP: f32 = 16.;
const LONG_STEP: f32 = 64.;
/// The least a pane keeps when a seam moves, px at the words' own size.
const PANE_MIN: f32 = 80.;
/// How far into a group counts as its edge, of its size: the middle half takes a tab into the group.
const EDGE_SHARE: f32 = 0.25;
/// How far into the whole counts as its edge, of its size: a thin strip outside the groups' own edges.
const ROOT_EDGE_SHARE: f32 = 0.03;
/// How much of a group the mark of a drop on its edge covers.
const HALF: f32 = 0.5;
/// How much of the whole the mark of a drop on its edge covers.
const ROOT_MARK_SHARE: f32 = 0.25;
/// The mark of a drop: its ground and edge, of the ink; its corner, and the line between two tabs, px.
const MARK_GROUND: f32 = 0.12;
const MARK_EDGE: f32 = 0.45;
const MARK_CORNER: f32 = 8.;
const MARK_LINE: f32 = 2.;
/// A share, as a screen reader hears it: percent.
const WHOLE: f64 = 100.;

/// Where on a group, or on the whole, a tab is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaneSide {
    /// Into the group, as one of its tabs.
    Center,
    /// A new group at its left.
    Left,
    /// A new group at its right.
    Right,
    /// A new group above it.
    Top,
    /// A new group below it.
    Bottom,
}

/// What a tab is dropped on: the whole tree, at its edge, or a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneTarget {
    /// The whole, whatever its root is: a group along its full side.
    Root,
    /// The group of this id.
    Group(SharedString),
}

/// Where a dragged tab lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneDrop {
    /// What it lands on.
    pub target: PaneTarget,
    /// Which part of it.
    pub side: PaneSide,
    /// In a row of tabs: the place among the group's other tabs, counted without the dragged one; last when `None`.
    pub index: Option<usize>,
}

/// A tab dropped somewhere: what [`Panes::on_move`] is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneMove {
    /// The tab.
    pub tab: SharedString,
    /// The group it was in.
    pub from: SharedString,
    /// Where it lands.
    pub to: PaneDrop,
}

/// One group as it was measured, in the window's coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct PaneGroupBounds {
    /// The group's id.
    pub id: SharedString,
    /// The whole group, its row of tabs included.
    pub bounds: Bounds<Pixels>,
    /// Its row of tabs.
    pub bar: Bounds<Pixels>,
    /// Its tabs in their order, without the tab being dragged.
    pub tabs: Vec<Bounds<Pixels>>,
}

/// The panes as they were measured when a drag began: what [`Panes::drop_at`] reads a drop from.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PaneBounds {
    /// The whole.
    pub root: Bounds<Pixels>,
    /// Every group, in the tree's order.
    pub groups: Vec<PaneGroupBounds>,
}

/// One tab of a group.
pub struct PaneTab {
    id: SharedString,
    title: SharedString,
    icon: Option<IconName>,
    unsaved: bool,
    alive: bool,
    fixed: bool,
}

impl PaneTab {
    /// The tab `id`, named `title`.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
            unsaved: false,
            alive: false,
            fixed: false,
        }
    }

    /// The sign before its title.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Whether what it shows has changes not saved: a dot at its end.
    pub fn unsaved(mut self, unsaved: bool) -> Self {
        self.unsaved = unsaved;
        self
    }

    /// Whether something lives in it — a session at work: it glows in the accent, as a card at work does.
    pub fn alive(mut self, alive: bool) -> Self {
        self.alive = alive;
        self
    }

    /// Whether it cannot be closed: no ×, and a middle click leaves it.
    pub fn fixed(mut self, fixed: bool) -> Self {
        self.fixed = fixed;
        self
    }
}

/// A group of tabs: a row of them over the pane of the chosen one.
pub struct PaneGroup {
    id: SharedString,
    tabs: Vec<PaneTab>,
    active: Option<SharedString>,
    body: Option<AnyElement>,
    name: Option<SharedString>,
}

impl PaneGroup {
    /// The group `id` with `tabs`, the first chosen.
    pub fn new(id: impl Into<SharedString>, tabs: impl IntoIterator<Item = PaneTab>) -> Self {
        Self {
            id: id.into(),
            tabs: tabs.into_iter().collect(),
            active: None,
            body: None,
            name: None,
        }
    }

    /// The tab chosen, by its id.
    pub fn active(mut self, tab: impl Into<SharedString>) -> Self {
        self.active = Some(tab.into());
        self
    }

    /// What the pane shows: the chosen tab's view, or what stands in an empty group.
    pub fn body(mut self, body: impl IntoElement) -> Self {
        self.body = Some(body.into_any_element());
        self
    }

    /// The row of tabs' name for a screen reader, where a group needs more than "Tabs".
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }
}

/// Panes side by side or one above the other, each with its share of the room.
pub struct PaneSplit {
    id: SharedString,
    way: SplitWay,
    children: Vec<PaneNode>,
    fractions: Vec<f32>,
}

impl PaneSplit {
    /// The split `id` of `children`, laid `way`, sharing the room evenly.
    pub fn new(
        id: impl Into<SharedString>,
        way: SplitWay,
        children: impl IntoIterator<Item = impl Into<PaneNode>>,
    ) -> Self {
        let children: Vec<PaneNode> = children.into_iter().map(Into::into).collect();
        let fractions = vec![1. / children.len().max(1) as f32; children.len()];
        Self {
            id: id.into(),
            way,
            children,
            fractions,
        }
    }

    /// Each child's share of the room, in their order; made to add up to one. Shares that do not match the children
    /// in number leave them even.
    pub fn fractions(mut self, fractions: impl IntoIterator<Item = f32>) -> Self {
        let given: Vec<f32> = fractions.into_iter().map(|f| f.max(0.)).collect();
        let sum: f32 = given.iter().sum();
        if given.len() == self.children.len() && sum > 0. {
            self.fractions = given.iter().map(|f| f / sum).collect();
        }
        self
    }
}

/// A node of the tree: a split, or a group of tabs.
pub enum PaneNode {
    /// Panes beside or above each other.
    Split(PaneSplit),
    /// A group of tabs.
    Group(PaneGroup),
}

impl From<PaneSplit> for PaneNode {
    fn from(split: PaneSplit) -> Self {
        Self::Split(split)
    }
}

impl From<PaneGroup> for PaneNode {
    fn from(group: PaneGroup) -> Self {
        Self::Group(group)
    }
}

type OnTab = Rc<dyn Fn(&SharedString, &SharedString, &mut Window, &mut App)>;
type OnGroup = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type OnMove = Rc<dyn Fn(&PaneMove, &mut Window, &mut App)>;
type OnResize = Rc<dyn Fn(&SharedString, &[f32], &mut Window, &mut App)>;
type MenuOf = Rc<dyn Fn(&SharedString, &SharedString) -> Vec<MenuItem>>;
type OnMenu = Rc<dyn Fn(&SharedString, &SharedString, usize, &mut Window, &mut App)>;
type DropAt = Rc<dyn Fn(&PaneBounds, Point<Pixels>) -> Option<PaneDrop>>;
type OnKey = Rc<dyn Fn(&Keystroke, Option<&SharedString>, &mut Window, &mut App) -> bool>;

/// What the app is told.
#[derive(Default, Clone)]
struct Told {
    pick: Option<OnTab>,
    close: Option<OnTab>,
    moved: Option<OnMove>,
    resized: Option<OnResize>,
    focus: Option<OnGroup>,
    new_tab: Option<OnGroup>,
    menu: Option<(MenuOf, OnMenu)>,
    drop_at: Option<DropAt>,
    key: Option<OnKey>,
}

/// A tree of panes: splits with seams that move, and groups of tabs in them.
#[derive(IntoElement)]
pub struct Panes {
    id: ElementId,
    root: PaneNode,
    focused: Option<SharedString>,
    told: Told,
    posed: Option<(SharedString, PaneDrop)>,
}

impl Panes {
    /// The panes `root`; `id` keeps what they measured from frame to frame.
    pub fn new(id: impl Into<ElementId>, root: impl Into<PaneNode>) -> Self {
        Self {
            id: id.into(),
            root: root.into(),
            focused: None,
            told: Told::default(),
            posed: None,
        }
    }

    /// The group that holds the focus, by its id: its chosen tab stands out.
    pub fn focused(mut self, group: impl Into<SharedString>) -> Self {
        self.focused = Some(group.into());
        self
    }

    /// Called with the group and the tab a click, Enter, Space or an arrow chooses.
    pub fn on_pick(
        mut self,
        pick: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.told.pick = Some(Rc::new(pick));
        self
    }

    /// Called with the group and the tab its × or a middle click closes.
    pub fn on_close(
        mut self,
        close: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.told.close = Some(Rc::new(close));
        self
    }

    /// Called with a tab dropped on a place: the app moves it and draws again.
    pub fn on_move(mut self, moved: impl Fn(&PaneMove, &mut Window, &mut App) + 'static) -> Self {
        self.told.moved = Some(Rc::new(moved));
        self
    }

    /// Called with a split and its children's new shares whenever a seam moves: the app keeps them and gives them
    /// back ([`PaneSplit::fractions`]); a seam stands where the app says.
    pub fn on_resize(
        mut self,
        resized: impl Fn(&SharedString, &[f32], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.told.resized = Some(Rc::new(resized));
        self
    }

    /// Called with a group a press lands in, or whose tab is chosen: it takes the focus.
    pub fn on_focus(
        mut self,
        focus: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.told.focus = Some(Rc::new(focus));
        self
    }

    /// Called with a group whose row of tabs is double-clicked where no tab stands: the app opens something new there.
    pub fn on_new(
        mut self,
        new_tab: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.told.new_tab = Some(Rc::new(new_tab));
        self
    }

    /// A tab's context menu: `items` of the group and the tab, and `take` told the item taken.
    pub fn tab_menu(
        mut self,
        items: impl Fn(&SharedString, &SharedString) -> Vec<MenuItem> + 'static,
        take: impl Fn(&SharedString, &SharedString, usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.told.menu = Some((Rc::new(items), Rc::new(take)));
        self
    }

    /// The app's rule of where a drag lands: asked with the panes as they were measured when the drag began and the
    /// pointer, in the window's coordinates, as it moves; `None` lands nowhere.
    pub fn drop_at(
        mut self,
        rule: impl Fn(&PaneBounds, Point<Pixels>) -> Option<PaneDrop> + 'static,
    ) -> Self {
        self.told.drop_at = Some(Rc::new(rule));
        self
    }

    /// Called with every key pressed inside the panes, before the pane that has the focus sees it, and the group that
    /// holds the focus; true when the app used it. The part binds no key of the app's own.
    pub fn on_key(
        mut self,
        key: impl Fn(&Keystroke, Option<&SharedString>, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.told.key = Some(Rc::new(key));
        self
    }

    /// Draws the tab `tab` as if it were dragged onto `drop`: for a picture of a drag, which no pointer makes. A tab's
    /// id names it within its group; here the first group that holds it is meant.
    pub fn posed_drop(mut self, tab: impl Into<SharedString>, drop: PaneDrop) -> Self {
        self.posed = Some((tab.into(), drop));
        self
    }
}

/// A group as it was laid out, its tabs by their ids.
#[derive(Clone, Default)]
struct MeasuredGroup {
    id: SharedString,
    bounds: Bounds<Pixels>,
    bar: Bounds<Pixels>,
    tabs: Vec<(SharedString, Bounds<Pixels>)>,
}

/// The panes as they were last laid out.
#[derive(Clone, Default)]
struct Measured {
    root: Bounds<Pixels>,
    groups: Vec<MeasuredGroup>,
    splits: HashMap<SharedString, Bounds<Pixels>>,
}

impl Measured {
    fn group(&mut self, id: &SharedString) -> &mut MeasuredGroup {
        let at = match self.groups.iter().position(|group| group.id == *id) {
            Some(at) => at,
            None => {
                self.groups.push(MeasuredGroup {
                    id: id.clone(),
                    ..MeasuredGroup::default()
                });
                self.groups.len() - 1
            }
        };
        &mut self.groups[at]
    }

    /// Them as the app is told, without the tab `tab` of the group `from`.
    fn without(&self, from: &SharedString, tab: &SharedString) -> PaneBounds {
        PaneBounds {
            root: self.root,
            groups: self
                .groups
                .iter()
                .map(|group| PaneGroupBounds {
                    id: group.id.clone(),
                    bounds: group.bounds,
                    bar: group.bar,
                    tabs: group
                        .tabs
                        .iter()
                        .filter(|(id, _)| group.id != *from || id != tab)
                        .map(|(_, bounds)| *bounds)
                        .collect(),
                })
                .collect(),
        }
    }

    /// The first group that holds the tab `tab`.
    fn holder(&self, tab: &SharedString) -> Option<SharedString> {
        self.groups
            .iter()
            .find(|group| group.tabs.iter().any(|(id, _)| id == tab))
            .map(|group| group.id.clone())
    }
}

/// A drag on its way: the panes as they were when it began.
struct Dragging {
    bounds: PaneBounds,
}

/// What the panes keep from frame to frame.
struct Held {
    measured: Rc<RefCell<Measured>>,
    dragging: Option<Dragging>,
    landing: Option<PaneDrop>,
}

/// What a drag of a tab carries, and what follows the pointer: the tab's sign and title on a small card.
#[derive(Clone)]
struct Carried {
    panes: ElementId,
    group: SharedString,
    tab: SharedString,
    title: SharedString,
    icon: Option<IconName>,
    palette: Palette,
}

impl Render for Carried {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        beside_root(cx).child(carried_tab(&self.title, self.icon, &self.palette))
    }
}

/// What a drag of a seam carries: its split, and which seam of it.
#[derive(Clone)]
struct SeamDragged {
    split: SharedString,
    seam: usize,
}

impl Render for SeamDragged {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// A tab on its way: its sign and title on a small floating card.
fn carried_tab(title: &SharedString, icon: Option<IconName>, palette: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(grown(TAB_GAP))
        .h(grown(TAB_HEIGHT))
        .px(grown(TAB_PAD))
        .rounded_full()
        .bg(palette.card)
        .text_color(palette.card_ink)
        .shadow(palette.float_shadow())
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .children(icon.map(|icon| Icon::new(icon).small()))
        .child(title.clone())
}

/// The side of `bounds` a point at `at` lands on, `share` of it counting as its edge: the nearest edge as a share of
/// the size, so a wide pane's edge is no easier to hit than a narrow one's; `None` outside it.
fn side_at(bounds: &Bounds<Pixels>, at: Point<Pixels>, share: f32) -> Option<PaneSide> {
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    if !bounds.contains(&at) || width <= 0. || height <= 0. {
        return None;
    }
    let left = f32::from(at.x - bounds.origin.x) / width;
    let top = f32::from(at.y - bounds.origin.y) / height;
    let nearest = [
        (PaneSide::Left, left),
        (PaneSide::Right, 1. - left),
        (PaneSide::Top, top),
        (PaneSide::Bottom, 1. - top),
    ]
    .into_iter()
    .fold((PaneSide::Left, f32::INFINITY), |near, side| {
        if side.1 < near.1 { side } else { near }
    });
    Some(if nearest.1 > share {
        PaneSide::Center
    } else {
        nearest.0
    })
}

/// The place in a row of `tabs` a tab dropped at `x` takes: before the first whose middle it has not passed, or last.
fn tab_index_at(tabs: &[Bounds<Pixels>], x: Pixels) -> usize {
    tabs.iter()
        .position(|tab| x < tab.origin.x + tab.size.width / 2.)
        .unwrap_or(tabs.len())
}

/// Where a tab dropped at `at` lands by the part's own rule: on a row of tabs between two of them; in the whole's
/// outer strip at its edge, where there is more than one group; else on the group under it, at its edge or into it.
fn landing_at(bounds: &PaneBounds, at: Point<Pixels>) -> Option<PaneDrop> {
    if let Some(group) = bounds.groups.iter().find(|group| group.bar.contains(&at)) {
        return Some(PaneDrop {
            target: PaneTarget::Group(group.id.clone()),
            side: PaneSide::Center,
            index: Some(tab_index_at(&group.tabs, at.x)),
        });
    }
    if bounds.groups.len() > 1
        && let Some(side) =
            side_at(&bounds.root, at, ROOT_EDGE_SHARE).filter(|side| *side != PaneSide::Center)
    {
        return Some(PaneDrop {
            target: PaneTarget::Root,
            side,
            index: None,
        });
    }
    bounds.groups.iter().find_map(|group| {
        side_at(&group.bounds, at, EDGE_SHARE).map(|side| PaneDrop {
            target: PaneTarget::Group(group.id.clone()),
            side,
            index: None,
        })
    })
}

/// Whether `to` is an edge of the group `from` that has no tab but the dragged one: it would split the group into
/// itself.
fn lone_on_its_own_edge(bounds: &PaneBounds, from: &SharedString, to: &PaneDrop) -> bool {
    to.side != PaneSide::Center
        && to.target == PaneTarget::Group(from.clone())
        && bounds
            .groups
            .iter()
            .any(|group| group.id == *from && group.tabs.is_empty())
}

/// The part of `bounds` a drop on its `side` covers, `share` of it at an edge.
fn side_part(bounds: Bounds<Pixels>, side: PaneSide, share: f32) -> Bounds<Pixels> {
    let Bounds { origin, size } = bounds;
    let (across, down) = (size.width * share, size.height * share);
    match side {
        PaneSide::Center => bounds,
        PaneSide::Left => Bounds::new(origin, gpui_kit::size(across, size.height)),
        PaneSide::Right => Bounds::new(
            point(origin.x + size.width - across, origin.y),
            gpui_kit::size(across, size.height),
        ),
        PaneSide::Top => Bounds::new(origin, gpui_kit::size(size.width, down)),
        PaneSide::Bottom => Bounds::new(
            point(origin.x, origin.y + size.height - down),
            gpui_kit::size(size.width, down),
        ),
    }
}

/// What the mark of `drop` covers in `bounds`: an area, or the line between two tabs.
fn mark_of(bounds: &PaneBounds, drop: &PaneDrop, gap: Pixels) -> Option<Bounds<Pixels>> {
    match &drop.target {
        PaneTarget::Root => Some(side_part(bounds.root, drop.side, ROOT_MARK_SHARE)),
        PaneTarget::Group(id) => {
            let group = bounds.groups.iter().find(|group| group.id == *id)?;
            match (drop.side, drop.index) {
                (PaneSide::Center, Some(index)) => {
                    let x = match (group.tabs.get(index), group.tabs.last()) {
                        (Some(tab), _) => tab.origin.x - gap / 2.,
                        (None, Some(last)) => last.origin.x + last.size.width + gap / 2.,
                        (None, None) => group.bar.origin.x + gap,
                    };
                    let line = px(MARK_LINE);
                    Some(Bounds::new(
                        point(x - line / 2., group.bar.origin.y + gap),
                        gpui_kit::size(line, group.bar.size.height - gap * 2.),
                    ))
                }
                (side, _) => Some(side_part(group.bounds, side, HALF)),
            }
        }
    }
}

/// The shares of a split after its seam `seam` is asked to stand where the first of its two panes has `wanted` of
/// the room; the two keep their sum, and each its `least` px of `usable` px.
fn seam_moved(fractions: &[f32], seam: usize, wanted: f32, usable: f32, least: f32) -> Vec<f32> {
    let mut shares = fractions.to_vec();
    let (Some(first), Some(second)) = (fractions.get(seam), fractions.get(seam + 1)) else {
        return shares;
    };
    let pair = first + second;
    let least = if usable > 0. { least / usable } else { 0. };
    let held = if pair <= least * 2. {
        wanted.clamp(0., pair)
    } else {
        wanted.clamp(least, pair - least)
    };
    shares[seam] = held;
    shares[seam + 1] = pair - held;
    shares
}

/// The first pane's share a key asks of the seam `seam`, or `None` for a key that does not move it.
fn seam_keyed(
    key: &str,
    long: bool,
    way: SplitWay,
    fractions: &[f32],
    seam: usize,
    usable: f32,
) -> Option<f32> {
    let first = *fractions.get(seam)?;
    let pair = first + fractions.get(seam + 1)?;
    let step = if long { LONG_STEP } else { STEP } / usable.max(1.);
    let (less, more) = match way {
        SplitWay::Across => ("left", "right"),
        SplitWay::Down => ("up", "down"),
    };
    Some(match key {
        key if key == less => first - step,
        key if key == more => first + step,
        "home" => 0.,
        "end" => pair,
        "enter" => pair / 2.,
        _ => return None,
    })
}

/// What the panes' groups and splits share while they are drawn.
struct Drawing {
    id: ElementId,
    focused: Option<SharedString>,
    told: Told,
    measured: Rc<RefCell<Measured>>,
    /// Each split's room as the last frame laid it out: what its seams' keys step through.
    rooms: HashMap<SharedString, Bounds<Pixels>>,
    palette: Palette,
    titles: RefCell<HashMap<SharedString, (SharedString, Option<IconName>)>>,
}

impl Drawing {
    fn element(&self, part: &SharedString, what: &'static str) -> ElementId {
        ElementId::from((
            ElementId::from((self.id.clone(), part.clone())),
            SharedString::from(what),
        ))
    }

    fn node(&self, node: PaneNode, window: &mut Window, cx: &mut App) -> AnyElement {
        match node {
            PaneNode::Split(split) => self.split(split, window, cx),
            PaneNode::Group(group) => self.group(group, window, cx),
        }
    }

    fn split(&self, split: PaneSplit, window: &mut Window, cx: &mut App) -> AnyElement {
        let PaneSplit {
            id,
            way,
            children,
            fractions,
        } = split;
        let across = way == SplitWay::Across;
        let count = children.len();
        let fractions = Rc::new(fractions);
        let room = self
            .rooms
            .get(&id)
            .map(|bounds| {
                f32::from(if across {
                    bounds.size.width
                } else {
                    bounds.size.height
                })
            })
            .unwrap_or(0.);
        let usable = (room - SEAM * count.saturating_sub(1) as f32).max(0.);
        let least = f32::from(grown_px(PANE_MIN, window));
        let mut row = div()
            .id(self.element(&id, "split"))
            .relative()
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .when(!across, |row| row.flex_col());
        for (index, child) in children.into_iter().enumerate() {
            let mut area = div()
                .relative()
                .min_w_0()
                .min_h_0()
                .overflow_hidden()
                .flex_basis(px(0.));
            // Each pane's share of what the seams leave: the grow of an area that starts from nothing.
            area.style().flex_grow = Some(fractions.get(index).copied().unwrap_or(0.));
            row = row.child(area.child(self.node(child, window, cx)));
            if index + 1 < count {
                row =
                    row.child(self.seam(&id, index, way, &fractions, (usable, least), window, cx));
            }
        }
        let (measured, measured_id) = (Rc::clone(&self.measured), id.clone());
        let (resized, dragged_id) = (self.told.resized.clone(), id.clone());
        row.child(
            canvas(
                move |bounds, _, _| {
                    measured.borrow_mut().splits.insert(measured_id, bounds);
                },
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .on_drag_move::<SeamDragged>(move |event, window, cx| {
            let dragged = event.drag(cx).clone();
            if dragged.split != dragged_id {
                return;
            }
            let bounds = event.bounds;
            let (offset, room) = if across {
                (event.event.position.x - bounds.origin.x, bounds.size.width)
            } else {
                (event.event.position.y - bounds.origin.y, bounds.size.height)
            };
            let usable = f32::from(room) - SEAM * count.saturating_sub(1) as f32;
            if usable <= 0. {
                return;
            }
            // Where the seam's first pane begins: the shares and seams before it. A split the app changed while the
            // seam was held may have lost it.
            let Some(earlier) = fractions.get(..dragged.seam) else {
                return;
            };
            let before: f32 = earlier.iter().sum::<f32>() * usable + SEAM * dragged.seam as f32;
            let wanted = (f32::from(offset) - SEAM / 2. - before) / usable;
            let shares = seam_moved(&fractions, dragged.seam, wanted, usable, least);
            if shares != *fractions
                && let Some(resized) = &resized
            {
                resized(&dragged_id, &shares, window, cx);
            }
        })
        .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn seam(
        &self,
        split: &SharedString,
        index: usize,
        way: SplitWay,
        fractions: &Rc<Vec<f32>>,
        (usable, least): (f32, f32),
        window: &mut Window,
        cx: &mut App,
    ) -> Stateful<Div> {
        let palette = &self.palette;
        let across = way == SplitWay::Across;
        let id = ElementId::from((
            self.element(split, "seam"),
            SharedString::from(index.to_string()),
        ));
        let focus = focus_of(&id, window, cx).tab_stop(true);
        let focused = focus.is_focused(window);
        // How far the seam stands from the split's start, as a share of its room.
        let stands: f32 = fractions[..=index].iter().sum();
        let grip = div()
            .absolute()
            .rounded_full()
            .bg(palette.quiet)
            .map(|grip| {
                if across {
                    grip.w(px(GRIP_THICKNESS)).h(px(GRIP_LENGTH))
                } else {
                    grip.h(px(GRIP_THICKNESS)).w(px(GRIP_LENGTH))
                }
            })
            .invisible()
            .group_hover("pane-seam", |grip| grip.visible())
            .when(focused, |grip| grip.visible());
        let moves = {
            let (split, fractions, resized) = (
                split.clone(),
                Rc::clone(fractions),
                self.told.resized.clone(),
            );
            move |wanted: f32, window: &mut Window, cx: &mut App| {
                let shares = seam_moved(&fractions, index, wanted, usable, least);
                if shares != *fractions
                    && let Some(resized) = &resized
                {
                    resized(&split, &shares, window, cx);
                }
            }
        };
        let (keys, twice, more, less) = (moves.clone(), moves.clone(), moves.clone(), moves);
        let (key_shares, more_shares, less_shares) = (
            Rc::clone(fractions),
            Rc::clone(fractions),
            Rc::clone(fractions),
        );
        let pair = fractions[index] + fractions.get(index + 1).copied().unwrap_or(0.);
        div()
            .id(id)
            .group("pane-seam")
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .map(|seam| {
                if across {
                    seam.w(px(SEAM)).h_full().cursor_col_resize()
                } else {
                    seam.h(px(SEAM)).w_full().cursor_row_resize()
                }
            })
            .role(Role::Splitter)
            .aria_orientation(if across {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            })
            .aria_label(lang::words().pane_seam)
            .aria_numeric_value(f64::from(stands) * WHOLE)
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(WHOLE)
            .track_focus(&focus)
            .keyed_ring(focused, window, cx)
            .child(div().bg(line(palette)).map(|rule| {
                if across {
                    rule.w(px(RULE)).h_full()
                } else {
                    rule.h(px(RULE)).w_full()
                }
            }))
            .child(grip)
            // A press on the seam is the seam's: it starts no drag of what lies under it, and takes the focus itself.
            .on_mouse_down(MouseButton::Left, {
                let focus = focus.clone();
                move |_, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                }
            })
            .on_click(move |event, window, cx| {
                cx.stop_propagation();
                if event.click_count() == 2 {
                    twice(pair / 2., window, cx);
                }
            })
            .on_drag(
                SeamDragged {
                    split: split.clone(),
                    seam: index,
                },
                |dragged, _, _, cx| cx.new(|_| dragged.clone()),
            )
            .on_key_down(move |event, window, cx| {
                let modifiers = event.keystroke.modifiers;
                if modifiers.control || modifiers.alt || modifiers.platform {
                    return;
                }
                let key = event.keystroke.key.as_str();
                if let Some(wanted) =
                    seam_keyed(key, modifiers.shift, way, &key_shares, index, usable)
                {
                    cx.stop_propagation();
                    keys(wanted, window, cx);
                }
            })
            .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                let key = if across { "right" } else { "down" };
                if let Some(wanted) = seam_keyed(key, false, way, &more_shares, index, usable) {
                    more(wanted, window, cx);
                }
            })
            .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                let key = if across { "left" } else { "up" };
                if let Some(wanted) = seam_keyed(key, false, way, &less_shares, index, usable) {
                    less(wanted, window, cx);
                }
            })
    }

    fn group(&self, group: PaneGroup, window: &mut Window, cx: &mut App) -> AnyElement {
        let PaneGroup {
            id,
            tabs,
            active,
            body,
            name,
        } = group;

        let lit = self.focused.as_ref() == Some(&id);
        let count = tabs.len();
        let chosen = active
            .as_ref()
            .and_then(|active| tabs.iter().position(|tab| tab.id == *active))
            .unwrap_or(0);
        // A full row scrolls across; a newly chosen tab is brought into view.
        let scroll = window
            .use_keyed_state(self.element(&id, "scroll"), cx, |_, _| {
                (ScrollHandle::new(), None::<usize>)
            })
            .update(cx, |(scroll, shown), _| {
                if *shown != Some(chosen) && count > 0 {
                    *shown = Some(chosen);
                    if !bring_into_view(scroll, chosen, px(0.), Axis::Horizontal) {
                        scroll.scroll_to_item(chosen);
                    }
                }
                scroll.clone()
            });
        let ids: Vec<ElementId> = tabs
            .iter()
            .map(|tab| ElementId::from((self.element(&id, "tab"), tab.id.clone())))
            .collect();
        let focuses: Rc<Vec<FocusHandle>> = Rc::new(
            ids.iter()
                .enumerate()
                .map(|(index, element)| roving(&focus_of(element, window, cx), index, chosen))
                .collect(),
        );
        let tab_ids: Rc<Vec<SharedString>> =
            Rc::new(tabs.iter().map(|tab| tab.id.clone()).collect());
        let drawn: Vec<AnyElement> = tabs
            .into_iter()
            .enumerate()
            .map(|(index, tab)| {
                self.tab(
                    &id,
                    tab,
                    index,
                    count,
                    index == chosen,
                    lit,
                    &ids[index],
                    &focuses,
                    &tab_ids,
                    window,
                    cx,
                )
            })
            .collect();
        let new_tab = self.told.new_tab.clone();
        let new_in = id.clone();
        // The rest of the row: a double click there opens something new.
        let rest = div()
            .id(self.element(&id, "rest"))
            .flex_1()
            .min_w(grown(TAB_HEIGHT))
            .h(grown(TAB_HEIGHT))
            .when_some(new_tab, |rest, new_tab| {
                rest.on_click(move |event, window, cx| {
                    if event.click_count() == 2 {
                        cx.stop_propagation();
                        new_tab(&new_in, window, cx);
                    }
                })
            });
        let (measured_bar, bar_id) = (Rc::clone(&self.measured), id.clone());
        let bar = div()
            .id(self.element(&id, "bar"))
            .role(Role::TabList)
            .aria_label(name.unwrap_or_else(|| lang::words().tabs.into()))
            .aria_orientation(Orientation::Horizontal)
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .gap(grown(TABS_GAP))
            .p(grown(BAR_PAD))
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&scroll)
            .children(drawn)
            .child(rest);
        // The row measured from outside it: inside, a canvas moves with the row's scroll.
        let bar = div().relative().flex_none().child(bar).child(
            canvas(
                move |bounds, _, _| {
                    measured_bar.borrow_mut().group(&bar_id).bar = bounds;
                },
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0(),
        );
        let (measured, group_id) = (Rc::clone(&self.measured), id.clone());
        let (focus, focus_id) = (self.told.focus.clone(), id.clone());
        div()
            .id(self.element(&id, "group"))
            .relative()
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            // Seen on the way in, so a press anywhere in the group gives it the focus, whatever takes the press.
            .when(!lit, |group| {
                group.when_some(focus, |group, focus| {
                    group.capture_any_mouse_down(move |_, window, cx| {
                        focus(&focus_id, window, cx);
                    })
                })
            })
            .child(
                canvas(
                    move |bounds, _, _| {
                        measured.borrow_mut().group(&group_id).bounds = bounds;
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(bar)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_hidden()
                    .children(body),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn tab(
        &self,
        group: &SharedString,
        tab: PaneTab,
        index: usize,
        count: usize,
        chosen: bool,
        lit: bool,
        id: &ElementId,
        focuses: &Rc<Vec<FocusHandle>>,
        tab_ids: &Rc<Vec<SharedString>>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let palette = self.palette;
        let words = lang::words();
        let PaneTab {
            id: tab_id,
            title,
            icon,
            unsaved,
            alive,
            fixed,
        } = tab;
        self.titles
            .borrow_mut()
            .insert(tab_id.clone(), (title.clone(), icon));
        let focused = focuses[index].is_focused(window);
        let closes = !fixed && self.told.close.is_some();
        let spoken: SharedString = if unsaved {
            format!("{title}, {}", words.unsaved).into()
        } else {
            title.clone()
        };
        let (ground, ink) = match (chosen, lit) {
            (true, true) => (palette.chosen, palette.chosen_ink),
            (true, false) => (palette.well, palette.ink),
            (false, _) => (gpui_kit::transparent_black(), palette.quiet),
        };
        let pick = {
            let (group, focus, pick) = (
                group.clone(),
                self.told.focus.clone(),
                self.told.pick.clone(),
            );
            move |tab: &SharedString, window: &mut Window, cx: &mut App| {
                if let Some(focus) = &focus {
                    focus(&group, window, cx);
                }
                if let Some(pick) = &pick {
                    pick(&group, tab, window, cx);
                }
            }
        };
        let close = {
            let (group, close) = (group.clone(), self.told.close.clone());
            move |tab: &SharedString, window: &mut Window, cx: &mut App| {
                if let Some(close) = &close {
                    close(&group, tab, window, cx);
                }
            }
        };
        // At its end: the × under the pointer, and on the chosen tab while it is saved; else the dot while it is not.
        let end = (closes || unsaved).then(|| {
            let dot = div()
                .absolute()
                .size(grown(UNSAVED_DOT))
                .rounded_full()
                .bg(ink)
                .when(!unsaved, |dot| dot.invisible())
                .when(closes, |dot| {
                    dot.group_hover("pane-tab", |dot| dot.invisible())
                });
            let cross = closes.then(|| {
                let (close, tab_id) = (close.clone(), tab_id.clone());
                div()
                    .id(ElementId::from((id.clone(), "close")))
                    .role(Role::Button)
                    .aria_label(words.close)
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .hover(move |style| style.bg(palette.well))
                    .when(unsaved || !chosen, |cross| cross.invisible())
                    .group_hover("pane-tab", |cross| cross.visible())
                    .child(Icon::new(IconName::Close).xsmall())
                    // The × is pressed, not the tab: no drag begins and the tab is not chosen.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        close(&tab_id, window, cx);
                    })
            });
            div()
                .relative()
                .flex_none()
                .size(grown(END_BOX))
                .flex()
                .items_center()
                .justify_center()
                .child(dot)
                .children(cross)
        });
        let neighbours = Rc::clone(focuses);
        let (on_click, on_key) = (pick.clone(), pick);
        let (clicked_id, keyed_ids) = (tab_id.clone(), Rc::clone(tab_ids));
        let drawn = Tab::new(id.clone())
            .selected(chosen)
            .accessibility_label(spoken)
            .set_position(index + 1, count)
            .track_focus(&focuses[index])
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                on_click(&clicked_id, window, cx);
            })
            .on_key_down(move |event, window, cx| {
                if let Some(to) = stepped(index, neighbours.len(), event, true) {
                    cx.stop_propagation();
                    window.focus(&neighbours[to], cx);
                    on_key(&keyed_ids[to], window, cx);
                }
            })
            .relative()
            .flex()
            .items_center()
            .gap(grown(TAB_GAP))
            .h(grown(TAB_HEIGHT))
            .pl(grown(TAB_PAD))
            .pr(grown(if end.is_some() { TAB_GAP } else { TAB_PAD }))
            .rounded_full()
            .bg(ground)
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(ink)
            .when(!chosen, |tab| {
                tab.cursor_pointer()
                    .hover(move |style| style.text_color(palette.ink).bg(palette.well))
            })
            .keyed_ring(focused, window, cx)
            .children(icon.map(|icon| Icon::new(icon).small()))
            .child(div().flex_none().whitespace_nowrap().child(title.clone()))
            .children(end);
        let carried = Carried {
            panes: self.id.clone(),
            group: group.clone(),
            tab: tab_id.clone(),
            title,
            icon,
            palette,
        };
        let (measured, measured_group, measured_tab) =
            (Rc::clone(&self.measured), group.clone(), tab_id.clone());
        let middle = close;
        let middle_id = tab_id.clone();
        let held = div()
            .id(ElementId::from((id.clone(), "held")))
            .group("pane-tab")
            .relative()
            .flex_none()
            .when(closes, |held| {
                held.on_mouse_down(MouseButton::Middle, move |_, window, cx| {
                    cx.stop_propagation();
                    middle(&middle_id, window, cx);
                })
            })
            .on_drag(carried, |carried, _, _, cx| cx.new(|_| carried.clone()))
            .child(
                canvas(
                    move |bounds, _, _| {
                        measured
                            .borrow_mut()
                            .group(&measured_group)
                            .tabs
                            .push((measured_tab, bounds));
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(
                Alive::new(ElementId::from((id.clone(), "alive")), drawn)
                    .on(alive)
                    .rounded(TAB_HEIGHT / 2.),
            );
        match &self.told.menu {
            Some((items, take)) => {
                let (take, group, tab) = (Rc::clone(take), group.clone(), tab_id.clone());
                ContextMenu::new(
                    ElementId::from((id.clone(), "menu")),
                    held,
                    items(&group, &tab),
                )
                .on_take(move |index, window, cx| take(&group, &tab, index, window, cx))
                .into_any_element()
            }
            None => held.into_any_element(),
        }
    }
}

impl RenderOnce for Panes {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Held {
            measured: Rc::new(RefCell::new(Measured::default())),
            dragging: None,
            landing: None,
        });
        // A drag that ended outside the panes, where no drop took it, leaves no mark.
        if !cx.has_active_drag() && state.read(cx).dragging.is_some() {
            state.update(cx, |held, _| {
                held.dragging = None;
                held.landing = None;
            });
        }
        let measured = Rc::clone(&state.read(cx).measured);
        // The last frame's measure, for a posed drop; this frame measures anew.
        let last = std::mem::take(&mut *measured.borrow_mut());
        let drawing = Drawing {
            id: self.id.clone(),
            focused: self.focused.clone(),
            told: self.told.clone(),
            measured: Rc::clone(&measured),
            rooms: last.splits.clone(),
            palette,
            titles: RefCell::new(HashMap::new()),
        };
        let tree = drawing.node(self.root, window, cx);

        let gap = grown_px(BAR_PAD, window);
        let (mark, posed_card) = match &self.posed {
            Some((tab, drop)) => {
                if last.groups.is_empty() {
                    // Nothing measured yet: the mark comes in the next frame.
                    window.request_animation_frame();
                }
                let bounds = match last.holder(tab) {
                    Some(from) => last.without(&from, tab),
                    None => last.without(&SharedString::default(), tab),
                };
                let mark = mark_of(&bounds, drop, gap).map(|mark| (mark, bounds.root));
                let card = mark.and_then(|(mark, root)| {
                    let (title, icon) = drawing.titles.borrow().get(tab).cloned()?;
                    Some((title, icon, mark, root))
                });
                (mark, card)
            }
            None => {
                let held = state.read(cx);
                let mark = held.landing.as_ref().zip(held.dragging.as_ref()).and_then(
                    |(landing, dragging)| {
                        mark_of(&dragging.bounds, landing, gap)
                            .map(|mark| (mark, dragging.bounds.root))
                    },
                );
                (mark, None)
            }
        };
        let marked = mark.map(|(mark, root)| {
            let thin = mark.size.width <= px(MARK_LINE) || mark.size.height <= px(MARK_LINE);
            div()
                .absolute()
                .left(mark.origin.x - root.origin.x)
                .top(mark.origin.y - root.origin.y)
                .w(mark.size.width)
                .h(mark.size.height)
                .rounded(if thin {
                    px(MARK_LINE)
                } else {
                    grown_px(MARK_CORNER, window)
                })
                .when(thin, |line| line.bg(palette.ink))
                .when(!thin, |area| {
                    area.bg(palette.ink.opacity(MARK_GROUND))
                        .border_1()
                        .border_color(palette.ink.opacity(MARK_EDGE))
                })
        });
        let posed_card = posed_card.map(|(title, icon, mark, root)| {
            div()
                .absolute()
                .left(mark.origin.x - root.origin.x + mark.size.width / 2.)
                .top(mark.origin.y - root.origin.y + mark.size.height / 2.)
                .child(carried_tab(&title, icon, &palette))
        });

        let (root_measured, lifting) = (Rc::clone(&measured), state.clone());
        let (moving, dropping) = (state.clone(), state.clone());
        let (drag_id, drop_id) = (self.id.clone(), self.id.clone());
        let (rule, moved) = (self.told.drop_at.clone(), self.told.moved.clone());
        let (key, focused) = (self.told.key.clone(), self.focused.clone());
        div()
            .id(self.id.clone())
            .relative()
            .size_full()
            .min_w_0()
            .min_h_0()
            .child(tree)
            .child(
                canvas(
                    move |bounds, _, _| root_measured.borrow_mut().root = bounds,
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .children(marked)
            .children(posed_card)
            .when_some(key, |panes, key| {
                panes.capture_key_down(move |event, window, cx| {
                    if key(&event.keystroke, focused.as_ref(), window, cx) {
                        cx.stop_propagation();
                    }
                })
            })
            .on_drag_move::<Carried>(move |event, window, cx| {
                let carried = event.drag(cx).clone();
                if carried.panes != drag_id {
                    return;
                }
                // The panes as they were when the drag began: what it marks does not move them.
                if lifting.read(cx).dragging.is_none() {
                    let bounds = lifting
                        .read(cx)
                        .measured
                        .borrow()
                        .without(&carried.group, &carried.tab);
                    lifting.update(cx, |held, _| {
                        held.dragging = Some(Dragging { bounds });
                    });
                }
                let at = event.event.position;
                let landing = {
                    let held = moving.read(cx);
                    match held.dragging.as_ref().map(|dragging| &dragging.bounds) {
                        Some(bounds) if event.bounds.contains(&at) => match &rule {
                            Some(rule) => rule(bounds, at),
                            None => landing_at(bounds, at),
                        }
                        .filter(|to| !lone_on_its_own_edge(bounds, &carried.group, to)),
                        _ => None,
                    }
                };
                if landing != moving.read(cx).landing {
                    moving.update(cx, |held, _| held.landing = landing);
                    window.refresh();
                }
            })
            .on_drop::<Carried>(move |carried, window, cx| {
                if carried.panes != drop_id {
                    return;
                }
                let landing = dropping.update(cx, |held, _| {
                    held.dragging = None;
                    held.landing.take()
                });
                window.refresh();
                if let (Some(to), Some(moved)) = (landing, &moved) {
                    let change = PaneMove {
                        tab: carried.tab.clone(),
                        from: carried.group.clone(),
                        to,
                    };
                    moved(&change, window, cx);
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, point, px, size};

    use super::{
        Measured, MeasuredGroup, PaneBounds, PaneDrop, PaneGroupBounds, PaneSide, PaneTarget,
        SplitWay, landing_at, lone_on_its_own_edge, mark_of, seam_keyed, seam_moved, side_at,
        tab_index_at,
    };

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<gpui_kit::Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    /// Two groups side by side, 400 × 300 each, their rows 32 high, two tabs in the left one.
    fn two() -> PaneBounds {
        PaneBounds {
            root: rect(0., 0., 800., 300.),
            groups: vec![
                PaneGroupBounds {
                    id: "left".into(),
                    bounds: rect(0., 0., 400., 300.),
                    bar: rect(0., 0., 400., 32.),
                    tabs: vec![rect(4., 4., 100., 24.), rect(106., 4., 100., 24.)],
                },
                PaneGroupBounds {
                    id: "right".into(),
                    bounds: rect(400., 0., 400., 300.),
                    bar: rect(400., 0., 400., 32.),
                    tabs: vec![],
                },
            ],
        }
    }

    #[test]
    fn the_nearest_edge_within_a_quarter_wins_and_the_middle_takes_the_tab_in() {
        let pane = rect(0., 0., 200., 100.);
        assert_eq!(
            side_at(&pane, point(px(10.), px(50.)), 0.25),
            Some(PaneSide::Left)
        );
        assert_eq!(
            side_at(&pane, point(px(190.), px(50.)), 0.25),
            Some(PaneSide::Right)
        );
        assert_eq!(
            side_at(&pane, point(px(100.), px(5.)), 0.25),
            Some(PaneSide::Top)
        );
        assert_eq!(
            side_at(&pane, point(px(100.), px(95.)), 0.25),
            Some(PaneSide::Bottom)
        );
        assert_eq!(
            side_at(&pane, point(px(100.), px(50.)), 0.25),
            Some(PaneSide::Center)
        );
        // In a corner the deeper edge wins: 5 % from the left is nearer than 20 % from the top.
        assert_eq!(
            side_at(&pane, point(px(10.), px(20.)), 0.25),
            Some(PaneSide::Left)
        );
        assert_eq!(side_at(&pane, point(px(300.), px(50.)), 0.25), None);
    }

    #[test]
    fn a_tab_lands_before_the_first_tab_whose_middle_it_has_not_passed() {
        let tabs = [rect(0., 0., 100., 20.), rect(100., 0., 100., 20.)];
        assert_eq!(tab_index_at(&tabs, px(40.)), 0);
        assert_eq!(tab_index_at(&tabs, px(60.)), 1);
        assert_eq!(tab_index_at(&tabs, px(190.)), 2);
        assert_eq!(tab_index_at(&[], px(10.)), 0);
    }

    #[test]
    fn a_row_of_tabs_comes_first_then_the_whole_edge_then_the_group_under_the_pointer() {
        let bounds = two();
        assert_eq!(
            landing_at(&bounds, point(px(140.), px(10.))),
            Some(PaneDrop {
                target: PaneTarget::Group("left".into()),
                side: PaneSide::Center,
                index: Some(1),
            })
        );
        // Within the whole's outer 3 %, with two groups: the whole's edge.
        assert_eq!(
            landing_at(&bounds, point(px(795.), px(150.))),
            Some(PaneDrop {
                target: PaneTarget::Root,
                side: PaneSide::Right,
                index: None,
            })
        );
        assert_eq!(
            landing_at(&bounds, point(px(770.), px(150.))),
            Some(PaneDrop {
                target: PaneTarget::Group("right".into()),
                side: PaneSide::Right,
                index: None,
            })
        );
        assert_eq!(
            landing_at(&bounds, point(px(600.), px(160.))),
            Some(PaneDrop {
                target: PaneTarget::Group("right".into()),
                side: PaneSide::Center,
                index: None,
            })
        );
    }

    #[test]
    fn one_group_alone_has_no_edge_of_the_whole() {
        let mut bounds = two();
        bounds.groups.truncate(1);
        bounds.root = bounds.groups[0].bounds;
        assert_eq!(
            landing_at(&bounds, point(px(2.), px(150.))),
            Some(PaneDrop {
                target: PaneTarget::Group("left".into()),
                side: PaneSide::Left,
                index: None,
            })
        );
    }

    #[test]
    fn an_edge_marks_half_its_group_and_a_row_the_line_between_two_tabs() {
        let bounds = two();
        let edge = PaneDrop {
            target: PaneTarget::Group("right".into()),
            side: PaneSide::Bottom,
            index: None,
        };
        assert_eq!(
            mark_of(&bounds, &edge, px(4.)),
            Some(rect(400., 150., 400., 150.))
        );
        let between = PaneDrop {
            target: PaneTarget::Group("left".into()),
            side: PaneSide::Center,
            index: Some(1),
        };
        let line = mark_of(&bounds, &between, px(4.)).expect("a line");
        assert_eq!(line.origin.x, px(103.));
        assert_eq!(line.size.width, px(2.));
        let last = PaneDrop {
            index: Some(2),
            ..between
        };
        assert_eq!(
            mark_of(&bounds, &last, px(4.)).expect("a line").origin.x,
            px(207.)
        );
    }

    #[test]
    fn a_lone_tab_does_not_split_its_own_group_and_only_its_own_group_loses_it() {
        let mut bounds = two();
        bounds.groups[1].tabs = vec![];
        let edge = PaneDrop {
            target: PaneTarget::Group("right".into()),
            side: PaneSide::Left,
            index: None,
        };
        assert!(lone_on_its_own_edge(&bounds, &"right".into(), &edge));
        assert!(!lone_on_its_own_edge(&bounds, &"left".into(), &edge));
        let into = PaneDrop {
            side: PaneSide::Center,
            ..edge
        };
        assert!(!lone_on_its_own_edge(&bounds, &"right".into(), &into));

        // The same tab id in two groups: only the group it is dragged from loses it.
        let measured = Measured {
            root: bounds.root,
            groups: ["left", "right"]
                .into_iter()
                .map(|id| MeasuredGroup {
                    id: id.into(),
                    tabs: vec![("same".into(), rect(0., 0., 10., 10.))],
                    ..MeasuredGroup::default()
                })
                .collect(),
            ..Measured::default()
        };
        let without = measured.without(&"left".into(), &"same".into());
        assert!(without.groups[0].tabs.is_empty());
        assert_eq!(without.groups[1].tabs.len(), 1);
    }

    #[test]
    fn a_seam_keeps_the_sum_of_its_two_panes_and_their_least() {
        let shares = [0.25, 0.25, 0.5];
        // 800 px: the least of 80 px is a tenth.
        let moved = seam_moved(&shares, 0, 0.4, 800., 80.);
        assert!((moved[0] - 0.4).abs() < 1e-6 && (moved[1] - 0.1).abs() < 1e-6);
        assert!((moved[2] - 0.5).abs() < 1e-6);
        let held = seam_moved(&shares, 1, 0.9, 800., 80.);
        assert!((held[1] - 0.65).abs() < 1e-6 && (held[2] - 0.1).abs() < 1e-6);
        assert_eq!(seam_moved(&shares, 2, 0.1, 800., 80.), shares.to_vec());
    }

    #[test]
    fn the_keys_of_its_way_step_a_seam_and_enter_shares_its_room_evenly() {
        let shares = [0.3, 0.7];
        let step = seam_keyed("right", false, SplitWay::Across, &shares, 0, 800.).expect("a step");
        assert!((step - 0.32).abs() < 1e-6);
        assert_eq!(
            seam_keyed("up", false, SplitWay::Across, &shares, 0, 800.),
            None
        );
        assert_eq!(
            seam_keyed("enter", false, SplitWay::Down, &shares, 0, 800.),
            Some(0.5)
        );
        assert_eq!(
            seam_keyed("end", false, SplitWay::Down, &shares, 0, 800.),
            Some(1.)
        );
    }
}

#[cfg(test)]
mod window_tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Context, IntoElement, ParentElement as _, Render, SharedString,
        Styled as _, TestAppContext, Window, WindowOptions, div, px,
    };

    use super::{PaneGroup, PaneSplit, PaneTab, Panes, SplitWay};
    use crate::testing::Opened as _;

    type Picks = Rc<RefCell<Vec<(SharedString, SharedString)>>>;
    type Keys = Rc<RefCell<Vec<(String, Option<SharedString>)>>>;

    /// Two groups side by side, keeping what the panes tell.
    struct Studio {
        picks: Picks,
        shares: Rc<RefCell<Vec<Vec<f32>>>>,
        keys: Keys,
    }

    impl Render for Studio {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (picks, shares, keys) = (
                Rc::clone(&self.picks),
                Rc::clone(&self.shares),
                Rc::clone(&self.keys),
            );
            let tree = PaneSplit::new(
                "studio",
                SplitWay::Across,
                [
                    PaneGroup::new(
                        "code",
                        [
                            PaneTab::new("main", "main.rs"),
                            PaneTab::new("lib", "lib.rs"),
                        ],
                    ),
                    PaneGroup::new("run", [PaneTab::new("term", "Terminal")]),
                ],
            );
            div().w(px(800.)).h(px(400.)).child(
                Panes::new("panes", tree)
                    .focused("code")
                    .on_pick(move |group, tab, _, _| {
                        picks.borrow_mut().push((group.clone(), tab.clone()));
                    })
                    .on_resize(move |_, given, _, _| shares.borrow_mut().push(given.to_vec()))
                    .on_key(move |keystroke, group, _, _| {
                        keys.borrow_mut()
                            .push((keystroke.key.clone(), group.cloned()));
                        keystroke.modifiers.platform && keystroke.key == "w"
                    }),
            )
        }
    }

    #[gpui_kit::test]
    fn a_row_is_one_stop_whose_arrows_choose_and_a_seam_moves_by_its_keys(cx: &mut TestAppContext) {
        let picks = Picks::default();
        let shares = Rc::new(RefCell::new(Vec::new()));
        let keys = Keys::default();
        let (kept_picks, kept_shares, kept_keys) =
            (Rc::clone(&picks), Rc::clone(&shares), Rc::clone(&keys));
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::parts::words_at_own_size(cx);
                crate::theme::install(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| Studio {
                        picks: kept_picks,
                        shares: kept_shares,
                        keys: kept_keys,
                    })
                })
            })
            .opened(cx)
            .0;
        let next = |cx: &mut TestAppContext| {
            cx.update_window(window, |_, window, cx| {
                window.draw(cx).clear(cx);
                window.focus_next(cx);
            })
            .unwrap();
            cx.run_until_parked();
        };
        // The first row's chosen tab; → chooses the tab beside it.
        next(cx);
        cx.simulate_keystrokes(window, "right");
        assert_eq!(*picks.borrow(), vec![("code".into(), "lib".into())]);
        // The row was one stop: the next is the seam, whose → widens the first pane.
        next(cx);
        cx.simulate_keystrokes(window, "right");
        {
            let shares = shares.borrow();
            assert_eq!(shares.len(), 1, "the seam reports once: {shares:?}");
            assert!(shares[0][0] > 0.5 && (shares[0][0] + shares[0][1] - 1.).abs() < 1e-5);
        }
        // Every key is told to the app first, with the group that holds the focus; one it uses stops there.
        cx.simulate_keystrokes(window, "cmd-w");
        let keys = keys.borrow();
        assert!(
            keys.iter()
                .any(|(key, group)| key == "w" && group.as_deref() == Some("code"))
        );
        assert!(keys.iter().any(|(key, _)| key == "right"));
    }
}
