//! A terminal: the screen of a program, drawn and listened to. The app keeps the terminal itself — the program, its
//! pseudo-terminal, the parser that turns its output into cells — and gives the screen what it made
//! ([`TerminalScreen::apply`]); the part draws the cells in their colours, draws box drawing, blocks and a prompt's
//! separators to the cell so they join, shows the cursor, and tells the app what it is to send the program: keys,
//! text, pastes, the mouse and the wheel where the program wants them, the focus, its size in rows and columns, and a
//! link or a file's path ⌘-clicked — the program's links, and what its plain text holds: an address, `src/a.rs:12:5`
//! ([`TermInput`]), underlined while ⌘ is held over it. What is chosen, copying it (⌘C, Ctrl+⇧C elsewhere), and
//! scrolling back through the history — which it asks the app for, a stretch at a time ([`HistoryAsk`]) — it does
//! itself.
//!
//! Feature `terminal`.

mod colour;
mod draw;
mod glyphs;
mod input;
mod model;
mod select;
mod targets;
#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::{Scrollbar, ScrollbarHandle};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub use colour::{TermColor, TermPalette};
pub use input::program_takes;
pub use model::{
    CellWidth, CursorShape, HistoryAsk, MouseKind, MouseMode, TermButton, TermCell, TermCursor,
    TermInput, TermUpdate, TerminalScreen,
};

use self::draw::{Faces, cells_at, chosen_cols, paint_row, row_of};
use self::input::{CONTEXT, CopyChosen, PasteText, wheel_lines};
use self::model::{
    BLINK, Geometry, Mirror, OnHistory, OnInput, PaintedWith, TakesKey, Wiring, openable,
};
use self::select::{Selection, Spot, Unit};
use self::targets::{Target, line_at, pointed_cols, target_at};
use super::intercept::intercept_keys;
use super::space::dressed;
use crate::font::SYMBOLS;
use crate::ring::KeyedRing as _;
use crate::shell::{Palette, hold_still, letter_on};

/// The text's size, of the root's: as the code view's.
const TEXT_SIZE: f32 = 0.875;
/// A row's height, of the text's size.
const LINE_HEIGHT: f32 = 1.3;
/// A cell's width where the font cannot be measured, of the text's size.
const ADVANCE_GUESS: f32 = 0.6;
/// The room round the cells inside the terminal's edge, px.
const PAD: f32 = 8.;
/// The well's corner, px.
const CORNER: f32 = 8.;
/// How thick the cursor is as a line, and its outline without the focus, px.
const CURSOR_LINE: f32 = 2.;
/// How strongly a cursor drawn as a line shows while the terminal has no focus.
const RESTING_CURSOR: f32 = 0.5;
/// How long the bell's flash lasts, and how strongly it washes the screen at first.
const BELL_FLASH: Duration = Duration::from_millis(150);
const BELL_WASH: f32 = 0.12;

/// A terminal's screen, drawn and listened to: the part of [`TerminalScreen`].
#[derive(IntoElement)]
pub struct TerminalView {
    id: ElementId,
    name: SharedString,
    screen: Entity<TerminalScreen>,
    palette: Option<TermPalette>,
    flat: bool,
    font_size: Option<Pixels>,
    takes_key: Option<TakesKey>,
    on_input: Option<OnInput>,
    on_history: Option<OnHistory>,
}

impl TerminalView {
    /// The terminal showing `screen`, called `name` for a screen reader.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        screen: &Entity<TerminalScreen>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            screen: screen.clone(),
            palette: None,
            flat: false,
            font_size: None,
            takes_key: None,
            on_input: None,
            on_history: None,
        }
    }

    /// Draws it in `palette` instead of the look's ([`TermPalette::of`]).
    pub fn palette(mut self, palette: TermPalette) -> Self {
        self.palette = Some(palette);
        self
    }

    /// Without a ground of its own, not even its [`TermPalette::background`]: on a slab or a card that already is the
    /// ground, so under the glass it is as see-through as they are. Off unless said otherwise. What an input method
    /// composes covers the text in the slab's colour, or the card's, opaque.
    pub fn flat(mut self, flat: bool) -> Self {
        self.flat = flat;
        self
    }

    /// Sets its text at `size` instead of the code view's.
    pub fn font_size(mut self, size: Pixels) -> Self {
        self.font_size = Some(size);
        self
    }

    /// Decides which keys the program gets as keys, before the window's bindings — `true` for the program. Without
    /// it, [`program_takes`] decides. A key not taken types its text, or goes on to the app.
    pub fn takes_key(mut self, takes: impl Fn(&Keystroke) -> bool + 'static) -> Self {
        self.takes_key = Some(Rc::new(takes));
        self
    }

    /// Tells the app what to send the program, and what happened: called after the event, so the app may update
    /// the screen in it.
    pub fn on_input(
        mut self,
        on_input: impl Fn(&TermInput, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_input = Some(Rc::new(on_input));
        self
    }

    /// Asks the app for lines of the history when they are scrolled into view; the app answers with
    /// [`TerminalScreen::give_history`], now or later. Without it the history shows blank.
    pub fn on_history(
        mut self,
        on_history: impl Fn(HistoryAsk, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_history = Some(Rc::new(on_history));
        self
    }
}

/// The scrollbar's hold on a terminal's history.
#[derive(Clone)]
struct Back(Rc<Mirror>);

impl ScrollbarHandle for Back {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.0.bounds.get()
    }

    fn offset(&self) -> Point<Pixels> {
        let mirror = &self.0;
        let top = mirror
            .scrollback
            .get()
            .saturating_sub(mirror.scrolled.get());
        // A history is never so long that its height in pixels loses a line as a float.
        point(Pixels::ZERO, px(-(top as f32) * mirror.line.get()))
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        let mirror = &self.0;
        let line = mirror.line.get();
        if line <= 0. {
            return;
        }
        let top = (-f32::from(offset.y) / line).round().max(0.);
        // The top line is a count of lines: whole, and never above the history's length.
        let top = (top as u64).min(mirror.scrollback.get());
        mirror.wanted.set(Some(mirror.scrollback.get() - top));
    }

    fn content_size(&self) -> Size<Pixels> {
        let mirror = &self.0;
        // The history above the room the screen is shown in: at its farthest, the oldest line stands at the top.
        let bounds = mirror.bounds.get();
        size(
            bounds.size.width,
            bounds.size.height + px(mirror.scrollback.get() as f32 * mirror.line.get()),
        )
    }
}

/// The text of `cells`, its trailing blanks left out.
fn text_of(cells: &[TermCell]) -> String {
    let mut text = String::new();
    for cell in cells.iter().filter(|cell| cell.width != CellWidth::Spacer) {
        text.push(cell.ch);
        text.extend(cell.combining);
    }
    text.truncate(text.trim_end().len());
    text
}

/// A mouse button as a program is told of it.
fn button_of(button: MouseButton) -> Option<TermButton> {
    match button {
        MouseButton::Left => Some(TermButton::Left),
        MouseButton::Middle => Some(TermButton::Middle),
        MouseButton::Right => Some(TermButton::Right),
        MouseButton::Navigate(_) => None,
    }
}

impl TerminalScreen {
    /// The row and column under `position`; `clamped` to the screen when it lies outside, else none. The second
    /// half of a wide character is its first.
    fn cell_at(&self, position: Point<Pixels>, clamped: bool) -> Option<(u16, u16)> {
        let geometry = self.geometry?;
        if geometry.rows == 0 || geometry.cols == 0 {
            return None;
        }
        let x = f32::from(position.x - geometry.origin.x) / f32::from(geometry.cell.width);
        let y = f32::from(position.y - geometry.origin.y) / f32::from(geometry.cell.height);
        let inside =
            x >= 0. && y >= 0. && x < f32::from(geometry.cols) && y < f32::from(geometry.rows);
        if !inside && !clamped {
            return None;
        }
        // Clamped into the screen, so the casts keep whole cells.
        let row = y.floor().clamp(0., f32::from(geometry.rows - 1)) as u16;
        let mut col = x.floor().clamp(0., f32::from(geometry.cols - 1)) as u16;
        let line = self.shown_lines().start + i64::from(row);
        let spacer = self
            .line(line)
            .and_then(|cells| cells.get(usize::from(col)))
            .is_some_and(|cell| cell.width == CellWidth::Spacer);
        if spacer && col > 0 {
            col -= 1;
        }
        Some((row, col))
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // What opens is what was marked: the cell under the pointer, not the nearest one past the text's edge.
        if event.button == MouseButton::Left
            && event.modifiers.secondary(cx)
            && let Some((row, col)) = self.cell_at(event.position, false)
            && let Some((_, target)) = self.target_under(
                self.shown_lines().start + i64::from(row),
                col,
                self.plain_opens(event.modifiers),
            )
        {
            self.tell(target, window, cx);
            return;
        }
        let Some((row, col)) = self.cell_at(event.position, true) else {
            return;
        };
        let line = self.shown_lines().start + i64::from(row);
        if self.mouse != MouseMode::Off && !event.modifiers.shift {
            if let Some(button) = button_of(event.button) {
                self.reporting = true;
                self.last_reported = Some((row, col));
                self.tell(
                    TermInput::Mouse {
                        kind: MouseKind::Press,
                        button: Some(button),
                        row,
                        col,
                        modifiers: event.modifiers,
                    },
                    window,
                    cx,
                );
            }
            return;
        }
        if event.button != MouseButton::Left {
            return;
        }
        let unit = match event.click_count {
            0 | 1 => Unit::Cell,
            2 => Unit::Word,
            _ => Unit::Line,
        };
        let spot = Spot { line, col };
        self.selection = Some(Selection {
            anchor: spot,
            head: spot,
            unit,
        });
        self.choosing = true;
        cx.notify();
    }

    /// A button came up, wherever the pointer is: a drag ends, a click chooses nothing, the program hears the
    /// release of a press it heard.
    fn lifted(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.choosing {
            self.choosing = false;
            if self.selection.is_some_and(|selection| selection.is_click()) {
                self.selection = None;
            }
            cx.notify();
        }
        if !self.reporting {
            return;
        }
        self.reporting = false;
        let (row, col) = self.cell_at(event.position, true).unwrap_or_default();
        self.tell(
            TermInput::Mouse {
                kind: MouseKind::Release,
                button: button_of(event.button),
                row,
                col,
                modifiers: event.modifiers,
            },
            window,
            cx,
        );
    }

    /// The pointer moved, `over` the terminal or not: a link under it shows, a drag chooses on — scrolling the
    /// history when it goes past the top or the bottom —, and the program hears what it wants to.
    fn moved(
        &mut self,
        event: &MouseMoveEvent,
        over: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inside = self.cell_at(event.position, false).filter(|_| over);
        let start = self.shown_lines().start;
        let hovered = inside
            .and_then(|(row, col)| {
                self.line(start + i64::from(row))?
                    .get(usize::from(col))
                    .map(|cell| cell.link)
            })
            .unwrap_or(0);
        if hovered != self.hovered_link {
            self.hovered_link = hovered;
            cx.notify();
        }
        self.pointer = over.then_some(event.position);
        self.held = event.modifiers;
        if self.point(cx) {
            cx.notify();
        }
        if self.choosing && event.pressed_button == Some(MouseButton::Left) {
            if let Some(geometry) = self.geometry {
                let bottom = geometry.origin.y + geometry.cell.height * f32::from(geometry.rows);
                if event.position.y < geometry.origin.y {
                    self.scroll_by(1);
                } else if event.position.y >= bottom {
                    self.scroll_by(-1);
                }
                if self.point(cx) {
                    cx.notify();
                }
            }
            let start = self.shown_lines().start;
            if let (Some(selection), Some((row, col))) =
                (self.selection, self.cell_at(event.position, true))
            {
                let head = Spot {
                    line: start + i64::from(row),
                    col,
                };
                if head != selection.head {
                    self.selection = Some(Selection { head, ..selection });
                    cx.notify();
                }
            }
            return;
        }
        let wanted = match self.mouse {
            MouseMode::Off | MouseMode::Clicks => false,
            MouseMode::Drags => self.reporting && event.pressed_button.is_some(),
            MouseMode::Motion => true,
        };
        // A drag the program heard begin goes on past the edge, at the nearest cell.
        let at = if self.reporting {
            self.cell_at(event.position, true)
        } else {
            inside
        };
        if let Some(at) = at.filter(|at| wanted && self.last_reported != Some(*at)) {
            self.last_reported = Some(at);
            self.tell(
                TermInput::Mouse {
                    kind: MouseKind::Move,
                    button: event.pressed_button.and_then(button_of),
                    row: at.0,
                    col: at.1,
                    modifiers: event.modifiers,
                },
                window,
                cx,
            );
        }
    }

    /// Whether a click with `modifiers` held may open what the plain text holds. A program that reads the mouse
    /// hears Ctrl — the gesture outside macOS, an editor's jump to a tag —, never ⌘: with Ctrl the click is its own,
    /// and only a link it marked opens.
    fn plain_opens(&self, modifiers: Modifiers) -> bool {
        self.mouse == MouseMode::Off || !modifiers.control
    }

    /// What a ⌘-click on `col` of `line` opens: a link the program marked, or — where `plain` — an address or a path
    /// in the plain text, with the cells it stands on, from the first to the last; a marked link shows already.
    fn target_under(
        &self,
        line: i64,
        col: u16,
        plain: bool,
    ) -> Option<(Option<(Spot, Spot)>, TermInput)> {
        let marked = self
            .line(line)
            .and_then(|cells| cells.get(usize::from(col)))
            .and_then(|cell| self.link(cell.link))
            .filter(|url| openable(url));
        if let Some(url) = marked {
            return Some((None, TermInput::OpenLink(url.clone())));
        }
        if !plain {
            return None;
        }
        let (text, spots, index) = line_at(Spot { line, col }, |at| self.line(at))?;
        let found = target_at(&text, index)?;
        let span = (spots[found.span.start], spots[found.span.end - 1]);
        // Found in the text without its combining marks; told as the cells spell it, marks and all (`ö` as a file
        // system may write it: `o` and U+0308).
        let spelled = |chars: usize| -> SharedString {
            spots[found.span.start..found.span.start + chars]
                .iter()
                .filter_map(|spot| self.line(spot.line)?.get(usize::from(spot.col)))
                .flat_map(|cell| std::iter::once(cell.ch).chain(cell.combining))
                .collect::<String>()
                .into()
        };
        let target = match found.target {
            Target::Link(url) => TermInput::OpenLink(spelled(url.chars().count())),
            Target::Path { path, line, column } => TermInput::OpenPath {
                path: spelled(path.chars().count()),
                line,
                column,
            },
        };
        Some((Some(span), target))
    }

    /// Marks what a ⌘-click at the pointer would open, while ⌘ is held over the terminal: its plain text underlined,
    /// the pointer a hand. Asked again whenever the pointer, the modifiers, the text or the view move; whether the
    /// mark changed, so the caller draws anew.
    pub(crate) fn point(&mut self, cx: &App) -> bool {
        let plain = self.plain_opens(self.held);
        let under = self
            .pointer
            .filter(|_| self.held.secondary(cx))
            .and_then(|position| self.cell_at(position, false))
            .and_then(|(row, col)| {
                self.target_under(self.shown_lines().start + i64::from(row), col, plain)
            });
        let pointed = under.as_ref().and_then(|(span, _)| *span);
        let pointing = under.is_some();
        let changed = pointed != self.pointed || pointing != self.pointing;
        self.pointed = pointed;
        self.pointing = pointing;
        changed
    }

    /// Takes a turn of the wheel; whether it was the terminal's.
    fn wheel(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(geometry) = self.geometry else {
            return false;
        };
        let line = f32::from(geometry.cell.height);
        let delta = f32::from(event.delta.pixel_delta(geometry.cell.height).y);
        let (lines, rest) = wheel_lines(self.wheel_rest, delta, line);
        self.wheel_rest = rest;
        if self.alt_screen || self.mouse != MouseMode::Off {
            if lines != 0 {
                let (row, col) = self.cell_at(event.position, true).unwrap_or_default();
                self.tell(
                    TermInput::Wheel {
                        lines,
                        row,
                        col,
                        modifiers: event.modifiers,
                    },
                    window,
                    cx,
                );
            }
            return true;
        }
        if self.scrollback == 0 {
            return false;
        }
        if lines != 0 {
            self.scroll_by(i64::from(lines));
            self.point(cx);
            cx.notify();
        }
        true
    }

    /// What a screen reader reads: the lines shown, and the cursor's line on its own.
    fn spoken(&self) -> (String, String) {
        let shown = self
            .shown_lines()
            .map(|line| self.line(line).map(text_of).unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n");
        let cursor = self
            .rows
            .get(usize::from(self.cursor.row))
            .map(|cells| text_of(cells))
            .unwrap_or_default();
        (shown, cursor)
    }

    /// Keeps the cursor blinking while it may, and still while it may not.
    fn keep_blinking(&mut self, may: bool, cx: &mut Context<Self>) {
        if !may {
            self.blink = None;
            self.blink_on = true;
            return;
        }
        if self.blink.is_none() {
            self.blink = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(BLINK).await;
                    let toggled = this.update(cx, |screen, cx| {
                        screen.blink_on = !screen.blink_on;
                        cx.notify();
                    });
                    if toggled.is_err() {
                        break;
                    }
                }
            }));
        }
    }
}

/// How a terminal is drawn this frame.
struct Drawing {
    palette: TermPalette,
    faces: Faces,
    cell: Size<Pixels>,
    reduce_motion: bool,
}

impl Drawing {
    /// Lays out and tells: where the cells are, how many fit, the focus, the history wanted.
    fn prepaint(
        &self,
        screen: &mut TerminalScreen,
        bounds: Bounds<Pixels>,
        on_history: Option<OnHistory>,
        window: &mut Window,
        cx: &mut Context<TerminalScreen>,
    ) {
        let fit = |room: Pixels, step: Pixels| {
            let count = (f32::from(room) / f32::from(step)).floor().max(0.);
            // A screen is never more than a few hundred cells across.
            count.min(f32::from(u16::MAX)) as u16
        };
        let (rows, cols) = (
            fit(bounds.size.height, self.cell.height),
            fit(bounds.size.width, self.cell.width),
        );
        screen.geometry = Some(Geometry {
            origin: bounds.origin,
            cell: self.cell,
            rows,
            cols,
        });
        let mirror = &screen.mirror;
        mirror.bounds.set(bounds);
        mirror.line.set(f32::from(self.cell.height));
        mirror.scrollback.set(screen.scrollback);
        mirror.rows.set(screen.rows.len() as u64);
        mirror.scrolled.set(screen.scrolled);
        if rows > 0 && cols > 0 && screen.told_size != Some((rows, cols)) {
            screen.told_size = Some((rows, cols));
            screen.tell(TermInput::Resize { rows, cols }, window, cx);
        }
        // A terminal in a window gone to the back has no focus for its program either.
        let focused = screen.focus.is_focused(window) && window.is_window_active();
        if focused != screen.told_focus {
            screen.told_focus = focused;
            if !focused {
                // A composition left open would keep every key from the program.
                screen.marked = None;
            }
            screen.tell(TermInput::Focus(focused), window, cx);
        }
        if let Some(on_history) = on_history
            && let Some(ask) = screen.next_ask()
        {
            window.defer(cx, move |window, cx| on_history(ask, window, cx));
        }
    }

    fn paint(
        &self,
        screen: &mut TerminalScreen,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<TerminalScreen>,
    ) {
        let Some(geometry) = screen.geometry else {
            return;
        };
        let with = PaintedWith {
            palette: self.palette,
            faces: self.faces.clone(),
            hovered: screen.hovered_link,
            pointed: screen.pointed,
        };
        if screen.painted_with.as_ref() != Some(&with) {
            screen.painted.clear();
            screen.painted_with = Some(with);
        }
        screen.painted.resize(screen.rows.len(), None);
        let span = screen
            .selection
            .filter(|selection| !selection.is_click())
            .map(|selection| selection.span(|line| screen.line(line)));
        let cell = self.cell;
        for (at, line) in screen
            .shown_lines()
            .enumerate()
            .take(usize::from(geometry.rows))
        {
            let origin = point(bounds.origin.x, bounds.origin.y + cell.height * at as f32);
            let pointed = pointed_cols(screen.pointed, line);
            let row = match usize::try_from(line) {
                Ok(index) => {
                    let version = screen.versions.get(index).copied().unwrap_or_default();
                    match &screen.painted[index] {
                        Some((drawn, row)) if *drawn == version => row.clone(),
                        _ => {
                            let row = Rc::new(self.row(
                                &screen.rows[index],
                                screen.hovered_link,
                                pointed,
                                window,
                            ));
                            screen.painted[index] = Some((version, row.clone()));
                            row
                        }
                    }
                }
                Err(_) => match screen.line(line) {
                    Some(cells) => Rc::new(self.row(cells, screen.hovered_link, pointed, window)),
                    None => continue,
                },
            };
            paint_row(&row, origin, cell, window, cx);
            if let Some((first, mut last)) = span.and_then(|(start, end)| {
                chosen_cols(
                    (start.line, start.col),
                    (end.line, end.col),
                    line,
                    geometry.cols,
                )
            }) {
                // A wide character chosen is washed whole, as it is copied whole.
                let wide_end = screen
                    .line(line)
                    .and_then(|cells| cells.get(usize::from(last)))
                    .is_some_and(|cell| cell.width == CellWidth::Wide);
                if wide_end && last + 1 < geometry.cols {
                    last += 1;
                }
                window.paint_quad(fill(
                    cells_at(origin, cell, first, last - first + 1),
                    self.palette.selection,
                ));
            }
        }
        self.paint_cursor(screen, bounds, window, cx);
        if let Some(rang) = screen.bell_at {
            let since = rang.elapsed();
            if since < BELL_FLASH && !self.reduce_motion {
                let left = 1. - since.as_secs_f32() / BELL_FLASH.as_secs_f32();
                window.paint_quad(fill(
                    bounds,
                    self.palette.foreground.opacity(BELL_WASH * left),
                ));
                window.request_animation_frame();
            } else {
                screen.bell_at = None;
            }
        }
    }

    fn row(
        &self,
        cells: &[TermCell],
        hovered: u32,
        pointed: Option<(u16, u16)>,
        window: &mut Window,
    ) -> draw::Row {
        row_of(cells, &self.palette, hovered, pointed, &self.faces, window)
    }

    /// The cursor, where the screen is shown and the cursor is: the shape the program asked for while focused, an
    /// outline without the focus; and what an input method is composing, at its place.
    fn paint_cursor(
        &self,
        screen: &TerminalScreen,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<TerminalScreen>,
    ) {
        let mut cursor = screen.cursor;
        let Some(geometry) = screen.geometry else {
            return;
        };
        // Only where the screen is shown: not while the history is, and not past the rows given or the room.
        let shown_rows = geometry
            .rows
            .min(u16::try_from(screen.rows.len()).unwrap_or(u16::MAX));
        if screen.scrolled > 0 || cursor.row >= shown_rows || cursor.col >= geometry.cols {
            return;
        }
        // On the second half of a wide character the cursor stands on the character.
        let on_spacer = screen
            .rows
            .get(usize::from(cursor.row))
            .and_then(|cells| cells.get(usize::from(cursor.col)))
            .is_some_and(|cell| cell.width == CellWidth::Spacer);
        if on_spacer && cursor.col > 0 {
            cursor.col -= 1;
        }
        let cell = self.cell;
        let origin = point(
            bounds.origin.x,
            bounds.origin.y + cell.height * f32::from(cursor.row),
        );
        let under = screen
            .rows
            .get(usize::from(cursor.row))
            .and_then(|cells| cells.get(usize::from(cursor.col)))
            .copied()
            .unwrap_or_default();
        let ground = self.palette.background;
        if let Some(marked) = &screen.marked {
            let run = TextRun {
                len: marked.len(),
                font: self.faces.text.clone(),
                color: self.palette.foreground,
                background_color: None,
                underline: Some(UnderlineStyle {
                    thickness: px(draw::DECORATION),
                    color: None,
                    wavy: false,
                }),
                strikethrough: None,
            };
            let shaped = window.text_system().shape_line(
                SharedString::from(marked.clone()),
                self.faces.text_size,
                &[run],
                None,
            );
            let at = point(origin.x + cell.width * f32::from(cursor.col), origin.y);
            window.paint_quad(fill(
                Bounds::new(at, size(shaped.width, cell.height)),
                ground,
            ));
            let _ = shaped.paint(at, cell.height, TextAlign::Left, None, window, cx);
            return;
        }
        if !cursor.visible || !screen.blink_on {
            return;
        }
        let cols = if under.width == CellWidth::Wide { 2 } else { 1 };
        let place = cells_at(origin, cell, cursor.col, cols);
        let colour = self.palette.cursor;
        let focused = screen.focus.is_focused(window) && window.is_window_active();
        if !focused && cursor.shape == CursorShape::Block {
            window.paint_quad(outline(place, colour, BorderStyle::Solid));
            return;
        }
        // A line of a cursor keeps its shape without the focus, only quieter.
        let colour = if focused {
            colour
        } else {
            colour.opacity(RESTING_CURSOR)
        };
        match cursor.shape {
            CursorShape::Underline => {
                let line = Bounds::new(
                    point(place.left(), place.bottom() - px(CURSOR_LINE)),
                    size(place.size.width, px(CURSOR_LINE)),
                );
                window.paint_quad(fill(line, colour));
            }
            CursorShape::Bar => {
                window.paint_quad(fill(
                    Bounds::new(place.origin, size(px(CURSOR_LINE), place.size.height)),
                    colour,
                ));
            }
            CursorShape::Block => {
                window.paint_quad(fill(place, colour));
                // The character under the block, as if cut out of it.
                let shown = TermCell {
                    fg: TermColor::Default,
                    bg: TermColor::Default,
                    inverse: false,
                    dim: false,
                    ..under
                };
                let on_cursor = TermPalette {
                    foreground: letter_on(colour, ground),
                    ..self.palette
                };
                let row = row_of(&[shown], &on_cursor, 0, None, &self.faces, window);
                paint_row(&row, point(place.left(), origin.y), cell, window, cx);
            }
        }
    }
}

impl RenderOnce for TerminalView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        input::bind_keys(cx);
        let keyed = self.screen.clone();
        intercept_keys(
            (self.id.clone(), "keys"),
            window,
            cx,
            move |keystroke, window, cx| input::give_key(&keyed, keystroke, window, cx),
        );
        let palette = self.palette.unwrap_or_else(|| TermPalette::of(cx));
        let look = Palette::of(cx);
        let ground = (!self.flat).then_some(palette.background);
        // What is inverted, composed or under the cursor is drawn in the ground's colour: as it is seen, opaque.
        let palette = TermPalette {
            background: look.solid_ground(ground, cx),
            ..palette
        };
        let font = font(cx.theme().mono_font_family.clone());
        let font_size = self
            .font_size
            .unwrap_or_else(|| rems(TEXT_SIZE).to_pixels(window.rem_size()));
        let font_id = window.text_system().resolve_font(&font);
        let width = window
            .text_system()
            .advance(font_id, font_size, 'M')
            .map_or(font_size * ADVANCE_GUESS, |advance| advance.width);
        let symbols = gpui_kit::font(SYMBOLS);
        let symbols_id = window.text_system().resolve_font(&symbols);
        // An app's own typeface may be wider or narrower than the symbols': they are drawn as wide as its cell.
        let symbols_size = window
            .text_system()
            .advance(symbols_id, font_size, 'M')
            .ok()
            .filter(|advance| advance.width > px(0.))
            .map_or(font_size, |advance| font_size * (width / advance.width));
        let drawing = Rc::new(Drawing {
            palette,
            faces: Faces {
                text: font,
                text_size: font_size,
                symbols,
                symbols_size,
            },
            cell: size(width, (font_size * LINE_HEIGHT).round()),
            reduce_motion: cx.reduce_motion(),
        });
        let screen = self.screen.clone();
        let (focus, focused, scrollable, mirror, spoken, pointing) =
            screen.update(cx, |state, cx| {
                state.wiring = Some(Wiring {
                    on_input: self.on_input.clone(),
                    takes_key: self.takes_key.clone(),
                });
                if let Some(wanted) = state.mirror.wanted.take().filter(|_| !state.alt_screen) {
                    state.scroll_to(wanted);
                }
                // ⌘ let go in another window is not heard here: a window at the back marks nothing.
                if !window.is_window_active() {
                    state.held = Modifiers::default();
                }
                // Drawn now: what the mark is matters, not whether it changed.
                state.point(cx);
                let focused = state.focus.is_focused(window) && window.is_window_active();
                let cursor = state.cursor;
                let may_blink = focused
                    && cursor.blinking
                    && cursor.visible
                    && !drawing.reduce_motion
                    && state.scrolled == 0;
                state.keep_blinking(may_blink, cx);
                (
                    state.focus.clone(),
                    focused,
                    state.scrollback > 0 && !state.alt_screen,
                    state.mirror.clone(),
                    state.spoken(),
                    state.pointing,
                )
            });
        let on_history = self.on_history.clone();
        let (prepaint_screen, paint_screen) = (screen.clone(), screen.clone());
        let (prepaint_drawing, paint_drawing) = (drawing.clone(), drawing);
        let input_focus = focus.clone();
        let cells = canvas(
            move |bounds, window, cx| {
                prepaint_screen.update(cx, |screen, cx| {
                    prepaint_drawing.prepaint(screen, bounds, on_history, window, cx);
                });
                window.insert_hitbox(bounds, HitboxBehavior::Normal)
            },
            move |bounds, hitbox, window, cx| {
                // A drag goes on, and a button comes up, outside the terminal as well: listened to in the window.
                let (moving, lifting) = (paint_screen.clone(), paint_screen.clone());
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble {
                        let over = hitbox.is_hovered(window);
                        moving.update(cx, |screen, cx| screen.moved(event, over, window, cx));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble {
                        lifting.update(cx, |screen, cx| screen.lifted(event, window, cx));
                    }
                });
                paint_screen.update(cx, |screen, cx| {
                    paint_drawing.paint(screen, bounds, window, cx)
                });
                window.handle_input(
                    &input_focus,
                    ElementInputHandler::new(bounds, paint_screen.clone()),
                    cx,
                );
            },
        )
        .size_full();
        let (down, other_down, wheel, copy, paste, held) = (
            screen.clone(),
            screen.clone(),
            screen.clone(),
            screen.clone(),
            screen.clone(),
            screen,
        );
        let down_focus = focus.clone();
        let other_focus = focus.clone();
        div()
            .id(self.id.clone())
            .key_context(CONTEXT)
            .track_focus(&focus.tab_stop(true))
            .role(Role::Terminal)
            .aria_label(self.name)
            .aria_value(spoken.0)
            .aria_description(spoken.1)
            .relative()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(CORNER))
            .when_some(ground, |terminal, ground| terminal.bg(ground))
            .p(px(PAD))
            .cursor(if pointing {
                CursorStyle::PointingHand
            } else {
                CursorStyle::IBeam
            })
            .keyed_ring(focused, window, cx)
            .on_action(move |_: &CopyChosen, _, cx| copy.update(cx, |screen, cx| screen.copy(cx)))
            .on_action(move |_: &PasteText, window, cx| {
                paste.update(cx, |screen, cx| screen.paste_clipboard(window, cx));
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                hold_still(cx);
                cx.stop_propagation();
                window.focus(&down_focus, cx);
                down.update(cx, |screen, cx| screen.press(event, window, cx));
            })
            .on_any_mouse_down(move |event, window, cx| {
                if matches!(event.button, MouseButton::Left | MouseButton::Navigate(_)) {
                    return;
                }
                hold_still(cx);
                cx.stop_propagation();
                window.focus(&other_focus, cx);
                other_down.update(cx, |screen, cx| screen.press(event, window, cx));
            })
            // Heard while the terminal has the focus; elsewhere ⌘ marks once the pointer moves.
            .on_modifiers_changed(move |event, _, cx| {
                held.update(cx, |screen, cx| {
                    screen.held = event.modifiers;
                    if screen.point(cx) {
                        cx.notify();
                    }
                });
            })
            .on_scroll(move |event, window, cx| {
                if wheel.update(cx, |screen, cx| screen.wheel(event, window, cx)) {
                    cx.stop_propagation();
                }
            })
            .child(cells)
            .when(scrollable, |this| {
                this.child(
                    dressed(Scrollbar::vertical(&Back(mirror)), &look).id((self.id, "history")),
                )
            })
    }
}
