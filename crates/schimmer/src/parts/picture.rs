//! Pictures (Q16): from a file (a `Path`), bytes or an address — an address is fetched only by the app's own HTTP
//! client, never by Schimmer; filling their frame (`cover`, cut to it) or shown whole
//! (`contain`); with corners that really cut the picture; a caption under them; a quiet well while they load and a
//! kind sign where they cannot. Pressed — a click, Enter or Space —, a picture opens large in a light box over the
//! window, dark as a room for looking; ← → go through a set of them, Escape or a press on the dark closes it, and the
//! focus goes back. Several stand as a row or a grid ([`Pictures`]).

use gpui_kit::assets::IconName;
use gpui_kit::base::{Button as BaseButton, FocusTrapElement as _};
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::reading::{interface, interface_px};
use super::{DISABLED, HOVER_VEIL, focus_of, grown};
use crate::motion::Turning;
use crate::ring::KeyedRing as _;
use crate::shell::{MARGIN, Palette, SLAB_RADIUS};

/// A picture's frame unless asked for another: as wide to tall as a photograph.
const RATIO: f32 = 4. / 3.;
/// A picture's corner unless asked for another, px.
const CORNER: f32 = 14.;
/// The room between a picture and its caption, and between pictures of a set, px.
const CAPTION_GAP: f32 = 6.;
const SET_GAP: f32 = 12.;
/// How many pictures a set's grid shows side by side unless asked for another.
const ACROSS: u16 = 3;
/// The sign where a picture cannot be shown, px.
const FAILED_SIGN: f32 = 22.;
/// How dark the light box's room is: the rail's own dark, nearly opaque.
const ROOM: f32 = 0.94;
/// The light box's keys: their side, and their room from the window's edge, px.
const BOX_KEY: f32 = 36.;
const BOX_EDGE: f32 = 12.;
/// The room the light box leaves around the picture for its caption and keys, px.
const BOX_ROOM: f32 = 96.;

/// How a picture fills its frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    /// It fills the frame and is cut to it.
    #[default]
    Cover,
    /// It is shown whole, inside the frame.
    Contain,
}

/// One picture of a set: where it comes from, what a screen reader calls it, its caption.
#[derive(Clone)]
struct Shown {
    source: ImageSource,
    name: SharedString,
    caption: Option<SharedString>,
}

/// What a light box keeps: which picture it shows, whether it comes or goes, and the focus.
struct BoxState {
    turning: Turning,
    at: usize,
    focus: FocusHandle,
    before: Option<FocusHandle>,
}

/// The light box of the set `id`, and how far it has come.
fn light_box(id: &ElementId, window: &mut Window, cx: &mut App) -> (Entity<BoxState>, f32) {
    let state = window.use_keyed_state((id.clone(), "light-box"), cx, |_, cx| BoxState {
        turning: Turning::default(),
        at: 0,
        focus: cx.focus_handle(),
        before: None,
    });
    let (shown, moving) = state.read(cx).turning.shown(cx.reduce_motion());
    if moving {
        window.request_animation_frame();
    }
    (state, shown)
}

/// Opens the light box on picture `at`, the focus into it; or closes it, the focus back where it was.
fn open_box(state: &Entity<BoxState>, at: Option<usize>, window: &mut Window, cx: &mut App) {
    let focused = window.focused(cx);
    // Closing, the focus goes back only if it is still the light box's: whatever took it since keeps it.
    let held = state.read(cx).focus.contains_focused(window, cx) || focused.is_none();
    let (focus, before) = state.update(cx, |state, cx| {
        state.turning.turn(at.is_some());
        if let Some(at) = at {
            state.at = at;
            state.before = focused;
        }
        cx.notify();
        (
            state.focus.clone(),
            state.before.take().filter(|_| at.is_none()),
        )
    });
    match (at, before) {
        (Some(_), _) => window.focus(&focus, cx),
        (None, Some(before)) if held => window.focus(&before, cx),
        (None, None) if held => window.blur(cx),
        (None, _) => {}
    }
}

/// The picture `shown` in a frame of `fit`, `corner`: a quiet well while it loads, a kind sign where it cannot be
/// shown.
fn framed(shown: &Shown, fit: Fit, frame_ratio: f32, corner: f32, palette: &Palette) -> Img {
    let quiet = palette.quiet;
    img(shown.source.clone())
        .size_full()
        // Its frame's shape, not the picture's own: given none, the picture brings its own and grows out of the frame
        // instead of being fitted into it.
        .aspect_ratio(frame_ratio)
        .rounded(grown(corner))
        .object_fit(match fit {
            Fit::Cover => ObjectFit::Cover,
            Fit::Contain => ObjectFit::Contain,
        })
        .with_loading(|| div().size_full().into_any_element())
        .with_fallback(move || {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(IconName::EyeOff)
                        .size(grown(FAILED_SIGN))
                        .text_color(quiet),
                )
                .into_any_element()
        })
}

/// A tile of a set: the picture in its frame, its caption under it; pressed, it opens the light box at `index`.
#[allow(clippy::too_many_arguments)]
fn tile(
    id: ElementId,
    shown: &Shown,
    fit: Fit,
    ratio: f32,
    corner: f32,
    opens: Option<(Entity<BoxState>, usize)>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let palette = Palette::of(cx);
    let frame = div()
        .relative()
        .w_full()
        .aspect_ratio(ratio)
        .rounded(grown(corner))
        .overflow_hidden()
        .bg(palette.well)
        .child(framed(shown, fit, ratio, corner, &palette));
    let frame = match opens {
        Some((state, index)) => {
            let focus = focus_of(&id, window, cx);
            let focused = focus.is_focused(window);
            BaseButton::new(id)
                .track_focus(&focus)
                .accessibility_label(shown.name.clone())
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    open_box(&state, Some(index), window, cx);
                })
                .w_full()
                .rounded(grown(corner))
                .cursor_pointer()
                .keyed_ring(focused, window, cx)
                .child(frame)
                .into_any_element()
        }
        None => div()
            .id(id)
            .role(Role::Image)
            .aria_label(shown.name.clone())
            .w_full()
            .child(frame)
            .into_any_element(),
    };
    div()
        .flex()
        .flex_col()
        .gap(grown(CAPTION_GAP))
        .w_full()
        .child(frame)
        .children(
            shown
                .caption
                .clone()
                .map(|caption| div().text_sm().text_color(palette.quiet).child(caption)),
        )
        .into_any_element()
}

/// The light box over the window, showing picture `at` of `set`.
fn room(
    id: &ElementId,
    state: &Entity<BoxState>,
    set: &[Shown],
    shown: f32,
    names: &BoxNames,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let palette = Palette::of(cx);
    // The window's room inside the frame an app's window may wear (Linux).
    let window_room = crate::shell::room(window);
    let viewport = window_room.size;
    let key_half = interface_px(BOX_KEY / 2., window, cx);
    let room_size = size(
        viewport.width - px(2. * MARGIN),
        viewport.height - px(2. * MARGIN),
    );
    let frame = size(
        (room_size.width - px(2. * BOX_ROOM)).max(px(0.)),
        (room_size.height - px(2. * BOX_ROOM)).max(px(0.)),
    );
    let frame_ratio = if frame.height > px(0.) {
        frame.width / frame.height
    } else {
        1.
    };
    let (at, focus, open) = {
        let state = state.read(cx);
        (
            state.at.min(set.len().saturating_sub(1)),
            state.focus.clone(),
            state.turning.open,
        )
    };
    let count = set.len();
    let picture = set[at].clone();
    let ink = palette.rail_ink;
    // The keys' focus, and whether each has it: they stand always — at either end of a set its arrow is only
    // disabled —, so a key with the focus never leaves it nowhere.
    let [close, back, on] = ["close", "back", "on"].map(|name| {
        let focus = focus_of(&ElementId::from((id.clone(), name)), window, cx);
        let focused = focus.is_focused(window);
        (focus, focused)
    });
    let key = |key_id: &'static str,
               icon: IconName,
               name: SharedString,
               to: Option<usize>,
               usable: bool,
               focus: &FocusHandle| {
        let state = state.clone();
        BaseButton::new((id.clone(), key_id))
            .track_focus(focus)
            .accessibility_label(name)
            .disabled(!usable)
            // A press on a key is the key's: the dark around it would close the box first.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                if open {
                    match to {
                        Some(to) => state.update(cx, |state, cx| {
                            state.at = to;
                            cx.notify();
                        }),
                        None => open_box(&state, None, window, cx),
                    }
                }
            })
            .flex()
            .items_center()
            .justify_center()
            .size(grown(BOX_KEY))
            .rounded_full()
            .when(usable, |key| {
                key.cursor_pointer()
                    .hover(move |style| style.bg(ink.opacity(HOVER_VEIL)))
            })
            .when(!usable, |key| key.opacity(DISABLED))
            .child(Icon::new(icon).text_color(ink))
    };
    let close_key = key(
        "close",
        IconName::Close,
        names.close.clone(),
        None,
        true,
        &close.0,
    )
    .keyed_ring(close.1, window, cx);
    let back_key = key(
        "back",
        IconName::ChevronLeft,
        names.back.clone(),
        Some(at.saturating_sub(1)),
        at > 0,
        &back.0,
    )
    .keyed_ring(back.1, window, cx);
    let on_key = key(
        "on",
        IconName::ChevronRight,
        names.on.clone(),
        Some(at + 1),
        at + 1 < count,
        &on.0,
    )
    .keyed_ring(on.1, window, cx);
    let keys_state = state.clone();
    let dark_state = state.clone();
    deferred(interface(
        // It fills the window inside its margin: over the margin it would draw the window's frame onto the desktop.
        anchored()
            .position(window_room.origin + point(px(MARGIN), px(MARGIN)))
            .child(
                div()
                    .id((id.clone(), "room"))
                    .role(Role::Dialog)
                    .aria_label(picture.name.clone())
                    .occlude()
                    .relative()
                    .w(room_size.width)
                    .h(room_size.height)
                    .rounded(px(SLAB_RADIUS))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(grown(SET_GAP))
                    .bg(palette.rail_bottom.opacity(ROOM))
                    // Over the floats too, where they reach into the window's margin.
                    .child(crate::shell::floats_dimmed(
                        palette.rail_bottom.opacity(ROOM),
                    ))
                    .opacity(shown)
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        cx.stop_propagation();
                        if dark_state.read(cx).turning.open {
                            open_box(&dark_state, None, window, cx);
                        }
                    })
                    .on_key_down(move |event, window, cx| {
                        let key = event.keystroke.key.as_str();
                        if !keys_state.read(cx).turning.open || event.keystroke.modifiers.modified()
                        {
                            return;
                        }
                        let at = keys_state.read(cx).at;
                        let to = match key {
                            "escape" => {
                                cx.stop_propagation();
                                open_box(&keys_state, None, window, cx);
                                return;
                            }
                            "left" => at.checked_sub(1),
                            "right" => (at + 1 < count).then_some(at + 1),
                            _ => return,
                        };
                        cx.stop_propagation();
                        if let Some(to) = to {
                            keys_state.update(cx, |state, cx| {
                                state.at = to;
                                cx.notify();
                            });
                        }
                    })
                    .child(
                        div()
                            .w(frame.width)
                            .h(frame.height)
                            // A press on the picture is the picture's: the room around it closes.
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(framed(&picture, Fit::Contain, frame_ratio, 0., &palette)),
                    )
                    .children(picture.caption.clone().map(|caption| {
                        div()
                            .text_sm()
                            .text_color(palette.rail_quiet)
                            // A press on the caption is not a press on the dark.
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(caption)
                    }))
                    .child(
                        div()
                            .absolute()
                            .top(grown(BOX_EDGE))
                            .right(grown(BOX_EDGE))
                            .child(close_key),
                    )
                    .when(count > 1, |room| {
                        room.child(
                            div()
                                .absolute()
                                .left(grown(BOX_EDGE))
                                .top(room_size.height / 2. - key_half)
                                .child(back_key),
                        )
                        .child(
                            div()
                                .absolute()
                                .right(grown(BOX_EDGE))
                                .top(room_size.height / 2. - key_half)
                                .child(on_key),
                        )
                    })
                    // The Tab key goes round its keys: the page behind is out of reach while it stands.
                    .focus_trap((id.clone(), "trap"), &focus),
            ),
    ))
    .with_priority(2)
}

/// What a screen reader calls the light box's keys: the app's words ("Schließen", "Zurück", "Weiter").
#[derive(Clone, Debug)]
pub struct BoxNames {
    close: SharedString,
    back: SharedString,
    on: SharedString,
}

impl Default for BoxNames {
    /// The names in the app's language (`lang::set`).
    fn default() -> Self {
        let words = crate::lang::words();
        Self::new(words.close, words.back, words.on)
    }
}

impl BoxNames {
    /// The names of the keys that close the light box and go back and on through a set.
    pub fn new(
        close: impl Into<SharedString>,
        back: impl Into<SharedString>,
        on: impl Into<SharedString>,
    ) -> Self {
        Self {
            close: close.into(),
            back: back.into(),
            on: on.into(),
        }
    }
}

/// A picture.
#[derive(IntoElement)]
pub struct Picture {
    id: ElementId,
    shown: Shown,
    fit: Fit,
    ratio: f32,
    corner: f32,
    opens: Option<BoxNames>,
}

impl Picture {
    /// The picture from `source` — a file, bytes or an address — called `name` for a screen reader.
    pub fn new(
        id: impl Into<ElementId>,
        source: impl Into<ImageSource>,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            shown: Shown {
                source: source.into(),
                name: name.into(),
                caption: None,
            },
            fit: Fit::default(),
            ratio: RATIO,
            corner: CORNER,
            opens: None,
        }
    }

    /// How it fills its frame.
    pub fn fit(mut self, fit: Fit) -> Self {
        self.fit = fit;
        self
    }

    /// Its frame's width to its height: a frame has its height before its picture has come, so the page does not
    /// move as pictures load.
    pub fn ratio(mut self, ratio: f32) -> Self {
        self.ratio = ratio;
        self
    }

    /// Its corner, px.
    pub fn corner(mut self, corner: f32) -> Self {
        self.corner = corner;
        self
    }

    /// A caption under it.
    pub fn caption(mut self, caption: impl Into<SharedString>) -> Self {
        self.shown.caption = Some(caption.into());
        self
    }

    /// Pressed, it opens large in a light box, whose keys are called `names`.
    pub fn opens(mut self, names: BoxNames) -> Self {
        self.opens = Some(names);
        self
    }
}

impl RenderOnce for Picture {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Only a picture that opens has a light box to keep.
        let boxed = self
            .opens
            .is_some()
            .then(|| light_box(&self.id, window, cx));
        let set = [self.shown.clone()];
        let room = match (&boxed, &self.opens) {
            (Some((state, shown)), Some(names)) if state.read(cx).turning.open || *shown > 0. => {
                Some(room(&self.id, state, &set, *shown, names, window, cx))
            }
            _ => None,
        };
        let opens = boxed.map(|(state, _)| (state, 0));
        div()
            .w_full()
            .child(tile(
                self.id.clone(),
                &self.shown,
                self.fit,
                self.ratio,
                self.corner,
                opens,
                window,
                cx,
            ))
            .children(room)
    }
}

/// Several pictures: a grid of them, opening into one light box through which ← → go.
#[derive(IntoElement)]
pub struct Pictures {
    id: ElementId,
    set: Vec<Shown>,
    across: u16,
    ratio: f32,
    names: BoxNames,
}

impl Pictures {
    /// A set whose light box's keys are called `names`, its pictures `ratio` wide to tall.
    pub fn new(id: impl Into<ElementId>, ratio: f32, names: BoxNames) -> Self {
        Self {
            id: id.into(),
            set: Vec::new(),
            across: ACROSS,
            ratio,
            names,
        }
    }

    /// A picture from `source`, called `name`, with an optional caption.
    pub fn picture(
        mut self,
        source: impl Into<ImageSource>,
        name: impl Into<SharedString>,
        caption: Option<SharedString>,
    ) -> Self {
        self.set.push(Shown {
            source: source.into(),
            name: name.into(),
            caption,
        });
        self
    }

    /// How many stand side by side: one is a column, as many as there are a row.
    pub fn across(mut self, across: u16) -> Self {
        self.across = across.max(1);
        self
    }
}

impl RenderOnce for Pictures {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (state, shown) = light_box(&self.id, window, cx);
        // A set that became shorter keeps its light box on a picture it still has.
        let last = self.set.len().saturating_sub(1);
        if state.read(cx).at > last {
            state.update(cx, |state, _| state.at = last);
        }
        let tiles: Vec<AnyElement> = self
            .set
            .iter()
            .enumerate()
            .map(|(index, picture)| {
                tile(
                    ElementId::from((self.id.clone(), SharedString::from(index.to_string()))),
                    picture,
                    Fit::Cover,
                    self.ratio,
                    CORNER,
                    Some((state.clone(), index)),
                    window,
                    cx,
                )
            })
            .collect();
        let room = (!self.set.is_empty() && (state.read(cx).turning.open || shown > 0.))
            .then(|| room(&self.id, &state, &self.set, shown, &self.names, window, cx));
        // The light box stands beside the grid, not in a cell of it.
        div()
            .w_full()
            .child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(self.across)
                    .gap(grown(SET_GAP))
                    .children(tiles),
            )
            .children(room)
    }
}
