//! An editor's surface: the rows of a document, drawn and listened to. The app keeps the editor itself — the
//! document, its layout and wrapping, what a key does, where the view stands — and gives the screen what is in view
//! ([`EditorScreen::show`]); the part draws the rows with their words' kinds, the gutter's numbers, the cursors and
//! the marks (a selection, matches, diagnostics waved under), and tells the app the keys (it says whether it took
//! one), the text typed and composed, the mouse, the wheel, the scrollbar dragged, its size in rows and cells, and
//! its focus. It never changes text itself.
//!
//! What the app lays over the text — a completion's list, a search's bar — is placed at a cell
//! ([`EditorView::overlay`], [`EditorScreen::cell_bounds`]).
//!
//! Feature `editor`.

mod draw;
mod input;
mod model;
#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::{Scrollbar, ScrollbarHandle};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

pub use model::{
    CursorShape, EditorCursor, EditorFrame, EditorMark, EditorMetrics, EditorMouse, EditorRow,
    EditorScreen, EditorText, ImeContext, MarkKind, MouseKind, Stretch,
};

use self::draw::{Look, char_at, look_of, paint_row, paint_wave, row_of};
use self::model::{
    Geometry, Mirror, OnFocus, OnGutter, OnKey, OnMouse, OnResize, OnScroll, OnScrollTo, OnText,
    Wiring,
};
use super::intercept::intercept_keys;
use super::space::dressed;
use crate::ring::KeyedRing as _;
use crate::shell::{Palette, hold_still};

/// The text's size, of the root's: as the code view's.
const TEXT_SIZE: f32 = 0.875;
/// A row's height, of the text's size.
const LINE_HEIGHT: f32 = 1.5;
/// A cell's width where the font cannot be measured, of the text's size.
const ADVANCE_GUESS: f32 = 0.6;
/// The room round the rows inside the well, px.
const PAD: f32 = 8.;
/// The room between the gutter's numbers and the text, px.
const GUTTER_GAP: f32 = 16.;
/// The room kept free at the right for the scrollbar, px.
const BAR_ROOM: f32 = 12.;
/// The well's corner, px.
const CORNER: f32 = 8.;
/// How thick a cursor drawn as a line is, and its frame without the focus, px.
const CURSOR_LINE: f32 = 2.;
/// How strongly the cursor's line is tinted, of the ink.
const CURRENT_LINE: f32 = 0.05;
/// How long a cursor shows, and how long it is gone, while it blinks.
const BLINK: Duration = Duration::from_millis(530);
/// How often a drag held still outside the text is told again, so the view scrolls on.
const DRAG_REPEAT: Duration = Duration::from_millis(50);

/// An editor's surface: the part of [`EditorScreen`].
#[derive(IntoElement)]
pub struct EditorView {
    id: ElementId,
    name: SharedString,
    screen: Entity<EditorScreen>,
    font_family: Option<SharedString>,
    font_size: Option<Pixels>,
    font_weight: FontWeight,
    line_height: f32,
    ligatures: bool,
    current_line: bool,
    overlays: Vec<(usize, u32, AnyElement)>,
    wiring: Wiring,
}

impl EditorView {
    /// The editor showing `screen`, called `name` (its file's) for a screen reader.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        screen: &Entity<EditorScreen>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            screen: screen.clone(),
            font_family: None,
            font_size: None,
            font_weight: FontWeight::NORMAL,
            line_height: LINE_HEIGHT,
            ligatures: true,
            current_line: true,
            overlays: Vec::new(),
            wiring: Wiring::default(),
        }
    }

    /// Sets the text in `family` — one the app loaded, or one the system has — instead of the look's monospaced
    /// one.
    pub fn font_family(mut self, family: impl Into<SharedString>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// Sets the text at `size` instead of the code view's.
    pub fn font_size(mut self, size: Pixels) -> Self {
        self.font_size = Some(size);
        self
    }

    /// Sets the text's plain weight.
    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight = weight;
        self
    }

    /// Sets a row's height, of the text's size.
    pub fn line_height(mut self, factor: f32) -> Self {
        self.line_height = factor;
        self
    }

    /// Whether the font may join characters (`=>`, `!=`): on unless said otherwise.
    pub fn ligatures(mut self, on: bool) -> Self {
        self.ligatures = on;
        self
    }

    /// Whether the cursor's line is tinted: on unless said otherwise.
    pub fn current_line(mut self, on: bool) -> Self {
        self.current_line = on;
        self
    }

    /// Lays `element` over the text below cell `cell` of row `row` — above it where there is no room below; not at
    /// all while the row is out of view.
    pub fn overlay(mut self, row: usize, cell: u32, element: impl IntoElement) -> Self {
        self.overlays.push((row, cell, element.into_any_element()));
        self
    }

    /// Offers the app every key pressed while the editor has the focus, before the window's bindings: `true` takes
    /// it. A key not taken goes on — to the input method and as text, or to the app's bindings. Not while an input
    /// method composes.
    pub fn on_key(
        mut self,
        on_key: impl Fn(&Keystroke, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.wiring.on_key = Some(Rc::new(on_key) as OnKey);
        self
    }

    /// Tells the app text typed, or finished by an input method.
    pub fn on_text(
        mut self,
        on_text: impl Fn(&EditorText, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.wiring.on_text = Some(Rc::new(on_text) as OnText);
        self
    }

    /// Tells the app what the mouse does over the text, and a drag from it wherever it goes.
    pub fn on_mouse(
        mut self,
        on_mouse: impl Fn(&EditorMouse, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.wiring.on_mouse = Some(Rc::new(on_mouse) as OnMouse);
        self
    }

    /// Tells the app a click in the gutter: the row, the button, the keys held.
    pub fn on_gutter(
        mut self,
        on_gutter: impl Fn(usize, MouseButton, Modifiers, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.wiring.on_gutter = Some(Rc::new(on_gutter) as OnGutter);
        self
    }

    /// Tells the app a turn of the wheel or a swipe, px, and whether it is precise (a trackpad's): the app moves the
    /// view and gives a new frame.
    pub fn on_scroll(
        mut self,
        on_scroll: impl Fn(Point<Pixels>, bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.wiring.on_scroll = Some(Rc::new(on_scroll) as OnScroll);
        self
    }

    /// Tells the app the row the scrollbar was dragged to, with its fraction.
    pub fn on_scroll_to(
        mut self,
        on_scroll_to: impl Fn(f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.wiring.on_scroll_to = Some(Rc::new(on_scroll_to) as OnScrollTo);
        self
    }

    /// Tells the app how large the editor is whenever that or its font changes.
    pub fn on_resize(
        mut self,
        on_resize: impl Fn(&EditorMetrics, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.wiring.on_resize = Some(Rc::new(on_resize) as OnResize);
        self
    }

    /// Tells the app when the editor takes the focus and loses it — with its window going to the back as well.
    pub fn on_focus(mut self, on_focus: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.wiring.on_focus = Some(Rc::new(on_focus) as OnFocus);
        self
    }
}

/// The scrollbar's hold on an editor's rows.
#[derive(Clone)]
struct Rows(Rc<Mirror>);

impl ScrollbarHandle for Rows {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.0.bounds.get()
    }

    fn offset(&self) -> Point<Pixels> {
        point(Pixels::ZERO, px(-self.0.top.get()))
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        let mirror = &self.0;
        let height = mirror.row_height.get();
        if height <= 0. {
            return;
        }
        let top = (-f32::from(offset.y)).max(0.);
        mirror.top.set(top);
        mirror.wanted.set(Some(top / height));
    }

    fn content_size(&self) -> Size<Pixels> {
        let mirror = &self.0;
        // A document's rows are never so many that their height loses a row as a float.
        let rows = mirror.total_rows.get() as f32;
        size(
            mirror.bounds.get().size.width,
            px(rows * mirror.row_height.get()).max(mirror.bounds.get().size.height),
        )
    }
}

/// How an editor is drawn this frame.
struct Drawing {
    palette: Palette,
    font: Font,
    font_size: Pixels,
    cell: Size<Pixels>,
    current_line: bool,
}

impl Drawing {
    /// Where the gutter ends and the text starts, from the room's left.
    fn gutter_width(&self, frame: &EditorFrame) -> Pixels {
        if frame.gutter_cells == 0 {
            return Pixels::ZERO;
        }
        (self.cell.width * f32::from(frame.gutter_cells) + px(GUTTER_GAP)).round()
    }

    /// Lays out and tells: where the rows are, how many fit, the focus.
    fn prepaint(
        &self,
        screen: &mut EditorScreen,
        inner: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<EditorScreen>,
    ) {
        let text_left = inner.left() + self.gutter_width(&screen.frame);
        screen.geometry = Some(Geometry {
            inner,
            text_left,
            cell: self.cell,
        });
        let height = f32::from(self.cell.height).max(1.);
        let mirror = &screen.mirror;
        mirror.bounds.set(inner);
        mirror.row_height.set(height);
        mirror.total_rows.set(screen.frame.total_rows);
        // A document's rows are never so many that their height loses a pixel that matters.
        mirror
            .top
            .set(screen.frame.first_row as f32 * height + f32::from(screen.frame.offset));
        let rows_in = f32::from(inner.size.height) / height;
        let across = f32::from(inner.right() - text_left - px(BAR_ROOM))
            / f32::from(self.cell.width).max(1.);
        // Counts of rows and cells on a screen: far inside what the casts keep.
        let metrics = EditorMetrics {
            rows: rows_in.floor().max(0.) as usize,
            shown: rows_in.ceil().max(0.) as usize + 1,
            cells: across.floor().max(0.) as u32,
            cell_width: self.cell.width,
            row_height: self.cell.height,
        };
        if metrics.rows > 0 && screen.told_metrics != Some(metrics) {
            screen.told_metrics = Some(metrics);
            if let Some(on_resize) = screen.wiring.on_resize.clone() {
                window.defer(cx, move |window, cx| on_resize(&metrics, window, cx));
            }
        }
        // An editor in a window gone to the back has no focus either.
        let focused = screen.focus.is_focused(window) && window.is_window_active();
        if focused != screen.told_focus {
            screen.told_focus = focused;
            if !focused {
                // A composition left open would keep every key from the app: it is taken as it stands. A drag
                // held while the window went to the back ends.
                screen.finish_composing(window, cx);
                screen.let_go();
            }
            if let Some(on_focus) = screen.wiring.on_focus.clone() {
                window.defer(cx, move |window, cx| on_focus(focused, window, cx));
            }
        }
    }

    fn paint(&self, screen: &EditorScreen, window: &mut Window, cx: &mut App) {
        let Some(geometry) = screen.geometry else {
            return;
        };
        let frame = &screen.frame;
        let palette = &self.palette;
        let inner = geometry.inner;
        window.with_content_mask(Some(ContentMask { bounds: inner }), |window| {
            // The cursor's line, tinted under everything else.
            if self.current_line {
                for (at, row) in frame.rows.iter().enumerate() {
                    if let Some(top) = geometry
                        .row_top(frame, frame.first_row + at)
                        .filter(|_| row.current)
                    {
                        window.paint_quad(fill(
                            Bounds::new(
                                point(inner.left(), top),
                                size(inner.size.width, self.cell.height),
                            ),
                            palette.ink.opacity(CURRENT_LINE),
                        ));
                    }
                }
            }
            let mut waves = Vec::new();
            for mark in frame.marks.iter() {
                let cells = mark.to_cell.saturating_sub(mark.from_cell);
                // Cut to the room: a mark may reach far past it (a diagnostic to the end of a long line).
                let Some(bounds) = geometry
                    .cells(frame, mark.row, mark.from_cell, cells)
                    .filter(|_| cells > 0)
                    .map(|bounds| bounds.intersect(&inner))
                    .filter(|bounds| bounds.size.width > Pixels::ZERO)
                else {
                    continue;
                };
                match look_of(mark.kind, palette) {
                    Look::Ground(colour) => window.paint_quad(fill(bounds, colour)),
                    Look::Frame(colour) => {
                        window.paint_quad(outline(bounds, colour, BorderStyle::Solid))
                    }
                    Look::Wave(colour) => waves.push((bounds, colour)),
                }
            }
            for (at, row) in frame.rows.iter().enumerate() {
                let Some(top) = geometry.row_top(frame, frame.first_row + at) else {
                    continue;
                };
                if top >= inner.bottom() {
                    break;
                }
                let drawn = row_of(
                    row,
                    &self.font,
                    self.font_size,
                    palette.ink,
                    palette,
                    window,
                );
                paint_row(
                    &drawn,
                    geometry.text_left,
                    top,
                    self.cell.width,
                    self.cell.height,
                    window,
                    cx,
                );
                if let Some(label) = &row.gutter {
                    self.paint_gutter(label, row.current, inner.left(), top, frame, window, cx);
                }
            }
            for (bounds, colour) in waves {
                paint_wave(bounds, colour, window);
            }
            self.paint_cursors(screen, &geometry, window, cx);
        });
    }

    /// A row's label in the gutter, right-aligned in its cells: the cursor's line firmer.
    #[allow(clippy::too_many_arguments)]
    fn paint_gutter(
        &self,
        label: &SharedString,
        current: bool,
        left: Pixels,
        top: Pixels,
        frame: &EditorFrame,
        window: &mut Window,
        cx: &mut App,
    ) {
        let colour = if current {
            self.palette.ink
        } else {
            self.palette.quiet
        };
        let run = TextRun {
            len: label.len(),
            font: self.font.clone(),
            color: colour,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window
            .text_system()
            .shape_line(label.clone(), self.font_size, &[run], None);
        let right = left + self.cell.width * f32::from(frame.gutter_cells);
        let at = point(right - shaped.width, top);
        let _ = shaped.paint(at, self.cell.height, TextAlign::Left, None, window, cx);
    }

    /// The cursors: their shape while focused and blinking on, a frame without the focus; what an input method
    /// composes at the first.
    fn paint_cursors(
        &self,
        screen: &EditorScreen,
        geometry: &Geometry,
        window: &mut Window,
        cx: &mut App,
    ) {
        let frame = &screen.frame;
        let focused = screen.focus.is_focused(window) && window.is_window_active();
        let colour = self.palette.accent;
        let ground = Hsla {
            a: 1.,
            ..self.palette.well
        };
        for (index, cursor) in frame.cursors.iter().enumerate() {
            let under = cursor
                .row
                .checked_sub(frame.first_row)
                .and_then(|at| frame.rows.get(at))
                .and_then(|row| char_at(row, cursor.cell));
            let cells = if under.as_ref().is_some_and(|(_, wide)| *wide) {
                2
            } else {
                1
            };
            let Some(place) = geometry.cells(frame, cursor.row, cursor.cell, cells) else {
                continue;
            };
            if index == 0
                && let Some(marked) = &screen.marked
            {
                self.paint_marked(&marked.text, place, ground, window, cx);
                continue;
            }
            if !focused {
                window.paint_quad(outline(place, colour, BorderStyle::Solid));
                continue;
            }
            if !screen.blink_on {
                continue;
            }
            match cursor.shape {
                CursorShape::Bar => window.paint_quad(fill(
                    Bounds::new(place.origin, size(px(CURSOR_LINE), place.size.height)),
                    colour,
                )),
                CursorShape::Underline => window.paint_quad(fill(
                    Bounds::new(
                        point(place.left(), place.bottom() - px(CURSOR_LINE)),
                        size(place.size.width, px(CURSOR_LINE)),
                    ),
                    colour,
                )),
                CursorShape::Block => {
                    window.paint_quad(fill(place, colour));
                    // The character under the block, in the ground's colour so it reads on the cursor.
                    if let Some((text, _)) = under.filter(|(text, _)| !text.trim().is_empty()) {
                        let run = TextRun {
                            len: text.len(),
                            font: self.font.clone(),
                            color: ground,
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        let shaped =
                            window
                                .text_system()
                                .shape_line(text, self.font_size, &[run], None);
                        let _ = shaped.paint(
                            place.origin,
                            self.cell.height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    }
                }
            }
        }
    }

    /// What an input method composes, underlined over the ground at `place`.
    fn paint_marked(
        &self,
        marked: &str,
        place: Bounds<Pixels>,
        ground: Hsla,
        window: &mut Window,
        cx: &mut App,
    ) {
        let run = TextRun {
            len: marked.len(),
            font: self.font.clone(),
            color: self.palette.ink,
            background_color: None,
            underline: Some(UnderlineStyle {
                thickness: px(1.),
                color: None,
                wavy: false,
            }),
            strikethrough: None,
        };
        let shaped = window.text_system().shape_line(
            SharedString::from(marked.to_owned()),
            self.font_size,
            &[run],
            None,
        );
        window.paint_quad(fill(
            Bounds::new(place.origin, size(shaped.width, self.cell.height)),
            ground,
        ));
        let _ = shaped.paint(
            place.origin,
            self.cell.height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
    }
}

impl EditorScreen {
    /// Tells the app what the mouse did.
    fn tell_mouse(&self, said: EditorMouse, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(on_mouse) = self.wiring.on_mouse.clone() {
            window.defer(cx, move |window, cx| on_mouse(&said, window, cx));
        }
    }

    /// A button went down over the editor: in the gutter a click there, else over the text.
    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(geometry) = self.geometry else {
            return;
        };
        let (row, cell) = geometry.spot(&self.frame, event.position);
        if event.position.x < geometry.text_left && self.frame.gutter_cells > 0 {
            if let Some(on_gutter) = self.wiring.on_gutter.clone() {
                let (button, modifiers) = (event.button, event.modifiers);
                window.defer(cx, move |window, cx| {
                    on_gutter(row, button, modifiers, window, cx)
                });
            }
            return;
        }
        self.pressed = Some(event.button);
        self.blink_on = true;
        let said = EditorMouse {
            kind: MouseKind::Down,
            row,
            cell,
            click_count: event.click_count,
            modifiers: event.modifiers,
            button: Some(event.button),
        };
        self.last_drag = Some(said);
        self.tell_mouse(said, window, cx);
        cx.notify();
    }

    /// A button came up, wherever the pointer is: a press over the text ends.
    fn lifted(&mut self, event: &MouseUpEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.pressed != Some(event.button) {
            return;
        }
        self.let_go();
        let Some(geometry) = self.geometry else {
            return;
        };
        let (row, cell) = geometry.spot(&self.frame, event.position);
        let said = EditorMouse {
            kind: MouseKind::Up,
            row,
            cell,
            click_count: event.click_count,
            modifiers: event.modifiers,
            button: Some(event.button),
        };
        self.tell_mouse(said, window, cx);
    }

    /// The pointer moved, `over` the editor or not: a drag goes on — told again and again while held outside —,
    /// a move over the text is told once per cell.
    fn moved(
        &mut self,
        event: &MouseMoveEvent,
        over: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(geometry) = self.geometry else {
            return;
        };
        let (row, cell) = geometry.spot(&self.frame, event.position);
        if let Some(button) = self.pressed {
            if event.pressed_button != Some(button) {
                // The button came up where no window heard it.
                self.let_go();
                return;
            }
            let said = EditorMouse {
                kind: MouseKind::Drag,
                row,
                cell,
                click_count: self.last_drag.map_or(1, |last| last.click_count),
                modifiers: event.modifiers,
                button: Some(button),
            };
            self.last_drag = Some(said);
            self.drag_at = Some(event.position);
            self.tell_mouse(said, window, cx);
            let outside = !geometry.inner.contains(&event.position);
            if outside && self.repeating.is_none() {
                self.repeating = Some(cx.spawn_in(window, async move |this, cx| {
                    loop {
                        cx.background_executor().timer(DRAG_REPEAT).await;
                        let told = this.update_in(cx, |screen, window, cx| {
                            screen.drag_again(window, cx);
                        });
                        if told.is_err() {
                            break;
                        }
                    }
                }));
            } else if !outside {
                self.repeating = None;
            }
            return;
        }
        if !over || event.position.x < geometry.text_left {
            self.last_move = None;
            return;
        }
        // Once per cell: a cell's fraction changes with every pixel.
        let at = (row, cell.floor() as i64);
        if self.last_move == Some(at) {
            return;
        }
        self.last_move = Some(at);
        self.tell_mouse(
            EditorMouse {
                kind: MouseKind::Move,
                row,
                cell,
                click_count: 0,
                modifiers: event.modifiers,
                button: None,
            },
            window,
            cx,
        );
    }

    /// Tells the last drag again, its row and cell found in the frame as it is now: the view may have scrolled.
    fn drag_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(said), Some(at), Some(geometry)) = (self.last_drag, self.drag_at, self.geometry)
        else {
            return;
        };
        if self.pressed.is_none() {
            return;
        }
        let (row, cell) = geometry.spot(&self.frame, at);
        self.tell_mouse(EditorMouse { row, cell, ..said }, window, cx);
    }

    /// Ends a press: no more drags.
    fn let_go(&mut self) {
        self.pressed = None;
        self.repeating = None;
        self.last_drag = None;
        self.drag_at = None;
    }

    /// Tells the app a turn of the wheel, px.
    fn wheel(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let height = self
            .geometry
            .map_or(px(1.), |geometry| geometry.cell.height);
        let (delta, precise) = match event.delta {
            ScrollDelta::Pixels(delta) => (delta, true),
            ScrollDelta::Lines(_) => (event.delta.pixel_delta(height), false),
        };
        if let Some(on_scroll) = self.wiring.on_scroll.clone() {
            window.defer(cx, move |window, cx| on_scroll(delta, precise, window, cx));
        }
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

    /// The text of the cursor's line, for a screen reader.
    fn spoken_line(&self) -> SharedString {
        if let Some(ime) = &self.frame.ime {
            return ime.text.clone();
        }
        self.frame
            .rows
            .iter()
            .filter(|row| row.current)
            .flat_map(|row| row.stretches.iter())
            .map(|stretch| stretch.text.as_str())
            .collect::<String>()
            .into()
    }
}

impl RenderOnce for EditorView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let keyed = self.screen.clone();
        intercept_keys(
            (self.id.clone(), "keys"),
            window,
            cx,
            move |keystroke, window, cx| input::give_key(&keyed, keystroke, window, cx),
        );
        let palette = Palette::of(cx);
        let mut font = font(
            self.font_family
                .clone()
                .unwrap_or_else(|| cx.theme().mono_font_family.clone()),
        );
        font.weight = self.font_weight;
        if !self.ligatures {
            font.features = FontFeatures(std::sync::Arc::new(vec![
                ("calt".into(), 0),
                ("liga".into(), 0),
            ]));
        }
        let font_size = self
            .font_size
            .unwrap_or_else(|| rems(TEXT_SIZE).to_pixels(window.rem_size()));
        let font_id = window.text_system().resolve_font(&font);
        let width = window
            .text_system()
            .advance(font_id, font_size, 'M')
            .map_or(font_size * ADVANCE_GUESS, |advance| advance.width);
        let reduce_motion = cx.reduce_motion();
        let drawing = Rc::new(Drawing {
            palette,
            font,
            font_size,
            cell: size(width, (font_size * self.line_height).round()),
            current_line: self.current_line,
        });
        let screen = self.screen.clone();
        let wiring = self.wiring.clone();
        let (focus, focused, mirror, status, line, geometry, frame_rows) =
            screen.update(cx, |state, cx| {
                state.wiring = wiring;
                let focused = state.focus.is_focused(window) && window.is_window_active();
                let may_blink = focused && !reduce_motion && !state.frame.cursors.is_empty();
                state.keep_blinking(may_blink, cx);
                (
                    state.focus.clone(),
                    focused,
                    state.mirror.clone(),
                    state.frame.status.clone(),
                    state.spoken_line(),
                    state.geometry,
                    state.frame.clone(),
                )
            });
        if let Some(wanted) = mirror.wanted.take()
            && let Some(on_scroll_to) = self.wiring.on_scroll_to.clone()
        {
            window.defer(cx, move |window, cx| on_scroll_to(wanted, window, cx));
        }
        let (prepaint_screen, paint_screen) = (screen.clone(), screen.clone());
        let (prepaint_drawing, paint_drawing) = (drawing.clone(), drawing.clone());
        let input_focus = focus.clone();
        let surface = canvas(
            move |bounds, window, cx| {
                prepaint_screen.update(cx, |screen, cx| {
                    prepaint_drawing.prepaint(screen, bounds, window, cx);
                });
                window.insert_hitbox(bounds, HitboxBehavior::Normal)
            },
            move |bounds, hitbox, window, cx| {
                // A drag goes on, and a button comes up, outside the editor as well: listened to in the window.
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
                paint_screen.update(cx, |screen, cx| paint_drawing.paint(screen, window, cx));
                window.handle_input(
                    &input_focus,
                    ElementInputHandler::new(bounds, paint_screen.clone()),
                    cx,
                );
            },
        )
        .size_full();
        let overlays = self
            .overlays
            .into_iter()
            .filter_map(|(row, cell, element)| {
                let place = geometry?.cells(&frame_rows, row, cell, 1)?;
                Some(
                    deferred(anchored().position(place.bottom_left()).child(element))
                        .into_any_element(),
                )
            });
        let (down, other_down, wheel) = (screen.clone(), screen.clone(), screen);
        let (down_focus, other_focus) = (focus.clone(), focus.clone());
        div()
            .id(self.id.clone())
            .track_focus(&focus.tab_stop(true))
            .role(Role::MultilineTextInput)
            .aria_label(self.name)
            .aria_value(line)
            .aria_description(status)
            .relative()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(CORNER))
            .bg(palette.well)
            .p(px(PAD))
            .cursor(CursorStyle::IBeam)
            .keyed_ring(focused, window, cx)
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
            .on_scroll(move |event, window, cx| {
                cx.stop_propagation();
                wheel.update(cx, |screen, cx| screen.wheel(event, window, cx));
            })
            .child(surface)
            .child(dressed(Scrollbar::vertical(&Rows(mirror)), &palette).id((self.id, "rows")))
            .children(overlays)
    }
}
