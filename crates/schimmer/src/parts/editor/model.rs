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

use crate::parts::lines::Span;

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
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorRow {
    /// Its text, stretch by stretch, in the order of their cells.
    pub stretches: Arc<[Stretch]>,
    /// What the gutter shows beside it, right-aligned: the line's number; none on the rows a wrapped line goes on in.
    pub gutter: Option<SharedString>,
    /// Whether the cursor's line: tinted, its number firmer.
    pub current: bool,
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
}

pub(crate) type OnKey = Rc<dyn Fn(&Keystroke, &mut Window, &mut App) -> bool>;
pub(crate) type OnText = Rc<dyn Fn(&EditorText, &mut Window, &mut App)>;
pub(crate) type OnMouse = Rc<dyn Fn(&EditorMouse, &mut Window, &mut App)>;
pub(crate) type OnGutter = Rc<dyn Fn(usize, MouseButton, Modifiers, &mut Window, &mut App)>;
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
    /// Where the text starts across: right of the gutter.
    pub text_left: Pixels,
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
        // Whole pixels, so neighbouring cells meet edge to edge; a line is never so long that its cells lose a
        // pixel as a float.
        let left = (f32::from(self.text_left) + f32::from(self.cell.width) * cell as f32).round();
        let right = (f32::from(self.text_left)
            + f32::from(self.cell.width) * (cell + cells) as f32)
            .round();
        Some(Bounds::new(
            point(px(left), top),
            size(px(right - left), self.cell.height),
        ))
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
    /// The last drag told, to tell again while the pointer is held still outside.
    pub(crate) last_drag: Option<EditorMouse>,
    /// Where the pointer was at the last drag, so a drag told again finds its row in the frame as it is then.
    pub(crate) drag_at: Option<Point<Pixels>>,
    pub(crate) repeating: Option<Task<()>>,
    /// The last move told without a button: the row and the cell.
    pub(crate) last_move: Option<(usize, i64)>,
    pub(crate) blink_on: bool,
    pub(crate) blink: Option<Task<()>>,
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
            last_drag: None,
            drag_at: None,
            repeating: None,
            last_move: None,
            blink_on: true,
            blink: None,
        }
    }

    /// Shows `frame`. A cursor that moved shows at once, before it blinks again.
    pub fn show(&mut self, frame: EditorFrame, cx: &mut gpui_kit::Context<Self>) {
        if frame.cursors != self.frame.cursors {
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

    /// Where cell `cell` of row `row` lies in the window, as last drawn: none while the row is out of view. For what
    /// the app lays over the text.
    pub fn cell_bounds(&self, row: usize, cell: u32) -> Option<Bounds<Pixels>> {
        self.geometry?.cells(&self.frame, row, cell, 1)
    }
}
