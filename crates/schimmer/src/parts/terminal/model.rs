//! What a terminal shows, held: the screen's cells as the app last gave them, the cursor, the links, what the
//! program asked of the mouse — and what the terminal itself keeps: how far it is scrolled into the history, the
//! history's lines it was given, what is chosen, the text an input method is composing, what it last told the app.
//!
//! Lines are counted from the screen's top: the screen's rows are 0 and on, the history's lines −1 (the one just
//! above the screen) and back.

use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    ops::Range,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::{
    App, Context, FocusHandle, Focusable, Keystroke, Modifiers, Pixels, Point, SharedString, Size,
    Task, Window,
};

use super::{
    colour::{TermColor, TermPalette},
    draw::Row,
    select::{Selection, Spot},
};

/// How many lines of the history a screen keeps at most; farther from what is shown they are let go, and asked for
/// again when scrolled back to.
const HISTORY_KEPT: usize = 4096;
/// How long the cursor shows, and then hides, when it blinks.
pub(crate) const BLINK: Duration = Duration::from_millis(530);

/// How wide a cell is: one column, the first of two (a wide character), or the second half of one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CellWidth {
    /// One column.
    #[default]
    Single,
    /// A wide character — most of Chinese, Japanese and Korean, many emoji — taking this column and the next.
    Wide,
    /// The second column of a wide character: nothing of its own.
    Spacer,
}

/// One cell of a terminal's screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TermCell {
    /// Its character; a blank is a space.
    pub ch: char,
    /// A combining mark drawn on it, as a program wrote it after the character.
    pub combining: Option<char>,
    /// One column, the first of two, or the second half of a wide character.
    pub width: CellWidth,
    /// The text's colour.
    pub fg: TermColor,
    /// The ground's colour.
    pub bg: TermColor,
    /// Bold.
    pub bold: bool,
    /// Faint.
    pub dim: bool,
    /// Italic.
    pub italic: bool,
    /// Underlined.
    pub underline: bool,
    /// Struck through.
    pub strike: bool,
    /// Text and ground swapped.
    pub inverse: bool,
    /// The link it belongs to: 0 none, `n` the `n`th link given ([`TermUpdate::new_links`]).
    pub link: u32,
}

impl Default for TermCell {
    fn default() -> Self {
        Self::new(' ')
    }
}

impl TermCell {
    /// A cell holding `ch`, in the terminal's own colours.
    pub fn new(ch: char) -> Self {
        Self {
            ch,
            combining: None,
            width: CellWidth::Single,
            fg: TermColor::Default,
            bg: TermColor::Default,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            strike: false,
            inverse: false,
            link: 0,
        }
    }

    /// The cell as the first of two columns; the next cell of its row is its [`CellWidth::Spacer`].
    pub fn wide(mut self) -> Self {
        self.width = CellWidth::Wide;
        self
    }

    /// The cell with its text in `fg`.
    pub fn fg(mut self, fg: TermColor) -> Self {
        self.fg = fg;
        self
    }

    /// The cell on a ground of `bg`.
    pub fn bg(mut self, bg: TermColor) -> Self {
        self.bg = bg;
        self
    }

    /// The cell bold.
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    /// The cell faint.
    pub fn dim(mut self) -> Self {
        self.dim = true;
        self
    }

    /// The cell italic.
    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    /// The cell underlined.
    pub fn underline(mut self) -> Self {
        self.underline = true;
        self
    }

    /// The cell struck through.
    pub fn strike(mut self) -> Self {
        self.strike = true;
        self
    }

    /// The cell with text and ground swapped.
    pub fn inverse(mut self) -> Self {
        self.inverse = true;
        self
    }

    /// The cell part of link `link` (1 the first given).
    pub fn link(mut self, link: u32) -> Self {
        self.link = link;
        self
    }

    /// The cell as the second half of a wide character.
    pub fn spacer() -> Self {
        Self {
            width: CellWidth::Spacer,
            ..Self::new(' ')
        }
    }
}

/// The cursor's shape, as a program asks for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CursorShape {
    /// The whole cell.
    #[default]
    Block,
    /// A line under the cell.
    Underline,
    /// A line before the cell.
    Bar,
}

/// Where the cursor is and how it looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TermCursor {
    /// Its row on the screen, from 0.
    pub row: u16,
    /// Its column, from 0.
    pub col: u16,
    /// Whether it is shown.
    pub visible: bool,
    /// Its shape.
    pub shape: CursorShape,
    /// Whether it blinks — never under reduced motion, nor while the terminal has no focus.
    pub blinking: bool,
}

impl Default for TermCursor {
    fn default() -> Self {
        Self {
            row: 0,
            col: 0,
            visible: true,
            shape: CursorShape::Block,
            blinking: false,
        }
    }
}

/// What a program wants told of the mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MouseMode {
    /// Nothing: a press and a drag choose text.
    #[default]
    Off,
    /// Presses and releases.
    Clicks,
    /// Presses, releases, and moves with a button held.
    Drags,
    /// Every move as well.
    Motion,
}

/// A change of what a terminal shows, as the app's terminal (its parser, its screen) last made it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TermUpdate {
    /// Whether `rows` is the whole screen: each row is given, and the screen is as many rows high.
    pub whole: bool,
    /// The screen's rows from the top; `None` a row unchanged. A row given is as wide as the screen.
    pub rows: Vec<Option<Vec<TermCell>>>,
    /// The cursor.
    pub cursor: TermCursor,
    /// How many lines the history holds now.
    pub scrollback: u64,
    /// How many lines went up into the history since the last update — also when the history is full and its
    /// length stays. The history given and a view scrolled back move with them. Not read with `whole`: then the
    /// history is new.
    pub pushed: u64,
    /// Where in the table of links `new_links` begin: the table is cut there, then they are added. A whole update
    /// begins at 0.
    pub links_from: u64,
    /// The links that came new, in order: a cell's `link` `n` is the table's entry `n − 1`, 0 none.
    pub new_links: Vec<SharedString>,
    /// What the program wants told of the mouse.
    pub mouse: MouseMode,
    /// Whether the program shows its own screen (an editor, a pager): it keeps no history, and the wheel is told it.
    pub alt_screen: bool,
    /// Whether the program rang the bell since the last update.
    pub bell: bool,
}

/// What a terminal tells the app it is drawn by: what to send the program, what to do.
#[derive(Clone, Debug, PartialEq)]
pub enum TermInput {
    /// A key the program takes ([`super::TerminalView::takes_key`]): its name as GPUI has it (`"enter"`, `"up"`,
    /// `"c"`), the modifiers held, and the text it types if it types one.
    Key {
        /// The key's name.
        key: SharedString,
        /// The modifiers held.
        modifiers: Modifiers,
        /// The text it types.
        text: Option<SharedString>,
    },
    /// Text typed, or what an input method composed.
    Text(SharedString),
    /// Text pasted, as the clipboard held it: the app wraps it in the program's markers if it asked for them — and
    /// takes every ESC out of the text first, so what is pasted cannot end the paste early or steer the program.
    Paste(SharedString),
    /// The mouse, where the program wants it ([`MouseMode`]); a drag with ⇧ held chooses text instead.
    Mouse {
        /// Press, release, or move.
        kind: MouseKind,
        /// The button pressed or held; none for a move without one.
        button: Option<TermButton>,
        /// The row on the screen, from 0.
        row: u16,
        /// The column, from 0.
        col: u16,
        /// The modifiers held.
        modifiers: Modifiers,
    },
    /// The wheel, where the program shows its own screen or wants the mouse: lines up (positive) or down.
    Wheel {
        /// Lines toward the top (positive) or the bottom.
        lines: i32,
        /// The row under the pointer.
        row: u16,
        /// The column under the pointer.
        col: u16,
        /// The modifiers held.
        modifiers: Modifiers,
    },
    /// The terminal took the focus (`true`) or lost it.
    Focus(bool),
    /// The terminal's room in rows and columns, once it is laid out and whenever it changes.
    Resize {
        /// Rows.
        rows: u16,
        /// Columns.
        cols: u16,
    },
    /// A link was opened (⌘-click, Ctrl-click elsewhere): only `http`, `https` and `mailto` are told — a link the
    /// program marked, or an address in its plain text.
    OpenLink(SharedString),
    /// A file's path in the plain text was opened (⌘-click, Ctrl-click elsewhere), with the place printed after it:
    /// `path`, `path:line`, `path:line:column`, `path(line)`, `path(line,column)`. The path is as printed, relative
    /// or absolute (`~` not resolved): the app finds it from the terminal's folder, and leaves what is not there. A
    /// link the program marked comes first. What looks like a path is: a letter in it, and a folder (`/`) or a name's
    /// extension (`.rs`); its rows wrapped by the terminal are read as one line.
    OpenPath {
        /// The path, as printed. A Windows path (`C:\a\b.rs`) is not read: only its last name, as a relative
        /// path.
        path: SharedString,
        /// The line, as printed (from 1, as compilers count).
        line: Option<u32>,
        /// The column, as printed.
        column: Option<u32>,
    },
}

/// What a mouse did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseKind {
    /// A button went down.
    Press,
    /// A button came up.
    Release,
    /// The pointer moved.
    Move,
}

/// A mouse button a program is told of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TermButton {
    /// The primary button.
    Left,
    /// The middle button, the wheel pressed.
    Middle,
    /// The secondary button.
    Right,
}

/// The lines of the history a terminal asks the app for: `lines` counted back from the newest (1 the line just
/// above the screen), and the ask's number. The app answers with [`TerminalScreen::give_history`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryAsk {
    /// The ask's number: an answer to an older ask than the last answered is dropped.
    pub serial: u64,
    /// The lines back from the newest, the nearest first.
    pub lines: Range<u64>,
}

/// Where a terminal tells the app what to send the program.
pub(crate) type OnInput = Rc<dyn Fn(&TermInput, &mut Window, &mut App)>;
/// What decides whether a key is the program's.
pub(crate) type TakesKey = Rc<dyn Fn(&Keystroke) -> bool>;
/// Where a terminal asks the app for its history.
pub(crate) type OnHistory = Rc<dyn Fn(HistoryAsk, &mut Window, &mut App)>;

/// What a terminal's view hands its screen each time it is drawn: where to send what it is told.
pub(crate) struct Wiring {
    pub on_input: Option<OnInput>,
    pub takes_key: Option<TakesKey>,
}

/// Where the screen was last drawn: its room, and a cell's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Geometry {
    pub origin: Point<Pixels>,
    pub cell: Size<Pixels>,
    pub rows: u16,
    pub cols: u16,
}

/// A terminal's screen as the app gives it, and what the terminal keeps of its own. An app makes one
/// (`cx.new(TerminalScreen::new)`), gives it every [`TermUpdate`] its terminal makes, and draws it with
/// [`super::TerminalView`].
pub struct TerminalScreen {
    pub(crate) rows: Vec<Vec<TermCell>>,
    /// Each row's version, so its drawing is kept until it changes: taken from one count for the whole screen, so a
    /// row never comes back to a version an earlier row at its place had.
    pub(crate) versions: Vec<u64>,
    pub(crate) next_version: u64,
    pub(crate) cursor: TermCursor,
    pub(crate) scrollback: u64,
    pub(crate) links: Vec<SharedString>,
    pub(crate) mouse: MouseMode,
    pub(crate) alt_screen: bool,
    pub(crate) focus: FocusHandle,
    /// The history's lines given, by how far back they are (1 the newest).
    pub(crate) history: HashMap<u64, Vec<TermCell>>,
    /// The lines an answer left out: not asked for again until the view or the history moves.
    pub(crate) missed: HashSet<u64>,
    /// The number of the last ask, and the lines it asked for.
    pub(crate) asked: Option<HistoryAsk>,
    /// Answers to asks before this one are of a history since moved.
    pub(crate) history_from: u64,
    pub(crate) serial: u64,
    /// How many lines the view is scrolled back into the history.
    pub(crate) scrolled: u64,
    /// What the wheel moved by less than a line, px.
    pub(crate) wheel_rest: f32,
    pub(crate) selection: Option<Selection>,
    /// Whether the pointer is choosing text with the button held.
    pub(crate) choosing: bool,
    /// Whether a press was told the program, so its release is too.
    pub(crate) reporting: bool,
    /// The cell the program was last told the mouse at.
    pub(crate) last_reported: Option<(u16, u16)>,
    pub(crate) hovered_link: u32,
    /// Where the pointer was when it last moved, while it was over the terminal.
    pub(crate) pointer: Option<Point<Pixels>>,
    /// The modifiers held when the pointer or the modifiers last changed.
    pub(crate) held: Modifiers,
    /// The plain text ⌘ held over the pointer's place would open, from its first cell to its last: underlined.
    pub(crate) pointed: Option<(Spot, Spot)>,
    /// Whether a ⌘-click at the pointer's place opens something: the pointer is a hand.
    pub(crate) pointing: bool,
    /// What an input method is composing.
    pub(crate) marked: Option<String>,
    pub(crate) told_size: Option<(u16, u16)>,
    pub(crate) told_focus: bool,
    pub(crate) geometry: Option<Geometry>,
    pub(crate) wiring: Option<Wiring>,
    pub(crate) blink_on: bool,
    pub(crate) blink: Option<Task<()>>,
    /// When the bell last rang, for its flash.
    pub(crate) bell_at: Option<Instant>,
    /// Each screen row's drawing, with the version of the row it was made from, and what all were drawn with.
    pub(crate) painted: Vec<Option<(u64, Rc<Row>)>>,
    pub(crate) painted_with: Option<PaintedWith>,
    /// What the scrollbar reads and asks, without the app at hand.
    pub(crate) mirror: Rc<Mirror>,
}

/// What a screen's rows were drawn with: when it changes, every row is drawn anew.
#[derive(Clone, PartialEq)]
pub(crate) struct PaintedWith {
    pub palette: TermPalette,
    pub font: gpui_kit::Font,
    pub font_size: Pixels,
    pub hovered: u32,
    pub pointed: Option<(Spot, Spot)>,
}

/// The scroll position as the scrollbar sees it, and where it asks to go.
#[derive(Default)]
pub(crate) struct Mirror {
    pub bounds: Cell<gpui_kit::Bounds<Pixels>>,
    pub line: Cell<f32>,
    pub scrollback: Cell<u64>,
    pub rows: Cell<u64>,
    pub scrolled: Cell<u64>,
    /// How far back the scrollbar asks to be, taken when the terminal is drawn next.
    pub wanted: Cell<Option<u64>>,
}

impl Focusable for TerminalScreen {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TerminalScreen {
    /// An empty screen: nothing shown until the first update.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            rows: Vec::new(),
            versions: Vec::new(),
            next_version: 0,
            cursor: TermCursor::default(),
            scrollback: 0,
            links: Vec::new(),
            mouse: MouseMode::Off,
            alt_screen: false,
            focus: cx.focus_handle(),
            history: HashMap::new(),
            missed: HashSet::new(),
            asked: None,
            history_from: 0,
            serial: 0,
            scrolled: 0,
            wheel_rest: 0.,
            selection: None,
            choosing: false,
            reporting: false,
            last_reported: None,
            hovered_link: 0,
            pointer: None,
            held: Modifiers::default(),
            pointed: None,
            pointing: false,
            marked: None,
            told_size: None,
            told_focus: false,
            geometry: None,
            wiring: None,
            blink_on: true,
            blink: None,
            bell_at: None,
            painted: Vec::new(),
            painted_with: None,
            mirror: Rc::default(),
        }
    }

    /// Takes `update`. Lines that went up into the history (`pushed`) move what was given of it, and a view scrolled
    /// back, with them; a whole update starts the history anew.
    pub fn apply(&mut self, update: TermUpdate, cx: &mut Context<Self>) {
        let pushed = if update.whole { 0 } else { update.pushed };
        if update.whole {
            self.rows.truncate(update.rows.len());
            self.versions.resize(update.rows.len(), 0);
            self.rows.resize(update.rows.len(), Vec::new());
        }
        let mut changed = Vec::new();
        for (at, row) in update.rows.into_iter().enumerate() {
            let Some(row) = row else { continue };
            if at >= self.rows.len() {
                self.rows.resize(at + 1, Vec::new());
                self.versions.resize(at + 1, 0);
            }
            if self.rows[at] != row {
                self.rows[at] = row;
                self.next_version += 1;
                self.versions[at] = self.next_version;
                changed.push(at as i64);
            }
        }
        self.cursor = update.cursor;
        self.links
            .truncate(usize::try_from(update.links_from).unwrap_or(usize::MAX));
        self.links.extend(update.new_links);
        self.mouse = update.mouse;
        self.alt_screen = update.alt_screen;
        if update.bell {
            self.bell_at = Some(Instant::now());
        }
        let shrunk = update.scrollback < self.scrollback;
        self.scrollback = update.scrollback;
        // A program that shows its own screen, or reads the mouse, is shown as it is, not the history above it.
        if self.alt_screen || self.mouse != MouseMode::Off {
            self.scrolled = 0;
        } else if self.scrolled > 0 {
            // Scrolled back, the view stays on the lines it shows while new ones go up under it.
            self.scrolled = (self.scrolled + pushed).min(self.scrollback);
        }
        if update.whole {
            self.history.clear();
            self.forget_asks();
        } else if pushed > 0 {
            let scrollback = self.scrollback;
            self.history = std::mem::take(&mut self.history)
                .into_iter()
                .map(|(back, line)| (back + pushed, line))
                .filter(|(back, _)| *back <= scrollback)
                .collect();
            // An answer to an ask from before counts its lines from where they were.
            self.forget_asks();
        } else if shrunk {
            let scrollback = self.scrollback;
            self.history.retain(|back, _| *back <= scrollback);
        }
        if let Some(selection) = self.selection.as_mut() {
            let shift = i64::try_from(pushed).unwrap_or(i64::MAX);
            selection.anchor.line = selection.anchor.line.saturating_sub(shift);
            selection.head.line = selection.head.line.saturating_sub(shift);
            // A choice whose text changed under it is no longer what was chosen.
            let lines = selection.anchor.line.min(selection.head.line)
                ..=selection.anchor.line.max(selection.head.line);
            let touched = update.whole || changed.iter().any(|line| lines.contains(line));
            if touched && !self.choosing {
                self.selection = None;
            }
        }
        self.blink_on = true;
        // What ⌘ marks stands on text that may have changed.
        self.point(cx);
        cx.notify();
    }

    /// Lets the asks made so far go: their answers are dropped, and what is shown is asked for anew.
    fn forget_asks(&mut self) {
        self.history_from = self.serial + 1;
        self.asked = None;
        self.missed.clear();
    }

    /// Takes the history's lines from `first` back (1 the line just above the screen), the nearest first, in answer
    /// to the ask numbered `serial`. An answer to an ask from before the history moved, or older than one already
    /// taken, is dropped.
    pub fn give_history(
        &mut self,
        serial: u64,
        first: u64,
        lines: Vec<Vec<TermCell>>,
        cx: &mut Context<Self>,
    ) {
        if serial < self.history_from {
            return;
        }
        self.history_from = serial;
        for (at, line) in (first..).zip(lines) {
            self.history.insert(at, line);
        }
        if let Some(asked) = self.asked.take_if(|asked| asked.serial <= serial) {
            // Lines asked for and not given are not had yet. Asked again at once, they would be asked for every
            // frame: they wait until the view or the history moves.
            if asked.serial == serial {
                let given = &self.history;
                self.missed
                    .extend(asked.lines.filter(|back| !given.contains_key(back)));
            }
        }
        if self.history.len() > HISTORY_KEPT {
            let near = self.scrolled;
            let reach = (HISTORY_KEPT / 2) as u64;
            self.history.retain(|back, _| back.abs_diff(near) <= reach);
        }
        cx.notify();
    }

    /// Chooses the screen's text from `start` to `end`, each a row and a column, both taken — as a drag from one to
    /// the other would; `None` chooses nothing.
    pub fn choose(&mut self, span: Option<((u16, u16), (u16, u16))>, cx: &mut Context<Self>) {
        let spot = |(row, col): (u16, u16)| super::select::Spot {
            line: i64::from(row),
            col,
        };
        self.selection = span.map(|(start, end)| Selection {
            anchor: spot(start),
            head: spot(end),
            unit: super::select::Unit::Cell,
        });
        cx.notify();
    }

    /// The screen's rows and columns as the terminal last told the app; none before it is laid out.
    pub fn size(&self) -> Option<(u16, u16)> {
        self.told_size
    }

    /// The text chosen, if any is.
    pub fn selected_text(&self) -> Option<String> {
        let selection = self.selection?;
        if selection.is_click() {
            return None;
        }
        let (start, end) = selection.span(|line| self.line(line));
        Some(super::select::text(start, end, |line| self.line(line)))
    }

    /// The cells of `line`: a row of the screen (0 and on) or of the history given (−1 and back).
    pub(crate) fn line(&self, line: i64) -> Option<&[TermCell]> {
        match u64::try_from(line) {
            Ok(row) => self.rows.get(usize::try_from(row).ok()?).map(Vec::as_slice),
            Err(_) => self.history.get(&line.unsigned_abs()).map(Vec::as_slice),
        }
    }

    /// The lines shown, from the top: the history's scrolled into view, then the screen's.
    pub(crate) fn shown_lines(&self) -> Range<i64> {
        let back = i64::try_from(self.scrolled).unwrap_or(i64::MAX);
        let rows = i64::try_from(self.rows.len()).unwrap_or(i64::MAX);
        -back..rows - back
    }

    /// The history's lines shown but not given and not asked for yet: what to ask the app for, numbered.
    pub(crate) fn next_ask(&mut self) -> Option<HistoryAsk> {
        let shown = self.shown_lines();
        let wanted: Vec<u64> = (shown.start..shown.end.min(0))
            .map(i64::unsigned_abs)
            .filter(|back| !self.history.contains_key(back) && !self.missed.contains(back))
            .collect();
        let (nearest, farthest) = (*wanted.iter().min()?, *wanted.iter().max()?);
        let lines = nearest..farthest + 1;
        if self
            .asked
            .as_ref()
            .is_some_and(|asked| asked.lines.start <= nearest && asked.lines.end > farthest)
        {
            return None;
        }
        self.serial += 1;
        let ask = HistoryAsk {
            serial: self.serial,
            lines,
        };
        self.asked = Some(ask.clone());
        Some(ask)
    }

    /// Scrolls `lines` back into the history (negative: toward the screen), within it.
    pub(crate) fn scroll_by(&mut self, lines: i64) {
        if self.alt_screen {
            return;
        }
        let to = i64::try_from(self.scrolled)
            .unwrap_or(i64::MAX)
            .saturating_add(lines);
        self.scroll_to(u64::try_from(to.max(0)).unwrap_or(0));
    }

    /// Scrolls `back` lines into the history, within it. The lines an answer left out are asked for again.
    pub(crate) fn scroll_to(&mut self, back: u64) {
        let back = back.min(self.scrollback);
        if back != self.scrolled {
            self.scrolled = back;
            self.missed.clear();
        }
    }

    /// The link a cell belongs to, if any is: its address.
    pub(crate) fn link(&self, link: u32) -> Option<&SharedString> {
        self.links.get(usize::try_from(link).ok()?.checked_sub(1)?)
    }
}

/// Whether `url` may be opened from a terminal: a page or a mail, nothing that runs or reads a file.
pub(crate) fn openable(url: &str) -> bool {
    let scheme = url
        .split_once(':')
        .map(|(scheme, _)| scheme.to_ascii_lowercase());
    matches!(scheme.as_deref(), Some("http" | "https" | "mailto"))
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AppContext, TestAppContext};

    use super::{TermCell, TermUpdate, TerminalScreen, openable};
    use crate::parts::terminal::select::{Selection, Spot, Unit};

    fn row(text: &str) -> Vec<TermCell> {
        text.chars().map(TermCell::new).collect()
    }

    #[test]
    fn only_pages_and_mails_are_opened() {
        assert!(openable("https://example.org"));
        assert!(openable("HTTP://example.org"));
        assert!(openable("mailto:someone@example.org"));
        assert!(!openable("file:///etc/passwd"));
        assert!(!openable("javascript:alert(1)"));
        assert!(!openable("example.org"));
    }

    #[gpui_kit::test]
    fn updates_replace_rows_and_the_history_moves_with_what_is_pushed(cx: &mut TestAppContext) {
        let screen = cx.new(TerminalScreen::new);
        screen.update(cx, |screen, cx| {
            screen.apply(
                TermUpdate {
                    whole: true,
                    rows: vec![Some(row("ab")), Some(row("cd"))],
                    scrollback: 3,
                    ..TermUpdate::default()
                },
                cx,
            );
            assert_eq!(screen.line(1).map(|cells| cells[0].ch), Some('c'));
            screen.scroll_by(2);
            assert_eq!(screen.shown_lines(), -2..0);
            let ask = screen.next_ask().expect("the lines shown are asked for");
            assert_eq!(ask.lines, 1..3);
            assert!(screen.next_ask().is_none(), "asked once");
            screen.give_history(ask.serial, 1, vec![row("y"), row("x")], cx);
            assert_eq!(screen.line(-2).map(|cells| cells[0].ch), Some('x'));

            // Only the second row changes: the history stays, the view keeps its place.
            screen.apply(
                TermUpdate {
                    rows: vec![None, Some(row("ce"))],
                    scrollback: 3,
                    ..TermUpdate::default()
                },
                cx,
            );
            assert!(screen.line(-1).is_some());
            // A line runs up into a full history: what was given moves one back, the view stays on its lines, and
            // an answer to the old ask is dropped.
            screen.apply(
                TermUpdate {
                    rows: vec![Some(row("ce")), Some(row("  "))],
                    scrollback: 3,
                    pushed: 1,
                    ..TermUpdate::default()
                },
                cx,
            );
            assert_eq!(screen.scrolled, 3, "the view keeps its lines");
            assert_eq!(screen.line(-2).map(|cells| cells[0].ch), Some('y'));
            assert_eq!(screen.line(-3).map(|cells| cells[0].ch), Some('x'));
            assert!(screen.line(-1).is_none(), "the line pushed is asked for");
            screen.give_history(ask.serial, 1, vec![row("q")], cx);
            assert!(
                screen.line(-1).is_none(),
                "an answer from before the push is dropped"
            );
            // A whole update starts the history anew.
            screen.apply(
                TermUpdate {
                    whole: true,
                    rows: vec![Some(row("ce")), Some(row("  "))],
                    scrollback: 3,
                    pushed: 5,
                    ..TermUpdate::default()
                },
                cx,
            );
            assert!(screen.line(-2).is_none());
        });
    }

    #[gpui_kit::test]
    fn the_links_are_cut_where_new_ones_begin(cx: &mut TestAppContext) {
        let screen = cx.new(TerminalScreen::new);
        screen.update(cx, |screen, cx| {
            let links = |from: u64, new: &[&'static str]| TermUpdate {
                links_from: from,
                new_links: new.iter().map(|link| (*link).into()).collect(),
                ..TermUpdate::default()
            };
            screen.apply(links(0, &["a", "b"]), cx);
            screen.apply(links(2, &["c"]), cx);
            assert_eq!(screen.link(3).map(|link| link.as_ref()), Some("c"));
            screen.apply(links(1, &["d"]), cx);
            assert_eq!(screen.link(1).map(|link| link.as_ref()), Some("a"));
            assert_eq!(screen.link(2).map(|link| link.as_ref()), Some("d"));
            assert!(screen.link(3).is_none(), "cut where the new ones begin");
            assert!(screen.link(0).is_none(), "0 is no link");
        });
    }

    #[gpui_kit::test]
    fn a_short_answer_is_asked_again_once_the_view_moves(cx: &mut TestAppContext) {
        let screen = cx.new(TerminalScreen::new);
        screen.update(cx, |screen, cx| {
            screen.apply(
                TermUpdate {
                    whole: true,
                    rows: vec![Some(row("a")), Some(row("b")), Some(row("c"))],
                    scrollback: 10,
                    ..TermUpdate::default()
                },
                cx,
            );
            screen.scroll_by(3);
            let ask = screen.next_ask().expect("asked");
            screen.give_history(ask.serial, 1, vec![row("x"), Vec::new()], cx);
            assert!(
                screen.next_ask().is_none(),
                "what was left out waits for the view to move"
            );
            assert_eq!(
                screen.line(-2).map(<[TermCell]>::len),
                Some(0),
                "given blank, blank"
            );
            assert!(screen.line(-3).is_none(), "left out, not had");
            screen.scroll_by(1);
            let again = screen.next_ask().expect("the view moved: asked again");
            assert_eq!(again.lines, 3..5);
        });
    }

    #[gpui_kit::test]
    fn a_choice_is_dropped_when_its_text_changes(cx: &mut TestAppContext) {
        let screen = cx.new(TerminalScreen::new);
        screen.update(cx, |screen, cx| {
            screen.apply(
                TermUpdate {
                    whole: true,
                    rows: vec![Some(row("one two")), Some(row("three"))],
                    ..TermUpdate::default()
                },
                cx,
            );
            screen.selection = Some(Selection {
                anchor: Spot { line: 1, col: 0 },
                head: Spot { line: 1, col: 4 },
                unit: Unit::Cell,
            });
            assert_eq!(screen.selected_text().as_deref(), Some("three"));
            screen.apply(
                TermUpdate {
                    rows: vec![None, Some(row("four "))],
                    ..TermUpdate::default()
                },
                cx,
            );
            assert!(screen.selected_text().is_none());
        });
    }
}
