//! The parts of the floating look (`docs/plans/library.md` Q13, Q14): drawn by Schimmer itself on GPUI's elements, in
//! the palette's roles only ([`crate::shell::Palette`]), so an app's own colours (Q22) reach every one of them. Their
//! language: pills; what is chosen wears the ink, never the accent; the accent only for the one primary action and
//! what lives; fields and tracks are wells. Their behaviour — focus, Enter and Space, what a screen reader hears — is
//! gpui-base's unstyled primitives'; their motion follows reduced motion.
//!
//! They come in groups (Q21 step 3): the page's sentence, then keys, choices and tabs, then values and words — sliders
//! and fields, then what shows — chips, badges, progress, figures, rows, headings, empty states and avatars, the table
//! —, what lies over the page — menus, popovers, dialogs, toasts, disclosures — and pictures; then hints and room — the
//! tooltip, a notice, placeholders while something loads, keys shown, a split with a seam that moves; then forms — a
//! field with its label, help and fault, a form, a link, a list of facts, a one-time code; then more input — a field
//! with suggestions, chips in a field, a password, a place for files, a shortcut; then commands and tools — a command
//! palette, a menu bar, dropdown and split keys, a toggle group, a toolbar, a hover card; then days and times — a
//! calendar, a date field for a day or a span, a time field; then structure and ways — a breadcrumb, pages, a stepper,
//! a tree, a long list that draws only what is in sight, and the shelf that stands beside a page and leads through it
//! ([`Shelf`]); then room — a scroll area with Schimmer's scrollbar, a dock of
//! areas with tabs, a frame of a fixed shape; then colour — a picker and a field that opens it; then text and what
//! shows more — Markdown, code with its words told apart, a key that copies, a gauge, a carousel; and charts — lines
//! and areas, bars, a pie, points, a heatmap, a sparkline; a conversation's messages and its field; content in a
//! typeface and a size of its own, and a picker of typefaces; a media player's controls and a video's surface; small
//! ones — a rating of stars, an activity feed, a stack of avatars, a picture to crop, one to draw on; and a developer's
//! tools — a file's changes (a diff), drawn with the lines of code an editor will share, a graph of what comes after
//! what, laid out in columns on a plane, and a terminal's screen (`terminal`, feature `terminal`), and an editor's
//! surface (`editor`, feature `editor`).
//! [`page`] puts them together into what a page is built of: cards of rows, their heads and entries.

mod activity;
mod alive;
mod back;
mod breaks;
mod card;
mod chart;
mod chat;
mod check;
mod chip;
mod choice;
mod code;
mod code_picture;
mod color;
mod combo;
mod command;
mod content;
mod crop;
mod datagrid;
mod date;
mod diff;
mod disclosure;
mod drop;
mod dropdown;
pub(crate) mod edge;
#[cfg(feature = "editor")]
pub mod editor;
mod facts;
mod field;
mod figure;
mod file;
mod finder;
mod form;
mod graph;
mod head;
mod heading;
mod hits;
mod hover;
mod intercept;
mod kbd;
mod key;
mod light_box;
pub(crate) mod lines;
mod link;
mod markdown;
mod marker;
mod markup;
mod media;
mod menu;
mod network;
mod notice;
mod otp;
mod overlay;
pub mod page;
mod panes;
mod picture;
mod plane;
mod popover;
mod progress;
mod rating;
mod reading;
mod selecting;
mod setting;
mod sheet;
mod shelf;
mod shortcut;
mod sign;
mod skeleton;
mod slider;
mod sort;
mod sought;
mod space;
mod split;
mod statement;
mod steps;
mod structure;
mod switch;
mod table;
pub(crate) mod tabs;
mod tags;
#[cfg(feature = "terminal")]
pub mod terminal;
mod tip;
mod toast;
mod toolbar;
mod typeface;

pub use activity::{ActivityEntry, ActivityFeed};
pub use alive::Alive;
pub use breaks::Words;
pub use card::{CARD_CORNER, Card};
pub use chart::{BarChart, Heatmap, LineChart, PieChart, Points, ScatterChart, Series, Sparkline};
pub use chat::{
    ChatAsk, ChatAttachment, ChatFile, ChatHistory, ChatInput, ChatLog, ChatMessage, ChatPlace,
    ChatQueued, ChatSpot, ChatSuggestion, ChatWriting, INPUT_ROWS,
};
pub use check::{Check, Radio, Radios};
pub use chip::{Badge, BadgeTone, Chip};
pub use choice::Choice;
/// The day the calendar and the date field take and give, and what tells its weekday: an app need not name chrono
/// itself.
pub use chrono::{Datelike, NaiveDate, Weekday};
pub use code::{CodeView, CopyKey};
pub use code_picture::CodePicture;
pub use color::{ColorField, ColorNames, ColorPicker};
pub use combo::Combobox;
pub use command::{Command, CommandPalette};
pub use content::{Carousel, Gauge};
pub use crop::ImageCrop;
pub use datagrid::{ColumnLayout, DataGrid, GridColumn};
pub use date::{Calendar, CalendarNames, DateField, TimeField};
pub use diff::{
    Change, DiffFold, DiffLayout, DiffLine, DiffPlace, DiffRow, DiffSide, DiffView, DiffWords,
    HunkAction, SplitRow, Unfold, split_rows,
};
pub use disclosure::{Accordion, Disclosure};
pub use drop::{DropTakes, DropZone};
pub(crate) use dropdown::hung_from;
pub use dropdown::{DropdownKey, MenuBar, SplitKey};
pub use facts::Facts;
pub use field::{NumberField, PasswordField, SearchField, TextArea, TextField};
pub use figure::{Figure, Row, Trend};
pub use file::{FilePlace, FileView};
pub use finder::{Finder, Found};
pub use form::{Form, FormField};
pub use graph::{EdgeStyle, GraphEdge, GraphNode, GraphNodeKind, GraphTone, GraphView, GraphWords};
pub use head::Head;
pub use heading::{Avatar, AvatarStack, Divider, EmptyState, SectionHeading};
pub use hits::{Hit, HitGroup, SearchHits};
pub use hover::HoverCard;
pub use kbd::Kbd;
pub use key::Key;
pub(crate) use key::veiled;
pub use light_box::{BoxNames, LightBox};
pub use lines::{Span, Token};
pub use link::Link;
pub use markdown::Markdown;
pub use markup::{ImageMarkup, Mark, MarkColour, MarkShape, Markup, MarkupNames};
pub use media::{MediaNames, MediaPlayer};
pub use menu::{ContextMenu, Picker};
pub use network::{NetworkEdge, NetworkNode, NetworkView};
pub use notice::{Notice, NoticeTone};
pub use otp::OtpField;
pub use overlay::{MenuItem, sheet};
pub use panes::{
    PaneBounds, PaneDrop, PaneGroup, PaneGroupBounds, PaneMove, PaneNode, PaneSide, PaneSplit,
    PaneTab, PaneTarget, Panes,
};
pub use picture::{Fit, Picture, Pictures};
pub use plane::{Plane, PlaneView};
pub use popover::{Dialog, Popover};
pub use progress::{Progress, Spinner};
pub use rating::Rating;
pub use reading::Reading;
pub use selecting::Selectable;
pub use setting::SettingRow;
pub use sheet::Sheet;
pub use shelf::{Shelf, ShelfMark, ShelfRow, ShelfWords};
pub use shortcut::ShortcutField;
pub use skeleton::Skeleton;
pub use slider::Slider;
pub use sort::{LaneMove, SortBoard, SortItem, SortLane, SortMove};
pub use sought::{Sought, hits_in};
pub use space::{AspectRatio, ScrollArea, into_sight};
pub use split::{Split, SplitWay};
pub use statement::{STATEMENT_SIZE, Statement};
pub use steps::{StepState, WorkStep, WorkSteps};
pub use structure::{Breadcrumb, LongList, Pagination, Stepper, Tree, TreeItem, TreeMove};
pub use switch::Switch;
pub use table::{Column, Order, Table};
pub use tabs::{Tabs, TabsLook};
pub use tags::Tags;
pub use tip::{Tip, tip};
pub use toast::{Toast, ToastHost, show as show_toast};
pub(crate) use toolbar::along;
pub use toolbar::{ToggleGroup, ToggleItem, Tool, ToolLabels, Toolbar};
pub use typeface::FontPicker;

use std::panic::Location;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    App, Div, ElementId, FocusHandle, Hsla, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, ParentElement as _, Pixels, Rems, SharedString, Styled as _, Window, div, rems,
};

use crate::shell::{Palette, light_ground};

/// The size of the words the parts are drawn for, px: the theme's (`theme.json`). The shell sets the window's rem to it
/// times the words' scale ([`crate::shell::text_scale`]).
pub const WORDS: f32 = 14.;

/// A length that grows and shrinks with the words: `value` px where they stand at their own size ([`WORDS`]), twice
/// that where the owner asks for words twice as large. Every size of a part is one, so a key, a field or a row of a
/// table holds its words at any scale; an app lays out its own pages with it for the same reason.
pub fn grown(value: f32) -> Rems {
    rems(value / WORDS)
}

/// [`grown`] measured now, in the window's pixels: for a length that is counted rather than laid out — a row of a
/// long list, a step of a drag, a point drawn on a canvas.
pub fn grown_px(value: f32, window: &Window) -> Pixels {
    window.rem_size() * (value / WORDS)
}

/// Draws the view that shows `state` again once this frame is done: for a part that measured, while it was laid out,
/// something other than it was drawn with. A plain `cx.notify()` is lost there: GPUI drops one made while it draws.
pub(crate) fn draw_again<T: 'static>(state: &gpui_kit::Entity<T>, window: &Window, cx: &mut App) {
    let state = state.downgrade();
    window.defer(cx, move |_, cx| {
        // Gone with its part by then: nothing to draw.
        state.update(cx, |_, cx| cx.notify()).ok();
    });
}

/// Sets the words to the look's own size ([`WORDS`]) in a test's windows, as the shell's dress does in an app's: the
/// theme's root sets every window's rem from it in each frame.
#[cfg(test)]
pub(crate) fn words_at_own_size(cx: &mut App) {
    gpui_kit::component::Theme::update(cx, |theme| theme.font_size = gpui_kit::px(WORDS));
}

/// How much larger the words stand in `window` than their own size ([`WORDS`]): a length measured there, divided by
/// it, is the length a part names in its constants.
pub(crate) fn words_scale(window: &Window) -> f32 {
    f32::from(window.rem_size()) / WORDS
}

/// The height of a control: a key, a choice, a tab of pills, px at the words' own size ([`grown`]).
pub const CONTROL_HEIGHT: f32 = 32.;
/// The height of the one primary action: the largest thing to press on a page, px at the words' own size.
pub const PRIMARY_HEIGHT: f32 = 36.;
/// How far a key dips while pressed, px.
const DIP: f32 = 1.;
/// How faint a part is that cannot be used.
pub(crate) const DISABLED: f32 = 0.45;
/// How strongly a control's edge shows: the ink, faint — it reads on a slab and on a card, light or dark.
pub(crate) const EDGE: f32 = 0.16;
/// How strongly the edge of an empty mark shows — a check, a radio, a switch that is off: a state that must be seen,
/// so 3 : 1 on a card, light or dark (WCAG 1.4.11).
pub(crate) const MARK_EDGE: f32 = 0.46;
/// How much stronger a field's bounds show under the pointer, of the ink.
const BOUNDS_HOVER: f32 = 0.2;
/// How deep the empty track of a switch or a slider lies on a light ground: the ink, faint. A well a shade darker
/// than paper hardly shows there under a light thumb.
const TRACK_DEEP: f32 = 0.14;
/// Where a part changing state counts as changed: halfway.
const HALFWAY: f32 = 0.5;
/// How much a key lightens under the pointer and darkens pressed, as a veil over its colour.
pub(crate) const HOVER_VEIL: f32 = 0.08;
pub(crate) const PRESS_VEIL: f32 = 0.12;
/// The line height, of the font size, of a label clipped inside gpui-kit's `base::Button` (one that is cut short
/// with an ellipsis); elsewhere a label inherits a roomier one. The key sets its text box to the font size, and a
/// clip there cuts what rises above the capitals and hangs below the line — Ü's dots, Å's ring, a "g" — which
/// Inter's ascent and descent (1.21 together) need room for.
pub(crate) const LABEL_LINE: f32 = 1.25;

/// A part that cannot be used still keeps its presses: one on a disabled key in a row is not the row's.
trait Inert: InteractiveElement + Sized {
    /// Presses on it go no further.
    fn inert(self) -> Self {
        self.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }
}

impl<E: InteractiveElement> Inert for E {}

/// Words a screen reader reads where they stand, drawn as any words are. GPUI tells a screen reader nothing of a
/// plain string in the window — `.child("…")` is seen, not heard —, only of an element with an id and a role: these
/// are one, read as a label. A part's own words go through it; so do an app's words that say something on their own,
/// not on a part that names itself — a table's cells, a line in a list, a paragraph of the app's. `id` is unique
/// among its siblings. A command in it keeps its options and its name whole at a line's end.
pub fn words(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Words {
    Words::new(id.into(), text.into())
}

/// The id of a part's words where the part takes no id: where the app made it and what it says. Two such parts side
/// by side — two cards titled alike in a loop aside — differ in one or the other, and GPUI ends a debug build on two
/// nodes with one id once a screen reader listens (`docs/pitfalls.md`).
pub(crate) fn made_at(at: &'static Location<'static>, words: &str) -> ElementId {
    ElementId::Name(SharedString::from(format!(
        "{}:{}:{}:{words}",
        at.file(),
        at.line(),
        at.column()
    )))
}

/// A line drawn in content — a rule under a head, the edge of a chip or a frame on a card: the ink, faint, as a
/// control's edge is. A slab's lit rim (`Palette::slab_edge`) is no such line: on a light card it vanishes.
pub fn line(palette: &Palette) -> Hsla {
    palette.ink.opacity(palette.edge)
}

/// The bounds of a field — a well that is written in, or one that opens a list, a calendar or colours —: as strong as
/// an empty mark's edge, 3 : 1 on a slab and on a card (WCAG 1.4.11), since nothing else tells the well from its
/// ground. A key needs no such edge: its words tell it.
pub(crate) fn bounds(palette: &Palette) -> Hsla {
    palette.ink.opacity(palette.mark_edge)
}

/// A field's bounds under the pointer: a step nearer the ink.
pub(crate) fn bounds_hovered(palette: &Palette) -> Hsla {
    palette
        .ink
        .opacity((palette.mark_edge + BOUNDS_HOVER).min(1.))
}

/// The empty track of a switch or a slider: the well, or on a light ground, where the well hardly shows, the ink
/// faint.
fn track(palette: &Palette) -> Hsla {
    if light_ground(palette.card) {
        palette.ink.opacity(TRACK_DEEP)
    } else {
        palette.well
    }
}

/// `part` as wide as it is wherever it stands: in a column that stretches what it holds it keeps its own width, and in
/// a row it stays centred with its neighbours. Aligning the part itself to the start (`align-self`) would do the
/// first and lift it to the top of a row.
fn own_width(part: impl IntoElement) -> Div {
    div().flex().flex_none().items_center().child(part)
}

/// The focus of the part `id`, kept from frame to frame: the part draws its ring from the same handle the primitive
/// tracks.
fn focus_of(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

/// A box for what GPUI draws beside the window's root, not in it — a tooltip, what is dragged: the root's typeface does
/// not reach it there.
fn beside_root(cx: &App) -> Div {
    div().font_family(cx.theme().font_family.clone())
}

/// `a` turned `t` of the way to `b`.
fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0., 1.);
    let (a, b) = (a.to_rgb(), b.to_rgb());
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    gpui_kit::Rgba {
        r: lerp(a.r, b.r),
        g: lerp(a.g, b.g),
        b: lerp(a.b, b.b),
        a: lerp(a.a, b.a),
    }
    .into()
}

/// The option an arrow key steps to from `from` among `count` options laid `across` or down: none past either end.
fn step(from: usize, count: usize, key: &str, across: bool) -> Option<usize> {
    let (back, on) = if across {
        ("left", "right")
    } else {
        ("up", "down")
    };
    if key == back {
        from.checked_sub(1)
    } else if key == on {
        (from + 1 < count).then_some(from + 1)
    } else {
        None
    }
}

/// The option an arrow `event` steps to, as [`step`]: a key held with a modifier (⌘←, ⇧→) is the app's, not a step.
fn stepped(from: usize, count: usize, event: &KeyDownEvent, across: bool) -> Option<usize> {
    if event.keystroke.modifiers.modified() {
        return None;
    }
    step(from, count, event.keystroke.key.as_str(), across)
}

/// Whether `event` is an arrow held without a modifier. A group whose primitive answers the arrows too (gpui-base's
/// radio group since gpui-kit 0.12: it wraps round at the ends and takes the cross arrows as well) keeps every such
/// arrow for itself, also where it steps nowhere: an option at the end stays chosen.
fn plain_arrow(event: &KeyDownEvent) -> bool {
    !event.keystroke.modifiers.modified()
        && matches!(
            event.keystroke.key.as_str(),
            "left" | "right" | "up" | "down"
        )
}

/// The focus of option `index` of a group in which only `stop` is reached by the Tab key — the chosen one, or the
/// first while none is: the group is one stop, and arrows go from option to option (a roving tab stop).
fn roving(focus: &FocusHandle, index: usize, stop: usize) -> FocusHandle {
    focus.clone().tab_stop(index == stop)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Pixels, Render,
        Styled as _, TestAppContext, Window, WindowOptions, canvas, div, px, rems,
    };

    use super::{CONTROL_HEIGHT, Key, WORDS, grown, step, words_at_own_size};
    use crate::testing::Opened as _;

    /// A key, and the room it takes kept.
    struct OneKey(Rc<Cell<Option<Bounds<Pixels>>>>);

    impl Render for OneKey {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let into = Rc::clone(&self.0);
            div()
                .relative()
                .flex()
                .child(Key::new("key", "Speichern"))
                .child(
                    canvas(move |bounds, _, _| into.set(Some(bounds)), |_, (), _, _| {})
                        .absolute()
                        .size_full(),
                )
        }
    }

    /// How tall a key stands with the words at `scale` times their own size.
    fn key_height(scale: f32, cx: &mut TestAppContext) -> f32 {
        let room = Rc::new(Cell::new(None));
        let kept = Rc::clone(&room);
        cx.update(|cx| {
            gpui_kit::init(cx);
            words_at_own_size(cx);
            gpui_kit::component::Theme::update(cx, |theme| theme.font_size = px(WORDS * scale));
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| OneKey(kept))
            })
        })
        .opened(cx);
        cx.run_until_parked();
        f32::from(room.get().expect("drawn").size.height)
    }

    #[test]
    fn a_grown_length_is_its_pixels_at_the_words_own_size() {
        assert_eq!(grown(WORDS), rems(1.));
        assert_eq!(grown(2. * WORDS), rems(2.));
    }

    #[gpui_kit::test]
    fn a_key_is_as_tall_as_a_control_at_the_words_own_size(cx: &mut TestAppContext) {
        assert_eq!(key_height(1., cx), CONTROL_HEIGHT);
    }

    #[gpui_kit::test]
    fn a_key_grows_with_the_words(cx: &mut TestAppContext) {
        assert_eq!(key_height(2., cx), 2. * CONTROL_HEIGHT);
    }

    #[test]
    fn the_arrows_step_to_a_neighbour_along_the_group_and_stop_at_either_end() {
        assert_eq!(step(1, 3, "left", true), Some(0));
        assert_eq!(step(1, 3, "right", true), Some(2));
        assert_eq!(step(0, 3, "left", true), None);
        assert_eq!(step(2, 3, "right", true), None);
        assert_eq!(step(1, 3, "up", true), None, "a row does not go up");
        assert_eq!(step(1, 3, "down", false), Some(2));
        assert_eq!(
            step(1, 3, "right", false),
            None,
            "a column does not go right"
        );
    }
}

#[cfg(test)]
mod keys;
