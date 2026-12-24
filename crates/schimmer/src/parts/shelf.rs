//! What stands beside a page and leads through it ([`Shelf`]): the parts of the settings, the conversations of a
//! project, the files that changed. Its name and its keys stand at its head, under them what does not scroll — a
//! search, a choice —, and then the rows ([`ShelfRow`]) in groups, or holding rows of their own. It lies on a ground a
//! step darker than the page's ([`crate::shell::Ground::Deep`]), and the row that is shown lies on that as a card
//! ([`Palette::lifted`]), so it reads as a piece of the page beside it.
//!
//! Under a row's name stand lines the app describes ([`ShelfWords`]), before it a small sign of how it stands
//! ([`ShelfMark`]); a closed row shows the sign in it that wants the reader most. Rows shown beside the first wear a
//! quiet ground ([`Shelf::beside`]), and a search leads through the rows from its field ([`Shelf::ringed`]).
//!
//! The rows are one stop for the Tab key: ↑ ↓, Page Up, Page Down, Home and End go from row to row, → opens a row that
//! holds others or goes into it, ← closes it or goes to the row above it, Enter or Space chooses, ⇧F10 opens a row's
//! menu. Only the rows in sight are drawn, so a shelf may hold thousands; a row's height follows from what it says, so
//! where each stands is known without drawing it.

mod said;

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::{Scrollbar, spring};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::marker::Spots;
use super::menu::{CONTEXT_WIDTH, MenuState, close_when_left, menu_sheet, turn};
use super::overlay::{MenuItem, Taken};
use super::reading::interface_px;
use super::space::dressed;
use super::steps::StepState;
use super::tabs::offset_to_show;
use super::{Key, beside_root, focus_of, grown, tip, words_scale};
use crate::motion::{TURN, Turning};
use crate::ring::KeyedRing as _;
use crate::shell::{Ground, OnCard, Palette, Slab, live_dot, text_scale};
use said::Under;
pub use said::{ShelfMark, ShelfWords};

/// The width of a shelf's slab, and the least the owner can draw it to, px at the words' own size.
const WIDTH: f32 = 268.;
const LEAST: f32 = 200.;
/// The room between its head, what stands fixed under that and its rows, px.
const GAP: f32 = 14.;
/// The height of its head, px: with keys in it or without, the rows begin at the same place.
const HEAD: f32 = 32.;
/// The room between what stands in the head and in a row, px.
const ROW_GAP: f32 = 8.;
/// The room inside a row, its corner, and the room to the next one, px.
const PAD_X: f32 = 10.;
const PAD_Y: f32 = 6.;
const CORNER: f32 = 10.;
const APART: f32 = 2.;
/// The height of a row's name and of the line under it, px: with room for the letters' tails, which a cut line clips.
const NAME_LINE: f32 = 20.;
const ABOUT_LINE: f32 = 16.;
/// The circle round a row's sign, and the sign in it, px.
const RING: f32 = 26.;
const RING_ICON: f32 = 13.;
/// The dot of something that lives or waits: in a row's circle, and before a name without one, px.
const DOT: f32 = 8.;
const NAME_DOT: f32 = 7.;
/// The height of a group that folds, and the room over it, px.
const GROUP: f32 = 26.;
const GROUP_TOP: f32 = 8.;
/// The room over a row with which the list comes back to a higher level, px: over one that lies in fewer rows than the
/// line above it.
const BACK_TOP: f32 = 8.;
/// The height of a heading over rows, and the room over one that is not the first, px.
const HEADING: f32 = 22.;
const HEADING_TOP: f32 = 14.;
/// The side of the chevron of a row that holds others, and the room it stands in, px.
const CHEVRON: f32 = 12.;
const CHEVRON_ROOM: f32 = 14.;
/// How far the rows in a row stand further in, px: they begin where its circle or its name does, after its chevron.
const INDENT: f32 = CHEVRON_ROOM + ROW_GAP;
/// How far right of the pointer and under it what a row carries is drawn, px: the pointer covers nothing of it.
const BESIDE_POINTER: f32 = 12.;
/// The room round the rows inside the part that scrolls, px: the shown one's shadow lies outside it.
const ROUND: f32 = 4.;
/// How far outside the rows the scrollbar stands, px: in the slab's own room, off the shown one's card.
const BAR_OUT: f32 = 8.;
/// How far over and under what is in sight rows are drawn, px, and how much is before the first layout tells.
const AROUND: f32 = 240.;
const FIRST_SIGHT: f32 = 1200.;
/// How much of its neighbours a row shows as it is brought into sight, px.
const PEEK: f32 = 24.;
/// How many rows Page Up and Page Down go at once.
const PAGE_ROWS: usize = 10;
/// A quarter turn: an open row's chevron points down.
const QUARTER_TURN: f32 = std::f32::consts::FRAC_PI_2;
/// The level of a shelf's name among the headings, and of a group's.
const NAME_LEVEL: usize = 2;
const GROUP_LEVEL: usize = 3;
/// The name of a row to what is shown only under the pointer.
const HOVERED: &str = "shelf-row";

type Act = Rc<dyn Fn(&mut Window, &mut App)>;
type Picked = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type Opened = Rc<dyn Fn(&SharedString, bool, &mut Window, &mut App)>;
/// Lets the drawn row be dragged: it knows the kind of what is carried, which the row does not.
type Carry = Box<dyn FnOnce(Stateful<Div>) -> Stateful<Div>>;
/// How a row stands, and the app's word for it.
type Marked = (ShelfMark, SharedString);

/// What stands before a row's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sign {
    Icon(IconName),
    State(StepState),
}

/// A key at a row's end, seen while the pointer or the keys are on the row.
struct RowKey {
    icon: IconName,
    name: SharedString,
    act: Act,
}

/// What a dragged row carries, drawn at the pointer wherever the row was taken hold of.
struct AtPointer {
    carried: AnyView,
    /// Where the pointer took hold, from the row's corner: GPUI draws what is dragged from that corner on.
    held: Point<Pixels>,
}

impl Render for AtPointer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        beside_root(cx)
            .pl(self.held.x + px(BESIDE_POINTER))
            .pt(self.held.y + px(BESIDE_POINTER))
            .child(self.carried.clone())
    }
}

/// A row of a [`Shelf`]: its name, quiet lines under it, a sign before it and something at its end — or a group with
/// a small name that folds ([`Self::group`]).
pub struct ShelfRow {
    key: SharedString,
    name: SharedString,
    about: Option<SharedString>,
    /// What stands under its name after that line.
    under: Vec<Under>,
    mark: Option<Marked>,
    spoken: Option<SharedString>,
    sign: Option<Sign>,
    state_name: Option<SharedString>,
    live: Option<SharedString>,
    note: Option<SharedString>,
    end: Option<AnyElement>,
    keys: Vec<RowKey>,
    faint: bool,
    tip: Option<SharedString>,
    menu: Vec<MenuItem>,
    take: Option<Taken>,
    carry: Option<Carry>,
    /// The rows it holds, where it holds any.
    rows: Vec<ShelfRow>,
    holds: bool,
    open: bool,
    group: bool,
}

impl FluentBuilder for ShelfRow {}

impl ShelfRow {
    /// The row `name`. `key` is its own in the whole shelf, also among the rows in other rows: by it the app is told
    /// what was chosen, and the row is known when others come or go.
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            about: None,
            under: Vec::new(),
            mark: None,
            spoken: None,
            sign: None,
            state_name: None,
            live: None,
            note: None,
            end: None,
            keys: Vec::new(),
            faint: false,
            tip: None,
            menu: Vec::new(),
            take: None,
            carry: None,
            rows: Vec::new(),
            holds: false,
            open: false,
            group: false,
        }
    }

    /// A small quiet name over `rows` that folds them away ("Gestern"): a click anywhere on it opens and closes it
    /// ([`Self::open`]). Its rows stand no further in than it does, and without rows it is not shown.
    pub fn group(
        key: impl Into<SharedString>,
        name: impl Into<SharedString>,
        rows: impl IntoIterator<Item = ShelfRow>,
    ) -> Self {
        Self {
            group: true,
            ..Self::new(key, name).rows(rows)
        }
    }

    /// A quiet line under its name: where a file lies, when a conversation was.
    pub fn about(mut self, about: impl Into<SharedString>) -> Self {
        self.about = Some(about.into());
        self
    }

    /// One more quiet line under its name, after [`Self::about`], of `words` beside each other: when it was worked in,
    /// how many more were found, its branch. Where they have no room the last is cut, and the others only once nothing
    /// is left of it. Each call adds a line, one without words none; a [`Self::group`] shows only its name.
    pub fn line(mut self, words: impl IntoIterator<Item = ShelfWords>) -> Self {
        let words: Vec<ShelfWords> = words.into_iter().collect();
        if !words.is_empty() {
            self.under.push(Under::Line(words));
        }
        self
    }

    /// `words` over `lines` lines under its name, as [`Self::line`] adds one: where in it the words looked for stand
    /// ([`ShelfWords::lit`]). What is longer is cut; what is shorter keeps the room, so that how high the row is does
    /// not hang on where the words break.
    pub fn passage(mut self, words: ShelfWords, lines: usize) -> Self {
        self.under.push(Under::Passage(words, lines.max(1)));
        self
    }

    /// How what it leads to stands, as a small sign before its name and without a circle, for rows that mostly have
    /// nothing to tell; `named` says it to a screen reader ("wartet auf dich"). It stands in place of the dot of
    /// [`Self::live`]. While a row that holds others is closed, the sign among theirs that wants the reader most
    /// ([`ShelfMark`]) stands after its name, and is heard also where the app gave the row's words itself
    /// ([`Self::spoken`]).
    pub fn mark(mut self, mark: ShelfMark, named: impl Into<SharedString>) -> Self {
        self.mark = Some((mark, named.into()));
        self
    }

    /// What it leads to, as a sign in a circle; the circle is full where the row is shown, or one of the rows in it.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.sign = Some(Sign::Icon(icon));
        self
    }

    /// How what it leads to stands, in the circle in place of [`Self::icon`]: a dot for what runs or waits, a tick, a
    /// cross. The circle stays as it is where the row is shown, so the state keeps its colour. A screen reader hears
    /// it.
    pub fn state(mut self, state: StepState) -> Self {
        self.sign = Some(Sign::State(state));
        self
    }

    /// The app's own word for how it stands ("pausiert"), in place of the library's: for a screen reader.
    pub fn state_name(mut self, name: impl Into<SharedString>) -> Self {
        self.state_name = Some(name.into());
        self
    }

    /// Something lives there: a dot of the accent, at the shoulder of its circle or before its name. `named` tells it
    /// to a screen reader ("arbeitet").
    pub fn live(mut self, named: impl Into<SharedString>) -> Self {
        self.live = Some(named.into());
        self
    }

    /// Small and quiet at its end: how many it holds.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Anything else at its end: a badge, a tick, how many lines came and went. It is as high as the row's words at
    /// most.
    pub fn end(mut self, end: impl IntoElement) -> Self {
        self.end = Some(end.into_any_element());
        self
    }

    /// A key at its end that does `act`, seen while the pointer is on the row or the keys are, in place of what stands
    /// there else: the Tab key goes on to it from the row. Where nothing else stands there, the row's name has all the
    /// room and ends before the key only while that is seen. `name` says what it does. What it does belongs into the
    /// row's menu ([`Self::menu`]) as well.
    pub fn key(
        mut self,
        icon: IconName,
        name: impl Into<SharedString>,
        act: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.keys.push(RowKey {
            icon,
            name: name.into(),
            act: Rc::new(act),
        });
        self
    }

    /// What can be done with it: a right click opens `items` at the pointer, ⇧F10 under the row the keys are on, and
    /// `take` is called with the one taken.
    pub fn menu(
        mut self,
        items: impl IntoIterator<Item = MenuItem>,
        take: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.menu = items.into_iter().collect();
        self.take = Some(Rc::new(take));
        self
    }

    /// Dragged, it carries `carried`, which is drawn at the pointer as it renders itself; what takes it listens with
    /// GPUI's `on_drop::<T>`. A click still chooses the row: only a press that moves drags it, and one on its chevron
    /// or its keys never does. Nobody drags from the keyboard, so what a drop does belongs into the row's menu
    /// ([`Self::menu`]) or on a key as well.
    pub fn carries<T: Clone + Render>(mut self, carried: T) -> Self {
        self.carry = Some(Box::new(move |row| {
            row.on_drag(carried, |carried, held, _, cx| {
                let carried = cx.new(|_| carried.clone()).into();
                cx.new(|_| AtPointer { carried, held })
            })
        }));
        self
    }

    /// What is told of it while the pointer rests on it.
    pub fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
        self
    }

    /// All of it in words for a screen reader; unless told, its name and what else it shows as words.
    pub fn spoken(mut self, spoken: impl Into<SharedString>) -> Self {
        self.spoken = Some(spoken.into());
        self
    }

    /// Drawn fainter: there, but done with — a file that was gone over.
    pub fn faint(mut self) -> Self {
        self.faint = true;
        self
    }

    /// The rows it holds, shown under it while it is [`Self::open`]: it gets a chevron that opens and closes it.
    pub fn rows(mut self, rows: impl IntoIterator<Item = ShelfRow>) -> Self {
        self.rows = rows.into_iter().collect();
        self.holds = true;
        self
    }

    /// Whether the rows it holds are shown; kept by the app, which is told what its chevron asks for
    /// ([`Shelf::on_open`]).
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Whether the row `key` is in it, however deep.
    fn has(&self, key: &SharedString) -> bool {
        self.rows.iter().any(|row| row.key == *key || row.has(key))
    }

    /// The sign among those of the rows in it, however deep, that wants the reader most.
    fn folded_mark(&self) -> Option<&Marked> {
        let marks = self
            .rows
            .iter()
            .flat_map(|row| row.mark.iter().chain(row.folded_mark()));
        // The first of equals, so that a screen reader hears one word for them from frame to frame.
        marks.min_by_key(|(mark, _)| *mark)
    }

    /// How high it is, px at the words' own size: from what it says, so where every row stands is known undrawn.
    fn height(&self) -> f32 {
        if self.group {
            return GROUP;
        }
        let under = self.under.iter().map(Under::lines).sum::<usize>();
        let lines = usize::from(self.about.is_some()) + under;
        let words = NAME_LINE + ABOUT_LINE * lines as f32;
        let sign = self.sign.map_or(0., |_| RING);
        words.max(sign) + 2. * PAD_Y
    }

    /// What a screen reader hears of it, `folded` being the sign of what is folded away in it.
    fn heard(&self, folded: Option<&Marked>) -> SharedString {
        if let Some(spoken) = &self.spoken {
            // The shelf adds that sign by itself, so it says it by itself, too.
            return match folded {
                Some((_, named)) => format!("{spoken}, {named}").into(),
                None => spoken.clone(),
            };
        }
        let state = match self.sign {
            Some(Sign::State(state)) => {
                let own = self.state_name.clone();
                Some(own.unwrap_or_else(|| state.name().into()))
            }
            _ => None,
        };
        let stands = [
            Some(&self.name),
            state.as_ref(),
            self.mark.as_ref().map(|(_, named)| named),
            folded.map(|(_, named)| named),
            self.live.as_ref(),
            self.about.as_ref().filter(|_| !self.group),
        ];
        // A group shows only its name.
        let under = self.under.iter().filter(|_| !self.group);
        let under = under.flat_map(Under::words);
        stands
            .into_iter()
            .flatten()
            .chain(under.map(ShelfWords::text))
            .chain(self.note.as_ref())
            .map(SharedString::as_ref)
            .collect::<Vec<&str>>()
            .join(", ")
            .into()
    }
}

/// A line of the shelf's list as it is shown.
struct Line {
    /// Where it begins under the list's top, and how high it is, px at the words' own size.
    top: f32,
    height: f32,
    holds: Held,
}

enum Held {
    Heading(SharedString),
    Row {
        row: Box<ShelfRow>,
        /// Its number among the rows alone ([`Step`]).
        step: usize,
        /// In how many rows it lies, and how many of them set it further in.
        level: usize,
        indent: usize,
        /// Whether the row shown is one of those in it.
        within: bool,
        /// The sign of those in it, while it is closed.
        folded: Option<Marked>,
    },
}

/// A row as the keys know it.
#[derive(Clone, Debug, PartialEq)]
struct Step {
    key: SharedString,
    top: f32,
    height: f32,
    /// The number of the row it lies in.
    parent: Option<usize>,
    holds: bool,
    open: bool,
    group: bool,
    /// The first item of its menu that can be taken.
    menu: Option<usize>,
}

/// The lines of a list, top to bottom, its rows for the keys, and how high all of it is.
#[derive(Default)]
struct Laid {
    lines: Vec<Line>,
    steps: Vec<Step>,
    height: f32,
}

impl Laid {
    /// `groups` with their headings, those in open rows too, `chosen` being the row shown.
    fn of(groups: Vec<Group>, chosen: Option<&SharedString>) -> Self {
        let mut laid = Self::default();
        for (name, rows) in groups {
            // A group without rows is none, nor is one whose only rows are groups without rows.
            if rows.iter().all(is_nothing) {
                continue;
            }
            if let Some(name) = name {
                laid.line(HEADING_TOP, HEADING, Held::Heading(name));
            }
            laid.rows(rows, (0, 0), None, chosen);
        }
        laid
    }

    /// Adds a line `height` high, with `over` px more above it where it is not the first.
    fn line(&mut self, over: f32, height: f32, holds: Held) {
        let over = if self.lines.is_empty() { 0. } else { over };
        let top = self.height + over;
        self.height = top + height + APART;
        self.lines.push(Line { top, height, holds });
    }

    fn rows(
        &mut self,
        rows: Vec<ShelfRow>,
        (level, indent): (usize, usize),
        parent: Option<usize>,
        chosen: Option<&SharedString>,
    ) {
        for mut row in rows {
            if is_nothing(&row) {
                continue;
            }
            let within = chosen.is_some_and(|chosen| row.has(chosen));
            let folded = if row.open {
                None
            } else {
                row.folded_mark().cloned()
            };
            let inside = std::mem::take(&mut row.rows);
            let (open, group, height) = (row.open, row.group, row.height());
            let step = self.steps.len();
            self.steps.push(Step {
                key: row.key.clone(),
                top: 0.,
                height,
                parent,
                holds: row.holds,
                open,
                group,
                menu: row.menu.iter().position(|item| !item.disabled),
            });
            let held = Held::Row {
                row: Box::new(row),
                step,
                level,
                indent,
                within,
                folded,
            };
            let over = if group {
                GROUP_TOP
            } else if self.level().is_some_and(|before| before > level) {
                BACK_TOP
            } else {
                0.
            };
            self.line(over, height, held);
            self.steps[step].top = self.lines.last().map_or(0., |line| line.top);
            if open {
                let deeper = (level + 1, if group { indent } else { indent + 1 });
                self.rows(inside, deeper, Some(step), chosen);
            }
        }
    }

    /// In how many rows the last line lies, where it is a row.
    fn level(&self) -> Option<usize> {
        match self.lines.last()?.holds {
            Held::Row { level, .. } => Some(level),
            Held::Heading(_) => None,
        }
    }

    /// The lines that show between `from` and `to`, px at the words' own size.
    fn in_sight(&self, from: f32, to: f32) -> Range<usize> {
        let first = self
            .lines
            .partition_point(|line| line.top + line.height < from);
        let end = self.lines.partition_point(|line| line.top <= to);
        first..end.max(first)
    }
}

/// Whether `row` is a group without rows, which is not shown.
fn is_nothing(row: &ShelfRow) -> bool {
    row.group && row.rows.iter().all(is_nothing)
}

/// What a key asks of a shelf.
#[derive(Debug, PartialEq, Eq)]
enum Asked {
    /// The ring to this row.
    Ring(usize),
    /// This row opened, or closed.
    Open(usize, bool),
    /// This row chosen.
    Pick(usize),
}

/// Where `key` takes a ring that is on row `at`, the last being `last`: to the next, or a page on.
fn stepped(at: usize, last: usize, key: &str) -> Option<usize> {
    match key {
        "down" => Some((at + 1).min(last)),
        "up" => Some(at.saturating_sub(1)),
        "pagedown" => Some((at + PAGE_ROWS).min(last)),
        "pageup" => Some(at.saturating_sub(PAGE_ROWS)),
        _ => None,
    }
}

/// What `key` asks of the shelf whose ring is on row `at` of `steps`.
fn asked(steps: &[Step], at: usize, key: &str) -> Option<Asked> {
    let row = steps.get(at)?;
    let last = steps.len() - 1;
    let ring = |to: usize| (to != at).then_some(Asked::Ring(to));
    match key {
        "down" | "up" | "pagedown" | "pageup" => ring(stepped(at, last, key)?),
        "home" => ring(0),
        "end" => ring(last),
        "right" if row.holds && !row.open => Some(Asked::Open(at, true)),
        "right" => steps
            .get(at + 1)
            .filter(|next| next.parent == Some(at))
            .map(|_| Asked::Ring(at + 1)),
        "left" if row.holds && row.open => Some(Asked::Open(at, false)),
        "left" => row.parent.map(Asked::Ring),
        // A group is nothing to be shown: it opens and closes.
        "enter" | "space" if row.group => Some(Asked::Open(at, !row.open)),
        "enter" | "space" => Some(Asked::Pick(at)),
        _ => None,
    }
}

/// What a shelf keeps from frame to frame.
#[derive(Default)]
struct Kept {
    scroll: ScrollHandle,
    /// The row under the ring of the keys, and its number then: where it is gone, the one in its place has the ring.
    ring: Option<SharedString>,
    ring_at: usize,
    /// The row shown when last drawn: when the app shows another, the ring goes there and it comes into sight.
    seen: Option<SharedString>,
    /// The row the app last put the ring on ([`Shelf::ringed`]).
    led: Option<SharedString>,
    /// Whether the focus was in the list when last drawn.
    held: bool,
    /// The row to be brought into sight once it is there and the list was laid out.
    brings: Option<SharedString>,
    /// The row pressed last, until the keys go on: it is where the pointer is.
    pressed: Option<SharedString>,
    /// The row whose menu was opened last.
    menu_of: Option<SharedString>,
}

impl Kept {
    /// Takes the row the app shows now, the one it puts the ring on, and the rows as they are.
    fn settle(
        &mut self,
        steps: &[Step],
        chosen: Option<&SharedString>,
        led: Option<&SharedString>,
    ) {
        if self.seen.as_ref() != chosen {
            self.seen = chosen.cloned();
            self.brings = chosen.cloned();
            if chosen.is_some() {
                self.ring = chosen.cloned();
            }
        }
        // After the row shown: where both are new, the reader's keys are on this one.
        if self.led.as_ref() != led {
            self.led = led.cloned();
            if led.is_some() {
                self.brings = led.cloned();
                self.ring = led.cloned();
                self.pressed = None;
            }
        }
        let at = self
            .ring
            .as_ref()
            .and_then(|key| steps.iter().position(|step| step.key == *key));
        self.ring_at = at.unwrap_or(self.ring_at.min(steps.len().saturating_sub(1)));
    }

    /// Takes whether the focus is in the list. As the Tab key (`keyed`) brings it there, the list's own ring begins on
    /// the row `led` the app had it on, wherever the pointer or the row shown took it since.
    fn hold(&mut self, held: bool, keyed: bool, led: Option<&SharedString>) {
        let enters = held && !self.held;
        self.held = held;
        if enters && keyed && led.is_some() {
            self.ring = led.cloned();
            self.brings = led.cloned();
            self.pressed = None;
        }
    }

    /// The number of the row under the ring among `steps`: as it stands now, a key held down asks again before the
    /// list is drawn again.
    fn ringed(&self, steps: &[Step]) -> usize {
        self.ring
            .as_ref()
            .and_then(|key| steps.iter().position(|step| step.key == *key))
            .unwrap_or(self.ring_at)
    }

    /// The ring to `step`, number `at`, which comes into sight.
    fn ring_to(&mut self, step: &Step, at: usize) {
        self.ring = Some(step.key.clone());
        self.ring_at = at;
        self.brings = self.ring.clone();
        self.pressed = None;
    }

    /// The ring to `step`, number `at`, which was pressed: the list stays as it lies.
    fn press(&mut self, step: &Step, at: usize) {
        self.ring = Some(step.key.clone());
        self.ring_at = at;
        self.pressed = self.ring.clone();
    }
}

/// How many shelves are being laid out around the parts drawn now ([`OnShelf`]).
#[derive(Default)]
struct OnShelves(usize);

impl Global for OnShelves {}

/// Whether the parts laid out now stand on a shelf: a tree's chosen row lies on it as a card, as the shelf's own do.
pub(super) fn on_shelf(cx: &App) -> bool {
    cx.try_global::<OnShelves>()
        .is_some_and(|shelves| shelves.0 > 0)
}

/// What it holds stands on a shelf ([`on_shelf`]), counted while it is laid out.
struct OnShelf(AnyElement);

impl Element for OnShelf {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        cx.default_global::<OnShelves>().0 += 1;
        let layout = self.0.request_layout(window, cx);
        cx.default_global::<OnShelves>().0 -= 1;
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.paint(window, cx);
    }
}

type Group = (Option<SharedString>, Vec<ShelfRow>);

/// What stands beside a page and leads through it. See the module. As a slab of the window it comes from
/// [`Self::slab`]; without, it fills what holds it:
///
/// ```no_run
/// # use schimmer::parts::{Shelf, ShelfRow};
/// # use schimmer::shell::{Shell, Slab};
/// # use gpui_kit::assets::IconName;
/// # use gpui_kit::{App, IntoElement, SharedString, div};
/// # fn page(shown: SharedString, folded: bool, cx: &App) -> Shell {
/// let shelf = Shelf::new("settings", "Settings")
///     .group("Looks", [
///         ShelfRow::new("theme", "Appearance").icon(IconName::Palette).about("Colours, typeface"),
///     ])
///     .chosen(Some(shown))
///     .on_pick(|key, _, cx| { /* show the part `key` */ });
/// Shell::new("main")
///     .slab(shelf.slab(cx).folds("Settings").folded(folded).on_fold(|folded, _, cx| { /* keep it */ }))
///     .slab(Slab::new("page", div()))
/// # }
/// ```
#[derive(IntoElement)]
pub struct Shelf {
    id: SharedString,
    name: SharedString,
    note: Option<SharedString>,
    keys: Vec<AnyElement>,
    fixed: Option<AnyElement>,
    groups: Vec<Group>,
    content: Option<AnyElement>,
    empty: Option<AnyElement>,
    chosen: Option<SharedString>,
    beside: Vec<SharedString>,
    led: Option<SharedString>,
    pick: Option<Picked>,
    twice: Option<Picked>,
    opened: Option<Opened>,
    leaves_focus: bool,
}

impl Shelf {
    /// An empty shelf called `name`, which stands at its head.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            note: None,
            keys: Vec::new(),
            fixed: None,
            groups: Vec::new(),
            content: None,
            empty: None,
            chosen: None,
            beside: Vec::new(),
            led: None,
            pick: None,
            twice: None,
            opened: None,
            leaves_focus: false,
        }
    }

    /// Small and quiet beside its name: how much there is.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// A key at the end of its head, mostly a [`Key::icon_only`]: what makes a new one.
    pub fn key(mut self, key: impl IntoElement) -> Self {
        self.keys.push(key.into_any_element());
        self
    }

    /// What stands under its head and does not scroll with the rows: a search, tabs.
    pub fn fixed(mut self, fixed: impl IntoElement) -> Self {
        self.fixed = Some(fixed.into_any_element());
        self
    }

    /// `rows` under the small heading `name`; without rows there is no heading either. A heading that folds its rows
    /// away is a [`ShelfRow::group`].
    pub fn group(
        mut self,
        name: impl Into<SharedString>,
        rows: impl IntoIterator<Item = ShelfRow>,
    ) -> Self {
        self.groups
            .push((Some(name.into()), rows.into_iter().collect()));
        self
    }

    /// `rows` without a heading.
    pub fn rows(mut self, rows: impl IntoIterator<Item = ShelfRow>) -> Self {
        self.groups.push((None, rows.into_iter().collect()));
        self
    }

    /// What stands in place of the rows while there are none, mostly a [`super::EmptyState`].
    pub fn empty(mut self, empty: impl IntoElement) -> Self {
        self.empty = Some(empty.into_any_element());
        self
    }

    /// The app's own in place of the rows, under the same head: a [`super::Tree`] of files, whose chosen row lies on
    /// the shelf as a card, too. It fills the room, scrolls by itself, and stands a row's inner room further out than
    /// the head, so that the words of rows line up with it.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// The key of the row that is shown, which lies on the shelf as a card. Where the app shows another — by a
    /// shortcut, or because it is new —, that comes into sight. One in a closed row is not opened for: the row it is
    /// in only shows that it holds it.
    pub fn chosen(mut self, key: Option<SharedString>) -> Self {
        self.chosen = key;
        self
    }

    /// The keys of the rows whose pages are shown as well, beside the one of [`Self::chosen`]: they wear the quiet
    /// ground a row has under the pointer, and only that one lies on a card.
    pub fn beside<K: Into<SharedString>>(mut self, keys: impl IntoIterator<Item = K>) -> Self {
        self.beside = keys.into_iter().map(Into::into).collect();
        self
    }

    /// The key of the row the ring is on while the focus is elsewhere: in a search whose field answers ↑ and ↓ itself
    /// and is written in all the while. Where it changes, that row comes into sight; the app moves it
    /// ([`Self::ring_after`]) and does what Enter asks. Once the Tab key reaches the rows, their own keys go on from
    /// there. As with [`Self::chosen`], no closed row is opened for it. A screen reader follows the focus and hears
    /// nothing of the ring: GPUI tells it only of a row in what has the focus.
    pub fn ringed(mut self, key: Option<SharedString>) -> Self {
        self.led = key;
        self
    }

    /// The row the ring of a search ([`Self::ringed`]) goes to from `at` as `pressed` is heard in its field: ↑ and ↓
    /// take it to the next of `rows`, Page Up and Page Down as far as in the list itself, and at either end it stays.
    /// `rows` are the keys of the rows found, top to bottom; where the ring is on none of them, it begins on the
    /// first. `None` where the key is another, which is the field's or the app's:
    ///
    /// ```
    /// # use schimmer::parts::Shelf;
    /// # use gpui_kit::{Keystroke, SharedString};
    /// let found: [SharedString; 2] = ["notes".into(), "tests".into()];
    /// let down = Keystroke::parse("down").expect("a key");
    /// let led = Shelf::ring_after(&found, None, &down);
    /// assert_eq!(led, Some("notes".into()));
    /// assert_eq!(Shelf::ring_after(&found, led.as_ref(), &down), Some("tests".into()));
    /// ```
    pub fn ring_after(
        rows: &[SharedString],
        at: Option<&SharedString>,
        pressed: &Keystroke,
    ) -> Option<SharedString> {
        if pressed.modifiers.modified() {
            return None;
        }
        let last = rows.len().checked_sub(1)?;
        let at = at.and_then(|at| rows.iter().position(|row| row == at));
        let to = stepped(at.unwrap_or(0), last, &pressed.key)?;
        // Where the ring is on none of them, whichever of these keys it is begins it.
        rows.get(if at.is_some() { to } else { 0 }).cloned()
    }

    /// Called with the key of the row a click, Enter or Space chooses; never with that of a [`ShelfRow::group`].
    pub fn on_pick(
        mut self,
        pick: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }

    /// Called with the key of a row clicked twice — to rename it —, after the first of the clicks chose it.
    pub fn on_double(
        mut self,
        twice: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.twice = Some(Rc::new(twice));
        self
    }

    /// Called with the key of a row that holds others and whether it is to be open ([`ShelfRow::open`]).
    pub fn on_open(
        mut self,
        opened: impl Fn(&SharedString, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.opened = Some(Rc::new(opened));
        self
    }

    /// A press on its rows leaves the focus where it is: in the field of the conversation beside it, say, so one goes
    /// on writing. The Tab key reaches the rows all the same.
    pub fn leaves_focus(mut self) -> Self {
        self.leaves_focus = true;
        self
    }

    /// Its slab: on the deep ground, as wide as a shelf is — the owner draws it wider or narrower by the seam beside
    /// it —, and a drawer where the window has no room for it, behind a key named as the shelf is. An app that lets it
    /// be folded by hand adds [`Slab::folds`], one that keeps its width [`Slab::width`] and [`Slab::on_resize`], one
    /// that wants no drawer [`Slab::stays`].
    pub fn slab(self, cx: &App) -> Slab {
        let scale = text_scale(cx);
        let (id, name) = (self.id.clone(), self.name.clone());
        Slab::new(id, self)
            .ground(Ground::Deep)
            .min(LEAST * scale)
            .grow(0.)
            .width(Some(WIDTH * scale))
            .yields(name, IconName::PanelLeft)
    }

    /// Its head: its name, how much there is, its keys.
    fn head(
        id: &ElementId,
        name: SharedString,
        note: Option<SharedString>,
        keys: Vec<AnyElement>,
        palette: &Palette,
    ) -> Div {
        let heard = match &note {
            Some(note) => format!("{name}, {note}").into(),
            None => name.clone(),
        };
        h_flex()
            .w_full()
            .flex_none()
            .min_h(grown(HEAD))
            .gap(grown(ROW_GAP))
            .child(
                h_flex()
                    .id((id.clone(), "name"))
                    .role(Role::Heading)
                    .aria_level(NAME_LEVEL)
                    .aria_label(heard)
                    .flex_1()
                    .min_w_0()
                    .gap(grown(ROW_GAP))
                    .child(
                        div()
                            .flex_shrink(1.)
                            .min_w_0()
                            .truncate()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(palette.ink)
                            .child(name),
                    )
                    .children(note.map(|note| quiet(note, palette))),
            )
            .children(keys)
    }
}

/// `words` small and quiet, on one line.
fn quiet(words: SharedString, palette: &Palette) -> Div {
    div()
        .flex_none()
        .text_xs()
        .line_height(grown(ABOUT_LINE))
        .text_color(palette.quiet)
        .child(words)
}

impl RenderOnce for Shelf {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let id = ElementId::from(self.id);
        let head = Self::head(&id, self.name.clone(), self.note, self.keys, &palette);
        let laid = Laid::of(self.groups, self.chosen.as_ref());
        let rows = match (self.content, self.empty) {
            (Some(content), _) => content,
            (None, Some(empty)) if laid.steps.is_empty() => empty,
            _ => List {
                id: (id.clone(), "rows").into(),
                name: self.name,
                laid,
                chosen: self.chosen,
                beside: self.beside,
                led: self.led,
                pick: self.pick,
                twice: self.twice,
                opened: self.opened,
                leaves_focus: self.leaves_focus,
            }
            .into_any_element(),
        };
        OnShelf(
            v_flex()
                .id(id)
                .size_full()
                .gap(grown(GAP))
                .child(head)
                .children(self.fixed.map(|fixed| div().flex_none().child(fixed)))
                // As wide as the rows' cards: what is in them stands in line with the head.
                .child(div().flex_1().min_h_0().mx(grown(-PAD_X)).child(rows))
                .into_any_element(),
        )
    }
}

/// The rows of a shelf.
#[derive(IntoElement)]
struct List {
    id: ElementId,
    name: SharedString,
    laid: Laid,
    chosen: Option<SharedString>,
    beside: Vec<SharedString>,
    led: Option<SharedString>,
    pick: Option<Picked>,
    twice: Option<Picked>,
    opened: Option<Opened>,
    leaves_focus: bool,
}

impl RenderOnce for List {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let kept = window.use_keyed_state((self.id.clone(), "kept"), cx, |_, _| Kept::default());
        let menu =
            window.use_keyed_state((self.id.clone(), "menu"), cx, |_, cx| MenuState::new(cx));
        let focus = focus_of(&self.id, window, cx);
        let Laid {
            lines,
            steps,
            height,
        } = self.laid;
        let steps = Rc::new(steps);
        let held = focus.contains_focused(window, cx);
        let keyed = window.last_input_was_keyboard();
        kept.update(cx, |kept, _| {
            kept.hold(held, keyed, self.led.as_ref());
            kept.settle(&steps, self.chosen.as_ref(), self.led.as_ref());
        });
        let scroll = kept.read(cx).scroll.clone();
        // As it was last laid out: nothing yet in the first frame.
        let view = scroll.bounds().size.height;
        let scale = words_scale(window);
        let lies = Measure { height, scale };
        if view > Pixels::ZERO {
            bring(&kept, &steps, lies, cx);
        }

        let sight = if view > Pixels::ZERO {
            f32::from(view) / scale
        } else {
            FIRST_SIGHT
        };
        let most = (height + 2. * ROUND - sight).max(0.);
        let from = (-f32::from(scroll.offset().y) / scale).clamp(0., most) - ROUND;
        let laid = Laid {
            lines,
            steps: Vec::new(),
            height,
        };
        let shown = laid.in_sight(from - AROUND, from + sight + AROUND);

        let at = kept.read(cx).ringed(&steps);
        let drawing = Drawing {
            id: &self.id,
            // A tree to a screen reader only where rows hold rows.
            tree: steps.iter().any(|step| step.holds),
            ringed: held.then_some(at),
            led: self.led.filter(|_| !held),
            focused: focus.is_focused(window),
            leaves_focus: self.leaves_focus,
            pick: self.pick.clone(),
            twice: self.twice,
            opened: self.opened.clone(),
            focus: focus.clone(),
            kept: kept.clone(),
            menu: menu.clone(),
            steps: Rc::clone(&steps),
            lies,
            palette,
        };
        let menu_of = kept.read(cx).menu_of.clone();
        let mut asked_menu = None;
        let mut drawn = Vec::with_capacity(shown.len());
        for (index, line) in laid.lines.into_iter().enumerate() {
            let slot = div()
                .absolute()
                .top(grown(ROUND + line.top))
                .left(grown(ROUND))
                .right(grown(ROUND))
                .h(grown(line.height));
            match line.holds {
                Held::Heading(name) if shown.contains(&index) => {
                    let id = (self.id.clone(), format!("heading:{index}"));
                    drawn.push(slot.child(heading(id.into(), name, &palette)));
                }
                Held::Heading(_) => {}
                Held::Row {
                    mut row,
                    step,
                    level,
                    indent,
                    within,
                    folded,
                } => {
                    if menu_of.as_ref() == Some(&row.key) {
                        // Its menu stays while the row scrolls out of sight.
                        asked_menu = Some((row.menu.clone(), row.take.take()));
                    }
                    if shown.contains(&index) {
                        let chosen = self.chosen.as_ref() == Some(&row.key);
                        let place = Place {
                            step,
                            level,
                            chosen,
                            beside: self.beside.contains(&row.key),
                            within,
                            folded,
                        };
                        let row = drawing.row(*row, place, window, cx);
                        drawn.push(slot.pl(grown(INDENT * indent as f32)).child(row));
                    }
                }
            }
        }

        let sheet = menu_of_row(&self.id, &menu, asked_menu, window, cx);
        let bar = dressed(Scrollbar::vertical(&scroll), &palette).id((self.id.clone(), "bar"));
        let settled = scroll.clone();
        let keys = drawing.keys(self.pick, self.opened);
        div()
            .relative()
            .h_full()
            .mx(grown(-ROUND))
            .child(
                div()
                    .id(self.id.clone())
                    .role(if drawing.tree {
                        Role::Tree
                    } else {
                        Role::ListBox
                    })
                    .aria_label(self.name)
                    .track_focus(&focus.tab_stop(!steps.is_empty()))
                    // On the press's way down: a key in a row, heard first on its way up, would take the focus itself.
                    .when(self.leaves_focus, |list| {
                        list.capture_any_mouse_down(|_, window, _| window.prevent_default())
                    })
                    .on_key_down(keys)
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(grown(height + 2. * ROUND))
                            .children(drawn),
                    ),
            )
            .child(
                // Laid out higher or lower than it was known to be: which rows are in sight is another matter then.
                canvas(
                    move |_, window, cx| {
                        if settled.bounds().size.height != view {
                            window.defer(cx, |window, _| window.refresh());
                        }
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .size_0(),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .right(grown(-BAR_OUT))
                    .child(bar),
            )
            .children(sheet)
    }
}

/// How a list lies: how high it is, px at the words' own size, and what a px of that is on the screen — taken while it
/// is drawn, since a handler does not know the size of a [`super::Reading`] round the shelf.
#[derive(Clone, Copy)]
struct Measure {
    height: f32,
    scale: f32,
}

impl Measure {
    /// `value`, px at the words' own size, on the screen.
    fn px(self, value: f32) -> Pixels {
        px(value * self.scale)
    }

    /// Where `row` begins and ends under the list's top.
    fn span(self, row: &Step) -> (Pixels, Pixels) {
        (
            self.px(ROUND + row.top),
            self.px(ROUND + row.top + row.height),
        )
    }

    /// Scrolls the list by `scroll` until `row` is in sight, with a little of its neighbours.
    fn show(self, row: &Step, scroll: &ScrollHandle) {
        let view = scroll.bounds().size.height;
        let (top, bottom) = self.span(row);
        let now = scroll.offset();
        let peek = self
            .px(PEEK)
            .min((view - (bottom - top)).max(Pixels::ZERO) / 2.);
        let most = (self.px(self.height + 2. * ROUND) - view).max(Pixels::ZERO);
        let to =
            offset_to_show(now.y, Pixels::ZERO, view, top, bottom, peek).clamp(-most, Pixels::ZERO);
        if to != now.y {
            scroll.set_offset(point(now.x, to));
        }
    }

    /// Whether any of `row` is in sight.
    fn sees(self, row: &Step, scroll: &ScrollHandle) -> bool {
        let (top, bottom) = self.span(row);
        let from = -scroll.offset().y;
        bottom > from && top < from + scroll.bounds().size.height
    }
}

/// Brings the row that is to come into sight there, where it stands among `steps` by now.
fn bring(kept: &Entity<Kept>, steps: &[Step], lies: Measure, cx: &mut App) {
    let state = kept.read(cx);
    let Some(row) = state
        .brings
        .as_ref()
        .and_then(|key| steps.iter().find(|step| step.key == *key))
    else {
        return;
    };
    // The list does not move under the pointer that pressed the row: a second click would meet the row beside it.
    let pressed = state.pressed.as_ref() == Some(&row.key);
    if !(pressed && lies.sees(row, &state.scroll)) {
        lies.show(row, &state.scroll);
    }
    kept.update(cx, |kept, _| kept.brings = None);
}

/// The menu of the row it was asked for last, `asked` being its items and what takes one; closed where that is gone.
fn menu_of_row(
    id: &ElementId,
    menu: &Entity<MenuState>,
    asked: Option<(Vec<MenuItem>, Option<Taken>)>,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let turning: Turning = menu.read(cx).turning;
    let (shown, moving) = turning.shown(cx.reduce_motion());
    if moving {
        window.request_animation_frame();
    }
    close_when_left(menu, window, cx);
    if !turning.open && shown <= 0. {
        return None;
    }
    let Some((items, take)) = asked.filter(|(items, _)| !items.is_empty()) else {
        if turning.open {
            let menu = menu.clone();
            window.defer(cx, move |window, cx| turn(&menu, false, 0, window, cx));
        }
        return None;
    };
    let id = ElementId::from((id.clone(), "row-menu"));
    let spots = Spots::keyed((id.clone(), "spots"), window, cx);
    let at = menu.read(cx).at.get().origin;
    let width = interface_px(CONTEXT_WIDTH, window, cx);
    let take = take.unwrap_or_else(|| Rc::new(|_, _, _| {}));
    let sheet = menu_sheet(
        &id, menu, &items, None, at, width, &spots, shown, take, None, cx,
    );
    Some(sheet.into_any_element())
}

/// The small heading over the rows of a group.
fn heading(id: ElementId, name: SharedString, palette: &Palette) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Heading)
        .aria_level(GROUP_LEVEL)
        .aria_label(name.clone())
        .size_full()
        .px(grown(PAD_X))
        .child(
            quiet(name, palette)
                .w_full()
                .truncate()
                .font_weight(FontWeight::MEDIUM),
        )
}

/// Where a row stands and what is true of it now.
struct Place {
    step: usize,
    level: usize,
    chosen: bool,
    /// Whether its page is shown beside that of the chosen one.
    beside: bool,
    within: bool,
    folded: Option<Marked>,
}

/// What the rows of a list are drawn with.
struct Drawing<'a> {
    id: &'a ElementId,
    tree: bool,
    /// The row under the ring, while the focus is in the list.
    ringed: Option<usize>,
    /// The row the app puts the ring on, while the focus is elsewhere.
    led: Option<SharedString>,
    /// Whether the list itself has the focus, not a key in a row.
    focused: bool,
    leaves_focus: bool,
    pick: Option<Picked>,
    twice: Option<Picked>,
    opened: Option<Opened>,
    focus: FocusHandle,
    kept: Entity<Kept>,
    menu: Entity<MenuState>,
    steps: Rc<Vec<Step>>,
    lies: Measure,
    palette: Palette,
}

impl Drawing<'_> {
    fn row(&self, row: ShelfRow, place: Place, window: &mut Window, cx: &mut App) -> AnyElement {
        let Place {
            step,
            level,
            chosen,
            beside,
            within,
            folded,
        } = place;
        let heard = row.heard(folded.as_ref());
        // The shown one lies on a card, and all in it is drawn in the card's colours.
        let palette = if chosen {
            self.palette.on_card()
        } else {
            self.palette
        };
        let ringed = self.ringed == Some(step);
        let led = self.led.as_ref() == Some(&row.key);
        let id = ElementId::from((self.id.clone(), row.key.clone()));
        let ink = if row.faint || row.group {
            palette.quiet
        } else {
            palette.ink
        };
        let selector = row.key.clone();
        let hover = palette.well;
        let chevron = row
            .holds
            .then(|| self.chevron(&row, step, &palette, window, cx));
        let sign = row.sign.map(|sign| {
            let key = row.key.clone();
            ring(sign, chosen || within, row.live.is_some(), &palette)
                .debug_selector(move || format!("shelf-sign:{key}"))
        });
        let marked = |which: &'static str, (mark, _): &Marked| {
            let key = row.key.clone();
            mark.drawn(&palette)
                .debug_selector(move || format!("{which}:{key}"))
        };
        let mark = row.mark.as_ref().map(|mark| marked("shelf-mark", mark));
        let dot = row
            .live
            .as_ref()
            .filter(|_| row.sign.is_none() && row.mark.is_none())
            .map(|_| dot(NAME_DOT, palette.accent));
        let about = row
            .about
            .map(|about| Under::Line(vec![ShelfWords::new(about)]));
        let under = about.into_iter().chain(row.under).filter(|_| !row.group);
        let name = |which: &'static str| {
            let key = row.key.clone();
            let name = div()
                .debug_selector(move || format!("{which}:{key}"))
                .min_w_0()
                .truncate()
                .line_height(grown(NAME_LINE))
                .when(row.holds, |name| name.font_weight(FontWeight::MEDIUM))
                .child(row.name.clone());
            // The sign after the name, which stays where it is as the row opens and the sign goes.
            let folded = folded.as_ref().map(|mark| marked("shelf-folded", mark));
            h_flex()
                .h(grown(NAME_LINE))
                .gap(grown(ROW_GAP))
                .child(name)
                .children(folded)
        };
        let keys = row_keys(&id, row.keys);
        // Alone at the row's end, its keys have no room of their own there: the name gives way to them.
        let (alone, keys) = match keys {
            Some(keys) if row.note.is_none() && row.end.is_none() => (Some(keys), None),
            keys => (None, keys),
        };
        let name = match alone {
            Some(keys) => div()
                .relative()
                .flex_1()
                .min_w_0()
                .child(unseen_with_keys(name("shelf-name").w_full(), ringed))
                // Laid out twice, one of them drawn: GPUI knows what is under the pointer only as it paints, too late
                // for a name to be cut anew.
                .child(seen_with_keys(
                    name("shelf-name-cut")
                        .absolute()
                        .inset_0()
                        .child(keys.flex_none().ml_auto()),
                    ringed,
                )),
            None => name("shelf-name").flex_1().min_w_0(),
        };
        let words_of = row.key.clone();
        let words = v_flex()
            .debug_selector(move || format!("shelf-words:{words_of}"))
            .flex_1()
            .min_w_0()
            .child(
                h_flex()
                    .w_full()
                    .gap(grown(ROW_GAP))
                    .children(mark)
                    .children(dot)
                    .child(name),
            )
            .children(under.map(|under| under.drawn(&palette)));
        let end = end((row.note, row.end), keys, ringed, &palette);
        let inside = h_flex()
            .size_full()
            .gap(grown(ROW_GAP))
            .children(chevron)
            .children(sign)
            .child(words)
            .children(end);
        div()
            .id(id)
            .debug_selector(move || format!("shelf-row:{selector}"))
            .role(if self.tree {
                Role::TreeItem
            } else {
                Role::ListBoxOption
            })
            .aria_label(heard)
            .aria_selected(chosen || beside)
            .when(self.tree, |row| row.aria_level(level + 1))
            .when(row.holds, |line| line.aria_expanded(row.open))
            .when(ringed, |row| row.aria_active_descendant())
            .group(HOVERED)
            .size_full()
            .px(grown(PAD_X))
            .rounded(grown(CORNER))
            .border_1()
            .border_color(transparent_black())
            .map(|line| {
                if row.group {
                    line.text_xs()
                } else {
                    line.text_sm()
                }
            })
            .cursor_pointer()
            .map(|line| match chosen {
                true => self.palette.lifted(line),
                false => line
                    .when(beside, |line| line.bg(hover))
                    .hover(move |style| style.bg(hover)),
            })
            .text_color(ink)
            .keyed_ring(ringed && self.focused, window, cx)
            .led_ring(led, window, cx)
            .when_some(row.tip, |line, text| line.tooltip(tip(text)))
            .on_click(self.click(step))
            .when_some(row.carry, |line, carry| carry(line))
            .when(!row.menu.is_empty(), |line| {
                line.on_mouse_down(MouseButton::Right, self.asks_menu(step))
            })
            .map(|line| {
                if chosen {
                    line.child(OnCard::new(inside))
                } else {
                    line.child(inside)
                }
            })
            .into_any_element()
    }

    /// The chevron of a row that holds others: it turns as the row opens, and opens and closes it.
    fn chevron(
        &self,
        row: &ShelfRow,
        step: usize,
        palette: &Palette,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let to = if row.open { 1. } else { 0. };
        let id = ElementId::from((self.id.clone(), format!("turn:{}", row.key)));
        let turned = spring(id, to, TURN, window, cx);
        let (steps, opened) = (Rc::clone(&self.steps), self.opened.clone());
        let ringed = self.ring_there(step);
        div()
            .id("chevron")
            .flex_none()
            .h_full()
            .w(grown(CHEVRON_ROOM))
            .flex()
            .items_center()
            .child(
                Icon::new(IconName::ChevronRight)
                    .size(grown(CHEVRON))
                    .text_color(palette.quiet)
                    .rotate(radians(QUARTER_TURN * turned)),
            )
            .on_mouse_down(MouseButton::Left, own_press)
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                ringed(window, cx);
                if let Some(opened) = &opened {
                    opened(&steps[step].key, !steps[step].open, window, cx);
                }
            })
    }

    /// Puts the ring on row `step`, and the focus in the list unless a press leaves it where it is.
    fn ring_there(&self, step: usize) -> impl Fn(&mut Window, &mut App) + use<> {
        let (kept, focus, steps) = (
            self.kept.clone(),
            self.focus.clone(),
            Rc::clone(&self.steps),
        );
        let leaves_focus = self.leaves_focus;
        move |window, cx| {
            if !leaves_focus {
                window.focus(&focus, cx);
            }
            kept.update(cx, |kept, cx| {
                kept.press(&steps[step], step);
                cx.notify();
            });
        }
    }

    /// What a click on row `step` does: a group opens or closes, any other row is chosen.
    fn click(&self, step: usize) -> impl Fn(&ClickEvent, &mut Window, &mut App) + use<> {
        let (pick, twice, opened) = (self.pick.clone(), self.twice.clone(), self.opened.clone());
        let steps = Rc::clone(&self.steps);
        let ringed = self.ring_there(step);
        move |event, window, cx| {
            cx.stop_propagation();
            ringed(window, cx);
            let row = &steps[step];
            if row.group {
                if let Some(opened) = &opened {
                    opened(&row.key, !row.open, window, cx);
                }
                return;
            }
            let again = event.click_count() > 1;
            match (&twice, &pick) {
                (Some(twice), _) if again => {
                    // The second click, not the third of an eager hand.
                    if event.click_count() == 2 {
                        twice(&row.key, window, cx);
                    }
                }
                (_, Some(pick)) => pick(&row.key, window, cx),
                _ => {}
            }
        }
    }

    /// Opens the menu of row `step` where the pointer is.
    fn asks_menu(&self, step: usize) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + use<> {
        let (kept, menu, steps) = (self.kept.clone(), self.menu.clone(), Rc::clone(&self.steps));
        move |event, window, cx| {
            cx.stop_propagation();
            let row = &steps[step];
            if let Some(first) = row.menu {
                open_menu(&kept, &menu, row, first, event.position, window, cx);
            }
        }
    }

    /// What the keys do while the focus is in the list.
    fn keys(
        &self,
        pick: Option<Picked>,
        opened: Option<Opened>,
    ) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + use<> {
        let (kept, menu, focus) = (self.kept.clone(), self.menu.clone(), self.focus.clone());
        let (steps, lies) = (Rc::clone(&self.steps), self.lies);
        move |event, window, cx| {
            let key = event.keystroke.key.as_str();
            let at = kept.read(cx).ringed(&steps);
            let Some(row) = steps.get(at) else {
                return;
            };
            if key == "menu" || (key == "f10" && event.keystroke.modifiers.shift) {
                if let Some(first) = row.menu {
                    cx.stop_propagation();
                    // Under the row, where its name begins; the wheel may have taken the row out of sight.
                    let scroll = kept.read(cx).scroll.clone();
                    lies.show(row, &scroll);
                    let from = scroll.bounds().origin + point(Pixels::ZERO, scroll.offset().y);
                    let under = from + point(lies.px(ROUND + PAD_X), lies.span(row).1);
                    open_menu(&kept, &menu, row, first, under, window, cx);
                }
                return;
            }
            if event.keystroke.modifiers.modified() {
                return;
            }
            // Enter and Space on a key in the row are the key's.
            let in_row = !focus.is_focused(window);
            if in_row && matches!(key, "enter" | "space") {
                return;
            }
            match asked(&steps, at, key) {
                Some(Asked::Ring(to)) => {
                    // From a key in a row back to the rows.
                    if in_row {
                        window.focus(&focus, cx);
                    }
                    kept.update(cx, |kept, cx| {
                        kept.ring_to(&steps[to], to);
                        cx.notify();
                    });
                }
                Some(Asked::Open(row, open)) => {
                    if let Some(opened) = &opened {
                        opened(&steps[row].key, open, window, cx);
                    }
                }
                Some(Asked::Pick(row)) => match &pick {
                    Some(pick) => pick(&steps[row].key, window, cx),
                    // Without a way to choose, Enter and Space are not the shelf's.
                    None => return,
                },
                None => return,
            }
            cx.stop_propagation();
        }
    }
}

/// The keys at a row's end, where it has any.
fn row_keys(id: &ElementId, keys: Vec<RowKey>) -> Option<Div> {
    if keys.is_empty() {
        return None;
    }
    let keys = keys.into_iter().enumerate().map(|(index, key)| {
        let id = ElementId::from((id.clone(), format!("key:{index}")));
        let key = Key::icon_only(id, key.icon, key.name)
            .small()
            .quiet()
            .on_click(move |_, window, cx| (key.act)(window, cx));
        // Round each key alone: beside them, where the note stood, the row is pressed as anywhere else.
        div().on_mouse_down(MouseButton::Left, own_press).child(key)
    });
    Some(h_flex().children(keys))
}

/// `keys` or what stands with them, seen while the pointer is on the row they are in or the ring is (`ringed`).
fn seen_with_keys(keys: Div, ringed: bool) -> Div {
    keys.invisible()
        .group_hover(HOVERED, |keys| keys.visible())
        .when(ringed, |keys| keys.visible())
}

/// `rests`, seen while the keys of the row it is in are not ([`seen_with_keys`]).
fn unseen_with_keys(rests: Div, ringed: bool) -> Div {
    rests
        .group_hover(HOVERED, |rests| rests.invisible())
        .when(ringed, |rests| rests.invisible())
}

/// What stands at a row's end: its note and what the app puts there, or its keys while they are seen.
fn end(
    (note, own): (Option<SharedString>, Option<AnyElement>),
    keys: Option<Div>,
    ringed: bool,
    palette: &Palette,
) -> Option<Div> {
    if note.is_none() && own.is_none() && keys.is_none() {
        return None;
    }
    let rests = h_flex()
        .justify_end()
        .gap(grown(ROW_GAP))
        .children(note.map(|note| quiet(note, palette)))
        .children(own)
        .when(keys.is_some(), |rests| unseen_with_keys(rests, ringed));
    let keys = keys.map(|keys| seen_with_keys(keys, ringed));
    // One over the other, as wide as the wider of them: the words beside them do not move as the pointer comes.
    Some(
        div()
            .flex_none()
            .grid()
            .grid_cols(1)
            .items_center()
            .child(rests.col_start(1).row_start(1))
            .children(keys.map(|keys| keys.justify_end().col_start(1).row_start(1))),
    )
}

/// Keeps a press on something in a row from the row: a hand that trembles would drag the row, and the click be lost.
fn own_press(_: &MouseDownEvent, _: &mut Window, cx: &mut App) {
    cx.stop_propagation();
}

/// Opens the menu of `row` at `position`, the light on its item `first`.
fn open_menu(
    kept: &Entity<Kept>,
    menu: &Entity<MenuState>,
    row: &Step,
    first: usize,
    position: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    kept.update(cx, |kept, cx| {
        kept.menu_of = Some(row.key.clone());
        cx.notify();
    });
    let at = Rc::clone(&menu.read(cx).at);
    at.set(Bounds::new(position, Size::default()));
    turn(menu, true, first, window, cx);
}

/// A dot `side` px wide.
fn dot(side: f32, colour: Hsla) -> Div {
    div()
        .flex_none()
        .size(grown(side))
        .rounded_full()
        .bg(colour)
}

/// `sign` in the circle every row's sign has, so the names under one another line up: full where the row is shown, or
/// one in it — but for a state, which keeps its colour.
fn ring(sign: Sign, shown: bool, live: bool, palette: &Palette) -> Div {
    let icon = |icon: IconName, ink: Hsla| {
        Icon::new(icon)
            .size(grown(RING_ICON))
            .text_color(ink)
            .into_any_element()
    };
    let (ground, sign) = match sign {
        Sign::Icon(name) if shown => (palette.chosen, icon(name, palette.chosen_ink)),
        Sign::Icon(name) => (palette.well, icon(name, palette.quiet)),
        Sign::State(state) => {
            let sign = match state {
                StepState::Running => dot(DOT, palette.accent).into_any_element(),
                StepState::Waiting => dot(DOT, palette.ink).into_any_element(),
                StepState::Done => icon(IconName::CircleCheck, palette.success),
                StepState::Failed => icon(IconName::CircleX, palette.danger),
                StepState::Refused => icon(IconName::Ban, palette.quiet),
            };
            (palette.well, sign)
        }
    };
    div()
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(grown(RING))
        .rounded_full()
        .bg(ground)
        .child(sign)
        .when(live, |ring| ring.child(live_dot(palette)))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::assets::IconName;
    use gpui_kit::component::ActiveTheme as _;
    use gpui_kit::{
        App, AppContext as _, Bounds, Context, FocusHandle, InteractiveElement as _, IntoElement,
        Keystroke, Modifiers, MouseButton, ParentElement as _, Pixels, Render, RenderOnce,
        SharedString, Styled as _, TestAppContext, VisualTestContext, Window, WindowOptions, div,
        point, px,
    };

    use super::{
        ABOUT_LINE, APART, Asked, BACK_TOP, GROUP, GROUP_TOP, HEADING, HEADING_TOP, Held, Kept,
        Laid, NAME_LINE, Shelf, ShelfMark, ShelfRow, ShelfWords, asked, on_shelf,
    };
    use crate::parts::overlay::MenuItem;
    use crate::parts::{hits_in, words_scale};
    use crate::testing::Opened as _;

    /// How many rows the page's shelf has, more than are in sight, and one far down among them.
    const MANY: usize = 1000;
    const FAR: &str = "700";
    const FAR_ROW: &str = "shelf-row:700";

    /// A shelf beside a field that is written in, and what was asked of the page.
    struct Page {
        chosen: SharedString,
        open: bool,
        leaves_focus: bool,
        /// The row a search puts the ring on.
        led: Option<SharedString>,
        field: FocusHandle,
        told: Vec<String>,
    }

    impl Page {
        fn tell(&mut self, what: String, cx: &mut Context<Self>) {
            self.told.push(what);
            cx.notify();
        }
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let page = cx.entity();
            let (picked, opened, twice) = (page.clone(), page.clone(), page.clone());
            let rows = (0..MANY).map(|index| {
                let row = ShelfRow::new(index.to_string(), format!("Row {index}"));
                // Rows of different heights, as an app has them.
                let row = if index % 3 == 0 {
                    row.about("gestern")
                } else {
                    row
                };
                if index != 1 {
                    return row;
                }
                let (archives, takes) = (page.clone(), page.clone());
                row.note("12")
                    .key(IconName::Inbox, "Archivieren", move |_, cx| {
                        archives.update(cx, |page, cx| page.tell("archive 1".into(), cx));
                    })
                    .menu(
                        [
                            MenuItem::new("Umbenennen").disabled(true),
                            MenuItem::new("Löschen"),
                        ],
                        move |item, _, cx| {
                            takes.update(cx, |page, cx| page.tell(format!("menu 1: {item}"), cx));
                        },
                    )
            });
            let mut shelf = Shelf::new("shelf", "Sitzungen")
                .rows([
                    ShelfRow::group("group", "Heute", [ShelfRow::new("in", "Darin")])
                        .open(self.open),
                ])
                .rows(rows)
                .chosen(Some(self.chosen.clone()))
                .ringed(self.led.clone())
                .on_pick(move |key, _, cx| {
                    picked.update(cx, |page, cx| page.tell(format!("pick {key}"), cx));
                })
                .on_double(move |key, _, cx| {
                    twice.update(cx, |page, cx| page.tell(format!("twice {key}"), cx));
                })
                .on_open(move |key, open, _, cx| {
                    opened.update(cx, |page, cx| {
                        page.open = open;
                        page.tell(format!("open {key}: {open}"), cx);
                    });
                });
            if self.leaves_focus {
                shelf = shelf.leaves_focus();
            }
            div()
                .size_full()
                .child(div().track_focus(&self.field).w(px(300.)).h(px(20.)))
                .child(
                    div()
                        .debug_selector(|| "shelf".into())
                        .w(px(260.))
                        .h(px(400.))
                        .child(shelf),
                )
        }
    }

    /// A part that notes whether it was laid out on a shelf.
    #[derive(IntoElement)]
    struct Probe(Rc<Cell<Option<bool>>>);

    impl RenderOnce for Probe {
        fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
            self.0.set(Some(on_shelf(cx)));
            div()
        }
    }

    /// A part that stands on a shelf as the app's own content, and one beside the shelf.
    #[derive(Clone, Default)]
    struct Probed {
        inside: Rc<Cell<Option<bool>>>,
        beside: Rc<Cell<Option<bool>>>,
    }

    impl Render for Probed {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(Shelf::new("files", "Dateien").content(Probe(Rc::clone(&self.inside))))
                .child(Probe(Rc::clone(&self.beside)))
        }
    }

    #[gpui_kit::test]
    fn what_an_app_puts_on_a_shelf_knows_that_it_stands_there(cx: &mut TestAppContext) {
        let probed = Probed::default();
        let shown = probed.clone();
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| cx.new(|_| shown))
        })
        .opened(cx);
        cx.run_until_parked();
        assert_eq!(probed.inside.get(), Some(true));
        assert_eq!(probed.beside.get(), Some(false));
    }

    struct Opened {
        page: gpui_kit::Entity<Page>,
        visual: VisualTestContext,
    }

    impl Opened {
        /// The page with `chosen` shown and its field focused.
        fn new(chosen: &'static str, leaves_focus: bool, cx: &mut TestAppContext) -> Self {
            // What comes and goes does so by the clock on the wall; here it is there at once.
            cx.update(|cx| cx.set_reduce_motion(true));
            let mut page = None;
            let window = cx
                .update(|cx| {
                    gpui_kit::init(cx);
                    crate::theme::install(cx);
                    let made = cx.new(|cx| Page {
                        chosen: chosen.into(),
                        open: false,
                        leaves_focus,
                        led: None,
                        field: cx.focus_handle(),
                        told: Vec::new(),
                    });
                    page = Some(made.clone());
                    gpui_kit::open_window(WindowOptions::default(), cx, move |_, _| made)
                })
                .opened(cx)
                .0;
            let mut visual = VisualTestContext::from_window(window, cx);
            visual.run_until_parked();
            let page = page.expect("the page was made");
            visual.update(|window, cx| {
                let field = page.read(cx).field.clone();
                window.focus(&field, cx);
            });
            visual.run_until_parked();
            Self { page, visual }
        }

        fn row(&mut self, name: &'static str) -> Option<Bounds<Pixels>> {
            self.visual.debug_bounds(name)
        }

        fn click(&mut self, name: &'static str) {
            let row = self.row(name).expect("the row is drawn");
            self.visual.simulate_click(row.center(), Modifiers::none());
        }

        fn told(&mut self) -> Vec<String> {
            self.page
                .update(&mut self.visual, |page, _| std::mem::take(&mut page.told))
        }

        fn writes_on(&mut self) -> bool {
            let page = self.page.clone();
            self.visual
                .update(|window, cx| page.read(cx).field.is_focused(window))
        }

        /// Whether the row `name` lies whole inside the shelf.
        fn in_sight(&mut self, name: &'static str) -> bool {
            let shelf = self.row("shelf").expect("the shelf is drawn");
            self.row(name)
                .is_some_and(|row| row.top() >= shelf.top() && row.bottom() <= shelf.bottom())
        }
    }

    #[gpui_kit::test]
    fn only_rows_near_what_is_in_sight_are_drawn(cx: &mut TestAppContext) {
        let mut opened = Opened::new("0", false, cx);
        assert!(opened.in_sight("shelf-row:0") && opened.in_sight("shelf-row:1"));
        assert_eq!(opened.row(FAR_ROW), None, "it is far out of sight");
        let first = opened.row("shelf-row:0").expect("drawn");
        let second = opened.row("shelf-row:1").expect("drawn");
        assert!(first.bottom() < second.top() && second.size.height < first.size.height);
    }

    #[gpui_kit::test]
    fn a_row_the_app_shows_comes_into_sight(cx: &mut TestAppContext) {
        let mut opened = Opened::new(FAR, false, cx);
        assert!(opened.in_sight(FAR_ROW), "shown from the start");
        let page = opened.page.clone();
        page.update(&mut opened.visual, |page, cx| {
            page.chosen = "2".into();
            cx.notify();
        });
        opened.visual.run_until_parked();
        assert!(opened.in_sight("shelf-row:2"), "shown by a shortcut, say");
        assert_eq!(opened.row(FAR_ROW), None);
    }

    #[gpui_kit::test]
    fn a_search_leads_the_ring_and_goes_on_being_written_in(cx: &mut TestAppContext) {
        let mut opened = Opened::new("0", false, cx);
        let page = opened.page.clone();
        let lead = |led: Option<&'static str>, opened: &mut Opened| {
            page.update(&mut opened.visual, |page, cx| {
                page.led = led.map(Into::into);
                cx.notify();
            });
            opened.visual.run_until_parked();
        };
        lead(Some(FAR), &mut opened);
        assert!(opened.in_sight(FAR_ROW), "it comes into sight");
        assert!(opened.writes_on());
        lead(Some("2"), &mut opened);
        assert!(opened.in_sight("shelf-row:2"));
        assert_eq!(opened.told(), [""; 0], "nothing is chosen by it");
        // The rows' own keys go on from there, and the ring the app keeps takes nothing back.
        opened.visual.simulate_keystrokes("tab down enter");
        assert_eq!(opened.told(), ["pick 3"]);
        lead(None, &mut opened);
        opened.visual.simulate_keystrokes("enter");
        assert_eq!(opened.told(), ["pick 3"], "nor where the search ends");
    }

    #[gpui_kit::test]
    fn the_rows_own_keys_begin_where_the_search_had_the_ring(cx: &mut TestAppContext) {
        let mut opened = Opened::new("0", true, cx);
        opened.page.clone().update(&mut opened.visual, |page, cx| {
            page.led = Some("2".into());
            cx.notify();
        });
        opened.visual.run_until_parked();
        // Another row is pressed meanwhile, and the field written on in.
        opened.click("shelf-row:4");
        assert_eq!(opened.told(), ["pick 4"]);
        opened.visual.simulate_keystrokes("tab enter down enter");
        assert_eq!(
            opened.told(),
            ["pick 2", "pick 3"],
            "where the ring was seen"
        );
        let page = opened.page.clone();
        opened.visual.update(|window, cx| {
            let field = page.read(cx).field.clone();
            window.focus(&field, cx);
        });
        opened.visual.run_until_parked();
        opened.visual.simulate_keystrokes("tab enter");
        assert_eq!(opened.told(), ["pick 2"], "and again");
    }

    #[gpui_kit::test]
    fn a_click_chooses_and_leaves_the_focus_only_where_it_is_told_to(cx: &mut TestAppContext) {
        let mut opened = Opened::new("0", true, cx);
        opened.click("shelf-row:2");
        assert_eq!(opened.told(), ["pick 2"]);
        assert!(opened.writes_on(), "one goes on writing");

        let page = opened.page.clone();
        page.update(&mut opened.visual, |page, cx| {
            page.leaves_focus = false;
            cx.notify();
        });
        opened.visual.run_until_parked();
        opened.click("shelf-row:1");
        assert_eq!(opened.told(), ["pick 1"]);
        assert!(!opened.writes_on());
        opened.visual.simulate_keystrokes("down down enter");
        assert_eq!(opened.told(), ["pick 3"], "the keys go on from there");
        opened.visual.simulate_keystrokes("home enter");
        assert_eq!(opened.told(), ["open group: true"]);
        opened.visual.simulate_keystrokes("right enter left left");
        assert_eq!(opened.told(), ["pick in", "open group: false"]);
    }

    #[gpui_kit::test]
    fn a_group_opens_at_a_click_and_is_never_chosen(cx: &mut TestAppContext) {
        let mut opened = Opened::new("0", false, cx);
        assert_eq!(opened.row("shelf-row:in"), None);
        opened.click("shelf-row:group");
        assert_eq!(opened.told(), ["open group: true"]);
        assert!(opened.in_sight("shelf-row:in"));
    }

    #[gpui_kit::test]
    fn the_second_of_two_clicks_is_told_apart(cx: &mut TestAppContext) {
        let mut opened = Opened::new("0", false, cx);
        let at = opened.row("shelf-row:2").expect("drawn").center();
        for click_count in 1..=3 {
            opened.visual.simulate_event(gpui_kit::MouseDownEvent {
                position: at,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
            opened.visual.simulate_event(gpui_kit::MouseUpEvent {
                position: at,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
        }
        assert_eq!(opened.told(), ["pick 2", "twice 2"]);
    }

    #[gpui_kit::test]
    fn the_list_stays_under_the_pointer_that_pressed_a_row_at_its_edge(cx: &mut TestAppContext) {
        let mut opened = Opened::new("0", false, cx);
        let shelf = opened.row("shelf").expect("drawn");
        // The row the shelf's lower edge cuts, or the last before it.
        let edge = point(shelf.center().x, shelf.bottom() - px(6.));
        for click_count in 1..=2 {
            opened.visual.simulate_event(gpui_kit::MouseDownEvent {
                position: edge,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
            opened.visual.simulate_event(gpui_kit::MouseUpEvent {
                position: edge,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
            opened.visual.run_until_parked();
            // The app shows the row pressed.
            let page = opened.page.clone();
            page.update(&mut opened.visual, |page, cx| {
                let picked = page.told.iter().find_map(|told| told.strip_prefix("pick "));
                page.chosen = picked.expect("the first click chose").to_owned().into();
                cx.notify();
            });
            opened.visual.run_until_parked();
        }
        let told = opened.told();
        let [picked, twice] = told.as_slice() else {
            panic!("two clicks, two calls: {told:?}");
        };
        assert_eq!(picked.replace("pick", "twice"), *twice, "one row");
    }

    #[gpui_kit::test]
    fn no_button_takes_the_focus_where_presses_leave_it(cx: &mut TestAppContext) {
        let mut opened = Opened::new("0", true, cx);
        let at = opened.row("shelf-row:2").expect("drawn").center();
        for button in [MouseButton::Right, MouseButton::Middle, MouseButton::Left] {
            opened
                .visual
                .simulate_mouse_down(at, button, Modifiers::none());
            opened
                .visual
                .simulate_mouse_up(at, button, Modifiers::none());
            assert!(opened.writes_on(), "{button:?} on a row without a menu");
        }
    }

    #[gpui_kit::test]
    fn a_rows_key_does_its_own_under_the_pointer_and_from_the_keys(cx: &mut TestAppContext) {
        let mut opened = Opened::new("0", true, cx);
        let row = opened.row("shelf-row:1").expect("drawn");
        let key = point(row.right() - px(20.), row.center().y);
        opened
            .visual
            .simulate_mouse_move(key, None, Modifiers::none());
        opened.visual.simulate_click(key, Modifiers::none());
        assert_eq!(opened.told(), ["archive 1"], "the row is not chosen too");
        assert!(opened.writes_on());

        // On to the rows, down to the one with the key, on to the key.
        opened.visual.simulate_keystrokes("tab down tab enter");
        // A key is pressed as Enter is let go.
        opened.visual.simulate_event(gpui_kit::KeyUpEvent {
            keystroke: gpui_kit::Keystroke::parse("enter").expect("a key"),
        });
        assert_eq!(opened.told(), ["archive 1"]);
        opened.visual.simulate_keystrokes("down enter");
        assert_eq!(opened.told(), ["pick 2"], "and back to the rows");
    }

    #[gpui_kit::test]
    fn a_rows_menu_opens_at_the_pointer_and_from_the_keys(cx: &mut TestAppContext) {
        let mut opened = Opened::new("0", false, cx);
        let at = opened.row("shelf-row:1").expect("drawn").center();
        opened
            .visual
            .simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        opened
            .visual
            .simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        assert!(opened.row("menu-sheet").is_some());
        opened.click("menu-item:1");
        assert_eq!(opened.told(), ["menu 1: 1"], "the row is not chosen too");
        assert_eq!(opened.row("menu-sheet"), None);

        opened.click("shelf-row:1");
        opened.told();
        opened.visual.simulate_keystrokes("shift-f10");
        let row = opened.row("shelf-row:1").expect("drawn");
        let sheet = opened.row("menu-sheet").expect("open");
        assert!(sheet.top() >= row.bottom() - px(1.), "under its row");
        opened.visual.simulate_keystrokes("enter");
        assert_eq!(opened.told(), ["menu 1: 1"], "the first that can be taken");

        opened.click("shelf-row:2");
        opened.visual.simulate_keystrokes("shift-f10");
        assert_eq!(opened.row("menu-sheet"), None, "a row without a menu");

        // The row the keys are on, taken out of sight by the wheel, comes back with its menu.
        opened.click("shelf-row:1");
        let position = opened.row("shelf").expect("drawn").center();
        opened.visual.simulate_event(gpui_kit::ScrollEvent {
            position,
            delta: gpui_kit::ScrollDelta::Pixels(point(px(0.), px(-3000.))),
            ..Default::default()
        });
        opened.visual.run_until_parked();
        assert_eq!(opened.row("shelf-row:1"), None, "far out of sight");
        opened.visual.simulate_keystrokes("shift-f10");
        opened.visual.run_until_parked();
        assert!(opened.in_sight("shelf-row:1"));
        assert!(opened.row("menu-sheet").is_some());
    }

    /// What a row carries: its name, on a chip of a known size, found as "chip" where it is set in the app's typeface.
    #[derive(Clone)]
    struct Take(&'static str);

    const CHIP: f32 = 40.;

    impl Render for Take {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let in_the_apps = window.text_style().font_family == cx.theme().font_family;
            div()
                .debug_selector(move || if in_the_apps { "chip" } else { "strange" }.into())
                .size(px(CHIP))
                .child(self.0)
        }
    }

    /// A shelf with a row that holds others, all of which can be dragged into the well beside it.
    #[derive(Default)]
    struct Takes {
        told: Vec<String>,
    }

    impl Render for Takes {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let page = cx.entity();
            let tells = |what: &'static str| {
                let page = page.clone();
                move |cx: &mut App| page.update(cx, |page, _| page.told.push(what.into()))
            };
            let (removes, opens) = (tells("remove"), tells("open"));
            let picks = page.clone();
            let shelf = Shelf::new("takes", "Aufnahmen")
                .rows([
                    ShelfRow::new("project", "Projekt")
                        .icon(IconName::Folder)
                        .note("vor zwölf Minuten")
                        .carries(Take("project"))
                        .key(IconName::CircleX, "Entfernen", move |_, cx| removes(cx))
                        .rows([ShelfRow::new("take", "Aufnahme").icon(IconName::Mic)])
                        .open(true),
                    ShelfRow::new("plain", "Ohne Zeichen")
                        .rows([ShelfRow::new("in-plain", "Darin").icon(IconName::Mic)])
                        .open(true),
                ])
                .on_open(move |_, _, _, cx| opens(cx))
                .on_pick(move |key, _, cx| {
                    picks.update(cx, |page, _| page.told.push(format!("pick {key}")));
                });
            div()
                .flex()
                .size_full()
                .child(div().w(px(260.)).h(px(300.)).child(shelf))
                .child(
                    div()
                        .id("well")
                        .debug_selector(|| "well".into())
                        .size(px(300.))
                        .on_drop::<Take>(cx.listener(|page, take: &Take, _, _| {
                            page.told.push(format!("drop {}", take.0));
                        })),
                )
        }
    }

    impl Takes {
        fn opened(cx: &mut TestAppContext) -> (gpui_kit::Entity<Self>, VisualTestContext) {
            let page = cx.update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                cx.new(|_| Self::default())
            });
            let shown = page.clone();
            let window = cx
                .update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, move |_, _| shown))
                .opened(cx)
                .0;
            let visual = VisualTestContext::from_window(window, cx);
            visual.run_until_parked();
            (page, visual)
        }
    }

    /// Presses at `from`, moves to `to` and lets go there; returns where the chip was drawn on the way.
    fn drag(
        from: gpui_kit::Point<Pixels>,
        to: gpui_kit::Point<Pixels>,
        visual: &mut VisualTestContext,
    ) -> Option<Bounds<Pixels>> {
        let none = Modifiers::none();
        visual.simulate_mouse_move(from, None, none);
        visual.simulate_mouse_down(from, MouseButton::Left, none);
        visual.simulate_mouse_move(from + point(px(3.), px(0.)), MouseButton::Left, none);
        visual.simulate_mouse_move(to, MouseButton::Left, none);
        let chip = visual.debug_bounds("chip");
        visual.simulate_mouse_up(to, MouseButton::Left, none);
        chip
    }

    #[gpui_kit::test]
    fn a_dragged_row_is_dropped_and_not_chosen(cx: &mut TestAppContext) {
        let (page, mut visual) = Takes::opened(cx);
        let told = |visual: &mut VisualTestContext| {
            page.update(visual, |page, _| std::mem::take(&mut page.told))
        };
        let row = visual.debug_bounds("shelf-row:project").expect("drawn");
        let well = visual.debug_bounds("well").expect("drawn").center();

        visual.simulate_click(row.center(), Modifiers::none());
        assert_eq!(told(&mut visual), ["pick project"], "a click chooses still");

        // Taken hold of near its beginning or far along it, it is drawn at the pointer.
        for along in [80., 160.] {
            let chip = drag(row.origin + point(px(along), px(16.)), well, &mut visual);
            assert_eq!(told(&mut visual), ["drop project"]);
            let apart = chip.expect("drawn on its way").origin - well;
            assert!(apart.x > px(0.) && apart.x < px(CHIP), "{apart:?}");
            assert!(apart.y > px(0.) && apart.y < px(CHIP), "{apart:?}");
        }

        let take = visual.debug_bounds("shelf-row:take").expect("drawn");
        assert_eq!(drag(take.center(), well, &mut visual), None);
        assert_eq!(told(&mut visual), [""; 0], "a row that carries nothing");
    }

    #[gpui_kit::test]
    fn a_trembling_press_on_a_key_or_the_chevron_drags_nothing(cx: &mut TestAppContext) {
        let (page, mut visual) = Takes::opened(cx);
        let row = visual.debug_bounds("shelf-row:project").expect("drawn");
        let key = point(row.right() - px(22.), row.center().y);
        let chevron = point(row.left() + px(17.), row.center().y);
        for (at, does) in [(key, "remove"), (chevron, "open")] {
            assert_eq!(drag(at, at + point(px(4.), px(0.)), &mut visual), None);
            let told = page.update(&mut visual, |page, _| std::mem::take(&mut page.told));
            assert_eq!(told, [does]);
        }
        // Beside the key, where the note stood until the pointer came, the row is the row.
        let beside = key - point(px(40.), px(0.));
        visual.simulate_mouse_move(beside, None, Modifiers::none());
        visual.simulate_click(beside, Modifiers::none());
        page.read_with(&visual, |page, _| assert_eq!(page.told, ["pick project"]));
    }

    #[gpui_kit::test]
    fn a_row_in_another_begins_no_further_left_than_its_holders_sign(cx: &mut TestAppContext) {
        let (_, mut visual) = Takes::opened(cx);
        let mut left = |name| visual.debug_bounds(name).expect("drawn").left();
        assert_eq!(left("shelf-sign:take"), left("shelf-sign:project"));
        // Where the holder has no sign, its name stands in that place.
        assert_eq!(left("shelf-sign:in-plain"), left("shelf-sign:project"));
    }

    /// Rows that all have a key, on a shelf that scrolls: the first says nothing else at its end, the next two do, one
    /// is closed over a row with a sign, and all after them are as the first, with a short name.
    #[derive(Default)]
    struct Keyed {
        told: Vec<String>,
    }

    impl Render for Keyed {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let page = cx.entity();
            let keyed = |key: String, name: &'static str| {
                let (page, does) = (page.clone(), format!("archive {key}"));
                ShelfRow::new(key, name).key(IconName::Inbox, "Archivieren", move |_, cx| {
                    page.update(cx, |page, _| page.told.push(does.clone()));
                })
            };
            let rows = [
                keyed("alone".into(), LONG).passage(ShelfWords::new(LONG), 2),
                keyed("noted".into(), LONG).note("12"),
                keyed("ended".into(), LONG).end(div().size(px(8.))),
                keyed("closed".into(), LONG)
                    .rows([ShelfRow::new("in", "Darin").mark(ShelfMark::Waiting, "wartet")]),
            ];
            let more = (0..30).map(|index| keyed(index.to_string(), "Kurz"));
            let picks = page.clone();
            let shelf = Shelf::new("keyed", "Sitzungen")
                .rows(rows)
                .rows(more)
                .on_pick(move |key, _, cx| {
                    picks.update(cx, |page, _| page.told.push(format!("pick {key}")));
                });
            div().w(px(260.)).h(px(400.)).child(shelf)
        }
    }

    #[gpui_kit::test]
    fn a_name_gives_way_to_a_key_only_while_that_is_seen(cx: &mut TestAppContext) {
        let page = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            cx.new(|_| Keyed::default())
        });
        let shown = page.clone();
        let window = cx
            .update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, move |_, _| shown))
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        let told = |visual: &mut VisualTestContext| {
            page.update(visual, |page, _| std::mem::take(&mut page.told))
        };
        let none = Modifiers::none();
        let key_width = px(24.);

        // At rest the name goes as far as the words under it, but where something else stands at the row's end, whose
        // room the key takes.
        let row = visual.debug_bounds("shelf-row:alone").expect("drawn");
        let words = visual.debug_bounds("shelf-words:alone").expect("drawn");
        let name = visual.debug_bounds("shelf-name:alone").expect("drawn");
        assert!(row.right() - words.right() < key_width, "{words:?}");
        assert!(words.right() - name.right() < px(1.), "{name:?}");
        assert_eq!(visual.debug_bounds("shelf-name-cut:alone"), None);
        for (row, name) in [
            ("shelf-row:noted", "shelf-name:noted"),
            ("shelf-row:ended", "shelf-name:ended"),
        ] {
            let rests = visual.debug_bounds(name).expect("drawn");
            assert!(words.right() - rests.right() > key_width, "{rests:?}");
            let row = visual.debug_bounds(row).expect("drawn").center();
            visual.simulate_mouse_move(row, None, none);
            assert_eq!(visual.debug_bounds(name), Some(rests), "it never moves");
        }

        // What is folded away in a closed row is told after its name in either case, and the key covers nothing of it.
        let closed = visual.debug_bounds("shelf-row:closed").expect("drawn");
        let folded = visual.debug_bounds("shelf-folded:closed").expect("at rest");
        assert!(words.right() - folded.right() < px(1.), "{folded:?}");
        visual.simulate_mouse_move(closed.center(), None, none);
        assert!(visual.debug_bounds("shelf-name-cut:closed").is_some());
        let folded = visual
            .debug_bounds("shelf-folded:closed")
            .expect("there too");
        assert!(words.right() - folded.right() > key_width, "{folded:?}");

        // Under the pointer the name ends before the key, and what stands under it stays as it was.
        visual.simulate_mouse_move(row.center(), None, none);
        assert_eq!(visual.debug_bounds("shelf-name:alone"), None);
        let cut = visual.debug_bounds("shelf-name-cut:alone").expect("drawn");
        assert_eq!(cut.origin, name.origin);
        assert!(words.right() - cut.right() > key_width, "{cut:?}");
        assert_eq!(visual.debug_bounds("shelf-words:alone"), Some(words));

        // The key stands on the name's line, and is the key there; beside it the row is the row.
        let key = point(words.right() - key_width / 2., name.center().y);
        visual.simulate_mouse_move(key, None, none);
        visual.simulate_click(key, none);
        assert_eq!(told(&mut visual), ["archive alone"]);
        visual.simulate_click(key - point(key_width * 2., px(0.)), none);
        assert_eq!(told(&mut visual), ["pick alone"]);

        // The keys are on the row now, so it goes on being cut, and the Tab key goes on to its key.
        visual.simulate_mouse_move(point(px(400.), px(300.)), None, none);
        assert_eq!(visual.debug_bounds("shelf-name:alone"), None);
        visual.simulate_keystrokes("tab enter");
        visual.simulate_event(gpui_kit::KeyUpEvent {
            keystroke: gpui_kit::Keystroke::parse("enter").expect("a key"),
        });
        assert_eq!(told(&mut visual), ["archive alone"]);
        visual.simulate_keystrokes("down");
        assert_eq!(visual.debug_bounds("shelf-name:alone"), Some(name));
    }

    #[gpui_kit::test]
    fn a_name_gives_way_as_its_row_comes_under_a_pointer_that_rests(cx: &mut TestAppContext) {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
                    cx.new(|_| Keyed::default())
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        let at = visual.debug_bounds("shelf-row:0").expect("drawn");
        let next = visual.debug_bounds("shelf-row:1").expect("drawn");
        visual.simulate_mouse_move(at.center(), None, Modifiers::none());
        assert!(visual.debug_bounds("shelf-name-cut:0").is_some());
        visual.simulate_event(gpui_kit::ScrollEvent {
            position: at.center(),
            delta: gpui_kit::ScrollDelta::Pixels(point(px(0.), at.top() - next.top())),
            ..Default::default()
        });
        visual.run_until_parked();
        assert_eq!(visual.debug_bounds("shelf-row:1"), Some(at));
        assert!(visual.debug_bounds("shelf-name-cut:1").is_some());
        assert_eq!(visual.debug_bounds("shelf-name:1"), None);
        assert!(visual.debug_bounds("shelf-name:0").is_some());
    }

    /// Rows that say more than a name: a sign, lines of short words and a long passage; and one that is closed.
    struct Says;

    /// More than two lines hold.
    const LONG: &str = "Der Entwurf für die Spalte steht, die Zeilen darunter sind beschrieben und nicht gezeichnet, \
                        und die Höhe jeder Zeile folgt daraus, ohne dass sie je gezeichnet wurde.";

    impl Render for Says {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let line = || {
                [
                    ShelfWords::new("vor 3 Minuten"),
                    ShelfWords::new("2 weitere"),
                    ShelfWords::new("feature/a-branch-with-a-long-name").icon(IconName::GitBranch),
                ]
            };
            let waits = |key| ShelfRow::new(key, key).mark(ShelfMark::Waiting, "wartet auf dich");
            let rows = [
                ShelfRow::new("name", "Nur ein Name"),
                ShelfRow::new("line", "Mit einer Zeile")
                    .mark(ShelfMark::Working, "arbeitet")
                    .line(line()),
                ShelfRow::new("all", LONG)
                    .mark(ShelfMark::Serving, "ein Befehl läuft")
                    .about("darunter")
                    .line(line())
                    .passage(ShelfWords::new(LONG).lit(hits_in(LONG, "entwurf")), 2),
                ShelfRow::new("branches", "Zwei Zweige").line([
                    ShelfWords::new("long/enough-to-fill-a-line-by-itself"),
                    ShelfWords::new("other/enough-to-fill-a-line-by-itself"),
                    ShelfWords::new("2 weitere"),
                ]),
                ShelfRow::group("closed", "Gestern", [waits("in")]).note("1"),
                ShelfRow::group("open", "Älter", [waits("out")]).open(true),
            ];
            let shelf = Shelf::new("says", "Sitzungen").rows(rows).beside(["line"]);
            div().w(px(260.)).h(px(600.)).child(shelf)
        }
    }

    #[gpui_kit::test]
    fn a_row_is_as_high_as_what_it_says_was_known_to_be(cx: &mut TestAppContext) {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Says))
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        let scale = visual.update(|window, _| words_scale(window));
        let mut at = |name| visual.debug_bounds(name);
        for (words, row, lines) in [
            ("shelf-words:name", "shelf-row:name", 0.),
            ("shelf-words:line", "shelf-row:line", 1.),
            ("shelf-words:all", "shelf-row:all", 4.),
        ] {
            let (words, row) = (at(words).expect("drawn"), at(row).expect("drawn"));
            let known = px((NAME_LINE + ABOUT_LINE * lines) * scale);
            // Lengths are drawn on whole points of the screen.
            assert!(
                (words.size.height - known).abs() < px(1.),
                "{words:?}, {known}"
            );
            assert!(words.top() >= row.top() && words.bottom() <= row.bottom());
            assert!(words.right() <= row.right(), "{words:?} in {row:?}");
        }

        // The last on a line has what the others leave, and is cut there.
        let first = at("shelf-words-at:0:vor 3 Minuten").expect("drawn");
        let second = at("shelf-words-at:1:2 weitere").expect("drawn");
        let branch = at("shelf-words-at:2:feature/a-branch-with-a-long-name").expect("drawn");
        let line = at("shelf-words:all").expect("drawn");
        assert!(first.right() < second.left() && second.right() < branch.left());
        assert!(branch.right() <= line.right() && branch.size.width > px(0.));
        // Where the others alone are too long, nothing is left of it, and they share the line.
        let long = at("shelf-words-at:0:long/enough-to-fill-a-line-by-itself").expect("drawn");
        let other = at("shelf-words-at:1:other/enough-to-fill-a-line-by-itself").expect("drawn");
        assert!(long.right() < other.left() && other.right() <= line.right());

        // Its own sign before the name, which has none of the room after it; what is folded away after a name.
        let words = at("shelf-words:line").expect("drawn");
        assert_eq!(at("shelf-mark:line").expect("drawn").left(), words.left());
        let group = at("shelf-words:closed").expect("drawn");
        let folded = at("shelf-folded:closed").expect("one in it waits");
        assert!(folded.left() > group.left() && folded.right() < group.right());
        assert_eq!(at("shelf-folded:open"), None, "its row shows it itself");
        assert!(at("shelf-mark:out").is_some());
    }

    #[test]
    fn a_closed_row_tells_what_wants_the_reader_most_in_it() {
        let marked = |key: &'static str, mark| ShelfRow::new(key, key).mark(mark, key);
        let rows = |outer: bool, inner: bool| {
            let older = [
                marked("done", ShelfMark::Done),
                marked("waits", ShelfMark::Waiting),
            ];
            let project = [
                marked("fails", ShelfMark::Failed),
                ShelfRow::group("older", "Älter", older).open(inner),
            ];
            vec![ShelfRow::new("north", "north").rows(project).open(outer)]
        };
        let told = |rows: Vec<ShelfRow>| -> Vec<String> {
            let lines = Laid::of(vec![(None, rows)], None).lines;
            let folded = lines.iter().filter_map(|line| match &line.holds {
                Held::Row { row, folded, .. } => {
                    folded.as_ref().map(|_| row.heard(folded.as_ref()))
                }
                Held::Heading(_) => None,
            });
            folded.map(Into::into).collect()
        };
        assert_eq!(told(rows(false, true)), ["north, waits"], "however deep");
        assert_eq!(told(rows(true, false)), ["Älter, waits"]);
        assert_eq!(told(rows(true, true)), [""; 0]);
        // Also where the app gave the words, and nothing else a group does not show.
        let waits = marked("waits", ShelfMark::Waiting);
        let group = ShelfRow::group("older", "Älter", [waits]).about("nirgends");
        let group = group.line([ShelfWords::new("auch nicht")]);
        assert_eq!(told(vec![group]), ["Älter, waits"]);
        let own = ShelfRow::new("north", "north").rows([marked("fails", ShelfMark::Failed)]);
        assert_eq!(told(vec![own.spoken("Nord")]), ["Nord, fails"]);
    }

    /// Two projects: one open, with a day of two conversations open and one closed, one that is closed.
    fn projects() -> Vec<ShelfRow> {
        let said = |key: &'static str| ShelfRow::new(key, key).about("gestern");
        vec![
            ShelfRow::new("north", "north")
                .rows([
                    ShelfRow::group("today", "Heute", [said("a"), said("b")]).open(true),
                    ShelfRow::group("empty", "Morgen", []).open(true),
                    ShelfRow::group("older", "Älter", [said("c")]),
                ])
                .open(true),
            ShelfRow::new("south", "south").rows([said("d")]),
        ]
    }

    fn keys(laid: &Laid) -> Vec<&str> {
        laid.steps.iter().map(|step| step.key.as_ref()).collect()
    }

    #[test]
    fn closed_rows_keep_what_they_hold_and_empty_groups_are_not_there() {
        let laid = Laid::of(vec![(None, projects())], None);
        assert_eq!(keys(&laid), ["north", "today", "a", "b", "older", "south"]);
        let parents: Vec<_> = laid.steps.iter().map(|step| step.parent).collect();
        assert_eq!(parents, [None, Some(0), Some(1), Some(1), Some(0), None]);
        let nothing = Laid::of(
            vec![
                (Some("Leer".into()), vec![]),
                (
                    Some("Auch".into()),
                    vec![ShelfRow::group("none", "Nichts", [])],
                ),
            ],
            None,
        );
        assert!(nothing.lines.is_empty(), "no heading over nothing");
    }

    #[test]
    fn a_row_tells_that_the_one_shown_is_in_it_also_while_it_is_closed() {
        let laid = Laid::of(vec![(None, projects())], Some(&"d".into()));
        let holders: Vec<&str> = laid
            .lines
            .iter()
            .filter_map(|line| match &line.holds {
                Held::Row {
                    row, within: true, ..
                } => Some(row.key.as_ref()),
                _ => None,
            })
            .collect();
        assert_eq!(holders, ["south"]);
    }

    #[test]
    fn rows_of_different_heights_stand_one_under_the_other_without_being_drawn() {
        let laid = Laid::of(
            vec![
                (Some("Eins".into()), vec![ShelfRow::new("a", "a")]),
                (
                    Some("Zwei".into()),
                    vec![
                        ShelfRow::new("b", "b").about("darunter"),
                        ShelfRow::group("g", "g", [ShelfRow::new("c", "c")]),
                    ],
                ),
            ],
            None,
        );
        let mut end = 0.;
        let over = [0., 0., HEADING_TOP, 0., GROUP_TOP];
        for (line, over) in laid.lines.iter().zip(over) {
            assert_eq!(line.top, end + over);
            end = line.top + line.height + APART;
        }
        assert_eq!(laid.height, end);
        assert_eq!(laid.lines[0].height, HEADING);
        assert_eq!(laid.lines[4].height, GROUP);
        assert!(laid.steps[1].height > laid.steps[0].height, "two lines");
        // Only what stands between the two edges is in sight, also where it is cut by one.
        let b = &laid.lines[3];
        assert_eq!(laid.in_sight(b.top + 1., b.top + 2.), 3..4);
        assert_eq!(laid.in_sight(0., 1e6), 0..5);
        assert!(laid.in_sight(1e6, 2e6).is_empty());
    }

    #[test]
    fn a_row_that_comes_back_to_a_higher_level_stands_a_little_apart() {
        let said = |key: &'static str| ShelfRow::new(key, key);
        let rows = vec![
            said("north")
                .rows([
                    said("a").rows([said("deep")]).open(true),
                    said("b"),
                    ShelfRow::group("older", "older", [said("c")]),
                ])
                .open(true),
            said("south").rows([said("d")]),
            said("west"),
        ];
        let laid = Laid::of(vec![(None, rows)], None);
        let ends = laid.lines.iter().map(|line| line.top + line.height + APART);
        let over: Vec<f32> = laid
            .lines
            .iter()
            .skip(1)
            .zip(ends)
            .map(|(line, end)| line.top - end)
            .collect();
        assert_eq!(
            keys(&laid),
            ["north", "a", "deep", "b", "older", "south", "west"]
        );
        assert_eq!(over, [0., 0., BACK_TOP, GROUP_TOP, BACK_TOP, 0.]);
    }

    #[test]
    fn the_ring_of_a_search_goes_as_the_lists_own_does() {
        let keys = |count: usize| -> Vec<SharedString> {
            (0..count).map(|index| index.to_string().into()).collect()
        };
        let rows = keys(30);
        let after = |at: &'static str, pressed: &'static str| {
            let pressed = Keystroke::parse(pressed).expect("a key");
            Shelf::ring_after(&rows, Some(&at.into()), &pressed).map(String::from)
        };
        let to = |key: &str| Some(key.to_owned());
        assert_eq!(after("4", "down"), to("5"));
        assert_eq!(after("4", "up"), to("3"));
        assert_eq!(after("4", "pagedown"), to("14"));
        assert_eq!(after("14", "pageup"), to("4"));
        // At an end it stays there, and the key is the search's all the same.
        assert_eq!(after("0", "up"), to("0"));
        assert_eq!(after("25", "pagedown"), to("29"));
        // On none of them, it begins on the first.
        assert_eq!(after("gone", "pagedown"), to("0"));
        // These are the field's, or the app's.
        for other in ["home", "end", "left", "enter", "a", "shift-down", "alt-up"] {
            assert_eq!(after("4", other), None, "{other}");
            assert_eq!(after("gone", other), None, "{other}");
        }
        let down = Keystroke::parse("down").expect("a key");
        assert_eq!(Shelf::ring_after(&[], None, &down), None);
    }

    #[test]
    fn the_keys_go_from_row_to_row_into_a_row_and_out_of_it() {
        let laid = Laid::of(vec![(None, projects())], None);
        let steps = &laid.steps;
        assert_eq!(asked(steps, 0, "down"), Some(Asked::Ring(1)));
        assert_eq!(asked(steps, 0, "up"), None, "it stops at the end");
        assert_eq!(asked(steps, 5, "down"), None);
        assert_eq!(asked(steps, 1, "end"), Some(Asked::Ring(5)));
        assert_eq!(asked(steps, 1, "pageup"), Some(Asked::Ring(0)));
        assert_eq!(asked(steps, 5, "right"), Some(Asked::Open(5, true)));
        assert_eq!(asked(steps, 1, "right"), Some(Asked::Ring(2)));
        assert_eq!(asked(steps, 2, "right"), None, "it holds nothing");
        assert_eq!(asked(steps, 2, "left"), Some(Asked::Ring(1)));
        assert_eq!(asked(steps, 1, "left"), Some(Asked::Open(1, false)));
        assert_eq!(asked(steps, 4, "left"), Some(Asked::Ring(0)), "closed");
        assert_eq!(asked(steps, 4, "enter"), Some(Asked::Open(4, true)));
        assert_eq!(asked(steps, 2, "space"), Some(Asked::Pick(2)));
        assert_eq!(asked(&[], 0, "down"), None);
    }

    #[test]
    fn the_ring_goes_with_the_row_shown_and_keeps_its_place_where_its_row_is_gone() {
        let rows = |keys: &[&'static str]| {
            let rows = keys.iter().map(|key| ShelfRow::new(*key, *key)).collect();
            Laid::of(vec![(None, rows)], None).steps
        };
        let mut kept = Kept::default();
        let had = rows(&["a", "b", "c"]);
        kept.settle(&had, Some(&"b".into()), None);
        assert_eq!(kept.ringed(&had), 1);
        assert_eq!(kept.brings, Some("b".into()));
        kept.brings = None;
        let more = rows(&["new", "a", "b", "c"]);
        kept.settle(&more, Some(&"b".into()), None);
        assert_eq!(kept.ringed(&more), 2, "it stays on its row");
        assert_eq!(kept.brings, None, "nor does the list move");
        let fewer = rows(&["new", "a", "c"]);
        kept.settle(&fewer, None, None);
        assert_eq!(kept.ringed(&fewer), 2, "the next is in its place");
        kept.settle(&fewer, Some(&"a".into()), Some(&"c".into()));
        assert_eq!(kept.ringed(&fewer), 2, "the reader's keys are on that one");
        assert_eq!(kept.brings, Some("c".into()));
        kept.settle(&[], None, None);
        assert_eq!(kept.ringed(&[]), 0);
    }

    #[test]
    fn a_screen_reader_hears_all_a_row_says() {
        let row = ShelfRow::new("k", "nightly-tests")
            .state(super::StepState::Failed)
            .state_name("fehlgeschlagen")
            .about("morgen, 02:00")
            .note("3");
        assert_eq!(
            row.heard(None),
            "nightly-tests, fehlgeschlagen, morgen, 02:00, 3"
        );
        assert_eq!(row.spoken("Nur das").heard(None), "Nur das");
        let row = ShelfRow::new("k", "Fehler suchen")
            .mark(ShelfMark::Resting, "ruht")
            .line([ShelfWords::new("gestern"), ShelfWords::new("2 weitere")])
            .line([])
            .passage(
                ShelfWords::new("der Fehler\nlag").lit(hits_in("der Fehler", "fehler")),
                0,
            );
        assert_eq!(
            row.heard(None),
            "Fehler suchen, ruht, gestern, 2 weitere, der Fehler lag"
        );
    }
}
