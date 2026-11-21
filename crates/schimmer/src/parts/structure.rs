//! Structure and ways. The breadcrumb: the way from the top to the page shown, each step a link back, the last the
//! page itself. Pages of a long list (pagination): the page shown among its neighbours, the first and the last, with
//! "…" for those between, and keys to the page before and after. The stepper: the steps of a task in a row, those done
//! ticked and a way back to them, the one at hand wearing the ink. The tree: rows that hold rows, opened and closed;
//! one stop for the Tab key, ↑ ↓ from row to row, → opens a row or goes into it, ← closes it or goes to the row above
//! it, Enter or Space chooses. The long list: thousands of rows of one height, of which only those in sight are drawn;
//! one stop for the Tab key, ↑ ↓ Page Up Page Down Home End choose and keep the chosen one in sight.
//!
//! A chosen row — in the tree, in the long list — looks as one in the table does: a well and an upright line of ink.

use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{DISABLED, Key, Link, focus_of, line};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The room between a breadcrumb's steps, px.
const CRUMB_GAP: f32 = 6.;
/// The room between the keys of a pagination, px.
const PAGES_GAP: f32 = 4.;
/// How many pages stand on either side of the one shown before "…" takes their place.
const PAGES_AROUND: usize = 1;
/// The side of a step's sign, the length of the line between steps, and the room around them, px.
const STEP_SIGN: f32 = 26.;
const STEP_LINE: f32 = 32.;
/// The thickness of the line between steps, px.
const STEP_RULE: f32 = 1.;
const STEP_GAP: f32 = 8.;
/// A row of the tree and of the long list: its height, its corner, how far a level is indented, px.
const ROW_HEIGHT: f32 = 32.;
const ROW_CORNER: f32 = 10.;
const ROW_PAD: f32 = 10.;
const ROW_GAP: f32 = 6.;
const INDENT: f32 = 18.;
/// The side of the room an open or closed row's chevron stands in, px: one level's indent, so the levels line up.
const CHEVRON_SIDE: f32 = INDENT;
/// The line of ink that marks a chosen row: its width, and how far it stays from the row's top and bottom, px.
const MARK: f32 = 3.;
const MARK_INSET: f32 = 8.;
/// A quarter turn: an open row's chevron points down.
const QUARTER_TURN: f32 = std::f32::consts::FRAC_PI_2;
/// The long list's height unless asked otherwise, px.
const LIST_HEIGHT: f32 = 320.;
/// How many rows Page Up and Page Down go at once in the long list.
const PAGE_ROWS: usize = 10;

type Picked = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type PickedPath = Rc<dyn Fn(&[usize], &mut Window, &mut App)>;
type RowView = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;
type PageName = Rc<dyn Fn(usize) -> SharedString>;

/// The upright line of ink that marks a chosen row.
fn mark(palette: &Palette) -> Div {
    div()
        .absolute()
        .left_0()
        .top(px(MARK_INSET))
        .bottom(px(MARK_INSET))
        .w(px(MARK))
        .rounded_full()
        .bg(palette.chosen)
}

/// The way to the page shown.
#[derive(IntoElement)]
pub struct Breadcrumb {
    id: ElementId,
    name: SharedString,
    steps: Vec<SharedString>,
    pick: Option<Picked>,
}

impl Breadcrumb {
    /// A breadcrumb named `name` for a screen reader ("Pfad") of `steps` from the top; the last is the page shown.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        steps: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            steps: steps.into_iter().map(Into::into).collect(),
            pick: None,
        }
    }

    /// Called with the step a click, Enter or Space goes back to.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

impl RenderOnce for Breadcrumb {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let last = self.steps.len().saturating_sub(1);
        let crumb_id = self.id.clone();
        let steps = self.steps.into_iter().enumerate().map(|(index, step)| {
            let pick = self.pick.clone();
            let crumb = if index == last || pick.is_none() {
                // The page shown is no way anywhere, nor is any step where nothing goes back: plain words.
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(step)
                    .into_any_element()
            } else {
                Link::new(
                    (
                        crumb_id.clone(),
                        SharedString::from(format!("step-{index}")),
                    ),
                    step,
                )
                .on_click(move |_, window, cx| {
                    if let Some(pick) = &pick {
                        pick(index, window, cx);
                    }
                })
                .into_any_element()
            };
            div()
                .flex()
                .items_center()
                .gap(px(CRUMB_GAP))
                .when(index > 0, |step| {
                    step.child(
                        Icon::new(IconName::ChevronRight)
                            .small()
                            .text_color(palette.quiet),
                    )
                })
                .child(crumb)
        });
        div()
            .id(self.id)
            .role(Role::Navigation)
            .aria_label(self.name)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(CRUMB_GAP))
            .text_sm()
            .text_color(palette.ink)
            .children(steps)
    }
}

/// The pages a pagination shows when `shown` of `count` is shown: the first, the last, and those around the one shown;
/// `None` stands for the pages between, as "…". A single page between is shown itself, not as "…".
pub(crate) fn pages_shown(shown: usize, count: usize) -> Vec<Option<usize>> {
    if count == 0 {
        return Vec::new();
    }
    let shown = shown.min(count - 1);
    let low = shown.saturating_sub(PAGES_AROUND);
    let high = (shown + PAGES_AROUND).min(count - 1);
    let mut pages = Vec::new();
    let mut next = 0;
    for page in [0]
        .into_iter()
        .chain(low..=high)
        .chain(std::iter::once(count - 1))
    {
        if page < next {
            continue;
        }
        match page - next {
            0 => {}
            1 => pages.push(Some(next)),
            _ => pages.push(None),
        }
        pages.push(Some(page));
        next = page + 1;
    }
    pages
}

/// Pages of a long list.
#[derive(IntoElement)]
pub struct Pagination {
    id: ElementId,
    name: SharedString,
    count: usize,
    shown: usize,
    previous: SharedString,
    next: SharedString,
    page_name: Option<PageName>,
    pick: Option<Picked>,
}

impl Pagination {
    /// Pages named `name` for a screen reader ("Seiten"), `count` of them, the first shown; `previous` and `next` name
    /// the keys to the page before and after ("Vorige Seite").
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        count: usize,
        previous: impl Into<SharedString>,
        next: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            count,
            shown: 0,
            previous: previous.into(),
            next: next.into(),
            page_name: None,
            pick: None,
        }
    }

    /// What a screen reader hears for a page's key, from the page counted from 1 ("Seite 5"); unless told, its
    /// number.
    pub fn page_name(mut self, name: impl Fn(usize) -> SharedString + 'static) -> Self {
        self.page_name = Some(Rc::new(name));
        self
    }

    /// The page shown, counted from 0.
    pub fn shown(mut self, shown: usize) -> Self {
        self.shown = shown;
        self
    }

    /// Called with the page a click, Enter or Space asks for, counted from 0.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

impl RenderOnce for Pagination {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let count = self.count;
        let shown = self.shown.min(count.saturating_sub(1));
        let go = |to: Option<usize>, pick: Option<Picked>| {
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                if let (Some(to), Some(pick)) = (to, &pick) {
                    pick(to, window, cx);
                }
            }
        };
        let before = shown.checked_sub(1);
        let after = (shown + 1 < count).then_some(shown + 1);
        let pages =
            pages_shown(shown, count)
                .into_iter()
                .enumerate()
                .map(|(place, page)| match page {
                    Some(page) => Key::new(
                        (self.id.clone(), SharedString::from(format!("page-{page}"))),
                        (page + 1).to_string(),
                    )
                    .quiet()
                    .chosen(page == shown)
                    .when_some(self.page_name.as_ref(), |key, name| {
                        key.spoken(name(page + 1))
                    })
                    .on_click(go(Some(page), self.pick.clone()))
                    .into_any_element(),
                    None => div()
                        .id((self.id.clone(), SharedString::from(format!("gap-{place}"))))
                        .px(px(PAGES_GAP))
                        .text_color(palette.quiet)
                        .child("…")
                        .into_any_element(),
                });
        div()
            .id(self.id.clone())
            .role(Role::Navigation)
            .aria_label(self.name)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(PAGES_GAP))
            .child(
                Key::icon_only(
                    (self.id.clone(), "previous"),
                    IconName::ChevronLeft,
                    self.previous,
                )
                .quiet()
                .disabled(before.is_none())
                .on_click(go(before, self.pick.clone())),
            )
            .children(pages)
            .child(
                Key::icon_only((self.id.clone(), "next"), IconName::ChevronRight, self.next)
                    .quiet()
                    .disabled(after.is_none())
                    .on_click(go(after, self.pick)),
            )
    }
}

/// The steps of a task.
#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    name: SharedString,
    steps: Vec<SharedString>,
    at: usize,
    pick: Option<Picked>,
}

impl Stepper {
    /// A stepper named `name` for a screen reader ("Schritte") of `steps`, the first at hand.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        steps: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            steps: steps.into_iter().map(Into::into).collect(),
            at: 0,
            pick: None,
        }
    }

    /// The step at hand, counted from 0: those before it are done.
    pub fn at(mut self, at: usize) -> Self {
        self.at = at;
        self
    }

    /// Called with a step done that a click, Enter or Space goes back to: then the steps done are keys.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

impl RenderOnce for Stepper {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let at = self.at;
        let count = self.steps.len();
        let steps: Vec<AnyElement> = self
            .steps
            .into_iter()
            .enumerate()
            .map(|(index, label)| {
                let done = index < at;
                let here = index == at;
                let (ground, ink) = match (done, here) {
                    (_, true) => (palette.chosen, palette.chosen_ink),
                    (true, _) => (palette.well, palette.ink),
                    _ => (gpui_kit::transparent_black(), palette.quiet),
                };
                let id =
                    ElementId::from((self.id.clone(), SharedString::from(format!("step-{index}"))));
                let back = self.pick.clone().filter(|_| done);
                let focus = back.as_ref().map(|_| focus_of(&id, window, cx));
                let focused = focus.as_ref().is_some_and(|focus| focus.is_focused(window));
                let sign = div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(STEP_SIGN))
                    .rounded_full()
                    .bg(ground)
                    .border_1()
                    .border_color(if here || done { ground } else { line(&palette) })
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .map(|sign| {
                        if done {
                            sign.child(Icon::new(IconName::Check).small())
                        } else {
                            sign.child((index + 1).to_string())
                        }
                    });
                let step = div()
                    .id(id.clone())
                    .aria_label(label.clone())
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(STEP_GAP))
                    .text_sm()
                    .text_color(if here || done {
                        palette.ink
                    } else {
                        palette.quiet
                    })
                    .when(here, |step| step.font_weight(FontWeight::MEDIUM))
                    .when_some(focus.zip(back), |step, (focus, back)| {
                        let (on_key, on_click) = (back.clone(), back);
                        // A step done is a key back to it, a stop for the Tab key.
                        step.role(Role::Button)
                            .track_focus(&focus.tab_stop(true))
                            .cursor_pointer()
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                on_click(index, window, cx);
                            })
                            .on_key_down(move |event, window, cx| {
                                let key = event.keystroke.key.as_str();
                                if matches!(key, "enter" | "space")
                                    && !event.keystroke.modifiers.modified()
                                {
                                    cx.stop_propagation();
                                    on_key(index, window, cx);
                                }
                            })
                    })
                    .keyed_ring(focused, window, cx)
                    .child(sign)
                    .child(label);
                div()
                    .id((id, "item"))
                    .role(Role::ListItem)
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(STEP_GAP))
                    .child(step)
                    .when(index + 1 < count, |row| {
                        row.child(div().w(px(STEP_LINE)).h(px(STEP_RULE)).bg(if done {
                            palette.ink
                        } else {
                            line(&palette)
                        }))
                    })
                    .into_any_element()
            })
            .collect();
        div()
            .id(self.id)
            .role(Role::List)
            .aria_label(self.name)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(STEP_GAP))
            .children(steps)
    }
}

/// A row of a tree, and the rows it holds.
#[derive(Clone, Debug)]
pub struct TreeItem {
    label: SharedString,
    icon: Option<IconName>,
    children: Vec<TreeItem>,
}

impl TreeItem {
    /// A row that says `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            children: Vec::new(),
        }
    }

    /// A sign before its words.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The rows it holds.
    pub fn children(mut self, children: impl IntoIterator<Item = TreeItem>) -> Self {
        self.children = children.into_iter().collect();
        self
    }
}

/// A row of the tree as it is shown: its way from the top, how deep it lies, whether it holds rows and is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Shown {
    pub path: Vec<usize>,
    pub depth: usize,
    pub holds: bool,
    pub open: bool,
}

/// The rows of `items` that are shown while those in `open` are open, top to bottom.
pub(crate) fn shown_rows(items: &[TreeItem], open: &HashSet<Vec<usize>>) -> Vec<Shown> {
    fn walk(
        items: &[TreeItem],
        open: &HashSet<Vec<usize>>,
        path: &mut Vec<usize>,
        rows: &mut Vec<Shown>,
    ) {
        for (index, item) in items.iter().enumerate() {
            path.push(index);
            let holds = !item.children.is_empty();
            let is_open = holds && open.contains(path);
            rows.push(Shown {
                path: path.clone(),
                depth: path.len() - 1,
                holds,
                open: is_open,
            });
            if is_open {
                walk(&item.children, open, path, rows);
            }
            path.pop();
        }
    }
    let mut rows = Vec::new();
    walk(items, open, &mut Vec::new(), &mut rows);
    rows
}

/// The item at `path` among `items`.
fn item_at<'a>(items: &'a [TreeItem], path: &[usize]) -> Option<&'a TreeItem> {
    let (first, rest) = path.split_first()?;
    let item = items.get(*first)?;
    if rest.is_empty() {
        Some(item)
    } else {
        item_at(&item.children, rest)
    }
}

/// What a key asks of a tree whose ring is on row `at` of `rows`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TreeAsked {
    /// The ring to this row.
    Ring(usize),
    /// This row opened, or closed.
    Open(Vec<usize>, bool),
    /// The row under the ring chosen.
    Choose,
}

/// What `key` asks of a tree with the ring on `at` among `rows`.
pub(crate) fn tree_asked(rows: &[Shown], at: usize, key: &str) -> Option<TreeAsked> {
    let row = rows.get(at)?;
    match key {
        "down" => (at + 1 < rows.len()).then(|| TreeAsked::Ring(at + 1)),
        "up" => at.checked_sub(1).map(TreeAsked::Ring),
        "home" => Some(TreeAsked::Ring(0)),
        "end" => Some(TreeAsked::Ring(rows.len() - 1)),
        "right" if row.holds && !row.open => Some(TreeAsked::Open(row.path.clone(), true)),
        "right" if row.open => Some(TreeAsked::Ring(at + 1)),
        "left" if row.open => Some(TreeAsked::Open(row.path.clone(), false)),
        "left" => {
            let parent = &row.path[..row.path.len() - 1];
            rows.iter()
                .position(|other| other.path == parent)
                .map(TreeAsked::Ring)
        }
        "enter" | "space" => Some(TreeAsked::Choose),
        _ => None,
    }
}

/// What a tree keeps from frame to frame.
#[derive(Default)]
struct TreeState {
    open: HashSet<Vec<usize>>,
    /// The row under the ring of the keys, by its way from the top.
    ring: Vec<usize>,
    /// The row chosen when last drawn: when the app chooses another, the rows above it open and the ring goes there.
    seen: Option<Vec<usize>>,
}

/// The place among `rows` of the row under the ring at `ring`: if that row is hidden, the nearest shown row above it.
pub(crate) fn ring_at(rows: &[Shown], ring: &[usize]) -> usize {
    (0..=ring.len())
        .rev()
        .find_map(|depth| rows.iter().position(|row| row.path == ring[..depth]))
        .unwrap_or(0)
}

/// Rows that hold rows.
#[derive(IntoElement)]
pub struct Tree {
    id: ElementId,
    name: SharedString,
    items: Vec<TreeItem>,
    chosen: Option<Vec<usize>>,
    pick: Option<PickedPath>,
}

impl Tree {
    /// A tree named `name` for a screen reader ("Ordner") of `items`, all closed, nothing chosen.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        items: impl IntoIterator<Item = TreeItem>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            items: items.into_iter().collect(),
            chosen: None,
            pick: None,
        }
    }

    /// The row chosen, by its way from the top: `[1, 0]` is the first row in the second.
    pub fn chosen(mut self, path: Option<Vec<usize>>) -> Self {
        self.chosen = path;
        self
    }

    /// Called with the way to the row a click, Enter or Space chooses.
    pub fn on_pick(mut self, pick: impl Fn(&[usize], &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

impl RenderOnce for Tree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let chosen = self.chosen.clone();
        let state =
            window.use_keyed_state((self.id.clone(), "tree"), cx, |_, _| TreeState::default());
        // The app chose another row: the rows above it open, so it is seen, and the ring goes there.
        if state.read(cx).seen != chosen {
            state.update(cx, |state, _| {
                if let Some(path) = &chosen {
                    for depth in 1..path.len() {
                        state.open.insert(path[..depth].to_vec());
                    }
                    state.ring = path.clone();
                }
                state.seen = chosen.clone();
            });
        }
        let items = Rc::new(self.items);
        let rows = shown_rows(&items, &state.read(cx).open);
        let ring = ring_at(&rows, &state.read(cx).ring);
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let toggle = |state: &Entity<TreeState>, path: Vec<usize>, open: bool, cx: &mut App| {
            state.update(cx, |state, cx| {
                if open {
                    state.open.insert(path);
                } else {
                    state.open.remove(&path);
                }
                cx.notify();
            });
        };
        let elements: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(at, row)| {
                let Some(item) = item_at(&items, &row.path) else {
                    return div().into_any_element();
                };
                let here = chosen.as_deref() == Some(row.path.as_slice());
                let (path, opening, chevron_focus) =
                    (row.path.clone(), state.clone(), focus.clone());
                let (picked, ringed, focus) = (self.pick.clone(), state.clone(), focus.clone());
                let (holds, open) = (row.holds, row.open);
                let chevron = div()
                    .id(("chevron", at))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(CHEVRON_SIDE))
                    .when(holds, |chevron| {
                        let path = path.clone();
                        chevron
                            .child(
                                Icon::new(IconName::ChevronRight)
                                    .small()
                                    .text_color(palette.quiet)
                                    .rotate(radians(if open { QUARTER_TURN } else { 0. })),
                            )
                            // The chevron opens and closes; the row's words choose. The keys go on from its row.
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                window.focus(&chevron_focus, cx);
                                opening.update(cx, |state, _| state.ring = path.clone());
                                toggle(&opening, path.clone(), !open, cx);
                            })
                    });
                div()
                    .id(("row", at))
                    .role(Role::TreeItem)
                    .aria_label(item.label.clone())
                    .aria_level(row.depth + 1)
                    .when(holds, |row| row.aria_expanded(open))
                    .aria_selected(here)
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(ROW_GAP))
                    .h(px(ROW_HEIGHT))
                    .pl(px(ROW_PAD + INDENT * row.depth as f32))
                    .pr(px(ROW_PAD))
                    .rounded(px(ROW_CORNER))
                    .text_sm()
                    .text_color(palette.ink)
                    .when(here, |row| row.bg(palette.well).child(mark(&palette)))
                    .when(!here, |row| row.hover(move |style| style.bg(palette.well)))
                    .cursor_pointer()
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        window.focus(&focus, cx);
                        ringed.update(cx, |state, cx| {
                            state.ring = path.clone();
                            cx.notify();
                        });
                        if let Some(pick) = &picked {
                            pick(&path, window, cx);
                        }
                    })
                    .keyed_ring(focused && at == ring, window, cx)
                    .child(chevron)
                    .children(
                        item.icon
                            .map(|icon| Icon::new(icon).small().text_color(palette.quiet)),
                    )
                    .child(div().flex_1().truncate().child(item.label.clone()))
                    .into_any_element()
            })
            .collect();
        let (keyed, pick, all) = (state, self.pick, Rc::clone(&items));
        div()
            .id(self.id)
            .role(Role::Tree)
            .aria_label(self.name)
            // The tree is one stop for the Tab key; the arrows go on from there.
            .track_focus(&focus.clone().tab_stop(true))
            .flex()
            .flex_col()
            .on_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                // Read as it stands now: a key held down asks again before the tree is drawn again.
                let (rows, ring) = {
                    let state = keyed.read(cx);
                    let rows = shown_rows(&all, &state.open);
                    let ring = ring_at(&rows, &state.ring);
                    (rows, ring)
                };
                let asked = tree_asked(&rows, ring, event.keystroke.key.as_str());
                // Without a way to choose, Enter and Space are not the tree's.
                if asked == Some(TreeAsked::Choose) && pick.is_none() {
                    return;
                }
                match asked {
                    Some(TreeAsked::Ring(to)) => keyed.update(cx, |state, cx| {
                        state.ring = rows[to].path.clone();
                        cx.notify();
                    }),
                    Some(TreeAsked::Open(path, open)) => toggle(&keyed, path, open, cx),
                    Some(TreeAsked::Choose) => {
                        if let (Some(pick), Some(row)) = (&pick, rows.get(ring)) {
                            pick(&row.path, window, cx);
                        }
                    }
                    None => return,
                }
                cx.stop_propagation();
            })
            .children(elements)
    }
}

/// A list of very many rows of one height, of which only those in sight are drawn.
#[derive(IntoElement)]
pub struct LongList {
    id: ElementId,
    name: SharedString,
    count: usize,
    row: RowView,
    chosen: Option<usize>,
    height: f32,
    pick: Option<Picked>,
}

impl LongList {
    /// A list named `name` for a screen reader ("Stimmen") of `count` rows, each drawn by `row` when it comes into
    /// sight — its words, laid out in a row [`ROW_HEIGHT`] high.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        count: usize,
        row: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            count,
            row: Rc::new(row),
            chosen: None,
            height: LIST_HEIGHT,
            pick: None,
        }
    }

    /// The row chosen.
    pub fn chosen(mut self, row: Option<usize>) -> Self {
        self.chosen = row;
        self
    }

    /// Its height, px: what does not fit scrolls.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Called with the row a click or a key chooses.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

/// Where the ring of the keys stands in a long list.
#[derive(Default)]
struct ListRing {
    ring: Option<usize>,
    /// The row chosen when last drawn: when the app chooses another, the ring goes there.
    seen: Option<usize>,
}

/// The row `key` chooses in a list of `count` with `from` chosen.
pub(crate) fn list_step(from: Option<usize>, count: usize, key: &str) -> Option<usize> {
    let last = count.checked_sub(1)?;
    // Nothing chosen yet: the keys that go down start at the top, those that go up at the bottom.
    let Some(from) = from else {
        return match key {
            "down" | "pagedown" | "home" => Some(0),
            "up" | "pageup" | "end" => Some(last),
            _ => None,
        };
    };
    let to = match key {
        "down" => from + 1,
        "up" => from.checked_sub(1)?,
        "pagedown" => from + PAGE_ROWS,
        "pageup" => from.saturating_sub(PAGE_ROWS),
        "home" => 0,
        "end" => last,
        _ => return None,
    };
    let to = to.min(last);
    (to != from).then_some(to)
}

impl RenderOnce for LongList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let scroll = window
            .use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| {
                UniformListScrollHandle::new()
            })
            .read(cx)
            .clone();
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let (count, chosen) = (self.count, self.chosen);
        // The row under the ring of the keys: the chosen one, unless the keys went on; also in a list nothing is
        // chosen in, where they only scroll.
        let ringed =
            window.use_keyed_state((self.id.clone(), "ring"), cx, |_, _| ListRing::default());
        if ringed.read(cx).seen != chosen {
            ringed.update(cx, |state, _| {
                state.seen = chosen;
                state.ring = chosen;
            });
        }
        let ring = ringed.read(cx).ring;
        let (row, pick) = (self.row, self.pick.clone());
        let clicked_focus = focus.clone();
        let list = uniform_list(
            (self.id.clone(), "rows"),
            count,
            move |range, window, cx| {
                range
                    .map(|index| {
                        let here = chosen == Some(index);
                        let (pick, focus) = (pick.clone(), clicked_focus.clone());
                        div()
                            .id(("row", index))
                            .role(Role::ListBoxOption)
                            .aria_selected(here)
                            .relative()
                            .w_full()
                            .flex()
                            .items_center()
                            .h(px(ROW_HEIGHT))
                            .px(px(ROW_PAD))
                            .rounded(px(ROW_CORNER))
                            .text_sm()
                            .when(here, |row| row.bg(palette.well).child(mark(&palette)))
                            .when(!here && pick.is_some(), |row| {
                                row.hover(move |style| style.bg(palette.well))
                            })
                            .when_some(pick, |row, pick| {
                                row.cursor_pointer().on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    window.focus(&focus, cx);
                                    pick(index, window, cx);
                                })
                            })
                            .keyed_ring(focused && ring == Some(index), window, cx)
                            .child(row(index, window, cx))
                    })
                    .collect()
            },
        )
        .track_scroll(&scroll)
        .w_full()
        .h(px(self.height));
        let (keyed, pick) = (scroll.clone(), self.pick);
        div()
            .id(self.id)
            .role(Role::ListBox)
            .aria_label(self.name)
            .w_full()
            // One stop for the Tab key, also where nothing can be chosen: the keys scroll it.
            .track_focus(&focus.clone().tab_stop(true))
            .on_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                // Read as it stands now: a key held down asks again before the list is drawn again.
                let from = ringed.read(cx).ring;
                let Some(to) = list_step(from, count, event.keystroke.key.as_str()) else {
                    return;
                };
                cx.stop_propagation();
                ringed.update(cx, |state, cx| {
                    state.ring = Some(to);
                    cx.notify();
                });
                keyed.scroll_to_item(to, ScrollStrategy::Nearest);
                if let Some(pick) = &pick {
                    pick(to, window, cx);
                }
            })
            // Nothing under the ring yet: the ring is round the list.
            .keyed_ring(focused && ring.is_none(), window, cx)
            .text_color(palette.ink)
            .when(count == 0, |list| list.opacity(DISABLED))
            .child(list)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{
        Shown, TreeAsked, TreeItem, list_step, pages_shown, ring_at, shown_rows, tree_asked,
    };

    #[test]
    fn pages_show_the_ends_and_the_neighbours_with_gaps_between() {
        assert_eq!(pages_shown(0, 0), vec![]);
        assert_eq!(pages_shown(0, 1), vec![Some(0)]);
        assert_eq!(
            pages_shown(5, 20),
            vec![Some(0), None, Some(4), Some(5), Some(6), None, Some(19)]
        );
        assert_eq!(
            pages_shown(2, 20),
            vec![Some(0), Some(1), Some(2), Some(3), None, Some(19)],
            "a single page between is shown itself"
        );
        assert_eq!(pages_shown(0, 3), vec![Some(0), Some(1), Some(2)]);
        assert_eq!(pages_shown(19, 20), vec![Some(0), None, Some(18), Some(19)]);
    }

    fn tree() -> Vec<TreeItem> {
        vec![
            TreeItem::new("Projekte").children([TreeItem::new("Hauch"), TreeItem::new("Lirvel")]),
            TreeItem::new("Notizen"),
        ]
    }

    #[test]
    fn a_closed_row_hides_what_it_holds() {
        let closed = shown_rows(&tree(), &HashSet::new());
        assert_eq!(closed.len(), 2);
        let open = shown_rows(&tree(), &HashSet::from([vec![0]]));
        assert_eq!(
            open.iter().map(|row| row.path.clone()).collect::<Vec<_>>(),
            vec![vec![0], vec![0, 0], vec![0, 1], vec![1]]
        );
        assert_eq!(open[1].depth, 1);
    }

    #[test]
    fn right_opens_and_goes_in_and_left_closes_and_goes_out() {
        let closed = shown_rows(&tree(), &HashSet::new());
        assert_eq!(
            tree_asked(&closed, 0, "right"),
            Some(TreeAsked::Open(vec![0], true))
        );
        let open: Vec<Shown> = shown_rows(&tree(), &HashSet::from([vec![0]]));
        assert_eq!(tree_asked(&open, 0, "right"), Some(TreeAsked::Ring(1)));
        assert_eq!(tree_asked(&open, 2, "left"), Some(TreeAsked::Ring(0)));
        assert_eq!(
            tree_asked(&open, 0, "left"),
            Some(TreeAsked::Open(vec![0], false))
        );
        assert_eq!(tree_asked(&open, 3, "down"), None);
        assert_eq!(
            tree_asked(&open, 3, "left"),
            None,
            "a row at the top has none above it"
        );
    }

    #[test]
    fn a_ring_on_a_hidden_row_stands_on_the_row_above_it() {
        let closed = shown_rows(&tree(), &HashSet::new());
        assert_eq!(ring_at(&closed, &[0, 1]), 0);
        assert_eq!(ring_at(&closed, &[1]), 1);
        assert_eq!(ring_at(&closed, &[]), 0);
    }

    #[test]
    fn the_long_list_steps_and_pages_but_never_past_its_ends() {
        assert_eq!(list_step(None, 100, "down"), Some(0));
        assert_eq!(list_step(None, 100, "end"), Some(99));
        assert_eq!(list_step(Some(0), 100, "up"), None);
        assert_eq!(list_step(Some(5), 100, "pagedown"), Some(15));
        assert_eq!(list_step(Some(95), 100, "pagedown"), Some(99));
        assert_eq!(list_step(Some(99), 100, "down"), None);
        assert_eq!(list_step(Some(3), 100, "end"), Some(99));
        assert_eq!(list_step(Some(0), 0, "down"), None);
    }
}
