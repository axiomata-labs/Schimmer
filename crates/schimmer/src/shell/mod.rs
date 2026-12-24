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
//! Every gap between two slabs is a seam the owner draws to give one slab what the other gives up (`seam`); an app
//! that keeps its own sharing turns them off ([`Shell::seams`]). Where a gap is a seam, it no longer moves the window.

mod code;
mod dock;
mod dress;
mod frame;
pub mod layout;
pub(crate) mod native;
mod needs;
mod paint;
mod seam;
mod veil;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub use code::{CodeScheme, CodeTheme, TokenLook};
pub use dock::{DOCK_HEIGHT, DockBar};
pub use frame::{DRAWN_FRAME, WindowKeyNames, room};
pub(crate) use needs::readable_scale;
pub use needs::{Needs, needs, set_needs, set_text_scale, text_scale};
pub(crate) use paint::OnCode;
pub(crate) use paint::cards_around;
#[cfg(any(feature = "editor", feature = "terminal"))]
pub(crate) use paint::letter_on;
pub use paint::{Colours, Look, OnCard, OwnColours, Palette, ink_on, light_ground};
pub(crate) use veil::{floats_dimmed, floats_of};

use crate::motion::{FOLDS, Turning};
use crate::parts::edge::{Fading, PEEK};
use crate::parts::tabs::bring_into_view;
use crate::parts::{
    DISABLED, HOVER_VEIL, LABEL_LINE, PRESS_VEIL, grown, grown_px, veiled, words_scale,
};
use crate::ring::KeyedRing as _;
use crate::theme::{Appearance, Glass};
use layout::{Edge, Want, arrange, fold_wanted};
use seam::{InRow, SeamDragged, middle, seam_view, set_widths};

actions!(schimmer_shell, [FoldRail, CloseDrawer]);

/// The key context the shell's keys are bound in.
pub(crate) const CONTEXT: &str = "SchimmerShell";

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
/// How far a gliding rail has folded where its pages show folded, of the way.
const HALF_FOLDED: f32 = 0.5;
/// The rail standing open, folded, and lying, px.
pub const RAIL_OPEN: f32 = 220.;
pub const RAIL_FOLDED: f32 = 96.;
pub const RAIL_LYING: f32 = 60.;
/// What a page with its name takes in a lying rail, about: past it the lying rail folds to its icons, px.
const LYING_PAGE: f32 = 150.;
/// The height of a page's row in the open rail, and the side of a page's key in a folded lying rail, px.
const ROW: f32 = 38.;
/// The room inside the rail's edge, between what stands in it, and under a folded rail's fold key, px.
const RAIL_PAD: f32 = 10.;
const RAIL_GAP: f32 = 4.;
const FOLD_KEY_BELOW: f32 = 8.;
/// How thick the line round the rail is, px.
const RAIL_LINE: f32 = 1.;
/// A page of a folded standing rail: the room above and below it, between its sign and its name, and the name's size
/// and line, px.
const UNDER_PAD: f32 = 6.;
const UNDER_GAP: f32 = 4.;
const UNDER_NAME: f32 = 10.;
const UNDER_PAGE: f32 = 2. * UNDER_PAD + SIGN + UNDER_GAP + UNDER_NAME * LABEL_LINE;
/// The room a page's focus ring takes round it, kept free inside the scroller of a standing rail's pages, px.
const PAGE_RING_ROOM: f32 = 4.;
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
/// Where the three buttons stand from the window's left beside a dock, and half their height — they stand in the
/// dock's middle —, px.
const LIGHTS_BY_DOCK: f32 = MARGIN + 6.;
const LIGHTS_HALF: f32 = 7.;
/// What the first slab's head leaves free for the three buttons, px.
const LIGHTS_HEAD: f32 = 28.;
/// A slab's head ([`Slab::head`]): its height — the three buttons stand in its middle where it holds them —, the room
/// it leaves after them, and the room between it and the content under it, px.
const SLAB_HEAD: f32 = 54.;
/// The tab that folds a slab by hand ([`Slab::folds`]), on its neighbour's edge: its width and height, px.
const FOLD_TAB_WIDTH: f32 = 16.;
const FOLD_TAB_HEIGHT: f32 = 48.;
/// How far below its neighbour's top the tab hangs, and the room between two tabs on one edge, px.
const FOLD_TAB_TOP: f32 = 56.;
const FOLD_TAB_GAP: f32 = 8.;
/// The radius of the tab's free corners, px: the others lie against the slab's edge.
const FOLD_TAB_RADIUS: f32 = 8.;
const AFTER_LIGHTS: f32 = 12.;
const UNDER_HEAD: f32 = 8.;
/// How far a float at the top or bottom stands from the window's edge — higher than the slabs' top — and how far
/// in from the side at a corner, px.
const FLOAT_EDGE: f32 = 8.;
const FLOAT_INSET: f32 = MARGIN + 24.;
/// How far a float over a slab stands from the slab's bottom or top, px: as deep as a float over the window, on the
/// slab's foot — past its edge, into the window's margin. And how far in from the slab's side at a corner, px: as far
/// as a float over the window from the window's.
const SLAB_FLOAT_EDGE: f32 = FLOAT_EDGE - MARGIN;
const SLAB_FLOAT_INSET: f32 = FLOAT_INSET - MARGIN;
/// What a slab keeps free round its content, px.
pub const SLAB_PADDING: f32 = 24.;
/// The least a slab asks for where the app says nothing, px.
const SLAB_MIN: f32 = 320.;
/// The height of the count of what waits on a page, px.
const COUNT: f32 = 18.;
/// The dot on a page's sign while something lives there, and how far it stands out over the sign's edge, px.
const LIVE_DOT: f32 = 8.;
const LIVE_OUT: f32 = 1.;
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
    /// Something lives there — a session at work, a recording —: a dot of the accent on its sign, and what a screen
    /// reader hears after its name.
    pub live: Option<SharedString>,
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
            live: None,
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

    /// Something lives on the page — sessions at work, a recording under way —: a dot of the accent on its sign; a
    /// screen reader hears `named` ("3 sessions at work") after its name. Not asked for, nothing lives there.
    pub fn live(mut self, named: impl Into<SharedString>) -> Self {
        self.live = Some(named.into());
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
/// Told a slab's width as its owner set it by a seam, or `None` where it went back to the app's sharing.
type Resized = Rc<dyn Fn(Option<f32>, &mut Window, &mut App)>;

impl Rail {
    pub fn new() -> Self {
        Self {
            side: Side::Left,
            pages: Vec::new(),
            apart: None,
            chosen: 0,
            sections: Vec::new(),
            fold_names: (
                crate::lang::words().fold.into(),
                crate::lang::words().unfold.into(),
            ),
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
    /// Its width as the app kept it, px.
    width: Option<f32>,
    resized: Option<Resized>,
    /// What stands over its content, not scrolled with it.
    head: Option<AnyElement>,
    /// Where it folds by hand: the name of its tab, whether it is folded, and who is told.
    fold: Option<SlabFold>,
}

/// A slab folded by hand: its tab's name for a screen reader, whether it is folded, and who is told.
struct SlabFold {
    name: SharedString,
    folded: bool,
    on_fold: Option<Folded>,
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
            width: None,
            resized: None,
            head: None,
            fold: None,
        }
    }

    /// It folds by hand: a small tab on the edge of the slab beside it — the one after it, or before it where it is
    /// the last — folds it out of the row and opens it again, gliding (at once under less motion). The tab is a stop
    /// for the Tab key, answers Enter and Space, and is named `name` for a screen reader and in its tooltip
    /// ("Boards"), with whether it is open. Controlled: [`Slab::folded`] says whether it is folded, [`Slab::on_fold`]
    /// is told what the tab asks. Slabs fold only in a window that holds a slab which neither folds nor yields
    /// ([`Slab::yields`]): one that always stands in the row, so a tab always has an edge to hang on.
    pub fn folds(mut self, name: impl Into<SharedString>) -> Self {
        self.fold_mut().name = name.into();
        self
    }

    /// Whether it is folded out of the row ([`Slab::folds`]). Where a slab that also yields ([`Slab::yields`]) has no
    /// room beside the others, it is a drawer behind its key, folded or not, and its tab is gone; the fold holds again
    /// as soon as the window is wide enough.
    pub fn folded(mut self, folded: bool) -> Self {
        self.fold_mut().folded = folded;
        self
    }

    /// Called with the fold its tab asks for: `true` folded ([`Slab::folds`]).
    pub fn on_fold(mut self, on_fold: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.fold_mut().on_fold = Some(Rc::new(on_fold));
        self
    }

    /// Its fold by hand, made the first time it is asked for.
    fn fold_mut(&mut self) -> &mut SlabFold {
        self.fold.get_or_insert_with(|| SlabFold {
            name: SharedString::default(),
            folded: false,
            on_fold: None,
        })
    }

    /// A head over its content — tools, a title, a search; mostly a [`crate::parts::Head`] —: it stays while the
    /// content scrolls, leaves the window's three buttons their room where the slab holds them (the first slab of a
    /// window without a rail, or with the rail at its foot), and a drag on its empty ground moves the window, as one
    /// on the rail does. For an app without a rail, whose window has no other head.
    pub fn head(mut self, head: impl IntoElement) -> Self {
        self.head = Some(head.into_any_element());
        self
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
    /// window by. Not on Windows, where only a title bar the system knows moves a window (`docs/pitfalls.md`).
    pub fn moves_window(mut self) -> Self {
        self.moves = true;
        self
    }

    /// It may leave the row when the window gets narrow: a key named `name` with `icon` then opens it as a drawer, as
    /// wide as it stands in the row.
    pub fn yields(mut self, name: impl Into<SharedString>, icon: IconName) -> Self {
        self.yields = Some((name.into(), icon));
        self
    }

    /// It stays in the row however narrow the window gets: takes [`Slab::yields`] back from a slab made with it, as
    /// that of a shelf is ([`crate::parts::Shelf::slab`]). For an app that folds it itself ([`Slab::folded`]) or has
    /// room for it always.
    pub fn stays(mut self) -> Self {
        self.yields = None;
        self
    }

    /// Its width as the app kept it ([`Slab::on_resize`]), px: taken whenever it differs from what the app gave last,
    /// so a width restored after the first frame still arrives.
    pub fn width(mut self, width: Option<f32>) -> Self {
        self.width = width;
        self
    }

    /// Called with its width whenever the owner sets it by a seam or the window's edge, or with `None` where Enter or
    /// a double click on a seam gave the row back to the app's sharing.
    pub fn on_resize(
        mut self,
        resized: impl Fn(Option<f32>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.resized = Some(Rc::new(resized));
        self
    }
}

/// A small slab floating over the others, anchored to the window — or to one slab ([`Float::over_slab`]): a pill of
/// keys, a palette, a player, a page's status.
pub struct Float {
    id: SharedString,
    content: AnyElement,
    anchor: Anchor,
    slab: Option<SharedString>,
}

impl Float {
    pub fn new(id: impl Into<SharedString>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            anchor: Anchor::TopRight,
            slab: None,
        }
    }

    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }

    /// Anchored to the slab `slab` instead of the window: its anchor is that slab's corner or edge — `Anchor::Bottom`
    /// is the middle of the slab's foot, as deep as a float over the window, so the two stand in one line —, and it
    /// goes where the slab goes, as its neighbours fold, glide or are
    /// dragged wider. It floats over the slab's content, which scrolls under it: a slab whose last row must stay in
    /// view leaves room for it at its foot. At the top it lies over the slab's head, if it has one — the foot is
    /// where it belongs. It stays within the slab: wider than the slab at its narrowest, it would reach under the
    /// neighbour. It shows while the slab does — not while the slab is folded away or a drawer that is closed — and
    /// a slab the shell does not hold shows it nowhere.
    pub fn over_slab(mut self, slab: impl Into<SharedString>) -> Self {
        self.slab = Some(slab.into());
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
    /// The widths the owner set by a seam or the window's edge, by the slab's id; a slab without one shares the room.
    widths: HashMap<SharedString, f32>,
    /// The width each slab's app gave last ([`Slab::width`]).
    given: HashMap<SharedString, Option<f32>>,
    /// The slab that takes what the window gains or loses: the one at the edge it was drawn by last.
    edge: Edge,
    /// The row as it stood last frame, with seams: a draw of the window's edge gives its slabs the owner's widths.
    row: Option<Rc<Vec<InRow>>>,
    /// The window's width when its left or right edge was pressed: once it changes, the row's widths are the owner's.
    held_at: Option<f32>,
    /// The standing rail's fold on its way (open = folded): it glides where the owner folds it, and is there at once
    /// where the window's width folds it — there the slabs would run past the window while it glides.
    fold: Turning,
    /// The room the row was shared in last frame: the same room, a fold is the owner's.
    fold_room: Option<f32>,
    /// How a standing rail's pages are scrolled.
    rail_pages: Rc<RailPages>,
    /// What the dock measured and the stop its arrows reached.
    dock: dock::Held,
    /// Each slab's fold by hand on its way, by its id (open = folded).
    slab_folds: HashMap<SharedString, Turning>,
    /// The slabs of the row last frame, by their ids, and those that came into it since and glide in.
    known: Vec<SharedString>,
    slab_comes: HashMap<SharedString, Turning>,
}

/// What a standing rail keeps of its pages from frame to frame.
#[derive(Default)]
struct RailPages {
    scroll: ScrollHandle,
    /// How high the rail was last laid out.
    height: Cell<Option<Pixels>>,
    shown: Cell<Option<Brought>>,
}

/// The page last brought into view, the rail's height, and the pages' look and the words' size then: where one of them
/// is another, it is to be brought there again.
#[derive(Clone, Copy, PartialEq)]
struct Brought {
    child: Option<usize>,
    height: Pixels,
    look: PageLook,
    words: Pixels,
}

impl RailPages {
    /// After the rail was laid out `height` high: brings its row's child `child` into view where that is another page or
    /// the room is another, and says whether it had to scroll for it.
    fn shows(&self, child: Option<usize>, height: Pixels, look: PageLook, window: &Window) -> bool {
        let now = Some(Brought {
            child,
            height,
            look,
            words: window.rem_size(),
        });
        if self.shown.replace(now) == now {
            return false;
        }
        let before = self.scroll.offset();
        if let Some(child) = child {
            let room = grown_px(PEEK, window);
            bring_into_view(&self.scroll, child, room, Axis::Vertical);
        }
        self.scroll.offset() != before
    }
}

/// Whether a folded standing rail `height` high, px at the words' own size, has room for all its pages with their names
/// under their signs — `pages` of them and perhaps one `apart` —, below its `keys` keys.
fn names_fit_under(height: f32, keys: usize, pages: usize, apart: bool) -> bool {
    let column = |count: usize, each: f32, gap: f32| {
        let count = count as f32;
        count * each + (count - 1.).max(0.) * gap
    };
    let head = HEAD + RAIL_GAP + FOLD_KEY + FOLD_KEY_BELOW + RAIL_GAP;
    let keys = match keys {
        0 => 0.,
        keys => column(keys, ROW, KEYS_GAP) + KEYS_BELOW + RAIL_GAP,
    };
    let apart = if apart { RAIL_GAP + UNDER_PAGE } else { 0. };
    2. * RAIL_PAD + head + keys + column(pages, UNDER_PAGE, RAIL_GAP) + apart <= height
}

/// Turns the standing rail's fold to `folded`: gliding where the row is shared in the room it had last frame — the
/// owner folded it —, at once where the window's width changed and folded it.
fn fold_to(fold: &mut Turning, folded: bool, room: f32, last_room: Option<f32>) {
    if fold.open == folded {
        return;
    }
    if last_room == Some(room) {
        fold.turn_in(folded, FOLDS, FOLDS);
    } else {
        fold.set(folded);
    }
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

/// The window's three buttons for a dock ([`Shell::dock`]): in the window's top left corner, beside the dock, at the
/// height of its middle.
pub fn dock_titlebar() -> TitlebarOptions {
    let (x, y) = lights_by_dock(1.);
    TitlebarOptions {
        title: None,
        appears_transparent: true,
        traffic_light_position: Some(point(px(x), px(y))),
    }
}

/// Where the window's three buttons stand beside a dock, with the words `words` times their own size, px.
fn lights_by_dock(words: f32) -> (f32, f32) {
    (
        LIGHTS_BY_DOCK,
        MARGIN + DOCK_HEIGHT * words / 2. - LIGHTS_HALF,
    )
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
    // What the system's settings for access ask: less motion, more contrast, solid slabs.
    needs::follow(cx);
}

/// Gives the app's own colours to the grounds of the look (Q22): the rail, the slabs, the cards, the wells, the chosen,
/// the accent — for Graphit and Papier each; what is left `None` stays the library's. The inks follow each ground's
/// lightness. Set once at the start or whenever the app's colours change; every window is drawn anew.
pub fn colours(own: OwnColours, cx: &mut App) {
    cx.set_global(own);
    cx.refresh_windows();
}

/// Gives the app's own schemes of code to every part that shows code — the editor, a block of code, a diff, the
/// lines of a hover card — for Graphit and Papier each: how each kind of word looks, the ground, the text, the
/// editor's cursor, selection, current line and numbers. What a scheme leaves unset stays the library's. Set at the
/// start or whenever the owner picks another scheme; every window is drawn anew.
pub fn code_theme(theme: CodeTheme, cx: &mut App) {
    cx.set_global(theme);
    cx.refresh_windows();
}

/// The shell's keys, inside the shell only: ⌘0 (Ctrl+0 on Windows and Linux) folds or opens the rail, Esc closes an
/// open drawer.
pub fn bind_keys(cx: &mut App) {
    // `KeyBinding::new` reads no `secondary`: the system's own modifier is chosen here.
    let fold = if cfg!(target_os = "macos") {
        "cmd-0"
    } else {
        "ctrl-0"
    };
    cx.bind_keys([
        KeyBinding::new(fold, FoldRail, Some(CONTEXT)),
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

/// `wrapper` round a pill floating over the slabs — a float, the dock, the drawers' keys —: noted for the glass's mask
/// as [`noted`] does, and for a dialog's dimming, which reaches it over the window's margin too, and a toast, which
/// keeps clear of it ([`veil`]).
fn floating(wrapper: Div, spots: &Spots) -> Div {
    noted(wrapper, spots, PILL_RADIUS).child(
        canvas(
            |bounds, window, cx| veil::note(bounds, window, cx),
            |_, _, _, _| {},
        )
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
    dock: Option<DockBar>,
    slabs: Vec<Slab>,
    floats: Vec<Float>,
    /// Whether the gaps between the slabs are seams, and the name a screen reader says for each.
    seams: bool,
    seam_name: SharedString,
    /// What a screen reader calls the window's keys where the shell draws them (Linux).
    window_key_names: WindowKeyNames,
    /// Asked when the window's own close key is pressed where the shell draws it: false keeps the window open.
    close_request: Option<frame::CloseRequest>,
}

impl Shell {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            focus: None,
            rail: None,
            dock: None,
            slabs: Vec::new(),
            floats: Vec::new(),
            seams: true,
            seam_name: crate::lang::words().seam.into(),
            window_key_names: WindowKeyNames::default(),
            close_request: None,
        }
    }

    /// Lets the shell's root hold the app's focus `handle`: the shell's keys are bound inside the shell, so with the
    /// focus on an element round it they would never reach it.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus = Some(handle.clone());
        self
    }

    /// The navigation as a rail at the left, the top or the bottom; it takes the place of a dock given before.
    pub fn rail(mut self, rail: Rail) -> Self {
        self.rail = Some(rail);
        self.dock = None;
        self
    }

    /// The navigation as a dock: a pill at the window's top, in its middle ([`DockBar`]); it takes the place of a rail
    /// given before. The window opens with [`dock_titlebar`]: its three buttons stand at the dock's left.
    pub fn dock(mut self, dock: DockBar) -> Self {
        self.dock = Some(dock);
        self.rail = None;
        self
    }

    /// Whether the gaps between the slabs are seams the owner draws (the default). Without, the slabs share the room
    /// only as the app asks ([`Slab::min`], [`Slab::grow`]) and every gap moves the window.
    pub fn seams(mut self, seams: bool) -> Self {
        self.seams = seams;
        self
    }

    /// What a screen reader calls the window's keys where the shell draws them — on Linux and Windows, in the room
    /// macOS's buttons take there ([`DRAWN_FRAME`]).
    pub fn window_key_names(mut self, names: WindowKeyNames) -> Self {
        self.window_key_names = names;
        self
    }

    /// Asked before the window closes by the close key the shell draws, pressed with the keyboard or by a screen
    /// reader — and on Linux with the pointer too: `false` keeps it open. It is the question an app asks with
    /// `Window::on_window_should_close`, which the system asks for its own close — on Windows also for the pointer's
    /// press on the drawn key. GPUI keeps that one to the system, so an app tells the shell the same question too.
    pub fn on_close_request(
        mut self,
        ask: impl Fn(&mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.close_request = Some(Rc::new(ask));
        self
    }

    /// The name a screen reader says for a seam between two slabs ("Breite der Platten").
    pub fn seam_name(mut self, name: impl Into<SharedString>) -> Self {
        self.seam_name = name.into();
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
        // Every word is measured in rems: scaled here, from the theme's size as gpui-kit's root sets it, the words of
        // the whole window grow or shrink.
        window.set_rem_size(gpui_kit::component::ActiveTheme::theme(cx).font_size * text_scale(cx));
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

        // The room inside the frame the window may wear (Linux): the shell's root stands in it.
        let viewport = frame::room(window).size;
        let rail_given = self.rail.is_some();
        let side = self.rail.as_ref().map_or(Side::Left, |rail| rail.side);
        let standing = self.rail.is_some() && side == Side::Left;
        let room = f32::from(viewport.width) - 2. * MARGIN;
        // A width the app gives anew wins over the one kept.
        state.update(cx, |state, _| {
            for slab in &self.slabs {
                if state.given.get(&slab.id) != Some(&slab.width) {
                    state.given.insert(slab.id.clone(), slab.width);
                    match slab.width {
                        Some(width) => state.widths.insert(slab.id.clone(), width),
                        None => state.widths.remove(&slab.id),
                    };
                }
            }
        });
        hold_row(&state, f32::from(viewport.width), window, cx);
        let seams = self.seams;
        // A slab folded by hand leaves the row, gliding: how far each has come, and whether it is on its way. Only
        // beside a slab that always stands in the row — it neither folds nor yields —, so its tab has an edge to hang
        // on whatever else is folded or a drawer.
        let foldable = self
            .slabs
            .iter()
            .any(|slab| slab.fold.is_none() && slab.yields.is_none());
        let still = cx.reduce_motion();
        let want_of = |slab: &Slab, kept: &HashMap<SharedString, f32>| Want {
            min: slab.min,
            grow: slab.grow,
            yields: slab.yields.is_some(),
            width: kept.get(&slab.id).copied().filter(|_| seams),
        };
        // The rail grows with the words it holds.
        let words = crate::parts::words_scale(window);
        let rail_room = standing.then_some((RAIL_OPEN * words, RAIL_FOLDED * words));
        let fold_below = self.rail.as_ref().and_then(|rail| rail.fold_below);
        let wanted = fold_wanted(folded_by_hand, room, fold_below);
        let edge = state.read(cx).edge;
        // Drawers need their keys at the window's right: the row gives up that room and is shared again.
        let arranged = |wants: &[Want]| {
            let laid = arrange(room, GAP, rail_room, wanted, wants, edge);
            if laid.widths.iter().any(Option::is_none) {
                arrange(room - DRAWER_KEYS_ROOM, GAP, rail_room, wanted, wants, edge)
            } else {
                laid
            }
        };
        // Which slabs have no room in the row beside those that stand in it. One of them is a drawer behind its key,
        // also where the owner folded it: opened by its tab it would be one, and nothing would seem to happen. The
        // fold is kept for the wider window.
        let no_room: Vec<bool> = {
            let kept = &state.read(cx).widths;
            let folded =
                |slab: &Slab| foldable && slab.fold.as_ref().is_some_and(|fold| fold.folded);
            (0..self.slabs.len())
                .map(|index| {
                    if self.slabs[index].yields.is_none() {
                        return false;
                    }
                    let beside: Vec<usize> = (0..self.slabs.len())
                        .filter(|at| *at == index || !folded(&self.slabs[*at]))
                        .collect();
                    let wants: Vec<Want> = beside
                        .iter()
                        .map(|at| want_of(&self.slabs[*at], kept))
                        .collect();
                    arranged(&wants)
                        .widths
                        .iter()
                        .zip(&beside)
                        .any(|(width, at)| *at == index && width.is_none())
                })
                .collect()
        };
        // A slab that comes into the row — the row holds one more than last frame, not one in another's place, as a
        // page changed — glides in, as one opened by its tab.
        let ids: Vec<SharedString> = self.slabs.iter().map(|slab| slab.id.clone()).collect();
        let glides: Vec<(f32, bool)> = state.update(cx, |state, _| {
            let added = !state.known.is_empty() && ids.len() > state.known.len();
            for (slab, no_room) in self.slabs.iter().zip(&no_room) {
                let id = &slab.id;
                // One that comes folded stays out of the row: it does not glide in to vanish then.
                let folded = slab.fold.as_ref().is_some_and(|fold| fold.folded);
                // A drawer is not in the row: nothing of it would glide.
                if added && !state.known.contains(id) && !folded && !no_room {
                    let mut coming = Turning::default();
                    coming.turn_in(true, FOLDS, FOLDS);
                    state.slab_comes.insert(id.clone(), coming);
                }
            }
            state.known = ids.clone();
            state
                .slab_comes
                .retain(|id, coming| ids.contains(id) && coming.shown(still).1);
            self.slabs
                .iter()
                .zip(&no_room)
                .map(|(slab, no_room)| {
                    if let Some(coming) = state.slab_comes.get(&slab.id) {
                        let (come, moving) = coming.shown(still);
                        return (1. - come, moving);
                    }
                    let Some(fold) = slab.fold.as_ref().filter(|_| foldable) else {
                        return (0., false);
                    };
                    let turning = state.slab_folds.entry(slab.id.clone()).or_insert_with(|| {
                        let mut turning = Turning::default();
                        turning.set(fold.folded);
                        turning
                    });
                    if *no_room {
                        turning.set(fold.folded);
                        return (0., false);
                    }
                    turning.turn_in(fold.folded, FOLDS, FOLDS);
                    turning.shown(still)
                })
                .collect()
        });
        // The slabs laid out: all but those folded all the way.
        let shown: Vec<usize> = (0..self.slabs.len())
            .filter(|index| glides[*index] != (1., false))
            .collect();
        let wants: Vec<Want> = {
            let kept = &state.read(cx).widths;
            shown
                .iter()
                .map(|index| want_of(&self.slabs[*index], kept))
                .collect()
        };
        let mut laid = arranged(&wants);
        // The row as it will stand once the slabs on their way are folded or open: what stands between.
        let gliding: Vec<bool> = shown.iter().map(|index| glides[*index].1).collect();
        let after_glide = gliding.contains(&true).then(|| {
            let kept = &state.read(cx).widths;
            let staying: Vec<Want> = shown
                .iter()
                .zip(&gliding)
                .filter(|(_, gliding)| !**gliding)
                .map(|(index, _)| want_of(&self.slabs[*index], kept))
                .collect();
            let mut widths = arranged(&staying).widths.into_iter();
            gliding
                .iter()
                .map(|gliding| if *gliding { None } else { widths.next() })
                .collect::<Vec<Option<Option<f32>>>>()
        });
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
            let keys_room = keys as f32 * (ROW + KEYS_GAP) * words;
            let needed = LIGHTS_ROOM + keys_room + (pages as f32 * LYING_PAGE + FOLD_KEY) * words;
            folded_by_hand == Some(true) || (folded_by_hand.is_none() && needed > room)
        };

        // How far the standing rail has folded, 0 open to 1 folded: on its way, it and the row share the room by the
        // width it has come to.
        let fold = if standing {
            state.update(cx, |state, _| {
                fold_to(&mut state.fold, folded, room, state.fold_room);
                state.fold_room = Some(room);
            });
            let (fold, moving) = state.read(cx).fold.shown(cx.reduce_motion());
            if moving {
                window.request_animation_frame();
                let along = (RAIL_OPEN + (RAIL_FOLDED - RAIL_OPEN) * fold) * words;
                let gliding = arrange(
                    room - if laid.widths.iter().any(Option::is_none) {
                        DRAWER_KEYS_ROOM
                    } else {
                        0.
                    },
                    GAP,
                    Some((along, along)),
                    Some(false),
                    &wants,
                    edge,
                );
                // Only where the same slabs stand in the row: a slab would come and go again while it glides, and the
                // row would run past the window. Otherwise it is there at once.
                let same = gliding
                    .widths
                    .iter()
                    .zip(&laid.widths)
                    .all(|(gliding, laid)| gliding.is_some() == laid.is_some());
                if same {
                    laid.widths = gliding.widths;
                    fold
                } else {
                    state.update(cx, |state, _| state.fold.set(folded));
                    if folded { 1. } else { 0. }
                }
            } else {
                fold
            }
        } else {
            if folded { 1. } else { 0. }
        };

        // A slab on its way out of the row or back narrows or widens, and the others share what it leaves, by how far it
        // has come — only where the same slabs stand in the row either way; otherwise it is there at once.
        let mut glides = glides;
        if let Some(after) = after_glide {
            // One slab glides at a time: two on their way at once — one folded as another opens — are there at once.
            let one = gliding.iter().filter(|gliding| **gliding).count() == 1;
            let same = one
                && after
                    .iter()
                    .zip(&laid.widths)
                    .all(|(after, now)| after.is_none_or(|after| after.is_some() == now.is_some()));
            if same {
                let folding: f32 = shown
                    .iter()
                    .zip(&gliding)
                    .filter(|(_, gliding)| **gliding)
                    .map(|(index, _)| glides[*index].0)
                    .fold(0., f32::max);
                for ((index, after), width) in shown.iter().zip(&after).zip(&mut laid.widths) {
                    let Some(now) = width.as_mut() else {
                        continue;
                    };
                    *now = match after {
                        None => *now * (1. - glides[*index].0),
                        Some(Some(after)) => *now + (after - *now) * folding,
                        Some(None) => *now,
                    };
                }
                window.request_animation_frame();
            } else {
                state.update(cx, |state, _| {
                    // A slab coming in is there at once too.
                    state.slab_comes.clear();
                    for slab in &self.slabs {
                        if let (Some(fold), Some(turning)) =
                            (&slab.fold, state.slab_folds.get_mut(&slab.id))
                        {
                            turning.set(fold.folded);
                        }
                    }
                });
                for (index, glide) in glides.iter_mut().enumerate() {
                    if glide.1 {
                        *glide = (
                            if self.slabs[index]
                                .fold
                                .as_ref()
                                .is_some_and(|fold| fold.folded)
                            {
                                1.
                            } else {
                                0.
                            },
                            false,
                        );
                    }
                }
                window.request_animation_frame();
            }
        }

        // In a folded standing rail the three buttons stand in its middle; with the rail at the foot or without a
        // rail — a settings window, a second window —, in the first slab; elsewhere in the rail. Set each time the
        // side changes, also while the window is open. Beside a dock, in the window's corner at its height.
        let docked = self.dock.is_some();
        let lights_in_slab =
            (self.rail.is_none() && !docked) || (rail_given && side == Side::Bottom);
        {
            let lights = if docked {
                lights_by_dock(words)
            } else if lights_in_slab {
                LIGHTS_IN_SLAB
            } else if standing && folded {
                let width = native::lights_width(window).unwrap_or(LIGHTS_WIDTH);
                (
                    MARGIN + (RAIL_FOLDED * words - width) / 2.,
                    LIGHTS_IN_RAIL.1,
                )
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

        // Where a slab holds the three buttons, the room its head leaves them, from the slab's edge.
        let lights_room = LIGHTS_IN_SLAB.0 - MARGIN
            + native::lights_width(window).unwrap_or(LIGHTS_WIDTH)
            + AFTER_LIGHTS;
        let mut row_slabs: Vec<AnyElement> = Vec::new();
        let mut in_row: Vec<InRow> = Vec::new();
        let mut row_width = 0.;
        let mut drawers: Vec<(SharedString, SharedString, IconName)> = Vec::new();
        let mut open_drawer: Option<(f32, AnyElement)> = None;
        // Which slabs stand in the row, by their place among all: the tabs of those folded by hand hang on them.
        let mut in_row_at = vec![false; self.slabs.len()];
        // Those that are drawers have their key instead of a tab.
        let mut drawer_at = vec![false; self.slabs.len()];
        for (index, width) in shown.iter().zip(&laid.widths) {
            in_row_at[*index] = width.is_some();
            drawer_at[*index] = width.is_none();
        }
        let mut tabs = if foldable {
            fold_tabs(&self.slabs, &in_row_at, &drawer_at, &palette, window, cx)
        } else {
            HashMap::new()
        };
        // Floats over a slab are drawn in it, so they go where it goes; the others float over the window.
        let (mut over_slabs, floats): (Vec<Float>, Vec<Float>) = self
            .floats
            .into_iter()
            .partition(|float| float.slab.is_some());
        let mut widths = laid.widths.into_iter();
        for (index, slab) in self.slabs.into_iter().enumerate() {
            if !shown.contains(&index) {
                continue;
            }
            let width = widths.next().flatten();
            // Folded at once this frame, where it could not glide: it leaves the row now.
            if glides[index] == (1., false) {
                continue;
            }
            let first = row_slabs.is_empty();
            let lights = (first && lights_in_slab).then_some(lights_room);
            let (glide, moving) = glides[index];
            // Where it glides, the gap beside it goes with it: after it, or before it where it is the last.
            let gap_after = in_row_at[index + 1..].contains(&true);
            let held = tabs.remove(&index).unwrap_or_default();
            let over: Vec<AnyElement> = over_slabs
                .extract_if(.., |float| float.slab.as_ref() == Some(&slab.id))
                .map(|float| float_view(float, &palette, &spots, &state).into_any_element())
                .collect();
            // In a scope of their own: a float may share its id with its slab's content.
            let over = (!over.is_empty()).then(|| {
                div()
                    .id(SharedString::from(format!("{}-floats", slab.id)))
                    .absolute()
                    .inset_0()
                    .children(over)
            });
            match width {
                Some(width) => {
                    row_width += width + if first { 0. } else { GAP };
                    in_row.push(InRow {
                        id: slab.id.clone(),
                        width,
                        least: slab.min,
                        resized: slab.resized.clone(),
                    });
                    let gap_gone = px(-GAP * glide);
                    row_slabs.push(
                        slab_view(slab, Some(width), lights, held, &palette, &spots, &state)
                            .children(over)
                            .when(moving, |slab| {
                                let slab = slab.opacity(1. - glide);
                                if gap_after {
                                    slab.mr(gap_gone)
                                } else {
                                    slab.ml(gap_gone)
                                }
                            })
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
                        // As wide as it stands in the row where there is room.
                        let kept = state.read(cx).widths.get(&slab.id).copied();
                        let width = kept.filter(|_| seams).unwrap_or(slab.min).max(slab.min);
                        let view = slab_view(slab, None, None, held, &palette, &spots, &state)
                            .children(over)
                            .shadow(palette.float_shadow())
                            .into_any_element();
                        open_drawer = Some((width, view));
                    }
                }
            }
        }
        // A drawer whose slab is back in the row, or folded out of it, is closed: it does not open again by itself when
        // the window narrows.
        if open_drawer.is_none() && drawer.as_ref().is_some_and(|id| ids.contains(id)) {
            state.update(cx, |state, _| state.drawer = None);
        }

        let rail_width = if standing {
            (RAIL_OPEN + (RAIL_FOLDED - RAIL_OPEN) * fold) * words + GAP
        } else {
            0.
        };
        let keys_room = if drawers.is_empty() {
            0.
        } else {
            DRAWER_KEYS_ROOM
        };
        // Only a row wider than its room scrolls: a scroller clips, and would cut the slabs' shadows.
        let scrolls = rail_width + row_width + keys_room > room + 0.5;
        let seamed = seams && in_row.len() > 1;
        let in_row = Rc::new(in_row);
        state.update(cx, |state, _| {
            state.row = seamed.then(|| Rc::clone(&in_row))
        });
        let numbered = in_row.len() > 2;
        let mut row_children: Vec<AnyElement> = Vec::new();
        for (index, slab) in row_slabs.into_iter().enumerate() {
            if index > 0 {
                row_children.push(if seamed {
                    // More than one seam: a screen reader tells them apart by their number.
                    let name = if numbered {
                        SharedString::from(format!("{} {index}", self.seam_name))
                    } else {
                        self.seam_name.clone()
                    };
                    seam_view(&in_row, index - 1, name, &palette, &state, window, cx)
                } else {
                    div().flex_none().w(px(GAP)).into_any_element()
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
                let after = event.drag(cx).0;
                if after + 1 >= in_row.len() {
                    return;
                }
                // Where the pointer stands from the seam's middle: the seam follows it.
                let moved = f32::from(event.event.position.x - event.bounds.origin.x)
                    - middle(&in_row, after);
                let widths = seam::moved(&in_row, after, in_row[after].width + moved);
                if widths[after] != in_row[after].width {
                    set_widths(&drag_state, &in_row, Some(&widths), window, cx);
                }
            });
        let rail = self
            .rail
            .map(|rail| rail_view(rail, folded, fold, &palette, &spots, &state, window, cx));
        // The dock stands in the window's middle, as far from its right edge as the three buttons leave it at its left.
        let dock = self.dock.map(|dock| {
            let lights = lights_by_dock(words).0 - MARGIN
                + native::lights_width(window).unwrap_or(LIGHTS_WIDTH)
                + AFTER_LIGHTS;
            dock::dock_view(
                dock,
                room - 2. * lights,
                &palette,
                &spots,
                &state,
                window,
                cx,
            )
        });
        let body = match (side, rail) {
            (_, None) if dock.is_some() => v_flex()
                .size_full()
                .p(px(MARGIN))
                .gap(px(GAP))
                .children(dock)
                .child(row),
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

        let floats: Vec<AnyElement> = floats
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
        // Nor where it fills the screen: the compositor resizes no maximised window.
        let grips =
            if cfg!(target_os = "windows") || window.is_fullscreen() || window.is_maximized() {
                Vec::new()
            } else {
                grips(&state, &palette)
            };
        let drawn_frame = frame::drawn(window);
        // Where the system finds the title bar by asking (Windows), it maximises and opens its menu itself: a press
        // the app answers there would be the system's no more.
        let gap_is_title = drawn_frame && !frame::ASKED_PARTS;
        let window_keys = match state.read(cx).lights_at {
            // In full screen the window has no frame of its own to close, shrink or fill.
            Some(at) if drawn_frame && !window.is_fullscreen() => Some(frame::window_keys(
                at,
                &self.window_key_names,
                self.close_request.clone(),
                &palette,
                window,
                cx,
            )),
            _ => None,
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
            // Before the floats are laid out, where they stood last frame is forgotten: they note it anew.
            .child(
                canvas(
                    move |_, window, cx| veil::forget(window, cx),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_0(),
            )
            // A release anywhere ends a press that might have moved the window, wherever the press was.
            .capture_any_mouse_up(move |_, _, cx| {
                release_state.update(cx, |state, _| {
                    state.pressed_to_move = None;
                    state.held_at = None;
                });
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
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                // Text on a slab lets its press through, for the window's selection to hear.
                if is_on_text(cx) {
                    return;
                }
                let had = gap_state.update(cx, |state, cx| {
                    let had = state.drawer.take().is_some();
                    if had {
                        cx.notify();
                    }
                    had
                });
                // Where the shell draws the frame, the gap is its title bar too: a double click maximises.
                if gap_is_title && event.click_count == 2 && !had {
                    window.zoom_window();
                } else if !had {
                    window.start_window_move();
                }
            })
            // …and a right click opens the system's menu of the window.
            .when(gap_is_title, |root| {
                root.on_mouse_down(MouseButton::Right, |event, window, cx| {
                    cx.stop_propagation();
                    window.show_window_menu(event.position);
                })
            })
            // On Windows the gaps are the window's title bar, found by the system under everything else.
            .children(frame::gap_ground())
            .child(body)
            .children(grips)
            .children(floats)
            // Toasts stand over the slabs and the floats; a dialog, deferred, stands over them.
            .child(crate::parts::ToastHost)
            .children(handles)
            .children(open)
            .children(follow)
            .children(window_keys)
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
                    held_by_edge(&state, edge, window, cx);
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

/// The window is pressed by `edge`: by its left or right, the slab at that edge takes what it gains or loses, and
/// once the window's width changes, every other slab keeps the width it had — the owner's from then on. A press that
/// draws nothing changes nothing.
fn held_by_edge(state: &Entity<State>, edge: ResizeEdge, window: &Window, cx: &mut App) {
    let side = match edge {
        ResizeEdge::Left | ResizeEdge::TopLeft | ResizeEdge::BottomLeft => Edge::First,
        ResizeEdge::Right | ResizeEdge::TopRight | ResizeEdge::BottomRight => Edge::Last,
        ResizeEdge::Top | ResizeEdge::Bottom => return,
    };
    let width = f32::from(frame::room(window).size.width);
    state.update(cx, |state, _| {
        state.edge = side;
        state.held_at = Some(width);
    });
}

/// The window's width changed since its edge was pressed: the row as it stood keeps its widths as the owner's.
fn hold_row(state: &Entity<State>, width: f32, window: &mut Window, cx: &mut App) {
    let (held_at, row) = {
        let state = state.read(cx);
        (state.held_at, state.row.clone())
    };
    if held_at.is_none_or(|at| (at - width).abs() < f32::EPSILON) {
        return;
    }
    state.update(cx, |state, _| state.held_at = None);
    if let Some(row) = row {
        let widths: Vec<f32> = row.iter().map(|slab| slab.width).collect();
        set_widths(state, &row, Some(&widths), window, cx);
    }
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

/// A slab with its content, scrolling by itself under its head; `width` in the row, or as wide as it is given (a
/// drawer); `lights` the room the window's three buttons take from its edge, where it holds them.
fn slab_view(
    slab: Slab,
    width: Option<f32>,
    lights: Option<f32>,
    tabs: Vec<AnyElement>,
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
        head,
        ..
    } = slab;
    let has_head = head.is_some();
    let head = head.map(|head| {
        let row = div()
            .id(SharedString::from(format!("{id}-head")))
            .flex_none()
            .flex()
            .items_center()
            .h(grown(SLAB_HEAD))
            .px(px(SLAB_PADDING))
            .when_some(lights, |row, room| row.pl(px(room)))
            .child(head);
        frame::title_bar(moves_window(row, state))
    });
    let wrapper = div()
        .h_full()
        .flex_none()
        .when_some(width, |slab, width| slab.w(px(width)))
        .when(width.is_none(), |slab| slab.size_full())
        // A click on a slab is the slab's: it moves no window and closes no drawer.
        .on_mouse_down(MouseButton::Left, |_, _, cx| keeps_press(cx))
        // A right click there is the surface's too: on Linux the gap under it opens the window's menu.
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        // On Windows the system asks for the window's parts under the pointer: the gap under it is no title bar here.
        .map(frame::over_gap);
    let surface = div()
        .size_full()
        .flex()
        .flex_col()
        .bg(match ground {
            Ground::Slab => palette.slab,
            Ground::Deep => palette.deep_slab(),
        })
        .border_1()
        .border_color(palette.slab_edge)
        .rounded(px(SLAB_RADIUS))
        .shadow(palette.slab_shadow())
        .children(head)
        .child(
            div()
                .id(id)
                .w_full()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .when_some(scroll, |content, scroll| content.track_scroll(&scroll))
                .p(px(SLAB_PADDING))
                // The first slab's top holds the window's three buttons, without a rail or with it at the bottom; a
                // head holds them in its row.
                .when(lights.is_some() && !has_head, |content| {
                    content.pt(px(SLAB_PADDING + LIGHTS_HEAD))
                })
                .when(has_head, |content| content.pt(px(UNDER_HEAD)))
                .child(content),
        )
        .children(tabs);
    let surface = if moves {
        moves_window(surface, state)
    } else {
        surface
    };
    noted(wrapper, spots, SLAB_RADIUS).child(surface)
}

/// The tabs of the slabs that fold by hand and are no drawers now (`drawer_at`), by the place of the slab they hang
/// on: the one after the folded slab in the row, or the one before it where none follows — then on that one's far edge,
/// mirrored. Several on one edge stand one below the other.
fn fold_tabs(
    slabs: &[Slab],
    in_row_at: &[bool],
    drawer_at: &[bool],
    palette: &Palette,
    window: &mut Window,
    cx: &mut App,
) -> HashMap<usize, Vec<AnyElement>> {
    let mut tabs: HashMap<usize, Vec<AnyElement>> = HashMap::new();
    for (index, slab) in slabs.iter().enumerate() {
        let Some(fold) = slab.fold.as_ref().filter(|_| !drawer_at[index]) else {
            continue;
        };
        let after = (index + 1..slabs.len()).find(|at| in_row_at[*at]);
        let before = (0..index).rev().find(|at| in_row_at[*at]);
        let Some((holder, mirrored)) = after.map(|at| (at, false)).or(before.map(|at| (at, true)))
        else {
            continue;
        };
        let held = tabs.entry(holder).or_default();
        let tab = fold_tab(&slab.id, fold, mirrored, held.len(), palette, window, cx);
        held.push(tab);
    }
    tabs
}

/// The tab that folds the slab `id` out of the row, or opens it again: on its neighbour's near edge (`mirrored`: the
/// neighbour stands before it), the `order`th on that edge. Its chevron points the way the slab goes.
fn fold_tab(
    id: &SharedString,
    fold: &SlabFold,
    mirrored: bool,
    order: usize,
    palette: &Palette,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let selector = id.clone();
    let id = ElementId::Name(SharedString::from(format!("{id}-fold")));
    let focus = focus_of(&id, window, cx);
    let focused = focus.is_focused(window);
    let folded = fold.folded;
    let on_fold = fold.on_fold.clone();
    // Toward the folded slab's side to fold it, away from it to open it again.
    let points_back = folded == mirrored;
    let top = FOLD_TAB_TOP + order as f32 * (FOLD_TAB_HEIGHT + FOLD_TAB_GAP);
    let name = fold.name.clone();
    let (well, quiet) = (palette.well, palette.quiet);
    BaseButton::new(id)
        .debug_selector(move || format!("fold-tab:{selector}"))
        .track_focus(&focus)
        .accessibility_label(name.clone())
        .aria_expanded(!folded)
        .tooltip(move |window, cx| crate::parts::Tip::new(name.clone()).build(window, cx))
        .absolute()
        .top(grown(top))
        .map(|tab| {
            if mirrored {
                tab.right_0().rounded_l(grown(FOLD_TAB_RADIUS))
            } else {
                tab.left_0().rounded_r(grown(FOLD_TAB_RADIUS))
            }
        })
        .w(grown(FOLD_TAB_WIDTH))
        .h(grown(FOLD_TAB_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .bg(well)
        .hover(move |tab| tab.bg(veiled(well, HOVER_VEIL)))
        .cursor_pointer()
        .keyed_ring(focused, window, cx)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            if let Some(on_fold) = &on_fold {
                on_fold(!folded, window, cx);
            }
        })
        .child(
            Icon::new(if points_back {
                IconName::ChevronLeft
            } else {
                IconName::ChevronRight
            })
            .size_3()
            .text_color(quiet),
        )
        .into_any_element()
}

fn float_view(float: Float, palette: &Palette, spots: &Spots, state: &Entity<State>) -> Div {
    let place = div().absolute();
    // Over a slab, measured from the slab's own edges; else from the window's.
    let (edge, inset) = if float.slab.is_some() {
        (SLAB_FLOAT_EDGE, SLAB_FLOAT_INSET)
    } else {
        (FLOAT_EDGE, FLOAT_INSET)
    };
    let place = match float.anchor {
        Anchor::TopRight => place.top(px(edge)).right(px(inset)),
        Anchor::TopLeft => place.top(px(edge)).left(px(inset)),
        Anchor::Top => place
            .top(px(edge))
            .left_0()
            .right_0()
            .flex()
            .justify_center(),
        Anchor::BottomRight => place.bottom(px(edge)).right(px(inset)),
        Anchor::BottomLeft => place.bottom(px(edge)).left(px(inset)),
        Anchor::Bottom => place
            .bottom(px(edge))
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
        .on_mouse_down(MouseButton::Left, |_, _, cx| keeps_press(cx))
        // A right click there is the surface's too: on Linux the gap under it opens the window's menu.
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        // On Windows the system asks for the window's parts under the pointer: the gap under it is no title bar here.
        .map(frame::over_gap);
    let surface = moves_window(surface, state).child(OnCard::new(float.content));
    place.child(floating(div(), spots).child(surface))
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
            let selector = id.clone();
            BaseButton::new(key_id)
                .debug_selector(move || format!("drawer-key:{selector}"))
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
        // A right click there is the surface's too: on Linux the gap under it opens the window's menu.
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        // On Windows the system asks for the window's parts under the pointer: the gap under it is no title bar here.
        .map(frame::over_gap)
        .children(keys);
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .right(px(MARGIN))
        .flex()
        .items_center()
        .child(floating(div(), spots).child(surface))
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

/// Whether the press now under way is on text the pointer chooses ([`press_on_text`]).
struct OnText(bool);

impl Global for OnText {}

/// Says that the press now under way is on text the pointer chooses. gpui-base's selection hears a press last of all, at
/// the window's root: the surfaces on its way there, which keep their presses to themselves, let this one through
/// ([`keeps_press`]).
pub(crate) fn press_on_text(cx: &mut App) {
    hold_still(cx);
    cx.set_global(OnText(true));
    // Once everybody heard this press.
    cx.defer(|cx| cx.set_global(OnText(false)));
}

/// Whether the press now under way is on text the pointer chooses: then it does nothing to what lies under the text.
pub(crate) fn is_on_text(cx: &App) -> bool {
    cx.try_global::<OnText>().is_some_and(|on| on.0)
}

/// Keeps a press on a surface from what lies under it, unless it is on text the pointer chooses. What lies under it asks
/// [`is_on_text`].
pub(crate) fn keeps_press(cx: &mut App) {
    if !is_on_text(cx) {
        cx.stop_propagation();
    }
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
#[allow(clippy::too_many_arguments)]
fn rail_view(
    rail: Rail,
    folded: bool,
    fold: f32,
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
            // On Windows the rail's head is a title bar: the key in it keeps the pointer for itself.
            .map(frame::over_gap)
            .flex_none()
            .size(grown(FOLD_KEY))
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
    // The fold key goes by the fold asked for; the pages, while a standing rail glides, by how far it has come.
    let folded = if lying { folded } else { fold >= HALF_FOLDED };
    let kept = Rc::clone(&state.read(cx).rail_pages);
    let (key_count, has_apart) = (rail.keys.len(), rail.apart.is_some());
    // In a low window the names go first, as a lying rail's do in a narrow one.
    let named = move |height: Pixels, window: &Window| {
        let inside = f32::from(height) - 2. * RAIL_LINE;
        names_fit_under(inside / words_scale(window), key_count, count, has_apart)
    };
    let height = kept.height.get().unwrap_or_else(|| {
        // Before it is laid out: as high as the window leaves it.
        window.viewport_size().height - px(2. * MARGIN)
    });
    let names = named(height, window);
    let look = if folded && !lying && names {
        PageLook::Under
    } else if folded {
        PageLook::Round
    } else {
        PageLook::Row { fills: !lying }
    };
    // The page a key brought the focus to: seen like the chosen one. A press moves nothing under the pointer.
    let keyed = window
        .last_input_was_keyboard()
        .then(|| {
            (0..count)
                .find(|index| focus_of(&page_id("rail", *index), window, cx).is_focused(window))
        })
        .flatten();
    let mut row = |index: usize, page: Page| -> AnyElement {
        let at = PageAt {
            kind: "rail",
            index,
            here: index == chosen,
            tab_stop: true,
            look,
        };
        page_view(page, at, palette, window, cx)
    };

    let mut pages: Vec<AnyElement> = Vec::new();
    let (mut chosen_child, mut keyed_child) = (None, None);
    for (index, page) in rail.pages.into_iter().enumerate() {
        if !lying
            && !folded
            && let Some((_, heading)) = sections.iter().find(|(at, _)| *at == index)
        {
            pages.push(
                div()
                    .pt(grown(10.))
                    .px(grown(12.))
                    .pb(grown(4.))
                    .text_xs()
                    .text_color(palette.rail_quiet)
                    .child(heading.clone())
                    .into_any_element(),
            );
        }
        if index == chosen {
            chosen_child = Some(pages.len());
        }
        if Some(index) == keyed {
            keyed_child = Some(pages.len());
        }
        pages.push(row(index, page));
    }
    let apart = rail.apart.map(|page| row(count, page));
    // In the rail each key is a stop of the Tab key of its own.
    let keys = rail_keys(rail.keys, folded, lying, &|_| true, palette, window, cx);
    // The rail's head: room for the window's three buttons — and on Windows a title bar, the window's natural handle.
    let head = frame::title_bar(div().id("rail-head"))
        .flex_none()
        .flex()
        .items_center();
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
        // As round as the slabs, whose glass is masked to the same corners.
        .rounded(px(SLAB_RADIUS))
        .shadow(if alive {
            palette.alive_shadow()
        } else {
            palette.slab_shadow()
        })
        .p(grown(RAIL_PAD))
        .flex()
        .gap(grown(RAIL_GAP))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        // A right click there is the surface's too: on Linux the gap under it opens the window's menu.
        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
        // On Windows the system asks for the window's parts under the pointer: the gap under it is no title bar here.
        .map(frame::over_gap);
    // The whole rail moves the window, its empty part and its pages alike.
    let surface = moves_window(surface, state);
    let surface = if lying {
        surface
            .flex_row()
            .items_center()
            .when(rail.side == Side::Top, |rail| {
                rail.child(head.w(px(LIGHTS_ROOM)).h_full())
            })
            .children(keys.map(|keys| keys.pr(grown(KEYS_GAP))))
            .children(pages)
            .child(div().flex_1())
            .children(apart)
            .child(fold_key)
    } else if folded {
        surface
            .flex_col()
            .items_center()
            .child(head.w_full().h(grown(HEAD)))
            .child(div().pb(grown(FOLD_KEY_BELOW)).child(fold_key))
            .when_some(keys, |rail, keys| rail.child(keys.pb(grown(KEYS_BELOW))))
            .child(standing_pages(
                pages,
                [chosen_child, keyed_child],
                true,
                &kept.scroll,
                window,
            ))
            .children(apart)
    } else {
        surface
            .flex_col()
            .child(
                head.w_full()
                    .h(grown(HEAD))
                    .justify_end()
                    .pr(grown(4.))
                    .child(fold_key),
            )
            .when_some(keys, |rail, keys| rail.child(keys.pb(grown(KEYS_BELOW))))
            .child(standing_pages(
                pages,
                [chosen_child, keyed_child],
                false,
                &kept.scroll,
                window,
            ))
            .children(apart)
    };
    // Standing, it is as wide as its fold has come: its pages show folded from halfway, so a name never stands cut.
    let width = (!lying).then_some(RAIL_OPEN + (RAIL_FOLDED - RAIL_OPEN) * fold);
    noted(
        div()
            .flex_none()
            .when_some(width, |rail, width| rail.w(grown(width)).h_full())
            .when(width.is_none(), |rail| rail.w_full().h(grown(RAIL_LYING))),
        spots,
        SLAB_RADIUS,
    )
    .child(surface)
    .when(!lying, |rail| {
        // Laid out after the pages: they are known where they stand.
        let measures = canvas(
            move |bounds, window, cx| {
                let height = bounds.size.height;
                kept.height.set(Some(height));
                let scrolled = kept.shows(keyed_child.or(chosen_child), height, look, window);
                if scrolled || named(height, window) != names {
                    window.defer(cx, |window, _| window.refresh());
                }
            },
            |_, (), _, _| {},
        );
        rail.child(measures.absolute().top_0().left_0().size_full())
    })
    .into_any_element()
}

/// How a page of the navigation shows itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PageLook {
    /// Its sign and its name in a row, filling the rail's width where it `fills` it (a standing rail).
    Row { fills: bool },
    /// Its sign, its name small under it: a folded standing rail.
    Under,
    /// Its sign alone in a round key, its name in its tooltip: a folded lying rail, a folded standing one in a low
    /// window, a dock whose names do not fit.
    Round,
}

/// Where a page is drawn: in the rail or the dock (`kind`, its id's start), its place among the pages, whether it is
/// the page shown, whether the Tab key stops at it, and how it shows itself.
struct PageAt {
    kind: &'static str,
    index: usize,
    here: bool,
    tab_stop: bool,
    look: PageLook,
}

/// The dot of the accent on a sign while something lives there: at its shoulder, standing out a little over its edge.
pub(crate) fn live_dot(palette: &Palette) -> Div {
    div()
        .absolute()
        .top(grown(-LIVE_OUT))
        .right(grown(-LIVE_OUT))
        .size(grown(LIVE_DOT))
        .rounded_full()
        .bg(palette.accent)
}

/// The id of page `index` of the navigation `kind`, by which its focus is known.
fn page_id(kind: &str, index: usize) -> ElementId {
    ElementId::Name(SharedString::from(format!("{kind}-page:{index}")))
}

/// A page's key: its sign in a circle — the chosen one's neutral, never the accent —, with a dot of the accent while
/// something lives there and the count of what waits; its name beside it, under it, or in its tooltip.
fn page_view(
    page: Page,
    at: PageAt,
    palette: &Palette,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let PageAt {
        kind,
        index,
        here,
        tab_stop,
        look,
    } = at;
    let pick = page.pick;
    let id = page_id(kind, index);
    let focus = focus_of(&id, window, cx);
    let focused = focus.is_focused(window);
    // What a screen reader hears: its name, what lives there, what waits.
    let named = [
        Some(&page.label),
        page.live.as_ref(),
        page.waiting.as_ref().map(|(_, named)| named),
    ]
    .into_iter()
    .flatten()
    .map(SharedString::as_ref)
    .collect::<Vec<&str>>()
    .join(", ");
    let sign = div()
        .relative()
        .flex_none()
        .size(grown(SIGN))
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
        }))
        // What lives there: a dot of the accent at the sign's shoulder.
        .when(page.live.is_some(), |sign| sign.child(live_dot(palette)));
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
            .h(grown(COUNT))
            .min_w(grown(COUNT))
            .px(grown(5.))
            .rounded_full()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .bg(palette.accent)
            .text_color(palette.accent_ink)
            .child(count)
    });
    // A round page shows its name in its tooltip where the app gives none of its own.
    let tip = match (page.tip, look) {
        (None, PageLook::Round) => Some((page.label.clone(), None)),
        (tip, _) => tip,
    };
    let base = BaseButton::new(id)
        .debug_selector(move || format!("{kind}-page:{index}"))
        .selected(here)
        .track_focus(&focus)
        .tab_stop(tab_stop)
        .accessibility_label(SharedString::from(named))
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
    // Folded, the count sits on the sign's shoulder.
    let signed = |sign: Div, count: Option<Div>| {
        div().relative().child(sign).children(count.map(|count| {
            div()
                .absolute()
                .top(grown(COUNT_OFFSET.0))
                .right(grown(COUNT_OFFSET.1))
                .child(count)
        }))
    };
    match look {
        PageLook::Under => base
            .w_full()
            .py(grown(UNDER_PAD))
            .flex_col()
            .justify_center()
            .gap(grown(UNDER_GAP))
            .rounded(grown(14.))
            .hover(|row| row.bg(palette.rail_wash))
            .child(signed(sign, count))
            .child(
                div()
                    .debug_selector(move || format!("{kind}-name:{index}"))
                    .text_size(grown(UNDER_NAME))
                    .line_height(relative(LABEL_LINE))
                    .max_w(grown(RAIL_FOLDED - FOLDED_NAME_INSET))
                    .truncate()
                    .child(page.label),
            )
            .into_any_element(),
        PageLook::Round => base
            .flex_none()
            .size(grown(ROW))
            .justify_center()
            .rounded_full()
            .when(here, |row| row.bg(palette.rail_wash))
            .when(!here, |row| row.hover(|row| row.bg(palette.rail_wash)))
            .child(signed(sign, count))
            .into_any_element(),
        PageLook::Row { fills } => base
            .h(grown(ROW))
            .when(fills, |row| row.w_full())
            .pl(grown(5.))
            .pr(grown(12.))
            .justify_start()
            .gap(grown(10.))
            .rounded_full()
            .text_sm()
            .when(here, |row| row.bg(palette.rail_wash))
            .when(!here, |row| row.hover(|row| row.bg(palette.rail_wash)))
            .child(sign)
            .child(
                div()
                    .debug_selector(move || format!("{kind}-label:{index}"))
                    .flex_1()
                    .min_w_0()
                    .line_height(relative(LABEL_LINE))
                    .truncate()
                    .child(page.label),
            )
            .children(count)
            .into_any_element(),
    }
}

/// The pages of a standing rail, filling the room between its keys and the page apart: they scroll where a short
/// window — or words grown large — leaves them less room than they take, and grow fainter towards where more follow.
/// Their children `whole` stay as they are: the page shown, and the one the keys are at.
fn standing_pages(
    pages: Vec<AnyElement>,
    whole: [Option<usize>; 2],
    folded: bool,
    scroll: &ScrollHandle,
    window: &Window,
) -> impl IntoElement {
    let fading = Fading::of(scroll, Axis::Vertical, 0..pages.len(), window);
    let pages: Vec<AnyElement> = pages
        .into_iter()
        .enumerate()
        .map(|(child, page)| {
            let strength = if whole.contains(&Some(child)) {
                1.
            } else {
                fading.strength(child)
            };
            // As high as it is: in a low rail the pages scroll, they are not pressed together.
            div()
                .flex_none()
                .w_full()
                .flex()
                .when(folded, |page| page.justify_center())
                .opacity(strength)
                .child(page)
                .into_any_element()
        })
        .collect();
    let row = div()
        .id("rail-pages")
        .flex_1()
        .min_h_0()
        // Stretched, so the room for a page's focus ring, given back outside, widens it to the rail's inner width;
        // the scroller clips what lies beyond it.
        .self_stretch()
        .p(grown(PAGE_RING_ROOM))
        .m(grown(-PAGE_RING_ROOM))
        .debug_selector(|| "rail-pages".into())
        .overflow_y_scroll()
        .track_scroll(scroll)
        .flex()
        .flex_col()
        .gap(grown(RAIL_GAP))
        .children(pages);
    div()
        .flex_1()
        .min_h_0()
        .self_stretch()
        .flex()
        .flex_col()
        .child(row)
        .child(fading.settling())
}

/// The rail's keys in a row — or a column in a folded standing rail —: `None` where it has none. Folded or lying,
/// each is its icon alone; in an open standing rail the first wears its word and stretches.
fn rail_keys(
    keys: Vec<RailKey>,
    folded: bool,
    lying: bool,
    tab_stop: &dyn Fn(&RailKey) -> bool,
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
            let stops = tab_stop(&key);
            let press = key.press;
            let tip = key.label.clone();
            BaseButton::new(id)
                .selected(key.pressed)
                .disabled(key.disabled)
                .track_focus(&focus)
                .tab_stop(stops)
                .accessibility_label(key.label.clone())
                .h(grown(ROW))
                .flex_none()
                .rounded_full()
                .bg(ground)
                .text_color(ink)
                .when(key.disabled, |key| {
                    key.opacity(DISABLED)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        // A right click there is the surface's too: on Linux the gap under it opens the window's menu.
                        .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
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
                            .gap(grown(KEY_ICON_GAP))
                            .px(grown(KEY_SIDE))
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(
                                div()
                                    .min_w_0()
                                    .line_height(relative(LABEL_LINE))
                                    .truncate()
                                    .child(tip),
                            )
                    } else {
                        key.w(grown(ROW))
                            .justify_center()
                            .tooltip(move |window, cx| {
                                crate::parts::Tip::new(tip.clone()).build(window, cx)
                            })
                    }
                })
                .into_any_element()
        })
        .collect();
    let row = div()
        .flex()
        .gap(grown(KEYS_GAP))
        .items_center()
        .children(laid);
    Some(if folded && !lying {
        row.flex_col()
    } else if lying {
        row.flex_row()
    } else {
        row.flex_row().w_full()
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::assets::IconName;
    use gpui_kit::{
        AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement, Pixels,
        Render, Styled as _, TestAppContext, VisualTestContext, Window, WindowBounds,
        WindowOptions, div, point, px, size,
    };

    use super::{Anchor, Float, Page, Rail, Shell, Slab, fold_to, names_fit_under};
    use crate::motion::Turning;
    use crate::testing::Opened as _;

    /// What Inter's ascent and descent take together, of the font size: a label's box at least this tall keeps the
    /// dots over a capital and the tail under the line.
    const INTER_EXTENT: f32 = 1.21;
    /// The size of a rail page's words, of the rem: GPUI's `text_sm`.
    const RAIL_TEXT: f32 = 0.875;

    /// A window with a rail of one page, whose label has a capital umlaut.
    struct Railed;

    impl Render for Railed {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let page = Page::new(IconName::Inbox, "Überblick", Rc::new(|_, _| {}));
            Shell::new("railed")
                .rail(Rail::new().pages([page]).chosen(0))
                .slab(Slab::new("only", div()))
        }
    }

    #[test]
    fn the_rail_glides_where_the_owner_folds_it_and_is_there_at_once_where_the_window_folds_it() {
        let mut fold = Turning::default();
        fold_to(&mut fold, true, 1200., Some(1200.));
        assert!(
            fold.open && fold.shown(false).1,
            "folded by hand, it glides"
        );
        let mut fold = Turning::default();
        fold_to(&mut fold, true, 900., Some(910.));
        assert_eq!(
            fold.shown(false),
            (1., false),
            "folded by a narrower window, at once"
        );
        fold_to(&mut fold, true, 900., Some(900.));
        assert_eq!(
            fold.shown(false),
            (1., false),
            "folded already, nothing moves"
        );
    }

    /// A window with a list and a page beside it, a status pill over the page's foot and a player at the window's
    /// corner.
    struct WithStatus;

    impl Render for WithStatus {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let marked = |name: &'static str| div().debug_selector(move || name.into()).size_full();
            let status = div()
                .debug_selector(|| "status".into())
                .w(px(60.))
                .h(px(20.));
            let player = div()
                .debug_selector(|| "player".into())
                .w(px(60.))
                .h(px(20.));
            Shell::new("status")
                .slab(Slab::new("list", marked("list")).width(Some(300.)))
                .slab(Slab::new("page", marked("page")))
                .float(
                    Float::new("status", status)
                        .anchor(Anchor::Bottom)
                        .over_slab("page"),
                )
                .float(Float::new("player", player).anchor(Anchor::BottomRight))
        }
    }

    #[gpui_kit::test]
    fn a_float_over_a_slab_stands_in_the_middle_of_its_foot(cx: &mut TestAppContext) {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| WithStatus)
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        let page = visual.debug_bounds("page").expect("the page is drawn");
        let list = visual.debug_bounds("list").expect("the list is drawn");
        let status = visual.debug_bounds("status").expect("the status is drawn");
        let middle = |bounds: Bounds<Pixels>| bounds.origin.x + bounds.size.width / 2.;
        assert!(
            (middle(status) - middle(page)).abs() < px(1.),
            "the status ({status:?}) stands in the middle of the page ({page:?}), not of the window"
        );
        assert!(status.origin.x > list.origin.x + list.size.width);
        let player = visual.debug_bounds("player").expect("the player is drawn");
        assert_eq!(
            status.bottom(),
            player.bottom(),
            "the status stands in one line with a float over the window"
        );
    }

    /// A window with a shelf that folds and yields beside a page, or stays.
    struct Beside {
        folded: bool,
        stays: bool,
    }

    /// The shelf's width in the row, and the least the page asks for, px.
    const SHELF: f32 = 260.;
    const PAGE: f32 = 500.;

    impl Render for Beside {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let marked = |name: &'static str| div().debug_selector(move || name.into()).size_full();
            let window = cx.entity();
            let shelf = Slab::new("shelf", marked("shelf"))
                .min(200.)
                .grow(0.)
                .width(Some(SHELF))
                .yields("Shelf", IconName::PanelLeft)
                .folds("Shelf")
                .folded(self.folded)
                .on_fold(move |folded, _, cx| {
                    window.update(cx, |window, cx| {
                        window.folded = folded;
                        cx.notify();
                    });
                });
            let shelf = if self.stays { shelf.stays() } else { shelf };
            Shell::new("beside")
                .slab(shelf)
                .slab(Slab::new("page", marked("page")).min(PAGE))
        }
    }

    #[gpui_kit::test]
    fn a_slab_that_folds_and_yields_is_a_drawer_where_it_has_no_room(cx: &mut TestAppContext) {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                // Folds and drawers are there at once: they come by the clock on the wall.
                cx.set_reduce_motion(true);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| Beside {
                        folded: false,
                        stays: false,
                    })
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        let resize = |width: f32, visual: &mut VisualTestContext| {
            visual.simulate_resize(size(px(width), px(600.)));
            visual.run_until_parked();
            visual.update(|window, _| window.refresh());
            visual.run_until_parked();
        };
        let press = |name: &'static str, visual: &mut VisualTestContext| {
            let at = visual.debug_bounds(name).expect("it is drawn").center();
            visual.simulate_click(at, gpui_kit::Modifiers::none());
            visual.run_until_parked();
        };
        let (wide, narrow) = (1100., 600.);
        let (key, tab) = ("drawer-key:shelf", "fold-tab:shelf");

        resize(wide, &mut visual);
        let beside = visual.debug_bounds("shelf").expect("beside the page");
        assert!(visual.debug_bounds(key).is_none());
        press(tab, &mut visual);
        assert!(visual.debug_bounds("shelf").is_none(), "folded by hand");
        assert!(visual.debug_bounds(tab).is_some());

        resize(narrow, &mut visual);
        assert!(visual.debug_bounds("shelf").is_none());
        assert!(
            visual.debug_bounds(tab).is_none(),
            "its key opens it here, not a tab that would seem to do nothing"
        );
        press(key, &mut visual);
        let drawer = visual.debug_bounds("shelf").expect("open as a drawer");
        assert_eq!(drawer.size.width, beside.size.width, "as wide as there");

        resize(wide, &mut visual);
        assert!(
            visual.debug_bounds("shelf").is_none(),
            "the owner's fold holds again"
        );
        resize(narrow, &mut visual);
        assert!(
            visual.debug_bounds("shelf").is_none(),
            "the drawer closed with the wide window, it does not come back by itself"
        );
        resize(wide, &mut visual);
        press(tab, &mut visual);
        assert!(visual.debug_bounds("shelf").is_some());
        resize(narrow, &mut visual);
        assert!(
            visual.debug_bounds("shelf").is_none() && visual.debug_bounds(key).is_some(),
            "one that stands open is a drawer there, too"
        );
    }

    #[gpui_kit::test]
    fn a_slab_that_stays_is_no_drawer_and_folds_all_the_same(cx: &mut TestAppContext) {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                cx.set_reduce_motion(true);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| Beside {
                        folded: false,
                        stays: true,
                    })
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.simulate_resize(size(px(600.), px(600.)));
        visual.run_until_parked();
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
        assert!(visual.debug_bounds("shelf").is_some(), "in the row still");
        assert!(visual.debug_bounds("drawer-key:shelf").is_none());
        let tab = visual.debug_bounds("fold-tab:shelf").expect("it folds");
        visual.simulate_click(tab.center(), gpui_kit::Modifiers::none());
        visual.run_until_parked();
        assert!(visual.debug_bounds("shelf").is_none());
        assert!(visual.debug_bounds("fold-tab:shelf").is_some());
    }

    #[gpui_kit::test]
    fn a_rail_page_keeps_room_for_the_dots_over_its_capital(cx: &mut TestAppContext) {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| Railed)
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        let label = visual
            .debug_bounds("rail-label:0")
            .expect("the page's label is drawn");
        let font = visual.update(|window, _| window.rem_size() * RAIL_TEXT);
        assert!(
            label.size.height >= font * INTER_EXTENT,
            "the label's box ({:?}) clips what rises above a {font:?} capital",
            label.size.height,
        );
    }

    /// A window with a rail of `pages` pages and one apart, folded or not.
    struct Low {
        pages: usize,
        chosen: usize,
        folded: bool,
    }

    impl Render for Low {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let page = |name: String| Page::new(IconName::Inbox, name, Rc::new(|_, _| {}));
            let pages = (0..self.pages).map(|index| page(format!("Seite {index}")));
            let rail = Rail::new()
                .pages(pages)
                .apart(page("Einstellungen".into()))
                .chosen(self.chosen)
                .folded(Some(self.folded));
            Shell::new("low").rail(rail).slab(Slab::new("only", div()))
        }
    }

    /// `low` in a window `width` by `height` px, its words `scale` times as large.
    fn low_window(
        low: Low,
        (width, height, scale): (f32, f32, f32),
        cx: &mut TestAppContext,
    ) -> (VisualTestContext, Entity<Low>) {
        let made: Rc<RefCell<Option<Entity<Low>>>> = Rc::default();
        let making = Rc::clone(&made);
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                gpui_kit::component::Theme::update(cx, |theme| {
                    theme.font_size = px(crate::parts::WORDS * scale);
                });
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(0.), px(0.)),
                        size: size(px(width), px(height)),
                    })),
                    ..WindowOptions::default()
                };
                gpui_kit::open_window(options, cx, move |_, cx| {
                    let page = cx.new(|_| low);
                    *making.borrow_mut() = Some(page.clone());
                    page
                })
            })
            .opened(cx)
            .0;
        let visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        (visual, made.take().expect("the page is made"))
    }

    /// Whether page `index` is seen whole among the rail's pages.
    fn page_is_seen(visual: &mut VisualTestContext, index: usize) -> bool {
        let name: &'static str = Box::leak(format!("rail-page:{index}").into_boxed_str());
        let page = visual.debug_bounds(name).expect("the page is laid out");
        let pages = visual
            .debug_bounds("rail-pages")
            .expect("the pages are drawn");
        page.top() >= pages.top() && page.bottom() <= pages.bottom()
    }

    #[gpui_kit::test]
    fn a_folded_rail_shows_its_signs_alone_where_a_low_window_has_no_room_for_the_names(
        cx: &mut TestAppContext,
    ) {
        let four = |chosen| Low {
            pages: 4,
            chosen,
            folded: true,
        };
        let (mut high, _) = low_window(four(3), (480., 520., 1.), cx);
        assert!(high.debug_bounds("rail-name:0").is_some());
        assert!(page_is_seen(&mut high, 3));
        let (mut low, _) = low_window(four(3), (480., 390., 1.), cx);
        assert!(low.debug_bounds("rail-name:0").is_none());
        for index in 0..4 {
            assert!(page_is_seen(&mut low, index), "page {index}");
        }
        assert!(low.debug_bounds("rail-page:4").is_some(), "the page apart");
    }

    #[gpui_kit::test]
    fn the_page_shown_comes_into_sight_where_not_all_have_room(cx: &mut TestAppContext) {
        // Grown words: the signs alone are a little too high.
        let low = Low {
            pages: 4,
            chosen: 3,
            folded: true,
        };
        let (mut visual, _) = low_window(low, (700., 500., 1.5), cx);
        assert!(visual.debug_bounds("rail-name:0").is_none());
        assert!(page_is_seen(&mut visual, 3));

        for folded in [true, false] {
            let low = Low {
                pages: 20,
                chosen: 0,
                folded,
            };
            let (mut visual, page) = low_window(low, (900., 400., 1.), cx);
            assert!(page_is_seen(&mut visual, 0));
            for chosen in [15, 2] {
                visual.update(|_, cx| {
                    page.update(cx, |page, cx| {
                        page.chosen = chosen;
                        cx.notify();
                    })
                });
                visual.run_until_parked();
                assert!(
                    page_is_seen(&mut visual, chosen),
                    "page {chosen}, folded: {folded}"
                );
            }
            // In the middle of many, a piece of the next one is seen as well.
            visual.update(|_, cx| page.update(cx, |page, _| page.chosen = 10));
            visual.update(|window, _| window.refresh());
            visual.run_until_parked();
            let next = visual.debug_bounds("rail-page:11").expect("laid out");
            let pages = visual.debug_bounds("rail-pages").expect("drawn");
            assert!(next.top() < pages.bottom() - px(8.), "folded: {folded}");
            visual.update(|_, cx| page.update(cx, |page, _| page.chosen = 2));
            visual.update(|window, _| window.refresh());
            visual.run_until_parked();
            // Words grown larger push it down; it is brought back.
            visual.update(|_, cx| {
                page.update(cx, |page, _| page.chosen = 6);
                gpui_kit::component::Theme::update(cx, |theme| {
                    theme.font_size = px(crate::parts::WORDS * 1.5);
                });
            });
            visual.update(|window, _| window.refresh());
            visual.run_until_parked();
            assert!(page_is_seen(&mut visual, 6), "grown, folded: {folded}");
            visual.update(|_, cx| {
                page.update(cx, |page, _| page.chosen = 2);
                gpui_kit::component::Theme::update(cx, |theme| {
                    theme.font_size = px(crate::parts::WORDS);
                });
            });
            visual.update(|window, _| window.refresh());
            visual.run_until_parked();
            // The page apart is always in sight: nothing scrolls for it.
            visual.update(|_, cx| page.update(cx, |page, _| page.chosen = 20));
            visual.update(|window, _| window.refresh());
            visual.run_until_parked();
            assert!(page_is_seen(&mut visual, 2));
        }
    }

    #[gpui_kit::test]
    fn a_page_the_tab_key_reaches_comes_into_sight(cx: &mut TestAppContext) {
        let low = Low {
            pages: 20,
            chosen: 0,
            folded: true,
        };
        let (mut visual, _) = low_window(low, (900., 400., 1.), cx);
        // The fold key, then page after page.
        for _ in 0..13 {
            visual.simulate_keystrokes("tab");
            visual.run_until_parked();
        }
        assert!(page_is_seen(&mut visual, 11) || page_is_seen(&mut visual, 12));
        assert!(!page_is_seen(&mut visual, 0));
    }

    #[test]
    fn the_names_stand_under_the_signs_while_all_of_them_have_room() {
        // Head 44, fold key 26 and 8 below it, the rail's own room 20, three gaps of 4; each page 56.5.
        let taken = 44. + 34. + 20. + 3. * 4. + 5. * 56.5 + 3. * 4.;
        assert!(names_fit_under(taken, 0, 4, true));
        assert!(!names_fit_under(taken - 1., 0, 4, true));
        // Two keys above the pages: 38 each, 6 between them, 10 below and the gap.
        assert!(names_fit_under(taken + 96., 2, 4, true));
        assert!(!names_fit_under(taken + 95., 2, 4, true));
        assert!(names_fit_under(taken - 60.5, 0, 4, false));
    }
}
