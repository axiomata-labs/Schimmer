//! A plane to draw on — the ground of a timeline, a node editor, a picture being worked on. What the app lays on it
//! stands in the plane's own units and is seen through a [`PlaneView`] that zooms and moves: the app places each
//! thing with [`PlaneView::place`]. Two fingers on a trackpad move the plane, pinching zooms round the fingers, the
//! wheel with ⌘ (Ctrl elsewhere) zooms round the pointer; the middle button, or the left one with Space held, drags
//! it. A drag over the bare ground draws a frame that chooses what lies in it ([`Plane::on_select`]). A grid under
//! it and rulers along its top and left edge are the app's to ask for. The plane is a stop for the Tab key: + and −
//! zoom round its middle, 0 shows it at its own size, the arrows move it (with ⇧ further).

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{draw_again, focus_of, line};
use crate::formats::Formats;
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// How far the view may zoom out and in unless the app says otherwise: a tenth and eight times the plane's size.
const ZOOM_LEAST: f32 = 0.1;
pub(super) const ZOOM_MOST: f32 = 8.;
/// How much + and − zoom, as a factor.
pub(super) const ZOOM_STEP: f32 = 1.25;
/// How far the wheel or two fingers move, with ⌘ held, to zoom twice as near, px.
const WHEEL_DOUBLES: f32 = 200.;
/// How far a wheel's notch moves where the wheel says lines, px.
pub(super) const WHEEL_LINE: f32 = 40.;
/// How far an arrow moves the plane, and with ⇧, px.
pub(super) const ARROW_STEP: f32 = 40.;
pub(super) const ARROW_FAR: f32 = 200.;
/// The grid: the least room between two of its lines on the screen, px — closer, every fifth line stands alone —,
/// how many lines make one strong line, and how strongly the lines show.
const GRID_LEAST: f32 = 12.;
const GRID_STRONG_EVERY: i64 = 5;
const GRID_FAINT: f32 = 0.05;
const GRID_STRONG: f32 = 0.1;
/// A grid line's width, px.
const GRID_LINE: f32 = 1.;
/// The top ruler's height and the left ruler's width — wide enough for a number of four figures written across —,
/// the length of their marks, and the room between a mark and its number, px.
const RULER: f32 = 20.;
const RULER_SIDE: f32 = 36.;
const RULER_MARK: f32 = 6.;
const RULER_PAD: f32 = 3.;
/// A frame being drawn shorter than this on both sides is a click, not a frame, px.
const FRAME_LEAST: f32 = 3.;
/// The rulers of a plane without a grid mark every this many of its units.
const RULER_SPACING: f32 = 10.;

/// Where the plane is seen from: the point of the plane at the view's top left corner, and how near
/// (`zoom` 1: a unit of the plane is a pixel).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneView {
    pub origin: Point<f32>,
    pub zoom: f32,
}

impl Default for PlaneView {
    fn default() -> Self {
        Self {
            origin: point(0., 0.),
            zoom: 1.,
        }
    }
}

impl PlaneView {
    /// Where the plane's point `at` is seen, from the plane's top left corner.
    pub fn to_screen(&self, at: Point<f32>) -> Point<Pixels> {
        point(
            px((at.x - self.origin.x) * self.zoom),
            px((at.y - self.origin.y) * self.zoom),
        )
    }

    /// The point of the plane seen at `at`, from the plane's top left corner.
    pub fn to_plane(&self, at: Point<Pixels>) -> Point<f32> {
        point(
            self.origin.x + f32::from(at.x) / self.zoom,
            self.origin.y + f32::from(at.y) / self.zoom,
        )
    }

    /// How long `length` of the plane is seen.
    pub fn scale(&self, length: f32) -> Pixels {
        px(length * self.zoom)
    }

    /// Where a thing of the plane at `bounds` is seen: what the app lays on the plane stands there
    /// (`.absolute().left(..).top(..).w(..).h(..)`).
    pub fn place(&self, bounds: Bounds<f32>) -> Bounds<Pixels> {
        Bounds {
            origin: self.to_screen(bounds.origin),
            size: size(
                self.scale(bounds.size.width),
                self.scale(bounds.size.height),
            ),
        }
    }

    /// The view `factor` times as near, between `least` and `most`, with the point seen at `around` staying there.
    fn zoomed(self, factor: f32, around: Point<Pixels>, zooms: (f32, f32)) -> Self {
        self.zoomed_to(self.zoom * factor, around, zooms)
    }

    /// The view at `zoom`, between `least` and `most`, with the point seen at `around` staying there.
    pub(super) fn zoomed_to(
        self,
        zoom: f32,
        around: Point<Pixels>,
        (least, most): (f32, f32),
    ) -> Self {
        let zoom = if zoom.is_nan() {
            least
        } else {
            zoom.clamp(least, most)
        };
        let held = self.to_plane(around);
        Self {
            origin: point(
                held.x - f32::from(around.x) / zoom,
                held.y - f32::from(around.y) / zoom,
            ),
            zoom,
        }
    }

    /// The view an app gave, made one the plane can show: a place that is a number, a zoom between `zooms`.
    fn held_to(self, zooms: (f32, f32)) -> Self {
        let place = |at: f32| if at.is_finite() { at } else { 0. };
        Self {
            origin: point(place(self.origin.x), place(self.origin.y)),
            zoom: if self.zoom.is_finite() {
                self.zoom.clamp(zooms.0, zooms.1)
            } else {
                1_f32.clamp(zooms.0, zooms.1)
            },
        }
    }

    /// The view with what is seen moved by `by` on the screen.
    pub(super) fn moved(self, by: Point<Pixels>) -> Self {
        Self {
            origin: point(
                self.origin.x - f32::from(by.x) / self.zoom,
                self.origin.y - f32::from(by.y) / self.zoom,
            ),
            zoom: self.zoom,
        }
    }
}

type Content = Box<dyn FnOnce(PlaneView, &mut Window, &mut App) -> AnyElement>;
type Viewed = Rc<dyn Fn(PlaneView, &mut Window, &mut App)>;
type Selected = Rc<dyn Fn(Bounds<f32>, Modifiers, &mut Window, &mut App)>;

/// A plane to draw on, seen through a view that zooms and moves.
#[derive(IntoElement)]
pub struct Plane {
    id: ElementId,
    name: SharedString,
    content: Content,
    view: Option<PlaneView>,
    zooms: (f32, f32),
    grid: Option<f32>,
    rulers: bool,
    on_view: Option<Viewed>,
    on_select: Option<Selected>,
    focus: Option<FocusHandle>,
    turn: u64,
}

impl Plane {
    /// A plane named `name` for a screen reader ("Zeitleiste"), showing what `content` lays on it as the view it is
    /// given shows it: things placed with [`PlaneView::place`] in a frame that fills the plane.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        content: impl FnOnce(PlaneView, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            content: Box::new(content),
            view: None,
            zooms: (ZOOM_LEAST, ZOOM_MOST),
            grid: None,
            rulers: false,
            on_view: None,
            on_select: None,
            focus: None,
            turn: 0,
        }
    }

    /// Gives the view of [`Plane::view`] in its `turn`: a part that counts its turns can give the same view again
    /// after the hands moved away from it, and the plane shows it.
    pub(crate) fn view_turn(mut self, turn: u64) -> Self {
        self.turn = turn;
        self
    }

    /// Takes the focus of the part it lies in, so that part's keys and the plane's answer the same focus.
    pub(crate) fn focus(mut self, focus: FocusHandle) -> Self {
        self.focus = Some(focus);
        self
    }

    /// Shows the plane as `view` says, whenever the app gives a view other than the last one it gave; between, the
    /// plane keeps the view the hands and keys made — the same view given again changes nothing, so an app that
    /// sets a view back keeps the plane's last one from [`Plane::on_view`] and gives that changed. Unless told, the
    /// plane's origin at its own size; a zoom outside [`Plane::zooms`] is brought inside.
    pub fn view(mut self, view: PlaneView) -> Self {
        self.view = Some(view);
        self
    }

    /// How far the view may zoom out and in, as zooms (0.1, 8 unless told).
    pub fn zooms(mut self, least: f32, most: f32) -> Self {
        let least = if least.is_finite() && least > 0. {
            least
        } else {
            ZOOM_LEAST
        };
        self.zooms = (least, most.max(least));
        self
    }

    /// A grid under what lies on the plane, a line every `spacing` of the plane's units, every fifth one stronger.
    /// Zoomed far out, only the stronger lines stand.
    pub fn grid(mut self, spacing: f32) -> Self {
        self.grid = (spacing.is_finite() && spacing > 0.).then_some(spacing);
        self
    }

    /// Rulers along the top and left edge with the plane's units at the grid's strong lines (a grid of 10 unless
    /// one is asked for).
    pub fn rulers(mut self) -> Self {
        self.rulers = true;
        self
    }

    /// Called with the view after each zoom and move.
    pub fn on_view(mut self, viewed: impl Fn(PlaneView, &mut Window, &mut App) + 'static) -> Self {
        self.on_view = Some(Rc::new(viewed));
        self
    }

    /// Called with the part of the plane a frame drawn over its bare ground covers, and the keys held as it ended
    /// (⇧: add to what is chosen). A click without a frame gives a part of no size at the point pressed: what lies
    /// there, or nothing. Without it, the bare ground draws no frame. Choosing by frame is the pointer's; the keyboard
    /// chooses through the things the app lays on the plane.
    pub fn on_select(
        mut self,
        selected: impl Fn(Bounds<f32>, Modifiers, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(selected));
        self
    }
}

/// What a press on the plane does while the button is down: move the view, or draw a frame from `from` (both from
/// the plane's top left corner).
#[derive(Clone, Copy, Debug)]
enum Held {
    Moving {
        last: Point<Pixels>,
        button: MouseButton,
    },
    Framing {
        from: Point<Pixels>,
        to: Point<Pixels>,
    },
}

/// The plane's own state: its view, the view the app gave last, where it was drawn, the press under way, and whether
/// Space is held.
struct Seen {
    view: PlaneView,
    /// The view the app gave last, and the turn it gave it in.
    given: Option<(PlaneView, u64)>,
    bounds: Bounds<Pixels>,
    held: Option<Held>,
    grabbing: bool,
}

/// How many times as near the wheel, or two fingers, ask to zoom with ⌘ held (Ctrl elsewhere); `None` where they move
/// what is seen.
pub(super) fn wheel_zooms(event: &ScrollEvent) -> Option<f32> {
    let zooming = if cfg!(target_os = "macos") {
        event.modifiers.platform
    } else {
        event.modifiers.control
    };
    let delta = event.delta.pixel_delta(px(WHEEL_LINE));
    zooming.then(|| 2_f32.powf(f32::from(delta.y) / WHEEL_DOUBLES))
}

/// Sets the view of `state` to `view` and tells the app, if it changed.
fn show(
    state: &Entity<Seen>,
    view: PlaneView,
    viewed: Option<&Viewed>,
    window: &mut Window,
    cx: &mut App,
) {
    let changed = state.update(cx, |seen, cx| {
        let changed = seen.view != view;
        if changed {
            seen.view = view;
            cx.notify();
        }
        changed
    });
    if changed && let Some(viewed) = viewed {
        viewed(view, window, cx);
    }
}

impl RenderOnce for Plane {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state = window.use_keyed_state((self.id.clone(), "view"), cx, |_, _| Seen {
            view: PlaneView::default(),
            given: None,
            bounds: Bounds::default(),
            held: None,
            grabbing: false,
        });
        let zooms = self.zooms;
        let given = self.view.map(|view| (view, self.turn));
        if let Some((view, turn)) = given.filter(|given| state.read(cx).given != Some(*given)) {
            state.update(cx, |seen, _| {
                seen.view = view.held_to(zooms);
                seen.given = Some((view, turn));
            });
        }
        let focus = match self.focus.clone() {
            Some(focus) => focus,
            None => focus_of(&self.id, window, cx),
        }
        .tab_stop(true);
        let focused = focus.is_focused(window);
        // Space let go while the focus was elsewhere never comes up here: the hand is let go with the focus.
        if !focused && state.read(cx).grabbing {
            state.update(cx, |seen, _| seen.grabbing = false);
        }
        let (view, held, grabbing) = {
            let seen = state.read(cx);
            (seen.view, seen.held, seen.grabbing)
        };
        let (viewed, selected) = (self.on_view, self.on_select);
        // The rulers mark the grid's strong lines: a plane without a grid is marked every ten units.
        let spacing = self.grid.unwrap_or(RULER_SPACING);

        let measured = state.clone();
        let (dragged, drag_viewed, drag_selected) =
            (state.clone(), viewed.clone(), selected.clone());
        let ground = canvas(
            move |bounds, window, cx| {
                // The rulers are laid out from the room: a new size draws them again.
                if measured.read(cx).bounds != bounds {
                    let resized = measured.read(cx).bounds.size != bounds.size;
                    measured.update(cx, |seen, _| seen.bounds = bounds);
                    if resized {
                        draw_again(&measured, window, cx);
                    }
                }
                bounds
            },
            move |_, bounds, window, _| {
                if let Some(spacing) = self.grid {
                    paint_grid(
                        &grid_lines(view, bounds.size, spacing),
                        bounds,
                        &palette,
                        window,
                    );
                }
                held_events(&dragged, drag_viewed, drag_selected, window);
            },
        )
        .absolute()
        .inset_0();

        let frame = match held {
            Some(Held::Framing { from, to }) => {
                let shown = framed(from, to);
                Some(
                    div()
                        .absolute()
                        .left(shown.origin.x)
                        .top(shown.origin.y)
                        .w(shown.size.width)
                        .h(shown.size.height)
                        .bg(palette.well)
                        .border_1()
                        .border_color(line(&palette)),
                )
            }
            _ => None,
        };
        let words = super::words_scale(window);
        let rulers = self.rulers.then(|| {
            let size = state.read(cx).bounds.size;
            rulers(&grid_lines(view, size, spacing), &palette, words)
        });

        let (pressed, press_focus, press_selected) =
            (state.clone(), focus.clone(), selected.is_some());
        let middle = state.clone();
        let (wheel, wheel_viewed) = (state.clone(), viewed.clone());
        let (pinch, pinch_viewed) = (state.clone(), viewed.clone());
        let (keys, key_viewed, key_focus) = (state.clone(), viewed, focus.clone());
        let (released, release_focus) = (state.clone(), focus.clone());
        div()
            .id(self.id)
            .relative()
            .size_full()
            .overflow_hidden()
            .role(Role::Canvas)
            .aria_label(self.name)
            .track_focus(&focus)
            .keyed_ring(focused, window, cx)
            .when(grabbing, |plane| plane.cursor_grab())
            .when(matches!(held, Some(Held::Moving { .. })), |plane| {
                plane.cursor(CursorStyle::ClosedHand)
            })
            // A press on the plane is the plane's: it moves no window and starts nothing under it. Stopping it also
            // stops GPUI's own focusing, so the plane takes the focus itself.
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                window.focus(&press_focus, cx);
                cx.stop_propagation();
                pressed.update(cx, |seen, cx| {
                    let at = event.position - seen.bounds.origin;
                    seen.held = if seen.grabbing {
                        Some(Held::Moving {
                            last: at,
                            button: MouseButton::Left,
                        })
                    } else if press_selected {
                        Some(Held::Framing { from: at, to: at })
                    } else {
                        None
                    };
                    cx.notify();
                });
            })
            .on_mouse_down(MouseButton::Middle, move |event, _, cx| {
                cx.stop_propagation();
                middle.update(cx, |seen, cx| {
                    seen.held = Some(Held::Moving {
                        last: event.position - seen.bounds.origin,
                        button: MouseButton::Middle,
                    });
                    cx.notify();
                });
            })
            // A right click on the bare ground is the plane's too: a context menu of what holds it does not open.
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .on_scroll(move |event, window, cx| {
                cx.stop_propagation();
                let seen = wheel.read(cx);
                let delta = event.delta.pixel_delta(px(WHEEL_LINE));
                let view = match wheel_zooms(event) {
                    Some(factor) => {
                        seen.view
                            .zoomed(factor, event.position - seen.bounds.origin, zooms)
                    }
                    None => seen.view.moved(delta),
                };
                show(&wheel, view, wheel_viewed.as_ref(), window, cx);
            })
            .on_pinch(move |event, window, cx| {
                cx.stop_propagation();
                let seen = pinch.read(cx);
                let view =
                    seen.view
                        .zoomed(1. + event.delta, event.position - seen.bounds.origin, zooms);
                show(&pinch, view, pinch_viewed.as_ref(), window, cx);
            })
            // The plane's keys are its own while it has the focus itself: a field laid on it types them.
            .on_key_down(move |event, window, cx| {
                if !key_focus.is_focused(window) {
                    return;
                }
                let seen = keys.read(cx);
                let Some(asked) = keyed(event, seen.view, seen.bounds.size, zooms) else {
                    return;
                };
                cx.stop_propagation();
                match asked {
                    Asked::View(view) => show(&keys, view, key_viewed.as_ref(), window, cx),
                    Asked::Grab => keys.update(cx, |seen, cx| {
                        seen.grabbing = true;
                        cx.notify();
                    }),
                }
            })
            .on_key_up(move |event, window, cx| {
                if event.keystroke.key == "space" && release_focus.is_focused(window) {
                    released.update(cx, |seen, cx| {
                        seen.grabbing = false;
                        cx.notify();
                    });
                }
            })
            .child(ground)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child((self.content)(view, window, cx)),
            )
            .children(frame)
            .children(rulers)
    }
}

/// What a key asks of the plane.
enum Asked {
    View(PlaneView),
    /// Space: the left button moves the plane while it is held.
    Grab,
}

/// What the key `event` asks of a plane seen as `view`, `room` large: + and − zoom round the middle, 0 shows the
/// plane at its own size, the arrows move it, Space grabs it. A key held with ⌘, Ctrl or ⌥ is the app's.
fn keyed(
    event: &KeyDownEvent,
    view: PlaneView,
    room: Size<Pixels>,
    zooms: (f32, f32),
) -> Option<Asked> {
    let modifiers = event.keystroke.modifiers;
    if modifiers.platform || modifiers.control || modifiers.alt {
        return None;
    }
    let middle = point(room.width / 2., room.height / 2.);
    let step = px(if modifiers.shift {
        ARROW_FAR
    } else {
        ARROW_STEP
    });
    let view = match event.keystroke.key.as_str() {
        "+" | "=" => view.zoomed(ZOOM_STEP, middle, zooms),
        "-" => view.zoomed(1. / ZOOM_STEP, middle, zooms),
        "0" => view.zoomed_to(1., middle, zooms),
        // The arrow points where the eye goes: what is seen moves the other way.
        "left" => view.moved(point(step, px(0.))),
        "right" => view.moved(point(-step, px(0.))),
        "up" => view.moved(point(px(0.), step)),
        "down" => view.moved(point(px(0.), -step)),
        "space" => return Some(Asked::Grab),
        _ => return None,
    };
    Some(Asked::View(view))
}

/// While a press on the plane is under way: the pointer moving anywhere moves the view or the frame, the button
/// coming up anywhere ends it — a frame then tells what it covers.
fn held_events(
    state: &Entity<Seen>,
    viewed: Option<Viewed>,
    selected: Option<Selected>,
    window: &mut Window,
) {
    let moving = state.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        let (held, bounds, view) = {
            let seen = moving.read(cx);
            (seen.held, seen.bounds, seen.view)
        };
        // A button let go over something that kept its release to itself: the press ended unseen.
        if held.is_some() && event.pressed_button.is_none() {
            moving.update(cx, |seen, cx| {
                seen.held = None;
                cx.notify();
            });
            return;
        }
        let at = event.position - bounds.origin;
        match held {
            Some(Held::Moving { last, button }) => {
                moving.update(cx, |seen, _| {
                    seen.held = Some(Held::Moving { last: at, button })
                });
                show(&moving, view.moved(at - last), viewed.as_ref(), window, cx);
            }
            Some(Held::Framing { from, .. }) => moving.update(cx, |seen, cx| {
                seen.held = Some(Held::Framing { from, to: at });
                cx.notify();
            }),
            None => {}
        }
    });
    let ending = state.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        // Only the button that started the press ends it: a right click during a frame leaves the frame.
        let Some(held) = ending.update(cx, |seen, cx| {
            let pressed_by = match seen.held? {
                Held::Moving { button, .. } => button,
                Held::Framing { .. } => MouseButton::Left,
            };
            if pressed_by != event.button {
                return None;
            }
            cx.notify();
            seen.held.take()
        }) else {
            return;
        };
        if let (Held::Framing { from, to }, Some(selected)) = (held, selected.as_ref()) {
            let view = ending.read(cx).view;
            let shown = framed(from, to);
            let small = f32::from(shown.size.width) < FRAME_LEAST
                && f32::from(shown.size.height) < FRAME_LEAST;
            let covered = if small {
                Bounds {
                    origin: view.to_plane(from),
                    size: size(0., 0.),
                }
            } else {
                let origin = view.to_plane(shown.origin);
                let far = view.to_plane(shown.origin + point(shown.size.width, shown.size.height));
                Bounds {
                    origin,
                    size: size(far.x - origin.x, far.y - origin.y),
                }
            };
            selected(covered, event.modifiers, window, cx);
        }
    });
}

/// The frame drawn from `from` to `to`, whichever way the pointer went.
fn framed(from: Point<Pixels>, to: Point<Pixels>) -> Bounds<Pixels> {
    Bounds::from_corners(
        point(from.x.min(to.x), from.y.min(to.y)),
        point(from.x.max(to.x), from.y.max(to.y)),
    )
}

/// The lines of a grid seen through `view` in `room`: across and down, each where it is seen, its place on the
/// plane, and whether it is a strong one.
#[derive(Debug, Default, PartialEq)]
struct GridLines {
    across: Vec<(Pixels, f32, bool)>,
    down: Vec<(Pixels, f32, bool)>,
}

/// The grid of a line every `spacing` of the plane, seen through `view` in `room`: zoomed so far out that its lines
/// stand closer than [`GRID_LEAST`], only every fifth stands, and so on.
fn grid_lines(view: PlaneView, room: Size<Pixels>, spacing: f32) -> GridLines {
    // Only a zoom and a spacing above none, both numbers, ever reach the room between lines the loop waits for.
    let drawable = |value: f32| value.is_finite() && value > 0.;
    if !drawable(view.zoom)
        || !drawable(spacing)
        || !view.origin.x.is_finite()
        || !view.origin.y.is_finite()
    {
        return GridLines::default();
    }
    let mut step = spacing;
    while step * view.zoom < GRID_LEAST {
        step *= GRID_STRONG_EVERY as f32;
    }
    let lines = |origin: f32, length: Pixels| {
        let first = (origin / step).ceil() as i64;
        let last = ((origin + f32::from(length) / view.zoom) / step).floor() as i64;
        (first..=last)
            .map(|index| {
                let at = index as f32 * step;
                (
                    px((at - origin) * view.zoom),
                    at,
                    index.rem_euclid(GRID_STRONG_EVERY) == 0,
                )
            })
            .collect()
    };
    GridLines {
        across: lines(view.origin.x, room.width),
        down: lines(view.origin.y, room.height),
    }
}

/// Paints `grid` in `bounds`: faint lines, the strong ones firmer.
fn paint_grid(grid: &GridLines, bounds: Bounds<Pixels>, palette: &Palette, window: &mut Window) {
    let colour = |strong: bool| {
        palette
            .ink
            .opacity(if strong { GRID_STRONG } else { GRID_FAINT })
    };
    for &(at, _, strong) in &grid.across {
        window.paint_quad(fill(
            Bounds {
                origin: point(bounds.origin.x + at, bounds.origin.y),
                size: size(px(GRID_LINE), bounds.size.height),
            },
            colour(strong),
        ));
    }
    for &(at, _, strong) in &grid.down {
        window.paint_quad(fill(
            Bounds {
                origin: point(bounds.origin.x, bounds.origin.y + at),
                size: size(bounds.size.width, px(GRID_LINE)),
            },
            colour(strong),
        ));
    }
}

/// A place on the plane as a ruler writes it: whole where it is whole, else with up to two figures after the point.
fn ruler_word(at: f32, formats: &Formats) -> SharedString {
    /// A ruler's number is written to the hundredth at most.
    const HUNDREDTHS: f32 = 100.;
    formats
        .figure((at * HUNDREDTHS).round() / HUNDREDTHS)
        .into()
}

/// The rulers along the top and the left edge, marked and numbered at the grid's strong lines; the corner where they
/// meet is empty. Each ruler stands beside the other, its marks where the plane's lines are seen. Its sizes are
/// `words` times their own, as the words of its numbers are.
fn rulers(grid: &GridLines, palette: &Palette, words: f32) -> AnyElement {
    // The rulers hold numbers: they grow with the words, `words` times their own size; the plane's lines do not.
    let sized = |length: f32| px(length * words);
    let mark = line(palette);
    let number = |place: f32| {
        div()
            .whitespace_nowrap()
            .text_xs()
            .text_color(palette.quiet)
            .child(ruler_word(place, &crate::formats::current()))
    };
    let top = div()
        .absolute()
        .top_0()
        .left(sized(RULER_SIDE))
        .right_0()
        .h(sized(RULER))
        .overflow_hidden()
        .bg(palette.slab)
        .border_b_1()
        .border_color(mark)
        .children(
            grid.across
                .iter()
                .filter(|line| line.2)
                .map(|&(at, place, _)| {
                    div()
                        .absolute()
                        .left(at - sized(RULER_SIDE))
                        .bottom_0()
                        .flex()
                        .items_end()
                        .child(div().w(px(GRID_LINE)).h(sized(RULER_MARK)).bg(mark))
                        .child(number(place).pl(sized(RULER_PAD)).pb(sized(RULER_PAD)))
                }),
        );
    let left = div()
        .absolute()
        .top(sized(RULER))
        .left_0()
        .bottom_0()
        .w(sized(RULER_SIDE))
        .overflow_hidden()
        .bg(palette.slab)
        .border_r_1()
        .border_color(mark)
        .children(
            grid.down
                .iter()
                .filter(|line| line.2)
                .map(|&(at, place, _)| {
                    div()
                        .absolute()
                        .top(at - sized(RULER))
                        .left_0()
                        .right_0()
                        .flex()
                        .flex_col()
                        .items_end()
                        .child(div().h(px(GRID_LINE)).w(sized(RULER_MARK)).bg(mark))
                        .child(number(place).pr(sized(RULER_PAD)))
                }),
        );
    let corner = div()
        .absolute()
        .top_0()
        .left_0()
        .w(sized(RULER_SIDE))
        .h(sized(RULER))
        .bg(palette.slab)
        .border_b_1()
        .border_r_1()
        .border_color(mark);
    // The rulers are marks, not a place to press: a press there is the plane's.
    div()
        .absolute()
        .inset_0()
        .child(top)
        .child(left)
        .child(corner)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Bounds, point, px, size};

    use super::{GRID_LEAST, PlaneView, grid_lines, ruler_word};
    use crate::formats::Formats;

    #[test]
    fn a_point_of_the_plane_is_seen_where_the_view_puts_it_and_back() {
        let view = PlaneView {
            origin: point(100., 50.),
            zoom: 2.,
        };
        assert_eq!(view.to_screen(point(110., 60.)), point(px(20.), px(20.)));
        assert_eq!(view.to_plane(point(px(20.), px(20.))), point(110., 60.));
        let placed = view.place(Bounds {
            origin: point(100., 50.),
            size: size(30., 10.),
        });
        assert_eq!(placed.size, size(px(60.), px(20.)));
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer_and_stays_between_the_bounds() {
        let view = PlaneView::default();
        let around = point(px(200.), px(100.));
        let near = view.zoomed(2., around, (0.1, 8.));
        assert_eq!(near.zoom, 2.);
        assert_eq!(near.to_plane(around), view.to_plane(around));
        assert_eq!(view.zoomed(100., around, (0.1, 8.)).zoom, 8.);
        assert_eq!(view.zoomed(0.001, around, (0.1, 8.)).zoom, 0.1);
    }

    #[test]
    fn moving_moves_what_is_seen_by_as_much_on_the_screen_at_any_zoom() {
        let view = PlaneView {
            origin: point(0., 0.),
            zoom: 4.,
        };
        let moved = view.moved(point(px(40.), px(-20.)));
        assert_eq!(moved.to_screen(point(0., 0.)), point(px(40.), px(-20.)));
    }

    #[test]
    fn the_grid_thins_out_as_the_view_zooms_out_and_marks_every_fifth_line() {
        let room = size(px(100.), px(50.));
        let near = grid_lines(PlaneView::default(), room, 20.);
        let places: Vec<f32> = near.across.iter().map(|line| line.1).collect();
        assert_eq!(places, [0., 20., 40., 60., 80., 100.]);
        assert!(
            near.across[0].2 && !near.across[1].2,
            "0 is strong, 20 is not"
        );
        let far = grid_lines(
            PlaneView {
                origin: point(0., 0.),
                zoom: 0.1,
            },
            room,
            20.,
        );
        let gap = f32::from(far.across[1].0 - far.across[0].0);
        assert!(
            gap >= GRID_LEAST,
            "lines stand at least {GRID_LEAST} px apart: {gap}"
        );
    }

    #[test]
    fn a_ruler_writes_whole_places_whole() {
        let us = Formats::of_locale("en-US");
        assert_eq!(ruler_word(100., &us).as_ref(), "100");
        assert_eq!(ruler_word(-2.5, &us).as_ref(), "\u{2212}2.5");
        assert_eq!(ruler_word(2.25, &us).as_ref(), "2.25");
        assert_eq!(ruler_word(-0., &us).as_ref(), "0");
        assert_eq!(
            ruler_word(-2.5, &Formats::of_locale("de-DE")).as_ref(),
            "\u{2212}2,5"
        );
    }

    #[test]
    fn a_view_the_plane_cannot_show_is_brought_inside_and_draws_no_grid() {
        let zooms = (0.1, 8.);
        for zoom in [0., -1., f32::NAN, f32::INFINITY] {
            let given = PlaneView {
                origin: point(f32::NAN, 5.),
                zoom,
            };
            let held = given.held_to(zooms);
            assert!(
                held.zoom >= 0.1 && held.zoom <= 8.,
                "{zoom} → {}",
                held.zoom
            );
            assert_eq!(held.origin, point(0., 5.));
            let lines = grid_lines(given, size(px(100.), px(100.)), 10.);
            assert!(lines.across.is_empty() && lines.down.is_empty());
        }
    }

    #[test]
    fn every_fifth_line_is_strong_also_for_a_spacing_that_is_no_whole_number() {
        let view = PlaneView {
            origin: point(0., 0.),
            zoom: 200.,
        };
        let lines = grid_lines(view, size(px(6000.), px(10.)), 0.1);
        let strong: Vec<usize> = (0..lines.across.len())
            .filter(|&at| lines.across[at].2)
            .collect();
        let fifths: Vec<usize> = (0..lines.across.len()).step_by(5).collect();
        assert_eq!(strong, fifths);
    }

    #[test]
    fn zero_shows_the_plane_at_exactly_its_own_size() {
        let view = PlaneView {
            origin: point(0., 0.),
            zoom: 3.7,
        };
        assert_eq!(
            view.zoomed_to(1., point(px(50.), px(50.)), (0.1, 8.)).zoom,
            1.
        );
    }
}
