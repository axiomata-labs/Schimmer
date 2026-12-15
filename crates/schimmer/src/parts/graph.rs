//! A graph of what comes after what — a plan's steps, a pipeline's stages: nodes laid out in columns by how many
//! must come before each, the edges as curves from left to right, each node's state as its tone. The app gives
//! plain nodes and edges ([`GraphNode`], [`GraphEdge`]); the part lays them out itself (layered, with one pass that
//! orders each column by where what it follows stands, so the lines cross little), on a [`Plane`] that zooms and
//! moves. It opens fitted to its room; F fits it again. A node is chosen by a click, by Tab through the nodes (⇧Tab
//! coming in from after the graph chooses its last), or by
//! the arrows — → and ← along its edges, else to the column beside, ↑ ↓ within a column —, opened by a double
//! click or Enter; Esc lets go of it. With ⇧ the arrows move the plane, + and − zoom it, and Space held lets the
//! pointer drag it: Space is the plane's, so a node opens by Enter alone.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Plane, PlaneView, focus_of};
use crate::ring::KeyedRing as _;
use crate::shell::{Palette, hold_still};

/// A card's size on the plane, in its units (a pixel at its own size).
const CARD_WIDTH: f32 = 260.;
const CARD_HEIGHT: f32 = 112.;
/// A pill's height with one line and with two, the least width it has, and the room beside its words.
const PILL_HEIGHT: f32 = 36.;
const PILL_TALL: f32 = 52.;
const PILL_LEAST: f32 = 64.;
const PILL_PAD: f32 = 16.;
/// The room between two columns and between two nodes of one column, and round the whole graph.
const COLUMN_GAP: f32 = 72.;
const ROW_GAP: f32 = 16.;
/// How high the passage is that an edge across more than one column takes in each column between.
const PASSAGE: f32 = 8.;
const MARGIN: f32 = 24.;
/// A card's corner, the band of its tone at its left, the room inside it, between its lines, and its dots.
const CORNER: f32 = 12.;
const BAND: f32 = 4.;
const CARD_PAD: f32 = 12.;
const CARD_GAP: f32 = 4.;
const DOT: f32 = 6.;
/// The sizes of a node's words: its badge, its title, the line under it.
const BADGE_SIZE: f32 = 11.;
const TITLE_SIZE: f32 = 13.;
const SUBTITLE_SIZE: f32 = 11.;
/// How many lines a card's title takes at most.
const TITLE_LINES: usize = 3;
/// An edge: how thick, its arrow's length and half its width, and a dashed edge's dash and gap.
const EDGE_WIDTH: f32 = 1.5;
const ARROW: f32 = 7.;
const ARROW_HALF: f32 = 4.;
const DASH: f32 = 5.;
const DASH_GAP: f32 = 4.;
/// How strongly an edge shows, of the quiet ink; an edge of the chosen node is the ink itself.
const EDGE_INK: f32 = 0.7;
/// How far an edge bends at least where it goes back or straight down, in the plane's units.
const LEAST_BEND: f32 = 40.;
/// A waiting node's band, of the ink: it is neither idle nor done.
const WAITING_INK: f32 = 0.55;
/// The chosen node's edge, and every other node's, px.
const CHOSEN_EDGE: f32 = 2.;
const NODE_EDGE: f32 = 1.;
/// How far the graph zooms out and in, how near it opens at most, and the room left round a node scrolled into
/// sight, px.
pub(super) const ZOOM_LEAST: f32 = 0.2;
pub(super) const ZOOM_MOST: f32 = 2.;
const FIT_MOST: f32 = 1.;
const REVEAL_ROOM: f32 = 24.;

actions!(schimmer_graph, [NextNode, NodeBefore]);

/// The key context the graph's Tab and ⇧Tab are bound in: deeper than the window's, so they come first.
const CONTEXT: &str = "GraphView";

/// Marks that the graph's keys are bound.
struct Bound;

impl Global for Bound {}

/// Binds Tab and ⇧Tab to go through the nodes, once for the app: a key bound by the window comes before a key a
/// part only listens for, so the graph binds its own when it is first drawn. An app that clears its key bindings
/// and binds anew loses them; it binds them again with the graph's keys of its own, or keeps the bindings.
fn bind_keys(cx: &mut App) {
    if !cx.has_global::<Bound>() {
        cx.set_global(Bound);
        cx.bind_keys([
            KeyBinding::new("tab", NextNode, Some(CONTEXT)),
            KeyBinding::new("shift-tab", NodeBefore, Some(CONTEXT)),
        ]);
    }
}

/// The shape of a node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GraphNodeKind {
    /// A card: a badge, a title of up to three lines, a line under it.
    #[default]
    Card,
    /// A pill as wide as its words: where the graph begins or ends ("Start", "Ziel · Bereit").
    Pill,
}

/// The state a node shows by its colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GraphTone {
    /// Not begun, or nothing to say.
    #[default]
    Neutral,
    /// Under way now: the accent, the one colour of what lives.
    Live,
    /// It asks for someone: the colour of care.
    Attention,
    /// It waits for another — a review, a turn —: a dashed edge.
    Waiting,
    /// Done.
    Done,
    /// It failed, or was called off.
    Failed,
}

/// How an edge is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EdgeStyle {
    /// A line.
    #[default]
    Solid,
    /// A dashed line: a weaker tie, one that is not yet.
    Dashed,
}

/// A node of the graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphNode {
    /// What edges and the app call it. A second node with the same id is left out.
    pub id: u64,
    /// Its shape.
    pub kind: GraphNodeKind,
    /// Its name.
    pub title: SharedString,
    /// The line under its title: who does it, how it stands.
    pub subtitle: Option<SharedString>,
    /// The small line above a card's title: its number, its kind. A pill has none.
    pub badge: Option<SharedString>,
    /// Its state.
    pub tone: GraphTone,
}

impl GraphNode {
    /// A card `id` named `title`.
    pub fn card(id: u64, title: impl Into<SharedString>) -> Self {
        Self::new(id, GraphNodeKind::Card, title)
    }

    /// A pill `id` saying `title`, as wide as its words.
    pub fn pill(id: u64, title: impl Into<SharedString>) -> Self {
        Self::new(id, GraphNodeKind::Pill, title)
    }

    fn new(id: u64, kind: GraphNodeKind, title: impl Into<SharedString>) -> Self {
        Self {
            id,
            kind,
            title: title.into(),
            subtitle: None,
            badge: None,
            tone: GraphTone::Neutral,
        }
    }

    /// The line under its title.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// The small line above a card's title.
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// Its state.
    pub fn tone(mut self, tone: GraphTone) -> Self {
        self.tone = tone;
        self
    }
}

/// An edge: `to` comes after `from`. An edge to or from a node not given is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GraphEdge {
    /// The node it leaves.
    pub from: u64,
    /// The node it comes to.
    pub to: u64,
    /// How it is drawn.
    pub style: EdgeStyle,
}

impl GraphEdge {
    /// A line from `from` to `to`.
    pub fn new(from: u64, to: u64) -> Self {
        Self {
            from,
            to,
            style: EdgeStyle::Solid,
        }
    }

    /// Drawn dashed.
    pub fn dashed(mut self) -> Self {
        self.style = EdgeStyle::Dashed;
        self
    }
}

/// What a screen reader says of a node's state, in the app's language.
#[derive(Clone, Debug)]
pub struct GraphWords {
    /// "not begun".
    pub neutral: SharedString,
    /// "running".
    pub live: SharedString,
    /// "needs attention".
    pub attention: SharedString,
    /// "waiting".
    pub waiting: SharedString,
    /// "done".
    pub done: SharedString,
    /// "failed".
    pub failed: SharedString,
}

impl Default for GraphWords {
    fn default() -> Self {
        // In the app's language (`lang::set`).
        let words = crate::lang::words();
        Self {
            neutral: words.not_begun.into(),
            live: words.running.into(),
            attention: words.needs_attention.into(),
            waiting: words.waiting.into(),
            done: words.done.into(),
            failed: words.failed.into(),
        }
    }
}

impl GraphWords {
    fn of(&self, tone: GraphTone) -> &SharedString {
        match tone {
            GraphTone::Neutral => &self.neutral,
            GraphTone::Live => &self.live,
            GraphTone::Attention => &self.attention,
            GraphTone::Waiting => &self.waiting,
            GraphTone::Done => &self.done,
            GraphTone::Failed => &self.failed,
        }
    }
}

type Chose = Rc<dyn Fn(Option<u64>, &mut Window, &mut App)>;
type Opened = Rc<dyn Fn(u64, &mut Window, &mut App)>;

/// A graph of nodes and the edges between them, laid out in columns on a plane.
#[derive(IntoElement)]
pub struct GraphView {
    id: ElementId,
    name: SharedString,
    nodes: Arc<[GraphNode]>,
    edges: Arc<[GraphEdge]>,
    chosen: Option<u64>,
    words: GraphWords,
    on_choose: Option<Chose>,
    on_open: Option<Opened>,
}

impl GraphView {
    /// A graph named `name` for a screen reader ("Plan"), of `nodes` and `edges`. It is laid out again only when
    /// they change: the same `Arc`s given again cost nothing, new ones alike a comparison.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        nodes: impl Into<Arc<[GraphNode]>>,
        edges: impl Into<Arc<[GraphEdge]>>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            nodes: nodes.into(),
            edges: edges.into(),
            chosen: None,
            words: GraphWords::default(),
            on_choose: None,
            on_open: None,
        }
    }

    /// The chosen node. A node chosen anew by the app is scrolled into sight.
    pub fn chosen(mut self, chosen: Option<u64>) -> Self {
        self.chosen = chosen;
        self
    }

    /// What a screen reader says of the states.
    pub fn words(mut self, words: GraphWords) -> Self {
        self.words = words;
        self
    }

    /// Called with the node a click or an arrow chose, or none when Esc let go of it; the app answers with
    /// [`GraphView::chosen`], and what it gives then is the choice — it may keep another. Without it, the graph keeps
    /// its choice itself.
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

/// The way of an edge: the node it leaves, the passages it goes through, the node it comes to — indices of a
/// [`Layout`]'s places —, and how it is drawn.
#[derive(Debug)]
struct Route {
    through: Vec<usize>,
    style: EdgeStyle,
}

/// Where the nodes stand, in the plane's units.
#[derive(Debug, Default)]
struct Layout {
    /// Each node's place, by its index among the nodes given — none for a node whose id came before —, and after
    /// the nodes the passages that edges across more than one column go through.
    places: Vec<Option<Bounds<f32>>>,
    /// The nodes of each column, top to bottom.
    columns: Vec<Vec<usize>>,
    /// The edges between nodes laid out.
    routes: Vec<Route>,
    /// The index of each id.
    index_of: HashMap<u64, usize>,
    /// What each node follows and what follows it, by the edges.
    follows: Vec<Vec<usize>>,
    leads: Vec<Vec<usize>>,
    /// The whole graph's size, its margin round it.
    size: Size<f32>,
}

impl Layout {
    /// Where node `at` stands in the columns: its column and its row.
    fn spot(&self, at: usize) -> Option<(usize, usize)> {
        self.columns.iter().enumerate().find_map(|(column, nodes)| {
            nodes
                .iter()
                .position(|node| *node == at)
                .map(|row| (column, row))
        })
    }

    /// The node an arrow, Tab, Home or End goes to from `from`; the first for any of them from none. → and ← go
    /// along an edge where one leads on — to the node it leads to that stands nearest in height —, else to the
    /// nearest node of the column beside; Tab and ⇧Tab (`"tab"`, `"backtab"`) to the next and the one before in
    /// the columns' order, none past the ends, so the focus goes on.
    fn stepped(&self, from: Option<usize>, key: &str) -> Option<usize> {
        let first = self.columns.iter().flatten().next().copied();
        let last = self.columns.iter().flatten().next_back().copied();
        let Some((column, row)) = from.and_then(|at| self.spot(at)) else {
            return match key {
                "end" | "backtab" => last,
                _ => first,
            };
        };
        let nodes = &self.columns[column];
        let middle = |at: usize| self.places[at].map_or(0., |place| place.center().y);
        let height = middle(nodes[row]);
        let nearest = |of: &mut dyn Iterator<Item = usize>| {
            of.min_by(|a, b| {
                (middle(*a) - height)
                    .abs()
                    .total_cmp(&(middle(*b) - height).abs())
            })
        };
        let in_order = || self.columns.iter().flatten().copied();
        match key {
            "up" => Some(nodes[row.saturating_sub(1)]),
            "down" => Some(nodes[(row + 1).min(nodes.len() - 1)]),
            "home" => first,
            "end" => last,
            "tab" => in_order().skip_while(|at| *at != nodes[row]).nth(1),
            "backtab" => in_order().take_while(|at| *at != nodes[row]).last(),
            "left" | "right" => {
                let forward = key == "right";
                let (along, beside) = if forward {
                    (&self.leads[nodes[row]], Some(column + 1))
                } else {
                    (&self.follows[nodes[row]], column.checked_sub(1))
                };
                // An edge that closes a circle points back: only the edges that go the arrow's way are followed.
                let onward = |at: &usize| {
                    self.spot(*at).is_some_and(|(other, _)| {
                        if forward {
                            other > column
                        } else {
                            other < column
                        }
                    })
                };
                nearest(&mut along.iter().copied().filter(onward))
                    .or_else(|| {
                        beside
                            .and_then(|beside| self.columns.get(beside))
                            .and_then(|beside| nearest(&mut beside.iter().copied()))
                    })
                    .or(Some(nodes[row]))
            }
            _ => None,
        }
    }
}

/// The layout of `nodes`, each `sizes` large, and of `edges`: a node in the column after the deepest it follows,
/// each column ordered by the heights of what its nodes follow, and centred on the tallest. Edges that would close a
/// circle do not hang it: where every node left follows another, one of them goes on as if it followed none.
fn layout(nodes: &[GraphNode], edges: &[GraphEdge], sizes: &[Size<f32>]) -> Layout {
    let count = nodes.len();
    let mut index_of = HashMap::new();
    for (at, node) in nodes.iter().enumerate() {
        index_of.entry(node.id).or_insert(at);
    }
    let laid: Vec<usize> = (0..count)
        .filter(|at| index_of.get(&nodes[*at].id) == Some(at))
        .collect();
    let mut links: Vec<(usize, usize, EdgeStyle)> = Vec::new();
    let mut linked = HashSet::new();
    for edge in edges {
        if let (Some(&from), Some(&to)) = (index_of.get(&edge.from), index_of.get(&edge.to))
            && from != to
            && linked.insert((from, to))
        {
            links.push((from, to, edge.style));
        }
    }
    let mut after = vec![Vec::new(); count];
    let mut before = vec![Vec::new(); count];
    for &(from, to, _) in &links {
        after[from].push(to);
        before[to].push(from);
    }
    let (follows, leads) = (before.clone(), after.clone());

    // Each node's column: one after the deepest it follows.
    let mut waiting: Vec<usize> = before.iter().map(Vec::len).collect();
    let mut column_of = vec![0_usize; count];
    let mut done = vec![false; count];
    let mut ready: VecDeque<usize> = laid
        .iter()
        .copied()
        .filter(|at| waiting[*at] == 0)
        .collect();
    loop {
        while let Some(at) = ready.pop_front() {
            if done[at] {
                continue;
            }
            done[at] = true;
            for &next in &after[at] {
                if done[next] {
                    continue;
                }
                column_of[next] = column_of[next].max(column_of[at] + 1);
                waiting[next] = waiting[next].saturating_sub(1);
                if waiting[next] == 0 {
                    ready.push_back(next);
                }
            }
        }
        // Of the nodes left in a circle, the one that leads to the most of the rest and waits for the fewest goes on
        // first: an edge back is drawn only where the circle closes.
        let Some(stuck) = laid
            .iter()
            .copied()
            .filter(|at| !done[*at])
            .max_by_key(|at| {
                let leads = after[*at].iter().filter(|next| !done[**next]).count() as isize;
                (leads - waiting[*at] as isize, std::cmp::Reverse(*at))
            })
        else {
            break;
        };
        ready.push_back(stuck);
    }

    // An edge across more than one column goes through a passage in each column between, so it runs beside the
    // nodes there, not behind them.
    let mut sizes = sizes.to_vec();
    let mut routes = Vec::with_capacity(links.len());
    for &(from, to, style) in &links {
        let mut through = vec![from];
        for column in column_of[from] + 1..column_of[to] {
            through.push(sizes.len());
            sizes.push(size(0., PASSAGE));
            column_of.push(column);
            before.push(Vec::new());
        }
        through.push(to);
        for pair in through.windows(2) {
            if pair[1] >= count {
                before[pair[1]].push(pair[0]);
            }
        }
        // The node it comes to follows the last passage, not the node it leaves.
        if through.len() > 2 {
            before[to].retain(|at| *at != from);
            before[to].push(through[through.len() - 2]);
        }
        routes.push(Route { through, style });
    }
    let passages = count..sizes.len();

    let depth = laid.iter().map(|at| column_of[*at] + 1).max().unwrap_or(0);
    let mut columns: Vec<Vec<usize>> = vec![Vec::new(); depth];
    for at in laid.iter().copied().chain(passages) {
        columns[column_of[at]].push(at);
    }
    let column_height = |column: &[usize]| {
        column.iter().map(|at| sizes[*at].height).sum::<f32>()
            + column.len().saturating_sub(1) as f32 * ROW_GAP
    };
    let inner = columns
        .iter()
        .map(|column| column_height(column))
        .fold(0., f32::max);

    let mut places: Vec<Option<Bounds<f32>>> = vec![None; sizes.len()];
    let mut x = MARGIN;
    for column in &mut columns {
        // What follows others stands at the height of what it follows, on average; the rest below, in order.
        let mut keyed: Vec<(f32, usize)> = column
            .iter()
            .map(|&at| {
                let heights: Vec<f32> = before[at]
                    .iter()
                    .filter_map(|from| places[*from].map(|place| place.center().y))
                    .collect();
                let key = if heights.is_empty() {
                    f32::MAX
                } else {
                    heights.iter().sum::<f32>() / heights.len() as f32
                };
                (key, at)
            })
            .collect();
        keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        *column = keyed.into_iter().map(|(_, at)| at).collect();

        let width = column.iter().map(|at| sizes[*at].width).fold(0., f32::max);
        let mut y = MARGIN + (inner - column_height(column)) / 2.;
        for &at in column.iter() {
            let own = sizes[at];
            // A passage reaches across its column, so the edge in it runs straight through.
            places[at] = Some(if at >= count {
                Bounds {
                    origin: point(x, y),
                    size: size(width, own.height),
                }
            } else {
                Bounds {
                    origin: point(x + (width - own.width) / 2., y),
                    size: own,
                }
            });
            y += own.height + ROW_GAP;
        }
        x += width + COLUMN_GAP;
    }
    let size = if columns.is_empty() {
        Size::default()
    } else {
        size(x - COLUMN_GAP + MARGIN, inner + 2. * MARGIN)
    };
    // The keys go from node to node: the passages are left out of the columns they keep.
    for column in &mut columns {
        column.retain(|at| *at < count);
    }
    Layout {
        places,
        columns,
        routes,
        index_of,
        follows,
        leads,
        size,
    }
}

/// Adds to `path` a curve from `from` to `to` that leaves and arrives level, bending at least `least`.
fn bend(path: &mut PathBuilder, from: Point<Pixels>, to: Point<Pixels>, least: Pixels) {
    let bend = ((to.x - from.x) / 2.).max(least);
    path.cubic_bezier_to(to, point(from.x + bend, from.y), point(to.x - bend, to.y));
}

/// The view that shows all of a graph `size` large in `room`, centred, no nearer than its own size.
pub(super) fn fitted(size: Size<f32>, room: Size<Pixels>) -> PlaneView {
    let (width, height) = (f32::from(room.width), f32::from(room.height));
    let zoom = (width / size.width)
        .min(height / size.height)
        .min(FIT_MOST)
        .clamp(ZOOM_LEAST, ZOOM_MOST);
    PlaneView {
        origin: point(
            size.width / 2. - width / 2. / zoom,
            size.height / 2. - height / 2. / zoom,
        ),
        zoom,
    }
}

/// `view` moved as little as it takes to show `place` in `room`, with room round it; where it cannot fit, its top
/// left corner is shown.
pub(super) fn revealed(view: PlaneView, room: Size<Pixels>, place: Bounds<f32>) -> PlaneView {
    let seen = view.place(place);
    let margin = px(REVEAL_ROOM);
    let along = |start: Pixels, length: Pixels, room: Pixels| {
        if start < margin || length + 2. * margin > room {
            start - margin
        } else if start + length + margin > room {
            start + length + margin - room
        } else {
            px(0.)
        }
    };
    let by = point(
        along(seen.origin.x, seen.size.width, room.width),
        along(seen.origin.y, seen.size.height, room.height),
    );
    PlaneView {
        origin: point(
            view.origin.x + f32::from(by.x) / view.zoom,
            view.origin.y + f32::from(by.y) / view.zoom,
        ),
        zoom: view.zoom,
    }
}

/// How wide `text` is at `size` and `weight`, in the plane's units.
fn text_width(text: &str, size: f32, weight: FontWeight, window: &Window) -> f32 {
    let text: SharedString = text.replace(['\n', '\r'], " ").into();
    let font = Font {
        weight,
        ..window.text_style().font()
    };
    let run = TextRun {
        len: text.len(),
        font,
        color: black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        window
            .text_system()
            .shape_line(text, px(size), &[run], None)
            .width,
    )
}

/// How large `node` is on the plane: a card its fixed size, a pill as wide as its words.
fn size_of(node: &GraphNode, window: &Window) -> Size<f32> {
    match node.kind {
        GraphNodeKind::Card => size(CARD_WIDTH, CARD_HEIGHT),
        GraphNodeKind::Pill => {
            let words = text_width(&node.title, TITLE_SIZE, FontWeight::SEMIBOLD, window).max(
                node.subtitle.as_ref().map_or(0., |line| {
                    text_width(line, SUBTITLE_SIZE, FontWeight::NORMAL, window)
                }),
            );
            let height = if node.subtitle.is_some() {
                PILL_TALL
            } else {
                PILL_HEIGHT
            };
            size((words + 2. * PILL_PAD).ceil().max(PILL_LEAST), height)
        }
    }
}

/// The colour of `tone`.
fn colour_of(tone: GraphTone, palette: &Palette) -> Hsla {
    match tone {
        GraphTone::Neutral => palette.quiet,
        GraphTone::Live => palette.accent,
        GraphTone::Attention => palette.warning,
        GraphTone::Waiting => palette.ink.opacity(WAITING_INK),
        GraphTone::Done => palette.success,
        GraphTone::Failed => palette.danger,
    }
}

/// What a screen reader hears of `node`.
fn spoken(node: &GraphNode, words: &GraphWords) -> SharedString {
    [
        node.badge.as_ref(),
        Some(&node.title),
        node.subtitle.as_ref(),
        Some(words.of(node.tone)),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .map(SharedString::as_ref)
    .collect::<Vec<_>>()
    .join(", ")
    .into()
}

/// The graph's own state: the view it was last seen through and the one it gave the plane, the room it has, whether
/// it was fitted, the choice the app gave last and one asked for since, its layout.
#[derive(Default)]
struct Held {
    view: Cell<PlaneView>,
    given: Cell<Option<PlaneView>>,
    /// How many views were given: the same view given again after the hands moved is still shown.
    turn: Cell<u64>,
    room: Cell<Size<Pixels>>,
    /// The room and the graph's size it was last fitted for.
    fitted: Cell<Option<(Size<Pixels>, Size<f32>)>>,
    /// Whether hands or keys moved the view: until then it is fitted again when the room or the graph changes.
    moved: Cell<bool>,
    seen: Cell<Option<Option<u64>>>,
    asked: Cell<Option<Option<u64>>>,
    /// The nodes and edges last laid out, the size of the words they were measured in, and their layout.
    laid: RefCell<Option<Laid>>,
}

/// A layout and what it was made of.
struct Laid {
    nodes: Arc<[GraphNode]>,
    edges: Arc<[GraphEdge]>,
    rem: Pixels,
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

    /// Shows `place` if it is not in sight.
    fn reveal(&self, place: Bounds<f32>) {
        let view = revealed(self.view.get(), self.room.get(), place);
        if view != self.view.get() {
            self.give(view);
            // A view that shows a chosen node is kept: no new fit takes the node out of sight.
            self.moved.set(true);
        }
    }
}

/// What a node is drawn with.
struct Drawn {
    nodes: Arc<[GraphNode]>,
    layout: Rc<Layout>,
    palette: Palette,
    chosen: Option<usize>,
    focused: bool,
    words: GraphWords,
    focus: FocusHandle,
    choose: Chose,
    on_open: Option<Opened>,
}

impl Drawn {
    /// Node `at`, standing at `place` on the screen.
    fn node(
        self: &Rc<Self>,
        at: usize,
        place: Bounds<Pixels>,
        view: PlaneView,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let node = &self.nodes[at];
        let palette = &self.palette;
        let tone = colour_of(node.tone, palette);
        let chosen = self.chosen == Some(at);
        let edge = if chosen {
            palette.ink
        } else if node.tone == GraphTone::Live {
            palette.alive_edge()
        } else if node.kind == GraphNodeKind::Card {
            // A card at rest wears the card's hairline where its ground does not part it from the plane's.
            palette.card_edge().unwrap_or(palette.slab_edge)
        } else {
            palette.slab_edge
        };
        let pressed = self.clone();
        let id = node.id;
        let shell = div()
            .id(at)
            .absolute()
            .left(place.origin.x)
            .top(place.origin.y)
            .w(place.size.width)
            .h(place.size.height)
            .role(Role::ListItem)
            .aria_label(spoken(node, &self.words))
            .aria_selected(chosen)
            // The focus stays on the plane; the chosen node is what a screen reader hears and where the ring is.
            .when(chosen, |shell| shell.aria_active_descendant())
            .keyed_ring(self.focused && chosen, window, cx)
            .overflow_hidden()
            .border(px(if chosen { CHOSEN_EDGE } else { NODE_EDGE }))
            .border_color(edge)
            .when(node.tone == GraphTone::Waiting && !chosen, |shell| {
                shell.border_dashed()
            })
            .cursor_pointer()
            // A press on a node is the graph's: it moves no window and draws no frame on the plane.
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
            });
        let words = |size: f32| view.scale(size);
        match node.kind {
            GraphNodeKind::Card => shell
                .flex()
                .rounded(view.scale(CORNER))
                .bg(palette.card)
                .child(div().flex_none().w(view.scale(BAND)).h_full().bg(tone))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(view.scale(CARD_GAP))
                        .p(view.scale(CARD_PAD))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(view.scale(CARD_GAP))
                                .text_size(words(BADGE_SIZE))
                                .text_color(palette.card_quiet)
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .child(node.badge.clone().unwrap_or_default()),
                                )
                                .when(node.tone == GraphTone::Live, |head| {
                                    head.child(self.dot(palette.accent, view))
                                }),
                        )
                        .child(
                            div()
                                .text_size(words(TITLE_SIZE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(palette.card_ink)
                                .line_clamp(TITLE_LINES)
                                .child(node.title.clone()),
                        )
                        .child(
                            div()
                                .mt_auto()
                                .flex()
                                .items_center()
                                .gap(view.scale(CARD_GAP))
                                .text_size(words(SUBTITLE_SIZE))
                                .text_color(palette.card_quiet)
                                .child(self.dot(tone, view))
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .child(node.subtitle.clone().unwrap_or_default()),
                                ),
                        ),
                )
                .into_any_element(),
            GraphNodeKind::Pill => {
                let ground = match node.tone {
                    GraphTone::Neutral | GraphTone::Waiting => palette.well,
                    _ => palette.tinted(tone).0,
                };
                shell
                    .rounded_full()
                    .bg(ground)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .text_size(words(TITLE_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.ink)
                            .whitespace_nowrap()
                            .child(node.title.clone()),
                    )
                    .children(node.subtitle.clone().map(|line| {
                        div()
                            .text_size(words(SUBTITLE_SIZE))
                            .text_color(palette.quiet)
                            .whitespace_nowrap()
                            .child(line)
                    }))
                    .into_any_element()
            }
        }
    }

    /// A dot of `colour`.
    fn dot(&self, colour: Hsla, view: PlaneView) -> Div {
        div()
            .flex_none()
            .size(view.scale(DOT))
            .rounded_full()
            .bg(colour)
    }
}

/// Paints the edges of `layout` seen through `view`, from `origin` on the screen; those of `chosen` in the ink.
fn paint_edges(
    layout: &Layout,
    view: PlaneView,
    origin: Point<Pixels>,
    chosen: Option<usize>,
    palette: &Palette,
    window: &mut Window,
) {
    let seen = |at: Point<f32>| origin + view.to_screen(at);
    let least = view.scale(LEAST_BEND);
    for route in &layout.routes {
        let (Some(&from), Some(&to)) = (route.through.first(), route.through.last()) else {
            continue;
        };
        let places: Option<Vec<Bounds<f32>>> =
            route.through.iter().map(|at| layout.places[*at]).collect();
        let Some((start, rest)) = places.as_deref().and_then(<[_]>::split_first) else {
            continue;
        };
        let Some((end, passages)) = rest.split_last() else {
            continue;
        };
        let colour = if chosen == Some(from) || chosen == Some(to) {
            palette.ink
        } else {
            palette.quiet.opacity(EDGE_INK)
        };
        let mut line = PathBuilder::stroke(view.scale(EDGE_WIDTH));
        if route.style == EdgeStyle::Dashed {
            line = line.dash_array(&[view.scale(DASH), view.scale(DASH_GAP)]);
        }
        let mut at = seen(point(start.right(), start.center().y));
        line.move_to(at);
        for passage in passages {
            bend(
                &mut line,
                at,
                seen(point(passage.left(), passage.center().y)),
                least,
            );
            at = seen(point(passage.right(), passage.center().y));
            line.line_to(at);
        }
        // The line ends where the arrow begins, so a thick line does not show past its point.
        let tip = seen(point(end.left(), end.center().y));
        let back = point(tip.x - view.scale(ARROW), tip.y);
        bend(&mut line, at, back, least);
        if let Ok(path) = line.build() {
            window.paint_path(path, colour);
        }
        let mut arrow = PathBuilder::fill();
        arrow.move_to(tip);
        arrow.line_to(point(back.x, back.y - view.scale(ARROW_HALF)));
        arrow.line_to(point(back.x, back.y + view.scale(ARROW_HALF)));
        arrow.close();
        if let Ok(path) = arrow.build() {
            window.paint_path(path, colour);
        }
    }
}

impl RenderOnce for GraphView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let held = window
            .use_keyed_state((self.id.clone(), "graph"), cx, |_, _| {
                Rc::new(Held::default())
            })
            .read(cx)
            .clone();
        // The plane wears the graph's focus: the arrows are the graph's, + and − the plane's.
        let focus = focus_of(&self.id, window, cx);
        bind_keys(cx);

        // The layout is made again only for other nodes or edges — the same `Arc`s, or alike — or other words.
        let rem = window.rem_size();
        let kept = held.laid.borrow().as_ref().and_then(|laid| {
            let same_nodes = Arc::ptr_eq(&laid.nodes, &self.nodes) || laid.nodes == self.nodes;
            let same_edges = Arc::ptr_eq(&laid.edges, &self.edges) || laid.edges == self.edges;
            (same_nodes && same_edges && laid.rem == rem).then(|| laid.layout.clone())
        });
        let layout = kept.unwrap_or_else(|| {
            let sizes: Vec<Size<f32>> = self
                .nodes
                .iter()
                .map(|node| size_of(node, window))
                .collect();
            let layout = Rc::new(layout(&self.nodes, &self.edges, &sizes));
            *held.laid.borrow_mut() = Some(Laid {
                nodes: self.nodes.clone(),
                edges: self.edges.clone(),
                rem,
                layout: layout.clone(),
            });
            layout
        });
        let place_of = |id: Option<u64>| {
            id.and_then(|id| layout.index_of.get(&id))
                .and_then(|at| layout.places[*at])
        };

        // The app's choice wins over one asked for before it answered. One the app made itself is scrolled into
        // sight; one it was told of is in sight already, or the key that chose it brought it there.
        if held.seen.get() != Some(self.chosen) {
            let first = held.seen.get().is_none();
            let told = held.asked.get() == Some(self.chosen);
            held.seen.set(Some(self.chosen));
            held.asked.set(None);
            if let Some(place) = place_of(self.chosen).filter(|_| !first && !told) {
                held.reveal(place);
            }
        }
        let chosen = held
            .chosen()
            .and_then(|id| layout.index_of.get(&id).copied());
        // An app that is told of a choice has answered by now: what it gives is the choice, even where it kept
        // another. One that is not told leaves the choice to the graph.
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
            words: self.words,
            focus: focus.clone(),
            choose: choose.clone(),
            on_open: self.on_open.clone(),
        });

        // Tab goes through the nodes; past the last (⇧: the first) it is passed on, and the focus goes on.
        let tabbed = |key: &'static str| {
            let (held, layout, focus, choose) =
                (held.clone(), layout.clone(), focus.clone(), choose.clone());
            let nodes = self.nodes.clone();
            move |window: &mut Window, cx: &mut App| {
                let current = held
                    .chosen()
                    .and_then(|id| layout.index_of.get(&id).copied());
                let next = focus
                    .is_focused(window)
                    .then(|| layout.stepped(current, key))
                    .flatten();
                let Some(next) = next else {
                    cx.propagate();
                    return;
                };
                if let Some(place) = layout.places[next] {
                    held.reveal(place);
                }
                choose(Some(nodes[next].id), window, cx);
            }
        };
        let (onward, back) = (tabbed("tab"), tabbed("backtab"));
        let keys = {
            let (held, layout, focus, open) =
                (held.clone(), layout.clone(), focus.clone(), self.on_open);
            let nodes = self.nodes.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let modifiers = event.keystroke.modifiers;
                if !focus.is_focused(window) {
                    return;
                }
                let current = held
                    .chosen()
                    .and_then(|id| layout.index_of.get(&id).copied());
                // With ⇧ the arrows are the plane's: they move it.
                if modifiers.platform || modifiers.control || modifiers.alt || modifiers.shift {
                    return;
                }
                match event.keystroke.key.as_str() {
                    key @ ("left" | "right" | "up" | "down" | "home" | "end") => {
                        cx.stop_propagation();
                        if let Some(next) = layout.stepped(current, key) {
                            if let Some(place) = layout.places[next] {
                                held.reveal(place);
                            }
                            choose(Some(nodes[next].id), window, cx);
                        }
                    }
                    "enter" => {
                        if let (Some(at), Some(open)) = (current, &open) {
                            cx.stop_propagation();
                            open(nodes[at].id, window, cx);
                        }
                    }
                    // F shows all of the graph, and it is fitted again as its room changes.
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

        // The room is known once drawn: the graph then opens fitted to it, and is fitted again while its room or it
        // changes — a slab opening, cards coming — until hands or keys move it. A node chosen from the start is
        // brought into sight.
        let measured = (
            held.clone(),
            layout.size,
            place_of(chosen.map(|at| self.nodes[at].id)),
        );
        let room = canvas(
            move |bounds, window, _| {
                let (held, size, chosen) = measured;
                held.room.set(bounds.size);
                let roomy = bounds.size.width > px(0.) && bounds.size.height > px(0.);
                let fresh = held.fitted.get() != Some((bounds.size, size));
                if roomy && size.width > 0. && fresh && !held.moved.get() {
                    held.fitted.set(Some((bounds.size, size)));
                    let view = fitted(size, bounds.size);
                    held.give(view);
                    if let Some(place) = chosen {
                        held.reveal(place);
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
            let edges = content.clone();
            div()
                .id("nodes")
                .size_full()
                .role(Role::List)
                .aria_label(name)
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            paint_edges(
                                &edges.layout,
                                view,
                                bounds.origin,
                                edges.chosen,
                                &edges.palette,
                                window,
                            );
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .children(
                    content
                        .layout
                        .places
                        .iter()
                        .take(content.nodes.len())
                        .enumerate()
                        .filter_map(|(at, place)| {
                            place.map(|place| content.node(at, view.place(place), view, window, cx))
                        }),
                )
                .into_any_element()
        })
        .zooms(ZOOM_LEAST, ZOOM_MOST)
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
            .on_action(move |_: &NextNode, window, cx| onward(window, cx))
            .on_action(move |_: &NodeBefore, window, cx| back(window, cx))
            .capture_key_down(keys)
            .child(room)
            .child(plane)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, point, px, size};

    use super::{
        CARD_HEIGHT, CARD_WIDTH, COLUMN_GAP, GraphEdge, GraphNode, MARGIN, PlaneView, fitted,
        layout, revealed,
    };

    fn cards(ids: &[u64]) -> Vec<GraphNode> {
        ids.iter()
            .map(|id| GraphNode::card(*id, format!("#{id}")))
            .collect()
    }

    fn laid(nodes: &[GraphNode], edges: &[GraphEdge]) -> super::Layout {
        let sizes = vec![size(CARD_WIDTH, CARD_HEIGHT); nodes.len()];
        layout(nodes, edges, &sizes)
    }

    #[test]
    fn a_node_stands_one_column_after_the_deepest_it_follows() {
        let nodes = cards(&[1, 2, 3, 4]);
        let edges = [
            GraphEdge::new(1, 2),
            GraphEdge::new(2, 3),
            GraphEdge::new(1, 3),
            GraphEdge::new(9, 4),
        ];
        let layout = laid(&nodes, &edges);
        assert_eq!(layout.columns, vec![vec![0, 3], vec![1], vec![2]]);
        assert_eq!(
            layout.routes.len(),
            3,
            "an edge from a node not given is left out"
        );
        let across = layout.routes.iter().find(|route| route.through.len() == 3);
        let passage = across
            .expect("the edge from 1 to 3 goes through a passage")
            .through[1];
        let place = layout.places[passage].expect("a passage is laid out");
        assert!(passage >= nodes.len() && place.size.width == CARD_WIDTH);
        let third = layout.places[2].expect("laid out");
        assert_eq!(third.origin.x, MARGIN + 2. * (CARD_WIDTH + COLUMN_GAP));
        assert_eq!(
            layout.size.width,
            MARGIN * 2. + 3. * CARD_WIDTH + 2. * COLUMN_GAP
        );
    }

    #[test]
    fn a_circle_and_a_second_id_do_not_hang_the_layout() {
        let mut nodes = cards(&[1, 2, 3]);
        nodes.push(GraphNode::card(2, "again"));
        let edges = [
            GraphEdge::new(1, 2),
            GraphEdge::new(2, 3),
            GraphEdge::new(3, 2),
        ];
        let layout = laid(&nodes, &edges);
        assert!(
            layout.places[3].is_none(),
            "the second node of an id is left out"
        );
        assert_eq!(layout.columns.iter().map(Vec::len).sum::<usize>(), 3);
    }

    #[test]
    fn a_circle_is_opened_where_it_closes() {
        // 1 and 2 follow each other, 3 follows 2: 2 goes first, leading to both.
        let nodes = cards(&[3, 1, 2]);
        let edges = [
            GraphEdge::new(1, 2),
            GraphEdge::new(2, 1),
            GraphEdge::new(2, 3),
        ];
        let layout = laid(&nodes, &edges);
        assert_eq!(layout.columns[0], vec![2]);
        assert_eq!(layout.columns[1].len(), 2);
    }

    #[test]
    fn a_column_is_ordered_by_the_heights_of_what_it_follows() {
        // 1 and 2 start; 4 follows 2, 3 follows 1: 3 stands above 4 though it came after it.
        let nodes = cards(&[1, 2, 4, 3]);
        let edges = [GraphEdge::new(2, 4), GraphEdge::new(1, 3)];
        let layout = laid(&nodes, &edges);
        assert_eq!(layout.columns[1], vec![3, 2]);
    }

    #[test]
    fn the_arrows_go_from_column_to_column_and_within_one() {
        let nodes = cards(&[1, 2, 3, 4]);
        let edges = [GraphEdge::new(1, 3), GraphEdge::new(2, 4)];
        let layout = laid(&nodes, &edges);
        assert_eq!(layout.stepped(None, "right"), Some(0));
        assert_eq!(layout.stepped(None, "end"), Some(3));
        assert_eq!(
            layout.stepped(Some(1), "right"),
            Some(3),
            "the node beside nearest in height"
        );
        assert_eq!(layout.stepped(Some(0), "down"), Some(1));
        assert_eq!(layout.stepped(Some(1), "down"), Some(1), "the last stays");
        assert_eq!(
            layout.stepped(Some(3), "right"),
            Some(3),
            "the last column stays"
        );
        assert_eq!(layout.stepped(Some(2), "left"), Some(0));
        assert_eq!(
            layout.stepped(Some(3), "left"),
            Some(1),
            "back along its edge"
        );
        assert_eq!(layout.stepped(Some(0), "tab"), Some(1));
        assert_eq!(
            layout.stepped(Some(1), "tab"),
            Some(2),
            "on to the next column"
        );
        assert_eq!(
            layout.stepped(Some(3), "tab"),
            None,
            "past the last the focus goes on"
        );
        assert_eq!(layout.stepped(Some(0), "backtab"), None);
        assert_eq!(layout.stepped(None, "backtab"), Some(3));
    }

    #[test]
    fn the_graph_opens_fitted_and_a_node_is_brought_into_sight() {
        let view = fitted(size(1000., 200.), size(px(500.), px(400.)));
        assert_eq!(view.zoom, 0.5);
        assert_eq!(
            view.to_screen(point(500., 100.)),
            point(px(250.), px(200.)),
            "centred"
        );
        let small = fitted(size(100., 100.), size(px(500.), px(400.)));
        assert_eq!(small.zoom, 1., "never nearer than its own size");

        let at = PlaneView::default();
        let room = size(px(400.), px(300.));
        let inside = Bounds {
            origin: point(100., 100.),
            size: size(50., 50.),
        };
        assert_eq!(revealed(at, room, inside), at, "a node in sight stays");
        let right = Bounds {
            origin: point(500., 100.),
            size: size(50., 50.),
        };
        let moved = revealed(at, room, right);
        assert_eq!(
            moved.origin,
            point(174., 0.),
            "it ends the room's margin from its edge"
        );
    }
}
