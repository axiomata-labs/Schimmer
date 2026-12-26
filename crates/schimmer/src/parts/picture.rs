//! Pictures (Q16): from a file (a `Path`), bytes or an address — an address is fetched only by the app's own HTTP
//! client, never by Schimmer; filling their frame (`cover`, cut to it) or shown whole
//! (`contain`); with corners that really cut the picture; a caption under them; a quiet well while they load and a
//! kind sign where they cannot. Pressed — a click, Enter or Space —, a picture opens large in a light box over the
//! window ([`LightBox`]), which goes through a set of them and zooms. Several stand as a row or a grid ([`Pictures`]).

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::Icon;
use gpui_kit::*;

use super::light_box::{BoxNames, LightBox};
use super::{focus_of, grown};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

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
pub(super) struct Shown {
    pub source: ImageSource,
    pub name: SharedString,
    pub caption: Option<SharedString>,
}

/// The light box of a picture or a set: whether it is open, and on which picture.
#[derive(Default)]
struct Opened {
    open: bool,
    at: usize,
}

/// What the set `id` keeps of its light box.
fn opened(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<Opened> {
    window.use_keyed_state((id.clone(), "opened"), cx, |_, _| Opened::default())
}

/// The light box of the set `id`, which goes through `set` and answers to `state`.
fn boxed(
    id: &ElementId,
    state: &Entity<Opened>,
    set: Vec<Shown>,
    names: BoxNames,
    cx: &App,
) -> LightBox {
    let (moved, closed) = (state.clone(), state.clone());
    let kept = state.read(cx);
    LightBox::of((id.clone(), "light-box"), set)
        .names(names)
        .open(kept.open)
        .at(kept.at)
        .on_move(move |at, _, cx| {
            moved.update(cx, |state, cx| {
                state.at = at;
                cx.notify();
            });
        })
        .on_close(move |_, cx| {
            closed.update(cx, |state, cx| {
                state.open = false;
                cx.notify();
            });
        })
}

/// The picture `shown` in a frame of `fit`, `corner`: a quiet well while it loads, a kind sign in `quiet` where it
/// cannot be shown.
pub(super) fn framed(shown: &Shown, fit: Fit, frame_ratio: f32, corner: f32, quiet: Hsla) -> Img {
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
    opens: Option<(Entity<Opened>, usize)>,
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
        .child(framed(shown, fit, ratio, corner, palette.quiet));
    let frame = match opens {
        Some((state, index)) => {
            let focus = focus_of(&id, window, cx);
            let focused = focus.is_focused(window);
            BaseButton::new(id)
                .track_focus(&focus)
                .accessibility_label(shown.name.clone())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    state.update(cx, |state, cx| {
                        state.open = true;
                        state.at = index;
                        cx.notify();
                    });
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
        let state = self.opens.is_some().then(|| opened(&self.id, window, cx));
        let room = state
            .as_ref()
            .zip(self.opens)
            .map(|(state, names)| boxed(&self.id, state, vec![self.shown.clone()], names, cx));
        let opens = state.map(|state| (state, 0));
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
        let state = opened(&self.id, window, cx);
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
        let room = boxed(&self.id, &state, self.set, self.names, cx);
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
            .child(room)
    }
}
