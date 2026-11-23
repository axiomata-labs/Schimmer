//! The window as slabs floating over the desktop (`docs/plans/library.md` Q3, Q8–Q10, Q17, Q19): an app describes its
//! window — a rail at the left, the top or the bottom, as many slabs as it needs, floats anchored to the window — and
//! the shell does the rest: the margin and the gaps, the shadows, the glass's mask, moving the window by a gap, folding
//! the rail and turning slabs into drawers when the window gets narrow ([`layout`]).
//!
//! ```ignore
//! Shell::new("main")
//!     .rail(Rail::new().side(Side::Left).pages(pages).chosen(0))
//!     .slab(Slab::new("list", list).min(280.).grow(1.))
//!     .slab(Slab::new("details", details).min(300.).yields(details_name, IconName::PanelRight))
//!     .float(Float::new("menu", pill).anchor(Anchor::TopRight))
//! ```
//!
//! An app opens its window with [`titlebar`] and [`background`], dresses it with [`dress`] and binds the shell's keys
//! once ([`bind_keys`]): ⌘0 folds the rail, Esc closes an open drawer — both only inside the shell, and Esc goes on
//! to the app where no drawer is open.
//!
//! A slab may be made [`Slab::resizable`]: the gap beside it becomes a seam the owner draws to set its width — and,
//! being a Tab stop, moves with ← → (⇧ a long step), Home and End, Enter back to sharing the room. Only that gap
//! stops moving the window.

mod dress;
pub mod layout;
mod native;
mod paint;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub use paint::{Colours, Look, OnCard, OwnColours, Palette, ink_on, light_ground};

use crate::parts::{DISABLED, HOVER_VEIL, PRESS_VEIL, veiled};
use crate::ring::KeyedRing as _;
use crate::theme::{Appearance, Glass};
use layout::{Want, arrange, fold_wanted};

actions!(schimmer_shell, [FoldRail, CloseDrawer]);

/// The key context the shell's keys are bound in.
const CONTEXT: &str = "SchimmerShell";

/// The room round the slabs inside the window: their shadows fall into it, px.
pub const MARGIN: f32 = 16.;
/// The gap between two slabs, px.
pub const GAP: f32 = 12.;
/// A slab's corner, px.
pub const SLAB_RADIUS: f32 = 26.;
/// A pill's corner for the glass's mask: as round as it is high (the mask takes half the shorter side at most).
const PILL_RADIUS: f32 = f32::MAX;
/// What a page's name under its icon keeps free of the folded rail's sides, px: room for a name such as
/// "Einstellungen" or "Pronunciation" in Inter's small size.
const FOLDED_NAME_INSET: f32 = 10.;
/// The rail standing open, folded, and lying, px.
pub const RAIL_OPEN: f32 = 220.;
pub const RAIL_FOLDED: f32 = 96.;
pub const RAIL_LYING: f32 = 60.;
/// What a page with its name takes in a lying rail, about: past it the lying rail folds to its icons, px.
const LYING_PAGE: f32 = 150.;
/// The height of a page's row in the open rail, and the side of a page's key in a folded lying rail, px.
const ROW: f32 = 38.;
/// The circle round a page's icon, px.
const SIGN: f32 = 28.;
/// The room between the rail's keys and its pages in a standing rail, px.
const KEYS_BELOW: f32 = 10.;
/// The room between two of the rail's keys, and after the last in a lying rail, px.
const KEYS_GAP: f32 = 6.;
/// The worded key of an open rail: the room between its icon and its word, and inside at its sides, px.
const KEY_ICON_GAP: f32 = 8.;
const KEY_SIDE: f32 = 12.;
/// The key that folds the rail, px.
const FOLD_KEY: f32 = 26.;
/// The height of the rail's head, where the window's three buttons stand, px.
const HEAD: f32 = 44.;
/// The room the three buttons take at the head's start, px.
const LIGHTS_ROOM: f32 = 70.;
/// Where the three buttons stand from the window's corner: in the rail's head, or in the first slab's, px.
const LIGHTS_IN_RAIL: (f32, f32) = (MARGIN + 18., MARGIN + 22.);
const LIGHTS_IN_SLAB: (f32, f32) = (MARGIN + 24., MARGIN + 20.);
/// How wide the three buttons stand together where the system cannot say, px: in a folded rail they stand in its
/// middle.
const LIGHTS_WIDTH: f32 = 60.;
/// The grip along an edge of the window: the whole margin, from the window's edge to the slabs'. macOS shows its own
/// resize cursor at the window's edge and cannot be stopped without losing the zoom button, so the grip runs on from
/// there without a break: the cursor changes once, px.
const EDGE_GRIP: f32 = MARGIN;
/// The grip at a corner of the window, from the window's edge: the margin and a little of the slab's rounded corner —
/// its curve and the slab's padding, where nothing is laid that could be pressed, px.
const CORNER_GRIP: f32 = MARGIN + 10.;
/// The least the window is resized to, px.
const LEAST_WINDOW: (f64, f64) = (480., 360.);
/// What the first slab's head leaves free for the three buttons, px.
const LIGHTS_HEAD: f32 = 28.;
/// How far a float at the top or bottom stands from the window's edge — higher than the slabs' top — and how far
/// in from the side at a corner, px.
const FLOAT_EDGE: f32 = 8.;
const FLOAT_INSET: f32 = MARGIN + 24.;
/// What a slab keeps free round its content, px.
pub const SLAB_PADDING: f32 = 24.;
/// The least a slab asks for where the app says nothing, px.
const SLAB_MIN: f32 = 320.;
/// The height of the count of what waits on a page, px.
const COUNT: f32 = 18.;
/// Where the count sits on a folded page's sign, px.
const COUNT_OFFSET: (f32, f32) = (-4., -8.);
/// A key of the drawers' float, and the room their float takes at the window's right, px.
const DRAWER_KEY: f32 = 36.;
const DRAWER_KEYS_PADDING: f32 = 4.;
const DRAWER_KEYS_ROOM: f32 = DRAWER_KEY + 2. * DRAWER_KEYS_PADDING + GAP;
/// How far the pointer moves with the button held before the rail or a float moves the window: a click on a key in
/// them stays a click, px.
const DRAG_THRESHOLD: f32 = 4.;
/// How many frames the glass's mask waits for the system's blur before it gives up (a window without one).
const MASK_TRIES: u32 = 120;
/// How far a key moves a seam between slabs, and with ⇧, px.
const SEAM_STEP: f32 = 16.;
const SEAM_LONG_STEP: f32 = 64.;
/// The grip a seam between slabs shows where the pointer or the keyboard is on it: its thickness and length, px.
const SEAM_GRIP: (f32, f32) = (4., 36.);

/// Where the rail lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Side {
    #[default]
    Left,
    Top,
    Bottom,
}

/// Where a float is anchored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    #[default]
    TopRight,
    TopLeft,
    Top,
    BottomRight,
    BottomLeft,
    Bottom,
}

/// What is called when a page is picked.
pub type Go = Rc<dyn Fn(&mut Window, &mut App)>;

/// One page in the rail.
pub struct Page {
    pub icon: IconName,
    pub label: SharedString,
    pub pick: Go,
    /// What waits on it: a count at the end of its row (the one accent in the rail), and what a screen reader hears.
    pub waiting: Option<(SharedString, SharedString)>,
    /// What a tooltip says while the pointer rests on it, and the keys that go there too: the app's choice, shown
    /// however the rail lies — at the side, on top, folded.
    pub tip: Option<(SharedString, Option<SharedString>)>,
}

impl Page {
    pub fn new(icon: IconName, label: impl Into<SharedString>, pick: Go) -> Self {
        Self {
            icon,
            label: label.into(),
            pick,
            waiting: None,
            tip: None,
        }
    }

    /// A tooltip on it that says `text` ("Alle Stimmen und ihre Sätze"); without one, a page shows none.
    pub fn tip(mut self, text: impl Into<SharedString>) -> Self {
        self.tip = Some((text.into(), None));
        self
    }

    /// A tooltip that says `text` and shows the `keys` that go there too, as a key binding is written ("cmd-1").
    pub fn tip_keys(
        mut self,
        text: impl Into<SharedString>,
        keys: impl Into<SharedString>,
    ) -> Self {
        self.tip = Some((text.into(), Some(keys.into())));
        self
    }

    /// `count` waits on the page; a screen reader hears `named` ("2 proposals wait") after its name.
    pub fn waiting(
        mut self,
        count: impl Into<SharedString>,
        named: impl Into<SharedString>,
    ) -> Self {
        self.waiting = Some((count.into(), named.into()));
        self
    }
}

/// How a key of the rail wears its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    /// Like the rail's pages: quiet until pressed.
    #[default]
    Plain,
    /// The app's one primary action: the accent.
    Primary,
    /// It ends what lives — a recording, a conversation —: the colour of danger.
    Grave,
}

/// A key of the rail, above its pages: what the app does from every page — start and stop a recording, pause it.
pub struct RailKey {
    id: SharedString,
    icon: IconName,
    label: SharedString,
    tone: Tone,
    pressed: bool,
    disabled: bool,
    press: Go,
}

impl RailKey {
    /// A key named `label` with `icon`, calling `press` when pressed. `id` keeps its focus from draw to draw.
    pub fn new(
        id: impl Into<SharedString>,
        icon: IconName,
        label: impl Into<SharedString>,
        press: Go,
    ) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            tone: Tone::Plain,
            pressed: false,
            disabled: false,
            press,
        }
    }

    /// How it wears its colour; [`Tone::Plain`] where nothing is said.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Whether it stays pressed, as a pause does while it holds.
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }

    /// Whether it cannot be pressed now: faint, and a press on it is no one's — not even the window's drag.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The navigation: a dark slab with the app's pages.
pub struct Rail {
    side: Side,
    pages: Vec<Page>,
    /// The page that stands apart, at the end: the settings.
    apart: Option<Page>,
    /// The page shown, counted with the one apart last.
    chosen: usize,
    /// Where a group begins under a quiet heading: a page's index and the heading.
    sections: Vec<(usize, SharedString)>,
    /// What a screen reader hears of the key that folds the rail, and of the one that opens it again.
    fold_names: (SharedString, SharedString),
    /// Something lives (a microphone open, a recording under way): the rail glows in the accent.
    alive: bool,
    /// How the owner left the rail folded last time, which the shell starts from; `None` lets the room decide.
    folded: Option<bool>,
    /// Told whenever the owner folds or opens the rail by hand, so the app can keep it for the next start.
    on_fold: Option<Folded>,
    /// Below this room the rail folds on every page, whatever its slabs ask.
    fold_below: Option<f32>,
    /// Its keys, above the pages.
    keys: Vec<RailKey>,
}

/// What is told the rail's new fold: `true` folded.
type Folded = Rc<dyn Fn(bool, &mut Window, &mut App)>;
/// Told a slab's width as its owner set it by its seam, or `None` where it went back to sharing the room.
type Resized = Rc<dyn Fn(Option<f32>, &mut Window, &mut App)>;

impl Rail {
    pub fn new() -> Self {
        Self {
            side: Side::Left,
            pages: Vec::new(),
            apart: None,
            chosen: 0,
            sections: Vec::new(),
            fold_names: ("Fold the navigation".into(), "Open the navigation".into()),
            alive: false,
            folded: None,
            on_fold: None,
            fold_below: None,
            keys: Vec::new(),
        }
    }

    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    pub fn pages(mut self, pages: impl IntoIterator<Item = Page>) -> Self {
        self.pages = pages.into_iter().collect();
        self
    }

    pub fn apart(mut self, page: Page) -> Self {
        self.apart = Some(page);
        self
    }

    pub fn chosen(mut self, chosen: usize) -> Self {
        self.chosen = chosen;
        self
    }

    pub fn section(mut self, index: usize, heading: impl Into<SharedString>) -> Self {
        self.sections.push((index, heading.into()));
        self
    }

    /// Whether something lives: the rail then wears the accent's glow (Q4: the accent is for what lives). It does
    /// not move, so it asks nothing of reduced motion; what lives says so in words where it lives, for a screen
    /// reader.
    pub fn alive(mut self, alive: bool) -> Self {
        self.alive = alive;
        self
    }

    /// How the owner folded the rail by hand when the app last ran: the shell starts from it, as if it had just
    /// been folded so. Read once, when the shell first draws; `None` (the default) lets the room decide.
    pub fn folded(mut self, folded: Option<bool>) -> Self {
        self.folded = folded;
        self
    }

    /// Called with the rail's new fold whenever the owner folds or opens it by hand (⌘0, its arrow) — for an app
    /// that keeps it for the next start ([`Self::folded`]). A fold the room makes on its own is not told.
    pub fn on_fold(mut self, on_fold: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_fold = Some(Rc::new(on_fold));
        self
    }

    /// Below `room` px — the window's width less its margins — the rail folds to its icons on every page. Without
    /// it the rail folds wherever the page's slabs stop fitting beside it, and a page of one slab keeps it open at a
    /// width where a page of a list and its detail folds it: it would open and fold as the owner goes from page to
    /// page. An app gives what its widest page needs (the rail open, its slabs' minima and the gaps between). A fold
    /// by hand still wins, and a rail opened by hand still folds where nothing fits.
    pub fn fold_below(mut self, room: f32) -> Self {
        self.fold_below = Some(room);
        self
    }

    /// The keys above the pages: what the app does from every page, seen first. In an open standing rail the first
    /// wears its word and takes the row's room, the others stand round beside it; folded or lying, each is round,
    /// its word in its tooltip and for a screen reader.
    pub fn keys(mut self, keys: impl IntoIterator<Item = RailKey>) -> Self {
        self.keys = keys.into_iter().collect();
        self
    }

    /// The names of the fold key in the app's language: folding, and opening again.
    pub fn fold_names(
        mut self,
        fold: impl Into<SharedString>,
        open: impl Into<SharedString>,
    ) -> Self {
        self.fold_names = (fold.into(), open.into());
        self
    }
}

impl Default for Rail {
    fn default() -> Self {
        Self::new()
    }
}

/// What a slab's ground is painted with; read from the palette as it is drawn, so it follows the appearance, the
/// glass and an app's own colours (Q22) at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Ground {
    /// The slab's ground ([`Palette::slab`]).
    #[default]
    Slab,
    /// A step darker than a slab ([`Palette::deep_slab`]): for a slab that holds one dark figure — a face, a picture
    /// — which a slab's grey would swallow. Its edge, corners and shadow stay a slab's.
    Deep,
}

/// A slab of content.
pub struct Slab {
    id: SharedString,
    content: AnyElement,
    ground: Ground,
    min: f32,
    grow: f32,
    /// Where it may become a drawer: its name and sign on the key that opens it.
    yields: Option<(SharedString, IconName)>,
    /// Where its content is scrolled to, kept by the app.
    scroll: Option<ScrollHandle>,
    /// Whether a drag on it moves the window.
    moves: bool,
    /// Where its owner may set its width: the name of its seam for a screen reader.
    seam: Option<SharedString>,
    /// Its width as the app kept it, px.
    width: Option<f32>,
    resized: Option<Resized>,
}

impl Slab {
    pub fn new(id: impl Into<SharedString>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            ground: Ground::default(),
            min: SLAB_MIN,
            grow: 1.,
            yields: None,
            scroll: None,
            moves: false,
            seam: None,
            width: None,
            resized: None,
        }
    }

    /// What its ground is painted with: a slab's, unless asked for otherwise.
    pub fn ground(mut self, ground: Ground) -> Self {
        self.ground = ground;
        self
    }

    /// The least it can be laid out in, px.
    pub fn min(mut self, min: f32) -> Self {
        self.min = min;
        self
    }

    /// Its share of the room left over.
    pub fn grow(mut self, grow: f32) -> Self {
        self.grow = grow;
        self
    }

    /// Keeps where its content is scrolled to in `handle`: an app can send it back to the top, or ask how far there
    /// is to scroll.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.scroll = Some(handle.clone());
        self
    }

    /// A drag on it moves the window, as one on a float or the rail does; a click stays a click. For a slab that
    /// fills the window alone, with no rail beside it — a stage —, which would leave only the margin to take the
    /// window by.
    pub fn moves_window(mut self) -> Self {
        self.moves = true;
        self
    }

    /// It may leave the row when the window gets narrow: a key named `name` with `icon` then opens it as a drawer.
    pub fn yields(mut self, name: impl Into<SharedString>, icon: IconName) -> Self {
        self.yields = Some((name.into(), icon));
        self
    }

    /// Its owner may set its width: the gap toward its neighbour in the row becomes a seam named `name` for a screen
    /// reader ("Breite der Liste") — the gap after it, or before it where it is the last. The width holds as the
    /// window changes, as far as the other slabs keep their least, and never goes below its own [`Slab::min`]. The
    /// shell keeps it from frame to frame; an app that keeps it beyond the window's life listens with
    /// [`Slab::on_resize`] and gives it back with [`Slab::width`].
    pub fn resizable(mut self, name: impl Into<SharedString>) -> Self {
        self.seam = Some(name.into());
        self
    }

    /// Its width as the app kept it ([`Slab::on_resize`]), px: taken whenever it differs from what the app gave last,
    /// so a width restored after the first frame still arrives.
    pub fn width(mut self, width: Option<f32>) -> Self {
        self.width = width;
        self
    }

    /// Called with its width whenever its owner moves its seam, or with `None` where Enter or a double click on the
    /// seam gave it back to sharing the room.
    pub fn on_resize(
        mut self,
        resized: impl Fn(Option<f32>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.resized = Some(Rc::new(resized));
        self
    }
}

/// A small slab floating over the others, anchored to the window: a pill of keys, a palette, a player.
pub struct Float {
    id: SharedString,
    content: AnyElement,
    anchor: Anchor,
}

impl Float {
    pub fn new(id: impl Into<SharedString>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            anchor: Anchor::TopRight,
        }
    }

    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }
}

/// Where the slabs stood in a frame, and how round: what the glass's mask is made of.
type Spots = Rc<RefCell<Vec<(Bounds<Pixels>, f32)>>>;

/// The mask as last made: the slabs it was made for, in a window of this height.
#[derive(Default, PartialEq)]
struct Masked {
    spots: Vec<(Bounds<Pixels>, f32)>,
    height: f32,
}

/// What the shell keeps from frame to frame.
#[derive(Default)]
struct State {
    /// The owner's own fold of the rail (⌘0, its arrow), which the room never overrides the other way.
    folded_by_hand: Option<bool>,
    /// The drawer open, by its slab's id.
    drawer: Option<SharedString>,
    spots: Spots,
    /// The mask as last made: it is made again only when the slabs moved or the window changed height.
    masked: Masked,
    /// How many frames the mask has waited for the blur.
    mask_tries: u32,
    shadow_dropped: bool,
    background: Option<WindowBackgroundAppearance>,
    /// Where the button went down on the rail or a float: the window moves once the pointer goes on from there.
    pressed_to_move: Option<Point<Pixels>>,
    /// A resize under way: the edge taken hold of, and where it was taken.
    resizing: Option<(ResizeEdge, native::Grip)>,
    /// Where the window's three buttons were put last.
    lights_at: Option<(f32, f32)>,
    /// The widths the owner set by a seam, by the slab's id; a slab without one shares the room.
    widths: HashMap<SharedString, f32>,
    /// The width each resizable slab's app gave last ([`Slab::width`]).
    given: HashMap<SharedString, Option<f32>>,
}

/// The window's three buttons for a rail on `side`: in the rail's head, or in the first slab's head where the rail
/// lies at the bottom.
pub fn titlebar(side: Side) -> TitlebarOptions {
    let (x, y) = match side {
        Side::Left | Side::Top => LIGHTS_IN_RAIL,
        Side::Bottom => LIGHTS_IN_SLAB,
    };
    TitlebarOptions {
        title: None,
        appears_transparent: true,
        traffic_light_position: Some(point(px(x), px(y))),
    }
}

/// Whether this system lets the blur lie only behind the slabs: elsewhere a blurred window would frost its gaps too,
/// so the slabs stay solid over a transparent one (Q6).
pub const MASKED_GLASS: bool = cfg!(target_os = "macos");

/// The window's own background: the system's blur where the glass is on (masked to the slabs), else nothing at all —
/// the desktop shows between the slabs either way.
pub fn background(glass: Glass) -> WindowBackgroundAppearance {
    if glass.on && MASKED_GLASS {
        WindowBackgroundAppearance::Blurred
    } else {
        WindowBackgroundAppearance::Transparent
    }
}

/// Dresses the theme (Graphit or Papier) and keeps the glass where the shell finds it; with a window, its background
/// follows at once.
pub fn dress(appearance: Appearance, glass: Glass, window: Option<&mut Window>, cx: &mut App) {
    match window {
        Some(window) => {
            dress::theme(appearance, glass, Some(&mut *window), cx);
            window.set_background_appearance(background(glass));
        }
        None => dress::theme(appearance, glass, None, cx),
    }
    cx.set_global(Look(glass));
    // The library's typeface, unless the app chose its own (Q12).
    crate::font::install(cx);
}

/// Gives the app's own colours to the grounds of the look (Q22): the rail, the slabs, the cards, the wells, the chosen,
/// the accent — for Graphit and Papier each; what is left `None` stays the library's. The inks follow each ground's
/// lightness. Set once at the start or whenever the app's colours change; every window is drawn anew.
pub fn colours(own: OwnColours, cx: &mut App) {
    cx.set_global(own);
    cx.refresh_windows();
}

/// The shell's keys, inside the shell only: ⌘0 folds or opens the rail, Esc closes an open drawer.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-0", FoldRail, Some(CONTEXT)),
        KeyBinding::new("escape", CloseDrawer, Some(CONTEXT)),
    ]);
}

/// A wrapper without a border that notes where it stands for the glass's mask; what it holds is the surface.
fn noted(wrapper: Div, spots: &Spots, radius: f32) -> Div {
    let spots = Rc::clone(spots);
    wrapper.relative().child(
        canvas(
            move |bounds, _, _| spots.borrow_mut().push((bounds, radius)),
            |_, _, _, _| {},
        )
        // Pinned to the corner: an absolute child otherwise starts inside its parent's padding.
        .absolute()
        .top_0()
        .left_0()
        .size_full(),
    )
}

/// A focus handle kept for `id` from frame to frame.
fn focus_of(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

/// The window described as slabs. See the module.
#[derive(IntoElement)]
pub struct Shell {
    id: ElementId,
    /// The app's focus, held by the shell's root: its keys (⌘0, Esc) count wherever the app's focus is.
    focus: Option<FocusHandle>,
    rail: Option<Rail>,
    slabs: Vec<Slab>,
    floats: Vec<Float>,
}

impl Shell {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            focus: None,
            rail: None,
            slabs: Vec::new(),
            floats: Vec::new(),
        }
    }

    /// Lets the shell's root hold the app's focus `handle`: the shell's keys are bound inside the shell, so with the
    /// focus on an element round it they would never reach it.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }

    pub fn rail(mut self, rail: Rail) -> Self {
        self.rail = Some(rail);
        self
    }

    pub fn slab(mut self, slab: Slab) -> Self {
        self.slabs.push(slab);
        self
    }

    pub fn float(mut self, float: Float) -> Self {
        self.floats.push(float);
        self
    }
}

impl RenderOnce for Shell {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let first_fold = self.rail.as_ref().and_then(|rail| rail.folded);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| State {
            folded_by_hand: first_fold,
            ..State::default()
        });
        let on_fold = self.rail.as_ref().and_then(|rail| rail.on_fold.clone());
        let palette = Palette::of(cx);
        let wanted = background(Glass {
            on: palette.glass,
            ..Glass::default()
        });
        // The window's own: without the system's shadow round its rectangle, its background as the glass asks.
        state.update(cx, |state, _| {
            if !state.shadow_dropped {
                native::drop_system_shadow(window);
                state.shadow_dropped = true;
            }
            if state.background != Some(wanted) {
                window.set_background_appearance(wanted);
                state.background = Some(wanted);
                state.masked = Masked::default();
                state.mask_tries = 0;
            }
            state.spots.borrow_mut().clear();
        });
        let (spots, folded_by_hand, drawer) = {
            let state = state.read(cx);
            (
                Rc::clone(&state.spots),
                state.folded_by_hand,
                state.drawer.clone(),
            )
        };

        let viewport = window.viewport_size();
        let rail_given = self.rail.is_some();
        let side = self.rail.as_ref().map_or(Side::Left, |rail| rail.side);
        let standing = self.rail.is_some() && side == Side::Left;
        let room = f32::from(viewport.width) - 2. * MARGIN;
        // A width the app gives anew wins over the one kept.
        state.update(cx, |state, _| {
            for slab in self.slabs.iter().filter(|slab| slab.seam.is_some()) {
                if state.given.get(&slab.id) != Some(&slab.width) {
                    state.given.insert(slab.id.clone(), slab.width);
                    match slab.width {
                        Some(width) => state.widths.insert(slab.id.clone(), width),
                        None => state.widths.remove(&slab.id),
                    };
                }
            }
        });
        let wants: Vec<Want> = {
            let kept = &state.read(cx).widths;
            self.slabs
                .iter()
                .map(|slab| Want {
                    min: slab.min,
                    grow: slab.grow,
                    yields: slab.yields.is_some(),
                    width: slab.seam.as_ref().and(kept.get(&slab.id).copied()),
                })
                .collect()
        };
        let rail_room = standing.then_some((RAIL_OPEN, RAIL_FOLDED));
        let fold_below = self.rail.as_ref().and_then(|rail| rail.fold_below);
        let wanted = fold_wanted(folded_by_hand, room, fold_below);
        let mut laid = arrange(room, GAP, rail_room, wanted, &wants);
        // Drawers need their keys at the window's right: the row gives up that room and is shared again.
        if laid.widths.iter().any(Option::is_none) {
            laid = arrange(room - DRAWER_KEYS_ROOM, GAP, rail_room, wanted, &wants);
        }
        // A rail lying at the top or bottom folds to its icons when its names do not fit, or when the owner asks.
        let folded = if standing {
            laid.folded
        } else {
            let (pages, keys) = self.rail.as_ref().map_or((0, 0), |rail| {
                (
                    rail.pages.len() + usize::from(rail.apart.is_some()),
                    rail.keys.len(),
                )
            });
            // Each key and the gap after it: the last gap is the room before the pages.
            let keys_room = keys as f32 * (ROW + KEYS_GAP);
            let needed = LIGHTS_ROOM + keys_room + pages as f32 * LYING_PAGE + FOLD_KEY;
            folded_by_hand == Some(true) || (folded_by_hand.is_none() && needed > room)
        };

        // In a folded standing rail the three buttons stand in its middle; with the rail at the foot, in the first
        // slab; elsewhere in the rail. Set each time the side changes, also while the window is open.
        if self.rail.is_some() {
            let lights = if side == Side::Bottom {
                LIGHTS_IN_SLAB
            } else if standing && folded {
                let width = native::lights_width(window).unwrap_or(LIGHTS_WIDTH);
                (MARGIN + (RAIL_FOLDED - width) / 2., LIGHTS_IN_RAIL.1)
            } else {
                LIGHTS_IN_RAIL
            };
            state.update(cx, |state, _| {
                if state.lights_at != Some(lights) {
                    #[cfg(target_os = "macos")]
                    window.set_traffic_light_position(point(px(lights.0), px(lights.1)));
                    state.lights_at = Some(lights);
                }
            });
        }

        let spare = laid.spare;
        // What the slabs holding an owner's width take beyond their least: a slab can grow only into the rest.
        let owners: Vec<f32> = {
            let kept = &state.read(cx).widths;
            self.slabs
                .iter()
                .zip(&laid.widths)
                .map(|(slab, width)| match width {
                    Some(width) if slab.seam.is_some() && kept.contains_key(&slab.id) => {
                        width - slab.min
                    }
                    _ => 0.,
                })
                .collect()
        };
        let held: f32 = owners.iter().sum();
        let mut row_slabs: Vec<AnyElement> = Vec::new();
        let mut in_row: Vec<InRow> = Vec::new();
        let mut row_width = 0.;
        let mut drawers: Vec<(SharedString, SharedString, IconName)> = Vec::new();
        let mut open_drawer: Option<(f32, AnyElement)> = None;
        let mut drawer_in_row = false;
        for ((slab, width), own) in self.slabs.into_iter().zip(laid.widths).zip(owners) {
            let first = row_slabs.is_empty();
            let lights = first && side == Side::Bottom && self.rail.is_some();
            match width {
                Some(width) => {
                    drawer_in_row |= drawer.as_ref() == Some(&slab.id);
                    row_width += width + if first { 0. } else { GAP };
                    in_row.push(InRow {
                        id: slab.id.clone(),
                        name: slab.seam.clone(),
                        width,
                        least: slab.min,
                        most: slab.min + spare - (held - own),
                        resized: slab.resized.clone(),
                    });
                    row_slabs.push(
                        slab_view(slab, Some(width), lights, &palette, &spots, &state)
                            .into_any_element(),
                    );
                }
                None => {
                    let (name, icon) = slab
                        .yields
                        .clone()
                        .unwrap_or_else(|| (SharedString::default(), IconName::PanelRight));
                    drawers.push((slab.id.clone(), name, icon));
                    if drawer.as_ref() == Some(&slab.id) {
                        let min = slab.min;
                        let view = slab_view(slab, None, false, &palette, &spots, &state)
                            .shadow(palette.float_shadow())
                            .into_any_element();
                        open_drawer = Some((min, view));
                    }
                }
            }
        }
        // A drawer whose slab is back in the row is closed: it does not open again by itself when the window narrows.
        if drawer_in_row {
            state.update(cx, |state, _| state.drawer = None);
        }

        let rail_width = if !standing {
            0.
        } else if folded {
            RAIL_FOLDED + GAP
        } else {
            RAIL_OPEN + GAP
        };
        let keys_room = if drawers.is_empty() {
            0.
        } else {
            DRAWER_KEYS_ROOM
        };
        // Only a row wider than its room scrolls: a scroller clips, and would cut the slabs' shadows.
        let scrolls = rail_width + row_width + keys_room > room + 0.5;
        let seams = Rc::new(seams_of(&in_row));
        let mut row_children: Vec<AnyElement> = Vec::new();
        for (index, slab) in row_slabs.into_iter().enumerate() {
            if index > 0 {
                row_children.push(match seams.iter().find(|seam| seam.after == index - 1) {
                    Some(seam) => seam_view(seam, &palette, &state, window, cx),
                    None => div().flex_none().w(px(GAP)).into_any_element(),
                });
            }
            row_children.push(slab);
        }
        let drag_state = state.clone();
        let row = h_flex()
            .id((self.id.clone(), "row"))
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .items_stretch()
            .when(scrolls, |row| row.overflow_x_scroll())
            .mr(px(keys_room))
            .children(row_children)
            .on_drag_move::<SeamDragged>(move |event, window, cx| {
                let Some(seam) = seams.iter().find(|seam| seam.slab.id == event.drag(cx).0) else {
                    return;
                };
                // Where the pointer stands from the seam's middle: the seam follows it, the slab grows or yields.
                let moved = f32::from(event.event.position.x - event.bounds.origin.x) - seam.middle;
                let width = seam.slab.width + seam.toward * moved;
                set_width(&drag_state, &seam.slab, Some(width), window, cx);
            });
        let rail = self
            .rail
            .map(|rail| rail_view(rail, folded, &palette, &spots, &state, window, cx));
        let body = match (side, rail) {
            (_, None) => h_flex().size_full().p(px(MARGIN)).child(row),
            (Side::Left, Some(rail)) => h_flex()
                .size_full()
                .items_stretch()
                .p(px(MARGIN))
                .gap(px(GAP))
                .child(rail)
                .child(row),
            (Side::Top, Some(rail)) => v_flex()
                .size_full()
                .p(px(MARGIN))
                .gap(px(GAP))
                .child(rail)
                .child(row),
            (Side::Bottom, Some(rail)) => v_flex()
                .size_full()
                .p(px(MARGIN))
                .gap(px(GAP))
                .child(row)
                .child(rail),
        };

        let floats: Vec<AnyElement> = self
            .floats
            .into_iter()
            .map(|float| float_view(float, &palette, &spots, &state).into_any_element())
            .collect();
        let handles = (!drawers.is_empty()).then(|| {
            drawer_keys(
                drawers,
                drawer.clone(),
                &palette,
                &spots,
                &state,
                window,
                cx,
            )
        });
        let widest = (f32::from(viewport.width) - 2. * MARGIN - DRAWER_KEYS_ROOM).max(0.);
        let open = open_drawer.map(|(width, view)| {
            div()
                .absolute()
                .top(px(MARGIN))
                .bottom(px(MARGIN))
                .right(px(MARGIN + DRAWER_KEYS_ROOM))
                .w(px(width.min(widest)))
                .flex()
                .child(view)
        });

        let glass = palette.glass && MASKED_GLASS;
        let height = f32::from(viewport.height);
        let has_rail = rail_given;
        let (fold_state, close_state, gap_state, mask_state) =
            (state.clone(), state.clone(), state.clone(), state.clone());
        let resizing = state.read(cx).resizing.map(|(edge, _)| edge);
        // Windows resizes no window of GPUI's from its inside: no grips there, the margin stays a gap.
        // Nor in full screen, where the window has no size of its own.
        let grips = if cfg!(target_os = "windows") || window.is_fullscreen() {
            Vec::new()
        } else {
            grips(&state, &palette)
        };
        let release_state = state.clone();
        let follow = resizing.map(|edge| following(edge, &state));
        div()
            .id(self.id)
            .key_context(CONTEXT)
            .when_some(self.focus, |root, focus| root.track_focus(&focus))
            .relative()
            .size_full()
            .text_color(palette.ink)
            // A release anywhere ends a press that might have moved the window, wherever the press was.
            .capture_any_mouse_up(move |_, _, cx| {
                release_state.update(cx, |state, _| state.pressed_to_move = None);
            })
            .on_action(move |_: &FoldRail, window, cx| {
                if !has_rail {
                    cx.propagate();
                    return;
                }
                fold_state.update(cx, |state, cx| {
                    state.folded_by_hand = Some(!folded);
                    cx.notify();
                });
                if let Some(on_fold) = &on_fold {
                    on_fold(!folded, window, cx);
                }
            })
            .on_action(move |_: &CloseDrawer, _, cx| {
                let closed = close_state.update(cx, |state, cx| {
                    let closed = state.drawer.take().is_some();
                    if closed {
                        cx.notify();
                    }
                    closed
                });
                // Nothing to close: Esc goes on to the app.
                if !closed {
                    cx.propagate();
                }
            })
            // A gap belongs to the window (Q17): a click there closes a drawer, a drag moves the window.
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                let had = gap_state.update(cx, |state, cx| {
                    let had = state.drawer.take().is_some();
                    if had {
                        cx.notify();
                    }
                    had
                });
                if !had {
                    window.start_window_move();
                }
            })
            .child(body)
            .children(grips)
            .children(floats)
            // Toasts stand over the slabs and the floats; a dialog, deferred, stands over them.
            .child(crate::parts::ToastHost)
            .children(handles)
            .children(open)
            .children(follow)
            // Last: every slab has noted where it stands this frame; the blur is masked to them.
            .when(glass, |root| {
                root.child(
                    canvas(
                        |_, _, _| {},
                        move |_, _, window, cx| mask(&mask_state, height, window, cx),
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
            })
    }
}

/// A slab as it stands in the row, for the seams beside it.
#[derive(Clone)]
struct InRow {
    id: SharedString,
    /// The name of its seam, where its owner may set its width.
    name: Option<SharedString>,
    width: f32,
    /// The least and the most it can be given in the row, px.
    least: f32,
    most: f32,
    resized: Option<Resized>,
}

/// A gap in the row that sets a slab's width.
#[derive(Clone)]
struct Seam {
    /// The gap after the row's slab with this index.
    after: usize,
    /// Where the gap's middle stands from the row's start, px.
    middle: f32,
    /// Which way the slab grows as the seam moves right: 1 for the slab before it, −1 for the one after it.
    toward: f32,
    slab: InRow,
}

/// What a drag of a seam carries: the id of the slab it sets.
#[derive(Clone)]
struct SeamDragged(SharedString);

impl Render for SeamDragged {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// The seams of a row: a resizable slab's gap after it, or before it where it is the last and the gap is not taken.
fn seams_of(row: &[InRow]) -> Vec<Seam> {
    let mut seams: Vec<Seam> = Vec::new();
    let mut start = 0.;
    for (index, slab) in row.iter().enumerate() {
        let end = start + slab.width;
        let last = index + 1 == row.len();
        if slab.name.is_some() && !last {
            seams.push(Seam {
                after: index,
                middle: end + GAP / 2.,
                toward: 1.,
                slab: slab.clone(),
            });
        } else if slab.name.is_some()
            && index > 0
            && seams.iter().all(|seam| seam.after != index - 1)
        {
            seams.push(Seam {
                after: index - 1,
                middle: start - GAP / 2.,
                toward: -1.,
                slab: slab.clone(),
            });
        }
        start = end + GAP;
    }
    seams
}

/// Sets the width the owner gave `slab`, held between its least and its most, and tells the app; `None` gives it back
/// to sharing the room.
fn set_width(
    state: &Entity<State>,
    slab: &InRow,
    width: Option<f32>,
    window: &mut Window,
    cx: &mut App,
) {
    let width = width.map(|width| width.clamp(slab.least, slab.most.max(slab.least)));
    let kept = state.read(cx).widths.get(&slab.id).copied();
    // A kept width wider than the window allows stays where a key or a drag asks for no more than is shown.
    if kept == width || (kept.is_some() && width == Some(slab.width)) {
        return;
    }
    state.update(cx, |state, cx| {
        match width {
            Some(width) => state.widths.insert(slab.id.clone(), width),
            None => state.widths.remove(&slab.id),
        };
        cx.notify();
    });
    if let Some(resized) = &slab.resized {
        resized(width, window, cx);
    }
}

/// The width a key asks of a seam's slab, `Some(None)` for sharing the room again, or `None` for a key that does
/// not move the seam. ← → move the seam a step, Home and End to the left and right end.
fn seam_keyed(key: &str, long: bool, seam: &Seam) -> Option<Option<f32>> {
    let step = if long { SEAM_LONG_STEP } else { SEAM_STEP };
    let slab = &seam.slab;
    let (left, right) = if seam.toward > 0. {
        (slab.least, slab.most)
    } else {
        (slab.most, slab.least)
    };
    Some(Some(match key {
        "left" => slab.width - seam.toward * step,
        "right" => slab.width + seam.toward * step,
        "home" => left,
        "end" => right,
        "enter" => return Some(None),
        _ => return None,
    }))
}

/// A seam between two slabs: a gap that shows a grip where the pointer or the keyboard is on it.
fn seam_view(
    seam: &Seam,
    palette: &Palette,
    state: &Entity<State>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = ElementId::Name(SharedString::from(format!("seam:{}", seam.slab.id)));
    let focus = focus_of(&id, window, cx).tab_stop(true);
    let focused = focus.is_focused(window);
    let slab = &seam.slab;
    let (keys, keyed_state) = (seam.clone(), state.clone());
    let (twice, twice_state) = (seam.slab.clone(), state.clone());
    let (more, more_state) = (seam.clone(), state.clone());
    let (less, less_state) = (seam.clone(), state.clone());
    div()
        .id(id)
        .group("shell-seam")
        .flex_none()
        .w(px(GAP))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        // Never fully clear: on macOS a press there would go to the window underneath.
        .bg(palette.grip_ground())
        .cursor_col_resize()
        .role(Role::Splitter)
        .aria_orientation(Orientation::Vertical)
        .aria_label(slab.name.clone().unwrap_or_default())
        .aria_numeric_value(f64::from(slab.width))
        .aria_min_numeric_value(f64::from(slab.least))
        .aria_max_numeric_value(f64::from(slab.most.max(slab.least)))
        .track_focus(&focus)
        .keyed_ring(focused, window, cx)
        .child(
            div()
                .rounded_full()
                .bg(palette.quiet)
                .w(px(SEAM_GRIP.0))
                .h(px(SEAM_GRIP.1))
                .invisible()
                .group_hover("shell-seam", |grip| grip.visible())
                .when(focused, |grip| grip.visible()),
        )
        // A press on the seam is the seam's: it moves no window. Stopping it also stops GPUI's own focusing. It is
        // still a gap: it closes an open drawer, as every gap does.
        .on_mouse_down(MouseButton::Left, {
            let (focus, closing) = (focus.clone(), state.clone());
            move |_, window, cx| {
                window.focus(&focus, cx);
                cx.stop_propagation();
                closing.update(cx, |state, cx| {
                    if state.drawer.take().is_some() {
                        cx.notify();
                    }
                });
            }
        })
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            if event.click_count() == 2 {
                set_width(&twice_state, &twice, None, window, cx);
            }
        })
        .on_drag(SeamDragged(slab.id.clone()), |dragged, _, _, cx| {
            cx.new(|_| dragged.clone())
        })
        .on_key_down(move |event, window, cx| {
            let modifiers = event.keystroke.modifiers;
            if modifiers.control || modifiers.alt || modifiers.platform {
                return;
            }
            if let Some(width) = seam_keyed(event.keystroke.key.as_str(), modifiers.shift, &keys) {
                cx.stop_propagation();
                set_width(&keyed_state, &keys.slab, width, window, cx);
            }
        })
        .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
            // A screen reader's more is a wider slab, whichever side of it the seam stands.
            let way = if more.toward > 0. { "right" } else { "left" };
            if let Some(width) = seam_keyed(way, false, &more) {
                set_width(&more_state, &more.slab, width, window, cx);
            }
        })
        .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
            let way = if less.toward > 0. { "left" } else { "right" };
            if let Some(width) = seam_keyed(way, false, &less) {
                set_width(&less_state, &less.slab, width, window, cx);
            }
        })
        .into_any_element()
}

/// The cursor that shows a window can be resized at `edge`.
fn resize_cursor(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

/// The grips round the window, in the margin: an edge resizes it, a corner both ways, and the cursor says so. On
/// macOS the shell resizes the window itself — without its shadow it has no edge the system takes hold of.
fn grips(state: &Entity<State>, palette: &Palette) -> Vec<AnyElement> {
    let ground = palette.grip_ground();
    let edges = [
        ResizeEdge::Top,
        ResizeEdge::Bottom,
        ResizeEdge::Left,
        ResizeEdge::Right,
        ResizeEdge::TopLeft,
        ResizeEdge::TopRight,
        ResizeEdge::BottomLeft,
        ResizeEdge::BottomRight,
    ];
    edges
        .into_iter()
        .map(|edge| {
            let place = div().absolute();
            let place = match edge {
                ResizeEdge::Top => place
                    .top_0()
                    .left(px(CORNER_GRIP))
                    .right(px(CORNER_GRIP))
                    .h(px(EDGE_GRIP)),
                ResizeEdge::Bottom => place
                    .bottom_0()
                    .left(px(CORNER_GRIP))
                    .right(px(CORNER_GRIP))
                    .h(px(EDGE_GRIP)),
                ResizeEdge::Left => place
                    .left_0()
                    .top(px(CORNER_GRIP))
                    .bottom(px(CORNER_GRIP))
                    .w(px(EDGE_GRIP)),
                ResizeEdge::Right => place
                    .right_0()
                    .top(px(CORNER_GRIP))
                    .bottom(px(CORNER_GRIP))
                    .w(px(EDGE_GRIP)),
                ResizeEdge::TopLeft => place.top_0().left_0(),
                ResizeEdge::TopRight => place.top_0().right_0(),
                ResizeEdge::BottomLeft => place.bottom_0().left_0(),
                ResizeEdge::BottomRight => place.bottom_0().right_0(),
            };
            let corner = !matches!(
                edge,
                ResizeEdge::Top | ResizeEdge::Bottom | ResizeEdge::Left | ResizeEdge::Right
            );
            let state = state.clone();
            place
                .when(corner, |grip| grip.size(px(CORNER_GRIP)))
                // Never fully clear: on macOS a click there would go to the window underneath.
                .bg(ground)
                .cursor(resize_cursor(edge))
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    match native::grip(window) {
                        Some(grip) => state.update(cx, |state, cx| {
                            state.resizing = Some((edge, grip));
                            cx.notify();
                        }),
                        None => window.start_window_resize(edge),
                    }
                })
                .into_any_element()
        })
        .collect()
}

/// While a resize is under way: the cursor over the whole window, and the window following the pointer — wherever it
/// goes, out of the window too — until the button comes up.
fn following(edge: ResizeEdge, state: &Entity<State>) -> AnyElement {
    let state = state.clone();
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .cursor(resize_cursor(edge))
        .child(
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let moving = state.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        let Some((edge, grip)) = moving.read(cx).resizing else {
                            return;
                        };
                        if event.pressed_button != Some(MouseButton::Left) {
                            moving.update(cx, |state, cx| {
                                state.resizing = None;
                                cx.notify();
                            });
                            return;
                        }
                        native::resize(window, grip, edge, LEAST_WINDOW, cx);
                    });
                    let ending = state.clone();
                    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                        if phase == DispatchPhase::Capture {
                            ending.update(cx, |state, cx| {
                                state.resizing = None;
                                cx.notify();
                            });
                        }
                    });
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// Masks the blur to the slabs noted this frame, if they moved or the window changed height; waits for the blur some
/// frames after the window opens, and gives up on a window that has none.
fn mask(state: &Entity<State>, height: f32, window: &mut Window, cx: &mut App) {
    let (spots, unchanged, tries) = {
        let state = state.read(cx);
        let spots = state.spots.borrow().clone();
        let unchanged = state.masked.spots == spots && state.masked.height == height;
        (spots, unchanged, state.mask_tries)
    };
    if unchanged || tries >= MASK_TRIES {
        return;
    }
    if native::mask_blur(window, &spots, height) {
        state.update(cx, |state, _| {
            state.masked = Masked { spots, height };
            state.mask_tries = 0;
        });
    } else {
        state.update(cx, |state, _| state.mask_tries += 1);
        window.request_animation_frame();
    }
}

/// A slab with its content, scrolling by itself; `width` in the row, or as wide as it is given (a drawer).
fn slab_view(
    slab: Slab,
    width: Option<f32>,
    lights: bool,
    palette: &Palette,
    spots: &Spots,
    state: &Entity<State>,
) -> Div {
    let Slab {
        id,
        content,
        ground,
        scroll,
        moves,
        ..
    } = slab;
    let wrapper = div()
        .h_full()
        .flex_none()
        .when_some(width, |slab, width| slab.w(px(width)))
        .when(width.is_none(), |slab| slab.size_full())
        // A click on a slab is the slab's: it moves no window and closes no drawer.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    let surface = div()
        .size_full()
        .bg(match ground {
            Ground::Slab => palette.slab,
            Ground::Deep => palette.deep_slab(),
        })
        .border_1()
        .border_color(palette.slab_edge)
        .rounded(px(SLAB_RADIUS))
        .shadow(palette.slab_shadow())
        .child(
            div()
                .id(id)
                .size_full()
                .overflow_y_scroll()
                .when_some(scroll, |content, scroll| content.track_scroll(&scroll))
                .p(px(SLAB_PADDING))
                // With the rail at the bottom, the first slab's head holds the window's three buttons.
                .when(lights, |content| content.pt(px(SLAB_PADDING + LIGHTS_HEAD)))
                .child(content),
        );
    let surface = if moves {
        moves_window(surface, state)
    } else {
        surface
    };
    noted(wrapper, spots, SLAB_RADIUS).child(surface)
}

fn float_view(float: Float, palette: &Palette, spots: &Spots, state: &Entity<State>) -> Div {
    let place = div().absolute();
    let place = match float.anchor {
        Anchor::TopRight => place.top(px(FLOAT_EDGE)).right(px(FLOAT_INSET)),
        Anchor::TopLeft => place.top(px(FLOAT_EDGE)).left(px(FLOAT_INSET)),
        Anchor::Top => place
            .top(px(FLOAT_EDGE))
            .left_0()
            .right_0()
            .flex()
            .justify_center(),
        Anchor::BottomRight => place.bottom(px(FLOAT_EDGE)).right(px(FLOAT_INSET)),
        Anchor::BottomLeft => place.bottom(px(FLOAT_EDGE)).left(px(FLOAT_INSET)),
        Anchor::Bottom => place
            .bottom(px(FLOAT_EDGE))
            .left_0()
            .right_0()
            .flex()
            .justify_center(),
    };
    let surface = div()
        .id(float.id)
        .bg(palette.card)
        .border_1()
        .border_color(palette.slab_edge)
        .rounded_full()
        .shadow(palette.float_shadow())
        .text_color(palette.card_ink)
        // A float lying over a grip of the window's edge is the float's: its cursor, not the grip's.
        .cursor_default()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    let surface = moves_window(surface, state).child(OnCard::new(float.content));
    place.child(noted(div(), spots, PILL_RADIUS).child(surface))
}

/// The keys that open the slabs that became drawers: a small float at the window's right edge.
fn drawer_keys(
    drawers: Vec<(SharedString, SharedString, IconName)>,
    open: Option<SharedString>,
    palette: &Palette,
    spots: &Spots,
    state: &Entity<State>,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let keys: Vec<AnyElement> = drawers
        .into_iter()
        .map(|(id, name, icon)| {
            let here = open.as_ref() == Some(&id);
            let state = state.clone();
            let target = id.clone();
            let key_id = ElementId::Name(SharedString::from(format!("drawer-key:{id}")));
            let focus = focus_of(&key_id, window, cx);
            let focused = focus.is_focused(window);
            let tip = name.clone();
            BaseButton::new(key_id)
                .selected(here)
                .track_focus(&focus)
                .accessibility_label(name)
                .size(px(DRAWER_KEY))
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .when(here, |key| key.bg(palette.chosen))
                .when(!here, |key| key.hover(|key| key.bg(palette.well)))
                .keyed_ring(focused, window, cx)
                .tooltip(move |window, cx| crate::parts::Tip::new(tip.clone()).build(window, cx))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    state.update(cx, |state, cx| {
                        state.drawer = if state.drawer.as_ref() == Some(&target) {
                            None
                        } else {
                            Some(target.clone())
                        };
                        cx.notify();
                    });
                })
                .child(Icon::new(icon).size_4().text_color(if here {
                    palette.chosen_ink
                } else {
                    palette.card_ink
                }))
                .into_any_element()
        })
        .collect();
    let surface = v_flex()
        .p(px(DRAWER_KEYS_PADDING))
        .gap(px(2.))
        .bg(palette.card)
        .border_1()
        .border_color(palette.slab_edge)
        .rounded_full()
        .shadow(palette.float_shadow())
        // Between its keys it is the float's: no window moves, no drawer closes.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .children(keys);
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .right(px(MARGIN))
        .flex()
        .items_center()
        .child(noted(div(), spots, PILL_RADIUS).child(surface))
}

/// Whether the press now under way belongs to a part that drags without a drag of GPUI's — words selected in a
/// field, a slider's track —: then the float it lies in stays where it is ([`hold_still`]).
struct Still(bool);

impl Global for Still {}

/// Keeps the window where it is for the press now under way: a part calls this when it is pressed and goes on to
/// take the pointer's moves itself, so the float it lies in does not move the window (Q10) under it.
pub fn hold_still(cx: &mut App) {
    cx.set_global(Still(true));
}

/// Lets `surface` move the window (Q10) wherever it is pressed — on its empty part and on its keys alike — once the
/// pointer goes on with the button held: a click stays the key's, since moving the window at once would swallow it.
/// A part in it that drags by itself (a slider) keeps the window where it is: while a drag is under way the window
/// does not move.
fn moves_window<E: InteractiveElement>(surface: E, state: &Entity<State>) -> E {
    let (down, moved) = (state.clone(), state.clone());
    surface
        .capture_any_mouse_down(move |event, _, cx| {
            if event.button == MouseButton::Left {
                cx.set_global(Still(false));
                down.update(cx, |state, _| state.pressed_to_move = Some(event.position));
            }
        })
        .on_mouse_move(move |event, window, cx| {
            let Some(from) = moved.read(cx).pressed_to_move else {
                return;
            };
            let still = cx.try_global::<Still>().is_some_and(|still| still.0);
            if event.pressed_button != Some(MouseButton::Left) || cx.has_active_drag() || still {
                moved.update(cx, |state, _| state.pressed_to_move = None);
                return;
            }
            let distance =
                (f32::from(event.position.x - from.x)).hypot(f32::from(event.position.y - from.y));
            if distance > DRAG_THRESHOLD {
                moved.update(cx, |state, _| state.pressed_to_move = None);
                window.start_window_move();
            }
        })
}

/// The rail: open (icons with their names), folded (icons, the name small under each), or lying (a row).
fn rail_view(
    rail: Rail,
    folded: bool,
    palette: &Palette,
    spots: &Spots,
    state: &Entity<State>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let lying = rail.side != Side::Left;
    let alive = rail.alive;
    let chosen = rail.chosen;
    let count = rail.pages.len();
    let sections = rail.sections;
    let fold_key = {
        let state = state.clone();
        let on_fold = rail.on_fold.clone();
        let id = ElementId::Name("rail-fold".into());
        let focus = focus_of(&id, window, cx);
        let focused = focus.is_focused(window);
        let name = if folded {
            rail.fold_names.1.clone()
        } else {
            rail.fold_names.0.clone()
        };
        BaseButton::new(id)
            .track_focus(&focus)
            .accessibility_label(name)
            .flex_none()
            .size(px(FOLD_KEY))
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .bg(palette.rail_ring)
            .hover(|key| key.bg(palette.rail_wash))
            .keyed_ring(focused, window, cx)
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                state.update(cx, |state, cx| {
                    state.folded_by_hand = Some(!folded);
                    cx.notify();
                });
                if let Some(on_fold) = &on_fold {
                    on_fold(!folded, window, cx);
                }
            })
            .child(
                Icon::new(if folded {
                    IconName::ChevronRight
                } else {
                    IconName::ChevronLeft
                })
                .size_3p5()
                .text_color(palette.rail_quiet),
            )
    };
    let mut row = |index: usize, page: Page| -> AnyElement {
        let here = index == chosen;
        let pick = page.pick;
        let id = ElementId::Name(SharedString::from(format!("rail-page:{index}")));
        let focus = focus_of(&id, window, cx);
        let focused = focus.is_focused(window);
        let named = match &page.waiting {
            Some((_, named)) => SharedString::from(format!("{}, {named}", page.label)),
            None => page.label.clone(),
        };
        let sign = div()
            .flex_none()
            .size(px(SIGN))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(if here {
                palette.rail_chosen
            } else {
                palette.rail_ring
            })
            .child(Icon::new(page.icon).size_3p5().text_color(if here {
                palette.rail_chosen_ink
            } else {
                palette.rail_quiet
            }));
        let colour = if here {
            palette.rail_ink
        } else {
            palette.rail_quiet
        };
        let count = page.waiting.map(|(count, _)| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .h(px(COUNT))
                .min_w(px(COUNT))
                .px(px(5.))
                .rounded_full()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .bg(palette.accent)
                .text_color(palette.accent_ink)
                .child(count)
        });
        let tip = page.tip;
        let base = BaseButton::new(id)
            .selected(here)
            .track_focus(&focus)
            .accessibility_label(named)
            .when_some(tip, |row, (text, keys)| {
                row.tooltip(move |window, cx| {
                    let tip = crate::parts::Tip::new(text.clone());
                    match &keys {
                        Some(keys) => tip.keys(keys.clone()),
                        None => tip,
                    }
                    .build(window, cx)
                })
            })
            .cursor_pointer()
            .text_color(colour)
            .keyed_ring(focused, window, cx)
            // A page's click is its own: nothing under the rail gets it too.
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                pick(window, cx);
            });
        if folded && !lying {
            // The folded rail: the sign, its name small under it.
            base.w_full()
                .py(px(6.))
                .flex_col()
                .justify_center()
                .gap(px(4.))
                .rounded(px(14.))
                .hover(|row| row.bg(palette.rail_wash))
                .child(div().relative().child(sign).children(count.map(|count| {
                    div()
                        .absolute()
                        .top(px(COUNT_OFFSET.0))
                        .right(px(COUNT_OFFSET.1))
                        .child(count)
                })))
                .child(
                    div()
                        .text_size(px(10.))
                        .line_height(px(12.))
                        .max_w(px(RAIL_FOLDED - FOLDED_NAME_INSET))
                        .truncate()
                        .child(page.label),
                )
                .into_any_element()
        } else if folded {
            base.size(px(ROW))
                .justify_center()
                .rounded_full()
                .when(here, |row| row.bg(palette.rail_wash))
                .child(sign)
                .into_any_element()
        } else {
            base.h(px(ROW))
                .when(!lying, |row| row.w_full())
                .pl(px(5.))
                .pr(px(12.))
                .justify_start()
                .gap(px(10.))
                .rounded_full()
                .text_sm()
                .when(here, |row| row.bg(palette.rail_wash))
                .when(!here, |row| row.hover(|row| row.bg(palette.rail_wash)))
                .child(sign)
                .child(div().flex_1().min_w_0().truncate().child(page.label))
                .children(count)
                .into_any_element()
        }
    };
    let mut pages: Vec<AnyElement> = Vec::new();
    for (index, page) in rail.pages.into_iter().enumerate() {
        if !lying
            && !folded
            && let Some((_, heading)) = sections.iter().find(|(at, _)| *at == index)
        {
            pages.push(
                div()
                    .pt(px(10.))
                    .px(px(12.))
                    .pb(px(4.))
                    .text_xs()
                    .text_color(palette.rail_quiet)
                    .child(heading.clone())
                    .into_any_element(),
            );
        }
        pages.push(row(index, page));
    }
    let apart = rail.apart.map(|page| row(count, page));
    let keys = rail_keys(rail.keys, folded, lying, palette, window, cx);
    // The rail's head: room for the window's three buttons.
    let head = div().flex_none().flex().items_center();
    let surface = div()
        .size_full()
        .bg(linear_gradient(
            180.,
            linear_color_stop(palette.rail_top, 0.),
            linear_color_stop(palette.rail_bottom, 1.),
        ))
        .border_1()
        .border_color(if alive {
            palette.alive_edge()
        } else {
            palette.rail_edge
        })
        .rounded(px(SLAB_RADIUS))
        .shadow(if alive {
            palette.alive_shadow()
        } else {
            palette.slab_shadow()
        })
        .p(px(10.))
        .flex()
        .gap(px(4.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
    // The whole rail moves the window, its empty part and its pages alike.
    let surface = moves_window(surface, state);
    let surface = if lying {
        surface
            .flex_row()
            .items_center()
            .when(rail.side == Side::Top, |rail| {
                rail.child(head.w(px(LIGHTS_ROOM)).h_full())
            })
            .children(keys)
            .children(pages)
            .child(div().flex_1())
            .children(apart)
            .child(fold_key)
    } else if folded {
        surface
            .flex_col()
            .items_center()
            .child(head.w_full().h(px(HEAD)))
            .child(div().pb(px(8.)).child(fold_key))
            .when_some(keys, |rail, keys| rail.child(keys.pb(px(KEYS_BELOW))))
            .children(pages)
            .child(div().flex_1())
            .children(apart)
    } else {
        surface
            .flex_col()
            .child(
                head.w_full()
                    .h(px(HEAD))
                    .justify_end()
                    .pr(px(4.))
                    .child(fold_key),
            )
            .when_some(keys, |rail, keys| rail.child(keys.pb(px(KEYS_BELOW))))
            .children(pages)
            .child(div().flex_1())
            .children(apart)
    };
    let width = if lying {
        None
    } else if folded {
        Some(RAIL_FOLDED)
    } else {
        Some(RAIL_OPEN)
    };
    noted(
        div()
            .flex_none()
            .when_some(width, |rail, width| rail.w(px(width)).h_full())
            .when(width.is_none(), |rail| rail.w_full().h(px(RAIL_LYING))),
        spots,
        SLAB_RADIUS,
    )
    .child(surface)
    .into_any_element()
}

/// The rail's keys in a row — or a column in a folded standing rail —: `None` where it has none. Folded or lying,
/// each is its icon alone; in an open standing rail the first wears its word and stretches.
fn rail_keys(
    keys: Vec<RailKey>,
    folded: bool,
    lying: bool,
    palette: &Palette,
    window: &mut Window,
    cx: &mut App,
) -> Option<Div> {
    if keys.is_empty() {
        return None;
    }
    let round = folded || lying;
    let laid: Vec<AnyElement> = keys
        .into_iter()
        .enumerate()
        .map(|(index, key)| {
            let worded = !round && index == 0;
            let id = ElementId::Name(SharedString::from(format!("rail-key:{}", key.id)));
            let focus = focus_of(&id, window, cx);
            let focused = focus.is_focused(window);
            let (ground, ink) = match key.tone {
                Tone::Primary => (palette.accent, palette.accent_ink),
                Tone::Grave => (palette.danger, ink_on(palette.danger)),
                Tone::Plain if key.pressed => (palette.rail_chosen, palette.rail_chosen_ink),
                Tone::Plain => (palette.rail_ring, palette.rail_quiet),
            };
            let (hover, held) = (veiled(ground, HOVER_VEIL), veiled(ground, PRESS_VEIL));
            let press = key.press;
            let tip = key.label.clone();
            BaseButton::new(id)
                .selected(key.pressed)
                .disabled(key.disabled)
                .track_focus(&focus)
                .accessibility_label(key.label.clone())
                .h(px(ROW))
                .flex_none()
                .rounded_full()
                .bg(ground)
                .text_color(ink)
                .when(key.disabled, |key| {
                    key.opacity(DISABLED)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                })
                .when(!key.disabled, |key| {
                    key.cursor_pointer()
                        .hover(move |style| style.bg(hover))
                        .active(move |style| style.bg(held))
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            press(window, cx);
                        })
                })
                .keyed_ring(focused, window, cx)
                .child(Icon::new(key.icon).size_4().text_color(ink))
                .map(|key| {
                    if worded {
                        key.flex_1()
                            .min_w_0()
                            .justify_center()
                            .gap(px(KEY_ICON_GAP))
                            .px(px(KEY_SIDE))
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(div().min_w_0().truncate().child(tip))
                    } else {
                        key.w(px(ROW)).justify_center().tooltip(move |window, cx| {
                            crate::parts::Tip::new(tip.clone()).build(window, cx)
                        })
                    }
                })
                .into_any_element()
        })
        .collect();
    let row = div().flex().gap(px(KEYS_GAP)).items_center().children(laid);
    Some(if folded && !lying {
        row.flex_col()
    } else if lying {
        row.flex_row().pr(px(KEYS_GAP))
    } else {
        row.flex_row().w_full()
    })
}

#[cfg(test)]
mod tests {
    use super::{GAP, InRow, seam_keyed, seams_of};

    fn slab(id: &'static str, width: f32, resizable: bool) -> InRow {
        InRow {
            id: id.into(),
            name: resizable.then(|| "Breite".into()),
            width,
            least: 200.,
            most: 600.,
            resized: None,
        }
    }

    #[test]
    fn a_resizable_slab_takes_the_gap_after_it_and_the_last_the_gap_before_it() {
        let list = seams_of(&[slab("list", 300., true), slab("detail", 500., false)]);
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].after, list[0].toward), (0, 1.));
        assert_eq!(list[0].middle, 300. + GAP / 2.);
        let inspector = seams_of(&[slab("detail", 500., false), slab("inspector", 300., true)]);
        assert_eq!((inspector[0].after, inspector[0].toward), (0, -1.));
        assert_eq!(inspector[0].middle, 500. + GAP / 2.);
        let both = seams_of(&[slab("a", 300., true), slab("b", 300., true)]);
        assert_eq!(both.len(), 1, "one gap, one seam: the first slab's");
        assert!(seams_of(&[slab("a", 300., false), slab("b", 300., false)]).is_empty());
        assert!(seams_of(&[slab("alone", 300., true)]).is_empty());
    }

    #[test]
    fn keys_move_the_seam_the_way_they_point_and_enter_shares_the_room_again() {
        let seams = seams_of(&[slab("detail", 500., false), slab("inspector", 300., true)]);
        let inspector = &seams[0];
        assert_eq!(
            seam_keyed("right", false, inspector),
            Some(Some(284.)),
            "the seam right: narrower"
        );
        assert_eq!(seam_keyed("left", true, inspector), Some(Some(364.)));
        assert_eq!(seam_keyed("home", false, inspector), Some(Some(600.)));
        assert_eq!(seam_keyed("enter", false, inspector), Some(None));
        assert_eq!(seam_keyed("up", false, inspector), None);
    }
}
