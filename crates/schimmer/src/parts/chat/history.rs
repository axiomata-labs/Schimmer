//! A long conversation ([`ChatHistory`]): it scrolls by itself, draws only the entries in sight and keeps the place the
//! reader is at ([`ChatPlace`]).
//!
//! It stands on GPUI's list, which anchors the reader to an entry and a height in it: what folds, grows or is loaded
//! above that entry moves nothing in sight. The heights of entries out of sight are the ones last measured, or a guess
//! from those in sight; the entries next to the ones in sight and the last one, which an answer lets grow, are measured
//! again in every frame, so a step never lands beside them.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::{Scrollbar, ScrollbarHandle as _};
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::message::MESSAGE_GAP;
use crate::parts::selecting::{Ground, entry, only_read, scrolled_area};
use crate::parts::space::{
    SCROLL_STEP, Told, at_end, dressed, end_key, has_room_for_the_end_key, offset_showing,
    seen_well, telling_the_end,
};
use crate::parts::{focus_of, grown, reading};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// How far over and under what is in sight the entries are measured, px: a step of the keys goes no further, so it
/// never passes an entry whose height is a guess.
const MEASURED_AROUND: f32 = 1200.;
/// How many entries on each side of those in sight are measured again in every frame: they may have grown or folded
/// while nobody saw them.
const NEIGHBOURS: usize = 2;

type Draw = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;

/// What the app asked of the reader's place since the last frame.
#[derive(Clone, Debug, PartialEq)]
enum Asked {
    End,
    Start(usize),
    Reach(usize),
    Spot(ChatSpot),
    /// So many steps of an arrow key, and so many pages, down where it is more than nothing.
    Lines(f32),
    Pages(f32),
}

/// A place in a conversation, to come back to ([`ChatPlace::spot`]): its end, or so far into one of its entries. The
/// entry is known by its key, so the place holds while others come and go round it.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatSpot(Option<(ElementId, Pixels)>);

impl ChatSpot {
    /// The key of the entry at the top of the area; none where the reader stood at the end.
    pub fn entry(&self) -> Option<&ElementId> {
        self.0.as_ref().map(|(key, _)| key)
    }
}

/// What an entry's height depends on beside its content and the width: the words' size and the content's typeface.
type Words = (Pixels, SharedString);

/// What a history keeps from frame to frame.
struct Kept {
    list: ListState,
    keys: RefCell<Rc<[ElementId]>>,
    asked: RefCell<Vec<Asked>>,
    at_end: Cell<bool>,
    /// Where the reader stood when it was last laid out: the list itself is on loan while its entries are drawn.
    spot: RefCell<ChatSpot>,
    /// Where the history stands, and the entries in sight in it, as last laid out.
    area: Cell<Bounds<Pixels>>,
    seen: RefCell<Vec<(usize, Bounds<Pixels>)>>,
    words: RefCell<Option<Words>>,
    /// The entries out of sight have no height yet, not even a guess.
    unguessed: Cell<bool>,
}

/// Where the reader stands in a [`ChatHistory`]. An app keeps it — one for each conversation, and the reader finds the
/// place again when it is shown the next time — and goes to an entry with it. What is asked shows in the next frame.
#[derive(Clone)]
pub struct ChatPlace(Rc<Kept>);

impl Default for ChatPlace {
    fn default() -> Self {
        Self::new()
    }
}

impl ChatPlace {
    /// At the end, which it follows.
    pub fn new() -> Self {
        Self(Rc::new(Kept {
            list: ListState::new(0, ListAlignment::Bottom, px(MEASURED_AROUND)),
            keys: RefCell::new(Rc::new([])),
            asked: RefCell::default(),
            at_end: Cell::new(true),
            spot: RefCell::new(ChatSpot(None)),
            area: Cell::new(Bounds::default()),
            seen: RefCell::new(Vec::new()),
            words: RefCell::new(None),
            unguessed: Cell::new(true),
        }))
    }

    /// Goes to the end and follows it.
    pub fn go_to_end(&self) {
        self.ask(Asked::End);
    }

    /// Goes to entry `index`, counted as the app hands them next: it begins at the top of the area, or as far up as the
    /// end allows.
    pub fn go_to(&self, index: usize) {
        self.ask(Asked::Start(index));
    }

    /// Goes to entry `index` where nothing of it is in sight. For a place in it that is told only once it is drawn
    /// ([`crate::parts::Sought::on_place`]), from where [`Self::into_sight`] goes on.
    pub fn reach(&self, index: usize) {
        self.ask(Asked::Reach(index));
    }

    /// Scrolls by `lines`, each as far as ↑ and ↓ go, down where it is more than nothing: for keys that are heard
    /// elsewhere, as while a search is typed.
    pub fn scroll_lines(&self, lines: f32) {
        self.ask(Asked::Lines(lines));
    }

    /// Scrolls by `pages`, each as far as Page Up and Page Down go, down where it is more than nothing.
    pub fn scroll_pages(&self, pages: f32) {
        self.ask(Asked::Pages(pages));
    }

    /// Where the reader stood when it was last drawn, to be brought back there by [`Self::return_to`]: after a search,
    /// say.
    pub fn spot(&self) -> ChatSpot {
        self.0.spot.borrow().clone()
    }

    /// Goes back to `spot`; nowhere where its entry is gone.
    pub fn return_to(&self, spot: &ChatSpot) {
        self.ask(Asked::Spot(spot.clone()));
    }

    fn ask(&self, asked: Asked) {
        self.0.asked.borrow_mut().push(asked);
    }

    /// Brings `place`, given in the window, to the middle of the area, where it is not to be seen well already. Says
    /// whether it is not; at the beginning and the end there may be no way to go. For a place told while the entries
    /// are laid out ([`crate::parts::Sought::on_place`]) or from a handler, once for each place an app goes to.
    pub fn into_sight(&self, place: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> bool {
        // The list is on loan while it is laid out: whether to scroll is told by the areas alone, the rest waits.
        if seen_well(self.0.area.get(), place) {
            return false;
        }
        let kept = Rc::clone(&self.0);
        window.defer(cx, move |window, _| {
            let most = kept.list.max_offset_for_scrollbar().y;
            let now = kept.list.offset().y;
            if let Some(down) = offset_showing(kept.area.get(), place, now, most) {
                kept.list.set_offset(point(Pixels::ZERO, down));
                window.refresh();
            }
        });
        true
    }

    /// Keeps the reader where they are, also at the end, though the history grows in the next frame: for what the
    /// reader unfolds. Without it the end is followed, and what was unfolded moves away under the pointer.
    pub fn hold(&self) {
        let top = self.0.area.get().top();
        if let Some((index, bounds)) = self.0.seen.borrow().first().copied() {
            self.0.list.scroll_to(ListOffset {
                item_ix: index,
                offset_in_item: (top - bounds.top()).max(Pixels::ZERO),
            });
        }
    }

    /// Whether the reader stood at the end when it was last drawn.
    pub fn is_at_end(&self) -> bool {
        self.0.at_end.get()
    }
}

impl Kept {
    /// Whether the list follows its end.
    fn follows(&self) -> bool {
        self.list.logical_scroll_top().item_ix >= self.list.item_count()
    }

    /// Takes the entries `keys` in place of those it had, the reader staying at the entry they read.
    fn arrange(&self, keys: &Rc<[ElementId]>) {
        let had = Rc::clone(&self.keys.borrow());
        if Rc::ptr_eq(&had, keys) || had == *keys {
            return;
        }
        let guess = self.usual_height();
        *self.keys.borrow_mut() = Rc::clone(keys);
        let top = self.list.logical_scroll_top().item_ix;
        if top >= had.len() {
            self.exchange(&had, keys, 0..had.len(), 0..keys.len());
        } else {
            let now: HashMap<&ElementId, usize> = keys.iter().zip(0..).collect();
            // The entry the reader reads; one that is gone hands them on to the next, else to the end of the one before.
            let kept = (top..had.len())
                .chain((0..top).rev())
                .find_map(|was| now.get(&had[was]).map(|&now| (was, now)));
            match kept {
                Some((was, now)) => {
                    // What comes after it first: the numbers before it still hold then.
                    self.exchange(&had, keys, was..had.len(), now..keys.len());
                    self.exchange(&had, keys, 0..was, 0..now);
                    if was != top {
                        self.goes_to(if was > top { now } else { now + 1 });
                    }
                }
                // Another conversation: it opens at its end.
                None => {
                    self.exchange(&had, keys, 0..had.len(), 0..keys.len());
                    self.list.scroll_to_end();
                }
            }
        }
        match guess {
            Some(guess) => self.guessed(guess),
            None => self.unguessed.set(true),
        }
    }

    /// Exchanges `was` of the entries `had` for `is` of `keys`, but for those that are the same at both ends.
    fn exchange(&self, had: &[ElementId], keys: &[ElementId], was: Range<usize>, is: Range<usize>) {
        let (old, new) = (&had[was.clone()], &keys[is]);
        let same = |(a, b): &(&ElementId, &ElementId)| a == b;
        let first = old.iter().zip(new).take_while(same).count();
        let (old, new) = (&old[first..], &new[first..]);
        let last = old
            .iter()
            .rev()
            .zip(new.iter().rev())
            .take_while(same)
            .count();
        let (gone, come) = (old.len() - last, new.len() - last);
        if gone + come > 0 {
            let start = was.start + first;
            self.list.splice(start..start + gone, come);
        }
    }

    /// How high an entry in sight is on the average, if one was in sight.
    fn usual_height(&self) -> Option<Pixels> {
        let seen = self.seen.borrow();
        let all: Pixels = seen.iter().map(|(_, bounds)| bounds.size.height).sum();
        (!seen.is_empty()).then(|| all / seen.len() as f32)
    }

    /// Lets every entry without a height be `height` high until it is measured.
    fn guessed(&self, height: Pixels) {
        // The list is shared: what comes back is the same one.
        let _ = self.list.clone().with_uniform_item_height(height);
    }

    fn goes_to(&self, index: usize) {
        self.list.scroll_to(ListOffset {
            item_ix: index,
            offset_in_item: Pixels::ZERO,
        });
    }

    /// Does what the app asked for since the last frame, one after the other.
    fn answer(&self) {
        for asked in self.asked.take() {
            match asked {
                Asked::End | Asked::Spot(ChatSpot(None)) => self.list.scroll_to_end(),
                Asked::Start(index) => self.goes_to(index),
                Asked::Reach(index) => {
                    if !self.seen.borrow().iter().any(|(seen, _)| *seen == index) {
                        self.goes_to(index);
                    }
                }
                Asked::Spot(ChatSpot(Some((key, within)))) => {
                    if let Some(index) = self.keys.borrow().iter().position(|had| *had == key) {
                        self.list.scroll_to(ListOffset {
                            item_ix: index,
                            offset_in_item: within,
                        });
                    }
                }
                Asked::Lines(lines) => self.moves(px(SCROLL_STEP) * lines),
                Asked::Pages(pages) => self.moves(self.page() * pages),
            }
        }
    }

    /// How far a page goes: never past an entry whose height is a guess.
    fn page(&self) -> Pixels {
        self.area.get().size.height.min(px(MEASURED_AROUND))
    }

    /// Scrolls by `by`, down where it is more than nothing.
    fn moves(&self, by: Pixels) {
        let now = if self.follows() {
            // Where it follows its end there is nothing further down; sent there in this very frame, its offset is
            // that of what lies beyond the end.
            if by >= Pixels::ZERO {
                return;
            }
            -self.list.max_offset_for_scrollbar().y
        } else {
            self.list.offset().y
        };
        self.list.set_offset(point(Pixels::ZERO, now - by));
    }

    /// Lets the entries be measured again whose height may be another by now: all of them where the words changed, else
    /// those that may have changed unseen and lie within a step.
    fn measure_again(&self, words: Words) {
        let changed = self.words.replace(Some(words.clone())) != Some(words);
        if changed {
            self.list.remeasure();
            return;
        }
        let count = self.list.item_count();
        let seen = self.seen.borrow();
        let (Some((first, _)), Some((last, _))) = (seen.first(), seen.last()) else {
            return;
        };
        // The anchor keeps its height in the entry it stands in, so only those beside it are named.
        let first = (*first)
            .min(self.list.logical_scroll_top().item_ix)
            .min(count);
        let after = (last + 1).min(count);
        self.list
            .remeasure_items(first.saturating_sub(NEIGHBOURS)..first);
        self.list
            .remeasure_items(after..(after + NEIGHBOURS).min(count));
        if after < count {
            self.list.remeasure_items(count - 1..count);
        }
    }

    /// Before the list is laid out in `bounds`.
    fn before(&self, bounds: Bounds<Pixels>) {
        let had = self.area.replace(bounds).size.width;
        if had != bounds.size.width {
            // The list forgets every height when its width changes; asked here, the reader keeps the place in the
            // entry they read, however high that is now.
            self.list.remeasure();
            self.unguessed.set(true);
        }
        self.seen.borrow_mut().clear();
    }

    /// After the list was laid out: whether the reader stands at the end is known, and how high an entry usually is.
    fn after(&self) {
        let (offset, most) = (self.list.offset().y, self.list.max_offset_for_scrollbar().y);
        if !self.follows() && at_end(offset, most) {
            self.list.scroll_to_end();
        }
        self.at_end.set(self.follows());
        let top = self.list.logical_scroll_top();
        let key = self.keys.borrow().get(top.item_ix).cloned();
        *self.spot.borrow_mut() = ChatSpot(key.map(|key| (key, top.offset_in_item)));
        if self.unguessed.get()
            && let Some(height) = self.usual_height()
        {
            self.unguessed.set(false);
            self.guessed(height);
        }
    }

    /// Scrolls as `key` asks — ↑ ↓, Page Up, Page Down, Home and End —, and says whether it was one of them.
    fn scrolled_by(&self, key: &str) -> bool {
        match key {
            "up" => self.moves(-px(SCROLL_STEP)),
            "down" => self.moves(px(SCROLL_STEP)),
            "pageup" => self.moves(-self.page()),
            "pagedown" => self.moves(self.page()),
            "home" => self.goes_to(0),
            "end" => self.list.scroll_to_end(),
            _ => return false,
        }
        true
    }
}

/// Gives the history the focus back that one of its entries had, once that is out of sight and drawn no more: its keys
/// go on scrolling.
fn stays_with(focus: &FocusHandle, window: &mut Window, cx: &mut App) {
    let Some(inside) = window
        .focused(cx)
        .filter(|inside| inside != focus && focus.contains(inside, window))
    else {
        return;
    };
    let focus = focus.clone();
    // After this frame, which draws the entry or does not.
    window.defer(cx, move |window, cx| {
        if window.focused(cx).as_ref() == Some(&inside) && !inside.is_rendered(window) {
            window.focus(&focus, cx);
        }
    });
}

/// A long conversation as a log a screen reader knows: it fills what holds it, scrolls, and draws only the entries in
/// sight. It opens at its end and follows it while the reader stands there; scrolled away, they stay at what they read,
/// whatever comes, goes, folds or grows above and below it, and a key brings the end back. ↑ ↓, Page Up, Page Down, Home
/// and End scroll it. A short conversation stands at the bottom. Its text is chosen with the pointer over as many
/// messages as one likes, all of it with ⌘A, and copied with ⌘C.
///
/// For a conversation of a few messages a [`super::ChatLog`] in a [`crate::parts::ScrollArea`] does as well.
#[derive(IntoElement)]
pub struct ChatHistory {
    id: ElementId,
    name: SharedString,
    end_name: SharedString,
    keys: Rc<[ElementId]>,
    draw: Draw,
    place: Option<ChatPlace>,
    told: Option<Told>,
    width: Option<f32>,
    announce: Option<SharedString>,
}

impl ChatHistory {
    /// A history named `name` for a screen reader ("Verlauf"), the key that brings its end back named `end_name` ("Zum
    /// Neuesten"). `keys` names its entries, oldest first, each by an id of its own that it keeps: by it the reader's
    /// entry is known when others come or go. `draw` draws the entry of that number — a [`super::ChatMessage`],
    /// [`crate::parts::WorkSteps`], [`super::ChatWriting`], anything — and is called for those in sight and a few
    /// beside them. An app with very many keeps `keys` in an [`Rc`] and hands the same one until they change.
    pub fn new<E: IntoElement>(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        end_name: impl Into<SharedString>,
        keys: impl Into<Rc<[ElementId]>>,
        draw: impl Fn(usize, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            end_name: end_name.into(),
            keys: keys.into(),
            draw: Rc::new(move |index, window, cx| draw(index, window, cx).into_any_element()),
            place: None,
            told: None,
            width: None,
            announce: None,
        }
    }

    /// Where the reader stands, kept by the app in place of the history itself.
    pub fn track(mut self, place: &ChatPlace) -> Self {
        self.place = Some(place.clone());
        self
    }

    /// Called when the reader comes to the end (`true`) or leaves it (`false`), after the frame that shows it; first
    /// once the history has been laid out.
    pub fn on_end(mut self, told: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.told = Some(Rc::new(told));
        self
    }

    /// The most its lines are wide, px at the words' own size: in a wider window the conversation stands in the
    /// middle. Without it, it is as wide as what holds it.
    pub fn reading_width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// What a screen reader says now, as [`super::ChatLog::announce`] does.
    pub fn announce(mut self, said: impl Into<SharedString>) -> Self {
        self.announce = Some(said.into());
        self
    }
}

impl RenderOnce for ChatHistory {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let own = window
            .use_keyed_state((self.id.clone(), "place"), cx, |_, _| ChatPlace::new())
            .read(cx)
            .clone();
        let kept = self.place.unwrap_or(own).0;
        kept.arrange(&self.keys);
        kept.answer();
        kept.measure_again((window.rem_size(), reading::family(cx)));

        let ground = Ground::of(&self.id, window, cx);
        ground.arrange(&self.keys);
        let (draw, keys, width) = (self.draw, self.keys, self.width);
        let (drawn, stands) = (Rc::clone(&kept), Rc::clone(&ground));
        let line: Draw = Rc::new(move |index, window, cx| {
            // The list may still ask for one it had when the app hands fewer.
            let Some(key) = keys.get(index) else {
                return Empty.into_any_element();
            };
            let seen = Rc::clone(&drawn);
            let line = div()
                .id(key.clone())
                .relative()
                .w_full()
                .flex()
                .justify_center()
                // The room to the next one is the upper's: what is loaded above the first moves nothing.
                .when(index + 1 < keys.len(), |entry| entry.pb(grown(MESSAGE_GAP)))
                .child(
                    div()
                        .w_full()
                        .when_some(width, |line, width| line.max_w(grown(width)))
                        .child(draw(index, window, cx)),
                )
                // Only an entry in sight is placed; those measured beside them are not.
                .child(
                    canvas(
                        move |bounds, _, _| seen.seen.borrow_mut().push((index, bounds)),
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                );
            entry(&stands, key.clone(), line)
        });
        let drawing = Rc::clone(&line);
        let entries = list(kept.list.clone(), move |index, window, cx| {
            drawing(index, window, cx)
        })
        .size_full();
        // What is chosen counts from where all of the conversation begins, most of which is not drawn.
        let whole = kept.list.clone();
        let entries = scrolled_area(
            &ground,
            move |area| {
                let height = whole.content_size().height.max(area.size.height);
                let from = point(area.left(), area.top() + whole.offset().y);
                Bounds::new(from, size(area.size.width, height))
            },
            entries,
        );

        let (before, after, told_of) = (Rc::clone(&kept), Rc::clone(&kept), Rc::clone(&kept));
        let bar = dressed(Scrollbar::vertical(&kept.list), &palette).id((self.id.clone(), "bar"));
        let told = self
            .told
            .map(|told| telling_the_end(&self.id, move || told_of.at_end.get(), told, window, cx));
        let away = {
            let kept = Rc::clone(&kept);
            move |window: &Window| {
                !kept.follows() && has_room_for_the_end_key(kept.area.get().size.height, window)
            }
        };
        let back = away(window);
        let brings_back = back.then(|| {
            let kept = Rc::clone(&kept);
            end_key(&self.id, self.end_name, move || kept.list.scroll_to_end())
        });
        let choosing = Rc::clone(&ground);
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        stays_with(&focus, window, cx);
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id(self.id.clone())
                    .role(Role::Log)
                    .aria_label(self.name)
                    .track_focus(&focus.tab_stop(true))
                    .on_key_down(move |event, window, cx| {
                        let key = &event.keystroke;
                        if key.modifiers == Modifiers::secondary_key(cx) && key.key == "a" {
                            cx.stop_propagation();
                            choosing.choose_all(window, cx);
                        }
                        if key.modifiers.modified() {
                            return;
                        }
                        if kept.scrolled_by(event.keystroke.key.as_str()) {
                            cx.stop_propagation();
                            window.refresh();
                        }
                    })
                    .keyed_ring(focused, window, cx)
                    .relative()
                    .size_full()
                    .child(
                        canvas(move |bounds, _, _| before.before(bounds), |_, (), _, _| {})
                            .absolute()
                            .inset_0(),
                    )
                    .child(entries)
                    .child(
                        canvas(
                            move |_, window, cx| {
                                after.after();
                                // The key back stands there, or does not, by what was known before.
                                if away(window) != back {
                                    window.defer(cx, |window, _| window.refresh());
                                }
                                // What is chosen and was never drawn says its words here: those a choice went over in
                                // a jump. They are asked for, not laid out, so it takes a moment for thousands, too.
                                only_read(cx, |cx| {
                                    for index in ground.unread() {
                                        line(index, window, cx).request_layout(window, cx);
                                    }
                                });
                            },
                            |_, (), _, _| {},
                        )
                        .absolute()
                        .size_0(),
                    ),
            )
            .children(told)
            .child(div().absolute().inset_0().child(bar))
            .children(brings_back)
            .children(self.announce.map(|said| {
                LiveRegion::new((self.id, "said"), said)
                    .absolute()
                    .size_0()
                    .overflow_hidden()
            }))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Bounds, Context, ElementId, Entity, FocusHandle, InteractiveElement as _,
        IntoElement, ParentElement as _, Pixels, Render, ScrollDelta, ScrollEvent, Styled as _,
        TestAppContext, VisualTestContext, Window, WindowOptions, div, point, px,
    };

    use super::super::message::MESSAGE_GAP;
    use super::{ChatHistory, ChatPlace};
    use crate::parts::space::{END_KEY, SCROLL_STEP};
    use crate::testing::Opened as _;

    /// How high the history and an entry are, and an entry with the room to the next, px.
    const HIGH: f32 = 300.;
    const ENTRY: f32 = 50.;
    const STEP: f32 = ENTRY + MESSAGE_GAP;

    /// A page with a history of entries that are as high as the app says.
    struct Page {
        entries: Vec<usize>,
        heights: HashMap<usize, f32>,
        width: f32,
        height: f32,
        place: ChatPlace,
        told: Rc<RefCell<Vec<bool>>>,
        drawn: Rc<RefCell<Vec<usize>>>,
        /// An entry with something in it that takes the focus.
        focused: Option<(usize, FocusHandle)>,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let keys: Vec<ElementId> = self.entries.iter().map(|&key| key.into()).collect();
            let (entries, heights) = (self.entries.clone(), self.heights.clone());
            let (told, drawn) = (Rc::clone(&self.told), Rc::clone(&self.drawn));
            let focused = self.focused.clone();
            let history = ChatHistory::new("log", "Verlauf", "Zum Neuesten", keys, {
                move |index, _, _| {
                    let key = entries[index];
                    drawn.borrow_mut().push(key);
                    let entry = div()
                        .h(px(heights.get(&key).copied().unwrap_or(ENTRY)))
                        .debug_selector(move || format!("entry-{key}"));
                    match &focused {
                        Some((at, focus)) if *at == key => {
                            entry.child(div().size_full().track_focus(focus))
                        }
                        _ => entry,
                    }
                }
            })
            .track(&self.place)
            .on_end(move |at_end, _, _| told.borrow_mut().push(at_end));
            div().w(px(self.width)).h(px(self.height)).child(history)
        }
    }

    struct Seen {
        visual: VisualTestContext,
        page: Entity<Page>,
        place: ChatPlace,
    }

    impl Seen {
        fn opened(count: usize, cx: &mut TestAppContext) -> Self {
            let made: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
            let making = Rc::clone(&made);
            let window = cx
                .update(|cx| {
                    gpui_kit::init(cx);
                    crate::theme::install(cx);
                    crate::parts::words_at_own_size(cx);
                    gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                        let page = cx.new(|_| Page {
                            entries: (0..count).collect(),
                            heights: HashMap::new(),
                            width: 400.,
                            height: HIGH,
                            place: ChatPlace::new(),
                            told: Rc::default(),
                            drawn: Rc::default(),
                            focused: None,
                        });
                        *making.borrow_mut() = Some(page.clone());
                        page
                    })
                })
                .opened(cx)
                .0;
            let visual = VisualTestContext::from_window(window, cx);
            visual.run_until_parked();
            let page = made.take().expect("the page is made");
            let place = visual.read(|cx| page.read(cx).place.clone());
            Self {
                visual,
                page,
                place,
            }
        }

        /// Changes the page and draws it.
        fn change(&mut self, change: impl FnOnce(&mut Page)) {
            let page = self.page.clone();
            self.visual.update(|_, cx| {
                page.update(cx, |page, cx| {
                    change(page);
                    cx.notify();
                })
            });
            self.visual.run_until_parked();
        }

        /// Draws the page again as it is.
        fn again(&mut self) {
            self.change(|_| {});
        }

        fn entry(&mut self, key: usize) -> Option<Bounds<Pixels>> {
            // The selector is a static word; the few a test names may stay.
            self.visual
                .debug_bounds(Box::leak(format!("entry-{key}").into_boxed_str()))
        }

        /// How far down in the history entry `key` begins, px.
        fn top(&mut self, key: usize) -> Option<f32> {
            self.entry(key).map(|bounds| f32::from(bounds.top()))
        }

        fn wheel(&mut self, up: f32) {
            self.visual.simulate_event(ScrollEvent {
                position: point(px(100.), px(100.)),
                delta: ScrollDelta::Pixels(point(px(0.), px(up))),
                ..ScrollEvent::default()
            });
            self.visual.run_until_parked();
        }

        /// Gives the history the focus, so that its keys reach it.
        fn focus(&mut self) {
            self.visual.simulate_keystrokes("tab");
            self.visual.run_until_parked();
        }

        fn press(&mut self, keys: &str) {
            self.visual.simulate_keystrokes(keys);
            self.visual.run_until_parked();
        }
    }

    #[gpui_kit::test]
    fn it_opens_at_its_end_and_draws_only_what_is_in_sight_and_a_few_beside(
        cx: &mut TestAppContext,
    ) {
        let mut seen = Seen::opened(5000, cx);
        let bottom = seen.entry(4999).expect("the last is drawn").bottom();
        assert_eq!(bottom, px(HIGH), "it ends at the bottom");
        assert!(seen.place.is_at_end());
        let drawn = seen.visual.read(|cx| Rc::clone(&seen.page.read(cx).drawn));
        let first = drawn.take().len();
        assert!(first < 60, "of 5000 it draws {first} at first");
        seen.again();
        drawn.take();
        seen.again();
        let then = drawn.take().len();
        assert!(then < 12, "and {then} in every frame after");
    }

    #[gpui_kit::test]
    fn a_short_one_stands_at_the_bottom(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(2, cx);
        assert_eq!(seen.top(1), Some(HIGH - ENTRY));
        assert_eq!(seen.top(0), Some(HIGH - ENTRY - STEP));
        assert!(seen.place.is_at_end());
    }

    #[gpui_kit::test]
    fn at_the_end_it_follows_what_comes_and_grows(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(40, cx);
        seen.change(|page| page.entries.push(40));
        assert_eq!(seen.top(40), Some(HIGH - ENTRY));
        seen.change(|page| {
            page.heights.insert(40, 180.);
        });
        assert_eq!(seen.top(40), Some(HIGH - 180.));
        assert!(seen.place.is_at_end());
    }

    #[gpui_kit::test]
    fn the_reader_stays_at_what_they_read_whatever_happens_round_it(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(40, cx);
        seen.place.go_to(20);
        seen.again();
        seen.wheel(-15.);
        assert_eq!(seen.top(20), Some(-15.), "read from its fifteenth pixel on");
        assert!(!seen.place.is_at_end());
        // Earlier ones are loaded above and one comes below, in the same frame.
        seen.change(|page| {
            page.entries = (100..130).chain(0..41).collect();
        });
        assert_eq!(seen.top(20), Some(-15.));
        // One above folds, one above opens, the last grows.
        seen.change(|page| {
            page.heights = HashMap::from([(19, 10.), (18, 400.), (40, 900.)]);
        });
        assert_eq!(seen.top(20), Some(-15.));
        // Those above go, all but one.
        seen.change(|page| page.entries = (19..41).collect());
        assert_eq!(seen.top(20), Some(-15.));
        // Up to the one that folded: it stands where it is seen to stand.
        seen.wheel(5.);
        assert_eq!(seen.top(20), Some(-10.));
        seen.wheel(20.);
        assert_eq!(seen.top(20), Some(10.));
        assert_eq!(seen.top(19), Some(10. - 10. - MESSAGE_GAP));
    }

    #[gpui_kit::test]
    fn a_reader_whose_entry_goes_is_handed_to_the_next(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(40, cx);
        seen.place.go_to(20);
        seen.again();
        seen.change(|page| page.entries.retain(|key| !(18..23).contains(key)));
        assert_eq!(seen.top(23), Some(0.));
        // All from there on go: what is left ends at the bottom.
        seen.change(|page| page.entries.truncate(10));
        assert_eq!(seen.top(9), Some(HIGH - ENTRY));
        assert!(seen.place.is_at_end());
    }

    #[gpui_kit::test]
    fn another_conversation_opens_at_its_end_and_each_place_is_kept(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(40, cx);
        seen.place.go_to(20);
        seen.again();
        seen.change(|page| page.entries = (200..240).collect());
        assert_eq!(seen.top(239), Some(HIGH - ENTRY), "with the same place");
        // An app keeps one for each: back in the first, the reader is where they were.
        let first = seen.place.clone();
        first.go_to(5);
        seen.again();
        seen.change(|page| {
            page.place = ChatPlace::new();
            page.entries = (0..40).collect();
        });
        assert_eq!(seen.top(39), Some(HIGH - ENTRY));
        seen.change(move |page| {
            page.place = first;
            page.entries = (200..240).collect();
        });
        assert_eq!(seen.top(205), Some(0.));
    }

    #[gpui_kit::test]
    fn the_app_goes_to_an_entry_and_to_a_place_in_it(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(1000, cx);
        seen.place.reach(998);
        seen.again();
        assert_eq!(seen.top(999), Some(HIGH - ENTRY), "in sight already");
        seen.place.reach(300);
        seen.again();
        assert_eq!(seen.top(300), Some(0.));
        // From there to a place in it.
        let place = seen.entry(300).expect("it is drawn");
        let moved = |seen: &mut Seen, bounds| {
            let place = seen.place.clone();
            let moved = seen
                .visual
                .update(|window, cx| place.into_sight(bounds, window, cx));
            seen.visual.run_until_parked();
            moved
        };
        assert!(moved(&mut seen, place));
        assert_eq!(seen.top(300), Some((HIGH - ENTRY) / 2.));
        let place = seen.entry(300).expect("it is drawn");
        assert!(!moved(&mut seen, place), "seen well now");
        assert_eq!(seen.top(300), Some((HIGH - ENTRY) / 2.));
        seen.place.go_to_end();
        seen.again();
        assert!(seen.place.is_at_end());
        // Further than the end goes to it.
        seen.place.go_to(999);
        seen.again();
        assert_eq!(seen.top(999), Some(HIGH - ENTRY));
        assert!(seen.place.is_at_end());
    }

    #[gpui_kit::test]
    fn the_keys_scroll_it_and_a_page_passes_nothing_unread(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(200, cx);
        // Taller than the others, so no height above is what one would guess.
        seen.change(|page| {
            page.heights = (0..200)
                .map(|key| (key, 40. + (key % 7) as f32 * 45.))
                .collect();
        });
        seen.focus();
        for _ in 0..20 {
            let first = (0..200)
                .find(|&key| seen.entry(key).is_some_and(|entry| entry.bottom() > px(0.)))
                .expect("one is in sight");
            let top = seen.top(first).expect("it is drawn");
            seen.press("pageup");
            // The one before it now ends where it began, a page further down.
            let above = seen.entry(first - 1).expect("it is in sight");
            assert_eq!(
                above.bottom(),
                px(top + HIGH - MESSAGE_GAP),
                "a page up from {first}"
            );
        }
        assert!(!seen.place.is_at_end());
        seen.press("end");
        assert!(seen.place.is_at_end());
        seen.press("up");
        assert!(!seen.place.is_at_end());
        seen.press("down");
        assert!(seen.place.is_at_end(), "down again is the end again");
        seen.press("home");
        assert_eq!(seen.top(0), Some(0.));
    }

    #[gpui_kit::test]
    fn an_answer_that_grew_unseen_is_read_from_its_beginning(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(40, cx);
        seen.place.go_to(33);
        seen.again();
        assert_eq!(seen.top(39), None, "the last is out of sight");
        for height in [100., 900., 5000.] {
            seen.change(|page| {
                page.heights.insert(39, height);
            });
        }
        seen.wheel(-500.);
        let top = seen.top(39).expect("it is in sight");
        assert_eq!(top, 6. * STEP - 500., "it went as far as the wheel");
        assert!(!seen.place.is_at_end());
    }

    #[gpui_kit::test]
    fn what_the_reader_unfolds_at_the_end_stays_under_the_pointer(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(40, cx);
        let before = seen.top(38);
        seen.place.hold();
        seen.change(|page| {
            page.heights.insert(38, 250.);
        });
        assert_eq!(seen.top(38), before);
        assert!(!seen.place.is_at_end());
        assert!(seen.visual.debug_bounds(END_KEY).is_some());
        // Held where nothing grew, it follows on, and nothing is left of the key that brings the end back.
        seen.place.go_to_end();
        seen.again();
        seen.place.hold();
        seen.again();
        assert!(seen.place.is_at_end());
        assert!(seen.visual.debug_bounds(END_KEY).is_none());
        seen.change(|page| page.entries.push(40));
        assert_eq!(seen.top(40), Some(HIGH - ENTRY));
    }

    #[gpui_kit::test]
    fn the_reader_keeps_the_place_when_the_width_changes(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(40, cx);
        seen.change(|page| {
            page.heights.insert(20, 400.);
        });
        seen.place.go_to(20);
        seen.again();
        seen.wheel(-200.);
        assert_eq!(seen.top(20), Some(-200.));
        // As wide again, its lines are half as many.
        seen.change(|page| {
            page.width = 800.;
            page.heights.insert(20, 400. / 2. - MESSAGE_GAP / 2.);
        });
        let top = seen.top(20).expect("it is in sight");
        assert!((top + 100.).abs() < 5., "half of it is above: {top}");
    }

    #[gpui_kit::test]
    fn the_app_hears_when_the_reader_leaves_the_end_and_comes_back(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(40, cx);
        let told = seen.visual.read(|cx| Rc::clone(&seen.page.read(cx).told));
        assert_eq!(told.take(), [true]);
        seen.wheel(30.);
        assert_eq!(told.take(), [false]);
        seen.wheel(10.);
        assert!(told.take().is_empty());
        seen.wheel(-60.);
        assert_eq!(told.take(), [true]);
    }

    #[gpui_kit::test]
    fn its_keys_go_on_when_the_focus_was_in_an_entry_that_leaves(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(200, cx);
        let focus = seen.visual.update(|_, cx| cx.focus_handle());
        let inside = focus.clone();
        seen.change(move |page| page.focused = Some((199, inside)));
        seen.visual.update(|window, cx| window.focus(&focus, cx));
        seen.press("pageup");
        seen.press("pageup");
        assert_eq!(seen.top(199), None);
        let before = seen.top(190).expect("it is in sight");
        seen.press("up");
        assert_eq!(seen.top(190), Some(before + super::SCROLL_STEP));
    }

    #[gpui_kit::test]
    fn the_reader_is_brought_back_where_they_were_though_others_came(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(40, cx);
        assert_eq!(seen.place.spot().entry(), None, "at the end");
        seen.place.go_to(20);
        seen.again();
        seen.wheel(-20.);
        let (spot, top) = (seen.place.spot(), seen.top(20));
        assert_eq!(top, Some(-20.));
        assert_eq!(spot.entry(), Some(&ElementId::from(20_usize)));
        // A search goes elsewhere, and earlier messages are loaded meanwhile.
        seen.place.go_to_end();
        seen.change(|page| page.entries.splice(0..0, 100..120).for_each(drop));
        assert!(seen.place.is_at_end());
        seen.place.return_to(&spot);
        seen.again();
        assert_eq!(seen.top(20), top);
        // Where its entry is gone, the reader stays.
        seen.place.go_to(5);
        seen.change(|page| page.entries.retain(|key| *key != 20));
        let before = seen.place.spot();
        seen.place.return_to(&spot);
        seen.again();
        assert_eq!(seen.place.spot(), before);
        // The end is a place as well, wherever it is by then.
        seen.place.go_to_end();
        seen.again();
        let end = seen.place.spot();
        seen.place.go_to(3);
        seen.change(|page| page.entries.push(200));
        seen.place.return_to(&end);
        seen.again();
        assert!(seen.place.is_at_end());
    }

    #[gpui_kit::test]
    fn the_app_scrolls_it_as_its_keys_do(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(40, cx);
        seen.place.go_to(10);
        seen.again();
        // Both in one frame, one after the other.
        seen.place.scroll_lines(2.);
        seen.place.scroll_lines(1.);
        seen.again();
        assert_eq!(seen.top(11), Some(STEP - 3. * SCROLL_STEP));
        seen.place.scroll_pages(-1.);
        seen.again();
        assert_eq!(seen.top(11), Some(STEP - 3. * SCROLL_STEP + HIGH));
        seen.place.scroll_pages(100.);
        seen.again();
        assert!(seen.place.is_at_end(), "no further than its end");
        // From the end up, asked for together with the way there.
        seen.place.go_to(10);
        seen.again();
        seen.place.go_to_end();
        seen.place.scroll_lines(-2.);
        seen.again();
        assert!(!seen.place.is_at_end());
        assert_eq!(
            seen.top(37),
            Some(HIGH - ENTRY - 2. * STEP + 2. * SCROLL_STEP)
        );
    }

    #[gpui_kit::test]
    fn a_very_low_one_shows_no_key_over_its_words(cx: &mut TestAppContext) {
        let mut seen = Seen::opened(40, cx);
        seen.place.go_to(10);
        seen.again();
        assert!(seen.visual.debug_bounds(END_KEY).is_some());
        seen.change(|page| page.height = 60.);
        assert!(seen.visual.debug_bounds(END_KEY).is_none());
        seen.change(|page| page.height = HIGH);
        assert!(seen.visual.debug_bounds(END_KEY).is_some());
    }
}
