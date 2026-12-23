//! What the field offers while a word is written that begins with a sign — `/` for a command, `@` for a file —: the
//! app is told what is asked for ([`ChatAsk`]) and gives what fits ([`ChatSuggestion`]), the field draws it in a list
//! right over itself and takes the keys. ↑ ↓ light a suggestion, Enter and ⇥ take it, Esc puts the list away until
//! more is written; every other key stays the field's, and so does the focus.

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::TextareaState;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::*;

use crate::parts::marker::{Spots, Way};
use crate::parts::overlay::{
    HANG, ITEM_CORNER, ITEM_GAP, ITEM_HEIGHT, ITEM_PAD, SHEET_INSET, WINDOW_ROOM, roomed, sheet,
};
use crate::parts::{draw_again, grown, grown_px};
use crate::shell::Palette;

/// How many suggestions show before the list scrolls.
const MOST_ROWS: f32 = 8.;
/// How many must have room over the field: with less, the list hangs under it where more is.
const LEAST_ROWS: f32 = 3.;
/// The height of a group's name over its suggestions, px.
const GROUP_HEIGHT: f32 = 26.;
/// The most of a row its name takes where a word about it follows.
const NAME_MOST: f32 = 0.6;
/// What may stand before a sign and still let it begin a word: "(@file)".
const OPENING: [char; 11] = ['(', '[', '{', '<', '"', '\'', '„', '“', '‚', '‘', '«'];
/// What may end a word without being of it: what stands behind a suggestion taken there stays.
const CLOSING: [char; 17] = [
    ')', ']', '}', '>', '"', '\'', '“', '”', '‘', '’', '»', '.', ',', ';', ':', '!', '?',
];

pub(super) type Asked = Rc<dyn Fn(Option<ChatAsk>, &mut Window, &mut App)>;
pub(super) type Suggested = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// What is asked for in the field: the word under the cursor, where it begins with one of the app's signs.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChatAsk {
    /// The sign it begins with.
    pub sign: char,
    /// What stands between the sign and the cursor: empty where only the sign is written.
    pub word: SharedString,
    /// The byte the sign stands at in the field's text: 0 at its very beginning.
    pub at: usize,
}

/// Something the field suggests for what is asked.
#[derive(Clone, Debug)]
pub struct ChatSuggestion {
    name: SharedString,
    detail: Option<SharedString>,
    group: Option<SharedString>,
    icon: Option<IconName>,
    insert: Option<SharedString>,
    runs: bool,
}

impl ChatSuggestion {
    /// A suggestion that says `name` ("/compact"): it stands in place of the word asked with once it is taken, a
    /// space after it.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            detail: None,
            group: None,
            icon: None,
            insert: None,
            runs: false,
        }
    }

    /// A word about it, quiet after its name.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The group it stands in: its name stands over the first of those that follow each other in one.
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// A sign before its name.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The words that stand in place of the word asked with, in place of its name and a space. Without a space at
    /// their end the word goes on, and the app is asked again: for a folder, whose files come next.
    pub fn insert(mut self, insert: impl Into<SharedString>) -> Self {
        self.insert = Some(insert.into());
        self
    }

    /// It needs nothing more to be written: Enter and a click also send it, as if Enter had been pressed on it. ⇥
    /// still only puts it into the field.
    pub fn runs(mut self) -> Self {
        self.runs = true;
        self
    }

    /// The words that stand in the field once it is taken.
    fn inserted(&self) -> SharedString {
        self.insert
            .clone()
            .unwrap_or_else(|| format!("{} ", self.name).into())
    }

    /// What a screen reader hears of it.
    fn spoken(&self) -> SharedString {
        match &self.detail {
            Some(detail) => format!("{}, {detail}", self.name).into(),
            None => self.name.clone(),
        }
    }
}

/// What the word round the byte `cursor` of `text` asks for, and where that word stands: nothing unless it begins with
/// one of `signs`.
fn asked(text: &str, cursor: usize, signs: &[char]) -> Option<(ChatAsk, Range<usize>)> {
    let (before, after) = text.split_at_checked(cursor)?;
    let begins = before
        .char_indices()
        .rev()
        .find(|(_, letter)| letter.is_whitespace())
        .map_or(0, |(at, letter)| at + letter.len_utf8());
    let word = before[begins..].trim_start_matches(OPENING);
    let at = cursor - word.len();
    let sign = word.chars().next().filter(|first| signs.contains(first))?;
    let rest = after.split(char::is_whitespace).next().unwrap_or_default();
    let ends = cursor + rest.trim_end_matches(CLOSING).len();
    let ask = ChatAsk {
        sign,
        word: word[sign.len_utf8()..].to_owned().into(),
        at,
    };
    Some((ask, at..ends))
}

/// What is asked for in `field` as it stands; nothing while words are selected.
fn asked_in(
    field: &Entity<TextareaState>,
    signs: &[char],
    cx: &App,
) -> Option<(ChatAsk, Range<usize>)> {
    let field = field.read(cx);
    if !field.selected_range().is_empty() {
        return None;
    }
    asked(&field.value(), field.cursor(), signs)
}

/// What the suggestions keep from frame to frame.
#[derive(Default)]
pub(super) struct Kept {
    /// The field watched and the signs that ask in it: none where it cannot be written in.
    field: Option<(Entity<TextareaState>, Subscription)>,
    signs: Vec<char>,
    tell: Option<Asked>,
    /// What is asked for, as the app was last told.
    asks: Option<ChatAsk>,
    lit: usize,
    /// The field's text as the list was put away: it stays away until that changes.
    away_for: Option<SharedString>,
    scroll: ScrollHandle,
    /// Where the field stood when last laid out: the list hangs from it.
    at: Bounds<Pixels>,
}

impl Kept {
    /// Looks what is asked for in the field as it stands, and tells the app where that changed.
    fn look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((field, _)) = &self.field else {
            return;
        };
        if let Some(away_for) = &self.away_for
            && *away_for != field.read(cx).value()
        {
            self.away_for = None;
        }
        let ask = asked_in(field, &self.signs, cx).map(|(ask, _)| ask);
        if self.asks == ask {
            return;
        }
        self.asks.clone_from(&ask);
        // Something else is asked for: the light goes to its first.
        self.lit = 0;
        self.scroll.scroll_to_item(0);
        let tell = self.tell.clone();
        // Told once this is done: the app may write into the field, which is watched here.
        window.defer(cx, move |window, cx| {
            if let Some(tell) = tell {
                tell(ask, window, cx);
            }
            window.refresh();
        });
    }
}

/// Everything the suggestions need to answer a key or a click, read as it stands at that moment.
#[derive(Clone)]
pub(super) struct Suggestions {
    kept: Entity<Kept>,
    field: Entity<TextareaState>,
    signs: Rc<[char]>,
    given: Rc<[ChatSuggestion]>,
    /// What they were found for.
    given_for: Option<ChatAsk>,
    suggested: Option<Suggested>,
    /// What Enter does with what is written, for those that run at once.
    enter: Option<super::Act>,
}

/// An open list: where the word asked with stands, the one lit, and whether the app still looks for what is asked now.
struct Open {
    word: Range<usize>,
    lit: usize,
    looking: bool,
}

/// What the app gave the field for its suggestions.
pub(super) struct Given {
    /// The signs that ask: none where the field cannot be written in.
    pub signs: Vec<char>,
    pub tell: Asked,
    pub suggestions: Vec<ChatSuggestion>,
    pub found_for: Option<ChatAsk>,
    pub suggested: Option<Suggested>,
}

/// The suggestions of the field `id` over `field`, watching what is asked for in it.
pub(super) fn suggestions(
    id: &ElementId,
    field: &Entity<TextareaState>,
    given: Given,
    enter: Option<super::Act>,
    window: &mut Window,
    cx: &mut App,
) -> Suggestions {
    let kept = window.use_keyed_state((id.clone(), "suggesting"), cx, |_, _| Kept::default());
    kept.update(cx, |kept, cx| {
        kept.tell = Some(given.tell);
        let same_field = kept.field.as_ref().is_some_and(|(kept, _)| kept == field);
        if same_field && kept.signs == given.signs {
            return;
        }
        kept.signs.clone_from(&given.signs);
        if !same_field {
            let watched = cx.observe_in(field, window, |kept, _, window, cx| kept.look(window, cx));
            kept.field = Some((field.clone(), watched));
            kept.away_for = None;
        }
        // Another field, or one that can be written in only now: its draft may ask already, or nothing does any more.
        cx.defer_in(window, Kept::look);
    });
    Suggestions {
        kept,
        field: field.clone(),
        signs: given.signs.into(),
        given: given.suggestions.into(),
        given_for: given.found_for,
        suggested: given.suggested,
        enter,
    }
}

impl Suggestions {
    /// What the list shows, if it is open in `window` now.
    fn open(&self, window: &Window, cx: &App) -> Option<Open> {
        if self.given.is_empty() || !self.field.focus_handle(cx).is_focused(window) {
            return None;
        }
        let (ask, word) = asked_in(&self.field, &self.signs, cx)?;
        // Found for the beginning or another end of the same word, they stay until the app has found what is asked
        // now; for another word they say nothing.
        let given_for = self
            .given_for
            .as_ref()
            .filter(|given_for| (given_for.sign, given_for.at) == (ask.sign, ask.at))?;
        let kept = self.kept.read(cx);
        let away = kept
            .away_for
            .as_ref()
            .is_some_and(|text| *text == self.field.read(cx).value());
        if away {
            return None;
        }
        Some(Open {
            word,
            looking: *given_for != ask,
            lit: kept.lit.min(self.given.len() - 1),
        })
    }

    fn light(&self, lit: usize, cx: &mut App) {
        let row = self.child_of(lit);
        self.kept.update(cx, |kept, cx| {
            if kept.lit != lit {
                kept.lit = lit;
                kept.scroll.scroll_to_item(row);
                cx.notify();
            }
        });
    }

    /// Puts the list away until something else is written.
    pub(super) fn away(&self, cx: &mut App) {
        let text = self.field.read(cx).value();
        self.kept.update(cx, |kept, cx| {
            kept.away_for = Some(text);
            cx.notify();
        });
    }

    /// Puts the suggestion `index` in place of `word` and tells the app; where it `may_run` and needs nothing more, it
    /// is sent too.
    fn take(
        &self,
        index: usize,
        word: Range<usize>,
        may_run: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let suggestion = &self.given[index];
        let inserted = suggestion.inserted();
        self.field.update(cx, |field, cx| {
            let text = field.value();
            let next = text[word.end..].chars().next();
            // The space after it is there already, or something ends the word there: no second one, and none before it.
            let (inserted, end) = match (inserted.strip_suffix(' '), next) {
                (Some(_), Some(' ')) => (inserted, word.end + 1),
                (Some(bare), Some(next)) if CLOSING.contains(&next) => {
                    (bare.to_owned().into(), word.end)
                }
                _ => (inserted, word.end),
            };
            field.set_selected_range(word.start..end, cx);
            field.replace(inserted, window, cx);
        });
        window.refresh();
        if let Some(suggested) = &self.suggested {
            suggested(index, window, cx);
        }
        if let Some(enter) = self.enter.as_ref().filter(|_| may_run && suggestion.runs) {
            enter(window, cx);
        }
    }

    /// Answers `keystroke` while the list is open: whether it was the list's.
    pub(super) fn key(&self, keystroke: &Keystroke, window: &mut Window, cx: &mut App) -> bool {
        if keystroke.modifiers.modified() {
            return false;
        }
        let Some(open) = self.open(window, cx) else {
            return false;
        };
        let count = self.given.len();
        match keystroke.key.as_str() {
            "down" => self.light((open.lit + 1) % count, cx),
            "up" => self.light((open.lit + count - 1) % count, cx),
            // What is lit was not found for what is written now, and the message is not whole: neither is meant.
            "enter" | "tab" if open.looking => {}
            "enter" => self.take(open.lit, open.word, true, window, cx),
            "tab" => self.take(open.lit, open.word, false, window, cx),
            "escape" => self.away(cx),
            _ => return false,
        }
        true
    }

    /// Whether the suggestion `index` begins a group.
    fn begins_group(&self, index: usize) -> bool {
        let group = self.given[index].group.as_ref();
        group.is_some() && (index == 0 || self.given[index - 1].group.as_ref() != group)
    }

    /// The child of the list to bring into view for the suggestion `index`: the marker is the first, and a group's
    /// name stands before its first suggestion. For the very first it is the list's top, with its group's name.
    fn child_of(&self, index: usize) -> usize {
        if index == 0 {
            return 1;
        }
        1 + index + (0..=index).filter(|&at| self.begins_group(at)).count()
    }

    /// What a screen reader hears of the lit suggestion: the focus stays in the field, so it is said.
    pub(super) fn said(&self, window: &Window, cx: &App) -> SharedString {
        self.open(window, cx)
            .map(|open| self.given[open.lit].spoken())
            .unwrap_or_default()
    }

    /// Where the field stands, noted while it is laid out; `hangs` says that a list hangs from it now.
    pub(super) fn measure(&self, hangs: bool) -> impl IntoElement + use<> {
        let kept = self.kept.clone();
        canvas(
            move |bounds, window, cx| {
                // The list hangs from where the field stands now: a field that moved draws it anew.
                if kept.read(cx).at != bounds {
                    kept.update(cx, |kept, _| kept.at = bounds);
                    if hangs {
                        draw_again(&kept, window, cx);
                    }
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// The list named `name`, right over the field; nothing while it is closed.
    pub(super) fn list(
        &self,
        id: &ElementId,
        name: SharedString,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let spots = Spots::keyed((id.clone(), "suggestion-spots"), window, cx);
        let open = self.open(window, cx)?;
        let palette = Palette::of(cx).on_card();
        let (at, scroll) = {
            let kept = self.kept.read(cx);
            (kept.at, kept.scroll.clone())
        };
        let hanging = hanging(at, crate::shell::room(window), |rows| {
            grown_px(rows * ITEM_HEIGHT + 2. * SHEET_INSET, window)
        });
        let mut rows: Vec<AnyElement> = Vec::with_capacity(self.given.len());
        for (index, suggestion) in self.given.iter().enumerate() {
            if let Some(group) = suggestion
                .group
                .clone()
                .filter(|_| self.begins_group(index))
            {
                rows.push(heading(group, &palette));
            }
            rows.push(self.row(index, suggestion, open.lit == index, &spots, &palette));
        }
        let outside = self.clone();
        let list = sheet(&palette)
            .id((id.clone(), "suggestions"))
            .debug_selector(|| "chat-suggestions".into())
            .role(Role::ListBox)
            .aria_label(name)
            .occlude()
            .w(at.size.width)
            // A press on the list is the list's: the field keeps the focus.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            // A press beside the list puts it away; one in the field leaves it.
            .on_mouse_down_out(move |event, _, cx| {
                if !at.contains(&event.position) {
                    outside.away(cx);
                }
            })
            .child(
                div()
                    .id((id.clone(), "suggestion-rows"))
                    .relative()
                    .flex()
                    .flex_col()
                    .px(grown(SHEET_INSET))
                    .max_h(hanging.height)
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .child(spots.marker(open.lit, Way::Down, palette.well, grown(ITEM_CORNER)))
                    .children(roomed(rows)),
            );
        Some(
            deferred(
                anchored()
                    .anchor(hanging.anchor)
                    .position(hanging.position)
                    .snap_to_window_with_margin(px(WINDOW_ROOM))
                    .child(list),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }

    /// The row of the suggestion `index`: its sign, its name, a word about it.
    fn row(
        &self,
        index: usize,
        suggestion: &ChatSuggestion,
        lit: bool,
        spots: &Spots,
        palette: &Palette,
    ) -> AnyElement {
        let (over, taken) = (self.clone(), self.clone());
        let name = div().truncate().child(suggestion.name.clone());
        let name = match &suggestion.detail {
            Some(_) => name.flex_none().max_w(relative(NAME_MOST)),
            None => name.flex_1(),
        };
        div()
            .id(("suggestion", index))
            .debug_selector(move || format!("chat-suggestion:{index}"))
            .role(Role::ListBoxOption)
            .aria_label(suggestion.spoken())
            .aria_selected(lit)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(grown(ITEM_GAP))
            .h(grown(ITEM_HEIGHT))
            .px(grown(ITEM_PAD))
            .rounded(grown(ITEM_CORNER))
            .text_sm()
            .cursor_pointer()
            .child(spots.note(index))
            .children(suggestion.icon.map(|icon| Icon::new(icon).small()))
            .child(name)
            .children(suggestion.detail.clone().map(|detail| {
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(palette.quiet)
                    .child(detail)
            }))
            .on_hover(move |hovered, _, cx| {
                if *hovered {
                    over.light(index, cx);
                }
            })
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                if let Some(open) = taken.open(window, cx) {
                    taken.take(index, open.word, true, window, cx);
                }
            })
            .into_any_element()
    }
}

/// A group's name over its suggestions.
fn heading(group: SharedString, palette: &Palette) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_end()
        .h(grown(GROUP_HEIGHT))
        .px(grown(ITEM_PAD))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(palette.quiet)
        .child(group)
        .into_any_element()
}

/// Where the list hangs from the field, and the tallest it grows there.
#[derive(Debug, PartialEq)]
struct Hanging {
    anchor: Anchor,
    position: Point<Pixels>,
    height: Pixels,
}

/// Where a list hangs from a field `at` in a window with `room`: over it, or under it where there is hardly any room
/// over it and more under. `tall` is how tall a list of so many rows is.
fn hanging(at: Bounds<Pixels>, room: Bounds<Pixels>, tall: impl Fn(f32) -> Pixels) -> Hanging {
    let apart = px(HANG + WINDOW_ROOM);
    let over = at.top() - room.top() - apart;
    let under = room.bottom() - at.bottom() - apart;
    let (anchor, position, free) = if over < tall(LEAST_ROWS) && under > over {
        let position = point(at.left(), at.bottom() + px(HANG));
        (Anchor::TopLeft, position, under)
    } else {
        let position = point(at.left(), at.top() - px(HANG));
        (Anchor::BottomLeft, position, over)
    };
    Hanging {
        anchor,
        position,
        height: tall(MOST_ROWS).min(free).max(tall(1.)),
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Anchor, Bounds, point, px, size};

    use super::{asked, hanging};

    /// The sign, the word and its place for the cursor at `|` in `text`.
    fn ask(text: &str) -> Option<(char, String, std::ops::Range<usize>)> {
        let cursor = text.find('|').expect("the cursor is marked");
        asked(&text.replace('|', ""), cursor, &['/', '@'])
            .map(|(ask, word)| (ask.sign, ask.word.to_string(), word))
    }

    #[test]
    fn a_word_that_begins_with_a_sign_asks_for_what_follows_it() {
        assert_eq!(ask("/|"), Some(('/', String::new(), 0..1)));
        assert_eq!(ask("/com|"), Some(('/', "com".into(), 0..4)));
        assert_eq!(ask("sieh @src/m|"), Some(('@', "src/m".into(), 5..11)));
        assert_eq!(ask("erst\n@a|"), Some(('@', "a".into(), 5..7)));
        // The cursor inside the word: what stands before it is asked for, all of it is replaced.
        assert_eq!(ask("/co|mpact jetzt"), Some(('/', "co".into(), 0..8)));
        // Umlauts and an opening bracket before the sign.
        assert_eq!(ask("für (@Übe|"), Some(('@', "Übe".into(), 6..11)));
        // What ends the word without being of it stays; a dot inside it is of it.
        assert_eq!(ask("(@rea|)"), Some(('@', "rea".into(), 1..5)));
        assert_eq!(ask("\"@rea|\", dann"), Some(('@', "rea".into(), 1..5)));
        assert_eq!(ask("@re|adme.md."), Some(('@', "re".into(), 0..10)));
    }

    #[test]
    fn a_sign_inside_a_word_or_behind_the_cursor_asks_for_nothing() {
        for text in [
            "|",
            "|/com",
            "com|",
            "a/b|",
            "mail@haus|",
            "/com |",
            "/ com|",
            "@a b|",
        ] {
            assert_eq!(ask(text), None, "{text}");
        }
    }

    #[test]
    fn the_list_hangs_over_the_field_unless_only_under_it_is_room() {
        let window = Bounds::new(point(px(0.), px(0.)), size(px(800.), px(600.)));
        let field = |top: f32| Bounds::new(point(px(20.), px(top)), size(px(400.), px(40.)));
        let tall = |rows: f32| px(rows * 30.);
        // At the window's bottom: over it, eight rows tall.
        let over = hanging(field(550.), window, tall);
        assert_eq!(over.anchor, Anchor::BottomLeft);
        assert_eq!(over.position, point(px(20.), px(544.)));
        assert_eq!(over.height, px(240.));
        // Less room over it: as tall as that.
        assert_eq!(hanging(field(150.), window, tall).height, px(136.));
        // At the top: under it.
        let under = hanging(field(20.), window, tall);
        assert_eq!(under.anchor, Anchor::TopLeft);
        assert_eq!(under.position, point(px(20.), px(66.)));
        assert_eq!(under.height, px(240.));
        // No room anywhere: a row at least, over it.
        let flat = Bounds::new(point(px(0.), px(0.)), size(px(800.), px(60.)));
        assert_eq!(hanging(field(10.), flat, tall).height, px(30.));
    }
}
