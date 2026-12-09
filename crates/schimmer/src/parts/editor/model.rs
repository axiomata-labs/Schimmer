//! What an editor is given and what it tells: a frame of the rows shown ([`EditorFrame`]), and the keys, text, mouse,
//! wheel, size and focus it hands the app. Plain values: the editor's core — the document, its layout and wrapping,
//! what a key does, where the view stands — is the app's.

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    App, Bounds, FocusHandle, Keystroke, Modifiers, MouseButton, Pixels, Point, SharedString, Size,
    Task, Window, point, px, size,
};

use crate::parts::lines::{Span, Token};

/// A stretch of a row's text from a cell on: characters one cell wide each, its tabs already spaces — or one wide
/// character (CJK, an emoji) that takes two cells.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stretch {
    /// The cell it starts at, from the text's start.
    pub cell: u32,
    /// Its text.
    pub text: SharedString,
    /// The kinds of its words: bytes of `text`.
    pub spans: Arc<[Span]>,
    /// Whether it is one character two cells wide.
    pub wide: bool,
}

impl Stretch {
    /// `text` from cell `cell` on, its characters one cell each.
    pub fn new(cell: u32, text: impl Into<SharedString>) -> Self {
        Self {
            cell,
            text: text.into(),
            spans: Arc::from([]),
            wide: false,
        }
    }

    /// One character two cells wide, at cell `cell`.
    pub fn wide(cell: u32, text: impl Into<SharedString>) -> Self {
        Self {
            wide: true,
            ..Self::new(cell, text)
        }
    }

    /// With the kinds of its words.
    pub fn spans(mut self, spans: impl Into<Arc<[Span]>>) -> Self {
        self.spans = spans.into();
        self
    }
}

/// A row as it is shown: a line, or a part of a wrapped one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditorRow {
    /// Its text, stretch by stretch, in the order of their cells.
    pub stretches: Arc<[Stretch]>,
    /// What the gutter shows beside it, right-aligned: the line's number; none on the rows a wrapped line goes on in.
    pub gutter: Option<SharedString>,
    /// Whether the cursor's line: tinted, its number firmer.
    pub current: bool,
    /// Whether a fold begins here, and whether it is open: a chevron beside the number (where the frame has
    /// [`EditorFrame::folding`]), a closed one always, an open one while the pointer is over the gutter.
    pub fold: Option<FoldMark>,
    /// How many lines lie folded away behind its text: a pill after its last character.
    pub folded: Option<u32>,
    /// The cells an indent guide runs down through it at.
    pub guides: Arc<[u32]>,
    /// The cell of the guide of the block round the cursor: firmer.
    pub active_guide: Option<u32>,
    /// How strongly the row glows where an agent changed it, from 0 (not at all) to 1 (as strongly as the cursor's
    /// line is tinted): the app lets it fade, frame by frame. Seen only: what a screen reader should hear of it
    /// the app says in [`EditorFrame::status`]. Not drawn on a pinned head.
    pub trail: Option<f32>,
    /// The agent that changed it, its name (one line) in a small pill at the row's right end, over the end of a
    /// long line's text. It shows only with a `trail`, and fades with it.
    pub flag: Option<SharedString>,
    /// The gravest problem on its line: a small sign beside the number, where the frame has
    /// [`EditorFrame::signs`]. The app gives it on a line's first row only.
    pub diagnostic: Option<Severity>,
    /// A problem's message after the row's text, two cells on, quiet in its severity's colour and cut at the right
    /// edge: the first line of it. The app gives it on a line's last row, where it shows messages at all.
    pub note: Option<EditorNote>,
}

/// How grave a problem is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Severity {
    Error,
    Warning,
    Info,
    Hint,
}

/// A problem's message shown in its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorNote {
    pub text: SharedString,
    pub severity: Severity,
}

/// Whether a fold is open or closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FoldMark {
    Open,
    Closed,
}

/// Where a click in the gutter landed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GutterHit {
    /// On a fold's chevron.
    Fold,
    /// In the column of problems' signs.
    Sign,
    /// Anywhere else: the number.
    Number,
}

/// A run of ink in the minimap: cells of a row in a word's colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InkRun {
    /// The cells it covers, the first taken, the last not.
    pub from: u32,
    pub to: u32,
    pub token: Token,
}

/// The document in small, beside the text: rows of ink and the slider over what is in view.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Minimap {
    /// Its rows in view, from the top: each its runs.
    pub rows: Arc<[Arc<[InkRun]>]>,
    /// How far its first row is pushed up out of view.
    pub first_offset: Pixels,
    /// A row's height and a cell's width in it.
    pub row_px: Pixels,
    pub cell_px: Pixels,
    /// Where the slider stands from its top, and how high it is.
    pub slider_top: Pixels,
    pub slider_height: Pixels,
}

/// Where the main cursor is drawn while it glides, from the text's top left (the gutter and the frame's offset
/// not counted): its head, and the tail of the streak it leaves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CursorGlide {
    pub head: Point<Pixels>,
    pub tail: Point<Pixels>,
}

/// The pointer on the minimap: where from its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinimapPointer {
    /// Down, Drag (also outside) or Up.
    pub kind: MouseKind,
    pub y: Pixels,
}

/// The words an editor says, in the app's language (`lang::set`) unless the app gives its own.
#[derive(Clone)]
pub struct EditorWords {
    /// What a fold's pill says of the lines it hides: "12 lines folded".
    pub folded: Rc<dyn Fn(u32) -> SharedString>,
}

impl Default for EditorWords {
    fn default() -> Self {
        // In the app's language (`lang::set`).
        let words = crate::lang::words();
        Self {
            folded: Rc::new(move |count| {
                crate::lang::Words::counted(words.folded_one, words.folded_many, count).into()
            }),
        }
    }
}

/// How a cursor is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CursorShape {
    /// A line before its cell.
    #[default]
    Bar,
    /// Its whole cell.
    Block,
    /// A line under its cell.
    Underline,
}

/// A cursor: where it stands and how it looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditorCursor {
    /// Its row, counted from the document's first.
    pub row: usize,
    /// Its cell, from the text's start.
    pub cell: u32,
    pub shape: CursorShape,
}

/// What a mark says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MarkKind {
    /// Text chosen.
    Selection,
    /// A match of a search.
    Match,
    /// The match a search stands on.
    MatchCurrent,
    /// The word under the cursor, where it occurs again.
    WordHighlight,
    /// A bracket and its partner.
    BracketPair,
    /// A diagnostic: a line waved under its cells.
    Error,
    Warning,
    Info,
    Hint,
    /// Where a search looks when it looks only in what was chosen: a very faint ground.
    FindScope,
    /// A snippet's stop the cursor is not on: a thin frame round its cells, a thin upright line where it takes
    /// none.
    SnippetStop,
    /// A symbol that leads somewhere while a modifier is held (⌘-click goes to its definition): underlined in the
    /// ink, as a link is.
    Link,
}

/// A mark over cells of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorMark {
    /// Its row, counted from the document's first.
    pub row: usize,
    /// The cells it covers, the first taken, the last not.
    pub from_cell: u32,
    pub to_cell: u32,
    pub kind: MarkKind,
}

/// The line an input method works in: what it may read, and what is chosen in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImeContext {
    /// The cursor's line, as the document holds it.
    pub text: SharedString,
    /// What is chosen in it, bytes; empty where the cursor stands.
    pub selection: Range<usize>,
}

/// What an editor shows: the rows in view and what lies on them. Given whole, every time something changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EditorFrame {
    /// The row the first of `rows` is, counted from the document's first.
    pub first_row: usize,
    /// How far the first row is pushed up out of view, from none to less than a row.
    pub offset: Pixels,
    /// How many rows the document has, for the scrollbar.
    pub total_rows: usize,
    /// The rows in view, from `first_row` on: as many as [`EditorMetrics::shown`].
    pub rows: Arc<[EditorRow]>,
    /// How wide the gutter is, in cells; none: no gutter.
    pub gutter_cells: u16,
    pub cursors: Arc<[EditorCursor]>,
    pub marks: Arc<[EditorMark]>,
    /// The line an input method works in; none: it sees an empty one.
    pub ime: Option<ImeContext>,
    /// What a screen reader says of where the cursor stands: „Zeile 3, Spalte 5“.
    pub status: SharedString,
    /// Whether the gutter has a column for folds' chevrons: kept while the view moves, so the text does not.
    pub folding: bool,
    /// Whether the gutter has a column for problems' signs, before the numbers: kept, so the text does not move.
    pub signs: bool,
    /// Whether the pointer is a hand over the editor, not the text's beam: while a symbol under it leads somewhere.
    pub pointer_link: bool,
    /// The heads of the blocks the view is inside, pinned at the top, the outermost first: their first rows.
    pub sticky: Arc<[EditorRow]>,
    /// How far the innermost head is pushed up by the block's end coming: none or less.
    pub sticky_push: Pixels,
    pub minimap: Option<Minimap>,
    /// Where the main cursor is drawn while it glides; none: at its cell.
    pub glide: Option<CursorGlide>,
    /// Whether a row at the bottom is kept for a command line and messages: kept, so the text does not move —
    /// [`EditorMetrics::rows`] is one fewer while it is. Without it, a command line or a message is laid over the
    /// last row.
    pub command_row: bool,
    /// The mode a modal editor is in (Vi's): a small pill at the bottom right.
    pub mode: Option<EditorMode>,
    /// A command being written (`:`, `/`, `?`) in the bottom row, with a cursor of its own; the keys still go to the
    /// app.
    pub command_line: Option<CommandLine>,
    /// A message in the bottom row while no command is written: `3 lines yanked`, `E492: Not an editor command`.
    pub message: Option<EditorMessage>,
}

/// What a mode is for, and so its colour: the accent where the editor writes, quiet where it waits for a command.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ModeTone {
    #[default]
    Normal,
    Insert,
    Replace,
    Visual,
}

/// The mode a modal editor is in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorMode {
    /// The app's words for it: `NORMAL`, `INSERT`, `VISUAL BLOCK`.
    pub label: SharedString,
    /// A command half typed (`2d`): quiet, before the pill.
    pub pending: SharedString,
    /// The register a macro is being recorded into (`q`): a red dot and its name.
    pub recording: Option<SharedString>,
    pub tone: ModeTone,
}

/// A command being written in the bottom row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandLine {
    /// What it begins with: `:`, `/`, `?`.
    pub prompt: SharedString,
    pub text: SharedString,
    /// Where its cursor stands: bytes of `text`.
    pub cursor: usize,
    /// Whether a register's name is awaited (after Ctrl-R): a `"` where the cursor stands.
    pub waiting_register: bool,
}

/// A message in the bottom row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorMessage {
    pub text: SharedString,
    /// Whether it says something went wrong: in the colour of danger.
    pub error: bool,
}

/// Text typed, or finished by an input method.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorText {
    pub text: String,
    /// What it replaces: bytes of [`ImeContext::text`], where an input method replaces something other than the
    /// selection (an accent held: „a“ becomes „á“); none: it goes where the cursors are.
    pub replace: Option<Range<usize>>,
}

/// What the mouse did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseKind {
    /// A button went down over the text.
    Down,
    /// The pointer moved with it held — inside or out; held still outside, the move is told again and again, so
    /// the view can scroll on.
    Drag,
    /// The button came up, wherever the pointer is.
    Up,
    /// The pointer moved over the text, no button held.
    Move,
    /// The pointer left the text — for the gutter, the minimap, a pinned head, what lies over the text (a hover
    /// card) or the window's rest — no button held: told once, at the last row and cell it was over.
    Exit,
}

/// The mouse over the text, or dragging from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorMouse {
    pub kind: MouseKind,
    /// The row under the pointer, counted from the document's first: past the rows shown above and below, none
    /// before the first.
    pub row: usize,
    /// The cell under the pointer from the text's start, with its fraction: below 0 left of the text.
    pub cell: f32,
    pub click_count: usize,
    pub modifiers: Modifiers,
    pub button: Option<MouseButton>,
}

/// How large an editor is, and its cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorMetrics {
    /// How many rows are wholly in view: what a page is.
    pub rows: usize,
    /// How many rows can be in view at once, the first pushed partly out: what a frame should hold.
    pub shown: usize,
    /// How many cells of text fit across, the gutter left out: where lines wrap.
    pub cells: u32,
    pub cell_width: Pixels,
    pub row_height: Pixels,
    /// How high the minimap is; none without one.
    pub minimap_height: Pixels,
}

pub(crate) type OnKey = Rc<dyn Fn(&Keystroke, &mut Window, &mut App) -> bool>;
pub(crate) type OnText = Rc<dyn Fn(&EditorText, &mut Window, &mut App)>;
pub(crate) type OnMouse = Rc<dyn Fn(&EditorMouse, &mut Window, &mut App)>;
pub(crate) type OnGutter =
    Rc<dyn Fn(usize, GutterHit, MouseButton, Modifiers, &mut Window, &mut App)>;
pub(crate) type OnIndex = Rc<dyn Fn(usize, &mut Window, &mut App)>;
pub(crate) type OnMinimap = Rc<dyn Fn(&MinimapPointer, &mut Window, &mut App)>;
pub(crate) type OnScroll = Rc<dyn Fn(Point<Pixels>, bool, &mut Window, &mut App)>;
pub(crate) type OnScrollTo = Rc<dyn Fn(f32, &mut Window, &mut App)>;
pub(crate) type OnResize = Rc<dyn Fn(&EditorMetrics, &mut Window, &mut App)>;
pub(crate) type OnFocus = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// What the app listens with, as the view was last drawn.
#[derive(Clone, Default)]
pub(crate) struct Wiring {
    pub on_key: Option<OnKey>,
    pub on_text: Option<OnText>,
    pub on_mouse: Option<OnMouse>,
    pub on_gutter: Option<OnGutter>,
    pub on_fold_pill: Option<OnIndex>,
    pub on_sticky: Option<OnIndex>,
    pub on_minimap: Option<OnMinimap>,
    pub on_scroll: Option<OnScroll>,
    pub on_scroll_to: Option<OnScrollTo>,
    pub on_resize: Option<OnResize>,
    pub on_focus: Option<OnFocus>,
}

/// Where an editor's rows lie in the window, as last laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Geometry {
    /// The room the rows are shown in: the gutter and the text.
    pub inner: Bounds<Pixels>,
    /// What of that room is seen: less where a scrolling page round the editor hides part of it, none where it hides
    /// it all.
    pub seen: Bounds<Pixels>,
    /// Where the text starts across: right of the gutter.
    pub text_left: Pixels,
    /// Where the text ends across: left of the minimap and the scrollbar.
    pub text_right: Pixels,
    /// Where the bottom row of a command line and messages is: kept below the rows, or laid over the last.
    pub command: Option<Bounds<Pixels>>,
    /// Where the column of problems' signs is, when there is one.
    pub signs: Option<Bounds<Pixels>>,
    /// Where the numbers end across: they stand right-aligned against it.
    pub numbers_right: Pixels,
    /// Where the column of folds' chevrons is, when there is one.
    pub folds: Option<Bounds<Pixels>>,
    /// Where the minimap is, when there is one.
    pub minimap: Option<Bounds<Pixels>>,
    pub cell: Size<Pixels>,
}

impl Geometry {
    /// The top of row `row` of `frame`, in the window: none for a row above the first given.
    pub fn row_top(&self, frame: &EditorFrame, row: usize) -> Option<Pixels> {
        let at = row.checked_sub(frame.first_row)?;
        // A frame holds a screenful of rows: the count is far inside what a float keeps whole.
        Some(self.inner.origin.y - frame.offset + self.cell.height * at as f32)
    }

    /// The bounds of `cells` cells from `cell` on row `row` of `frame`, in the window; none where the row is out of
    /// view.
    pub fn cells(
        &self,
        frame: &EditorFrame,
        row: usize,
        cell: u32,
        cells: u32,
    ) -> Option<Bounds<Pixels>> {
        let top = self.row_top(frame, row)?;
        if top >= self.inner.bottom() || top + self.cell.height <= self.inner.top() {
            return None;
        }
        Some(self.cells_at(top, cell, cells))
    }

    /// The bounds of the cell at `cell` on row `row` of `frame`, in the window, where it is seen: none where the row
    /// is out of the editor's view, or the editor is out of its page's — what hangs from it would hang in the air.
    pub fn seen_cell(&self, frame: &EditorFrame, row: usize, cell: u32) -> Option<Bounds<Pixels>> {
        self.cells(frame, row, cell, 1)
            .filter(|place| place.intersects(&self.seen))
    }

    /// The bounds of `cells` cells from `cell` on, in a row whose top is at `top`.
    pub fn cells_at(&self, top: Pixels, cell: u32, cells: u32) -> Bounds<Pixels> {
        // Whole pixels, so neighbouring cells meet edge to edge; a line is never so long that its cells lose a
        // pixel as a float.
        let left = (f32::from(self.text_left) + f32::from(self.cell.width) * cell as f32).round();
        let right = (f32::from(self.text_left)
            + f32::from(self.cell.width) * cell.saturating_add(cells) as f32)
            .round();
        Bounds::new(
            point(px(left), top),
            size(px(right - left), self.cell.height),
        )
    }

    /// The tops of the pinned heads of `frame`, the outermost first: the innermost pushed up as the frame says.
    pub fn sticky_tops(&self, frame: &EditorFrame) -> Vec<Pixels> {
        let count = frame.sticky.len();
        (0..count)
            .map(|at| {
                // At most a handful of heads: the count is far inside what a float keeps.
                let top = self.inner.top() + self.cell.height * at as f32;
                if at + 1 == count {
                    // Pushed up a row at most: further, it is gone.
                    top + frame.sticky_push.clamp(-self.cell.height, Pixels::ZERO)
                } else {
                    top
                }
            })
            .collect()
    }

    /// Where each pinned head shows, the outermost first, with its top: a head pushed up slides under the one above
    /// it, so only what is below that shows of it.
    pub fn sticky_rooms(&self, frame: &EditorFrame) -> Vec<(Pixels, Bounds<Pixels>)> {
        let mut reached = self.inner.top();
        self.sticky_tops(frame)
            .into_iter()
            .map(|top| {
                let bottom = (top + self.cell.height).max(reached);
                let room = Bounds::from_corners(
                    point(self.inner.left(), top.max(reached)),
                    point(self.text_right, bottom),
                );
                reached = bottom;
                (top, room)
            })
            .collect()
    }

    /// Where the pinned heads end: none of them, the top.
    pub fn sticky_bottom(&self, frame: &EditorFrame) -> Pixels {
        self.sticky_rooms(frame)
            .last()
            .map_or(self.inner.top(), |(_, room)| room.bottom())
    }

    /// Where the pill of the lines folded behind `row` (the document's row `at`) stands: none without one, or out
    /// of view.
    pub fn pill(&self, frame: &EditorFrame, at: usize, row: &EditorRow) -> Option<Bounds<Pixels>> {
        row.folded?;
        let top = self.row_top(frame, at)?;
        if top >= self.inner.bottom() || top + self.cell.height <= self.inner.top() {
            return None;
        }
        let end = row
            .stretches
            .iter()
            .map(super::draw::end_of)
            .max()
            .unwrap_or(0);
        Some(self.cells_at(top, end.saturating_add(PILL_GAP), PILL_CELLS))
    }

    /// The cell a row's note begins at: two cells after its text, or after its pill where lines are folded.
    pub fn note_cell(row: &EditorRow) -> u32 {
        let end = row
            .stretches
            .iter()
            .map(super::draw::end_of)
            .max()
            .unwrap_or(0);
        let past_pill = if row.folded.is_some() {
            PILL_GAP + PILL_CELLS
        } else {
            0
        };
        end.saturating_add(past_pill).saturating_add(NOTE_GAP)
    }

    /// The row and the cell (with its fraction) under `position`, for `frame`.
    pub fn spot(&self, frame: &EditorFrame, position: Point<Pixels>) -> (usize, f32) {
        let height = f32::from(self.cell.height).max(1.);
        let down = f32::from(position.y - self.inner.origin.y + frame.offset) / height;
        let rows = down.floor();
        // Rows are counted in a usize: above the document's first is its first; a pointer is never so far off.
        let row = if rows < 0. {
            frame.first_row.saturating_sub((-rows) as usize)
        } else {
            frame.first_row.saturating_add(rows as usize)
        };
        let cell = f32::from(position.x - self.text_left) / f32::from(self.cell.width).max(1.);
        (row, cell)
    }
}

/// How many cells a fold's pill is wide, and how many stand between it and the text.
pub(crate) const PILL_CELLS: u32 = 3;
pub(crate) const PILL_GAP: u32 = 1;
/// How many cells lie between a row's text and its note.
pub(crate) const NOTE_GAP: u32 = 2;

/// The scrollbar's view of an editor, kept apart so the bar can read it without the app.
#[derive(Default)]
pub(crate) struct Mirror {
    pub bounds: Cell<Bounds<Pixels>>,
    pub row_height: Cell<f32>,
    pub total_rows: Cell<usize>,
    /// How far the view is down, px.
    pub top: Cell<f32>,
    /// The row the bar was dragged to, not yet told.
    pub wanted: Cell<Option<f32>>,
}

/// What an input method is composing: shown at the cursor until it is finished.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Marked {
    pub text: String,
    /// What it will replace: bytes of the line the input method sees.
    pub replaces: Range<usize>,
    /// What is chosen in it, bytes.
    pub chosen: Option<Range<usize>>,
}

/// An editor: what it shows, and what it keeps between frames. The app holds it as an entity, gives it frames
/// ([`EditorScreen::show`]) and draws it with an [`super::EditorView`].
pub struct EditorScreen {
    pub(crate) frame: EditorFrame,
    pub(crate) focus: FocusHandle,
    pub(crate) wiring: Wiring,
    pub(crate) geometry: Option<Geometry>,
    pub(crate) mirror: Rc<Mirror>,
    pub(crate) marked: Option<Marked>,
    pub(crate) told_metrics: Option<EditorMetrics>,
    pub(crate) told_focus: bool,
    /// The button held since it went down over the text.
    pub(crate) pressed: Option<MouseButton>,
    /// Whether the press held is on the minimap.
    pub(crate) pressed_minimap: bool,
    /// Whether the pointer is over the gutter, and over the minimap.
    pub(crate) gutter_hovered: bool,
    pub(crate) minimap_hovered: bool,
    /// The last drag told, to tell again while the pointer is held still outside.
    pub(crate) last_drag: Option<EditorMouse>,
    /// Where the pointer was at the last drag, so a drag told again finds its row in the frame as it is then.
    pub(crate) drag_at: Option<Point<Pixels>>,
    pub(crate) repeating: Option<Task<()>>,
    /// The last move told without a button: the row and the cell.
    pub(crate) last_move: Option<(usize, i64)>,
    pub(crate) blink_on: bool,
    pub(crate) blink: Option<Task<()>>,
    /// Whether dead keys and input methods compose, as the view was last drawn.
    pub(crate) compose: bool,
    /// A dead key told at once while composing is off: the system still holds it and gives it with the next key.
    pub(crate) dead: Option<String>,
    /// The character of the key that came after such a dead key, as typed.
    pub(crate) after_dead: Option<SharedString>,
    /// Where a command line's cursor was last drawn: the input method's window goes there.
    pub(crate) command_cursor: Cell<Option<Bounds<Pixels>>>,
}

impl EditorScreen {
    /// An editor showing nothing yet.
    pub fn new(cx: &mut gpui_kit::Context<Self>) -> Self {
        Self {
            frame: EditorFrame::default(),
            focus: cx.focus_handle(),
            wiring: Wiring::default(),
            geometry: None,
            mirror: Rc::default(),
            marked: None,
            told_metrics: None,
            told_focus: false,
            pressed: None,
            pressed_minimap: false,
            gutter_hovered: false,
            minimap_hovered: false,
            last_drag: None,
            drag_at: None,
            repeating: None,
            last_move: None,
            blink_on: true,
            blink: None,
            compose: true,
            dead: None,
            after_dead: None,
            command_cursor: Cell::new(None),
        }
    }

    /// Shows `frame`. A cursor that moved shows at once, before it blinks again.
    pub fn show(&mut self, frame: EditorFrame, cx: &mut gpui_kit::Context<Self>) {
        if frame.cursors != self.frame.cursors || frame.glide != self.frame.glide {
            self.blink_on = true;
        }
        self.frame = frame;
        cx.notify();
    }

    /// The frame shown.
    pub fn frame(&self) -> &EditorFrame {
        &self.frame
    }

    /// The editor's focus: the app may give it the focus.
    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    /// Where cell `cell` of row `row` lies in the window, as last drawn: none while the row is out of view, in the
    /// editor or in a page that scrolls the editor away. For what the app lays over the text.
    pub fn cell_bounds(&self, row: usize, cell: u32) -> Option<Bounds<Pixels>> {
        self.geometry?.seen_cell(&self.frame, row, cell)
    }
}
