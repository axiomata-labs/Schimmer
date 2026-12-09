//! A network of what belongs together — the people, places and topics someone knows, the notes of a wiki and their
//! links: each node a dot coloured by its group and named beside it, the edges quiet lines between them, laid out by
//! a force layout that pulls what is tied together near and pushes the rest apart, round one node in the middle. The
//! app gives plain nodes and edges ([`NetworkNode`], [`NetworkEdge`]); the part lays them out itself, the same way
//! every time, on a [`Plane`] that zooms and moves. It opens fitted to its room; F fits it again. Zoomed far out only
//! the names that matter stand: the middle, the chosen node and what it ties to, the nodes with many ties. A few dots
//! glow softly now and then — not under reduced motion. A node is chosen by a click, by Tab through the nodes (from
//! the middle outward) or by the arrows (to the nearest node that way), opened by a double click or Enter; Esc lets
//! go of it. With ⇧ the arrows move the plane, + and − zoom it, and Space held lets the pointer drag it: Space is the
//! plane's, so a node opens by Enter alone. The layout is made on the window's thread when the nodes or edges change:
//! for a few hundred nodes at once; a few thousand take a noticeable moment.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::f32::consts::PI;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::graph::{fitted, revealed};
use super::{Plane, PlaneView, focus_of, grown_px};
use crate::ring::KeyedRing as _;
use crate::shell::{Palette, hold_still};

/// How long an edge would like to be, in the plane's units (a pixel at its own size).
const SPACING: f32 = 120.;
/// How strongly every node is pulled to the middle, of its distance: what ties to nothing stays near.
const GRAVITY: f32 = 0.04;
/// How many steps the layout takes at most and at least, and the work it may do — steps times nodes squared — so a
/// large network is laid out in as long as a small one.
const STEPS_MOST: usize = 300;
const STEPS_LEAST: usize = 20;
const WORK: usize = 300 * 150 * 150;
/// How far a node may move in the last steps, of the first: the layout settles rather than stops.
const COOLEST: f32 = 0.02;
/// The angle between two nodes laid down one after the other at the start: the golden angle, so none lies on another.
const GOLDEN_ANGLE: f32 = 2.399_963;
/// The nearest two nodes are taken to be, so two on one spot push each other apart without dividing by nothing.
const NEAREST: f32 = 0.01;
/// A dot's radius, how much it grows for each tie up to how many, and the middle's, in the plane's units.
const DOT: f32 = 5.;
const DOT_GROWTH: f32 = 0.7;
const DOT_TIES: usize = 8;
const MIDDLE_DOT: f32 = 11.;
/// A name: its size, the room between it and its dot, its widest, in the plane's units; how wide a letter is taken
/// to be, of the size, to leave room for the names round the network.
const LABEL_SIZE: f32 = 12.;
/// The least room a dot takes for a click, its half, px: a dot far zoomed out is still hit.
const HIT_HALF: f32 = 8.;
/// How much a node beside the arrow's way counts against it, of its distance along it.
const ASIDE: f32 = 2.;
/// Spreads node ids over a glow's length and its start (Knuth's multiplicative hash), and how finely a start is told.
const SPREAD: u64 = 2_654_435_761;
const SPREAD_START: u64 = 40_503;
const STARTS: u64 = 1_000;
const LABEL_GAP: f32 = 6.;
const LABEL_WIDEST: f32 = 180.;
const LETTER: f32 = 0.6;
/// Below this zoom only the names that matter stand; a node with this many ties is one of them.
const LABELS_FROM: f32 = 0.7;
const MANY_TIES: usize = 3;
/// How strongly a name and an edge show, of the ink; how strongly what no longer holds shows, of that.
const LABEL_INK: f32 = 0.8;
const EDGE_INK: f32 = 0.3;
const FADED: f32 = 0.4;
/// An edge's width, and a faded edge's dash and gap, in the plane's units.
const EDGE_WIDTH: f32 = 1.;
const DASH: f32 = 4.;
const DASH_GAP: f32 = 4.;
/// The ring round the chosen dot, and the room between it and the dot, px: a drawing's, not the words'.
const CHOSEN_EDGE: f32 = 2.;
const CHOSEN_GAP: f32 = 2.;
/// The room round the whole network, in the plane's units.
const MARGIN: f32 = 40.;
/// The glow: one dot of every this many glows, its halo this many times the dot, at most this strong; a glow lasts
/// between the shortest and the longest, in milliseconds, and shows for this part of it.
const GLOW_EVERY: usize = 3;
const HALO: f32 = 3.;
const GLOW_MOST: f32 = 0.45;
const GLOW_SHORTEST: u64 = 5_000;
const GLOW_LONGEST: u64 = 11_000;
const GLOW_SHOWS: f32 = 0.3;

actions!(schimmer_network, [NextDot, DotBefore]);

/// The key context the network's Tab and ⇧Tab are bound in: deeper than the window's, so they come first.
const CONTEXT: &str = "NetworkView";

/// Marks that the network's keys are bound.
struct Bound;

impl Global for Bound {}

/// Binds Tab and ⇧Tab to go through the nodes, once for the app, as the graph does ([`super::GraphView`]).
fn bind_keys(cx: &mut App) {
    if !cx.has_global::<Bound>() {
        cx.set_global(Bound);
        cx.bind_keys([
            KeyBinding::new("tab", NextDot, Some(CONTEXT)),
            KeyBinding::new("shift-tab", DotBefore, Some(CONTEXT)),
        ]);
    }
}

/// A node of the network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkNode {
    /// What edges and the app call it. A second node with the same id is left out.
    pub id: u64,
    /// Its name, beside its dot.
    pub label: SharedString,
    /// Its group, which colours its dot: the palette's series of that number ([`Palette::series`]).
    pub group: usize,
    /// What a screen reader says after its name ("Person, sister").
    pub about: Option<SharedString>,
    /// The node in the middle, which stays there; the first such is.
    pub middle: bool,
    /// Faint: what no longer holds.
    pub faded: bool,
}

impl NetworkNode {
    /// A node `id` named `label`, of group 0.
    pub fn new(id: u64, label: impl Into<SharedString>) -> Self {
        Self {
            id,
            label: label.into(),
            group: 0,
            about: None,
            middle: false,
            faded: false,
        }
    }

    /// Of group `group`.
    pub fn group(mut self, group: usize) -> Self {
        self.group = group;
        self
    }

    /// What a screen reader says after its name.
    pub fn about(mut self, about: impl Into<SharedString>) -> Self {
        self.about = Some(about.into());
        self
    }

    /// In the middle.
    pub fn middle(mut self) -> Self {
        self.middle = true;
        self
    }

    /// Faint.
    pub fn faded(mut self) -> Self {
        self.faded = true;
        self
    }
}

/// An edge between two nodes; it has no way, and two between the same nodes are drawn as one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkEdge {
    pub from: u64,
    pub to: u64,
    /// Faint and dashed: a tie that no longer holds. One of two between the same nodes that holds wins.
    pub faded: bool,
}

impl NetworkEdge {
    /// An edge between `from` and `to`.
    pub fn new(from: u64, to: u64) -> Self {
        Self {
            from,
            to,
            faded: false,
        }
    }

    /// Faint and dashed.
    pub fn faded(mut self) -> Self {
        self.faded = true;
        self
    }
}

type Chose = Rc<dyn Fn(Option<u64>, &mut Window, &mut App)>;
type Opened = Rc<dyn Fn(u64, &mut Window, &mut App)>;

/// A network of nodes and the edges between them, laid out round its middle on a plane.
#[derive(IntoElement)]
pub struct NetworkView {
    id: ElementId,
    name: SharedString,
    nodes: Arc<[NetworkNode]>,
    edges: Arc<[NetworkEdge]>,
    chosen: Option<u64>,
    on_choose: Option<Chose>,
    on_open: Option<Opened>,
}

impl NetworkView {
    /// A network named `name` for a screen reader ("What Lirvel knows"), of `nodes` and `edges`. It is laid out again
    /// only when they change: the same `Arc`s given again cost nothing, new ones alike a comparison.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        nodes: impl Into<Arc<[NetworkNode]>>,
        edges: impl Into<Arc<[NetworkEdge]>>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            nodes: nodes.into(),
            edges: edges.into(),
            chosen: None,
            on_choose: None,
            on_open: None,
        }
    }

    /// The chosen node. A node chosen anew by the app is brought into sight.
    pub fn chosen(mut self, chosen: Option<u64>) -> Self {
        self.chosen = chosen;
        self
    }

    /// Called with the node a click or a key chose, or none when Esc let go of it; the app answers with
    /// [`NetworkView::chosen`]. Without it, the network keeps its choice itself.
    pub fn on_choose(
        mut self,
        chose: impl Fn(Option<u64>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_choose = Some(Rc::new(chose));
        self
    }

    /// Called with the node a double click or Enter opened.
    pub fn on_open(mut self, opened: impl Fn(u64, &mut Window, &mut App) + 'static) -> Self {
        self.on_open = Some(Rc::new(opened));
        self
    }
}

/// Where the nodes stand, in the plane's units.
#[derive(Debug, Default)]
struct Layout {
    /// Each node's middle, by its index among the nodes given; none for a node whose id came before.
    places: Vec<Option<Point<f32>>>,
    /// The index of each id.
    index_of: HashMap<u64, usize>,
    /// The edges between nodes laid out, once each: the two nodes' indices and whether it is faded.
    ties: Vec<(usize, usize, bool)>,
    /// What each node is tied to.
    tied: Vec<Vec<usize>>,
    /// The nodes in the order Tab goes through them: the middle first, then outward.
    order: Vec<usize>,
    /// The whole network's size, its margin and the room of its names round it.
    size: Size<f32>,
    /// How large the words are, of their own size: the names grow with them.
    words: f32,
}

impl Layout {
    /// A dot's radius: the larger, the more it is tied to.
    fn radius(&self, at: usize, nodes: &[NetworkNode]) -> f32 {
        if nodes[at].middle && self.order.first() == Some(&at) {
            MIDDLE_DOT
        } else {
            DOT + DOT_GROWTH * self.tied[at].len().min(DOT_TIES) as f32
        }
    }

    /// The node a key goes to from `from`: Tab and ⇧Tab along [`Layout::order`] (`None` past its ends, so the focus
    /// goes on), Home to the middle and End to the farthest, an arrow to the nearest node that way (staying where
    /// none is). With none chosen, every key but ⇧Tab begins at the middle.
    fn stepped(&self, from: Option<usize>, key: &str) -> Option<usize> {
        let (first, last) = (self.order.first().copied()?, self.order.last().copied()?);
        let Some(from) = from.filter(|at| self.places.get(*at).copied().flatten().is_some()) else {
            return Some(if key == "backtab" { last } else { first });
        };
        let rank = self.order.iter().position(|at| *at == from)?;
        match key {
            "tab" => self.order.get(rank + 1).copied(),
            "backtab" => rank.checked_sub(1).map(|rank| self.order[rank]),
            "home" => Some(first),
            "end" => Some(last),
            "left" | "right" | "up" | "down" => {
                let here = self.places[from]?;
                let way = |to: Point<f32>| {
                    let (dx, dy) = (to.x - here.x, to.y - here.y);
                    // Along the arrow, and how far beside it.
                    let (along, beside) = match key {
                        "left" => (-dx, dy),
                        "right" => (dx, dy),
                        "up" => (-dy, dx),
                        _ => (dy, dx),
                    };
                    (along > 0. && beside.abs() <= along).then(|| along + ASIDE * beside.abs())
                };
                let nearest = self
                    .order
                    .iter()
                    .filter(|at| **at != from)
                    .filter_map(|at| Some((*at, way(self.places[*at]?)?)))
                    .min_by(|one, other| one.1.total_cmp(&other.1));
                Some(nearest.map_or(from, |(at, _)| at))
            }
            _ => Some(from),
        }
    }
}

/// How wide a name is taken to be, in the plane's units: a guess from its letters, so the layout needs no window.
fn label_width(label: &str, words: f32) -> f32 {
    (label.chars().count() as f32 * LABEL_SIZE * LETTER).min(LABEL_WIDEST) * words
}

/// Lays `nodes` and `edges` out: a force layout (Fruchterman and Reingold) that starts from a spiral round the
/// middle, in the order of how far each node is from it by its ties, so it comes out the same every time.
fn layout(nodes: &[NetworkNode], edges: &[NetworkEdge], words: f32) -> Layout {
    let mut index_of = HashMap::new();
    let mut kept = Vec::new();
    for (at, node) in nodes.iter().enumerate() {
        if let std::collections::hash_map::Entry::Vacant(entry) = index_of.entry(node.id) {
            entry.insert(at);
            kept.push(at);
        }
    }
    let mut tied = vec![Vec::new(); nodes.len()];
    let mut ties: Vec<(usize, usize, bool)> = Vec::new();
    let mut tie_of: HashMap<(usize, usize), usize> = HashMap::new();
    for edge in edges {
        let (Some(&from), Some(&to)) = (index_of.get(&edge.from), index_of.get(&edge.to)) else {
            continue;
        };
        if from == to {
            continue;
        }
        let pair = (from.min(to), from.max(to));
        if let Some(&tie) = tie_of.get(&pair) {
            ties[tie].2 &= edge.faded;
            continue;
        }
        tie_of.insert(pair, ties.len());
        ties.push((pair.0, pair.1, edge.faded));
        tied[pair.0].push(pair.1);
        tied[pair.1].push(pair.0);
    }

    // How far each node is from the middle by its ties; what is not tied to it comes after, in the order given.
    let middle = kept.iter().copied().find(|at| nodes[*at].middle);
    let mut hops: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut by_hops = Vec::new();
    if let Some(middle) = middle {
        hops[middle] = Some(0);
        let mut waiting = VecDeque::from([middle]);
        while let Some(at) = waiting.pop_front() {
            by_hops.push(at);
            for &next in &tied[at] {
                if hops[next].is_none() {
                    hops[next] = hops[at].map(|hops| hops + 1);
                    waiting.push_back(next);
                }
            }
        }
    }
    by_hops.extend(kept.iter().copied().filter(|at| hops[*at].is_none()));

    let mut at = vec![[0_f32; 2]; nodes.len()];
    for (turn, &node) in by_hops.iter().enumerate() {
        if Some(node) == middle {
            continue;
        }
        let (radius, angle) = (SPACING * (turn as f32).sqrt(), turn as f32 * GOLDEN_ANGLE);
        at[node] = [radius * angle.cos(), radius * angle.sin()];
    }
    let count = kept.len();
    let steps = (WORK / (count * count).max(1)).clamp(STEPS_LEAST, STEPS_MOST);
    for step in 0..steps {
        let heat = SPACING * (1. - step as f32 / steps as f32).max(COOLEST);
        let mut moved = vec![[0_f32; 2]; nodes.len()];
        for (rank, &one) in kept.iter().enumerate() {
            for &other in &kept[rank + 1..] {
                let (dx, dy) = (at[one][0] - at[other][0], at[one][1] - at[other][1]);
                let distance = dx.hypot(dy).max(NEAREST);
                let push = SPACING * SPACING / distance / distance;
                moved[one][0] += dx * push;
                moved[one][1] += dy * push;
                moved[other][0] -= dx * push;
                moved[other][1] -= dy * push;
            }
        }
        for &(one, other, _) in &ties {
            let (dx, dy) = (at[one][0] - at[other][0], at[one][1] - at[other][1]);
            let pull = dx.hypot(dy) / SPACING;
            moved[one][0] -= dx * pull;
            moved[one][1] -= dy * pull;
            moved[other][0] += dx * pull;
            moved[other][1] += dy * pull;
        }
        for &node in &kept {
            if Some(node) == middle {
                continue;
            }
            let pulled = [
                moved[node][0] - at[node][0] * GRAVITY * SPACING,
                moved[node][1] - at[node][1] * GRAVITY * SPACING,
            ];
            let length = pulled[0].hypot(pulled[1]);
            if length > 0. {
                let by = length.min(heat) / length;
                at[node][0] += pulled[0] * by;
                at[node][1] += pulled[1] * by;
            }
        }
    }

    // Moved so the network with its names begins at the margin.
    let mut order = by_hops;
    let from_middle = |node: usize| at[node][0].hypot(at[node][1]);
    if middle.is_none() {
        order.sort_by(|one, other| from_middle(*one).total_cmp(&from_middle(*other)));
    }
    let mut layout = Layout {
        places: vec![None; nodes.len()],
        index_of,
        ties,
        tied,
        order,
        size: Size::default(),
        words,
    };
    let (mut least, mut most) = ([f32::MAX; 2], [f32::MIN; 2]);
    for &node in &kept {
        let radius = layout.radius(node, nodes);
        least[0] = least[0].min(at[node][0] - radius);
        least[1] = least[1].min(at[node][1] - radius);
        let label = LABEL_GAP * words + label_width(&nodes[node].label, words);
        most[0] = most[0].max(at[node][0] + radius + label);
        most[1] = most[1].max(at[node][1] + radius.max(LABEL_SIZE * words));
    }
    if kept.is_empty() {
        return layout;
    }
    for &node in &kept {
        layout.places[node] = Some(point(
            at[node][0] - least[0] + MARGIN,
            at[node][1] - least[1] + MARGIN,
        ));
    }
    layout.size = size(
        most[0] - least[0] + 2. * MARGIN,
        most[1] - least[1] + 2. * MARGIN,
    );
    layout
}

/// How strongly a glow shows at `delta` (0–1) of it, begun `phase` (0–1) late: dark most of the time, a soft swell
/// in [`GLOW_SHOWS`] of it.
fn glow(delta: f32, phase: f32) -> f32 {
    let at = (delta + phase).fract();
    if at >= GLOW_SHOWS {
        return 0.;
    }
    (at / GLOW_SHOWS * PI).sin().powi(2)
}

/// The network's own state: the view it was last seen through and the one it gave the plane, the room it has,
/// whether it was fitted, the choice the app gave last and one asked for since, its layout.
#[derive(Default)]
struct Held {
    view: Cell<PlaneView>,
    given: Cell<Option<PlaneView>>,
    turn: Cell<u64>,
    room: Cell<Size<Pixels>>,
    fitted: Cell<Option<(Size<Pixels>, Size<f32>)>>,
    moved: Cell<bool>,
    seen: Cell<Option<Option<u64>>>,
    asked: Cell<Option<Option<u64>>>,
    laid: RefCell<Option<Laid>>,
}

/// A layout and what it was made of.
struct Laid {
    nodes: Arc<[NetworkNode]>,
    edges: Arc<[NetworkEdge]>,
    words: f32,
    layout: Rc<Layout>,
}

impl Held {
    /// The chosen node: the one asked for, until the app answers.
    fn chosen(&self) -> Option<u64> {
        self.asked.get().unwrap_or(self.seen.get().flatten())
    }

    /// Gives the plane `view`.
    fn give(&self, view: PlaneView) {
        self.view.set(view);
        self.given.set(Some(view));
        self.turn.set(self.turn.get() + 1);
    }

    /// Shows the node standing at `place` with radius `radius` if it is not in sight.
    fn reveal(&self, place: Point<f32>, radius: f32) {
        let around = Bounds {
            origin: point(place.x - radius, place.y - radius),
            size: size(2. * radius, 2. * radius),
        };
        let view = revealed(self.view.get(), self.room.get(), around);
        if view != self.view.get() {
            self.give(view);
            self.moved.set(true);
        }
    }
}

/// What a node is drawn with.
struct Drawn {
    nodes: Arc<[NetworkNode]>,
    layout: Rc<Layout>,
    palette: Palette,
    chosen: Option<usize>,
    focused: bool,
    still: bool,
    focus: FocusHandle,
    choose: Chose,
    on_open: Option<Opened>,
}

impl Drawn {
    /// Whether node `at`'s name stands, seen through `view`.
    fn named(&self, at: usize, view: PlaneView) -> bool {
        let chosen = self.chosen == Some(at);
        let beside_chosen = self
            .chosen
            .is_some_and(|chosen| self.layout.tied[chosen].contains(&at));
        view.zoom >= LABELS_FROM
            || self.nodes[at].middle
            || chosen
            || beside_chosen
            || self.layout.tied[at].len() >= MANY_TIES
    }

    /// Node `at`, its dot's middle at `middle` on the screen.
    fn node(
        self: &Rc<Self>,
        at: usize,
        middle: Point<Pixels>,
        view: PlaneView,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let node = &self.nodes[at];
        let palette = &self.palette;
        let chosen = self.chosen == Some(at);
        let radius = view.scale(self.layout.radius(at, &self.nodes));
        let hit = radius.max(px(HIT_HALF));
        let faint = if node.faded { FADED } else { 1. };
        let colour = palette.series(node.group).opacity(faint);
        let spoken: SharedString = match &node.about {
            Some(about) if !about.is_empty() => format!("{}, {about}", node.label).into(),
            _ => node.label.clone(),
        };
        let glows = !self.still && !node.faded && at.is_multiple_of(GLOW_EVERY);
        let halo = glows.then(|| {
            // Each glows at its own pace, from its own moment: never two at once by rule.
            let span =
                GLOW_SHORTEST + (node.id.wrapping_mul(SPREAD) % (GLOW_LONGEST - GLOW_SHORTEST));
            let phase = (node.id.wrapping_mul(SPREAD_START) % STARTS) as f32 / STARTS as f32;
            div()
                .absolute()
                .left(radius - radius * HALO)
                .top(radius - radius * HALO)
                .size(radius * 2. * HALO)
                .rounded_full()
                .bg(palette.series(node.group).opacity(GLOW_MOST))
                .opacity(0.)
                .with_animation(
                    ("network-glow", node.id as usize),
                    Animation::new(Duration::from_millis(span)).repeat(),
                    move |halo, delta| halo.opacity(glow(delta, phase)),
                )
        });
        let dot = div()
            .relative()
            .flex_none()
            .size(radius * 2.)
            .children(halo)
            .child(div().absolute().inset_0().rounded_full().bg(colour))
            // The chosen dot wears a ring a little outside it, so its own colour stays.
            .when(chosen, |dot| {
                dot.child(
                    div()
                        .absolute()
                        .left(-px(CHOSEN_GAP + CHOSEN_EDGE))
                        .top(-px(CHOSEN_GAP + CHOSEN_EDGE))
                        .size(radius * 2. + px(2. * (CHOSEN_GAP + CHOSEN_EDGE)))
                        .rounded_full()
                        .border(px(CHOSEN_EDGE))
                        .border_color(palette.ink),
                )
            });
        let label = self.named(at, view).then(|| {
            let ink = if chosen || node.middle {
                palette.ink
            } else {
                palette.ink.opacity(LABEL_INK)
            };
            div()
                .flex_none()
                .max_w(view.scale(LABEL_WIDEST * self.layout.words))
                .truncate()
                .whitespace_nowrap()
                .text_size(view.scale(LABEL_SIZE * self.layout.words))
                .when(chosen || node.middle, |label| {
                    label.font_weight(FontWeight::SEMIBOLD)
                })
                .text_color(ink.opacity(faint))
                .child(node.label.clone())
        });
        let pressed = self.clone();
        let id = node.id;
        div()
            .id(at)
            .absolute()
            .left(middle.x - hit)
            .top(middle.y - hit)
            .h(hit * 2.)
            .pl(hit - radius)
            .flex()
            .items_center()
            .gap(view.scale(LABEL_GAP * self.layout.words))
            .role(Role::ListItem)
            .aria_label(spoken)
            .aria_selected(chosen)
            .when(chosen, |node| node.aria_active_descendant())
            .keyed_ring(self.focused && chosen, window, cx)
            .cursor_pointer()
            // A press on a node is the network's: it moves no window and draws no frame on the plane.
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                hold_still(cx);
                cx.stop_propagation();
                window.focus(&pressed.focus, cx);
                (pressed.choose)(Some(id), window, cx);
                if event.click_count == 2
                    && let Some(open) = &pressed.on_open
                {
                    open(id, window, cx);
                }
            })
            .child(dot)
            .children(label)
            .into_any_element()
    }
}

/// Paints the ties of `layout` seen through `view`, from `origin` on the screen; those of `chosen` stronger.
fn paint_ties(
    layout: &Layout,
    view: PlaneView,
    origin: Point<Pixels>,
    chosen: Option<usize>,
    palette: &Palette,
    window: &mut Window,
) {
    let seen = |at: Point<f32>| origin + view.to_screen(at);
    for &(one, other, faded) in &layout.ties {
        let (Some(from), Some(to)) = (layout.places[one], layout.places[other]) else {
            continue;
        };
        let near_chosen = chosen == Some(one) || chosen == Some(other);
        let ink = if near_chosen { 1. } else { EDGE_INK };
        let colour = palette.ink.opacity(ink * if faded { FADED } else { 1. });
        let mut line = PathBuilder::stroke(view.scale(EDGE_WIDTH).max(px(EDGE_WIDTH)));
        if faded {
            line = line.dash_array(&[view.scale(DASH), view.scale(DASH_GAP)]);
        }
        line.move_to(seen(from));
        line.line_to(seen(to));
        if let Ok(path) = line.build() {
            window.paint_path(path, colour);
        }
    }
}

impl RenderOnce for NetworkView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let held = window
            .use_keyed_state((self.id.clone(), "network"), cx, |_, _| {
                Rc::new(Held::default())
            })
            .read(cx)
            .clone();
        let focus = focus_of(&self.id, window, cx);
        bind_keys(cx);

        let words = f32::from(grown_px(1., window));
        let kept = held.laid.borrow().as_ref().and_then(|laid| {
            let same_nodes = Arc::ptr_eq(&laid.nodes, &self.nodes) || laid.nodes == self.nodes;
            let same_edges = Arc::ptr_eq(&laid.edges, &self.edges) || laid.edges == self.edges;
            (same_nodes && same_edges && laid.words == words).then(|| laid.layout.clone())
        });
        let layout = kept.unwrap_or_else(|| {
            let layout = Rc::new(layout(&self.nodes, &self.edges, words));
            // Another network — searched, its past shown — stands elsewhere: it is fitted anew, as at the start.
            if held.laid.borrow().is_some() {
                held.moved.set(false);
                held.fitted.set(None);
            }
            *held.laid.borrow_mut() = Some(Laid {
                nodes: self.nodes.clone(),
                edges: self.edges.clone(),
                words,
                layout: layout.clone(),
            });
            layout
        });
        let spot_of = |id: Option<u64>| {
            let at = *layout.index_of.get(&id?)?;
            Some((layout.places[at]?, layout.radius(at, &self.nodes)))
        };

        // The app's choice wins over one asked for before it answered; one it made itself is brought into sight.
        if held.seen.get() != Some(self.chosen) {
            let first = held.seen.get().is_none();
            let told = held.asked.get() == Some(self.chosen);
            held.seen.set(Some(self.chosen));
            held.asked.set(None);
            if let Some((place, radius)) = spot_of(self.chosen).filter(|_| !first && !told) {
                held.reveal(place, radius);
            }
        }
        let chosen = held
            .chosen()
            .and_then(|id| layout.index_of.get(&id).copied());
        if self.on_choose.is_some() {
            held.asked.set(None);
        }
        let focused = focus.is_focused(window);

        let choose: Chose = {
            let (held, told) = (held.clone(), self.on_choose.clone());
            Rc::new(move |id, window, cx| {
                if held.chosen() != id {
                    held.asked.set(Some(id));
                    if let Some(told) = &told {
                        told(id, window, cx);
                    }
                }
                window.refresh();
            })
        };
        let drawn = Rc::new(Drawn {
            nodes: self.nodes.clone(),
            layout: layout.clone(),
            palette,
            chosen,
            focused,
            still: cx.reduce_motion(),
            focus: focus.clone(),
            choose: choose.clone(),
            on_open: self.on_open.clone(),
        });

        // A key that chose a node brings it into sight.
        let go = {
            let (held, layout, choose) = (held.clone(), layout.clone(), choose.clone());
            let nodes = self.nodes.clone();
            move |next: usize, window: &mut Window, cx: &mut App| {
                if let Some(place) = layout.places[next] {
                    held.reveal(place, layout.radius(next, &nodes));
                }
                choose(Some(nodes[next].id), window, cx);
            }
        };
        let tabbed = |key: &'static str| {
            let (held, layout, focus, go) =
                (held.clone(), layout.clone(), focus.clone(), go.clone());
            move |window: &mut Window, cx: &mut App| {
                let current = held
                    .chosen()
                    .and_then(|id| layout.index_of.get(&id).copied());
                let next = focus
                    .is_focused(window)
                    .then(|| layout.stepped(current, key))
                    .flatten();
                match next {
                    Some(next) => go(next, window, cx),
                    None => cx.propagate(),
                }
            }
        };
        let (onward, back) = (tabbed("tab"), tabbed("backtab"));
        let keys = {
            let (held, layout, focus, open) =
                (held.clone(), layout.clone(), focus.clone(), self.on_open);
            let (nodes, choose) = (self.nodes.clone(), choose.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let modifiers = event.keystroke.modifiers;
                if !focus.is_focused(window) {
                    return;
                }
                if modifiers.platform || modifiers.control || modifiers.alt || modifiers.shift {
                    return;
                }
                let current = held
                    .chosen()
                    .and_then(|id| layout.index_of.get(&id).copied());
                match event.keystroke.key.as_str() {
                    key @ ("left" | "right" | "up" | "down" | "home" | "end") => {
                        cx.stop_propagation();
                        if let Some(next) = layout.stepped(current, key) {
                            go(next, window, cx);
                        }
                    }
                    "enter" => {
                        if let (Some(at), Some(open)) = (current, &open) {
                            cx.stop_propagation();
                            open(nodes[at].id, window, cx);
                        }
                    }
                    "f" => {
                        cx.stop_propagation();
                        held.moved.set(false);
                        held.fitted.set(None);
                        window.refresh();
                    }
                    "escape" if current.is_some() => {
                        cx.stop_propagation();
                        choose(None, window, cx);
                    }
                    _ => {}
                }
            }
        };

        // Fitted to its room once drawn, and again while the room or the network changes, until hands or keys move
        // it; a node chosen from the start is brought into sight.
        let measured = (held.clone(), layout.size, spot_of(held.chosen()));
        let room = canvas(
            move |bounds, window, _| {
                let (held, size, chosen) = measured;
                held.room.set(bounds.size);
                let roomy = bounds.size.width > px(0.) && bounds.size.height > px(0.);
                let fresh = held.fitted.get() != Some((bounds.size, size));
                if roomy && size.width > 0. && fresh && !held.moved.get() {
                    held.fitted.set(Some((bounds.size, size)));
                    held.give(fitted(size, bounds.size));
                    if let Some((place, radius)) = chosen {
                        held.reveal(place, radius);
                    }
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let viewed = held.clone();
        let content = drawn.clone();
        let name = self.name.clone();
        let mut plane = Plane::new(self.id.clone(), self.name, move |view, window, cx| {
            let ties = content.clone();
            div()
                .id("nodes")
                .size_full()
                .role(Role::List)
                .aria_label(name)
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            paint_ties(
                                &ties.layout,
                                view,
                                bounds.origin,
                                ties.chosen,
                                &ties.palette,
                                window,
                            );
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                // The chosen node is drawn last: no name beside it lies over it or takes its click.
                .children(
                    content
                        .layout
                        .order
                        .iter()
                        .filter(|at| Some(**at) != content.chosen)
                        .chain(content.chosen.as_ref())
                        .map(|&at| {
                            let place = content.layout.places[at].unwrap_or_default();
                            content.node(at, view.to_screen(place), view, window, cx)
                        }),
                )
                .into_any_element()
        })
        .zooms(super::graph::ZOOM_LEAST, super::graph::ZOOM_MOST)
        .focus(focus.clone())
        .on_view(move |view, _, _| {
            viewed.view.set(view);
            viewed.moved.set(true);
        });
        if let Some(view) = held.given.get() {
            plane = plane.view(view).view_turn(held.turn.get());
        }
        div()
            .relative()
            .size_full()
            .key_context(CONTEXT)
            .on_action(move |_: &NextDot, window, cx| onward(window, cx))
            .on_action(move |_: &DotBefore, window, cx| back(window, cx))
            .capture_key_down(keys)
            .child(room)
            .child(plane)
    }
}

#[cfg(test)]
mod tests {
    use super::{GLOW_SHOWS, NetworkEdge, NetworkNode, SPACING, glow, layout};

    fn star() -> (Vec<NetworkNode>, Vec<NetworkEdge>) {
        let mut nodes = vec![NetworkNode::new(1, "Du").middle()];
        nodes.extend((2..=7).map(|id| NetworkNode::new(id, format!("#{id}")).group(1)));
        nodes.push(NetworkNode::new(8, "Allein"));
        let mut edges: Vec<NetworkEdge> = (2..=7).map(|id| NetworkEdge::new(1, id)).collect();
        edges.push(NetworkEdge::new(2, 3));
        (nodes, edges)
    }

    fn distance(one: gpui_kit::Point<f32>, other: gpui_kit::Point<f32>) -> f32 {
        (one.x - other.x).hypot(one.y - other.y)
    }

    #[test]
    fn the_same_network_is_laid_out_the_same_way_round_its_middle() {
        let (nodes, edges) = star();
        let (one, other) = (layout(&nodes, &edges, 1.), layout(&nodes, &edges, 1.));
        assert_eq!(one.places, other.places);
        assert_eq!(one.order[0], 0, "Tab begins in the middle");
        let middle = one.places[0].expect("laid out");
        let near = distance(middle, one.places[1].expect("laid out"));
        assert!(
            near > SPACING * 0.3 && near < SPACING * 2.5,
            "a tie keeps two near: {near}"
        );
        let alone = distance(middle, one.places[7].expect("laid out"));
        assert!(
            alone < SPACING * 6.,
            "what ties to nothing stays near: {alone}"
        );
        for place in one.places.iter().flatten() {
            assert!(
                place.x >= 0.
                    && place.y >= 0.
                    && place.x <= one.size.width
                    && place.y <= one.size.height
            );
        }
    }

    #[test]
    fn a_second_id_a_loop_and_two_ties_between_the_same_nodes_do_no_harm() {
        let nodes = vec![
            NetworkNode::new(1, "A").middle(),
            NetworkNode::new(2, "B"),
            NetworkNode::new(2, "B again"),
        ];
        let edges = [
            NetworkEdge::new(1, 2).faded(),
            NetworkEdge::new(2, 1),
            NetworkEdge::new(2, 2),
            NetworkEdge::new(2, 9),
        ];
        let layout = layout(&nodes, &edges, 1.);
        assert!(
            layout.places[2].is_none(),
            "the second node of an id is left out"
        );
        assert_eq!(
            layout.ties,
            vec![(0, 1, false)],
            "one tie, held since one of them holds"
        );
        assert!(
            layout
                .places
                .iter()
                .flatten()
                .all(|place| place.x.is_finite() && place.y.is_finite())
        );
        assert_eq!(super::layout(&[], &[], 1.).order, Vec::<usize>::new());
    }

    #[test]
    fn the_keys_go_from_the_middle_outward_and_to_the_nearest_node_that_way() {
        let (nodes, edges) = star();
        let layout = layout(&nodes, &edges, 1.);
        assert_eq!(
            layout.stepped(None, "right"),
            Some(0),
            "the first key chooses the middle"
        );
        assert_eq!(
            layout.stepped(None, "backtab"),
            layout.order.last().copied()
        );
        assert_eq!(layout.stepped(Some(0), "tab"), Some(layout.order[1]));
        assert_eq!(
            layout.stepped(layout.order.last().copied(), "tab"),
            None,
            "past the last the focus goes on"
        );
        assert_eq!(layout.stepped(Some(0), "backtab"), None);
        let middle = layout.places[0].expect("laid out");
        for key in ["left", "right", "up", "down"] {
            let next = layout.stepped(Some(0), key).expect("a step");
            if next == 0 {
                continue;
            }
            let there = layout.places[next].expect("laid out");
            let (dx, dy) = (there.x - middle.x, there.y - middle.y);
            let along = match key {
                "left" => -dx,
                "right" => dx,
                "up" => -dy,
                _ => dy,
            };
            assert!(along > 0., "{key} goes that way");
        }
        assert_eq!(layout.stepped(Some(3), "home"), Some(0));
    }

    #[test]
    fn a_glow_is_dark_most_of_its_time_and_swells_softly() {
        assert_eq!(glow(0.5, 0.), 0.);
        assert_eq!(glow(0., 0.), 0.);
        assert!((glow(GLOW_SHOWS / 2., 0.) - 1.).abs() < 1e-5);
        assert!(
            (glow(1. - GLOW_SHOWS / 2., GLOW_SHOWS) - 1.).abs() < 1e-5,
            "begun late, it swells at another moment"
        );
    }
}
