//! An editor's surface: the rows of a document, drawn and listened to. The app keeps the editor itself — the
//! document, its layout and wrapping, what a key does, where the view stands — and gives the screen what is in view
//! ([`EditorScreen::show`]); the part draws the rows with their words' kinds, the gutter's numbers, the cursors and
//! the marks (a selection, matches, diagnostics waved under), and tells the app the keys (it says whether it took
//! one), the text typed and composed, the mouse, the wheel, the scrollbar dragged, its size in rows and cells, and
//! its focus. It never changes text itself.
//!
//! Beyond the rows it draws what the core says of them: folds (a chevron in the gutter, a pill where lines lie
//! folded), indent guides, the heads of the blocks the view is inside pinned at the top, the document in small at
//! the right (a minimap), and the main cursor gliding from one place to the next — frame by frame as the core gives
//! them; nothing in the part moves by itself.
//!
//! For a modal editor (Vi) it draws the mode in a small pill and keeps a row at the bottom for a command line with
//! its own cursor or a message; dead keys can be told at once instead of composed ([`EditorView::compose`]).
//!
//! For a language server it draws problems' signs beside the numbers and their messages after a line, and a
//! link's line under a symbol with a hand for the pointer.
//!
//! What the app lays over the text — a completion's list, a search's bar, a hover — is placed at a cell
//! ([`EditorView::overlay`], [`EditorView::overlay_above`], [`EditorScreen::cell_bounds`]). For a completion and
//! code actions there is [`SuggestionList`], for a hover and a signature [`CodeCard`]: both leave the keys and the
//! focus to the editor.
//!
//! Feature `editor`.

mod beside;
mod card;
mod draw;
mod input;
mod model;
mod paint;
mod pointer;
mod suggest;
#[cfg(test)]
mod tests;

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::{Scrollbar, ScrollbarHandle};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub use card::{CodeCard, Problem};
pub use model::{
    CommandLine, CursorGlide, CursorShape, EditorCursor, EditorFrame, EditorMark, EditorMessage,
    EditorMetrics, EditorMode, EditorMouse, EditorNote, EditorRow, EditorScreen, EditorText,
    EditorWords, FoldMark, GutterHit, ImeContext, InkRun, MarkKind, Minimap, MinimapPointer,
    ModeTone, MouseKind, Severity, Stretch,
};
pub use suggest::{Suggestion, SuggestionList, SymbolKind};

use self::model::{
    Mirror, OnFocus, OnGutter, OnIndex, OnKey, OnMinimap, OnMouse, OnResize, OnScroll, OnScrollTo,
    OnText, Wiring,
};
use self::paint::Drawing;
use super::intercept::intercept_keys;
use super::overlay::WINDOW_ROOM;
use super::space::dressed;
use crate::ring::KeyedRing as _;
use crate::shell::{Palette, hold_still};

/// The text's size, of the root's: as the code view's.
const TEXT_SIZE: f32 = 0.875;
/// A row's height, of the text's size.
const LINE_HEIGHT: f32 = 1.5;
/// A cell's width where the font cannot be measured, of the text's size.
const ADVANCE_GUESS: f32 = 0.6;
/// The room round the rows inside the editor's edge, px.
const PAD: f32 = 8.;
/// The well's corner, px.
const CORNER: f32 = 8.;
/// How long a cursor shows, and how long it is gone, while it blinks.
const BLINK: Duration = Duration::from_millis(530);
/// How often a drag held still outside the text is told again, so the view scrolls on.
pub(crate) const DRAG_REPEAT: Duration = Duration::from_millis(50);

/// Where an overlay hangs from its cell.
enum Hangs {
    Below,
    Above,
}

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
    glow: bool,
    flat: bool,
    compose: bool,
    words: EditorWords,
    overlays: Vec<(usize, u32, Hangs, AnyElement)>,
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
            glow: false,
            flat: false,
            compose: true,
            words: EditorWords::default(),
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
    /// all while the row is out of view, in the editor or in a page that scrolls the editor away.
    pub fn overlay(mut self, row: usize, cell: u32, element: impl IntoElement) -> Self {
        self.overlays
            .push((row, cell, Hangs::Below, element.into_any_element()));
        self
    }

    /// Lays `element` over the text above the cell `cell` of the document's row `row`, its bottom on the row's top
    /// — a hover card, a signature — flipped below the row where the window has no room above. Like
    /// [`Self::overlay`], it is the app's, its keys and its focus too, and it is not there while its row is out of
    /// view.
    pub fn overlay_above(mut self, row: usize, cell: u32, element: impl IntoElement) -> Self {
        self.overlays
            .push((row, cell, Hangs::Above, element.into_any_element()));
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

    /// Tells the app a click in the gutter: the row, whether on a fold's chevron or the number, the button, the
    /// keys held.
    pub fn on_gutter(
        mut self,
        on_gutter: impl Fn(usize, GutterHit, MouseButton, Modifiers, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.wiring.on_gutter = Some(Rc::new(on_gutter) as OnGutter);
        self
    }

    /// Tells the app a click on the pill of the lines folded behind a row: the row.
    pub fn on_fold_pill(
        mut self,
        on_fold_pill: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.wiring.on_fold_pill = Some(Rc::new(on_fold_pill) as OnIndex);
        self
    }

    /// Tells the app a click on a pinned head: its place among them, the outermost first.
    pub fn on_sticky(mut self, on_sticky: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.wiring.on_sticky = Some(Rc::new(on_sticky) as OnIndex);
        self
    }

    /// Tells the app what the pointer does on the minimap: a press there, its drag wherever it goes, its end.
    pub fn on_minimap(
        mut self,
        on_minimap: impl Fn(&MinimapPointer, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.wiring.on_minimap = Some(Rc::new(on_minimap) as OnMinimap);
        self
    }

    /// Whether dead keys and input methods compose: on unless said otherwise. Off — a modal editor's commands —,
    /// a dead key (`^` on a German keyboard) is told at once as its character through `on_text`, nothing is marked,
    /// and the key after it goes to the system, which ends the dead key there, and comes as its own character
    /// through `on_text` too, not to `on_key`.
    pub fn compose(mut self, on: bool) -> Self {
        self.compose = on;
        self
    }

    /// Whether the cursor and its number glow softly in the accent: off unless said otherwise.
    pub fn glow(mut self, on: bool) -> Self {
        self.glow = on;
        self
    }

    /// Without a ground of its own: on a slab or a card that already is the ground — an editor that fills its pane —,
    /// so under the glass it is as see-through as they are. Off unless said otherwise: the editor lies in a well. The
    /// ground of the app's scheme of code ([`crate::shell::CodeScheme::ground`]) is drawn all the same: the scheme's
    /// colours were chosen for it.
    ///
    /// What covers the text — the floating mode's pill, what an input method composes — is filled with the slab's
    /// colour, or the card's, opaque: under the glass, and on a deep slab ([`crate::shell::Ground::Deep`]), it shows
    /// as a patch a shade apart.
    pub fn flat(mut self, flat: bool) -> Self {
        self.flat = flat;
        self
    }

    /// The words the editor says, in the app's language.
    pub fn words(mut self, words: EditorWords) -> Self {
        self.words = words;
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

impl EditorScreen {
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
        let palette = Palette::of(cx).for_code(cx);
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
        let has_focus = self.screen.read(cx).focus.is_focused(window) && window.is_window_active();
        let ground = palette.own_ground(self.flat);
        let drawing = Rc::new(Drawing {
            palette,
            ground: palette.solid_ground(ground, cx),
            font,
            font_size,
            cell: size(width, (font_size * self.line_height).round()),
            current_line: self.current_line,
            glow: self.glow && has_focus,
            reduce_motion,
        });
        let screen = self.screen.clone();
        let wiring = self.wiring.clone();
        let compose = self.compose;
        let (focus, focused, mirror, status, line, geometry, frame_rows) =
            screen.update(cx, |state, cx| {
                state.wiring = wiring;
                if !compose {
                    // What was being composed when composing was turned off is taken as it stands. A dead key told
                    // at once stays pending even as composing comes back on: the system still holds it.
                    state.finish_composing(window, cx);
                }
                state.compose = compose;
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
        let pointer_link = frame_rows.pointer_link;
        if let Some(wanted) = mirror.wanted.take()
            && let Some(on_scroll_to) = self.wiring.on_scroll_to.clone()
        {
            window.defer(cx, move |window, cx| on_scroll_to(wanted, window, cx));
        }
        // The cursor's line says what lies folded behind it, where something does.
        let folded = frame_rows
            .rows
            .iter()
            .find(|row| row.current)
            .and_then(|row| row.folded);
        // Then the mode, a macro recorded, and a message, in the app's words.
        let mut spoken = vec![status.to_string()];
        spoken.extend(folded.map(|count| (self.words.folded)(count).to_string()));
        if let Some(mode) = &frame_rows.mode {
            spoken.push(mode.label.to_string());
            spoken.extend(
                mode.recording
                    .as_ref()
                    .map(|register| format!("@{register}")),
            );
        }
        if frame_rows.command_line.is_none() {
            spoken.extend(
                frame_rows
                    .message
                    .as_ref()
                    .map(|message| message.text.to_string()),
            );
        }
        let spoken_status: SharedString = spoken
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
            .into();
        // A command being written is what the editor holds for a screen reader.
        let line = frame_rows.command_line.as_ref().map_or(line, |command| {
            format!("{}{}", command.prompt, command.text).into()
        });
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
                let gone = paint_screen.clone();
                window.on_mouse_event(move |event: &MouseExitEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble {
                        gone.update(cx, |screen, cx| {
                            screen.pointer_gone(event.modifiers, window, cx)
                        });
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
            .filter_map(|(row, cell, hangs, element)| {
                let place = geometry?.seen_cell(&frame_rows, row, cell)?;
                let hung = match hangs {
                    // Attached to the cell: where the window has no room, it flips to the cell's other side.
                    Hangs::Below => anchored().attach(place, Anchor::BottomLeft),
                    Hangs::Above => anchored()
                        .anchor(Anchor::BottomLeft)
                        .attach(place, Anchor::TopLeft),
                }
                // Pushed off the window's edge where it would reach it, as a menu is.
                .snap_to_window_with_margin(px(WINDOW_ROOM));
                Some(deferred(hung.child(element)).into_any_element())
            });
        let (down, other_down, wheel) = (screen.clone(), screen.clone(), screen);
        let (down_focus, other_focus) = (focus.clone(), focus.clone());
        div()
            .id(self.id.clone())
            .track_focus(&focus.tab_stop(true))
            .role(Role::MultilineTextInput)
            .aria_label(self.name)
            .aria_value(line)
            .aria_description(spoken_status)
            .relative()
            .size_full()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(CORNER))
            .when_some(ground, |editor, ground| editor.bg(ground))
            .p(px(PAD))
            .cursor(if pointer_link {
                CursorStyle::PointingHand
            } else {
                CursorStyle::IBeam
            })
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
