//! What an editor hears from the pointer: a press on a pinned head, the minimap, the gutter (its number or a fold's
//! chevron), a fold's pill, or the text; a drag from the text or the minimap wherever it goes — from the text told
//! again while held still outside, so the view scrolls on —; the pointer over the text, cell by cell, and its
//! leaving; the wheel.

use gpui_kit::{
    Bounds, Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, ScrollDelta, ScrollEvent, Window, px,
};

use super::DRAG_REPEAT;
use super::model::{EditorMouse, EditorScreen, Geometry, GutterHit, MinimapPointer, MouseKind};

impl EditorScreen {
    /// Tells the app what the mouse did over the text.
    fn tell_mouse(&self, said: EditorMouse, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(on_mouse) = self.wiring.on_mouse.clone() {
            window.defer(cx, move |window, cx| on_mouse(&said, window, cx));
        }
    }

    /// Tells the app what the pointer did on the minimap, `y` from its top.
    fn tell_minimap(
        &self,
        kind: MouseKind,
        y: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(on_minimap) = self.wiring.on_minimap.clone() {
            let said = MinimapPointer { kind, y };
            window.defer(cx, move |window, cx| on_minimap(&said, window, cx));
        }
    }

    /// The index of the pinned head under `position`, if one is.
    fn sticky_at(&self, geometry: &Geometry, position: Point<Pixels>) -> Option<usize> {
        geometry
            .sticky_rooms(&self.frame)
            .iter()
            .position(|(_, room)| room.contains(&position))
    }

    /// A button went down over the editor: on a pinned head, the minimap, the gutter, a pill, or the text.
    pub(super) fn press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(geometry) = self.geometry else {
            return;
        };
        let position = event.position;
        // The bottom row of a command line and messages takes no press.
        if geometry.command.is_some_and(|row| row.contains(&position)) {
            return;
        }
        // A pinned head, the minimap and a pill answer the primary button only.
        let primary = event.button == MouseButton::Left;
        if let Some(index) = self.sticky_at(&geometry, position) {
            if let Some(on_sticky) = self.wiring.on_sticky.clone().filter(|_| primary) {
                window.defer(cx, move |window, cx| on_sticky(index, window, cx));
            }
            return;
        }
        if let Some(minimap) = geometry
            .minimap
            .filter(|minimap| minimap.contains(&position))
        {
            if !primary {
                return;
            }
            self.pressed = Some(event.button);
            self.pressed_minimap = true;
            self.drag_at = Some(position);
            self.tell_minimap(MouseKind::Down, position.y - minimap.top(), window, cx);
            cx.notify();
            return;
        }
        let (row, cell) = geometry.spot(&self.frame, position);
        if position.x < geometry.text_left {
            let within = |column: Option<Bounds<Pixels>>| {
                column.is_some_and(|column| {
                    position.x >= column.left() && position.x < column.right()
                })
            };
            let hit = if within(geometry.folds) {
                GutterHit::Fold
            } else if within(geometry.signs) {
                GutterHit::Sign
            } else {
                GutterHit::Number
            };
            if let Some(on_gutter) = self.wiring.on_gutter.clone() {
                let (button, modifiers) = (event.button, event.modifiers);
                window.defer(cx, move |window, cx| {
                    on_gutter(row, hit, button, modifiers, window, cx)
                });
            }
            return;
        }
        let on_pill = row
            .checked_sub(self.frame.first_row)
            .and_then(|at| self.frame.rows.get(at))
            .and_then(|shown| geometry.pill(&self.frame, row, shown))
            .is_some_and(|pill| pill.contains(&position));
        if on_pill {
            if let Some(on_fold_pill) = self.wiring.on_fold_pill.clone().filter(|_| primary) {
                window.defer(cx, move |window, cx| on_fold_pill(row, window, cx));
            }
            return;
        }
        self.pressed = Some(event.button);
        self.pressed_minimap = false;
        // From a press on, the pointer is told by its drag: once it lets go, a move over the text is new.
        self.last_move = None;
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
        self.drag_at = Some(position);
        self.tell_mouse(said, window, cx);
        cx.notify();
    }

    /// A button came up, wherever the pointer is: a press on the text or the minimap ends.
    pub(super) fn lifted(
        &mut self,
        event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pressed != Some(event.button) {
            return;
        }
        let on_minimap = self.pressed_minimap;
        self.let_go();
        let Some(geometry) = self.geometry else {
            return;
        };
        if on_minimap {
            let top = geometry
                .minimap
                .map_or(geometry.inner.top(), |minimap| minimap.top());
            self.tell_minimap(MouseKind::Up, event.position.y - top, window, cx);
            cx.notify();
            return;
        }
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

    /// The pointer moved, `over` the editor or not: a drag goes on; the gutter and the minimap show they are under
    /// it; a move over the text is told once per cell.
    pub(super) fn moved(
        &mut self,
        event: &MouseMoveEvent,
        over: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(geometry) = self.geometry else {
            return;
        };
        let position = event.position;
        if let Some(button) = self.pressed {
            if event.pressed_button != Some(button) {
                // The button came up where no window heard it.
                self.end_press(window, cx);
                return;
            }
            if self.pressed_minimap {
                let top = geometry
                    .minimap
                    .map_or(geometry.inner.top(), |minimap| minimap.top());
                self.drag_at = Some(position);
                self.tell_minimap(MouseKind::Drag, position.y - top, window, cx);
                return;
            }
            self.dragged(event, &geometry, window, cx);
            return;
        }
        let in_sticky = self.sticky_at(&geometry, position).is_some();
        let gutter = over
            && !in_sticky
            && geometry.inner.contains(&position)
            && position.x < geometry.text_left;
        let minimap = over
            && geometry
                .minimap
                .is_some_and(|minimap| minimap.contains(&position));
        if (gutter, minimap) != (self.gutter_hovered, self.minimap_hovered) {
            (self.gutter_hovered, self.minimap_hovered) = (gutter, minimap);
            cx.notify();
        }
        let on_text = over
            && !in_sticky
            && !geometry.command.is_some_and(|row| row.contains(&position))
            && position.x >= geometry.text_left
            && position.x < geometry.text_right
            && geometry.inner.contains(&position);
        if !on_text {
            self.pointer_gone(event.modifiers, window, cx);
            return;
        }
        let (row, cell) = geometry.spot(&self.frame, position);
        // Once per cell: a cell's fraction changes with every pixel; a cell's count is far inside an i64.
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

    /// The pointer is no longer over the text: told once, at the last row and cell it was over.
    pub(super) fn pointer_gone(
        &mut self,
        modifiers: Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A drag is told as a drag, wherever it goes.
        if self.pressed.is_some() {
            return;
        }
        let Some((row, cell)) = self.last_move.take() else {
            return;
        };
        self.tell_mouse(
            EditorMouse {
                kind: MouseKind::Exit,
                row,
                // A cell's count is far inside what a float keeps.
                cell: cell as f32,
                click_count: 0,
                modifiers,
                button: None,
            },
            window,
            cx,
        );
    }

    /// A drag from the text goes on: told, and told again and again while the pointer is held outside.
    fn dragged(
        &mut self,
        event: &MouseMoveEvent,
        geometry: &Geometry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(button) = self.pressed else {
            return;
        };
        let (row, cell) = geometry.spot(&self.frame, event.position);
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
                    let told =
                        this.update_in(cx, |screen, window, cx| screen.drag_again(window, cx));
                    if told.is_err() {
                        break;
                    }
                }
            }));
        } else if !outside {
            self.repeating = None;
        }
    }

    /// Tells the last drag again, its row and cell found in the frame as it is now: the view may have scrolled.
    fn drag_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(said), Some(at), Some(geometry)) = (self.last_drag, self.drag_at, self.geometry)
        else {
            return;
        };
        if self.pressed.is_none() || self.pressed_minimap {
            return;
        }
        let (row, cell) = geometry.spot(&self.frame, at);
        self.tell_mouse(EditorMouse { row, cell, ..said }, window, cx);
    }

    /// Ends a press no button's coming up was heard for: a press on the minimap is told its end.
    pub(super) fn end_press(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pressed.is_some()
            && self.pressed_minimap
            && let Some(geometry) = self.geometry
        {
            let y = self.drag_at.map_or(Pixels::ZERO, |at| {
                at.y - geometry
                    .minimap
                    .map_or(geometry.inner.top(), |minimap| minimap.top())
            });
            self.tell_minimap(MouseKind::Up, y, window, cx);
        }
        self.let_go();
    }

    /// Ends a press: no more drags.
    pub(super) fn let_go(&mut self) {
        self.pressed = None;
        self.pressed_minimap = false;
        self.repeating = None;
        self.last_drag = None;
        self.drag_at = None;
    }

    /// Tells the app a turn of the wheel, px.
    pub(super) fn wheel(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
}
