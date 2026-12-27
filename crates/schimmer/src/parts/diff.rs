//! A file's changes: its lines one under the other with both numbers (unified), or the old beside the new (side by
//! side), scrolled together across and down. What an app works out — which lines changed, which words in them, where
//! the gaps between the changes are folded — it gives as rows ([`DiffRow`]); the view draws them and tells what the
//! owner asks for. Changes in several files stand in one view, each under its name ([`DiffRow::File`]). Only the rows
//! in sight are built, so ten thousand scroll as lightly as ten; a row may be of any height, so an app can lay
//! something under a line ([`DiffView::insert`]), a comment to a worker.
//!
//! Keys: the view is one stop for the Tab key and holds a current row. ↑ ↓ Page Up Page Down Home End move it, ⌥↑
//! ⌥↓ go to the change before and after, ← → scroll across; side by side ⌥← ⌥→ choose the old or the new side. Enter
//! opens the file at the current line, or unfolds the gap; ⌘⌫ discards the change (Ctrl+Shift+⌫ off the Mac, where
//! Ctrl+⌫ deletes a word), ⇧⌘D asks for the other layout. A drag chooses text within one side, a double click
//! opens the line; ⌘C copies what is chosen, ⌘A chooses the whole side, Esc lets it go. A screen reader hears each
//! line as what happened to it, its number and its words ("added, line 12: …").
//!
//! A line longer than the view runs out of it and is scrolled across, or is broken ([`DiffView::wraps`]). An app moves
//! the view from outside — keys of its own while the focus is elsewhere, a comment to bring into sight — with a
//! [`DiffPlace`].
//!
//! The rows' kinds of words ([`Span`]) and their changed words are drawn by [`super::lines`], as the editor will. A
//! file that is only read ([`super::FileView`]) stands on the same ground: rows that did not change, with one column of
//! numbers ([`WholeFile`]).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::base::{Scrollbar, ScrollbarHandle};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::file::{LONGEST, WholeFile};
use super::lines::{CHOSEN_WASH, Shown, Span, chosen_over, highlights};
use super::sought::is_accent;
use super::space::dressed;
use super::{Key, focus_of, grown, grown_px, line, words_scale};
use crate::ring::KeyedRing as _;
use crate::shell::{OnCode, Palette, hold_still};

/// The height of a line, of the head of a change and of a folded gap, px.
const ROW: f32 = 20.;
const HEAD_ROW: f32 = 32.;
const FOLD_ROW: f32 = 32.;
/// The height of the heading over a file's rows, and the room over it where another file stands above, px; its level as
/// a heading.
const FILE_ROW: f32 = 36.;
const FILE_GAP: f32 = 16.;
const FILE_LEVEL: usize = 2;
/// The room either side of a line's number, the width of the column of + and −, and the room before the code, px.
const NUMBER_PAD: f32 = 8.;
const SIGN: f32 = 14.;
const CODE_PAD: f32 = 8.;
/// The fewest digits a column of numbers has room for.
const LEAST_DIGITS: usize = 2;
/// How strongly an added or removed line wears its colour, its numbers more, its changed words most.
const LINE_WASH: f32 = 0.10;
const GUTTER_WASH: f32 = 0.18;
const WORD_WASH: f32 = 0.30;
/// The line between the sides, px.
const DIVIDER: f32 = 1.;
/// How wide a character of code is taken to be, of the size, where the typeface cannot say.
const ADVANCE_GUESS: f32 = 0.6;
/// The upright line of ink that marks the current row, px.
const CURRENT_LINE: f32 = 2.;
/// The room between the keys of a head, between a fold's signs and its words, and inside both, px.
const KEYS_GAP: f32 = 6.;
const BAR_PAD: f32 = 10.;
/// The size of code: the text's own small size, rem.
const CODE_SIZE: f32 = 0.875;
/// How far ← and → scroll across, px.
const ACROSS_STEP: f32 = 40.;
/// How many rows beyond the window are built, so a quick scroll does not show empty rows.
const OVERDRAW_ROWS: f32 = 20.;
/// In how many frames a row is brought into sight at most: its height, and that of what stands before it, is known only
/// once it was laid out.
const REACH_FRAMES: u8 = 4;
/// How far a row may stand over the edge and is still wholly in sight, px: the layout rounds.
const EDGE_SLACK: f32 = 1.;

/// What happened to a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// It stands in both.
    Same,
    /// It is new.
    Added,
    /// It is gone.
    Removed,
}

/// A side of a diff: the old file or the new.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffSide {
    /// The file as it was.
    Old,
    /// The file as it is now.
    New,
}

/// How a diff is laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffLayout {
    /// One column, both numbers beside each line.
    #[default]
    Unified,
    /// The old on the left, the new on the right.
    Split,
}

/// What a folded gap can show of what it hides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfold {
    /// Some more lines above it: those after the change before.
    Up,
    /// Some more lines below it: those before the change after.
    Down,
    /// All of it.
    All,
}

/// What can be done to a change from its head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HunkAction {
    /// Undo it in the file, for good.
    Discard,
    /// Take it into the next commit.
    Stage,
    /// Take it out of the next commit again.
    Unstage,
}

/// A line of a diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    /// What happened to it.
    pub change: Change,
    /// Its number in the old file, from 1; none where it is not in it.
    pub old: Option<u32>,
    /// Its number in the new file, from 1; none where it is not in it.
    pub new: Option<u32>,
    /// Its text, without its line break.
    pub text: SharedString,
    /// The kinds of its words.
    pub spans: Arc<[Span]>,
    /// The bytes of its words that changed, against the line it replaced.
    pub words: Arc<[Range<usize>]>,
    /// The change it belongs to, counted from 0.
    pub hunk: Option<usize>,
    /// Whether the head of its change stands above it — with what it says ("@@ -12,7 +12,9 @@ fn main").
    pub head: Option<SharedString>,
}

impl DiffLine {
    /// A line that `change`d, numbered `old` and `new`.
    pub fn new(
        change: Change,
        old: Option<u32>,
        new: Option<u32>,
        text: impl Into<SharedString>,
    ) -> Self {
        Self {
            change,
            old,
            new,
            text: text.into(),
            spans: Arc::new([]),
            words: Arc::new([]),
            hunk: None,
            head: None,
        }
    }

    /// The kinds of its words.
    pub fn spans(mut self, spans: impl Into<Arc<[Span]>>) -> Self {
        self.spans = spans.into();
        self
    }

    /// The bytes of its words that changed.
    pub fn words(mut self, words: impl Into<Arc<[Range<usize>]>>) -> Self {
        self.words = words.into();
        self
    }

    /// It belongs to change `hunk`.
    pub fn hunk(mut self, hunk: usize) -> Self {
        self.hunk = Some(hunk);
        self
    }

    /// The head of its change stands above it, saying `label` (it may say nothing).
    pub fn head(mut self, label: impl Into<SharedString>) -> Self {
        self.head = Some(label.into());
        self
    }
}

/// A gap between changes, folded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffFold {
    /// Which gap it is, as the app counts them: what it is told back when the owner unfolds it.
    pub gap: usize,
    /// How many lines it hides.
    pub hidden: u32,
    /// What stands in it: the function it lies in, say.
    pub label: Option<SharedString>,
    /// How it can be unfolded; nothing, and it stays folded.
    pub ways: Vec<Unfold>,
}

impl DiffFold {
    /// Gap `gap`, hiding `hidden` lines, unfolded all at once.
    pub fn new(gap: usize, hidden: u32) -> Self {
        Self {
            gap,
            hidden,
            label: None,
            ways: vec![Unfold::All],
        }
    }

    /// What stands in it.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// How it can be unfolded.
    pub fn ways(mut self, ways: impl IntoIterator<Item = Unfold>) -> Self {
        self.ways = ways.into_iter().collect();
        self
    }
}

/// A row of a diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiffRow {
    /// A line of either file.
    Line(DiffLine),
    /// Lines that did not change, folded away.
    Fold(DiffFold),
    /// A word between the lines: "the file was cut here".
    Note(SharedString),
    /// The path of the file whose rows follow, as a heading over them: for changes in several files in one view.
    File(SharedString),
}

/// A row of the side-by-side layout, by the rows' places ([`DiffView::new`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitRow {
    /// A line on the left and one on the right; none where the side has none here.
    Pair(Option<usize>, Option<usize>),
    /// A fold, a note or a file's heading across both sides.
    Across(usize),
}

/// The rows side by side: a line in both stands on both sides; removed lines stand beside the added lines that
/// follow them, one to one, and those left over beside nothing.
pub fn split_rows(rows: &[DiffRow]) -> Vec<SplitRow> {
    let mut split = Vec::with_capacity(rows.len());
    let mut index = 0;
    while index < rows.len() {
        let change = match &rows[index] {
            DiffRow::Line(line) => line.change,
            DiffRow::Fold(_) | DiffRow::Note(_) | DiffRow::File(_) => {
                split.push(SplitRow::Across(index));
                index += 1;
                continue;
            }
        };
        let run_of = |from: usize, change: Change| {
            rows[from..]
                .iter()
                .take_while(|row| matches!(row, DiffRow::Line(line) if line.change == change))
                .count()
        };
        match change {
            Change::Same => {
                split.push(SplitRow::Pair(Some(index), Some(index)));
                index += 1;
            }
            Change::Added => {
                let added = run_of(index, Change::Added);
                split.extend((index..index + added).map(|at| SplitRow::Pair(None, Some(at))));
                index += added;
            }
            Change::Removed => {
                let removed = run_of(index, Change::Removed);
                let added = run_of(index + removed, Change::Added);
                for step in 0..removed.max(added) {
                    split.push(SplitRow::Pair(
                        (step < removed).then_some(index + step),
                        (step < added).then_some(index + removed + step),
                    ));
                }
                index += removed + added;
            }
        }
    }
    split
}

/// The words a diff says, in the app's language: for a screen reader, and on its keys.
#[derive(Clone)]
pub struct DiffWords {
    /// What a screen reader says happened to a line: "added".
    pub added: SharedString,
    /// … "removed".
    pub removed: SharedString,
    /// … "unchanged".
    pub unchanged: SharedString,
    /// The word before a line's number: "line".
    pub line: SharedString,
    /// What a fold says of the lines it hides: "12 lines hidden".
    pub hidden: Rc<dyn Fn(u32) -> SharedString>,
    /// The name of a fold's key that shows the lines above it.
    pub unfold_up: SharedString,
    /// … the lines below it.
    pub unfold_down: SharedString,
    /// … all its lines.
    pub unfold_all: SharedString,
    /// The word on a change's key that discards it.
    pub discard: SharedString,
    /// … that stages it.
    pub stage: SharedString,
    /// … that unstages it.
    pub unstage: SharedString,
}

impl Default for DiffWords {
    fn default() -> Self {
        // In the app's language (`lang::set`).
        let words = crate::lang::words();
        Self {
            added: words.added.into(),
            removed: words.removed.into(),
            unchanged: words.unchanged.into(),
            line: words.line.into(),
            hidden: Rc::new(move |count| {
                crate::lang::Words::counted(words.hidden_one, words.hidden_many, count).into()
            }),
            unfold_up: words.show_above.into(),
            unfold_down: words.show_below.into(),
            unfold_all: words.show_all.into(),
            discard: words.discard.into(),
            stage: words.stage.into(),
            unstage: words.unstage.into(),
        }
    }
}

type Told<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;
type Inserted = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// What an app asked of a [`DiffPlace`].
#[derive(Clone, Copy, Debug)]
enum Asked {
    Start(usize),
    Reach(usize),
    Lines(f32),
    Pages(f32),
}

/// Where the reader stands in a [`DiffView`], for an app that moves it. The app keeps it, hands it to the view with
/// [`DiffView::track`] and asks it from a handler; what is asked shows in the next frame, so the app draws again.
#[derive(Clone, Default)]
pub struct DiffPlace(Rc<Asks>);

#[derive(Default)]
struct Asks {
    asked: RefCell<Vec<Asked>>,
    top: Cell<Option<usize>>,
    current: Cell<Option<usize>>,
}

impl DiffPlace {
    /// Where the view opens: at its top.
    pub fn new() -> Self {
        Self::default()
    }

    /// Goes to row `row`, by its place in the rows: it begins at the top of the view, or as far up as the end allows.
    pub fn go_to(&self, row: usize) {
        self.ask(Asked::Start(row));
    }

    /// Brings row `row` into sight with what the app lays under it ([`DiffView::insert`]), no further than it takes.
    /// Where the view is too low for both, what is laid under it is seen, or the beginning of what is higher still.
    pub fn reach(&self, row: usize) {
        self.ask(Asked::Reach(row));
    }

    /// Scrolls by `lines`, down where it is more than nothing.
    pub fn scroll_lines(&self, lines: f32) {
        self.ask(Asked::Lines(lines));
    }

    /// Scrolls by `pages`, each as high as the view, down where it is more than nothing.
    pub fn scroll_pages(&self, pages: f32) {
        self.ask(Asked::Pages(pages));
    }

    /// The row at the top of the view when it was last drawn; none before, and none where there are no rows.
    pub fn top(&self) -> Option<usize> {
        self.0.top.get()
    }

    /// The current row when the view was last drawn.
    pub(super) fn current(&self) -> Option<usize> {
        self.0.current.get()
    }

    fn ask(&self, asked: Asked) {
        self.0.asked.borrow_mut().push(asked);
    }
}

/// A file's changes. See the module.
#[derive(IntoElement)]
pub struct DiffView {
    id: ElementId,
    name: SharedString,
    rows: Arc<[DiffRow]>,
    layout: DiffLayout,
    wraps: bool,
    place: Option<DiffPlace>,
    split: Option<Arc<[SplitRow]>>,
    actions: Vec<HunkAction>,
    current: Option<usize>,
    inserts: HashMap<usize, Inserted>,
    words: DiffWords,
    on_current: Option<Told<usize>>,
    on_unfold: Option<Told<(usize, Unfold)>>,
    on_hunk: Option<Told<(usize, HunkAction)>>,
    on_number: Option<Told<(DiffSide, u32)>>,
    on_open: Option<Told<(DiffSide, u32)>>,
    on_layout: Option<Told<DiffLayout>>,
    whole: Option<Rc<WholeFile>>,
}

impl DiffView {
    /// A diff named `name` for a screen reader ("Änderungen in main.rs"), of `rows`. Give the same `Arc` while the
    /// rows are the same: it is found the same at once, where rows in a new one are compared line by line.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        rows: Arc<[DiffRow]>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            rows,
            layout: DiffLayout::Unified,
            wraps: false,
            place: None,
            split: None,
            actions: Vec::new(),
            current: None,
            inserts: HashMap::new(),
            words: DiffWords::default(),
            on_current: None,
            on_unfold: None,
            on_hunk: None,
            on_number: None,
            on_open: None,
            on_layout: None,
            whole: None,
        }
    }

    /// Its rows are the lines of a file that is only read.
    pub(super) fn whole(mut self, file: WholeFile) -> Self {
        self.whole = Some(Rc::new(file));
        self
    }

    /// Unified or side by side.
    pub fn layout(mut self, layout: DiffLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Whether a line longer than the view is broken, its number beside its beginning, instead of being scrolled
    /// across.
    pub fn wraps(mut self, wraps: bool) -> Self {
        self.wraps = wraps;
        self
    }

    /// Lets the app move the view with `place`, and ask it where the reader stands.
    pub fn track(mut self, place: &DiffPlace) -> Self {
        self.place = Some(place.clone());
        self
    }

    /// The rows side by side as the app paired them; without, they are paired by [`split_rows`].
    pub fn split(mut self, split: Arc<[SplitRow]>) -> Self {
        self.split = Some(split);
        self
    }

    /// The keys on each change's head, in this order.
    pub fn hunk_actions(mut self, actions: impl IntoIterator<Item = HunkAction>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    /// The current row, by its place in the rows: marked, and scrolled into sight when it changes.
    pub fn current(mut self, row: Option<usize>) -> Self {
        self.current = row;
        self
    }

    /// Something of the app's under row `row`: a comment, a field to write one.
    pub fn insert(
        mut self,
        row: usize,
        build: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.inserts.insert(row, Rc::new(build));
        self
    }

    /// Its words in the app's language.
    pub fn words(mut self, words: DiffWords) -> Self {
        self.words = words;
        self
    }

    /// Called with the row the owner moved to, by a key or a click. Without it, the view keeps the row itself.
    pub fn on_current(mut self, current: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_current = Some(Rc::new(current));
        self
    }

    /// Called with a gap and how the owner unfolded it.
    pub fn on_unfold(
        mut self,
        unfold: impl Fn(usize, Unfold, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_unfold = Some(Rc::new(move |(gap, way), window, cx| {
            unfold(gap, way, window, cx)
        }));
        self
    }

    /// Called with a change and the key pressed on its head (or ⌘⌫ in it, for [`HunkAction::Discard`]).
    pub fn on_hunk(
        mut self,
        act: impl Fn(usize, HunkAction, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_hunk = Some(Rc::new(move |(hunk, action), window, cx| {
            act(hunk, action, window, cx)
        }));
        self
    }

    /// Called with a side and a line's number when the owner clicks the number: to comment on the line.
    pub fn on_number(
        mut self,
        number: impl Fn(DiffSide, u32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_number = Some(Rc::new(move |(side, line), window, cx| {
            number(side, line, window, cx)
        }));
        self
    }

    /// Called with a side and a line's number when the owner opens it (Enter, a double click): the new side where
    /// the line is in it.
    pub fn on_open(
        mut self,
        open: impl Fn(DiffSide, u32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open = Some(Rc::new(move |(side, line), window, cx| {
            open(side, line, window, cx)
        }));
        self
    }

    /// Called with the other layout when the owner asks for it (⇧⌘D).
    pub fn on_layout(
        mut self,
        layout: impl Fn(DiffLayout, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_layout = Some(Rc::new(layout));
        self
    }
}

/// Where the text of a row stands: unified, or on one side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pane {
    Unified,
    Old,
    New,
}

/// What the view shows as one row of its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    One(usize),
    Pair(Option<usize>, Option<usize>),
}

impl Item {
    /// The rows it shows.
    fn rows(self) -> impl Iterator<Item = usize> {
        let (first, second) = match self {
            Item::One(row) => (Some(row), None),
            Item::Pair(old, new) => (old, new.filter(|new| Some(*new) != old)),
        };
        first.into_iter().chain(second)
    }

    /// Its row on `pane`: side by side the row on that side.
    fn row_on(self, pane: Pane) -> Option<usize> {
        match (self, pane) {
            (Item::One(row), _) => Some(row),
            (Item::Pair(old, _), Pane::Old) => old,
            (Item::Pair(_, new), _) => new,
        }
    }

    /// The row that stands for it, as the current one: the one on `pane`, else the other.
    fn row_for(self, pane: Pane) -> usize {
        match self {
            Item::One(row) => row,
            Item::Pair(old, new) => {
                let (first, second) = if pane == Pane::Old {
                    (old, new)
                } else {
                    (new, old)
                };
                first.or(second).unwrap_or_default()
            }
        }
    }
}

/// A place in a row's text: the list's item, the pane and a byte of the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spot {
    item: usize,
    pane: Pane,
    at: usize,
}

/// Text chosen: where the drag began and where it is now, on one pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Chosen {
    anchor: Spot,
    head: Spot,
}

impl Chosen {
    /// Its two ends in order.
    fn ordered(self) -> (Spot, Spot) {
        if (self.head.item, self.head.at) < (self.anchor.item, self.anchor.at) {
            (self.head, self.anchor)
        } else {
            (self.anchor, self.head)
        }
    }

    /// The bytes it takes of item `item`'s line on `pane`, `length` long.
    fn within(self, item: usize, pane: Pane, length: usize) -> Option<Range<usize>> {
        let (start, end) = self.ordered();
        if pane != start.pane || item < start.item || item > end.item {
            return None;
        }
        let from = if item == start.item { start.at } else { 0 };
        let to = if item == end.item { end.at } else { length };
        (from < to).then_some(from..to)
    }
}

/// A line's text as laid out this frame, to find a place in it under the pointer.
struct Laid {
    item: usize,
    pane: Pane,
    shown: Shown,
    layout: TextLayout,
    bounds: Bounds<Pixels>,
}

/// What the view keeps from frame to frame.
struct Held {
    list: ListState,
    /// What the list was laid out for: the rows, the pairs, the layout.
    rows: RefCell<Option<Arc<[DiffRow]>>>,
    split: RefCell<Option<Arc<[SplitRow]>>>,
    layout: Cell<Option<DiffLayout>>,
    /// The height of a row the list was laid out with: words of another size lay it out anew.
    row: Cell<Pixels>,
    /// Whether the list was laid out with its long lines broken.
    wraps: Cell<bool>,
    /// The width the list had, and how high an item is taken to be until it is laid out.
    width: Cell<Pixels>,
    usual: Cell<Pixels>,
    /// How many items this frame laid out.
    drawn: Cell<usize>,
    /// The item on its way into sight, and the frames left for it; how high what the app laid under it is, px.
    reaching: Cell<Option<(usize, u8)>>,
    under: Cell<Pixels>,
    /// The place in a line to be brought into sight once its item is: the item, and its bytes in the line given.
    within: RefCell<Option<(usize, Range<usize>)>>,
    items: RefCell<Rc<[Item]>>,
    /// Each row's item.
    item_of: RefCell<Rc<[Option<usize>]>>,
    /// How far the code is scrolled across, px, and the widest line, px.
    across: Cell<f32>,
    widest: Cell<f32>,
    /// How many digits the longest line number has.
    digits: Cell<usize>,
    /// Where the code columns stand, the last laid out.
    code_bounds: Cell<Bounds<Pixels>>,
    /// The current row the app gave last, and the one asked for since.
    seen: Cell<Option<usize>>,
    asked: Cell<Option<usize>>,
    /// The side the owner is on, side by side.
    pane: Cell<Pane>,
    chosen: Cell<Option<Chosen>>,
    choosing: Cell<bool>,
    laid: RefCell<Vec<Laid>>,
}

impl Held {
    fn new() -> Self {
        Self {
            list: ListState::new(0, ListAlignment::Top, px(ROW * OVERDRAW_ROWS)),
            rows: RefCell::new(None),
            split: RefCell::new(None),
            layout: Cell::new(None),
            row: Cell::new(Pixels::ZERO),
            wraps: Cell::new(false),
            width: Cell::new(Pixels::ZERO),
            usual: Cell::new(Pixels::ZERO),
            drawn: Cell::new(0),
            reaching: Cell::new(None),
            under: Cell::new(Pixels::ZERO),
            within: RefCell::new(None),
            items: RefCell::new(Rc::new([])),
            item_of: RefCell::new(Rc::new([])),
            across: Cell::new(0.),
            widest: Cell::new(0.),
            digits: Cell::new(LEAST_DIGITS),
            code_bounds: Cell::new(Bounds::default()),
            seen: Cell::new(None),
            asked: Cell::new(None),
            pane: Cell::new(Pane::New),
            chosen: Cell::new(None),
            choosing: Cell::new(false),
            laid: RefCell::new(Vec::new()),
        }
    }

    fn current(&self) -> Option<usize> {
        self.asked.get().or(self.seen.get())
    }

    /// The item that shows row `row`.
    fn item_with(&self, row: usize) -> Option<usize> {
        self.item_of.borrow().get(row).copied().flatten()
    }

    /// What is to be seen of item `item`, and the view round it; none where the item was not laid out. All of the item;
    /// where the view is too low for it, what the app laid under it, else its beginning.
    fn wanted(&self, item: usize) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
        let view = self.list.viewport_bounds();
        let mut wanted = self.list.bounds_for_item(item)?;
        let under = self.under.get();
        if wanted.size.height > view.size.height && under > Pixels::ZERO {
            wanted.origin.y = wanted.bottom() - under;
            wanted.size.height = under;
        }
        wanted.size.height = wanted.size.height.min(view.size.height);
        Some((wanted, view))
    }

    /// Goes to item `item`: it begins at the top of the view.
    fn goes_to(&self, item: usize) {
        self.reaching.set(None);
        self.list.scroll_to(ListOffset {
            item_ix: item,
            offset_in_item: Pixels::ZERO,
        });
    }

    /// Brings item `item` into sight, as far as it is known where it stands; [`Self::after`] sees to the rest.
    fn reveals(&self, item: usize) {
        if !self
            .wanted(item)
            .is_some_and(|(wanted, view)| in_sight(wanted, view))
        {
            self.list.scroll_to_reveal_item(item);
        }
        self.under.set(Pixels::ZERO);
        self.reaching.set(Some((item, REACH_FRAMES)));
    }

    /// Does what the app asked of `place` since the last frame. In a `whole` file a row past the end is the last, and
    /// the one gone to is the current one: the keys go on from there.
    fn answers(&self, place: &DiffPlace, whole: bool) {
        let last = self.item_of.borrow().len().saturating_sub(1);
        let to = |row: usize| {
            let row = if whole { row.min(last) } else { row };
            let item = self.item_with(row)?;
            if whole {
                self.asked.set(Some(row));
            }
            Some(item)
        };
        for asked in place.0.asked.take() {
            match asked {
                Asked::Start(row) => {
                    if let Some(item) = to(row) {
                        self.goes_to(item);
                    }
                }
                Asked::Reach(row) => {
                    if let Some(item) = to(row) {
                        self.reveals(item);
                    }
                }
                Asked::Lines(lines) => self.scrolls(self.row.get() * lines),
                Asked::Pages(pages) => {
                    self.scrolls(self.list.viewport_bounds().size.height * pages);
                }
            }
        }
    }

    fn scrolls(&self, by: Pixels) {
        self.reaching.set(None);
        self.list.scroll_by(by);
    }

    /// After the list was laid out: goes on to the row on its way into sight, whose height is known now, and says
    /// whether that takes another frame.
    fn after(&self, place: Option<&DiffPlace>) -> bool {
        let wider = self.widens();
        // The line itself comes first: the places in it are known once it stands where it stays.
        let again = self.reaches() || self.reaches_within() || wider;
        let width = self.list.viewport_bounds().size.width;
        if self.width.replace(width) != width {
            // The list forgets every height with its width: what was laid out since is all it knows.
            if self.wraps.get() && self.drawn.get() > 0 {
                let known = self.list.content_size().height;
                self.usual.set(known / self.drawn.get() as f32);
            }
            // The list is shared: what comes back is the same one.
            let _ = self.list.clone().with_uniform_item_height(self.usual.get());
        }
        if let Some(place) = place {
            let ListOffset {
                item_ix: mut top,
                offset_in_item: passed,
            } = self.list.logical_scroll_top();
            // The layout rounds: a row of which nothing is left in sight is not the one at the top.
            let next = top + 1 < self.items.borrow().len();
            if next
                && let Some(row) = self.list.bounds_for_item(top)
                && passed + px(EDGE_SLACK) >= row.size.height
            {
                top += 1;
            }
            let row = self
                .items
                .borrow()
                .get(top)
                .and_then(|item| item.rows().next());
            place.0.top.set(row);
        }
        again
    }

    fn reaches(&self) -> bool {
        let Some((item, left)) = self.reaching.take() else {
            return false;
        };
        match self.wanted(item) {
            Some((wanted, view)) if in_sight(wanted, view) => return false,
            Some((wanted, view)) if wanted.top() < view.top() => {
                self.list.scroll_by(wanted.top() - view.top());
            }
            Some((wanted, view)) => self.list.scroll_by(wanted.bottom() - view.bottom()),
            None => self.list.scroll_to_reveal_item(item),
        }
        self.reaching
            .set(left.checked_sub(1).map(|left| (item, left)));
        true
    }

    /// Takes the width of the lines laid out for the widest where one is wider than was counted — not every letter is
    /// as wide as the others, a Chinese one is wider —, and says whether one was.
    fn widens(&self) -> bool {
        if self.wraps.get() {
            return false;
        }
        let laid = self.laid.borrow();
        let widths = laid.iter().map(|laid| laid.layout.bounds().size.width);
        let widest = f32::from(widths.max().unwrap_or_default());
        let wider = widest > self.widest.get() + EDGE_SLACK;
        if wider {
            self.widest.set(widest);
        }
        wider
    }

    /// Scrolls to a place in a line that is in sight: down in a broken one higher than the view, across in another.
    /// Says whether it moved.
    fn reaches_within(&self) -> bool {
        let Some((item, at)) = self.within.take() else {
            return false;
        };
        let laid = self.laid.borrow();
        let Some((laid, from, to)) = laid.iter().find(|laid| laid.item == item).and_then(|laid| {
            let place = laid.shown.place(&at);
            let from = laid.layout.position_for_index(place.start)?;
            Some((laid, from, laid.layout.position_for_index(place.end)?))
        }) else {
            return false;
        };
        if self.wraps.get() {
            let view = self.list.viewport_bounds();
            let foot = from.y + laid.layout.line_height();
            let by =
                (from.y - view.top()).min(Pixels::ZERO) + (foot - view.bottom()).max(Pixels::ZERO);
            self.list.scroll_by(by);
            return by != Pixels::ZERO;
        }
        let pad = px(CODE_PAD * self.words());
        let (left, right) = (laid.bounds.left() + pad, laid.bounds.right() - pad);
        let by = if from.x < left {
            from.x - left
        } else {
            // What is wider than the view is seen from its beginning.
            (to.x - right).max(Pixels::ZERO).min(from.x - left)
        };
        self.scroll_across(self.across.get() + f32::from(by))
    }

    /// How much larger the words stand than their own size, as the rows were last laid out.
    fn words(&self) -> f32 {
        (f32::from(self.row.get()) / ROW).max(f32::EPSILON)
    }

    /// How far the code can be scrolled across, px.
    fn most_across(&self) -> f32 {
        // The padding grows with the words, as the rows do.
        let pad = CODE_PAD * self.words();
        (self.widest.get() + 2. * pad - f32::from(self.code_bounds.get().size.width)).max(0.)
    }

    /// Scrolls the code across to `to`, px, within what it can.
    fn scroll_across(&self, to: f32) -> bool {
        let to = to.clamp(0., self.most_across());
        let moved = to != self.across.get();
        self.across.set(to);
        moved
    }

    /// The place in the text under `position` on `pane`: on the nearest line laid out, at its nearest character.
    fn spot_at(&self, position: Point<Pixels>, pane: Pane) -> Option<Spot> {
        let laid = self.laid.borrow();
        let on_pane = laid.iter().filter(|laid| laid.pane == pane);
        let nearest = on_pane.min_by_key(|laid| {
            let (top, bottom) = (laid.bounds.top(), laid.bounds.bottom());
            if position.y < top {
                top - position.y
            } else if position.y > bottom {
                position.y - bottom
            } else {
                Pixels::ZERO
            }
        })?;
        // Beside the text it is the nearest of its lines, which are more than one where a long one is broken.
        let text = nearest.layout.bounds();
        let last = text.bottom() - nearest.layout.line_height() / 2.;
        let at = point(position.x, position.y.min(last).max(text.top()));
        let shown_at = nearest
            .layout
            .index_for_position(at)
            .unwrap_or_else(|end| end);
        Some(Spot {
            item: nearest.item,
            pane,
            at: nearest.shown.to_given(shown_at),
        })
    }
}

/// Whether what is `wanted` is to be seen in `view`.
fn in_sight(wanted: Bounds<Pixels>, view: Bounds<Pixels>) -> bool {
    let slack = px(EDGE_SLACK);
    wanted.top() >= view.top() - slack && wanted.bottom() <= view.bottom() + slack
}

/// The across-scrolling of the code, for its scrollbar.
#[derive(Clone)]
struct Across(Rc<Held>);

impl ScrollbarHandle for Across {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.0.code_bounds.get()
    }

    fn offset(&self) -> Point<Pixels> {
        point(px(-self.0.across.get()), Pixels::ZERO)
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.0.scroll_across(-f32::from(offset.x));
    }

    fn content_size(&self) -> Size<Pixels> {
        let bounds = self.0.code_bounds.get();
        size(
            bounds.size.width + px(self.0.most_across()),
            bounds.size.height,
        )
    }
}

/// The items of `rows` laid out as `layout`, and each row's item.
fn items_of(
    rows: &[DiffRow],
    layout: DiffLayout,
    split: Option<&[SplitRow]>,
) -> (Vec<Item>, Vec<Option<usize>>) {
    let items: Vec<Item> = match layout {
        DiffLayout::Unified => (0..rows.len()).map(Item::One).collect(),
        DiffLayout::Split => {
            let paired;
            let split = match split {
                Some(split) => split,
                None => {
                    paired = split_rows(rows);
                    &paired
                }
            };
            split
                .iter()
                .filter_map(|row| match *row {
                    // Rows the app paired that are not there are left out.
                    SplitRow::Across(at) => (at < rows.len()).then_some(Item::One(at)),
                    SplitRow::Pair(old, new) => {
                        let old = old.filter(|at| *at < rows.len());
                        let new = new.filter(|at| *at < rows.len());
                        (old.is_some() || new.is_some()).then_some(Item::Pair(old, new))
                    }
                })
                .collect()
        }
    };
    // A row the app left out of its pairs has no item.
    let mut item_of = vec![None; rows.len()];
    for (index, item) in items.iter().enumerate().rev() {
        for row in item.rows() {
            item_of[row] = Some(index);
        }
    }
    (items, item_of)
}

/// The rows where changes begin, in order.
fn heads(rows: &[DiffRow]) -> impl Iterator<Item = usize> + '_ {
    rows.iter()
        .enumerate()
        .filter(|(_, row)| matches!(row, DiffRow::Line(line) if line.head.is_some()))
        .map(|(at, _)| at)
}

/// The item a key moves the current one to from `from` of `count`, a page being `page` items; none for another key.
fn stepped(from: Option<usize>, count: usize, page: usize, key: &str, alt: bool) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let Some(from) = from else {
        return match key {
            "down" | "pagedown" | "home" => Some(0),
            "up" | "pageup" | "end" => Some(last),
            _ => None,
        };
    };
    if alt {
        return None;
    }
    Some(match key {
        "up" => from.saturating_sub(1),
        "down" => (from + 1).min(last),
        "pageup" => from.saturating_sub(page.max(1)),
        "pagedown" => (from + page.max(1)).min(last),
        "home" => 0,
        "end" => last,
        _ => return None,
    })
}

/// `line` as it is drawn: that of a `whole` file, which nobody shortened, no longer than it can be.
fn shown_of(line: &DiffLine, whole: bool) -> Shown {
    if whole {
        Shown::up_to(LONGEST, &line.text)
    } else {
        Shown::new(&line.text)
    }
}

/// The word of `text` at byte `at`, or the one that ends there; none between two signs.
fn word_round(text: &str, at: usize) -> Option<Range<usize>> {
    let of_word = |letter: char| letter.is_alphanumeric() || letter == '_' || is_accent(letter);
    let (before, after) = text.split_at_checked(at)?;
    let start = before
        .char_indices()
        .rev()
        .take_while(|(_, letter)| of_word(*letter))
        .last()
        .map_or(at, |(start, _)| start);
    let end = after.find(|letter| !of_word(letter)).unwrap_or(after.len()) + at;
    (start < end).then_some(start..end)
}

/// The head of the change after (`forward`) or before row `from`.
fn next_head(rows: &[DiffRow], from: Option<usize>, forward: bool) -> Option<usize> {
    let mut heads = heads(rows);
    match (from, forward) {
        (None, _) => heads.next(),
        (Some(from), true) => heads.find(|head| *head > from),
        // From inside a change, back goes to its own head first.
        (Some(from), false) => heads.filter(|head| *head < from).last(),
    }
}

/// The folder of `path` with the sign after it, and the name of its file: `src/` and `main.rs`.
fn folder_and_name(path: &str) -> (&str, &str) {
    path.split_at(path.rfind(['/', '\\']).map_or(0, |sign| sign + 1))
}

/// What a screen reader hears of `row`.
fn spoken(row: &DiffRow, words: &DiffWords) -> SharedString {
    match row {
        DiffRow::Line(line) => {
            let (what, number) = match line.change {
                Change::Added => (&words.added, line.new),
                Change::Removed => (&words.removed, line.old),
                Change::Same => (&words.unchanged, line.new.or(line.old)),
            };
            match number {
                Some(number) => format!("{what}, {} {number}: {}", words.line, line.text).into(),
                None => format!("{what}: {}", line.text).into(),
            }
        }
        DiffRow::Fold(fold) => match &fold.label {
            Some(label) => format!("{}, {label}", (words.hidden)(fold.hidden)).into(),
            None => (words.hidden)(fold.hidden),
        },
        DiffRow::Note(note) => note.clone(),
        DiffRow::File(path) => path.clone(),
    }
}

/// What a screen reader hears of a `line` of a file that is only read: its number and its words, as far as they are
/// drawn.
fn spoken_line(line: &DiffLine, words: &DiffWords) -> SharedString {
    let said = Shown::up_to(LONGEST, &line.text).text;
    match line.new {
        Some(number) => format!("{} {number}: {}", words.line, said.trim()).into(),
        None => said,
    }
}

/// The text chosen on the rows, as it is copied: each line's part, one under the other.
fn chosen_text(chosen: Chosen, rows: &[DiffRow], items: &[Item]) -> String {
    let (start, end) = chosen.ordered();
    let mut lines = Vec::new();
    let chosen_items = items.iter().enumerate().take(end.item + 1).skip(start.item);
    for (item, shown) in chosen_items {
        let Some(DiffRow::Line(line)) = shown.row_on(start.pane).and_then(|row| rows.get(row))
        else {
            continue;
        };
        let text = line.text.as_ref();
        let range = chosen.within(item, start.pane, text.len()).unwrap_or(0..0);
        if let Some(range) = super::lines::kept(&range, text) {
            lines.push(&text[range]);
        } else if item != start.item && item != end.item {
            lines.push("");
        }
    }
    lines.join("\n")
}

/// What the rows of one frame are drawn with.
struct Drawn {
    id: ElementId,
    rows: Arc<[DiffRow]>,
    items: Rc<[Item]>,
    held: Rc<Held>,
    palette: Palette,
    mono: SharedString,
    font_size: Pixels,
    numbers: f32,
    split: bool,
    wraps: bool,
    current_item: Option<usize>,
    current_row: Option<usize>,
    actions: Vec<HunkAction>,
    inserts: HashMap<usize, Inserted>,
    words: DiffWords,
    focus: FocusHandle,
    ask: Told<usize>,
    on_unfold: Option<Told<(usize, Unfold)>>,
    on_hunk: Option<Told<(usize, HunkAction)>>,
    on_number: Option<Told<(DiffSide, u32)>>,
    on_open: Option<Told<(DiffSide, u32)>>,
    whole: Option<Rc<WholeFile>>,
}

impl Drawn {
    /// The colours of the line in `row`, that `change`d: its ground, its numbers' ground, its changed words' ground.
    fn washes(&self, row: usize, change: Change) -> Option<(Hsla, Hsla, Hsla)> {
        let colour = match change {
            Change::Same => {
                let marked = self.whole.as_ref().is_some_and(|file| file.marked(row));
                // One an app marked in a file wears the ink's, neutral as every choice, and its number no more of it:
                // on more of the ink, a number in ink is hard to read.
                let ground = self.palette.ink.opacity(LINE_WASH);
                return marked.then_some((ground, transparent_black(), ground));
            }
            Change::Added => self.palette.success,
            Change::Removed => self.palette.danger,
        };
        Some((
            colour.opacity(LINE_WASH),
            colour.opacity(GUTTER_WASH),
            colour.opacity(WORD_WASH),
        ))
    }

    /// Item `item` of the list.
    fn item(self: &Rc<Self>, item: usize, window: &mut Window, cx: &mut App) -> AnyElement {
        let Some(&shown) = self.items.get(item) else {
            return div().into_any_element();
        };
        self.held.drawn.set(self.held.drawn.get() + 1);
        let current = self.current_item == Some(item);
        let rows: Vec<usize> = shown.rows().collect();
        let head = rows.iter().find_map(|row| match self.rows.get(*row) {
            Some(DiffRow::Line(line)) => line.head.clone().map(|label| (label, line.hunk)),
            _ => None,
        });
        let body = match shown {
            Item::One(row) => match &self.rows[row] {
                DiffRow::Line(line) => self.unified_line(item, row, line, current),
                DiffRow::Fold(fold) => self.fold(item, fold, current),
                DiffRow::Note(note) => self.note(note, current),
                DiffRow::File(path) => self.file(item, path, current),
            },
            Item::Pair(old, new) => self.pair(item, old, new),
        };
        let label = rows
            .iter()
            .filter_map(|row| self.rows.get(*row))
            .map(|row| match row {
                DiffRow::Line(line) if self.whole.is_some() => spoken_line(line, &self.words),
                row => spoken(row, &self.words),
            })
            .collect::<Vec<_>>()
            .join("; ");
        let inserts: Vec<AnyElement> = rows
            .iter()
            .filter_map(|row| self.inserts.get(row))
            .map(|build| build(window, cx))
            .collect();
        div()
            .id(item)
            .w_full()
            .flex()
            .flex_col()
            .map(|row| match self.rows.get(shown.row_for(Pane::New)) {
                Some(DiffRow::File(_)) => row.role(Role::Heading).aria_level(FILE_LEVEL),
                _ => row.role(Role::ListItem),
            })
            .aria_label(SharedString::from(label))
            .aria_selected(current)
            .children(head.map(|(label, hunk)| self.head(label, hunk)))
            // The rows in the typeface of equal widths; what the app lays under them in its own.
            .child(
                div()
                    .font_family(self.mono.clone())
                    .text_size(self.font_size)
                    .line_height(grown(ROW))
                    .child(body),
            )
            .when(!inserts.is_empty(), |row| {
                let held = Rc::clone(&self.held);
                row.child(
                    div().relative().flex().flex_col().children(inserts).child(
                        canvas(
                            move |bounds, _, _| {
                                if held.reaching.get().is_some_and(|(on, _)| on == item) {
                                    held.under.set(bounds.size.height);
                                }
                            },
                            |_, (), _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    ),
                )
            })
            .into_any_element()
    }

    /// A press on row `row`: the view takes the focus and the row becomes the current one.
    fn press(
        self: &Rc<Self>,
        row: usize,
        pane: Pane,
    ) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + use<> {
        let drawn = self.clone();
        move |_, window, cx| {
            hold_still(cx);
            cx.stop_propagation();
            window.focus(&drawn.focus, cx);
            if pane != Pane::Unified {
                drawn.held.pane.set(pane);
            }
            (drawn.ask)(row, window, cx);
        }
    }

    /// The head of a change: what it says, and its keys.
    fn head(self: &Rc<Self>, label: SharedString, hunk: Option<usize>) -> AnyElement {
        let palette = &self.palette;
        let keys = hunk
            .zip(self.on_hunk.clone())
            .map(|(hunk, act)| {
                self.actions
                    .iter()
                    .map(|&action| {
                        let word = match action {
                            HunkAction::Discard => &self.words.discard,
                            HunkAction::Stage => &self.words.stage,
                            HunkAction::Unstage => &self.words.unstage,
                        };
                        let act = act.clone();
                        let key = Key::new(
                            (
                                self.id.clone(),
                                SharedString::from(format!("{hunk}-{action:?}")),
                            ),
                            word.clone(),
                        )
                        .small()
                        .on_click(move |_, window, cx| act((hunk, action), window, cx));
                        if action == HunkAction::Discard {
                            key.grave()
                        } else {
                            key
                        }
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        div()
            .h(grown(HEAD_ROW))
            .flex()
            .items_center()
            .justify_between()
            .gap(grown(KEYS_GAP))
            .px(grown(BAR_PAD))
            .bg(palette.well)
            .border_t_1()
            .border_color(line(palette))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_family(self.mono.clone())
                    .text_size(self.font_size)
                    .text_color(palette.quiet)
                    .child(label),
            )
            .child(div().flex().gap(grown(KEYS_GAP)).children(keys))
            .into_any_element()
    }

    /// A folded gap, across the whole width.
    fn fold(self: &Rc<Self>, item: usize, fold: &DiffFold, current: bool) -> AnyElement {
        let palette = &self.palette;
        let keys = self.on_unfold.clone().map(|unfold| {
            fold.ways
                .iter()
                .map(|&way| {
                    let (icon, name) = match way {
                        Unfold::Up => (IconName::ArrowUp, &self.words.unfold_up),
                        Unfold::Down => (IconName::ArrowDown, &self.words.unfold_down),
                        Unfold::All => (IconName::ChevronsUpDown, &self.words.unfold_all),
                    };
                    let (unfold, gap) = (unfold.clone(), fold.gap);
                    Key::icon_only(
                        (
                            self.id.clone(),
                            SharedString::from(format!("fold-{gap}-{way:?}")),
                        ),
                        icon,
                        name.clone(),
                    )
                    .small()
                    .on_click(move |_, window, cx| unfold((gap, way), window, cx))
                })
                .collect::<Vec<_>>()
        });
        let said = match &fold.label {
            Some(label) => format!("{} · {label}", (self.words.hidden)(fold.hidden)),
            None => (self.words.hidden)(fold.hidden).to_string(),
        };
        let row = self.items[item].row_for(Pane::New);
        div()
            .relative()
            .h(grown(FOLD_ROW))
            .flex()
            .items_center()
            .gap(grown(KEYS_GAP))
            .px(grown(BAR_PAD))
            .bg(palette.well)
            .text_color(palette.quiet)
            .on_mouse_down(MouseButton::Left, self.press(row, Pane::Unified))
            .children(keys.unwrap_or_default())
            .child(div().min_w_0().truncate().child(said))
            .when(current, |fold| fold.child(self.current_line()))
            .into_any_element()
    }

    /// A word between the lines, across the whole width.
    fn note(self: &Rc<Self>, note: &SharedString, current: bool) -> AnyElement {
        let palette = &self.palette;
        div()
            .relative()
            .h(grown(FOLD_ROW))
            .flex()
            .items_center()
            .gap(grown(KEYS_GAP))
            .px(grown(BAR_PAD))
            .text_color(palette.quiet)
            .child(Icon::new(IconName::Info).small())
            .child(div().italic().min_w_0().truncate().child(note.clone()))
            .when(current, |note| note.child(self.current_line()))
            .into_any_element()
    }

    /// The heading over a file's rows: its folder quiet, its name strong. Where the room is short the folder gives way
    /// from its start, the name last.
    fn file(self: &Rc<Self>, item: usize, path: &SharedString, current: bool) -> AnyElement {
        let palette = &self.palette;
        let (folder, name) = folder_and_name(path);
        div()
            .when(item > 0, |file| file.pt(grown(FILE_GAP)))
            .child(
                div()
                    .relative()
                    .h(grown(FILE_ROW))
                    .flex()
                    .items_center()
                    .px(grown(BAR_PAD))
                    .when(!folder.is_empty(), |row| {
                        row.child(
                            div()
                                .min_w_0()
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis_start()
                                .text_color(palette.quiet)
                                .child(SharedString::from(folder.to_owned())),
                        )
                    })
                    .child(
                        div()
                            .flex_none()
                            .max_w_full()
                            .truncate()
                            .font_weight(FontWeight::BOLD)
                            .text_color(palette.ink)
                            .child(SharedString::from(name.to_owned())),
                    )
                    .when(current, |file| file.child(self.current_line())),
            )
            .into_any_element()
    }

    /// The upright line of ink at the start of the current row.
    fn current_line(&self) -> Div {
        div()
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .w(grown(CURRENT_LINE))
            .bg(self.palette.ink)
    }

    /// The body of a row of lines: one line high, or as many as its longest is broken into.
    fn lines(&self) -> Div {
        div().flex().min_h(grown(ROW))
    }

    /// A line's number in its column, `ground` behind it; a click on it is told.
    fn number(
        self: &Rc<Self>,
        row: usize,
        side: DiffSide,
        number: Option<u32>,
        ground: Option<Hsla>,
        current: bool,
    ) -> Div {
        let palette = &self.palette;
        let pane = if self.split {
            match side {
                DiffSide::Old => Pane::Old,
                DiffSide::New => Pane::New,
            }
        } else {
            Pane::Unified
        };
        let told = self.on_number.clone();
        let press = self.press(row, pane);
        div()
            .flex_none()
            .w(grown(self.numbers))
            .px(grown(NUMBER_PAD))
            .flex()
            .justify_end()
            .when_some(ground, |number, ground| number.bg(ground))
            .text_color(palette.number(current))
            .when_some(number, |cell, number| {
                cell.child(SharedString::from(number.to_string()))
                    .when(told.is_some(), |cell| cell.cursor_pointer())
                    .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                        press(event, window, cx);
                        if let Some(told) = &told {
                            told((side, number), window, cx);
                        }
                    })
            })
    }

    /// The + or − of a line.
    fn sign(&self, change: Change) -> Div {
        let (sign, ink) = match change {
            Change::Same => ("", self.palette.quiet),
            Change::Added => ("+", self.palette.success),
            Change::Removed => ("−", self.palette.danger),
        };
        div()
            .flex_none()
            .w(grown(SIGN))
            .flex()
            .justify_center()
            .text_color(ink)
            .child(sign)
    }

    /// A line's code on `pane`, scrolled across with the others; its changed words and the chosen text marked.
    fn code(self: &Rc<Self>, item: usize, row: usize, pane: Pane, line: &DiffLine) -> Div {
        let palette = &self.palette;
        let shown = shown_of(line, self.whole.is_some());
        let words = self.washes(row, line.change).map(|(_, _, word)| word);
        let chosen = self
            .held
            .chosen
            .get()
            .and_then(|chosen| chosen.within(item, pane, line.text.len()));
        let marks = words
            .into_iter()
            .flat_map(|word| line.words.iter().map(move |range| (range.clone(), word)));
        let chosen = chosen.map(|range| (range, palette.ink.opacity(CHOSEN_WASH)));
        let (lit, hits) = match &self.whole {
            None => {
                let lit = highlights(&line.text, &shown, &line.spans, marks, chosen, palette);
                (lit, None)
            }
            Some(file) => {
                let words = highlights(&line.text, &shown, &file.spans(row), [], None, palette);
                let hits = file.hits(row).set_as(|hit| shown.place(hit));
                let lit = chosen_over(hits.over(words, palette), &line.text, &shown, chosen);
                (lit, Some(hits))
            }
        };
        let text = StyledText::new(shown.text.clone()).with_highlights(lit);
        let layout = text.layout().clone();
        let telling = hits.and_then(|hits| hits.telling(&layout));
        let held = self.held.clone();
        let drawn = self.clone();
        let code = div()
            .flex_1()
            .min_w_0()
            .relative()
            .overflow_hidden()
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, window, cx| {
                    (drawn.press(row, pane))(event, window, cx);
                    let Some(spot) = drawn.held.spot_at(event.position, pane) else {
                        return;
                    };
                    if event.click_count == 2 && drawn.whole.is_some() {
                        drawn.held.chosen.set(drawn.word_at(spot, row));
                        window.refresh();
                        return;
                    }
                    if event.click_count == 2 {
                        drawn.held.chosen.set(None);
                        drawn.open(row, pane, window, cx);
                        return;
                    }
                    let anchor = match drawn.held.chosen.get() {
                        Some(chosen) if event.modifiers.shift && chosen.anchor.pane == pane => {
                            chosen.anchor
                        }
                        _ => spot,
                    };
                    drawn.held.chosen.set(Some(Chosen { anchor, head: spot }));
                    drawn.held.choosing.set(true);
                    window.refresh();
                },
            )
            .child(if self.wraps {
                div().px(grown(CODE_PAD)).whitespace_normal().child(text)
            } else {
                div()
                    .absolute()
                    .top_0()
                    // How far the code is scrolled is in the window's pixels; the padding grows with the words.
                    .left(grown(CODE_PAD - self.held.across.get() / self.held.words()))
                    .whitespace_nowrap()
                    .child(text)
            });
        code.child(
            canvas(
                move |bounds, _, _| {
                    held.code_bounds.set(bounds);
                    held.laid.borrow_mut().push(Laid {
                        item,
                        pane,
                        shown,
                        layout,
                        bounds,
                    });
                },
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .children(telling)
    }

    /// The word round `spot` in row `row`, chosen.
    fn word_at(&self, spot: Spot, row: usize) -> Option<Chosen> {
        let Some(DiffRow::Line(line)) = self.rows.get(row) else {
            return None;
        };
        let word = word_round(&line.text, spot.at)?;
        Some(Chosen {
            anchor: Spot {
                at: word.start,
                ..spot
            },
            head: Spot {
                at: word.end,
                ..spot
            },
        })
    }

    /// Opens row `row`'s line, on `pane`'s side where it is there.
    fn open(&self, row: usize, pane: Pane, window: &mut Window, cx: &mut App) {
        let (Some(open), Some(DiffRow::Line(line))) = (&self.on_open, self.rows.get(row)) else {
            return;
        };
        let at = match (pane, line.old, line.new) {
            (Pane::Old, Some(old), _) => Some((DiffSide::Old, old)),
            (_, _, Some(new)) => Some((DiffSide::New, new)),
            (_, Some(old), None) => Some((DiffSide::Old, old)),
            _ => None,
        };
        if let Some(at) = at {
            open(at, window, cx);
        }
    }

    /// A line of the unified layout: both numbers, its sign, its code.
    fn unified_line(
        self: &Rc<Self>,
        item: usize,
        row: usize,
        line: &DiffLine,
        current: bool,
    ) -> AnyElement {
        let washes = self.washes(row, line.change);
        let gutter = washes.map(|washes| washes.1);
        let file = self.whole.is_some();
        self.lines()
            .relative()
            .when_some(washes, |row, (ground, _, _)| row.bg(ground))
            .when(!file, |line_row| {
                line_row.child(self.number(row, DiffSide::Old, line.old, gutter, current))
            })
            .child(self.number(row, DiffSide::New, line.new, gutter, current))
            .when(!file, |line_row| line_row.child(self.sign(line.change)))
            .child(self.code(item, row, Pane::Unified, line))
            .when(current, |row| row.child(self.current_line()))
            .into_any_element()
    }

    /// One side of a row side by side: its number, its sign, its code — or the well where the side has no line.
    fn half(
        self: &Rc<Self>,
        item: usize,
        row: Option<usize>,
        side: DiffSide,
        other: Option<usize>,
    ) -> Div {
        let pane = match side {
            DiffSide::Old => Pane::Old,
            DiffSide::New => Pane::New,
        };
        let line = row.and_then(|row| match self.rows.get(row) {
            Some(DiffRow::Line(line)) => Some((row, line)),
            _ => None,
        });
        let half = div().relative().flex_1().min_w_0().flex();
        match line {
            None => half.bg(self.palette.well),
            Some((row, line)) => {
                let washes = self.washes(row, line.change);
                let number = match side {
                    DiffSide::Old => line.old,
                    DiffSide::New => line.new,
                };
                half.when_some(washes, |half, (ground, _, _)| half.bg(ground))
                    .child(self.number(
                        row,
                        side,
                        number,
                        washes.map(|w| w.1),
                        self.current_row == Some(row),
                    ))
                    .child(self.sign(line.change))
                    .child(self.code(item, row, pane, line))
                    // The current row is marked where it stands; a line in both, on the side the owner is on.
                    .when(
                        self.current_row == Some(row)
                            && (other != Some(row) || self.held.pane.get() == pane),
                        |half| half.child(self.current_line()),
                    )
            }
        }
    }

    /// A row side by side.
    fn pair(self: &Rc<Self>, item: usize, old: Option<usize>, new: Option<usize>) -> AnyElement {
        self.lines()
            .child(self.half(item, old, DiffSide::Old, new))
            .child(div().flex_none().w(grown(DIVIDER)).bg(line(&self.palette)))
            .child(self.half(item, new, DiffSide::New, old))
            .into_any_element()
    }
}

impl RenderOnce for DiffView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx).for_code(cx);
        let mono = cx.theme().mono_font_family.clone();
        let focus = focus_of(&self.id, window, cx).tab_stop(true);
        let focused = focus.is_focused(window);
        let held: Rc<Held> = window
            .use_keyed_state((self.id.clone(), "held"), cx, |_, _| Rc::new(Held::new()))
            .read(cx)
            .clone();
        let font_size = rems(CODE_SIZE).to_pixels(window.rem_size());
        let advance = {
            let font_id = window.text_system().resolve_font(&font(mono.clone()));
            window
                .text_system()
                .ch_advance(font_id, font_size)
                .map_or(f32::from(font_size) * ADVANCE_GUESS, f32::from)
        };

        // A new diff, or the same in another layout, is laid out anew. Rows given again in a new `Arc` but alike
        // are the same diff: the owner keeps their place and what they chose.
        let first = held.rows.borrow().is_none();
        let same_rows = held
            .rows
            .borrow()
            .as_ref()
            .is_some_and(|old| Arc::ptr_eq(old, &self.rows) || **old == *self.rows);
        let same_split = match (held.split.borrow().as_ref(), &self.split) {
            (None, None) => true,
            (Some(old), Some(new)) => Arc::ptr_eq(old, new) || **old == **new,
            _ => false,
        };
        let row = grown_px(ROW, window);
        let mut relaid = false;
        if !(same_rows
            && same_split
            && held.layout.get() == Some(self.layout)
            && held.wraps.get() == self.wraps
            && held.row.get() == row)
        {
            let (items, item_of) = items_of(&self.rows, self.layout, self.split.as_deref());
            // The same rows in another layout stay at the row at the top; new rows at the place in the list.
            let kept = held.list.logical_scroll_top();
            let top_row = held
                .items
                .borrow()
                .get(kept.item_ix)
                .and_then(|item| item.rows().next());
            let top = match top_row.filter(|_| same_rows) {
                Some(row) => item_of.get(row).copied().flatten(),
                // A file that grew shorter is left at its end, not at its beginning.
                None if self.whole.is_some() => {
                    Some(kept.item_ix.min(items.len().saturating_sub(1)))
                }
                None => Some(kept.item_ix),
            };
            if !(self.wraps && held.wraps.get() && held.row.get() == row) {
                held.usual.set(row);
                // So that the height of a row is worked out again from those that are laid out.
                held.width.set(Pixels::ZERO);
            }
            held.list
                .reset_with_uniform_height(items.len(), held.usual.get());
            held.row.set(row);
            held.wraps.set(self.wraps);
            if let Some(top) = top.filter(|top| *top < items.len()) {
                held.list.scroll_to(ListOffset {
                    item_ix: top,
                    offset_in_item: kept.offset_in_item,
                });
            }
            // What was chosen stood in the items laid out before.
            held.chosen.set(None);
            relaid = !first && self.whole.is_none();
            let widest = self
                .rows
                .iter()
                .filter_map(|row| match row {
                    DiffRow::Line(line) => {
                        let shown = shown_of(line, self.whole.is_some());
                        Some(shown.text.chars().count())
                    }
                    _ => None,
                })
                .max()
                .unwrap_or(0);
            // Broken lines leave nothing to scroll across.
            held.widest.set(if self.wraps {
                0.
            } else {
                widest as f32 * advance
            });
            let digits = self
                .rows
                .iter()
                .filter_map(|row| match row {
                    DiffRow::Line(line) => line.old.max(line.new),
                    _ => None,
                })
                .max()
                .map_or(1, |most| most.to_string().len());
            held.digits.set(digits.max(LEAST_DIGITS));
            held.scroll_across(held.across.get());
            *held.items.borrow_mut() = items.into();
            *held.item_of.borrow_mut() = item_of.into();
            held.layout.set(Some(self.layout));
            if self.layout == DiffLayout::Unified {
                held.pane.set(Pane::New);
            }
        }
        *held.rows.borrow_mut() = Some(self.rows.clone());
        *held.split.borrow_mut() = self.split.clone();
        let items = held.items.borrow().clone();
        let item_of = held.item_of.borrow().clone();

        // The app's current row wins over one asked for before it answered; a new one is scrolled into sight.
        // The code may have room now it had not: it is scrolled across no further than it can be.
        held.scroll_across(held.across.get());
        if held.seen.get() != self.current || relaid {
            held.seen.set(self.current);
            held.asked.set(None);
            // Not on the first frame: a diff opens at its top.
            if let Some(item) = self
                .current
                .and_then(|row| item_of.get(row).copied().flatten())
                .filter(|_| !first)
            {
                held.reveals(item);
            }
        }
        if self.whole.is_some()
            && let Some(row) = held.asked.get()
        {
            held.asked
                .set(Some(row.min(self.rows.len().saturating_sub(1))));
        }
        if let Some(file) = &self.whole
            && let Some((row, at)) = &file.goes
            && let Some(item) = held.item_with(*row)
        {
            held.asked.set(Some(*row));
            held.reveals(item);
            held.within.replace(Some((item, at.clone())));
        }
        if let Some(place) = &self.place {
            held.answers(place, self.whole.is_some());
        }
        let current_row = held.current().filter(|row| *row < self.rows.len());
        if let Some(place) = &self.place {
            place.0.current.set(current_row);
        }
        let current_item = current_row.and_then(|row| item_of.get(row).copied().flatten());

        let ask: Told<usize> = {
            let (held, told) = (held.clone(), self.on_current.clone());
            Rc::new(move |row: usize, window: &mut Window, cx: &mut App| {
                if held.current() != Some(row) {
                    held.asked.set(Some(row));
                    if let Some(told) = &told {
                        told(row, window, cx);
                    }
                }
                window.refresh();
            })
        };
        let digits = held.digits.get();
        let drawn = Rc::new(Drawn {
            id: self.id.clone(),
            rows: self.rows.clone(),
            items: items.clone(),
            held: held.clone(),
            palette,
            mono: mono.clone(),
            font_size,
            // The digits' advance is measured in the window's pixels; the column is drawn grown.
            numbers: digits as f32 * advance / words_scale(window) + 2. * NUMBER_PAD,
            split: self.layout == DiffLayout::Split,
            wraps: self.wraps,
            current_item,
            current_row,
            actions: self.actions.clone(),
            inserts: self.inserts,
            words: self.words,
            focus: focus.clone(),
            ask: ask.clone(),
            on_unfold: self.on_unfold.clone(),
            on_hunk: self.on_hunk.clone(),
            on_number: self.on_number,
            on_open: self.on_open,
            whole: self.whole,
        });
        held.laid.borrow_mut().clear();
        held.drawn.set(0);

        let rows_for_list = drawn.clone();
        let list = list(held.list.clone(), move |item, window, cx| {
            rows_for_list.item(item, window, cx)
        })
        .size_full();

        let keys = {
            let (held, drawn, rows, items) = (
                held.clone(),
                drawn.clone(),
                self.rows.clone(),
                items.clone(),
            );
            let (on_hunk, on_layout, on_unfold) = (self.on_hunk, self.on_layout, self.on_unfold);
            let layout = self.layout;
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                // A key of a change's head, or something the app laid under a row, keeps its own keys.
                if !drawn.focus.is_focused(window) {
                    return;
                }
                let modifiers = &event.keystroke.modifiers;
                let key = event.keystroke.key.as_str();
                let secondary = if cfg!(target_os = "macos") {
                    modifiers.platform && !modifiers.control
                } else {
                    modifiers.control && !modifiers.platform
                };
                let current = held.current().filter(|row| *row < rows.len());
                let current_item =
                    current.and_then(|row| held.item_of.borrow().get(row).copied().flatten());
                let pane = held.pane.get();
                if secondary {
                    match key {
                        "c" if !modifiers.shift && !modifiers.alt => {
                            let text = held
                                .chosen
                                .get()
                                .map(|chosen| match &drawn.whole {
                                    None => chosen_text(chosen, &rows, &items),
                                    Some(file) => {
                                        let (start, end) = chosen.ordered();
                                        // Each of a file's lines is an item of its own.
                                        file.between((start.item, start.at), (end.item, end.at))
                                            .to_owned()
                                    }
                                })
                                .filter(|text| !text.is_empty());
                            if let Some(text) = text {
                                cx.stop_propagation();
                                cx.write_to_clipboard(ClipboardItem::new_string(text));
                            }
                        }
                        "a" if !modifiers.shift && !modifiers.alt => {
                            cx.stop_propagation();
                            let on = if layout == DiffLayout::Unified {
                                Pane::Unified
                            } else {
                                pane
                            };
                            let last = items.len().saturating_sub(1);
                            let end = items
                                .iter()
                                .rev()
                                .find_map(|item| item.row_on(on))
                                .and_then(|row| match rows.get(row) {
                                    Some(DiffRow::Line(line)) => Some(line.text.len()),
                                    _ => None,
                                })
                                .unwrap_or(0);
                            held.chosen.set(Some(Chosen {
                                anchor: Spot {
                                    item: 0,
                                    pane: on,
                                    at: 0,
                                },
                                head: Spot {
                                    item: last,
                                    pane: on,
                                    at: end,
                                },
                            }));
                            window.refresh();
                        }
                        "d" if modifiers.shift && !modifiers.alt => {
                            if let Some(on_layout) = &on_layout {
                                cx.stop_propagation();
                                let other = match layout {
                                    DiffLayout::Unified => DiffLayout::Split,
                                    DiffLayout::Split => DiffLayout::Unified,
                                };
                                on_layout(other, window, cx);
                            }
                        }
                        // On the Mac ⌘⌫; elsewhere Ctrl+Shift+⌫, where Ctrl+⌫ deletes a word.
                        "backspace"
                            if !modifiers.alt && (cfg!(target_os = "macos") != modifiers.shift) =>
                        {
                            let hunk = current.and_then(|row| match rows.get(row) {
                                Some(DiffRow::Line(line)) => line.hunk,
                                _ => None,
                            });
                            if let (Some(hunk), Some(on_hunk)) = (hunk, &on_hunk)
                                && drawn.actions.contains(&HunkAction::Discard)
                            {
                                cx.stop_propagation();
                                on_hunk((hunk, HunkAction::Discard), window, cx);
                            }
                        }
                        // ⌘↑ and ⌘↓: the first row and the last.
                        "up" | "down"
                            if !modifiers.shift && !modifiers.alt && !items.is_empty() =>
                        {
                            cx.stop_propagation();
                            let item = if key == "up" { 0 } else { items.len() - 1 };
                            (drawn.ask)(items[item].row_for(pane), window, cx);
                            held.reveals(item);
                        }
                        _ => {}
                    }
                    return;
                }
                if modifiers.platform || modifiers.control {
                    return;
                }
                match key {
                    "escape" => {
                        if held.chosen.take().is_some() {
                            cx.stop_propagation();
                            window.refresh();
                        }
                    }
                    "left" | "right" if modifiers.alt => {
                        if layout == DiffLayout::Split {
                            cx.stop_propagation();
                            let on = if key == "left" { Pane::Old } else { Pane::New };
                            held.pane.set(on);
                            if let Some(item) = current_item.and_then(|item| items.get(item)) {
                                (drawn.ask)(item.row_for(on), window, cx);
                            }
                            window.refresh();
                        }
                    }
                    "left" | "right" => {
                        cx.stop_propagation();
                        let by = if key == "left" {
                            -ACROSS_STEP
                        } else {
                            ACROSS_STEP
                        };
                        if held.scroll_across(held.across.get() + by) {
                            window.refresh();
                        }
                    }
                    "up" | "down" if modifiers.alt => {
                        if let Some(head) = next_head(&rows, current, key == "down") {
                            cx.stop_propagation();
                            (drawn.ask)(head, window, cx);
                            if let Some(item) = held.item_of.borrow().get(head).copied().flatten() {
                                held.reveals(item);
                            }
                        }
                    }
                    "enter" if !modifiers.alt && !modifiers.shift => {
                        let Some(row) = current else {
                            return;
                        };
                        match rows.get(row) {
                            Some(DiffRow::Line(_)) if drawn.on_open.is_some() => {
                                cx.stop_propagation();
                                drawn.open(row, pane, window, cx);
                            }
                            Some(DiffRow::Fold(fold)) => {
                                // Enter shows it all where it can, else what it can.
                                let way = fold
                                    .ways
                                    .iter()
                                    .find(|way| **way == Unfold::All)
                                    .or(fold.ways.first());
                                if let (Some(unfold), Some(&way)) = (&on_unfold, way) {
                                    cx.stop_propagation();
                                    unfold((fold.gap, way), window, cx);
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => {
                        let viewport = held.list.viewport_bounds().size.height;
                        let page = (viewport / held.row.get().max(px(1.))).floor() as usize;
                        if let Some(item) =
                            stepped(current_item, items.len(), page, key, modifiers.alt)
                        {
                            cx.stop_propagation();
                            (drawn.ask)(items[item].row_for(pane), window, cx);
                            held.reveals(item);
                        }
                    }
                }
            }
        };

        let (wheel_held, move_held, up_held) = (held.clone(), held.clone(), held.clone());
        let (after_held, place) = (held.clone(), self.place);
        let vertical =
            dressed(Scrollbar::vertical(&held.list), &palette).id((self.id.clone(), "down"));
        let horizontal = dressed(Scrollbar::horizontal(&Across(held.clone())), &palette)
            .id((self.id.clone(), "across"));
        // What is drawn in it — the keys of a change's head — draws in the palette of its ground.
        let view = div()
            .id(self.id.clone())
            .relative()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .role(Role::List)
            .aria_label(self.name)
            .track_focus(&focus)
            .on_key_down(keys)
            // The ground of the app's scheme of code, which its ink was chosen for.
            .when_some(palette.code.ground, |diff, ground| diff.bg(ground))
            .text_color(palette.ink)
            .on_scroll(move |event, window, _| {
                let delta = event.delta.pixel_delta(row);
                if delta.x != Pixels::ZERO
                    && wheel_held.scroll_across(wheel_held.across.get() - f32::from(delta.x))
                {
                    window.refresh();
                }
            })
            .on_mouse_move(move |event, window, _| {
                if !move_held.choosing.get() || event.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                let Some(chosen) = move_held.chosen.get() else {
                    return;
                };
                if let Some(head) = move_held.spot_at(event.position, chosen.anchor.pane)
                    && head != chosen.head
                {
                    move_held.chosen.set(Some(Chosen { head, ..chosen }));
                    window.refresh();
                }
            })
            .capture_any_mouse_up(move |_, _, _| {
                up_held.choosing.set(false);
                // A click without a drag chooses nothing: Esc and ⌘C stay the app's.
                if up_held
                    .chosen
                    .get()
                    .is_some_and(|chosen| chosen.anchor == chosen.head)
                {
                    up_held.chosen.set(None);
                }
            })
            // A press anywhere in the view is its own — on a head, a note, a sign, an empty side: it moves no window.
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                hold_still(cx);
                cx.stop_propagation();
            })
            .child(list)
            // Before the scrollbars, which are drawn by the heights it sees to.
            .child(
                canvas(
                    move |_, window, cx| {
                        if after_held.after(place.as_ref()) {
                            window.defer(cx, |window, _| window.refresh());
                        }
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .size_0(),
            )
            .child(div().absolute().inset_0().child(vertical))
            .child(div().absolute().inset_0().child(horizontal))
            .keyed_ring(focused, window, cx);
        OnCode::new(view)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui_kit::{
        AppContext as _, Context, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
        ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window,
        WindowOptions, div, point, px,
    };

    use super::{
        Change, Chosen, DiffFold, DiffLayout, DiffLine, DiffPlace, DiffRow, DiffView, DiffWords,
        Item, Pane, ROW, SplitRow, Spot, chosen_text, folder_and_name, items_of, next_head,
        split_rows, spoken, stepped, word_round,
    };
    use crate::testing::Opened as _;

    fn line(change: Change, text: &str) -> DiffRow {
        DiffRow::Line(DiffLine::new(change, None, None, text))
    }

    #[test]
    fn removed_lines_stand_beside_the_added_ones_after_them() {
        let rows = [
            line(Change::Same, "a"),
            line(Change::Removed, "b"),
            line(Change::Removed, "c"),
            line(Change::Added, "B"),
            DiffRow::Fold(DiffFold::new(0, 12)),
            line(Change::Added, "d"),
            DiffRow::File("src/next.rs".into()),
        ];
        assert_eq!(
            split_rows(&rows),
            vec![
                SplitRow::Pair(Some(0), Some(0)),
                SplitRow::Pair(Some(1), Some(3)),
                SplitRow::Pair(Some(2), None),
                SplitRow::Across(4),
                SplitRow::Pair(None, Some(5)),
                SplitRow::Across(6),
            ]
        );
    }

    #[test]
    fn a_path_is_its_folder_and_the_name_of_its_file() {
        for (path, folder, name) in [
            ("src/parts/diff.rs", "src/parts/", "diff.rs"),
            (r"src\parts\diff.rs", r"src\parts\", "diff.rs"),
            ("README.md", "", "README.md"),
            ("Übung/größe.txt", "Übung/", "größe.txt"),
            ("folder/", "folder/", ""),
        ] {
            assert_eq!(folder_and_name(path), (folder, name));
        }
        let words = DiffWords::default();
        let said = spoken(&DiffRow::File("src/main.rs".into()), &words);
        assert_eq!(said, "src/main.rs", "a screen reader hears it whole");
    }

    #[test]
    fn each_row_finds_its_item_and_pairs_out_of_bounds_are_left_out() {
        let rows = [line(Change::Removed, "b"), line(Change::Added, "B")];
        let (items, item_of) = items_of(&rows, DiffLayout::Split, None);
        assert_eq!(items, vec![Item::Pair(Some(0), Some(1))]);
        assert_eq!(item_of, vec![Some(0), Some(0)]);
        let given: Arc<[SplitRow]> =
            Arc::new([SplitRow::Pair(Some(0), Some(9)), SplitRow::Across(7)]);
        let (items, _) = items_of(&rows, DiffLayout::Split, Some(&given));
        assert_eq!(items, vec![Item::Pair(Some(0), None)]);
    }

    #[test]
    fn keys_step_the_current_row_and_from_change_to_change() {
        assert_eq!(stepped(None, 10, 4, "down", false), Some(0));
        assert_eq!(stepped(Some(3), 10, 4, "pagedown", false), Some(7));
        assert_eq!(stepped(Some(8), 10, 4, "pagedown", false), Some(9));
        assert_eq!(stepped(Some(0), 10, 4, "up", false), Some(0));
        assert_eq!(stepped(Some(3), 0, 4, "down", false), None);
        let rows = [
            line(Change::Same, "a"),
            DiffRow::Line(
                DiffLine::new(Change::Added, None, Some(2), "b")
                    .hunk(0)
                    .head(""),
            ),
            line(Change::Same, "c"),
            DiffRow::Line(
                DiffLine::new(Change::Removed, Some(4), None, "d")
                    .hunk(1)
                    .head(""),
            ),
            DiffRow::Line(DiffLine::new(Change::Removed, Some(5), None, "e").hunk(1)),
        ];
        assert_eq!(next_head(&rows, None, true), Some(1));
        assert_eq!(next_head(&rows, Some(1), true), Some(3));
        assert_eq!(
            next_head(&rows, Some(4), false),
            Some(3),
            "back goes to its own head first"
        );
        assert_eq!(next_head(&rows, Some(3), false), Some(1));
        assert_eq!(next_head(&rows, Some(3), true), None);
        let headed = [
            DiffRow::Line(DiffLine::new(Change::Added, None, Some(1), "a").head("")),
            DiffRow::Line(DiffLine::new(Change::Added, None, Some(2), "b").head("")),
        ];
        assert_eq!(
            next_head(&headed, Some(1), false),
            Some(0),
            "a head without a change still goes back"
        );
    }

    #[test]
    fn a_word_is_chosen_whole_from_any_of_its_letters() {
        let text = "let größe_2 = a.b;";
        let word = 4..4 + "größe_2".len();
        assert_eq!(word_round(text, 4), Some(word.clone()));
        assert_eq!(word_round(text, 8), Some(word.clone()));
        assert_eq!(word_round(text, word.end), Some(word), "right after it");
        assert_eq!(word_round(text, text.len()), None, "after a sign");
        assert_eq!(word_round(text, 99), None);
        let apart = "u\u{308}ber uns";
        assert_eq!(word_round(apart, 1), Some(0..6), "an accent of its own");
    }

    #[test]
    fn chosen_text_is_copied_line_by_line_within_one_side() {
        let rows = [
            line(Change::Same, "alpha"),
            line(Change::Same, "beta"),
            line(Change::Same, "gamma"),
        ];
        let (items, _) = items_of(&rows, DiffLayout::Unified, None);
        let at = |item, at| Spot {
            item,
            pane: Pane::Unified,
            at,
        };
        let chosen = Chosen {
            anchor: at(2, 2),
            head: at(0, 3),
        };
        assert_eq!(chosen_text(chosen, &rows, &items), "ha\nbeta\nga");
    }

    /// How large the page is, px.
    const WIDE: f32 = 400.;
    const HIGH: f32 = 200.;
    /// How high what an app lays under a row is here, px.
    const LAID_UNDER: f32 = 90.;

    /// What the page shows, changed by a test between two frames.
    #[derive(Clone)]
    struct Shows {
        rows: Arc<[DiffRow]>,
        layout: DiffLayout,
        wraps: bool,
        under: Option<usize>,
        width: f32,
    }

    struct Page {
        shows: Rc<RefCell<Shows>>,
        place: DiffPlace,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let shows = self.shows.borrow().clone();
            let view = DiffView::new("diff", "Changes", shows.rows)
                .layout(shows.layout)
                .wraps(shows.wraps)
                .track(&self.place);
            let view = match shows.under {
                Some(row) => view.insert(row, |_, _| {
                    div()
                        .h(px(LAID_UNDER))
                        .debug_selector(|| "under".into())
                        .into_any_element()
                }),
                None => view,
            };
            div().w(px(shows.width)).h(px(HIGH)).child(view)
        }
    }

    fn opened(
        shows: Shows,
        cx: &mut TestAppContext,
    ) -> (Rc<RefCell<Shows>>, DiffPlace, VisualTestContext) {
        let (shows, place) = (Rc::new(RefCell::new(shows)), DiffPlace::new());
        let page = Page {
            shows: Rc::clone(&shows),
            place: place.clone(),
        };
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| cx.new(|_| page))
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        again(&mut visual);
        (shows, place, visual)
    }

    fn again(visual: &mut VisualTestContext) {
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
    }

    fn many(count: usize, text: impl Fn(usize) -> String) -> Arc<[DiffRow]> {
        (0..count).map(|at| line(Change::Same, &text(at))).collect()
    }

    fn short(count: usize) -> Shows {
        Shows {
            rows: many(count, |at| format!("line {at}")),
            layout: DiffLayout::Unified,
            wraps: false,
            under: None,
            width: WIDE,
        }
    }

    #[gpui_kit::test]
    fn an_app_moves_the_view_and_hears_where_it_stands(cx: &mut TestAppContext) {
        let (_, place, mut visual) = opened(short(500), cx);
        assert_eq!(place.top(), Some(0));
        place.go_to(200);
        again(&mut visual);
        assert_eq!(place.top(), Some(200));
        place.scroll_lines(3.);
        place.scroll_lines(-1.);
        again(&mut visual);
        assert_eq!(place.top(), Some(202), "steps asked in one frame add up");
        // A page is as many rows as are in sight: 200 px of 20 px each.
        place.scroll_pages(1.);
        again(&mut visual);
        assert_eq!(place.top(), Some(212));
        place.scroll_pages(-100.);
        again(&mut visual);
        assert_eq!(place.top(), Some(0), "no further than the beginning");
        place.scroll_pages(1000.);
        again(&mut visual);
        assert_eq!(place.top(), Some(490), "no further than the end");
        place.go_to(5000);
        again(&mut visual);
        assert_eq!(
            place.top(),
            Some(490),
            "a row that is not there moves nothing"
        );
    }

    #[gpui_kit::test]
    fn a_row_is_brought_into_sight_with_what_is_laid_under_it(cx: &mut TestAppContext) {
        let (shows, place, mut visual) = opened(short(500), cx);
        for (row, from) in [(9, 0), (300, 0), (40, 300)] {
            shows.borrow_mut().under = None;
            place.go_to(from);
            again(&mut visual);
            // What stands under it is new in the frame it is asked for: how high it is, nobody knows yet.
            shows.borrow_mut().under = Some(row);
            place.reach(row);
            again(&mut visual);
            let under = visual.debug_bounds("under").expect("it is drawn");
            assert!(
                under.top() >= px(0.) && under.bottom() <= px(HIGH + 1.),
                "row {row}: {under:?}"
            );
        }
        // What is in sight already does not move.
        let top = place.top();
        place.reach(40);
        again(&mut visual);
        assert_eq!(place.top(), top);
    }

    #[gpui_kit::test]
    fn long_lines_are_broken_where_the_app_wants_it(cx: &mut TestAppContext) {
        let long = "let answer = question.of(everything).asked(again);".repeat(4);
        let rows = many(300, |at| {
            if at % 2 == 0 {
                long.clone()
            } else {
                format!("line {at}")
            }
        });
        for layout in [DiffLayout::Unified, DiffLayout::Split] {
            let shows = Shows {
                rows: Arc::clone(&rows),
                layout,
                wraps: false,
                under: Some(0),
                width: WIDE,
            };
            let (shows, place, mut visual) = opened(shows, cx);
            let under = |visual: &mut VisualTestContext| {
                visual.debug_bounds("under").expect("it is drawn").top()
            };
            assert_eq!(under(&mut visual), px(ROW), "one line, however long");
            shows.borrow_mut().wraps = true;
            again(&mut visual);
            let broken = under(&mut visual);
            assert!(broken >= px(3. * ROW), "{layout:?}: {broken:?}");
            // Wider, it takes fewer lines.
            shows.borrow_mut().width = 2. * WIDE;
            again(&mut visual);
            assert!(under(&mut visual) < broken, "{layout:?}");
            // A row far down among lines of all heights is found, and so is the end.
            shows.borrow_mut().under = Some(250);
            place.reach(250);
            again(&mut visual);
            let found = visual.debug_bounds("under").expect("it is in sight");
            assert!(
                found.top() >= px(-1.) && found.bottom() <= px(HIGH + 1.),
                "{layout:?}: {found:?}"
            );
            place.go_to(299);
            again(&mut visual);
            assert!(place.top().is_some_and(|top| top > 250), "{layout:?}");
        }
    }

    #[gpui_kit::test]
    fn text_is_chosen_in_the_lines_a_long_one_is_broken_into(cx: &mut TestAppContext) {
        let words: Vec<_> = (0..60).map(|at| format!("word{at}")).collect();
        let shows = Shows {
            rows: many(1, |_| words.join(" ")),
            wraps: true,
            under: Some(0),
            ..short(0)
        };
        let (_, _, mut visual) = opened(shows, cx);
        let end = visual.debug_bounds("under").expect("it is drawn").top();
        // From the start of the second line to the end of the last but one.
        let from = point(px(WIDE / 2.), px(1.5 * ROW));
        let to = point(px(WIDE - 1.), end - px(1.5 * ROW));
        visual.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        visual.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        visual.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        visual.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-c"
        } else {
            "ctrl-c"
        });
        let text = visual
            .update(|_, cx| cx.read_from_clipboard())
            .and_then(|item| item.text())
            .expect("something is copied");
        assert!(words.join(" ").contains(&text), "{text}");
        assert!(text.contains("word20 word21"), "{text}");
        assert!(
            !text.contains("word0 ") && !text.contains("word59"),
            "{text}"
        );
    }
}
