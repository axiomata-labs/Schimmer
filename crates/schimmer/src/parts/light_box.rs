//! A light box: a picture large over the window, dark as a room for looking, one of a set to go through. The app says
//! whether it is open and which picture it shows, and is told when it asks for another or to close, so it knows every
//! picture of a conversation while the list behind it draws only the rows in sight. A [`super::Picture`] that opens
//! and [`super::Pictures`] stand in the same one.
//!
//! A picture begins whole, never larger than a page of the web shows it. Pinching zooms round the fingers, the wheel
//! with ⌘ (Ctrl elsewhere) round the pointer, + and − round the middle; 1 and a double click show a pixel of the
//! picture on each of the screen's, which is 100 %, 0 the whole picture again. Zoomed, it takes the whole room under
//! the keys and is dragged, scrolled or moved with the arrows (with ⇧ further), but never out of the frame it stood
//! in. ← → go through the set where the picture is no wider than that frame, Page Up and Page Down always; the next
//! picture begins whole again. Escape or a press on the dark asks to close, and the focus goes back where it was.
//!
//! The keys come as key presses to what has the focus in it: an app that hears keys before anything else
//! (`intercept_keystrokes`) lets them through while the box is open.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::base::{Button as BaseButton, FocusTrapElement as _};
use gpui_kit::component::Icon;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::picture::{Fit, Shown, framed};
use super::plane::{
    ARROW_FAR, ARROW_STEP, PlaneView, WHEEL_LINE, ZOOM_MOST, ZOOM_STEP, wheel_zooms,
};
use super::popover::turned;
use super::reading::{interface, interface_px};
use super::{DISABLED, HOVER_VEIL, Tip, focus_of, grown, words};
use crate::formats;
use crate::ring::KeyedRing as _;
use crate::shell::{MARGIN, Palette, SLAB_RADIUS, hold_still};

/// How dark the room is, and the ground of what lies over a zoomed picture: the rail's own dark, nearly opaque.
pub(super) const ROOM: f32 = 0.94;
/// The keys' side, and their room from the room's edge, px.
pub(super) const KEY: f32 = 36.;
pub(super) const EDGE: f32 = 12.;
/// The room left around a whole picture for the keys and the caption, px.
pub(super) const AROUND: f32 = 96.;
/// What a whole picture keeps of the room's width and height at least, of the whole: a small window with large words.
const LEAST: f32 = 0.4;
/// The room beside the words that say which picture it is, and round the caption, px; the caption's corner.
pub(super) const WORDS_PAD: f32 = 14.;
const CAPTION_PAD: f32 = 6.;
const CAPTION_CORNER: f32 = 14.;
/// The room between the caption and the keys that zoom, px.
const FOOT_GAP: f32 = 8.;
/// The width of the zoom in per cent, px: the keys beside it stay where they are as it changes.
const PER_CENT_WIDTH: f32 = 64.;
/// A share as per cent, and what stands for the zoom of a picture that is not there.
const PER_CENT: f64 = 100.;
const NO_ZOOM: &str = "–";
/// How near two zooms are to be the same one, of the zoom: the steps of + and − round.
const SAME: f32 = 0.001;

type Moved = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type Closed = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a screen reader calls the light box's keys: the app's words ("Schließen", "Zurück", "Weiter"). What its zoom
/// is called comes from the library's own words ([`crate::lang::words`]).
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

/// A key of the app's own beside the one that closes.
struct Tool {
    icon: IconName,
    name: SharedString,
    press: Moved,
}

/// A light box over the window, the app's to open: it is drawn always, wherever the app draws it, and shows itself
/// while it is open.
///
/// ```
/// # use std::path::PathBuf;
/// # use gpui_kit::assets::IconName;
/// # use schimmer::parts::LightBox;
/// # let (shown, pictures): (Option<usize>, Vec<PathBuf>) = (None, Vec::new());
/// pictures
///     .into_iter()
///     .fold(LightBox::new("pictures"), |light_box, file| {
///         let name = file.display().to_string();
///         light_box.picture(file, name, None)
///     })
///     .open(shown.is_some())
///     .at(shown.unwrap_or_default())
///     .tool(IconName::Copy, "Copy", |at, _, _| println!("picture {at}"))
///     .on_move(|to, _, _| println!("now {to}"))
///     .on_close(|_, _| println!("closed"));
/// ```
#[derive(IntoElement)]
pub struct LightBox {
    id: ElementId,
    set: Vec<Shown>,
    open: bool,
    at: usize,
    names: BoxNames,
    tools: Vec<Tool>,
    on_move: Moved,
    on_close: Closed,
}

impl LightBox {
    /// A light box without pictures yet; without one it does not open.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self::of(id, Vec::new())
    }

    /// A light box of `set`.
    pub(super) fn of(id: impl Into<ElementId>, set: Vec<Shown>) -> Self {
        Self {
            id: id.into(),
            set,
            open: false,
            at: 0,
            names: BoxNames::default(),
            tools: Vec::new(),
            on_move: Rc::new(|_, _, _| {}),
            on_close: Rc::new(|_, _| {}),
        }
    }

    /// A picture from `source`, called `name`, with an optional caption. Only the one it shows is loaded.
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

    /// Whether it is open. Closed it fades out, so the app goes on drawing it with its pictures.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Which of its pictures it shows, from 0; past the last, the last. While it fades out it stays on the one it
    /// showed.
    pub fn at(mut self, at: usize) -> Self {
        self.at = at;
        self
    }

    /// What its keys are called, in place of the library's own words.
    pub fn names(mut self, names: BoxNames) -> Self {
        self.names = names;
        self
    }

    /// A key of the app's beside the one that closes: its sign, its name — a hint, and what a screen reader says —,
    /// and what it does with the picture shown.
    pub fn tool(
        mut self,
        icon: IconName,
        name: impl Into<SharedString>,
        press: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.tools.push(Tool {
            icon,
            name: name.into(),
            press: Rc::new(press),
        });
        self
    }

    /// Called with the picture it asks to show; it shows it once the app says so ([`Self::at`]).
    pub fn on_move(mut self, moved: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_move = Rc::new(moved);
        self
    }

    /// Called when it asks to close: Escape, its key, or a press on the dark.
    pub fn on_close(mut self, close: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Rc::new(close);
        self
    }
}

/// What the light box keeps while it stands.
#[derive(Default)]
pub(super) struct BoxState {
    /// The picture it shows and its place in the set; none before it opened.
    at: Option<(usize, Shown)>,
    /// Whether it is closing: opened again before it is gone, it begins anew.
    closing: bool,
    /// Whether it went on to another since it opened.
    moved: bool,
    /// How the picture is looked at, in pixels of it at 100 %; none is whole.
    pub(super) look: Option<PlaneView>,
    /// Where the pointer was last while it drags the picture.
    pub(super) held: Option<Point<Pixels>>,
    playing: Playing,
    /// What takes the focus on each of its keys as they were last drawn.
    pub(super) keys: Vec<FocusHandle>,
}

impl BoxState {
    /// Shows the picture it is `asked` for with its place in the set, whole where it is another; says whether it is.
    /// Asked for none it is closing as long as it `shows`, and forgets everything once it is gone.
    pub(super) fn follows(&mut self, asked: Option<(usize, &Shown)>, shows: bool) -> bool {
        match asked {
            Some((at, picture)) if self.closing || self.goes_on(at, picture) => {
                *self = Self {
                    at: Some((at, picture.clone())),
                    moved: self.at.is_some() && !self.closing,
                    keys: std::mem::take(&mut self.keys),
                    ..Self::default()
                };
                return true;
            }
            Some(_) => {}
            None if shows => self.closing = true,
            None => *self = Self::default(),
        }
        false
    }

    /// Whether it shows another picture than the one `at` its place: the app may have changed the set.
    fn goes_on(&self, at: usize, picture: &Shown) -> bool {
        self.at
            .as_ref()
            .is_none_or(|(last, shown)| *last != at || !same_picture(shown, picture))
    }
}

/// Whether two pictures are one, as far as their sources tell. One an app loads itself is told by its name: what loads
/// it may be made anew in every frame.
fn same_picture(one: &Shown, other: &Shown) -> bool {
    match (&one.source, &other.source) {
        (ImageSource::Resource(one), ImageSource::Resource(other)) => one == other,
        (ImageSource::Render(one), ImageSource::Render(other)) => one.id == other.id,
        (ImageSource::Image(one), ImageSource::Image(other)) => one.id == other.id,
        (ImageSource::Custom(_), ImageSource::Custom(_)) => one.name == other.name,
        _ => false,
    }
}

/// The frame of a moving picture that shows, and since when.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Playing {
    frame: usize,
    since: Option<Instant>,
}

impl Playing {
    /// What shows at `now` of a picture of `count` frames, the one that shows lasting `lasts`.
    fn at(self, now: Instant, count: usize, lasts: Duration) -> Self {
        match self.since {
            Some(since) if now.duration_since(since) >= lasts => Self {
                frame: (self.frame + 1) % count.max(1),
                since: Some(now),
            },
            Some(_) => self,
            None => Self {
                since: Some(now),
                ..self
            },
        }
    }
}

/// A picture in the room, for working out where it stands: lengths in px, from the room's top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Fitting {
    /// The picture at 100 %, one of its pixels on each of the screen's.
    pub(super) picture: Size<f32>,
    /// Where a whole picture stands: the room without what the keys and the caption take.
    pub(super) frame: Bounds<f32>,
    /// The zoom at which a page of the web shows it, one of its pixels on each px.
    natural: f32,
}

impl Fitting {
    /// The picture of `data` in a room whose whole pictures stand in `frame`.
    pub(super) fn of(
        data: &Arc<RenderImage>,
        frame: Bounds<f32>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let scale = window.scale_factor();
        Self {
            picture: pixels_of(data, window, cx).map(|side| side / scale),
            frame,
            natural: scale,
        }
    }

    /// The zoom that shows it whole: as large as the frame holds, but no larger than a page of the web would.
    fn whole_zoom(&self) -> f32 {
        (self.frame.size.width / self.picture.width)
            .min(self.frame.size.height / self.picture.height)
            .min(self.natural)
    }

    /// The least and the most zoom.
    fn zooms(&self) -> (f32, f32) {
        let whole = self.whole_zoom();
        (whole.min(1.), whole.max(ZOOM_MOST))
    }

    /// It whole, in the middle of the frame.
    fn whole(&self) -> PlaneView {
        self.settled(PlaneView {
            zoom: self.whole_zoom(),
            ..PlaneView::default()
        })
    }

    /// How it is seen where it is looked at as `look`: held within what the room as it is now allows.
    pub(super) fn seen(&self, look: Option<PlaneView>) -> PlaneView {
        look.map_or_else(
            || self.whole(),
            |look| {
                let (least, most) = self.zooms();
                self.settled(PlaneView {
                    zoom: look.zoom.clamp(least, most),
                    ..look
                })
            },
        )
    }

    /// What to keep of `view`: nothing where it shows the picture whole, so it stays whole in a room that changes.
    fn look(&self, view: PlaneView) -> Option<PlaneView> {
        (!self.is_whole(view)).then_some(view)
    }

    fn is_whole(&self, view: PlaneView) -> bool {
        same(view.zoom, self.whole_zoom())
    }

    /// `view` at `zoom`, what is seen at `around` staying there as far as the picture stays in its frame.
    pub(super) fn zoomed_to(&self, view: PlaneView, zoom: f32, around: Point<Pixels>) -> PlaneView {
        self.settled(view.zoomed_to(zoom, around, self.zooms()))
    }

    /// The whole picture for a zoomed one, and 100 % round `around` for a whole one.
    pub(super) fn turned(&self, view: PlaneView, around: Point<Pixels>) -> PlaneView {
        if self.is_whole(view) {
            self.zoomed_to(view, 1., around)
        } else {
            self.whole()
        }
    }

    /// The middle of the frame: what + and − zoom round.
    fn middle(&self) -> Point<Pixels> {
        let middle = self.frame.center();
        point(px(middle.x), px(middle.y))
    }

    /// Whether it is wider and higher than its frame at `view`: only then it moves that way.
    pub(super) fn larger(&self, view: PlaneView) -> (bool, bool) {
        let wider = |length: f32, frame: f32| length * view.zoom > frame * (1. + SAME);
        (
            wider(self.picture.width, self.frame.size.width),
            wider(self.picture.height, self.frame.size.height),
        )
    }

    /// `view` with the picture where it may stand: in the middle of the frame where it is smaller, else its edges
    /// never within the frame.
    pub(super) fn settled(&self, view: PlaneView) -> PlaneView {
        let along = |origin: f32, picture: f32, start: f32, frame: f32| {
            let length = picture * view.zoom;
            let at = if length <= frame {
                start + (frame - length) / 2.
            } else {
                (-origin * view.zoom).clamp(start + frame - length, start)
            };
            -at / view.zoom
        };
        let (frame, picture) = (self.frame, self.picture);
        PlaneView {
            origin: point(
                along(
                    view.origin.x,
                    picture.width,
                    frame.origin.x,
                    frame.size.width,
                ),
                along(
                    view.origin.y,
                    picture.height,
                    frame.origin.y,
                    frame.size.height,
                ),
            ),
            zoom: view.zoom,
        }
    }

    /// Where it stands at `view`.
    pub(super) fn place(&self, view: PlaneView) -> Bounds<Pixels> {
        view.place(Bounds {
            origin: point(0., 0.),
            size: self.picture,
        })
    }
}

/// Whether `one` and `other` are the same zoom.
fn same(one: f32, other: f32) -> bool {
    (one - other).abs() <= other * SAME
}

/// What a key asks of the light box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Asked {
    Close,
    To(usize),
    See(PlaneView),
    /// Nothing, but the key is the light box's: the last picture has none after it.
    Kept,
}

/// What `key` asks with ⇧ held or not, on picture `at` of `count`, seen as `seen` says; `None` where the key is not
/// the light box's. A picture that is still coming, or never will, has nothing to zoom.
pub(super) fn asked(
    key: &str,
    shift: bool,
    (at, count): (usize, usize),
    seen: Option<(Fitting, PlaneView)>,
) -> Option<Asked> {
    let to = |to: Option<usize>| to.filter(|to| *to < count).map_or(Asked::Kept, Asked::To);
    let (wider, higher) = seen.map_or((false, false), |(fitting, view)| fitting.larger(view));
    let step = px(if shift { ARROW_FAR } else { ARROW_STEP });
    let moved = |x: Pixels, y: Pixels| {
        seen.map(|(fitting, view)| Asked::See(fitting.settled(view.moved(point(x, y)))))
    };
    let zoomed = |zoom: fn(f32) -> f32| {
        seen.map(|(fitting, view)| {
            Asked::See(fitting.zoomed_to(view, zoom(view.zoom), fitting.middle()))
        })
    };
    match key {
        "escape" => Some(Asked::Close),
        "pageup" => Some(to(at.checked_sub(1))),
        "pagedown" => Some(to(Some(at + 1))),
        // The arrow points where the eye goes: what is seen moves the other way.
        "left" if wider => moved(step, px(0.)),
        "right" if wider => moved(-step, px(0.)),
        "up" if higher => moved(px(0.), step),
        "down" if higher => moved(px(0.), -step),
        "left" if !shift => Some(to(at.checked_sub(1))),
        "right" if !shift => Some(to(Some(at + 1))),
        "+" | "=" => zoomed(|zoom| zoom * ZOOM_STEP),
        "-" => zoomed(|zoom| zoom / ZOOM_STEP),
        "0" => seen.map(|(fitting, _)| Asked::See(fitting.whole())),
        "1" => zoomed(|_| 1.),
        _ => None,
    }
}

/// The picture of `source` once it is loaded; `None` while it comes, and where it cannot be shown.
pub(super) fn loaded(
    source: &ImageSource,
    window: &mut Window,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    match source {
        ImageSource::Resource(resource) => {
            window.use_asset::<ImgResourceLoader>(resource, cx)?.ok()
        }
        ImageSource::Render(data) => Some(Arc::clone(data)),
        ImageSource::Image(image) => Arc::clone(image).use_render_image(window, cx),
        ImageSource::Custom(load) => load(window, cx)?.ok(),
    }
    .filter(|data| {
        let size = data.size(0);
        size.width.0 > 0 && size.height.0 > 0
    })
}

/// How many pixels `data` has, a drawing's as many as it says it is large: GPUI holds one in more, to draw it smooth,
/// and tells only an [`img`] how many.
fn pixels_of(data: &Arc<RenderImage>, window: &mut Window, cx: &mut App) -> Size<f32> {
    img(ImageSource::Render(Arc::clone(data)))
        .into_any_element()
        .layout_as_root(AvailableSpace::min_size(), window, cx)
        .map(f32::from)
}

/// The corners of what is seen of a picture at `place` in `room`: round where it fills the room's own.
pub(super) fn corners(room: Bounds<Pixels>, place: Bounds<Pixels>) -> Corners<Pixels> {
    let round = |fills: bool| px(if fills { SLAB_RADIUS } else { 0. });
    let (left, right) = (place.left() <= room.left(), place.right() >= room.right());
    let (top, bottom) = (place.top() <= room.top(), place.bottom() >= room.bottom());
    Corners {
        top_left: round(top && left),
        top_right: round(top && right),
        bottom_right: round(bottom && right),
        bottom_left: round(bottom && left),
    }
}

/// While the picture is dragged: the pointer moving anywhere moves it, the button coming up anywhere lets it go.
pub(super) fn dragged(state: &Entity<BoxState>, fitting: Fitting, window: &mut Window) {
    let moving = state.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        let Some(last) = moving
            .read(cx)
            .held
            .filter(|_| phase == DispatchPhase::Bubble)
        else {
            return;
        };
        moving.update(cx, |state, cx| {
            // A button let go over something that kept its release to itself: the drag ended unseen.
            state.held = event.pressed_button.map(|_| event.position);
            if state.held.is_some() {
                let view = fitting.seen(state.look).moved(event.position - last);
                state.look = fitting.look(fitting.settled(view));
            }
            cx.notify();
        });
    });
    let ending = state.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble
            && event.button == MouseButton::Left
            && ending.read(cx).held.is_some()
        {
            ending.update(cx, |state, cx| {
                state.held = None;
                cx.notify();
            });
        }
    });
}

/// Looks at the picture as `view` says.
pub(super) fn look(state: &Entity<BoxState>, fitting: Fitting, view: PlaneView, cx: &mut App) {
    let look = fitting.look(view);
    state.update(cx, |state, cx| {
        if state.look != look {
            state.look = look;
            cx.notify();
        }
    });
}

impl RenderOnce for LightBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = self.open && !self.set.is_empty();
        let (overlay, shown) = turned(&self.id, open, None, window, cx);
        let state =
            window.use_keyed_state((self.id.clone(), "look"), cx, |_, _| BoxState::default());
        let shows = (open || shown > 0.) && !self.set.is_empty();
        let focus = overlay.read(cx).focus.clone();
        // Another picture begins whole; a closed box forgets how the last was looked at.
        let at = self.at.min(self.set.len().saturating_sub(1));
        let asked = self.set.get(at).filter(|_| open);
        state.update(cx, |state, _| {
            state.follows(asked.map(|picture| (at, picture)), shows)
        });
        // In the page's flow it takes no room: a gap between its neighbours stays one gap.
        div()
            .absolute()
            .size_0()
            .children(shows.then(|| self.room(open, shown, &state, &focus, window, cx)))
    }
}

impl LightBox {
    /// The room over the window with the picture in it.
    fn room(
        self,
        open: bool,
        shown: f32,
        state: &Entity<BoxState>,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let palette = Palette::of(cx);
        let ground = palette.rail_bottom.opacity(ROOM);
        let Bounds { origin, size: room } = room_of(window);
        let frame = framed_room(room, interface_px(AROUND, window, cx));
        let count = self.set.len();
        let (at, moved, held) = {
            let state = state.read(cx);
            (
                state.at.as_ref().map_or(0, |(at, _)| *at).min(count - 1),
                state.moved,
                state.held.is_some(),
            )
        };
        let picture = self.set[at].clone();
        let data = loaded(&picture.source, window, cx);
        let seen = data.as_ref().map(|data| {
            let fitting = Fitting::of(data, frame, window, cx);
            (fitting, fitting.seen(state.read(cx).look))
        });
        let words = crate::lang::words();
        let which = (count > 1).then(|| {
            SharedString::from(
                words
                    .picture_of
                    .replace("{n}", &(at + 1).to_string())
                    .replace("{count}", &count.to_string()),
            )
        });
        let label = match &which {
            Some(which) => SharedString::from(format!("{}, {which}", picture.name)),
            None => picture.name.clone(),
        };

        let keys = Keys {
            id: self.id.clone(),
            open,
            palette,
            drawn: RefCell::default(),
        };
        let (moves, closes) = (self.on_move, self.on_close);
        let to = |to: Option<usize>| {
            let moves = Rc::clone(&moves);
            move |window: &mut Window, cx: &mut App| {
                if let Some(to) = to {
                    moves(to, window, cx);
                }
            }
        };
        let back = keys.key(
            IconName::ChevronLeft,
            Named::new("back", self.names.back)
                .keys("pageup")
                .usable(at > 0),
            to(at.checked_sub(1)),
            window,
            cx,
        );
        let on = keys.key(
            IconName::ChevronRight,
            Named::new("on", self.names.on)
                .keys("pagedown")
                .usable(at + 1 < count),
            to(Some(at + 1)),
            window,
            cx,
        );
        let tools: Vec<AnyElement> = self
            .tools
            .into_iter()
            .enumerate()
            .map(|(place, tool)| {
                keys.key(
                    tool.icon,
                    Named::new(format!("tool-{place}"), tool.name),
                    move |window, cx| (tool.press)(at, window, cx),
                    window,
                    cx,
                )
            })
            .collect();
        let close_press = Rc::clone(&closes);
        let close = keys.key(
            IconName::Close,
            Named::new("close", self.names.close).keys("escape"),
            move |window, cx| close_press(window, cx),
            window,
            cx,
        );
        let zoom = keys.zoom(state, seen, window, cx);
        // A key that is not drawn any more — an app's tool for some of the pictures — takes the focus with it, and
        // nothing would hear Escape: the room has it then.
        let drawn = keys.drawn.take();
        let gone = state.update(cx, |state, _| std::mem::replace(&mut state.keys, drawn));
        let gone = gone
            .iter()
            .any(|key| key.is_focused(window) && !state.read(cx).keys.contains(key));
        if open && gone {
            let focus = focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }

        let caption = picture.caption.clone().map(|caption| {
            div()
                .max_w(px(frame.size.width))
                .px(grown(WORDS_PAD))
                .py(grown(CAPTION_PAD))
                .rounded(grown(CAPTION_CORNER))
                .bg(ground)
                .text_sm()
                .text_center()
                .text_color(palette.rail_quiet)
                // A press on the caption is not a press on the dark.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(words_of(&self.id, "caption", caption))
        });
        let which = which.map(|which| {
            div()
                .absolute()
                .top(grown(EDGE))
                .left(grown(EDGE))
                .h(grown(KEY))
                .flex()
                .items_center()
                .px(grown(WORDS_PAD))
                .rounded_full()
                .bg(ground)
                .text_sm()
                .text_color(palette.rail_quiet)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(words_of(&self.id, "which", which))
        });
        let layer = picture_layer(
            &self.id, state, &picture, data, seen, held, open, frame, window, cx,
        );

        let (key_state, key_moves, key_closes) =
            (state.clone(), Rc::clone(&moves), Rc::clone(&closes));
        let fitting = seen.map(|(fitting, _)| fitting);
        // Halfway down, whatever height the words give the keys.
        let beside = || div().absolute().top_0().bottom_0().flex().items_center();
        deferred(interface(
            // It fills the window inside its margin: over the margin it would draw the window's frame onto the desktop.
            anchored().position(origin).child(
                div()
                    .id((self.id.clone(), "room"))
                    .debug_selector(|| "light-box".into())
                    .role(Role::Dialog)
                    .aria_label(label.clone())
                    .occlude()
                    .relative()
                    .w(room.width)
                    .h(room.height)
                    .rounded(px(SLAB_RADIUS))
                    .bg(ground)
                    // Over the floats too, where they reach into the window's margin.
                    .child(crate::shell::floats_dimmed(ground))
                    .opacity(shown)
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        cx.stop_propagation();
                        if open {
                            closes(window, cx);
                        }
                    })
                    .map(|room| zooming(room, state, fitting, origin, open))
                    .on_key_down(move |event, window, cx| {
                        let modifiers = event.keystroke.modifiers;
                        if !open || modifiers.platform || modifiers.control || modifiers.alt {
                            return;
                        }
                        let seen =
                            fitting.map(|fitting| (fitting, fitting.seen(key_state.read(cx).look)));
                        let key = event.keystroke.key.as_str();
                        let Some(asked) = asked(key, modifiers.shift, (at, count), seen) else {
                            return;
                        };
                        cx.stop_propagation();
                        match (asked, fitting) {
                            (Asked::Close, _) => key_closes(window, cx),
                            (Asked::To(to), _) => key_moves(to, window, cx),
                            (Asked::See(view), Some(fitting)) => {
                                look(&key_state, fitting, view, cx);
                            }
                            (Asked::See(_) | Asked::Kept, _) => {}
                        }
                    })
                    .child(layer)
                    .children(which)
                    .child(
                        keys.bar()
                            .absolute()
                            .top(grown(EDGE))
                            .right(grown(EDGE))
                            .children(tools)
                            .child(close),
                    )
                    .when(count > 1, |room| {
                        room.child(beside().left(grown(EDGE)).child(keys.bar().child(back)))
                            .child(beside().right(grown(EDGE)).child(keys.bar().child(on)))
                    })
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom(grown(EDGE))
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(grown(FOOT_GAP))
                            .children(caption)
                            .child(zoom),
                    )
                    // Opened, the room itself is read; gone on, the next picture is said without moving the reader.
                    .children(moved.then(|| {
                        LiveRegion::new((self.id.clone(), "said"), label)
                            .absolute()
                            .size_0()
                            .overflow_hidden()
                    }))
                    // The Tab key goes round its keys: the page behind is out of reach while it stands.
                    .focus_trap((self.id.clone(), "trap"), focus),
            ),
        ))
        .with_priority(2)
    }
}

/// Where the room stands in the window: all of it but its margin, inside the frame an app's window may wear (Linux).
pub(super) fn room_of(window: &Window) -> Bounds<Pixels> {
    let whole = crate::shell::room(window);
    Bounds {
        origin: whole.origin + point(px(MARGIN), px(MARGIN)),
        size: size(
            whole.size.width - px(2. * MARGIN),
            whole.size.height - px(2. * MARGIN),
        ),
    }
}

/// Lets the wheel, the trackpad and pinching move and zoom the picture in a `room` that begins at `origin`.
pub(super) fn zooming(
    room: Stateful<Div>,
    state: &Entity<BoxState>,
    fitting: Option<Fitting>,
    origin: Point<Pixels>,
    open: bool,
) -> Stateful<Div> {
    let (wheel, pinch) = (state.clone(), state.clone());
    room.on_scroll(move |event, _, cx| {
        cx.stop_propagation();
        let Some(fitting) = fitting.filter(|_| open) else {
            return;
        };
        let view = fitting.seen(wheel.read(cx).look);
        let view = match wheel_zooms(event) {
            Some(factor) => fitting.zoomed_to(view, view.zoom * factor, event.position - origin),
            None => fitting.settled(view.moved(event.delta.pixel_delta(px(WHEEL_LINE)))),
        };
        look(&wheel, fitting, view, cx);
    })
    .on_pinch(move |event, _, cx| {
        cx.stop_propagation();
        let Some(fitting) = fitting.filter(|_| open) else {
            return;
        };
        let view = fitting.seen(pinch.read(cx).look);
        let zoom = view.zoom * (1. + event.delta);
        let view = fitting.zoomed_to(view, zoom, event.position - origin);
        look(&pinch, fitting, view, cx);
    })
}

/// Where a whole picture stands in a room of `room`: the keys keep [`AROUND`] at its sides and over it, the caption
/// and the keys that zoom `foot` under it, in a small room less.
pub(super) fn framed_room(room: Size<Pixels>, foot: Pixels) -> Bounds<f32> {
    let (width, height) = (f32::from(room.width), f32::from(room.height));
    let wide = (width - 2. * AROUND).max(width * LEAST).max(1.);
    let high = (height - AROUND - f32::from(foot))
        .max(height * LEAST)
        .max(1.);
    let over = AROUND.min((height - high) / 2.);
    Bounds {
        origin: point((width - wide) / 2., over),
        size: size(wide, high),
    }
}

/// Words of the light box `id`, which a screen reader reads.
pub(super) fn words_of(id: &ElementId, name: &'static str, said: SharedString) -> impl IntoElement {
    words((id.clone(), name), said)
}

/// The picture where it is seen, under the keys: `seen` once it is loaded, a quiet frame or a kind sign before.
#[allow(clippy::too_many_arguments)]
fn picture_layer(
    id: &ElementId,
    state: &Entity<BoxState>,
    picture: &Shown,
    data: Option<Arc<RenderImage>>,
    seen: Option<(Fitting, PlaneView)>,
    held: bool,
    open: bool,
    frame: Bounds<f32>,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let palette = Palette::of(cx);
    let layer = div().absolute().inset_0().overflow_hidden();
    // A press on the picture is the picture's: the room around it closes.
    let pressable = |place: Bounds<Pixels>| {
        div()
            .id((id.clone(), "picture"))
            .debug_selector(|| "light-box-picture".into())
            .role(Role::Image)
            .aria_label(picture.name.clone())
            .absolute()
            .left(place.origin.x)
            .top(place.origin.y)
            .w(place.size.width)
            .h(place.size.height)
    };
    let (Some(data), Some((fitting, view))) = (data, seen) else {
        let place = frame.map(px);
        let ratio = frame.size.width / frame.size.height;
        return layer.child(
            pressable(place)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(framed(picture, Fit::Contain, ratio, 0., palette.rail_quiet)),
        );
    };
    let shown = frame_shown(state, &data, window, cx);
    let place = fitting.place(view);
    let (drag, press) = (state.clone(), state.clone());
    let (wider, higher) = fitting.larger(view);
    let painted = canvas(
        |_, _, _| {},
        move |room, (), window, _| {
            let place = Bounds {
                origin: room.origin + place.origin,
                size: place.size,
            };
            // A picture too large for the graphics card shows as nothing; there is nobody to tell.
            let _ = window.paint_image(room, place, corners(room, place), data, shown, false);
            dragged(&drag, fitting, window);
        },
    );
    layer.child(painted.absolute().inset_0()).child(
        pressable(place)
            .when(wider || higher, |picture| {
                picture.cursor(if held {
                    CursorStyle::ClosedHand
                } else {
                    CursorStyle::OpenHand
                })
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                cx.stop_propagation();
                hold_still(cx);
                if !open {
                    return;
                }
                if event.click_count == 2 {
                    let origin = room_of(window).origin;
                    let view = fitting.seen(press.read(cx).look);
                    look(
                        &press,
                        fitting,
                        fitting.turned(view, event.position - origin),
                        cx,
                    );
                } else if wider || higher {
                    press.update(cx, |state, cx| {
                        state.held = Some(event.position);
                        cx.notify();
                    });
                }
            }),
    )
}

/// The frame of `data` that shows now; a moving picture asks for the next one, unless motion is to be spared or the
/// window is not the one in use.
fn frame_shown(
    state: &Entity<BoxState>,
    data: &RenderImage,
    window: &mut Window,
    cx: &mut App,
) -> usize {
    let count = data.frame_count();
    if count < 2 || cx.reduce_motion() || !window.is_window_active() {
        return state.read(cx).playing.frame.min(count.saturating_sub(1));
    }
    window.request_animation_frame();
    state.update(cx, |state, _| {
        // What loads a picture may give one with fewer frames than it had.
        state.playing.frame = state.playing.frame.min(count - 1);
        let lasts = Duration::from(data.delay(state.playing.frame));
        state.playing = state.playing.at(Instant::now(), count, lasts);
        state.playing.frame
    })
}

/// A key as it is told apart and named: its id, its name, the key of the keyboard that does the same, and whether it
/// can be pressed now.
pub(super) struct Named {
    id: SharedString,
    name: SharedString,
    keys: Option<&'static str>,
    usable: bool,
    /// One of a few of which one is chosen, and whether it is this one.
    pub(super) chosen: Option<bool>,
}

impl Named {
    pub(super) fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            keys: None,
            usable: true,
            chosen: None,
        }
    }

    /// It is one of a few of which one is chosen, and whether it is this one.
    pub(super) fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = Some(chosen);
        self
    }

    pub(super) fn keys(mut self, keys: &'static str) -> Self {
        self.keys = Some(keys);
        self
    }

    pub(super) fn usable(mut self, usable: bool) -> Self {
        self.usable = usable;
        self
    }
}

/// What the light box's keys share.
pub(super) struct Keys {
    pub(super) id: ElementId,
    pub(super) open: bool,
    pub(super) palette: Palette,
    /// What takes the focus on each of those drawn so far.
    pub(super) drawn: RefCell<Vec<FocusHandle>>,
}

impl Keys {
    /// The ground its keys lie on, to be read over any picture; a press beside a key on it closes nothing.
    pub(super) fn bar(&self) -> Div {
        div()
            .flex()
            .items_center()
            .rounded_full()
            .bg(self.palette.rail_bottom.opacity(ROOM))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }

    /// A round key with a sign. It stands always — at either end of a set its arrow is only disabled —, so a key
    /// with the focus never leaves it nowhere.
    pub(super) fn key(
        &self,
        icon: IconName,
        named: Named,
        press: impl Fn(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        self.pressed(named, press, window, cx)
            .size(grown(KEY))
            .child(Icon::new(icon).text_color(self.palette.rail_ink))
            .into_any_element()
    }

    /// The keys that zoom: farther, the zoom itself — which turns between the whole picture and 100 % —, nearer. They
    /// stand too while there is no picture `seen`, disabled.
    pub(super) fn zoom(
        &self,
        state: &Entity<BoxState>,
        seen: Option<(Fitting, PlaneView)>,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let words = crate::lang::words();
        let fitting = seen.map(|(fitting, _)| fitting);
        let zoom = seen.map(|(fitting, view)| (view.zoom, fitting.zooms()));
        let looks = |to: fn(Fitting, PlaneView) -> PlaneView| {
            let state = state.clone();
            move |_: &mut Window, cx: &mut App| {
                if let Some(fitting) = fitting {
                    let view = fitting.seen(state.read(cx).look);
                    look(&state, fitting, to(fitting, view), cx);
                }
            }
        };
        let out = self.key(
            IconName::Minus,
            Named::new("zoom-out", words.zoom_out)
                .keys("-")
                .usable(zoom.is_some_and(|(at, (least, _))| at > least && !same(at, least))),
            looks(|fitting, view| fitting.zoomed_to(view, view.zoom / ZOOM_STEP, fitting.middle())),
            window,
            cx,
        );
        let nearer = self.key(
            IconName::Plus,
            Named::new("zoom-in", words.zoom_in)
                .keys("+")
                .usable(zoom.is_some_and(|(at, (_, most))| at < most && !same(at, most))),
            looks(|fitting, view| fitting.zoomed_to(view, view.zoom * ZOOM_STEP, fitting.middle())),
            window,
            cx,
        );
        let turns = if seen.is_none_or(|(fitting, view)| fitting.is_whole(view)) {
            Named::new("zoom", words.original_size).keys("1")
        } else {
            Named::new("zoom", words.whole_picture).keys("0")
        };
        let says = zoom.map_or_else(
            || NO_ZOOM.into(),
            |(at, _)| formats::current().percent(f64::from(at) * PER_CENT, 0),
        );
        let turn = self
            .pressed(
                turns.usable(seen.is_some()),
                looks(|fitting, view| fitting.turned(view, fitting.middle())),
                window,
                cx,
            )
            .aria_value(says.clone())
            .h(grown(KEY))
            .w(grown(PER_CENT_WIDTH))
            .text_sm()
            .text_color(self.palette.rail_ink)
            .child(says);
        self.bar().child(out).child(turn).child(nearer)
    }

    /// A key without its sign or words yet.
    pub(super) fn pressed(
        &self,
        named: Named,
        press: impl Fn(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> BaseButton {
        let Named {
            id,
            name,
            keys,
            usable,
            chosen,
        } = named;
        let selector = format!("light-box-key:{id}");
        let id = ElementId::from((self.id.clone(), id));
        let focus = focus_of(&id, window, cx);
        let focused = focus.is_focused(window);
        self.drawn.borrow_mut().push(focus.clone());
        let (open, ink) = (self.open, self.palette.rail_ink);
        BaseButton::new(id)
            .debug_selector(move || selector)
            .track_focus(&focus)
            .accessibility_label(name.clone())
            .tooltip(move |window, cx| {
                let tip = Tip::new(name.clone());
                match keys {
                    Some(keys) => tip.keys(keys),
                    None => tip,
                }
                .build(window, cx)
            })
            .disabled(!usable)
            // A press on a key is the key's: the dark around it would close the box first.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                if open {
                    press(window, cx);
                }
            })
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .when_some(chosen, |key, chosen| {
                key.role(Role::RadioButton)
                    .aria_selected(chosen)
                    .when(chosen, |key| key.bg(ink))
            })
            .when(usable, |key| {
                key.cursor_pointer()
                    // The chosen one is bright already: under the pointer it stays as it is.
                    .when(chosen != Some(true), |key| {
                        key.hover(move |style| style.bg(ink.opacity(HOVER_VEIL)))
                    })
            })
            .when(!usable, |key| key.opacity(DISABLED))
            .map(|key| {
                if chosen == Some(true) {
                    key.keyed_ring_round_bright(focused, window, cx)
                } else {
                    key.keyed_ring_on_dark(focused, window, cx)
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use gpui_kit::assets::IconName;
    use gpui_kit::{
        AppContext as _, Bounds, Context, Entity, Image, ImageFormat, ImageSource, IntoElement,
        KeyUpEvent, Keystroke, Modifiers, MouseButton, ParentElement as _, Pixels, Render,
        ScrollDelta, ScrollEvent, Styled as _, TestAppContext, VisualTestContext, Window,
        WindowOptions, div, point, px, size,
    };

    use super::{
        AROUND, Asked, BoxState, Fitting, LightBox, PlaneView, Playing, Shown, asked, corners,
        framed_room, same,
    };
    use crate::parts::{BoxNames, Pictures};
    use crate::shell::{MARGIN, SLAB_RADIUS};
    use crate::testing::Opened as _;

    /// A frame of 800 × 600 px in a room of 1000 × 800, and a picture so large at 100 %, on a screen of two pixels to
    /// a px.
    fn fitting(width: f32, height: f32) -> Fitting {
        Fitting {
            picture: size(width, height),
            frame: Bounds {
                origin: point(100., 100.),
                size: size(800., 600.),
            },
            natural: 2.,
        }
    }

    fn at(fitting: &Fitting, view: PlaneView) -> Bounds<Pixels> {
        fitting.place(view)
    }

    #[test]
    fn a_picture_begins_whole_and_a_small_one_no_larger_than_on_a_page_of_the_web() {
        let large = fitting(1600., 600.);
        assert!(same(large.whole_zoom(), 0.5), "as wide as the frame");
        assert_eq!(
            at(&large, large.whole()),
            Bounds::new(point(px(100.), px(250.)), size(px(800.), px(300.)))
        );
        let small = fitting(100., 50.);
        assert!(same(small.whole_zoom(), 2.), "a pixel of it on each px");
        assert_eq!(
            at(&small, small.whole()),
            Bounds::new(point(px(400.), px(350.)), size(px(200.), px(100.)))
        );
        assert_eq!(small.zooms().0, 1., "and may be seen at 100 %");
    }

    #[test]
    fn zoomed_what_lies_under_the_pointer_stays_there_and_no_edge_comes_into_the_frame() {
        let fitting = fitting(1600., 1200.);
        let around = point(px(300.), px(400.));
        let near = fitting.zoomed_to(fitting.whole(), 1., around);
        let held = fitting.whole().to_plane(around);
        let seen = near.to_screen(held);
        assert!((f32::from(seen.x - around.x)).abs() < 0.01, "{seen:?}");
        assert!((f32::from(seen.y - around.y)).abs() < 0.01, "{seen:?}");
        // Pulled as far as it goes, its corner stands in the frame's.
        let pulled = fitting.settled(near.moved(point(px(9000.), px(9000.))));
        assert_eq!(at(&fitting, pulled).origin, point(px(100.), px(100.)));
        let pushed = at(
            &fitting,
            fitting.settled(near.moved(point(px(-9000.), px(-9000.)))),
        );
        assert_eq!((pushed.right(), pushed.bottom()), (px(900.), px(700.)));
        // Farther than whole there is nothing, and whole again it is kept as whole.
        let far = fitting.zoomed_to(near, 0.01, around);
        assert_eq!(far, fitting.whole());
        assert_eq!(fitting.look(far), None);
    }

    #[test]
    fn a_turn_goes_from_whole_to_a_hundred_per_cent_and_from_anywhere_back() {
        let fitting = fitting(1600., 1200.);
        let near = fitting.turned(fitting.whole(), fitting.middle());
        assert!(same(near.zoom, 1.));
        let nearer = fitting.zoomed_to(near, 3., fitting.middle());
        assert_eq!(
            fitting.turned(nearer, fitting.middle()),
            fitting.whole(),
            "whole from any zoom"
        );
    }

    #[test]
    fn the_arrows_go_through_the_set_until_the_picture_is_wider_than_its_frame() {
        let fitting = fitting(1600., 600.);
        let whole = Some((fitting, fitting.whole()));
        let press = |key, seen| asked(key, false, (1, 3), seen);
        assert_eq!(press("right", whole), Some(Asked::To(2)));
        assert_eq!(press("left", whole), Some(Asked::To(0)));
        assert_eq!(press("right", None), Some(Asked::To(2)), "while it comes");
        assert_eq!(press("down", whole), None, "nothing to see down there");
        let near = fitting.turned(fitting.whole(), fitting.middle());
        let zoomed = Some((fitting, near));
        let Some(Asked::See(moved)) = press("right", zoomed) else {
            panic!("a wide picture moves");
        };
        assert!(moved.origin.x > near.origin.x, "the eye goes right");
        assert_eq!(press("down", zoomed), None, "it is as high as its frame");
        assert_eq!(press("pagedown", zoomed), Some(Asked::To(2)));
        assert_eq!(press("pageup", zoomed), Some(Asked::To(0)));
        assert_eq!(asked("pagedown", false, (2, 3), whole), Some(Asked::Kept));
        assert_eq!(asked("left", false, (0, 3), whole), Some(Asked::Kept));
        assert_eq!(press("escape", zoomed), Some(Asked::Close));
        assert_eq!(press("0", zoomed), Some(Asked::See(fitting.whole())));
        assert_eq!(press("1", whole), Some(Asked::See(near)));
        assert_eq!(press("+", None), None, "nothing there to zoom");
        assert_eq!(press("a", whole), None);
    }

    #[test]
    fn only_a_corner_that_fills_the_rooms_is_round() {
        let room = Bounds::new(point(px(10.), px(10.)), size(px(400.), px(300.)));
        let within = Bounds::new(point(px(60.), px(60.)), size(px(100.), px(100.)));
        assert_eq!(corners(room, within), gpui_kit::Corners::all(px(0.)));
        let over = Bounds::new(point(px(0.), px(0.)), size(px(200.), px(900.)));
        let round = corners(room, over);
        assert_eq!(round.top_left, px(SLAB_RADIUS));
        assert_eq!(round.bottom_left, px(SLAB_RADIUS));
        assert_eq!(round.top_right, px(0.));
    }

    #[test]
    fn a_moving_picture_goes_on_once_its_frame_has_lasted_and_begins_again() {
        let begun = Instant::now();
        let lasts = Duration::from_millis(100);
        let after = |ms| begun + Duration::from_millis(ms);
        let first = Playing::default().at(begun, 2, lasts);
        assert_eq!(first.frame, 0);
        assert_eq!(first.at(after(99), 2, lasts), first);
        let second = first.at(after(100), 2, lasts);
        assert_eq!(second.frame, 1);
        assert_eq!(second.at(after(200), 2, lasts).frame, 0);
    }

    #[test]
    fn a_small_window_with_large_words_still_shows_a_picture() {
        let frame = framed_room(size(px(300.), px(200.)), px(2. * AROUND));
        assert!(frame.size.width >= 100. && frame.size.height >= 60.);
        assert!(frame.origin.y + frame.size.height <= 200.);
        let wide = framed_room(size(px(1000.), px(800.)), px(AROUND));
        assert_eq!(wide.origin, point(AROUND, AROUND));
    }

    /// A page with its own light box over a few pictures, as an app has one, or with a set that opens its own.
    struct Page {
        shown: Option<usize>,
        pictures: Vec<(ImageSource, &'static str)>,
        closed: Rc<RefCell<usize>>,
        copied: Rc<RefCell<Vec<usize>>>,
        /// The app's own key stands for this picture only.
        tool_for: Option<usize>,
        set: bool,
    }

    /// The sample picture `name`, or none where there is no such file.
    fn file(name: &'static str) -> (ImageSource, &'static str) {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("examples/pictures")
            .join(name)
            .with_extension("png");
        (path.into(), name)
    }

    /// A drawing that says it is 100 px wide and 50 high.
    fn drawing() -> (ImageSource, &'static str) {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect width="100"
            height="50" fill="#888"/></svg>"##;
        let image = Image::from_bytes(ImageFormat::Svg, svg.as_bytes().to_vec());
        (Arc::new(image).into(), "drawing")
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let page = div().size_full();
            let pictures = self.pictures.iter().cloned();
            if self.set {
                return page.child(pictures.fold(
                    Pictures::new("set", 1.5, BoxNames::default()),
                    |set, (source, name)| set.picture(source, name, None),
                ));
            }
            let (moved, closing) = (cx.entity(), cx.entity());
            let copied = Rc::clone(&self.copied);
            let light_box = pictures
                .fold(LightBox::new("box"), |light_box, (source, name)| {
                    light_box.picture(source, name, None)
                })
                .open(self.shown.is_some())
                .at(self.shown.unwrap_or_default())
                .on_move(move |to, _, cx| {
                    moved.update(cx, |page, cx| {
                        page.shown = Some(to);
                        cx.notify();
                    });
                })
                .on_close(move |_, cx| {
                    closing.update(cx, |page, cx| {
                        page.shown = None;
                        *page.closed.borrow_mut() += 1;
                        cx.notify();
                    });
                });
            let has_tool = self.tool_for.is_none_or(|only| self.shown == Some(only));
            page.child(if has_tool {
                light_box.tool(IconName::Copy, "Copy", move |at, _, _| {
                    copied.borrow_mut().push(at);
                })
            } else {
                light_box
            })
        }
    }

    fn page(set: bool, cx: &mut TestAppContext) -> (VisualTestContext, Entity<Page>) {
        let made: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
        let making = Rc::clone(&made);
        // The pictures are read from their files, off the test's own thread.
        cx.executor().allow_parking();
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                cx.set_reduce_motion(true);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    let page = cx.new(|_| Page {
                        shown: (!set).then_some(0),
                        pictures: ["dunes", "sea", "night"].map(file).into(),
                        closed: Rc::default(),
                        copied: Rc::default(),
                        tool_for: None,
                        set,
                    });
                    *making.borrow_mut() = Some(page.clone());
                    page
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.simulate_resize(size(px(900.), px(700.)));
        redrawn(&mut visual);
        (visual, made.take().expect("the page is made"))
    }

    fn redrawn(visual: &mut VisualTestContext) {
        visual.run_until_parked();
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
    }

    fn pressed(keys: &str, visual: &mut VisualTestContext) {
        visual.simulate_keystrokes(keys);
        redrawn(visual);
    }

    fn picture(visual: &mut VisualTestContext) -> Bounds<Pixels> {
        visual
            .debug_bounds("light-box-picture")
            .expect("a picture is shown")
    }

    fn click(selector: &'static str, visual: &mut VisualTestContext) {
        let at = visual
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} is drawn"))
            .center();
        visual.simulate_click(at, Modifiers::none());
        redrawn(visual);
    }

    /// The sample pictures' size in pixels, which a page of the web shows them at, one on each px.
    const NATURAL: (f32, f32) = (480., 320.);

    #[gpui_kit::test]
    fn an_app_opens_it_goes_through_it_and_closes_it(cx: &mut TestAppContext) {
        let (mut visual, page) = page(false, cx);
        let whole = picture(&mut visual);
        assert_eq!(whole.size, size(px(NATURAL.0), px(NATURAL.1)));
        assert_eq!(whole.center().x, px(450.), "in the window's middle");
        pressed("right right right", &mut visual);
        assert_eq!(page.read_with(&visual, |page, _| page.shown), Some(2));
        pressed("pageup", &mut visual);
        click("light-box-key:back", &mut visual);
        assert_eq!(page.read_with(&visual, |page, _| page.shown), Some(0));
        click("light-box-key:on", &mut visual);
        click("light-box-key:tool-0", &mut visual);
        page.read_with(&visual, |page, _| {
            assert_eq!(*page.copied.borrow(), [1], "told which picture");
            assert_eq!(page.shown, Some(1), "and it stays open");
        });
        pressed("escape", &mut visual);
        page.read_with(&visual, |page, _| {
            assert_eq!((page.shown, *page.closed.borrow()), (None, 1));
        });
        assert!(visual.debug_bounds("light-box").is_none(), "it is gone");
    }

    #[gpui_kit::test]
    fn zoomed_it_is_dragged_and_scrolled_and_the_next_picture_begins_whole(
        cx: &mut TestAppContext,
    ) {
        let (mut visual, page) = page(false, cx);
        let whole = picture(&mut visual);
        pressed("+ + + + +", &mut visual);
        let near = picture(&mut visual);
        assert!(near.size.width > whole.size.width * 3.);
        let off = near.center() - whole.center();
        assert!(
            off.x.abs().max(off.y.abs()) <= px(1.),
            "round the middle: {off:?}"
        );
        // Dragged by the hand, anywhere in the window.
        let from = whole.center();
        visual.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        visual.simulate_mouse_move(
            from + point(px(30.), px(20.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        visual.simulate_mouse_up(
            from + point(px(30.), px(20.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        redrawn(&mut visual);
        let dragged = picture(&mut visual);
        assert_eq!(dragged.origin - near.origin, point(px(30.), px(20.)));
        // Let go, it stays where it is.
        visual.simulate_mouse_move(from, None, Modifiers::none());
        redrawn(&mut visual);
        assert_eq!(picture(&mut visual), dragged);
        visual.simulate_event(ScrollEvent {
            position: from,
            delta: ScrollDelta::Pixels(point(px(-30.), px(-20.))),
            ..Default::default()
        });
        redrawn(&mut visual);
        assert_eq!(picture(&mut visual), near, "scrolled back");
        pressed("right", &mut visual);
        assert!(
            picture(&mut visual).left() < near.left(),
            "an arrow moves it"
        );
        assert_eq!(page.read_with(&visual, |page, _| page.shown), Some(0));
        pressed("pagedown", &mut visual);
        assert_eq!(page.read_with(&visual, |page, _| page.shown), Some(1));
        assert_eq!(picture(&mut visual), whole, "whole again");
    }

    #[gpui_kit::test]
    fn a_double_click_and_the_zoom_itself_turn_between_whole_and_a_hundred_per_cent(
        cx: &mut TestAppContext,
    ) {
        let (mut visual, page) = page(false, cx);
        let whole = picture(&mut visual);
        let scale = visual.update(|window, _| window.scale_factor());
        let hundred = px(NATURAL.0 / scale);
        let twice = gpui_kit::MouseDownEvent {
            button: MouseButton::Left,
            position: whole.center(),
            click_count: 2,
            ..Default::default()
        };
        visual.simulate_event(twice);
        redrawn(&mut visual);
        assert_eq!(picture(&mut visual).size.width, hundred);
        click("light-box-key:zoom", &mut visual);
        assert_eq!(picture(&mut visual), whole);
        click("light-box-key:zoom-in", &mut visual);
        assert!(picture(&mut visual).size.width > whole.size.width);
        click("light-box-key:zoom-out", &mut visual);
        assert_eq!(picture(&mut visual), whole);
        assert_eq!(page.read_with(&visual, |page, _| page.shown), Some(0));
    }

    #[gpui_kit::test]
    fn a_press_on_the_dark_closes_and_one_on_the_picture_does_not(cx: &mut TestAppContext) {
        let (mut visual, page) = page(false, cx);
        click("light-box-picture", &mut visual);
        assert_eq!(page.read_with(&visual, |page, _| page.shown), Some(0));
        let beside = point(px(MARGIN + 150.), px(MARGIN + 150.));
        assert!(!picture(&mut visual).contains(&beside));
        visual.simulate_click(beside, Modifiers::none());
        redrawn(&mut visual);
        assert_eq!(page.read_with(&visual, |page, _| page.shown), None);
    }

    #[gpui_kit::test]
    fn a_picture_taken_away_leaves_the_last_and_none_closes_nothing(cx: &mut TestAppContext) {
        let (mut visual, page) = page(false, cx);
        page.update(&mut visual, |page, cx| {
            page.shown = Some(2);
            page.pictures.truncate(1);
            cx.notify();
        });
        redrawn(&mut visual);
        assert!(visual.debug_bounds("light-box-picture").is_some());
        page.update(&mut visual, |page, cx| {
            page.pictures.clear();
            cx.notify();
        });
        redrawn(&mut visual);
        assert!(visual.debug_bounds("light-box").is_none());
    }

    #[gpui_kit::test]
    fn escape_closes_whatever_key_has_the_focus_and_whatever_it_leads_to(cx: &mut TestAppContext) {
        let (mut visual, page) = page(false, cx);
        page.update(&mut visual, |page, _| {
            page.pictures[1] = file("missing");
            page.tool_for = Some(0);
        });
        // The app's key, those that close and go on, and the three that zoom.
        for stops in 0..=6 {
            page.update(&mut visual, |page, cx| {
                page.shown = Some(0);
                cx.notify();
            });
            redrawn(&mut visual);
            (0..stops).for_each(|_| pressed("tab", &mut visual));
            pressed("pagedown", &mut visual);
            assert_eq!(page.read_with(&visual, |page, _| page.shown), Some(1));
            assert!(visual.debug_bounds("light-box-key:zoom").is_some());
            pressed("escape", &mut visual);
            assert_eq!(
                page.read_with(&visual, |page, _| page.shown),
                None,
                "after {stops} stops"
            );
        }
    }

    #[gpui_kit::test]
    fn another_picture_in_the_same_place_begins_whole(cx: &mut TestAppContext) {
        let (mut visual, page) = page(false, cx);
        let whole = picture(&mut visual);
        pressed("+ +", &mut visual);
        redrawn(&mut visual);
        assert_ne!(
            picture(&mut visual),
            whole,
            "the same picture stays as it is"
        );
        page.update(&mut visual, |page, cx| {
            page.pictures.remove(0);
            cx.notify();
        });
        redrawn(&mut visual);
        assert_eq!(picture(&mut visual), whole);
    }

    #[gpui_kit::test]
    fn a_drawing_is_as_large_as_it_says(cx: &mut TestAppContext) {
        let (mut visual, page) = page(false, cx);
        page.update(&mut visual, |page, cx| {
            page.pictures[0] = drawing();
            cx.notify();
        });
        redrawn(&mut visual);
        assert_eq!(picture(&mut visual).size, size(px(100.), px(50.)));
    }

    #[test]
    fn a_picture_is_told_from_another_by_its_place_and_its_source() {
        let shown = |name| {
            let (source, name) = file(name);
            Shown {
                source,
                name: name.into(),
                caption: None,
            }
        };
        let state = BoxState {
            at: Some((0, shown("sea"))),
            ..BoxState::default()
        };
        assert!(!state.goes_on(0, &shown("sea")));
        assert!(state.goes_on(1, &shown("sea")));
        assert!(state.goes_on(0, &shown("night")));
        assert!(BoxState::default().goes_on(0, &shown("sea")));
    }

    #[gpui_kit::test]
    fn a_set_opens_its_own_and_the_focus_goes_back(cx: &mut TestAppContext) {
        let (mut visual, _) = page(true, cx);
        pressed("tab tab", &mut visual);
        let before = visual.update(|window, cx| window.focused(cx));
        assert!(before.is_some(), "a tile has the focus");
        pressed("enter", &mut visual);
        // A key is pressed once it is let go.
        visual.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse("enter").expect("a key"),
        });
        redrawn(&mut visual);
        assert!(visual.debug_bounds("light-box").is_some());
        assert!(visual.update(|window, cx| window.focused(cx)) != before);
        pressed("left 1 escape", &mut visual);
        assert!(visual.debug_bounds("light-box").is_none());
        assert!(visual.update(|window, cx| window.focused(cx)) == before);
    }

    #[gpui_kit::test]
    fn a_screen_reader_hears_which_picture_it_is_and_what_its_keys_are_called(
        cx: &mut TestAppContext,
    ) {
        let (mut visual, _) = page(false, cx);
        visual.simulate_accessibility_activation();
        redrawn(&mut visual);
        let tree = visual
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("a tree is built");
        let words = crate::lang::words();
        let which = words.picture_of.replace("{n}", "1").replace("{count}", "3");
        for said in [
            format!("dunes, {which}").as_str(),
            words.zoom_in,
            words.zoom_out,
            words.close,
            "Copy",
        ] {
            assert!(tree.contains(said), "{said} in {tree}");
        }
    }
}
