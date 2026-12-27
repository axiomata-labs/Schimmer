//! Text chosen with the pointer over several paragraphs, code blocks and messages, and copied ([`Selectable`]).
//!
//! The kit keeps one selection for each window: it follows the pointer, scrolls along at an area's edge and answers ⌘C.
//! It knows places by where they stand, though, and forgets a text that is drawn no more. Here one area reports all its
//! texts to it as one, and says itself which letter a place is: which entry, which text in it, how far in. So the
//! beginning of a selection stays where it was when it is scrolled out of sight and its message not drawn any longer
//! ([`super::ChatHistory`]).
//!
//! A part whose words can be chosen lays them out in [`choosable`], and a picture that stands for words in [`whole`];
//! outside an area that changes nothing.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::panic::Location;
use std::rc::Rc;

use gpui_kit::base::{
    TextSelectionContentKey, TextSelectionCoverage, TextSelectionHandle, TextSelectionRegistration,
    TextSelectionRun,
};
use gpui_kit::*;

use super::breaks::Breaks;
use super::lines::CHOSEN_WASH;
use crate::shell::{Palette, press_on_text};

/// What stands between a text and the one before it when both are copied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Joint {
    #[default]
    Paragraph,
    Line,
    Cell,
}

impl Joint {
    fn text(self) -> &'static str {
        match self {
            Self::Paragraph => "\n\n",
            Self::Line => "\n",
            Self::Cell => "\t",
        }
    }
}

/// A text as it is copied.
#[derive(Clone, Default)]
pub(super) struct Piece {
    pub(super) text: SharedString,
    pub(super) joint: Joint,
    /// What stands before it and is no text of its own: a list's bullet or number.
    pub(super) mark: SharedString,
}

/// A place in an area's texts: the number of the entry, of the text in it, and the byte in that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    entry: usize,
    piece: usize,
    at: usize,
}

impl Place {
    const FIRST: Self = Self {
        entry: 0,
        piece: 0,
        at: 0,
    };
    const LAST: Self = Self {
        entry: usize::MAX,
        piece: usize::MAX,
        at: usize::MAX,
    };
}

/// How many bits of the key the kit keeps for a place name the byte and the text; the entry has the rest.
const AT_BITS: u32 = 24;
const PIECE_BITS: u32 = 20;

/// The place in entry number `name` as a key for the kit. One further on than the bits reach stands at their end.
fn key_of(name: usize, piece: usize, at: usize) -> u64 {
    let within = |value: usize, bits: u32| (value as u64).min((1 << bits) - 1);
    within(name, u64::BITS - AT_BITS - PIECE_BITS) << (AT_BITS + PIECE_BITS)
        | within(piece, PIECE_BITS) << AT_BITS
        | within(at, AT_BITS)
}

/// What [`key_of`] put in: the entry's number, the text, the byte.
fn place_in(key: u64) -> (usize, usize, usize) {
    let part = |from: u32, bits: u32| ((key >> from) & ((1 << bits) - 1)) as usize;
    (
        (key >> (AT_BITS + PIECE_BITS)) as usize,
        part(AT_BITS, PIECE_BITS),
        part(0, AT_BITS),
    )
}

/// Which letter of its text a place in a run is.
enum Letters {
    /// The one `layout` sets there, with the signs of the breaks in it.
    Set(TextLayout, Rc<Breaks>),
    /// The first, wherever in it: a half of what is chosen as a whole ([`whole`]).
    First,
}

/// A text as it stands in this frame.
struct Run {
    name: usize,
    piece: usize,
    letters: Letters,
    /// Where it is to be seen: a line of code goes on under the edge of its block.
    bounds: Bounds<Pixels>,
}

/// An area whose texts are chosen as one, kept from frame to frame.
pub(super) struct Ground {
    handle: TextSelectionHandle,
    /// Has the focus once something is chosen here and nothing round it or in it has: ⌘C goes where the focus is.
    focus: FocusHandle,
    /// The entries met so far by their keys, each with a number that it keeps: its name in the kit's keys.
    names: RefCell<HashMap<ElementId, usize>>,
    /// The entries in their order; none where the area is one.
    order: RefCell<Rc<[ElementId]>>,
    /// Where each entry stands among them, by its name.
    entries: RefCell<HashMap<usize, usize>>,
    /// The name of the entry drawn now.
    now: Cell<usize>,
    pieces: RefCell<HashMap<usize, Vec<Piece>>>,
    runs: RefCell<Vec<Run>>,
    chosen: Cell<Option<(Place, Place)>>,
    /// Whether the pointer still chooses.
    choosing: Cell<bool>,
    /// Where the content stands: the kit counts its places from there.
    content: Cell<Bounds<Pixels>>,
    /// The places the kit asked for at the last press. A double click's word is asked for again as the pointer goes on,
    /// also when it is out of sight.
    asked: RefCell<Vec<(Point<Pixels>, u64)>>,
    _changes: Subscription,
}

/// The areas round the parts drawn now, the innermost last.
#[derive(Default)]
struct Around(Vec<Rc<Ground>>);

impl Global for Around {}

/// Whether what is laid out now only says its words and is not shown ([`only_read`]).
#[derive(Default)]
struct OnlyRead(bool);

impl Global for OnlyRead {}

/// Lays out by `read` what is not shown but copied: a part in it asks its app for nothing it would only show.
pub(super) fn only_read(cx: &mut App, read: impl FnOnce(&mut App)) {
    cx.default_global::<OnlyRead>().0 = true;
    read(cx);
    cx.default_global::<OnlyRead>().0 = false;
}

/// Whether what is laid out now is only read ([`only_read`]).
pub(super) fn is_only_read(cx: &App) -> bool {
    cx.try_global::<OnlyRead>().is_some_and(|read| read.0)
}

/// The entry of an area that is only one.
const WHOLE: &str = "whole";

impl Ground {
    /// The area kept as `id`.
    pub(super) fn of(id: &ElementId, window: &mut Window, cx: &mut App) -> Rc<Self> {
        window
            .use_keyed_state((id.clone(), "chosen"), cx, |window, cx| {
                Self::new(window, cx)
            })
            .read(cx)
            .clone()
    }

    fn new(window: &Window, cx: &mut App) -> Rc<Self> {
        let handle = TextSelectionHandle::new("", cx);
        let changes = handle.refresh_window_on_change(window, cx);
        let ground = Rc::new(Self {
            handle: handle.clone(),
            focus: cx.focus_handle(),
            names: RefCell::default(),
            order: RefCell::new(Rc::new([])),
            entries: RefCell::default(),
            now: Cell::new(0),
            pieces: RefCell::default(),
            runs: RefCell::default(),
            chosen: Cell::new(None),
            choosing: Cell::new(false),
            content: Cell::new(Bounds::default()),
            asked: RefCell::default(),
            _changes: changes,
        });
        ground.arrange(&(Rc::new([WHOLE.into()]) as Rc<[ElementId]>));
        // The kit keeps these as long as the handle, and the area keeps the handle.
        let (asked, copied) = (Rc::downgrade(&ground), Rc::downgrade(&ground));
        handle.resolve_content_key_with(
            move |point, _| {
                let key = asked.upgrade()?.key_at(point)?;
                Some(TextSelectionContentKey::new(key))
            },
            cx,
        );
        handle.copy_with(
            move |cx| {
                copied
                    .upgrade()
                    .map(|ground| {
                        ground.settle(cx);
                        ground.text()
                    })
                    .unwrap_or_default()
            },
            cx,
        );
        let focus = ground.focus.clone();
        handle.focus_with(
            move |window, cx| {
                let elsewhere = window.focused(cx).is_none_or(|focused| {
                    !focused.contains(&focus, window) && !focus.contains(&focused, window)
                });
                if elsewhere {
                    window.focus(&focus, cx);
                }
            },
            cx,
        );
        ground
    }

    /// Takes the entries `order`, in place of being one.
    pub(super) fn arrange(&self, order: &Rc<[ElementId]>) {
        let had = self.order.replace(Rc::clone(order));
        if had != *order {
            let names = order.iter().map(|key| self.name_of(key));
            *self.entries.borrow_mut() = names.zip(0..).collect();
        }
    }

    /// Chooses all of it, as ⌘A does.
    pub(super) fn choose_all(&self, window: &mut Window, cx: &mut App) {
        base::TextSelection::clear(window, cx);
        self.handle.set_local_selection(true, cx);
        window.refresh();
    }

    fn name_of(&self, key: &ElementId) -> usize {
        let mut names = self.names.borrow_mut();
        let next = names.len();
        *names.entry(key.clone()).or_insert(next)
    }

    /// Entry `key` is laid out next, and says its texts anew.
    fn begins(&self, key: &ElementId) {
        let name = self.name_of(key);
        self.now.set(name);
        self.pieces.borrow_mut().insert(name, Vec::new());
    }

    /// Takes the next text of the entry that is laid out: the entry's name and the text's number.
    fn takes(&self, piece: Piece) -> (usize, usize) {
        let name = self.now.get();
        let mut pieces = self.pieces.borrow_mut();
        let pieces = pieces.entry(name).or_default();
        pieces.push(piece);
        (name, pieces.len() - 1)
    }

    /// The letter the kit means by `point`, counted from where the content begins.
    fn key_at(&self, point: Point<Pixels>) -> Option<u64> {
        let runs = self.runs.borrow();
        let known = self
            .asked
            .borrow()
            .iter()
            .rev()
            .find(|(asked, _)| *asked == point)
            .map(|(_, key)| *key);
        // Drawn no more: where it stood, another text stands by now.
        if let Some(key) = known
            && !runs.iter().any(|run| run.name == place_in(key).0)
        {
            return Some(key);
        }
        let position = point + self.content.get().origin;
        let away =
            |from: Pixels, to: Pixels, at: Pixels| (from - at).max(at - to).max(Pixels::ZERO);
        let run = runs.iter().min_by_key(|run| {
            let bounds = run.bounds;
            (
                away(bounds.top(), bounds.bottom(), position.y),
                away(bounds.left(), bounds.right(), position.x),
            )
        })?;
        let at = match &run.letters {
            Letters::Set(layout, breaks) => breaks.given(letter_at(layout, position)),
            Letters::First => 0,
        };
        let length = self
            .pieces
            .borrow()
            .get(&run.name)
            .and_then(|pieces| pieces.get(run.piece))
            .map_or(0, |piece| piece.text.len());
        let key = key_of(run.name, run.piece, at.min(length));
        // Where the pointer goes from there, it is asked for once.
        if !self.choosing.get() {
            self.asked.borrow_mut().push((point, key));
        }
        Some(key)
    }

    /// The place of `key`, unless its entry is gone.
    fn place(&self, key: TextSelectionContentKey) -> Option<Place> {
        let (name, piece, at) = place_in(key.value());
        let entry = *self.entries.borrow().get(&name)?;
        Some(Place { entry, piece, at })
    }

    /// Reads from the kit what is chosen.
    fn settle(&self, cx: &App) {
        if self.handle.has_local_selection(cx) {
            self.chosen.set(Some((Place::FIRST, Place::LAST)));
            self.choosing.set(false);
            return;
        }
        let Some(snapshot) = self.handle.snapshot(cx) else {
            self.chosen.set(None);
            self.choosing.set(false);
            self.asked.borrow_mut().clear();
            return;
        };
        let own = |end: base::TextSelectionEndpoint| {
            (end.entity_id() == Some(self.handle.entity_id()))
                .then(|| end.content_key())
                .flatten()
                .and_then(|key| self.place(key))
        };
        let (anchor, cursor) = (own(snapshot.anchor()), own(snapshot.cursor()));
        let ends = match snapshot.coverage() {
            TextSelectionCoverage::Full => Some((Place::FIRST, Place::LAST)),
            TextSelectionCoverage::FromStart => anchor.or(cursor).map(|to| (Place::FIRST, to)),
            TextSelectionCoverage::ToEnd => anchor.or(cursor).map(|from| (from, Place::LAST)),
            TextSelectionCoverage::Bounded => anchor
                .zip(cursor)
                .map(|(anchor, cursor)| (anchor.min(cursor), anchor.max(cursor))),
        };
        self.chosen.set(ends.filter(|(from, to)| from < to));
        self.choosing.set(snapshot.is_selecting());
    }

    /// What is chosen of text `piece` of entry number `entry`, which is `length` long.
    fn within(&self, entry: usize, piece: usize, length: usize) -> Option<(usize, usize)> {
        let (from, to) = self.chosen.get()?;
        let here = (entry, piece);
        if here < (from.entry, from.piece) || here > (to.entry, to.piece) {
            return None;
        }
        let start = if here == (from.entry, from.piece) {
            from.at
        } else {
            0
        };
        let end = if here == (to.entry, to.piece) {
            to.at
        } else {
            length
        };
        Some((start.min(length), end.min(length)))
    }

    /// The pointer is pressed in the area: what was asked for before is over.
    fn pressed(&self) {
        self.asked.borrow_mut().clear();
        self.choosing.set(false);
    }

    /// The numbers of the chosen entries whose texts are to be read without being drawn, once the pointer is let go:
    /// those nobody read yet — chosen over a jump, or all at once — and the last, which may be written still.
    pub(super) fn unread(&self) -> Vec<usize> {
        let Some((from, to)) = self.chosen.get().filter(|_| !self.choosing.get()) else {
            return Vec::new();
        };
        let order = self.order.borrow();
        let (names, pieces) = (self.names.borrow(), self.pieces.borrow());
        let runs = self.runs.borrow();
        let end = order.len().saturating_sub(1);
        let read = |entry: usize, key: &ElementId| {
            names.get(key).is_some_and(|name| {
                pieces.contains_key(name)
                    && (entry != end || runs.iter().any(|run| run.name == *name))
            })
        };
        (from.entry..=to.entry.min(end))
            .filter(|&entry| order.get(entry).is_some_and(|key| !read(entry, key)))
            .collect()
    }

    /// The chosen text as it is copied.
    fn text(&self) -> String {
        let mut copied = String::new();
        let Some((from, to)) = self.chosen.get() else {
            return copied;
        };
        let (names, pieces) = (self.names.borrow(), self.pieces.borrow());
        let mut first = true;
        for (entry, key) in self.order.borrow().iter().enumerate() {
            if entry < from.entry || entry > to.entry {
                continue;
            }
            let Some(texts) = names.get(key).and_then(|name| pieces.get(name)) else {
                continue;
            };
            for (number, piece) in texts.iter().enumerate() {
                let Some((start, end)) = self.within(entry, number, piece.text.len()) else {
                    continue;
                };
                // The pointer stands before its first letter: nothing of it is chosen.
                if end == 0 && (entry, number) == (to.entry, to.piece) {
                    continue;
                }
                if !first {
                    let joint = if number == 0 {
                        Joint::Paragraph
                    } else {
                        piece.joint
                    };
                    copied.push_str(joint.text());
                    // A bullet belongs to a text chosen from before it.
                    if start == 0 {
                        copied.push_str(&piece.mark);
                    }
                }
                // An answer still being written may have changed under the place.
                copied.push_str(piece.text.get(start..end).unwrap_or_default());
                first = false;
            }
        }
        copied
    }

    /// Tells the kit where the area and its texts stand in this frame, and learns what is chosen.
    fn tells(&self, hitbox: Hitbox, content: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        self.content.set(content);
        let (texts, runs): (Vec<_>, Vec<_>) = self
            .runs
            .borrow()
            .iter()
            .filter_map(|run| {
                // What is no text has no words to choose by a double click.
                let Letters::Set(layout, _) = &run.letters else {
                    return None;
                };
                let drawn = SharedString::from(layout.text());
                let told = TextSelectionRun::new(drawn, layout.clone(), run.bounds);
                Some((run.bounds, told))
            })
            .unzip();
        // Areas one under the other are read from the top; the number begins far above any window.
        let order = (f64::from(content.top()) + f64::from(u32::MAX)).max(0.) as u64;
        let registration = TextSelectionRegistration::new(hitbox, content)
            .with_document_order(order)
            .with_text_bounds(texts)
            .with_rendered_element(&self.handle, window, cx);
        self.handle.register(registration, window, cx);
        self.handle.update_runs(&runs, cx);
        self.settle(cx);
        if self.chosen.get().is_none() && !self.choosing.get() {
            let runs = self.runs.borrow();
            let drawn = |name: &usize| runs.iter().any(|run| run.name == *name);
            self.pieces.borrow_mut().retain(|name, _| drawn(name));
        }
    }

    /// Draws by `draw` what stands in this area.
    fn round<T>(
        self: &Rc<Self>,
        window: &mut Window,
        cx: &mut App,
        draw: impl FnOnce(&mut Window, &mut App) -> T,
    ) -> T {
        cx.default_global::<Around>().0.push(Rc::clone(self));
        let drawn = draw(window, cx);
        cx.default_global::<Around>().0.pop();
        drawn
    }
}

/// The byte in the text `layout` sets before which the pointer at `position` stands: the nearer side of a letter.
fn letter_at(layout: &TextLayout, position: Point<Pixels>) -> usize {
    let at = match layout.index_for_position(position) {
        Ok(at) => at,
        Err(nearest) => return nearest,
    };
    let text = layout.text();
    let Some(letter) = text.get(at..).and_then(|rest| rest.chars().next()) else {
        return at;
    };
    let next = at + letter.len_utf8();
    let (Some(from), Some(to)) = (
        layout.position_for_index(at),
        layout.position_for_index(next),
    ) else {
        return at;
    };
    if from.y == to.y && position.x > from.x + (to.x - from.x) / 2. {
        next
    } else {
        at
    }
}

/// The grounds of the letters from `from` to `to` in `layout`: one for each line, but for lines between that are whole.
fn grounds(layout: &TextLayout, from: usize, to: usize) -> Vec<Bounds<Pixels>> {
    let (Some(start), Some(end)) = (
        layout.position_for_index(from),
        layout.position_for_index(to),
    ) else {
        return Vec::new();
    };
    let (text, line) = (layout.bounds(), layout.line_height());
    if start.y == end.y {
        return vec![Bounds::from_corners(start, point(end.x, end.y + line))];
    }
    vec![
        Bounds::from_corners(start, point(text.right(), start.y + line)),
        Bounds::from_corners(
            point(text.left(), start.y + line),
            point(text.right(), end.y),
        ),
        Bounds::from_corners(point(text.left(), end.y), point(end.x, end.y + line)),
    ]
}

/// A text that can be chosen where it stands in an area.
struct Choosable {
    child: AnyElement,
    layout: TextLayout,
    breaks: Rc<Breaks>,
    piece: Piece,
}

/// `child`, whose words `layout` sets with the signs of `breaks`, as a text that is chosen and copied as `piece`.
pub(super) fn choosable(
    child: impl IntoElement,
    layout: &TextLayout,
    breaks: Breaks,
    piece: Piece,
) -> AnyElement {
    Choosable {
        child: child.into_any_element(),
        layout: layout.clone(),
        breaks: Rc::new(breaks),
        piece,
    }
    .into_any_element()
}

/// How far a hand may tremble between press and release and still click, px.
const CLICK_SLACK: f32 = 4.;

/// Where text was pressed last, and which click on end that was.
struct Pressed(Point<Pixels>, usize);

impl Global for Pressed {}

/// Whether the press that ends now chose text in the window: then it is no click on what lies under it.
pub(super) fn is_choosing(window: &mut Window, cx: &mut App) -> bool {
    let trembled = cx.try_global::<Pressed>().is_some_and(|pressed| {
        let way = window.mouse_position() - pressed.0;
        pressed.1 == 1 && f32::from(way.x).hypot(f32::from(way.y)) <= CLICK_SLACK
    });
    !trembled && base::TextSelection::has_selection(window, cx)
}

impl Element for Choosable {
    type RequestLayoutState = Option<(Rc<Ground>, usize, usize)>;
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let ground = cx
            .try_global::<Around>()
            .and_then(|around| around.0.last().cloned());
        let taken = ground.map(|ground| {
            let (name, piece) = ground.takes(self.piece.clone());
            (ground, name, piece)
        });
        (self.child.request_layout(window, cx), taken)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        taken: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let hitbox = taken
            .is_some()
            .then(|| window.insert_hitbox(bounds, HitboxBehavior::Normal));
        self.child.prepaint(window, cx);
        if let Some((ground, name, piece)) = taken {
            ground.runs.borrow_mut().push(Run {
                name: *name,
                piece: *piece,
                letters: Letters::Set(self.layout.clone(), Rc::clone(&self.breaks)),
                bounds: bounds.intersect(&window.content_mask().bounds),
            });
        }
        hitbox
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        taken: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(hitbox) = hitbox {
            window.set_cursor_style(CursorStyle::IBeam, hitbox);
        }
        let chosen = taken.as_ref().and_then(|(ground, name, piece)| {
            let entry = *ground.entries.borrow().get(name)?;
            ground.within(entry, *piece, self.piece.text.len())
        });
        if let Some((from, to)) = chosen
            && from < to
        {
            let drawn = self.breaks.range(&(from..to));
            let colour = Palette::of(cx).ink.opacity(CHOSEN_WASH);
            for ground in grounds(&self.layout, drawn.start, drawn.end) {
                window.paint_quad(fill(ground, colour));
            }
        }
        self.child.paint(window, cx);
    }
}

/// Something that is no text but stands for one, chosen as a whole or not at all.
struct Whole {
    child: AnyElement,
    pieces: Vec<Piece>,
}

/// `child`, a picture that stands for the text of `pieces`: chosen over its middle, all of it is, and copied as they
/// are. They are as many as where the text itself is drawn, so that what is chosen after it stays so when the one
/// takes the place of the other.
pub(super) fn whole(child: impl IntoElement, pieces: Vec<Piece>) -> AnyElement {
    Whole {
        child: child.into_any_element(),
        pieces,
    }
    .into_any_element()
}

impl Element for Whole {
    /// The area it stands in, its entry's name there and the numbers of its texts.
    type RequestLayoutState = Option<(Rc<Ground>, usize, Range<usize>)>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let ground = cx
            .try_global::<Around>()
            .and_then(|around| around.0.last().cloned());
        let taken = ground.and_then(|ground| {
            let numbers = self.pieces.iter().map(|piece| ground.takes(piece.clone()));
            let (names, numbers): (Vec<_>, Vec<_>) = numbers.unzip();
            let (first, last) = (*numbers.first()?, *numbers.last()?);
            Some((ground, *names.first()?, first..last + 1))
        });
        (self.child.request_layout(window, cx), taken)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        taken: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
        if let Some((ground, name, pieces)) = taken {
            let seen = window.content_mask().bounds;
            let half = size(bounds.size.width, bounds.size.height / 2.);
            let lower = bounds.origin + point(Pixels::ZERO, half.height);
            // Its upper half is the place before it, its lower half the one before the text after it.
            for (origin, piece) in [(bounds.origin, pieces.start), (lower, pieces.end)] {
                ground.runs.borrow_mut().push(Run {
                    name: *name,
                    piece,
                    letters: Letters::First,
                    bounds: Bounds::new(origin, half).intersect(&seen),
                });
            }
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        taken: &mut Self::RequestLayoutState,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
        let chosen = taken.as_ref().is_some_and(|(ground, name, pieces)| {
            let entry = ground.entries.borrow().get(name).copied();
            entry.is_some_and(|entry| {
                pieces.clone().zip(&self.pieces).any(|(number, piece)| {
                    ground
                        .within(entry, number, piece.text.len())
                        .is_some_and(|(from, to)| from < to)
                })
            })
        });
        if chosen {
            // Over it, not under it as with words: a picture may have a ground of its own.
            window.paint_quad(fill(bounds, Palette::of(cx).ink.opacity(CHOSEN_WASH)));
        }
    }
}

/// Where all of a scrolled area's content stands, from where the area itself does.
type Content = Rc<dyn Fn(Bounds<Pixels>) -> Bounds<Pixels>>;

/// What an [`In`] is of an area.
enum Part {
    /// The area. Where its content is larger than itself and only partly drawn, this says where all of it stands.
    Area(Option<Content>),
    Entry(ElementId),
}

/// What stands in an area: all of it, or one of its entries.
struct In {
    ground: Rc<Ground>,
    part: Part,
    child: AnyElement,
}

/// `child` as the area `ground` whose texts are chosen as one.
pub(super) fn area(ground: &Rc<Ground>, child: impl IntoElement) -> AnyElement {
    In {
        ground: Rc::clone(ground),
        part: Part::Area(None),
        child: child.into_any_element(),
    }
    .into_any_element()
}

/// [`area`] for a child that scrolls its own content and draws only what is in sight: `content` says where all of it
/// stands, given where the area does.
pub(super) fn scrolled_area(
    ground: &Rc<Ground>,
    content: impl Fn(Bounds<Pixels>) -> Bounds<Pixels> + 'static,
    child: impl IntoElement,
) -> AnyElement {
    In {
        ground: Rc::clone(ground),
        part: Part::Area(Some(Rc::new(content))),
        child: child.into_any_element(),
    }
    .into_any_element()
}

/// `child` as the entry `key` of the area `ground`.
pub(super) fn entry(ground: &Rc<Ground>, key: ElementId, child: impl IntoElement) -> AnyElement {
    In {
        ground: Rc::clone(ground),
        part: Part::Entry(key),
        child: child.into_any_element(),
    }
    .into_any_element()
}

impl Element for In {
    type RequestLayoutState = ();
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        match &self.part {
            Part::Area(None) => self.ground.begins(&WHOLE.into()),
            // Its entries say themselves when they begin.
            Part::Area(Some(_)) => {}
            Part::Entry(key) => self.ground.begins(key),
        }
        let child = &mut self.child;
        let layout = self
            .ground
            .round(window, cx, |window, cx| child.request_layout(window, cx));
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Hitbox> {
        let child = &mut self.child;
        let mut draw = |window: &mut Window, cx: &mut App| {
            self.ground
                .round(window, cx, |window, cx| child.prepaint(window, cx));
        };
        match &self.part {
            Part::Area(content) => {
                self.ground.runs.borrow_mut().clear();
                window.set_focus_handle(&self.ground.focus, cx);
                // Before what it holds, so that what covers a text there covers it for the pointer, too.
                let mask = Some(ContentMask { bounds });
                let hitbox = window.with_content_mask(mask, |window| {
                    window.insert_hitbox(bounds, HitboxBehavior::Normal)
                });
                draw(window, cx);
                let content = content.as_ref().map_or(bounds, |content| content(bounds));
                self.ground.tells(hitbox.clone(), content, window, cx);
                Some(hitbox)
            }
            Part::Entry(key) => {
                // A list may place an entry twice in a frame, and what stands in it may be laid out only now.
                let name = self.ground.name_of(key);
                self.ground.now.set(name);
                self.ground.runs.borrow_mut().retain(|run| run.name != name);
                draw(window, cx);
                None
            }
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(hitbox) = hitbox.clone() {
            let ground = Rc::clone(&self.ground);
            // Before what it holds, which hears a press sooner and may keep it.
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase.bubble() && event.button == MouseButton::Left && hitbox.is_hovered(window)
                {
                    ground.pressed();
                    cx.set_global(Pressed(event.position, event.click_count));
                    press_on_text(cx);
                }
            });
        }
        let child = &mut self.child;
        self.ground
            .round(window, cx, |window, cx| child.paint(window, cx));
    }
}

/// Something to read whose text the pointer chooses, over paragraphs, lists, tables and code, and ⌘C copies: Markdown
/// and code views stand in it, as deep as they like. A double click chooses a word, a third the line. What is chosen is
/// copied as it is read, without stars and hashes, a list with its bullets and a table with tabs between its cells.
///
/// The messages of a [`super::ChatLog`] and a [`super::ChatHistory`] are chosen without it. The window is one opened
/// with [`crate::window::open`] or `gpui_kit::open_window`, whose root keeps what is chosen.
#[derive(IntoElement)]
pub struct Selectable {
    id: ElementId,
    child: AnyElement,
}

impl Selectable {
    /// `child`, its texts chosen as one.
    pub fn new(id: impl Into<ElementId>, child: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            child: child.into_any_element(),
        }
    }
}

impl RenderOnce for Selectable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        area(&Ground::of(&self.id, window, cx), self.child)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use gpui_kit::base::TextSelection;
    use gpui_kit::{
        AnyElement, App, AppContext as _, Bounds, Context, ElementId, InteractiveElement as _,
        IntoElement, Modifiers, MouseButton, ParentElement as _, Pixels, Point, Render,
        ScrollDelta, ScrollEvent, Styled as _, TestAppContext, VisualTestContext, Window,
        WindowOptions, div, point, px,
    };

    use super::{AT_BITS, PIECE_BITS, key_of, place_in};
    use crate::parts::{
        ChatHistory, ChatLog, ChatMessage, ChatPlace, Dialog, Markdown, Selectable, Sheet, Sought,
    };
    use crate::shell::{Shell, Slab};
    use crate::testing::Opened as _;

    /// How large the page is, px.
    const WIDE: f32 = 600.;
    const HIGH: f32 = 300.;

    struct Page<F>(F);

    impl<F: Fn() -> AnyElement + 'static> Render for Page<F> {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(WIDE)).h(px(HIGH)).child(self.0())
        }
    }

    fn opened(
        page: impl Fn() -> AnyElement + 'static,
        cx: &mut TestAppContext,
    ) -> VisualTestContext {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                // A dialog comes by the clock on the wall: a slow machine would press where its words stood before.
                cx.set_reduce_motion(true);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| Page(page))
                })
            })
            .opened(cx)
            .0;
        let visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        visual
    }

    /// `child`, found in a test by `name`.
    fn named(name: String, child: impl IntoElement) -> AnyElement {
        div()
            .debug_selector(move || name)
            .child(child)
            .into_any_element()
    }

    fn bounds(visual: &mut VisualTestContext, name: &str) -> Bounds<Pixels> {
        let name: &'static str = Box::leak(name.to_owned().into_boxed_str());
        visual.debug_bounds(name).expect("it is drawn")
    }

    /// Just inside the first letter of what is called `name`, and just after its last line's.
    fn start(visual: &mut VisualTestContext, name: &str) -> Point<Pixels> {
        bounds(visual, name).origin + point(px(1.), px(4.))
    }

    fn end(visual: &mut VisualTestContext, name: &str) -> Point<Pixels> {
        // Beside the text, but not on the scrollbar.
        bounds(visual, name).bottom_right() - point(px(40.), px(4.))
    }

    fn presses(visual: &mut VisualTestContext, at: Point<Pixels>, modifiers: Modifiers) {
        visual.simulate_mouse_down(at, MouseButton::Left, modifiers);
        visual.run_until_parked();
    }

    fn moves(visual: &mut VisualTestContext, to: Point<Pixels>) {
        visual.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        visual.run_until_parked();
    }

    fn lets_go(visual: &mut VisualTestContext, at: Point<Pixels>) {
        visual.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        visual.run_until_parked();
    }

    fn drags(visual: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
        presses(visual, from, Modifiers::default());
        moves(visual, to);
        lets_go(visual, to);
    }

    /// What ⌘C puts on the clipboard.
    fn copied(visual: &mut VisualTestContext) -> String {
        visual
            .update(|_, cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("–".into())));
        let copy = if cfg!(target_os = "macos") {
            "cmd-c"
        } else {
            "ctrl-c"
        };
        visual.simulate_keystrokes(copy);
        visual.run_until_parked();
        visual
            .update(|_, cx| cx.read_from_clipboard())
            .and_then(|item| item.text())
            .unwrap_or_default()
    }

    #[test]
    fn a_place_keeps_its_numbers_in_the_key_and_none_runs_into_another() {
        for place in [(0, 0, 0), (3, 7, 91), (1 << 19, 1 << 19, 1 << 23)] {
            assert_eq!(place_in(key_of(place.0, place.1, place.2)), place);
        }
        let most = ((1 << PIECE_BITS) - 1, (1 << AT_BITS) - 1);
        assert_eq!(
            place_in(key_of(2, usize::MAX, usize::MAX)),
            (2, most.0, most.1)
        );
    }

    #[gpui_kit::test]
    fn text_is_chosen_over_messages_and_copied_as_it_is_read(cx: &mut TestAppContext) {
        let mut visual = opened(
            || {
                let said = [
                    "Was ist **neu**?",
                    "Zwei Dinge:\n\n- run `--all`\n- mehr\n  1. innen\n\n```sh\ncargo test\n\ncargo run\n```",
                    "- ```sh\n  ls\n  ```\n- da\n\n| a | b |\n|---|---|\n| 1 | 2 |",
                ];
                let entries = said.into_iter().enumerate().map(|(at, said)| {
                    let message = ChatMessage::theirs(("said", at), "Aurora", said).unnamed();
                    named(format!("m{at}"), message)
                });
                entries
                    .fold(ChatLog::new("log", "Verlauf"), ChatLog::entry)
                    .into_any_element()
            },
            cx,
        );
        let (from, to) = (start(&mut visual, "m0"), end(&mut visual, "m2"));
        drags(&mut visual, from, to);
        assert_eq!(
            copied(&mut visual),
            "Was ist neu?\n\nZwei Dinge:\n\n• run --all\n• mehr\n  1. innen\n\ncargo test\n\ncargo \
             run\n\n• ls\n• da\n\na\tb\n1\t2"
        );
        // Backwards it is the same.
        drags(&mut visual, to, from);
        assert!(copied(&mut visual).starts_with("Was ist neu?\n\nZwei"));
        // A click ends the choice.
        drags(&mut visual, from, from);
        assert_eq!(copied(&mut visual), "–");
    }

    #[gpui_kit::test]
    fn a_double_click_chooses_a_word_and_a_drag_from_the_middle_a_part(cx: &mut TestAppContext) {
        let mut visual = opened(
            || {
                let words = Markdown::new("words", "eins zwei drei");
                Selectable::new("read", named("words".into(), words)).into_any_element()
            },
            cx,
        );
        let from = start(&mut visual, "words");
        for clicks in 1..=2 {
            visual.simulate_event(gpui_kit::MouseDownEvent {
                position: from,
                button: MouseButton::Left,
                click_count: clicks,
                ..Default::default()
            });
            lets_go(&mut visual, from);
        }
        assert_eq!(copied(&mut visual), "eins");
        // From the second letter on: over the half of the first it is not chosen.
        let letter = visual.update(|window, _| window.rem_size());
        drags(
            &mut visual,
            from + point(letter * 0.75, px(0.)),
            from + point(px(WIDE), px(0.)),
        );
        let part = copied(&mut visual);
        assert!(
            "eins zwei drei".ends_with(&part) && part.len() < 14,
            "{part}"
        );
        assert!(part.len() > 9, "{part}");
    }

    /// A long conversation, drawn only in part.
    fn long(place: &ChatPlace, count: usize) -> impl Fn() -> AnyElement + use<> {
        let place = place.clone();
        move || {
            let keys: Vec<ElementId> = (0..count).map(|key| ("entry", key).into()).collect();
            ChatHistory::new(
                "log",
                "Verlauf",
                "Zum Neuesten",
                keys,
                |index, _, _: &mut App| {
                    let said = format!("Satz {index}.");
                    let message = ChatMessage::theirs("said", "Aurora", said).unnamed();
                    named(format!("m{index}"), message)
                },
            )
            .track(&place)
            .into_any_element()
        }
    }

    fn sentences(numbers: std::ops::RangeInclusive<usize>) -> String {
        let said: Vec<_> = numbers.map(|number| format!("Satz {number}.")).collect();
        said.join("\n\n")
    }

    #[gpui_kit::test]
    fn the_beginning_of_a_choice_stays_when_it_is_drawn_no_more(cx: &mut TestAppContext) {
        let place = ChatPlace::new();
        let mut visual = opened(long(&place, 400), cx);
        let from = end(&mut visual, "m397");
        presses(&mut visual, from, Modifiers::default());
        moves(&mut visual, from - point(px(0.), px(60.)));
        // Up by the wheel, the button held, far past what is measured beside what is in sight.
        let held = point(px(1.), px(20.));
        moves(&mut visual, held);
        for _ in 0..30 {
            visual.simulate_event(ScrollEvent {
                position: held,
                delta: ScrollDelta::Pixels(point(px(0.), px(120.))),
                ..ScrollEvent::default()
            });
            visual.run_until_parked();
        }
        assert!(visual.debug_bounds("m397").is_none(), "it is out of sight");
        let first = (0..400)
            .find(|at| {
                let name: &'static str = Box::leak(format!("m{at}").into_boxed_str());
                visual.debug_bounds(name).is_some()
            })
            .expect("one is in sight");
        let to = start(&mut visual, &format!("m{}", first + 1));
        moves(&mut visual, to);
        lets_go(&mut visual, to);
        let text = copied(&mut visual);
        let ends = (text.lines().next(), text.lines().last());
        assert!(text == sentences(first + 1..=397), "from {first}: {ends:?}");
        // Scrolled away from it all, it is still chosen.
        place.go_to(0);
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
        let text = copied(&mut visual);
        let ends = (text.lines().next(), text.lines().last());
        assert!(text == sentences(first + 1..=397), "from {first}: {ends:?}");
    }

    #[gpui_kit::test]
    fn what_a_choice_jumps_over_is_copied_too(cx: &mut TestAppContext) {
        let place = ChatPlace::new();
        let mut visual = opened(long(&place, 300), cx);
        let last = end(&mut visual, "m299");
        presses(&mut visual, last, Modifiers::default());
        lets_go(&mut visual, last);
        place.go_to(2);
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
        let first = start(&mut visual, "m2");
        presses(&mut visual, first, Modifiers::shift());
        lets_go(&mut visual, first);
        assert!(
            copied(&mut visual) == sentences(2..=299),
            "from the third to the last"
        );
        // All of it, by the keys, while its beginning is in sight.
        let all = if cfg!(target_os = "macos") {
            "cmd-a"
        } else {
            "ctrl-a"
        };
        visual.simulate_keystrokes(all);
        visual.run_until_parked();
        assert!(copied(&mut visual) == sentences(0..=299), "all of it");
        assert!(visual.update(TextSelection::has_selection));
    }

    /// A conversation of `count` messages that say what `said` gives for each.
    fn telling(
        place: &ChatPlace,
        count: usize,
        said: impl Fn(usize) -> String + Clone + 'static,
    ) -> impl Fn() -> AnyElement + 'static {
        let place = place.clone();
        move || {
            let said = said.clone();
            let keys: Vec<ElementId> = (0..count).map(|key| ("entry", key).into()).collect();
            ChatHistory::new(
                "log",
                "Verlauf",
                "Zum Neuesten",
                keys,
                move |index, _, _| {
                    let message = ChatMessage::theirs("said", "Aurora", said(index)).unnamed();
                    named(format!("m{index}"), message)
                },
            )
            .track(&place)
            .into_any_element()
        }
    }

    fn chooses_all(visual: &mut VisualTestContext, last: &str) {
        // A click gives the history the focus.
        let at = end(visual, last);
        drags(visual, at, at);
        let all = if cfg!(target_os = "macos") {
            "cmd-a"
        } else {
            "ctrl-a"
        };
        visual.simulate_keystrokes(all);
        visual.run_until_parked();
    }

    #[gpui_kit::test]
    fn the_last_answer_is_copied_as_it_is_now_though_it_is_out_of_sight(cx: &mut TestAppContext) {
        let place = ChatPlace::new();
        let answer = Rc::new(RefCell::new("Noch".to_owned()));
        let written = Rc::clone(&answer);
        let said = move |index| match index {
            99 => written.borrow().clone(),
            _ => "Satz.".into(),
        };
        let mut visual = opened(telling(&place, 100, said), cx);
        chooses_all(&mut visual, "m99");
        place.go_to(0);
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
        assert!(copied(&mut visual).ends_with("Satz.\n\nNoch"));
        *answer.borrow_mut() = "Noch mehr".into();
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
        assert!(copied(&mut visual).ends_with("Satz.\n\nNoch mehr"));
    }

    #[gpui_kit::test]
    fn a_link_is_opened_by_a_click_and_not_by_choosing_in_it(cx: &mut TestAppContext) {
        let opened_links: Rc<RefCell<Vec<String>>> = Rc::default();
        let kept = Rc::clone(&opened_links);
        let mut visual = opened(
            move || {
                let kept = Rc::clone(&kept);
                let words = Markdown::new("words", "[ein langer Verweis](https://example.org)")
                    .on_link(move |address, _, _| kept.borrow_mut().push(address.to_owned()));
                Selectable::new("read", named("words".into(), words)).into_any_element()
            },
            cx,
        );
        let from = start(&mut visual, "words");
        drags(&mut visual, from, from + point(px(60.), px(0.)));
        assert!(opened_links.borrow().is_empty(), "chosen, not clicked");
        assert!(copied(&mut visual).starts_with("ein"));
        // A hand trembles: it is a click all the same.
        drags(&mut visual, from, from + point(px(3.), px(1.)));
        assert_eq!(*opened_links.borrow(), ["https://example.org"]);
    }

    /// Text to choose, three words of it.
    fn words() -> AnyElement {
        let words = Markdown::new("words", "eins zwei drei");
        Selectable::new("read", named("words".into(), words)).into_any_element()
    }

    fn chooses_all_words(visual: &mut VisualTestContext) {
        let from = start(visual, "words");
        let to = point(bounds(visual, "words").right() - px(2.), from.y);
        drags(visual, from, to);
        assert_eq!(copied(visual), "eins zwei drei");
    }

    #[gpui_kit::test]
    fn text_on_a_slab_is_chosen_and_the_slab_keeps_its_other_presses(cx: &mut TestAppContext) {
        let reached: Rc<Cell<usize>> = Rc::default();
        let counted = Rc::clone(&reached);
        let mut visual = opened(
            move || {
                let counted = Rc::clone(&counted);
                let slab = div()
                    .child(words())
                    .child(named("empty".into(), div().h(px(40.))));
                div()
                    .size_full()
                    .on_mouse_down(MouseButton::Left, move |_, _, _| {
                        counted.set(counted.get() + 1);
                    })
                    .child(Shell::new("main").slab(Slab::new("only", slab)))
                    .into_any_element()
            },
            cx,
        );
        chooses_all_words(&mut visual);
        reached.set(0);
        let empty = bounds(&mut visual, "empty").center();
        drags(&mut visual, empty, empty);
        assert_eq!(
            reached.get(),
            0,
            "a press beside the text stays on the slab"
        );
    }

    #[gpui_kit::test]
    fn text_in_a_dialog_and_on_a_sheet_is_chosen_and_closes_neither(cx: &mut TestAppContext) {
        let closed: Rc<Cell<usize>> = Rc::default();
        for sheet in [false, true] {
            let closed = Rc::clone(&closed);
            let mut visual = opened(
                move || {
                    let closed = Rc::clone(&closed);
                    let close = move |_: &mut Window, _: &mut App| closed.set(closed.get() + 1);
                    if sheet {
                        Sheet::new("over", "Titel")
                            .content(words())
                            .open(true)
                            .on_close(close)
                            .close_on_press_beside(true)
                            .into_any_element()
                    } else {
                        Dialog::new("over", "Titel")
                            .body(words())
                            .open(true)
                            .on_close(close)
                            .into_any_element()
                    }
                },
                cx,
            );
            chooses_all_words(&mut visual);
        }
        assert_eq!(closed.get(), 0);
    }

    #[gpui_kit::test]
    fn plain_words_are_chosen_where_the_app_lets_them(cx: &mut TestAppContext) {
        let mut visual = opened(
            || {
                let place = ChatPlace::new();
                let keys: Vec<ElementId> = vec!["first".into(), "second".into(), "third".into()];
                ChatHistory::new("log", "Verlauf", "Zum Neuesten", keys, |index, _, _| {
                    // A command's output in a typeface, a size and a colour of its own.
                    let own = div()
                        .font_family("Menlo")
                        .text_xs()
                        .text_color(gpui_kit::red());
                    match index {
                        0 => named(
                            "m0".into(),
                            own.child(super::super::words("w", "run --all").selectable()),
                        ),
                        1 => named("m1".into(), own.child(super::super::words("w", "never"))),
                        _ => {
                            let sought = Sought::new("über").current(0);
                            let text = "u\u{308}ber alles";
                            let said = super::super::words("w", text).found(sought).selectable();
                            named("m2".into(), own.child(said))
                        }
                    }
                })
                .track(&place)
                .into_any_element()
            },
            cx,
        );
        let (from, to) = (start(&mut visual, "m0"), end(&mut visual, "m2"));
        drags(&mut visual, from, to);
        assert_eq!(copied(&mut visual), "run --all\n\nu\u{308}ber alles");
    }
}
