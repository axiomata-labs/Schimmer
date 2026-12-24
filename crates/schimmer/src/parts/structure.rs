//! Structure and ways. The breadcrumb: the way from the top to the page shown, each step a link back, the last the
//! page itself. Pages of a long list (pagination): the page shown among its neighbours, the first and the last, with
//! "…" for those between, and keys to the page before and after. The stepper: the steps of a task in a row, those done
//! ticked and a way back to them, the one at hand wearing the ink. The tree: rows that hold rows, opened and closed;
//! one stop for the Tab key, ↑ ↓ from row to row, → opens a row or goes into it, ← closes it or goes to the row above
//! it, Enter or Space chooses. The long list: thousands of rows of one height, of which only those in sight are drawn;
//! one stop for the Tab key, ↑ ↓ Page Up Page Down Home End choose and keep the chosen one in sight.
//!
//! A chosen row — in the tree, in the long list — looks as one in the table does: a well and an upright line of ink. On
//! a [`super::Shelf`] it lies on a card, as the shelf's own rows do.

use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::spring;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::shelf::on_shelf;
use super::{DISABLED, Key, Link, beside_root, focus_of, grown, line};
use crate::motion::TURN;
use crate::ring::KeyedRing as _;
use crate::shell::{OnCard, Palette};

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
/// Where a row dragged over another lands: before it in its top share, after it in its bottom share, into it between.
const ZONE_EDGE: f32 = 0.25;
/// The line that shows where a dragged row lands: its thickness, px.
const LANDING: f32 = 2.;
/// How many rows Page Up and Page Down go at once in the long list.
const PAGE_ROWS: usize = 10;

type Picked = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type PickedPath = Rc<dyn Fn(&[usize], &mut Window, &mut App)>;
type MovedRow = Rc<dyn Fn(&TreeMove, &mut Window, &mut App)>;
type OpenedRow = Rc<dyn Fn(&[usize], bool, &mut Window, &mut App)>;
type RowView = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;
type PageName = Rc<dyn Fn(usize) -> SharedString>;

/// The upright line of ink that marks a chosen row.
pub(super) fn mark(palette: &Palette) -> Div {
    div()
        .absolute()
        .left_0()
        .top(grown(MARK_INSET))
        .bottom(grown(MARK_INSET))
        .w(grown(MARK))
        .rounded_full()
        .bg(palette.chosen)
}

/// `row` as it lies where it is chosen (`here`) or is not: on its list's ground with a well and the line of ink, on a
/// shelf (`shelved`) as a card, for whose edge every row there keeps the room.
fn lies<E: Styled + ParentElement>(row: E, here: bool, shelved: bool, palette: &Palette) -> E {
    match (here, shelved) {
        (true, true) => palette.lifted(row),
        (true, false) => row.bg(palette.well).child(mark(palette)),
        (false, true) => row.border_1().border_color(transparent_black()),
        (false, false) => row,
    }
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
                .gap(grown(CRUMB_GAP))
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
            .gap(grown(CRUMB_GAP))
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
                        .px(grown(PAGES_GAP))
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
            .gap(grown(PAGES_GAP))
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
                    .size(grown(STEP_SIGN))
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
                    .gap(grown(STEP_GAP))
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
                    .gap(grown(STEP_GAP))
                    .child(step)
                    .when(index + 1 < count, |row| {
                        row.child(div().w(grown(STEP_LINE)).h(grown(STEP_RULE)).bg(if done {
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
            .gap(grown(STEP_GAP))
            .children(steps)
    }
}

/// A row of a tree, and the rows it holds.
#[derive(Clone, Debug)]
pub struct TreeItem {
    label: SharedString,
    icon: Option<IconName>,
    children: Vec<TreeItem>,
    leaf: bool,
    branch: bool,
    /// Whether its rows were given — none, it may be: a branch read and found empty.
    given: bool,
    faint: bool,
    /// What names it among the rows beside it, whatever its place.
    key: Option<SharedString>,
}

impl TreeItem {
    /// A row that says `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            children: Vec::new(),
            leaf: false,
            branch: false,
            given: false,
            faint: false,
            key: None,
        }
    }

    /// What names it among the rows beside it, whatever its place — a file's name: unique among them (a key two rows
    /// share names neither). With keys, what is open, the ring and the row chosen stay on their rows when rows come or
    /// go before them; a row whose key is gone is closed. Without, they keep to places — among all the rows beside
    /// them, so give every row beside a keyed one a key too.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// It holds rows even while none are given: it opens, and while open until its rows are given
    /// ([`Self::children`], none if it was read and found empty) it shows that they are coming
    /// ([`Tree::loading_label`]) — a folder whose entries the app reads once it is opened ([`Tree::on_open`]). A row
    /// moved into it before they are given is told as its first; the app puts it among them once they are read.
    pub fn branch(mut self) -> Self {
        self.branch = true;
        self
    }

    /// Drawn fainter: there, but set aside — a file a `.gitignore` leaves out.
    pub fn faint(mut self) -> Self {
        self.faint = true;
        self
    }

    /// It holds no rows, ever — a file among folders: a row moved is never put into it.
    pub fn leaf(mut self) -> Self {
        self.leaf = true;
        self
    }

    /// A sign before its words.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The rows it holds — for a branch, once they were read, none if it is empty.
    pub fn children(mut self, children: impl IntoIterator<Item = TreeItem>) -> Self {
        self.children = children.into_iter().collect();
        self.given = true;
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
            let holds = !item.children.is_empty() || item.branch;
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
        // Into its first row — none yet in a branch whose rows are still coming.
        "right" if row.open => rows
            .get(at + 1)
            .filter(|next| next.path.starts_with(&row.path) && next.path.len() > row.path.len())
            .map(|_| TreeAsked::Ring(at + 1)),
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

/// A row of a tree moved: where it stood, and where it stands once it left that place — the app takes it out at
/// `from` and puts it in at `to`, both ways from the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeMove {
    /// Where the row stood.
    pub from: Vec<usize>,
    /// Where it stands once it left `from`: the app takes it out at `from` first, then puts it in here.
    pub to: Vec<usize>,
}

/// Where on a row a dragged row lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Zone {
    Before,
    Into,
    After,
}

/// The zone at `y` px into a row `height` px high.
pub(crate) fn zone_at(y: f32, height: f32) -> Zone {
    if y < height * ZONE_EDGE {
        Zone::Before
    } else if y > height * (1. - ZONE_EDGE) {
        Zone::After
    } else {
        Zone::Into
    }
}

/// Where a row dropped on `row` in `zone` goes, as the tree stands now: into a row as its last, after an open row as
/// its first — the rows it holds stand under it —, else before or after it beside it.
pub(crate) fn dropped_at(row: &Shown, zone: Zone, children: usize) -> Vec<usize> {
    let (parent, last) = row.path.split_at(row.path.len() - 1);
    let mut to = parent.to_vec();
    match zone {
        Zone::Before => to.push(last[0]),
        Zone::After if row.open => return [row.path.as_slice(), &[0]].concat(),
        Zone::After => to.push(last[0] + 1),
        Zone::Into => return [row.path.as_slice(), &[children]].concat(),
    }
    to
}

/// Where a row from `from` put at `at` — a way in the tree as it stands — stands once it left its own place; `None`
/// where it would go into itself or stay where it is.
pub(crate) fn moved_to(from: &[usize], at: &[usize]) -> Option<Vec<usize>> {
    if at.starts_with(from) {
        return None;
    }
    let mut to = at.to_vec();
    let depth = from.len() - 1;
    // A row that stood before it among the same rows leaves a gap the rows after it close.
    if to.len() > depth && to[..depth] == from[..depth] && to[depth] > from[depth] {
        to[depth] -= 1;
    }
    (to != from).then_some(to)
}

/// Where ⌥ and an arrow move the row at `from` among `items`: ↑ ↓ among the rows beside it, → into the row before
/// it as its last, ← out of its row to stand after it. As the tree stands now; `None` where it cannot go.
pub(crate) fn keyed_move(items: &[TreeItem], from: &[usize], key: &str) -> Option<Vec<usize>> {
    let (parent, last) = from.split_at(from.len() - 1);
    let index = last[0];
    let siblings = if parent.is_empty() {
        items.len()
    } else {
        item_at(items, parent)?.children.len()
    };
    let at = match key {
        "up" => [parent, &[index.checked_sub(1)?]].concat(),
        "down" if index + 1 < siblings => [parent, &[index + 2]].concat(),
        "right" => {
            let before = [parent, &[index.checked_sub(1)?]].concat();
            let into = item_at(items, &before)?;
            if into.leaf {
                return None;
            }
            let held = into.children.len();
            [before.as_slice(), &[held]].concat()
        }
        "left" => {
            let (above, place) = parent.split_at(parent.len().checked_sub(1)?);
            [above, &[place[0] + 1]].concat()
        }
        _ => return None,
    };
    moved_to(from, &at)
}

/// Where the row at `path` stands once the row at `from` moved to `to`: the rows it held go with it, the others close
/// the gap it left and make room where it went. Keeps what is open and the ring on the same rows.
pub(crate) fn remapped(path: &[usize], from: &[usize], to: &[usize]) -> Vec<usize> {
    if path.starts_with(from) {
        return [to, &path[from.len()..]].concat();
    }
    let mut path = path.to_vec();
    let left = from.len() - 1;
    if path.len() > left && path[..left] == from[..left] && path[left] > from[left] {
        path[left] -= 1;
    }
    let came = to.len() - 1;
    if path.len() > came && path[..came] == to[..came] && path[came] >= to[came] {
        path[came] += 1;
    }
    path
}

/// Tells the app a row moved, and keeps what is open and the ring on the same rows: the ring goes with the row, and
/// the row it went into opens.
fn row_moved(
    (state, items): (&Entity<TreeState>, &[TreeItem]),
    (moved, opened): (&MovedRow, Option<&OpenedRow>),
    from: Vec<usize>,
    to: Vec<usize>,
    window: &mut Window,
    cx: &mut App,
) {
    // The ways kept are made again on the rows as they stand once the app moved it.
    let after = moved_items(items, &from, &to);
    let newly = state.update(cx, |state, cx| {
        let open: HashSet<Vec<usize>> = state
            .open_at(items)
            .iter()
            .map(|path| remapped(path, &from, &to))
            .collect();
        // Ways into rows still coming are kept as they were: the move did not reach them.
        let coming: Vec<Vec<Step>> = state
            .open
            .iter()
            .filter(|steps| placed(items, steps).reach == Reach::Coming)
            .cloned()
            .collect();
        state.open = open.iter().map(|path| keyed(&after, path)).collect();
        state.open.extend(coming);
        let newly: Vec<Vec<usize>> = (1..to.len())
            .map(|depth| to[..depth].to_vec())
            .filter(|path| state.open_row(&after, path))
            .collect();
        state.ring_to(&after, &to);
        cx.notify();
        newly
    });
    moved(&TreeMove { from, to }, window, cx);
    // The rows it went into opened: told after the move, at their places once it is made.
    if let Some(opened) = opened {
        for path in &newly {
            opened(path, true, window, cx);
        }
    }
}

/// What a drag of a row carries: its tree, its way from the top and its words for the card that follows the pointer.
#[derive(Clone)]
struct RowCarried {
    tree: ElementId,
    from: Vec<usize>,
    label: SharedString,
    palette: Palette,
}

impl Render for RowCarried {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        beside_root(cx)
            .px(grown(ROW_PAD))
            .py(grown(ROW_GAP))
            .rounded(grown(ROW_CORNER))
            .bg(self.palette.card)
            .text_color(self.palette.card_ink)
            .shadow(self.palette.float_shadow())
            .text_sm()
            .child(self.label.clone())
    }
}

/// A step of the way to a row as the tree keeps it: the row's key among those beside it, or its place where it has
/// none.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Step {
    Key(SharedString),
    At(usize),
}

/// The way to the row at `path` among `items`, by keys where the rows have them; past what `items` hold, by places.
pub(crate) fn keyed(items: &[TreeItem], path: &[usize]) -> Vec<Step> {
    let mut level = Some(items);
    path.iter()
        .map(|&at| {
            let rows = level.unwrap_or_default();
            let item = rows.get(at);
            level = item.map(|item| item.children.as_slice());
            // A key that names more than one row beside it names none: that row keeps to its place.
            let key = item.and_then(|item| item.key.clone()).filter(|key| {
                rows.iter()
                    .filter(|row| row.key.as_ref() == Some(key))
                    .count()
                    == 1
            });
            match key {
                Some(key) => Step::Key(key),
                None => Step::At(at),
            }
        })
        .collect()
}

/// Where a kept way leads among `items`: the places as far as it is found, and why it ends there.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Placed {
    pub path: Vec<usize>,
    pub reach: Reach,
}

/// How far a kept way was found.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    /// To its row.
    Whole,
    /// Into a branch whose rows are still coming: it may lead on once they are given.
    Coming,
    /// Its row's key is gone from rows that were given — not from rows none of which are there yet.
    Gone,
}

/// Where the kept way `steps` leads among `items`.
pub(crate) fn placed(items: &[TreeItem], steps: &[Step]) -> Placed {
    let (mut level, mut given) = (items, true);
    let mut path = Vec::with_capacity(steps.len());
    for step in steps {
        let found = match step {
            Step::Key(key) => level.iter().position(|item| item.key.as_ref() == Some(key)),
            Step::At(at) => (*at < level.len()).then_some(*at),
        };
        let Some(at) = found else {
            // Only a key is known gone; a place past the end, or rows not there yet, may come.
            let gone = given && !level.is_empty() && matches!(step, Step::Key(_));
            let reach = if gone { Reach::Gone } else { Reach::Coming };
            return Placed { path, reach };
        };
        path.push(at);
        let item = &level[at];
        given = !item.branch || item.given;
        level = &item.children;
    }
    Placed {
        path,
        reach: Reach::Whole,
    }
}

/// What a tree keeps from frame to frame, by ways of keys ([`Step`]): rows that come or go before a row do not move
/// what is kept of it.
#[derive(Default)]
struct TreeState {
    /// Where a dragged row would land: the row it is over, and where on it.
    landing: Option<(Vec<Step>, Zone)>,
    open: HashSet<Vec<Step>>,
    /// The row under the ring of the keys.
    ring: Vec<Step>,
    /// The row chosen when last drawn: when the app chooses another, the rows above it open and the ring goes there.
    seen: Option<Vec<Step>>,
}

impl TreeState {
    /// The rows open among `items`, by their places.
    fn open_at(&self, items: &[TreeItem]) -> HashSet<Vec<usize>> {
        self.open
            .iter()
            .map(|steps| placed(items, steps))
            .filter(|found| found.reach == Reach::Whole)
            .map(|found| found.path)
            .collect()
    }

    /// The place of the row under the ring among `items` — of the row above it, where it is gone.
    fn ring_at(&self, items: &[TreeItem]) -> Vec<usize> {
        placed(items, &self.ring).path
    }

    /// Where a dragged row would land among `items`.
    fn landing_at(&self, items: &[TreeItem]) -> Option<(Vec<usize>, Zone)> {
        let (steps, zone) = self.landing.as_ref()?;
        let found = placed(items, steps);
        (found.reach == Reach::Whole).then_some((found.path, *zone))
    }

    /// Opens the row at `path` among `items`; whether it was closed.
    fn open_row(&mut self, items: &[TreeItem], path: &[usize]) -> bool {
        self.open.insert(keyed(items, path))
    }

    /// Closes the row at `path` among `items`.
    fn close_row(&mut self, items: &[TreeItem], path: &[usize]) {
        self.open.remove(&keyed(items, path));
    }

    /// The ring to the row at `path` among `items`.
    fn ring_to(&mut self, items: &[TreeItem], path: &[usize]) {
        self.ring = keyed(items, path);
    }

    /// Settles what is kept on `items` as they are now: the open rows that are gone are forgotten — a row of that
    /// key coming back later comes closed —, and the ways found are made again by keys, so a way into rows that
    /// came since is held by their keys too.
    fn settle(&mut self, items: &[TreeItem]) {
        self.open = self
            .open
            .drain()
            .filter_map(|steps| {
                let found = placed(items, &steps);
                // Only a way that kept a place may have a key there now; a way of keys stays as it is.
                let placeful = steps.iter().any(|step| matches!(step, Step::At(_)));
                match found.reach {
                    Reach::Whole if placeful => Some(keyed(items, &found.path)),
                    Reach::Whole | Reach::Coming => Some(steps),
                    Reach::Gone => None,
                }
            })
            .collect();
        let ring = placed(items, &self.ring);
        if ring.reach == Reach::Whole {
            self.ring = keyed(items, &ring.path);
        }
    }

    /// Whether the row chosen when last drawn is the row at `chosen` among `items` now.
    fn saw(&self, items: &[TreeItem], chosen: Option<&[usize]>) -> bool {
        match (&self.seen, chosen) {
            (None, None) => true,
            (Some(seen), Some(chosen)) => {
                let found = placed(items, seen);
                found.reach == Reach::Whole && found.path == chosen
            }
            _ => false,
        }
    }
}

/// `items` once the row at `from` was taken out and put in at `to`, as [`TreeMove`] tells it.
fn moved_items(items: &[TreeItem], from: &[usize], to: &[usize]) -> Vec<TreeItem> {
    fn rows_at<'a>(
        items: &'a mut Vec<TreeItem>,
        parent: &[usize],
    ) -> Option<&'a mut Vec<TreeItem>> {
        match parent.split_first() {
            None => Some(items),
            Some((first, rest)) => rows_at(&mut items.get_mut(*first)?.children, rest),
        }
    }
    let mut items = items.to_vec();
    let (Some((&taken, from_parent)), Some((&put, to_parent))) =
        (from.split_last(), to.split_last())
    else {
        return items;
    };
    let Some(row) = rows_at(&mut items, from_parent)
        .filter(|rows| taken < rows.len())
        .map(|rows| rows.remove(taken))
    else {
        return items;
    };
    if let Some(rows) = rows_at(&mut items, to_parent) {
        rows.insert(put.min(rows.len()), row);
    }
    items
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
    moved: Option<MovedRow>,
    opened: Option<OpenedRow>,
    open_at_start: HashSet<Vec<usize>>,
    loading: Option<SharedString>,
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
            moved: None,
            opened: None,
            open_at_start: HashSet::new(),
            loading: None,
        }
    }

    /// Called with the way to a row and whether it opened or closed — by its chevron, by → and ←, or because the app
    /// chose a row inside it ([`Tree::chosen`]) or a row was moved into it. A row that holds rows not yet given
    /// ([`TreeItem::branch`]) is filled from here: the app reads them and draws again; what is open and the ring stay
    /// where they are.
    pub fn on_open(
        mut self,
        opened: impl Fn(&[usize], bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.opened = Some(Rc::new(opened));
        self
    }

    /// The rows open when the tree is first drawn, by their ways from the top: a tree drawn again as it was left. Its
    /// own after that — a tree of another id starts anew. [`Tree::on_open`] is not told of them: the app that names
    /// them reads what they hold itself.
    pub fn open_at_start(mut self, rows: impl IntoIterator<Item = Vec<usize>>) -> Self {
        self.open_at_start = rows.into_iter().collect();
        self
    }

    /// What an open row shows while what it holds is still coming: the library's own words without it.
    pub fn loading_label(mut self, label: impl Into<SharedString>) -> Self {
        self.loading = Some(label.into());
        self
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

    /// Called with what moved where when a row is dragged onto another — before it, into it, after it — or moved by
    /// ⌥ and an arrow: then rows can be moved. The app moves it and draws again; the ring and what is open go with
    /// it. A row the app keeps chosen ([`Tree::chosen`]) is the app's to move along.
    pub fn on_move(mut self, moved: impl Fn(&TreeMove, &mut Window, &mut App) + 'static) -> Self {
        self.moved = Some(Rc::new(moved));
        self
    }
}

impl RenderOnce for Tree {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let chosen = self.chosen.clone();
        let items = Rc::new(std::mem::take(&mut self.items));
        let start = std::mem::take(&mut self.open_at_start);
        let state = window.use_keyed_state((self.id.clone(), "tree"), cx, |_, _| TreeState {
            open: start.iter().map(|path| keyed(&items, path)).collect(),
            ..TreeState::default()
        });
        state.update(cx, |state, _| state.settle(&items));
        let opened = self.opened.clone();
        // The app chose another row: the rows above it open, so it is seen, and the ring goes there.
        if !state.read(cx).saw(&items, chosen.as_deref()) {
            let chosen_keyed = chosen.as_ref().map(|path| keyed(&items, path));
            let newly: Vec<Vec<usize>> = state.update(cx, |state, _| {
                let mut newly = Vec::new();
                if let Some(path) = &chosen {
                    for depth in 1..path.len() {
                        if state.open_row(&items, &path[..depth]) {
                            newly.push(path[..depth].to_vec());
                        }
                    }
                    state.ring_to(&items, path);
                }
                state.seen = chosen_keyed;
                newly
            });
            // Told after this frame: the app draws again from there, not while it is drawn.
            if let Some(opened) = opened.clone().filter(|_| !newly.is_empty()) {
                window.defer(cx, move |window, cx| {
                    for path in &newly {
                        opened(path, true, window, cx);
                    }
                });
            }
        }
        let rows = shown_rows(&items, &state.read(cx).open_at(&items));
        let ring = ring_at(&rows, &state.read(cx).ring_at(&items));
        let landing_now = state.read(cx).landing_at(&items);
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let toggled = Rc::clone(&items);
        let toggle = move |state: &Entity<TreeState>,
                           path: Vec<usize>,
                           open: bool,
                           window: &mut Window,
                           cx: &mut App| {
            state.update(cx, |state, cx| {
                if open {
                    state.open_row(&toggled, &path);
                } else {
                    state.close_row(&toggled, &path);
                }
                cx.notify();
            });
            if let Some(opened) = &opened {
                opened(&path, open, window, cx);
            }
        };
        let toggle = Rc::new(toggle);
        let shelved = on_shelf(cx);
        let loading = self
            .loading
            .clone()
            .unwrap_or_else(|| crate::lang::words().loading.into());
        let elements: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .flat_map(|(at, row)| {
                let Some(item) = item_at(&items, &row.path) else {
                    return vec![div().into_any_element()];
                };
                // An open row whose rows are still coming says so under it, a step in; the keys pass it by.
                let coming = (row.open && item.branch && !item.given).then(|| {
                    div()
                        .id(("loading", at))
                        // A screen reader hears that the row's rows are coming.
                        .role(Role::Status)
                        .aria_label(loading.clone())
                        .flex()
                        .items_center()
                        .h(grown(ROW_HEIGHT))
                        .pl(grown(
                            ROW_PAD + INDENT * (row.depth + 1) as f32 + CHEVRON_SIDE + ROW_GAP,
                        ))
                        .text_sm()
                        .italic()
                        .text_color(palette.quiet)
                        .child(loading.clone())
                        .into_any_element()
                });
                let here = chosen.as_deref() == Some(row.path.as_slice());
                // Where it lies on a card, what it says wears the card's ink.
                let ground = palette;
                let palette = if here && shelved {
                    palette.on_card()
                } else {
                    palette
                };
                let (path, opening, chevron_focus, chevron_toggle) = (
                    row.path.clone(),
                    state.clone(),
                    focus.clone(),
                    Rc::clone(&toggle),
                );
                let (picked, ringed, focus) = (self.pick.clone(), state.clone(), focus.clone());
                let (holds, open) = (row.holds, row.open);
                let landing = landing_now
                    .as_ref()
                    .filter(|(over, _)| *over == row.path)
                    .map(|(_, zone)| *zone);
                let (ring_items, click_items, over_items) =
                    (Rc::clone(&items), Rc::clone(&items), Rc::clone(&items));
                let carried = RowCarried {
                    tree: self.id.clone(),
                    from: row.path.clone(),
                    label: item.label.clone(),
                    palette,
                };
                let (over_state, over_path, over_tree) =
                    (state.clone(), row.path.clone(), self.id.clone());
                let leaf = item.leaf;
                // The chevron turns as its row opens, as a disclosure's does; at once under less motion.
                let turned = if holds {
                    spring(
                        ElementId::from((self.id.clone(), format!("turn{:?}", row.path))),
                        if open { 1. } else { 0. },
                        TURN,
                        window,
                        cx,
                    )
                } else {
                    0.
                };
                let chevron = div()
                    .id(("chevron", at))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(grown(CHEVRON_SIDE))
                    .when(holds, |chevron| {
                        let path = path.clone();
                        chevron
                            .child(
                                Icon::new(IconName::ChevronRight)
                                    .small()
                                    .text_color(palette.quiet)
                                    .rotate(radians(QUARTER_TURN * turned)),
                            )
                            // The chevron opens and closes; the row's words choose. The keys go on from its row.
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                window.focus(&chevron_focus, cx);
                                opening.update(cx, |state, _| state.ring_to(&ring_items, &path));
                                chevron_toggle(&opening, path.clone(), !open, window, cx);
                            })
                    });
                let element = div()
                    .id(("row", at))
                    .role(Role::TreeItem)
                    .aria_label(item.label.clone())
                    .aria_level(row.depth + 1)
                    .when(holds, |row| row.aria_expanded(open))
                    .aria_selected(here)
                    .relative()
                    .flex()
                    .items_center()
                    .gap(grown(ROW_GAP))
                    .h(grown(ROW_HEIGHT))
                    .pl(grown(ROW_PAD + INDENT * row.depth as f32))
                    .pr(grown(ROW_PAD))
                    .rounded(grown(ROW_CORNER))
                    .text_sm()
                    .map(|row| lies(row, here, shelved, &ground))
                    .text_color(if item.faint {
                        palette.quiet
                    } else {
                        palette.ink
                    })
                    .when(!here, |row| row.hover(move |style| style.bg(palette.well)))
                    .cursor_pointer()
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        window.focus(&focus, cx);
                        ringed.update(cx, |state, cx| {
                            state.ring_to(&click_items, &path);
                            cx.notify();
                        });
                        if let Some(pick) = &picked {
                            pick(&path, window, cx);
                        }
                    })
                    .keyed_ring(focused && at == ring, window, cx)
                    // A row dragged over it lands before it, into it or after it: a line, or the row lit.
                    .when(landing == Some(Zone::Into), |row| row.bg(palette.well))
                    .when_some(landing.filter(|zone| *zone != Zone::Into), |row, zone| {
                        let line = div()
                            .absolute()
                            .left(grown(ROW_PAD))
                            .right(grown(ROW_PAD))
                            .h(grown(LANDING))
                            .rounded_full()
                            .bg(palette.ink);
                        row.child(if zone == Zone::Before {
                            line.top_0()
                        } else {
                            line.bottom_0()
                        })
                    })
                    .when(self.moved.is_some(), |row| {
                        row.on_drag(carried, |carried, _, _, cx| cx.new(|_| carried.clone()))
                            .on_drag_move::<RowCarried>(move |event, window, cx| {
                                if event.drag(cx).tree != over_tree
                                    || !event.bounds.contains(&event.event.position)
                                {
                                    return;
                                }
                                let y = event.event.position.y - event.bounds.origin.y;
                                let height = f32::from(event.bounds.size.height);
                                let zone = match zone_at(f32::from(y), height) {
                                    // Nothing goes into a leaf: its upper half is before it, its lower after it.
                                    Zone::Into if leaf => {
                                        if f32::from(y) < height / 2. {
                                            Zone::Before
                                        } else {
                                            Zone::After
                                        }
                                    }
                                    zone => zone,
                                };
                                let landing = Some((keyed(&over_items, &over_path), zone));
                                if over_state.read(cx).landing != landing {
                                    over_state.update(cx, |state, _| state.landing = landing);
                                    window.refresh();
                                }
                            })
                    })
                    .child(chevron)
                    .children(
                        item.icon
                            .map(|icon| Icon::new(icon).small().text_color(palette.quiet)),
                    )
                    .child(div().flex_1().truncate().child(item.label.clone()))
                    .into_any_element();
                std::iter::once(element).chain(coming).collect()
            })
            .collect();
        let (held, pick, all, key_toggle) = (state.clone(), self.pick, Rc::clone(&items), toggle);
        let key_moved = self.moved.clone();
        let (key_opened, drop_opened) = (self.opened.clone(), self.opened.clone());
        let (drop_state, drop_moved, drop_items, drop_tree) = (
            state.clone(),
            self.moved.clone(),
            Rc::clone(&items),
            self.id.clone(),
        );
        let dragging = state.read(cx).landing.is_some();
        let leaving = state.clone();
        div()
            .id(self.id)
            .role(Role::Tree)
            .aria_label(self.name)
            .when(self.moved.is_some(), |tree| {
                tree.aria_keyshortcuts("Alt+ArrowUp Alt+ArrowDown Alt+ArrowLeft Alt+ArrowRight")
            })
            // The tree is one stop for the Tab key; the arrows go on from there.
            .track_focus(&focus.clone().tab_stop(true))
            .flex()
            .flex_col()
            .on_key_down(move |event, window, cx| {
                let modifiers = event.keystroke.modifiers;
                // ⌥ and an arrow move the row under the ring, where rows can be moved.
                if modifiers.alt && !modifiers.control && !modifiers.platform && !modifiers.shift {
                    let Some(moved) = &key_moved else {
                        return;
                    };
                    let from = {
                        let state = held.read(cx);
                        let rows = shown_rows(&all, &state.open_at(&all));
                        rows.get(ring_at(&rows, &state.ring_at(&all)))
                            .map(|row| row.path.clone())
                    };
                    let Some(from) = from else {
                        return;
                    };
                    if let Some(to) = keyed_move(&all, &from, event.keystroke.key.as_str()) {
                        cx.stop_propagation();
                        let told = (moved, key_opened.as_ref());
                        row_moved((&held, &all), told, from, to, window, cx);
                    }
                    return;
                }
                if modifiers.modified() {
                    return;
                }
                // Read as it stands now: a key held down asks again before the tree is drawn again.
                let (rows, ring) = {
                    let state = held.read(cx);
                    let rows = shown_rows(&all, &state.open_at(&all));
                    let ring = ring_at(&rows, &state.ring_at(&all));
                    (rows, ring)
                };
                let asked = tree_asked(&rows, ring, event.keystroke.key.as_str());
                // Without a way to choose, Enter and Space are not the tree's.
                if asked == Some(TreeAsked::Choose) && pick.is_none() {
                    return;
                }
                match asked {
                    Some(TreeAsked::Ring(to)) => held.update(cx, |state, cx| {
                        state.ring_to(&all, &rows[to].path);
                        cx.notify();
                    }),
                    Some(TreeAsked::Open(path, open)) => key_toggle(&held, path, open, window, cx),
                    Some(TreeAsked::Choose) => {
                        if let (Some(pick), Some(row)) = (&pick, rows.get(ring)) {
                            pick(&row.path, window, cx);
                        }
                    }
                    None => return,
                }
                cx.stop_propagation();
            })
            // Out of the tree, a dragged row lands nowhere here: the line goes.
            .on_drag_move::<RowCarried>(move |event, window, cx| {
                if !event.bounds.contains(&event.event.position)
                    && leaving.update(cx, |state, _| state.landing.take().is_some())
                {
                    window.refresh();
                }
            })
            .on_drop::<RowCarried>(move |carried, window, cx| {
                let landing = drop_state.update(cx, |state, _| {
                    let landing = state.landing_at(&drop_items);
                    state.landing = None;
                    landing
                });
                window.refresh();
                let (Some(moved), Some((over, zone))) = (&drop_moved, landing) else {
                    return;
                };
                if carried.tree != drop_tree {
                    return;
                }
                let rows = shown_rows(&drop_items, &drop_state.read(cx).open_at(&drop_items));
                let Some(row) = rows.iter().find(|row| row.path == over) else {
                    return;
                };
                let children = item_at(&drop_items, &over).map_or(0, |item| item.children.len());
                let at = dropped_at(row, zone, children);
                if let Some(to) = moved_to(&carried.from, &at) {
                    let told = (moved, drop_opened.as_ref());
                    let kept = (&drop_state, drop_items.as_slice());
                    row_moved(kept, told, carried.from.clone(), to, window, cx);
                }
            })
            .children(elements)
            // A drop outside the tree lands nowhere: the line goes once the button comes up, after the tree took it.
            .when(dragging, |tree| tree.child(drag_ended(&state)))
    }
}

/// Clears where a dragged row would land once the button comes up anywhere, after a drop was taken.
fn drag_ended(state: &Entity<TreeState>) -> AnyElement {
    let state = state.clone();
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let state = state.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                // Caught on the way in: a drop taken elsewhere stops the event on its way out.
                if phase != DispatchPhase::Capture {
                    return;
                }
                let state = state.clone();
                window.defer(cx, move |window, cx| {
                    if state.update(cx, |state, _| state.landing.take().is_some()) {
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
    /// A list named `name` for a screen reader ("Voices") of `count` rows, each drawn by `row` when it comes into
    /// sight — its words, laid out in a row `ROW_HEIGHT` high. A screen reader names a row by its words where they
    /// are [`super::words`]: plain strings it does not hear.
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
        // Asked now: the rows are made later, when nobody counts any more what stands around the list.
        let shelved = on_shelf(cx);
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
                            .h(grown(ROW_HEIGHT))
                            .px(grown(ROW_PAD))
                            .rounded(grown(ROW_CORNER))
                            .text_sm()
                            .map(|row| lies(row, here, shelved, &palette))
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
                            .map(|line| {
                                let row = row(index, window, cx);
                                if here && shelved {
                                    line.child(OnCard::new(row))
                                } else {
                                    line.child(row)
                                }
                            })
                    })
                    .collect()
            },
        )
        .track_scroll(&scroll)
        .w_full()
        .h(grown(self.height));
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
        Placed, Reach, Shown, Step, TreeAsked, TreeItem, TreeState, Zone, dropped_at, keyed,
        keyed_move, list_step, moved_items, moved_to, pages_shown, placed, remapped, ring_at,
        shown_rows, tree_asked, zone_at,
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
    fn a_kept_way_follows_keys_past_rows_that_came_and_ends_where_its_row_is_gone() {
        let folder = |name: &'static str| {
            TreeItem::new(name)
                .key(name)
                .children([TreeItem::new("a").key("a")])
        };
        let before = [folder("src"), folder("docs")];
        let kept = keyed(&before, &[1, 0]);
        assert_eq!(kept, vec![Step::Key("docs".into()), Step::Key("a".into())]);
        let after = [folder(".git"), folder("src"), folder("docs")];
        assert_eq!(
            placed(&after, &kept),
            Placed {
                path: vec![2, 0],
                reach: Reach::Whole
            }
        );
        let gone = [folder("src")];
        assert_eq!(placed(&gone, &kept).reach, Reach::Gone);
        let unread = [TreeItem::new("docs").key("docs").branch()];
        assert_eq!(
            placed(&unread, &kept),
            Placed {
                path: vec![0],
                reach: Reach::Coming
            },
            "inside a branch still being read, it may lead on"
        );
        // Without keys, places as before.
        let plain = [TreeItem::new("x"), TreeItem::new("y")];
        assert_eq!(keyed(&plain, &[1]), vec![Step::At(1)]);
        assert_eq!(placed(&plain, &[Step::At(1)]).path, vec![1]);
    }

    #[test]
    fn what_is_kept_waits_for_rows_not_there_yet_and_is_held_by_keys_once_they_come() {
        let mut state = TreeState {
            open: HashSet::from([vec![Step::At(1)], vec![Step::At(1), Step::At(0)]]),
            ..TreeState::default()
        };
        // Drawn first with no rows, while the app reads them: nothing open is forgotten.
        state.settle(&[]);
        assert_eq!(state.open.len(), 2);
        let folder = |name: &'static str| {
            TreeItem::new(name).key(name).children([TreeItem::new("lib")
                .key("lib")
                .children([TreeItem::new("x")])])
        };
        let rows = [folder("docs"), folder("src")];
        state.settle(&rows);
        assert_eq!(state.open_at(&rows), HashSet::from([vec![1], vec![1, 0]]));
        // Held by keys now: a row coming before src leaves src and its lib open.
        let more = [folder(".git"), folder("docs"), folder("src")];
        state.settle(&more);
        assert_eq!(state.open_at(&more), HashSet::from([vec![2], vec![2, 0]]));
    }

    #[test]
    fn a_key_two_rows_share_names_neither() {
        let rows = [
            TreeItem::new("a").key("same"),
            TreeItem::new("b").key("same"),
        ];
        assert_eq!(keyed(&rows, &[1]), vec![Step::At(1)]);
    }

    #[test]
    fn the_row_chosen_is_seen_by_where_it_leads_not_how_its_way_was_kept() {
        let unread = [TreeItem::new("src").key("src").branch()];
        let mut state = TreeState {
            seen: Some(keyed(&unread, &[0, 0])),
            ..TreeState::default()
        };
        assert_eq!(state.seen, Some(vec![Step::Key("src".into()), Step::At(0)]));
        let read = [TreeItem::new("src")
            .key("src")
            .branch()
            .children([TreeItem::new("main.rs").key("main.rs")])];
        assert!(
            state.saw(&read, Some(&[0, 0])),
            "the same row, once its rows came: not chosen again"
        );
        assert!(!state.saw(&read, Some(&[0])));
        state.seen = None;
        assert!(state.saw(&read, None));
    }

    #[test]
    fn a_move_is_made_on_a_copy_as_the_app_will_make_it() {
        let items = [
            TreeItem::new("A")
                .key("A")
                .children([TreeItem::new("a").key("a")]),
            TreeItem::new("B").key("B"),
        ];
        let after = moved_items(&items, &[1], &[0, 1]);
        assert_eq!(after.len(), 1);
        assert_eq!(
            keyed(&after, &[0, 1]),
            vec![Step::Key("A".into()), Step::Key("B".into())]
        );
    }

    #[test]
    fn a_branch_holds_rows_before_they_are_given_and_opens() {
        let items = [TreeItem::new("src").branch(), TreeItem::new("README")];
        let rows = shown_rows(&items, &HashSet::from([vec![0]]));
        assert_eq!(
            rows.len(),
            2,
            "nothing under it yet but the words that it is coming"
        );
        assert!(rows[0].holds && rows[0].open);
        assert!(!rows[1].holds);
        assert_eq!(
            tree_asked(&rows, 0, "left"),
            Some(TreeAsked::Open(vec![0], false))
        );
        assert_eq!(
            tree_asked(&rows, 0, "right"),
            None,
            "nothing to go into while its rows are coming"
        );
        let last = [TreeItem::new("src").branch()];
        let rows = shown_rows(&last, &HashSet::from([vec![0]]));
        assert_eq!(tree_asked(&rows, 0, "right"), None, "nor past the end");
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

    #[test]
    fn a_row_lands_before_into_or_after_the_row_it_is_dropped_on() {
        assert_eq!(zone_at(4., 32.), Zone::Before);
        assert_eq!(zone_at(16., 32.), Zone::Into);
        assert_eq!(zone_at(30., 32.), Zone::After);
        let open = shown_rows(&tree(), &HashSet::from([vec![0]]));
        assert_eq!(
            dropped_at(&open[0], Zone::After, 2),
            vec![0, 0],
            "after an open row: its first"
        );
        assert_eq!(
            dropped_at(&open[0], Zone::Into, 2),
            vec![0, 2],
            "into a row: its last"
        );
        assert_eq!(dropped_at(&open[3], Zone::Before, 0), vec![1]);
        assert_eq!(dropped_at(&open[3], Zone::After, 0), vec![2]);
    }

    #[test]
    fn a_row_moved_down_among_its_own_closes_its_gap_and_never_goes_into_itself() {
        assert_eq!(moved_to(&[0], &[2]), Some(vec![1]));
        assert_eq!(moved_to(&[1], &[0]), Some(vec![0]));
        assert_eq!(moved_to(&[0], &[0, 1]), None, "into itself");
        assert_eq!(moved_to(&[0], &[1]), None, "where it stands");
        assert_eq!(
            moved_to(&[0], &[1, 0]),
            Some(vec![0, 0]),
            "into the row after it, which moves up"
        );
    }

    #[test]
    fn option_and_an_arrow_move_a_row_beside_into_and_out() {
        let items = tree();
        assert_eq!(keyed_move(&items, &[1], "up"), Some(vec![0]));
        assert_eq!(keyed_move(&items, &[0], "down"), Some(vec![1]));
        assert_eq!(keyed_move(&items, &[1], "down"), None, "the last already");
        assert_eq!(
            keyed_move(&items, &[1], "right"),
            Some(vec![0, 2]),
            "into the row before, as its last"
        );
        assert_eq!(
            keyed_move(&items, &[0, 1], "left"),
            Some(vec![1]),
            "out, after its row"
        );
        assert_eq!(keyed_move(&items, &[0], "left"), None, "at the top already");
        let files = [
            TreeItem::new("Liesmich.md").leaf(),
            TreeItem::new("Notiz.md"),
        ];
        assert_eq!(
            keyed_move(&files, &[1], "right"),
            None,
            "nothing goes into a leaf"
        );
    }

    #[test]
    fn what_is_open_stays_open_on_the_same_rows_after_a_move() {
        // [1] moves into [0] as its last: [0] stays, [1]'s rows go with it.
        assert_eq!(remapped(&[1, 3], &[1], &[0, 2]), vec![0, 2, 3]);
        assert_eq!(
            remapped(&[2], &[1], &[0, 2]),
            vec![1],
            "the rows after it close the gap"
        );
        assert_eq!(
            remapped(&[0, 2], &[1], &[0, 2]),
            vec![0, 3],
            "rows where it went make room"
        );
        assert_eq!(remapped(&[0], &[1], &[0, 2]), vec![0]);
    }
}
